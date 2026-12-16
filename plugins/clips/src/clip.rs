//! L'entrée « Clip / Clip » : un clip à imprimer qui tient un tube, une planche ou des câbles.
//!
//! Le profil est tracé dans le plan XY et extrudé de la largeur du clip le long de Z : le clip
//! s'imprime à plat, couché sur son profil. Il s'ouvre vers les y positifs ; sa face d'appui (la
//! semelle ou la patte) est en bas, vers les y négatifs.
//!
//! - Pour un tube ou des câbles : un anneau ouvert par câble, de rayon intérieur le rayon de
//!   l'objet moins le serrage. Ses deux bouts sont arrondis ; l'écart entre eux vaut 0,8 fois le
//!   diamètre de l'objet, qui entre en écartant l'anneau. Les anneaux des câbles se touchent, une
//!   épaisseur entre deux câbles.
//! - Pour une planche : un U dont l'écart vaut l'épaisseur de la planche moins le serrage, ses
//!   deux bras chanfreinés à l'entrée.
//!
//! La fixation : une patte de chaque côté, percée d'un trou fraisé pour une vis à tête plate, la
//! fraisure du côté du clip ; une semelle plate sous les anneaux, à coller ; ou rien.

use crate::formulaire::{round, round4, Spec};
use crate::forme::{extrude, Op};
use crate::langue::Lang;
use crate::{Failure, Host};
use omicore::model::Run;
use omicore::outline::{polar, polygon, Outline, Piece, P};
use omicore::schema::{choice, int, num, opt, Field, Opt, Params, When};
use serde_json::{json, Map, Value};
use std::f64::consts::PI;

/// L'écart entre les bouts d'un anneau, en part du diamètre de l'objet.
pub const OPEN: f64 = 0.8;
/// Le plus grand sinus du demi-angle de l'ouverture : au-delà, l'anneau ne tient plus l'objet.
pub const MAX_SIN: f64 = 0.97;
/// Le trou d'une vis : son diamètre plus ce jeu ; la fraisure : deux fois le diamètre plus ce
/// jeu, à 90°, en mm.
pub const SCREW_PLAY: f64 = 0.3;
pub const HEAD_PLAY: f64 = 0.4;
/// Ce qui reste au moins sous une fraisure, et la marge autour d'elle, en mm.
pub const UNDER_HEAD: f64 = 0.4;
pub const MARGIN: f64 = 1.0;
/// Le chanfrein d'entrée des bras du U, en mm, au plus.
pub const CHAMFER: f64 = 1.0;
/// La semelle à coller s'arrête à cette part du rayon extérieur avant le bord des anneaux.
pub const PAD_INSET: f64 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Tube,
    Board,
    Cables,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mount {
    Screw,
    Glue,
    None,
}

const KINDS_FR: [Opt; 3] = [
    opt("tube", "Tube").image("pictures/clip-tube.png").tip("Un anneau ouvert qui se clipse sur un tube ou une barre ronde."),
    opt("board", "Planche").image("pictures/clip-planche.png").tip("Un U qui pince le bord d'une planche ou d'une plaque."),
    opt("cables", "Câbles").image("pictures/clip-cables.png").tip("Des anneaux ouverts côte à côte, un par câble."),
];

const KINDS_EN: [Opt; 3] = [
    opt("tube", "Tube").image("pictures/clip-tube.png").tip("An open ring that snaps onto a tube or a round bar."),
    opt("board", "Board").image("pictures/clip-planche.png").tip("A U that grips the edge of a board or a panel."),
    opt("cables", "Cables").image("pictures/clip-cables.png").tip("Open rings side by side, one per cable."),
];

const MOUNTS_FR: [Opt; 3] = [
    opt("screw", "Patte à visser").image("pictures/fixation-vis.png").tip("Une patte de chaque côté, avec un trou fraisé pour une vis à tête plate."),
    opt("glue", "Semelle à coller").image("pictures/fixation-colle.png").tip("Une face plate sous le clip."),
    opt("none", "Aucune").image("pictures/fixation-aucune.png"),
];

