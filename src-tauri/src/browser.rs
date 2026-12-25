//! The automation browser: drives the Chrome or Edge already installed on
//! this computer through the Chrome DevTools Protocol, over a local websocket.
//!
//! - Its own profile folder: your everyday browser, cookies and passwords are
//!   never touched.
//! - Hidden by default (to render pages built by JavaScript), or visible so
//!   you can watch every step and take over at any time.
//! - Every page it opens is shown in the Monitor as a live picture.
//! - It reads only what robots.txt allows, and never logs in for you.

use futures_util::{SinkExt, StreamExt};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tokio::sync::{Mutex, oneshot};
use tokio_tungstenite::tungstenite::Message;

use crate::activity::TaskHandle;

/// Sites whose terms forbid reading pages with tools, even pages you open yourself.
pub const CAPTURE_BLOCKED: &[&str] = &["linkedin.com", "indeed.", "glassdoor.", "facebook.com", "instagram.com"];

type Sink = futures_util::stream::SplitSink<tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>, Message>;
type Pending = Arc<std::sync::Mutex<HashMap<u64, oneshot::Sender<Value>>>>;

struct Session {
    child: tokio::process::Child,
    sink: Mutex<Sink>,
    pending: Pending,
    next: AtomicU64,
    page: String,
    visible: bool,
    alive: Arc<AtomicBool>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Frame {
    pub url: String,
    pub title: String,
    /// data:image/jpeg;base64,…
    pub image: String,
    pub at: i64,
    pub step: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserStatus {
    pub found: Option<String>,
    pub running: bool,
    pub visible: bool,
    pub url: Option<String>,
}

pub struct BrowserManager {
    session: Mutex<Option<Session>>,
    profile_dir: std::sync::Mutex<PathBuf>,
    pub prefer_visible: AtomicBool,
    pub watching: AtomicBool,
    app: std::sync::Mutex<Option<AppHandle>>,
    last_url: std::sync::Mutex<Option<String>>,
}

impl Default for BrowserManager {
    fn default() -> Self {
        Self::new()
    }
}

impl BrowserManager {
    pub fn new() -> Self {
        Self {
            session: Mutex::new(None),
            profile_dir: std::sync::Mutex::new(std::env::temp_dir().join("nexart-job-seeker-browser")),
            prefer_visible: AtomicBool::new(false),
            watching: AtomicBool::new(false),
            app: std::sync::Mutex::new(None),
            last_url: std::sync::Mutex::new(None),
        }
    }

    pub fn attach(&self, app: AppHandle, profile: PathBuf) {
        if let Ok(mut a) = self.app.lock() {
            *a = Some(app);
        }
        if let Ok(mut p) = self.profile_dir.lock() {
            *p = profile;
        }
    }

    pub async fn status(&self) -> BrowserStatus {
        let s = self.session.lock().await;
        let running = s.as_ref().is_some_and(|s| s.alive.load(Ordering::Relaxed));
        BrowserStatus { found: find_browser().map(|p| p.to_string_lossy().to_string()), running, visible: s.as_ref().is_some_and(|s| s.visible), url: self.last_url.lock().ok().and_then(|u| u.clone()) }
    }

    async fn ensure(&self, visible: bool) -> Result<(), String> {
        let mut guard = self.session.lock().await;
        let ok = guard.as_ref().is_some_and(|s| s.alive.load(Ordering::Relaxed) && (s.visible == visible || s.visible));
        if ok {
            return Ok(());
        }
        if let Some(mut old) = guard.take() {
            let _ = old.child.kill().await;
        }
        let dir = self.profile_dir.lock().map(|p| p.clone()).map_err(|e| e.to_string())?;
        *guard = Some(launch(&dir, visible).await?);
        Ok(())
    }

    async fn send(&self, method: &str, params: Value, on_page: bool) -> Result<Value, String> {
        let guard = self.session.lock().await;
        let s = guard.as_ref().ok_or("The automation browser is not running.")?;
        send(s, method, params, on_page.then_some(s.page.as_str())).await
    }

    fn emit(&self, frame: &Frame) {
        if let Ok(a) = self.app.lock()
            && let Some(app) = a.as_ref()
        {
            let _ = app.emit("browser-frame", frame);
        }
    }

    pub async fn navigate(&self, url: &str, visible: bool, task: Option<&TaskHandle>) -> Result<(), String> {
        let visible = visible || self.prefer_visible.load(Ordering::Relaxed);
        if let Some(t) = task {
            t.step(format!("Browser: opening {url}"), if visible { "You can watch this in the browser window, or in the Monitor." } else { "The page is built by JavaScript, so a real browser renders it first (hidden)." });
        }
        self.ensure(visible).await?;
        self.send("Page.navigate", json!({ "url": url }), true).await?;
        // Wait until the page has loaded, then a moment for its scripts.
        for _ in 0..60 {
            tokio::time::sleep(Duration::from_millis(350)).await;
            let state = self.eval("document.readyState").await.unwrap_or_default();
            if state == "complete" {
                break;
            }
        }
        tokio::time::sleep(Duration::from_millis(900)).await;
        if let Ok(mut u) = self.last_url.lock() {
            *u = Some(url.to_string());
        }
        self.snapshot(&format!("Opened {url}")).await;
        Ok(())
    }

    pub async fn eval(&self, expression: &str) -> Result<String, String> {
        let v = self.send("Runtime.evaluate", json!({ "expression": expression, "returnByValue": true }), true).await?;
        Ok(match v.pointer("/result/value") {
            Some(Value::String(s)) => s.clone(),
            Some(other) => other.to_string(),
            None => String::new(),
        })
    }

    /// Renders a page and returns its HTML.
    pub async fn render(&self, url: &str, task: Option<&TaskHandle>) -> Result<String, String> {
        self.navigate(url, false, task).await?;
        self.eval("document.documentElement.outerHTML").await
    }

    /// Takes a picture of the page and shows it in the Monitor.
    pub async fn snapshot(&self, step: &str) {
        let Ok(v) = self.send("Page.captureScreenshot", json!({ "format": "jpeg", "quality": 55 }), true).await else { return };
        let Some(data) = v.get("data").and_then(Value::as_str) else { return };
        let title = self.eval("document.title").await.unwrap_or_default();
        let url = self.eval("location.href").await.unwrap_or_default();
        self.emit(&Frame { url, title, image: format!("data:image/jpeg;base64,{data}"), at: crate::db::now_ms(), step: step.to_string() });
    }

    /// The page open right now, for "Capture this page".
    pub async fn current(&self) -> Result<(String, String), String> {
        let url = self.eval("location.href").await?;
        if let Some(host) = url::Url::parse(&url).ok().and_then(|u| u.host_str().map(str::to_string))
            && CAPTURE_BLOCKED.iter().any(|b| host.contains(b))
        {
            return Err(format!("{host} does not allow its pages to be read by tools. Copy what you need by hand instead."));
        }
        Ok((url, self.eval("document.documentElement.outerHTML").await?))
    }

    pub async fn close(&self) {
        if let Some(mut s) = self.session.lock().await.take() {
            let _ = s.child.kill().await;
        }
    }

    /// Hands the window to the user (shows it, keeps the page).
    pub async fn show(&self) -> Result<(), String> {
        let url = self.last_url.lock().ok().and_then(|u| u.clone()).unwrap_or_else(|| "about:blank".into());
        self.prefer_visible.store(true, Ordering::Relaxed);
        self.navigate(&url, true, None).await
    }
}

pub fn find_browser() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if cfg!(windows) {
        for base in [std::env::var("ProgramFiles").ok(), std::env::var("ProgramFiles(x86)").ok(), std::env::var("LOCALAPPDATA").ok()].into_iter().flatten() {
            let b = PathBuf::from(base);
            candidates.push(b.join(r"Google\Chrome\Application\chrome.exe"));
            candidates.push(b.join(r"Microsoft\Edge\Application\msedge.exe"));
            candidates.push(b.join(r"BraveSoftware\Brave-Browser\Application\brave.exe"));
        }
    } else if cfg!(target_os = "macos") {
        for p in ["/Applications/Google Chrome.app/Contents/MacOS/Google Chrome", "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge", "/Applications/Chromium.app/Contents/MacOS/Chromium", "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser"] {
            candidates.push(PathBuf::from(p));
        }
    } else if let Ok(path) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path) {
            for name in ["google-chrome", "google-chrome-stable", "chromium", "chromium-browser", "microsoft-edge", "brave-browser"] {
                candidates.push(dir.join(name));
            }
        }
    }
    candidates.into_iter().find(|p| p.is_file())
}

