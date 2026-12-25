//! Nexart Job Seeker: the desktop core. The interface calls these commands;
//! the core owns the database, the network and the mailbox.

// SQLite row tuples are clearer inline than behind type aliases.
#![allow(clippy::type_complexity)]

mod activity;
mod ai;
mod ai_tasks;
mod browser;
mod classify;
mod compliance;
mod db;
mod export;
mod geo;
mod health;
mod mail;
mod normalize;
mod outreach;
mod scheduler;
mod scoring;
mod search;
mod sources;
mod tray;
mod updates;

use base64::Engine;
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager, State};

use activity::Activity;
use db::{Db, now_ms};

/// Everything the commands share.
pub struct AppCore {
    pub db: Db,
    pub ai: ai::AiState,
    pub fetch: sources::fetch::Fetcher,
    pub activity: Arc<Activity>,
    pub browser: browser::BrowserManager,
    pub data_dir: PathBuf,
    /// Sources being collected right now.
    pub running: Mutex<HashSet<String>>,
}

type Core<'a> = State<'a, Arc<AppCore>>;

// ---------- app and profile ----------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AppInfo {
    version: String,
    data_dir: String,
    onboarded: bool,
}

#[tauri::command]
fn app_info(core: Core) -> AppInfo {
    AppInfo { version: env!("CARGO_PKG_VERSION").into(), data_dir: core.data_dir.to_string_lossy().into(), onboarded: core.db.get_setting::<bool>("onboarded").unwrap_or(false) }
}

#[tauri::command]
fn profile_get(core: Core) -> Value {
    core.db.get_setting("profile").unwrap_or(Value::Null)
}

#[tauri::command]
fn profile_save(core: Core, profile: Value) -> Result<(), String> {
    core.db.set_setting("profile", &profile)?;
    scoring::rescore_all(&core.db)?;
    core.db.audit("user", "profile_saved", "");
    Ok(())
}

#[tauri::command]
fn onboarding_get(core: Core) -> Value {
    core.db.get_setting("onboarding").unwrap_or(Value::Null)
}

#[tauri::command]
fn onboarding_save(core: Core, state: Value) -> Result<(), String> {
    core.db.set_setting("onboarding", &state)
}

/// Turns on the recommended sources of the chosen country, spaced out.
#[tauri::command]
fn onboarding_finish(core: Core, country: String, start_now: bool) -> Result<(), String> {
    let now = now_ms();
    for (i, id) in sources::packs::recommended(&country).iter().enumerate() {
        core.db.with(|c| c.execute("UPDATE sources SET enabled=1, next_run=?1 WHERE id=?2", rusqlite::params![if start_now { now + i as i64 * 60_000 } else { now + 86_400_000 }, id]))?;
    }
    core.db.set_setting("onboarded", &true)?;
    core.db.audit("user", "onboarding_done", &country);
    Ok(())
}

#[tauri::command]
fn cv_store(core: Core, name: String, data: String) -> Result<String, String> {
    let ext = std::path::Path::new(&name).extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    if !["pdf", "docx", "txt"].contains(&ext.as_str()) {
        return Err("Use a PDF, Word (.docx) or text file.".into());
    }
    let bytes = base64::engine::general_purpose::STANDARD.decode(data).map_err(|_| "The file could not be read.".to_string())?;
    if bytes.len() > 10 * 1024 * 1024 {
        return Err("The CV is larger than 10 MB. Export a lighter PDF.".into());
    }
    let dir = core.data_dir.join("cv");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let rel = format!("cv/cv.{ext}");
    std::fs::write(core.data_dir.join(&rel), bytes).map_err(|e| e.to_string())?;
    core.db.audit("user", "cv_saved", &name);
    Ok(rel)
}

#[tauri::command]
async fn cv_refine(core: Core<'_>, text: String) -> Result<Value, String> {
    let task = core.activity.start("ai", "Reading your CV", "Optional AI pass on top of the free reader.");
    match ai_tasks::cv_refine(&core, &text, &task).await {
        Ok(v) => {
            task.done("Fields ready for your review.");
            Ok(v)
        }
        Err(e) => {
            task.fail(e.clone());
            Err(e)
        }
    }
}

// ---------- geography ----------

#[tauri::command]
fn geo_areas(country: String) -> Value {
    match country.as_str() {
        "FR" => json!({ "regions": geo::FR_REGIONS, "areas": geo::fr_departements() }),
        _ => json!({ "regions": [], "areas": geo::TN_GOVERNORATES }),
    }
}

