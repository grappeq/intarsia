//! Which side of the material each step is cut from, and how the material
//! lies, for the list's headings: worked out in `inlay_core::turn`; this only
//! says it in JSON.

use inlay_core::axis::StepAngle;
use inlay_core::project::Project;
use inlay_core::turn::StepSide;
use wasm_bindgen::prelude::*;

/// Each step of the project's list, in its order, as `StepSide` JSON:
/// `{ stepId, side, sideName, face, up, front, stretch, lie, rotation, size,
/// turn?, moves?, ends? }`.
/// `side` is the side's number, the turns that count at or above the step
/// plus one (1, 2, 3 after two turns, whichever face is up; a spin on the
/// bed counts), `sideName` what the app calls it ("side 2"), `face` the face
/// of the material up, as it first lay (`top`, `bottom`, `front`, `back`,
/// `left`, `right`), `up` the same and `front` the face at the front, as it
/// first lay, `stretch` how many turns stand at or above the step (0
/// before the first), `lie` how the material lies in words against how it
/// first lay (null for the first lie), `rotation` the rotation of the first
/// lie into this one, row by row (a direction `v` of the material as it
/// first lay is `rotation · v` now), `size` how large the material is as it
/// lies, `[width, depth, thickness]` mm (stood on an edge, as thick as it
/// was wide or deep), and of a turn alone: `turn` the turn in words, which
/// say which edge comes up or where an edge goes; `moves` its fewest moves
/// in order, `[{ about, angle, words }]`, as the file writes them (`about`
/// `x`, `y` or `z`, `angle` 90, 180 or 270) and in the operator's words,
/// naming the faces as the material first lay ("Tip it away: the front edge
/// comes up."), empty for a turn of no change; `ends` where the material
/// ends up ("Up: the front edge. At the front: the face first
/// underneath."), after "The material lies as it lay." for a turn of no
/// change. A turn's side, face, lie and size are those once it is done.
///
/// Where a bar on the 4th axis lies at a slant, any angle but 0, 90, 180 and
/// 270, no face is up: `face`, `up` and `front` are null, the numbers of
/// `rotation` are not whole, `size` is as wide and as thick as the bar is
/// seen, `lie` says the angle and the two faces nearest, and a turn to it or
/// from it has no `moves`.
///
/// On the 4th axis alone, three more, left out on the bed: `angle`, the
/// angle the bar is at as the step is cut, degrees from how it first lay, 0
/// up to 360 (of a turn, once it is done; a suppressed turn leaves it);
/// `turnsOnAxis`, true for a turn on the axis, which the machine makes
/// inside a file: it is not done by hand and cuts nothing; and of such a
/// turn `turnsTo`, the angle it turns to, suppressed or not.
#[wasm_bindgen(js_name = stepSides)]
pub fn step_sides(project_json: &str) -> Result<String, JsError> {
    sides(project_json).map_err(|e| JsError::new(&e))
}

/// [`step_sides`], its error in words.
pub(crate) fn sides(project_json: &str) -> Result<String, String> {
    let project: Project =
        serde_json::from_str(project_json).map_err(|e| format!("Internal error: bad project data ({e})"))?;
    Ok(serde_json::to_string(&sides_of(&project)).expect("sides always serialize"))
}

/// A step's side, and on the 4th axis its angle, as one object.
#[derive(serde::Serialize)]
pub(crate) struct SideOfStep {
    #[serde(flatten)]
    pub(crate) side: StepSide,
    #[serde(flatten)]
    angle: Option<StepAngle>,
}

/// Each step's, in the order of the list.
pub(crate) fn sides_of(project: &Project) -> Vec<SideOfStep> {
    let angles = inlay_core::axis::step_angles(project);
    inlay_core::turn::step_sides(project)
        .into_iter()
        .enumerate()
        .map(|(at, side)| SideOfStep { side, angle: angles.as_ref().and_then(|angles| angles.get(at).copied()) })
        .collect()
}

