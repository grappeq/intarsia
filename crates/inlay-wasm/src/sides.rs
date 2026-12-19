//! Which side of the material each step is cut from, and how the material
//! lies, for the list's headings: worked out in `inlay_core::turn`; this only
//! says it in JSON.

use inlay_core::project::Project;
use wasm_bindgen::prelude::*;

/// Each step of the project's list, in its order, as `StepSide` JSON:
/// `{ stepId, side, sideName, face, stretch, lie, rotation, turn? }`. `side`
/// is the side's number, the turns that count at or above the step plus one
/// (1, 2, 3 after two turns, whichever face is up), `sideName` what the app
/// calls it ("side 2"), `face` the face of the material up as it first lay
/// (`top`, `bottom`), `stretch` how many turns stand at or above the step (0
/// before the first), `lie` how the material lies in words against how it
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
        assert_eq!((at("j1")["face"].as_str(), at("j2")["face"].as_str()), (Some("top"), Some("bottom")));
        // The turn about X is suppressed: it does nothing.
        assert_eq!(at("t-x")["side"], 2);
        assert!(sides("not json").unwrap_err().starts_with("Internal error"));
    }

    /// About Y, about X and about Y again: sides 1 to 4, counted by the
    /// turns, the face first up on sides 1 and 3.
    #[test]
    fn three_turns_make_four_sides() {
        let text = include_str!("../../inlay-core/tests/fixtures/project-v21-turns.json");
        let mut project = inlay_core::project::project_from_file_json(text).unwrap();
        let at_x = project.steps.iter().position(|s| s.id == "t-x").unwrap();
        project.steps[at_x].suppressed = false;
        let mut third = project.steps[1].clone();
        third.id = "t-3".into();
        project.steps.push(third);
        let said: serde_json::Value = serde_json::from_str(&sides(&serde_json::to_string(&project).unwrap()).unwrap()).unwrap();
        let at = |id: &str| said.as_array().unwrap().iter().find(|s| s["stepId"] == id).unwrap().clone();
        for (id, side, face) in [("j1", 1, "top"), ("t-y", 2, "bottom"), ("t-x", 3, "top"), ("t-3", 4, "bottom")] {
            assert_eq!(at(id)["side"], side, "{id}");
            assert_eq!(at(id)["sideName"], format!("side {side}"), "{id}");
            assert_eq!(at(id)["face"], face, "{id}");
        }
    }
}
