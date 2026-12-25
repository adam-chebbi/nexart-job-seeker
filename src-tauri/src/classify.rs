//! Classification and scoring, by rules first (free, instant, explainable).
//! AI is used only for companies the rules cannot place, in small batches.

use serde::{Deserialize, Serialize};

use crate::normalize::fold;

/// Sector ids. Keep in sync with src/domain/sectors.ts (labels live there).
pub const SECTORS: &[(&str, &[&str])] = &[
    ("it_software", &["logiciel", "software", "informatique", "developpement web", "web agency", "agence web", "saas", "digital", "numerique", "data", "cloud", "cyber", "ssii", "esn", "it services", "intelligence artificielle", "ai ", "devops", "application mobile"]),
    ("telecom", &["telecom", "telecommunication", "operateur", "fibre", "reseau mobile", "call center", "centre d appel", "centre d'appels"]),
    ("engineering", &["ingenierie", "engineering", "bureau d etudes", "bureau d'etudes", "genie civil", "etudes techniques", "conseil technique"]),
    ("industry", &["industrie", "industrial", "usine", "fabrication", "manufacturing", "production", "mecanique", "plasturgie", "chimie", "metallurgie", "electronique", "cablage", "composants"]),
    ("energy", &["energie", "energy", "solaire", "solar", "electricite", "petrole", "gaz", "oil", "renouvelable", "eau", "water", "environnement", "dechets", "recyclage"]),
    ("construction", &["construction", "batiment", "btp", "travaux", "immobilier promotion", "architecture", "architecte", "menuiserie", "plomberie"]),
    ("transport_logistics", &["transport", "logistique", "logistics", "fret", "transit", "shipping", "livraison", "entreposage", "aerien", "maritime"]),
    ("retail", &["commerce", "retail", "magasin", "distribution", "grossiste", "wholesale", "boutique", "supermarche", "e-commerce", "vente"]),
    ("hospitality_tourism", &["hotel", "tourisme", "tourism", "restaurant", "voyage", "travel", "restauration", "hospitality", "cafe"]),
    ("health", &["sante", "health", "clinique", "clinic", "hopital", "medical", "pharma", "laboratoire", "pharmacie", "dentaire", "biotech"]),
    ("finance", &["banque", "bank", "assurance", "insurance", "finance", "credit", "microfinance", "leasing", "bourse", "fintech", "investissement"]),
    ("consulting", &["conseil", "consulting", "audit", "strategie", "management", "services aux entreprises", "business services", "outsourcing", "externalisation"]),
    ("legal_accounting", &["avocat", "lawyer", "juridique", "legal", "notaire", "comptable", "accountant", "expertise comptable", "fiscal"]),
    ("education", &["ecole", "school", "universite", "university", "formation", "training", "education", "enseignement", "academie", "centre de formation"]),
    ("media_marketing", &["marketing", "communication", "publicite", "advertising", "media", "presse", "evenementiel", "events", "studio", "design", "graphisme"]),
    ("agri_food", &["agricole", "agriculture", "agro", "alimentaire", "food", "huile", "olive", "dattes", "boulangerie", "patisserie", "elevage", "peche"]),
    ("textile", &["textile", "habillement", "confection", "clothing", "mode", "fashion", "cuir", "chaussure"]),
    ("automotive", &["automobile", "automotive", "voiture", "garage", "concession", "pieces auto", "aeronautique", "aerospace"]),
    ("public", &["ministere", "ministry", "municipalite", "commune", "mairie", "gouvernorat", "prefecture", "agence nationale", "office national", "administration", "collectivite", "etablissement public"]),
    ("ngo", &["association", "ong", "ngo", "fondation", "foundation", "cooperative", "mutuelle", "syndicat"]),
    ("real_estate", &["immobilier", "real estate", "agence immobiliere", "promoteur", "promotion immobiliere", "syndic"]),
];

