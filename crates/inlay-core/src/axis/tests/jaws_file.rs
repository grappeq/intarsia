//! The jaws in the project's file, version 28: read, written back, refused in
//! words, and what an older file becomes.

use serde_json::{json, Value};

use super::file::{refused, sample_on_the_axis};
use super::jaws_scene::{jaw, jawed};
use super::run::{all_round, turned_bar};
use super::*;
use crate::build::{build, Part};
use crate::project::{project_from_file_json, project_to_file_json, PROJECT_FORMAT_VERSION};
use crate::turn::refusals;

/// A bar reversed on the inner step, with the jaws and how far they travel
/// typed.
fn sample_with_jaws() -> Project {
    let mut p = sample_on_the_axis();
    let axis = p.machine.axis.as_mut().unwrap();
    (axis.jaws, axis.jaws_from, axis.jaws_to) = (Some(jaw().into()), Some(2.5), Some(25.0));
    p.base.held.bar_mut().unwrap().held_on = HeldOn::Inner;
    p.validate().unwrap();
    p
}

fn file(p: &Project) -> Value {
    serde_json::from_str(&project_to_file_json(p)).unwrap()
}

/// Version 28 holds the jaws. A version 27 file becomes the same but for the
/// version, and says nothing of them. What each becomes in version 29 is
/// `defaults_file`'s.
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
        let now = v28.replace("\"formatVersion\": 28", &format!("\"formatVersion\": {PROJECT_FORMAT_VERSION}"));
        assert_eq!(project_to_file_json(&project).trim(), without_the_height(&super::was::said_from_the_tips(&now)).trim());
        for word in ["jaws\"", "\"jawsFrom\"", "\"jawsTo\"", "\"heldOn\"", "\"jawsChecked\""] {
            assert!(!v28.contains(word), "{word}");
        }
    }
    let v28 = include_str!("../../../tests/fixtures/project-v28-jaws.json");
    let project = project_from_file_json(v28).unwrap();
    // Its tailstock is as wide as it was read then.
    let mut sample = sample_with_jaws();
    sample.machine.axis.as_mut().unwrap().tailstock_diameter = Some(70.0);
    assert_eq!(project, sample);
}

#[test]
fn the_jaws_are_written_as_they_are_said() {
    let file = file(&sample_with_jaws());
    let (axis, base) = (&file["project"]["machine"]["axis"], &file["project"]["base"]);
    assert_eq!(axis["jaws"], json!({ "steps": [{ "wide": 6.0, "out": 20.0 }, { "wide": 7.0, "out": 12.0 }, { "wide": 9.0, "out": 5.0 }], "thick": 10.0 }));
    assert_eq!((&axis["jawsFrom"], &axis["jawsTo"]), (&json!(2.5), &json!(25.0)));
    assert_eq!((&base["heldOn"], base.get("jawsChecked")), (&json!("inner"), None));
}

/// A file with a jaw that does not say which face holds the bar: the usual way
/// in, and its steps are not refused for it.
#[test]
fn a_bar_that_says_no_face_is_on_the_tips() {
    let mut with = file(&sample_with_jaws());
    with["project"]["base"].as_object_mut().unwrap().remove("heldOn");
    let read = project_from_file_json(&with.to_string()).unwrap();
    assert_eq!(read.base.held.bar().unwrap().held_on, HeldOn::Tip);
    with["project"]["base"]["heldOn"] = Value::Null;
    assert_eq!(project_from_file_json(&with.to_string()).unwrap(), read);
    with["project"]["base"]["heldOn"] = json!("tip");
    assert_eq!(project_from_file_json(&with.to_string()).unwrap(), read);
    let mut sized = read;
    sized.machine.axis = Some(MachineAxis { back_y: Some(-20.0), ..sized.machine.axis.unwrap() });
    over_the_bit(&mut sized, 3.0, 20.0, 3.0);
    assert_eq!(refusals(&sized, 0), Vec::<String>::new());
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
    let fields = "the 4th axis: the chuck's jaws are \"steps\", from the long end, each \"wide\" and \"out\", and how \"thick\" a jaw is across, or \"none\"";
    for wrong in [json!(3), json!([]), json!("nothing"), json!("None"), json!({ "steps": 3, "thick": 10 }), json!({ "steps": [step(6.0, 20.0), { "wide": 7 }], "thick": 10 }), json!({ "steps": [step(6.0, 20.0), step(7.0, 12.0)] })] {
        assert!(with(&|p| p["machine"]["axis"]["jaws"] = wrong.clone()).contains(fields), "{wrong}");
    }
    let travel = |key: &str, value: Value| with(&|p| p["machine"]["axis"][key] = value.clone());
    assert!(travel("jawsFrom", json!(-0.1)).ends_with("the 4th axis: the nearest a jaw's inner end comes to the axis must be between 0 and 1000 mm"));
    assert!(travel("jawsTo", json!(1000.5)).ends_with("the 4th axis: the furthest a jaw's inner end comes from the axis must be greater than 0 and at most 1000 mm"));
    assert!(travel("jawsTo", json!(2.4)).ends_with("the 4th axis: the nearest a jaw's inner end comes to the axis must be no more than the furthest a jaw's inner end comes from the axis"));
    assert!(travel("jawsFrom", json!("2")).contains("must be a number of mm"));
    assert!(with(&|p| p["base"]["heldOn"] = json!("middle")).contains("what of the chuck's jaws holds the bar is \"tip\", \"inner\", \"outer\" or \"outermost\""));
}

