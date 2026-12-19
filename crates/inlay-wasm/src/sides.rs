//! Which side of the material each step is cut from, and how the material
//! lies, for the list's headings: worked out in `inlay_core::turn`; this only
//! says it in JSON.

use inlay_core::project::Project;
use wasm_bindgen::prelude::*;

/// Each step of the project's list, in its order, as `StepSide` JSON:
/// `{ stepId, side, sideName, stretch, lie, rotation, turn? }`. `side` is 1
/// for the face first up and 2 for its opposite, `sideName` what the app
/// calls it ("side 2"), `stretch` how many turns stand at or above the step
/// (0 before the first), `lie` how the material lies in words against how it
/// first lay (null for the first lie), `rotation` the rotation of the first
/// lie into this one, row by row, and `turn`, of a turn alone, the turn in
/// words. A turn's side and lie are those once it is done.
#[wasm_bindgen(js_name = stepSides)]
pub fn step_sides(project_json: &str) -> Result<String, JsError> {
    sides(project_json).map_err(|e| JsError::new(&e))
}

/// [`step_sides`], its error in words.
pub(crate) fn sides(project_json: &str) -> Result<String, String> {
    let project: Project =
        serde_json::from_str(project_json).map_err(|e| format!("Internal error: bad project data ({e})"))?;
    Ok(serde_json::to_string(&inlay_core::turn::step_sides(&project)).expect("sides always serialize"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_step_says_the_side_it_is_cut_from() {
        let text = include_str!("../../inlay-core/tests/fixtures/project-v21-turns.json");
        let project = inlay_core::project::project_from_file_json(text).unwrap();
        let said: serde_json::Value = serde_json::from_str(&sides(&serde_json::to_string(&project).unwrap()).unwrap()).unwrap();
        let list = said.as_array().unwrap();
        assert_eq!(list.len(), project.steps.len());
        let at = |id: &str| list.iter().find(|s| s["stepId"] == id).unwrap().clone();
        assert_eq!(at("j1")["side"], 1);
        assert_eq!(at("j1")["lie"], serde_json::Value::Null);
        assert_eq!(at("t-y")["sideName"], "side 2");
        assert_eq!(at("t-y")["turn"], "turned over about Y");
        assert_eq!(at("j2")["side"], 2);
        assert_eq!(at("j2")["stretch"], 1);
        assert_eq!(at("j2")["lie"], "turned over about Y: the left edge is now on the right");
        // The turn about X is suppressed: it does nothing.
        assert_eq!(at("t-x")["side"], 2);
        assert!(sides("not json").unwrap_err().starts_with("Internal error"));
    }
}