/// A sector's name inside an email, in the campaign's language.
pub fn sector_label(id: &str, lang: &str) -> &'static str {
    let (fr, en) = match id {
        "it_software" => ("informatique et logiciel", "software and IT"),
        "telecom" => ("télécommunications", "telecommunications"),
        "engineering" => ("ingénierie", "engineering"),
        "industry" => ("industrie", "manufacturing"),
        "energy" => ("énergie et environnement", "energy and environment"),
        "construction" => ("construction", "construction"),
        "transport_logistics" => ("transport et logistique", "transport and logistics"),
        "retail" => ("commerce et distribution", "retail and distribution"),
        "hospitality_tourism" => ("tourisme et hôtellerie", "tourism and hospitality"),
        "health" => ("santé", "healthcare"),
        "finance" => ("banque et assurance", "banking and insurance"),
        "consulting" => ("conseil", "consulting"),
        "legal_accounting" => ("droit et comptabilité", "legal and accounting"),
        "education" => ("éducation et formation", "education and training"),
        "media_marketing" => ("communication et marketing", "marketing and media"),
        "agri_food" => ("agroalimentaire", "food and agriculture"),
        "textile" => ("textile", "textiles"),
        "automotive" => ("automobile et aéronautique", "automotive and aerospace"),
        "public" => ("service public", "public service"),
        "ngo" => ("associatif", "non-profit"),
        "real_estate" => ("immobilier", "real estate"),
        _ => ("", ""),
    };
    if lang == "en" { en } else { fr }
}

/// French NAF code (e.g. "62.01Z") to a sector.
pub fn from_naf(code: &str) -> Option<&'static str> {
    let digits: String = code.chars().filter(char::is_ascii_digit).take(2).collect();
    let n: u32 = digits.parse().ok()?;
    Some(match n {
        1..=3 => "agri_food",
        5..=9 | 35..=39 => "energy",
        10..=12 => "agri_food",
        13..=15 => "textile",
        21 => "health",
        29 | 30 => "automotive",
        16..=33 => "industry",
        41..=43 => "construction",
        45 => "automotive",
        46 | 47 => "retail",
        49..=53 => "transport_logistics",
        55 | 56 => "hospitality_tourism",
        58..=60 => "media_marketing",
        61 => "telecom",
        62 | 63 => "it_software",
        64..=66 => "finance",
        68 => "real_estate",
        69 => "legal_accounting",
        70 | 74 | 77..=78 | 80..=82 => "consulting",
        71 | 72 => "engineering",
        73 => "media_marketing",
        75 => "health",
        79 => "hospitality_tourism",
        84 => "public",
        85 => "education",
        86..=88 => "health",
        90..=93 => "media_marketing",
        94 => "ngo",
        _ => return None,
    })
}

/// A sector from free text (name, activity), when one sector clearly wins.
pub fn from_text(text: &str) -> Option<&'static str> {
    let t = format!(" {} ", fold(text));
    let mut best: Option<(&str, usize)> = None;
    for (id, words) in SECTORS {
        let hits = words.iter().filter(|w| t.contains(&format!(" {}", w.trim()))).count();
        if hits > 0 && best.is_none_or(|(_, b)| hits > b) {
            best = Some((id, hits));
        }
    }
    best.map(|(id, _)| id)
}

