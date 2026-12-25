//! Compliance Center: source permissions, data retention, consent records,
//! deletion requests, opt-outs and the audit log.
//!
//! Frameworks kept in mind: the GDPR and the CNIL's guidance (France), and
//! Tunisia's Organic Law 2004-63 on personal data (INPDP). The app is for
//! personal use: it keeps only professional contact details that were
//! published, records where each came from, and forgets on request.

use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::db::{Db, now_ms};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Retention {
    /// Contacts never written to are deleted after this many months.
    pub contacts_months: i64,
    /// News items are deleted after this many months.
    pub signals_months: i64,
    /// Companies never acted on are deleted after this many months.
    pub companies_months: i64,
    pub last_run: Option<i64>,
}

impl Default for Retention {
    fn default() -> Self {
        Self { contacts_months: 12, signals_months: 12, companies_months: 24, last_run: None }
    }
}

#[derive(Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct RetentionReport {
    pub contacts: usize,
    pub signals: usize,
    pub companies: usize,
    pub source_limited: usize,
}

const MONTH: i64 = 30 * 86_400_000;

pub fn run_retention(db: &Db) -> Result<RetentionReport, String> {
    let mut r: Retention = db.get_setting("retention").unwrap_or_default();
    let now = now_ms();
    let report = db.tx(|tx| {
        // Contacts never written to, past their time.
        let contacts = tx
            .execute(
                "DELETE FROM contacts WHERE updated < ?1 AND id NOT IN (SELECT contact_id FROM messages WHERE contact_id IS NOT NULL)",
                [now - r.contacts_months.max(1) * MONTH],
            )
            .map_err(|e| e.to_string())?;
        let signals = tx.execute("DELETE FROM signals WHERE created < ?1", [now - r.signals_months.max(1) * MONTH]).map_err(|e| e.to_string())?;
        let companies = tx
            .execute("DELETE FROM companies WHERE status='new' AND updated < ?1 AND id NOT IN (SELECT company_id FROM messages WHERE company_id IS NOT NULL)", [now - r.companies_months.max(1) * MONTH])
            .map_err(|e| e.to_string())?;
        let mut rep = RetentionReport { contacts, signals, companies, source_limited: 0 };
        // Sources with their own limit (Google Places: 30 days).
        let limited: Vec<(String, i64)> = {
            let mut st = tx.prepare("SELECT id, retention_days FROM sources WHERE retention_days IS NOT NULL").map_err(|e| e.to_string())?;
            st.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).map_err(|e| e.to_string())?.collect::<rusqlite::Result<_>>().map_err(|e| e.to_string())?
        };
        for (source, days) in limited {
            let cutoff = now - days * 86_400_000;
            rep.source_limited += tx.execute("DELETE FROM evidence WHERE source_id=?1 AND extracted_at < ?2", params![source, cutoff]).map_err(|e| e.to_string())?;
            tx.execute("DELETE FROM signals WHERE source_id=?1 AND created < ?2", params![source, cutoff]).map_err(|e| e.to_string())?;
            // A company known only from that source goes with it.
            tx.execute(
                "DELETE FROM companies WHERE status='new' AND NOT EXISTS (SELECT 1 FROM evidence e WHERE e.entity='company' AND e.entity_id=companies.id) AND created < ?1",
                [cutoff],
            )
            .map_err(|e| e.to_string())?;
        }
        tx.execute("DELETE FROM evidence WHERE entity='contact' AND entity_id NOT IN (SELECT id FROM contacts)", []).map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM evidence WHERE entity='company' AND entity_id NOT IN (SELECT id FROM companies)", []).map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM ai_cache WHERE at < ?1", [now - MONTH]).map_err(|e| e.to_string())?;
        Ok(rep)
    })?;
    r.last_run = Some(now);
    db.set_setting("retention", &r)?;
    db.audit("system", "retention", &format!("{} contacts, {} news, {} companies, {} source-limited facts deleted", report.contacts, report.signals, report.companies, report.source_limited));
    Ok(report)
}