/// What the fixture has as `jawsChecked`, which an older app wrote.
fn checked() -> Value {
    let v28: Value = serde_json::from_str(include_str!("../../../tests/fixtures/project-v28-jaws.json")).unwrap();
    let checked = v28["project"]["base"]["jawsChecked"].clone();
    assert_eq!(checked["readings"], json!([66.0]));
    checked
}

/// `jawsChecked` as it was written, and in shapes it never had.
fn in_every_shape() -> Vec<Value> {
    let mut all = vec![checked(), Value::Null, json!(true), json!("66"), json!(66.0), json!([]), json!([66.0]), json!({}), json!({ "readings": [-1.0, "x"] })];
    let mut no_jaw = checked();
    (no_jaw["of"]["jaws"], no_jaw["of"]["heldOn"]) = (json!("none"), json!("middle"));
    all.push(no_jaw);
    all
}

/// An older file's `jawsChecked`, of this bar, of another or no such thing at
/// all, refuses neither the file nor a step, on any face: the G-code is that of
/// the file without it, and it is not written back.
#[test]
fn an_older_files_jaws_checked_is_read_past_and_its_steps_are_built() {
    let v28 = include_str!("../../../tests/fixtures/project-v28-jaws.json");
    let project = project_from_file_json(v28).unwrap();
    assert_eq!(refusals(&project, 0), Vec::<String>::new());
    // The others are refused for their drawn shapes alone, as with no jaw.
    let mut bare = project.clone();
    (bare.machine.axis.as_mut().unwrap().jaws, bare.machine.axis.as_mut().unwrap().chuck_diameter) = (Some(SaidJaws::None), Some(50.0));
    assert!((0..project.steps.len()).all(|at| refusals(&project, at) == refusals(&bare, at)));
    assert!(v28.contains("jawsChecked") && !project_to_file_json(&project).contains("jawsChecked"));
    for on in [HeldOn::Tip, HeldOn::Inner, HeldOn::Outer] {
        let p = jawed(turned_bar(all_round()), on);
        let gcode = |p: &Project| ["top", "back", "under", "front"].map(|id| build(p, id, Part::Pocket).unwrap().gcode);
        let without = gcode(&p);
        for value in in_every_shape() {
            for version in [28, PROJECT_FORMAT_VERSION] {
                let mut old = file(&p);
                if version < PROJECT_FORMAT_VERSION {
                    super::was::as_older_files_say_it(&mut old, 0.0, 0.0);
                }
                old["formatVersion"] = json!(version);
                let never = project_from_file_json(&old.to_string()).unwrap();
                old["project"]["base"]["jawsChecked"] = value.clone();
                let read = project_from_file_json(&old.to_string()).unwrap();
                assert_eq!((&read.base, &read.machine), (&p.base, &p.machine), "{value}");
                assert_eq!((&read, project_to_file_json(&read)), (&never, project_to_file_json(&never)));
                assert!(!project_to_file_json(&read).contains("jawsChecked"));
            }
        }
        let mut old = file(&p);
        old["project"]["base"]["jawsChecked"] = checked();
        assert_eq!(gcode(&project_from_file_json(&old.to_string()).unwrap()), without);
    }
}

#[test]
fn on_the_bed_no_jaw_holds_the_stock() {
    let p = board(vec![pocket("a", 0, 1.0)]);
    let with = |field: &str, value: Value| {
        let mut file = file(&p);
        file["project"]["base"][field] = value;
        file.to_string()
    };
    assert!(refused(&with("heldOn", json!("inner"))).contains("the stock is held on the bed: \"heldOn\" is said of a bar on the 4th axis alone"));
    for value in in_every_shape() {
        let read = project_from_file_json(&with("jawsChecked", value)).unwrap();
        assert_eq!((&read, project_to_file_json(&read)), (&p, project_to_file_json(&p)));
    }
}