/// OpenStreetMap tags to a sector and a kind.
pub fn from_osm(key: &str, value: &str) -> (Option<&'static str>, &'static str) {
    match (key, value) {
        ("office", "it") | ("office", "software") => (Some("it_software"), "company"),
        ("office", "telecommunication") => (Some("telecom"), "company"),
        ("office", "engineer") | ("office", "surveyor") => (Some("engineering"), "company"),
        ("office", "lawyer") | ("office", "notary") | ("office", "accountant") | ("office", "tax_advisor") => (Some("legal_accounting"), "company"),
        ("office", "insurance") | ("office", "financial") | ("office", "financial_advisor") | ("amenity", "bank") => (Some("finance"), "company"),
        ("office", "consulting") | ("office", "employment_agency") => (Some("consulting"), "company"),
        ("office", "advertising_agency") => (Some("media_marketing"), "company"),
        ("office", "architect") => (Some("construction"), "company"),
        ("office", "estate_agent") | ("office", "property_management") => (Some("real_estate"), "company"),
        ("office", "logistics") | ("office", "moving_company") => (Some("transport_logistics"), "company"),
        ("office", "energy_supplier") => (Some("energy"), "company"),
        ("office", "travel_agent") | ("shop", "travel_agency") => (Some("hospitality_tourism"), "company"),
        ("office", "government") => (Some("public"), "public_body"),
        ("office", "ngo") | ("office", "association") | ("office", "foundation") => (Some("ngo"), "company"),
        ("office", "educational_institution") | ("amenity", "college") | ("amenity", "university") => (Some("education"), "company"),
        ("office", "research") => (Some("engineering"), "company"),
        ("office", "coworking") => (None, "company"),
        ("industrial", _) | ("man_made", "works") => (Some("industry"), "industrial"),
        ("craft", _) => (Some("industry"), "company"),
        ("amenity", "clinic") | ("amenity", "hospital") | ("healthcare", _) => (Some("health"), "company"),
        ("tourism", "hotel") => (Some("hospitality_tourism"), "company"),
        _ => (None, "company"),
    }
}

/// French "tranche d'effectif salarié" code to a size band.
pub fn size_from_tranche(code: &str) -> Option<&'static str> {
    Some(match code.trim() {
        "00" | "01" | "02" | "03" => "1-9",
        "11" | "12" => "10-49",
        "21" | "22" | "31" => "50-249",
        "32" | "41" | "42" | "51" | "52" | "53" => "250+",
        _ => return None,
    })
}

pub fn role_kind(role: &str) -> &'static str {
    let r = format!(" {} ", fold(role).replace(['-', '/', ',', '&', '(', ')', '|'], " "));
    let has = |ws: &[&str]| ws.iter().any(|w| r.contains(w));
    if has(&["drh", " rh ", "ressources humaines", "human resources", " hr ", "talent", "people ", "charge de recrutement", "responsable du personnel", "capital humain", "human capital"]) {
        "hr"
    } else if has(&["recrut", "recruit", "sourcing", "headhunter", "chasseur", "executive search"]) {
        "recruiter"
    } else if has(&["fondat", "founder", "co founder", "cofondat"]) {
        "founder"
    } else if has(&[
        "president", "directeur", "directrice", "director", "gerant", " ceo ", " dg ", " pdg ", " cto ", " cfo ", " coo ", " cio ", " cmo ", " cdo ", " ciso ", "chief", "managing", "head of", "associe", "partner",
        "administrateur", "owner", "proprietaire", "dirigeant", "vice president", " vp ", " svp ", "general manager", "country manager",
    ]) {
        "executive"
    } else if has(&[
        "engineering manager", "tech lead", "technical lead", "team lead", "lead developer", "lead dev", "lead engineer", "chef d equipe", "chef de projet", "project manager", "product manager",
        "responsable technique", "responsable informatique", "responsable it", "it manager", "manager", "responsable",
    ]) {
        "manager"
    } else {
        "other"
    }
}

/// What an address is for, from its part before the @.
pub fn email_kind(email: &str) -> &'static str {
    let local = email.split('@').next().unwrap_or("").to_ascii_lowercase();
    let hr = ["rh", "hr", "recrutement", "recruitment", "recruiting", "careers", "career", "carriere", "carrieres", "jobs", "job", "emploi", "talent", "talents", "candidature", "candidatures", "cv", "stage", "stages", "jointheteam", "joinus", "people"];
    let generic = ["contact", "info", "infos", "hello", "bonjour", "accueil", "office", "admin", "secretariat", "commercial", "sales", "support", "service", "direction", "mail", "general"];
    let parts: Vec<&str> = local.split(['.', '-', '_', '+']).collect();
    if parts.iter().any(|p| hr.contains(p)) || hr.iter().any(|h| local == *h) {
        "hr"
    } else if parts.iter().any(|p| generic.contains(p)) {
        "generic"
    } else if parts.len() >= 2 && parts.iter().all(|p| p.chars().all(char::is_alphabetic) && p.len() >= 2) {
        "person"
    } else {
        "generic"
    }
}

