//! How the jaws of the machine's chucks stand on the bar, for the bar's
//! settings, its pictures and an agent: worked out in `inlay_core::axis`; this
//! only says it in JSON, so that the page repeats no geometry of a jaw.

use inlay_core::axis::{jaws_drawn, module_of, range_warning, set_on, starts_on, swept_by_chucks, JawBlock, JawStretch, JawsDrawn};
use inlay_core::project::Project;
use serde_json::{json, Value};
use wasm_bindgen::prelude::*;

/// The jaws on the project's bar, as `JawsOnBar` JSON, null on the bed and
/// where the machine says its chucks have none: `{ heldOn, faces, startsOn,
/// readings, gripsAt, gripped, steps, mostIn, rangeWarning, chuck, secondChuck }`.
///
/// `heldOn` is the face that holds the bar, `tip` the usual way in and
/// `inner`, `outer` or `outermost` reversed on a riser, and `faces` those the
/// jaw has, typed or by default, in that order. `startsOn` is offered for the page to start a
/// bar newly put on the axis on: the only one whose range holds it, else `tip`.
/// `readings` is what a caliper reads across the jaws, mm, a number for each
/// stretch from the tips back, to the thousandth: for the person at the machine
/// to hold the jaws against.
///
/// `gripsAt` is how far from the axis the face that holds the bar stands, and
/// `gripped` how far the side of the bar it grips is: half its diameter, or half
/// its larger side. They differ only where the jaws do not close as far as the
/// bar. `steps` is the jaw as it stands there, for a picture and nothing else,
/// `[{ from, to, inner, outer }]`, a block for each of its steps from its long
/// end: `from` and `to` counted along the bar from the jaws' tips back, `to` the
/// chuck's face, `inner` and `outer` from the axis. All in mm, to the
/// thousandth. A jaw's corner reaches further, by how thick it is: that is
/// `radius` below.
///
/// `mostIn` is the most of the bar the jaws let in from their tips, mm,
/// reversed, and null the usual way in, where it goes on into the chuck.
/// `rangeWarning` is what is said of a bar outside what the face can hold, and
/// null where it is within or that is not typed: it refuses nothing.
///
/// `chuck` is what the first chuck sweeps, `[{ from, to, radius }]`, mm: `from`
/// and `to` counted along the bar from the jaws' tips back towards the chuck,
/// `radius` from the axis to the jaw's corner. The last is what stands behind
/// the jaws, its `to` null as it has no end. `secondChuck` is the same of a
/// second one, null where the bar is in none. `readings`, `gripsAt`,
/// `gripped`, `steps`, `mostIn` and `rangeWarning` are null, and both chucks,
/// for a face the jaw does not have and in a project with no drawing.
#[wasm_bindgen(js_name = jawsOnBar)]
pub fn jaws_on_bar(project_json: &str) -> Result<String, JsError> {
    said(project_json).map(|said| said.to_string()).map_err(|e| JsError::new(&e))
}

fn said(project_json: &str) -> Result<Value, String> {
    let project: Project = serde_json::from_str(project_json).map_err(|e| format!("Internal error: bad project data ({e})"))?;
    let (Some(bar), Some(jaws)) = (project.base.held.bar(), module_of(&project).jaws) else {
        return Ok(Value::Null);
    };
    let thousandth = |v: f64| (v * 1000.0).round() / 1000.0;
    let set = set_on(&project);
    let drawn = jaws_drawn(&project);
    let steps = |drawn: &JawsDrawn| {
        let step = |s: &JawBlock| json!({ "from": thousandth(s.from), "to": thousandth(s.to), "inner": thousandth(s.inner), "outer": thousandth(s.outer) });
        drawn.steps.iter().map(step).collect::<Vec<_>>()
    };
    // Infinity is null in JSON.
    let stretches = |list: &Vec<JawStretch>| json!(list);
    let chucks = swept_by_chucks(&project);
    Ok(json!({
        "heldOn": bar.held_on.name(),
        "faces": jaws.faces().map(|on| on.name()).collect::<Vec<_>>(),
        "startsOn": starts_on(&project).name(),
        "readings": set.map(|set| set.readings.list().iter().map(|r| thousandth(*r)).collect::<Vec<_>>()),
        "gripsAt": drawn.as_ref().map(|drawn| thousandth(drawn.grips_at)),
        "gripped": drawn.as_ref().map(|drawn| thousandth(drawn.gripped)),
        "steps": drawn.as_ref().map(steps),
        "mostIn": set.and_then(|set| set.most_in).map(thousandth),
        "rangeWarning": range_warning(&project),
        "chuck": chucks.first().map(stretches),
        "secondChuck": chucks.get(1).map(stretches),
    }))
}

#[cfg(test)]
mod tests;