// ---------- opt-outs ----------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OptOut {
    pub value: String,
    pub kind: String,
    pub at: i64,
    pub reason: String,
}

pub fn optouts(db: &Db) -> Result<Vec<OptOut>, String> {
    db.with(|c| {
        let mut st = c.prepare("SELECT value, kind, at, reason FROM optouts ORDER BY at DESC")?;
        st.query_map([], |r| Ok(OptOut { value: r.get(0)?, kind: r.get(1)?, at: r.get(2)?, reason: r.get(3)? }))?.collect()
    })
}

/// Opt-outs are permanent: there is no command to remove one.
pub fn add_optout(db: &Db, value: &str, reason: &str) -> Result<(), String> {
    let v = value.trim().to_lowercase();
    let kind = if v.contains('@') { "email" } else if v.contains('.') { "domain" } else { return Err("Enter an email address or a domain like acme.tn.".into()) };
    db.with(|c| {
        c.execute("INSERT OR IGNORE INTO optouts(value, kind, at, reason) VALUES (?1,?2,?3,?4)", params![v, kind, now_ms(), reason])?;
        if kind == "email" {
            c.execute("UPDATE contacts SET opted_out=1 WHERE lower(email)=?1", [&v])?;
        } else {
            c.execute("UPDATE contacts SET opted_out=1 WHERE lower(email) LIKE '%@' || ?1", [&v])?;
            c.execute("UPDATE companies SET opted_out=1 WHERE domain=?1", [&v])?;
        }
        c.execute("UPDATE messages SET status='skipped', error='Opted out' WHERE status IN ('draft','approved') AND (lower(to_email)=?1 OR lower(to_email) LIKE '%@' || ?1)", [&v])?;
        Ok(())
    })?;
    db.audit("user", "optout_added", &v);
    Ok(())
}

// ---------- deletion requests ----------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    pub contacts: Vec<(i64, String, String, String)>,
    pub messages: i64,
}

fn subject_like(subject: &str) -> String {
    format!("%{}%", subject.trim().to_lowercase())
}

