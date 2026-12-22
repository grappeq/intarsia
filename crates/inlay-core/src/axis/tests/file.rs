//! The project file of version 25: a bar on the 4th axis, a turn to an
//! angle, and the machine's module.

use serde_json::{json, Value};

use super::*;
use crate::file::FileError;
use crate::project::tests::*;
use crate::project::{project_from_file_json, project_to_file_json, PROJECT_FORMAT_VERSION};
use crate::turn::{lies, Face, Lie};

/// A bar on the axis, on the tailstock, cut at four angles, with two of the
/// module's sizes typed: what the version 25 fixture holds.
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
    p.base.held = Held::Axis(Bar { in_chuck: Some(15.0), tailstock: true, ..Bar::default() });
    p.machine.axis = Some(MachineAxis { jaws_face: Some(43.5), axis_below_top: Some(81.0), ..MachineAxis::default() });
    p.validate().unwrap();
    p
}

/// Version 25 holds a bar on the 4th axis. The fixtures load as the samples
/// and are written back as they were; a version 24 file becomes the same but
/// for the version. The one test of this version's fixtures: to renumber it,
/// rename the fixtures and the numbers here.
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
        assert_eq!(project_to_file_json(&project).trim(), v25.trim());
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
    assert_eq!(PROJECT_FORMAT_VERSION, 25);
}

/// The text of a project with its JSON changed by `change`.
fn changed(p: &Project, change: impl Fn(&mut Value)) -> String {
    let mut file: Value = serde_json::from_str(&project_to_file_json(p)).unwrap();
    change(&mut file["project"]);
    serde_json::to_string_pretty(&file).unwrap()
}

/// The words a project file is refused in.
fn refused(text: &str) -> String {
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
        json!({ "held": "axis", "inChuck": 15.5 }),
        json!({ "held": "axis", "inChuck": 0.0 }),
        json!({ "held": "axis", "inChuck": 20.0, "tailstock": true }),
    ] {
        let mut base = json!({ "thickness": 6.0, "material": "hardwood" });
        base.as_object_mut().unwrap().extend(held.as_object().unwrap().clone());
        let text = changed(&board(vec![pocket("a", 0, 1.0)]), |p| p["base"] = base.clone());
        let read = project_from_file_json(&text).unwrap();
        assert!(read.base.held.on_axis());
        assert_eq!(project_to_file_json(&read).trim(), text.trim(), "{held}");
        assert_eq!(project_from_file_json(&project_to_file_json(&read)).unwrap(), read);
    }
    // What is said that is as if left out is read, and left out again.
    let text = changed(&bar(Vec::new()), |p| {
        p["base"]["bar"] = json!("rectangular");
        p["base"]["tailstock"] = json!(false);
    });
    assert_eq!(project_from_file_json(&text).unwrap(), bar(Vec::new()));
    let text = changed(&board(Vec::new()), |p| p["base"]["held"] = json!("bed"));
    assert_eq!(project_from_file_json(&text).unwrap(), board(Vec::new()));
    // The length in the jaws left out is not said, never 0.
    let text = changed(&bar(Vec::new()), |p| {
        p["base"].as_object_mut().unwrap().remove("inChuck");
    });
    assert_eq!(project_from_file_json(&text).unwrap().base.held.bar().unwrap().in_chuck, None);
}

#[test]
fn a_bars_fields_of_another_kind_are_refused_in_words() {
    for (key, value, words) in [
        ("held", json!("chuck"), "the stock is held on the \"bed\" or on the \"axis\""),
        ("held", json!(1), "the stock is held on the \"bed\" or on the \"axis\""),
        ("bar", json!("hexagonal"), "a bar on the 4th axis is \"round\" or \"rectangular\""),
        ("inChuck", json!("15"), "how much of the bar is in the chuck is a number of mm"),
        ("tailstock", json!("yes"), "whether the bar's free end is on the tailstock is true or false"),
    ] {
        let said = refused(&changed(&bar(Vec::new()), |p| p["base"][key] = value.clone()));
        assert!(said.contains(words), "{key}: {said}");
    }
}

