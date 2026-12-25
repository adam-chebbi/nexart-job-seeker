//! AI providers, the free-model fallback chain, and the token saver.
//!
//! - The app installs no AI engine. It talks to the providers the user
//!   connects, with the user's keys (kept in the system vault), or to a local
//!   engine the user runs (Ollama, LM Studio), which needs no key.
//! - "Free only" is on by default and enforced here, not in the interface.
//! - The fallback chain: the user orders the models they connected. When one
//!   hits a limit (429), runs out of free credit (402), or fails on the
//!   provider's side, it rests for a while and the next one answers. With
//!   "auto switch" on, free OpenRouter models found in the live list join the
//!   end of the chain. Every switch is reported on the activity bus.
//! - Token saver: rules first (most features need no AI), compact prompts,
//!   capped input and output, and a response cache keyed by the exact
//!   request, so the same question is never paid for twice.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::activity::TaskHandle;
use crate::db::{Db, now_ms};

pub const VAULT_SERVICE: &str = "Nexart Job Seeker";
const TIMEOUT: Duration = Duration::from_secs(120);
const CACHE_TTL_MS: i64 = 14 * 86_400_000;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Anthropic,
    OpenAiCompatible,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Cost {
    /// Some models are $0; the provider's live prices say which.
    FreeModels,
    /// A free tier whose limits the provider sets.
    FreeTier,
    /// Runs on this computer: free, private, as fast as the machine.
    Local,
    /// A router the user runs.
    SelfHosted,
    Paid,
}

pub struct Provider {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: Kind,
    pub cost: Cost,
    pub default_url: &'static str,
    pub editable_url: bool,
    /// A key is optional (local engines).
    pub keyless: bool,
}

// Keep in sync with src/domain/providers.ts.
pub const PROVIDERS: &[Provider] = &[
    Provider { id: "openrouter", name: "OpenRouter", kind: Kind::OpenAiCompatible, cost: Cost::FreeModels, default_url: "https://openrouter.ai/api/v1", editable_url: false, keyless: false },
    Provider { id: "gemini", name: "Google Gemini", kind: Kind::OpenAiCompatible, cost: Cost::FreeTier, default_url: "https://generativelanguage.googleapis.com/v1beta/openai", editable_url: false, keyless: false },
    Provider { id: "groq", name: "Groq", kind: Kind::OpenAiCompatible, cost: Cost::FreeTier, default_url: "https://api.groq.com/openai/v1", editable_url: false, keyless: false },
    Provider { id: "cerebras", name: "Cerebras", kind: Kind::OpenAiCompatible, cost: Cost::FreeTier, default_url: "https://api.cerebras.ai/v1", editable_url: false, keyless: false },
    Provider { id: "mistral", name: "Mistral", kind: Kind::OpenAiCompatible, cost: Cost::FreeTier, default_url: "https://api.mistral.ai/v1", editable_url: false, keyless: false },
    Provider { id: "github", name: "GitHub Models", kind: Kind::OpenAiCompatible, cost: Cost::FreeTier, default_url: "https://models.github.ai/inference", editable_url: false, keyless: false },
    Provider { id: "huggingface", name: "Hugging Face", kind: Kind::OpenAiCompatible, cost: Cost::FreeTier, default_url: "https://router.huggingface.co/v1", editable_url: false, keyless: false },
    Provider { id: "nvidia", name: "NVIDIA NIM", kind: Kind::OpenAiCompatible, cost: Cost::FreeTier, default_url: "https://integrate.api.nvidia.com/v1", editable_url: false, keyless: false },
    Provider { id: "ollama", name: "Ollama (on this computer)", kind: Kind::OpenAiCompatible, cost: Cost::Local, default_url: "http://localhost:11434/v1", editable_url: true, keyless: true },
    Provider { id: "lmstudio", name: "LM Studio (on this computer)", kind: Kind::OpenAiCompatible, cost: Cost::Local, default_url: "http://localhost:1234/v1", editable_url: true, keyless: true },
    Provider { id: "omniroute", name: "OmniRoute", kind: Kind::OpenAiCompatible, cost: Cost::SelfHosted, default_url: "http://localhost:20128/v1", editable_url: true, keyless: false },
    Provider { id: "anthropic", name: "Anthropic", kind: Kind::Anthropic, cost: Cost::Paid, default_url: "https://api.anthropic.com", editable_url: false, keyless: false },
    Provider { id: "openai", name: "OpenAI", kind: Kind::OpenAiCompatible, cost: Cost::Paid, default_url: "https://api.openai.com/v1", editable_url: false, keyless: false },
    Provider { id: "deepseek", name: "DeepSeek", kind: Kind::OpenAiCompatible, cost: Cost::Paid, default_url: "https://api.deepseek.com/v1", editable_url: false, keyless: false },
    Provider { id: "custom", name: "Custom", kind: Kind::OpenAiCompatible, cost: Cost::Paid, default_url: "", editable_url: true, keyless: true },
];

