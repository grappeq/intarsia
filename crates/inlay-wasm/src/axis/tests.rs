//! How the material is held and the angle of each step, as the page reads
//! them.

use serde_json::{json, Value};

use super::held;
use crate::gate::scene::{on_axis, on_bed};

fn said(project: &Value) -> Value {
    serde_json::from_str(&held(&project.to_string()).unwrap()).unwrap()
}

#[test]
fn how_a_bar_is_held_reaches_the_page() {
    let mut project = on_axis();
    project["design"]["width"] = json!(80.03);
    let bar = said(&project);
    assert_eq!(
        (&bar["held"], &bar["bar"], &bar["length"], &bar["lengthNotSaid"], &bar["farEnd"]),
        (&json!("axis"), &json!("rectangular"), &json!(80.03), &json!(false), &Value::Null)
    );
    project["base"]["lengthNotSaid"] = json!(true);
    project["base"]["farEnd"] = json!("tailstock");
    project["base"]["bar"] = json!("round");
    let bar = said(&project);
    assert_eq!((&bar["bar"], &bar["farEnd"], &bar["lengthNotSaid"], &bar["length"]), (&json!("round"), &json!("tailstock"), &json!(true), &json!(80.03)));
    // What the bar was set up on, though the machine has it no more.
    project["machine"]["axis"]["farEnd"] = json!("chuck");
    assert_eq!(said(&project)["farEnd"], json!("tailstock"));
    // On the bed nothing is said of a bar.
    let bed = said(&on_bed());
    let mut keys: Vec<_> = bed.as_object().unwrap().keys().cloned().collect();
    keys.sort();
    assert_eq!((keys, &bed["held"]), (["collet", "held", "module"].map(String::from).to_vec(), &json!("bed")));
    assert!(held("not json").unwrap_err().starts_with("Internal error"));
}

/// How far the jaws grip past their tips, to draw the held ends by: worked out from the
/// jaws and the way they hold, and never a part of the bar's length.
#[test]
fn how_far_the_jaws_grip_reaches_the_page() {
    let mut project = on_axis();
    let grip = |project: &Value| {
        let said = said(project);
        assert_eq!(said["length"], json!(80.0));
        said["jawsGrip"].clone()
    };
    assert_eq!(grip(&project), json!({ "chuck": null, "secondChuck": null }));
    project["machine"]["axis"].as_object_mut().unwrap().remove("jaws");
    project["machine"]["axis"]["farEnd"] = json!("chuck");
    for (held_on, mm) in [("tip", 13.4), ("inner", 10.1), ("outer", 4.9)] {
        project["base"]["heldOn"] = json!(held_on);
        project["base"].as_object_mut().unwrap().remove("farEnd");
        assert_eq!(grip(&project), json!({ "chuck": mm, "secondChuck": null }), "{held_on}");
        project["base"]["farEnd"] = json!("chuck");
        assert_eq!(grip(&project), json!({ "chuck": mm, "secondChuck": mm }), "{held_on}");
    }
    assert!(said(&on_bed()).get("jawsGrip").is_none());
}

/// The two places no tool goes, as sizes to draw: the machine's, where the
/// bar has them. No tailstock is said to be there where the bar has none, and
/// nothing of either on the bed.
#[test]
fn the_places_no_tool_goes_reach_the_page() {
    let mut project = on_axis();
    project["design"]["width"] = json!(80.03);
    let chuck = json!({ "diameter": 50.0, "reachesTo": 0.0 });
    assert_eq!(said(&project)["noToolGoes"], json!({ "chuck": chuck, "tailstock": null, "secondChuck": null, "clearance": 2.0 }));
    project["base"]["farEnd"] = json!("tailstock");
    let tailstock = json!({ "diameter": 70.0, "beginsAt": 80.03 });
    assert_eq!(said(&project)["noToolGoes"], json!({ "chuck": chuck, "tailstock": tailstock, "secondChuck": null, "clearance": 2.0 }));
    // As typed.
    project["machine"]["axis"] = json!({ "jaws": "none", "chuckDiameter": 61.0, "tailstockDiameter": 72.5, "clearance": 3.0 });
    let typed = json!({ "chuck": { "diameter": 61.0, "reachesTo": 0.0 }, "tailstock": { "diameter": 72.5, "beginsAt": 80.03 }, "secondChuck": null, "clearance": 3.0 });
    assert_eq!(said(&project)["noToolGoes"], typed);
    assert!(said(&on_bed()).get("noToolGoes").is_none());
}

