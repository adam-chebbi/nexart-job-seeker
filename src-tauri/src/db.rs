//! The local database. Everything the app collects lives here, on this
//! computer, in one SQLite file (WAL mode, FTS5 search).
//!
//! Tables: companies, contacts, jobs, tenders, signals (news and
//! announcements), evidence (provenance of every field), history (every
//! change detected), sources and runs, outreach (campaigns and messages),
//! compliance (opt-outs, consents, deletion requests, audit), AI usage.

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;
use std::sync::Mutex;

pub struct Db {
    conn: Mutex<Connection>,
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

const SCHEMA_VERSION: i64 = 1;

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);

CREATE TABLE IF NOT EXISTS sources (
  id TEXT PRIMARY KEY,
  pack TEXT NOT NULL,
  kind TEXT NOT NULL,
  name TEXT NOT NULL,
  description TEXT NOT NULL DEFAULT '',
  url TEXT NOT NULL DEFAULT '',
  config TEXT NOT NULL DEFAULT '{}',
  enabled INTEGER NOT NULL DEFAULT 0,
  schedule TEXT NOT NULL DEFAULT 'off',
  permission TEXT NOT NULL DEFAULT 'review',
  license TEXT NOT NULL DEFAULT '',
  collects TEXT NOT NULL DEFAULT '[]',
  needs_key INTEGER NOT NULL DEFAULT 0,
  retention_days INTEGER,
  builtin INTEGER NOT NULL DEFAULT 0,
  last_run INTEGER,
  next_run INTEGER,
  last_status TEXT NOT NULL DEFAULT '',
  last_note TEXT NOT NULL DEFAULT ''
);

CREATE TABLE IF NOT EXISTS runs (
  id INTEGER PRIMARY KEY,
  source_id TEXT NOT NULL,
  started INTEGER NOT NULL,
  finished INTEGER,
  status TEXT NOT NULL DEFAULT 'running',
  found INTEGER NOT NULL DEFAULT 0,
  created INTEGER NOT NULL DEFAULT 0,
  updated INTEGER NOT NULL DEFAULT 0,
  errors INTEGER NOT NULL DEFAULT 0,
  note TEXT NOT NULL DEFAULT ''
);
CREATE INDEX IF NOT EXISTS runs_source ON runs(source_id, started DESC);

