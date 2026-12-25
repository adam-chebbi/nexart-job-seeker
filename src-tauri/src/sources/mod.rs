//! Data acquisition: API connectors, web crawlers, document parsers and
//! manual imports, all saving through the normalization engine.

pub mod crawler;
pub mod fetch;
pub mod fr;
pub mod open;
pub mod osm;
pub mod packs;
pub mod web;

use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Mutex;

use crate::activity::TaskHandle;
use crate::classify::Targets;
use crate::db::{Db, now_ms};
use crate::normalize::{self, Item, Prov, Tally};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    pub id: String,
    pub pack: String,
    pub kind: String,
    pub name: String,
    pub description: String,
    pub url: String,
    pub config: Value,
    pub enabled: bool,
    pub schedule: String,
    pub permission: String,
    pub license: String,
    pub collects: Vec<String>,
    pub needs_key: bool,
    pub has_key: bool,
    pub retention_days: Option<i64>,
    pub builtin: bool,
    pub last_run: Option<i64>,
    pub next_run: Option<i64>,
    pub last_status: String,
    pub last_note: String,
}

const COLS: &str = "id, pack, kind, name, description, url, config, enabled, schedule, permission, license, collects, needs_key, retention_days, builtin, last_run, next_run, last_status, last_note";

fn row(r: &rusqlite::Row) -> rusqlite::Result<Source> {
    let id: String = r.get(0)?;
    let needs_key = r.get::<_, i64>(12)? != 0;
    let kind: String = r.get(2)?;
    Ok(Source {
        // Web search takes an optional key (Brave), so it is looked up too.
        has_key: (needs_key || kind == "web-search") && key(&id).is_some(),
        id,
        pack: r.get(1)?,
        kind: r.get(2)?,
        name: r.get(3)?,
        description: r.get(4)?,
        url: r.get(5)?,
        config: serde_json::from_str(&r.get::<_, String>(6)?).unwrap_or(Value::Null),
        enabled: r.get::<_, i64>(7)? != 0,
        schedule: r.get(8)?,
        permission: r.get(9)?,
        license: r.get(10)?,
        collects: serde_json::from_str(&r.get::<_, String>(11)?).unwrap_or_default(),
        needs_key,
        retention_days: r.get(13)?,
        builtin: r.get::<_, i64>(14)? != 0,
        last_run: r.get(15)?,
        next_run: r.get(16)?,
        last_status: r.get(17)?,
        last_note: r.get(18)?,
    })
}

/// Adds the pack sources that are not in the database yet. User changes are kept.
pub fn seed(db: &Db) -> Result<(), String> {
    db.with(|c| {
        for d in packs::DEFS {
            c.execute(
                "INSERT INTO sources(id, pack, kind, name, description, url, config, schedule, permission, license, collects, needs_key, retention_days, builtin) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,1)
                 ON CONFLICT(id) DO UPDATE SET name=excluded.name, description=excluded.description, permission=excluded.permission, license=excluded.license, collects=excluded.collects, needs_key=excluded.needs_key, retention_days=excluded.retention_days, config=CASE WHEN sources.kind='assisted' THEN excluded.config ELSE sources.config END",
                params![d.id, d.pack, d.kind, d.name, d.description, d.url, (d.config)().to_string(), d.schedule, d.permission, d.license, serde_json::to_string(d.collects).unwrap_or_default(), d.needs_key as i64, d.retention_days],
            )?;
        }
        Ok(())
    })
}

pub fn list(db: &Db) -> Result<Vec<Source>, String> {
    db.with(|c| {
        let mut st = c.prepare(&format!("SELECT {COLS} FROM sources ORDER BY builtin DESC, pack, name"))?;
        st.query_map([], row)?.collect()
    })
}

