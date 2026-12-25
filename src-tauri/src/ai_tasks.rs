//! The few places where AI helps, each written to spend few tokens:
//! compact inputs, JSON outputs with a fixed shape, answer caps, batches,
//! and the response cache. Everything else in the app works without AI.

use rusqlite::{OptionalExtension, params};
use serde_json::{Value, json};

use crate::activity::TaskHandle;
use crate::ai::{self, AiTask, extract_json};
use crate::classify::SECTORS;
use crate::AppCore;

/// Reads a CV into structured fields. The rule-based reader runs first in the
/// interface; this is the optional second pass the user asks for.
pub async fn cv_refine(core: &AppCore, text: &str, task: &TaskHandle) -> Result<Value, String> {
    task.step("Reading your CV with AI", "One request with your CV text; the answer is a fixed list of fields you will check before anything is saved.");
    let t = AiTask {
        purpose: "cv",
        system: "Extract this CV into JSON with exactly these keys: fullName, headline, email, phone, city, linkedin, summary (max 40 words), skills (array, max 25 short items), languages (array of strings like \"Anglais (B2)\"), yearsExperience (number), experiences (array of {title, company, start, end, place}), education (array of {degree, school, year}). Dates as YYYY-MM or YYYY; end may be \"present\". Use only what the CV says; unknown → \"\" or []. The CV may be French or English: keep its language. Reply with JSON only.".into(),
        user: text.to_string(),
        max_tokens: 1400,
    };
    let r = ai::run(&core.ai, &core.db, t, false, Some(task)).await?;
    extract_json(&r.text).filter(Value::is_object).ok_or_else(|| "The AI answer was not readable. Your rule-based results are kept; you can try again.".into())
}

/// Tailoring advice for one company (and job offer): CV headline, skills to
/// put first, keywords, and a complete letter.
pub async fn suggest(core: &AppCore, company_id: i64, job_id: Option<i64>, lang: &str, fresh: bool, task: &TaskHandle) -> Result<Value, String> {
    let (company, job): (Value, Option<Value>) = core.db.with(|c| {
        let co = c.query_row(
            "SELECT name, COALESCE(sector,''), COALESCE(activity,''), COALESCE(city,''), COALESCE(size,''), substr(COALESCE(description,''),1,400), (SELECT group_concat(title, ' | ') FROM (SELECT title FROM signals WHERE company_id=?1 ORDER BY created DESC LIMIT 3)) FROM companies WHERE id=?1",
            [company_id],
            |r| Ok(json!({ "name": r.get::<_, String>(0)?, "sector": r.get::<_, String>(1)?, "activity": r.get::<_, String>(2)?, "city": r.get::<_, String>(3)?, "size": r.get::<_, String>(4)?, "about": r.get::<_, String>(5)?, "news": r.get::<_, Option<String>>(6)? })),
        )?;
        let job = match job_id {
            Some(j) => c.query_row("SELECT title, COALESCE(contract,''), substr(COALESCE(description,''),1,1800) FROM jobs WHERE id=?1", [j], |r| Ok(json!({ "title": r.get::<_, String>(0)?, "contract": r.get::<_, String>(1)?, "description": r.get::<_, String>(2)? }))).optional()?,
            None => None,
        };
        Ok((co, job))
    })?;
    let p: Value = core.db.get_setting("profile").unwrap_or(Value::Null);
    let me = json!({
        "headline": p.get("headline"), "summary": p.get("summary"), "skills": p.get("skills"),
        "years": p.get("yearsExperience"), "roles": p.get("targetRoles"),
        "experiences": p.get("experiences").and_then(Value::as_array).map(|a| a.iter().take(4).map(|e| json!({ "title": e.get("title"), "company": e.get("company"), "start": e.get("start"), "end": e.get("end") })).collect::<Vec<_>>()),
    });
    let lang_name = if lang == "en" { "English" } else { "French" };
    task.step(format!("Tailoring for {}", company["name"].as_str().unwrap_or("")), "One request: the company's facts and a short summary of your profile; the answer is advice and a letter you can edit.");
    let t = AiTask {
        purpose: "tailor",
        system: format!(
            "You are a careful career coach. In {lang_name}, return JSON with keys: subject (email subject, max 9 words), headline (CV title for this company, max 10 words), summary (CV summary, max 45 words), highlight (3-6 of the candidate's existing skills to put first), addKeywords (words from the job text the CV lacks; only those a candidate could truthfully have; may be empty), letter (a spontaneous application letter of max 200 words: specific to the company, concrete, no clichés, ends with an offer to talk). Never invent experience, numbers or facts. JSON only."
        ),
        user: json!({ "company": company, "job": job, "candidate": me }).to_string(),
        max_tokens: 900,
    };
    let r = ai::run(&core.ai, &core.db, t, fresh, Some(task)).await?;
    let mut v = extract_json(&r.text).filter(Value::is_object).ok_or("The AI answer was not readable. Try again.")?;
    v["model"] = json!(r.model);
    v["cached"] = json!(r.cached);
    Ok(v)
}

/// Sectors for companies the rules could not place, 40 per request.
pub async fn classify_unknown(core: &AppCore, task: &TaskHandle) -> Result<usize, String> {
    let rows: Vec<(i64, String, String)> = core.db.with(|c| {
        let mut st = c.prepare("SELECT id, name, substr(COALESCE(activity,'') || ' ' || COALESCE(description,''),1,90) FROM companies WHERE sector IS NULL AND opted_out=0 ORDER BY score DESC LIMIT 200")?;
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect()
    })?;
    if rows.is_empty() {
        task.step("Nothing to classify", "Every company already has a sector.");
        return Ok(0);
    }
    let ids: Vec<&str> = SECTORS.iter().map(|(id, _)| *id).collect();
    let mut done = 0;
    for (n, chunk) in rows.chunks(40).enumerate() {
        if task.stopped() {
            break;
        }
        task.progress(n * 40, rows.len());
        task.step(format!("Classifying {} companies", chunk.len()), "Only companies the free rules could not place are sent: one short line each.");
        let lines = chunk.iter().map(|(id, name, info)| format!("{id}|{name}|{}", info.trim())).collect::<Vec<_>>().join("\n");
        let t = AiTask {
            purpose: "classify",
            system: format!("Give each company one sector id from: {}, other. Input lines are id|name|info. Reply with a JSON object mapping id to sector id. Use other when unsure.", ids.join(", ")),
            user: lines,
            max_tokens: 700,
        };
        let r = ai::run(&core.ai, &core.db, t, false, Some(task)).await?;
        let Some(Value::Object(map)) = extract_json(&r.text) else { continue };
        core.db.tx(|tx| {
            for (k, v) in map {
                let (Ok(id), Some(sector)) = (k.parse::<i64>(), v.as_str()) else { continue };
                if sector != "other" && !ids.contains(&sector) {
                    continue;
                }
                done += tx.execute("UPDATE companies SET sector=?1, classified_by='ai' WHERE id=?2 AND sector IS NULL", params![sector, id]).map_err(|e| e.to_string())?;
            }
            Ok(())
        })?;
    }
    crate::scoring::rescore_all(&core.db)?;
    Ok(done)
}
