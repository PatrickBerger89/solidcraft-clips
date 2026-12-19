//! Les commandes envoyées, vérifiées avec le faux hôte d'omicore, les refus dans chaque langue,
//! la réponse au dialogue et les profils.

use super::*;
use omicore::edit;
use omicore::fake::Plugin;
use omicore::outline::Piece;
use serde_json::{json, Value};
use std::collections::HashMap;

pub(crate) struct Clips;

impl Plugin for Clips {
    const COMMANDS: &'static [&'static str] = &OWN;
}

type Fake = omicore::fake::Fake<Clips>;

#[derive(Default)]
struct Memory(HashMap<String, Value>);

impl Prefs for Memory {
    fn get(&mut self, key: &str) -> Option<Value> {
        self.0.get(key).cloned()
    }
    fn set(&mut self, key: &str, value: Value) {
        self.0.insert(key.to_owned(), value);
    }
}

fn built(params: Value) -> (Fake, Value) {
    let mut h = Fake::default();
    let out = execute(&mut h, &mut Memory::default(), "clip", &params).unwrap_or_else(|e| panic!("{params}: {e:?}"));
    (h, out)
}

/// Le réglage qu'un refus nomme et sa raison, après avoir vérifié que rien n'a touché au dessin.
fn refused(params: Value) -> (&'static str, String) {
    let mut h = Fake::default();
    match execute(&mut h, &mut Memory::default(), "clip", &params) {
        Err(Failure::Input(field, why)) => {
            let changed: Vec<&str> = h.names().into_iter().filter(|c| !edit::READS.contains(c) && !c.starts_with("storage.get")).collect();
            assert!(changed.is_empty(), "{params} : refus après {changed:?}");
            (field, why)
        }
        other => panic!("{params}: {other:?}"),
    }
}

fn named(h: &Fake, command: &str) -> Vec<String> {
    h.calls.iter().filter(|(c, _)| c == command).map(|(_, a)| a["name"].as_str().unwrap_or("").to_owned()).collect()
}

