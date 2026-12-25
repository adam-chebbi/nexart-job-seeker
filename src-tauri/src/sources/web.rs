//! Free sources that reach the whole web:
//! - Wikidata: the open knowledge graph (CC0). Companies with website,
//!   industry, head office, CEO and founders, each linked to its entity page.
//! - GDELT: news from websites worldwide, filtered by country (free, no key).
//! - Web search: your own SearXNG (free, self-hosted) or Brave Search's free
//!   plan. Result sites become companies that the website reader then visits.

use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use super::Ctx;
use crate::geo;
use crate::normalize::{self, Item, RawCompany, RawContact, RawSignal};

const WIKIDATA: &str = "https://query.wikidata.org/sparql";
const GDELT: &str = "https://api.gdeltproject.org/api/v2/doc/doc";
const BRAVE: &str = "https://api.search.brave.com/res/v1/web/search";

fn profile_country(ctx: &Ctx) -> String {
    if ctx.source.pack == "FR" || ctx.source.pack == "TN" { ctx.source.pack.clone() } else { ctx.targets.country.clone() }
}

fn place_codes(ctx: &Ctx, country: &str) -> Vec<String> {
    if ctx.targets.country == country { ctx.targets.regions.clone() } else { vec![] }
}

// ---------- Wikidata ----------

/// SPARQL for companies of one country, optionally with a head office inside
/// the given governorates (ISO 3166-2, P300) or départements (INSEE, P2586).
pub fn wikidata_query(country: &str, codes: &[String], limit: usize) -> String {
    let q = if country == "FR" { "Q142" } else { "Q948" };
    let region = if codes.is_empty() {
        String::new()
    } else {
        let prop = if country == "FR" { "P2586" } else { "P300" };
        let list = codes.iter().map(|c| format!("\"{}\"", c.replace(['"', '\\'], ""))).collect::<Vec<_>>().join(", ");
        format!("?c wdt:P159 ?hq0 . ?hq0 wdt:P131* ?r . ?r wdt:{prop} ?code . FILTER(?code IN ({list}))")
    };
    format!(
        r#"SELECT ?c ?cLabel ?site ?industryLabel ?ceoLabel ?founderLabel ?hqLabel ?coord ?employees ?li ?desc ?code WHERE {{
  ?c wdt:P17 wd:{q} ; wdt:P856 ?site ; wdt:P452 ?industry .
  {region}
  FILTER NOT EXISTS {{ ?c wdt:P576 ?ended }}
  OPTIONAL {{ ?c wdt:P159 ?hq . OPTIONAL {{ ?hq wdt:P625 ?coord }} }}
  OPTIONAL {{ ?c wdt:P169 ?ceo }}
  OPTIONAL {{ ?c wdt:P112 ?founder . ?founder wdt:P31 wd:Q5 }}
  OPTIONAL {{ ?c wdt:P1128 ?employees }}
  OPTIONAL {{ ?c wdt:P4264 ?li }}
  OPTIONAL {{ ?c schema:description ?desc FILTER(LANG(?desc) = "fr") }}
  SERVICE wikibase:label {{ bd:serviceParam wikibase:language "fr,en". }}
}} LIMIT {limit}"#
    )
}

fn size_bucket(n: f64) -> &'static str {
    match n as i64 {
        ..=9 => "1-9",
        10..=49 => "10-49",
        50..=249 => "50-249",
        _ => "250+",
    }
}

