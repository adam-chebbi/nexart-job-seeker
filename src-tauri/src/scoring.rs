//! Keeps every company's relevance score in step with the profile.

use rusqlite::params;

use crate::classify::{ScoreInput, Targets, score};
use crate::db::Db;

const SQL: &str = "SELECT c.id, c.sector, c.governorate, c.delegation, c.country, c.size, c.hiring, c.phone, c.name || ' ' || COALESCE(c.activity,'') || ' ' || COALESCE(c.description,''), c.score,
  (SELECT COUNT(*) FROM jobs j WHERE j.company_id=c.id),
  (SELECT COUNT(*) FROM contacts k WHERE k.company_id=c.id AND k.email IS NOT NULL AND k.opted_out=0 AND k.role_kind IN ('hr','recruiter')),
  (SELECT COUNT(*) FROM contacts k WHERE k.company_id=c.id AND k.email IS NOT NULL AND k.opted_out=0 AND k.role_kind NOT IN ('hr','recruiter')),
  (SELECT COUNT(*) FROM contacts k WHERE k.company_id=c.id AND k.opted_out=0 AND k.role_kind IN ('founder','executive','manager')),
  EXISTS (SELECT 1 FROM signals s WHERE s.company_id=c.id AND s.kind='risk' AND COALESCE(s.published_at, s.created) > (strftime('%s','now') - 365*86400) * 1000)
  FROM companies c";

struct Row {
    id: i64,
    sector: Option<String>,
    gov: Option<String>,
    del: Option<String>,
    country: String,
    size: Option<String>,
    hiring: bool,
    phone: bool,
    text: String,
    old: i64,
    jobs: i64,
    hr: i64,
    other: i64,
    decision: i64,
    risk: bool,
}

fn read(r: &rusqlite::Row) -> rusqlite::Result<Row> {
    Ok(Row {
        id: r.get(0)?,
        sector: r.get(1)?,
        gov: r.get(2)?,
        del: r.get(3)?,
        country: r.get(4)?,
        size: r.get(5)?,
        hiring: r.get::<_, i64>(6)? != 0,
        phone: r.get::<_, Option<String>>(7)?.is_some(),
        text: r.get(8)?,
        old: r.get(9)?,
        jobs: r.get(10)?,
        hr: r.get(11)?,
        other: r.get(12)?,
        decision: r.get(13)?,
        risk: r.get::<_, i64>(14)? != 0,
    })
}

fn compute(r: &Row, t: &Targets) -> (i64, Vec<String>) {
    score(
        &ScoreInput { sector: r.sector.as_deref(), governorate: r.gov.as_deref(), delegation: r.del.as_deref(), country: &r.country, size: r.size.as_deref(), hiring: r.hiring, jobs: r.jobs, hr_emails: r.hr, other_emails: r.other, has_phone: r.phone, text: r.text.clone(), decision_makers: r.decision, risk: r.risk },
        t,
    )
}

pub fn rescore_all(db: &Db) -> Result<usize, String> {
    rescore_jobs(db)?;
    let t: Targets = db.get_setting("profile").unwrap_or_default();
    db.tx(|tx| {
        let rows: Vec<Row> = {
            let mut st = tx.prepare(SQL).map_err(|e| e.to_string())?;
            st.query_map([], read).map_err(|e| e.to_string())?.collect::<rusqlite::Result<_>>().map_err(|e| e.to_string())?
        };
        let mut n = 0;
        let mut up = tx.prepare("UPDATE companies SET score=?1 WHERE id=?2").map_err(|e| e.to_string())?;
        for r in &rows {
            let (s, _) = compute(r, &t);
            if s != r.old {
                up.execute(params![s, r.id]).map_err(|e| e.to_string())?;
                n += 1;
            }
        }
        Ok(n)
    })
}

fn words(s: &str) -> Vec<String> {
    crate::normalize::fold(s).split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 2 && !["h/f", "f/h", "les", "des", "and", "the", "pour", "avec"].contains(w)).map(str::to_string).collect()
}

/// Same word up to its ending: développeur/développeuse, ingénieur/ingénieure.
fn same_stem(a: &str, b: &str) -> bool {
    let common = a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count();
    let shorter = a.chars().count().min(b.chars().count());
    a == b || (common >= 4 && common as f64 >= 0.75 * shorter as f64)
}

/// How well a job offer fits the profile, 0-100: title against the roles you
/// want (60), your skills found in the offer (40). No AI.
pub fn job_match(title: &str, description: &str, t: &Targets) -> i64 {
    let tw = words(title);
    let title_score = t
        .target_roles
        .iter()
        .map(|r| {
            let rw = words(r);
            if rw.is_empty() {
                return 0.0;
            }
            rw.iter().filter(|w| tw.iter().any(|x| same_stem(x, w))).count() as f64 / rw.len() as f64
        })
        .fold(0.0, f64::max);
    let text = crate::normalize::fold(&format!("{title} {description}"));
    let skills: Vec<String> = t.skills.iter().map(|s| crate::normalize::fold(s)).filter(|s| s.len() > 1).collect();
    let hits = skills.iter().filter(|s| text.contains(s.as_str())).count();
    let skill_score = if skills.is_empty() { 0.0 } else { (hits as f64 / skills.len().min(8) as f64).min(1.0) };
    ((title_score * 60.0) + (skill_score * 40.0)).round() as i64
}

pub fn rescore_jobs(db: &Db) -> Result<usize, String> {
    let t: Targets = db.get_setting("profile").unwrap_or_default();
    db.tx(|tx| {
        let rows: Vec<(i64, String, String, i64)> = {
            let mut st = tx.prepare("SELECT id, title, COALESCE(description,''), match_score FROM jobs").map_err(|e| e.to_string())?;
            st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).map_err(|e| e.to_string())?.collect::<rusqlite::Result<_>>().map_err(|e| e.to_string())?
        };
        let mut n = 0;
        for (id, title, desc, old) in rows {
            let s = job_match(&title, &desc, &t);
            if s != old {
                tx.execute("UPDATE jobs SET match_score=?1 WHERE id=?2", params![s, id]).map_err(|e| e.to_string())?;
                n += 1;
            }
        }
        Ok(n)
    })
}

/// The score of one company and why, for "Why this company".
pub fn reasons(db: &Db, id: i64) -> Result<(i64, Vec<String>), String> {
    let t: Targets = db.get_setting("profile").unwrap_or_default();
    let row = db.with(|c| c.query_row(&format!("{SQL} WHERE c.id=?1"), [id], read))?;
    Ok(compute(&row, &t))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jobs_match_roles_and_skills() {
        let t = Targets { target_roles: vec!["Développeur web".into()], skills: vec!["React".into(), "SQL".into()], ..Default::default() };
        let good = job_match("Développeuse Web React (H/F)", "Stack React, Node, SQL", &t);
        let bad = job_match("Comptable", "Saisie, bilans", &t);
        assert!(good >= 90, "{good}");
        assert_eq!(bad, 0);
    }
}
