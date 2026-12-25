//! Polite web fetching: robots.txt is read and obeyed, each site gets a pause
//! between pages (its Crawl-delay, at least 2 s), pages are size-capped, and
//! the app says who it is in its User-Agent.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::activity::TaskHandle;

pub const USER_AGENT: &str = "NexartJobSeeker/0.1 (personal job search; respects robots.txt)";
const ROBOTS_NAME: &str = "nexartjobseeker";
const MIN_DELAY_MS: u64 = 2_000;
const MAX_BYTES: usize = 3 * 1024 * 1024;

#[derive(Debug, Clone, Default)]
pub struct Robots {
    rules: Vec<(bool, String)>,
    pub delay_ms: Option<u64>,
}

impl Robots {
    /// Reads the group for our name, or the "*" group.
    pub fn parse(text: &str) -> Robots {
        let mut groups: Vec<(Vec<String>, Robots)> = Vec::new();
        let mut agents: Vec<String> = Vec::new();
        let mut cur = Robots::default();
        let mut in_rules = false;
        for raw in text.lines() {
            let line = raw.split('#').next().unwrap_or("").trim();
            let Some((k, v)) = line.split_once(':') else { continue };
            let (k, v) = (k.trim().to_ascii_lowercase(), v.trim().to_string());
            match k.as_str() {
                "user-agent" => {
                    if in_rules {
                        groups.push((std::mem::take(&mut agents), std::mem::take(&mut cur)));
                        in_rules = false;
                    }
                    agents.push(v.to_ascii_lowercase());
                }
                "disallow" => {
                    in_rules = true;
                    if !v.is_empty() {
                        cur.rules.push((false, v));
                    }
                }
                "allow" => {
                    in_rules = true;
                    cur.rules.push((true, v));
                }
                "crawl-delay" => {
                    in_rules = true;
                    cur.delay_ms = v.parse::<f64>().ok().map(|s| (s * 1000.0) as u64);
                }
                _ => {}
            }
        }
        if !agents.is_empty() {
            groups.push((agents, cur));
        }
        groups
            .iter()
            .find(|(a, _)| a.iter().any(|x| x.contains(ROBOTS_NAME)))
            .or_else(|| groups.iter().find(|(a, _)| a.iter().any(|x| x == "*")))
            .map(|(_, r)| r.clone())
            .unwrap_or_default()
    }

    /// Longest matching rule wins; Allow wins a tie. Supports * and $.
    pub fn allows(&self, path: &str) -> bool {
        let mut best: Option<(usize, bool)> = None;
        for (allow, pat) in &self.rules {
            if matches(pat, path) {
                let len = pat.len();
                if best.is_none_or(|(l, a)| len > l || (len == l && *allow && !a)) {
                    best = Some((len, *allow));
                }
            }
        }
        best.is_none_or(|(_, a)| a)
    }
}

fn matches(pat: &str, path: &str) -> bool {
    let anchored = pat.ends_with('$');
    let pat = pat.trim_end_matches('$');
    let parts: Vec<&str> = pat.split('*').collect();
    let mut pos = 0;
    for (i, part) in parts.iter().enumerate() {
        if i == 0 {
            if !path.starts_with(part) {
                return false;
            }
            pos = part.len();
        } else if let Some(found) = path[pos..].find(part) {
            pos += found + part.len();
        } else {
            return false;
        }
    }
    !anchored || pos == path.len() || parts.last().is_some_and(|p| p.is_empty())
}

pub struct Fetcher {
    pub http: reqwest::Client,
    robots: Mutex<HashMap<String, Robots>>,
    last: Mutex<HashMap<String, Instant>>,
}

pub struct Page {
    pub url: String,
    pub status: u16,
    pub body: String,
    pub content_type: String,
}

impl Default for Fetcher {
    fn default() -> Self {
        Self::new()
    }
}

