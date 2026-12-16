//! Le formulaire en deux langues (la langue en haut, puis
//! les réglages français, puis les anglais, chacun affiché seulement dans sa langue), la réponse
//! au dialogue qui recopie chaque valeur dans l'autre langue et dit sous son champ ce qui empêche
//! de construire, et le contrôle des valeurs avant tout changement du dessin.

use crate::langue::{Lang, KEYS, LANG};
use crate::Failure;
use omicore::schema::{choice, opt, Entry, Field, Opt, Params, Ty};
use serde_json::{json, Map, Value};

const LANGS: [Opt; 2] = [opt("fr", "Français"), opt("en", "English")];

/// Une entrée : son formulaire dans une langue et son plan, vérifié, tiré des valeurs.
pub struct Spec<T> {
    pub name: &'static str,
    pub title: &'static str,
    pub ribbon: &'static str,
    pub icon: &'static str,
    pub fields: fn(Lang) -> Vec<Field>,
    pub plan: fn(&Params, Lang) -> Result<T, Failure>,
}

/// La valeur par défaut d'un réglage, telle que la fenêtre l'envoie.
fn default_of(field: &Field) -> Value {
    match &field.ty {
        Ty::Num { default, .. } => json!(default),
        Ty::Int { default, .. } => json!(default),
        Ty::Choice { default, .. } => json!(default),
        Ty::Flag { default } => json!(default),
        _ => Value::Null,
    }
}

fn same(a: &Value, b: &Value) -> bool {
    match (a.as_f64(), b.as_f64()) {
        (Some(x), Some(y)) => (x - y).abs() < 1e-9,
        _ => a == b,
    }
}

/// Un refus du contrôle des bornes dit dans la langue `l`.
pub fn said(e: Failure, l: Lang) -> Failure {
    match e {
        Failure::Input(key, why) => Failure::Input(key, l.bounds(&why)),
        other => other,
    }
}

impl<T> Spec<T> {
    /// Le formulaire de l'entrée.
    pub fn entry(&self) -> Entry {
        let mut all = vec![choice(LANG, "Langue / Language", "fr", &LANGS).help("La langue de la fenêtre et des pièces.\nThe language of the window and the parts.")];
        for l in [Lang::Fr, Lang::En] {
            all.extend((self.fields)(l).into_iter().map(|f| f.when(l.shown())));
        }
        Entry { name: self.name, title: self.title, ribbon: self.ribbon, group: "Clips", icon: self.icon, job: false, read: false, hook: true, fields: all }
    }

    /// Le formulaire « logique » : les réglages sous leurs clés françaises, sans la langue.
    fn logical_entry(&self) -> Entry {
        Entry { fields: (self.fields)(Lang::Fr), ..self.entry() }
    }

    /// Les clés françaises des réglages de l'entrée.
    fn keys(&self) -> Vec<(&'static str, &'static str)> {
        let own: Vec<&str> = (self.fields)(Lang::Fr).iter().map(|f| f.key).collect();
        KEYS.iter().copied().filter(|(fr, _)| own.contains(fr)).collect()
    }

    /// Les valeurs de la langue `l`, sous les clés françaises.
    fn logical(&self, values: &Value, l: Lang) -> Value {
        let mut out = Map::new();
        for (fr, _) in self.keys() {
            if let Some(v) = values.get(l.k(fr)).filter(|v| !v.is_null()) {
                out.insert(fr.to_owned(), v.clone());
            }
        }
        Value::Object(out)
    }

    /// Le plan que donnent les valeurs du formulaire, dans l'une ou l'autre langue, ou le réglage
    /// qui l'empêche (sous sa clé dans cette langue) et pourquoi.
    pub fn check(&self, values: &Value) -> Result<T, Failure> {
        let l = Lang::of(values);
        let at = |e: Failure| match e {
            Failure::Input(key, why) => Failure::Input(l.k(key), why),
            other => other,
        };
        let (entry, values) = (self.logical_entry(), self.logical(values, l));
        let p = Params::check(&entry, &values).map_err(|e| at(said(e, l)))?;
        (self.plan)(&p, l).map_err(at)
    }

    /// La réponse au dialogue (`dialog@0.1`), à chaque ouverture de la fenêtre et à chaque
    /// changement : chaque réglage prend la valeur de son jumeau de l'autre langue, et un réglage
    /// qui empêche de construire reçoit la raison, dans sa langue, sous son champ. `note` donne,
    /// pour un plan possible, des changements de réglages : sous la clé française d'un réglage,
    /// ce qui s'ajoute à sa réponse (`hint`, `choices`).
    ///
    /// `adjust` corrige d'abord les valeurs affichées d'une langue (sous les clés françaises) et
    /// nomme les réglages qu'il a changés : la fenêtre reçoit leur nouvelle valeur.
    pub fn hook(&self, values: &Value, adjust: fn(&mut Map<String, Value>) -> Vec<&'static str>, note: fn(&T, Lang) -> Vec<(&'static str, Value)>) -> Value {
        let mut out = Map::new();
        let declared = (self.fields)(Lang::Fr);
        let mut shown = [Map::new(), Map::new()];
        for (fr, en) in self.keys() {
            let default = declared.iter().find(|f| f.key == fr).map(default_of).unwrap_or(Value::Null);
            let (vf, ve) = (values.get(fr).filter(|v| !v.is_null()), values.get(en).filter(|v| !v.is_null()));
            if let Some(ve) = ve {
                out.insert(fr.into(), json!({"value": ve}));
            }
            if let Some(vf) = vf {
                out.insert(en.into(), json!({"value": vf}));
            }
            let pick = |own: Option<&Value>, twin: Option<&Value>| match (own, twin) {
                (Some(o), Some(t)) if same(o, &default) && !same(t, &default) => Some(t.clone()),
                (Some(o), _) => Some(o.clone()),
                (None, t) => t.cloned(),
            };
            if let Some(v) = pick(vf, ve) {
                shown[0].insert(fr.into(), v);
            }
            if let Some(v) = pick(ve, vf) {
                shown[1].insert(fr.into(), v);
            }
        }
        for (i, l) in [Lang::Fr, Lang::En].into_iter().enumerate() {
            for key in adjust(&mut shown[i]) {
                if let Some(v) = shown[i].get(key) {
                    out.insert(l.k(key).to_owned(), json!({"value": v}));
                }
            }
        }
        let logical = self.logical_entry();
        for (i, l) in [Lang::Fr, Lang::En].into_iter().enumerate() {
            let values = Value::Object(shown[i].clone());
            let patches = match Params::check(&logical, &values).map_err(|e| said(e, l)).and_then(|p| (self.plan)(&p, l)) {
                Err(Failure::Input(key, why)) => vec![(key, json!({"hint": why}))],
                Ok(plan) => note(&plan, l),
                Err(_) => continue,
            };
            for (key, more) in patches {
                let patch = out.entry(l.k(key).to_owned()).or_insert_with(|| json!({}));
                if let (Some(patch), Some(more)) = (patch.as_object_mut(), more.as_object()) {
                    patch.extend(more.clone());
                }
            }
        }
        Value::Object(out)
    }
}

pub fn round(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

pub fn round4(x: f64) -> f64 {
    (x * 10000.0).round() / 10000.0
}
