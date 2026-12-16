//! La langue de la fenêtre : chaque réglage existe en français (sa clé simple) et en anglais (sa
//! clé suivie de `_en`). Le choix « Langue / Language », en haut, n'affiche que ceux de la langue
//! choisie : SolidCraft ne laisse pas un plugin changer le titre d'un réglage, seulement l'afficher
//! ou le cacher.

use omicore::schema::When;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Fr,
    En,
}

/// La clé du choix de la langue.
pub const LANG: &str = "lang";

/// Chaque clé française et sa jumelle anglaise.
pub const KEYS: [(&str, &str); 11] = [
    ("kind", "kind_en"),
    ("tube_d", "tube_d_en"),
    ("board_t", "board_t_en"),
    ("depth", "depth_en"),
    ("cable_d", "cable_d_en"),
    ("cables", "cables_en"),
    ("width", "width_en"),
    ("wall", "wall_en"),
    ("grip", "grip_en"),
    ("mount", "mount_en"),
    ("screw_d", "screw_d_en"),
];

impl Lang {
    /// La langue que nomment les valeurs : le français sauf `lang: "en"`.
    pub fn of(values: &serde_json::Value) -> Lang {
        Lang::named(values.get(LANG).and_then(serde_json::Value::as_str))
    }

    pub fn named(name: Option<&str>) -> Lang {
        if name == Some("en") {
            Lang::En
        } else {
            Lang::Fr
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Lang::Fr => "fr",
            Lang::En => "en",
        }
    }

    /// Le texte de cette langue.
    pub fn t(self, fr: &'static str, en: &'static str) -> &'static str {
        match self {
            Lang::Fr => fr,
            Lang::En => en,
        }
    }

    /// La clé d'un réglage dans cette langue, depuis sa clé française.
    pub fn k(self, key: &'static str) -> &'static str {
        match self {
            Lang::Fr => key,
            Lang::En => KEYS.iter().find(|(fr, _)| *fr == key).map_or(key, |(_, en)| *en),
        }
    }

    /// La condition qui n'affiche que les réglages de cette langue. Le français s'affiche aussi
    /// quand la langue manque (un script qui ne la donne pas).
    pub fn shown(self) -> When {
        match self {
            Lang::Fr => When::NoneOf(LANG, &["en"]),
            Lang::En => When::Is(LANG, "en"),
        }
    }

    /// Un nombre comme cette langue l'écrit, arrondi au centième : 0,2 en français, 0.2 en anglais.
    pub fn n(self, x: f64) -> String {
        let s = format!("{}", (x * 100.0).round() / 100.0);
        if self == Lang::Fr {
            s.replace('.', ",")
        } else {
            s
        }
    }

    /// Un refus d'omicore (contrôle des bornes), en anglais, dit dans cette langue.
    pub fn bounds(self, why: &str) -> String {
        if self == Lang::En {
            return why.to_owned();
        }
        let why = why
            .replace("must be more than ", "doit valoir plus de ")
            .replace("must be at least ", "doit valoir au moins ")
            .replace(" and at most ", " et au plus ")
            .replace("must be a number", "doit être un nombre")
            .replace("must be a whole number", "doit être un nombre entier")
            .replace("must be one of: ", "doit être l'un de : ")
            .replace("must be true or false", "doit être vrai ou faux");
        // Virgule décimale.
        let c: Vec<char> = why.chars().collect();
        c.iter()
            .enumerate()
            .map(|(i, &ch)| if ch == '.' && i > 0 && i + 1 < c.len() && c[i - 1].is_ascii_digit() && c[i + 1].is_ascii_digit() { ',' } else { ch })
            .collect()
    }
}
