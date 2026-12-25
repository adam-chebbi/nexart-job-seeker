//! OpenStreetMap (Overpass API): workplaces by governorate (Tunisia, with
//! their delegation) or by département (France). Data © OpenStreetMap
//! contributors, ODbL. The Overpass servers are shared: one query at a time,
//! with pauses.

use serde_json::Value;
use std::time::Duration;

use super::Ctx;
use crate::classify;
use crate::normalize::{Item, RawCompany};

const OVERPASS: &[&str] = &["https://overpass-api.de/api/interpreter", "https://overpass.kumi.systems/api/interpreter", "https://overpass.private.coffee/api/interpreter"];

/// The kinds of places that employ people. Shops are left out on purpose.
const FILTERS: &str = r#"nwr(area.d)["office"]["name"];nwr(area.d)["industrial"]["name"];nwr(area.d)["man_made"="works"]["name"];nwr(area.d)["craft"]["name"];nwr(area.d)["amenity"~"^(clinic|hospital|university|college)$"]["name"];nwr(area.d)["tourism"="hotel"]["name"];"#;

/// Tunisia: walks each delegation (admin level 5) of a governorate, so every
/// place carries its delegation. The area line comes before its places.
pub fn query_tn(gov: &str, limit: usize) -> String {
    format!(
        r#"[out:json][timeout:150];area["ISO3166-2"="{gov}"]->.g;rel(area.g)["boundary"="administrative"]["admin_level"="5"];map_to_area->.dels;foreach.dels->.d(.d out tags;({FILTERS});out center tags {limit};);"#
    )
}

pub fn query_fr(dep: &str, limit: usize) -> String {
    format!(r#"[out:json][timeout:150];area["boundary"="administrative"]["admin_level"="6"]["ref:INSEE"="{dep}"]->.d;({FILTERS});out center tags {limit};"#)
}

fn tag<'a>(tags: &'a Value, keys: &[&str]) -> Option<&'a str> {
    keys.iter().find_map(|k| tags.get(*k).and_then(Value::as_str)).map(str::trim).filter(|s| !s.is_empty())
}

pub fn parse(body: &Value, country: &str, region_code: &str) -> Vec<RawCompany> {
    let mut out = Vec::new();
    let mut delegation: Option<String> = None;
    for e in body.get("elements").and_then(Value::as_array).cloned().unwrap_or_default() {
        let tags = e.get("tags").cloned().unwrap_or(Value::Null);
        if e.get("type").and_then(Value::as_str) == Some("area") {
            delegation = tag(&tags, &["name:fr", "name", "name:en"]).map(str::to_string);
            continue;
        }
        let Some(name) = tag(&tags, &["name:fr", "name", "name:en"]) else { continue };
        let (lat, lon) = match (e.get("lat").and_then(Value::as_f64), e.pointer("/center/lat").and_then(Value::as_f64)) {
            (Some(lat), _) => (Some(lat), e.get("lon").and_then(Value::as_f64)),
            (None, Some(lat)) => (Some(lat), e.pointer("/center/lon").and_then(Value::as_f64)),
            _ => (None, None),
        };
        let mut sector = None;
        let mut kind = "company";
        let mut activity = None;
        for key in ["office", "industrial", "man_made", "craft", "amenity", "healthcare", "tourism"] {
            if let Some(v) = tag(&tags, &[key]) {
                let (s, k) = classify::from_osm(key, v);
                sector = sector.or(s);
                if kind == "company" {
                    kind = k;
                }
                activity.get_or_insert_with(|| format!("{key}={v}"));
            }
        }
        let street = [tag(&tags, &["addr:housenumber"]), tag(&tags, &["addr:street"])].into_iter().flatten().collect::<Vec<_>>().join(" ");
        let city = tag(&tags, &["addr:city", "is_in:city"]).map(str::to_string);
        let osm_type = e.get("type").and_then(Value::as_str).unwrap_or("node");
        let id = e.get("id").and_then(Value::as_i64).unwrap_or(0);
        out.push(RawCompany {
            name: name.to_string(),
            sector: sector.map(str::to_string).or_else(|| classify::from_text(name).map(str::to_string)),
            activity,
            kind: Some(kind.to_string()),
            country: country.to_string(),
            governorate: Some(region_code.to_string()),
            delegation: if country == "TN" { delegation.clone() } else { city.clone() },
            city: city.or_else(|| delegation.clone()),
            address: (!street.is_empty()).then_some(street),
            postcode: tag(&tags, &["addr:postcode"]).map(str::to_string),
            lat,
            lon,
            website: tag(&tags, &["website", "contact:website", "url"]).map(str::to_string),
            phone: tag(&tags, &["phone", "contact:phone", "contact:mobile"]).map(str::to_string),
            email: tag(&tags, &["email", "contact:email"]).map(str::to_string),
            linkedin: tag(&tags, &["contact:linkedin"]).map(str::to_string),
            description: tag(&tags, &["description", "operator"]).map(|d| format!("{d} (OSM {osm_type}/{id})")),
            ..Default::default()
        });
    }
    out
}

