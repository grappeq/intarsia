//! What the page asks of a thread on the bar before it is built: the pegs of a part, and what a step
//! comes to as it stands. Worked out in `inlay_core::build::pegs` and `inlay_core::build::facts`; this
//! only says it in JSON. The threads drawn on a part are said with its grooves
//! ([`crate::grooves::model_grooves`]).

use inlay_core::build::{facts, pegs};
use inlay_core::project::Project;
use wasm_bindgen::prelude::*;

use crate::{to_json, triangles_of};

/// The pegs of the project's part `model` that a thread by its numbers may go on, `triangles` as
/// `modelGrooves` takes them: `{ pegs: [{ from, to, across, threads: [{ standard, name, diameter,
/// pitch }] }], of }`. `from` and `to` count from the part's low end, what a step's `task.from` and
/// `task.to` hold, and `across` is how thick it is. `threads` has of each table (`standard`:
/// "metricCoarse", "metricFine", "unc", "unf", in that order) the thread the peg may be for, and nothing of
/// a table that has none. `of` has for each triangle the peg it is of, counted from 1, or 0 for none.
/// Lengths are mm. A part the step would refuse is refused in the step's words.
#[wasm_bindgen(js_name = modelPegs)]
pub fn model_pegs(triangles: &[f32], project_json: &str, model: u32) -> Result<String, JsError> {
    pegs_of(triangles, project_json, model).map_err(|e| JsError::new(&e))
}

/// [`model_pegs`], its error in words.
fn pegs_of(triangles: &[f32], project_json: &str, model: u32) -> Result<String, String> {
    Ok(to_json(&pegs::pegs(&project_of(project_json)?, model, &triangles_of(triangles))?))
}

/// What the thread on the bar of the project's step `step_id` comes to as it stands, `triangles` being
/// those of its part: `{ numbers: { pitch, starts, lead, hand, root, pitchDiameter, wideAtRoot,
/// wideAtSkin }, peg: { from, to, across }, v: { root, down: [from, to], whole: [from, to] }, passes,
/// depths, why: [...], warnings: [...] }`. The step need not be whole: what is not known yet is null, and `why` says
/// what for, in the step's words.
///
/// - `numbers`: as it is cut, the fit and "Thinner by" in them. `root` and `pitchDiameter` are across,
///   `wideAtRoot` and `wideAtSkin` the groove along the bar at the root and at the peg's skin.
/// - `peg`: from where to where it is asked for, or the crests of a drawn one go.
/// - `v`: `root` how thick the bar is left under the V's tip, more than the numbers' with a wide tip;
///   `down` the first and the last place of its middle at which it is down there, and `whole` from
///   where to where the thread is whole.
/// - `passes` for each groove, and in how many `depths` the first of them goes down.
///
/// Places count from the part's low end, lengths are mm. Fails for data that is no project and a step
/// that is no thread on the bar.
#[wasm_bindgen(js_name = barThreadFacts)]
pub fn bar_thread_facts(triangles: &[f32], project_json: &str, step_id: &str) -> Result<String, JsError> {
    facts_of(triangles, project_json, step_id).map_err(|e| JsError::new(&e))
}

/// [`bar_thread_facts`], its error in words.
fn facts_of(triangles: &[f32], project_json: &str, step_id: &str) -> Result<String, String> {
    Ok(to_json(&facts::facts(&project_of(project_json)?, step_id, &triangles_of(triangles))?))
}

fn project_of(json: &str) -> Result<Project, String> {
    serde_json::from_str(json).map_err(|e| format!("Internal error: bad project data ({e})"))
}

#[cfg(test)]
mod tests {
    use serde_json::{json, Value};

    use super::*;

    /// A part 20 long: a chamfer, a peg of 6 from 1 to 14 and a collar of 10. A place every 5 degrees round.
    fn part() -> Vec<f32> {
        let profile = [[0.0, 0.0], [0.0, 2.0], [1.0, 3.0], [14.0, 3.0], [14.0, 5.0], [20.0, 5.0], [20.0, 0.0]];
        let at = |[x, r]: [f32; 2], k: usize| {
            let (sin, cos) = ((k % 72) as f32 * 5.0).to_radians().sin_cos();
            [x, r * cos, r * sin]
        };
        let mut out = Vec::new();
        for w in profile.windows(2) {
            for k in 0..72 {
                let [a, b, c, d] = [at(w[0], k), at(w[1], k), at(w[1], k + 1), at(w[0], k + 1)];
                out.extend([a, c, b, a, d, c].concat());
            }
        }
        out
    }

