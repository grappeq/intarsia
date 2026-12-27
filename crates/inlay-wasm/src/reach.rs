//! How deep a bit reaches along a bar on the 4th axis, for the page's pictures
//! and an agent: worked out in `inlay_core::axis`, by the check a step's file is
//! held to; this only reads what is asked and says it in JSON.

use inlay_core::axis::{as_the_step, at_a_hole, at_a_spot, drilled_on_bar, reach, Angle, HoleOnBar, ReachAsk, Spot};
use inlay_core::project::{Project, Setup, Task};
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
    /// The id of a drilling of the project.
    holes_of: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AskedSpot {
    from: f64,
    to: Option<f64>,
    across: Option<[f64; 2]>,
    depth: f64,
    #[serde(default)]
    through: bool,
}

/// How deep a bit reaches along the project's bar, as `BarReach` JSON, null on
/// the bed and with no drawing: `{ refused, axisDepth, stickOut, least, most,
/// toTheAxis, cuttingLength, stretches, spots }`. All lengths are mm, `X` is along the bar from
/// the first chuck's jaws' tips and of the tool's middle, and depths are below the top of
/// the bar as it lies.
///
/// `ask_json` is `{ tool, stickOut?, angle?, safeHeight?, pass?, spots?, holesOf? }`: `tool` the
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
/// `collet`, `housing`, `cuttingLength`, or
/// `shank`, where that is wider than the bit and only where it begins is typed.
/// `cuttingLength` is how deep the edges let the tool cut from the top of the
/// bar, a V-bit's no more than its cone is high, and null where it is not typed:
/// `cuts` is then `deepest`. A step that cuts deeper than the edges are long is
/// refused, and with no length typed warned. `toTheAxis` is how far the bit must
/// stick out to reach the axis there, and for the whole answer everywhere a tool
/// may go. `least` and `most` are what any file on this bar lets it stick out, each
/// null where nothing sets it: only the bit's own length sets `most`. With that not
/// typed and no `stickOut` asked, `stickOut` is null, and the stretches are of a bit
/// that sticks out as far as each cut needs.
///
/// `refused` is the line where no step is cut on the bar at all, and the one that
/// the bit cannot stick out as far as asked: both, with a space between, where
/// both are so. In the second case `stickOut` and the stretches are those of the
/// nearest it can. `stretches` are empty where the first is so and where no
/// seating of the bit works at all.
///
/// `spots` answers each of the asked `{ from, to?, across?, depth, through? }`, a cut as a
/// shape of a step has it: `{ stickOut, refused, uncutBar }`, how far the bit must
/// stick out for it, null where no tool goes, and the lines a step that makes it
/// is refused in, empty where it is not. They are the bit's as it is, whatever
/// `stickOut` was asked. `across` is from where to where the tool's middle goes
/// across the bar, from the front of the page it is cut on there. Without it the
/// cut is over the bar's middle and the material beside it is taken to be as high
/// as the bar is anywhere, which asks the most: off the middle of a round bar, and
/// at a slant, a step may be cut that is refused so.
///
/// `through`, false where not said: the cut goes right through the bar there, and
/// `depth` is still that of the tool's tip, past the bar's far side. A drill is then
/// not refused for a cut deeper than the bar, and all the rest is asked at that
/// depth. An end mill is never refused for it, and a ball end mill and a V-bit, which
/// do not cut through, always are.
///
/// `holesOf` is the id of a drilling in the list; one that is not there, and a step
/// that is no drilling, is an error in words. The answer then has two more, which it
/// has not without it. `holes` is `[{ shape, from, across, depth, through, stickOut,
/// refused, uncutBar }]`, one for each of the step's shapes, in its order: `shape` the
/// shape's id, `from` and `across` (one number) where the middle of its hole is,
/// `depth` how deep the tip of `tool` goes, a drill's point in it, and `through`, all as
/// the step's file has them, with the tool asked in the place of the step's own; and
/// what the hole asks and is refused in, as of a spot. Two shapes on one centre, one
/// hole in the file, have that hole each, and a shape the build leaves out has none,
/// but where it leaves out all of them.
///
/// A hole that the step's build refuses has its place all the same. What refuses the
/// whole drilling for its depth or its tool (deeper than the bar and not through, a
/// drill's point past it, a tool that drills none, edges or a shank too short) is in
/// `refused` of each hole, and what refuses one hole of a part (its flat floor on the
/// bar's bottom, a tool wider than it) in that one's alone, word for word as the build
/// says it. Nothing more is then said of the hole, and `uncutBar` is false. Where the
/// build refuses a hole before it works out how deep the tip goes, `depth` is what the
/// step asks: the depth typed, else the part's own, else the bar and what the step goes
/// past it, with no drill's point.
///
/// They are asked at the angle the bar is turned to at the step, whatever `angle` was
/// asked, and with the step's own safe height and changed pass where neither is.
/// An end mill's holes have a drilling's lines, not a pocket's. A hole is taken to start at
/// the surface: one whose step starts lower may be cut where it is refused so.
/// `holesRefused` is the lines where no hole has a place to say, `holes` being then
/// empty: the step has no shapes to drill, or is refused as a whole where it stands
/// (shapes of another side of the bar, or of a part that is gone). It is empty
/// otherwise.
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
    let ask = ask_of(&project, &asked.tool, [asked.stick_out, asked.safe_height, asked.pass], asked.angle)?;
    if let Some(id) = &asked.holes_of {
        let step = project.steps.iter().find(|step| step.id == *id).ok_or(format!("There is no step \"{id}\" in this project."))?;
        if !matches!(step.task, Task::Drill { .. }) {
            return Err(format!("\"{}\" is no drilling: only a drilling has holes.", step.name));
        }
    }
    let Some(answer) = reach(&project, &ask) else {
        return Ok(Value::Null);
    };
    let spots = asked.spots.iter().map(|spot| at_a_spot(&project, &ask, Spot { from: spot.from, to: spot.to.unwrap_or(spot.from), across: spot.across, depth: spot.depth, through: spot.through }));
    let spots: Vec<_> = spots.collect();
    let mut said = json!(answer);
    said["spots"] = json!(spots);
    let Some((id, ask)) = asked.holes_of.and_then(|id| as_the_step(&project, &id, &ask).map(|ask| (id, ask))) else {
        return Ok(said);
    };
    let (holes, refused) = match drilled_on_bar(&project, &id, &ask.tool) {
        Some(Err(refused)) => (Vec::new(), refused),
        holes => (holes.and_then(Result::ok).unwrap_or_default(), Vec::new()),
    };
    let holes: Vec<Value> = holes.iter().map(|hole| said_of(hole, at_a_hole(&project, &ask, hole).map(|at| json!(at)))).collect();
    (said["holes"], said["holesRefused"]) = (json!(holes), json!(refused));
    Ok(said)
}

