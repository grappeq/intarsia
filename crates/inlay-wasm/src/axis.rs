//! How the material is held, and the sizes of the machine's 4th-axis module,
//! for the stock's and the machine's settings: worked out in
//! `inlay_core::axis`; this only says it in JSON.

use inlay_core::axis::{module_of, swing_warning, BarShape, Module};
use inlay_core::project::Project;
use inlay_core::views::Shape;
use serde_json::{json, Value};
use wasm_bindgen::prelude::*;

/// How the project's material is held, as `MaterialHeld` JSON:
/// `{ held, bar?, diameter?, sweptDiameter?, swingWarning?, length?, inChuck?, sticksOut?,
/// tailstock?, noToolGoes?, module }`.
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
/// `inChuck`, null where either is; `tailstock` whether its free end is on
/// the tailstock. `diameter`, `sweptDiameter` and `length` are null for a
/// project with no drawing.
///
/// `noToolGoes` is the two places no tool goes, as sizes to draw, two
/// cylinders about the axis: `{ chuck: { diameter, reachesTo }, tailstock:
/// { diameter, beginsAt } | null, clearance }`, all mm. The chuck reaches
/// from outside the bar's low end to `reachesTo` along the bar from that
/// end, null where `inChuck` is; the tailstock from `beginsAt`, the bar's
/// length, outward, and is null where the free end is on none. How far
/// either is drawn outward is the page's. `clearance` is how much a tool
/// keeps off both.
///
/// `module` is there on the bed too, being the machine's: `{ jawsFace,
/// chuckDiameter, tailstockDiameter, longestBar, widestBar, clearance, aSign,
/// turnRate, axisBelowTop }`, each `{ value, typed }`. `typed` is false for
/// the default of the Carvera Air's module, which nobody has measured.
/// `widestBar` is held against `sweptDiameter`. `axisBelowTop` is how far the
/// axis lies below the flat bottom of the nut that grips the tool, where the
/// tool comes out, with Z fully up, and has no default: its `value` is null
/// until it is typed.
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
            })
        }
    };
    if let Some(bar) = project.base.held.bar() {
        let Module { chuck_diameter, tailstock_diameter, clearance, .. } = module_of(&project);
        let (reaches_to, begins_at) = (said["inChuck"].clone(), said["length"].clone());
        said["noToolGoes"] = json!({
            "chuck": { "diameter": chuck_diameter, "reachesTo": reaches_to },
            "tailstock": bar.tailstock.then(|| json!({ "diameter": tailstock_diameter, "beginsAt": begins_at })),
            "clearance": clearance,
        });
    }
    said["module"] = module(&project);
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
        longest_bar,
        widest_bar,
        clearance,
        a_sign,
        turn_rate,
        axis_below_top,
    } = module_of(project);
    json!({
        "jawsFace": { "value": jaws_face, "typed": typed.jaws_face.is_some() },
        "chuckDiameter": { "value": chuck_diameter, "typed": typed.chuck_diameter.is_some() },
        "tailstockDiameter": { "value": tailstock_diameter, "typed": typed.tailstock_diameter.is_some() },
        "longestBar": { "value": longest_bar, "typed": typed.longest_bar.is_some() },
        "widestBar": { "value": widest_bar, "typed": typed.widest_bar.is_some() },
        "clearance": { "value": clearance, "typed": typed.clearance.is_some() },
        "aSign": { "value": a_sign, "typed": typed.a_sign.is_some() },
        "turnRate": { "value": turn_rate, "typed": typed.turn_rate.is_some() },
        "axisBelowTop": { "value": axis_below_top, "typed": typed.axis_below_top.is_some() },
    })
}

#[cfg(test)]
mod tests;
