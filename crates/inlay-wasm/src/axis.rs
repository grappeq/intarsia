//! How the material is held, and the sizes of the machine's 4th-axis module,
//! for the stock's and the machine's settings: worked out in
//! `inlay_core::axis`; this only says it in JSON.

use inlay_core::axis::{collet, module_of, set_on, sweeps_with, swing_warning, BarShape, FarEnd, JawsGrip, Module, SetUpOn, Tips};
use inlay_core::project::Project;
use inlay_core::views::Shape;
use serde_json::{json, Value};
use wasm_bindgen::prelude::*;

/// How the project's material is held, as `MaterialHeld` JSON:
/// `{ held, bar?, diameter?, sweptDiameter?, swingWarning?, length?, lengthNotSaid?, farEnd?,
/// jawsGrip?, noToolGoes?, module, collet }`.
/// `held` is `bed` or `axis`, and what is optional is there on the axis
/// alone: `bar` the bar's shape, `rectangular` or `round`; `diameter` how far
/// across a round one is, mm, null for a rectangular one; `sweptDiameter` how
/// far across the circle is that the bar sweeps as it turns, mm: a round
/// bar's diameter, a rectangular one's diagonal; `swingWarning` what is said
/// where that is more than the module's `widestBar`, in words, as its steps
/// warn, and null where it is not: it refuses nothing; `length` how long it is,
/// mm, null for a project with no drawing: the material between the jaws, from the
/// jaws to the tailstock or out of the jaws, from X 0 at the first chuck's jaws'
/// tips, and nothing of what they hold; `lengthNotSaid` whether that is still to be
/// said, `length` being then the page's alone and no step cut; `farEnd` what its far
/// end was set up on, `tailstock` or `chuck`, null where it is free, whatever the
/// machine has there now (`module.farEnd`). `diameter`, `sweptDiameter` and `length`
/// are null for a project with no drawing.
///
/// `jawsGrip` is `{ chuck, secondChuck }`, how far the bar goes on in each chuck's
/// jaws, mm: from X 0 down, and from `length` up. It is worked out from the jaws and
/// the way they hold it, is for drawing the bar's held ends, and is no part of the
/// stock. Each is null where the bar is in no such chuck, and where that is not
/// known: the machine says its chucks have no jaws, or they have no such face.
///
/// `noToolGoes` is the places no tool goes, as sizes to draw, a cylinder
/// about the axis at each end: `{ chuck: { diameter, reachesTo }, tailstock:
/// { diameter, beginsAt } | null, secondChuck: { diameter, beginsAt } |
/// null, clearance }`, all mm. A chuck's `diameter` is what the core holds a step
/// against: what `module` says of the chuck, or how far across the furthest
/// corner of its jaws sweeps on this bar where it has any and that is more,
/// to the thousandth. The chuck reaches
/// from outside to `reachesTo` along the bar, its jaws' tips: X 0. The tailstock
/// reaches from `beginsAt` outward, and so does the second chuck, from its jaws'
/// tips: the bar's `length`, null while that is not said. Each is null where the far
/// end is on none, and both where the machine has nothing there, though `farEnd` says
/// it is held: no step that cuts is then built.
/// How far any is drawn outward is the page's. `clearance` is how much a tool
/// keeps off each.
///
/// `module` is there on the bed too, being the machine's: `{ jawsFace,
/// chuckDiameter, tailstockDiameter, farEnd, farChuckDiameter, jaws, jawsFrom, jawsTo, longestBar,
/// widestBar, clearance, aSign, turnRate, backY }`, each `{ value, typed }`. `typed` is false for
/// the default of the Carvera Air's module: the jaws' face, the tailstock, the
/// jaws and the back as measured on one machine, the rest not measured.
/// `chuckDiameter` is the circle the chuck sweeps with its jaws set on the bar,
/// not its body. `farEnd` is `tailstock`, `chuck` or `none`, and
/// `farChuckDiameter` the second chuck's sweep, where not typed the first's as it
/// is read.
/// `jaws` is `{ steps: [{ wide, out }], thick }`, the steps from the long end,
/// and `jawsFrom` and `jawsTo` how near a jaw's inner end comes to the axis and
/// how far from it. `jaws.value` is null only where the machine says its chuck
/// has none (`"none"`), and `typed` is then true. The other two have no default:
/// their `value` is null until typed. How
/// they stand on the bar is `jawsOnBar`'s (`jaws.rs`).
/// `widestBar` is held against `sweptDiameter`. `backY` is the machine's own Y behind the module, as the
/// Controller shows it, 0 or less, where a file takes the tool before each
/// change of it and at its end.
///
/// `collet` is there on the bed too: `{ diameter, height }`, each `{ value,
/// typed }`, what stands over a bit as a bar on the axis is held against it: the
/// machine's `holderDiameter` and `holderHeight`, or where not typed the Carvera
/// Air's, measured on one machine. On the bed those not typed are not known, and
/// these defaults are of no account.
/// Lengths are mm, `turnRate` degrees a minute, `aSign` 1 or -1.
#[wasm_bindgen(js_name = materialHeld)]
pub fn material_held(project_json: &str) -> Result<String, JsError> {
    held(project_json).map_err(|e| JsError::new(&e))
}

