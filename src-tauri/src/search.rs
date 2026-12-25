//! The search engine: filtered lists, full-text search across everything,
//! and the details screens (evidence and history).

use rusqlite::types::Value as Sql;
use rusqlite::{OptionalExtension, params, params_from_iter};
use serde::{Deserialize, Serialize};

use crate::db::{AuditRow, COMPANY_COLS, CONTACT_COLS, Company, Contact, Db, Evidence, HistoryRow, JOB_COLS, Job, Signal, Tender, company_row, contact_row, job_row};

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CompanyFilter {
    pub q: String,
    pub country: Option<String>,
    pub regions: Vec<String>,
    pub delegations: Vec<String>,
    pub sectors: Vec<String>,
    pub sizes: Vec<String>,
    pub kinds: Vec<String>,
    pub statuses: Vec<String>,
    /// any, email, hr
    pub contact: String,
    pub hiring: bool,
    pub min_score: i64,
    /// [south, west, north, east] for the map.
    pub bbox: Option<[f64; 4]>,
    pub with_coords: bool,
    /// score, name, updated
    pub sort: String,
    pub limit: i64,
    pub offset: i64,
}

/// Turns user words into a safe FTS5 query: each word as a prefix.
pub fn fts_query(q: &str) -> Option<String> {
    let words: Vec<String> = q
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() >= 2)
        .map(|w| format!("\"{}\"*", w.replace('"', "")))
        .collect();
    (!words.is_empty()).then(|| words.join(" "))
}

fn list_in(col: &str, values: &[String], args: &mut Vec<Sql>) -> String {
    let marks = values.iter().map(|v| {
        args.push(Sql::Text(v.clone()));
        "?"
    });
    format!("{col} IN ({})", marks.collect::<Vec<_>>().join(","))
}