/// What is asked of a bit on the bar of `project`: `tool` its id among the project's or
/// the tool itself; how far it sticks out, the safe height and the pass, each where said;
/// and the angle of the bar.
pub(super) fn ask_of(project: &Project, tool: &Value, [stick_out, safe_height, pass]: [Option<f64>; 3], angle: f64) -> Result<ReachAsk, String> {
    let tool = match tool {
        Value::String(id) => project.tools.iter().find(|tool| tool.id == *id).cloned().ok_or(format!("There is no tool \"{id}\" in this project."))?,
        tool => serde_json::from_value::<Tool>(tool.clone()).map_err(|e| format!("Internal error: bad tool ({e})"))?,
    };
    tool.validate().map_err(|e| format!("tool \"{}\": {e}", tool.name))?;
    if stick_out.is_some_and(|out| out <= 0.0) {
        return Err("How far the bit sticks out must be greater than 0 mm.".into());
    }
    let (low, high) = (Setup::LOWEST.safe_height, Setup::HIGHEST.safe_height);
    if safe_height.is_some_and(|height| !(low..=high).contains(&height)) {
        return Err(format!("The safe height must be from {low} to {high} mm."));
    }
    if pass.is_some_and(|pass| pass <= 0.0) {
        return Err("How deep a pass goes must be greater than 0 mm.".into());
    }
    let angle = Angle::of(angle).ok_or("Internal error: the angle is no number.")?;
    Ok(ReachAsk { tool, stick_out, angle, safe_height, pass })
}

/// A hole and what it asks, in one, its lengths to the thousandth.
fn said_of(hole: &HoleOnBar, at: Option<Value>) -> Value {
    let thousandth = |value: f64| (value * 1000.0).round() / 1000.0;
    let mut said = at.unwrap_or_else(|| json!({}));
    let spot = hole.spot;
    (said["shape"], said["through"]) = (json!(hole.shape), json!(spot.through));
    (said["from"], said["depth"]) = (json!(thousandth(spot.from)), json!(thousandth(spot.depth)));
    said["across"] = json!(spot.across.map(|[y, _]| thousandth(y)));
    said
}

#[cfg(test)]
mod tests;