/// A second chuck in the tailstock's place: where its jaws' tips lie, as wide as the
/// first until its own is typed. Neither is there where the machine has nothing at the
/// far end.
#[test]
fn a_second_chuck_reaches_the_page() {
    let mut project = on_axis();
    project["design"]["width"] = json!(80.03);
    project["base"]["farEnd"] = json!("chuck");
    project["machine"]["axis"] = json!({ "farEnd": "chuck", "chuckDiameter": 61.0, "jaws": "none" });
    let bar = said(&project);
    assert_eq!(bar["farEnd"], json!("chuck"));
    assert_eq!(bar["noToolGoes"]["secondChuck"], json!({ "diameter": 61.0, "beginsAt": 80.03 }));
    assert_eq!(bar["noToolGoes"]["tailstock"], Value::Null);
    assert_eq!(bar["module"]["farEnd"], json!({ "value": "chuck", "typed": true }));
    assert_eq!(bar["module"]["farChuckDiameter"], json!({ "value": 61.0, "typed": false }));
    project["machine"]["axis"]["farChuckDiameter"] = json!(48.5);
    let bar = said(&project);
    assert_eq!(bar["noToolGoes"]["secondChuck"], json!({ "diameter": 48.5, "beginsAt": 80.03 }));
    assert_eq!(bar["module"]["farChuckDiameter"], json!({ "value": 48.5, "typed": true }));
    // The bar's far end free, and a machine with nothing there.
    project["base"].as_object_mut().unwrap().remove("farEnd");
    assert_eq!(said(&project)["noToolGoes"]["secondChuck"], Value::Null);
    project["base"]["farEnd"] = json!("chuck");
    project["machine"]["axis"]["farEnd"] = json!("none");
    let bar = said(&project);
    assert_eq!((&bar["noToolGoes"]["secondChuck"], &bar["noToolGoes"]["tailstock"], &bar["farEnd"]), (&Value::Null, &Value::Null, &json!("chuck")));
    assert_eq!(bar["module"]["farEnd"]["value"], "none");
}

/// Where the jaws are typed each chuck is as wide as their furthest corner on
/// this bar, or as its own body where that is wider. The jaw is made up.
#[test]
fn a_chuck_is_as_wide_as_its_jaws_reach_on_the_page() {
    let mut project = on_axis();
    project["base"]["farEnd"] = json!("chuck");
    let jaws = json!({ "steps": [{ "wide": 6, "out": 20 }, { "wide": 7, "out": 12 }, { "wide": 9, "out": 5 }], "thick": 10 });
    project["machine"]["axis"] = json!({ "farEnd": "chuck", "farChuckDiameter": 90.0, "jaws": jaws });
    let wide = |project: &Value| {
        let said = said(project);
        let of = |which: &str| said["noToolGoes"][which]["diameter"].as_f64().unwrap();
        assert_eq!(said["module"]["farChuckDiameter"]["value"], json!(90.0));
        [of("chuck"), of("secondChuck")]
    };
    let to = |gripped: f64, past: f64| ((gripped + past).hypot(5.0) * 2000.0).round() / 1000.0;
    // 40 deep and 20 thick: gripped 20 from the axis, the jaw 22 long.
    assert_eq!(wide(&project), [to(20.0, 22.0), 90.0]);
    // Reversed on the inner riser the long end is 13 past it.
    project["base"]["heldOn"] = json!("inner");
    assert_eq!(wide(&project), [to(20.0, 13.0), 90.0]);
    project["base"]["heldOn"] = json!("tip");
    (project["design"]["height"], project["base"]["thickness"], project["base"]["bar"]) = (json!(50.0), json!(50.0), json!("round"));
    assert_eq!(wide(&project), [to(25.0, 22.0); 2]);
    project["machine"]["axis"]["chuckDiameter"] = json!(120.0);
    assert_eq!(wide(&project), [120.0, to(25.0, 22.0)]);
}

/// A round bar is given its diameter, and each bar the circle it sweeps:
/// 40 by 20 its diagonal.
#[test]
fn the_bars_shape_and_the_circle_it_sweeps_reach_the_page() {
    let mut project = on_axis();
    let bar = said(&project);
    assert_eq!((&bar["bar"], &bar["diameter"]), (&json!("rectangular"), &Value::Null));
    assert!((bar["sweptDiameter"].as_f64().unwrap() - 2000f64.sqrt()).abs() < 1e-9, "{bar}");
    project["base"]["bar"] = json!("round");
    project["base"]["thickness"] = json!(38.1);
    project["design"]["height"] = json!(38.1);
    let bar = said(&project);
    assert_eq!((&bar["bar"], &bar["diameter"], &bar["sweptDiameter"]), (&json!("round"), &json!(38.1), &json!(38.1)));
    project["design"] = Value::Null;
    let bar = said(&project);
    assert_eq!((&bar["bar"], &bar["diameter"], &bar["sweptDiameter"], &bar["length"]), (&json!("round"), &Value::Null, &Value::Null, &Value::Null));
}

