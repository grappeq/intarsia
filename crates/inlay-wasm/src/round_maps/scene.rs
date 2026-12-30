//! A bar 14 across with a small turned part in it, and a list that turns it, cuts a flat
//! at a slant and parts it off: as the page has it.

use std::f64::consts::TAU;

use serde_json::{json, Value};

use crate::{build_part_keep_of, model_map_of, model_maps_lacking_of};

/// The part's profile: places along the bar from its low end, and radii.
const PROFILE: [[f64; 2]; 5] = [[0.0, 5.0], [5.0, 5.0], [5.0, 4.0], [9.0, 4.0], [12.0, 3.0]];
/// How far along the bar its low end is.
pub(crate) const LOW: f64 = 16.0;

/// The part as the page sends it, nine numbers to a triangle, its axis at Y and Z 0.
pub(crate) fn part() -> Vec<f32> {
    let round = 60;
    let at = |[x, r]: [f64; 2], j: usize| {
        let (s, c) = (TAU * (j % round) as f64 / round as f64).sin_cos();
        [x as f32, (r * c) as f32, (r * s) as f32]
    };
    let mut out: Vec<[f32; 3]> = Vec::new();
    for j in 0..round {
        for pair in PROFILE.windows(2) {
            let [a, b, c, d] = [at(pair[0], j), at(pair[1], j), at(pair[1], j + 1), at(pair[0], j + 1)];
            out.extend([a, b, c, a, c, d]);
        }
        for end in [PROFILE[0], PROFILE[4]] {
            out.extend([[end[0] as f32, 0.0, 0.0], at(end, j), at(end, j + 1)]);
        }
    }
    out.into_iter().flatten().collect()
}

pub(crate) fn step(id: &str, task: Value) -> Value {
    json!({ "id": id, "name": id, "material": "hardwood", "regionIds": [], "task": task })
}

/// The profile, "round", and the parting off, "off".
pub(crate) fn lathe() -> Value {
    step("round", json!({ "type": "lathe", "model": 1, "clearingToolIds": ["t-endmill"], "allowance": 0.2, "ridge": 0.05 }))
}

pub(crate) fn part_off() -> Value {
    step("off", json!({ "type": "part_off", "model": 1, "neck": 2.0, "toolId": "t-endmill" }))
}

/// The parting off of its far end, "far".
pub(crate) fn far_off() -> Value {
    step("far", json!({ "type": "part_off", "model": 1, "neck": 2.0, "end": "far", "toolId": "t-endmill" }))
}

/// The bar with the part in it and `steps`.
pub(crate) fn turned(steps: Vec<Value>) -> Value {
    let text = include_str!("../../../inlay-core/tests/fixtures/project-v31-turning.json");
    let mut project = serde_json::to_value(inlay_core::project::project_from_file_json(text).unwrap()).unwrap();
    project["steps"] = json!(steps);
    project["base"]["thickness"] = json!(14.0);
    let design = &mut project["design"];
    (design["width"], design["height"], design["regions"]) = (json!(34.0), json!(14.0), json!([]));
    let model = &mut design["models"][0];
    (model["at"], model["lift"], model["size"]) = (json!([LOW, 2.0]), json!(2.0), json!([12.0, 10.0, 10.0]));
    project
}

/// The profile, a flat faced with the bar locked at a slant, and the parting off.
pub(crate) fn whole_list() -> Value {
    let to = |id: &str, angle: f64| step(id, json!({ "type": "turn", "to": angle }));
    let flat = step("flat", json!({ "type": "facing", "depth": 0.5, "toolId": "t-endmill" }));
    turned(vec![lathe(), to("t", 28.6), flat, part_off()])
}

/// Hands the core the part as the page does before a build: for the steps, and for the
/// check where the core says it lacks it.
pub(crate) fn hand_over(project: &Value) {
    let placed = project["design"]["models"][0].to_string();
    build_part_keep_of(&part(), &placed).unwrap();
    let text = project.to_string();
    if model_maps_lacking_of(&text).unwrap() != "[]" {
        model_map_of(&part(), &placed, &text).unwrap();
    }
}
