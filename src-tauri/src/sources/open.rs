//! Open connectors: Google Places (your key), RSS news with feed discovery,
//! CKAN portals and data.gouv.fr dataset discovery.

use rusqlite::params;
use serde_json::{Value, json};
use std::time::Duration;

use super::Ctx;
use crate::db::{json_f64, json_str, now_ms};
use crate::geo;
use crate::normalize::{Item, RawCompany, RawSignal};

/// Search words for a sector, in French (both countries search in French).
pub fn sector_query(id: &str) -> &'static str {
    match id {
        "it_software" => "société informatique",
        "telecom" => "télécommunications",
        "engineering" => "bureau d'études ingénierie",
        "industry" => "usine industrie",
        "energy" => "énergie",
        "construction" => "entreprise BTP",
        "transport_logistics" => "transport logistique",
        "retail" => "distribution commerce",
        "hospitality_tourism" => "hôtel",
        "health" => "clinique",
        "finance" => "banque assurance",
        "consulting" => "cabinet de conseil",
        "legal_accounting" => "cabinet expertise comptable",
        "education" => "centre de formation",
        "media_marketing" => "agence de communication",
        "agri_food" => "agroalimentaire",
        "textile" => "textile confection",
        "automotive" => "automobile",
        "public" => "administration",
        "ngo" => "association",
        "real_estate" => "promoteur immobilier",
        _ => "entreprise",
    }
}

// ---------- Google Places (New) ----------

pub async fn google_places(ctx: &Ctx<'_>) -> Result<(), String> {
    let key = super::key(&ctx.source.id).ok_or("Add your Google Maps Platform key to this source first (Source Manager → Key).")?;
    let country = if ctx.source.pack == "FR" { "FR" } else { "TN" };
    if ctx.targets.country != country || ctx.targets.regions.is_empty() {
        return Err("Choose your areas in your profile first.".into());
    }
    let sectors: Vec<String> = if ctx.targets.target_sectors.is_empty() { vec!["".into()] } else { ctx.targets.target_sectors.clone() };
    let country_name = if country == "FR" { "France" } else { "Tunisie" };
    let max = ctx.max_items();
    let mut total = 0;
    let jobs: Vec<(String, String)> = ctx.targets.regions.iter().flat_map(|r| sectors.iter().map(move |s| (r.clone(), s.clone()))).collect();
    for (i, (area, sector)) in jobs.iter().enumerate() {
        if ctx.task.stopped() || total >= max {
            break;
        }
        let place = geo::area_name(country, area).unwrap_or(area);
        let text = format!("{} {place} {country_name}", sector_query(sector));
        ctx.task.step(format!("Google Maps: “{text}”"), "Using the official Places API with your key. Each search uses part of your Google quota.");
        ctx.task.progress(i, jobs.len());
        let mut token: Option<String> = None;
        for _page in 0..3 {
            let mut body = json!({ "textQuery": text, "pageSize": 20, "languageCode": "fr", "regionCode": country.to_lowercase() });
            if let Some(t) = &token {
                body["pageToken"] = json!(t);
            }
            let res = ctx
                .fetch
                .http
                .post("https://places.googleapis.com/v1/places:searchText")
                .header("X-Goog-Api-Key", &key)
                .header("X-Goog-FieldMask", "places.id,places.displayName,places.formattedAddress,places.location,places.websiteUri,places.nationalPhoneNumber,places.internationalPhoneNumber,places.primaryType,nextPageToken")
                .json(&body)
                .send()
                .await
                .map_err(|e| e.to_string())?;
            let status = res.status().as_u16();
            let v: Value = res.json().await.unwrap_or(Value::Null);
            if status >= 400 {
                return Err(format!("Google refused the request ({status}): {}", json_str(&v, &["/error/message"]).unwrap_or_default()));
            }
            let places = v.get("places").and_then(Value::as_array).cloned().unwrap_or_default();
            let items: Vec<Item> = places
                .iter()
                .filter_map(|p| {
                    Some(Item::Company(RawCompany {
                        name: json_str(p, &["/displayName/text"])?,
                        country: country.into(),
                        governorate: Some(area.clone()),
                        address: json_str(p, &["formattedAddress"]),
                        lat: json_f64(p, &["/location/latitude"]),
                        lon: json_f64(p, &["/location/longitude"]),
                        website: json_str(p, &["websiteUri"]),
                        phone: json_str(p, &["internationalPhoneNumber", "nationalPhoneNumber"]),
                        activity: json_str(p, &["primaryType"]),
                        sector: (!sector.is_empty()).then(|| sector.clone()),
                        ..Default::default()
                    }))
                })
                .collect();
            total += items.len();
            ctx.save(items, "https://maps.google.com")?;
            token = json_str(&v, &["nextPageToken"]);
            if token.is_none() || !ctx.task.sleep(1500).await {
                break;
            }
        }
    }
    Ok(())
}