pub fn find_subject(db: &Db, subject: &str) -> Result<Found, String> {
    if subject.trim().len() < 3 {
        return Err("Enter at least 3 characters: a name or an email address.".into());
    }
    let like = subject_like(subject);
    db.with(|c| {
        let mut st = c.prepare("SELECT k.id, k.name, COALESCE(k.email,''), COALESCE(co.name,'') FROM contacts k LEFT JOIN companies co ON co.id=k.company_id WHERE lower(k.name) LIKE ?1 OR lower(COALESCE(k.email,'')) LIKE ?1 LIMIT 200")?;
        let contacts = st.query_map([&like], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<_>>()?;
        let messages = c.query_row("SELECT COUNT(*) FROM messages WHERE lower(to_email) LIKE ?1 OR lower(to_name) LIKE ?1", [&like], |r| r.get(0))?;
        Ok(Found { contacts, messages })
    })
}

/// Deletes everything about a person and keeps only their address on the
/// opt-out list, so they are never collected or written to again.
pub fn execute_deletion(db: &Db, subject: &str) -> Result<String, String> {
    let found = find_subject(db, subject)?;
    let like = subject_like(subject);
    let emails: Vec<String> = found.contacts.iter().map(|c| c.2.to_lowercase()).filter(|e| !e.is_empty()).collect();
    let result = db.tx(|tx| {
        for (id, ..) in &found.contacts {
            tx.execute("DELETE FROM evidence WHERE entity='contact' AND entity_id=?1", [id]).map_err(|e| e.to_string())?;
            tx.execute("DELETE FROM contacts WHERE id=?1", [id]).map_err(|e| e.to_string())?;
        }
        let msgs = tx.execute("DELETE FROM messages WHERE lower(to_email) LIKE ?1 OR lower(to_name) LIKE ?1", [&like]).map_err(|e| e.to_string())?;
        for e in &emails {
            tx.execute("INSERT OR IGNORE INTO optouts(value, kind, at, reason) VALUES (?1,'email',?2,'Deletion request')", params![e, now_ms()]).map_err(|e| e.to_string())?;
            tx.execute("DELETE FROM evidence WHERE value=?1", [e]).map_err(|e| e.to_string())?;
        }
        let text = format!("{} contact(s) and {msgs} message(s) deleted; {} address(es) kept on the opt-out list only.", found.contacts.len(), emails.len());
        tx.execute("INSERT INTO deletion_requests(at, subject, status, done_at, result) VALUES (?1,?2,'done',?1,?3)", params![now_ms(), subject.trim(), text]).map_err(|e| e.to_string())?;
        Ok(text)
    })?;
    db.audit("user", "deletion_request", &format!("{}: {result}", subject.trim()));
    Ok(result)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    pub id: i64,
    pub at: i64,
    pub subject: String,
    pub status: String,
    pub done_at: Option<i64>,
    pub result: String,
}

pub fn requests(db: &Db) -> Result<Vec<Request>, String> {
    db.with(|c| {
        let mut st = c.prepare("SELECT id, at, subject, status, done_at, result FROM deletion_requests ORDER BY at DESC")?;
        st.query_map([], |r| Ok(Request { id: r.get(0)?, at: r.get(1)?, subject: r.get(2)?, status: r.get(3)?, done_at: r.get(4)?, result: r.get(5)? }))?.collect()
    })
}

/// Everything held about one person, as JSON (access request).
pub fn personal_export(db: &Db, subject: &str) -> Result<Value, String> {
    let like = subject_like(subject);
    db.with(|c| {
        let mut st = c.prepare("SELECT k.id, k.name, k.role, k.email, k.phone, COALESCE(co.name,''), k.created FROM contacts k LEFT JOIN companies co ON co.id=k.company_id WHERE lower(k.name) LIKE ?1 OR lower(COALESCE(k.email,'')) LIKE ?1")?;
        let contacts: Vec<Value> = st
            .query_map([&like], |r| Ok(json!({ "id": r.get::<_, i64>(0)?, "name": r.get::<_, String>(1)?, "role": r.get::<_, String>(2)?, "email": r.get::<_, Option<String>>(3)?, "phone": r.get::<_, Option<String>>(4)?, "company": r.get::<_, String>(5)?, "collectedAt": r.get::<_, i64>(6)? })))?
            .collect::<rusqlite::Result<_>>()?;
        let mut ev = Vec::new();
        for ct in &contacts {
            let id = ct["id"].as_i64().unwrap_or(0);
            let mut st = c.prepare("SELECT field, value, source_id, url, extracted_at FROM evidence WHERE entity='contact' AND entity_id=?1")?;
            for row in st.query_map([id], |r| Ok(json!({ "contact": id, "field": r.get::<_, String>(0)?, "value": r.get::<_, String>(1)?, "source": r.get::<_, String>(2)?, "url": r.get::<_, String>(3)?, "at": r.get::<_, i64>(4)? })))? {
                ev.push(row?);
            }
        }
        let mut st = c.prepare("SELECT to_email, subject, status, sent_at FROM messages WHERE lower(to_email) LIKE ?1 OR lower(to_name) LIKE ?1")?;
        let messages: Vec<Value> = st.query_map([&like], |r| Ok(json!({ "to": r.get::<_, String>(0)?, "subject": r.get::<_, String>(1)?, "status": r.get::<_, String>(2)?, "sentAt": r.get::<_, Option<i64>>(3)? })))?.collect::<rusqlite::Result<_>>()?;
        Ok(json!({ "subject": subject, "exportedAt": now_ms(), "contacts": contacts, "provenance": ev, "messages": messages }))
    })
}

// ---------- consents ----------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Consent {
    pub id: i64,
    pub at: i64,
    pub kind: String,
    pub granted: bool,
    pub text: String,
}

pub fn record_consent(db: &Db, kind: &str, granted: bool, text: &str) -> Result<(), String> {
    db.with(|c| c.execute("INSERT INTO consents(at, kind, granted, text) VALUES (?1,?2,?3,?4)", params![now_ms(), kind, granted as i64, text]))?;
    db.audit("user", if granted { "consent_given" } else { "consent_withdrawn" }, kind);
    Ok(())
}