pub fn get(db: &Db, id: &str) -> Result<Source, String> {
    db.with(|c| c.query_row(&format!("SELECT {COLS} FROM sources WHERE id=?1"), [id], row)).map_err(|_| format!("Unknown source: {id}"))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourcePatch {
    pub enabled: Option<bool>,
    pub schedule: Option<String>,
    pub config: Option<Value>,
    pub name: Option<String>,
    pub url: Option<String>,
}

pub fn update(db: &Db, id: &str, p: SourcePatch) -> Result<Source, String> {
    if let Some(s) = &p.schedule
        && !["off", "daily", "weekly", "monthly"].contains(&s.as_str())
    {
        return Err("Schedule must be off, daily, weekly or monthly.".into());
    }
    db.with(|c| {
        if let Some(e) = p.enabled {
            c.execute("UPDATE sources SET enabled=?1 WHERE id=?2", params![e as i64, id])?;
        }
        if let Some(s) = &p.schedule {
            c.execute("UPDATE sources SET schedule=?1, next_run=?2 WHERE id=?3", params![s, next_run(s, now_ms()), id])?;
        }
        if let Some(cfg) = &p.config {
            c.execute("UPDATE sources SET config=?1 WHERE id=?2", params![cfg.to_string(), id])?;
        }
        if let Some(n) = &p.name {
            c.execute("UPDATE sources SET name=?1 WHERE id=?2 AND builtin=0", params![n, id])?;
        }
        if let Some(u) = &p.url {
            c.execute("UPDATE sources SET url=?1 WHERE id=?2 AND builtin=0", params![u, id])?;
        }
        Ok(())
    })?;
    get(db, id)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewSource {
    pub name: String,
    pub kind: String,
    pub url: String,
    pub pack: String,
    pub config: Value,
}

/// A source the user adds: a website (crawler), a feed (rss) or a CKAN portal.
pub fn add(db: &Db, s: NewSource) -> Result<Source, String> {
    if !["crawler", "rss", "ckan"].contains(&s.kind.as_str()) {
        return Err("You can add a website, a news feed or an open-data portal.".into());
    }
    let url = normalize::normalize_url(&s.url).ok_or("Enter a full web address, like https://example.com.")?;
    let id = format!("user-{}", &format!("{:x}", now_ms())[4..]);
    let (permission, license) = match s.kind.as_str() {
        "ckan" => ("open-license", "Per dataset"),
        _ => ("robots", "Public pages; check the site's terms"),
    };
    let mut config = s.config;
    if s.kind == "crawler" && config.get("startUrls").is_none() {
        config["startUrls"] = serde_json::json!([url]);
    }
    if s.kind == "rss" && config.get("sites").is_none() {
        config["sites"] = serde_json::json!([url]);
    }
    if s.kind == "ckan" && config.get("baseUrl").is_none() {
        config["baseUrl"] = serde_json::json!(url.trim_end_matches('/'));
    }
    db.with(|c| {
        c.execute(
            "INSERT INTO sources(id, pack, kind, name, description, url, config, enabled, schedule, permission, license, collects, builtin) VALUES (?1,?2,?3,?4,'',?5,?6,0,'off',?7,?8,'[]',0)",
            params![id, s.pack, s.kind, s.name.trim(), url, config.to_string(), permission, license],
        )
    })?;
    db.audit("user", "source_added", &format!("{} ({})", s.name, url));
    get(db, &id)
}

pub fn remove(db: &Db, id: &str) -> Result<(), String> {
    let n = db.with(|c| c.execute("DELETE FROM sources WHERE id=?1 AND builtin=0", [id]))?;
    if n == 0 {
        return Err("Built-in sources can be turned off but not removed.".into());
    }
    db.audit("user", "source_removed", id);
    Ok(())
}

pub fn next_run(schedule: &str, from: i64) -> Option<i64> {
    let day = 86_400_000;
    match schedule {
        "daily" => Some(from + day),
        "weekly" => Some(from + 7 * day),
        "monthly" => Some(from + 30 * day),
        _ => None,
    }
}

// ---------- keys for sources (vault) ----------

fn vault(id: &str) -> Option<keyring::Entry> {
    keyring::Entry::new(crate::ai::VAULT_SERVICE, &format!("source-{id}")).ok()
}

pub fn key(id: &str) -> Option<String> {
    vault(id)?.get_password().ok()
}

pub fn set_key(id: &str, secret: &str) -> Result<(), String> {
    let v = vault(id).ok_or("The system vault is not available.")?;
    if secret.trim().is_empty() {
        return match v.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(e.to_string()),
        };
    }
    v.set_password(secret.trim()).map_err(|e| format!("The system vault refused the key: {e}"))
}

// ---------- running ----------

/// What a connector needs while it runs.
pub struct Ctx<'a> {
    pub db: &'a Db,
    pub fetch: &'a fetch::Fetcher,
    pub task: &'a TaskHandle,
    pub targets: &'a Targets,
    pub source: &'a Source,
    pub browser: Option<&'a crate::browser::BrowserManager>,
    tally: Mutex<Tally>,
    pub errors: Mutex<Vec<String>>,
}

