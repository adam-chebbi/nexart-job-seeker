//! Normalization and enrichment engine: deduplication, entity matching,
//! validation and provenance.
//!
//! Rules:
//! - A company found again (by legal id, website domain, phone, or a very
//!   close name in the same place) is merged into the one already known.
//! - Every field keeps its evidence: source, URL, date and a snippet.
//! - A value from another source never overwrites a known value; it is kept
//!   as an alternative in the evidence. A source that changes its own value
//!   is a real change: the field is updated and the change goes to history.
//! - Unknown stays empty. Nothing is guessed here.

use regex::Regex;
use rusqlite::{OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

use crate::classify;
use crate::db::{Company, company_row, COMPANY_COLS};

#[derive(Debug, Clone, Default)]
pub struct Prov {
    pub source_id: String,
    pub url: String,
    pub snippet: Option<String>,
    pub at: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RawContact {
    pub name: String,
    pub role: String,
    pub role_kind: Option<String>,
    pub email: Option<String>,
    pub email_kind: Option<String>,
    pub phone: Option<String>,
    pub linkedin: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RawCompany {
    pub name: String,
    pub legal_id: Option<String>,
    pub legal_id_kind: Option<String>,
    pub sector_code: Option<String>,
    pub sector: Option<String>,
    pub size: Option<String>,
    pub activity: Option<String>,
    pub kind: Option<String>,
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
    pub phone: Option<String>,
    pub email: Option<String>,
    pub linkedin: Option<String>,
    pub description: Option<String>,
    pub hiring: bool,
    pub careers_url: Option<String>,
    pub contacts: Vec<RawContact>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RawJob {
    pub title: String,
    pub company_name: String,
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
    pub external_id: Option<String>,
    pub company_website: Option<String>,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RawTender {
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
    pub external_id: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RawSignal {
    pub title: String,
    pub url: String,
    /// SIREN or RNE id when the source gives it: links exactly, before names.
    pub legal_id: Option<String>,
    pub summary: Option<String>,
    pub published_at: Option<i64>,
    pub country: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
#[allow(clippy::large_enum_variant)] // short-lived, serde-tagged; boxing buys nothing here
pub enum Item {
    Company(RawCompany),
    Job(RawJob),
    Tender(RawTender),
    Signal(RawSignal),
}

#[derive(Debug, Default, Clone, Copy, Serialize)]
pub struct Tally {
    pub found: usize,
    pub created: usize,
    pub updated: usize,
}

// ---------- text helpers ----------

pub fn fold(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ä' | 'ã' | 'å' | 'À' | 'Á' | 'Â' | 'Ä' | 'Ã' => 'a',
            'ç' | 'Ç' => 'c',
            'è' | 'é' | 'ê' | 'ë' | 'È' | 'É' | 'Ê' | 'Ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' | 'Ì' | 'Í' | 'Î' | 'Ï' => 'i',
            'ñ' => 'n',
            'ò' | 'ó' | 'ô' | 'ö' | 'õ' | 'Ò' | 'Ó' | 'Ô' | 'Ö' => 'o',
            'ù' | 'ú' | 'û' | 'ü' | 'Ù' | 'Ú' | 'Û' | 'Ü' => 'u',
            'œ' => 'o',
            'ÿ' => 'y',
            other => other,
        })
        .flat_map(char::to_lowercase)
        .collect()
}

const LEGAL_FORMS: &[&str] = &[
    "sarl", "sa", "sas", "sasu", "eurl", "suarl", "sci", "snc", "scop", "sca", "selarl", "ste", "sté", "societe", "society", "company", "co", "ltd", "llc", "inc", "gmbh", "ets", "etablissements", "etablissement", "groupe", "group", "holding", "the", "et", "and", "cie",
];

/// The name used to match companies: folded, punctuation removed, no legal form.
pub fn norm_name(name: &str) -> String {
    let folded = fold(name);
    let spaced: String = folded.chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    // "S.A.R.L." and "S A" become one word so the legal form is recognised.
    let mut joined: Vec<String> = Vec::new();
    let mut letters = String::new();
    for w in spaced.split_whitespace() {
        if w.chars().count() == 1 {
            letters.push_str(w);
        } else {
            if !letters.is_empty() {
                joined.push(std::mem::take(&mut letters));
            }
            joined.push(w.to_string());
        }
    }
    if !letters.is_empty() {
        joined.push(letters);
    }
    let words: Vec<&str> = joined.iter().map(String::as_str).filter(|w| !LEGAL_FORMS.contains(w)).collect();
    if words.is_empty() { joined.join(" ") } else { words.join(" ") }
}

const NOT_A_COMPANY_DOMAIN: &[&str] = &[
    "facebook.com", "fb.com", "linkedin.com", "instagram.com", "twitter.com", "x.com", "youtube.com", "google.com", "goo.gl", "tiktok.com", "wa.me", "whatsapp.com", "business.site", "linktr.ee", "pagesjaunes.fr", "pagesjaunes.com.tn",
];

pub fn domain_of(url: &str) -> Option<String> {
    let url = url.trim();
    if url.is_empty() {
        return None;
    }
    let with_scheme = if url.contains("://") { url.to_string() } else { format!("https://{url}") };
    let host = url::Url::parse(&with_scheme).ok()?.host_str()?.to_ascii_lowercase();
    let host = host.trim_start_matches("www.").to_string();
    if !host.contains('.') || NOT_A_COMPANY_DOMAIN.iter().any(|d| host == *d || host.ends_with(&format!(".{d}"))) {
        return None;
    }
    Some(host)
}

pub fn normalize_url(url: &str) -> Option<String> {
    let url = url.trim();
    if url.is_empty() || url.contains(' ') {
        return None;
    }
    let with_scheme = if url.starts_with("http://") || url.starts_with("https://") { url.to_string() } else { format!("https://{url}") };
    url::Url::parse(&with_scheme).ok().filter(|u| u.host_str().is_some_and(|h| h.contains('.'))).map(|u| u.to_string())
}

/// E.164 phone for Tunisia (+216, 8 digits) and France (+33, 9 digits).
pub fn phone_e164(phone: &str, country: &str) -> Option<String> {
    let first = phone.split([';', ',', '/']).next().unwrap_or(phone);
    let plus = first.trim_start().starts_with('+');
    let digits: String = first.chars().filter(char::is_ascii_digit).collect();
    let d = digits.trim_start_matches("00");
    let intl = plus || digits.starts_with("00");
    match country {
        "TN" => {
            if d.len() == 11 && d.starts_with("216") {
                Some(format!("+{d}"))
            } else if d.len() == 8 && !intl {
                Some(format!("+216{d}"))
            } else {
                None
            }
        }
        "FR" => {
            if d.len() == 11 && d.starts_with("33") {
                Some(format!("+{d}"))
            } else if d.len() == 10 && d.starts_with('0') && !intl {
                Some(format!("+33{}", &d[1..]))
            } else {
                None
            }
        }
        _ => (d.len() >= 8).then(|| format!("+{d}")),
    }
}

static EMAIL_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^[a-z0-9._%+\-]+@[a-z0-9.\-]+\.[a-z]{2,24}$").unwrap());

pub fn clean_email(e: &str) -> Option<String> {
    let e = e.trim().trim_start_matches("mailto:").split('?').next().unwrap_or("").trim().trim_matches(|c: char| c == '.' || c == ',' || c == ';').to_ascii_lowercase();
    if !EMAIL_RE.is_match(&e) {
        return None;
    }
    let bad = ["example.", "noreply", "no-reply", "donotreply", "sentry", "wixpress", "@2x.", ".png", ".jpg", ".jpeg", ".gif", ".svg", ".webp", "@domain.", "@email.", "yourname", "votre", "user@"];
    if bad.iter().any(|b| e.contains(b)) {
        return None;
    }
    Some(e)
}

fn non_empty(v: &Option<String>) -> Option<String> {
    v.as_ref().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

// ---------- evidence and history ----------

pub fn evidence(tx: &Transaction, entity: &str, id: i64, field: &str, value: &str, p: &Prov) -> rusqlite::Result<()> {
    if value.trim().is_empty() {
        return Ok(());
    }
    tx.execute(
        "INSERT INTO evidence(entity, entity_id, field, value, source_id, url, extracted_at, snippet) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)
         ON CONFLICT(entity, entity_id, field, value, source_id) DO UPDATE SET extracted_at=excluded.extracted_at, url=excluded.url",
        params![entity, id, field, value.chars().take(600).collect::<String>(), p.source_id, p.url, p.at, p.snippet.as_deref().map(|s| s.chars().take(300).collect::<String>())],
    )?;
    Ok(())
}

fn last_value_from(tx: &Transaction, entity: &str, id: i64, field: &str, source: &str) -> rusqlite::Result<Option<String>> {
    tx.query_row(
        "SELECT value FROM evidence WHERE entity=?1 AND entity_id=?2 AND field=?3 AND source_id=?4 ORDER BY extracted_at DESC LIMIT 1",
        params![entity, id, field, source],
        |r| r.get(0),
    )
    .optional()
}

fn history(tx: &Transaction, entity: &str, id: i64, field: &str, old: Option<&str>, new: &str, p: &Prov) -> rusqlite::Result<()> {
    tx.execute("INSERT INTO history(entity, entity_id, field, old, new, at, source_id) VALUES (?1,?2,?3,?4,?5,?6,?7)", params![entity, id, field, old, new, p.at, p.source_id])?;
    Ok(())
}

// ---------- companies ----------

/// The company this record describes, if it is already known.
pub fn find_company(tx: &Transaction, raw: &RawCompany, norm: &str, domain: Option<&str>, phone: Option<&str>) -> rusqlite::Result<Option<i64>> {
    if let Some(lid) = non_empty(&raw.legal_id)
        && let Some(id) = tx.query_row("SELECT id FROM companies WHERE legal_id=?1", [&lid], |r| r.get(0)).optional()?
    {
        return Ok(Some(id));
    }
    if let Some(d) = domain
        && let Some(id) = tx.query_row("SELECT id FROM companies WHERE domain=?1", [d], |r| r.get(0)).optional()?
    {
        return Ok(Some(id));
    }
    if let Some(p) = phone
        && let Some(id) = tx.query_row("SELECT id FROM companies WHERE phone=?1 AND norm_name<>''", [p], |r| r.get(0)).optional()?
    {
        return Ok(Some(id));
    }
    if norm.len() < 3 {
        return Ok(None);
    }
    // Close names in the same place. The prefix keeps the candidate list short.
    let prefix: String = norm.chars().take(3).collect();
    let mut st = tx.prepare_cached("SELECT id, norm_name, city, governorate FROM companies WHERE country=?1 AND norm_name LIKE ?2 LIMIT 300")?;
    let rows = st.query_map(params![raw.country, format!("{prefix}%")], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<String>>(2)?, r.get::<_, Option<String>>(3)?)))?;
    let city = raw.city.as_deref().map(fold);
    let gov = raw.governorate.as_deref();
    let mut best: Option<(f64, i64)> = None;
    for row in rows {
        let (id, other, ocity, ogov) = row?;
        let same_place = match (gov, ogov.as_deref(), city.as_deref(), ocity.as_deref().map(fold)) {
            (Some(a), Some(b), _, _) if a != b => false,
            (_, _, Some(a), Some(b)) => a == b,
            _ => true,
        };
        if !same_place {
            continue;
        }
        let sim = strsim::jaro_winkler(norm, &other);
        let need = if norm == other { 0.0 } else { 0.95 };
        if sim >= need && best.is_none_or(|(s, _)| sim > s) {
            best = Some((sim, id));
        }
    }
    Ok(best.map(|(_, id)| id))
}

/// Saves one company record: merges it into a known company or adds it.
/// Returns (id, created, fields changed).
pub fn upsert_company(tx: &Transaction, mut raw: RawCompany, p: &Prov) -> Result<(i64, bool, usize), String> {
    raw.name = raw.name.split_whitespace().collect::<Vec<_>>().join(" ");
    if raw.name.chars().count() < 2 {
        return Err("A company needs a name.".into());
    }
    let norm = norm_name(&raw.name);
    let website = raw.website.as_deref().and_then(normalize_url);
    let domain = website.as_deref().and_then(domain_of);
    let phone = raw.phone.as_deref().and_then(|ph| phone_e164(ph, &raw.country));
    let email = raw.email.as_deref().and_then(clean_email);
    if raw.sector.is_none() {
        raw.sector = raw.sector_code.as_deref().and_then(classify::from_naf).map(str::to_string).or_else(|| classify::from_text(&format!("{} {}", raw.name, raw.activity.clone().unwrap_or_default())).map(str::to_string));
    }
    let kind = raw.kind.clone().unwrap_or_else(|| "company".into());

    let found = find_company(tx, &raw, &norm, domain.as_deref(), phone.as_deref()).map_err(|e| e.to_string())?;
    let fields: Vec<(&str, Option<String>)> = vec![
        ("name", Some(raw.name.clone())),
        ("legal_id", non_empty(&raw.legal_id)),
        ("legal_id_kind", non_empty(&raw.legal_id_kind)),
        ("sector", non_empty(&raw.sector)),
        ("sector_code", non_empty(&raw.sector_code)),
        ("size", non_empty(&raw.size)),
        ("activity", non_empty(&raw.activity)),
        ("region", non_empty(&raw.region)),
        ("governorate", non_empty(&raw.governorate)),
        ("delegation", non_empty(&raw.delegation)),
        ("city", non_empty(&raw.city)),
        ("address", non_empty(&raw.address)),
        ("postcode", non_empty(&raw.postcode)),
        ("website", website.clone()),
        ("domain", domain.clone()),
        ("phone", phone.clone()),
        ("email", email.clone()),
        ("linkedin", non_empty(&raw.linkedin)),
        ("description", non_empty(&raw.description)),
        ("careers_url", non_empty(&raw.careers_url)),
    ];

    let (id, created, mut changed) = match found {
        None => {
            tx.execute(
                "INSERT INTO companies(name, norm_name, legal_id, legal_id_kind, sector, sector_code, size, activity, kind, country, region, governorate, delegation, city, address, postcode, lat, lon, website, domain, phone, email, linkedin, description, hiring, careers_url, classified_by, created, updated)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22,?23,?24,?25,?26,?27,?28,?28)",
                params![
                    raw.name, norm, non_empty(&raw.legal_id), non_empty(&raw.legal_id_kind), non_empty(&raw.sector), non_empty(&raw.sector_code), non_empty(&raw.size), non_empty(&raw.activity), kind, raw.country,
                    non_empty(&raw.region), non_empty(&raw.governorate), non_empty(&raw.delegation), non_empty(&raw.city), non_empty(&raw.address), non_empty(&raw.postcode), raw.lat, raw.lon, website, domain, phone, email,
                    non_empty(&raw.linkedin), non_empty(&raw.description), raw.hiring as i64, non_empty(&raw.careers_url), raw.sector.as_ref().map(|_| "rules"), p.at
                ],
            )
            .map_err(|e| e.to_string())?;
            (tx.last_insert_rowid(), true, 0usize)
        }
        Some(id) => {
            let current: Company = tx.query_row(&format!("SELECT {COMPANY_COLS} FROM companies c WHERE c.id=?1"), [id], company_row).map_err(|e| e.to_string())?;
            let mut changed = 0;
            for (field, value) in &fields {
                let Some(value) = value else { continue };
                let old = current_field(&current, field);
                match old.as_deref() {
                    None | Some("") => {
                        tx.execute(&format!("UPDATE companies SET {field}=?1 WHERE id=?2"), params![value, id]).map_err(|e| e.to_string())?;
                        changed += 1;
                    }
                    Some(o) if o == value => {}
                    Some(o) => {
                        // A source changing its own value is a real change.
                        let before = last_value_from(tx, "company", id, field, &p.source_id).map_err(|e| e.to_string())?;
                        if before.as_deref() == Some(o) && *field != "name" {
                            tx.execute(&format!("UPDATE companies SET {field}=?1 WHERE id=?2"), params![value, id]).map_err(|e| e.to_string())?;
                            history(tx, "company", id, field, Some(o), value, p).map_err(|e| e.to_string())?;
                            changed += 1;
                        }
                    }
                }
            }
            if current.lat.is_none() && raw.lat.is_some() {
                tx.execute("UPDATE companies SET lat=?1, lon=?2 WHERE id=?3", params![raw.lat, raw.lon, id]).map_err(|e| e.to_string())?;
            }
            if raw.hiring && !current.hiring {
                tx.execute("UPDATE companies SET hiring=1 WHERE id=?1", [id]).map_err(|e| e.to_string())?;
                history(tx, "company", id, "hiring", Some("no"), "yes", p).map_err(|e| e.to_string())?;
                changed += 1;
            }
            if kind != "company" && current.kind == "company" {
                tx.execute("UPDATE companies SET kind=?1 WHERE id=?2", params![kind, id]).map_err(|e| e.to_string())?;
            }
            (id, false, changed)
        }
    };
    for (field, value) in &fields {
        if let Some(v) = value {
            evidence(tx, "company", id, field, v, p).map_err(|e| e.to_string())?;
        }
    }
    for c in raw.contacts {
        if upsert_contact(tx, Some(id), c, &raw.country, p)? {
            changed += 1;
        }
    }
    if changed > 0 || created {
        tx.execute("UPDATE companies SET updated=?1 WHERE id=?2", params![p.at, id]).map_err(|e| e.to_string())?;
    }
    Ok((id, created, changed))
}

fn current_field(c: &Company, field: &str) -> Option<String> {
    match field {
        "name" => Some(c.name.clone()),
        "legal_id" => c.legal_id.clone(),
        "legal_id_kind" => c.legal_id_kind.clone(),
        "sector" => c.sector.clone(),
        "sector_code" => c.sector_code.clone(),
        "size" => c.size.clone(),
        "activity" => c.activity.clone(),
        "region" => c.region.clone(),
        "governorate" => c.governorate.clone(),
        "delegation" => c.delegation.clone(),
        "city" => c.city.clone(),
        "address" => c.address.clone(),
        "postcode" => c.postcode.clone(),
        "website" => c.website.clone(),
        "domain" => c.domain.clone(),
        "phone" => c.phone.clone(),
        "email" => c.email.clone(),
        "linkedin" => c.linkedin.clone(),
        "description" => c.description.clone(),
        "careers_url" => c.careers_url.clone(),
        _ => None,
    }
}

/// Adds or updates a contact. Returns true when something new was saved.
pub fn upsert_contact(tx: &Transaction, company_id: Option<i64>, c: RawContact, country: &str, p: &Prov) -> Result<bool, String> {
    let email = c.email.as_deref().and_then(clean_email);
    let name = c.name.split_whitespace().collect::<Vec<_>>().join(" ");
    if email.is_none() && name.is_empty() {
        return Ok(false);
    }
    let role_kind = c.role_kind.clone().unwrap_or_else(|| classify::role_kind(&c.role).to_string());
    let email_kind = email.as_deref().map(|e| c.email_kind.clone().unwrap_or_else(|| classify::email_kind(e).to_string()));
    let role_kind = if role_kind == "other" && email_kind.as_deref() == Some("hr") { "hr".to_string() } else { role_kind };
    let phone = c.phone.as_deref().and_then(|ph| phone_e164(ph, country));
    let opted: bool = match email.as_deref() {
        Some(e) => is_opted_out(tx, e).map_err(|e| e.to_string())?,
        None => false,
    };
    let existing: Option<i64> = match (&email, company_id) {
        (Some(e), _) => tx.query_row("SELECT id FROM contacts WHERE email=?1", [e], |r| r.get(0)).optional(),
        (None, Some(cid)) => tx.query_row("SELECT id FROM contacts WHERE company_id=?1 AND lower(name)=lower(?2) AND email IS NULL", params![cid, name], |r| r.get(0)).optional(),
        (None, None) => Ok(None),
    }
    .map_err(|e| e.to_string())?;
    let id = match existing {
        Some(id) => {
            tx.execute(
                "UPDATE contacts SET name=CASE WHEN name='' THEN ?1 ELSE name END, role=CASE WHEN role='' THEN ?2 ELSE role END, phone=COALESCE(phone, ?3), linkedin=COALESCE(linkedin, ?4), company_id=COALESCE(company_id, ?5), updated=?6 WHERE id=?7",
                params![name, c.role, phone, c.linkedin, company_id, p.at, id],
            )
            .map_err(|e| e.to_string())?;
            id
        }
        None => {
            tx.execute(
                "INSERT INTO contacts(company_id, name, role, role_kind, email, email_kind, phone, linkedin, opted_out, created, updated) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?10)",
                params![company_id, name, c.role, role_kind, email, email_kind, phone, c.linkedin, opted as i64, p.at],
            )
            .map_err(|e| e.to_string())?;
            tx.last_insert_rowid()
        }
    };
    for (field, value) in [("name", Some(name.clone())), ("role", Some(c.role.clone())), ("email", email.clone()), ("phone", phone)] {
        if let Some(v) = value {
            evidence(tx, "contact", id, field, &v, p).map_err(|e| e.to_string())?;
        }
    }
    Ok(existing.is_none())
}

pub fn is_opted_out(tx: &rusqlite::Connection, email: &str) -> rusqlite::Result<bool> {
    let email = email.trim().to_ascii_lowercase();
    let domain = email.split('@').nth(1).unwrap_or("").to_string();
    let n: i64 = tx.query_row("SELECT COUNT(*) FROM optouts WHERE value=?1 OR (kind='domain' AND value=?2)", params![email, domain], |r| r.get(0))?;
    Ok(n > 0)
}

// ---------- jobs, tenders, signals ----------

fn stable_id(parts: &[&str]) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    for p in parts {
        h.update(fold(p).as_bytes());
        h.update([0]);
    }
    crate::db::hex(&h.finalize())[..20].to_string()
}

pub fn upsert_job(tx: &Transaction, raw: RawJob, p: &Prov) -> Result<bool, String> {
    let title = raw.title.split_whitespace().collect::<Vec<_>>().join(" ");
    if title.len() < 2 {
        return Ok(false);
    }
    let country = raw.country.clone().unwrap_or_default();
    let ext = raw.external_id.clone().or_else(|| raw.url.clone()).unwrap_or_else(|| stable_id(&[&title, &raw.company_name, raw.location.as_deref().unwrap_or("")]));
    let exists: Option<i64> = tx.query_row("SELECT id FROM jobs WHERE source_id=?1 AND external_id=?2", params![p.source_id, ext], |r| r.get(0)).optional().map_err(|e| e.to_string())?;
    if exists.is_some() {
        return Ok(false);
    }
    // A job offer is a strong hiring signal for its company.
    let company_id = if raw.company_name.trim().len() >= 2 && !country.is_empty() {
        let rc = RawCompany {
            name: raw.company_name.clone(),
            country: country.clone(),
            region: raw.region.clone(),
            city: raw.location.clone(),
            website: raw.company_website.clone(),
            lat: raw.lat,
            lon: raw.lon,
            hiring: true,
            ..Default::default()
        };
        upsert_company(tx, rc, p).ok().map(|(id, _, _)| id)
    } else {
        None
    };
    tx.execute(
        "INSERT INTO jobs(company_id, company_name, title, location, country, region, contract, remote, url, posted_at, description, salary, contact_email, source_id, external_id, created) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16)",
        params![company_id, raw.company_name, title, raw.location, raw.country, raw.region, raw.contract, raw.remote, raw.url, raw.posted_at, raw.description.map(|d| d.chars().take(8000).collect::<String>()), raw.salary, raw.contact_email.as_deref().and_then(clean_email), p.source_id, ext, p.at],
    )
    .map_err(|e| e.to_string())?;
    let id = tx.last_insert_rowid();
    evidence(tx, "job", id, "title", &title, p).map_err(|e| e.to_string())?;
    if let (Some(cid), Some(email)) = (company_id, raw.contact_email.as_deref().and_then(clean_email)) {
        upsert_contact(tx, Some(cid), RawContact { email: Some(email), role: "Recruitment".into(), role_kind: Some("recruiter".into()), ..Default::default() }, &country, p)?;
    }
    Ok(true)
}

pub fn upsert_tender(tx: &Transaction, raw: RawTender, p: &Prov) -> Result<bool, String> {
    if raw.title.trim().len() < 3 {
        return Ok(false);
    }
    let ext = raw.external_id.clone().or_else(|| raw.reference.clone()).or_else(|| raw.url.clone()).unwrap_or_else(|| stable_id(&[&raw.title, &raw.buyer]));
    let n = tx
        .execute(
            "INSERT OR IGNORE INTO tenders(buyer, title, reference, deadline, url, country, region, category, amount, published_at, source_id, external_id, created) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)",
            params![raw.buyer, raw.title.trim(), raw.reference, raw.deadline, raw.url, raw.country, raw.region, raw.category, raw.amount, raw.published_at, p.source_id, ext, p.at],
        )
        .map_err(|e| e.to_string())?;
    Ok(n > 0)
}

/// Saves a news item and links it to a known company named in its title.
pub fn upsert_signal(tx: &Transaction, raw: RawSignal, p: &Prov) -> Result<bool, String> {
    if raw.title.trim().is_empty() || raw.url.trim().is_empty() {
        return Ok(false);
    }
    let text = format!("{} {}", raw.title, raw.summary.clone().unwrap_or_default());
    let kind = classify::signal_kind(&text);
    let by_id: Option<i64> = match raw.legal_id.as_deref() {
        Some(id) => tx.query_row("SELECT id FROM companies WHERE legal_id=?1", [id], |r| r.get(0)).optional().map_err(|e| e.to_string())?,
        None => None,
    };
    let company_id = match by_id {
        Some(id) => Some(id),
        None => match_company_in_text(tx, &raw.title).map_err(|e| e.to_string())?,
    };
    let n = tx
        .execute(
            "INSERT OR IGNORE INTO signals(title, url, summary, kind, published_at, country, company_id, source_id, created) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![raw.title.trim(), raw.url.trim(), raw.summary.map(|s| s.chars().take(1200).collect::<String>()), kind, raw.published_at, raw.country, company_id, p.source_id, p.at],
        )
        .map_err(|e| e.to_string())?;
    if n > 0 && kind == "hiring"
        && let Some(cid) = company_id
    {
        tx.execute("UPDATE companies SET hiring=1 WHERE id=?1", [cid]).map_err(|e| e.to_string())?;
    }
    Ok(n > 0)
}

/// Entity matching for free text: tries every run of 1 to 4 words as a known name.
pub fn match_company_in_text(tx: &rusqlite::Connection, text: &str) -> rusqlite::Result<Option<i64>> {
    let words: Vec<String> = norm_name(text).split_whitespace().map(str::to_string).collect();
    let mut grams: Vec<String> = Vec::new();
    for n in (1..=4).rev() {
        for w in words.windows(n) {
            let g = w.join(" ");
            if g.len() >= 5 && !classify::is_generic_word(&g) {
                grams.push(g);
            }
        }
    }
    for g in grams.iter().take(80) {
        if let Some(id) = tx.query_row("SELECT id FROM companies WHERE norm_name=?1 LIMIT 1", [g], |r| r.get(0)).optional()? {
            return Ok(Some(id));
        }
    }
    Ok(None)
}

pub fn save_items(tx: &Transaction, items: Vec<Item>, p: &Prov) -> Tally {
    let mut t = Tally::default();
    for item in items {
        t.found += 1;
        let r = match item {
            Item::Company(c) => upsert_company(tx, c, p).map(|(_, created, changed)| (created, changed > 0)),
            Item::Job(j) => upsert_job(tx, j, p).map(|n| (n, false)),
            Item::Tender(x) => upsert_tender(tx, x, p).map(|n| (n, false)),
            Item::Signal(s) => upsert_signal(tx, s, p).map(|n| (n, false)),
        };
        match r {
            Ok((true, _)) => t.created += 1,
            Ok((false, true)) => t.updated += 1,
            _ => {}
        }
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    #[test]
    fn names_match_without_legal_forms_and_accents() {
        assert_eq!(norm_name("Société TUNISIENNE d'Électronique SARL"), "tunisienne d electronique");
        assert_eq!(norm_name("STE Délice S.A."), "delice");
        assert_eq!(norm_name("SA"), "sa");
    }

    #[test]
    fn phones_and_emails_are_validated() {
        assert_eq!(phone_e164("71 234 567", "TN").as_deref(), Some("+21671234567"));
        assert_eq!(phone_e164("+216 98 765 432", "TN").as_deref(), Some("+21698765432"));
        assert_eq!(phone_e164("01 23 45 67 89", "FR").as_deref(), Some("+33123456789"));
        assert_eq!(phone_e164("+33 6 12 34 56 78", "FR").as_deref(), Some("+33612345678"));
        assert_eq!(phone_e164("123", "FR"), None);
        assert_eq!(clean_email("mailto:RH@Exemple-Sarl.tn?subject=x").as_deref(), Some("rh@exemple-sarl.tn"));
        assert_eq!(clean_email("logo@2x.png"), None);
        assert_eq!(domain_of("https://www.acme.tn/contact").as_deref(), Some("acme.tn"));
        assert_eq!(domain_of("facebook.com/acme"), None);
    }

    fn prov(source: &str, at: i64) -> Prov {
        Prov { source_id: source.into(), url: format!("https://{source}.example/x"), snippet: None, at }
    }

    #[test]
    fn same_company_from_two_sources_is_merged_with_provenance() {
        let db = Db::memory().unwrap();
        db.tx(|tx| {
            let a = RawCompany { name: "Acme Tunisie SARL".into(), country: "TN".into(), governorate: Some("Tunis".into()), website: Some("acme.tn".into()), ..Default::default() };
            let (id1, created, _) = upsert_company(tx, a, &prov("osm", 1))?;
            assert!(created);
            let b = RawCompany { name: "ACME TUNISIE".into(), country: "TN".into(), governorate: Some("Tunis".into()), phone: Some("71 000 111".into()), website: Some("https://www.acme.tn/".into()), ..Default::default() };
            let (id2, created, changed) = upsert_company(tx, b, &prov("web", 2))?;
            assert_eq!(id1, id2, "matched by domain");
            assert!(!created);
            assert_eq!(changed, 1, "phone was added");
            let sources: i64 = tx.query_row("SELECT COUNT(DISTINCT source_id) FROM evidence WHERE entity='company' AND entity_id=?1", [id1], |r| r.get(0)).unwrap();
            assert_eq!(sources, 2);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn a_source_changing_its_own_value_is_history_another_source_is_not() {
        let db = Db::memory().unwrap();
        db.tx(|tx| {
            let mk = |phone: &str| RawCompany { name: "Beta Industries".into(), legal_id: Some("123456789".into()), country: "FR".into(), phone: Some(phone.into()), ..Default::default() };
            let (id, _, _) = upsert_company(tx, mk("01 00 00 00 01"), &prov("sirene", 1))?;
            upsert_company(tx, mk("01 00 00 00 02"), &prov("other", 2))?;
            let phone: String = tx.query_row("SELECT phone FROM companies WHERE id=?1", [id], |r| r.get(0)).unwrap();
            assert_eq!(phone, "+33100000001", "another source does not overwrite");
            upsert_company(tx, mk("01 00 00 00 03"), &prov("sirene", 3))?;
            let phone: String = tx.query_row("SELECT phone FROM companies WHERE id=?1", [id], |r| r.get(0)).unwrap();
            assert_eq!(phone, "+33100000003", "the same source updated its value");
            let changes: i64 = tx.query_row("SELECT COUNT(*) FROM history WHERE entity_id=?1 AND field='phone'", [id], |r| r.get(0)).unwrap();
            assert_eq!(changes, 1);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn jobs_create_hiring_companies_and_signals_link() {
        let db = Db::memory().unwrap();
        db.tx(|tx| {
            let j = RawJob { title: "Développeur React".into(), company_name: "Gamma Soft".into(), country: Some("TN".into()), external_id: Some("1".into()), contact_email: Some("jobs@gammasoft.tn".into()), ..Default::default() };
            assert!(upsert_job(tx, j.clone(), &prov("board", 1))?);
            assert!(!upsert_job(tx, j, &prov("board", 2))?, "same offer is not added twice");
            let (hiring, hr): (i64, i64) = tx.query_row("SELECT hiring, (SELECT COUNT(*) FROM contacts WHERE role_kind='recruiter') FROM companies WHERE norm_name='gamma soft'", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
            assert_eq!((hiring, hr), (1, 1));
            let s = RawSignal { title: "Gamma Soft recrute 20 ingénieurs à Sfax".into(), url: "https://news.example/1".into(), ..Default::default() };
            assert!(upsert_signal(tx, s, &prov("news", 3))?);
            let (kind, linked): (String, Option<i64>) = tx.query_row("SELECT kind, company_id FROM signals", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
            assert_eq!(kind, "hiring");
            assert!(linked.is_some());
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn opted_out_addresses_stay_opted_out() {
        let db = Db::memory().unwrap();
        db.tx(|tx| {
            tx.execute("INSERT INTO optouts(value, kind, at) VALUES ('rh@delta.fr','email',1)", []).unwrap();
            let c = RawCompany { name: "Delta".into(), country: "FR".into(), contacts: vec![RawContact { email: Some("RH@delta.fr".into()), ..Default::default() }], ..Default::default() };
            upsert_company(tx, c, &prov("web", 1))?;
            let o: i64 = tx.query_row("SELECT opted_out FROM contacts", [], |r| r.get(0)).unwrap();
            assert_eq!(o, 1);
            Ok(())
        })
        .unwrap();
    }
}