CREATE TABLE IF NOT EXISTS companies (
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL,
  norm_name TEXT NOT NULL,
  legal_id TEXT,
  legal_id_kind TEXT,
  sector TEXT,
  sector_code TEXT,
  size TEXT,
  activity TEXT,
  kind TEXT NOT NULL DEFAULT 'company',
  country TEXT NOT NULL,
  region TEXT,
  governorate TEXT,
  delegation TEXT,
  city TEXT,
  address TEXT,
  postcode TEXT,
  lat REAL,
  lon REAL,
  website TEXT,
  domain TEXT,
  phone TEXT,
  email TEXT,
  linkedin TEXT,
  description TEXT,
  hiring INTEGER NOT NULL DEFAULT 0,
  careers_url TEXT,
  score INTEGER NOT NULL DEFAULT 0,
  status TEXT NOT NULL DEFAULT 'new',
  opted_out INTEGER NOT NULL DEFAULT 0,
  notes TEXT NOT NULL DEFAULT '',
  enriched_at INTEGER,
  classified_by TEXT,
  created INTEGER NOT NULL,
  updated INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS companies_legal ON companies(legal_id);
CREATE INDEX IF NOT EXISTS companies_domain ON companies(domain);
CREATE INDEX IF NOT EXISTS companies_phone ON companies(phone);
CREATE INDEX IF NOT EXISTS companies_norm ON companies(norm_name);
CREATE INDEX IF NOT EXISTS companies_geo ON companies(country, governorate, delegation);
CREATE INDEX IF NOT EXISTS companies_sector ON companies(sector);
CREATE INDEX IF NOT EXISTS companies_score ON companies(score DESC);

CREATE VIRTUAL TABLE IF NOT EXISTS companies_fts USING fts5(
  name, sector, activity, city, description, content='companies', content_rowid='id', tokenize='unicode61 remove_diacritics 2'
);
CREATE TRIGGER IF NOT EXISTS companies_ai AFTER INSERT ON companies BEGIN
  INSERT INTO companies_fts(rowid, name, sector, activity, city, description) VALUES (new.id, new.name, new.sector, new.activity, new.city, new.description);
END;
CREATE TRIGGER IF NOT EXISTS companies_ad AFTER DELETE ON companies BEGIN
  INSERT INTO companies_fts(companies_fts, rowid, name, sector, activity, city, description) VALUES ('delete', old.id, old.name, old.sector, old.activity, old.city, old.description);
END;
CREATE TRIGGER IF NOT EXISTS companies_au AFTER UPDATE ON companies BEGIN
  INSERT INTO companies_fts(companies_fts, rowid, name, sector, activity, city, description) VALUES ('delete', old.id, old.name, old.sector, old.activity, old.city, old.description);
  INSERT INTO companies_fts(rowid, name, sector, activity, city, description) VALUES (new.id, new.name, new.sector, new.activity, new.city, new.description);
END;

CREATE TABLE IF NOT EXISTS contacts (
  id INTEGER PRIMARY KEY,
  company_id INTEGER REFERENCES companies(id) ON DELETE CASCADE,
  name TEXT NOT NULL DEFAULT '',
  role TEXT NOT NULL DEFAULT '',
  role_kind TEXT NOT NULL DEFAULT 'other',
  email TEXT,
  email_kind TEXT,
  phone TEXT,
  linkedin TEXT,
  opted_out INTEGER NOT NULL DEFAULT 0,
  created INTEGER NOT NULL,
  updated INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS contacts_company ON contacts(company_id);
CREATE INDEX IF NOT EXISTS contacts_email ON contacts(email);

CREATE TABLE IF NOT EXISTS jobs (
  id INTEGER PRIMARY KEY,
  company_id INTEGER REFERENCES companies(id) ON DELETE SET NULL,
  company_name TEXT NOT NULL DEFAULT '',
  title TEXT NOT NULL,
  location TEXT,
  country TEXT,
  region TEXT,
  contract TEXT,
  remote TEXT,
  url TEXT,
  posted_at INTEGER,
  description TEXT,
  salary TEXT,
  contact_email TEXT,
  source_id TEXT NOT NULL,
  external_id TEXT,
  match_score INTEGER NOT NULL DEFAULT 0,
  status TEXT NOT NULL DEFAULT 'new',
  created INTEGER NOT NULL,
  UNIQUE(source_id, external_id)
);
CREATE INDEX IF NOT EXISTS jobs_company ON jobs(company_id);
CREATE INDEX IF NOT EXISTS jobs_posted ON jobs(posted_at DESC);
CREATE VIRTUAL TABLE IF NOT EXISTS jobs_fts USING fts5(
  title, company_name, location, description, content='jobs', content_rowid='id', tokenize='unicode61 remove_diacritics 2'
);
CREATE TRIGGER IF NOT EXISTS jobs_ai AFTER INSERT ON jobs BEGIN
  INSERT INTO jobs_fts(rowid, title, company_name, location, description) VALUES (new.id, new.title, new.company_name, new.location, new.description);
END;
CREATE TRIGGER IF NOT EXISTS jobs_ad AFTER DELETE ON jobs BEGIN
  INSERT INTO jobs_fts(jobs_fts, rowid, title, company_name, location, description) VALUES ('delete', old.id, old.title, old.company_name, old.location, old.description);
END;
CREATE TRIGGER IF NOT EXISTS jobs_au AFTER UPDATE ON jobs BEGIN
  INSERT INTO jobs_fts(jobs_fts, rowid, title, company_name, location, description) VALUES ('delete', old.id, old.title, old.company_name, old.location, old.description);
  INSERT INTO jobs_fts(rowid, title, company_name, location, description) VALUES (new.id, new.title, new.company_name, new.location, new.description);
END;

CREATE TABLE IF NOT EXISTS tenders (
  id INTEGER PRIMARY KEY,
  buyer TEXT NOT NULL DEFAULT '',
  title TEXT NOT NULL,
  reference TEXT,
  deadline INTEGER,
  url TEXT,
  country TEXT,
  region TEXT,
  category TEXT,
  amount TEXT,
  published_at INTEGER,
  source_id TEXT NOT NULL,
  external_id TEXT,
  created INTEGER NOT NULL,
  UNIQUE(source_id, external_id)
);

CREATE TABLE IF NOT EXISTS signals (
  id INTEGER PRIMARY KEY,
  title TEXT NOT NULL,
  url TEXT NOT NULL UNIQUE,
  summary TEXT,
  kind TEXT NOT NULL DEFAULT 'news',
  published_at INTEGER,
  country TEXT,
  company_id INTEGER REFERENCES companies(id) ON DELETE SET NULL,
  source_id TEXT NOT NULL,
  created INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS signals_company ON signals(company_id);

CREATE TABLE IF NOT EXISTS evidence (
  id INTEGER PRIMARY KEY,
  entity TEXT NOT NULL,
  entity_id INTEGER NOT NULL,
  field TEXT NOT NULL,
  value TEXT NOT NULL,
  source_id TEXT NOT NULL,
  url TEXT NOT NULL DEFAULT '',
  extracted_at INTEGER NOT NULL,
  snippet TEXT,
  UNIQUE(entity, entity_id, field, value, source_id)
);
CREATE INDEX IF NOT EXISTS evidence_entity ON evidence(entity, entity_id);

CREATE TABLE IF NOT EXISTS history (
  id INTEGER PRIMARY KEY,
  entity TEXT NOT NULL,
  entity_id INTEGER NOT NULL,
  field TEXT NOT NULL,
  old TEXT,
  new TEXT,
  at INTEGER NOT NULL,
  source_id TEXT NOT NULL DEFAULT ''
);
CREATE INDEX IF NOT EXISTS history_entity ON history(entity, entity_id);
CREATE INDEX IF NOT EXISTS history_at ON history(at DESC);

CREATE TABLE IF NOT EXISTS pages (
  url TEXT PRIMARY KEY,
  source_id TEXT NOT NULL,
  hash TEXT NOT NULL,
  title TEXT,
  excerpt TEXT,
  fetched_at INTEGER NOT NULL,
  changed_at INTEGER
);

CREATE TABLE IF NOT EXISTS discovered (
  id INTEGER PRIMARY KEY,
  url TEXT NOT NULL UNIQUE,
  title TEXT NOT NULL,
  kind TEXT NOT NULL,
  country TEXT,
  note TEXT,
  found_by TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'new',
  created INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS campaigns (
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL,
  lang TEXT NOT NULL DEFAULT 'fr',
  subject TEXT NOT NULL,
  body TEXT NOT NULL,
  followup_days INTEGER NOT NULL DEFAULT 7,
  followup_body TEXT NOT NULL DEFAULT '',
  attach_cv INTEGER NOT NULL DEFAULT 1,
  personalize TEXT NOT NULL DEFAULT 'rules',
  status TEXT NOT NULL DEFAULT 'draft',
  created INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS messages (
  id INTEGER PRIMARY KEY,
  campaign_id INTEGER REFERENCES campaigns(id) ON DELETE CASCADE,
  company_id INTEGER REFERENCES companies(id) ON DELETE SET NULL,
  contact_id INTEGER REFERENCES contacts(id) ON DELETE SET NULL,
  job_id INTEGER REFERENCES jobs(id) ON DELETE SET NULL,
  parent_id INTEGER REFERENCES messages(id) ON DELETE SET NULL,
  to_email TEXT NOT NULL,
  to_name TEXT NOT NULL DEFAULT '',
  subject TEXT NOT NULL,
  body TEXT NOT NULL,
  kind TEXT NOT NULL DEFAULT 'first',
  status TEXT NOT NULL DEFAULT 'draft',
  reason TEXT NOT NULL DEFAULT '',
  scheduled_at INTEGER,
  sent_at INTEGER,
  replied_at INTEGER,
  attempts INTEGER NOT NULL DEFAULT 0,
  error TEXT,
  message_id TEXT,
  created INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS messages_status ON messages(status, scheduled_at);
CREATE INDEX IF NOT EXISTS messages_to ON messages(to_email);

CREATE TABLE IF NOT EXISTS optouts (value TEXT PRIMARY KEY, kind TEXT NOT NULL, at INTEGER NOT NULL, reason TEXT NOT NULL DEFAULT '');
CREATE TABLE IF NOT EXISTS consents (id INTEGER PRIMARY KEY, at INTEGER NOT NULL, kind TEXT NOT NULL, granted INTEGER NOT NULL, text TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS deletion_requests (id INTEGER PRIMARY KEY, at INTEGER NOT NULL, subject TEXT NOT NULL, status TEXT NOT NULL DEFAULT 'open', done_at INTEGER, result TEXT NOT NULL DEFAULT '');
CREATE TABLE IF NOT EXISTS audit (id INTEGER PRIMARY KEY, at INTEGER NOT NULL, actor TEXT NOT NULL, action TEXT NOT NULL, detail TEXT NOT NULL DEFAULT '');
CREATE INDEX IF NOT EXISTS audit_at ON audit(at DESC);

CREATE TABLE IF NOT EXISTS ai_usage (id INTEGER PRIMARY KEY, at INTEGER NOT NULL, provider TEXT NOT NULL, model TEXT NOT NULL, purpose TEXT NOT NULL, input_tokens INTEGER, output_tokens INTEGER, cached INTEGER NOT NULL DEFAULT 0);
CREATE TABLE IF NOT EXISTS app_errors (id INTEGER PRIMARY KEY, at INTEGER NOT NULL, area TEXT NOT NULL, message TEXT NOT NULL, detail TEXT NOT NULL DEFAULT '', version TEXT NOT NULL DEFAULT '');
CREATE INDEX IF NOT EXISTS app_errors_at ON app_errors(at DESC);
CREATE TABLE IF NOT EXISTS ai_cache (key TEXT PRIMARY KEY, text TEXT NOT NULL, model TEXT NOT NULL, at INTEGER NOT NULL);
"#;

impl Db {
    pub fn open(path: &Path) -> Result<Self, String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(err)?;
        }
        let conn = Connection::open(path).map_err(err)?;
        Self::init(conn)
    }

    pub fn memory() -> Result<Self, String> {
        Self::init(Connection::open_in_memory().map_err(err)?)
    }

    fn init(conn: Connection) -> Result<Self, String> {
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON; PRAGMA temp_store=MEMORY; PRAGMA cache_size=-16000;").map_err(err)?;
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).map_err(err)?;
        if version < SCHEMA_VERSION {
            conn.execute_batch(SCHEMA).map_err(err)?;
            conn.execute_batch(&format!("PRAGMA user_version = {SCHEMA_VERSION}")).map_err(err)?;
        }
        Ok(Self { conn: Mutex::new(conn) })
    }

    /// Runs `f` with the connection. Keep `f` short: long work happens outside.
    pub fn with<T>(&self, f: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> Result<T, String> {
        let conn = self.conn.lock().map_err(|_| "The database is busy after an error. Restart the app.".to_string())?;
        f(&conn).map_err(err)
    }

    /// Runs `f` inside one transaction: all of it is saved, or none.
    pub fn tx<T>(&self, f: impl FnOnce(&rusqlite::Transaction) -> Result<T, String>) -> Result<T, String> {
        let mut conn = self.conn.lock().map_err(|_| "The database is busy after an error. Restart the app.".to_string())?;
        let tx = conn.transaction().map_err(err)?;
        let out = f(&tx)?;
        tx.commit().map_err(err)?;
        Ok(out)
    }

    // ---------- settings ----------

    pub fn get_setting<T: for<'de> Deserialize<'de>>(&self, key: &str) -> Option<T> {
        let text: Option<String> = self.with(|c| c.query_row("SELECT value FROM settings WHERE key=?1", [key], |r| r.get(0)).optional()).ok().flatten();
        text.and_then(|t| serde_json::from_str(&t).ok())
    }

    pub fn set_setting<T: Serialize>(&self, key: &str, value: &T) -> Result<(), String> {
        let text = serde_json::to_string(value).map_err(err)?;
        self.with(|c| c.execute("INSERT INTO settings(key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value", params![key, text]).map(|_| ()))
    }

    // ---------- audit ----------

    pub fn audit(&self, actor: &str, action: &str, detail: &str) {
        let _ = self.with(|c| c.execute("INSERT INTO audit(at, actor, action, detail) VALUES (?1, ?2, ?3, ?4)", params![now_ms(), actor, action, detail]));
    }
}

pub fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

// ---------- shared row types ----------

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Company {
    pub id: i64,
    pub name: String,
    pub legal_id: Option<String>,
    pub legal_id_kind: Option<String>,
    pub sector: Option<String>,
    pub sector_code: Option<String>,
    pub size: Option<String>,
    pub activity: Option<String>,
    pub kind: String,
    pub country: String,
    pub region: Option<String>,
    pub governorate: Option<String>,
    pub delegation: Option<String>,
    pub city: Option<String>,
    pub address: Option<String>,
    pub postcode: Option<String>,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    pub website: Option<String>,
    pub domain: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub linkedin: Option<String>,
    pub description: Option<String>,
    pub hiring: bool,
    pub careers_url: Option<String>,
    pub score: i64,
    pub status: String,
    pub opted_out: bool,
    pub notes: String,
    pub enriched_at: Option<i64>,
    pub classified_by: Option<String>,
    pub created: i64,
    pub updated: i64,
    /// Filled by list queries: how many contacts have an email.
    #[serde(default)]
    pub emails: i64,
    /// Filled by list queries: open jobs found.
    #[serde(default)]
    pub jobs: i64,
}

pub const COMPANY_COLS: &str = "c.id, c.name, c.legal_id, c.legal_id_kind, c.sector, c.sector_code, c.size, c.activity, c.kind, c.country, c.region, c.governorate, c.delegation, c.city, c.address, c.postcode, c.lat, c.lon, c.website, c.domain, c.phone, c.email, c.linkedin, c.description, c.hiring, c.careers_url, c.score, c.status, c.opted_out, c.notes, c.enriched_at, c.classified_by, c.created, c.updated";

pub fn company_row(r: &rusqlite::Row) -> rusqlite::Result<Company> {
    Ok(Company {
        id: r.get(0)?,
        name: r.get(1)?,
        legal_id: r.get(2)?,
        legal_id_kind: r.get(3)?,
        sector: r.get(4)?,
        sector_code: r.get(5)?,
        size: r.get(6)?,
        activity: r.get(7)?,
        kind: r.get(8)?,
        country: r.get(9)?,
        region: r.get(10)?,
        governorate: r.get(11)?,
        delegation: r.get(12)?,
        city: r.get(13)?,
        address: r.get(14)?,
        postcode: r.get(15)?,
        lat: r.get(16)?,
        lon: r.get(17)?,
        website: r.get(18)?,
        domain: r.get(19)?,
        phone: r.get(20)?,
        email: r.get(21)?,
        linkedin: r.get(22)?,
        description: r.get(23)?,
        hiring: r.get::<_, i64>(24)? != 0,
        careers_url: r.get(25)?,
        score: r.get(26)?,
        status: r.get(27)?,
        opted_out: r.get::<_, i64>(28)? != 0,
        notes: r.get(29)?,
        enriched_at: r.get(30)?,
        classified_by: r.get(31)?,
        created: r.get(32)?,
        updated: r.get(33)?,
        emails: 0,
        jobs: 0,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Contact {
    pub id: i64,
    pub company_id: Option<i64>,
    pub name: String,
    pub role: String,
    pub role_kind: String,
    pub email: Option<String>,
    pub email_kind: Option<String>,
    pub phone: Option<String>,
    pub linkedin: Option<String>,
    pub opted_out: bool,
    pub created: i64,
}

pub fn contact_row(r: &rusqlite::Row) -> rusqlite::Result<Contact> {
    Ok(Contact {
        id: r.get(0)?,
        company_id: r.get(1)?,
        name: r.get(2)?,
        role: r.get(3)?,
        role_kind: r.get(4)?,
        email: r.get(5)?,
        email_kind: r.get(6)?,
        phone: r.get(7)?,
        linkedin: r.get(8)?,
        opted_out: r.get::<_, i64>(9)? != 0,
        created: r.get(10)?,
    })
}
pub const CONTACT_COLS: &str = "id, company_id, name, role, role_kind, email, email_kind, phone, linkedin, opted_out, created";

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub id: i64,
    pub company_id: Option<i64>,
    pub company_name: String,
    pub title: String,
    pub location: Option<String>,
    pub country: Option<String>,
    pub region: Option<String>,
    pub contract: Option<String>,
    pub remote: Option<String>,
    pub url: Option<String>,
    pub posted_at: Option<i64>,
    pub description: Option<String>,
    pub salary: Option<String>,
    pub contact_email: Option<String>,
    pub source_id: String,
    pub external_id: Option<String>,
    pub match_score: i64,
    pub status: String,
    pub created: i64,
}
pub const JOB_COLS: &str = "j.id, j.company_id, j.company_name, j.title, j.location, j.country, j.region, j.contract, j.remote, j.url, j.posted_at, j.description, j.salary, j.contact_email, j.source_id, j.external_id, j.match_score, j.status, j.created";
pub fn job_row(r: &rusqlite::Row) -> rusqlite::Result<Job> {
    Ok(Job {
        id: r.get(0)?,
        company_id: r.get(1)?,
        company_name: r.get(2)?,
        title: r.get(3)?,
        location: r.get(4)?,
        country: r.get(5)?,
        region: r.get(6)?,
        contract: r.get(7)?,
        remote: r.get(8)?,
        url: r.get(9)?,
        posted_at: r.get(10)?,
        description: r.get(11)?,
        salary: r.get(12)?,
        contact_email: r.get(13)?,
        source_id: r.get(14)?,
        external_id: r.get(15)?,
        match_score: r.get(16)?,
        status: r.get(17)?,
        created: r.get(18)?,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Tender {
    pub id: i64,
    pub buyer: String,
    pub title: String,
    pub reference: Option<String>,
    pub deadline: Option<i64>,
    pub url: Option<String>,
    pub country: Option<String>,
    pub region: Option<String>,
    pub category: Option<String>,
    pub amount: Option<String>,
    pub published_at: Option<i64>,
    pub source_id: String,
    pub external_id: Option<String>,
    pub created: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Signal {
    pub id: i64,
    pub title: String,
    pub url: String,
    pub summary: Option<String>,
    pub kind: String,
    pub published_at: Option<i64>,
    pub country: Option<String>,
    pub company_id: Option<i64>,
    pub source_id: String,
    pub created: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Evidence {
    pub field: String,
    pub value: String,
    pub source_id: String,
    pub source_name: String,
    pub url: String,
    pub extracted_at: i64,
    pub snippet: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryRow {
    pub id: i64,
    pub entity: String,
    pub entity_id: i64,
    pub entity_name: String,
    pub field: String,
    pub old: Option<String>,
    pub new: Option<String>,
    pub at: i64,
    pub source_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditRow {
    pub id: i64,
    pub at: i64,
    pub actor: String,
    pub action: String,
    pub detail: String,
}

/// Counts for the dashboard.
#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub companies: i64,
    pub with_email: i64,
    pub with_hr_email: i64,
    pub hiring: i64,
    pub contacts: i64,
    pub executives: i64,
    pub jobs: i64,
    pub jobs_week: i64,
    pub tenders: i64,
    pub signals: i64,
    pub sent: i64,
    pub replied: i64,
    pub interviews: i64,
    pub to_review: i64,
    pub queued: i64,
    pub changes_week: i64,
    pub by_sector: Vec<(String, i64)>,
    pub by_area: Vec<(String, i64)>,
    pub sent_by_day: Vec<(String, i64)>,
}

pub fn overview(db: &Db) -> Result<Overview, String> {
    let week = now_ms() - 7 * 86_400_000;
    db.with(|c| {
        let n = |sql: &str| -> rusqlite::Result<i64> { c.query_row(sql, [], |r| r.get(0)) };
        let mut o = Overview {
            companies: n("SELECT COUNT(*) FROM companies WHERE opted_out=0")?,
            with_email: n("SELECT COUNT(DISTINCT company_id) FROM contacts WHERE email IS NOT NULL AND opted_out=0")?,
            with_hr_email: n("SELECT COUNT(DISTINCT company_id) FROM contacts WHERE email IS NOT NULL AND role_kind IN ('hr','recruiter') AND opted_out=0")?,
            hiring: n("SELECT COUNT(*) FROM companies WHERE hiring=1")?,
            contacts: n("SELECT COUNT(*) FROM contacts")?,
            executives: n("SELECT COUNT(*) FROM contacts WHERE role_kind IN ('executive','founder','manager')")?,
            jobs: n("SELECT COUNT(*) FROM jobs")?,
            jobs_week: c.query_row("SELECT COUNT(*) FROM jobs WHERE created>=?1", [week], |r| r.get(0))?,
            tenders: n("SELECT COUNT(*) FROM tenders")?,
            signals: n("SELECT COUNT(*) FROM signals")?,
            sent: n("SELECT COUNT(*) FROM messages WHERE status IN ('sent','replied')")?,
            replied: n("SELECT COUNT(*) FROM messages WHERE status='replied'")?,
            interviews: n("SELECT COUNT(*) FROM companies WHERE status IN ('interview','offer')")?,
            to_review: n("SELECT COUNT(*) FROM messages WHERE status='draft'")?,
            queued: n("SELECT COUNT(*) FROM messages WHERE status IN ('approved','queued')")?,
            changes_week: c.query_row("SELECT COUNT(*) FROM history WHERE at>=?1", [week], |r| r.get(0))?,
            ..Default::default()
        };
        let pairs = |sql: &str| -> rusqlite::Result<Vec<(String, i64)>> {
            let mut st = c.prepare(sql)?;
            let rows = st.query_map([], |r| Ok((r.get::<_, Option<String>>(0)?.unwrap_or_default(), r.get(1)?)))?;
            rows.collect()
        };
        o.by_sector = pairs("SELECT COALESCE(sector,'other'), COUNT(*) FROM companies WHERE opted_out=0 GROUP BY 1 ORDER BY 2 DESC LIMIT 12")?;
        o.by_area = pairs("SELECT COALESCE(governorate,'?'), COUNT(*) FROM companies WHERE opted_out=0 GROUP BY 1 ORDER BY 2 DESC LIMIT 12")?;
        let mut st = c.prepare("SELECT date(sent_at/1000,'unixepoch','localtime') d, COUNT(*) FROM messages WHERE sent_at>=?1 GROUP BY d ORDER BY d")?;
        o.sent_by_day = st.query_map([now_ms() - 30 * 86_400_000], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(o)
    })
}


pub fn json_str(v: &Value, keys: &[&str]) -> Option<String> {
    for k in keys {
        let found = if k.starts_with('/') { v.pointer(k) } else { v.get(*k) };
        match found {
            Some(Value::String(s)) if !s.trim().is_empty() => return Some(s.trim().to_string()),
            Some(Value::Number(n)) => return Some(n.to_string()),
            Some(Value::Array(a)) if !a.is_empty() => {
                if let Some(s) = a.iter().filter_map(Value::as_str).next() {
                    return Some(s.trim().to_string());
                }
            }
            _ => {}
        }
    }
    None
}

pub fn json_f64(v: &Value, keys: &[&str]) -> Option<f64> {
    for k in keys {
        let found = if k.starts_with('/') { v.pointer(k) } else { v.get(*k) };
        match found {
            Some(Value::Number(n)) => return n.as_f64(),
            Some(Value::String(s)) => {
                if let Ok(x) = s.trim().parse::<f64>() {
                    return Some(x);
                }
            }
            _ => {}
        }
    }
    None
}

/// Lowercase hex of a digest.
pub fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes.iter().fold(String::with_capacity(bytes.len() * 2), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_opens_and_search_works() {
        let db = Db::memory().unwrap();
        db.with(|c| {
            c.execute("INSERT INTO companies(name, norm_name, country, sector, created, updated) VALUES ('Société Générale Informatique','generale informatique','TN','it_software',1,1)", [])?;
            let n: i64 = c.query_row("SELECT COUNT(*) FROM companies_fts WHERE companies_fts MATCH 'societe'", [], |r| r.get(0))?;
            assert_eq!(n, 1, "diacritics are removed for search");
            Ok(())
        })
        .unwrap();
        db.set_setting("x", &vec![1, 2]).unwrap();
        assert_eq!(db.get_setting::<Vec<i32>>("x"), Some(vec![1, 2]));
        assert!(overview(&db).unwrap().companies == 1);
    }
}