impl<'a> Ctx<'a> {
    pub fn max_items(&self) -> usize {
        self.source.config.get("maxItems").and_then(Value::as_u64).unwrap_or(300) as usize
    }

    /// Saves a batch through the normalization engine, in one transaction.
    pub fn save(&self, items: Vec<Item>, url: &str) -> Result<Tally, String> {
        if items.is_empty() {
            return Ok(Tally::default());
        }
        let p = Prov { source_id: self.source.id.clone(), url: url.to_string(), snippet: None, at: now_ms() };
        let t = self.db.tx(|tx| Ok(normalize::save_items(tx, items, &p)))?;
        if let Ok(mut all) = self.tally.lock() {
            all.found += t.found;
            all.created += t.created;
            all.updated += t.updated;
        }
        Ok(t)
    }

    pub fn total(&self) -> Tally {
        self.tally.lock().map(|t| *t).unwrap_or_default()
    }

    pub fn error(&self, e: impl Into<String>) {
        let e = e.into();
        self.task.log(format!("⚠ {e}"));
        if let Ok(mut v) = self.errors.lock() {
            v.push(e);
        }
    }
}

/// Runs one source from start to end, with its run record and activity task.
pub async fn run(state: &crate::AppCore, id: &str, task: TaskHandle) -> Result<Tally, String> {
    let source = get(&state.db, id)?;
    let targets: Targets = state.db.get_setting("profile").unwrap_or_default();
    let started = now_ms();
    let run_id = state.db.with(|c| {
        c.execute("INSERT INTO runs(source_id, started) VALUES (?1, ?2)", params![id, started])?;
        Ok(c.last_insert_rowid())
    })?;
    state.db.audit("system", "collect_start", &source.name);
    let ctx = Ctx { db: &state.db, fetch: &state.fetch, task: &task, targets: &targets, source: &source, browser: Some(&state.browser), tally: Mutex::new(Tally::default()), errors: Mutex::new(vec![]) };
    let result = match source.kind.as_str() {
        "recherche-entreprises" => fr::recherche_entreprises(&ctx).await,
        "france-travail" => fr::france_travail(&ctx).await,
        "boamp" => fr::boamp(&ctx).await,
        "bodacc" => fr::bodacc(&ctx).await,
        "wikidata" => web::wikidata(&ctx).await,
        "gdelt" => web::gdelt(&ctx).await,
        "web-search" => web::web_search(&ctx).await,
        "annuaire-administration" => fr::annuaire_administration(&ctx).await,
        "osm" => osm::collect(&ctx).await,
        "places" => open::google_places(&ctx).await,
        "rss" => open::rss(&ctx).await,
        "ckan" => open::ckan(&ctx).await,
        "udata" => open::udata(&ctx).await,
        "crawler" => crawler::run_rules(&ctx).await,
        "web-enrich" => crawler::enrich_websites(&ctx).await,
        "monitor" => crawler::watch_pages(&ctx).await,
        "assisted" => Err("This source is assisted: open its searches from the Source Manager. The app does not read these sites by itself.".into()),
        "import" => Err("Imports run from the Import button.".into()),
        other => Err(format!("No connector for {other}.")),
    };
    let tally = ctx.total();
    let errors = ctx.errors.lock().map(|e| e.len()).unwrap_or(0);
    let (status, note) = match &result {
        Ok(()) if task.stopped() => ("cancelled".to_string(), "Stopped by you.".to_string()),
        Ok(()) => ("ok".into(), format!("{} found, {} new, {} updated", tally.found, tally.created, tally.updated)),
        Err(e) => ("error".into(), e.clone()),
    };
    let finished = now_ms();
    state.db.with(|c| {
        c.execute("UPDATE runs SET finished=?1, status=?2, found=?3, created=?4, updated=?5, errors=?6, note=?7 WHERE id=?8", params![finished, status, tally.found as i64, tally.created as i64, tally.updated as i64, errors as i64, note, run_id])?;
        c.execute("UPDATE sources SET last_run=?1, last_status=?2, last_note=?3, next_run=?4 WHERE id=?5", params![finished, status, note, next_run(&source.schedule, finished), id])?;
        Ok(())
    })?;
    state.db.audit("system", "collect_end", &format!("{}: {note}", source.name));
    if tally.created + tally.updated > 0 {
        crate::scoring::rescore_all(&state.db)?;
    }
    match result {
        Ok(()) => {
            task.done(note);
            Ok(tally)
        }
        Err(e) => {
            task.fail(e.clone());
            Err(e)
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunRow {
    pub id: i64,
    pub source_id: String,
    pub started: i64,
    pub finished: Option<i64>,
    pub status: String,
    pub found: i64,
    pub created: i64,
    pub updated: i64,
    pub errors: i64,
    pub note: String,
}

pub fn runs(db: &Db, source: Option<&str>, limit: i64) -> Result<Vec<RunRow>, String> {
    db.with(|c| {
        let mut st = c.prepare("SELECT id, source_id, started, finished, status, found, created, updated, errors, note FROM runs WHERE (?1 IS NULL OR source_id=?1) ORDER BY started DESC LIMIT ?2")?;
        st.query_map(params![source, limit], |r| {
            Ok(RunRow { id: r.get(0)?, source_id: r.get(1)?, started: r.get(2)?, finished: r.get(3)?, status: r.get(4)?, found: r.get(5)?, created: r.get(6)?, updated: r.get(7)?, errors: r.get(8)?, note: r.get(9)? })
        })?
        .collect()
    })
}

/// The assisted searches of a source, filled from the profile.
pub fn assisted_links(source: &Source, targets: &Targets, place: &str, sector: &str) -> Vec<(String, String)> {
    let role = targets.target_roles.first().cloned().unwrap_or_default();
    let enc = |s: &str| url::form_urlencoded::byte_serialize(s.as_bytes()).collect::<String>();
    source
        .config
        .get("links")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|l| {
                    let name = l.get(0)?.as_str()?;
                    let tpl = l.get(1)?.as_str()?;
                    Some((name.to_string(), tpl.replace("{role}", &enc(&role)).replace("{place}", &enc(place)).replace("{sector}", &enc(sector))))
                })
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packs_seed_and_keep_user_choices() {
        let db = Db::memory().unwrap();
        seed(&db).unwrap();
        let all = list(&db).unwrap();
        assert!(all.iter().any(|s| s.pack == "TN") && all.iter().any(|s| s.pack == "FR"));
        assert!(all.iter().all(|s| !s.enabled), "nothing runs before the user chooses");
        update(&db, "tn-osm", SourcePatch { enabled: Some(true), schedule: Some("daily".into()), config: None, name: None, url: None }).unwrap();
        seed(&db).unwrap();
        let s = get(&db, "tn-osm").unwrap();
        assert!(s.enabled && s.schedule == "daily", "seeding again keeps the user's choices");
        assert!(remove(&db, "tn-osm").is_err());
        for id in packs::recommended("FR").iter().chain(packs::recommended("TN")) {
            assert!(get(&db, id).is_ok(), "{id}");
        }
    }

    #[test]
    fn assisted_links_are_filled() {
        let db = Db::memory().unwrap();
        seed(&db).unwrap();
        let s = get(&db, "fr-assisted").unwrap();
        let t = Targets { target_roles: vec!["Data analyst".into()], ..Default::default() };
        let links = assisted_links(&s, &t, "Lyon", "informatique");
        assert!(links[0].1.contains("keywords=Data+analyst") && links[0].1.contains("location=Lyon"));
    }
}
