//! Spontaneous applications: campaigns, personalized drafts, approval, and a
//! careful sender.
//!
//! Rules that protect you and the people you write to:
//! - Nothing is sent before you approve it (you can approve many at once).
//! - One address is never written to twice by the same campaign, and a
//!   company already contacted in the last 90 days is skipped.
//! - Sending is spread out: a random pause of minutes between emails, only in
//!   working hours, a daily cap, and a 14-day warm-up for a new mailbox.
//! - Every first message carries a one-line way to say "no thanks". A reply
//!   that says so adds the address to the permanent opt-out list.
//! - A follow-up goes once, after the delay you chose, only without reply.

use chrono::{Datelike, Local, Timelike};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::activity::TaskHandle;
use crate::ai::{self, AiTask};
use crate::classify;
use crate::db::{Db, now_ms};
use crate::mail;
use crate::normalize::fold;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Campaign {
    #[serde(default)]
    pub id: i64,
    pub name: String,
    pub lang: String,
    pub subject: String,
    pub body: String,
    pub followup_days: i64,
    pub followup_body: String,
    pub attach_cv: bool,
    /// rules (free) or ai (one short paragraph per company)
    pub personalize: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub created: i64,
    #[serde(default)]
    pub counts: BTreeMap<String, i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub id: i64,
    pub campaign_id: Option<i64>,
    pub company_id: Option<i64>,
    pub company_name: String,
    pub contact_id: Option<i64>,
    pub job_id: Option<i64>,
    pub to_email: String,
    pub to_name: String,
    pub subject: String,
    pub body: String,
    pub kind: String,
    pub status: String,
    pub reason: String,
    pub scheduled_at: Option<i64>,
    pub sent_at: Option<i64>,
    pub replied_at: Option<i64>,
    pub attempts: i64,
    pub error: Option<String>,
    pub created: i64,
}

const MSG_COLS: &str = "m.id, m.campaign_id, m.company_id, COALESCE(c.name,''), m.contact_id, m.job_id, m.to_email, m.to_name, m.subject, m.body, m.kind, m.status, m.reason, m.scheduled_at, m.sent_at, m.replied_at, m.attempts, m.error, m.created";

fn msg_row(r: &rusqlite::Row) -> rusqlite::Result<Message> {
    Ok(Message {
        id: r.get(0)?,
        campaign_id: r.get(1)?,
        company_id: r.get(2)?,
        company_name: r.get(3)?,
        contact_id: r.get(4)?,
        job_id: r.get(5)?,
        to_email: r.get(6)?,
        to_name: r.get(7)?,
        subject: r.get(8)?,
        body: r.get(9)?,
        kind: r.get(10)?,
        status: r.get(11)?,
        reason: r.get(12)?,
        scheduled_at: r.get(13)?,
        sent_at: r.get(14)?,
        replied_at: r.get(15)?,
        attempts: r.get(16)?,
        error: r.get(17)?,
        created: r.get(18)?,
    })
}

pub fn messages_for_company(c: &Connection, company: i64) -> rusqlite::Result<Vec<Message>> {
    let mut st = c.prepare(&format!("SELECT {MSG_COLS} FROM messages m LEFT JOIN companies c ON c.id=m.company_id WHERE m.company_id=?1 ORDER BY m.created DESC"))?;
    st.query_map([company], msg_row)?.collect()
}

pub fn messages(db: &Db, status: Option<&str>, campaign: Option<i64>, limit: i64) -> Result<Vec<Message>, String> {
    db.with(|c| {
        let mut st = c.prepare(&format!(
            "SELECT {MSG_COLS} FROM messages m LEFT JOIN companies c ON c.id=m.company_id WHERE (?1 IS NULL OR m.status=?1) AND (?2 IS NULL OR m.campaign_id=?2) ORDER BY CASE m.status WHEN 'draft' THEN 0 WHEN 'approved' THEN 1 WHEN 'sending' THEN 1 ELSE 2 END, COALESCE(m.sent_at, m.created) DESC LIMIT ?3"
        ))?;
        st.query_map(params![status, campaign, limit], msg_row)?.collect()
    })
}

// ---------- campaigns ----------

pub fn save_campaign(db: &Db, c: &Campaign) -> Result<i64, String> {
    if c.subject.trim().is_empty() || c.body.trim().is_empty() {
        return Err("A campaign needs a subject and a message.".into());
    }
    db.with(|conn| {
        if c.id > 0 {
            conn.execute(
                "UPDATE campaigns SET name=?1, lang=?2, subject=?3, body=?4, followup_days=?5, followup_body=?6, attach_cv=?7, personalize=?8 WHERE id=?9",
                params![c.name, c.lang, c.subject, c.body, c.followup_days, c.followup_body, c.attach_cv as i64, c.personalize, c.id],
            )?;
            Ok(c.id)
        } else {
            conn.execute(
                "INSERT INTO campaigns(name, lang, subject, body, followup_days, followup_body, attach_cv, personalize, status, created) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,'active',?9)",
                params![c.name, c.lang, c.subject, c.body, c.followup_days, c.followup_body, c.attach_cv as i64, c.personalize, now_ms()],
            )?;
            Ok(conn.last_insert_rowid())
        }
    })
}