/// Wikidata rows (one per combination) grouped into one company per entity.
pub fn parse_wikidata(body: &Value, country: &str) -> Vec<(String, RawCompany)> {
    let rows = body.pointer("/results/bindings").and_then(Value::as_array).cloned().unwrap_or_default();
    let v = |b: &Value, k: &str| b.get(k).and_then(|x| x.get("value")).and_then(Value::as_str).map(str::to_string);
    let mut by: BTreeMap<String, (RawCompany, BTreeSet<String>)> = BTreeMap::new();
    for b in &rows {
        let (Some(entity), Some(name)) = (v(b, "c"), v(b, "cLabel")) else { continue };
        // An unlabeled entity comes back as its Q-number: not a usable name.
        if name.starts_with('Q') && name[1..].chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let entry = by.entry(entity.clone()).or_insert_with(|| {
            let (lon, lat) = v(b, "coord")
                .and_then(|p| {
                    let inner = p.trim_start_matches("Point(").trim_end_matches(')').to_string();
                    let mut it = inner.split_whitespace().map(|x| x.parse::<f64>().ok());
                    Some((it.next()??, it.next()??))
                })
                .map(|(a, b)| (Some(a), Some(b)))
                .unwrap_or((None, None));
            (
                RawCompany {
                    name: name.clone(),
                    country: country.into(),
                    website: v(b, "site"),
                    city: v(b, "hqLabel"),
                    governorate: v(b, "code"),
                    lat,
                    lon,
                    size: v(b, "employees").and_then(|e| e.parse::<f64>().ok()).map(|n| size_bucket(n).to_string()),
                    linkedin: v(b, "li").map(|id| format!("https://www.linkedin.com/company/{id}")),
                    description: v(b, "desc"),
                    ..Default::default()
                },
                BTreeSet::new(),
            )
        });
        if let Some(ind) = v(b, "industryLabel") {
            entry.1.insert(ind);
        }
        let mut person = |label: Option<String>, role: &str| {
            if let Some(n) = label.filter(|n| !n.starts_with("http") && !(n.starts_with('Q') && n[1..].chars().all(|c| c.is_ascii_digit())))
                && !entry.0.contacts.iter().any(|c| c.name == n)
            {
                entry.0.contacts.push(RawContact { name: n, role: role.into(), ..Default::default() });
            }
        };
        person(v(b, "ceoLabel"), "Directeur général (CEO)");
        person(v(b, "founderLabel"), "Fondateur");
    }
    by.into_iter()
        .map(|(entity, (mut c, industries))| {
            c.activity = (!industries.is_empty()).then(|| industries.into_iter().collect::<Vec<_>>().join(", "));
            (entity, c)
        })
        .collect()
}

pub async fn wikidata(ctx: &Ctx<'_>) -> Result<(), String> {
    let country = profile_country(ctx);
    let codes = place_codes(ctx, &country);
    let limit = ctx.max_items().min(2000);
    ctx.task.step(
        if codes.is_empty() { format!("Wikidata: companies in {country}") } else { format!("Wikidata: companies in your {} area(s)", codes.len()) },
        "Asking the open knowledge graph for companies with a website, industry, head office, CEO and founders.",
    );
    let query = wikidata_query(&country, &codes, limit);
    let res = ctx
        .fetch
        .http
        .get(WIKIDATA)
        .query(&[("query", query.as_str()), ("format", "json")])
        .header("Accept", "application/sparql-results+json")
        .timeout(Duration::from_secs(70))
        .send()
        .await
        .map_err(|e| format!("Could not reach Wikidata: {e}"))?;
    let status = res.status().as_u16();
    if status == 429 {
        return Err("Wikidata asks to slow down. The next run will try again.".into());
    }
    if status >= 400 {
        return Err(format!("Wikidata answered {status}. With many areas the query can time out: try fewer areas, or a lower maximum."));
    }
    let body: Value = res.json().await.map_err(|e| format!("Wikidata sent an unreadable answer: {e}"))?;
    let companies = parse_wikidata(&body, &country);
    ctx.task.log(format!("{} companies from Wikidata", companies.len()));
    for (i, (entity, c)) in companies.into_iter().enumerate() {
        if ctx.task.stopped() {
            break;
        }
        ctx.task.progress(i, limit);
        // Each company keeps its own entity page as source.
        ctx.save(vec![Item::Company(c)], &entity)?;
    }
    Ok(())
}

// ---------- GDELT ----------

pub fn gdelt_queries(country: &str) -> Vec<String> {
    let cc = if country == "FR" { "FR" } else { "TS" }; // GDELT uses FIPS codes: Tunisia is TS.
    [
        r#"(recrutement OR recrute OR embauche OR "offres d'emploi" OR hiring)"#,
        r#"("levée de fonds" OR startup OR investissement OR funding)"#,
        r#"("nouvelle usine" OR implantation OR "nouveau site" OR extension)"#,
        r#"("redressement judiciaire" OR liquidation OR licenciements)"#,
    ]
    .iter()
    .map(|q| format!("{q} sourcecountry:{cc}"))
    .collect()
}

