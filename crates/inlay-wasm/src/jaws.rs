//! How the jaws of the machine's chucks stand on the bar, for the bar's
//! settings, its pictures and an agent: worked out in `inlay_core::axis`; this
//! only says it in JSON, so that the page repeats no geometry of a jaw.

use inlay_core::axis::{is_ticked, module_of, range_warning, set_on, starts_on, swept_by_chucks, JawStretch, TickedFor};
use inlay_core::project::Project;
use serde_json::{json, Value};
use wasm_bindgen::prelude::*;

/// The jaws on the project's bar, as `JawsOnBar` JSON, null on the bed and
/// where the machine says its chucks have none: `{ heldOn, faces, startsOn, readings, checked, tickedFor,
/// mostIn, rangeWarning, chuck, secondChuck }`.
///
/// `heldOn` is the face that holds the bar, `tip` the usual way in and
/// `inner`, `outer` or `outermost` reversed on a riser, and `faces` those the
/// jaw has, typed or by default, in that order. `startsOn` is offered for the page to start a
/// bar newly put on the axis on: the only one whose range holds it, else `tip`.
/// `readings` is what a caliper reads across the jaws, mm, a number for each
/// stretch from the tips back, to the thousandth, and `checked` whether the
/// ones the bar says were ticked are no larger than those, but for 0.05 mm, no
/// more than 4 mm under them, and were ticked for this very jaw, face and bar: no step is cut on the axis until then. They are for the person
/// at the machine to measure, not to be ticked from here.
/// `tickedFor` is that jaw, face and bar, to be kept as it is beside what the
/// person read: `base.jawsChecked` is `{ readings, of }`, `of` this.
/// `mostIn` is the most of the bar the jaws let in from their tips, mm,
/// reversed, and null the usual way in, where it goes on into the chuck.
/// `rangeWarning` is what is said of a bar outside what the face can hold, and
/// null where it is within or that is not typed: it refuses nothing.
///
/// `chuck` is what the first chuck sweeps, `[{ from, to, radius }]`, mm: `from`
/// and `to` counted along the bar from the jaws' tips back towards the chuck,
/// `radius` from the axis to the jaw's corner. The last is what stands behind
/// the jaws, its `to` null as it has no end. `secondChuck` is the same of a
/// second one, null where the bar is in none. `readings`, `tickedFor`,
/// `mostIn` and `rangeWarning` are null, and both chucks, for a face the jaw does
/// not have and in a project with no drawing.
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
    // Infinity is null in JSON.
    let stretches = |list: &Vec<JawStretch>| json!(list);
    let chucks = swept_by_chucks(&project);
    Ok(json!({
        "heldOn": bar.held_on.name(),
        "faces": jaws.faces().map(|on| on.name()).collect::<Vec<_>>(),
        "startsOn": starts_on(&project).name(),
        "readings": set.map(|set| set.readings.list().iter().map(|r| thousandth(*r)).collect::<Vec<_>>()),
        "checked": is_ticked(&project),
        "tickedFor": TickedFor::now(&project),
        "mostIn": set.and_then(|set| set.most_in).map(thousandth),
        "rangeWarning": range_warning(&project),
        "chuck": chucks.first().map(stretches),
        "secondChuck": chucks.get(1).map(stretches),
    }))
}

#[cfg(test)]
mod tests;