/// Delegations (Tunisia) or communes (France) of one area, kept after the first load.
#[tauri::command]
async fn geo_places(core: Core<'_>, country: String, area: String) -> Result<Vec<String>, String> {
    let key = format!("geo:{country}:{area}");
    if let Some(v) = core.db.get_setting::<Vec<String>>(&key)
        && !v.is_empty()
    {
        return Ok(v);
    }
    let list = if country == "TN" {
        sources::osm::delegations(&core.fetch.http, &area).await?
    } else {
        sources::fr::communes(&core.fetch.http, &area).await?.into_iter().map(|c| c.1).collect()
    };
    core.db.set_setting(&key, &list)?;
    Ok(list)
}

// ---------- AI ----------

#[tauri::command]
fn ai_status(core: Core) -> ai::Status {
    ai::status(&core.ai, &core.db)
}

#[tauri::command]
fn ai_save(core: Core, settings: ai::Settings) -> Result<ai::Status, String> {
    ai::save_settings(&core.db, &settings)?;
    Ok(ai::status(&core.ai, &core.db))
}

#[tauri::command]
fn ai_set_key(core: Core, provider: String, key: String) -> Result<ai::Status, String> {
    ai::set_key(&provider, &key)?;
    core.db.audit("user", "ai_key_saved", &provider);
    Ok(ai::status(&core.ai, &core.db))
}

#[tauri::command]
fn ai_forget_key(core: Core, provider: String) -> Result<ai::Status, String> {
    ai::forget_key(&provider)?;
    Ok(ai::status(&core.ai, &core.db))
}

#[tauri::command]
async fn ai_models(core: Core<'_>, provider: String) -> Result<Vec<ai::ModelInfo>, String> {
    ai::list_models(&core.ai, &core.db, &provider).await
}

#[tauri::command]
async fn ai_test(core: Core<'_>, provider: String, model: String) -> Result<u64, String> {
    ai::test(&core.ai, &core.db, &provider, &model).await
}