/// News kind: hiring, funding, expansion, tender, or plain news.
pub fn signal_kind(text: &str) -> &'static str {
    let t = fold(text);
    let has = |ws: &[&str]| ws.iter().any(|w| t.contains(w));
    if has(&["procedure collective", "redressement judiciaire", "liquidation judiciaire", "procedure de sauvegarde", "faillite", "insolvency", "plan social", "licenciements", "layoffs", "cessation d'activite", "cessation des paiements"]) {
        "risk"
    } else if has(&["recrute", "recrutement", "embauche", "hiring", "is hiring", "offres d'emploi", "postes a pourvoir", "creation d'emplois", "creer des emplois", "emplois"]) {
        "hiring"
    } else if has(&["leve", "levee de fonds", "raises", "funding", "investit", "investissement", "serie a", "series a", "seed", "financement"]) {
        "funding"
    } else if has(&["nouvelle usine", "nouveau site", "ouvre", "ouverture", "inaugure", "extension", "s'installe", "implantation", "expands", "opens"]) {
        "expansion"
    } else if has(&["appel d'offres", "appel d offres", "tender", "marche public", "consultation"]) {
        "tender"
    } else {
        "news"
    }
}

/// Words too common to be a company name on their own.
pub fn is_generic_word(g: &str) -> bool {
    const GENERIC: &[&str] = &["tunisie", "tunis", "france", "paris", "societe", "entreprise", "groupe", "ministere", "banque", "nouvelle", "projet", "marche", "emploi", "industrie", "service", "services", "sfax", "sousse", "national", "nationale", "centre", "international"];
    GENERIC.contains(&g)
}

// ---------- scoring ----------

/// What the score needs to know about the job seeker. Mirrors src/domain/types.ts Profile.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Targets {
    pub country: String,
    pub regions: Vec<String>,
    pub delegations: Vec<String>,
    pub target_sectors: Vec<String>,
    pub target_roles: Vec<String>,
    pub skills: Vec<String>,
}

pub struct ScoreInput<'a> {
    pub sector: Option<&'a str>,
    pub governorate: Option<&'a str>,
    pub delegation: Option<&'a str>,
    pub country: &'a str,
    pub size: Option<&'a str>,
    pub hiring: bool,
    pub jobs: i64,
    pub hr_emails: i64,
    pub other_emails: i64,
    pub has_phone: bool,
    pub text: String,
    /// Founders, executives or hiring managers named by a source.
    pub decision_makers: i64,
    /// Insolvency or layoffs reported in the last 12 months.
    pub risk: bool,
}

