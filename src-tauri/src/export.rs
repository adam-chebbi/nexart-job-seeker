//! Export Center (Excel, CSV, JSON) and manual imports (CSV, JSON).
//! Exports carry the provenance: each company row lists its sources.

use rusqlite::params_from_iter;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::path::Path;

use crate::db::{Db, now_ms};
use crate::normalize::{self, Item, Prov, RawCompany, RawContact, RawJob, Tally};
use crate::search::{CompanyFilter, company_where};

pub struct Table {
    pub headers: Vec<String>,
    pub rows: Vec<Vec<Value>>,
}

pub fn table(db: &Db, kind: &str, filter: &CompanyFilter) -> Result<Table, String> {
    let mut args = Vec::new();
    let w = company_where(filter, &mut args);
    let (headers, sql): (&[&str], String) = match kind {
        "companies" => (
            &["Name", "Legal ID", "Sector", "Size", "Kind", "Country", "Area", "Delegation / commune", "City", "Address", "Postcode", "Latitude", "Longitude", "Website", "Phone", "Email", "HR emails", "Hiring", "Score", "Status", "Notes", "Sources", "Updated"],
            format!(
                "SELECT c.name, c.legal_id, c.sector, c.size, c.kind, c.country, c.governorate, c.delegation, c.city, c.address, c.postcode, c.lat, c.lon, c.website, c.phone, c.email,
                 (SELECT group_concat(k.email, '; ') FROM contacts k WHERE k.company_id=c.id AND k.role_kind IN ('hr','recruiter') AND k.email IS NOT NULL AND k.opted_out=0),
                 c.hiring, c.score, c.status, c.notes,
                 (SELECT group_concat(DISTINCT COALESCE(s.name, e.source_id)) FROM evidence e LEFT JOIN sources s ON s.id=e.source_id WHERE e.entity='company' AND e.entity_id=c.id),
                 datetime(c.updated/1000,'unixepoch')
                 FROM companies c WHERE {w} ORDER BY c.score DESC"
            ),
        ),
        "contacts" => (
            &["Company", "Name", "Role", "Role kind", "Email", "Email kind", "Phone", "LinkedIn", "Source URL", "Collected"],
            format!(
                "SELECT c.name, k.name, k.role, k.role_kind, k.email, k.email_kind, k.phone, k.linkedin,
                 (SELECT e.url FROM evidence e WHERE e.entity='contact' AND e.entity_id=k.id ORDER BY e.extracted_at DESC LIMIT 1), datetime(k.created/1000,'unixepoch')
                 FROM contacts k JOIN companies c ON c.id=k.company_id WHERE k.opted_out=0 AND {w} ORDER BY c.score DESC"
            ),
        ),
        "jobs" => (
            &["Title", "Company", "Location", "Region", "Contract", "Posted", "URL", "Contact email", "Match", "Source"],
            "SELECT j.title, j.company_name, j.location, j.region, j.contract, datetime(j.posted_at/1000,'unixepoch'), j.url, j.contact_email, j.match_score, j.source_id FROM jobs j ORDER BY COALESCE(j.posted_at, j.created) DESC".to_string(),
        ),
        "tenders" => (
            &["Title", "Buyer", "Reference", "Region", "Category", "Published", "Deadline", "URL", "Source"],
            "SELECT title, buyer, reference, region, category, datetime(published_at/1000,'unixepoch'), datetime(deadline/1000,'unixepoch'), url, source_id FROM tenders ORDER BY COALESCE(published_at, created) DESC".to_string(),
        ),
        _ => return Err(format!("Unknown export: {kind}")),
    };
    let uses_filter = matches!(kind, "companies" | "contacts");
    let rows = db.with(|c| {
        let mut st = c.prepare(&sql)?;
        let n = headers.len();
        let map = |r: &rusqlite::Row| -> rusqlite::Result<Vec<Value>> {
            (0..n)
                .map(|i| {
                    Ok(match r.get_ref(i)? {
                        rusqlite::types::ValueRef::Null => Value::Null,
                        rusqlite::types::ValueRef::Integer(x) => json!(x),
                        rusqlite::types::ValueRef::Real(x) => json!(x),
                        rusqlite::types::ValueRef::Text(t) => json!(String::from_utf8_lossy(t)),
                        rusqlite::types::ValueRef::Blob(_) => Value::Null,
                    })
                })
                .collect()
        };
        if uses_filter { st.query_map(params_from_iter(args.iter()), map)?.collect::<rusqlite::Result<Vec<_>>>() } else { st.query_map([], map)?.collect::<rusqlite::Result<Vec<_>>>() }
    })?;
    Ok(Table { headers: headers.iter().map(|h| h.to_string()).collect(), rows })
}