const MOUNTS_EN: [Opt; 3] = [
    opt("screw", "Screw tabs").image("pictures/fixation-vis.png").tip("A tab on each side, with a countersunk hole for a flat-head screw."),
    opt("glue", "Glue pad").image("pictures/fixation-colle.png").tip("A flat face under the clip."),
    opt("none", "None").image("pictures/fixation-aucune.png"),
];

pub fn fields(l: Lang) -> Vec<Field> {
    let k = |key: &'static str| l.k(key);
    let t = |fr: &'static str, en: &'static str| l.t(fr, en);
    vec![
        choice(k("kind"), t("Pour", "For"), "tube", if l == Lang::Fr { &KINDS_FR } else { &KINDS_EN }).section(t("Clip", "Clip")),
        num(k("tube_d"), t("Diamètre du tube (mm)", "Tube diameter (mm)"), 20.0, 3.0, 200.0).when(When::Is(k("kind"), "tube")),
        num(k("board_t"), t("Épaisseur de la planche (mm)", "Board thickness (mm)"), 18.0, 1.0, 100.0).when(When::Is(k("kind"), "board")),
        num(k("depth"), t("Profondeur (mm)", "Depth (mm)"), 15.0, 4.0, 150.0)
            .help(t("Jusqu'où le clip couvre la planche, en mm.", "How far the clip goes over the board, in mm."))
            .when(When::Is(k("kind"), "board")),
        num(k("cable_d"), t("Diamètre d'un câble (mm)", "Cable diameter (mm)"), 6.0, 1.5, 40.0).when(When::Is(k("kind"), "cables")),
        int(k("cables"), t("Nombre de câbles", "Number of cables"), 3, 1, 12).when(When::Is(k("kind"), "cables")),
        num(k("width"), t("Largeur (mm)", "Width (mm)"), 12.0, 3.0, 200.0)
            .help(t("Le long du tube, de la planche ou des câbles, en mm.", "Along the tube, the board or the cables, in mm.")),
        num(k("wall"), t("Épaisseur (mm)", "Thickness (mm)"), 2.5, 1.2, 10.0),
        num(k("grip"), t("Serrage (mm)", "Grip (mm)"), 0.3, 0.0, 3.0)
            .help(t("De combien le clip est plus étroit que ce qu'il tient, en mm.", "How much narrower the clip is than what it holds, in mm.")),
        choice(k("mount"), t("Fixation", "Mounting"), "screw", if l == Lang::Fr { &MOUNTS_FR } else { &MOUNTS_EN }).section(t("Fixation", "Mounting")),
        num(k("screw_d"), t("Diamètre des vis (mm)", "Screw diameter (mm)"), 3.5, 1.5, 8.0).when(When::Is(k("mount"), "screw")),
    ]
}

pub const SPEC: Spec<Plan> = Spec { name: "clip", title: "Clip / Clip", ribbon: "Clip / Clip", icon: "icons/clip.svg", fields, plan };

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub lang: Lang,
    pub kind: Kind,
    /// Le diamètre du tube ou d'un câble, ou l'épaisseur de la planche.
    pub size: f64,
    pub depth: f64,
    pub cables: usize,
    pub width: f64,
    pub wall: f64,
    pub grip: f64,
    pub mount: Mount,
    pub screw: f64,
}