#[test]
fn manifeste() {
    let mut sorted = OWN.to_vec();
    sorted.sort_unstable();
    assert_eq!(sorted, OWN.to_vec());
    let json: Value = serde_json::from_str(&plugin_json()).unwrap();
    assert_eq!(json["updates"], serde_json::json!({"github": "PatrickBerger89/solidcraft-clips"}));
    assert!(json["runtime"].get("ribbon_groups").is_none(), "un bouton simple, sans menu");
    assert!(json["runtime"]["entries"][0]["input_schema"]["x-solidcraft-icon"].as_str().unwrap().starts_with("icons/"));
    assert!(json["capabilities"].as_array().unwrap().contains(&json!("user-storage@0.1")));
    let names: Vec<&str> = json["runtime"]["entries"].as_array().unwrap().iter().map(|e| e["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["clip"]);
    assert!(!plugin_json().contains("icons/edit.svg"), "pas de bouton Modifier");
}

#[test]
fn clip_tube_par_defaut() {
    let (h, out) = built(json!({}));
    assert_eq!(h.bodies().len(), 1, "{:?}", h.bodies());
    assert_eq!(out["clip"], "Clip tube 20 mm");
    assert_eq!(out["inside_mm"], 19.4);
    assert_eq!(out["opening_mm"], 16.0);
    assert_eq!(out["hint"], "Ouverture de 16 mm, intérieur de 19,4 mm");
    assert_eq!(out["screw_holes"], json!({"count": 2, "hole_mm": 3.8, "countersink_mm": 7.4}));
    // L'anneau, puis les pattes, puis deux trous fraisés vers le bas, de part et d'autre.
    let ex = named(&h, "solid.extrude");
    assert_eq!(ex.len(), 2, "{ex:?}");
    let holes: Vec<_> = h.calls.iter().filter(|(c, _)| c == "solid.hole").collect();
    assert_eq!(holes.len(), 2);
    assert_eq!(holes[0].1["position"], json!([-16.9, -9.7, 6.0]));
    assert_eq!(holes[1].1["position"], json!([16.9, -9.7, 6.0]));
    assert_eq!(holes[0].1["direction"], json!([0.0, -1.0, 0.0]));
}

#[test]
fn clip_planche() {
    let (h, out) = built(json!({"lang": "en", "kind_en": "board", "mount_en": "glue"}));
    assert_eq!(h.bodies().len(), 1);
    assert_eq!(out["clip"], "Board clip 18 mm");
    assert_eq!(out["gap_mm"], 17.7);
    assert_eq!(out["hint"], "Gap 17.7 mm");
    assert!(out.get("screw_holes").is_none());
    // Le U seul : sa base est déjà plate.
    assert_eq!(named(&h, "solid.extrude").len(), 1);
    assert!(named(&h, "solid.hole").is_empty());
}

#[test]
fn clip_cables() {
    let (h, out) = built(json!({"kind": "cables", "cables": 4, "mount": "glue"}));
    assert_eq!(h.bodies().len(), 1);
    assert_eq!(out["clip"], "Clip 4 câbles 6 mm");
    let ex = named(&h, "solid.extrude");
    assert_eq!(ex.len(), 5, "{ex:?}");
    assert!(ex[4].ends_with("semelle"), "{ex:?}");
    let (_, out) = built(json!({"kind": "cables", "mount": "none"}));
    assert!(out.get("screw_holes").is_none());
}

#[test]
fn refus() {
    for (params, key, why) in [
        (json!({"tube_d": 3.5}), "tube_d", "au moins 3,9 mm pour cette épaisseur et ce serrage"),
        (json!({"kind": "board", "board_t": 3, "grip": 3}), "grip", "2,5 mm au plus pour une planche de 3 mm"),
        (json!({"screw_d": 4.5}), "screw_d", "4,1 mm au plus pour une épaisseur de 2,5 mm"),
        (json!({"width": 9}), "width", "au moins 9,4 mm pour la vis"),
        (json!({"lang": "en", "screw_d_en": 4.5}), "screw_d_en", "4.1 mm at most for a 2.5 mm thickness"),
    ] {
        let (k, w) = refused(params.clone());
        assert_eq!((k, w.as_str()), (key, why), "{params}");
    }
    // Sans vis, un clip étroit passe.
    built(json!({"width": 9, "mount": "glue"}));
}

#[test]
fn dialogue() {
    let mut h = Fake::default();
    let mut m = Memory::default();
    let out = update_fields(&mut h, &mut m, "clip", &json!({"lang": "fr", "kind": "cables", "cable_d": 8})).unwrap();
    assert_eq!(out["cable_d"]["hint"], "Ouverture de 6,4 mm, intérieur de 7,4 mm", "{out}");
    let out = update_fields(&mut h, &mut m, "clip", &json!({"lang": "fr", "screw_d": 4.5})).unwrap();
    assert_eq!(out["screw_d"]["hint"], "4,1 mm au plus pour une épaisseur de 2,5 mm", "{out}");
    execute(&mut h, &mut m, "clip", &json!({"lang": "en"})).unwrap();
    let out = update_fields(&mut h, &mut m, "clip", &json!({})).unwrap();
    assert_eq!(out["lang"]["default"], "en");
}

#[test]
fn profils() {
    use clip::{Kind, Mount, Plan};
    let plan = Plan { lang: langue::Lang::Fr, kind: Kind::Cables, size: 6.0, depth: 15.0, cables: 3, width: 12.0, wall: 2.5, grip: 0.3, mount: Mount::None, screw: 3.5 };
    // Trois anneaux qui se touchent : une épaisseur entre deux câbles.
    assert_eq!(plan.centers(), vec![-7.9, 0.0, 7.9]);
    assert!((plan.span() - 26.2).abs() < 1e-9);
    // Les bouts arrondis : leurs centres à l'écart plus l'épaisseur l'un de l'autre.
    let ring = plan.ring(0.0);
    let (Piece::Arc { c: right, .. }, Piece::Arc { c: left, .. }) = (&ring[1], &ring[3]) else { panic!() };
    assert!((right[0] - left[0] - (plan.opening() + plan.wall)).abs() < 1e-3, "{right:?} {left:?}");
    // Le U : l'écart, les bras chanfreinés à l'entrée.
    let board = Plan { kind: Kind::Board, size: 18.0, ..plan };
    let Piece::Line(u) = &board.u()[0] else { panic!() };
    assert!(u.contains(&[8.85, 14.0]) && u.contains(&[9.85, 15.0]) && u.contains(&[-8.85, 0.0]), "{u:?}");
}