pub fn company_where(f: &CompanyFilter, args: &mut Vec<Sql>) -> String {
    let mut w = vec!["1=1".to_string()];
    if let Some(q) = fts_query(&f.q) {
        args.push(Sql::Text(q));
        w.push("c.id IN (SELECT rowid FROM companies_fts WHERE companies_fts MATCH ?)".into());
    }
    if let Some(c) = &f.country {
        args.push(Sql::Text(c.clone()));
        w.push("c.country = ?".into());
    }
    if !f.regions.is_empty() {
        w.push(list_in("c.governorate", &f.regions, args));
    }
    if !f.delegations.is_empty() {
        w.push(list_in("c.delegation", &f.delegations, args));
    }
    if !f.sectors.is_empty() {
        w.push(list_in("COALESCE(c.sector,'other')", &f.sectors, args));
    }
    if !f.sizes.is_empty() {
        w.push(list_in("COALESCE(c.size,'unknown')", &f.sizes, args));
    }
    if !f.kinds.is_empty() {
        w.push(list_in("c.kind", &f.kinds, args));
    }
    if !f.statuses.is_empty() {
        w.push(list_in("c.status", &f.statuses, args));
    } else {
        w.push("c.status <> 'excluded'".into());
    }
    match f.contact.as_str() {
        "email" => w.push("EXISTS (SELECT 1 FROM contacts k WHERE k.company_id=c.id AND k.email IS NOT NULL AND k.opted_out=0)".into()),
        "hr" => w.push("EXISTS (SELECT 1 FROM contacts k WHERE k.company_id=c.id AND k.email IS NOT NULL AND k.opted_out=0 AND k.role_kind IN ('hr','recruiter'))".into()),
        "decision" => w.push("EXISTS (SELECT 1 FROM contacts k WHERE k.company_id=c.id AND k.opted_out=0 AND k.role_kind IN ('founder','executive','manager'))".into()),
        _ => {}
    }
    if f.hiring {
        w.push("(c.hiring=1 OR EXISTS (SELECT 1 FROM jobs j WHERE j.company_id=c.id))".into());
    }
    if f.min_score > 0 {
        args.push(Sql::Integer(f.min_score));
        w.push("c.score >= ?".into());
    }
    if let Some([s, wst, n, e]) = f.bbox {
        args.extend([Sql::Real(s), Sql::Real(n), Sql::Real(wst), Sql::Real(e)]);
        w.push("c.lat BETWEEN ? AND ? AND c.lon BETWEEN ? AND ?".into());
    }
    if f.with_coords {
        w.push("c.lat IS NOT NULL".into());
    }
    w.push("c.opted_out = 0".into());
    w.join(" AND ")
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page<T> {
    pub rows: Vec<T>,
    pub total: i64,
}

pub fn companies(db: &Db, f: &CompanyFilter) -> Result<Page<Company>, String> {
    let mut args = Vec::new();
    let w = company_where(f, &mut args);
    let order = match f.sort.as_str() {
        "name" => "c.name COLLATE NOCASE",
        "updated" => "c.updated DESC",
        _ => "c.score DESC, c.updated DESC",
    };
    let limit = if f.limit <= 0 { 100 } else { f.limit.min(5000) };
    db.with(|c| {
        let total: i64 = c.query_row(&format!("SELECT COUNT(*) FROM companies c WHERE {w}"), params_from_iter(args.iter()), |r| r.get(0))?;
        let sql = format!(
            "SELECT {COMPANY_COLS}, (SELECT COUNT(*) FROM contacts k WHERE k.company_id=c.id AND k.email IS NOT NULL AND k.opted_out=0), (SELECT COUNT(*) FROM jobs j WHERE j.company_id=c.id) FROM companies c WHERE {w} ORDER BY {order} LIMIT {limit} OFFSET {}",
            f.offset.max(0)
        );
        let mut st = c.prepare(&sql)?;
        let rows = st
            .query_map(params_from_iter(args.iter()), |r| {
                let mut co = company_row(r)?;
                co.emails = r.get(34)?;
                co.jobs = r.get(35)?;
                Ok(co)
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(Page { rows, total })
    })
}

/// Light rows for the map: id, name, lat, lon, score, status, sector.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pin {
    pub id: i64,
    pub name: String,
    pub lat: f64,
    pub lon: f64,
    pub score: i64,
    pub status: String,
    pub sector: Option<String>,
    pub hr: bool,
}

pub fn pins(db: &Db, f: &CompanyFilter) -> Result<Vec<Pin>, String> {
    let mut f = f.clone();
    f.with_coords = true;
    let mut args = Vec::new();
    let w = company_where(&f, &mut args);
    db.with(|c| {
        let sql = format!("SELECT c.id, c.name, c.lat, c.lon, c.score, c.status, c.sector, EXISTS (SELECT 1 FROM contacts k WHERE k.company_id=c.id AND k.email IS NOT NULL AND k.role_kind IN ('hr','recruiter')) FROM companies c WHERE {w} ORDER BY c.score DESC LIMIT 5000");
        let mut st = c.prepare(&sql)?;
        st.query_map(params_from_iter(args.iter()), |r| Ok(Pin { id: r.get(0)?, name: r.get(1)?, lat: r.get(2)?, lon: r.get(3)?, score: r.get(4)?, status: r.get(5)?, sector: r.get(6)?, hr: r.get::<_, i64>(7)? != 0 }))?.collect()
    })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompanyDetail {
    pub company: Company,
    pub contacts: Vec<Contact>,
    pub jobs: Vec<Job>,
    pub signals: Vec<Signal>,
    pub evidence: Vec<Evidence>,
    pub history: Vec<HistoryRow>,
    pub messages: Vec<crate::outreach::Message>,
    pub score: i64,
    pub reasons: Vec<String>,
}

pub fn company(db: &Db, id: i64) -> Result<CompanyDetail, String> {
    let (score, reasons) = crate::scoring::reasons(db, id)?;
    db.with(|c| {
        let company = c.query_row(&format!("SELECT {COMPANY_COLS} FROM companies c WHERE c.id=?1"), [id], company_row)?;
        let contacts = c.prepare(&format!("SELECT {CONTACT_COLS} FROM contacts WHERE company_id=?1 ORDER BY CASE role_kind WHEN 'hr' THEN 0 WHEN 'recruiter' THEN 1 WHEN 'founder' THEN 2 WHEN 'executive' THEN 3 WHEN 'manager' THEN 4 ELSE 5 END, email IS NULL"))?.query_map([id], contact_row)?.collect::<rusqlite::Result<_>>()?;
        let jobs = c.prepare(&format!("SELECT {JOB_COLS} FROM jobs j WHERE j.company_id=?1 ORDER BY j.posted_at DESC LIMIT 50"))?.query_map([id], job_row)?.collect::<rusqlite::Result<_>>()?;
        let signals = c.prepare("SELECT id, title, url, summary, kind, published_at, country, company_id, source_id, created FROM signals WHERE company_id=?1 ORDER BY COALESCE(published_at, created) DESC LIMIT 30")?.query_map([id], signal_row)?.collect::<rusqlite::Result<_>>()?;
        let evidence = c
            .prepare("SELECT e.field, e.value, e.source_id, COALESCE(s.name, e.source_id), e.url, e.extracted_at, e.snippet FROM evidence e LEFT JOIN sources s ON s.id=e.source_id WHERE e.entity='company' AND e.entity_id=?1 ORDER BY e.field, e.extracted_at DESC")?
            .query_map([id], |r| Ok(Evidence { field: r.get(0)?, value: r.get(1)?, source_id: r.get(2)?, source_name: r.get(3)?, url: r.get(4)?, extracted_at: r.get(5)?, snippet: r.get(6)? }))?
            .collect::<rusqlite::Result<_>>()?;
        let history = c
            .prepare("SELECT h.id, h.entity, h.entity_id, ?2, h.field, h.old, h.new, h.at, h.source_id FROM history h WHERE h.entity='company' AND h.entity_id=?1 ORDER BY h.at DESC LIMIT 50")?
            .query_map(params![id, company.name], history_row)?
            .collect::<rusqlite::Result<_>>()?;
        let messages = crate::outreach::messages_for_company(c, id)?;
        Ok(CompanyDetail { company, contacts, jobs, signals, evidence, history, messages, score, reasons })
    })
}

fn signal_row(r: &rusqlite::Row) -> rusqlite::Result<Signal> {
    Ok(Signal { id: r.get(0)?, title: r.get(1)?, url: r.get(2)?, summary: r.get(3)?, kind: r.get(4)?, published_at: r.get(5)?, country: r.get(6)?, company_id: r.get(7)?, source_id: r.get(8)?, created: r.get(9)? })
}

fn history_row(r: &rusqlite::Row) -> rusqlite::Result<HistoryRow> {
    Ok(HistoryRow { id: r.get(0)?, entity: r.get(1)?, entity_id: r.get(2)?, entity_name: r.get(3)?, field: r.get(4)?, old: r.get(5)?, new: r.get(6)?, at: r.get(7)?, source_id: r.get(8)? })
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct JobFilter {
    pub q: String,
    pub country: Option<String>,
    pub regions: Vec<String>,
    pub contracts: Vec<String>,
    pub days: i64,
    pub statuses: Vec<String>,
    pub limit: i64,
    pub offset: i64,
}

pub fn jobs(db: &Db, f: &JobFilter) -> Result<Page<Job>, String> {
    let mut args: Vec<Sql> = Vec::new();
    let mut w = vec!["1=1".to_string()];
    if let Some(q) = fts_query(&f.q) {
        args.push(Sql::Text(q));
        w.push("j.id IN (SELECT rowid FROM jobs_fts WHERE jobs_fts MATCH ?)".into());
    }
    if let Some(c) = &f.country {
        args.push(Sql::Text(c.clone()));
        w.push("j.country = ?".into());
    }
    if !f.regions.is_empty() {
        w.push(list_in("j.region", &f.regions, &mut args));
    }
    if !f.contracts.is_empty() {
        w.push(list_in("j.contract", &f.contracts, &mut args));
    }
    if !f.statuses.is_empty() {
        w.push(list_in("j.status", &f.statuses, &mut args));
    }
    if f.days > 0 {
        args.push(Sql::Integer(crate::db::now_ms() - f.days * 86_400_000));
        w.push("COALESCE(j.posted_at, j.created) >= ?".into());
    }
    let w = w.join(" AND ");
    let limit = if f.limit <= 0 { 100 } else { f.limit.min(2000) };
    db.with(|c| {
        let total = c.query_row(&format!("SELECT COUNT(*) FROM jobs j WHERE {w}"), params_from_iter(args.iter()), |r| r.get(0))?;
        let mut st = c.prepare(&format!("SELECT {JOB_COLS} FROM jobs j WHERE {w} ORDER BY j.match_score DESC, COALESCE(j.posted_at, j.created) DESC LIMIT {limit} OFFSET {}", f.offset.max(0)))?;
        let rows = st.query_map(params_from_iter(args.iter()), job_row)?.collect::<rusqlite::Result<_>>()?;
        Ok(Page { rows, total })
    })
}

pub fn tenders(db: &Db, q: &str, limit: i64) -> Result<Vec<Tender>, String> {
    let like = format!("%{}%", q.trim());
    db.with(|c| {
        let mut st = c.prepare("SELECT id, buyer, title, reference, deadline, url, country, region, category, amount, published_at, source_id, external_id, created FROM tenders WHERE (?1='%%' OR title LIKE ?1 OR buyer LIKE ?1) ORDER BY COALESCE(published_at, created) DESC LIMIT ?2")?;
        st.query_map(params![like, limit], |r| {
            Ok(Tender { id: r.get(0)?, buyer: r.get(1)?, title: r.get(2)?, reference: r.get(3)?, deadline: r.get(4)?, url: r.get(5)?, country: r.get(6)?, region: r.get(7)?, category: r.get(8)?, amount: r.get(9)?, published_at: r.get(10)?, source_id: r.get(11)?, external_id: r.get(12)?, created: r.get(13)? })
        })?
        .collect()
    })
}

pub fn signals(db: &Db, kind: Option<&str>, limit: i64) -> Result<Vec<Signal>, String> {
    db.with(|c| {
        let mut st = c.prepare("SELECT id, title, url, summary, kind, published_at, country, company_id, source_id, created FROM signals WHERE (?1 IS NULL OR kind=?1) ORDER BY COALESCE(published_at, created) DESC LIMIT ?2")?;
        st.query_map(params![kind, limit], signal_row)?.collect()
    })
}

pub fn history(db: &Db, limit: i64) -> Result<Vec<HistoryRow>, String> {
    db.with(|c| {
        let mut st = c.prepare("SELECT h.id, h.entity, h.entity_id, COALESCE(co.name, ''), h.field, h.old, h.new, h.at, h.source_id FROM history h LEFT JOIN companies co ON h.entity='company' AND co.id=h.entity_id ORDER BY h.at DESC LIMIT ?1")?;
        st.query_map([limit], history_row)?.collect()
    })
}

pub fn audit(db: &Db, limit: i64) -> Result<Vec<AuditRow>, String> {
    db.with(|c| {
        let mut st = c.prepare("SELECT id, at, actor, action, detail FROM audit ORDER BY at DESC LIMIT ?1")?;
        st.query_map([limit], |r| Ok(AuditRow { id: r.get(0)?, at: r.get(1)?, actor: r.get(2)?, action: r.get(3)?, detail: r.get(4)? }))?.collect()
    })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hit {
    /// company, contact, job, tender, signal
    pub kind: String,
    pub id: i64,
    pub title: String,
    pub sub: String,
    pub company_id: Option<i64>,
}

/// Search across everything collected.
pub fn global(db: &Db, q: &str) -> Result<Vec<Hit>, String> {
    let Some(fts) = fts_query(q) else { return Ok(vec![]) };
    let like = format!("%{}%", q.trim());
    db.with(|c| {
        let mut hits = Vec::new();
        let mut st = c.prepare("SELECT c.id, c.name, COALESCE(c.city, c.governorate, '') FROM companies_fts f JOIN companies c ON c.id=f.rowid WHERE companies_fts MATCH ?1 AND c.opted_out=0 ORDER BY rank LIMIT 12")?;
        for r in st.query_map([&fts], |r| Ok(Hit { kind: "company".into(), id: r.get(0)?, title: r.get(1)?, sub: r.get(2)?, company_id: r.get(0)? }))? {
            hits.push(r?);
        }
        let mut st = c.prepare("SELECT k.id, CASE WHEN k.name='' THEN k.email ELSE k.name END, COALESCE(k.role,'') || ' · ' || COALESCE(co.name,''), k.company_id FROM contacts k LEFT JOIN companies co ON co.id=k.company_id WHERE (k.name LIKE ?1 OR k.email LIKE ?1 OR k.role LIKE ?1) AND k.opted_out=0 LIMIT 8")?;
        for r in st.query_map([&like], |r| Ok(Hit { kind: "contact".into(), id: r.get(0)?, title: r.get::<_, Option<String>>(1)?.unwrap_or_default(), sub: r.get(2)?, company_id: r.get(3)? }))? {
            hits.push(r?);
        }
        let mut st = c.prepare("SELECT j.id, j.title, j.company_name || ' · ' || COALESCE(j.location,''), j.company_id FROM jobs_fts f JOIN jobs j ON j.id=f.rowid WHERE jobs_fts MATCH ?1 ORDER BY rank LIMIT 8")?;
        for r in st.query_map([&fts], |r| Ok(Hit { kind: "job".into(), id: r.get(0)?, title: r.get(1)?, sub: r.get(2)?, company_id: r.get(3)? }))? {
            hits.push(r?);
        }
        let mut st = c.prepare("SELECT id, title, buyer FROM tenders WHERE title LIKE ?1 OR buyer LIKE ?1 LIMIT 5")?;
        for r in st.query_map([&like], |r| Ok(Hit { kind: "tender".into(), id: r.get(0)?, title: r.get(1)?, sub: r.get(2)?, company_id: None }))? {
            hits.push(r?);
        }
        let mut st = c.prepare("SELECT id, title, kind, company_id FROM signals WHERE title LIKE ?1 ORDER BY created DESC LIMIT 5")?;
        for r in st.query_map([&like], |r| Ok(Hit { kind: "signal".into(), id: r.get(0)?, title: r.get(1)?, sub: r.get(2)?, company_id: r.get(3)? }))? {
            hits.push(r?);
        }
        Ok(hits)
    })
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompanyPatch {
    pub status: Option<String>,
    pub notes: Option<String>,
    pub sector: Option<String>,
}

pub const STATUSES: &[&str] = &["new", "target", "applied", "replied", "interview", "offer", "rejected", "excluded"];

pub fn update_company(db: &Db, id: i64, p: CompanyPatch) -> Result<(), String> {
    if let Some(s) = &p.status
        && !STATUSES.contains(&s.as_str())
    {
        return Err(format!("Unknown status {s}"));
    }
    db.with(|c| {
        let old: Option<String> = c.query_row("SELECT status FROM companies WHERE id=?1", [id], |r| r.get(0)).optional()?;
        if let Some(s) = &p.status {
            c.execute("UPDATE companies SET status=?1, updated=?2 WHERE id=?3", params![s, crate::db::now_ms(), id])?;
            if old.as_deref() != Some(s) {
                c.execute("INSERT INTO history(entity, entity_id, field, old, new, at, source_id) VALUES ('company',?1,'status',?2,?3,?4,'user')", params![id, old, s, crate::db::now_ms()])?;
            }
        }
        if let Some(n) = &p.notes {
            c.execute("UPDATE companies SET notes=?1 WHERE id=?2", params![n, id])?;
        }
        if let Some(s) = &p.sector {
            c.execute("UPDATE companies SET sector=?1, classified_by='user' WHERE id=?2", params![s, id])?;
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fts_query_is_safe() {
        assert_eq!(fts_query("dév web\"; DROP").as_deref(), Some("\"dév\"* \"web\"* \"DROP\"*"));
        assert_eq!(fts_query("a"), None);
    }

    #[test]
    fn filters_combine() {
        let db = Db::memory().unwrap();
        db.with(|c| {
            c.execute_batch(
                "INSERT INTO companies(id,name,norm_name,country,governorate,sector,score,lat,lon,created,updated) VALUES (1,'Acme Logiciel','acme logiciel','TN','TN-11','it_software',80,36.8,10.1,1,1);
                 INSERT INTO companies(id,name,norm_name,country,governorate,sector,score,created,updated) VALUES (2,'Beta Textile','beta textile','TN','TN-61','textile',40,1,1);
                 INSERT INTO contacts(company_id,email,role_kind,created,updated) VALUES (1,'rh@acme.tn','hr',1,1);",
            )
        })
        .unwrap();
        let f = CompanyFilter { q: "logic".into(), ..Default::default() };
        assert_eq!(companies(&db, &f).unwrap().total, 1);
        let f = CompanyFilter { regions: vec!["TN-61".into()], ..Default::default() };
        assert_eq!(companies(&db, &f).unwrap().rows[0].id, 2);
        let f = CompanyFilter { contact: "hr".into(), ..Default::default() };
        let p = companies(&db, &f).unwrap();
        assert_eq!((p.total, p.rows[0].emails), (1, 1));
        assert_eq!(pins(&db, &CompanyFilter::default()).unwrap().len(), 1, "only companies with a position");
        assert!(global(&db, "acme").unwrap().iter().any(|h| h.kind == "company"));
        update_company(&db, 2, CompanyPatch { status: Some("excluded".into()), notes: None, sector: None }).unwrap();
        assert_eq!(companies(&db, &CompanyFilter::default()).unwrap().total, 1, "excluded companies are hidden");
    }
}