pub fn parse_gdelt(body: &Value, country: &str) -> Vec<RawSignal> {
    body.get("articles")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|x| {
                    let title = x.get("title")?.as_str()?.trim().to_string();
                    let url = x.get("url")?.as_str()?.to_string();
                    let at = x.get("seendate").and_then(Value::as_str).and_then(|d| chrono::NaiveDateTime::parse_from_str(d, "%Y%m%dT%H%M%SZ").ok()).map(|d| d.and_utc().timestamp_millis());
                    (!title.is_empty()).then(|| RawSignal { title, url, summary: x.get("domain").and_then(Value::as_str).map(str::to_string), published_at: at, country: Some(country.into()), legal_id: None })
                })
                .collect()
        })
        .unwrap_or_default()
}

pub async fn gdelt(ctx: &Ctx<'_>) -> Result<(), String> {
    let country = profile_country(ctx);
    let span = ctx.source.config.get("timespan").and_then(Value::as_str).unwrap_or("7d").to_string();
    let per = ctx.max_items().clamp(20, 250).to_string();
    let queries = gdelt_queries(&country);
    for (i, q) in queries.iter().enumerate() {
        if ctx.task.stopped() {
            break;
        }
        ctx.task.progress(i, queries.len());
        ctx.task.step(format!("GDELT: {}", q.split(" sourcecountry").next().unwrap_or(q)), "Reading headlines from news websites worldwide about this country, from the last days.");
        let res = ctx
            .fetch
            .http
            .get(GDELT)
            .query(&[("query", q.as_str()), ("mode", "ArtList"), ("format", "json"), ("maxrecords", per.as_str()), ("timespan", span.as_str()), ("sort", "DateDesc")])
            .timeout(Duration::from_secs(40))
            .send()
            .await
            .map_err(|e| format!("Could not reach GDELT: {e}"))?;
        let text = res.text().await.unwrap_or_default();
        if !text.trim_start().starts_with('{') {
            ctx.error(format!("GDELT did not answer this search ({}).", text.chars().take(90).collect::<String>().trim()));
        } else if let Ok(body) = serde_json::from_str::<Value>(&text) {
            let items: Vec<Item> = parse_gdelt(&body, &country).into_iter().map(Item::Signal).collect();
            ctx.task.log(format!("{} headline(s)", items.len()));
            ctx.save(items, "https://www.gdeltproject.org")?;
        }
        // GDELT asks for at most one request every 5 seconds.
        if i + 1 < queries.len() && !ctx.task.sleep(6000).await {
            break;
        }
    }
    Ok(())
}

// ---------- web search ----------

/// Sites that are platforms, directories, media or public bodies, not an employer's own site.
const NOT_COMPANY: &[&str] = &[
    "linkedin.com", "facebook.com", "instagram.com", "twitter.com", "x.com", "youtube.com", "tiktok.com", "wikipedia.org", "wikidata.org", "google.com", "indeed.com", "glassdoor", "welcometothejungle.com", "apec.fr",
    "francetravail.fr", "pole-emploi.fr", "hellowork.com", "meteojob.com", "monster.", "tanitjobs.com", "keejob.com", "optioncarriere", "emploi.nat.tn", "societe.com", "pappers.fr", "infogreffe.fr", "verif.com", "pagesjaunes",
    "goafricaonline.com", "kompass.com", "manageo.fr", "annuaire-entreprises.data.gouv.fr", "gouv.fr", "gov.tn", "nat.tn", "lefigaro.fr", "lemonde.fr", "lesechos.fr", "businessnews.com.tn", "webmanagercenter.com", "ilboursa.com",
    "lapresse.tn", "leaders.com.tn", "kapitalis.com", "jobs.", "emploi.", "amazon.", "booking.com", "tripadvisor.", "yelp.", "crunchbase.com", "reddit.com", "medium.com", "github.com",
];

pub fn is_company_site(domain: &str) -> bool {
    !NOT_COMPANY.iter().any(|b| domain.contains(b))
}

/// The brand in a page title like "Accueil - Acme Tunisie | Logiciels".
pub fn site_name(title: &str, domain: &str) -> String {
    let generic = ["accueil", "home", "bienvenue", "welcome", "contact", "contactez-nous", "page d'accueil", "site officiel", "official site", "a propos", "about us"];
    let parts: Vec<String> = title.split(['|', '–', '—', '·', ':']).flat_map(|p| p.split(" - ")).map(|p| p.trim().to_string()).filter(|p| p.len() >= 2 && p.len() <= 60).collect();
    let stem = domain.split('.').next().unwrap_or(domain).replace('-', "");
    let useful: Vec<&String> = parts.iter().filter(|p| !generic.contains(&normalize::fold(p).as_str())).collect();
    if let Some(p) = useful.iter().find(|p| normalize::fold(p).replace([' ', '-'], "").contains(&stem) || stem.contains(&normalize::fold(p).replace([' ', '-'], ""))) {
        return (*p).clone();
    }
    useful.last().map(|p| (*p).clone()).unwrap_or_else(|| stem.to_string())
}

