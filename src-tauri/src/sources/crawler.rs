//! Web crawlers: the rule engine behind the Visual Scraper Builder, company
//! website enrichment, structured data (schema.org JSON-LD), and change
//! monitoring of careers pages. Every page goes through the polite fetcher.

use regex::Regex;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use super::Ctx;
use super::fetch::{self, links, visible_text};
use crate::classify;
use crate::db::{json_str, now_ms};
use crate::normalize::{self, Item, RawCompany, RawContact, RawJob, RawTender};

// ---------- rules (Visual Scraper Builder) ----------

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FieldRule {
    pub name: String,
    pub selector: String,
    /// Read this attribute instead of the text (href, src, title…).
    pub attr: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Rules {
    pub start_urls: Vec<String>,
    /// One element per record (a card, a table row).
    pub item_selector: String,
    pub fields: Vec<FieldRule>,
    /// The "next page" link.
    pub next_selector: String,
    pub max_pages: usize,
    /// Render with the automation browser first (pages built by JavaScript).
    pub render: bool,
    /// company, job or tender
    pub maps_to: String,
    pub kind: Option<String>,
}

pub fn extract(html: &str, base: &str, rules: &Rules) -> Vec<BTreeMap<String, String>> {
    let doc = scraper::Html::parse_document(html);
    let Ok(items) = scraper::Selector::parse(&rules.item_selector) else { return vec![] };
    let base = url::Url::parse(base).ok();
    let fields: Vec<(&FieldRule, Option<scraper::Selector>)> = rules.fields.iter().map(|f| (f, scraper::Selector::parse(&f.selector).ok())).collect();
    doc.select(&items)
        .filter_map(|item| {
            let mut row = BTreeMap::new();
            for (f, sel) in &fields {
                let el = match sel {
                    Some(s) if !f.selector.trim().is_empty() => item.select(s).next(),
                    _ => Some(item),
                };
                let Some(el) = el else { continue };
                let raw = match f.attr.as_deref().filter(|a| !a.is_empty()) {
                    Some(a) => el.value().attr(a).map(str::to_string),
                    None => Some(el.text().collect::<Vec<_>>().join(" ")),
                };
                let mut v = raw.unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ");
                if matches!(f.attr.as_deref(), Some("href") | Some("src"))
                    && let Some(b) = &base
                    && let Ok(abs) = b.join(&v)
                {
                    v = abs.to_string();
                }
                if v.starts_with("mailto:") {
                    v = v.trim_start_matches("mailto:").split('?').next().unwrap_or("").to_string();
                }
                if v.starts_with("tel:") {
                    v = v.trim_start_matches("tel:").to_string();
                }
                if !v.is_empty() {
                    row.insert(f.name.clone(), v);
                }
            }
            (!row.is_empty()).then_some(row)
        })
        .collect()
}

pub fn row_to_item(row: &BTreeMap<String, String>, rules: &Rules, country: &str, region: Option<&str>) -> Option<Item> {
    let g = |k: &str| row.get(k).cloned().filter(|s| !s.is_empty());
    match rules.maps_to.as_str() {
        "job" => Some(Item::Job(RawJob {
            title: g("title")?,
            company_name: g("company").unwrap_or_default(),
            location: g("location"),
            country: Some(country.into()),
            region: region.map(str::to_string),
            contract: g("contract"),
            url: g("url"),
            description: g("description"),
            contact_email: g("email"),
            external_id: g("url"),
            ..Default::default()
        })),
        "tender" => Some(Item::Tender(RawTender {
            title: g("title")?,
            buyer: g("buyer").unwrap_or_default(),
            reference: g("reference"),
            url: g("url"),
            country: Some(country.into()),
            region: region.map(str::to_string),
            category: g("category"),
            ..Default::default()
        })),
        _ => Some(Item::Company(RawCompany {
            name: g("name")?,
            kind: rules.kind.clone(),
            country: country.into(),
            governorate: region.map(str::to_string),
            address: g("address"),
            city: g("city"),
            phone: g("phone"),
            email: g("email"),
            website: g("website"),
            activity: g("activity").or_else(|| g("sector")),
            description: g("description"),
            linkedin: g("linkedin"),
            contacts: g("email").map(|e| vec![RawContact { email: Some(e), role: g("contact_role").unwrap_or_default(), name: g("contact_name").unwrap_or_default(), ..Default::default() }]).unwrap_or_default(),
            ..Default::default()
        })),
    }
}

fn next_link(html: &str, base: &str, selector: &str) -> Option<String> {
    let sel = scraper::Selector::parse(selector).ok()?;
    let doc = scraper::Html::parse_document(html);
    let href = doc.select(&sel).next()?.value().attr("href")?;
    url::Url::parse(base).ok()?.join(href).ok().map(|u| u.to_string())
}

/// Gets a page as HTML: plain fetch, or rendered by the automation browser.
async fn get_html(ctx: &Ctx<'_>, url: &str, render: bool) -> Result<(String, String), String> {
    if render {
        if !ctx.fetch.allowed(url).await? {
            return Err(format!("robots.txt asks robots not to read {url}. Skipped."));
        }
        let b = ctx.browser.ok_or("The automation browser is not available.")?;
        let html = b.render(url, Some(ctx.task)).await?;
        return Ok((html, url.to_string()));
    }
    let page = ctx.fetch.page(url, Some(ctx.task)).await?;
    if page.status >= 400 {
        return Err(format!("{url} answered {}.", page.status));
    }
    Ok((page.body, page.url))
}

pub async fn run_rules(ctx: &Ctx<'_>) -> Result<(), String> {
    let rules: Rules = serde_json::from_value(ctx.source.config.clone()).unwrap_or_default();
    if rules.item_selector.trim().is_empty() || rules.fields.is_empty() {
        return Err("This website has no reading rules yet. Open it in the Scraper Builder, click a record and the fields to read, then save.".into());
    }
    let country = if ctx.source.pack == "FR" { "FR" } else { "TN" };
    let region = ctx.source.config.get("region").and_then(Value::as_str);
    let max_pages = rules.max_pages.clamp(1, 200);
    for start in &rules.start_urls {
        let mut url = Some(start.clone());
        let mut seen = BTreeSet::new();
        let mut page_no = 0;
        while let Some(u) = url.take() {
            if ctx.task.stopped() || page_no >= max_pages || !seen.insert(u.clone()) {
                break;
            }
            page_no += 1;
            ctx.task.step(format!("Page {page_no} of {}", url::Url::parse(&u).ok().and_then(|x| x.host_str().map(str::to_string)).unwrap_or_default()), "Reading the records with the rules you set in the Scraper Builder.");
            ctx.task.progress(page_no, max_pages);
            let (html, final_url) = match get_html(ctx, &u, rules.render).await {
                Ok(x) => x,
                Err(e) => {
                    ctx.error(e);
                    break;
                }
            };
            let rows = extract(&html, &final_url, &rules);
            ctx.task.log(format!("{} records on this page", rows.len()));
            let items = rows.iter().filter_map(|r| row_to_item(r, &rules, country, region)).collect();
            ctx.save(items, &final_url)?;
            if !rules.next_selector.trim().is_empty() {
                url = next_link(&html, &final_url, &rules.next_selector);
            }
        }
    }
    Ok(())
}

// ---------- contact details on any page ----------

static EMAIL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)[a-z0-9._%+\-]+@[a-z0-9.\-]+\.[a-z]{2,24}").unwrap());
static OBFUSCATED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)([a-z0-9._%+\-]+)\s*(?:\[at\]|\(at\)|\{at\}| at | arobase |\[arobase\]|\(arobase\))\s*([a-z0-9\-]+(?:\s*(?:\.|\[dot\]|\(dot\)| dot | point )\s*[a-z0-9\-]+)+)").unwrap());
static PHONE_TN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:\+|00)?\(?216\)?[\s.\-]?\d{2}[\s.\-]?\d{3}[\s.\-]?\d{3}|\b[2-9]\d[\s.\-]\d{3}[\s.\-]\d{3}\b").unwrap());
static PHONE_FR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:\+33\s?|0033\s?|\b0)[1-9](?:[\s.\-]?\d{2}){4}\b").unwrap());
static CFEMAIL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"data-cfemail="([0-9a-fA-F]+)""#).unwrap());