pub fn consents(db: &Db) -> Result<Vec<Consent>, String> {
    db.with(|c| {
        let mut st = c.prepare("SELECT id, at, kind, granted, text FROM consents ORDER BY at DESC")?;
        st.query_map([], |r| Ok(Consent { id: r.get(0)?, at: r.get(1)?, kind: r.get(2)?, granted: r.get::<_, i64>(3)? != 0, text: r.get(4)? }))?.collect()
    })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceUse {
    pub id: String,
    pub name: String,
    pub permission: String,
    pub license: String,
    pub enabled: bool,
    pub facts: i64,
    pub retention_days: Option<i64>,
}

pub fn source_use(db: &Db) -> Result<Vec<SourceUse>, String> {
    db.with(|c| {
        let mut st = c.prepare("SELECT s.id, s.name, s.permission, s.license, s.enabled, (SELECT COUNT(*) FROM evidence e WHERE e.source_id=s.id), s.retention_days FROM sources s ORDER BY s.permission, s.name")?;
        st.query_map([], |r| Ok(SourceUse { id: r.get(0)?, name: r.get(1)?, permission: r.get(2)?, license: r.get(3)?, enabled: r.get::<_, i64>(4)? != 0, facts: r.get(5)?, retention_days: r.get(6)? }))?.collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deletion_forgets_and_suppresses() {
        let db = Db::memory().unwrap();
        db.with(|c| {
            c.execute_batch(
                "INSERT INTO companies(id,name,norm_name,country,created,updated) VALUES (1,'Acme','acme','TN',1,1);
                 INSERT INTO contacts(id,company_id,name,email,role_kind,created,updated) VALUES (5,1,'Sami Trabelsi','sami@acme.tn','hr',1,1);
                 INSERT INTO evidence(entity,entity_id,field,value,source_id,url,extracted_at) VALUES ('contact',5,'email','sami@acme.tn','web','https://acme.tn',1);
                 INSERT INTO messages(company_id,to_email,subject,body,created) VALUES (1,'sami@acme.tn','s','b',1);",
            )
        })
        .unwrap();
        assert_eq!(find_subject(&db, "sami").unwrap().contacts.len(), 1);
        assert_eq!(personal_export(&db, "sami@acme.tn").unwrap()["provenance"].as_array().unwrap().len(), 1);
        execute_deletion(&db, "sami@acme.tn").unwrap();
        let left: i64 = db.with(|c| c.query_row("SELECT (SELECT COUNT(*) FROM contacts)+(SELECT COUNT(*) FROM messages)+(SELECT COUNT(*) FROM evidence)", [], |r| r.get(0))).unwrap();
        assert_eq!(left, 0);
        assert_eq!(optouts(&db).unwrap()[0].value, "sami@acme.tn");
        assert_eq!(requests(&db).unwrap().len(), 1);
    }

    #[test]
    fn retention_keeps_what_you_acted_on() {
        let db = Db::memory().unwrap();
        db.with(|c| {
            c.execute_batch(
                "INSERT INTO companies(id,name,norm_name,country,status,created,updated) VALUES (1,'Old','old','TN','new',1,1);
                 INSERT INTO companies(id,name,norm_name,country,status,created,updated) VALUES (2,'Applied','applied','TN','applied',1,1);
                 INSERT INTO contacts(id,company_id,email,created,updated) VALUES (1,2,'a@b.tn',1,1);
                 INSERT INTO contacts(id,company_id,email,created,updated) VALUES (2,2,'c@b.tn',1,1);
                 INSERT INTO messages(company_id,contact_id,to_email,subject,body,created) VALUES (2,2,'c@b.tn','s','b',1);",
            )
        })
        .unwrap();
        let r = run_retention(&db).unwrap();
        assert_eq!((r.companies, r.contacts), (1, 1));
        add_optout(&db, "spam.tn", "test").unwrap();
        assert!(add_optout(&db, "nope", "").is_err());
    }
}