/// Each step of the project's list, in its order, as `FoundAgain` JSON:
/// how the origin of its side is found again, for the side's heading.
/// `{ stepId, by, sizeError?: { x, y }, words, locator?, refused? }`: `by`
/// is `corner` (the stock's own point, against the L-bracket, and side 1),
/// `locator` (the centre of a locator hole, with the probe), `pins`, or
/// `nothing` (the turn above names a locator hole the side's files cannot
/// be measured from: they are refused; or the step is refused as the
/// material lies); `sizeError.x` and `.y` how much of an error in the
/// stock's width and depth moves the side, `all`, `half` or `none`, left
/// out with `nothing` and on the corner after a quarter turn, where it is
/// not worked out and `words` says so; `words` one short line; `locator`, on a
/// locator hole, `{ hole, at, diameter, second?, secondAt? }`: the hole's
/// shape, its centre from the left and front edges of the stock as it lies,
/// mm, its diameter, and the second hole's shape and where it lies from the
/// first in X and Y; `refused`, with `nothing` alone, why, as the files are
/// refused, a sentence each.
#[wasm_bindgen(js_name = foundAgain)]
pub fn found_again(project_json: &str) -> Result<String, JsError> {
    found(project_json).map_err(|e| JsError::new(&e))
}

/// [`found_again`], its error in words.
pub(crate) fn found(project_json: &str) -> Result<String, String> {
    let project: Project =
        serde_json::from_str(project_json).map_err(|e| format!("Internal error: bad project data ({e})"))?;
    Ok(serde_json::to_string(&inlay_core::locate::found_again(&project)).expect("found again always serializes"))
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

    /// Stood on its front edge and then spun a quarter round on the bed:
    /// each step says the face up, the size of the material as it lies, the
    /// rotation and the turn in words.
    #[test]
    fn each_step_says_the_lie_of_a_quarter_turn() {
        let text = include_str!("../../inlay-core/tests/fixtures/project-v21-turns.json");
        let mut project = serde_json::to_value(inlay_core::project::project_from_file_json(text).unwrap()).unwrap();
        let turn = |id: &str, about: &str, angle: u16| serde_json::json!({"id": id, "name": id, "material": "hardwood", "regionIds": [], "task": {"type": "turn", "about": about, "angle": angle}});
        project["steps"] = serde_json::json!([turn("up", "x", 270), turn("spin", "z", 90)]);
        let (w, h, t) = (project["design"]["width"].as_f64().unwrap(), project["design"]["height"].as_f64().unwrap(), project["base"]["thickness"].as_f64().unwrap());
        let said: serde_json::Value = serde_json::from_str(&sides(&project.to_string()).unwrap()).unwrap();
        let up = &said[0];
        assert_eq!(up["face"], "front");
        assert_eq!(up["side"], 2);
        assert_eq!(up["size"], serde_json::json!([w, t, h]));
        assert_eq!(up["rotation"], serde_json::json!([[1, 0, 0], [0, 0, 1], [0, -1, 0]]));
        assert_eq!(up["turn"], "turned a quarter about X: the edge at the front comes up");
        assert_eq!(up["lie"], "stood on an edge: the front edge up, the face first underneath now at the front");
        let spin = &said[1];
        assert_eq!(spin["face"], "front");
        assert_eq!(spin["side"], 3);
        assert_eq!(spin["size"], serde_json::json!([t, w, h]));
        assert_eq!(spin["turn"], "spun a quarter on the bed: the edge on the right goes to the back");
        assert_eq!((spin["up"].as_str(), spin["front"].as_str()), (Some("front"), Some("left")));
        assert_eq!(spin["moves"], serde_json::json!([{ "about": "z", "angle": 90, "words": "Spin it a quarter left: the left edge comes to the front." }]));
    }

    /// At a slant no face is up, and the page is told so: the stock is seen
    /// from none there, and back at a quarter angle from the face up and the
    /// one underneath.
    #[test]
    fn a_step_at_a_slant_has_no_face_up() {
        let text = include_str!("../../inlay-core/tests/fixtures/project-v21-turns.json");
        let mut project = serde_json::to_value(inlay_core::project::project_from_file_json(text).unwrap()).unwrap();
        let turn = |id: &str, to: f64| serde_json::json!({"id": id, "name": id, "material": "hardwood", "regionIds": [], "task": {"type": "turn", "to": to}});
        project["base"]["held"] = "axis".into();
        project["steps"] = serde_json::json!([turn("q", 180.0), turn("s", 30.0), turn("b", 180.0)]);
        let said: serde_json::Value = serde_json::from_str(&sides(&project.to_string()).unwrap()).unwrap();
        for key in ["face", "up", "front"] {
            assert!(said[1][key].is_null() && said[1].get(key).is_some() && said[0][key].is_string(), "{key}: {said}");
        }
        assert_eq!((said[1]["angle"].as_f64(), said[1]["turnsTo"].as_f64()), (Some(30.0), Some(30.0)));
        assert_eq!(said[1]["lie"], "turned to 30°, between the face first up and the back face");
        assert!((said[1]["rotation"][2][1].as_f64().unwrap() - 0.5).abs() < 1e-12);
        assert_eq!(said[0]["rotation"].to_string(), "[[1,0,0],[0,-1,0],[0,0,-1]]");
        let project: Project = serde_json::from_value(project).unwrap();
        let ran = crate::StockTimeline::of(inlay_core::timeline::timeline(&project).unwrap(), &project);
        assert!(ran.seen_from(1, "bottom").is_some());
        assert!(ran.seen_from(2, "bottom").is_none() && ran.seen_from(2, "top").is_none());
        for (face, from) in [("bottom", "above"), ("top", "below")] {
            let seen: serde_json::Value = serde_json::from_str(&ran.seen_from(3, face).unwrap()).unwrap();
            assert_eq!((seen["face"].as_str(), seen["from"].as_str()), (Some(face), Some(from)));
        }
        assert!(["front", "back", "left"].iter().all(|face| ran.seen_from(3, face).is_none()));
    }

    /// One turn step of two moves, as the file writes it: its moves in words
    /// and where the material ends up.
    #[test]
    fn a_turn_of_two_moves_says_each_and_where_the_material_ends_up() {
        let text = include_str!("../../inlay-core/tests/fixtures/project-v21-turns.json");
        let mut project = serde_json::to_value(inlay_core::project::project_from_file_json(text).unwrap()).unwrap();
        let moves = serde_json::json!([{ "about": "x", "angle": 270 }, { "about": "z", "angle": 90 }]);
        project["steps"] = serde_json::json!([{"id": "t", "name": "t", "material": "hardwood", "regionIds": [], "task": {"type": "turn", "moves": moves}}]);
        let said: serde_json::Value = serde_json::from_str(&sides(&project.to_string()).unwrap()).unwrap();
        let t = &said[0];
        assert_eq!(t["side"], 2);
        assert_eq!((t["up"].as_str(), t["front"].as_str()), (Some("front"), Some("left")));
        assert_eq!(
            t["moves"],
            serde_json::json!([
                { "about": "x", "angle": 270, "words": "Tip it away: the front edge comes up." },
                { "about": "z", "angle": 90, "words": "Spin it a quarter left: the left edge comes to the front." },
            ])
        );
        assert_eq!(t["ends"], "Up: the front edge. At the front: the left edge.");
    }

    #[test]
    fn each_step_says_how_its_origin_is_found_again() {
        let text = include_str!("../../inlay-core/tests/fixtures/project-v22-locate.json");
        let project = inlay_core::project::project_from_file_json(text).unwrap();
        let said: serde_json::Value = serde_json::from_str(&found(&serde_json::to_string(&project).unwrap()).unwrap()).unwrap();
        let list = said.as_array().unwrap();
        assert_eq!(list.len(), project.steps.len());
        let at = |id: &str| list.iter().find(|s| s["stepId"] == id).unwrap().clone();
        assert_eq!(at("a")["by"], "corner");
        assert_eq!(at("a")["sizeError"], serde_json::json!({ "x": "none", "y": "none" }));
        assert_eq!(at("b")["by"], "locator");
        assert_eq!(at("b")["locator"]["hole"], 2);
        assert_eq!(at("b")["locator"]["at"], serde_json::json!([50.0, 32.0]));
        assert_eq!(at("b")["locator"]["secondAt"], serde_json::json!([-18.0, 1.0]));
        assert_eq!(at("c")["by"], "pins");
        assert!(at("c").get("locator").is_none());
        assert!(at("b").get("refused").is_none());
        assert!(found("not json").unwrap_err().starts_with("Internal error"));
        // The locator holes not cut: the side's origin cannot be found.
        let mut not_cut = project.clone();
        not_cut.steps.iter_mut().find(|s| s.id == "l").unwrap().suppressed = true;
        let said: serde_json::Value = serde_json::from_str(&found(&serde_json::to_string(&not_cut).unwrap()).unwrap()).unwrap();
        let b = said.as_array().unwrap().iter().find(|s| s["stepId"] == "b").unwrap().clone();
        assert_eq!(b["by"], "nothing");
        assert!(b.get("sizeError").is_none() && b.get("locator").is_none(), "{b}");
        assert!(b["refused"][0].as_str().unwrap().starts_with("No locating holes for the probe above the turn are cut for shape 2"), "{b}");
    }
}