/// Cloudflare hides emails as hex XOR-ed with the first byte.
pub fn decode_cfemail(hex: &str) -> Option<String> {
    let bytes: Vec<u8> = (0..hex.len()).step_by(2).filter_map(|i| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok()).collect();
    let (key, rest) = bytes.split_first()?;
    String::from_utf8(rest.iter().map(|b| b ^ key).collect()).ok()
}

pub fn emails_in(html: &str) -> Vec<String> {
    let mut out: BTreeSet<String> = BTreeSet::new();
    for m in EMAIL.find_iter(html) {
        if let Some(e) = normalize::clean_email(m.as_str()) {
            out.insert(e);
        }
    }
    let text = visible_text(html);
    let dots = Regex::new(r"(?i)\s*(\[dot\]|\(dot\)| dot | point )\s*").unwrap();
    for c in OBFUSCATED.captures_iter(&text) {
        let domain = dots.replace_all(&c[2], ".").replace(' ', "");
        if let Some(e) = normalize::clean_email(&format!("{}@{}", &c[1], domain)) {
            out.insert(e);
        }
    }
    for c in CFEMAIL.captures_iter(html) {
        if let Some(e) = decode_cfemail(&c[1]).and_then(|e| normalize::clean_email(&e)) {
            out.insert(e);
        }
    }
    out.into_iter().collect()
}