/// What is said of a bar that sweeps more than the module is said to take is
/// there beside the circle it sweeps, and null where it does not. Nothing of
/// it on the bed.
#[test]
fn what_is_said_of_a_wide_bar_reaches_the_page() {
    let mut project = on_axis();
    assert_eq!(said(&project).get("swingWarning"), Some(&Value::Null));
    (project["design"]["height"], project["base"]["thickness"]) = (json!(92.0), json!(92.0));
    let why = "The bar sweeps 130.1 mm across as it turns, and the 4th axis is said to take 92 mm: what that bounds is not published. Go on at your own measure.";
    assert_eq!(said(&project)["swingWarning"], why);
    project["machine"]["axis"]["widestBar"] = json!(131.0);
    assert_eq!(said(&project)["swingWarning"], Value::Null);
    project["machine"]["axis"]["widestBar"] = json!(120.0);
    assert_eq!(said(&project)["swingWarning"], "The bar sweeps 130.1 mm across as it turns, and the machine's settings give the 4th axis 120 mm. Go on at your own measure.");
    project["design"] = Value::Null;
    assert_eq!(said(&project).get("swingWarning"), Some(&Value::Null));
    let mut bed = on_bed();
    (bed["design"]["height"], bed["base"]["thickness"]) = (json!(92.0), json!(92.0));
    assert!(said(&bed).get("swingWarning").is_none());
}

/// A round bar's underside is handed from the first stock on, before any
/// turn, and seen from below; so is its thickness, which is not the
/// diameter off the middle.
#[test]
fn a_round_bars_underside_reaches_the_page_from_the_first_stock() {
    let mut project = on_axis();
    project["base"]["bar"] = json!("round");
    project["base"]["thickness"] = json!(40.0);
    project["design"]["models"] = json!([]);
    project["design"]["layers"] = json!([{ "id": 0, "name": "Drawing" }]);
    project["design"]["regions"].as_array_mut().unwrap().truncate(2);
    let steps = project["steps"].as_array().unwrap().clone();
    project["steps"] = json!([steps[0], steps[4], steps[5]]);
    let timeline = crate::stock_timeline_now(&project.to_string()).ok().unwrap();
    for at in 0..=3 {
        let (heights, under) = (timeline.heights(at), timeline.underside(at));
        assert_eq!(heights.len(), under.len(), "{at}");
        assert!(heights.iter().zip(&under).all(|(z, u)| *z <= 0.0 && *u >= -40.0 && z > u), "{at}: nowhere open");
        assert_eq!(timeline.seen_from_heights(at, if at < 2 { "bottom" } else { "top" }), under, "{at}");
        let half = (20f64.powi(2) - 15f64.powi(2)).sqrt();
        assert!((timeline.thickness_at(at, 10.0, 35.0) - 2.0 * half).abs() < 0.2, "{at}");
        assert!((timeline.thickness_at(at, 10.0, 20.0) - 40.0).abs() < 1e-3, "{at}");
    }
    let info: Value = serde_json::from_str(&timeline.info()).unwrap();
    for step in info["steps"].as_array().unwrap() {
        assert_eq!(step["errors"], json!([]), "{step}");
    }
    // Cut 4 below the crown.
    assert!(timeline.heights(1).iter().any(|z| *z == -4.0));
    assert!(timeline.left(3, 0.0, 0.0, 80.0, 40.0).contains("\"open\":0"));
}

