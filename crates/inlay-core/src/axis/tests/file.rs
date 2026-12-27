//! The project file of version 25: a bar on the 4th axis, a turn to an
//! angle, and the machine's module.

use serde_json::{json, Value};

use super::*;
use crate::file::FileError;
use crate::project::tests::*;
use crate::project::{project_from_file_json, project_to_file_json, PROJECT_FORMAT_VERSION};
use crate::turn::{lies, Face, Lie};

/// A bar on the axis, on the tailstock, cut at four angles, with one of the
/// module's sizes typed: what the version 25 fixture holds, 15 mm of it in the
/// chuck.
pub(crate) fn sample_on_the_axis() -> Project {
    let mut p = bar(vec![
        pocket("a", 0, 1.0),
        to("t-90", 90.0),
        pocket("b", 0, 1.0),
        to("t-180", 180.0),
        pocket("c", 1, 1.0),
        to("t-270", 270.0),
        to("t-0", 0.0),
    ]);
    super::was::was_held(&mut p, BarShape::Rectangular, 15.0, super::was::Far::Tailstock);
    p.machine.axis = Some(MachineAxis { jaws_face: Some(43.5), ..MachineAxis::default() });
    p.validate().unwrap();
    p
}

/// Version 25 holds a bar on the 4th axis. The fixtures load as the samples
/// and those on the bed are written back as they were but for the version and the
/// height that nothing reads (a bar's: `between_the_jaws`); a version 24 file
/// becomes the same.
#[test]
fn version_25_fixtures_load_and_are_what_version_24_becomes() {
    macro_rules! both {
        ($name:literal) => {
            (
                include_str!(concat!("../../../tests/fixtures/project-v25", $name, ".json")),
                Some(include_str!(concat!("../../../tests/fixtures/project-v24", $name, ".json"))),
            )
        };
    }
    for ((v25, v24), sample) in [
        (both!(""), sample()),
        (both!("-model"), sample_with_model()),
        (both!("-model-shapes"), sample_with_outline_shapes()),
        (both!("-levels"), sample_with_level_ends()),
        (both!("-tabs"), sample_with_placed_tabs()),
        (both!("-hole-tabs"), sample_with_hole_tabs()),
        (both!("-depths"), sample_with_depths()),
        (both!("-widths"), sample_with_widths()),
        (both!("-plain-edges"), sample_with_plain_edges()),
        (both!("-partial-edges"), sample_with_partial_edges()),
        (both!("-to-model"), sample_with_to_model()),
        (both!("-typed-ends"), sample_with_typed_ends()),
        (both!("-threads"), sample_with_threads()),
        (both!("-turns"), crate::turn::tests::file::sample_with_turns()),
        (both!("-locate"), crate::locate::tests::file::sample_with_locating_holes()),
        (both!("-bottom-shapes"), crate::turn::tests::version::sample_with_bottom_shapes()),
        (both!("-quarter-turns"), crate::turn::tests::quarter_file::sample_with_quarter_turns()),
        ((include_str!("../../../tests/fixtures/project-v25-axis.json"), None), sample_on_the_axis()),
    ] {
        assert!(v25.contains("\"formatVersion\": 25"));
        let project = project_from_file_json(v25).unwrap();
        assert_eq!(project, sample);
        let now = v25.replace("\"formatVersion\": 25", &format!("\"formatVersion\": {PROJECT_FORMAT_VERSION}"));
        if v24.is_some() {
            assert_eq!(project_to_file_json(&project).trim(), without_the_height(&now).trim());
        }
        if let Some(v24) = v24 {
            // A version 24 file is of a stock on the bed, and reads as it is.
            let old = project_from_file_json(v24).unwrap();
            assert_eq!(old, sample);
            assert_eq!((old.base.held, old.machine.axis), (Held::Bed, None));
            assert_eq!(v24.replace("\"formatVersion\": 24", "\"formatVersion\": 25").trim(), v25.trim());
            for word in ["\"held\"", "\"bar\"", "\"inChuck\"", "\"tailstock\"", "\"axis\""] {
                assert!(!v25.contains(word), "{word}");
            }
        }
    }
    let file: Value = serde_json::from_str(include_str!("../../../tests/fixtures/project-v25-axis.json")).unwrap();
    let base = &file["project"]["base"];
    assert_eq!((&base["held"], &base["inChuck"], &base["tailstock"], base.get("bar")), (&json!("axis"), &json!(15.0), &json!(true), None));
    assert_eq!(file["project"]["machine"]["axis"], json!({ "jawsFace": 43.5, "axisBelowTop": 81.0 }));
    assert_eq!(file["project"]["steps"][1]["task"], json!({ "type": "turn", "to": 90 }));
}