/// Searches built from the profile: sectors and roles in each chosen area.
pub fn search_queries(ctx: &Ctx, country: &str, max: usize) -> Vec<(String, Option<String>)> {
    let mut places: Vec<(String, Option<String>)> = place_codes(ctx, country).iter().filter_map(|c| geo::area_name(country, c).map(|n| (n.to_string(), Some(c.clone())))).take(3).collect();
    if places.is_empty() {
        places.push((if country == "FR" { "France" } else { "Tunisie" }.to_string(), None));
    }
    let sectors: Vec<&str> = ctx.targets.target_sectors.iter().map(|s| crate::classify::sector_label(s, "fr")).take(3).collect();
    let roles: Vec<&String> = ctx.targets.target_roles.iter().take(2).collect();
    let mut out = Vec::new();
    for (place, code) in &places {
        for s in &sectors {
            out.push((format!("entreprise {s} {place}"), code.clone()));
            out.push((format!("{s} {place} recrutement"), code.clone()));
            out.push((format!("\"notre équipe\" {s} {place}"), code.clone()));
        }
        for r in &roles {
            out.push((format!("{r} {place} candidature spontanée"), code.clone()));
        }
        if sectors.is_empty() && roles.is_empty() {
            out.push((format!("entreprise {place} recrutement"), code.clone()));
        }
    }
    out.truncate(max);
    out
}

struct Hit {
    url: String,
    title: String,
    snippet: String,
}

async fn search(ctx: &Ctx<'_>, q: &str, country: &str) -> Result<Vec<Hit>, String> {
    let instance = ctx.source.config.get("instance").and_then(Value::as_str).map(|s| s.trim().trim_end_matches('/').to_string()).filter(|s| !s.is_empty());
    if let Some(key) = super::key(&ctx.source.id) {
        let res = ctx
            .fetch
            .http
            .get(BRAVE)
            .query(&[("q", q), ("count", "20"), ("search_lang", "fr"), ("country", if country == "FR" { "FR" } else { "ALL" })])
            .header("X-Subscription-Token", key)
            .header("Accept", "application/json")
            .timeout(Duration::from_secs(30))
            .send()
            .await
            .map_err(|e| format!("Could not reach Brave Search: {e}"))?;
        let status = res.status().as_u16();
        if status == 429 {
            return Err("Brave Search: the free plan's limit is reached for now.".into());
        }
        if status >= 400 {
            return Err(format!("Brave Search answered {status}. Check the key."));
        }
        let body: Value = res.json().await.unwrap_or(Value::Null);
        let hits = body.pointer("/web/results").and_then(Value::as_array).cloned().unwrap_or_default();
        return Ok(hits.iter().filter_map(|h| Some(Hit { url: h.get("url")?.as_str()?.into(), title: h.get("title").and_then(Value::as_str).unwrap_or("").into(), snippet: h.get("description").and_then(Value::as_str).unwrap_or("").into() })).collect());
    }
    let Some(base) = instance else {
        return Err("Web search needs an engine: paste the address of your SearXNG (free, self-hosted), or add a Brave Search key (free plan).".into());
    };
    let res = ctx
        .fetch
        .http
        .get(format!("{base}/search"))
        .query(&[("q", q), ("format", "json"), ("language", "fr"), ("safesearch", "1")])
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .map_err(|e| format!("Could not reach your SearXNG at {base}: {e}"))?;
    if res.status().as_u16() == 403 {
        return Err("Your SearXNG refuses JSON: add \"json\" under search.formats in its settings.yml.".into());
    }
    let body: Value = res.json().await.map_err(|_| "SearXNG did not answer in JSON. Turn on the json format in its settings.".to_string())?;
    let hits = body.get("results").and_then(Value::as_array).cloned().unwrap_or_default();
    Ok(hits.iter().filter_map(|h| Some(Hit { url: h.get("url")?.as_str()?.into(), title: h.get("title").and_then(Value::as_str).unwrap_or("").into(), snippet: h.get("content").and_then(Value::as_str).unwrap_or("").into() })).collect())
}

