//! How deep a bit reaches along a bar on the 4th axis, for the page's pictures
//! and an agent: worked out in `inlay_core::axis`, by the check a step's file is
//! held to; this only reads what is asked and says it in JSON.

use inlay_core::axis::{at_a_spot, reach, Angle, ReachAsk, Spot};
use inlay_core::project::{Project, Setup};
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
    pass: Option<f64>,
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
/// toTheAxis, cuttingLength, stretches, spots }`. All lengths are mm, `X` is along the bar from
/// its end in the chuck and of the tool's middle, and depths are below the top of
/// the bar as it lies.
///
/// `ask_json` is `{ tool, stickOut?, angle?, safeHeight?, pass?, spots? }`: `tool` the
/// id of one of the project's tools or a `Tool`; `stickOut` how far it sticks
/// out of the collet, else as far as a file on this bar lets it at the most,
/// which is what its steps are refused by; `angle` the bar is turned to, degrees
/// from how it first lay, 0 where not said; `safeHeight` the step's, from 1 to
/// 50, else the project's; `pass` how deep the step goes at a time where it
/// changes the tool's row, else the deepest row the tool has for the bar's
/// material. That counts only for an end mill wider than the collet, which goes
/// into its cut pass by pass.
///
/// `stretches` is `[{ from, to, deepest, cuts, boundBy, toTheAxis, why }]` from
/// the first chuck's jaws' tips to what holds the far end, or the bar's free end.
/// `deepest` is how far the collet and the housing let the tip go there, never
/// past `axisDepth`, the axis's own; 0 where it reaches none of the bar, and null
/// where no tool goes, `why` being then the line. It counts them over the bar as
/// no step has cut it yet, and over what holds it, and not how long the bit's
/// cutting edges are. `cuts` is how deep the tool cuts there: `deepest`, or
/// `cuttingLength` where that is less. `boundBy` is what `cuts` ends at: `axis`,
/// `collet`, `housing`, `zTravel` (how low the collet gets), `cuttingLength`, or
/// `shank`, where that is wider than the bit and only where it begins is typed.
/// `cuttingLength` is how deep the edges let the tool cut from the top of the
/// bar, a V-bit's no more than its cone is high, and null where it is not typed:
/// `cuts` is then `deepest`. A step that cuts deeper than the edges are long is
/// refused, and with no length typed warned. `toTheAxis` is how far the bit must
/// stick out to reach the axis there, and for the whole answer everywhere a tool
/// may go. `least` and `most` are what any file on this bar lets it stick out.
///
/// `refused` is the line where no step is cut on the bar at all, and the one that
/// the bit cannot stick out as far as asked: both, with a space between, where
/// both are so. In the second case `stickOut` and the stretches are those of the
/// nearest it can. `stretches` are empty where the first leaves nothing to count
/// by, and where no seating of the bit works at all.
///
/// `spots` answers each of the asked `{ from, to?, across?, depth }`, a cut as a
/// shape of a step has it: `{ stickOut, refused, uncutBar }`, how far the bit must
/// stick out for it, null where no tool goes, and the lines a step that makes it
/// is refused in, empty where it is not. They are the bit's as it is, whatever
/// `stickOut` was asked. `across` is from where to where the tool's middle goes
/// across the bar, from the front of the page it is cut on there. Without it the
/// cut is over the bar's middle and the material beside it is taken to be as high
/// as the bar is anywhere, which asks the most: off the middle of a round bar, and
/// at a slant, a step may be cut that is refused so.
///
/// The lines are those of how deep the cut goes (past the tool's cutting edges;
/// through the bar, for a tool that does not cut through; right through a bar at a
/// slant), and of what the file comes too near. The step is taken to be a pocket
/// for an end mill, a contour for a ball end mill or a V-bit and a drilling for a
/// drill. Nothing else of a step is asked: whether the tool fits its shapes, its
/// rows, how far the machine travels along the bar. `uncutBar`: the lines are of the
/// collet, the housing or the shank against the bar itself, and so where no step
/// before cut it there. An end mill wider than the collet is taken to plunge
/// a whole pass at a time: one whose step goes down a ramp, or in shallower passes,
/// may be refused where the step is not. So may a wide ball end mill or V-bit.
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
    let (low, high) = (Setup::LOWEST.safe_height, Setup::HIGHEST.safe_height);
    if asked.safe_height.is_some_and(|height| !(low..=high).contains(&height)) {
        return Err(format!("The safe height must be from {low} to {high} mm."));
    }
    if asked.pass.is_some_and(|pass| pass <= 0.0) {
        return Err("How deep a pass goes must be greater than 0 mm.".into());
    }
    let angle = Angle::of(asked.angle).ok_or("Internal error: the angle is no number.")?;
    let ask = ReachAsk { tool, stick_out: asked.stick_out, angle, safe_height: asked.safe_height, pass: asked.pass };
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