/// The text of a project with its JSON changed by `change`.
fn changed(p: &Project, change: impl Fn(&mut Value)) -> String {
    let mut file: Value = serde_json::from_str(&project_to_file_json(p)).unwrap();
    change(&mut file["project"]);
    serde_json::to_string_pretty(&file).unwrap()
}

/// The words a project file is refused in.
pub(super) fn refused(text: &str) -> String {
    match project_from_file_json(text) {
        Err(FileError::Invalid(said)) => {
            assert!(!said.contains("wood"), "{said}");
            said
        }
        other => panic!("{other:?}"),
    }
}

/// A bar's turn, `t` between two pockets, with its task as `task`.
fn with_turn(task: Value) -> String {
    changed(&bar(vec![pocket("a", 0, 1.0), to("t", 90.0), pocket("b", 0, 1.0)]), |p| p["steps"][1]["task"] = task.clone())
}

#[test]
fn how_the_stock_is_held_is_kept_and_written_back_as_it_was() {
    for held in [
        json!({ "held": "axis" }),
        json!({ "held": "axis", "lengthNotSaid": true }),
        json!({ "held": "axis", "farEnd": "tailstock" }),
        json!({ "held": "axis", "farEnd": "chuck" }),
        json!({ "held": "axis", "bar": "round", "farEnd": "chuck", "lengthNotSaid": true }),
    ] {
        let mut base = json!({ "thickness": 6.0, "material": "hardwood" });
        base.as_object_mut().unwrap().extend(held.as_object().unwrap().clone());
        let text = changed(&board(vec![pocket("a", 0, 1.0)]), |p| {
            p["base"] = base.clone();
            // A round bar is as thick as its page is deep.
            if held.get("bar").is_some() {
                p["base"]["thickness"] = json!(40.0);
            }
        });
        let read = project_from_file_json(&text).unwrap();
        assert!(read.base.held.on_axis());
        assert_eq!(project_to_file_json(&read).trim(), text.trim(), "{held}");
        assert_eq!(project_from_file_json(&project_to_file_json(&read)).unwrap(), read);
    }
    // What is said that is as if left out is read, and left out again.
    let text = changed(&bar(Vec::new()), |p| {
        p["base"]["bar"] = json!("rectangular");
        p["base"]["lengthNotSaid"] = json!(false);
        p["base"]["farEnd"] = json!(null);
    });
    assert_eq!(project_from_file_json(&text).unwrap(), bar(Vec::new()));
    let text = changed(&board(Vec::new()), |p| p["base"]["held"] = json!("bed"));
    assert_eq!(project_from_file_json(&text).unwrap(), board(Vec::new()));
}

