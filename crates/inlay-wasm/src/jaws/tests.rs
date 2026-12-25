//! How the jaws stand on the bar, as the page reads it. The jaw and the bar
//! are made up: steps 6, 7 and 9 wide that stand 20, 12 and 5 out, 10 thick, on
//! a round bar 24 across.

use serde_json::{json, Value};

use super::said;
use crate::gate::scene::{on_axis, on_bed};
use crate::stock_timeline_now;

fn bar() -> Value {
    let mut project = on_axis();
    project["steps"] = json!([]);
    project["design"]["height"] = json!(24.0);
    project["design"]["regions"] = json!([]);
    (project["base"]["thickness"], project["base"]["bar"]) = (json!(24.0), json!("round"));
    project["machine"]["axis"]["jaws"] = json!({ "steps": [{ "wide": 6, "out": 20 }, { "wide": 7, "out": 12 }, { "wide": 9, "out": 5 }], "thick": 10 });
    project
}

fn on(project: &Value) -> Value {
    said(&project.to_string()).unwrap()
}

/// `radius` of each of `list`, to the hundredth, and where it begins and ends.
fn stretches(list: &Value) -> Vec<(Value, Value, f64)> {
    let each = list.as_array().unwrap().iter();
    each.map(|s| (s["from"].clone(), s["to"].clone(), (s["radius"].as_f64().unwrap() * 100.0).round() / 100.0)).collect()
}

#[test]
fn the_usual_way_in_the_page_has_each_stretch_and_its_reading() {
    let mut project = bar();
    let got = on(&project);
    assert_eq!((&got["heldOn"], &got["faces"], &got["startsOn"]), (&json!("tip"), &json!(["tip", "inner", "outer"]), &json!("tip")));
    assert_eq!((&got["readings"], &got["checked"], &got["mostIn"]), (&json!([36.0, 50.0, 68.0]), &json!(false), &Value::Null));
    assert_eq!((&got["rangeWarning"], &got["secondChuck"]), (&Value::Null, &Value::Null));
    let want = [(json!(0.0), json!(8.0), 18.68), (json!(8.0), json!(15.0), 25.5), (json!(15.0), json!(20.0), 34.37), (json!(20.0), Value::Null, 34.37)];
    assert_eq!(stretches(&got["chuck"]), want);
    // A second chuck has the same jaws, and a body of its own.
    (project["base"]["tailstock"], project["base"]["inFarChuck"]) = (json!(true), json!(4.0));
    (project["machine"]["axis"]["farEnd"], project["machine"]["axis"]["farChuckDiameter"]) = (json!("chuck"), json!(90.0));
    project["base"]["jawsChecked"] = json!({ "readings": [35.1, 50.04, 66.0], "of": got["tickedFor"] });
    let got = on(&project);
    assert_eq!(got["checked"], json!(true));
    assert_eq!(stretches(&got["chuck"]), want);
    assert_eq!(stretches(&got["secondChuck"])[..3], want[..3]);
    assert_eq!(stretches(&got["secondChuck"])[3], (json!(20.0), Value::Null, 45.0));
}

/// What the page keeps beside the readings: the jaw, the face and the bar. Once
/// one of them is another the tick does not count, though it reads the same.
#[test]
fn what_a_tick_is_for_reaches_the_page() {
    let mut project = bar();
    let was = on(&project);
    assert_eq!(was["tickedFor"], json!({ "jaws": { "steps": [{ "wide": 6.0, "out": 20.0 }, { "wide": 7.0, "out": 12.0 }, { "wide": 9.0, "out": 5.0 }], "thick": 10.0 }, "heldOn": "tip", "bar": { "diameter": 24.0 }, "at": 12.0 }));
    project["base"]["jawsChecked"] = json!({ "readings": was["readings"], "of": was["tickedFor"] });
    assert_eq!(on(&project)["checked"], json!(true));
    project["machine"]["axis"]["jaws"]["steps"][1]["out"] = json!(17);
    let now = on(&project);
    assert_eq!((&now["readings"], &now["checked"]), (&was["readings"], &json!(false)));
    project["base"]["jawsChecked"]["of"] = now["tickedFor"].clone();
    assert_eq!(on(&project)["checked"], json!(true));
}