async fn overpass(ctx: &Ctx<'_>, query: &str) -> Result<Value, String> {
    let mut last = String::new();
    for (i, server) in OVERPASS.iter().enumerate() {
        if ctx.task.stopped() {
            return Err("Stopped.".into());
        }
        let res = ctx.fetch.http.post(*server).form(&[("data", query)]).timeout(Duration::from_secs(170)).send().await;
        match res {
            Ok(r) if r.status().is_success() => return r.json().await.map_err(|e| format!("OpenStreetMap sent an unreadable answer: {e}")),
            Ok(r) => last = format!("{} answered {}", server, r.status()),
            Err(e) => last = format!("{server}: {e}"),
        }
        ctx.task.log(format!("Map server busy ({last}); trying another one."));
        if !ctx.task.sleep(4000 * (i as u64 + 1)).await {
            return Err("Stopped.".into());
        }
    }
    Err(format!("The OpenStreetMap servers are busy right now ({last}). Try again later."))
}

pub async fn collect(ctx: &Ctx<'_>) -> Result<(), String> {
    let country = if ctx.source.pack == "FR" { "FR" } else { "TN" };
    let areas: Vec<String> = if ctx.targets.country == country { ctx.targets.regions.clone() } else { vec![] };
    if areas.is_empty() {
        return Err(format!("Choose at least one {} in your profile first.", if country == "TN" { "governorate" } else { "département" }));
    }
    let per = (ctx.max_items() / areas.len()).clamp(50, 600);
    for (i, area) in areas.iter().enumerate() {
        if ctx.task.stopped() {
            return Ok(());
        }
        ctx.task.step(format!("Workplaces in {area}"), "Asking OpenStreetMap for offices, workshops, factories, clinics and hotels in this area. Large areas can take a minute.");
        ctx.task.progress(i, areas.len());
        let q = if country == "TN" { query_tn(area, per) } else { query_fr(area, per) };
        match overpass(ctx, &q).await {
            Ok(body) => {
                let list = parse(&body, country, area);
                ctx.task.log(format!("{area}: {} places on the map", list.len()));
                ctx.save(list.into_iter().map(Item::Company).collect(), "https://www.openstreetmap.org")?;
            }
            Err(e) => ctx.error(e),
        }
        if !ctx.task.sleep(5000).await {
            return Ok(());
        }
    }
    Ok(())
}

/// Delegations of a Tunisian governorate, by name, from OpenStreetMap.
pub async fn delegations(http: &reqwest::Client, gov: &str) -> Result<Vec<String>, String> {
    let q = format!(r#"[out:json][timeout:60];area["ISO3166-2"="{gov}"]->.g;rel(area.g)["boundary"="administrative"]["admin_level"="5"];out tags;"#);
    let mut last = String::new();
    for server in OVERPASS {
        match http.post(*server).form(&[("data", q.as_str())]).timeout(Duration::from_secs(70)).send().await {
            Ok(r) if r.status().is_success() => {
                let body: Value = r.json().await.map_err(|e| e.to_string())?;
                let mut names: Vec<String> = body
                    .get("elements")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default()
                    .iter()
                    .filter_map(|e| e.get("tags").and_then(|t| tag(t, &["name:fr", "name", "name:en"])).map(str::to_string))
                    .collect();
                names.sort();
                names.dedup();
                return Ok(names);
            }
            Ok(r) => last = r.status().to_string(),
            Err(e) => last = e.to_string(),
        }
    }
    Err(format!("Could not load the delegations from OpenStreetMap ({last})."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn places_carry_their_delegation() {
        let body = json!({ "elements": [
            { "type": "area", "id": 1, "tags": { "name": "المرسى", "name:fr": "La Marsa" } },
            { "type": "node", "id": 10, "lat": 36.88, "lon": 10.32, "tags": { "name": "Acme IT", "office": "it", "website": "acme.tn", "phone": "71 000 000" } },
            { "type": "way", "id": 11, "center": { "lat": 36.87, "lon": 10.31 }, "tags": { "name": "Usine X", "man_made": "works" } },
            { "type": "area", "id": 2, "tags": { "name:fr": "Carthage" } },
            { "type": "node", "id": 12, "lat": 36.85, "lon": 10.33, "tags": { "name": "Ministère Y", "office": "government" } },
            { "type": "node", "id": 13, "lat": 1.0, "lon": 1.0, "tags": { "office": "company" } }
        ]});
        let list = parse(&body, "TN", "TN-11");
        assert_eq!(list.len(), 3, "nameless places are skipped");
        assert_eq!(list[0].delegation.as_deref(), Some("La Marsa"));
        assert_eq!(list[0].sector.as_deref(), Some("it_software"));
        assert_eq!(list[1].kind.as_deref(), Some("industrial"));
        assert_eq!(list[1].lat, Some(36.87));
        assert_eq!(list[2].delegation.as_deref(), Some("Carthage"));
        assert_eq!(list[2].kind.as_deref(), Some("public_body"));
        assert!(query_tn("TN-11", 50).contains("foreach.dels"));
    }
}
