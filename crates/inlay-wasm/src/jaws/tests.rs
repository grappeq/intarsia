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
    assert_eq!((&got["readings"], &got["mostIn"]), (&json!([36.0, 50.0, 68.0]), &Value::Null));
    assert_eq!((&got["rangeWarning"], &got["secondChuck"]), (&Value::Null, &Value::Null));
    let want = [(json!(0.0), json!(8.0), 18.68), (json!(8.0), json!(15.0), 25.5), (json!(15.0), json!(20.0), 34.37), (json!(20.0), Value::Null, 34.37)];
    assert_eq!(stretches(&got["chuck"]), want);
    // A second chuck has the same jaws, and a body of its own.
    (project["base"]["tailstock"], project["base"]["inFarChuck"]) = (json!(true), json!(4.0));
    (project["machine"]["axis"]["farEnd"], project["machine"]["axis"]["farChuckDiameter"]) = (json!("chuck"), json!(90.0));
    let got = on(&project);
    assert_eq!(stretches(&got["chuck"]), want);
    assert_eq!(stretches(&got["secondChuck"])[..3], want[..3]);
    assert_eq!(stretches(&got["secondChuck"])[3], (json!(20.0), Value::Null, 45.0));
}

/// The jaw as a picture draws it, on the bar 12 from the axis: the usual way in
/// and reversed, where its short end would come past the axis and ends on it.
#[test]
fn the_page_has_the_jaws_steps_where_they_stand() {
    let mut project = bar();
    let block = |from: f64, inner: f64, outer: f64| json!({ "from": from, "to": 20.0, "inner": inner, "outer": outer });
    let got = on(&project);
    assert_eq!((&got["gripsAt"], &got["gripped"]), (&json!(12.0), &json!(12.0)));
    assert_eq!(got["steps"], json!([block(0.0, 12.0, 18.0), block(8.0, 18.0, 25.0), block(15.0, 25.0, 34.0)]));
    project["base"]["heldOn"] = json!("outer");
    assert_eq!(on(&project)["steps"], json!([block(0.0, 12.0, 18.0), block(8.0, 5.0, 12.0), block(15.0, 0.0, 5.0)]));
    // Jaws that do not close as far as the bar stand off it.
    project["base"]["heldOn"] = json!("tip");
    project["machine"]["axis"]["jawsFrom"] = json!(13.12345);
    let got = on(&project);
    assert_eq!((&got["gripsAt"], &got["gripped"]), (&json!(13.123), &json!(12.0)));
    assert_eq!(got["steps"][0], block(0.0, 13.123, 19.123));
    // With no drawing there is no bar to stand on.
    project["design"] = Value::Null;
    let got = on(&project);
    assert_eq!((&got["heldOn"], &got["gripsAt"], &got["gripped"], &got["steps"]), (&json!("tip"), &Value::Null, &Value::Null, &Value::Null));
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
    for of_the_face in ["readings", "mostIn", "chuck", "gripsAt", "gripped", "steps"] {
        assert_eq!(got.get(of_the_face), Some(&Value::Null), "{of_the_face}");
    }
}

#[test]
fn with_no_jaw_and_on_the_bed_nothing_is_said() {
    let mut project = bar();
    project["machine"]["axis"]["jaws"] = json!("none");
    assert_eq!(on(&project), Value::Null);
    assert_eq!(on(&on_bed()), Value::Null);
    assert!(said("not json").unwrap_err().starts_with("Internal error"));
}

/// Left out they are the Carvera Air's, and stand on the bar as typed ones do: 12, 12 + 9.2 and so on, both ways.
#[test]
fn jaws_left_out_reach_the_page_as_the_defaults() {
    let mut project = bar();
    project["machine"]["axis"].as_object_mut().unwrap().remove("jaws");
    let got = on(&project);
    assert_eq!((&got["readings"], &got["faces"]), (&json!([42.4, 59.2, 77.0]), &json!(["tip", "inner", "outer"])));
    assert_eq!(got["steps"][2], json!({ "from": 10.1, "to": 13.4, "inner": 29.6, "outer": 38.5 }));
}

/// Through the call the page builds the steps by: jaws typed are enough, and with
/// none and no sweep the step is refused.
#[test]
fn a_step_is_refused_only_where_the_jaws_reach_is_not_known() {
    let mut project = on_axis();
    project["steps"] = json!([project["steps"][0].clone()]);
    project["machine"]["axis"]["jaws"] = bar()["machine"]["axis"]["jaws"].clone();
    project["machine"]["axis"].as_object_mut().unwrap().remove("chuckDiameter");
    let errors = |project: &Value| -> Vec<String> {
        let info: Value = serde_json::from_str(&stock_timeline_now(&project.to_string()).ok().unwrap().info()).unwrap();
        serde_json::from_value(info["steps"][0]["errors"].clone()).unwrap()
    };
    assert!(!errors(&project).concat().contains("No step is cut on the axis"), "{:?}", errors(&project));
    project["machine"]["axis"]["jaws"] = json!("none");
    assert!(errors(&project).concat().starts_with("How far the chuck's jaws reach as they turn is not known: "));
}
