use serde_json::{json, Value};

use crate::round_maps::scene::{hand_over, lathe, step, turned, whole_list};
use crate::{preview_part_now, stock_timeline_now};

/// Two numbers a piece of the path, of a step in the list and by itself, and for a flat none.
#[test]
fn the_angles_are_two_a_piece_of_the_path_and_none_for_a_flat() {
    let project = whole_list();
    hand_over(&project);
    let list = stock_timeline_now(&project.to_string()).ok().unwrap();
    for (index, step) in project["steps"].as_array().unwrap().iter().enumerate() {
        let id = step["id"].as_str().unwrap();
        let (path, turned) = (list.path(index), list.turned(index));
        assert_eq!(path.len() % 9, 0);
        if id == "round" || id == "off" {
            assert!(turned.len() > 100 && turned.len() / 2 == path.len() / 9, "{id}");
            assert!(turned.iter().any(|a| a.abs() > 360.0), "{id}: wound on past one turn");
            let own = preview_part_now(&project.to_string(), id, "pocket").ok().unwrap();
            assert_eq!(own.turned().len() / 2, own.path().len() / 9, "{id}");
            assert!(!own.turned().is_empty(), "{id}");
        } else {
            assert!(turned.is_empty(), "{id}");
        }
    }
    let flat = preview_part_now(&project.to_string(), "flat", "pocket").ok().unwrap();
    assert!(!flat.path().is_empty() && flat.turned().is_empty());
    assert!(list.turned(9).is_empty());
}

/// A list that turns no cut, and one on the bed.
#[test]
fn a_list_that_turns_no_cut_has_none() {
    let flat = step("flat", json!({ "type": "facing", "depth": 0.5, "toolId": "t-endmill" }));
    let axis = turned(vec![step("t", json!({ "type": "turn", "to": 28.6 })), flat.clone()]);
    let mut bed = turned(vec![flat]);
    bed["base"].as_object_mut().unwrap().retain(|key, _| !["held", "bar", "farEnd", "heldOn"].contains(&key.as_str()));
    for project in [axis, bed] {
        let list = stock_timeline_now(&project.to_string()).ok().unwrap();
        let last = project["steps"].as_array().unwrap().len() - 1;
        assert!(!list.path(last).is_empty() && list.turned(last).is_empty());
        assert!(preview_part_now(&project.to_string(), "flat", "pocket").ok().unwrap().turned().is_empty());
    }
}

/// The shank of a tool is in the statistics where it is wider than the tool, and nowhere else.
#[test]
fn a_tool_wider_above_has_its_shank_in_the_statistics() {
    let shank = |diameter: f64| {
        let mut project = turned(vec![lathe()]);
        let tool = &mut project["tools"][0];
        (tool["shankDiameter"], tool["fluteLength"], tool["shoulderLength"]) = (json!(diameter), json!(11.0), json!(12.5));
        hand_over(&project);
        let info: Value = serde_json::from_str(&preview_part_now(&project.to_string(), "round", "pocket").ok().unwrap().info()).unwrap();
        info["built"]["stats"]["perTool"][0].get("shank").cloned()
    };
    assert_eq!(shank(6.0), Some(json!({ "from": 12.5, "diameter": 6.0 })));
    assert_eq!(shank(3.0), None);
}