    /// The part in a bar of the 4th axis, and the step "thread" on its peg.
    fn project(task: Value) -> Value {
        let mut project = crate::gate::scene::on_axis();
        let [deep, thick] = [&project["design"]["height"], &project["base"]["thickness"]].map(|v| v.as_f64().unwrap());
        project["design"]["models"] = json!([{
            "id": 4, "fingerprint": "0".repeat(64), "name": "peg", "up": "+z", "turn": 0, "at": [3.0, deep / 2.0 - 5.0], "lift": thick / 2.0 - 5.0, "size": [20.0, 10.0, 10.0]
        }]);
        let mut tool = project["tools"][0].clone();
        for (key, value) in [("id", json!("v")), ("name", json!("V 60")), ("kind", json!("v_bit")), ("diameter", json!(6.0)), ("tipDiameter", json!(0.1)), ("tipAngle", json!(60.0))] {
            tool[key] = value;
        }
        project["tools"].as_array_mut().unwrap().push(tool);
        let mut all = json!({ "type": "bar_thread", "model": 4 });
        all.as_object_mut().unwrap().extend(task.as_object().unwrap().clone());
        project["steps"] = json!([{ "id": "thread", "name": "Thread", "material": "hardwood", "regionIds": [], "task": all }]);
        project
    }

    fn names(value: &Value) -> Vec<String> {
        value.as_object().unwrap().keys().cloned().collect()
    }

    #[test]
    fn the_pegs_of_a_part_are_said_in_json() {
        let (part, project) = (part(), project(json!({})));
        let said: Value = serde_json::from_str(&pegs_of(&part, &project.to_string(), 4).unwrap()).unwrap();
        assert_eq!(names(&said), ["of", "pegs"]);
        let of = said["of"].as_array().unwrap();
        // Two triangles for each place round and each piece of the profile.
        assert_eq!(of.iter().map(|of| of.as_u64().unwrap()).collect::<Vec<_>>(), [0, 0, 1, 0, 2, 0].map(|of| [of; 144]).concat());
        let pegs = said["pegs"].as_array().unwrap();
        assert_eq!(pegs.iter().map(|peg| [&peg["from"], &peg["to"]].map(|v| v.as_f64().unwrap())).collect::<Vec<_>>(), [[1.0, 14.0], [14.0, 20.0]]);
        assert_eq!(names(&pegs[0]), ["across", "from", "threads", "to"]);
        assert!((pegs[0]["across"].as_f64().unwrap() - 6.0).abs() < 1e-5);
        assert_eq!(pegs[0]["threads"][0], json!({ "standard": "metricCoarse", "name": "M6×1", "diameter": 6.0, "pitch": 1.0 }));
        assert_eq!(pegs[0]["threads"].as_array().unwrap().iter().map(|one| one["standard"].as_str().unwrap()).collect::<Vec<_>>(), ["metricCoarse", "metricFine", "unc", "unf"]);
        assert!(pegs_of(&part, &project.to_string(), 5).unwrap_err().starts_with("The part of this step is not in the drawing"));
    }

    #[test]
    fn what_a_step_comes_to_is_said_in_json() {
        let part = part();
        let facts = |task: Value, step: &str| facts_of(&part, &project(task).to_string(), step).map(|said| serde_json::from_str::<Value>(&said).unwrap());
        let said = facts(json!({ "from": 1.0, "to": 14.0, "diameter": 6.0, "pitch": 1.0, "toolId": "v" }), "thread").unwrap();
        assert_eq!(names(&said), ["depths", "numbers", "passes", "peg", "v", "warnings", "why"]);
        assert_eq!(names(&said["numbers"]), ["hand", "lead", "pitch", "pitchDiameter", "root", "starts", "wideAtRoot", "wideAtSkin"]);
        assert_eq!((names(&said["peg"]), names(&said["v"])), (["across", "from", "to"].map(String::from).to_vec(), ["down", "root", "whole"].map(String::from).to_vec()));
        assert_eq!((&said["numbers"]["hand"], &said["numbers"]["starts"], &said["passes"]), (&json!("right"), &json!(1), &json!(2)));
        assert!((said["numbers"]["root"].as_f64().unwrap() - 4.691).abs() < 0.001);
        assert!(said["v"]["whole"][0] == 1.0 && said["v"]["whole"][1].as_f64().unwrap() < 14.0);
        // The bar is square and not turned down.
        assert!(said["depths"].is_null() && said["why"][0].as_str().unwrap().starts_with("The bar still stands "), "{said}");
        let bare = facts(json!({ "diameter": 6.0, "pitch": 1.0 }), "thread").unwrap();
        assert!(bare["peg"].is_null() && bare["v"].is_null() && bare["numbers"]["wideAtSkin"].is_null() && bare["numbers"]["root"].is_number());
        assert!(facts(json!({}), "other").is_err());
    }
}
