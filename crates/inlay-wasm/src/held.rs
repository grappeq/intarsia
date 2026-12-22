//! What still joins each part after the last step, and the tabs held
//! against the stock, reach the page in the timeline's JSON: worked out in
//! `inlay_core::between`; `info` only hands it out, the parts' `stillJoined`
//! in `models` and a step's `tabsHeld` in `steps`. Tests alone.
#![cfg(test)]

use crate::{model_map_of, stock_timeline_now};

/// A box `w` by `h`, `t` thick, its lower left corner at the origin, as
/// nine numbers to a triangle, each facing out.
pub(crate) fn plate(w: f32, h: f32, t: f32) -> Vec<f32> {
    let quad = |a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3]| [a, b, c, a, c, d];
    let corners = [
        quad([0.0, 0.0, t], [w, 0.0, t], [w, h, t], [0.0, h, t]),
        quad([0.0, 0.0, 0.0], [0.0, h, 0.0], [w, h, 0.0], [w, 0.0, 0.0]),
        quad([0.0, 0.0, 0.0], [w, 0.0, 0.0], [w, 0.0, t], [0.0, 0.0, t]),
        quad([w, 0.0, 0.0], [w, h, 0.0], [w, h, t], [w, 0.0, t]),
        quad([w, h, 0.0], [0.0, h, 0.0], [0.0, h, t], [w, h, t]),
        quad([0.0, h, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, t], [0.0, h, t]),
    ];
    corners.into_iter().flatten().flatten().collect()
}

const PLACED: &str = r#"{"id": 1, "fingerprint": "0000000000000000000000000000000000000000000000000000000000000001",
    "name": "plate.step", "up": "+z", "at": [10, 10], "size": [100, 40, 6]}"#;

/// The brass case: a plate 100 by 40 in a material 120 by 60, 6 thick; its
/// long sides contoured right through with four tabs 3 wide and 1 thick,
/// the strips beyond its ends pocketed 3 deep, the material turned over
/// about Y, the strips pocketed 2.64 deep from the other face, and a pocket
/// 0.6 deep across the tab at X 30. With `turn` false, the first two steps
/// alone.
fn brass(turn: bool) -> String {
    let text = include_str!("../../inlay-core/tests/fixtures/project-v21-turns.json");
    let mut project = serde_json::to_value(inlay_core::project::project_from_file_json(text).unwrap()).unwrap();
    let rect = |id: u32, [x0, y0, x1, y1]: [f64; 4]| {
        serde_json::json!({"id": id, "holes": [], "outer": [[x0, y0], [x1, y0], [x1, y1], [x0, y1]]})
    };
    let pocket = |id: &str, regions: &[u32], depth: f64| {
        serde_json::json!({"id": id, "name": id, "material": "hardwood", "regionIds": regions,
            "task": {"type": "pocket", "depth": depth, "startDepth": 0.0, "pattern": "offset", "clearingToolIds": ["t-endmill"]}})
    };
    let tabs: Vec<_> = [0.25, 0.75, 2.25, 2.75].iter().map(|at| serde_json::json!({"shape": 16, "at": at})).collect();
    let contour = serde_json::json!({"id": "long", "name": "long", "material": "hardwood", "regionIds": [16],
        "setup": {"tabWidth": 3.0, "tabThickness": 1.0},
        "task": {"type": "contour", "side": "outside", "tabs": true, "tabsBy": "hand", "tabsAt": tabs, "toolId": "t-endmill"}});
    let turn_over = serde_json::json!({"id": "t", "name": "t", "material": "hardwood", "regionIds": [], "task": {"type": "turn", "about": "y", "angle": 180}});
    let mut steps = vec![pocket("one", &[10, 11], 3.0), contour];
    if turn {
        steps.extend([turn_over, pocket("two", &[10, 11], 2.64), pocket("four", &[17], 0.6)]);
    }
    project["steps"] = serde_json::json!(steps);
    project["base"]["thickness"] = serde_json::json!(6.0);
    let design = &mut project["design"];
    (design["width"], design["height"]) = (serde_json::json!(120.0), serde_json::json!(60.0));
    design["regions"] = serde_json::json!([
        rect(10, [2.0, 10.0, 10.0, 50.0]),
        rect(11, [110.0, 10.0, 118.0, 50.0]),
        rect(16, [0.0, 10.0, 120.0, 50.0]),
        rect(17, [25.0, 2.0, 35.0, 10.0]),
    ]);
    design["models"] = serde_json::json!([serde_json::from_str::<serde_json::Value>(PLACED).unwrap()]);
    project.to_string()
}

/// The page reads what joins the plate on its part, and what is held of the
/// contour's tabs on the contour; a list with no turn has neither.
#[test]
fn what_joins_a_part_and_the_tabs_held_reach_the_page() {
    let info = |project: &str| -> serde_json::Value {
        model_map_of(&plate(100.0, 40.0, 6.0), PLACED, project).unwrap();
        serde_json::from_str(&stock_timeline_now(project).ok().unwrap().info()).unwrap()
    };
    let turned = info(&brass(true));
    let joined = &turned["models"][0]["stillJoined"];
    assert_eq!((joined["places"].as_u64(), joined["tabs"].as_u64(), joined["others"].as_u64()), (Some(6), Some(4), Some(2)), "{joined}");
    assert_eq!(joined["thinnest"], 0.36);
    let list = joined["list"].as_array().unwrap();
    let thinned = list.iter().find(|j| j["cutIntoBy"] == "four").expect("the tab cut into");
    assert_eq!((thinned["kind"].as_str(), thinned["stepId"].as_str(), thinned["asCut"].as_f64()), (Some("tab"), Some("long"), Some(1.0)));
    assert_eq!((thinned["left"].as_f64(), thinned["cutIntoFrom"].as_u64()), (Some(0.4), Some(2)));
    assert_eq!(list.iter().filter(|j| j["kind"] == "other").count(), 2);
    let steps = turned["steps"].as_array().unwrap();
    let long = steps.iter().find(|s| s["stepId"] == "long").unwrap();
    let held = &long["tabsHeld"];
    assert_eq!((held["tabs"].as_u64(), held["whole"].as_u64(), held["gone"].as_u64()), (Some(4), Some(3), Some(0)), "{held}");
    let cut = &held["cutInto"][0];
    assert_eq!((cut["asCut"].as_f64(), cut["left"].as_f64(), cut["side"].as_u64(), cut["stepId"].as_str()), (Some(1.0), Some(0.4), Some(2), Some("four")));
    assert!(steps.iter().filter(|s| s["stepId"] != "long").all(|s| s.get("tabsHeld").is_none()));
    // No turn: nothing of it.
    let flat = info(&brass(false));
    assert!(flat["models"][0].get("stillJoined").is_none(), "{}", flat["models"][0]);
    assert!(flat["steps"].as_array().unwrap().iter().all(|s| s.get("tabsHeld").is_none()));
}