#[test]
fn a_bars_fields_of_another_kind_are_refused_in_words() {
    for (key, value, words) in [
        ("held", json!("chuck"), "the stock is held on the \"bed\" or on the \"axis\""),
        ("held", json!(1), "the stock is held on the \"bed\" or on the \"axis\""),
        ("bar", json!("hexagonal"), "a bar on the 4th axis is \"round\" or \"rectangular\""),
        ("farEnd", json!("none"), "what the bar's far end is set up on is \"tailstock\" or \"chuck\", and is left out where it is free"),
        ("farEnd", json!(true), "what the bar's far end is set up on is \"tailstock\" or \"chuck\", and is left out where it is free"),
        ("lengthNotSaid", json!("yes"), "whether the bar's length between the jaws is not said is true or false"),
        // What a bar said before version 32: no number of it is read past.
        ("inChuck", json!(15), "\"inChuck\" is no longer said of a bar: its length is the material between the jaws"),
        ("inFarChuck", json!(0), "\"inFarChuck\" is no longer said of a bar"),
        ("tailstock", json!(false), "\"tailstock\" is no longer said of a bar"),
    ] {
        let said = refused(&changed(&bar(Vec::new()), |p| p["base"][key] = value.clone()));
        assert!(said.contains(words), "{key}: {said}");
    }
}

/// `bar`, `farEnd` and `lengthNotSaid` are of the axis alone.
#[test]
fn a_bars_fields_on_the_bed_are_refused() {
    for (key, value) in [("bar", json!("round")), ("bar", json!("rectangular")), ("farEnd", json!("chuck")), ("lengthNotSaid", json!(false))] {
        for held in [None, Some("bed")] {
            let said = refused(&changed(&board(Vec::new()), |p| {
                p["base"][key] = value.clone();
                if let Some(held) = held {
                    p["base"]["held"] = json!(held);
                }
            }));
            assert!(said.contains(&format!("the stock is held on the bed: \"{key}\" is said of a bar on the 4th axis alone")), "{said}");
        }
    }
}

/// An angle is kept within one turn, from 0 up to 360, and to a thousandth;
/// the four that are lies are read, and written back as `to`.
#[test]
fn a_turn_to_an_angle_is_read_within_one_turn_and_written_back() {
    for (given, kept, up, front) in [
        (json!(0), 0, Face::Top, Face::Front),
        (json!(90), 90, Face::Back, Face::Top),
        (json!(180), 180, Face::Bottom, Face::Back),
        (json!(270), 270, Face::Front, Face::Bottom),
        (json!(90.0), 90, Face::Back, Face::Top),
        (json!(360), 0, Face::Top, Face::Front),
        (json!(-90), 270, Face::Front, Face::Bottom),
        (json!(-360), 0, Face::Top, Face::Front),
        (json!(450), 90, Face::Back, Face::Top),
        (json!(359.9999), 0, Face::Top, Face::Front),
        (json!(89.9996), 90, Face::Back, Face::Top),
        (json!(-0.0001), 0, Face::Top, Face::Front),
    ] {
        let read = project_from_file_json(&with_turn(json!({ "type": "turn", "to": given }))).unwrap();
        let Task::Turn(turn) = read.steps[1].task else { panic!() };
        assert_eq!(turn.on_axis().unwrap().degrees(), f64::from(kept), "{given}");
        assert!(read.steps[1].task.turns_on_axis());
        assert_eq!((lies(&read)[2].up(), lies(&read)[2].front()), (up, front), "{given}");
        let written: Value = serde_json::from_str(&project_to_file_json(&read)).unwrap();
        assert_eq!(written["project"]["steps"][1]["task"], json!({ "type": "turn", "to": kept }), "{given}");
        assert_eq!(project_from_file_json(&project_to_file_json(&read)).unwrap(), read);
    }
}