pub fn campaigns(db: &Db) -> Result<Vec<Campaign>, String> {
    db.with(|c| {
        let mut st = c.prepare("SELECT id, name, lang, subject, body, followup_days, followup_body, attach_cv, personalize, status, created FROM campaigns ORDER BY created DESC")?;
        let mut list: Vec<Campaign> = st
            .query_map([], |r| {
                Ok(Campaign {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    lang: r.get(2)?,
                    subject: r.get(3)?,
                    body: r.get(4)?,
                    followup_days: r.get(5)?,
                    followup_body: r.get(6)?,
                    attach_cv: r.get::<_, i64>(7)? != 0,
                    personalize: r.get(8)?,
                    status: r.get(9)?,
                    created: r.get(10)?,
                    counts: BTreeMap::new(),
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        for camp in &mut list {
            let mut st = c.prepare("SELECT status, COUNT(*) FROM messages WHERE campaign_id=?1 GROUP BY status")?;
            camp.counts = st.query_map([camp.id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        }
        Ok(list)
    })
}

pub fn delete_campaign(db: &Db, id: i64) -> Result<(), String> {
    db.with(|c| {
        c.execute("DELETE FROM messages WHERE campaign_id=?1 AND status IN ('draft','approved')", [id])?;
        let sent: i64 = c.query_row("SELECT COUNT(*) FROM messages WHERE campaign_id=?1", [id], |r| r.get(0))?;
        if sent == 0 {
            c.execute("DELETE FROM campaigns WHERE id=?1", [id])?;
        } else {
            c.execute("UPDATE campaigns SET status='archived' WHERE id=?1", [id])?;
        }
        Ok(())
    })
}

// ---------- the job seeker, as the templates need it ----------

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Me {
    pub full_name: String,
    pub email: String,
    pub phone: String,
    pub headline: String,
    pub skills: Vec<String>,
    pub years_experience: f64,
    pub target_roles: Vec<String>,
    pub language: String,
    pub cv_file: Option<String>,
}

pub fn ensure_opt_out(body: &str, lang: &str) -> String {
    let b = fold(body);
    let has = ["non merci", "no thanks", "ne plus recevoir", "plus vous ecrire", "unsubscribe", "desinscri", "not hear from"].iter().any(|w| b.contains(w));
    if has {
        return body.to_string();
    }
    let line = if lang == "en" { "If you'd rather not hear from me again, just reply “no thanks” and I won't write again." } else { "Si vous préférez ne plus recevoir de message de ma part, répondez simplement « non merci » et je ne vous écrirai plus." };
    format!("{}\n\n{line}", body.trim_end())
}

pub fn render(tpl: &str, vars: &BTreeMap<&str, String>) -> String {
    let mut out = tpl.to_string();
    for (k, v) in vars {
        out = out.replace(&format!("{{{{{k}}}}}"), v);
    }
    // Unknown placeholders disappear rather than reach an employer.
    let leftover = regex::Regex::new(r"\{\{\s*\w+\s*\}\}").unwrap();
    let out = leftover.replace_all(&out, "").to_string();
    out.lines().map(|l| l.split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("\n").replace(" ,", ",").replace(" .", ".")
}

struct Target {
    company_id: i64,
    company: String,
    city: Option<String>,
    sector: Option<String>,
    activity: Option<String>,
    description: Option<String>,
    hiring: bool,
    signal: Option<String>,
    contact_id: Option<i64>,
    email: String,
    name: String,
    role_kind: String,
}

/// The best address at a company: HR, then a person, then the general one.
fn pick_recipient(c: &Connection, company_id: i64) -> rusqlite::Result<Option<(Option<i64>, String, String, String)>> {
    let row = c
        .query_row(
            "SELECT id, email, name, role_kind FROM contacts WHERE company_id=?1 AND email IS NOT NULL AND opted_out=0 AND COALESCE(email_kind,'') <> 'bounced'
             ORDER BY CASE WHEN role_kind IN ('hr','recruiter') THEN 0 WHEN email_kind='person' THEN 1 WHEN role_kind IN ('founder','executive','manager') THEN 1 ELSE 2 END, id LIMIT 1",
            [company_id],
            |r| Ok((Some(r.get::<_, i64>(0)?), r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?)),
        )
        .optional()?;
    if row.is_some() {
        return Ok(row);
    }
    c.query_row("SELECT email FROM companies WHERE id=?1 AND email IS NOT NULL", [company_id], |r| Ok((None, r.get::<_, String>(0)?, String::new(), "other".to_string()))).optional()
}

fn greeting(name: &str, role_kind: &str, lang: &str) -> String {
    let first = name.split_whitespace().next().unwrap_or("");
    match (lang, first.is_empty()) {
        ("en", false) => format!("Dear {first},"),
        ("en", true) if role_kind == "hr" => "Dear Hiring Team,".into(),
        ("en", true) => "Hello,".into(),
        (_, false) => format!("Bonjour {first},"),
        (_, true) => "Madame, Monsieur,".into(),
    }
}

fn rules_why(t: &Target, me: &Me, job: Option<&str>, lang: &str) -> String {
    let skills = me.skills.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
    let sector = t.sector.as_deref().map(|s| classify::sector_label(s, lang)).unwrap_or("");
    let place = t.city.as_deref().map(|c| if lang == "en" { format!(" in {c}") } else { format!(" à {c}") }).unwrap_or_default();
    match (lang, job) {
        ("en", Some(j)) => format!("I saw your opening for “{j}”, and my experience in {skills} matches it closely."),
        (_, Some(j)) => format!("J'ai vu votre offre « {j} » et mon expérience en {skills} y correspond de près."),
        ("en", None) if t.hiring => format!("I understand {} is growing its team{place}, and my experience in {skills} could help right away.", t.company),
        (_, None) if t.hiring => format!("J'ai appris que {} renforce ses équipes{place}, et mon expérience en {skills} pourrait vous être utile rapidement.", t.company),
        ("en", None) if !sector.is_empty() => format!("Your work in {sector}{place} interests me, and my experience in {skills} fits what a company like {} needs.", t.company),
        (_, None) if !sector.is_empty() => format!("Votre activité dans le secteur {sector}{place} m'intéresse, et mon expérience en {skills} correspond aux besoins d'une entreprise comme {}.", t.company),
        ("en", None) => format!("My experience in {skills} could be useful to {}.", t.company),
        (_, None) => format!("Mon expérience en {skills} pourrait être utile à {}.", t.company),
    }
}

async fn ai_why(state: &ai::AiState, db: &Db, t: &Target, me: &Me, job: Option<&str>, lang: &str, task: &TaskHandle) -> Option<String> {
    let facts = format!(
        "Company: {}\nSector: {}\nCity: {}\nActivity: {}\nAbout: {}\nRecent news: {}\nJob offer: {}\nCandidate: {} · {:.0} years · skills: {}",
        t.company,
        t.sector.as_deref().unwrap_or("?"),
        t.city.as_deref().unwrap_or("?"),
        t.activity.as_deref().unwrap_or("?"),
        t.description.as_deref().map(|d| d.chars().take(280).collect::<String>()).unwrap_or_default(),
        t.signal.as_deref().unwrap_or("none"),
        job.unwrap_or("none (spontaneous application)"),
        me.headline,
        me.years_experience,
        me.skills.iter().take(6).cloned().collect::<Vec<_>>().join(", ")
    );
    let lang_name = if lang == "en" { "English" } else { "French" };
    let task_ai = AiTask {
        purpose: "why",
        system: format!("Write ONE paragraph of 2 sentences (max 55 words) in {lang_name} for a job application email, explaining why this candidate fits this company. Use only the facts given; never invent numbers, names or events. No greeting, no sign-off, no flattery. Plain text."),
        user: facts,
        max_tokens: 160,
    };
    match ai::run(state, db, task_ai, false, Some(task)).await {
        Ok(r) => Some(r.text.trim().trim_matches('"').to_string()),
        Err(e) => {
            task.log(format!("AI paragraph skipped ({e}); the rule-based sentence is used."));
            None
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftReport {
    pub created: usize,
    pub skipped: Vec<(String, String)>,
}

/// Prepares one draft per company (or per job offer) for a campaign.
pub async fn draft(state: &ai::AiState, db: &Db, campaign_id: i64, company_ids: Vec<i64>, job_ids: Vec<i64>, task: &TaskHandle) -> Result<DraftReport, String> {
    let camp = campaigns(db)?.into_iter().find(|c| c.id == campaign_id).ok_or("Campaign not found.")?;
    let me: Me = db.get_setting("profile").unwrap_or_default();
    if me.full_name.trim().is_empty() {
        return Err("Fill in your name in your profile first: it signs every email.".into());
    }
    let lang = camp.lang.as_str();
    let mut pairs: Vec<(i64, Option<i64>, Option<String>)> = company_ids.into_iter().map(|c| (c, None, None)).collect();
    for j in job_ids {
        let row: Option<(Option<i64>, String)> = db.with(|c| c.query_row("SELECT company_id, title FROM jobs WHERE id=?1", [j], |r| Ok((r.get(0)?, r.get(1)?))).optional())?;
        if let Some((Some(cid), title)) = row {
            pairs.push((cid, Some(j), Some(title)));
        }
    }
    let mut report = DraftReport { created: 0, skipped: vec![] };
    let total = pairs.len();
    for (i, (company_id, job_id, job_title)) in pairs.into_iter().enumerate() {
        if task.stopped() {
            break;
        }
        task.progress(i, total);
        let found: Option<Target> = db.with(|c| {
            let base = c.query_row(
                "SELECT name, city, sector, activity, description, hiring, opted_out, (SELECT title FROM signals s WHERE s.company_id=companies.id ORDER BY created DESC LIMIT 1) FROM companies WHERE id=?1",
                [company_id],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, Option<String>>(2)?, r.get::<_, Option<String>>(3)?, r.get::<_, Option<String>>(4)?, r.get::<_, i64>(5)? != 0, r.get::<_, i64>(6)? != 0, r.get::<_, Option<String>>(7)?)),
            )?;
            if base.6 {
                return Ok(None);
            }
            Ok(pick_recipient(c, company_id)?.map(|(contact_id, email, name, role_kind)| Target {
                company_id,
                company: base.0.clone(),
                city: base.1.clone(),
                sector: base.2.clone(),
                activity: base.3.clone(),
                description: base.4.clone(),
                hiring: base.5,
                signal: base.7.clone(),
                contact_id,
                email,
                name,
                role_kind,
            }))
        })?;
        let Some(t) = found else {
            let name: String = db.with(|c| c.query_row("SELECT name FROM companies WHERE id=?1", [company_id], |r| r.get(0))).unwrap_or_default();
            report.skipped.push((name, "no published email, or the company opted out".into()));
            continue;
        };
        let dup: i64 = db.with(|c| {
            c.query_row(
                "SELECT COUNT(*) FROM messages WHERE kind='first' AND status NOT IN ('failed','skipped') AND (to_email=?1 OR (company_id=?2 AND COALESCE(sent_at, created) > ?3) OR (campaign_id=?4 AND company_id=?2))",
                params![t.email, t.company_id, now_ms() - 90 * 86_400_000, campaign_id],
                |r| r.get(0),
            )
        })?;
        if dup > 0 {
            report.skipped.push((t.company.clone(), "already contacted recently".into()));
            continue;
        }
        if is_opted_out_db(db, &t.email) {
            report.skipped.push((t.company.clone(), "address on the opt-out list".into()));
            continue;
        }
        task.step(format!("Writing to {}", t.company), if camp.personalize == "ai" { "A short paragraph specific to this company is written by AI from the facts collected; the rest comes from your template." } else { "Filling your template with this company's facts (no AI, no tokens)." });
        let why = if camp.personalize == "ai" { ai_why(state, db, &t, &me, job_title.as_deref(), lang, task).await } else { None }.unwrap_or_else(|| rules_why(&t, &me, job_title.as_deref(), lang));
        let mut vars: BTreeMap<&str, String> = BTreeMap::new();
        vars.insert("greeting", greeting(&t.name, &t.role_kind, lang));
        vars.insert("company", t.company.clone());
        vars.insert("city", t.city.clone().unwrap_or_default());
        vars.insert("sector", t.sector.as_deref().map(|s| classify::sector_label(s, lang).to_string()).unwrap_or_default());
        vars.insert("role", job_title.clone().or_else(|| me.target_roles.first().cloned()).unwrap_or_default());
        vars.insert("job_title", job_title.clone().unwrap_or_default());
        vars.insert("my_name", me.full_name.clone());
        vars.insert("my_phone", me.phone.clone());
        vars.insert("my_email", me.email.clone());
        vars.insert("my_headline", me.headline.clone());
        vars.insert("skills", me.skills.iter().take(3).cloned().collect::<Vec<_>>().join(", "));
        vars.insert("years", format!("{:.0}", me.years_experience));
        vars.insert("why", why);
        let subject = render(&camp.subject, &vars);
        let body = ensure_opt_out(&render(&camp.body, &vars), lang);
        let reason = match (&job_title, t.role_kind.as_str()) {
            (Some(j), _) => format!("job:{j}"),
            (None, "hr" | "recruiter") => "spontaneous:hr".into(),
            _ => "spontaneous:general".into(),
        };
        db.with(|c| {
            c.execute(
                "INSERT INTO messages(campaign_id, company_id, contact_id, job_id, to_email, to_name, subject, body, kind, status, reason, created) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,'first','draft',?9,?10)",
                params![campaign_id, t.company_id, t.contact_id, job_id, t.email, t.name, subject, body, reason, now_ms()],
            )
        })?;
        report.created += 1;
    }
    Ok(report)
}

pub fn is_opted_out_db(db: &Db, email: &str) -> bool {
    db.with(|c| crate::normalize::is_opted_out(c, email)).unwrap_or(false)
}

pub fn update_message(db: &Db, id: i64, subject: &str, body: &str) -> Result<(), String> {
    let n = db.with(|c| c.execute("UPDATE messages SET subject=?1, body=?2 WHERE id=?3 AND status IN ('draft','approved')", params![subject, body, id]))?;
    if n == 0 {
        return Err("This message was already sent and cannot be changed.".into());
    }
    Ok(())
}

pub fn set_status(db: &Db, ids: &[i64], status: &str) -> Result<usize, String> {
    let allowed_from = match status {
        "approved" => "('draft')",
        "draft" => "('approved')",
        "skipped" => "('draft','approved')",
        _ => return Err("Unknown action.".into()),
    };
    db.tx(|tx| {
        let mut n = 0;
        for id in ids {
            n += tx.execute(&format!("UPDATE messages SET status=?1 WHERE id=?2 AND status IN {allowed_from}"), params![status, id]).map_err(|e| e.to_string())?;
        }
        Ok(n)
    })
}

// ---------- the sender ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SendSettings {
    pub enabled: bool,
    pub daily_cap: usize,
    pub min_gap_s: u64,
    pub max_gap_s: u64,
    /// Minutes after midnight, local time.
    pub window_start: u32,
    pub window_end: u32,
    pub weekdays_only: bool,
    pub auto_followup: bool,
    pub first_sent_at: Option<i64>,
    pub next_at: Option<i64>,
}

impl Default for SendSettings {
    fn default() -> Self {
        Self { enabled: false, daily_cap: 25, min_gap_s: 120, max_gap_s: 420, window_start: 8 * 60 + 30, window_end: 17 * 60 + 30, weekdays_only: true, auto_followup: false, first_sent_at: None, next_at: None }
    }
}

pub const WARMUP_DAYS: i64 = 14;
pub const WARMUP_CAP: usize = 12;
pub const HARD_CAP: usize = 60;

pub fn todays_cap(s: &SendSettings, now: i64) -> usize {
    let warming = s.first_sent_at.is_none_or(|f| now - f < WARMUP_DAYS * 86_400_000);
    let cap = s.daily_cap.clamp(1, HARD_CAP);
    if warming { cap.min(WARMUP_CAP) } else { cap }
}

pub fn in_window(s: &SendSettings, weekday: u32, minute: u32) -> bool {
    (!s.weekdays_only || weekday < 5) && minute >= s.window_start && minute < s.window_end
}

fn sent_today(db: &Db) -> i64 {
    let start = Local::now().date_naive().and_hms_opt(0, 0, 0).and_then(|d| d.and_local_timezone(Local).single()).map(|d| d.timestamp_millis()).unwrap_or(0);
    db.with(|c| c.query_row("SELECT COUNT(*) FROM messages WHERE sent_at>=?1", [start], |r| r.get(0))).unwrap_or(0)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SenderState {
    pub settings: SendSettings,
    pub sent_today: i64,
    pub cap_today: usize,
    pub in_window: bool,
    pub queued: i64,
    pub account: Option<mail::Account>,
}

pub fn sender_state(db: &Db) -> SenderState {
    let s: SendSettings = db.get_setting("sender").unwrap_or_default();
    let now = Local::now();
    let queued = db.with(|c| c.query_row("SELECT COUNT(*) FROM messages WHERE status='approved'", [], |r| r.get(0))).unwrap_or(0);
    SenderState { cap_today: todays_cap(&s, now_ms()), in_window: in_window(&s, now.weekday().num_days_from_monday(), now.hour() * 60 + now.minute()), sent_today: sent_today(db), queued, settings: s, account: mail::saved().map(|(a, _)| a) }
}

/// One step of the sender. Called every few seconds; sends at most one email.
pub async fn tick(core: &crate::AppCore) -> Result<(), String> {
    let db = &core.db;
    let mut s: SendSettings = db.get_setting("sender").unwrap_or_default();
    if !s.enabled || core.activity.is_paused() {
        return Ok(());
    }
    let now = now_ms();
    if s.next_at.is_some_and(|n| n > now) {
        return Ok(());
    }
    let local = Local::now();
    if !in_window(&s, local.weekday().num_days_from_monday(), local.hour() * 60 + local.minute()) {
        return Ok(());
    }
    if sent_today(db) as usize >= todays_cap(&s, now) {
        return Ok(());
    }
    let next: Option<(i64, String, String, String, String, Option<i64>, bool, Option<String>, Option<i64>)> = db.with(|c| {
        c.query_row(
            "SELECT m.id, m.to_email, m.to_name, m.subject, m.body, m.company_id, COALESCE(cp.attach_cv,1) AND m.kind='first', (SELECT p.message_id FROM messages p WHERE p.id=m.parent_id AND m.kind='followup'), m.campaign_id
             FROM messages m LEFT JOIN campaigns cp ON cp.id=m.campaign_id WHERE m.status='approved' AND COALESCE(m.scheduled_at,0)<=?1 ORDER BY m.kind DESC, m.created LIMIT 1",
            [now],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get::<_, i64>(6)? != 0, r.get(7)?, r.get(8)?)),
        )
        .optional()
    })?;
    let Some((id, to, to_name, subject, body, company_id, attach, in_reply_to, _campaign)) = next else { return Ok(()) };
    let task = core.activity.start("email", &format!("Sending to {to}"), "Your approved application leaves from your own mailbox.");
    if is_opted_out_db(db, &to) {
        db.with(|c| c.execute("UPDATE messages SET status='skipped', error='Opted out' WHERE id=?1", [id]))?;
        task.done("Skipped: this address asked not to be contacted.");
        return Ok(());
    }
    let Some((account, password)) = mail::saved() else {
        s.enabled = false;
        db.set_setting("sender", &s)?;
        task.fail("No mailbox is connected. Sending is paused: connect it in Settings → Email.");
        return Ok(());
    };
    let me: Me = db.get_setting("profile").unwrap_or_default();
    let attachment = if attach {
        me.cv_file.as_ref().and_then(|p| std::fs::read(core.data_dir.join(p)).ok().map(|bytes| (cv_filename(&me, p), bytes)))
    } else {
        None
    };
    let domain = account.email.split('@').nth(1).unwrap_or("localhost").to_string();
    let message_id = format!("<{}.{}@{domain}>", now, fastrand::u32(..));
    let out = mail::Outgoing { to: to.clone(), to_name, subject, body, attachment, in_reply_to, message_id: message_id.clone() };
    db.with(|c| c.execute("UPDATE messages SET status='sending', attempts=attempts+1 WHERE id=?1", [id]))?;
    task.step("Talking to your mail server", if out.attachment.is_some() { "Your CV is attached." } else { "" });
    let result = tokio::task::spawn_blocking(move || mail::send(&account, &password, &out)).await.map_err(|e| e.to_string())?;
    let gap = fastrand::u64(s.min_gap_s.min(s.max_gap_s)..=s.max_gap_s.max(s.min_gap_s));
    match result {
        Ok(()) => {
            let sent = now_ms();
            db.with(|c| {
                c.execute("UPDATE messages SET status='sent', sent_at=?1, message_id=?2, error=NULL WHERE id=?3", params![sent, message_id, id])?;
                if let Some(cid) = company_id {
                    c.execute("UPDATE companies SET status='applied', updated=?1 WHERE id=?2 AND status IN ('new','target')", params![sent, cid])?;
                }
                Ok(())
            })?;
            s.first_sent_at.get_or_insert(sent);
            s.next_at = Some(sent + gap as i64 * 1000);
            db.set_setting("sender", &s)?;
            db.audit("user", "email_sent", &to);
            task.done(format!("Sent. Next email in about {} min, to look like a person writing, not a robot.", gap.div_ceil(60)));
        }
        Err(e) if e.auth => {
            s.enabled = false;
            db.set_setting("sender", &s)?;
            db.with(|c| c.execute("UPDATE messages SET status='approved', error=?1 WHERE id=?2", params![e.message, id]))?;
            task.fail(format!("{} Sending is paused until you fix it in Settings → Email.", e.message));
        }
        Err(e) if e.permanent => {
            db.with(|c| {
                c.execute("UPDATE messages SET status='bounced', error=?1 WHERE id=?2", params![e.message, id])?;
                c.execute("UPDATE contacts SET email_kind='bounced' WHERE email=?1", [&to])
            })?;
            s.next_at = Some(now_ms() + 30_000);
            db.set_setting("sender", &s)?;
            task.fail(format!("The server refused this address for good: {}", e.message));
        }
        Err(e) => {
            db.with(|c| c.execute("UPDATE messages SET status=CASE WHEN attempts>=3 THEN 'failed' ELSE 'approved' END, scheduled_at=?1, error=?2 WHERE id=?3", params![now_ms() + 15 * 60_000, e.message, id]))?;
            s.next_at = Some(now_ms() + 60_000);
            db.set_setting("sender", &s)?;
            task.fail(format!("{} It will be tried again in 15 minutes.", e.message));
        }
    }
    Ok(())
}

fn cv_filename(me: &Me, path: &str) -> String {
    let ext = std::path::Path::new(path).extension().and_then(|e| e.to_str()).unwrap_or("pdf");
    let name: String = me.full_name.chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect();
    format!("CV_{}.{ext}", name.trim_matches('_'))
}

/// Creates the follow-ups that are due (drafts, or approved if you chose so).
pub fn plan_followups(db: &Db) -> Result<usize, String> {
    let s: SendSettings = db.get_setting("sender").unwrap_or_default();
    let now = now_ms();
    db.tx(|tx| {
        let due: Vec<(i64, i64, Option<i64>, Option<i64>, String, String, String, String, String)> = {
            let mut st = tx
                .prepare(
                    "SELECT m.id, m.campaign_id, m.company_id, m.contact_id, m.to_email, m.to_name, m.subject, cp.followup_body, cp.lang FROM messages m JOIN campaigns cp ON cp.id=m.campaign_id
                     WHERE m.kind='first' AND m.status='sent' AND cp.followup_days>0 AND cp.followup_body<>'' AND m.sent_at < ?1 - cp.followup_days*86400000
                     AND NOT EXISTS (SELECT 1 FROM messages f WHERE f.kind='followup' AND f.parent_id=m.id)",
                )
                .map_err(|e| e.to_string())?;
            st.query_map([now], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?))).map_err(|e| e.to_string())?.collect::<rusqlite::Result<_>>().map_err(|e| e.to_string())?
        };
        let status = if s.auto_followup { "approved" } else { "draft" };
        let mut n = 0;
        for (first_id, camp, company, contact, to, to_name, subject, body, lang) in due {
            let mut vars = BTreeMap::new();
            vars.insert("greeting", greeting(&to_name, "other", &lang));
            let body = render(&body, &vars);
            let subject = if subject.to_lowercase().starts_with("re:") { subject } else { format!("Re: {subject}") };
            // parent_id links the follow-up to the first message (threading).
            tx.execute(
                "INSERT INTO messages(campaign_id, company_id, contact_id, parent_id, to_email, to_name, subject, body, kind, status, reason, created) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,'followup',?9,'followup',?10)",
                params![camp, company, contact, first_id, to, to_name, subject, body, status, now],
            )
            .map_err(|e| e.to_string())?;
            n += 1;
        }
        Ok(n)
    })
}

const NO_THANKS: &[&str] = &["non merci", "no thanks", "ne plus me contacter", "ne m'ecrivez plus", "desinscri", "unsubscribe", "stop", "remove me", "pas interesse", "not interested"];
const BOUNCE_SUBJECTS: &[&str] = &["undelivered", "delivery status notification", "non remis", "echec de la remise", "mail delivery failed", "returned mail", "delivery failure", "undeliverable"];

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Inbox {
    pub replies: Vec<(String, String)>,
    pub bounces: usize,
    pub opted_out: usize,
}

/// Matches new mail with what was sent: replies, bounces and "no thanks".
pub fn apply_incoming(db: &Db, mails: &[mail::Incoming]) -> Result<Inbox, String> {
    let mut out = Inbox::default();
    db.tx(|tx| {
        for m in mails {
            let subject = fold(&m.subject);
            let from = m.from_email.to_lowercase();
            if from.contains("mailer-daemon") || from.contains("postmaster") || BOUNCE_SUBJECTS.iter().any(|b| subject.contains(b)) {
                let text = m.text.to_lowercase();
                let sent: Vec<(i64, String)> = {
                    let mut st = tx.prepare("SELECT id, to_email FROM messages WHERE status='sent' AND sent_at > ?1").map_err(|e| e.to_string())?;
                    st.query_map([m.date - 7 * 86_400_000], |r| Ok((r.get(0)?, r.get(1)?))).map_err(|e| e.to_string())?.collect::<rusqlite::Result<_>>().map_err(|e| e.to_string())?
                };
                for (id, to) in sent.iter().filter(|(_, to)| text.contains(to.as_str())) {
                    tx.execute("UPDATE messages SET status='bounced', error='Returned by the receiving server' WHERE id=?1", [id]).map_err(|e| e.to_string())?;
                    tx.execute("UPDATE contacts SET email_kind='bounced' WHERE email=?1", [to]).map_err(|e| e.to_string())?;
                    out.bounces += 1;
                }
                continue;
            }
            let domain = from.split('@').nth(1).unwrap_or("").to_string();
            let hit: Option<(i64, Option<i64>, String)> = tx
                .query_row(
                    "SELECT m.id, m.company_id, COALESCE(c.name,'') FROM messages m LEFT JOIN companies c ON c.id=m.company_id WHERE m.status IN ('sent','replied') AND m.sent_at < ?3 AND (lower(m.to_email)=?1 OR (?2<>'' AND lower(m.to_email) LIKE '%@' || ?2) OR (m.message_id<>'' AND ?4 LIKE '%' || trim(m.message_id,'<>') || '%')) ORDER BY m.sent_at DESC LIMIT 1",
                    params![from, domain, m.date.max(1), m.in_reply_to],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()
                .map_err(|e| e.to_string())?;
            let Some((id, company, name)) = hit else { continue };
            let already: i64 = tx.query_row("SELECT COUNT(*) FROM messages WHERE id=?1 AND status='replied'", [id], |r| r.get(0)).map_err(|e| e.to_string())?;
            if already > 0 {
                continue;
            }
            tx.execute("UPDATE messages SET status='replied', replied_at=?1 WHERE id=?2", params![m.date, id]).map_err(|e| e.to_string())?;
            // A reply stops the follow-up for that thread.
            tx.execute("UPDATE messages SET status='skipped', error='They replied' WHERE kind='followup' AND parent_id=?1 AND status IN ('draft','approved')", [id]).map_err(|e| e.to_string())?;
            let first_lines = fold(&m.text.lines().take(6).collect::<Vec<_>>().join(" "));
            if NO_THANKS.iter().any(|w| first_lines.contains(w)) {
                tx.execute("INSERT OR IGNORE INTO optouts(value, kind, at, reason) VALUES (?1,'email',?2,'Replied no thanks')", params![from, now_ms()]).map_err(|e| e.to_string())?;
                tx.execute("UPDATE contacts SET opted_out=1 WHERE email=?1", [&from]).map_err(|e| e.to_string())?;
                if let Some(cid) = company {
                    tx.execute("UPDATE companies SET status='rejected' WHERE id=?1", [cid]).map_err(|e| e.to_string())?;
                }
                out.opted_out += 1;
            } else if let Some(cid) = company {
                tx.execute("UPDATE companies SET status='replied', updated=?1 WHERE id=?2 AND status IN ('new','target','applied')", params![now_ms(), cid]).map_err(|e| e.to_string())?;
                out.replies.push((name, m.subject.clone()));
            }
        }
        Ok(())
    })?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_render_and_carry_an_opt_out() {
        let mut v = BTreeMap::new();
        v.insert("greeting", "Bonjour Sara,".to_string());
        v.insert("company", "Acme".to_string());
        let out = render("{{greeting}}\nJe souhaite rejoindre {{company}} {{unknown}} .", &v);
        assert_eq!(out, "Bonjour Sara,\nJe souhaite rejoindre Acme.");
        let b = ensure_opt_out("Bonjour", "fr");
        assert!(b.contains("non merci"));
        assert_eq!(ensure_opt_out(&b, "fr"), b, "added once");
    }

    #[test]
    fn caps_and_windows() {
        let s = SendSettings { daily_cap: 40, ..Default::default() };
        assert_eq!(todays_cap(&s, 0), WARMUP_CAP, "a new mailbox warms up");
        let warm = SendSettings { first_sent_at: Some(0), daily_cap: 500, ..Default::default() };
        assert_eq!(todays_cap(&warm, 30 * 86_400_000), HARD_CAP);
        assert!(in_window(&s, 1, 9 * 60));
        assert!(!in_window(&s, 5, 9 * 60), "no Saturday");
        assert!(!in_window(&s, 1, 20 * 60));
    }

    fn setup() -> Db {
        let db = Db::memory().unwrap();
        db.with(|c| {
            c.execute_batch(
                "INSERT INTO companies(id,name,norm_name,country,city,sector,created,updated) VALUES (1,'Acme','acme','TN','Sfax','it_software',1,1);
                 INSERT INTO contacts(id,company_id,name,email,role_kind,email_kind,created,updated) VALUES (1,1,'','contact@acme.tn','other','generic',1,1);
                 INSERT INTO contacts(id,company_id,name,email,role_kind,email_kind,created,updated) VALUES (2,1,'Sara Ben Ali','rh@acme.tn','hr','hr',1,1);
                 INSERT INTO campaigns(id,name,lang,subject,body,followup_days,followup_body,attach_cv,personalize,status,created) VALUES (1,'c','fr','Candidature – {{my_name}}','{{greeting}}\n{{why}}\n{{my_name}}',7,'{{greeting}}\nJe me permets de revenir vers vous.',1,'rules','active',1);",
            )
        })
        .unwrap();
        db.set_setting("profile", &serde_json::json!({ "fullName": "Amira Ben Salah", "skills": ["React", "SQL", "Figma"], "targetRoles": ["Développeuse web"] })).unwrap();
        db
    }

    #[tokio::test]
    async fn drafts_pick_hr_and_never_duplicate() {
        let db = setup();
        let ai = ai::AiState::new();
        let bus = std::sync::Arc::new(crate::activity::Activity::new());
        let t = bus.start("email", "t", "");
        let r = draft(&ai, &db, 1, vec![1], vec![], &t).await.unwrap();
        assert_eq!(r.created, 1);
        let m = &messages(&db, Some("draft"), None, 10).unwrap()[0];
        assert_eq!(m.to_email, "rh@acme.tn", "HR first");
        assert!(m.body.starts_with("Bonjour Sara,"));
        assert!(m.body.contains("React, SQL, Figma"));
        assert!(m.body.contains("non merci"));
        let again = draft(&ai, &db, 1, vec![1], vec![], &t).await.unwrap();
        assert_eq!(again.created, 0, "same company is not written to twice");
    }

    #[test]
    fn replies_bounces_and_no_thanks() {
        let db = setup();
        db.with(|c| {
            c.execute_batch(
                "INSERT INTO messages(id,campaign_id,company_id,to_email,subject,body,kind,status,sent_at,message_id,created) VALUES (10,1,1,'rh@acme.tn','s','b','first','sent',1000,'<m1@me.tn>',1);
                 INSERT INTO messages(id,campaign_id,company_id,to_email,subject,body,kind,status,sent_at,message_id,created) VALUES (11,1,1,'old@acme.tn','s','b','first','sent',1000,'<m2@me.tn>',1);",
            )
        })
        .unwrap();
        let reply = mail::Incoming { from_email: "rh@acme.tn".into(), from_name: "Sara".into(), subject: "Re: Candidature".into(), date: 5000, text: "Merci, êtes-vous disponible mardi ?".into(), in_reply_to: "<m1@me.tn>".into() };
        let bounce = mail::Incoming { from_email: "mailer-daemon@mx.tn".into(), from_name: String::new(), subject: "Undelivered Mail Returned to Sender".into(), date: 6000, text: "old@acme.tn: user unknown".into(), in_reply_to: String::new() };
        let r = apply_incoming(&db, &[reply, bounce]).unwrap();
        assert_eq!((r.replies.len(), r.bounces), (1, 1));
        let status: String = db.with(|c| c.query_row("SELECT status FROM companies WHERE id=1", [], |r| r.get(0))).unwrap();
        assert_eq!(status, "replied");
        db.with(|c| c.execute("UPDATE messages SET status='sent' WHERE id=10", [])).unwrap();
        let no = mail::Incoming { from_email: "rh@acme.tn".into(), from_name: String::new(), subject: "Re".into(), date: 7000, text: "Non merci.".into(), in_reply_to: String::new() };
        assert_eq!(apply_incoming(&db, &[no]).unwrap().opted_out, 1);
        assert!(is_opted_out_db(&db, "rh@acme.tn"));
    }

    #[test]
    fn followups_are_planned_once() {
        let db = setup();
        db.with(|c| c.execute("INSERT INTO messages(id,campaign_id,company_id,to_email,to_name,subject,body,kind,status,sent_at,message_id,created) VALUES (10,1,1,'rh@acme.tn','Sara Ben Ali','Candidature','b','first','sent',1000,'<m1@me.tn>',1)", [])).unwrap();
        assert_eq!(plan_followups(&db).unwrap(), 1);
        assert_eq!(plan_followups(&db).unwrap(), 0);
        let f = &messages(&db, Some("draft"), None, 5).unwrap()[0];
        assert_eq!(f.subject, "Re: Candidature");
        assert!(f.body.starts_with("Bonjour Sara,"));
    }
}
