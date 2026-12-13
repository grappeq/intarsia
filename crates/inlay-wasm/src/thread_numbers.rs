//! What the thread step's panel shows of a thread before anything is built:
//! a thread's bores, and, for a thread mill, the
//! circle its centre runs on and the passes round it. All of it is worked out
//! in `inlay_core::threads`; this only says it in JSON, as `web/src/core/types.ts`
//! has it.

use inlay_core::threads::{self, CircleError, Cutter, Thread};
use serde::Deserialize;
use serde_json::{json, Value};
use wasm_bindgen::prelude::*;

/// The smallest circle a pass runs on, mm: as the step's builder has it.
const SMALLEST_CIRCLE: f64 = 0.02;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Input {
    diameter: f64,
    pitch: f64,
    #[serde(default)]
    looser: f64,
    /// The drilled hole's width; none for the thread's usual drill.
    #[serde(default)]
    hole: Option<f64>,
    /// Passes in the radius, the step's or the row's, as the panel has them.
    #[serde(default = "two")]
    passes: u32,
    #[serde(default)]
    spring: bool,
    #[serde(default)]
    cutter: Option<Tool>,
}

fn two() -> u32 {
    2
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Tool {
    diameter: f64,
    #[serde(default)]
    tip_flat: Option<f64>,
    /// The thread the tool was sold for.
    #[serde(default)]
    thread_diameter: Option<f64>,
    /// The row's feed, at the tool's centre.
    #[serde(default)]
    feed: Option<f64>,
}

/// A thread's numbers, and the passes of a thread mill in it. The input is
/// `{ diameter, pitch, looser?, hole?, passes?, spring?, cutter?: { diameter,
/// tipFlat?, threadDiameter?, feed? } }`. The answer is `{ thread: { name,
/// fromTable, minor, largest, depth, drill, rootFlat }, hole, cutter }`, where
/// `cutter` is nothing without a tool, `{ error: "toothTooFlat", finest }` or
/// `{ error: "tooWide" }` when no circle can be run, else `{ circle, teethFeed,
/// passes: [{ radius, reach, feed, again }] }`.
#[wasm_bindgen(js_name = threadNumbers)]
pub fn thread_numbers(input_json: &str) -> Result<String, JsError> {
    let input: Input = serde_json::from_str(input_json)
        .map_err(|e| JsError::new(&format!("Internal error: bad thread data ({e})")))?;
    let thread = Thread::new(input.diameter, input.pitch);
    let hole = input.hole.unwrap_or_else(|| thread.usual_drill());
    let cutter = input.cutter.as_ref().map(|tool| {
        let circle = threads::circle(
            thread,
            input.looser,
            Cutter {
                diameter: tool.diameter,
                tip_flat: tool.tip_flat,
            },
        );
        match circle {
            Err(CircleError::ToothTooFlat { finest, .. }) => {
                json!({ "error": "toothTooFlat", "finest": finest })
            }
            Err(CircleError::CutterTooWide { .. }) => json!({ "error": "tooWide" }),
            Ok(circle) if circle.radius < SMALLEST_CIRCLE => json!({ "error": "tooWide" }),
            Ok(circle) => {
                let count = input.passes.clamp(1, 10);
                let mut radii: Vec<f64> =
                    threads::pass_radii(hole, tool.diameter, circle.radius, count)
                        .into_iter()
                        .map(|r| r.max(SMALLEST_CIRCLE).min(circle.radius))
                        .collect();
                let first_again = radii.len();
                if input.spring {
                    radii.push(circle.radius);
                }
                // The row's feed is the centre's for the thread the tool is sold for.
                let sold = tool
                    .thread_diameter
                    .filter(|sold| *sold > tool.diameter + 1e-9)
                    .unwrap_or(thread.diameter);
                let teeth = tool
                    .feed
                    .map(|feed| threads::teeth_feed(feed, sold, tool.diameter));
                let passes: Vec<Value> = radii
                    .iter()
                    .enumerate()
                    .map(|(i, radius)| {
                        json!({
                            "radius": radius,
                            "reach": radius + tool.diameter / 2.0,
                            "feed": teeth.map(|t| threads::centre_feed(t, *radius, tool.diameter)),
                            "again": i >= first_again,
                        })
                    })
                    .collect();
                json!({
                    "circle": {
                        "radius": circle.radius,
                        "before": circle.before,
                        "reach": circle.reach,
                        "loss": circle.loss,
                        "takenBack": circle.taken_back,
                        "leftAcross": circle.left_across,
                        "leftAlong": circle.left_along,
                        "warns": circle.warns,
                    },
                    "teethFeed": teeth,
                    "passes": passes,
                })
            }
        }
    });
    Ok(json!({
        "thread": {
            "name": thread.name(),
            "fromTable": thread.line().is_some(),
            "minor": thread.minor(),
            "largest": thread.largest_bore(),
            "depth": thread.depth(),
            "drill": thread.usual_drill(),
            "rootFlat": thread.root_flat(),
        },
        "hole": hole,
        "cutter": cutter,
    })
    .to_string())
}
