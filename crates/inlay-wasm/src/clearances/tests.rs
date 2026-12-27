//! The clearances of the bar as the page reads them: the gate's bar in two of the
//! Carvera Air's own chucks, 150 between their jaws.

use serde_json::{json, Value};

use super::said;
use crate::gate::scene::{on_axis, on_bed};

fn bar() -> Value {
    let mut project = on_axis();
    project["design"]["width"] = json!(150.0);
    project["base"]["farEnd"] = json!("chuck");
    let machine = project["machine"].as_object_mut().unwrap();
    machine.insert("axis".into(), json!({ "farEnd": "chuck" }));
    for typed in ["holderDiameter", "holderHeight", "spindleDiameter"] {
        machine.remove(typed);
    }
    let tool = project["tools"].as_array_mut().unwrap().iter_mut().find(|tool| tool["id"] == "t-endmill").unwrap();
    (tool["diameter"], tool["shankDiameter"], tool["fluteLength"], tool["length"]) = (json!(6.0), json!(6.0), json!(7.5), json!(60.0));
    project
}

fn asked(project: &Value, ask: Value) -> Value {
    said(&project.to_string(), &ask.to_string()).unwrap()
}

#[test]
fn the_clearances_of_a_bit_reach_the_page() {
    let want = json!({
        "refused": null,
        "length": 150.0,
        "farEnd": "chuck",
        "middle": { "from": 10.0, "to": 140.0 },
        "neverCut": [{ "from": 0.0, "to": 7.0 }, { "from": 143.0, "to": 150.0 }],
        "part": { "from": 13.1, "to": 136.9 },
        "noPart": null,
        "depth": { "cuts": 7.5, "boundBy": "cuttingLength" },
        "depths": [{ "from": 7.0, "to": 143.0, "cuts": 7.5, "boundBy": "cuttingLength" }]
    });
    let project = bar();
    assert_eq!(asked(&project, json!({ "tool": "t-endmill" })), want);
    // The tool itself in the place of its id, on the side that is 40 high.
    let mut tool = project["tools"].as_array().unwrap().iter().find(|tool| tool["id"] == "t-endmill").unwrap().clone();
    assert_eq!(asked(&project, json!({ "tool": tool, "angle": 90 })), want);
    // As every step asks it, whatever else is asked is taken: the angle's side is
    // 40 high and its axis 20 deep.
    tool.as_object_mut().unwrap().remove("fluteLength");
    let depth = |angle: f64| asked(&project, json!({ "tool": tool, "angle": angle, "stickOut": 45.0, "safeHeight": 5.0 }))["depth"].clone();
    assert_eq!((depth(0.0), depth(90.0)), (json!({ "cuts": 10.0, "boundBy": "axis" }), json!({ "cuts": 20.0, "boundBy": "axis" })));
}

#[test]
fn with_no_bit_the_ring_of_every_bit_reaches_the_page() {
    let mut project = bar();
    let of = |project: &Value| asked(project, json!({}));
    let mut want = json!({ "refused": null, "length": 150.0, "farEnd": "chuck", "middle": { "from": 10.0, "to": 140.0 }, "neverCut": [], "part": null, "noPart": null, "depth": null, "depths": [] });
    assert_eq!(of(&project), want);
    assert_eq!(asked(&project, json!({ "tool": null })), want);
    project["base"]["lengthNotSaid"] = json!(true);
    let got = of(&project);
    assert!(got["refused"].as_str().unwrap().starts_with("How long the bar is between the jaws is not said"));
    (want["refused"], want["length"], want["middle"]) = (got["refused"].clone(), Value::Null, Value::Null);
    assert_eq!(got, want);
}

#[test]
fn what_is_not_understood_is_an_error_in_words() {
    assert_eq!(asked(&on_bed(), json!({ "tool": "t-endmill" })), Value::Null);
    let why = |ask: Value| said(&bar().to_string(), &ask.to_string()).unwrap_err();
    assert_eq!(why(json!({ "tool": "gone" })), "There is no tool \"gone\" in this project.");
    assert_eq!(why(json!({ "tool": "t-endmill", "stickOut": 0 })), "How far the bit sticks out must be greater than 0 mm.");
    assert!(why(json!({ "tools": 1 })).starts_with("Internal error"));
    assert!(said("not json", "{}").unwrap_err().starts_with("Internal error"));
}
