//! What the thread step's panel shows of a thread before anything is built:
//! a thread's bores, and, for a thread mill, the
//! circle its centre runs on and the passes round it. All of it is worked out
//! in `inlay_core::threads`; this only says it in JSON, as `web/src/core/types.ts`
//! has it.

use inlay_core::threads::{self, CircleError, Cutter, HoleFit, Thread};
use serde::Deserialize;
use serde_json::{json, Value};
use wasm_bindgen::prelude::*;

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
    /// Passes in the radius, the step's or the row's, as the panel has them;
    /// none for the builder's default.
    #[serde(default)]
    passes: Option<u32>,
    /// The last pass run again: as a new step has it where not given.
    #[serde(default = "yes")]
    spring: bool,
    #[serde(default)]
    cutter: Option<Tool>,
}

fn yes() -> bool {
    true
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
/// fit, passes: [{ radius, reach, feed, again, cut }] }`. `fit` is "fits",
/// "tooNarrow" (the hole is no wider than the cutter) or "nothingLeft" (the
/// hole leaves nothing of the thread), which the step's build refuses;
/// `cut` is how far a pass cuts into the wall, which the build refuses
/// beyond half the cutter's width. The passes and their feeds are the ones
/// the build writes ([`threads::passes`]).
#[wasm_bindgen(js_name = threadNumbers)]
pub fn thread_numbers(input_json: &str) -> Result<String, JsError> {
    numbers(input_json).map_err(|e| JsError::new(&e))
}

/// [`thread_numbers`], its error in words.
pub(crate) fn numbers(input_json: &str) -> Result<String, String> {
    let input: Input = serde_json::from_str(input_json)
        .map_err(|e| format!("Internal error: bad thread data ({e})"))?;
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
            Ok(circle) if circle.radius < threads::SMALLEST_CIRCLE => json!({ "error": "tooWide" }),
            Ok(circle) => {
                // The row's feed is the centre's for the thread the tool is sold for.
                let sold = threads::sold_for(tool.thread_diameter, tool.diameter, thread);
                let teeth = tool
                    .feed
                    .map(|feed| threads::teeth_feed(feed, sold, tool.diameter));
                let all = threads::passes(
                    hole,
                    tool.diameter,
                    circle.radius,
                    input.passes,
                    input.spring,
                    teeth.unwrap_or(0.0),
                );
                let passes: Vec<Value> = all
                    .iter()
                    .map(|pass| {
                        json!({
                            "radius": pass.radius,
                            "reach": pass.radius + tool.diameter / 2.0,
                            "feed": teeth.map(|_| pass.feed),
                            "again": pass.again,
                            "cut": pass.cut,
                        })
                    })
                    .collect();
                let fit = match threads::hole_fit(thread, hole, tool.diameter, circle.radius) {
                    HoleFit::Fits => "fits",
                    HoleFit::TooNarrow => "tooNarrow",
                    HoleFit::NothingLeft => "nothingLeft",
                };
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
                    "fit": fit,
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

#[cfg(test)]
mod tests {
    use super::*;
    use inlay_core::build::{build, Part};
    use inlay_core::project::{project_from_file_json, Project, Task};
    use inlay_core::toolpath::Move;
    use inlay_core::tools::{Material, Tool};

    fn starter(name: &str) -> Tool {
        inlay_core::starter::library()
            .tools
            .into_iter()
            .find(|t| t.name == name)
            .unwrap()
    }

    /// The threads fixture in brass, its blind thread step cut with `tool`
    /// for this thread in the hole the tool was sold for, `passes` passes.
    fn threaded(tool: &Tool, diameter: f64, pitch: f64, passes: u32, spring: bool) -> Project {
        let text = include_str!("../../inlay-core/tests/fixtures/project-v20-threads.json");
        let mut p = project_from_file_json(text).unwrap();
        p.base.material = Material::new("brass");
        p.tools.push(Tool {
            id: "t-starter".into(),
            ..tool.clone()
        });
        let step = p.steps.iter_mut().find(|s| s.id == "m-thread-blind").unwrap();
        step.material = Material::new("brass");
        step.task = Task::Thread {
            diameter,
            pitch,
            hand: inlay_core::project::Hand::Right,
            depth: Some(4.0),
            start_depth: 0.0,
            hole: tool.drill_diameter,
            holes_there: true,
            passes: Some(passes),
            spring,
            looser: 0.0,
            tool_id: Some("t-starter".into()),
        };
        p
    }

    /// The radius and feed of each pass the build writes, in order: the
    /// first arc of each run of arcs round one centre.
    fn written(p: &Project) -> Vec<(f64, f64)> {
        let built = build(p, "m-thread-blind", Part::Pocket).unwrap_or_else(|e| panic!("{e:?}"));
        let mut out = Vec::new();
        let mut in_helix = false;
        for m in &built.program.moves {
            match m {
                Move::Arc { to, center, feed, .. } => {
                    if !in_helix {
                        out.push(((to[0] - center[0]).hypot(to[1] - center[1]), *feed));
                    }
                    in_helix = true;
                }
                _ => in_helix = false,
            }
        }
        out
    }

    fn asked(tool: &Tool, diameter: f64, pitch: f64, passes: u32, spring: bool) -> Value {
        let row = tool.cutting.iter().find(|r| r.material == Material::new("brass")).unwrap();
        let input = json!({
            "diameter": diameter,
            "pitch": pitch,
            "hole": tool.drill_diameter,
            "passes": passes,
            "spring": spring,
            "cutter": {
                "diameter": tool.diameter,
                "tipFlat": tool.tip_flat,
                "threadDiameter": tool.thread_diameter,
                "feed": row.feed,
            },
        });
        serde_json::from_str(&numbers(&input.to_string()).unwrap()).unwrap()
    }

    /// The panel's passes are the build's: for the M3 and M4 bits of the
    /// starter set, in one pass and in three with the last run again, the
    /// radius and the feed of every pass the panel shows are those the
    /// file is written with. The leading arc of a pass runs on half its
    /// radius, so the circle is compared with the arc after it's centre.
    #[test]
    fn the_panels_passes_are_the_ones_the_build_writes() {
        for (name, diameter, pitch) in [("M3×0.5 Thread Mill 9 reach", 3.0, 0.5), ("M4×0.7 Thread Mill 12 reach", 4.0, 0.7)] {
            let tool = starter(name);
            for (passes, spring) in [(1, false), (3, true)] {
                let answer = asked(&tool, diameter, pitch, passes, spring);
                let cutter = &answer["cutter"];
                assert_eq!(cutter["fit"], "fits", "{name}: {answer}");
                let shown: Vec<(f64, f64)> = cutter["passes"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| (p["radius"].as_f64().unwrap(), p["feed"].as_f64().unwrap()))
                    .collect();
                assert_eq!(shown.len(), passes as usize + usize::from(spring), "{name}");
                let file = written(&threaded(&tool, diameter, pitch, passes, spring));
                assert_eq!(file.len(), shown.len(), "{name}: {file:?} {shown:?}");
                for ((radius, feed), (r, f)) in shown.iter().zip(&file) {
                    // The lead in is half a circle on half the radius.
                    assert!((radius / 2.0 - r).abs() < 2e-3, "{name}: {radius} {r}");
                    assert!((feed - f).abs() < 1e-9, "{name}: {feed} {f}");
                }
            }
        }
    }

    /// A hole no wider than the cutter, and one as wide as the thread, are
    /// said as the build refuses them, and a pass that cuts deep is said by
    /// how deep it cuts. With nothing said of the passes, two are taken, and
    /// the last run again, as a new step has it.
    #[test]
    fn the_panel_says_what_the_build_refuses_of_the_hole() {
        let fit = |hole: f64| {
            let input = json!({ "diameter": 4.0, "pitch": 0.7, "hole": hole, "cutter": { "diameter": 3.15 } });
            let answer: Value = serde_json::from_str(&numbers(&input.to_string()).unwrap()).unwrap();
            answer["cutter"]["fit"].as_str().unwrap().to_string()
        };
        assert_eq!(fit(3.1), "tooNarrow");
        assert_eq!(fit(3.3), "fits");
        assert_eq!(fit(4.0), "nothingLeft");
        let input = json!({ "diameter": 8.0, "pitch": 1.25, "hole": 3.0, "cutter": { "diameter": 2.0 } });
        let answer: Value = serde_json::from_str(&numbers(&input.to_string()).unwrap()).unwrap();
        let passes = answer["cutter"]["passes"].as_array().unwrap();
        assert_eq!(passes.len(), 3, "{answer}");
        assert!(passes[2]["again"].as_bool().unwrap());
        assert!(passes[0]["cut"].as_f64().unwrap() > 1.0, "{answer}");
    }
}