impl Plan {
    /// Les rayons d'un anneau : intérieur, extérieur et au milieu.
    pub fn ri(&self) -> f64 {
        self.size / 2.0 - self.grip
    }
    pub fn ro(&self) -> f64 {
        self.ri() + self.wall
    }
    pub fn rm(&self) -> f64 {
        self.ri() + self.wall / 2.0
    }
    /// L'écart entre les bouts d'un anneau.
    pub fn opening(&self) -> f64 {
        OPEN * self.size
    }
    /// Le sinus du demi-angle de l'ouverture : les centres des bouts arrondis sont à l'écart plus
    /// l'épaisseur l'un de l'autre.
    pub fn sin_open(&self) -> f64 {
        (self.opening() + self.wall) / (2.0 * self.rm())
    }
    /// La hauteur des centres des bouts arrondis au-dessus du centre de l'anneau.
    pub fn mouth(&self) -> f64 {
        self.rm() * (1.0 - self.sin_open().powi(2)).sqrt()
    }
    /// L'écart entre les centres de deux anneaux de câbles.
    pub fn pitch(&self) -> f64 {
        2.0 * self.ri() + self.wall
    }
    /// Les abscisses des centres des anneaux.
    pub fn centers(&self) -> Vec<f64> {
        match self.kind {
            Kind::Tube => vec![0.0],
            Kind::Cables => (0..self.cables).map(|i| (i as f64 - (self.cables - 1) as f64 / 2.0) * self.pitch()).collect(),
            Kind::Board => Vec::new(),
        }
    }
    /// L'écart du U.
    pub fn gap(&self) -> f64 {
        self.size - self.grip
    }
    pub fn chamfer(&self) -> f64 {
        CHAMFER.min(self.wall / 2.0).min(self.depth / 3.0)
    }
    /// La largeur du clip sans sa fixation, le long de X.
    pub fn span(&self) -> f64 {
        match self.kind {
            Kind::Board => self.gap() + 2.0 * self.wall,
            _ => self.centers().last().copied().unwrap_or(0.0) * 2.0 + 2.0 * self.ro(),
        }
    }
    pub fn screw_hole(&self) -> f64 {
        self.screw + SCREW_PLAY
    }
    pub fn head(&self) -> f64 {
        2.0 * self.screw + HEAD_PLAY
    }
    /// La longueur d'une patte à visser.
    pub fn tab(&self) -> f64 {
        self.head() + 2.0 * MARGIN
    }
    /// La face d'appui, et le dessus de la patte ou de la semelle.
    pub fn base(&self) -> (f64, f64) {
        match self.kind {
            Kind::Board => (-self.wall, 0.0),
            _ => (-self.ro(), -self.ri()),
        }
    }
    /// La demi-largeur de la patte ou de la semelle, s'il y en a une.
    pub fn base_half(&self) -> Option<f64> {
        match self.mount {
            Mount::Screw => Some(self.span() / 2.0 + self.tab()),
            Mount::Glue if self.kind != Kind::Board => Some(self.span() / 2.0 - PAD_INSET * self.ro()),
            _ => None,
        }
    }
    /// Les abscisses des trous de vis.
    pub fn hole_xs(&self) -> Vec<f64> {
        if self.mount != Mount::Screw {
            return Vec::new();
        }
        let x = self.span() / 2.0 + self.tab() / 2.0;
        vec![-x, x]
    }

    /// Un anneau ouvert vers le haut, de centre (`cx`, 0), aux bouts arrondis.
    pub fn ring(&self, cx: f64) -> Outline {
        let (ri, ro, rm) = (self.ri(), self.ro(), self.rm());
        let a = self.sin_open().asin();
        let (right, left) = (PI / 2.0 - a, PI / 2.0 + a);
        let at = |r: f64, t: f64| {
            let p = polar(r, t);
            [round4(cx + p[0]), round4(p[1])]
        };
        let c = [round4(cx), 0.0];
        vec![
            Piece::Arc { c, a: at(ro, left), b: at(ro, right) },
            Piece::Arc { c: at(rm, right), a: at(ro, right), b: at(ri, right) },
            Piece::Arc { c, a: at(ri, left), b: at(ri, right) },
            Piece::Arc { c: at(rm, left), a: at(ri, left), b: at(ro, left) },
        ]
    }

