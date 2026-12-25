//! How deep a bit reaches along a bar on the 4th axis, for the page's pictures
//! and an agent: worked out in `inlay_core::axis`, by the check a step's file is
//! held to; this only reads what is asked and says it in JSON.

use inlay_core::axis::{at_a_spot, reach, Angle, ReachAsk, Spot};
use inlay_core::project::Project;
use inlay_core::tools::Tool;
use serde::Deserialize;
use serde_json::{json, Value};
use wasm_bindgen::prelude::*;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Asked {
    /// The id of one of the project's tools, or a tool itself.
    tool: Value,
    stick_out: Option<f64>,
    #[serde(default)]
    angle: f64,
    safe_height: Option<f64>,
    #[serde(default)]
    spots: Vec<AskedSpot>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AskedSpot {
    from: f64,
    to: Option<f64>,
    across: Option<[f64; 2]>,
    depth: f64,
}

/// How deep a bit reaches along the project's bar, as `BarReach` JSON, null on
/// the bed and with no drawing: `{ refused, axisDepth, stickOut, least, most,
/// toTheAxis, stretches, spots }`. All lengths are mm, `X` is along the bar from
/// its end in the chuck and of the tool's middle, and depths are below the top of
/// the bar as it lies.
///
/// `ask_json` is `{ tool, stickOut?, angle?, safeHeight?, spots? }`: `tool` the
/// id of one of the project's tools or a `Tool`; `stickOut` how far it sticks
/// out of the collet, else as far as a file on this bar lets it at the most,
/// which is what its steps are refused by; `angle` the bar is turned to, degrees
/// from how it first lay, 0 where not said; `safeHeight` the step's, else the
/// project's.
///
/// `stretches` is `[{ from, to, deepest, toTheAxis, why }]` from the first
/// chuck's jaws' tips to what holds the far end, or the bar's free end: `deepest`
/// the deepest cut the bit reaches there, never past `axisDepth`, the axis's own;
/// 0 where it reaches none of the bar, and null where no tool goes, `why` being
/// then the line. It counts the collet and the housing over the bar as no step
/// has cut it yet, and over what holds it. `toTheAxis` is how far the bit must
/// stick out to reach the axis there, and for the whole answer everywhere a tool
/// may go. `least` and `most` are what any file on this bar lets it stick out.
///
/// `refused` is the line where no step is cut on the bar at all, or where the bit
/// cannot stick out as far as asked; `stretches` are empty where the first
/// leaves nothing to count by, and in the second case.
///
/// `spots` answers each of the asked `{ from, to?, across?, depth }`, a cut as a
/// shape of a step has it (`across` from the front of the page the bar is cut on
/// there, else its middle, which asks the most): `{ stickOut, refused, uncutBar }`,
/// how far the bit must stick out for it, null where no tool goes, and the lines
/// a step that makes it is refused in, empty where it is not. They are the bit's
/// as it is, whatever `stickOut` was asked. `uncutBar`: the line is of the collet
/// or the housing over the bar itself, and so where no step before cut it there.
#[wasm_bindgen(js_name = reachOnBar)]
pub fn reach_on_bar(project_json: &str, ask_json: &str) -> Result<String, JsError> {
    said(project_json, ask_json).map(|said| said.to_string()).map_err(|e| JsError::new(&e))
}

fn said(project_json: &str, ask_json: &str) -> Result<Value, String> {
    let project: Project = serde_json::from_str(project_json).map_err(|e| format!("Internal error: bad project data ({e})"))?;
    let asked: Asked = serde_json::from_str(ask_json).map_err(|e| format!("Internal error: what is asked of the bar is not understood ({e})"))?;
    let tool = match &asked.tool {
        Value::String(id) => project.tools.iter().find(|tool| tool.id == *id).cloned().ok_or(format!("There is no tool \"{id}\" in this project."))?,
        tool => serde_json::from_value::<Tool>(tool.clone()).map_err(|e| format!("Internal error: bad tool ({e})"))?,
    };
    tool.validate().map_err(|e| format!("tool \"{}\": {e}", tool.name))?;
    if asked.stick_out.is_some_and(|out| out <= 0.0) {
        return Err("How far the bit sticks out must be greater than 0 mm.".into());
    }
    let angle = Angle::of(asked.angle).ok_or("Internal error: the angle is no number.")?;
    let ask = ReachAsk { tool, stick_out: asked.stick_out, angle, safe_height: asked.safe_height };
    let Some(answer) = reach(&project, &ask) else {
        return Ok(Value::Null);
    };
    let spots = asked.spots.iter().map(|spot| at_a_spot(&project, &ask, Spot { from: spot.from, to: spot.to.unwrap_or(spot.from), across: spot.across, depth: spot.depth }));
    let spots: Vec<_> = spots.collect();
    let mut said = json!(answer);
    said["spots"] = json!(spots);
    Ok(said)
}

#[cfg(test)]
mod tests;