/// [`material_held`], its error in words.
pub(crate) fn held(project_json: &str) -> Result<String, String> {
    let project: Project =
        serde_json::from_str(project_json).map_err(|e| format!("Internal error: bad project data ({e})"))?;
    let length = project.design.as_ref().map(|d| d.placed_size().0);
    let held = project.base.held.bar().zip(Tips::of(&project));
    let mut said = match held {
        None => json!({ "held": "bed" }),
        Some((bar, tips)) => {
            let shape = Shape::of(&project);
            json!({
                "held": "axis",
                "bar": match bar.shape {
                    BarShape::Rectangular => "rectangular",
                    BarShape::Round => "round",
                },
                "diameter": match shape {
                    Some(Shape::Round { diameter }) => Some(diameter),
                    _ => None,
                },
                "sweptDiameter": shape.map(|shape| shape.swept()),
                "swingWarning": swing_warning(&project),
                "length": length,
                "lengthNotSaid": tips.length_not_said(),
                "farEnd": tips.set_up_on().map(SetUpOn::name),
                "jawsGrip": JawsGrip::of(&project),
            })
        }
    };
    if let Some((_, tips)) = held {
        let jaws = set_on(&project);
        let across = |body: f64| (sweeps_with(jaws.as_ref(), body) * 1000.0).round() / 1000.0;
        let Module { chuck_diameter, tailstock_diameter, far_chuck_diameter, clearance, .. } = module_of(&project);
        let has = |what: FarEnd| tips.far_end() == what;
        let far = length.and_then(|long| tips.far(long));
        said["noToolGoes"] = json!({
            "chuck": { "diameter": across(chuck_diameter), "reachesTo": Tips::FREE_FROM },
            "tailstock": has(FarEnd::Tailstock).then(|| json!({ "diameter": tailstock_diameter, "beginsAt": far })),
            "secondChuck": has(FarEnd::Chuck).then(|| json!({ "diameter": across(far_chuck_diameter), "beginsAt": far })),
            "clearance": clearance,
        });
    }
    said["module"] = module(&project);
    let ([across, height], machine) = (collet(&project.machine), &project.machine);
    said["collet"] = json!({
        "diameter": { "value": across, "typed": machine.holder_diameter.is_some() },
        "height": { "value": height, "typed": machine.holder_height.is_some() },
    });
    Ok(said.to_string())
}

/// The module's sizes, each with whether it was typed.
fn module(project: &Project) -> Value {
    let typed = project.machine.axis.unwrap_or_default();
    // Each by name: a size added to the module is not left out here.
    let Module {
        jaws_face,
        chuck_diameter,
        tailstock_diameter,
        far_end,
        far_chuck_diameter,
        jaws,
        jaws_from,
        jaws_to,
        longest_bar,
        widest_bar,
        clearance,
        a_sign,
        turn_rate,
        back_y,
    } = module_of(project);
    json!({
        "jawsFace": { "value": jaws_face, "typed": typed.jaws_face.is_some() },
        "chuckDiameter": { "value": chuck_diameter, "typed": typed.chuck_diameter.is_some() },
        "tailstockDiameter": { "value": tailstock_diameter, "typed": typed.tailstock_diameter.is_some() },
        "farEnd": { "value": far_end, "typed": typed.far_end.is_some() },
        "farChuckDiameter": { "value": far_chuck_diameter, "typed": typed.far_chuck_diameter.is_some() },
        "jaws": { "value": jaws, "typed": typed.jaws.is_some() },
        "jawsFrom": { "value": jaws_from, "typed": typed.jaws_from.is_some() },
        "jawsTo": { "value": jaws_to, "typed": typed.jaws_to.is_some() },
        "longestBar": { "value": longest_bar, "typed": typed.longest_bar.is_some() },
        "widestBar": { "value": widest_bar, "typed": typed.widest_bar.is_some() },
        "clearance": { "value": clearance, "typed": typed.clearance.is_some() },
        "aSign": { "value": a_sign, "typed": typed.a_sign.is_some() },
        "turnRate": { "value": turn_rate, "typed": typed.turn_rate.is_some() },
        "backY": { "value": back_y, "typed": typed.back_y.is_some() },
    })
}

#[cfg(test)]
mod tests;