fn cell(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

pub fn to_csv(t: &Table) -> String {
    let esc = |s: &str| if s.contains([',', '"', '\n', ';']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() };
    let mut out = String::from("\u{feff}");
    out.push_str(&t.headers.iter().map(|h| esc(h)).collect::<Vec<_>>().join(","));
    out.push_str("\r\n");
    for r in &t.rows {
        out.push_str(&r.iter().map(|v| esc(&cell(v))).collect::<Vec<_>>().join(","));
        out.push_str("\r\n");
    }
    out
}

pub fn to_json(t: &Table) -> Value {
    Value::Array(t.rows.iter().map(|r| Value::Object(t.headers.iter().cloned().zip(r.iter().cloned()).collect::<Map<_, _>>())).collect())
}

pub fn write(db: &Db, kind: &str, filter: &CompanyFilter, format: &str, path: &Path) -> Result<usize, String> {
    let t = table(db, kind, filter)?;
    match format {
        "csv" => std::fs::write(path, to_csv(&t)).map_err(|e| e.to_string())?,
        "json" => std::fs::write(path, serde_json::to_string_pretty(&to_json(&t)).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?,
        "xlsx" => {
            use rust_xlsxwriter::{Format, Workbook};
            let mut wb = Workbook::new();
            let ws = wb.add_worksheet();
            ws.set_name(kind).map_err(|e| e.to_string())?;
            let bold = Format::new().set_bold();
            for (c, h) in t.headers.iter().enumerate() {
                ws.write_string_with_format(0, c as u16, h, &bold).map_err(|e| e.to_string())?;
            }
            for (r, row) in t.rows.iter().enumerate() {
                for (c, v) in row.iter().enumerate() {
                    let (r, c) = ((r + 1) as u32, c as u16);
                    match v {
                        Value::Number(n) => ws.write_number(r, c, n.as_f64().unwrap_or(0.0)).map(|_| ()),
                        Value::Null => Ok(()),
                        other => ws.write_string(r, c, cell(other)).map(|_| ()),
                    }
                    .map_err(|e| e.to_string())?;
                }
            }
            ws.set_freeze_panes(1, 0).map_err(|e| e.to_string())?;
            ws.autofit();
            wb.save(path).map_err(|e| e.to_string())?;
        }
        _ => return Err("Choose Excel, CSV or JSON.".into()),
    }
    db.audit("user", "export", &format!("{} {kind} rows as {format} to {}", t.rows.len(), path.display()));
    Ok(t.rows.len())
}

// ---------- imports ----------

/// A small CSV reader: commas or semicolons, quotes, line breaks inside quotes.
pub fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let text = text.trim_start_matches('\u{feff}');
    let first = text.lines().next().unwrap_or("");
    let sep = if first.matches(';').count() > first.matches(',').count() { ';' } else { ',' };
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, quoted) {
            ('"', true) if chars.peek() == Some(&'"') => {
                field.push('"');
                chars.next();
            }
            ('"', true) => quoted = false,
            ('"', false) if field.is_empty() => quoted = true,
            (c, false) if c == sep => row.push(std::mem::take(&mut field)),
            ('\r', false) => {}
            ('\n', false) => {
                row.push(std::mem::take(&mut field));
                if row.iter().any(|f| !f.trim().is_empty()) {
                    rows.push(std::mem::take(&mut row));
                } else {
                    row.clear();
                }
            }
            (c, _) => field.push(c),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSpec {
    /// csv or json
    pub format: String,
    pub text: String,
    /// company or job
    pub target: String,
    pub country: String,
    /// Our field name → the file's column name.
    pub mapping: BTreeMap<String, String>,
    pub label: String,
}

/// The columns of a file, for the mapping screen.
pub fn columns(format: &str, text: &str) -> Vec<String> {
    match format {
        "json" => serde_json::from_str::<Value>(text).ok().and_then(|v| v.as_array().and_then(|a| a.first()).and_then(Value::as_object).map(|o| o.keys().cloned().collect())).unwrap_or_default(),
        _ => parse_csv(text).into_iter().next().unwrap_or_default(),
    }
}

pub fn records(format: &str, text: &str) -> Vec<BTreeMap<String, String>> {
    match format {
        "json" => serde_json::from_str::<Value>(text)
            .ok()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|o| o.as_object().map(|m| m.iter().map(|(k, v)| (k.clone(), cell(v))).collect()))
            .collect(),
        _ => {
            let mut rows = parse_csv(text).into_iter();
            let Some(head) = rows.next() else { return vec![] };
            rows.map(|r| head.iter().cloned().zip(r).collect()).collect()
        }
    }
}

pub fn import(db: &Db, spec: &ImportSpec) -> Result<Tally, String> {
    let get = |row: &BTreeMap<String, String>, field: &str| spec.mapping.get(field).and_then(|col| row.get(col)).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let items: Vec<Item> = records(&spec.format, &spec.text)
        .iter()
        .filter_map(|row| match spec.target.as_str() {
            "job" => Some(Item::Job(RawJob { title: get(row, "title")?, company_name: get(row, "company").unwrap_or_default(), location: get(row, "location"), country: Some(spec.country.clone()), url: get(row, "url"), contract: get(row, "contract"), contact_email: get(row, "email"), description: get(row, "description"), ..Default::default() })),
            _ => Some(Item::Company(RawCompany {
                name: get(row, "name")?,
                country: spec.country.clone(),
                legal_id: get(row, "legalId"),
                governorate: get(row, "area"),
                delegation: get(row, "delegation"),
                city: get(row, "city"),
                address: get(row, "address"),
                website: get(row, "website"),
                phone: get(row, "phone"),
                email: get(row, "email"),
                activity: get(row, "activity"),
                description: get(row, "description"),
                lat: get(row, "lat").and_then(|v| v.replace(',', ".").parse().ok()),
                lon: get(row, "lon").and_then(|v| v.replace(',', ".").parse().ok()),
                contacts: match (get(row, "contactEmail"), get(row, "contactName")) {
                    (None, None) => vec![],
                    (email, name) => vec![RawContact { email, name: name.unwrap_or_default(), role: get(row, "contactRole").unwrap_or_default(), ..Default::default() }],
                },
                ..Default::default()
            })),
        })
        .collect();
    if items.is_empty() {
        return Err("No rows could be read. Check that the name column is mapped.".into());
    }
    let p = Prov { source_id: "import".into(), url: format!("import:{}", spec.label), snippet: None, at: now_ms() };
    let t = db.tx(|tx| Ok(normalize::save_items(tx, items, &p)))?;
    db.audit("user", "import", &format!("{}: {} rows, {} new, {} updated", spec.label, t.found, t.created, t.updated));
    crate::scoring::rescore_all(db)?;
    Ok(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_round_trip_and_import() {
        let rows = parse_csv("name;email;city\n\"Acme; SA\";rh@acme.tn;Tunis\n\"Say \"\"hi\"\"\";;\"Sfax\nCentre\"\n");
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[1][0], "Acme; SA");
        assert_eq!(rows[2][0], "Say \"hi\"");
        assert_eq!(rows[2][2], "Sfax\nCentre");
        let db = Db::memory().unwrap();
        let mut mapping = BTreeMap::new();
        mapping.insert("name".to_string(), "name".to_string());
        mapping.insert("contactEmail".to_string(), "email".to_string());
        mapping.insert("city".to_string(), "city".to_string());
        let t = import(&db, &ImportSpec { format: "csv".into(), text: "name,email,city\nAcme,rh@acme.tn,Tunis\nBeta,,Sfax\n".into(), target: "company".into(), country: "TN".into(), mapping, label: "test.csv".into() }).unwrap();
        assert_eq!(t.created, 2);
        let tb = table(&db, "companies", &CompanyFilter::default()).unwrap();
        assert_eq!(tb.rows.len(), 2);
        let csv = to_csv(&tb);
        assert!(csv.contains("rh@acme.tn"), "HR emails are exported");
        assert!(csv.contains(",import,"), "provenance is exported");
        assert_eq!(columns("json", r#"[{"a":1,"b":2}]"#), vec!["a", "b"]);
    }
}
