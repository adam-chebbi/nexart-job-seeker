//! Places the app knows without the internet: Tunisia's 24 governorates
//! (ISO 3166-2 codes, used by OpenStreetMap) and France's régions and
//! départements (INSEE codes). Delegations (Tunisia) and communes (France)
//! are loaded live from OpenStreetMap and geo.api.gouv.fr, then kept.

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Area {
    pub code: &'static str,
    pub name: &'static str,
    /// Région code for a French département.
    pub parent: Option<&'static str>,
    pub lat: f64,
    pub lon: f64,
}

const fn a(code: &'static str, name: &'static str, lat: f64, lon: f64) -> Area {
    Area { code, name, parent: None, lat, lon }
}

pub const TN_GOVERNORATES: &[Area] = &[
    a("TN-11", "Tunis", 36.8065, 10.1815),
    a("TN-12", "Ariana", 36.8625, 10.1956),
    a("TN-13", "Ben Arous", 36.7531, 10.2189),
    a("TN-14", "Manouba", 36.8081, 10.0972),
    a("TN-21", "Nabeul", 36.4561, 10.7376),
    a("TN-22", "Zaghouan", 36.4029, 10.1429),
    a("TN-23", "Bizerte", 37.2744, 9.8739),
    a("TN-31", "Béja", 36.7256, 9.1817),
    a("TN-32", "Jendouba", 36.5011, 8.7802),
    a("TN-33", "Le Kef", 36.1741, 8.7049),
    a("TN-34", "Siliana", 36.0849, 9.3708),
    a("TN-41", "Kairouan", 35.6781, 10.0963),
    a("TN-42", "Kasserine", 35.1676, 8.8365),
    a("TN-43", "Sidi Bouzid", 35.0382, 9.4849),
    a("TN-51", "Sousse", 35.8256, 10.6084),
    a("TN-52", "Monastir", 35.7643, 10.8113),
    a("TN-53", "Mahdia", 35.5047, 11.0622),
    a("TN-61", "Sfax", 34.7406, 10.7603),
    a("TN-71", "Gafsa", 34.425, 8.7842),
    a("TN-72", "Tozeur", 33.9197, 8.1335),
    a("TN-73", "Kébili", 33.7044, 8.969),
    a("TN-81", "Gabès", 33.8815, 10.0982),
    a("TN-82", "Médenine", 33.3549, 10.5055),
    a("TN-83", "Tataouine", 32.9297, 10.4518),
];

pub const FR_REGIONS: &[Area] = &[
    a("84", "Auvergne-Rhône-Alpes", 45.45, 4.39),
    a("27", "Bourgogne-Franche-Comté", 47.24, 4.81),
    a("53", "Bretagne", 48.2, -2.93),
    a("24", "Centre-Val de Loire", 47.5, 1.75),
    a("94", "Corse", 42.15, 9.1),
    a("44", "Grand Est", 48.7, 6.18),
    a("32", "Hauts-de-France", 50.0, 2.8),
    a("11", "Île-de-France", 48.71, 2.5),
    a("28", "Normandie", 49.12, 0.1),
    a("75", "Nouvelle-Aquitaine", 45.2, 0.2),
    a("76", "Occitanie", 43.7, 2.1),
    a("52", "Pays de la Loire", 47.47, -0.8),
    a("93", "Provence-Alpes-Côte d'Azur", 43.95, 6.05),
    a("01", "Guadeloupe", 16.25, -61.55),
    a("02", "Martinique", 14.64, -61.02),
    a("03", "Guyane", 3.93, -53.13),
    a("04", "La Réunion", -21.12, 55.53),
    a("06", "Mayotte", -12.83, 45.14),
];

