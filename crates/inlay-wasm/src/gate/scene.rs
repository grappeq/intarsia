//! A bar on the 4th axis pocketed at 0, 90, 180 and 270, and the same
//! shapes on the bed, turned by hand between them; and the bar cut at slants.

use serde_json::{json, Value};

/// The part placed in the bar, whose edges the pockets at 90 and 270 are cut
/// into: a box through the whole of its thickness.
const PLACED: &str = r#"{"id": 1, "fingerprint": "0000000000000000000000000000000000000000000000000000000000000001",
    "name": "box.step", "up": "+z", "at": [10, 8], "size": [60, 24, 20]}"#;

fn pocket(id: &str, region: u32, depth: f64, rest: bool) -> Value {
    json!({"id": id, "name": id, "material": "hardwood", "regionIds": [region],
        "task": {"type": "pocket", "depth": depth, "startDepth": 0.0, "pattern": "offset", "clearingToolIds": ["t-endmill"], "rest": rest}})
}

fn turn(id: &str, task: Value) -> Value {
    json!({"id": id, "name": id, "material": "hardwood", "regionIds": [], "task": task})
}

/// The bar, 80 long, 40 deep and 20 thick, and its list: not square, no
/// shape its own mirror nor a rectangle, one step that clears only what is
/// left. On the axis its depth below the top of Z is typed, so that the
/// steps are built.
fn scene(on_axis: bool) -> Value {
    let text = include_str!("../../../inlay-core/tests/fixtures/project-v21-turns.json");
    let mut project = serde_json::to_value(inlay_core::project::project_from_file_json(text).unwrap()).unwrap();
    project["steps"] = json!([]);
    project["base"]["thickness"] = json!(20.0);
    let design = &mut project["design"];
    (design["width"], design["height"]) = (json!(80.0), json!(40.0));
    design["layers"] = json!([{ "id": 0, "name": "Drawing" }, { "id": 1, "name": "box", "locked": true, "model": 1 }]);
    design["models"] = json!([serde_json::from_str::<Value>(PLACED).unwrap()]);
    let drawn = |id: u32, outer: Value| json!({ "id": id, "holes": [], "outer": outer });
    design["regions"] = json!([
        drawn(0, json!([[20, 6], [36, 8], [38, 20], [24, 24]])),
        drawn(1, json!([[46, 18], [68, 20], [64, 35], [48, 33]])),
    ]);
    // A shape of the part's edge, with an outline of its own.
    let part = crate::held::plate(60.0, 24.0, 20.0);
    for (id, face, outer) in [
        (10, "back", json!([[26, 4], [42, 5], [40, 15], [28, 16]])),
        (11, "front", json!([[44, 5], [60, 4], [62, 14], [45, 15]])),
    ] {
        let found = crate::faces::features_of_face(&part, PLACED, "", &project.to_string(), face).unwrap();
        let found: Value = serde_json::from_str(&found).unwrap();
        let mut region = found["shapes"][0].clone();
        assert!(region["feature"].is_object(), "{face}: {found}");
        (region["id"], region["layer"], region["outer"], region["holes"]) = (json!(id), json!(1), outer, json!([]));
        project["design"]["regions"].as_array_mut().unwrap().push(region);
    }
    let to = |id: &str, angle: u32| {
        turn(id, if on_axis { json!({ "type": "turn", "to": angle }) } else { json!({ "type": "turn", "about": "x", "angle": 90 }) })
    };
    project["steps"] = json!([
        pocket("top", 0, 4.0, false),
        pocket("left", 0, 5.0, true),
        to("t90", 90),
        pocket("back", 10, 6.0, false),
        to("t180", 180),
        pocket("under", 1, 5.0, false),
        to("t270", 270),
        pocket("front", 11, 6.0, false),
    ]);
    if on_axis {
        project["base"]["held"] = json!("axis");
        project["base"]["inChuck"] = json!(8.0);
        project["machine"]["axis"] = json!({ "jawsFace": 44.0, "chuckDiameter": 50.0, "tailstockDiameter": 70.0, "jaws": "none", "axisBelowTop": 60.0, "backY": -20.0 });
        project["machine"]["holderDiameter"] = json!(20.0);
        project["machine"]["holderHeight"] = json!(30.0);
        project["machine"]["spindleDiameter"] = json!(60.0);
    }
    project
}

pub(crate) fn on_axis() -> Value {
    scene(true)
}

pub(crate) fn on_bed() -> Value {
    scene(false)
}

/// The steps of the scene that cut.
pub(crate) const CUTS: [&str; 5] = ["top", "left", "back", "under", "front"];

/// The same bar pocketed at 0 and faced at 37.5 and at 210: two slants, none
/// a quarter turn.
pub(crate) fn at_slants() -> Value {
    let mut project = on_axis();
    let facing = |id: &str, depth: f64| turn(id, json!({ "type": "facing", "depth": depth, "toolId": "t-endmill" }));
    let to = |id: &str, angle: f64| turn(id, json!({ "type": "turn", "to": angle }));
    project["steps"] = json!([
        pocket("top", 0, 4.0, false),
        to("t37", 37.5),
        facing("edge", 2.0),
        to("t210", 210.0),
        facing("under", 1.0),
    ]);
    project
}

/// The steps of [`at_slants`] that cut.
pub(crate) const SLANT_CUTS: [&str; 3] = ["top", "edge", "under"];
