//! The clearances of a bar on the 4th axis, for the page's layer in 3D: worked out
//! in `inlay_core::axis`; this only reads what is asked and says it in JSON.

use inlay_core::axis::clearances;
use inlay_core::project::Project;
use serde::Deserialize;
use serde_json::{json, Value};
use wasm_bindgen::prelude::*;

use crate::reach::ask_of;

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Asked {
    /// The id of one of the project's tools, or a tool itself. Missing: the bar alone.
    tool: Option<Value>,
    stick_out: Option<f64>,
    #[serde(default)]
    angle: f64,
    safe_height: Option<f64>,
    pass: Option<f64>,
}

/// Where a bit never cuts along the project's bar and where a part fits, as
/// `BarClearances` JSON, null on the bed and with no drawing: `{ refused, length,
/// farEnd, middle, neverCut, part, noPart, depth, depths }`. Lengths are mm, and places are
/// `{ from, to }` along the bar from the first chuck's jaws' tips.
///
/// `ask_json` is `{ tool?, stickOut?, angle?, safeHeight?, pass? }`, each as
/// `reachOnBar` takes it. With no `tool` it is of the bar alone, and the rest is not read.
///
/// `middle` is where the middle of the bit may be, and with no bit the ring that
/// holds for every one: no bit's middle comes nearer what holds the bar.
/// `neverCut` is the stretches the bit's edge never reaches, one at each held end,
/// or all of the bar where the bit has no place on it. `part` is where a part whose
/// ends are cut round fits, with free beside each end the most that a step of the project
/// cuts there with the bit: its width and the finishing allowance, what a pocket on a part's
/// outline clears round the part, and at the low end the slot of a parting off; null with no bit
/// and where none does, `noPart` being then the line that says why. `depth` is
/// `{ cuts, boundBy }`, the least the bit cuts anywhere its middle may be, as
/// `reachOnBar` gives it for each stretch: 0 where the housing or the collet keeps it off
/// the bar somewhere. It is null with no bit, and where the bit has no place.
/// `depths` is the same for each stretch the bit's edge reaches, `{ from, to, cuts, boundBy }`.
///
/// `farEnd` is `tailstock`, `chuck` or `none`. A free end has nothing in the way:
/// nothing is never cut there, and `middle` and `part` end with the bar.
///
/// `refused` is the line where no step is cut on the bar at all, as while its length is
/// not said: `length`, `middle`, `part` and `depth` are then null, and `neverCut` empty.
/// It is also the one that the bit cannot stick out as far as asked, or not at all.
#[wasm_bindgen(js_name = clearancesOnBar)]
pub fn clearances_on_bar(project_json: &str, ask_json: &str) -> Result<String, JsError> {
    said(project_json, ask_json).map(|said| said.to_string()).map_err(|e| JsError::new(&e))
}

fn said(project_json: &str, ask_json: &str) -> Result<Value, String> {
    let project: Project = serde_json::from_str(project_json).map_err(|e| format!("Internal error: bad project data ({e})"))?;
    let asked: Asked = serde_json::from_str(ask_json).map_err(|e| format!("Internal error: what is asked of the bar is not understood ({e})"))?;
    let ask = asked.tool.as_ref().map(|tool| ask_of(&project, tool, [asked.stick_out, asked.safe_height, asked.pass], asked.angle)).transpose()?;
    Ok(json!(clearances(&project, ask.as_ref())))
}

#[cfg(test)]
mod tests;