/// A turn to an angle says where the bar is turned to, not by how much, and
/// is told from the turn by hand that takes the material there.
#[test]
fn a_turn_to_an_angle_counts_from_how_the_bar_first_lay() {
    let p = bar(vec![to("a", 90.0), to("b", 180.0), to("c", 180.0), to("d", 90.0), to("e", 0.0)]);
    let by = |angle| Lie::FIRST.turned(Turn::by(crate::turn::Axis::X, angle));
    assert_eq!(lies(&p), vec![by(90), by(180), by(180), by(90), Lie::FIRST]);
    let by_hand = Turn::by(crate::turn::Axis::X, 90);
    assert_ne!(Turn::to(90.0).unwrap(), by_hand);
    assert!(by_hand.on_axis().is_none() && !Task::Turn(by_hand).turns_on_axis() && !pocket("a", 0, 1.0).task.turns_on_axis());
    assert_eq!(Turn::to(270.0).unwrap().words(), "turned to 270°");
    assert_eq!(Angle::of(22.5).unwrap().to_string(), "22.5°");
    assert_eq!(serde_json::to_value(Angle::of(-0.5).unwrap()).unwrap(), json!(359.5));
    // The moves it is said as are from the lie before it.
    let said: Vec<Vec<u16>> = crate::turn::step_sides(&p).iter().map(|s| s.moves.as_ref().unwrap().iter().map(|m| m.angle).collect()).collect();
    assert_eq!(said, vec![vec![90], vec![90], vec![], vec![270], vec![270]]);
}

#[test]
fn a_turn_to_what_is_not_an_angle_is_refused_in_words() {
    for (task, words) in [
        (json!({ "type": "turn", "to": "90" }), "a turn's \"to\" is a number of degrees, as 90, not text or anything else"),
        (json!({ "type": "turn", "to": null }), "a turn's \"to\" is a number of degrees"),
        (json!({ "type": "turn", "to": [90] }), "a turn's \"to\" is a number of degrees"),
        (json!({ "type": "turn", "to": 90, "about": "x" }), "by hand, not both"),
        (json!({ "type": "turn", "to": 90, "angle": 90 }), "by hand, not both"),
        (json!({ "type": "turn", "to": 90, "about": "x", "angle": 90 }), "by hand, not both"),
        (json!({ "type": "turn", "to": 90, "moves": [{ "about": "x", "angle": 90 }] }), "by hand, not both"),
        (json!({ "type": "turn", "to": 180, "origin": { "hole": 0 } }), "takes no origin on a locator hole"),
        (json!({ "type": "turn", "to": 90, "speed": 1 }), "a turn on the 4th axis has \"to\" alone, not \"speed\""),
    ] {
        let said = refused(&with_turn(task.clone()));
        assert!(said.contains(words), "{task}: {said}");
    }
    assert!(Turn::to(f64::NAN).is_err() && Turn::to(f64::INFINITY).is_err());
}

/// One list never holds both kinds of turn, and neither kind stands where
/// the stock is held the other way, a suppressed one neither.
#[test]
fn a_turn_of_the_kind_the_stock_does_not_take_is_refused_on_reading() {
    let by_hand = [
        json!({ "type": "turn", "about": "x", "angle": 90 }),
        json!({ "type": "turn", "about": "y", "angle": 180, "origin": { "hole": 0 } }),
        json!({ "type": "turn", "moves": [{ "about": "x", "angle": 270 }, { "about": "z", "angle": 90 }] }),
    ];
    for task in &by_hand {
        assert_eq!(refused(&with_turn(task.clone())), format!("step \"t\": {BY_HAND_ON_AXIS}"));
    }
    let one = bar(vec![to("t", 90.0), crate::turn::tests::turn("h", crate::turn::Axis::X)]);
    assert_eq!(one.validate().unwrap_err(), format!("step \"h\": {BY_HAND_ON_AXIS}"));
    let mut bed = board(vec![crate::turn::tests::turn("h", crate::turn::Axis::X), to("t", 90.0)]);
    assert_eq!(refused(&project_to_file_json(&bed)), format!("step \"t\": {TO_ON_BED}"));
    bed.steps[1].suppressed = true;
    assert_eq!(refused(&project_to_file_json(&bed)), format!("step \"t\": {TO_ON_BED}"));
}