    /// Le U d'un clip pour planche, avec ses pattes à visser.
    pub fn u(&self) -> Outline {
        let (g, w, d, ch) = (self.gap() / 2.0, self.wall, self.depth, self.chamfer());
        let o = self.base_half().unwrap_or(g + w);
        let p = |x: f64, y: f64| -> P { [round4(x), round4(y)] };
        let mut pts = vec![p(-o, -w), p(o, -w)];
        if o > g + w + 1e-9 {
            pts.extend([p(o, 0.0), p(g + w, 0.0)]);
        }
        pts.extend([p(g + w, d), p(g + ch, d), p(g, d - ch), p(g, 0.0), p(-g, 0.0), p(-g, d - ch), p(-g - ch, d), p(-g - w, d)]);
        if o > g + w + 1e-9 {
            pts.extend([p(-g - w, 0.0), p(-o, 0.0)]);
        }
        vec![polygon(&pts)]
    }
}

pub fn plan(p: &Params, l: Lang) -> Result<Plan, Failure> {
    let kind = match p.choice("kind") {
        "board" => Kind::Board,
        "cables" => Kind::Cables,
        _ => Kind::Tube,
    };
    let plan = Plan {
        lang: l,
        kind,
        size: match kind {
            Kind::Tube => p.num("tube_d"),
            Kind::Board => p.num("board_t"),
            Kind::Cables => p.num("cable_d"),
        },
        depth: p.num("depth"),
        cables: p.int("cables") as usize,
        width: p.num("width"),
        wall: p.num("wall"),
        grip: p.num("grip"),
        mount: match p.choice("mount") {
            "glue" => Mount::Glue,
            "none" => Mount::None,
            _ => Mount::Screw,
        },
        screw: p.num("screw_d"),
    };
    let n = |x: f64| l.n(x);
    let no = |key: &'static str, fr: String, en: String| Err(Failure::Input(key, if l == Lang::Fr { fr } else { en }));
    let (w, g) = (plan.wall, plan.grip);
    if kind == Kind::Board {
        if plan.gap() < 0.5 - 1e-9 {
            let most = plan.size - 0.5;
            return no("grip", format!("{} mm au plus pour une planche de {} mm", n(most), n(plan.size)), format!("{} mm at most for a {} mm board", n(most), n(plan.size)));
        }
    } else {
        // L'anneau doit garder un rayon intérieur, et des bouts qui se font face sous le centre de
        // l'objet : (0,8 d + e) ≤ 0,97 (d − 2 s + e).
        let least = ((1.0 - MAX_SIN) * w + 2.0 * MAX_SIN * g) / (MAX_SIN - OPEN);
        let least = (least.max(2.0 * g + 1.0) * 10.0).ceil() / 10.0;
        if plan.size < least - 1e-9 {
            let key = if kind == Kind::Tube { "tube_d" } else { "cable_d" };
            return no(key, format!("au moins {} mm pour cette épaisseur et ce serrage", n(least)), format!("at least {} mm for this thickness and grip", n(least)));
        }
    }
    if plan.mount == Mount::Screw {
        // La fraisure à 90° descend de (tête − trou) / 2 : elle laisse UNDER_HEAD sous elle.
        let most = 2.0 * (w - UNDER_HEAD) - (HEAD_PLAY - SCREW_PLAY);
        if plan.screw > most + 1e-9 {
            return no("screw_d", format!("{} mm au plus pour une épaisseur de {} mm", n(most), n(w)), format!("{} mm at most for a {} mm thickness", n(most), n(w)));
        }
        let least = plan.head() + 2.0 * MARGIN;
        if plan.width < least - 1e-9 {
            return no("width", format!("au moins {} mm pour la vis", n(least)), format!("at least {} mm for the screw", n(least)));
        }
    }
    Ok(plan)
}

/// Rien à corriger de soi-même dans la fenêtre.
pub fn adjust(_: &mut Map<String, Value>) -> Vec<&'static str> {
    Vec::new()
}

/// Sous la taille de l'objet : l'ouverture et l'intérieur de l'anneau, ou l'écart du U.
pub fn size_text(plan: &Plan, l: Lang) -> String {
    let n = |x: f64| l.n(x);
    match (plan.kind, l) {
        (Kind::Board, Lang::Fr) => format!("Écart de {} mm", n(plan.gap())),
        (Kind::Board, Lang::En) => format!("Gap {} mm", n(plan.gap())),
        (_, Lang::Fr) => format!("Ouverture de {} mm, intérieur de {} mm", n(plan.opening()), n(2.0 * plan.ri())),
        (_, Lang::En) => format!("Opening {} mm, inside {} mm", n(plan.opening()), n(2.0 * plan.ri())),
    }
}