/// `bar`, `inChuck` and `tailstock` are of the axis alone.
#[test]
fn a_bars_fields_on_the_bed_are_refused() {
    for (key, value) in [("bar", json!("round")), ("bar", json!("rectangular")), ("inChuck", json!(0)), ("tailstock", json!(false))] {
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
fn a_turn_to_what_is_not_an_angle_built_is_refused_in_words() {
    for (task, words) in [
        (json!({ "type": "turn", "to": 30 }), "a turn of the 4th axis to 30° is not built yet: a bar is turned to 0, 90, 180 or 270 degrees"),
        (json!({ "type": "turn", "to": 90.001 }), "to 90.001° is not built yet"),
        (json!({ "type": "turn", "to": -22.5 }), "to 337.5° is not built yet"),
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

#[test]
fn a_round_bar_is_refused_and_one_whose_page_is_not_its_diameter_says_so() {
    let mut p = bar(Vec::new());
    p.base.held = Held::Axis(Bar { shape: BarShape::Round, in_chuck: Some(15.0), tailstock: false });
    assert_eq!(
        refused(&project_to_file_json(&p)),
        "a round bar's page is as deep as its diameter: the page is 40 mm deep and the bar 6 mm across"
    );
    p.base.thickness = 40.0;
    let text = project_to_file_json(&p);
    assert!(text.contains("\"bar\": \"round\""));
    assert_eq!(refused(&text), "a round bar on the 4th axis is not built yet: only a rectangular one is");
}

/// The bar is 60 mm long.
#[test]
fn a_stretch_in_the_chuck_that_leaves_nothing_out_is_refused() {
    let with = |length: f64| changed(&bar(Vec::new()), |p| p["base"]["inChuck"] = json!(length));
    assert!(project_from_file_json(&with(59.9)).is_ok());
    for length in [60.0, 75.5] {
        assert!(refused(&with(length)).contains("mm of the bar are in the chuck and the bar is 60 mm long"), "{length}");
    }
    assert_eq!(refused(&with(-1.0)), "how much of the bar is in the chuck must be 0 mm or more");
    // The length is the page's as it is scaled.
    let mut p = bar(Vec::new());
    p.design.as_mut().unwrap().scale = 0.25;
    assert!(p.validate().unwrap_err().contains("the bar is 15 mm long"));
}

/// Neither side of a bar is wider than the module takes, its page's depth
/// nor its thickness: 92 mm, or what the machine says. Of the diagonal
/// nothing is said yet: a bar of 92 by 92 is read.
#[test]
fn a_bar_with_a_side_wider_than_the_module_takes_is_refused() {
    let read = |deep: f64, thick: f64, widest: Option<f64>| {
        let mut p = bar(Vec::new());
        p.design.as_mut().unwrap().height = deep;
        p.base.thickness = thick;
        p.machine.axis = widest.map(|widest| MachineAxis { widest_bar: Some(widest), ..MachineAxis::default() });
        project_to_file_json(&p)
    };
    for (deep, thick, widest) in [(92.0, 92.0, None), (92.0, 6.0, None), (120.0, 6.0, Some(120.0)), (40.0, 50.0, Some(50.0))] {
        assert!(project_from_file_json(&read(deep, thick, widest)).is_ok(), "{deep} {thick}");
    }
    let least = "and the 4th axis takes one of";
    assert_eq!(refused(&read(92.5, 6.0, None)), format!("the bar is 92.5 mm deep, {least} 92 mm across at most"));
    assert_eq!(refused(&read(40.0, 93.0, None)), format!("the bar is 93 mm thick, {least} 92 mm across at most"));
    assert_eq!(refused(&read(40.0, 6.0, Some(39.0))), format!("the bar is 40 mm deep, {least} 39 mm across at most"));
    // The depth is the page's as it is scaled.
    let mut p = bar(Vec::new());
    p.design.as_mut().unwrap().scale = 2.5;
    assert_eq!(p.validate().unwrap_err(), format!("the bar is 100 mm deep, {least} 92 mm across at most"));
    // On the bed a board is as wide as it is.
    p.base.held = Held::Bed;
    assert!(p.validate().is_ok());
}

/// A bar of 200 mm is taken and one of 201 is not, unless the machine says
/// it takes a longer one.
#[test]
fn a_bar_longer_than_the_module_takes_is_refused() {
    let mut p = bar(Vec::new());
    p.design.as_mut().unwrap().width = 200.0;
    assert!(project_from_file_json(&project_to_file_json(&p)).is_ok());
    p.design.as_mut().unwrap().width = 201.0;
    assert_eq!(refused(&project_to_file_json(&p)), "the bar is 201 mm long, and the 4th axis takes one of 200 mm at most");
    p.machine.axis = Some(MachineAxis { longest_bar: Some(240.0), ..MachineAxis::default() });
    assert!(project_from_file_json(&project_to_file_json(&p)).is_ok());
    // On the bed a board is as long as it is.
    p.machine.axis = None;
    p.base.held = Held::Bed;
    assert!(p.validate().is_ok());
}
