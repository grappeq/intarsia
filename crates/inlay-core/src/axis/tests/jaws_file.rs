//! The jaws in the project's file, version 28: read, written back, refused in
//! words, and what an older file becomes.

use serde_json::{json, Value};

use super::file::{refused, sample_on_the_axis};
use super::jaws_scene::{jaw, ticked};
use super::*;
use crate::project::{project_from_file_json, project_to_file_json, PROJECT_FORMAT_VERSION};
use crate::turn::refusals;

/// A bar reversed on the inner step, with the jaws and how far they travel
/// typed and the readings ticked.
fn sample_with_jaws() -> Project {
    let mut p = sample_on_the_axis();
    let axis = p.machine.axis.as_mut().unwrap();
    (axis.jaws, axis.jaws_from, axis.jaws_to) = (Some(jaw()), Some(2.5), Some(25.0));
    p.base.held.bar_mut().unwrap().held_on = HeldOn::Inner;
    let p = ticked(p);
    p.validate().unwrap();
    p
}

fn file(p: &Project) -> Value {
    serde_json::from_str(&project_to_file_json(p)).unwrap()
}

/// Writes the fixture of the sample above. Run by hand, never to "fix" a
/// failing test: `cargo test -p inlay-core write_the_jaws_fixture -- --ignored`
#[test]
#[ignore]
fn write_the_jaws_fixture() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/project-v28-jaws.json");
    std::fs::write(path, project_to_file_json(&sample_with_jaws())).unwrap();
}

/// Version 28 holds the jaws. A version 27 file becomes the same but for the
/// version, and says nothing of them. To renumber it, rename the fixtures and
/// the numbers here.
#[test]
fn version_28_fixtures_load_and_are_what_version_27_becomes() {
    macro_rules! both {
        ($($name:literal)*) => {
            [$((
                include_str!(concat!("../../../tests/fixtures/project-v28", $name, ".json")),
                include_str!(concat!("../../../tests/fixtures/project-v27", $name, ".json")),
            )),*]
        };
    }
    for (v28, v27) in both!("" "-axis" "-bottom-shapes" "-depths" "-hole-tabs" "-levels" "-locate" "-model" "-model-shapes" "-partial-edges" "-plain-edges" "-quarter-turns" "-scale" "-tabs" "-threads" "-tilt" "-to-model" "-turns" "-typed-ends" "-widths") {
        assert_eq!(v27.replace("\"formatVersion\": 27", "\"formatVersion\": 28"), v28);
        let project = project_from_file_json(v28).unwrap();
        assert_eq!(project_from_file_json(v27).unwrap(), project);
        assert_eq!(project_to_file_json(&project).trim(), v28.trim());
        for word in ["jaws\"", "\"jawsFrom\"", "\"jawsTo\"", "\"heldOn\"", "\"jawsChecked\""] {
            assert!(!v28.contains(word), "{word}");
        }
    }
    let v28 = include_str!("../../../tests/fixtures/project-v28-jaws.json");
    let project = project_from_file_json(v28).unwrap();
    assert_eq!(project, sample_with_jaws());
    assert_eq!(project_to_file_json(&project).trim(), v28.trim());
    assert_eq!(PROJECT_FORMAT_VERSION, 28);
}

#[test]
fn the_jaws_are_written_as_they_are_said() {
    let file = file(&sample_with_jaws());
    let (axis, base) = (&file["project"]["machine"]["axis"], &file["project"]["base"]);
    assert_eq!(axis["jaws"], json!({ "steps": [{ "wide": 6.0, "out": 20.0 }, { "wide": 7.0, "out": 12.0 }, { "wide": 9.0, "out": 5.0 }], "thick": 10.0 }));
    assert_eq!((&axis["jawsFrom"], &axis["jawsTo"]), (&json!(2.5), &json!(25.0)));
    assert_eq!((&base["heldOn"], &base["jawsChecked"]["readings"]), (&json!("inner"), &json!([66.0])));
    assert_eq!(base["jawsChecked"]["of"], json!({ "jaws": axis["jaws"], "heldOn": "inner", "bar": { "sides": [40.0, 6.0] }, "at": 20.0 }));
}

/// A file with a jaw that does not say which face holds the bar: the usual way
/// in, and not checked.
#[test]
fn a_bar_that_says_no_face_is_on_the_tips_and_not_ticked() {
    let mut with = file(&sample_with_jaws());
    for field in ["heldOn", "jawsChecked"] {
        with["project"]["base"].as_object_mut().unwrap().remove(field);
    }
    let read = project_from_file_json(&with.to_string()).unwrap();
    let bar = read.base.held.bar().unwrap();
    assert_eq!((bar.held_on, bar.jaws_checked), (HeldOn::Tip, None));
    with["project"]["base"]["heldOn"] = Value::Null;
    with["project"]["base"]["jawsChecked"] = Value::Null;
    assert_eq!(project_from_file_json(&with.to_string()).unwrap(), read);
    with["project"]["base"]["heldOn"] = json!("tip");
    assert_eq!(project_from_file_json(&with.to_string()).unwrap(), read);
    let mut sized = read;
    sized.machine.axis = Some(MachineAxis { back_y: Some(-20.0), ..sized.machine.axis.unwrap() });
    over_the_bit(&mut sized, 3.0, 20.0, 3.0);
    assert!(refusals(&sized, 0).concat().starts_with("The chuck's jaws are not checked on this bar: "));
}

