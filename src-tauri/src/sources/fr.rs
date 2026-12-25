//! France pack connectors: official APIs and open data.

use serde_json::{Value, json};
use std::time::Duration;

use super::Ctx;
use crate::classify;
use crate::db::{json_f64, json_str};
use crate::normalize::{Item, RawCompany, RawContact, RawJob, RawSignal, RawTender};

const RECHERCHE: &str = "https://recherche-entreprises.api.gouv.fr/search";
const FT_TOKEN: &str = "https://entreprise.francetravail.fr/connexion/oauth2/access_token?realm=%2Fpartenaire";
const FT_SEARCH: &str = "https://api.francetravail.io/partenaire/offresdemploi/v2/offres/search";
const BOAMP: &str = "https://boamp-datadila.opendatasoft.com/api/explore/v2.1/catalog/datasets/boamp/records";
const BODACC: &str = "https://bodacc-datadila.opendatasoft.com/api/explore/v2.1/catalog/datasets/annonces-commerciales/records";
const ANNUAIRE: &str = "https://api-lannuaire.service-public.fr/api/explore/v2.1/catalog/datasets/api-lannuaire-administration/records";

fn departements(ctx: &Ctx) -> Result<Vec<String>, String> {
    let list: Vec<String> = if ctx.targets.country == "FR" { ctx.targets.regions.clone() } else { vec![] };
    let extra: Vec<String> = ctx.source.config.get("departements").and_then(Value::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
    let all: Vec<String> = list.into_iter().chain(extra).collect();
    if all.is_empty() {
        return Err("Choose at least one département in your profile (France) first.".into());
    }
    Ok(all)
}

/// NAF sections for the sectors the user targets.
pub fn sections(sectors: &[String]) -> Vec<&'static str> {
    let mut out: Vec<&str> = Vec::new();
    for s in sectors {
        let add: &[&str] = match s.as_str() {
            "it_software" | "telecom" => &["J"],
            "media_marketing" => &["J", "M"],
            "engineering" | "legal_accounting" => &["M"],
            "consulting" => &["M", "N"],
            "industry" | "textile" => &["C"],
            "automotive" => &["C", "G"],
            "agri_food" => &["A", "C"],
            "energy" => &["B", "D", "E"],
            "construction" => &["F"],
            "transport_logistics" => &["H"],
            "retail" => &["G"],
            "hospitality_tourism" => &["I"],
            "health" => &["Q"],
            "finance" => &["K"],
            "real_estate" => &["L"],
            "education" => &["P"],
            "public" => &["O"],
            "ngo" => &["S"],
            _ => &[],
        };
        for a in add {
            if !out.contains(a) {
                out.push(a);
            }
        }
    }
    out
}

const SIZES_FROM_10: &str = "11,12,21,22,31,32,41,42,51,52,53";

pub fn parse_recherche(r: &Value, kind: Option<&str>) -> Option<RawCompany> {
    let siege = r.get("siege").cloned().unwrap_or(Value::Null);
    let name = json_str(r, &["nom_complet", "nom_raison_sociale"])?;
    let naf = json_str(r, &["activite_principale"]).or_else(|| json_str(&siege, &["activite_principale"]));
    let section = json_str(r, &["section_activite_principale"]);
    let mut contacts = Vec::new();
    for d in r.get("dirigeants").and_then(Value::as_array).cloned().unwrap_or_default() {
        if d.get("type_dirigeant").and_then(Value::as_str) == Some("personne physique") {
            let first = json_str(&d, &["prenoms"]).unwrap_or_default();
            let last = json_str(&d, &["nom"]).unwrap_or_default();
            let full = format!("{} {}", first.split_whitespace().next().unwrap_or(""), title_case(&last)).trim().to_string();
            if !full.is_empty() {
                let role = json_str(&d, &["qualite"]).unwrap_or_else(|| "Dirigeant".into());
                contacts.push(RawContact { name: full, role_kind: Some(classify::role_kind(&role).replace("other", "executive")), role, ..Default::default() });
            }
        }
    }
    let kind = kind.map(str::to_string).or_else(|| (section.as_deref() == Some("C")).then(|| "industrial".to_string()));
    Some(RawCompany {
        name,
        legal_id: json_str(r, &["siren"]),
        legal_id_kind: Some("SIREN".into()),
        sector_code: naf.clone(),
        size: json_str(r, &["tranche_effectif_salarie"]).and_then(|c| classify::size_from_tranche(&c)).map(str::to_string),
        kind,
        country: "FR".into(),
        region: json_str(&siege, &["region"]),
        governorate: json_str(&siege, &["departement"]),
        delegation: json_str(&siege, &["libelle_commune"]),
        city: json_str(&siege, &["libelle_commune"]),
        address: json_str(&siege, &["adresse", "geo_adresse"]),
        postcode: json_str(&siege, &["code_postal"]),
        lat: json_f64(&siege, &["latitude"]),
        lon: json_f64(&siege, &["longitude"]),
        description: json_str(r, &["categorie_entreprise"]).map(|c| format!("Catégorie : {c}")),
        contacts,
        ..Default::default()
    })
}