pub fn phones_in(html: &str, country: &str) -> Vec<String> {
    let mut out = BTreeSet::new();
    let tel = Regex::new(r#"href="tel:([^"]+)""#).unwrap();
    for c in tel.captures_iter(html) {
        if let Some(p) = normalize::phone_e164(&c[1], country) {
            out.insert(p);
        }
    }
    let text = visible_text(html);
    let re = if country == "TN" { &*PHONE_TN } else { &*PHONE_FR };
    for m in re.find_iter(&text) {
        if let Some(p) = normalize::phone_e164(m.as_str(), country) {
            out.insert(p);
        }
    }
    out.into_iter().take(5).collect()
}

const HIRING_WORDS: &[&str] = &["nous recrutons", "on recrute", "rejoignez-nous", "rejoignez nous", "rejoindre notre équipe", "offres d'emploi", "postes ouverts", "candidature spontanée", "we are hiring", "we're hiring", "join our team", "join us", "open positions", "careers", "carrières", "recrutement"];

/// Links worth a visit on a company website, best first.
pub fn useful_links(html: &str, base: &str) -> Vec<(String, &'static str)> {
    let Some(host) = url::Url::parse(base).ok().and_then(|u| u.host_str().map(str::to_string)) else { return vec![] };
    let kinds: &[(&str, &[&str])] = &[
        ("careers", &["carriere", "careers", "career", "recrutement", "emploi", "jobs", "join", "rejoindre", "rejoignez", "talent", "candidature", "travailler"]),
        ("contact", &["contact", "nous-contacter", "contactez", "contact-us", "joindre"]),
        ("legal", &["mentions-legales", "mentions", "legal", "imprint", "impressum"]),
        ("team", &["equipe", "team", "leadership", "management", "direction", "dirigeant", "gouvernance", "governance", "our-people", "nos-experts", "fondateur", "founders", "board", "comite"]),
        ("about", &["a-propos", "about", "qui-sommes", "societe", "entreprise", "who-we-are"]),
    ];
    let mut out: Vec<(String, &'static str)> = Vec::new();
    for (kind, words) in kinds {
        for (url, text) in links(html, base) {
            let Ok(u) = url::Url::parse(&url) else { continue };
            if u.host_str().map(|h| h.trim_start_matches("www.")) != Some(host.trim_start_matches("www.")) {
                continue;
            }
            let hay = normalize::fold(&format!("{} {}", u.path(), text));
            if words.iter().any(|w| hay.contains(w)) && !out.iter().any(|(x, _)| x == &url) {
                out.push((url.split('#').next().unwrap_or(&url).to_string(), kind));
                break;
            }
        }
    }
    out
}

/// schema.org data in <script type="application/ld+json">: organizations and job postings.
pub fn json_ld(html: &str) -> Vec<Value> {
    let doc = scraper::Html::parse_document(html);
    let sel = scraper::Selector::parse(r#"script[type="application/ld+json"]"#).unwrap();
    let mut out = Vec::new();
    for s in doc.select(&sel) {
        let text: String = s.text().collect();
        let Ok(v) = serde_json::from_str::<Value>(text.trim()) else { continue };
        let mut stack = vec![v];
        while let Some(v) = stack.pop() {
            match v {
                Value::Array(a) => stack.extend(a),
                Value::Object(ref o) => {
                    if let Some(g) = o.get("@graph") {
                        stack.push(g.clone());
                    }
                    if o.contains_key("@type") {
                        out.push(v);
                    }
                }
                _ => {}
            }
        }
    }
    out
}

fn ld_type(v: &Value) -> String {
    match v.get("@type") {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(","),
        _ => String::new(),
    }
}

/// Turns structured data into records (used by enrichment and by "Capture this page").
pub fn ld_items(lds: &[Value], country: &str, page_url: &str) -> Vec<Item> {
    let mut out = Vec::new();
    for v in lds {
        let t = ld_type(v);
        if t.contains("JobPosting") {
            let org = v.get("hiringOrganization").cloned().unwrap_or(Value::Null);
            let loc = v.get("jobLocation").map(|l| if let Value::Array(a) = l { a.first().cloned().unwrap_or(Value::Null) } else { l.clone() }).unwrap_or(Value::Null);
            if let Some(title) = json_str(v, &["title"]) {
                out.push(Item::Job(RawJob {
                    title,
                    company_name: json_str(&org, &["name"]).unwrap_or_default(),
                    company_website: json_str(&org, &["sameAs", "url"]),
                    location: json_str(&loc, &["/address/addressLocality", "/address/addressRegion"]),
                    country: Some(country.into()),
                    contract: json_str(v, &["employmentType"]),
                    url: json_str(v, &["url"]).or_else(|| Some(page_url.to_string())),
                    posted_at: json_str(v, &["datePosted"]).and_then(|d| chrono::NaiveDate::parse_from_str(&d[..d.len().min(10)], "%Y-%m-%d").ok()).and_then(|d| d.and_hms_opt(0, 0, 0)).map(|d| d.and_utc().timestamp_millis()),
                    description: json_str(v, &["description"]).map(|d| super::open::strip_html(&d)),
                    external_id: json_str(v, &["/identifier/value", "identifier", "url"]).or_else(|| Some(page_url.to_string())),
                    ..Default::default()
                }));
            }
        } else if ["Organization", "Corporation", "LocalBusiness", "ProfessionalService", "GovernmentOrganization", "EmploymentAgency"].iter().any(|x| t.contains(x))
            && let Some(name) = json_str(v, &["name", "legalName"])
        {
            {
                let same_as: Vec<String> = match v.get("sameAs") {
                    Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).map(str::to_string).collect(),
                    Some(Value::String(s)) => vec![s.clone()],
                    _ => vec![],
                };
                out.push(Item::Company(RawCompany {
                    name,
                    country: country.into(),
                    website: json_str(v, &["url"]),
                    phone: json_str(v, &["telephone"]),
                    email: json_str(v, &["email"]),
                    address: json_str(v, &["/address/streetAddress"]),
                    city: json_str(v, &["/address/addressLocality"]),
                    postcode: json_str(v, &["/address/postalCode"]),
                    description: json_str(v, &["description"]).map(|d| d.chars().take(500).collect()),
                    linkedin: same_as.into_iter().find(|s| s.contains("linkedin.com/company")),
                    kind: t.contains("Government").then(|| "public_body".to_string()),
                    ..Default::default()
                }));
            }
        }
    }
    out
}

// ---------- people on team and leadership pages ----------

/// A plausible person name: 2 to 4 capitalised words, letters only, no role words.
fn looks_like_name(s: &str) -> bool {
    let words: Vec<&str> = s.split_whitespace().collect();
    if !(2..=4).contains(&words.len()) || s.len() > 48 {
        return false;
    }
    let particles = ["de", "du", "des", "la", "le", "ben", "bin", "el", "al", "van", "von", "d'"];
    let ok = words.iter().all(|w| {
        let first = w.chars().next().unwrap_or(' ');
        (first.is_uppercase() || particles.contains(&w.to_lowercase().as_str())) && w.chars().all(|c| c.is_alphabetic() || c == '-' || c == '\'' || c == '’' || c == '.')
    });
    let headings = ["notre", "nos", "our", "the", "meet", "equipe", "team", "contact", "direction", "leadership", "management", "board", "comite", "conseil", "services", "about", "propos", "nous", "rejoignez", "join", "news", "actualites", "groupe", "group", "mot", "message"];
    ok && classify::role_kind(s) == "other" && !words.iter().any(|w| headings.contains(&normalize::fold(w).as_str()))
}

/// Named people with their job title, from schema.org Person data and from
/// "Name" next to "Title" lines (the usual team-page card). Only people whose
/// title says they decide or hire are kept.
pub fn people_in(html: &str) -> Vec<RawContact> {
    let mut out: Vec<RawContact> = Vec::new();
    let mut push = |name: String, role: String, email: Option<String>, linkedin: Option<String>| {
        let kind = classify::role_kind(&role);
        if kind != "other" && !out.iter().any(|c| c.name.eq_ignore_ascii_case(&name)) && out.len() < 40 {
            out.push(RawContact { name, role, email: email.and_then(|e| normalize::clean_email(&e)), linkedin, ..Default::default() });
        }
    };
    for v in json_ld(html) {
        if ld_type(&v).contains("Person")
            && let (Some(name), Some(role)) = (json_str(&v, &["name"]), json_str(&v, &["jobTitle"]))
        {
            let linkedin = match v.get("sameAs") {
                Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).find(|s| s.contains("linkedin.com/in/")).map(str::to_string),
                Some(Value::String(s)) if s.contains("linkedin.com/in/") => Some(s.clone()),
                _ => None,
            };
            push(name, role, json_str(&v, &["email"]), linkedin);
        }
    }
    let doc = scraper::Html::parse_document(html);
    let skip = ["script", "style", "noscript", "svg", "template", "nav", "footer", "header"];
    let lines: Vec<String> = doc
        .root_element()
        .descendants()
        .filter_map(|n| {
            let t = n.value().as_text()?.trim();
            let hidden = n.ancestors().any(|a| a.value().as_element().is_some_and(|e| skip.contains(&e.name())));
            (!t.is_empty() && !hidden).then(|| t.split_whitespace().collect::<Vec<_>>().join(" "))
        })
        .collect();
    for (i, line) in lines.iter().enumerate() {
        if !looks_like_name(line) {
            continue;
        }
        // The title is the next line; the line before counts only when the
        // next one is missing or is another name (title-above-name cards).
        let next = lines.get(i + 1).filter(|n| !looks_like_name(n));
        let candidate = match next {
            Some(n) => Some(n),
            None => i.checked_sub(1).and_then(|j| lines.get(j)),
        };
        if let Some(role) = candidate.filter(|r| r.len() <= 90 && classify::role_kind(r) != "other") {
            push(line.clone(), role.clone(), None, None);
        }
    }
    out
}

// ---------- website enrichment ----------

pub async fn enrich_websites(ctx: &Ctx<'_>) -> Result<(), String> {
    let per_run = ctx.source.config.get("perRun").and_then(Value::as_u64).unwrap_or(40) as i64;
    let max_pages = ctx.source.config.get("maxPagesPerSite").and_then(Value::as_u64).unwrap_or(5) as usize;
    let stale = now_ms() - 60 * 86_400_000;
    let list: Vec<(i64, String, String, String)> = ctx.db.with(|c| {
        let mut st = c.prepare("SELECT id, name, website, country FROM companies WHERE website IS NOT NULL AND opted_out=0 AND (enriched_at IS NULL OR enriched_at<?1) ORDER BY score DESC, id LIMIT ?2")?;
        st.query_map(params![stale, per_run], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect()
    })?;
    if list.is_empty() {
        ctx.task.step("Nothing to visit", "Every company with a website was visited in the last 60 days.");
        return Ok(());
    }
    for (i, (id, name, website, country)) in list.iter().enumerate() {
        if ctx.task.stopped() {
            break;
        }
        ctx.task.progress(i, list.len());
        ctx.task.step(format!("{name}: home page"), "Looking for published HR and contact addresses, phones, a careers page and the team or leadership page.");
        let found = enrich_one(ctx, &website.clone(), country, max_pages).await;
        let mut raw = RawCompany { name: name.clone(), country: country.clone(), website: Some(website.clone()), ..Default::default() };
        match found {
            Ok(f) => {
                ctx.task.log(format!("{name}: {} email(s), {} phone(s), {} decision-maker(s){}", f.emails.len(), f.phones.len(), f.people.len(), if f.careers.is_some() { ", careers page" } else { "" }));
                raw.phone = f.phones.first().cloned();
                raw.careers_url = f.careers.clone();
                raw.hiring = f.hiring;
                raw.linkedin = f.linkedin.clone();
                raw.contacts = f.emails.iter().map(|e| RawContact { email: Some(e.clone()), ..Default::default() }).collect();
                let mut items = vec![Item::Company(raw)];
                items.extend(f.structured);
                ctx.save(items, &f.evidence_url)?;
                // People are saved with the page they were read on, so their provenance is exact.
                if let Some(team_url) = &f.people_url
                    && !f.people.is_empty()
                {
                    let raw = RawCompany { name: name.clone(), country: country.clone(), website: Some(website.clone()), contacts: f.people.clone(), ..Default::default() };
                    ctx.save(vec![Item::Company(raw)], team_url)?;
                }
            }
            Err(e) => ctx.task.log(format!("{name}: {e}")),
        }
        ctx.db.with(|c| c.execute("UPDATE companies SET enriched_at=?1 WHERE id=?2", params![now_ms(), id]))?;
    }
    Ok(())
}

pub struct Found {
    pub emails: Vec<String>,
    pub phones: Vec<String>,
    pub careers: Option<String>,
    pub linkedin: Option<String>,
    pub hiring: bool,
    pub structured: Vec<Item>,
    pub evidence_url: String,
    /// Decision-makers named on a team, leadership or about page.
    pub people: Vec<RawContact>,
    pub people_url: Option<String>,
}

async fn enrich_one(ctx: &Ctx<'_>, website: &str, country: &str, max_pages: usize) -> Result<Found, String> {
    let home = ctx.fetch.page(website, Some(ctx.task)).await?;
    if home.status >= 400 {
        return Err(format!("the site answered {}", home.status));
    }
    let domain = normalize::domain_of(&home.url);
    let mut pages = vec![(home.url.clone(), home.body.clone(), "home")];
    for (url, kind) in useful_links(&home.body, &home.url).into_iter().take(max_pages.saturating_sub(1)) {
        if ctx.task.stopped() {
            break;
        }
        ctx.task.step(format!("{}: {kind} page", domain.clone().unwrap_or_default()), "Reading one more page of the same site, after a polite pause.");
        if let Ok(p) = ctx.fetch.page(&url, Some(ctx.task)).await
            && p.status < 400
        {
            pages.push((p.url, p.body, kind));
        }
    }
    let mut emails = BTreeSet::new();
    let mut phones = BTreeSet::new();
    let mut careers = None;
    let mut hiring = false;
    let mut linkedin = None;
    let mut structured = Vec::new();
    let mut people: Vec<RawContact> = Vec::new();
    let mut people_url = None;
    for (url, html, kind) in &pages {
        if matches!(*kind, "team" | "about" | "home") {
            let found = people_in(html);
            if !found.is_empty() && people.is_empty() {
                people = found;
                people_url = Some(url.clone());
            }
        }
        for e in emails_in(html) {
            // Keep addresses of this company's own domain, or any when the site has no domain of its own.
            let ok = match &domain {
                Some(d) => e.ends_with(&format!("@{d}")) || e.split('@').nth(1).is_some_and(|h| d.ends_with(h) || h.ends_with(d.as_str())),
                None => true,
            };
            if ok {
                emails.insert(e);
            }
        }
        phones.extend(phones_in(html, country));
        let text = normalize::fold(&visible_text(html));
        if *kind == "careers" {
            careers = Some(url.clone());
        }
        if HIRING_WORDS.iter().any(|w| text.contains(&normalize::fold(w))) && *kind == "careers" {
            hiring = true;
        }
        if linkedin.is_none() {
            linkedin = links(html, url).into_iter().map(|(u, _)| u).find(|u| u.contains("linkedin.com/company/"));
        }
        let lds = json_ld(html);
        if lds.iter().any(|v| ld_type(v).contains("JobPosting")) {
            hiring = true;
        }
        structured.extend(ld_items(&lds, country, url).into_iter().filter(|i| matches!(i, Item::Job(_))));
    }
    Ok(Found { emails: emails.into_iter().take(8).collect(), phones: phones.into_iter().collect(), careers, linkedin, hiring, structured, evidence_url: pages.last().map(|p| p.0.clone()).unwrap_or_default(), people, people_url })
}

// ---------- change monitoring ----------

pub fn page_hash(html: &str) -> (String, String) {
    let text = visible_text(html);
    let mut h = Sha256::new();
    h.update(text.as_bytes());
    (crate::db::hex(&h.finalize()), text.chars().take(400).collect())
}

pub async fn watch_pages(ctx: &Ctx<'_>) -> Result<(), String> {
    let per_run = ctx.source.config.get("perRun").and_then(Value::as_u64).unwrap_or(60) as i64;
    let list: Vec<(i64, String, String, String)> = ctx.db.with(|c| {
        let mut st = c.prepare("SELECT c.id, c.name, c.careers_url, c.country FROM companies c LEFT JOIN pages p ON p.url=c.careers_url WHERE c.careers_url IS NOT NULL AND c.opted_out=0 ORDER BY COALESCE(p.fetched_at,0) LIMIT ?1")?;
        st.query_map([per_run], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect()
    })?;
    if list.is_empty() {
        ctx.task.step("No careers pages to watch yet", "Careers pages are found when company websites are visited.");
        return Ok(());
    }
    let mut changed = 0;
    for (i, (id, name, url, country)) in list.iter().enumerate() {
        if ctx.task.stopped() {
            break;
        }
        ctx.task.progress(i, list.len());
        ctx.task.step(format!("{name}: careers page"), "Comparing the page with the last visit to spot a new offer.");
        let page = match ctx.fetch.page(url, Some(ctx.task)).await {
            Ok(p) if p.status < 400 => p,
            Ok(p) => {
                ctx.task.log(format!("{name}: answered {}", p.status));
                continue;
            }
            Err(e) => {
                ctx.task.log(e);
                continue;
            }
        };
        let (hash, excerpt) = page_hash(&page.body);
        let old: Option<String> = ctx.db.with(|c| {
            use rusqlite::OptionalExtension;
            c.query_row("SELECT hash FROM pages WHERE url=?1", [url], |r| r.get(0)).optional()
        })?;
        let now = now_ms();
        let is_change = old.as_deref().is_some_and(|o| o != hash);
        ctx.db.with(|c| {
            c.execute(
                "INSERT INTO pages(url, source_id, hash, title, excerpt, fetched_at, changed_at) VALUES (?1,?2,?3,?4,?5,?6,?7) ON CONFLICT(url) DO UPDATE SET hash=excluded.hash, excerpt=excluded.excerpt, fetched_at=excluded.fetched_at, changed_at=COALESCE(?7, changed_at)",
                params![url, ctx.source.id, hash, fetch::title(&page.body), excerpt, now, is_change.then_some(now)],
            )
        })?;
        if is_change {
            changed += 1;
            ctx.db.with(|c| {
                c.execute("INSERT INTO history(entity, entity_id, field, old, new, at, source_id) VALUES ('company',?1,'careers_page',?2,?3,?4,?5)", params![id, old, hash, now, ctx.source.id])?;
                c.execute("INSERT OR IGNORE INTO signals(title, url, summary, kind, published_at, country, company_id, source_id, created) VALUES (?1,?2,?3,'hiring',?4,?5,?6,?7,?4)", params![format!("{name}: careers page changed"), format!("{url}#{}", &hash[..8]), excerpt, now, country, id, ctx.source.id])
            })?;
            let lds = json_ld(&page.body);
            ctx.save(ld_items(&lds, country, url).into_iter().filter(|i| matches!(i, Item::Job(_))).collect(), url)?;
        }
    }
    ctx.task.log(format!("{changed} careers page(s) changed"));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn people_on_a_team_page() {
        let html = r#"<html><body><nav><a>Notre Équipe</a></nav>
          <h2>Notre Équipe</h2><p>Direction</p>
          <div class="card"><h3>Amira Ben Salah</h3><p>Directrice Générale</p></div>
          <div class="card"><h3>KARIM TRABELSI</h3><span>CTO &amp; Co-fondateur</span></div>
          <div class="card"><h3>Sami Gharbi</h3><p>Engineering Manager</p></div>
          <div class="card"><h3>Lina Haddad</h3><p>Développeuse front-end</p></div>
          <script type="application/ld+json">{"@type":"Person","name":"Nour Jaziri","jobTitle":"Talent Acquisition Specialist","sameAs":["https://www.linkedin.com/in/nour"]}</script>
          </body></html>"#;
        let p = people_in(html);
        let names: Vec<(&str, String)> = p.iter().map(|c| (c.name.as_str(), classify::role_kind(&c.role).to_string())).collect();
        assert!(names.contains(&("Nour Jaziri", "hr".into())), "{names:?}");
        assert!(names.contains(&("Amira Ben Salah", "executive".into())), "{names:?}");
        assert!(names.contains(&("KARIM TRABELSI", "founder".into())), "{names:?}");
        assert!(names.contains(&("Sami Gharbi", "manager".into())), "{names:?}");
        assert!(!names.iter().any(|(n, _)| *n == "Lina Haddad" || n.contains("quipe")), "{names:?}");
        assert_eq!(p.iter().find(|c| c.name == "Nour Jaziri").and_then(|c| c.linkedin.clone()).as_deref(), Some("https://www.linkedin.com/in/nour"));
    }

    const LIST: &str = r#"<html><body><ul>
      <li class="co"><h3>Acme Industries</h3><span class="tel">71 234 567</span><a class="site" href="/acme">site</a><a href="mailto:rh@acme.tn">mail</a></li>
      <li class="co"><h3>Beta SARL</h3><span class="tel"></span></li>
    </ul><a class="next" href="?page=2">Suivant</a></body></html>"#;

    #[test]
    fn rules_read_records() {
        let rules = Rules {
            item_selector: "li.co".into(),
            fields: vec![
                FieldRule { name: "name".into(), selector: "h3".into(), attr: None },
                FieldRule { name: "phone".into(), selector: ".tel".into(), attr: None },
                FieldRule { name: "website".into(), selector: "a.site".into(), attr: Some("href".into()) },
                FieldRule { name: "email".into(), selector: "a[href^=mailto]".into(), attr: Some("href".into()) },
            ],
            maps_to: "company".into(),
            ..Default::default()
        };
        let rows = extract(LIST, "https://dir.tn/list", &rules);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["website"], "https://dir.tn/acme");
        assert_eq!(rows[0]["email"], "rh@acme.tn");
        assert!(!rows[1].contains_key("phone"), "empty values are left out");
        assert_eq!(next_link(LIST, "https://dir.tn/list", "a.next").as_deref(), Some("https://dir.tn/list?page=2"));
        assert!(matches!(row_to_item(&rows[0], &rules, "TN", Some("TN-11")), Some(Item::Company(_))));
    }

    #[test]
    fn contact_details_are_found_even_when_hidden() {
        // "rh@acme.tn" encoded the Cloudflare way with key 0x42.
        let key = 0x42u8;
        let hex: String = std::iter::once(key).chain("rh@acme.tn".bytes().map(|b| b ^ key)).map(|b| format!("{b:02x}")).collect();
        assert_eq!(decode_cfemail(&hex).as_deref(), Some("rh@acme.tn"));
        let html = format!(r#"<p>Écrivez à jobs [at] acme [dot] tn ou contact@acme.tn</p><a data-cfemail="{hex}"></a><a href="tel:+21671234567">Appel</a><p>Tél : 71 234 568</p><img src="logo@2x.png">"#);
        let emails = emails_in(&html);
        assert!(emails.contains(&"jobs@acme.tn".to_string()), "{emails:?}");
        assert!(emails.contains(&"contact@acme.tn".to_string()));
        assert!(emails.contains(&"rh@acme.tn".to_string()));
        assert_eq!(emails.len(), 3);
        let phones = phones_in(&html, "TN");
        assert!(phones.contains(&"+21671234567".to_string()) && phones.contains(&"+21671234568".to_string()));
    }

    #[test]
    fn useful_links_and_structured_data() {
        let html = r#"<a href="/fr/carrieres">Carrières</a><a href="/contact">Contact</a><a href="https://other.com/contact">x</a>
            <script type="application/ld+json">{"@context":"https://schema.org","@graph":[{"@type":"Organization","name":"Acme","telephone":"+216 71 000 000","sameAs":["https://www.linkedin.com/company/acme"]},
            {"@type":"JobPosting","title":"Ingénieur qualité","datePosted":"2026-12-01","hiringOrganization":{"name":"Acme"},"jobLocation":{"address":{"addressLocality":"Sousse"}}}]}</script>"#;
        let l = useful_links(html, "https://www.acme.tn/");
        assert_eq!(l[0], ("https://www.acme.tn/fr/carrieres".to_string(), "careers"));
        assert_eq!(l[1].1, "contact");
        let items = ld_items(&json_ld(html), "TN", "https://www.acme.tn/");
        assert_eq!(items.len(), 2);
        assert!(items.iter().any(|i| matches!(i, Item::Job(j) if j.location.as_deref() == Some("Sousse") && j.posted_at.is_some())));
        assert!(items.iter().any(|i| matches!(i, Item::Company(c) if c.linkedin.is_some())));
    }
}