async fn launch(profile: &std::path::Path, visible: bool) -> Result<Session, String> {
    let exe = find_browser().ok_or("No Chrome, Edge or Brave was found on this computer. Install one of them to use the automation browser.")?;
    std::fs::create_dir_all(profile).map_err(|e| e.to_string())?;
    let port_file = profile.join("DevToolsActivePort");
    let _ = std::fs::remove_file(&port_file);
    let mut cmd = tokio::process::Command::new(&exe);
    cmd.arg("--remote-debugging-port=0")
        .arg(format!("--user-data-dir={}", profile.display()))
        .arg("--no-first-run")
        .arg("--no-default-browser-check")
        .arg("--disable-features=Translate,MediaRouter")
        .arg("--window-size=1280,900")
        .arg("about:blank")
        .kill_on_drop(true)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    if !visible {
        cmd.arg("--headless=new");
    }
    let child = cmd.spawn().map_err(|e| format!("Could not start the browser: {e}"))?;
    let mut text = String::new();
    for _ in 0..60 {
        tokio::time::sleep(Duration::from_millis(250)).await;
        if let Ok(t) = std::fs::read_to_string(&port_file)
            && t.lines().count() >= 2
        {
            text = t;
            break;
        }
    }
    let mut lines = text.lines();
    let (Some(port), Some(path)) = (lines.next(), lines.next()) else {
        return Err("The browser started but did not open its control port. Close other windows of the automation browser and try again.".into());
    };
    let (ws, _) = tokio_tungstenite::connect_async(format!("ws://127.0.0.1:{}{}", port.trim(), path.trim())).await.map_err(|e| format!("Could not connect to the browser: {e}"))?;
    let (sink, mut stream) = ws.split();
    let pending: Pending = Arc::new(std::sync::Mutex::new(HashMap::new()));
    let alive = Arc::new(AtomicBool::new(true));
    {
        let pending = pending.clone();
        let alive = alive.clone();
        tokio::spawn(async move {
            while let Some(Ok(msg)) = stream.next().await {
                if let Message::Text(t) = msg
                    && let Ok(v) = serde_json::from_str::<Value>(t.as_str())
                    && let Some(id) = v.get("id").and_then(Value::as_u64)
                    && let Some(tx) = pending.lock().ok().and_then(|mut p| p.remove(&id))
                {
                    let _ = tx.send(v);
                }
            }
            alive.store(false, Ordering::Relaxed);
        });
    }
    let mut s = Session { child, sink: Mutex::new(sink), pending, next: AtomicU64::new(1), page: String::new(), visible, alive };
    let target = send(&s, "Target.createTarget", json!({ "url": "about:blank" }), None).await?;
    let target_id = target.get("targetId").and_then(Value::as_str).ok_or("The browser did not open a tab.")?.to_string();
    let attached = send(&s, "Target.attachToTarget", json!({ "targetId": target_id, "flatten": true }), None).await?;
    s.page = attached.get("sessionId").and_then(Value::as_str).ok_or("Could not attach to the tab.")?.to_string();
    send(&s, "Page.enable", json!({}), Some(&s.page)).await?;
    Ok(s)
}

async fn send(s: &Session, method: &str, params: Value, session: Option<&str>) -> Result<Value, String> {
    let id = s.next.fetch_add(1, Ordering::Relaxed);
    let (tx, rx) = oneshot::channel();
    s.pending.lock().map_err(|e| e.to_string())?.insert(id, tx);
    let mut msg = json!({ "id": id, "method": method, "params": params });
    if let Some(sid) = session {
        msg["sessionId"] = json!(sid);
    }
    s.sink.lock().await.send(Message::Text(msg.to_string().into())).await.map_err(|e| format!("The browser connection closed: {e}"))?;
    let v = tokio::time::timeout(Duration::from_secs(40), rx).await.map_err(|_| format!("The browser did not answer {method} in time."))?.map_err(|_| "The browser closed.".to_string())?;
    if let Some(e) = v.get("error") {
        return Err(format!("Browser: {}", e.get("message").and_then(Value::as_str).unwrap_or("error")));
    }
    Ok(v.get("result").cloned().unwrap_or(Value::Null))
}

