//! How deep a bit reaches along the bar, as the page reads it and held to what
//! it is told of the steps. The jaw, the housing and the bar are made up.

use serde_json::{json, Value};

use super::said;
use crate::gate::scene::{on_axis, on_bed};
use crate::stock_timeline_now;

/// The gate's bar with its first pocket alone, 20 to 38 along it, whose end mill
/// is `long` long and gripped by 10, in jaws under an uneven housing.
fn bar(long: f64) -> Value {
    let mut project = on_axis();
    project["steps"] = json!([project["steps"][0].clone()]);
    let machine = &mut project["machine"];
    machine["axis"]["jaws"] = json!({ "steps": [{ "wide": 6, "out": 20 }, { "wide": 7, "out": 12 }, { "wide": 9, "out": 5 }], "thick": 10 });
    (machine["holderDiameter"], machine["holderHeight"], machine["minGrip"]) = (json!(8.0), json!(6.0), json!(10.0));
    machine.as_object_mut().unwrap().remove("spindleDiameter");
    (machine["spindleLeft"], machine["spindleRight"]) = (json!(30.0), json!(40.0));
    let tool = project["tools"].as_array_mut().unwrap().iter_mut().find(|tool| tool["id"] == "t-endmill").unwrap();
    tool.as_object_mut().unwrap().remove("fluteLength");
    tool["length"] = json!(10.0 + long);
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
    let mut project = bar(32.0);
    // Its pocket 8 nearer the jaws, from 12 on, under the housing over them.
    let shape = project["steps"][0]["regionIds"][0].clone();
    let region = project["design"]["regions"].as_array_mut().unwrap().iter_mut().find(|region| region["id"] == shape).unwrap();
    for at in region["outer"].as_array_mut().unwrap() {
        at[0] = json!(at[0].as_f64().unwrap() - 8.0);
    }
    let radius = 3.175 / 2.0;
    let place = |depth: f64| json!({ "from": 12.0 + radius, "to": 29.0 - radius, "depth": depth });
    let got = asked(&project, json!({ "tool": "t-endmill" }));
    assert_eq!((&got["refused"], &got["axisDepth"], &got["stickOut"], &got["spots"]), (&Value::Null, &json!(10.0), &json!(32.0), &json!([])));
    let stretches = got["stretches"].as_array().unwrap();
    assert_eq!((&stretches[0]["from"], &stretches[0]["deepest"], &stretches.last().unwrap()["to"]), (&json!(0.0), &Value::Null, &json!(80.0)));
    assert!(stretches[0]["why"].as_str().unwrap().contains("the chuck's jaws: no move goes"));
    let on = stretches.iter().find(|one| one["to"].as_f64().unwrap() > 12.0 + radius).unwrap();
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

/// The gate's bar, 20 thick, with a drilling of `outer` in the place of its
/// pocket: a bit 3 across with a point of 90 degrees, 1.5 long.
fn drilled(outer: Value, task: Value) -> Value {
    let mut project = bar(60.0);
    let drill = json!({ "id": "bit", "name": "Bit", "kind": "drill", "diameter": 3.0, "shankDiameter": 3.0, "tipAngle": 90.0, "fluteLength": 40.0, "length": 70.0 });
    let tools = project["tools"].as_array_mut().unwrap();
    let mill = tools.iter_mut().find(|tool| tool["id"] == "t-endmill").unwrap();
    for (key, value) in drill.as_object().unwrap() {
        mill[key] = value.clone();
    }
    let step = &mut project["steps"][0];
    let shape = step["regionIds"][0].clone();
    step["task"] = task;
    (step["task"]["type"], step["task"]["toolId"]) = (json!("drill"), json!("bit"));
    let regions = project["design"]["regions"].as_array_mut().unwrap();
    regions.iter_mut().find(|region| region["id"] == shape).unwrap()["outer"] = outer;
    project
}

fn step_id(project: &Value) -> Value {
    project["steps"][0]["id"].clone()
}

fn listed(project: &Value) -> Value {
    let info: Value = serde_json::from_str(&stock_timeline_now(&project.to_string()).ok().unwrap().info()).unwrap();
    info["steps"][0]["errors"].clone()
}

/// A triangle's hole is at its centre of area, 2 from the middle of its box, as
/// deep as the tip goes: the bar, what the step goes past it, and the point. The
/// spot there says the same, with `through` alone.
#[test]
fn the_page_has_a_drillings_holes() {
    let project = drilled(json!([[46, 16], [58, 16], [46, 28]]), json!({}));
    let past = project["setup"]["throughCut"].as_f64().unwrap_or(0.3);
    let got = asked(&project, json!({ "tool": "bit", "angle": 90, "holesOf": step_id(&project) }));
    let holes = got["holes"].as_array().unwrap();
    assert_eq!((holes.len(), &got["holesRefused"]), (1, &json!([])));
    let hole = &holes[0];
    assert_eq!((&hole["shape"], &hole["from"], &hole["across"], &hole["through"]), (&project["steps"][0]["regionIds"][0], &json!(50.0), &json!(20.0), &json!(true)));
    assert!((hole["depth"].as_f64().unwrap() - 20.0 - past - 1.5).abs() < 2e-3, "{hole}");
    assert_eq!((&hole["refused"], &hole["uncutBar"], &listed(&project)), (&json!([]), &json!(false), &json!([])));
    let keys: Vec<&String> = hole.as_object().unwrap().keys().collect();
    assert_eq!(keys.len(), 8, "{keys:?}");
    // The place asked by itself.
    let place = |more: Value| {
        let mut spot = json!({ "from": hole["from"], "across": [hole["across"], hole["across"]], "depth": hole["depth"] });
        spot.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        asked(&project, json!({ "tool": "bit", "spots": [spot] }))["spots"][0].clone()
    };
    let through = place(json!({ "through": true }));
    assert_eq!((&through["refused"], &through["stickOut"]), (&json!([]), &hole["stickOut"]));
    assert_eq!(place(json!({})), place(json!({ "through": false })));
    assert!(place(json!({}))["refused"][0].as_str().unwrap().contains("but the stock is only 20 mm thick"));
}

/// By the jaws, whose tips are the bar's low end, 6 are kept: the hole's own
/// middle decides, and its line is the list's.
#[test]
fn a_hole_by_the_jaws_has_the_lists_line() {
    for (corner, free) in [(2.1, true), (1.9, false)] {
        let project = drilled(json!([[corner, 16], [corner + 12.0, 16], [corner, 28]]), json!({ "depth": 6 }));
        let hole = asked(&project, json!({ "tool": "bit", "holesOf": step_id(&project) }))["holes"][0].clone();
        assert_eq!((&hole["refused"], &hole["depth"]), (&listed(&project), &json!(6.0)));
        assert_eq!((hole["refused"] == json!([]), hole["stickOut"].is_null()), (free, !free), "{hole}");
    }
}

/// Deeper than the bar and not through, a hole in the open and one past the wall
/// by the jaws are where they are, in the list's line; with a ball end mill in the
/// drill's place too.
#[test]
fn a_hole_the_step_is_refused_for_has_its_place() {
    for corner in [46.0, 1.9] {
        let project = drilled(json!([[corner, 16], [corner + 12.0, 16], [corner, 28]]), json!({ "depth": 21 }));
        let mut ball = project["tools"].as_array().unwrap().iter().find(|tool| tool["id"] == "bit").unwrap().clone();
        ball["kind"] = json!("ball_end");
        ball.as_object_mut().unwrap().remove("tipAngle");
        for (tool, lines) in [(json!("bit"), 1), (ball, 2)] {
            let got = asked(&project, json!({ "tool": tool, "holesOf": step_id(&project) }));
            assert_eq!((got["holes"].as_array().unwrap().len(), &got["holesRefused"]), (1, &json!([])));
            let hole = &got["holes"][0];
            assert_eq!((&hole["from"], &hole["across"], &hole["depth"], &hole["through"]), (&json!(corner + 4.0), &json!(20.0), &json!(21.0), &json!(false)));
            assert_eq!((hole["refused"].as_array().unwrap().len(), &hole["refused"][0], &hole["uncutBar"]), (lines, &listed(&project)[0], &json!(false)));
            assert_eq!((hole["stickOut"].is_null(), hole.as_object().unwrap().len()), (corner < 6.0, 8), "{hole}");
        }
    }
}

#[test]
fn where_the_holes_cannot_be_said_the_lines_are() {
    let mut project = drilled(json!([[46, 16], [58, 16], [46, 28]]), json!({ "depth": 21 }));
    project["steps"][0]["regionIds"] = json!([]);
    let got = asked(&project, json!({ "tool": "bit", "holesOf": step_id(&project) }));
    assert_eq!((&got["holes"], &got["holesRefused"]), (&json!([]), &json!([listed(&project)[0]])));
    assert!(got["holesRefused"][0].as_str().unwrap().starts_with("The operation has no shapes."));
    // Neither is there unasked.
    let got = asked(&project, json!({ "tool": "bit" }));
    assert!(got.get("holes").is_none() && got.get("holesRefused").is_none());
    let no = |project: &Value, id: Value| said(&project.to_string(), &json!({ "tool": project["tools"][0]["id"], "holesOf": id }).to_string()).unwrap_err();
    assert_eq!(no(&project, json!("none")), "There is no step \"none\" in this project.");
    let mut pocket = bar(60.0);
    pocket["steps"][0]["name"] = json!("Top");
    assert_eq!(no(&pocket, step_id(&pocket)), "\"Top\" is no drilling: only a drilling has holes.");
}