/// How wide a bar is refuses nothing, whatever the machine says it takes and
/// though it cannot turn within it: its steps warn (`swing`).
#[test]
fn a_bar_wider_than_the_module_takes_is_read() {
    for (deep, thick, widest) in [(92.0, 92.0, None), (92.5, 6.0, None), (40.0, 130.0, None), (40.0, 6.0, Some(39.0))] {
        let mut p = bar(Vec::new());
        p.design.as_mut().unwrap().height = deep;
        p.base.thickness = thick;
        p.machine.axis = widest.map(|widest| MachineAxis { widest_bar: Some(widest), ..MachineAxis::default() });
        assert_eq!(project_from_file_json(&project_to_file_json(&p)).unwrap(), p, "{deep} {thick}");
    }
}

/// A bar of 200 mm out of the jaws is taken and one of 201 is not, unless the
/// machine says it takes a longer one.
#[test]
fn a_bar_longer_than_the_module_takes_is_refused() {
    let mut p = sized(bar(Vec::new()));
    p.design.as_mut().unwrap().width = 200.0;
    assert!(project_from_file_json(&project_to_file_json(&p)).is_ok());
    p.design.as_mut().unwrap().width = 201.0;
    assert_eq!(refused(&project_to_file_json(&p)), "the bar is 201 mm out of the jaws, and the 4th axis takes one of 200 mm at most");
    p.machine.axis = Some(MachineAxis { longest_bar: Some(240.0), ..MachineAxis::default() });
    assert!(project_from_file_json(&project_to_file_json(&p)).is_ok());
    // On the bed a board is as long as it is.
    p.machine.axis = None;
    p.base.held = Held::Bed;
    assert!(p.validate().is_ok());
}

/// What the jaws take in counts with it, at both ends in two chucks and less
/// where the bar is on a step of theirs.
#[test]
fn what_the_jaws_take_in_counts_towards_the_longest_bar() {
    let two = |on: HeldOn, long: f64| {
        let mut p = bar(Vec::new());
        p.base.held = Held::Axis(Bar { far_end: Some(SetUpOn::Chuck), held_on: on, ..Bar::default() });
        p.machine.axis = Some(MachineAxis { far_end: Some(FarEnd::Chuck), ..MachineAxis::default() });
        p.design.as_mut().unwrap().width = long;
        p
    };
    for (on, takes) in [(HeldOn::Tip, 13.4), (HeldOn::Inner, 10.1), (HeldOn::Outer, 4.9)] {
        let most = 200.0 - 2.0 * takes;
        assert_eq!(two(on, most).validate(), Ok(()), "{on:?}");
        let over = format!("the bar is {} mm between the jaws and 200.01 mm with what the jaws take in, and the 4th axis takes one of 200 mm at most", said(most + 0.01));
        assert_eq!(two(on, most + 0.01).validate(), Err(over));
    }
    assert_eq!(two(HeldOn::Tip, 200.0).validate().unwrap_err(), "the bar is 200 mm between the jaws and 226.8 mm with what the jaws take in, and the 4th axis takes one of 200 mm at most");
    // In one chuck its jaws alone, on a tailstock as free.
    for (on, free) in [(None, "out of the jaws"), (Some(SetUpOn::Tailstock), "from the jaws to the tailstock")] {
        let mut p = two(HeldOn::Tip, 186.6);
        p.machine.axis = None;
        p.base.held.bar_mut().unwrap().far_end = on;
        assert_eq!(p.validate(), Ok(()));
        p.design.as_mut().unwrap().width = 186.7;
        assert_eq!(p.validate().unwrap_err(), format!("the bar is 186.7 mm {free} and 200.1 mm with what the jaws take in, and the 4th axis takes one of 200 mm at most"));
        // Of a length still to be said the page's own is all there is to ask.
        p.base.held.bar_mut().unwrap().length_not_said = true;
        p.design.as_mut().unwrap().width = 200.0;
        assert_eq!(p.validate(), Ok(()));
    }
}