// ---------- RSS ----------

pub fn strip_html(s: &str) -> String {
    let re = regex::Regex::new(r"(?s)<[^>]*>").unwrap();
    let t = re.replace_all(s, " ");
    t.replace("&nbsp;", " ").replace("&amp;", "&").replace("&#39;", "'").replace("&quot;", "\"").replace("&rsquo;", "’").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Finds the feeds a page announces in <link rel="alternate">.
pub fn discover_feeds(html: &str, base: &str) -> Vec<String> {
    let Ok(base) = url::Url::parse(base) else { return vec![] };
    let doc = scraper::Html::parse_document(html);
    let sel = scraper::Selector::parse(r#"link[rel="alternate"]"#).unwrap();
    doc.select(&sel)
        .filter(|l| l.value().attr("type").is_some_and(|t| t.contains("rss") || t.contains("atom")))
        .filter_map(|l| base.join(l.value().attr("href")?).ok().map(|u| u.to_string()))
        .collect()
}

pub fn parse_feed(bytes: &[u8], country: &str) -> Result<Vec<RawSignal>, String> {
    let feed = feed_rs::parser::parse(bytes).map_err(|e| format!("Not a readable feed: {e}"))?;
    Ok(feed
        .entries
        .into_iter()
        .filter_map(|e| {
            let title = e.title.map(|t| strip_html(&t.content))?;
            let url = e.links.first().map(|l| l.href.clone())?;
            Some(RawSignal {
                title,
                url,
                summary: e.summary.map(|s| strip_html(&s.content)).filter(|s| !s.is_empty()),
                published_at: e.published.or(e.updated).map(|d| d.timestamp().as_millisecond()),
                country: Some(country.to_string()),
                legal_id: None,
            })
        })
        .collect())
}

pub async fn rss(ctx: &Ctx<'_>) -> Result<(), String> {
    let country = if ctx.source.pack == "FR" { "FR" } else { "TN" };
    let sites: Vec<String> = ctx.source.config.get("sites").and_then(Value::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
    let mut known: serde_json::Map<String, Value> = ctx.source.config.get("feeds").and_then(Value::as_object).cloned().unwrap_or_default();
    for (i, site) in sites.iter().enumerate() {
        if ctx.task.stopped() {
            break;
        }
        ctx.task.progress(i, sites.len());
        let feed = match known.get(site).and_then(Value::as_str) {
            Some(f) => Some(f.to_string()),
            None => {
                ctx.task.step(format!("Looking for the news feed of {site}"), "Sites announce their RSS feed in their home page; the app reads that announcement.");
                let mut found = None;
                if let Ok(page) = ctx.fetch.page(site, Some(ctx.task)).await {
                    if page.content_type.contains("xml") || page.body.trim_start().starts_with("<?xml") {
                        found = Some(site.clone());
                    } else {
                        found = discover_feeds(&page.body, &page.url).into_iter().next();
                    }
                }
                if found.is_none() {
                    for tail in ["/feed", "/rss", "/rss.xml", "/feed/"] {
                        let guess = format!("{}{tail}", site.trim_end_matches('/'));
                        if let Ok(p) = ctx.fetch.page(&guess, Some(ctx.task)).await
                            && p.status < 400
                            && (p.content_type.contains("xml") || p.body.contains("<rss") || p.body.contains("<feed"))
                        {
                            found = Some(guess);
                            break;
                        }
                    }
                }
                if let Some(f) = &found {
                    known.insert(site.clone(), json!(f));
                }
                found
            }
        };
        let Some(feed) = feed else {
            ctx.error(format!("No news feed found on {site}."));
            continue;
        };
        ctx.task.step(format!("Reading {feed}"), "Only headlines, links and short summaries are kept; articles stay on the publisher's site.");
        match ctx.fetch.page(&feed, Some(ctx.task)).await {
            Ok(page) => match parse_feed(page.body.as_bytes(), country) {
                Ok(list) => {
                    let t = ctx.save(list.into_iter().map(Item::Signal).collect(), &feed)?;
                    ctx.task.log(format!("{site}: {} new headlines", t.created));
                }
                Err(e) => ctx.error(format!("{site}: {e}")),
            },
            Err(e) => ctx.error(e),
        }
    }
    let mut cfg = ctx.source.config.clone();
    cfg["feeds"] = Value::Object(known);
    ctx.db.with(|c| c.execute("UPDATE sources SET config=?1 WHERE id=?2", params![cfg.to_string(), ctx.source.id]))?;
    Ok(())
}

// ---------- discovery (CKAN, udata) ----------

fn add_discovered(ctx: &Ctx<'_>, url: &str, title: &str, note: &str, country: &str) -> Result<bool, String> {
    let n = ctx.db.with(|c| {
        c.execute("INSERT OR IGNORE INTO discovered(url, title, kind, country, note, found_by, created) VALUES (?1,?2,'dataset',?3,?4,?5,?6)", params![url, title, country, note, ctx.source.id, now_ms()])
    })?;
    Ok(n > 0)
}

fn queries(ctx: &Ctx<'_>) -> Vec<String> {
    ctx.source.config.get("query").and_then(Value::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_else(|| vec!["entreprises".into()])
}

pub async fn ckan(ctx: &Ctx<'_>) -> Result<(), String> {
    let base = ctx.source.config.get("baseUrl").and_then(Value::as_str).unwrap_or(&ctx.source.url).trim_end_matches('/').to_string();
    let country = if ctx.source.pack == "FR" { "FR" } else { "TN" };
    ctx.task.step(format!("Checking {base}"), "Making sure this portal speaks the CKAN open-data language.");
    let ok = ctx.fetch.http.get(format!("{base}/api/3/action/status_show")).timeout(Duration::from_secs(20)).send().await.map(|r| r.status().is_success()).unwrap_or(false);
    if !ok {
        return Err(format!("{base} does not answer like a CKAN portal (api/3/action). Check the address in the source settings."));
    }
    let mut added = 0;
    for q in queries(ctx) {
        if ctx.task.stopped() {
            break;
        }
        ctx.task.step(format!("Searching datasets: “{q}”"), "Looking for public lists of companies and institutions.");
        let body: Value = ctx.fetch.http.get(format!("{base}/api/3/action/package_search")).query(&[("q", q.as_str()), ("rows", "20")]).send().await.map_err(|e| e.to_string())?.json().await.unwrap_or(Value::Null);
        for d in body.pointer("/result/results").and_then(Value::as_array).cloned().unwrap_or_default() {
            let (Some(name), Some(title)) = (json_str(&d, &["name"]), json_str(&d, &["title"])) else { continue };
            let formats: Vec<String> = d.get("resources").and_then(Value::as_array).map(|a| a.iter().filter_map(|r| json_str(r, &["format"])).collect()).unwrap_or_default();
            let note = format!("{} · {}", json_str(&d, &["/organization/title"]).unwrap_or_default(), formats.join(", "));
            if add_discovered(ctx, &format!("{base}/dataset/{name}"), &title, &note, country)? {
                added += 1;
            }
        }
        if !ctx.task.sleep(800).await {
            break;
        }
    }
    ctx.task.log(format!("{added} new datasets proposed in Discovery"));
    Ok(())
}

pub async fn udata(ctx: &Ctx<'_>) -> Result<(), String> {
    let mut added = 0;
    for q in queries(ctx) {
        if ctx.task.stopped() {
            break;
        }
        ctx.task.step(format!("data.gouv.fr: “{q}”"), "Looking for public lists of companies on the national open-data portal.");
        let body: Value = ctx.fetch.http.get("https://www.data.gouv.fr/api/1/datasets/").query(&[("q", q.as_str()), ("page_size", "20")]).send().await.map_err(|e| e.to_string())?.json().await.unwrap_or(Value::Null);
        for d in body.get("data").and_then(Value::as_array).cloned().unwrap_or_default() {
            let (Some(url), Some(title)) = (json_str(&d, &["page"]), json_str(&d, &["title"])) else { continue };
            let formats: Vec<String> = d.get("resources").and_then(Value::as_array).map(|a| a.iter().filter_map(|r| json_str(r, &["format"])).collect::<std::collections::BTreeSet<_>>().into_iter().collect()).unwrap_or_default();
            let note = format!("{} · {} · {}", json_str(&d, &["/organization/name"]).unwrap_or_default(), json_str(&d, &["license"]).unwrap_or_default(), formats.join(", "));
            if add_discovered(ctx, &url, &title, &note, "FR")? {
                added += 1;
            }
        }
        if !ctx.task.sleep(800).await {
            break;
        }
    }
    ctx.task.log(format!("{added} new datasets proposed in Discovery"));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feeds_are_discovered_and_parsed() {
        let html = r#"<html><head><link rel="alternate" type="application/rss+xml" href="/feed/"><link rel="alternate" hreflang="en" href="/en"></head></html>"#;
        assert_eq!(discover_feeds(html, "https://news.tn/"), vec!["https://news.tn/feed/"]);
        let xml = r#"<?xml version="1.0"?><rss version="2.0"><channel><title>N</title>
            <item><title>Acme recrute à Sfax</title><link>https://news.tn/a</link><description>&lt;p&gt;50 postes&lt;/p&gt;</description><pubDate>Tue, 22 Dec 2026 09:30:00 +0100</pubDate></item>
        </channel></rss>"#;
        let items = parse_feed(xml.as_bytes(), "TN").unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].summary.as_deref(), Some("50 postes"));
        assert!(items[0].published_at.unwrap() > 0);
    }
}
