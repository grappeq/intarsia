//! How deep a bit reaches along the bar, as the page reads it and held to what
//! it is told of the steps. The jaw, the housing and the bar are made up.

use serde_json::{json, Value};

use super::said;
use crate::gate::scene::{on_axis, on_bed};
use crate::jaws::jaws_on_bar;
use crate::stock_timeline_now;

/// The gate's bar with its first pocket alone, 20 to 38 along it, whose end mill
/// is `long` long and gripped by 10, in ticked jaws under an uneven housing.
fn bar(long: f64) -> Value {
    let mut project = on_axis();
    project["steps"] = json!([project["steps"][0].clone()]);
    let machine = &mut project["machine"];
    machine["axis"]["jaws"] = json!({ "steps": [{ "wide": 6, "out": 20 }, { "wide": 7, "out": 12 }, { "wide": 9, "out": 5 }], "thick": 10 });
    machine["axis"]["axisBelowTop"] = json!(120.0);
    (machine["holderDiameter"], machine["holderHeight"], machine["minGrip"]) = (json!(8.0), json!(6.0), json!(10.0));
    machine.as_object_mut().unwrap().remove("spindleDiameter");
    (machine["spindleLeft"], machine["spindleRight"]) = (json!(30.0), json!(40.0));
    let tool = project["tools"].as_array_mut().unwrap().iter_mut().find(|tool| tool["id"] == "t-endmill").unwrap();
    tool.as_object_mut().unwrap().remove("fluteLength");
    tool["length"] = json!(10.0 + long);
    let jaws: Value = serde_json::from_str(&jaws_on_bar(&project.to_string()).ok().unwrap()).unwrap();
    project["base"]["jawsChecked"] = json!({ "readings": jaws["readings"], "of": jaws["tickedFor"] });
    project
}

fn asked(project: &Value, ask: Value) -> Value {
    said(&project.to_string(), &ask.to_string()).unwrap()
}

fn errors(project: &Value, depth: f64) -> Value {
    let mut project = project.clone();
    project["steps"][0]["task"]["depth"] = json!(depth);
    let info: Value = serde_json::from_str(&stock_timeline_now(&project.to_string()).ok().unwrap().info()).unwrap();
    info["steps"][0]["errors"].clone()
}

/// The pocket is refused through the call the page builds by once it is deeper
/// than the stretch it begins on, in the line its place has.
#[test]
fn the_page_has_the_reach_and_the_line_its_step_is_refused_in() {
    let project = bar(32.0);
    let radius = 3.175 / 2.0;
    let place = |depth: f64| json!({ "from": 20.0 + radius, "to": 37.0 - radius, "depth": depth });
    let got = asked(&project, json!({ "tool": "t-endmill" }));
    assert_eq!((&got["refused"], &got["axisDepth"], &got["stickOut"], &got["spots"]), (&Value::Null, &json!(10.0), &json!(32.0), &json!([])));
    let stretches = got["stretches"].as_array().unwrap();
    assert_eq!((&stretches[0]["from"], &stretches[0]["deepest"], &stretches.last().unwrap()["to"]), (&json!(8.0), &Value::Null, &json!(80.0)));
    assert!(stretches[0]["why"].as_str().unwrap().contains("the chuck's jaws: no move goes"));
    let on = stretches.iter().find(|one| one["to"].as_f64().unwrap() > 20.0 + radius).unwrap();
    let deep = on["deepest"].as_f64().unwrap();
    assert!(deep > 0.2 && deep < 9.0, "{got}");
    assert!(on["toTheAxis"].as_f64().unwrap() > 32.0);
    let spots = asked(&project, json!({ "tool": "t-endmill", "spots": [place(deep - 0.05), place(deep + 0.1)] }))["spots"].clone();
    assert_eq!((&errors(&project, deep - 0.05), &spots[0]["refused"]), (&json!([]), &json!([])));
    assert_eq!(errors(&project, deep + 0.1), spots[1]["refused"]);
    assert!(spots[1]["refused"][0].as_str().unwrap().starts_with("The housing over ") && spots[1]["uncutBar"] == false, "{spots}");
    assert!(spots[1]["stickOut"].as_f64().unwrap() > 32.0);
}