pub fn note(plan: &Plan, l: Lang) -> Vec<(&'static str, Value)> {
    let key = match plan.kind {
        Kind::Tube => "tube_d",
        Kind::Board => "board_t",
        Kind::Cables => "cable_d",
    };
    vec![(key, json!({"hint": size_text(plan, l)}))]
}

pub fn name(plan: &Plan) -> String {
    let n = |x: f64| Lang::En.n(x);
    let s = n(plan.size);
    match (plan.kind, plan.lang) {
        (Kind::Tube, Lang::Fr) => format!("Clip tube {s} mm"),
        (Kind::Tube, Lang::En) => format!("Tube clip {s} mm"),
        (Kind::Board, Lang::Fr) => format!("Clip planche {s} mm"),
        (Kind::Board, Lang::En) => format!("Board clip {s} mm"),
        (Kind::Cables, Lang::Fr) => format!("Clip {} câbles {s} mm", plan.cables),
        (Kind::Cables, Lang::En) => format!("Clip {} cables {s} mm", plan.cables),
    }
}

pub fn build(host: &mut dyn Host, values: &Value) -> Result<Value, Failure> {
    let plan = SPEC.check(values)?;
    let l = plan.lang;
    let name = name(&plan);
    let mut run = Run::start_in_design(host, std::slice::from_ref(&name), "XY")?;
    let (_, part) = run.part(&name)?;
    let wd = plan.width;
    if plan.kind == Kind::Board {
        extrude(&mut run, &part, l.t("clip", "clip"), 0.0, &plan.u(), wd, Op::New)?;
    } else {
        for (i, cx) in plan.centers().into_iter().enumerate() {
            let what = format!("{} {}", l.t("anneau", "ring"), i + 1);
            extrude(&mut run, &part, &what, 0.0, &plan.ring(cx), wd, if i == 0 { Op::New } else { Op::Join })?;
        }
        if let Some(half) = plan.base_half() {
            let (y0, y1) = plan.base();
            let p = |x: f64, y: f64| -> P { [round4(x), round4(y)] };
            let base = vec![polygon(&[p(-half, y0), p(half, y0), p(half, y1), p(-half, y1)])];
            let what = if plan.mount == Mount::Screw { l.t("pattes", "tabs") } else { l.t("semelle", "pad") };
            extrude(&mut run, &part, what, 0.0, &base, wd, Op::Join)?;
        }
    }
    let top = plan.base().1;
    for (j, x) in plan.hole_xs().into_iter().enumerate() {
        let at = run.world([round4(x), round4(top), round4(wd / 2.0)]);
        let body = run.body();
        run.feature(
            "solid.hole",
            json!({"position": at, "direction": run.world_direction([0.0, -1.0, 0.0]), "diameter": round4(plan.screw_hole()), "type": "countersink",
                   "cs_diameter": round4(plan.head()), "cs_angle": 90, "targets": [body], "name": format!("{part} {} {}", l.t("trou de vis", "screw hole"), j + 1)}),
        )?;
    }

    let mut out = json!({"clip": name, "hint": size_text(&plan, l), "width_mm": round(wd)});
    match plan.kind {
        Kind::Board => out["gap_mm"] = json!(round(plan.gap())),
        _ => {
            out["inside_mm"] = json!(round(2.0 * plan.ri()));
            out["opening_mm"] = json!(round(plan.opening()));
        }
    }
    if plan.mount == Mount::Screw {
        out["screw_holes"] = json!({"count": 2, "hole_mm": round(plan.screw_hole()), "countersink_mm": round(plan.head())});
    }
    run.finish(&mut out)?;
    Ok(out)
}
