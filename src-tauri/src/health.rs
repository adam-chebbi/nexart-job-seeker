//! Health monitor: what works, what failed, and whether the last session
//! ended cleanly. Everything stays on this computer; a problem report is only
//! sent if the person opens it on GitHub themselves.
//!
//! - Crash detection: a marker file exists while the app runs and is removed
//!   on a clean exit. A Rust panic is written to crash.log before the process
//!   dies. Both are picked up on the next start.
//! - Error log: interface errors, failed updates, failed sends and source
//!   runs, newest first, capped.
//! - Checks: database, internet, sources, email, AI, automation, updates.
//! - A background loop re-checks every 15 minutes and tells the interface
//!   (and the system tray, through a notification) when something breaks.

use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

use crate::AppCore;
use crate::db::{Db, now_ms};

const MARKER: &str = "running.marker";
const CRASH: &str = "crash.log";
const KEEP: i64 = 500;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorRow {
    pub id: i64,
    pub at: i64,
    pub area: String,
    pub message: String,
    pub detail: String,
    pub version: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    pub id: String,
    pub label: String,
    /// ok, warn, error
    pub status: String,
    pub detail: String,
    /// A screen that fixes it, when there is one.
    pub screen: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub version: String,
    pub os: String,
    pub generated: i64,
    pub level: String,
    pub checks: Vec<Check>,
    pub errors: Vec<ErrorRow>,
    /// Text of the crash or unclean exit of the last session, once.
    pub last_session: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateState {
    pub at: i64,
    pub ok: bool,
    pub latest: Option<String>,
    pub error: Option<String>,
}

fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

pub fn log(db: &Db, area: &str, message: &str, detail: &str) {
    let message: String = message.chars().take(500).collect();
    let detail: String = detail.chars().take(4000).collect();
    let _ = db.with(|c| {
        c.execute("INSERT INTO app_errors(at, area, message, detail, version) VALUES (?1,?2,?3,?4,?5)", params![now_ms(), area, message, detail, version()])?;
        c.execute("DELETE FROM app_errors WHERE id NOT IN (SELECT id FROM app_errors ORDER BY at DESC LIMIT ?1)", [KEEP])
    });
}

pub fn errors(db: &Db, limit: i64) -> Vec<ErrorRow> {
    db.with(|c| {
        let mut st = c.prepare("SELECT id, at, area, message, detail, version FROM app_errors ORDER BY at DESC LIMIT ?1")?;
        st.query_map([limit], |r| Ok(ErrorRow { id: r.get(0)?, at: r.get(1)?, area: r.get(2)?, message: r.get(3)?, detail: r.get(4)?, version: r.get(5)? }))?.collect()
    })
    .unwrap_or_default()
}

pub fn clear(db: &Db) -> Result<(), String> {
    db.with(|c| c.execute("DELETE FROM app_errors", []).map(|_| ()))
}

/// Writes Rust panics to crash.log so the next start can show them.
pub fn install_panic_hook(dir: &Path) {
    let file = dir.join(CRASH);
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let at = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        let msg = info.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_else(|| "unknown panic".into());
        let line = format!("{} | v{} | {msg} | {at}\n", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"), version());
        let _ = std::fs::OpenOptions::new().create(true).append(true).open(&file).and_then(|mut f| std::io::Write::write_all(&mut f, line.as_bytes()));
        previous(info);
    }));
}

/// At start: reads what the last session left behind, then marks this one as running.
pub fn on_start(db: &Db, dir: &Path) -> Option<String> {
    let marker = dir.join(MARKER);
    let crash = dir.join(CRASH);
    let mut note = None;
    if let Ok(text) = std::fs::read_to_string(&crash) {
        let text = text.trim().to_string();
        if !text.is_empty() {
            log(db, "crash", "The app stopped because of an internal error", &text);
            note = Some(format!("The app stopped because of an internal error last time.\n{text}"));
        }
        let _ = std::fs::remove_file(&crash);
    } else if marker.exists() {
        let since = std::fs::read_to_string(&marker).unwrap_or_default();
        log(db, "crash", "The last session did not close normally", &format!("Started {since}. The app was ended by Windows, a power cut, or a crash in the interface."));
        note = Some("The last session did not close normally (ended by Windows, a power cut, or a crash).".into());
    }
    let _ = std::fs::write(&marker, chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string());
    let _ = db.set_setting("health.lastSession", &note);
    note
}