/// With no `machine.axis` written the sizes are the Air's, each said not to
/// be typed, and the one with no default is null.
#[test]
fn the_modules_defaults_are_said_not_to_be_typed() {
    let mut project = on_axis();
    project["machine"].as_object_mut().unwrap().remove("axis");
    let default = |value: Value| json!({ "value": value, "typed": false });
    let air = json!({
        "jawsFace": default(json!(39.4)),
        "chuckDiameter": default(json!(50.0)),
        "tailstockDiameter": default(json!(47.0)),
        "farEnd": default(json!("tailstock")),
        "farChuckDiameter": default(json!(50.0)),
        "jaws": default(json!({ "steps": [{ "wide": 9.2, "out": 13.4 }, { "wide": 8.4, "out": 8.5 }, { "wide": 8.9, "out": 3.3 }], "thick": 10.0 })),
        "jawsFrom": default(Value::Null),
        "jawsTo": default(Value::Null),
        "longestBar": default(json!(200.0)),
        "widestBar": default(json!(92.0)),
        "clearance": default(json!(2.0)),
        "aSign": default(json!(1)),
        "turnRate": default(json!(1800.0)),
        "backY": default(json!(-21.0)),
    });
    assert_eq!(said(&project)["module"], air);
    assert_eq!(said(&on_bed())["module"], air);
    // One typed as the default has it is typed all the same.
    project["machine"]["axis"] = json!({ "jawsFace": 39.4, "aSign": -1, "jaws": "none", "axisBelowTop": 61.5, "backY": -21.0 });
    // The last but one is of an older file: nothing reads it, nor is it said.
    let mut typed = air;
    typed["jawsFace"]["typed"] = json!(true);
    typed["aSign"] = json!({ "value": -1, "typed": true });
    typed["backY"]["typed"] = json!(true);
    // A chuck said to have no jaws, told from one of which nothing is said.
    typed["jaws"] = json!({ "value": null, "typed": true });
    assert_eq!(said(&project)["module"], typed);
}

/// The collet, on the bed too: the Air's until it is typed.
#[test]
fn the_collet_says_whether_it_is_typed() {
    let mut project = on_axis();
    let of = |value: f64, typed: bool| json!({ "value": value, "typed": typed });
    assert_eq!(said(&project)["collet"], json!({ "diameter": of(20.0, true), "height": of(30.0, true) }));
    let machine = project["machine"].as_object_mut().unwrap();
    ["holderDiameter", "holderHeight", "spindleDiameter"].iter().for_each(|key| assert!(machine.remove(*key).is_some()));
    let air = json!({ "diameter": of(16.0, false), "height": of(20.0, false) });
    assert_eq!(said(&project)["collet"], air);
    assert_eq!(said(&on_bed())["collet"], air);
    project["machine"]["holderHeight"] = json!(20.0);
    assert_eq!(said(&project)["collet"], json!({ "diameter": of(16.0, false), "height": of(20.0, true) }));
}

/// On the axis each step says its angle, beside its side, in the list's
/// sides and in the timeline alike, and a turn where it turns to.
#[test]
fn each_step_says_its_angle_on_the_axis() {
    let project = on_axis();
    let sides: Value = serde_json::from_str(&crate::sides::sides(&project.to_string()).unwrap()).unwrap();
    let info: Value = serde_json::from_str(&crate::stock_timeline_now(&project.to_string()).ok().unwrap().info()).unwrap();
    let angles = [
        ("top", 1, 0, None),
        ("left", 1, 0, None),
        ("t90", 2, 90, Some(90)),
        ("back", 2, 90, None),
        ("t180", 3, 180, Some(180)),
        ("under", 3, 180, None),
        ("t270", 4, 270, Some(270)),
        ("front", 4, 270, None),
    ];
    assert_eq!(sides.as_array().unwrap().len(), angles.len());
    for (at, (id, side, angle, to)) in angles.into_iter().enumerate() {
        let step = &sides[at];
        assert_eq!((&step["stepId"], &step["side"], &step["angle"]), (&json!(id), &json!(side), &json!(angle)), "{step}");
        assert_eq!(step["turnsOnAxis"], to.is_some(), "{step}");
        assert_eq!(step.get("turnsTo"), to.map(|to| json!(to)).as_ref(), "{step}");
        let went = &info["steps"][at];
        assert_eq!(&went["side"], step);
        // Not by hand, and told from a step that cuts.
        assert_eq!(went["byHand"], false, "{went}");
        assert_eq!(went.get("turnsOnAxis"), to.map(|_| json!(true)).as_ref(), "{went}");
    }
    assert_eq!(sides[3]["size"], json!([80.0, 20.0, 40.0]));
}

/// On the bed no step has any of it.
#[test]
fn no_step_has_an_angle_on_the_bed() {
    let project = on_bed();
    let sides: Value = serde_json::from_str(&crate::sides::sides(&project.to_string()).unwrap()).unwrap();
    let info: Value = serde_json::from_str(&crate::stock_timeline_now(&project.to_string()).ok().unwrap().info()).unwrap();
    for (step, went) in sides.as_array().unwrap().iter().zip(info["steps"].as_array().unwrap()) {
        for name in ["angle", "turnsOnAxis", "turnsTo"] {
            assert!(step.get(name).is_none() && went.get(name).is_none() && went["side"].get(name).is_none(), "{step}");
        }
        assert_eq!(went["byHand"], step.get("turn").is_some());
    }
}