impl Fetcher {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(30))
            .connect_timeout(Duration::from_secs(12))
            .redirect(reqwest::redirect::Policy::limited(6))
            .build()
            .expect("HTTP client");
        Self { http, robots: Mutex::new(HashMap::new()), last: Mutex::new(HashMap::new()) }
    }

    pub async fn robots_for(&self, url: &url::Url) -> Robots {
        let origin = format!("{}://{}", url.scheme(), url.host_str().unwrap_or_default());
        if let Some(r) = self.robots.lock().ok().and_then(|m| m.get(&origin).cloned()) {
            return r;
        }
        let robots = match self.http.get(format!("{origin}/robots.txt")).send().await {
            Ok(res) if res.status().is_success() => Robots::parse(&res.text().await.unwrap_or_default()),
            // 401/403 on robots.txt means "do not crawl"; a missing file means "allowed".
            Ok(res) if matches!(res.status().as_u16(), 401 | 403) => Robots { rules: vec![(false, "/".into())], delay_ms: None },
            _ => Robots::default(),
        };
        if let Ok(mut m) = self.robots.lock() {
            m.insert(origin, robots.clone());
        }
        robots
    }

    /// Whether robots.txt lets us read this address.
    pub async fn allowed(&self, url: &str) -> Result<bool, String> {
        let u = url::Url::parse(url).map_err(|_| format!("Not a web address: {url}"))?;
        let robots = self.robots_for(&u).await;
        let path = match u.query() {
            Some(q) => format!("{}?{q}", u.path()),
            None => u.path().to_string(),
        };
        Ok(robots.allows(&path))
    }

    /// Fetches a page as text, after robots.txt says yes and the polite pause.
    pub async fn page(&self, url: &str, task: Option<&TaskHandle>) -> Result<Page, String> {
        let u = url::Url::parse(url).map_err(|_| format!("Not a web address: {url}"))?;
        if !matches!(u.scheme(), "http" | "https") {
            return Err(format!("Only web pages can be read: {url}"));
        }
        let host = u.host_str().unwrap_or_default().to_string();
        let robots = self.robots_for(&u).await;
        let path = match u.query() {
            Some(q) => format!("{}?{q}", u.path()),
            None => u.path().to_string(),
        };
        if !robots.allows(&path) {
            return Err(format!("robots.txt of {host} asks robots not to read {path}. Skipped."));
        }
        let delay = robots.delay_ms.unwrap_or(MIN_DELAY_MS).clamp(MIN_DELAY_MS, 30_000);
        let wait = self.last.lock().ok().and_then(|m| m.get(&host).map(|t| delay.saturating_sub(t.elapsed().as_millis() as u64))).unwrap_or(0);
        if wait > 0 {
            if let Some(t) = task {
                t.waiting(format!("Pausing {:.1} s before the next page on {host}, so the site is not overloaded.", wait as f64 / 1000.0));
                if !t.sleep(wait).await {
                    return Err("Stopped.".into());
                }
            } else {
                tokio::time::sleep(Duration::from_millis(wait)).await;
            }
        }
        if let Ok(mut m) = self.last.lock() {
            m.insert(host.clone(), Instant::now());
        }
        let res = self.http.get(u.as_str()).header("Accept-Language", "fr,en;q=0.8").send().await.map_err(|e| {
            if e.is_timeout() { format!("{host} took too long to answer.") } else { format!("Could not reach {host}.") }
        })?;
        let status = res.status().as_u16();
        let final_url = res.url().to_string();
        let content_type = res.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
        let bytes = res.bytes().await.map_err(|e| e.to_string())?;
        let body = String::from_utf8_lossy(&bytes[..bytes.len().min(MAX_BYTES)]).to_string();
        Ok(Page { url: final_url, status, body, content_type })
    }
}

// ---------- HTML helpers ----------