#[test]
fn what_is_no_jaw_is_refused_in_words() {
    let with = |change: &dyn Fn(&mut Value)| {
        let mut file = file(&sample_with_jaws());
        change(&mut file["project"]);
        refused(&file.to_string())
    };
    let step = |wide: f64, out: f64| json!({ "wide": wide, "out": out });
    let steps = |list: Vec<Value>| with(&|p| p["machine"]["axis"]["jaws"]["steps"] = json!(list.clone()));
    let count = "the 4th axis: a jaw has 2 to 4 steps";
    assert!(steps(vec![step(6.0, 20.0)]).ends_with(count));
    assert!(steps((1..=5).map(|k| step(6.0, 30.0 - f64::from(k))).collect()).ends_with(count));
    for wrong in [vec![step(6.0, 12.0), step(7.0, 12.0)], vec![step(6.0, 12.0), step(7.0, 20.0)]] {
        assert!(steps(wrong).ends_with("the 4th axis: a jaw's steps are told from its long end, each standing less far out of the chuck's face than the one before it"));
    }
    for wrong in [vec![step(0.0, 20.0), step(7.0, 12.0)], vec![step(6.0, 20.0), step(7.0, 0.0)], vec![step(6.0, 1000.5), step(7.0, 5.0)], vec![step(-6.0, 20.0), step(7.0, 5.0)]] {
        assert!(steps(wrong).ends_with("the 4th axis: how wide a jaw's step is and how far it stands out of the chuck's face must be greater than 0 and at most 1000 mm"));
    }
    assert!(with(&|p| p["machine"]["axis"]["jaws"]["thick"] = json!(0.0)).ends_with("the 4th axis: how thick a jaw is across must be greater than 0 and at most 1000 mm"));
    let fields = "the 4th axis: the chuck's jaws are \"steps\", from the long end, each \"wide\" and \"out\", and how \"thick\" a jaw is across";
    for wrong in [json!(3), json!([]), json!({ "steps": 3, "thick": 10 }), json!({ "steps": [step(6.0, 20.0), { "wide": 7 }], "thick": 10 }), json!({ "steps": [step(6.0, 20.0), step(7.0, 12.0)] })] {
        assert!(with(&|p| p["machine"]["axis"]["jaws"] = wrong.clone()).contains(fields), "{wrong}");
    }
    let travel = |key: &str, value: Value| with(&|p| p["machine"]["axis"][key] = value.clone());
    assert!(travel("jawsFrom", json!(-0.1)).ends_with("the 4th axis: the nearest a jaw's inner end comes to the axis must be between 0 and 1000 mm"));
    assert!(travel("jawsTo", json!(1000.5)).ends_with("the 4th axis: the furthest a jaw's inner end comes from the axis must be greater than 0 and at most 1000 mm"));
    assert!(travel("jawsTo", json!(2.4)).ends_with("the 4th axis: the nearest a jaw's inner end comes to the axis must be no more than the furthest a jaw's inner end comes from the axis"));
    assert!(travel("jawsFrom", json!("2")).contains("must be a number of mm"));
    assert!(with(&|p| p["base"]["heldOn"] = json!("middle")).contains("what of the chuck's jaws holds the bar is \"tip\", \"inner\", \"outer\" or \"outermost\""));
    for wrong in [json!([]), json!([1, 2, 3, 4, 5]), json!([66.0, "x"]), json!(66.0), json!([0.0]), json!([-66.0]), json!(true)] {
        assert!(with(&|p| p["base"]["jawsChecked"]["readings"] = wrong.clone()).contains("what a caliper read across the chuck's jaws is 1 to 4 numbers of mm over 0, from their tips back"), "{wrong}");
    }
}

/// The readings with nothing of what they were read on, and that not whole.
#[test]
fn a_tick_that_does_not_say_what_it_is_for_is_refused_in_words() {
    let with = |at: &str, value: Value| {
        let mut file = file(&sample_with_jaws());
        *file["project"]["base"]["jawsChecked"].pointer_mut(at).unwrap() = value;
        refused(&file.to_string())
    };
    let words = "what is ticked of the chuck's jaws is \"readings\", what a caliper read across them, and \"of\", the \"jaws\", \"heldOn\", \"bar\" and \"at\" it was read on";
    let bars = [json!({}), json!(40), json!({ "sides": [40.0] }), json!({ "sides": [40.0, "6"] }), json!({ "diameter": "40" }), json!({ "diameter": 40.0, "sides": [40.0, 6.0] })];
    let wrong = [("", json!([66.0])), ("", json!(true)), ("", json!({ "readings": [66.0] })), ("/of", json!({})), ("/of/at", Value::Null)];
    for (at, value) in wrong.into_iter().chain(bars.map(|bar| ("/of/bar", bar))) {
        assert!(with(at, value.clone()).contains(words), "{at} {value}");
    }
    assert!(with("/of/heldOn", json!("middle")).contains("what of the chuck's jaws holds the bar is"));
    assert!(with("/of/jaws/thick", json!(0.0)).contains("how thick a jaw is across must be greater than 0"));
}

/// Neither is said of a stock on the bed.
#[test]
fn on_the_bed_no_jaw_holds_the_stock() {
    for (field, value) in [("heldOn", json!("inner")), ("jawsChecked", json!([66.0]))] {
        let mut file = file(&board(vec![pocket("a", 0, 1.0)]));
        file["project"]["base"][field] = value;
        assert!(refused(&file.to_string()).contains(&format!("the stock is held on the bed: \"{field}\" is said of a bar on the 4th axis alone")));
    }
}
