//! How the material is held, and the sizes of the machine's 4th-axis module,
//! for the stock's and the machine's settings: worked out in
//! `inlay_core::axis`; this only says it in JSON.

use inlay_core::axis::{collet, module_of, set_on, sweeps_with, swing_warning, BarShape, FarEnd, Module};
use inlay_core::project::Project;
use inlay_core::views::Shape;
use serde_json::{json, Value};
use wasm_bindgen::prelude::*;

/// How the project's material is held, as `MaterialHeld` JSON:
/// `{ held, bar?, diameter?, sweptDiameter?, swingWarning?, length?, inChuck?, sticksOut?,
/// tailstock?, inFarChuck?, noToolGoes?, module, collet }`.
/// `held` is `bed` or `axis`, and what is optional is there on the axis
/// alone: `bar` the bar's shape, `rectangular` or `round`; `diameter` how far
/// across a round one is, mm, null for a rectangular one; `sweptDiameter` how
/// far across the circle is that the bar sweeps as it turns, mm: a round
/// bar's diameter, a rectangular one's diagonal; `swingWarning` what is said
/// where that is more than the module's `widestBar`, in words, as its steps
/// warn, and null where it is not: it refuses nothing; `length` how long
/// it is, mm, null for a project with no drawing; `inChuck` how much of it
/// is in the chuck's jaws, mm, null where the project does not say it, which
/// is not 0; `sticksOut` how far it sticks out of them, the length less
/// `inChuck`, null where either is; `tailstock` whether its far end is held
/// by what the machine has there (`module.farEnd`); `inFarChuck` how much of it
/// is in the second chuck's jaws, mm from its far end, null where the project
/// does not say it, which is not 0, and of no account where the far end is not
/// in a second chuck. `diameter`, `sweptDiameter` and `length` are null for a
/// project with no drawing.
///
/// `noToolGoes` is the places no tool goes, as sizes to draw, a cylinder
/// about the axis at each end: `{ chuck: { diameter, reachesTo }, tailstock:
/// { diameter, beginsAt } | null, secondChuck: { diameter, beginsAt, holds } |
/// null, clearance }`, all mm. A chuck's `diameter` is what the core holds a step
/// against: what `module` says of the chuck, or how far across the furthest
/// corner of its jaws sweeps on this bar where it has any and that is more,
/// to the thousandth. The chuck reaches
/// from outside the bar's low end to `reachesTo` along the bar from that
/// end, null where `inChuck` is; the tailstock from `beginsAt`, the bar's
/// length, outward, and is null where the far end is on none. The
/// second chuck reaches from `beginsAt`, where its jaws' tips lie, outward past
/// the bar's far end; `holds` is how much of the bar its jaws hold, the bar's
/// length less `beginsAt`, both null where `inFarChuck` is; it is null where the
/// far end is in none. Both are null where the machine has nothing at the far
/// end, though `tailstock` says it is held: no step that cuts is then built.
/// How far any is drawn outward is the page's. `clearance` is how much a tool
/// keeps off each.
///
/// `module` is there on the bed too, being the machine's: `{ jawsFace,
/// chuckDiameter, tailstockDiameter, farEnd, farChuckDiameter, jaws, jawsFrom, jawsTo, longestBar,
/// widestBar, clearance, aSign, turnRate, axisBelowTop, backY }`, each `{ value, typed }`. `typed` is false for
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
/// `widestBar` is held against `sweptDiameter`. `axisBelowTop` is how far the
/// axis lies below the flat bottom of the collet, where the
/// tool comes out, with Z fully up, and has no default: its `value` is null
/// until it is typed. `backY` is the machine's own Y behind the module, as the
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
    let mut said = match project.base.held.bar() {
        None => json!({ "held": "bed" }),
        Some(bar) => {
            let length = project.design.as_ref().map(|d| d.placed_size().0);
            // To the thousandth, as lengths are said.
            let sticks_out = length.zip(bar.in_chuck).map(|(long, held)| ((long - held) * 1000.0).round() / 1000.0);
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
                "inChuck": bar.in_chuck,
                "sticksOut": sticks_out,
                "tailstock": bar.tailstock,
                "inFarChuck": bar.in_far_chuck,
            })
        }
    };
    if let Some(bar) = project.base.held.bar() {
        let jaws = set_on(&project);
        let across = |body: f64| (sweeps_with(jaws.as_ref(), body) * 1000.0).round() / 1000.0;
        let Module { chuck_diameter, tailstock_diameter, far_end, far_chuck_diameter, clearance, .. } = module_of(&project);
        let has = |what: FarEnd| bar.tailstock && far_end == what;
        let long = said["length"].as_f64();
        // To the thousandth, as `sticksOut` is.
        let tips = long.zip(bar.in_far_chuck).map(|(long, holds)| ((long - holds) * 1000.0).round() / 1000.0);
        let (reaches_to, begins_at) = (said["inChuck"].clone(), said["length"].clone());
        said["noToolGoes"] = json!({
            "chuck": { "diameter": across(chuck_diameter), "reachesTo": reaches_to },
            "tailstock": has(FarEnd::Tailstock).then(|| json!({ "diameter": tailstock_diameter, "beginsAt": begins_at })),
            "secondChuck": has(FarEnd::Chuck).then(|| json!({ "diameter": across(far_chuck_diameter), "beginsAt": tips, "holds": bar.in_far_chuck })),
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
        axis_below_top,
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
        "axisBelowTop": { "value": axis_below_top, "typed": typed.axis_below_top.is_some() },
        "backY": { "value": back_y, "typed": typed.back_y.is_some() },
    })
}

#[cfg(test)]
mod tests;