/// A tool given itself, at a stick-out of the asking and turned: as the
/// project's own.
#[test]
fn a_tool_a_stick_out_and_an_angle_are_asked_for() {
    let project = bar(24.0);
    let tool = project["tools"].as_array().unwrap().iter().find(|tool| tool["id"] == "t-endmill").unwrap().clone();
    let by_id = asked(&project, json!({ "tool": "t-endmill", "stickOut": 20.0, "angle": 90.0 }));
    assert_eq!(asked(&project, json!({ "tool": tool, "stickOut": 20.0, "angle": 90.0 })), by_id);
    assert_eq!((&by_id["axisDepth"], &by_id["stickOut"], &by_id["most"]), (&json!(20.0), &json!(20.0), &json!(24.0)));
    let no = |ask: Value| said(&project.to_string(), &ask.to_string()).unwrap_err();
    assert_eq!(no(json!({ "tool": "none" })), "There is no tool \"none\" in this project.");
    assert_eq!(no(json!({ "tool": "t-endmill", "stickOut": 0 })), "How far the bit sticks out must be greater than 0 mm.");
    for height in [-1.0, 0.0, 0.5, 50.1] {
        assert_eq!(no(json!({ "tool": "t-endmill", "safeHeight": height })), "The safe height must be from 1 to 50 mm.");
    }
    assert_eq!(no(json!({ "tool": "t-endmill", "pass": 0 })), "How deep a pass goes must be greater than 0 mm.");
    assert!(no(json!({ "tool": "t-endmill", "deep": 3 })).starts_with("Internal error: what is asked of the bar is not understood"));
}

/// How long the cutting edges are is told beside how deep the bit reaches, and
/// a pocket past them is refused, in the list the page has, in the spot's line.
#[test]
fn the_page_has_how_deep_the_bit_cuts() {
    let mut project = bar(60.0);
    let known = |project: &Value| {
        let got = asked(project, json!({ "tool": "t-endmill", "spots": [{ "from": 25.0, "to": 30.0, "across": [15.0, 20.0], "depth": 5.5 }] }));
        let last = got["stretches"].as_array().unwrap().last().unwrap().clone();
        (got["cuttingLength"].clone(), last["deepest"].clone(), last["cuts"].clone(), last["boundBy"].clone(), got["spots"][0]["refused"].clone())
    };
    assert_eq!(known(&project), (Value::Null, json!(10.0), json!(10.0), json!("axis"), json!([])));
    project["tools"].as_array_mut().unwrap().iter_mut().find(|tool| tool["id"] == "t-endmill").unwrap()["fluteLength"] = json!(5.0);
    let (length, deepest, cuts, by, line) = known(&project);
    assert_eq!((length, deepest, cuts, by), (json!(5.0), json!(10.0), json!(5.0), json!("cuttingLength")));
    assert_eq!((line.as_array().unwrap().len(), &line), (1, &errors(&project, 5.5)));
}

#[test]
fn on_the_bed_nothing_is_said() {
    assert_eq!(asked(&on_bed(), json!({ "tool": "t-endmill" })), Value::Null);
    let mut project = bar(24.0);
    let axis = project["machine"]["axis"].as_object_mut().unwrap();
    axis.insert("jaws".into(), json!("none"));
    axis.remove("chuckDiameter");
    let got = asked(&project, json!({ "tool": "t-endmill" }));
    assert!(got["refused"].as_str().unwrap().starts_with("How far the chuck's jaws reach as they turn is not known: "), "{got}");
    assert_eq!(got["stretches"], json!([]));
}