#[tauri::command]
async fn ai_detect_local(core: Core<'_>) -> Result<Vec<(String, Vec<String>)>, String> {
    Ok(ai::detect_local(&core.ai).await)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UsageRow {
    purpose: String,
    provider: String,
    model: String,
    calls: i64,
    cached: i64,
    tokens: i64,
}

#[tauri::command]
fn ai_usage(core: Core, days: i64) -> Result<Vec<UsageRow>, String> {
    core.db.with(|c| {
        let mut st = c.prepare("SELECT purpose, provider, model, COUNT(*), SUM(cached), COALESCE(SUM(COALESCE(input_tokens,0)+COALESCE(output_tokens,0)),0) FROM ai_usage WHERE at>=?1 GROUP BY purpose, provider, model ORDER BY 6 DESC")?;
        st.query_map([now_ms() - days.max(1) * 86_400_000], |r| Ok(UsageRow { purpose: r.get(0)?, provider: r.get(1)?, model: r.get(2)?, calls: r.get(3)?, cached: r.get(4)?, tokens: r.get(5)? }))?.collect()
    })
}

#[tauri::command]
async fn ai_classify(core: Core<'_>) -> Result<usize, String> {
    let task = core.activity.start("classify", "Classifying companies by sector", "Rules first; AI only for the rest, in batches of 40.");
    match ai_tasks::classify_unknown(&core, &task).await {
        Ok(n) => {
            task.done(format!("{n} companies classified."));
            Ok(n)
        }
        Err(e) => {
            task.fail(e.clone());
            Err(e)
        }
    }
}

#[tauri::command]
async fn ai_suggest(core: Core<'_>, company_id: i64, job_id: Option<i64>, lang: String, fresh: bool) -> Result<Value, String> {
    let task = core.activity.start("ai", "Tailoring your CV and letter", "Advice for one company, from the facts collected.");
    match ai_tasks::suggest(&core, company_id, job_id, &lang, fresh, &task).await {
        Ok(v) => {
            task.done("Suggestions ready.");
            Ok(v)
        }
        Err(e) => {
            task.fail(e.clone());
            Err(e)
        }
    }
}

// ---------- sources ----------

#[tauri::command]
fn sources_list(core: Core) -> Result<Vec<sources::Source>, String> {
    sources::list(&core.db)
}

#[tauri::command]
fn source_update(core: Core, id: String, patch: sources::SourcePatch) -> Result<sources::Source, String> {
    let s = sources::update(&core.db, &id, patch)?;
    core.db.audit("user", "source_changed", &format!("{}: {} · {}", s.name, if s.enabled { "on" } else { "off" }, s.schedule));
    Ok(s)
}

#[tauri::command]
fn source_add(core: Core, source: sources::NewSource) -> Result<sources::Source, String> {
    sources::add(&core.db, source)
}

#[tauri::command]
fn source_remove(core: Core, id: String) -> Result<(), String> {
    sources::remove(&core.db, &id)
}

#[tauri::command]
fn source_set_key(core: Core, id: String, secret: String) -> Result<sources::Source, String> {
    sources::set_key(&id, &secret)?;
    core.db.audit("user", "source_key", &id);
    sources::get(&core.db, &id)
}

#[tauri::command]
fn source_run(core: Core, id: String) -> Result<Option<u64>, String> {
    let s = sources::get(&core.db, &id)?;
    Ok(scheduler::spawn_source(core.inner().clone(), s.id, s.name, "Started by you.".into()))
}

#[tauri::command]
fn source_runs(core: Core, id: Option<String>) -> Result<Vec<sources::RunRow>, String> {
    sources::runs(&core.db, id.as_deref(), 50)
}

#[tauri::command]
fn source_links(core: Core, id: String) -> Result<Vec<(String, String)>, String> {
    let s = sources::get(&core.db, &id)?;
    let t: classify::Targets = core.db.get_setting("profile").unwrap_or_default();
    let place = t.regions.first().and_then(|r| geo::area_name(&t.country, r)).unwrap_or("").to_string();
    let sector = t.target_sectors.first().map(|s| sources::open::sector_query(s)).unwrap_or("").to_string();
    Ok(sources::assisted_links(&s, &t, &place, &sector))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Preview {
    allowed: bool,
    url: String,
    html: String,
    rows: Vec<std::collections::BTreeMap<String, String>>,
}

/// The Scraper Builder's live preview: a safe copy of the page and what the rules read.
#[tauri::command]
async fn scraper_preview(core: Core<'_>, url: String, rules: Option<sources::crawler::Rules>, render: bool) -> Result<Preview, String> {
    let url = normalize::normalize_url(&url).ok_or("Enter a full web address.")?;
    if !core.fetch.allowed(&url).await? {
        return Ok(Preview { allowed: false, url, html: String::new(), rows: vec![] });
    }
    let (html, final_url) = if render {
        (core.browser.render(&url, None).await?, url.clone())
    } else {
        let p = core.fetch.page(&url, None).await?;
        (p.body, p.url)
    };
    let rows = rules.map(|r| sources::crawler::extract(&html, &final_url, &r).into_iter().take(50).collect()).unwrap_or_default();
    Ok(Preview { allowed: true, html: sources::fetch::sanitize_for_preview(&html, &final_url), url: final_url, rows })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Discovered {
    id: i64,
    url: String,
    title: String,
    kind: String,
    country: Option<String>,
    note: Option<String>,
    found_by: String,
    status: String,
    created: i64,
}

#[tauri::command]
fn discovered_list(core: Core) -> Result<Vec<Discovered>, String> {
    core.db.with(|c| {
        let mut st = c.prepare("SELECT id, url, title, kind, country, note, found_by, status, created FROM discovered ORDER BY status='new' DESC, created DESC LIMIT 300")?;
        st.query_map([], |r| Ok(Discovered { id: r.get(0)?, url: r.get(1)?, title: r.get(2)?, kind: r.get(3)?, country: r.get(4)?, note: r.get(5)?, found_by: r.get(6)?, status: r.get(7)?, created: r.get(8)? }))?.collect()
    })
}

#[tauri::command]
fn discovered_set(core: Core, id: i64, status: String) -> Result<(), String> {
    if !["new", "kept", "ignored"].contains(&status.as_str()) {
        return Err("Unknown status.".into());
    }
    core.db.with(|c| c.execute("UPDATE discovered SET status=?1 WHERE id=?2", rusqlite::params![status, id])).map(|_| ())
}

// ---------- data ----------

#[tauri::command]
fn overview(core: Core) -> Result<db::Overview, String> {
    db::overview(&core.db)
}

#[tauri::command]
fn companies_list(core: Core, filter: search::CompanyFilter) -> Result<search::Page<db::Company>, String> {
    search::companies(&core.db, &filter)
}

#[tauri::command]
fn companies_pins(core: Core, filter: search::CompanyFilter) -> Result<Vec<search::Pin>, String> {
    search::pins(&core.db, &filter)
}

#[tauri::command]
fn company_get(core: Core, id: i64) -> Result<search::CompanyDetail, String> {
    search::company(&core.db, id)
}

#[tauri::command]
fn company_update(core: Core, id: i64, patch: search::CompanyPatch) -> Result<(), String> {
    search::update_company(&core.db, id, patch)?;
    scoring::rescore_all(&core.db).map(|_| ())
}

#[tauri::command]
fn companies_set_status(core: Core, ids: Vec<i64>, status: String) -> Result<(), String> {
    for id in ids {
        search::update_company(&core.db, id, search::CompanyPatch { status: Some(status.clone()), notes: None, sector: None })?;
    }
    Ok(())
}

#[tauri::command]
fn jobs_list(core: Core, filter: search::JobFilter) -> Result<search::Page<db::Job>, String> {
    search::jobs(&core.db, &filter)
}

#[tauri::command]
fn job_set_status(core: Core, id: i64, status: String) -> Result<(), String> {
    if !["new", "saved", "applied", "hidden"].contains(&status.as_str()) {
        return Err("Unknown status.".into());
    }
    core.db.with(|c| c.execute("UPDATE jobs SET status=?1 WHERE id=?2", rusqlite::params![status, id])).map(|_| ())
}

#[tauri::command]
fn tenders_list(core: Core, q: String) -> Result<Vec<db::Tender>, String> {
    search::tenders(&core.db, &q, 300)
}

#[tauri::command]
fn signals_list(core: Core, kind: Option<String>) -> Result<Vec<db::Signal>, String> {
    search::signals(&core.db, kind.as_deref(), 300)
}

#[tauri::command]
fn history_list(core: Core) -> Result<Vec<db::HistoryRow>, String> {
    search::history(&core.db, 300)
}

#[tauri::command]
fn search_global(core: Core, q: String) -> Result<Vec<search::Hit>, String> {
    search::global(&core.db, &q)
}

// ---------- outreach ----------

#[tauri::command]
fn campaigns_list(core: Core) -> Result<Vec<outreach::Campaign>, String> {
    outreach::campaigns(&core.db)
}

#[tauri::command]
fn campaign_save(core: Core, campaign: outreach::Campaign) -> Result<i64, String> {
    outreach::save_campaign(&core.db, &campaign)
}

#[tauri::command]
fn campaign_delete(core: Core, id: i64) -> Result<(), String> {
    outreach::delete_campaign(&core.db, id)
}

#[tauri::command]
async fn campaign_draft(core: Core<'_>, campaign_id: i64, company_ids: Vec<i64>, job_ids: Vec<i64>) -> Result<outreach::DraftReport, String> {
    let task = core.activity.start("email", "Preparing your applications", "One personal draft per company. Nothing is sent before you approve it.");
    match outreach::draft(&core.ai, &core.db, campaign_id, company_ids, job_ids, &task).await {
        Ok(r) => {
            task.done(format!("{} drafts ready for review, {} skipped.", r.created, r.skipped.len()));
            Ok(r)
        }
        Err(e) => {
            task.fail(e.clone());
            Err(e)
        }
    }
}

#[tauri::command]
fn messages_list(core: Core, status: Option<String>, campaign_id: Option<i64>) -> Result<Vec<outreach::Message>, String> {
    outreach::messages(&core.db, status.as_deref(), campaign_id, 1000)
}

#[tauri::command]
fn message_update(core: Core, id: i64, subject: String, body: String) -> Result<(), String> {
    outreach::update_message(&core.db, id, &subject, &body)
}

#[tauri::command]
fn messages_set_status(core: Core, ids: Vec<i64>, status: String) -> Result<usize, String> {
    let n = outreach::set_status(&core.db, &ids, &status)?;
    core.db.audit("user", &format!("messages_{status}"), &format!("{n} message(s)"));
    Ok(n)
}

#[tauri::command]
fn sender_get(core: Core) -> outreach::SenderState {
    outreach::sender_state(&core.db)
}

#[tauri::command]
fn sender_save(core: Core, settings: outreach::SendSettings) -> Result<outreach::SenderState, String> {
    let mut old: outreach::SendSettings = core.db.get_setting("sender").unwrap_or_default();
    if settings.enabled && mail::saved().is_none() {
        return Err("Connect your mailbox first (Settings → Email).".into());
    }
    let first = old.first_sent_at;
    old = settings;
    old.first_sent_at = first;
    core.db.set_setting("sender", &old)?;
    core.db.audit("user", if old.enabled { "sending_on" } else { "sending_off" }, &format!("cap {}", old.daily_cap));
    Ok(outreach::sender_state(&core.db))
}

#[tauri::command]
async fn mail_connect(core: Core<'_>, account: mail::Account, password: String) -> Result<(), String> {
    mail::check(&account)?;
    let (a, p) = (account.clone(), password.clone());
    tokio::task::spawn_blocking(move || mail::test(&a, &p)).await.map_err(|e| e.to_string())??;
    mail::save(&account, &password)?;
    core.db.audit("user", "mail_connected", &account.email);
    Ok(())
}

#[tauri::command]
fn mail_disconnect(core: Core) -> Result<(), String> {
    mail::forget()?;
    let mut s: outreach::SendSettings = core.db.get_setting("sender").unwrap_or_default();
    s.enabled = false;
    core.db.set_setting("sender", &s)?;
    core.db.audit("user", "mail_disconnected", "");
    Ok(())
}

#[tauri::command]
async fn mail_check_now(app: AppHandle, core: Core<'_>) -> Result<(), String> {
    scheduler::check_inbox(&app, core.inner()).await;
    Ok(())
}

// ---------- activity ----------

#[tauri::command]
fn activity_list(core: Core) -> Vec<activity::Task> {
    core.activity.list()
}

#[tauri::command]
fn activity_cancel(core: Core, id: Option<u64>) {
    match id {
        Some(id) => core.activity.cancel(id),
        None => core.activity.cancel_all(),
    }
}

#[tauri::command]
fn activity_pause(core: Core, paused: bool) -> bool {
    core.activity.paused.store(paused, Ordering::Relaxed);
    core.db.audit("user", if paused { "automation_paused" } else { "automation_resumed" }, "");
    paused
}

#[tauri::command]
fn activity_state(core: Core) -> bool {
    core.activity.is_paused()
}

#[tauri::command]
fn activity_clear(core: Core) {
    core.activity.clear_finished();
}

// ---------- automation browser ----------

#[tauri::command]
async fn browser_status(core: Core<'_>) -> Result<browser::BrowserStatus, String> {
    Ok(core.browser.status().await)
}

#[tauri::command]
async fn browser_open(core: Core<'_>, url: String, visible: bool) -> Result<(), String> {
    let url = normalize::normalize_url(&url).ok_or("Enter a full web address.")?;
    let task = core.activity.start("browser", &format!("Browser: {url}"), "You asked to open this page in the automation browser.");
    match core.browser.navigate(&url, visible, Some(&task)).await {
        Ok(()) => {
            task.done("Page open.");
            Ok(())
        }
        Err(e) => {
            task.fail(e.clone());
            Err(e)
        }
    }
}

#[tauri::command]
async fn browser_show(core: Core<'_>) -> Result<(), String> {
    core.browser.show().await
}

#[tauri::command]
async fn browser_close(core: Core<'_>) -> Result<(), String> {
    core.browser.close().await;
    Ok(())
}

#[tauri::command]
async fn browser_watch(core: Core<'_>, on: bool) -> Result<(), String> {
    let was = core.browser.watching.swap(on, Ordering::Relaxed);
    if on && !was {
        let core = core.inner().clone();
        tauri::async_runtime::spawn(async move {
            while core.browser.watching.load(Ordering::Relaxed) {
                if core.browser.status().await.running {
                    core.browser.snapshot("Live view").await;
                }
                tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
            }
        });
    }
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Capture {
    url: String,
    items: Vec<normalize::Item>,
    emails: Vec<String>,
    phones: Vec<String>,
}

/// Reads the page open in the automation browser (structured data, emails, phones).
#[tauri::command]
async fn browser_capture(core: Core<'_>) -> Result<Capture, String> {
    let (url, html) = core.browser.current().await?;
    if !core.fetch.allowed(&url).await.unwrap_or(false) {
        return Err("robots.txt of this site asks tools not to read this page. Copy what you need by hand instead.".into());
    }
    let t: classify::Targets = core.db.get_setting("profile").unwrap_or_default();
    let country = if t.country.is_empty() { "TN".to_string() } else { t.country.clone() };
    let items = sources::crawler::ld_items(&sources::crawler::json_ld(&html), &country, &url);
    Ok(Capture { emails: sources::crawler::emails_in(&html), phones: sources::crawler::phones_in(&html, &country), url, items })
}

#[tauri::command]
fn capture_save(core: Core, url: String, items: Vec<normalize::Item>) -> Result<normalize::Tally, String> {
    let p = normalize::Prov { source_id: "import".into(), url: url.clone(), snippet: None, at: now_ms() };
    let t = core.db.tx(|tx| Ok(normalize::save_items(tx, items, &p)))?;
    core.db.audit("user", "capture_saved", &url);
    scoring::rescore_all(&core.db)?;
    Ok(t)
}

// ---------- export and import ----------

#[tauri::command]
fn export_data(core: Core, kind: String, filter: search::CompanyFilter, format: String, path: String) -> Result<usize, String> {
    export::write(&core.db, &kind, &filter, &format, std::path::Path::new(&path))
}

#[tauri::command]
fn import_columns(format: String, text: String) -> Vec<String> {
    export::columns(&format, &text)
}

#[tauri::command]
fn import_data(core: Core, spec: export::ImportSpec) -> Result<normalize::Tally, String> {
    export::import(&core.db, &spec)
}

// ---------- compliance ----------

#[tauri::command]
fn compliance_sources(core: Core) -> Result<Vec<compliance::SourceUse>, String> {
    compliance::source_use(&core.db)
}

#[tauri::command]
fn optouts_list(core: Core) -> Result<Vec<compliance::OptOut>, String> {
    compliance::optouts(&core.db)
}

#[tauri::command]
fn optout_add(core: Core, value: String, reason: String) -> Result<(), String> {
    compliance::add_optout(&core.db, &value, &reason)
}

#[tauri::command]
fn deletion_find(core: Core, subject: String) -> Result<compliance::Found, String> {
    compliance::find_subject(&core.db, &subject)
}

#[tauri::command]
fn deletion_execute(core: Core, subject: String) -> Result<String, String> {
    compliance::execute_deletion(&core.db, &subject)
}

#[tauri::command]
fn deletion_requests(core: Core) -> Result<Vec<compliance::Request>, String> {
    compliance::requests(&core.db)
}

#[tauri::command]
fn personal_export(core: Core, subject: String, path: String) -> Result<(), String> {
    let v = compliance::personal_export(&core.db, &subject)?;
    std::fs::write(&path, serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    core.db.audit("user", "personal_export", &subject);
    Ok(())
}

#[tauri::command]
fn retention_get(core: Core) -> compliance::Retention {
    core.db.get_setting("retention").unwrap_or_default()
}

#[tauri::command]
fn retention_save(core: Core, retention: compliance::Retention) -> Result<(), String> {
    core.db.set_setting("retention", &retention)?;
    core.db.audit("user", "retention_changed", &format!("contacts {} months, companies {} months", retention.contacts_months, retention.companies_months));
    Ok(())
}

#[tauri::command]
fn retention_run(core: Core) -> Result<compliance::RetentionReport, String> {
    compliance::run_retention(&core.db)
}

#[tauri::command]
fn consents_list(core: Core) -> Result<Vec<compliance::Consent>, String> {
    compliance::consents(&core.db)
}

#[tauri::command]
fn consent_record(core: Core, kind: String, granted: bool, text: String) -> Result<(), String> {
    compliance::record_consent(&core.db, &kind, granted, &text)
}

#[tauri::command]
fn audit_list(core: Core) -> Result<Vec<db::AuditRow>, String> {
    search::audit(&core.db, 500)
}

/// Deletes the whole database and the stored CV after the user typed DELETE.
#[tauri::command]
fn delete_everything(core: Core, typed: String) -> Result<(), String> {
    if typed != "DELETE" {
        return Err("Type DELETE to confirm.".into());
    }
    core.db.with(|c| {
        c.execute_batch(
            "DELETE FROM messages; DELETE FROM campaigns; DELETE FROM contacts; DELETE FROM jobs; DELETE FROM tenders; DELETE FROM signals; DELETE FROM evidence; DELETE FROM history; DELETE FROM pages; DELETE FROM discovered; DELETE FROM companies; DELETE FROM runs; DELETE FROM ai_cache; DELETE FROM ai_usage; DELETE FROM settings WHERE key<>'ai';",
        )
    })?;
    let _ = std::fs::remove_dir_all(core.data_dir.join("cv"));
    core.db.audit("user", "everything_deleted", "");
    Ok(())
}

#[tauri::command]
fn reveal_data(app: AppHandle, core: Core) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener().open_path(core.data_dir.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
async fn update_check(app: AppHandle, core: Core<'_>) -> Result<Option<updates::UpdateInfo>, String> {
    let r = updates::check(&app).await;
    updates::record(&core.db, &r);
    r
}

#[tauri::command]
async fn update_install(app: AppHandle, core: Core<'_>) -> Result<(), String> {
    core.db.audit("you", "update", "Installing a new version");
    let r = updates::install(app).await;
    if let Err(e) = &r {
        health::log(&core.db, "update", "The update was not installed", e);
    }
    r
}

#[tauri::command]
fn update_auto_get(core: Core) -> bool {
    updates::auto_enabled(&core)
}

#[tauri::command]
fn update_auto_set(core: Core, on: bool) -> Result<(), String> {
    core.db.set_setting("updates.auto", &on)
}

#[tauri::command]
async fn health_report(core: Core<'_>) -> Result<health::Report, String> {
    Ok(health::report(&core).await)
}

/// Errors seen by the interface (a screen that failed, an unhandled rejection).
#[tauri::command]
fn error_log(core: Core, area: String, message: String, detail: String) {
    health::log(&core.db, &area, &message, &detail);
}

#[tauri::command]
fn errors_clear(core: Core) -> Result<(), String> {
    health::clear(&core.db)
}

#[tauri::command]
fn health_dismiss_session(core: Core) -> Result<(), String> {
    core.db.set_setting::<Option<String>>("health.lastSession", &None)
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            health::install_panic_hook(&dir);
            let db = Db::open(&dir.join("jobseeker.db"))?;
            health::on_start(&db, &dir);
            sources::seed(&db)?;
            let core = Arc::new(AppCore {
                db,
                ai: ai::AiState::new(),
                fetch: sources::fetch::Fetcher::new(),
                activity: Arc::new(Activity::new()),
                browser: browser::BrowserManager::new(),
                data_dir: dir.clone(),
                running: Mutex::new(HashSet::new()),
            });
            core.activity.attach(app.handle().clone());
            core.browser.attach(app.handle().clone(), dir.join("browser-profile"));
            app.manage(core.clone());
            app.manage(tray::TrayState::default());
            tray::build(app.handle())?;
            updates::start(app.handle().clone(), core.clone());
            health::start(app.handle().clone(), core.clone());
            scheduler::start(app.handle().clone(), core);
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event
                && window.app_handle().state::<tray::TrayState>().keep.load(Ordering::Relaxed)
            {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            app_info, profile_get, profile_save, onboarding_get, onboarding_save, onboarding_finish, cv_store, cv_refine,
            geo_areas, geo_places,
            ai_status, ai_save, ai_set_key, ai_forget_key, ai_models, ai_test, ai_detect_local, ai_usage, ai_classify, ai_suggest,
            sources_list, source_update, source_add, source_remove, source_set_key, source_run, source_runs, source_links, scraper_preview, discovered_list, discovered_set,
            overview, companies_list, companies_pins, company_get, company_update, companies_set_status, jobs_list, job_set_status, tenders_list, signals_list, history_list, search_global,
            campaigns_list, campaign_save, campaign_delete, campaign_draft, messages_list, message_update, messages_set_status, sender_get, sender_save, mail_connect, mail_disconnect, mail_check_now,
            activity_list, activity_cancel, activity_pause, activity_state, activity_clear,
            browser_status, browser_open, browser_show, browser_close, browser_watch, browser_capture, capture_save,
            export_data, import_columns, import_data,
            compliance_sources, optouts_list, optout_add, deletion_find, deletion_execute, deletion_requests, personal_export, retention_get, retention_save, retention_run, consents_list, consent_record, audit_list, delete_everything, reveal_data,
            update_check, update_install, update_auto_get, update_auto_set,
            health_report, error_log, errors_clear, health_dismiss_session,
            tray::tray_set,
        ])
        .build(tauri::generate_context!())
        .expect("error while running Nexart Job Seeker")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event
                && let Ok(dir) = app.path().app_data_dir()
            {
                health::on_clean_exit(&dir);
            }
        });
}
