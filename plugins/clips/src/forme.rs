//! Les extrusions et les cercles.

use crate::formulaire::round4;
use crate::Failure;
use omicore::model::Run;
use omicore::outline::{Outline};
use omicore::sketch::{Plane, Sketch};
use serde_json::json;

#[derive(Clone, Copy, PartialEq)]
pub enum Op {
    New,
    Cut,
    Join,
    Intersect,
}

/// Extrude `outline`, tracé à la hauteur `z`, sur `distance` vers le haut : le corps de la pièce,
/// ou une découpe, un ajout ou une intersection avec ce corps.
pub fn extrude(run: &mut Run, part: &str, what: &str, z: f64, outline: &Outline, distance: f64, op: Op) -> Result<(), Failure> {
    let sketch = run.sketch(&Sketch::of(format!("{part} {what} 0"), Plane::Across(round4(z)), outline))?;
    let mut args = json!({"sketch": sketch, "distance": round4(distance), "name": format!("{part} {what}")});
    match op {
        Op::New => {
            args["operation"] = json!("new");
            args["body_name"] = json!(part);
        }
        Op::Cut | Op::Join | Op::Intersect => {
            args["operation"] = json!(match op {
                Op::Cut => "cut",
                Op::Join => "join",
                _ => "intersect",
            });
            args["targets"] = json!([run.body()]);
        }
    }
    run.feature("solid.extrude", args)?;
    Ok(())
}