/// A score out of 100 and the reasons, in the order they matter.
pub fn score(c: &ScoreInput, t: &Targets) -> (i64, Vec<String>) {
    let mut s = 0;
    let mut why = Vec::new();
    match c.sector {
        Some(sec) if t.target_sectors.iter().any(|x| x == sec) => {
            s += 30;
            why.push("sector:match".into());
        }
        None if !t.target_sectors.is_empty() => s += 10,
        _ if t.target_sectors.is_empty() => s += 15,
        _ => {}
    }
    if c.delegation.is_some_and(|d| t.delegations.iter().any(|x| x == d)) {
        s += 20;
        why.push("place:delegation".into());
    } else if c.governorate.is_some_and(|g| t.regions.iter().any(|x| x == g)) {
        s += 18;
        why.push("place:region".into());
    } else if c.country == t.country {
        s += 6;
    }
    if c.hr_emails > 0 {
        s += 20;
        why.push("contact:hr".into());
    } else if c.other_emails > 0 {
        s += 12;
        why.push("contact:email".into());
    } else if c.has_phone {
        s += 4;
        why.push("contact:phone".into());
    }
    if c.decision_makers > 0 {
        s += 6;
        why.push("contact:decision".into());
    }
    if c.jobs > 0 {
        s += 15;
        why.push("hiring:jobs".into());
    } else if c.hiring {
        s += 10;
        why.push("hiring:signal".into());
    }
    match c.size {
        Some("10-49") | Some("50-249") | Some("250+") => {
            s += 10;
            why.push("size:hires".into());
        }
        Some("1-9") => s += 2,
        _ => s += 4,
    }
    let text = fold(&c.text);
    if t.target_roles.iter().chain(t.skills.iter()).any(|k| k.len() > 2 && text.contains(&fold(k))) {
        s += 5;
        why.push("text:skills".into());
    }
    if c.risk {
        s = (s - 40).max(0);
        why.insert(0, "risk:signal".into());
    }
    (s.min(100), why)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn risk_news_comes_first() {
        assert_eq!(signal_kind("Redressement judiciaire : la société qui recrutait"), "risk");
        assert_eq!(signal_kind("Acme recrute 40 ingénieurs"), "hiring");
    }

    #[test]
    fn rules_place_companies() {
        assert_eq!(from_naf("62.01Z"), Some("it_software"));
        assert_eq!(from_naf("6201Z"), Some("it_software"));
        assert_eq!(from_naf("29.10Z"), Some("automotive"));
        assert_eq!(from_text("Agence Web & Développement Logiciel"), Some("it_software"));
        assert_eq!(from_text("Clinique Les Oliviers"), Some("health"));
        assert_eq!(from_text("Zzz"), None);
        assert_eq!(size_from_tranche("12"), Some("10-49"));
    }

    #[test]
    fn roles_and_addresses() {
        assert_eq!(role_kind("Directrice des Ressources Humaines"), "hr");
        assert_eq!(role_kind("Chargée de recrutement"), "recruiter");
        assert_eq!(role_kind("Président"), "executive");
        assert_eq!(role_kind("Co-founder & CTO"), "founder");
        assert_eq!(role_kind("CTO"), "executive");
        assert_eq!(role_kind("Directrice Générale"), "executive");
        assert_eq!(role_kind("Engineering Manager"), "manager");
        assert_eq!(role_kind("Tech Lead Java"), "manager");
        assert_eq!(role_kind("Talent Acquisition Specialist"), "hr");
        assert_eq!(role_kind("Développeur web"), "other");
        assert_eq!(role_kind("Directeur"), "executive");
        assert_eq!(email_kind("rh@acme.tn"), "hr");
        assert_eq!(email_kind("recrutement.tunis@acme.tn"), "hr");
        assert_eq!(email_kind("contact@acme.tn"), "generic");
        assert_eq!(email_kind("sami.benali@acme.tn"), "person");
    }

    #[test]
    fn signals() {
        assert_eq!(signal_kind("Acme recrute 50 ingénieurs"), "hiring");
        assert_eq!(signal_kind("La startup lève 2 M€"), "funding");
        assert_eq!(signal_kind("Inauguration d'une nouvelle usine à Bizerte"), "expansion");
    }

    #[test]
    fn score_rewards_fit_and_contactability() {
        let t = Targets { country: "TN".into(), regions: vec!["Tunis".into()], target_sectors: vec!["it_software".into()], skills: vec!["React".into()], ..Default::default() };
        let good = ScoreInput { sector: Some("it_software"), governorate: Some("Tunis"), delegation: None, country: "TN", size: Some("10-49"), hiring: true, jobs: 2, hr_emails: 1, other_emails: 0, has_phone: true, text: "Développement React".into(), decision_makers: 1, risk: false };
        let (s, why) = score(&good, &t);
        assert!(s >= 90, "{s}");
        assert_eq!(why[0], "sector:match");
        let weak = ScoreInput { sector: Some("retail"), governorate: Some("Sfax"), delegation: None, country: "TN", size: None, hiring: false, jobs: 0, hr_emails: 0, other_emails: 0, has_phone: false, text: String::new(), decision_makers: 0, risk: false };
        assert!(score(&weak, &t).0 < 20);
    }
}
