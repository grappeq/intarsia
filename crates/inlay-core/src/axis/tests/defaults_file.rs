//! Version 29 of the project's file: the module's sizes left out are the
//! measured defaults, and a chuck may be said to have no jaws. What a file of
//! version 28 or lower becomes: held to the numbers it was read by where it cut
//! anything on the axis, and left as it is where it cut nothing.

use serde_json::{json, Value};

use super::jaws_scene::jawed;
use super::reach_scene::{bar_of, cut, Far, Lies};
use super::was::said_from_the_tips;
use super::*;
use crate::build::{build, Part};
use crate::project::{project_from_file_json, project_to_file_json, PROJECT_FORMAT_VERSION};
use crate::turn::refusals;

/// A cut on a bar on the axis with a tailstock, in chucks that sweep 60.
fn on_the_axis() -> Project {
    cut(&bar_of(Lies::Flat, Far::Tailstock, None, 40.0), Lies::Flat, [40.0, 52.0], 2.0)
}

/// The file of `p` as an app at version 28 wrote it, `change`d in the module's
/// sizes.
fn at_28(p: &Project, change: impl Fn(&mut Value)) -> String {
    let mut file: Value = serde_json::from_str(&project_to_file_json(p)).unwrap();
    super::was::as_older_files_say_it(&mut file, 0.0, 0.0);
    file["formatVersion"] = json!(28);
    change(&mut file["project"]["machine"]["axis"]);
    file.to_string()
}

fn left_out(axis: &mut Value, keys: &[&str]) {
    keys.iter().for_each(|key| assert!(axis.as_object_mut().unwrap().remove(*key).is_some(), "{key}"));
}

fn axis_of(p: &Project) -> Value {
    let file: Value = serde_json::from_str(&project_to_file_json(p)).unwrap();
    assert_eq!(file["formatVersion"], json!(PROJECT_FORMAT_VERSION));
    file["project"]["machine"]["axis"].clone()
}

/// A file of version 29 as the app writes it now: no later version changed
/// anything of these but the number, and how a bar is said ([`said_from_the_tips`]).
fn as_now(v29: &str) -> String {
    v29.replace("\"formatVersion\": 29", &format!("\"formatVersion\": {PROJECT_FORMAT_VERSION}"))
}

/// The fixtures say no sweep and no jaws: but for the version, and the height
/// nothing reads, each is as it was.
#[test]
fn version_28_fixtures_become_the_same_but_for_the_version() {
    macro_rules! all {
        ($($name:literal)*) => { [$(include_str!(concat!("../../../tests/fixtures/project-v28", $name, ".json"))),*] };
    }
    for v28 in all!("" "-axis" "-bottom-shapes" "-depths" "-hole-tabs" "-levels" "-locate" "-model" "-model-shapes" "-partial-edges" "-plain-edges" "-quarter-turns" "-scale" "-tabs" "-threads" "-tilt" "-to-model" "-turns" "-typed-ends" "-widths") {
        let project = project_from_file_json(v28).unwrap();
        for version in [29, PROJECT_FORMAT_VERSION] {
            let later = v28.replace("\"formatVersion\": 28", &format!("\"formatVersion\": {version}"));
            assert_ne!(v28, later);
            let later = if version == PROJECT_FORMAT_VERSION { said_from_the_tips(&later) } else { later };
            assert_eq!(project_from_file_json(&later).unwrap(), project);
            if version == PROJECT_FORMAT_VERSION {
                assert_eq!(project_to_file_json(&project).trim(), without_the_height(&later).trim());
            }
        }
    }
}

/// Written by hand from what version 28 wrote, and what is made of it. The
/// first of the two is never written again.
#[test]
fn the_fixture_of_a_chucks_sweep_is_kept_to_its_numbers() {
    let v28 = include_str!("../../../tests/fixtures/project-v28-swept.json");
    let v29 = include_str!("../../../tests/fixtures/project-v29-swept.json");
    let project = project_from_file_json(v28).unwrap();
    assert_eq!(project_to_file_json(&project).trim(), without_the_height(&said_from_the_tips(&as_now(v29))).trim());
    assert_eq!(project_from_file_json(v29).unwrap(), project);
    let axis: Value = serde_json::from_str::<Value>(v28).unwrap()["project"]["machine"]["axis"].clone();
    assert_eq!(axis, json!({ "axisBelowTop": 81.0, "backY": -20.0, "chuckDiameter": 66.0 }));
    assert_eq!(axis_of(&project), json!({ "backY": -20.0, "chuckDiameter": 66.0, "jaws": "none", "jawsFace": 44.0, "tailstockDiameter": 70.0 }));
}