pub async fn web_search(ctx: &Ctx<'_>) -> Result<(), String> {
    let country = profile_country(ctx);
    let max_q = ctx.source.config.get("maxQueries").and_then(Value::as_u64).unwrap_or(12) as usize;
    let max_sites = ctx.max_items();
    let queries = search_queries(ctx, &country, max_q);
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for (i, (q, code)) in queries.iter().enumerate() {
        if ctx.task.stopped() || seen.len() >= max_sites {
            break;
        }
        ctx.task.progress(i, queries.len());
        ctx.task.step(format!("Searching the web: {q}"), "Looking for employers' own websites; platforms, directories and media are left out.");
        let hits = search(ctx, q, &country).await?;
        let mut kept = 0;
        for h in hits {
            let Some(domain) = normalize::domain_of(&h.url) else { continue };
            if !is_company_site(&domain) || !seen.insert(domain.clone()) {
                continue;
            }
            kept += 1;
            let c = RawCompany {
                name: site_name(&h.title, &domain),
                country: country.clone(),
                website: Some(format!("https://{domain}/")),
                governorate: code.clone(),
                description: Some(format!("Found by web search for “{q}”: {}", h.snippet.chars().take(300).collect::<String>())),
                ..Default::default()
            };
            ctx.save(vec![Item::Company(c)], &h.url)?;
        }
        ctx.task.log(format!("“{q}”: {kept} new site(s)"));
        if !ctx.task.sleep(2000).await {
            break;
        }
    }
    ctx.task.log("The “Company websites” source visits these sites next to read their contacts and team pages.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn wikidata_rows_group_into_companies() {
        let body = json!({"results":{"bindings":[
            {"c":{"value":"http://www.wikidata.org/entity/Q1"},"cLabel":{"value":"Acme Tunisie"},"site":{"value":"https://acme.tn/"},"industryLabel":{"value":"logiciel"},"ceoLabel":{"value":"Amira Ben Salah"},"coord":{"value":"Point(10.18 36.8)"},"employees":{"value":"120"},"code":{"value":"TN-11"}},
            {"c":{"value":"http://www.wikidata.org/entity/Q1"},"cLabel":{"value":"Acme Tunisie"},"site":{"value":"https://acme.tn/"},"industryLabel":{"value":"conseil"},"founderLabel":{"value":"Karim Trabelsi"}},
            {"c":{"value":"http://www.wikidata.org/entity/Q2"},"cLabel":{"value":"Q2"},"site":{"value":"https://x.tn/"}}
        ]}});
        let out = parse_wikidata(&body, "TN");
        assert_eq!(out.len(), 1);
        let c = &out[0].1;
        assert_eq!(c.activity.as_deref(), Some("conseil, logiciel"));
        assert_eq!(c.size.as_deref(), Some("50-249"));
        assert_eq!(c.governorate.as_deref(), Some("TN-11"));
        assert_eq!((c.lat, c.lon), (Some(36.8), Some(10.18)));
        assert_eq!(c.contacts.len(), 2);
        assert!(wikidata_query("TN", &["TN-11".into()], 10).contains("wdt:P300 ?code"));
        assert!(wikidata_query("FR", &["75".into()], 10).contains("wdt:P2586"));
    }

    #[test]
    fn gdelt_articles_become_signals() {
        let body = json!({"articles":[{"url":"https://a.tn/x","title":"Acme recrute 30 ingénieurs","seendate":"20261224T101500Z","domain":"a.tn"}]});
        let s = parse_gdelt(&body, "TN");
        assert_eq!(s.len(), 1);
        assert!(s[0].published_at.is_some());
        assert!(gdelt_queries("TN")[0].ends_with("sourcecountry:TS"));
    }

    #[test]
    fn search_results_keep_employer_sites() {
        assert!(!is_company_site("fr.linkedin.com"));
        assert!(!is_company_site("www.tanitjobs.com"));
        assert!(is_company_site("acme.tn"));
        assert_eq!(site_name("Accueil - Acme Tunisie | Logiciels", "acmetunisie.tn"), "Acme Tunisie");
        assert_eq!(site_name("Welcome | Vermeg", "vermeg.com"), "Vermeg");
    }
}