fn title_case(s: &str) -> String {
    s.split_whitespace()
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + &c.as_str().to_lowercase(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub async fn recherche_entreprises(ctx: &Ctx<'_>) -> Result<(), String> {
    let deps = departements(ctx)?;
    let cfg = &ctx.source.config;
    let naf: Vec<String> = cfg.get("naf").and_then(Value::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
    let kind = cfg.get("kind").and_then(Value::as_str);
    let secs = sections(&ctx.targets.target_sectors);
    let max = ctx.max_items();
    let per_dep = (max / deps.len()).max(25);
    let mut total = 0;
    for (i, dep) in deps.iter().enumerate() {
        let mut page = 1;
        let mut dep_count = 0;
        loop {
            if ctx.task.stopped() || total >= max || dep_count >= per_dep {
                return Ok(());
            }
            let mut q: Vec<(&str, String)> = vec![("departement", dep.clone()), ("etat_administratif", "A".into()), ("per_page", "25".into()), ("page", page.to_string())];
            if !naf.is_empty() {
                q.push(("activite_principale", naf.join(",")));
            } else if !secs.is_empty() {
                q.push(("section_activite_principale", secs.join(",")));
            }
            if cfg.get("minSize").and_then(Value::as_str).is_some() && naf.is_empty() {
                q.push(("tranche_effectif_salarie", SIZES_FROM_10.into()));
            }
            ctx.task.step(format!("Département {dep}: page {page}"), "Reading the official company directory (INSEE Sirene), 25 companies at a time.");
            ctx.task.progress(i, deps.len());
            let res = ctx.fetch.http.get(RECHERCHE).query(&q).send().await.map_err(|e| format!("Could not reach the company directory: {e}"))?;
            let status = res.status().as_u16();
            if status == 429 {
                ctx.task.waiting("The directory asks to slow down: waiting 3 s.");
                if !ctx.task.sleep(3000).await {
                    return Ok(());
                }
                continue;
            }
            let body: Value = res.json().await.unwrap_or(Value::Null);
            if status >= 400 {
                return Err(format!("The company directory answered {status}: {}", json_str(&body, &["erreur", "message"]).unwrap_or_default()));
            }
            let results = body.get("results").and_then(Value::as_array).cloned().unwrap_or_default();
            if results.is_empty() {
                break;
            }
            let items: Vec<Item> = results.iter().filter_map(|r| parse_recherche(r, kind)).map(Item::Company).collect();
            dep_count += items.len();
            total += items.len();
            let t = ctx.save(items, &format!("https://annuaire-entreprises.data.gouv.fr/rechercher?departement={dep}"))?;
            ctx.task.log(format!("{dep} p.{page}: {} new, {} updated", t.created, t.updated));
            let pages = body.get("total_pages").and_then(Value::as_u64).unwrap_or(1) as usize;
            if page >= pages {
                break;
            }
            page += 1;
            // The API allows 7 calls a second; we stay well under.
            if !ctx.task.sleep(300).await {
                return Ok(());
            }
        }
    }
    Ok(())
}

// ---------- France Travail ----------

async fn ft_token(ctx: &Ctx<'_>) -> Result<String, String> {
    let creds = super::key(&ctx.source.id).ok_or("Add your francetravail.io client id and secret to this source first (Source Manager → Key).")?;
    let v: Value = serde_json::from_str(&creds).map_err(|_| "The saved key should hold a client id and a secret. Enter them again.".to_string())?;
    let id = json_str(&v, &["clientId"]).ok_or("Client id missing.")?;
    let secret = json_str(&v, &["clientSecret"]).ok_or("Client secret missing.")?;
    let res = ctx
        .fetch
        .http
        .post(FT_TOKEN)
        .form(&[("grant_type", "client_credentials"), ("client_id", id.as_str()), ("client_secret", secret.as_str()), ("scope", "api_offresdemploiv2 o2dsoffre")])
        .send()
        .await
        .map_err(|e| format!("Could not reach France Travail: {e}"))?;
    let status = res.status().as_u16();
    let body: Value = res.json().await.unwrap_or(Value::Null);
    if status >= 400 {
        return Err(format!("France Travail refused the key ({status}). Check the client id, the secret, and that the application has the \"Offres d'emploi v2\" API."));
    }
    json_str(&body, &["access_token"]).ok_or("France Travail sent no token.".into())
}

fn date_ms(s: Option<String>) -> Option<i64> {
    let s = s?;
    chrono::DateTime::parse_from_rfc3339(&s).ok().map(|d| d.timestamp_millis()).or_else(|| chrono::NaiveDate::parse_from_str(&s[..s.len().min(10)], "%Y-%m-%d").ok().and_then(|d| d.and_hms_opt(0, 0, 0)).map(|d| d.and_utc().timestamp_millis()))
}

pub fn parse_ft_offer(o: &Value) -> Option<RawJob> {
    let lieu = o.get("lieuTravail").cloned().unwrap_or(Value::Null);
    let ent = o.get("entreprise").cloned().unwrap_or(Value::Null);
    let id = json_str(o, &["id"])?;
    Some(RawJob {
        title: json_str(o, &["intitule"])?,
        company_name: json_str(&ent, &["nom"]).unwrap_or_default(),
        location: json_str(&lieu, &["libelle"]),
        country: Some("FR".into()),
        region: json_str(&lieu, &["codePostal"]).map(|c| c.chars().take(if c.starts_with("97") { 3 } else { 2 }).collect()),
        contract: json_str(o, &["typeContratLibelle", "typeContrat"]),
        remote: None,
        url: json_str(o, &["/origineOffre/urlOrigine"]).or_else(|| Some(format!("https://candidat.francetravail.fr/offres/recherche/detail/{id}"))),
        posted_at: date_ms(json_str(o, &["dateCreation"])),
        description: json_str(o, &["description"]),
        salary: json_str(o, &["/salaire/libelle"]),
        contact_email: json_str(o, &["/contact/courriel"]).filter(|e| e.contains('@')),
        company_website: json_str(&ent, &["url"]),
        external_id: Some(id),
        lat: json_f64(&lieu, &["latitude"]),
        lon: json_f64(&lieu, &["longitude"]),
    })
}

pub async fn france_travail(ctx: &Ctx<'_>) -> Result<(), String> {
    let deps = departements(ctx)?;
    ctx.task.step("Getting an access token", "France Travail gives a short-lived token for your application key.");
    let token = ft_token(ctx).await?;
    let words = ctx.targets.target_roles.iter().take(3).cloned().collect::<Vec<_>>();
    let searches: Vec<Option<String>> = if words.is_empty() { vec![None] } else { words.into_iter().map(Some).collect() };
    let max = ctx.max_items();
    let mut total = 0;
    for dep in deps.iter().take(6) {
        for kw in &searches {
            let mut start = 0;
            while start < 450 && total < max {
                if ctx.task.stopped() {
                    return Ok(());
                }
                ctx.task.step(format!("Offers in {dep}{}", kw.as_ref().map(|k| format!(" for “{k}”")).unwrap_or_default()), "Reading job offers published on France Travail.");
                let mut q = vec![("departement", dep.clone()), ("range", format!("{start}-{}", start + 149)), ("sort", "1".to_string())];
                if let Some(k) = kw {
                    q.push(("motsCles", k.clone()));
                }
                let res = ctx.fetch.http.get(FT_SEARCH).bearer_auth(&token).query(&q).send().await.map_err(|e| e.to_string())?;
                let status = res.status().as_u16();
                if status == 204 {
                    break;
                }
                if status == 429 {
                    if !ctx.task.sleep(1500).await {
                        return Ok(());
                    }
                    continue;
                }
                let body: Value = res.json().await.unwrap_or(Value::Null);
                if status >= 400 {
                    return Err(format!("France Travail answered {status}."));
                }
                let list = body.get("resultats").and_then(Value::as_array).cloned().unwrap_or_default();
                let n = list.len();
                total += n;
                ctx.save(list.iter().filter_map(parse_ft_offer).map(Item::Job).collect(), "https://francetravail.io")?;
                if n < 150 {
                    break;
                }
                start += 150;
                if !ctx.task.sleep(400).await {
                    return Ok(());
                }
            }
        }
    }
    Ok(())
}

// ---------- Opendatasoft (BOAMP, Annuaire) ----------

/// Some Opendatasoft fields hold JSON inside a string.
fn inner(v: &Value) -> Value {
    match v {
        Value::String(s) if s.trim_start().starts_with(['[', '{']) => serde_json::from_str(s).unwrap_or(Value::Null),
        other => other.clone(),
    }
}

pub fn parse_boamp(r: &Value) -> Option<RawTender> {
    let id = json_str(r, &["idweb", "id"]);
    let deps = r.get("code_departement").map(inner);
    Some(RawTender {
        buyer: json_str(r, &["nomacheteur"]).unwrap_or_default(),
        title: json_str(r, &["objet"])?,
        reference: id.clone(),
        deadline: date_ms(json_str(r, &["datelimitereponse"])),
        url: json_str(r, &["url_avis"]).or_else(|| id.as_ref().map(|i| format!("https://www.boamp.fr/avis/detail/{i}"))),
        country: Some("FR".into()),
        region: deps.as_ref().and_then(|d| json_str(&json!({ "d": d }), &["d"])),
        category: json_str(r, &["descripteur_libelle", "type_marche", "nature_libelle"]),
        amount: None,
        published_at: date_ms(json_str(r, &["dateparution"])),
        external_id: id,
    })
}

async fn ods_records(ctx: &Ctx<'_>, base: &str, params: &[(&str, String)]) -> Result<Vec<Value>, String> {
    let res = ctx.fetch.http.get(base).query(params).timeout(Duration::from_secs(40)).send().await.map_err(|e| format!("Could not reach {base}: {e}"))?;
    let status = res.status().as_u16();
    let body: Value = res.json().await.unwrap_or(Value::Null);
    if status >= 400 {
        return Err(format!("The open-data service answered {status}: {}", json_str(&body, &["message", "error"]).unwrap_or_default()));
    }
    Ok(body.get("results").and_then(Value::as_array).cloned().unwrap_or_default())
}

pub async fn boamp(ctx: &Ctx<'_>) -> Result<(), String> {
    let deps = departements(ctx)?;
    let max = ctx.max_items();
    let per = (max / deps.len()).clamp(20, 100);
    for (i, dep) in deps.iter().enumerate() {
        if ctx.task.stopped() {
            return Ok(());
        }
        ctx.task.step(format!("Tenders in {dep}"), "Reading the newest public procurement notices.");
        ctx.task.progress(i, deps.len());
        let base = vec![("limit", per.min(100).to_string()), ("order_by", "dateparution desc".to_string())];
        let mut q = base.clone();
        q.push(("refine", format!("code_departement:{dep}")));
        let rows = match ods_records(ctx, BOAMP, &q).await {
            Ok(r) => r,
            Err(e) => {
                ctx.error(format!("{e} Trying without the département filter."));
                ods_records(ctx, BOAMP, &base).await?.into_iter().filter(|r| r.get("code_departement").map(|v| v.to_string().contains(&format!("\"{dep}\""))).unwrap_or(false)).collect()
            }
        };
        ctx.save(rows.iter().filter_map(parse_boamp).map(Item::Tender).collect(), "https://www.boamp.fr")?;
        if !ctx.task.sleep(500).await {
            return Ok(());
        }
    }
    Ok(())
}

/// A BODACC notice about a company (legal entity only: notices about sole
/// traders name private individuals and are skipped). New companies become
/// companies; insolvency proceedings become a "risk" signal.
pub fn parse_bodacc(r: &Value) -> Option<Item> {
    let nested = |k: &str| r.get(k).and_then(Value::as_str).and_then(|t| serde_json::from_str::<Value>(t).ok()).unwrap_or(Value::Null);
    let person = nested("listepersonnes");
    let person = person.get("personne").map(|p| if let Value::Array(a) = p { a.first().cloned().unwrap_or(Value::Null) } else { p.clone() }).unwrap_or(Value::Null);
    if json_str(&person, &["typePersonne"]).as_deref() != Some("pm") {
        return None;
    }
    let name = json_str(&person, &["denomination"]).or_else(|| json_str(r, &["commercant"]))?;
    let siren = r.get("registre").and_then(Value::as_array).and_then(|a| a.iter().filter_map(Value::as_str).map(|s| s.replace(' ', "")).find(|s| s.len() == 9));
    let url = json_str(r, &["url_complete"]).unwrap_or_else(|| "https://www.bodacc.fr".into());
    let family = json_str(r, &["familleavis"]).unwrap_or_default();
    let date = json_str(r, &["dateparution"]).and_then(|d| chrono::NaiveDate::parse_from_str(&d, "%Y-%m-%d").ok()).and_then(|d| d.and_hms_opt(0, 0, 0)).map(|d| d.and_utc().timestamp_millis());
    if family == "collective" {
        let judgement = nested("jugement");
        let nature = json_str(&judgement, &["nature"]).unwrap_or_else(|| "Procédure collective".into());
        return Some(Item::Signal(RawSignal { title: format!("{name} : {nature} (procédure collective)"), url, summary: json_str(&judgement, &["complementJugement"]), published_at: date, country: Some("FR".into()), legal_id: siren }));
    }
    let site = nested("listeetablissements");
    let est = site.get("etablissement").map(|e| if let Value::Array(a) = e { a.first().cloned().unwrap_or(Value::Null) } else { e.clone() }).unwrap_or(Value::Null);
    Some(Item::Company(RawCompany {
        name,
        legal_id: siren,
        legal_id_kind: Some("SIREN".into()),
        country: "FR".into(),
        governorate: json_str(r, &["numerodepartement"]),
        city: json_str(r, &["ville"]),
        delegation: json_str(r, &["ville"]),
        postcode: json_str(r, &["cp"]),
        activity: json_str(&est, &["activite"]).map(|a| a.chars().take(300).collect()),
        description: Some(format!("{} — BODACC {}", json_str(r, &["familleavis_lib"]).unwrap_or_default(), json_str(r, &["dateparution"]).unwrap_or_default())),
        ..Default::default()
    }))
}

/// BODACC: new companies and insolvency proceedings in the chosen départements.
pub async fn bodacc(ctx: &Ctx<'_>) -> Result<(), String> {
    let deps = departements(ctx)?;
    let max = ctx.max_items();
    let per = (max / deps.len()).clamp(20, 100);
    let families: Vec<String> = ctx.source.config.get("families").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_else(|| vec!["creation".into(), "collective".into()]);
    for (i, dep) in deps.iter().enumerate() {
        for fam in &families {
            if ctx.task.stopped() {
                return Ok(());
            }
            let why = if fam == "collective" { "Insolvency proceedings, so you can avoid applying to a company in difficulty." } else { "Companies just registered: young companies often hire their first people." };
            ctx.task.step(format!("BODACC {fam} in {dep}"), why);
            ctx.task.progress(i, deps.len());
            let q = vec![("limit", per.min(100).to_string()), ("order_by", "dateparution desc".to_string()), ("refine", format!("numerodepartement:{dep}")), ("refine", format!("familleavis:{fam}"))];
            let rows = ods_records(ctx, BODACC, &q).await?;
            ctx.save(rows.iter().filter_map(parse_bodacc).collect(), "https://www.bodacc.fr")?;
            if !ctx.task.sleep(500).await {
                return Ok(());
            }
        }
    }
    Ok(())
}

pub fn parse_annuaire(r: &Value, dep: &str) -> Option<RawCompany> {
    let name = json_str(r, &["nom"])?;
    let addr = inner(r.get("adresse").unwrap_or(&Value::Null));
    let a0 = addr.as_array().and_then(|a| a.first()).cloned().unwrap_or(Value::Null);
    let phone = inner(r.get("telephone").unwrap_or(&Value::Null)).as_array().and_then(|a| a.first()).and_then(|t| json_str(t, &["valeur"]));
    let site = inner(r.get("site_internet").unwrap_or(&Value::Null)).as_array().and_then(|a| a.first()).and_then(|t| json_str(t, &["valeur"]));
    let email = json_str(r, &["adresse_courriel"]).map(|e| e.split([';', ',']).next().unwrap_or("").trim().to_string());
    let street = [json_str(&a0, &["numero_voie"]), json_str(&a0, &["complement1"])].into_iter().flatten().collect::<Vec<_>>().join(", ");
    let kind_label = inner(r.get("pivot").unwrap_or(&Value::Null)).as_array().and_then(|a| a.first()).and_then(|p| json_str(p, &["type_service_local"]));
    Some(RawCompany {
        name,
        kind: Some("public_body".into()),
        sector: Some("public".into()),
        country: "FR".into(),
        governorate: Some(dep.to_string()),
        delegation: json_str(&a0, &["nom_commune"]),
        city: json_str(&a0, &["nom_commune"]),
        address: (!street.is_empty()).then_some(street),
        postcode: json_str(&a0, &["code_postal"]),
        lat: json_f64(&a0, &["latitude"]),
        lon: json_f64(&a0, &["longitude"]),
        website: site,
        phone,
        email: email.clone(),
        activity: kind_label,
        contacts: email.map(|e| vec![RawContact { email: Some(e), role: "Accueil".into(), role_kind: Some("other".into()), ..Default::default() }]).unwrap_or_default(),
        ..Default::default()
    })
}

pub async fn annuaire_administration(ctx: &Ctx<'_>) -> Result<(), String> {
    let deps = departements(ctx)?;
    let max = ctx.max_items();
    let per = (max / deps.len()).clamp(20, 100);
    for (i, dep) in deps.iter().enumerate() {
        if ctx.task.stopped() {
            return Ok(());
        }
        ctx.task.step(format!("Public offices in {dep}"), "Reading the official directory of the French administration.");
        ctx.task.progress(i, deps.len());
        let q = vec![("limit", per.to_string()), ("where", format!("startswith(code_insee_commune, \"{dep}\")"))];
        let rows = ods_records(ctx, ANNUAIRE, &q).await?;
        ctx.save(rows.iter().filter_map(|r| parse_annuaire(r, dep)).map(Item::Company).collect(), "https://lannuaire.service-public.fr")?;
        if !ctx.task.sleep(500).await {
            return Ok(());
        }
    }
    Ok(())
}

/// Communes of a département, from geo.api.gouv.fr (official).
pub async fn communes(http: &reqwest::Client, dep: &str) -> Result<Vec<(String, String, Option<f64>, Option<f64>)>, String> {
    let url = format!("https://geo.api.gouv.fr/departements/{dep}/communes?fields=nom,code,centre&format=json");
    let body: Value = http.get(url).send().await.map_err(|e| e.to_string())?.json().await.map_err(|e| e.to_string())?;
    Ok(body
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter_map(|c| {
            let coords = c.pointer("/centre/coordinates").and_then(Value::as_array);
            Some((json_str(c, &["code"])?, json_str(c, &["nom"])?, coords.and_then(|a| a.get(1)).and_then(Value::as_f64), coords.and_then(|a| a.first()).and_then(Value::as_f64)))
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bodacc_keeps_companies_and_flags_insolvency() {
        let pm = json!({"familleavis":"creation","familleavis_lib":"Créations","dateparution":"2026-12-24","numerodepartement":"75","ville":"Paris","cp":"75008","registre":["134204635","134 204 635"],
            "listepersonnes":"{\"personne\": {\"typePersonne\": \"pm\", \"denomination\": \"ACME LABS\"}}","listeetablissements":"{\"etablissement\": {\"activite\": \"Édition de logiciels\"}}","url_complete":"https://www.bodacc.fr/x"});
        match parse_bodacc(&pm) {
            Some(Item::Company(c)) => {
                assert_eq!(c.name, "ACME LABS");
                assert_eq!(c.legal_id.as_deref(), Some("134204635"));
                assert_eq!(c.activity.as_deref(), Some("Édition de logiciels"));
            }
            other => panic!("{other:?}"),
        }
        let pp = json!({"familleavis":"creation","listepersonnes":"{\"personne\": {\"typePersonne\": \"pp\", \"nom\": \"Derouet\"}}","commercant":"Derouet, Louis"});
        assert!(parse_bodacc(&pp).is_none(), "private individuals are skipped");
        let col = json!({"familleavis":"collective","dateparution":"2026-12-20","listepersonnes":"{\"personne\": {\"typePersonne\": \"pm\", \"denomination\": \"OLDCO\"}}","jugement":"{\"nature\": \"Jugement d'ouverture de liquidation judiciaire\"}"});
        match parse_bodacc(&col) {
            Some(Item::Signal(s)) => assert_eq!(classify::signal_kind(&s.title), "risk"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn reads_a_directory_result() {
        let r = json!({
            "siren": "123456789", "nom_complet": "ACME FRANCE", "activite_principale": "62.02A", "section_activite_principale": "J",
            "tranche_effectif_salarie": "21", "categorie_entreprise": "PME",
            "siege": { "adresse": "1 RUE X 69001 LYON", "code_postal": "69001", "libelle_commune": "LYON", "latitude": "45.76", "longitude": "4.83", "departement": "69", "region": "84" },
            "dirigeants": [ { "type_dirigeant": "personne physique", "nom": "DUPONT", "prenoms": "Marie Claire", "qualite": "Présidente" },
                            { "type_dirigeant": "personne morale", "denomination": "HOLDING" } ]
        });
        let c = parse_recherche(&r, None).unwrap();
        assert_eq!(c.legal_id.as_deref(), Some("123456789"));
        assert_eq!(c.size.as_deref(), Some("50-249"));
        assert_eq!(c.governorate.as_deref(), Some("69"));
        assert_eq!(c.lat, Some(45.76));
        assert_eq!(c.contacts.len(), 1);
        assert_eq!(c.contacts[0].name, "Marie Dupont");
        assert_eq!(c.contacts[0].role_kind.as_deref(), Some("executive"));
    }

    #[test]
    fn reads_an_offer_and_a_tender() {
        let o = json!({ "id": "180XYZ", "intitule": "Développeur Java (H/F)", "dateCreation": "2026-12-01T10:00:00.000Z",
            "lieuTravail": { "libelle": "69 - LYON 03", "codePostal": "69003", "latitude": 45.7, "longitude": 4.8 },
            "entreprise": { "nom": "ACME" }, "typeContratLibelle": "CDI", "contact": { "courriel": "rh@acme.fr" } });
        let j = parse_ft_offer(&o).unwrap();
        assert_eq!(j.region.as_deref(), Some("69"));
        assert!(j.posted_at.unwrap() > 0);
        assert_eq!(j.contact_email.as_deref(), Some("rh@acme.fr"));
        let t = parse_boamp(&json!({ "idweb": "26-1", "objet": "Maintenance informatique", "nomacheteur": "Ville de Lyon", "dateparution": "2026-12-01", "code_departement": ["69"] })).unwrap();
        assert_eq!(t.region.as_deref(), Some("69"));
        assert!(t.url.unwrap().contains("26-1"));
    }

    #[test]
    fn reads_a_public_office() {
        let r = json!({ "nom": "Mairie de Lyon", "adresse": "[{\"numero_voie\":\"1 place de la Comédie\",\"code_postal\":\"69001\",\"nom_commune\":\"Lyon\",\"latitude\":\"45.76\",\"longitude\":\"4.83\"}]",
            "telephone": "[{\"valeur\":\"04 72 10 30 30\"}]", "adresse_courriel": "contact@mairie-lyon.fr", "site_internet": "[{\"valeur\":\"https://www.lyon.fr\"}]" });
        let c = parse_annuaire(&r, "69").unwrap();
        assert_eq!(c.city.as_deref(), Some("Lyon"));
        assert_eq!(c.website.as_deref(), Some("https://www.lyon.fr"));
        assert_eq!(c.kind.as_deref(), Some("public_body"));
    }

    #[test]
    fn sectors_to_sections() {
        assert_eq!(sections(&["it_software".into(), "media_marketing".into()]), vec!["J", "M"]);
    }
}