/// A file that built before builds the very same G-code: X0 44 before the jaws'
/// face, the tailstock 70 across, the chuck one cylinder and no jaw on it.
#[test]
fn a_file_that_cut_before_is_cut_the_same() {
    let mut p = on_the_axis();
    let axis = p.machine.axis.as_mut().unwrap();
    (axis.jaws_face, axis.tailstock_diameter, axis.jaws) = (Some(44.0), Some(70.0), Some(SaidJaws::None));
    let before = build(&p, "cut", Part::Pocket).unwrap().gcode;
    for nulls in [false, true] {
        let old = at_28(&p, |axis| {
            left_out(axis, &["jaws", "jawsFace", "tailstockDiameter"]);
            if nulls {
                (axis["jaws"], axis["jawsFace"], axis["tailstockDiameter"]) = (Value::Null, Value::Null, Value::Null);
            }
        });
        let read = project_from_file_json(&old).unwrap();
        assert_eq!((&read.machine, &read.base), (&p.machine, &p.base));
        assert_eq!(build(&read, "cut", Part::Pocket).unwrap().gcode, before);
    }
    // One with the jaws typed keeps the jaws, and the other two as they were.
    let jaws = jawed(p.clone(), HeldOn::Inner);
    let before = build(&jaws, "cut", Part::Pocket).unwrap().gcode;
    let read = project_from_file_json(&at_28(&jaws, |axis| left_out(axis, &["jawsFace", "tailstockDiameter"]))).unwrap();
    assert_eq!((&read.machine, &read.base), (&jaws.machine, &jaws.base));
    assert_eq!(build(&read, "cut", Part::Pocket).unwrap().gcode, before);
    // What was typed of them is not touched.
    let typed = at_28(&jaws, |axis| (axis["jawsFace"], axis["tailstockDiameter"]) = (json!(41.5), json!(52.0)));
    let module = module_of(&project_from_file_json(&typed).unwrap());
    assert_eq!((module.jaws_face, module.tailstock_diameter), (41.5, 52.0));
}

/// A sweep of either chuck alone is a number of its own of what it keeps off:
/// no jaw is put on it, and what was refused is refused still.
#[test]
fn a_file_with_one_sweep_typed_is_given_no_jaw() {
    let mut p = on_the_axis();
    p.machine.axis.as_mut().unwrap().chuck_diameter = None;
    let read = project_from_file_json(&at_28(&p, |axis| {
        left_out(axis, &["jaws"]);
        axis["farChuckDiameter"] = json!(90.0);
    }))
    .unwrap();
    assert_eq!(axis_of(&read)["jaws"], json!("none"));
    assert_eq!(refusals(&read, 1), [NO_SWEEP]);
}

/// A file with neither jaws nor a sweep cut nothing on the axis. It says as
/// little as it did, takes the defaults, and is cut by them.
#[test]
fn a_file_that_cut_nothing_takes_the_defaults() {
    let mut p = on_the_axis();
    let axis = p.machine.axis.as_mut().unwrap();
    (axis.jaws, axis.chuck_diameter, axis.jaws_face, axis.tailstock_diameter) = (None, None, None, None);
    let old = at_28(&p, |axis| assert_eq!(axis, &json!({ "backY": -20.0 })));
    let read = project_from_file_json(&old).unwrap();
    assert_eq!(axis_of(&read), json!({ "backY": -20.0 }));
    assert_eq!(module_of(&read).jaws, Some(Jaws::AIR));
    assert_eq!(refusals(&read, 1), Vec::<String>::new());
    build(&read, "cut", Part::Pocket).unwrap();
}

/// A file of version 29 is read as it says: a sweep with the jaws left out is
/// what stands behind the default jaws, and none is none.
#[test]
fn a_file_of_version_29_says_no_jaws_in_a_word() {
    let p = on_the_axis();
    let with = |change: &dyn Fn(&mut Value)| {
        let mut file: Value = serde_json::from_str(&project_to_file_json(&p)).unwrap();
        change(&mut file["project"]["machine"]["axis"]);
        project_from_file_json(&file.to_string()).unwrap()
    };
    let none = with(&|axis| assert_eq!(axis["jaws"], json!("none")));
    assert_eq!((none.machine.axis.unwrap().jaws, module_of(&none).jaws), (Some(SaidJaws::None), None));
    for left in [with(&|axis| left_out(axis, &["jaws"])), with(&|axis| axis["jaws"] = Value::Null)] {
        assert_eq!((left.machine.axis.unwrap().jaws, module_of(&left).jaws), (None, Some(Jaws::AIR)));
        assert_eq!(axis_of(&left).get("jaws"), None);
        assert_eq!(module_of(&left).chuck_diameter, 60.0);
    }
}