pub fn on_clean_exit(dir: &Path) {
    let _ = std::fs::remove_file(dir.join(MARKER));
}

fn check(id: &str, label: &str, status: &str, detail: impl Into<String>, screen: Option<&str>) -> Check {
    Check { id: id.into(), label: label.into(), status: status.into(), detail: detail.into(), screen: screen.map(str::to_string) }
}

/// Checks that need no network: fast, safe to run often.
pub fn local_checks(core: &AppCore) -> Vec<Check> {
    let db = &core.db;
    let day = 86_400_000;
    let now = now_ms();
    let mut out = Vec::new();

    let integrity: String = db.with(|c| c.query_row("PRAGMA quick_check", [], |r| r.get(0))).unwrap_or_else(|e| e);
    let size = std::fs::metadata(core.data_dir.join("jobseeker.db")).map(|m| m.len()).unwrap_or(0);
    out.push(if integrity == "ok" {
        check("database", "Database", "ok", format!("Healthy, {:.1} MB", size as f64 / 1_048_576.0), None)
    } else {
        check("database", "Database", "error", format!("Integrity check failed: {integrity}. Export your data and restart the app."), Some("dataio"))
    });

    let (enabled, failing): (i64, Vec<(String, String)>) = db
        .with(|c| {
            let enabled = c.query_row("SELECT COUNT(*) FROM sources WHERE enabled=1", [], |r| r.get(0))?;
            let mut st = c.prepare("SELECT name, last_note FROM sources WHERE enabled=1 AND last_status='error' AND COALESCE(last_run,0) > ?1 ORDER BY last_run DESC")?;
            let failing = st.query_map([now - 3 * day], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
            Ok((enabled, failing))
        })
        .unwrap_or((0, vec![]));
    out.push(if enabled == 0 {
        check("sources", "Sources", "warn", "No source is turned on: nothing is collected.", Some("sources"))
    } else if failing.is_empty() {
        check("sources", "Sources", "ok", format!("{enabled} on, no failure in the last 3 days"), Some("sources"))
    } else {
        let list = failing.iter().take(4).map(|(n, e)| if e.is_empty() { n.clone() } else { format!("{n}: {e}") }).collect::<Vec<_>>().join(" · ");
        check("sources", "Sources", if failing.len() as i64 >= enabled { "error" } else { "warn" }, format!("{} of {enabled} failed recently — {list}", failing.len()), Some("sources"))
    });

    let sender = crate::outreach::sender_state(db);
    let failed: i64 = db.with(|c| c.query_row("SELECT COUNT(*) FROM messages WHERE status IN ('failed','bounced') AND COALESCE(sent_at, created) > ?1", [now - 7 * day], |r| r.get(0))).unwrap_or(0);
    out.push(match (&sender.account, failed) {
        (None, _) => check("email", "Email", "warn", "No mailbox connected: applications cannot be sent.", Some("settings")),
        (Some(_), 0) => check("email", "Email", "ok", format!("Connected · {} sent today of {}", sender.sent_today, sender.cap_today), Some("outreach")),
        (Some(_), n) => check("email", "Email", if n >= 5 { "error" } else { "warn" }, format!("{n} message(s) failed or bounced in 7 days. Check the app password and the addresses."), Some("outreach")),
    });

    let ai = crate::ai::status(&core.ai, db);
    let chain = ai.settings.chain.len();
    let resting = ai.settings.chain.iter().filter(|c| ai.resting.get(&format!("{}|{}", c.provider, c.model)).is_some_and(|(until, _)| *until > now)).count();
    out.push(if chain == 0 {
        check("ai", "AI", "ok", "No AI connected. Everything works with rules; AI only adds suggestions.", Some("settings"))
    } else if resting >= chain {
        check("ai", "AI", "warn", format!("All {chain} model(s) are resting after limits. They come back on their own."), Some("usage"))
    } else {
        check("ai", "AI", "ok", format!("{} of {chain} model(s) ready · {} tokens today", chain - resting, ai.tokens_today), Some("usage"))
    });

    out.push(if core.activity.is_paused() {
        check("automation", "Automation", "warn", "Paused: nothing is collected or sent until you resume.", Some("monitor"))
    } else {
        check("automation", "Automation", "ok", "Running on schedule", Some("monitor"))
    });

    let up: UpdateState = db.get_setting("health.update").unwrap_or_default();
    out.push(if up.at == 0 {
        check("updates", "Updates", "ok", format!("Version {}. Not checked yet in this session.", version()), Some("settings"))
    } else if up.ok {
        match &up.latest {
            Some(v) => check("updates", "Updates", "warn", format!("Version {v} is available (you have {}).", version()), Some("settings")),
            None => check("updates", "Updates", "ok", format!("Version {} is the newest", version()), Some("settings")),
        }
    } else {
        check("updates", "Updates", "warn", format!("Could not check for updates: {}", up.error.unwrap_or_default()), Some("settings"))
    });

    let recent: i64 = db.with(|c| c.query_row("SELECT COUNT(*) FROM app_errors WHERE at > ?1", [now - day], |r| r.get(0))).unwrap_or(0);
    out.push(if recent == 0 {
        check("errors", "Errors", "ok", "None in the last 24 hours", None)
    } else {
        check("errors", "Errors", if recent >= 10 { "error" } else { "warn" }, format!("{recent} in the last 24 hours (see the log below)"), None)
    });
    out
}

pub fn level(checks: &[Check]) -> String {
    if checks.iter().any(|c| c.status == "error") {
        "error"
    } else if checks.iter().any(|c| c.status == "warn") {
        "warn"
    } else {
        "ok"
    }
    .into()
}

pub async fn internet(core: &AppCore) -> Check {
    match core.fetch.http.head("https://www.wikidata.org/").timeout(Duration::from_secs(8)).send().await {
        Ok(_) => check("internet", "Internet", "ok", "Connected", None),
        Err(e) => check("internet", "Internet", "error", format!("No connection: sources, email and updates wait. ({e})"), None),
    }
}

pub async fn report(core: &AppCore) -> Report {
    let mut checks = vec![internet(core).await];
    checks.extend(local_checks(core));
    let last_session: Option<String> = core.db.get_setting::<Option<String>>("health.lastSession").flatten();
    Report { version: version(), os: format!("{} {}", std::env::consts::OS, std::env::consts::ARCH), generated: now_ms(), level: level(&checks), checks, errors: errors(&core.db, 60), last_session }
}

pub fn record_update(db: &Db, state: UpdateState) {
    if let (false, Some(e)) = (state.ok, &state.error) {
        log(db, "update", "Update check failed", e);
    }
    let _ = db.set_setting("health.update", &state);
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Pulse {
    level: String,
    problems: Vec<String>,
}

/// Re-checks every 15 minutes; tells the interface, and notifies when it gets worse.
pub fn start(app: AppHandle, core: Arc<AppCore>) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(30)).await;
        let mut last = "ok".to_string();
        if let Some(note) = core.db.get_setting::<Option<String>>("health.lastSession").flatten() {
            notify(&app, "Nexart Job Seeker closed unexpectedly last time", &note);
        }
        loop {
            let checks = local_checks(&core);
            let lvl = level(&checks);
            let problems: Vec<String> = checks.iter().filter(|c| c.status != "ok").map(|c| format!("{}: {}", c.label, c.detail)).collect();
            let _ = app.emit("health", Pulse { level: lvl.clone(), problems: problems.clone() });
            if lvl == "error" && last != "error" {
                notify(&app, "Something needs your attention", problems.first().map(String::as_str).unwrap_or(""));
            }
            last = lvl;
            tokio::time::sleep(Duration::from_secs(15 * 60)).await;
        }
    });
}

fn notify(app: &AppHandle, title: &str, body: &str) {
    use tauri_plugin_notification::NotificationExt;
    let _ = app.notification().builder().title(title).body(body.chars().take(180).collect::<String>()).show();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unclean_exit_and_crash_are_detected_once() {
        let dir = std::env::temp_dir().join(format!("njs-health-{}", now_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        let db = Db::open(&dir.join("t.db")).unwrap();
        assert!(on_start(&db, &dir).is_none(), "first start is clean");
        // No clean exit: the marker stays.
        let note = on_start(&db, &dir).expect("unclean exit seen");
        assert!(note.contains("did not close normally"));
        on_clean_exit(&dir);
        std::fs::write(dir.join(CRASH), "2026-12-25 | v1 | boom | x.rs:1\n").unwrap();
        assert!(on_start(&db, &dir).unwrap().contains("boom"));
        on_clean_exit(&dir);
        assert!(on_start(&db, &dir).is_none());
        assert_eq!(errors(&db, 10).len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