#[test]
fn reversed_the_page_has_one_stretch_and_the_most_let_in() {
    let mut project = bar();
    (project["machine"]["axis"]["jawsFrom"], project["machine"]["axis"]["jawsTo"]) = (json!(5.0), json!(9.0));
    project["base"]["heldOn"] = json!("inner");
    let got = on(&project);
    // 14 to 18 from the axis: a bar 24 across is too thin for it.
    assert_eq!(got["rangeWarning"], json!("The bar is 24 mm across where the chuck's jaws grip, and reversed on their inner step they close to 28 mm at the least. They are counted there."));
    assert_eq!((&got["readings"], &got["mostIn"]), (&json!([54.0]), &json!(15.0)));
    assert_eq!(stretches(&got["chuck"])[0].1, json!(20.0));
    // Held at 30 across it is the only face that is.
    (project["design"]["height"], project["base"]["thickness"]) = (json!(30.0), json!(30.0));
    let got = on(&project);
    assert_eq!((&got["startsOn"], &got["rangeWarning"]), (&json!("inner"), &Value::Null));
    // A face the jaw does not have.
    project["base"]["heldOn"] = json!("outermost");
    let got = on(&project);
    assert_eq!((&got["readings"], &got["mostIn"], &got["chuck"], &got["tickedFor"]), (&Value::Null, &Value::Null, &Value::Null, &Value::Null));
}

#[test]
fn with_no_jaw_and_on_the_bed_nothing_is_said() {
    let mut project = bar();
    project["machine"]["axis"]["jaws"] = json!("none");
    assert_eq!(on(&project), Value::Null);
    assert_eq!(on(&on_bed()), Value::Null);
    assert!(said("not json").unwrap_err().starts_with("Internal error"));
}

/// Left out they are the Carvera Air's, and stand on the bar and are ticked as
/// typed ones do: 12, 12 + 9.2 and so on, both ways.
#[test]
fn jaws_left_out_reach_the_page_as_the_defaults() {
    let mut project = bar();
    project["machine"]["axis"].as_object_mut().unwrap().remove("jaws");
    let got = on(&project);
    assert_eq!((&got["readings"], &got["faces"], &got["checked"]), (&json!([42.4, 59.2, 77.0]), &json!(["tip", "inner", "outer"]), &json!(false)));
    project["base"]["jawsChecked"] = json!({ "readings": got["readings"], "of": got["tickedFor"] });
    assert_eq!(on(&project)["checked"], json!(true));
}

/// Through the call the page builds the steps by: refused until the readings
/// that `jawsOnBar` says are ticked.
#[test]
fn a_step_is_refused_until_the_readings_are_ticked() {
    let mut project = on_axis();
    project["steps"] = json!([project["steps"][0].clone()]);
    project["machine"]["axis"]["jaws"] = bar()["machine"]["axis"]["jaws"].clone();
    project["machine"]["axis"].as_object_mut().unwrap().remove("chuckDiameter");
    let errors = |project: &Value| -> Vec<String> {
        let info: Value = serde_json::from_str(&stock_timeline_now(&project.to_string()).ok().unwrap().info()).unwrap();
        serde_json::from_value(info["steps"][0]["errors"].clone()).unwrap()
    };
    assert!(errors(&project).concat().starts_with("The chuck's jaws are not checked on this bar: "));
    let now = on(&project);
    project["base"]["jawsChecked"] = json!({ "readings": now["readings"], "of": now["tickedFor"] });
    assert!(!errors(&project).concat().contains("not checked"), "{:?}", errors(&project));
    project["machine"]["axis"]["jaws"] = json!("none");
    assert!(errors(&project).concat().starts_with("How far the chuck's jaws reach as they turn is not known: "));
}