pub fn provider(id: &str) -> Result<&'static Provider, String> {
    PROVIDERS.iter().find(|p| p.id == id).ok_or_else(|| format!("Unknown AI provider: {id}"))
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// Smallest prompts and answers.
    Maximum,
    #[default]
    Balanced,
    Quality,
}

impl Level {
    fn input_chars(self) -> usize {
        match self {
            Level::Maximum => 6_000,
            Level::Balanced => 12_000,
            Level::Quality => 30_000,
        }
    }
    fn output_factor(self) -> f32 {
        match self {
            Level::Maximum => 0.6,
            Level::Balanced => 1.0,
            Level::Quality => 2.0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    pub provider: String,
    pub model: String,
}

/// Settings without secrets.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    #[serde(default = "yes")]
    pub free_only: bool,
    /// Tried in order; the first that answers wins.
    #[serde(default)]
    pub chain: Vec<Choice>,
    /// Add free OpenRouter models to the end of the chain when the chain is busy.
    #[serde(default = "yes")]
    pub auto_switch: bool,
    #[serde(default)]
    pub urls: BTreeMap<String, String>,
    #[serde(default)]
    pub saver: Level,
    /// Most tokens per day; none means no limit.
    #[serde(default)]
    pub daily_budget: Option<i64>,
}

fn yes() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        Self { free_only: true, chain: vec![], auto_switch: true, urls: BTreeMap::new(), saver: Level::Balanced, daily_budget: None }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    #[serde(flatten)]
    pub settings: Settings,
    pub keys: BTreeMap<String, bool>,
    /// "provider|model" → (until ms, reason) for models that are resting.
    pub resting: BTreeMap<String, (i64, String)>,
    pub tokens_today: i64,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
    pub free: bool,
    pub context_length: Option<i64>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Reply {
    pub text: String,
    pub provider: String,
    pub model: String,
    pub input_tokens: Option<i64>,
    pub output_tokens: Option<i64>,
    pub cached: bool,
    /// Models tried before this one answered, with the reason.
    #[serde(default)]
    pub switched: Vec<String>,
}

/// One piece of AI work.
pub struct AiTask {
    /// "cv", "letter", "classify"...: for the usage screen and the cache.
    pub purpose: &'static str,
    pub system: String,
    pub user: String,
    /// Before the saver level is applied.
    pub max_tokens: u32,
}

pub struct AiState {
    pub http: reqwest::Client,
    pub free_models: Mutex<HashSet<String>>,
    resting: Mutex<HashMap<String, (i64, String)>>,
}

impl Default for AiState {
    fn default() -> Self {
        Self::new()
    }
}

impl AiState {
    pub fn new() -> Self {
        let http = reqwest::Client::builder().timeout(TIMEOUT).user_agent("NexartJobSeeker/0.1").build().expect("HTTP client");
        Self { http, free_models: Mutex::new(HashSet::new()), resting: Mutex::new(HashMap::new()) }
    }
}

// ---------- settings and keys ----------

pub fn load_settings(db: &Db) -> Settings {
    db.get_setting("ai").unwrap_or_default()
}

pub fn save_settings(db: &Db, s: &Settings) -> Result<(), String> {
    for (id, url) in &s.urls {
        if !url.trim().is_empty() {
            check_url(id, url)?;
        }
    }
    for c in &s.chain {
        provider(&c.provider)?;
    }
    db.set_setting("ai", s)
}

fn vault(id: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(VAULT_SERVICE, &format!("ai-{id}")).map_err(|e| e.to_string())
}

pub fn set_key(id: &str, key: &str) -> Result<(), String> {
    provider(id)?;
    let key = key.trim();
    if key.is_empty() {
        return Err("The key is empty.".into());
    }
    vault(id)?.set_password(key).map_err(|e| format!("The system vault refused the key: {e}"))
}

pub fn forget_key(id: &str) -> Result<(), String> {
    match vault(id)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

fn get_key(id: &str) -> Option<String> {
    vault(id).ok()?.get_password().ok()
}

fn has_access(p: &Provider) -> bool {
    p.keyless || get_key(p.id).is_some()
}

pub fn status(state: &AiState, db: &Db) -> Status {
    let keys = PROVIDERS.iter().map(|p| (p.id.to_string(), get_key(p.id).is_some())).collect();
    let now = now_ms();
    let resting = state.resting.lock().map(|r| r.iter().filter(|(_, v)| v.0 > now).map(|(k, v)| (k.clone(), v.clone())).collect()).unwrap_or_default();
    Status { settings: load_settings(db), keys, resting, tokens_today: tokens_today(db) }
}

fn check_url(id: &str, url: &str) -> Result<(), String> {
    let lower = url.trim().to_ascii_lowercase();
    let local = ["http://localhost", "http://127.0.0.1", "http://[::1]"].iter().any(|p| lower.starts_with(p));
    if lower.starts_with("https://") || local {
        Ok(())
    } else {
        Err(format!("The address for {id} must start with https:// (http:// only for this computer)."))
    }
}

fn base_url(p: &Provider, s: &Settings) -> Result<String, String> {
    let url = s.urls.get(p.id).filter(|u| p.editable_url && !u.trim().is_empty()).map(|u| u.trim().to_string()).unwrap_or_else(|| p.default_url.to_string());
    if url.is_empty() {
        return Err(format!("Set the address for {} in Settings → AI first.", p.name));
    }
    check_url(p.id, &url)?;
    Ok(url.trim_end_matches('/').to_string())
}

// ---------- free-only rule ----------

pub fn free_only_allows(p: &Provider, model: &str, known_free: &HashSet<String>) -> bool {
    match p.cost {
        Cost::FreeTier | Cost::SelfHosted | Cost::Local => true,
        Cost::FreeModels => model == "openrouter/free" || model.ends_with(":free") || known_free.contains(model),
        // A custom endpoint is allowed only on this computer.
        Cost::Paid => false,
    }
}

// ---------- models ----------

pub async fn list_models(state: &AiState, db: &Db, id: &str) -> Result<Vec<ModelInfo>, String> {
    let p = provider(id)?;
    let s = load_settings(db);
    let base = base_url(p, &s)?;
    let key = get_key(p.id).unwrap_or_default();
    if !p.keyless && key.is_empty() {
        return Err(format!("Add your {} key first.", p.name));
    }
    let models = match (p.kind, p.id) {
        (Kind::Anthropic, _) => {
            let res = state.http.get(format!("{base}/v1/models")).header("x-api-key", &key).header("anthropic-version", "2023-06-01").send().await.map_err(|e| connection_error(p, &base, e))?;
            let status = res.status().as_u16();
            let body: Value = res.json().await.unwrap_or(Value::Null);
            if status >= 400 {
                return Err(http_error(p, status, &body));
            }
            body.get("data").and_then(Value::as_array).cloned().unwrap_or_default().iter().filter_map(|m| {
                let id = m.get("id")?.as_str()?.to_string();
                Some(ModelInfo { name: m.get("display_name").and_then(Value::as_str).unwrap_or(&id).to_string(), id, free: false, context_length: None })
            }).collect()
        }
        (_, "github") => {
            // GitHub Models lists its catalog at a separate address.
            let res = state.http.get("https://models.github.ai/catalog/models").bearer_auth(&key).send().await.map_err(|e| connection_error(p, &base, e))?;
            let status = res.status().as_u16();
            let body: Value = res.json().await.unwrap_or(Value::Null);
            if status >= 400 {
                return Err(http_error(p, status, &body));
            }
            body.as_array().cloned().unwrap_or_default().iter().filter_map(|m| {
                let id = m.get("id")?.as_str()?.to_string();
                Some(ModelInfo { name: m.get("name").and_then(Value::as_str).unwrap_or(&id).to_string(), id, free: false, context_length: None })
            }).filter(|m| is_chat_model(&m.id)).collect()
        }
        _ => {
            let mut req = state.http.get(format!("{base}/models"));
            if !key.is_empty() {
                req = req.bearer_auth(&key);
            }
            let res = req.send().await.map_err(|e| connection_error(p, &base, e))?;
            let status = res.status().as_u16();
            let body: Value = res.json().await.unwrap_or(Value::Null);
            if status >= 400 {
                return Err(http_error(p, status, &body));
            }
            let mut list = parse_compat_models(p.id, &body);
            if p.id == "openrouter" && !list.iter().any(|m| m.id == "openrouter/free") {
                list.push(ModelInfo { id: "openrouter/free".into(), name: "Free models router (picks a free model)".into(), free: true, context_length: None });
            }
            list
        }
    };
    if p.id == "openrouter"
        && let Ok(mut free) = state.free_models.lock()
    {
        free.clear();
        free.extend(models.iter().filter(|m| m.free).map(|m| m.id.clone()));
    }
    Ok(models)
}

fn is_chat_model(id: &str) -> bool {
    let id = id.to_ascii_lowercase();
    !["embed", "tts", "whisper", "dall-e", "imagen", "moderation", "transcribe", "realtime", "audio", "veo", "aqa", "rerank", "guard"].iter().any(|w| id.contains(w))
}

fn price_is_zero(v: Option<&Value>) -> bool {
    match v {
        Some(Value::String(s)) => s.trim().parse::<f64>().map(|x| x == 0.0).unwrap_or(false),
        Some(Value::Number(n)) => n.as_f64() == Some(0.0),
        _ => false,
    }
}

pub fn parse_compat_models(provider_id: &str, body: &Value) -> Vec<ModelInfo> {
    let list = body.get("data").and_then(Value::as_array).cloned().unwrap_or_default();
    list.iter()
        .filter_map(|m| {
            let id = m.get("id")?.as_str()?.trim_start_matches("models/").to_string();
            if !is_chat_model(&id) {
                return None;
            }
            if let Some(out) = m.pointer("/architecture/output_modalities").and_then(Value::as_array)
                && !out.iter().any(|v| v.as_str() == Some("text"))
            {
                return None;
            }
            let pricing = m.get("pricing");
            let free = provider_id == "openrouter" && price_is_zero(pricing.and_then(|p| p.get("prompt"))) && price_is_zero(pricing.and_then(|p| p.get("completion")));
            let name = m.get("name").or_else(|| m.get("display_name")).and_then(Value::as_str).unwrap_or(&id).to_string();
            Some(ModelInfo { id, name, free, context_length: m.get("context_length").and_then(Value::as_i64) })
        })
        .collect()
}

/// Local engines that answer right now (Ollama, LM Studio).
pub async fn detect_local(state: &AiState) -> Vec<(String, Vec<String>)> {
    let mut found = Vec::new();
    for p in PROVIDERS.iter().filter(|p| p.cost == Cost::Local) {
        let req = state.http.get(format!("{}/models", p.default_url)).timeout(Duration::from_millis(900));
        if let Ok(res) = req.send().await
            && res.status().is_success()
            && let Ok(body) = res.json::<Value>().await
        {
            found.push((p.id.to_string(), parse_compat_models(p.id, &body).into_iter().map(|m| m.id).collect()));
        }
    }
    found
}

// ---------- cooldowns: which models are resting ----------

fn rest_key(c: &Choice) -> String {
    format!("{}|{}", c.provider, c.model)
}

/// How long a model rests after an error, and why (in plain words).
pub fn rest_for(status: Option<u16>, msg: &str) -> Option<(i64, &'static str)> {
    let lower = msg.to_ascii_lowercase();
    let daily = ["per day", "daily", "per-day", "quota", "rpd", "exhausted"].iter().any(|w| lower.contains(w));
    match status {
        Some(429) if daily => Some((6 * 3_600_000, "daily limit reached")),
        Some(429) => Some((65_000, "per-minute limit reached")),
        Some(402) => Some((24 * 3_600_000, "free credit used up")),
        Some(404) => Some((24 * 3_600_000, "model not available")),
        Some(408) | Some(500..=599) => Some((30_000, "provider error")),
        None => Some((30_000, "could not connect")),
        // 400/401/403: the request or the key is wrong; resting does not help.
        _ => None,
    }
}

// ---------- the call ----------

struct CallError {
    status: Option<u16>,
    message: String,
}

fn candidates(state: &AiState, s: &Settings) -> Vec<Choice> {
    let known = state.free_models.lock().map(|f| f.clone()).unwrap_or_default();
    let mut out: Vec<Choice> = Vec::new();
    for c in &s.chain {
        if let Ok(p) = provider(&c.provider)
            && has_access(p)
            && !c.model.trim().is_empty()
            && (!s.free_only || free_only_allows(p, &c.model, &known))
            && !out.contains(c)
        {
            out.push(c.clone());
        }
    }
    if s.auto_switch && get_key("openrouter").is_some() {
        let mut extra: Vec<String> = known.iter().filter(|m| m.ends_with(":free")).cloned().collect();
        extra.sort();
        extra.insert(0, "openrouter/free".into());
        for m in extra.into_iter().take(5) {
            let c = Choice { provider: "openrouter".into(), model: m };
            if !out.contains(&c) {
                out.push(c);
            }
        }
    }
    out
}

pub fn tokens_today(db: &Db) -> i64 {
    let start = now_ms() - (now_ms() % 86_400_000);
    db.with(|c| c.query_row("SELECT COALESCE(SUM(COALESCE(input_tokens,0)+COALESCE(output_tokens,0)),0) FROM ai_usage WHERE at>=?1 AND cached=0", [start], |r| r.get(0))).unwrap_or(0)
}

/// Collapses blank space and trims the input to the saver's size. Words are kept.
pub fn compact(text: &str, max_chars: usize) -> String {
    let mut out = String::with_capacity(text.len().min(max_chars));
    let mut blank = 0;
    for line in text.replace("\r\n", "\n").lines() {
        let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if line.is_empty() {
            blank += 1;
            if blank > 1 {
                continue;
            }
        } else {
            blank = 0;
        }
        out.push_str(&line);
        out.push('\n');
        if out.len() >= max_chars {
            break;
        }
    }
    let mut cut = out.trim().to_string();
    if cut.len() > max_chars {
        let mut end = max_chars;
        while !cut.is_char_boundary(end) {
            end -= 1;
        }
        cut.truncate(end);
    }
    cut
}

fn cache_key(t: &AiTask) -> String {
    let mut h = Sha256::new();
    h.update(t.purpose.as_bytes());
    h.update([0]);
    h.update(t.system.as_bytes());
    h.update([0]);
    h.update(t.user.as_bytes());
    crate::db::hex(&h.finalize())
}

/// Runs one AI task through the chain. `fresh` skips the cache ("Try again").
pub async fn run(state: &AiState, db: &Db, mut task: AiTask, fresh: bool, monitor: Option<&TaskHandle>) -> Result<Reply, String> {
    let s = load_settings(db);
    task.user = compact(&task.user, s.saver.input_chars());
    task.system = compact(&task.system, 4_000);
    let max_tokens = ((task.max_tokens as f32) * s.saver.output_factor()).round().max(256.0) as u32;
    let key = cache_key(&task);

    if !fresh {
        let hit: Option<(String, String)> = db.with(|c| {
            use rusqlite::OptionalExtension;
            c.query_row("SELECT text, model FROM ai_cache WHERE key=?1 AND at>=?2", rusqlite::params![key, now_ms() - CACHE_TTL_MS], |r| Ok((r.get(0)?, r.get(1)?))).optional()
        })?;
        if let Some((text, model)) = hit {
            let _ = db.with(|c| c.execute("INSERT INTO ai_usage(at, provider, model, purpose, cached) VALUES (?1,'cache',?2,?3,1)", rusqlite::params![now_ms(), model, task.purpose]));
            if let Some(m) = monitor {
                m.log("Answer reused from the saved copy: no tokens spent.");
            }
            return Ok(Reply { text, provider: "cache".into(), model, input_tokens: Some(0), output_tokens: Some(0), cached: true, switched: vec![] });
        }
    }

    if let Some(budget) = s.daily_budget
        && tokens_today(db) >= budget
    {
        return Err(format!("Today's AI budget of {budget} tokens is used. It resets at midnight, or raise it in Settings → AI."));
    }

    let list = candidates(state, &s);
    if list.is_empty() {
        return Err(if s.chain.is_empty() {
            "No AI model is connected yet. Open Settings → AI and add a free provider (OpenRouter, Gemini, Groq…) or a local one (Ollama, LM Studio).".into()
        } else {
            "None of the models in your chain can be used: check the keys, or turn off \"Free only\" for paid models.".into()
        });
    }

    let mut switched = Vec::new();
    let now = now_ms();
    for c in &list {
        let resting = state.resting.lock().ok().and_then(|r| r.get(&rest_key(c)).cloned()).filter(|(until, _)| *until > now);
        if let Some((until, why)) = resting {
            switched.push(format!("{} · {} is resting ({why}) until {}", c.provider, c.model, clock(until)));
            continue;
        }
        let p = provider(&c.provider)?;
        if let Some(m) = monitor {
            m.log(format!("Asking {} ({})…", p.name, c.model));
        }
        match call(state, &s, p, &c.model, &task, max_tokens).await {
            Ok(mut reply) => {
                let _ = db.with(|conn| {
                    conn.execute("INSERT INTO ai_usage(at, provider, model, purpose, input_tokens, output_tokens, cached) VALUES (?1,?2,?3,?4,?5,?6,0)", rusqlite::params![now_ms(), reply.provider, reply.model, task.purpose, reply.input_tokens, reply.output_tokens])?;
                    conn.execute("INSERT INTO ai_cache(key, text, model, at) VALUES (?1,?2,?3,?4) ON CONFLICT(key) DO UPDATE SET text=excluded.text, model=excluded.model, at=excluded.at", rusqlite::params![key, reply.text, reply.model, now_ms()])
                });
                if let Some(m) = monitor {
                    m.tokens(reply.input_tokens.unwrap_or(0) + reply.output_tokens.unwrap_or(0));
                }
                reply.switched = switched;
                return Ok(reply);
            }
            Err(e) => {
                let rest = rest_for(e.status, &e.message);
                if let Some((ms, why)) = rest
                    && let Ok(mut r) = state.resting.lock()
                {
                    r.insert(rest_key(c), (now_ms() + ms, why.to_string()));
                }
                let line = format!("{} · {}: {}", p.name, c.model, e.message);
                if let Some(m) = monitor {
                    m.log(format!("Switching model: {line}"));
                }
                switched.push(line);
            }
        }
    }
    Err(format!("No model could answer right now. {}\nAdd another free provider in Settings → AI, or try again in a minute.", switched.join(" · ")))
}

fn clock(ms: i64) -> String {
    use chrono::{Local, TimeZone};
    Local.timestamp_millis_opt(ms).single().map(|d| d.format("%H:%M").to_string()).unwrap_or_default()
}

async fn call(state: &AiState, s: &Settings, p: &Provider, model: &str, task: &AiTask, max_tokens: u32) -> Result<Reply, CallError> {
    let base = base_url(p, s).map_err(|m| CallError { status: Some(400), message: m })?;
    let key = get_key(p.id).unwrap_or_default();
    let net = |e: reqwest::Error| CallError { status: None, message: connection_error(p, &base, e) };
    match p.kind {
        Kind::Anthropic => {
            let res = state
                .http
                .post(format!("{base}/v1/messages"))
                .header("x-api-key", &key)
                .header("anthropic-version", "2023-06-01")
                .json(&json!({ "model": model, "max_tokens": max_tokens, "system": task.system, "messages": [{ "role": "user", "content": task.user }] }))
                .send()
                .await
                .map_err(net)?;
            let status = res.status().as_u16();
            let body: Value = res.json().await.unwrap_or(Value::Null);
            if status >= 400 {
                return Err(CallError { status: Some(status), message: http_error(p, status, &body) });
            }
            let text: String = body.get("content").and_then(Value::as_array).map(|a| a.iter().filter_map(|b| b.get("text").and_then(Value::as_str)).collect::<Vec<_>>().join("")).unwrap_or_default();
            if text.trim().is_empty() {
                return Err(CallError { status: Some(500), message: "empty answer".into() });
            }
            Ok(Reply {
                text,
                provider: p.id.into(),
                model: body.get("model").and_then(Value::as_str).unwrap_or(model).into(),
                input_tokens: body.pointer("/usage/input_tokens").and_then(Value::as_i64),
                output_tokens: body.pointer("/usage/output_tokens").and_then(Value::as_i64),
                cached: false,
                switched: vec![],
            })
        }
        Kind::OpenAiCompatible => {
            let mut req = state.http.post(format!("{base}/chat/completions")).json(&json!({
                "model": model,
                "messages": [{ "role": "system", "content": task.system }, { "role": "user", "content": task.user }],
                "max_tokens": max_tokens,
                "temperature": 0.3
            }));
            if !key.is_empty() {
                req = req.bearer_auth(&key);
            }
            if p.id == "openrouter" {
                req = req.header("X-Title", "Nexart Job Seeker");
            }
            let res = req.send().await.map_err(net)?;
            let status = res.status().as_u16();
            let body: Value = res.json().await.unwrap_or(Value::Null);
            if status >= 400 {
                return Err(CallError { status: Some(status), message: http_error(p, status, &body) });
            }
            // Some routers report a provider error inside a 200 answer.
            if let Some(e) = body.get("error") {
                let code = e.get("code").and_then(Value::as_u64).map(|c| c as u16).unwrap_or(500);
                return Err(CallError { status: Some(code), message: http_error(p, code, &body) });
            }
            let text = body.pointer("/choices/0/message/content").and_then(Value::as_str).unwrap_or_default().to_string();
            if text.trim().is_empty() {
                return Err(CallError { status: Some(500), message: format!("{} returned an empty answer.", p.name) });
            }
            Ok(Reply {
                text: strip_thinking(&text),
                provider: p.id.into(),
                model: body.get("model").and_then(Value::as_str).unwrap_or(model).into(),
                input_tokens: body.pointer("/usage/prompt_tokens").and_then(Value::as_i64),
                output_tokens: body.pointer("/usage/completion_tokens").and_then(Value::as_i64),
                cached: false,
                switched: vec![],
            })
        }
    }
}

/// Reasoning models may put their thinking in <think> tags before the answer.
fn strip_thinking(text: &str) -> String {
    match (text.find("<think>"), text.find("</think>")) {
        (Some(a), Some(b)) if b > a => format!("{}{}", &text[..a], &text[b + 8..]).trim().to_string(),
        _ => text.trim().to_string(),
    }
}

/// Sends a two-word request to check a provider and model. Returns milliseconds.
pub async fn test(state: &AiState, db: &Db, provider_id: &str, model: &str) -> Result<u64, String> {
    let p = provider(provider_id)?;
    if !has_access(p) {
        return Err(format!("Add your {} key first.", p.name));
    }
    let s = load_settings(db);
    let started = Instant::now();
    let task = AiTask { purpose: "test", system: "Reply with the single word OK.".into(), user: "OK?".into(), max_tokens: 16 };
    call(state, &s, p, model, &task, 32).await.map_err(|e| e.message)?;
    Ok(started.elapsed().as_millis() as u64)
}

/// Pulls the first JSON object or array out of a model's answer.
pub fn extract_json(text: &str) -> Option<Value> {
    let t = text.trim().trim_start_matches("```json").trim_start_matches("```").trim_end_matches("```").trim();
    if let Ok(v) = serde_json::from_str(t) {
        return Some(v);
    }
    let start = t.find(['{', '['])?;
    let close = if t.as_bytes()[start] == b'{' { '}' } else { ']' };
    let end = t.rfind(close)?;
    serde_json::from_str(&t[start..=end]).ok()
}

// ---------- plain error messages ----------

fn provider_message(body: &Value) -> String {
    body.pointer("/error/message")
        .or_else(|| body.pointer("/0/error/message"))
        .or_else(|| body.get("message"))
        .or_else(|| body.get("detail"))
        .and_then(Value::as_str)
        .map(|m| format!(" ({})", m.chars().take(180).collect::<String>()))
        .unwrap_or_default()
}

pub fn http_error(p: &Provider, status: u16, body: &Value) -> String {
    let detail = provider_message(body);
    match status {
        401 | 403 => format!("{} refused the key. Check it in Settings → AI.{detail}", p.name),
        402 => format!("{}: the free credit is used up for this model.{detail}", p.name),
        404 => format!("{} does not know this model.{detail}", p.name),
        429 => format!("{} limit reached.{detail}", p.name),
        500..=599 => format!("{} had a problem on its side.{detail}", p.name),
        _ => format!("{} answered with error {status}.{detail}", p.name),
    }
}

fn connection_error(p: &Provider, base: &str, e: reqwest::Error) -> String {
    if p.cost == Cost::Local || p.cost == Cost::SelfHosted {
        format!("Could not reach {} at {base}. Is it running?", p.name)
    } else if e.is_timeout() {
        format!("{} took too long to answer.", p.name)
    } else {
        format!("Could not reach {}. Check the internet connection.", p.name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn free_only_rule() {
        let known: HashSet<String> = ["v/listed".to_string()].into();
        let or = provider("openrouter").unwrap();
        assert!(free_only_allows(or, "openrouter/free", &known));
        assert!(free_only_allows(or, "x/y:free", &known));
        assert!(free_only_allows(or, "v/listed", &known));
        assert!(!free_only_allows(or, "v/paid", &known));
        assert!(free_only_allows(provider("ollama").unwrap(), "llama3", &known));
        assert!(free_only_allows(provider("cerebras").unwrap(), "any", &known));
        assert!(!free_only_allows(provider("openai").unwrap(), "any", &known));
    }

    #[test]
    fn resting_times_follow_the_error() {
        assert_eq!(rest_for(Some(429), "Rate limit exceeded: free-models-per-min").unwrap().0, 65_000);
        assert_eq!(rest_for(Some(429), "You exceeded your current quota").unwrap().0, 6 * 3_600_000);
        assert!(rest_for(Some(402), "").is_some());
        assert!(rest_for(Some(401), "bad key").is_none(), "a wrong key does not rest, it is reported");
        assert!(rest_for(None, "").is_some());
    }

    #[test]
    fn compact_keeps_words_and_cuts_size() {
        let t = compact("a   b\n\n\n\nc  \r\nd", 100);
        assert_eq!(t, "a b\n\nc\nd");
        assert!(compact(&"é".repeat(100), 51).len() <= 51);
    }

    #[test]
    fn json_is_found_in_chatty_answers() {
        assert_eq!(extract_json("Sure! ```json\n{\"a\":1}\n```").unwrap()["a"], 1);
        assert_eq!(extract_json("Here: [1,2] done").unwrap()[1], 2);
        assert!(extract_json("no json").is_none());
        assert_eq!(strip_thinking("<think>hmm</think>Answer"), "Answer");
    }

    #[test]
    fn openrouter_prices_decide_free() {
        let body = json!({ "data": [
            { "id": "a/b:free", "pricing": { "prompt": "0", "completion": "0" } },
            { "id": "a/c", "pricing": { "prompt": "0.1", "completion": "0.1" } },
            { "id": "text-embedding-3" }
        ]});
        let m = parse_compat_models("openrouter", &body);
        assert_eq!(m.len(), 2);
        assert!(m[0].free && !m[1].free);
        assert!(parse_compat_models("groq", &body).iter().all(|m| !m.free));
    }
}