const FR_DEPS: &[(&str, &str, &str)] = &[
    ("01", "Ain", "84"), ("02", "Aisne", "32"), ("03", "Allier", "84"), ("04", "Alpes-de-Haute-Provence", "93"), ("05", "Hautes-Alpes", "93"),
    ("06", "Alpes-Maritimes", "93"), ("07", "Ardèche", "84"), ("08", "Ardennes", "44"), ("09", "Ariège", "76"), ("10", "Aube", "44"),
    ("11", "Aude", "76"), ("12", "Aveyron", "76"), ("13", "Bouches-du-Rhône", "93"), ("14", "Calvados", "28"), ("15", "Cantal", "84"),
    ("16", "Charente", "75"), ("17", "Charente-Maritime", "75"), ("18", "Cher", "24"), ("19", "Corrèze", "75"), ("2A", "Corse-du-Sud", "94"),
    ("2B", "Haute-Corse", "94"), ("21", "Côte-d'Or", "27"), ("22", "Côtes-d'Armor", "53"), ("23", "Creuse", "75"), ("24", "Dordogne", "75"),
    ("25", "Doubs", "27"), ("26", "Drôme", "84"), ("27", "Eure", "28"), ("28", "Eure-et-Loir", "24"), ("29", "Finistère", "53"),
    ("30", "Gard", "76"), ("31", "Haute-Garonne", "76"), ("32", "Gers", "76"), ("33", "Gironde", "75"), ("34", "Hérault", "76"),
    ("35", "Ille-et-Vilaine", "53"), ("36", "Indre", "24"), ("37", "Indre-et-Loire", "24"), ("38", "Isère", "84"), ("39", "Jura", "27"),
    ("40", "Landes", "75"), ("41", "Loir-et-Cher", "24"), ("42", "Loire", "84"), ("43", "Haute-Loire", "84"), ("44", "Loire-Atlantique", "52"),
    ("45", "Loiret", "24"), ("46", "Lot", "76"), ("47", "Lot-et-Garonne", "75"), ("48", "Lozère", "76"), ("49", "Maine-et-Loire", "52"),
    ("50", "Manche", "28"), ("51", "Marne", "44"), ("52", "Haute-Marne", "44"), ("53", "Mayenne", "52"), ("54", "Meurthe-et-Moselle", "44"),
    ("55", "Meuse", "44"), ("56", "Morbihan", "53"), ("57", "Moselle", "44"), ("58", "Nièvre", "27"), ("59", "Nord", "32"),
    ("60", "Oise", "32"), ("61", "Orne", "28"), ("62", "Pas-de-Calais", "32"), ("63", "Puy-de-Dôme", "84"), ("64", "Pyrénées-Atlantiques", "75"),
    ("65", "Hautes-Pyrénées", "76"), ("66", "Pyrénées-Orientales", "76"), ("67", "Bas-Rhin", "44"), ("68", "Haut-Rhin", "44"), ("69", "Rhône", "84"),
    ("70", "Haute-Saône", "27"), ("71", "Saône-et-Loire", "27"), ("72", "Sarthe", "52"), ("73", "Savoie", "84"), ("74", "Haute-Savoie", "84"),
    ("75", "Paris", "11"), ("76", "Seine-Maritime", "28"), ("77", "Seine-et-Marne", "11"), ("78", "Yvelines", "11"), ("79", "Deux-Sèvres", "75"),
    ("80", "Somme", "32"), ("81", "Tarn", "76"), ("82", "Tarn-et-Garonne", "76"), ("83", "Var", "93"), ("84", "Vaucluse", "93"),
    ("85", "Vendée", "52"), ("86", "Vienne", "75"), ("87", "Haute-Vienne", "75"), ("88", "Vosges", "44"), ("89", "Yonne", "27"),
    ("90", "Territoire de Belfort", "27"), ("91", "Essonne", "11"), ("92", "Hauts-de-Seine", "11"), ("93", "Seine-Saint-Denis", "11"), ("94", "Val-de-Marne", "11"),
    ("95", "Val-d'Oise", "11"), ("971", "Guadeloupe", "01"), ("972", "Martinique", "02"), ("973", "Guyane", "03"), ("974", "La Réunion", "04"),
    ("976", "Mayotte", "06"),
];

/// French départements, placed at their région's centre until communes load.
pub fn fr_departements() -> Vec<Area> {
    FR_DEPS
        .iter()
        .map(|(code, name, reg)| {
            let r = FR_REGIONS.iter().find(|r| r.code == *reg);
            Area { code, name, parent: Some(reg), lat: r.map(|r| r.lat).unwrap_or(46.6), lon: r.map(|r| r.lon).unwrap_or(2.4) }
        })
        .collect()
}

pub fn area_name(country: &str, code: &str) -> Option<&'static str> {
    match country {
        "TN" => TN_GOVERNORATES.iter().find(|g| g.code == code).map(|g| g.name),
        _ => FR_DEPS.iter().find(|d| d.0 == code).map(|d| d.1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn complete_lists() {
        assert_eq!(TN_GOVERNORATES.len(), 24);
        assert_eq!(fr_departements().len(), 101);
        assert_eq!(FR_REGIONS.len(), 18);
        assert!(fr_departements().iter().all(|d| FR_REGIONS.iter().any(|r| Some(r.code) == d.parent)));
        assert_eq!(area_name("TN", "TN-61"), Some("Sfax"));
        assert_eq!(area_name("FR", "2A"), Some("Corse-du-Sud"));
    }
}