/// Visible text of a page, without scripts and styles, collapsed.
pub fn visible_text(html: &str) -> String {
    let doc = scraper::Html::parse_document(html);
    let body = scraper::Selector::parse("body").unwrap();
    let skip = ["script", "style", "noscript", "svg", "template"];
    let mut out = String::new();
    let root = doc.select(&body).next().map(|b| *b).unwrap_or_else(|| *doc.root_element());
    for node in root.descendants() {
        if let Some(text) = node.value().as_text() {
            let hidden = node.ancestors().any(|a| a.value().as_element().is_some_and(|e| skip.contains(&e.name())));
            if !hidden {
                let t = text.trim();
                if !t.is_empty() {
                    out.push_str(t);
                    out.push(' ');
                }
            }
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn title(html: &str) -> Option<String> {
    let doc = scraper::Html::parse_document(html);
    let sel = scraper::Selector::parse("title").unwrap();
    doc.select(&sel).next().map(|t| t.text().collect::<String>().trim().to_string()).filter(|s| !s.is_empty())
}

/// All links on a page as (absolute url, link text).
pub fn links(html: &str, base: &str) -> Vec<(String, String)> {
    let Ok(base) = url::Url::parse(base) else { return vec![] };
    let doc = scraper::Html::parse_document(html);
    let sel = scraper::Selector::parse("a[href]").unwrap();
    doc.select(&sel)
        .filter_map(|a| {
            let href = a.value().attr("href")?;
            let abs = base.join(href).ok()?;
            Some((abs.to_string(), a.text().collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ")))
        })
        .collect()
}

/// Removes scripts, event handlers and remote resources, for a safe preview.
pub fn sanitize_for_preview(html: &str, base: &str) -> String {
    let script = regex::Regex::new(r"(?is)<(script|iframe|object|embed|noscript)[^>]*>.*?</(script|iframe|object|embed|noscript)>").unwrap();
    let single = regex::Regex::new(r"(?is)<(script|iframe|object|embed|link|meta)[^>]*/?>").unwrap();
    let handlers = regex::Regex::new(r#"(?i)\s+on[a-z]+\s*=\s*("[^"]*"|'[^']*'|[^\s>]+)"#).unwrap();
    let src = regex::Regex::new(r#"(?i)\s+(src|srcset)\s*=\s*("[^"]*"|'[^']*')"#).unwrap();
    let js = regex::Regex::new(r#"(?i)href\s*=\s*["']\s*javascript:[^"']*["']"#).unwrap();
    let s = script.replace_all(html, "");
    let s = single.replace_all(&s, "");
    let s = handlers.replace_all(&s, "");
    let s = src.replace_all(&s, "");
    let s = js.replace_all(&s, "href=\"#\"");
    format!("<base href=\"{}\">{}", base.replace('"', ""), s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn robots_rules() {
        let r = Robots::parse("User-agent: *\nDisallow: /private\nAllow: /private/ok\nDisallow: /*.pdf$\nCrawl-delay: 5\n\nUser-agent: badbot\nDisallow: /");
        assert!(r.allows("/jobs"));
        assert!(!r.allows("/private/x"));
        assert!(r.allows("/private/ok/1"));
        assert!(!r.allows("/files/a.pdf"));
        assert!(r.allows("/files/a.pdf?x=1"));
        assert_eq!(r.delay_ms, Some(5000));
        let ours = Robots::parse("User-agent: *\nAllow: /\n\nUser-agent: NexartJobSeeker\nDisallow: /");
        assert!(!ours.allows("/"), "a group for our name wins");
        assert!(Robots::parse("").allows("/anything"));
    }

    #[test]
    fn text_and_links() {
        let html = r#"<html><head><title> Acme </title><script>var x=1</script></head><body><h1>Hello</h1><a href="/contact">Contact us</a><style>.a{}</style></body></html>"#;
        assert_eq!(visible_text(html), "Hello Contact us");
        assert_eq!(title(html).as_deref(), Some("Acme"));
        assert_eq!(links(html, "https://acme.tn/fr/")[0].0, "https://acme.tn/contact");
        let safe = sanitize_for_preview(r#"<div onclick="x()"><img src="https://t.co/a.png"><script>bad()</script>ok</div>"#, "https://a.tn/");
        assert!(!safe.contains("onclick") && !safe.contains("bad()") && !safe.contains("t.co") && safe.contains("ok"));
    }
}
