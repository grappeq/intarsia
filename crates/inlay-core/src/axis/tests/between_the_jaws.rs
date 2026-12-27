//! What a bar's project from before version 32 becomes: every cut where it was on
//! the bar, and no bar cut that was refused.
//!
//! `tests/fixtures/bars-v31.json` holds projects as version 31 wrote them, each with
//! the hash of the moves its one file had then, made by the core of that version: a
//! bar 150 long between what holds it, in every way of holding and with each far
//! end, a round one, and drawings scaled and mirrored. On each a shape that is no
//! rectangle is pocketed from 30 on along the bar and one with a hole in it from 80,
//! and the bar is faced turned over and at a slant.

use std::collections::BTreeSet;

use serde_json::{json, Map, Value};

use super::file::{refused, sample_on_the_axis};
use super::was::{was_held, Far};
use super::*;
use crate::build::tests::golden::sha256_hex;
use crate::project::{project_from_file_json, project_to_file_json, PROJECT_FORMAT_VERSION};
use crate::timeline::timeline;
use crate::turn::refusals;
use crate::turn::tests::flat::{flat_bar, flat_part};
use crate::turn::Face;

/// The kept projects by their names, each with the hash of its moves.
fn kept() -> Vec<(String, String, Project)> {
    let kept: Map<String, Value> = serde_json::from_str(include_str!("../../../tests/fixtures/bars-v31.json")).unwrap();
    let read = |of: &Value| {
        assert_eq!(of["file"]["formatVersion"], json!(31));
        project_from_file_json(&of["file"].to_string()).unwrap()
    };
    kept.iter().map(|(name, of)| (name.clone(), of["moves"].as_str().unwrap().to_string(), read(of))).collect()
}

/// The lines of the one file of `p` that are no comment.
fn moves_of(p: &Project) -> String {
    let t = timeline(p).unwrap();
    let [file] = t.files.as_slice() else { panic!("{}", t.files.len()) };
    let gcode = &file.built.as_ref().unwrap_or_else(|| panic!("{:?}", t.steps.iter().map(|went| &went.errors).collect::<Vec<_>>())).gcode;
    gcode.lines().filter(|line| !line.is_empty() && !line.starts_with('(')).map(|line| format!("{line}\n")).collect()
}

#[test]
fn a_saved_bar_is_cut_where_it_was() {
    let all = kept();
    assert_eq!(all.len(), 14);
    for (name, hash, p) in &all {
        let moves = moves_of(p);
        assert_eq!(&sha256_hex(moves.as_bytes()), hash, "{name}");
        assert_eq!(moves, moves_of(p), "{name}");
        // As it is written now it is the same project.
        assert_eq!(&project_from_file_json(&project_to_file_json(p)).unwrap(), p, "{name}");
        // What was between the jaws is all there is.
        let design = p.design.as_ref().unwrap();
        assert!((design.placed_size().0 - 150.0).abs() < 1e-9, "{name}");
        let least = |id: u32| design.placed_regions(&[id])[0].outer.iter().map(|at| at[0]).fold(f64::INFINITY, f64::min);
        assert!((least(0) - 30.0).abs() < 1e-9 && (least(1) - 80.0).abs() < 1e-9, "{name}");
    }
}

/// The way the jaws hold the bar moves no cut on it: the length between them and
/// what is drawn there are the same, and so are the files.
#[test]
fn the_way_of_holding_moves_no_cut() {
    let all = kept();
    for end in ["chuck", "tailstock", "none"] {
        let of: Vec<_> = all.iter().filter(|(name, ..)| name.split_once(' ').is_some_and(|(at, on)| at == end && ["tip", "inner", "outer"].contains(&on))).collect();
        assert_eq!(of.len(), 3);
        assert_eq!(of.iter().map(|(_, hash, _)| hash).collect::<BTreeSet<_>>().len(), 1, "{end}");
        let mut p = of[0].2.clone();
        for on in [HeldOn::Inner, HeldOn::Outer] {
            p.base.held.bar_mut().unwrap().held_on = on;
            assert_eq!(sha256_hex(moves_of(&p).as_bytes()), of[0].1);
        }
        // In the file too it is cut from 30 off the tips on, which stand on the jaws'
        // face: the slanting end of its shape keeps the 6 mm mill's middle 33 off and a hair.
        let tips = module_of(&p).jaws_face;
        let gcode = crate::build::build(&p, "pocket", crate::build::Part::Pocket).unwrap().gcode;
        let xs = gcode.lines().filter(|line| line.starts_with('G')).flat_map(|line| line.split(' ')).filter_map(|word| word.strip_prefix('X')?.parse::<f64>().ok());
        let least = xs.fold(f64::INFINITY, f64::min) - tips;
        assert!((33.0..33.4).contains(&least), "{end}: {least}");
    }
    // Held at its far end the bar is faced off what holds it, and free past its end.
    let at = |end: &str| all.iter().find(|(name, ..)| *name == format!("{end} tip")).unwrap().1.clone();
    assert!(at("chuck") == at("tailstock") && at("none") != at("chuck"));
}

/// `p`, drawn from the jaws' tips, as version 31 wrote it, `near` and
/// `far` of the bar said to be in the chucks and its far end `held`.
fn saved(p: &Project, near: Option<f64>, far: Option<f64>, held: bool) -> Value {
    let mut file: Value = serde_json::from_str(&project_to_file_json(p)).unwrap();
    file["formatVersion"] = json!(31);
    let base = file["project"]["base"].as_object_mut().unwrap();
    for gone in ["farEnd", "lengthNotSaid"] {
        base.remove(gone);
    }
    if let Some(near) = near {
        base.insert("inChuck".into(), json!(near));
    }
    if let Some(far) = far {
        base.insert("inFarChuck".into(), json!(far));
    }
    if held {
        base.insert("tailstock".into(), json!(true));
    }
    file
}

fn read(file: &Value) -> Project {
    project_from_file_json(&file.to_string()).unwrap()
}

/// Why version 31 of `file` is not read, by the step that makes it the next.
fn not_read(file: &Value) -> String {
    refused(&file.to_string()).strip_prefix("upgrading from format 31: ").unwrap().to_string()
}

fn has(mut p: Project, far_end: Option<FarEnd>) -> Project {
    p.machine.axis.get_or_insert_default().far_end = far_end;
    p
}

/// A part with a hole and its shapes seen from a face and at a slant, whose areas
/// are kept beside their outlines: all of it moves with the bar.
#[test]
fn a_part_and_all_its_shapes_move_with_the_bar() {
    for degrees in [0.0, 30.0] {
        let part = flat_part(degrees);
        let p = flat_bar(&part, &[Face::Top, Face::Back], &[30.0], vec![pocket("cut", 100, 1.0)]);
        let regions = &p.design.as_ref().unwrap().regions;
        assert!(regions.iter().any(|r| !r.holes.is_empty()) && regions.iter().any(|r| r.feature.as_ref().is_some_and(|f| !f.areas.is_empty())));
        for (end, far) in [(FarEnd::Chuck, Far::Chuck(4.9)), (FarEnd::Tailstock, Far::Tailstock), (FarEnd::Nothing, Far::Free)] {
            let p = has(p.clone(), Some(end));
            let now = read(&saved(&p, Some(13.4), (end == FarEnd::Chuck).then_some(4.9), far != Far::Free));
            let mut want = p.clone();
            was_held(&mut want, BarShape::Rectangular, 13.4, far);
            // As it is read from its own file.
            let want = project_from_file_json(&project_to_file_json(&want)).unwrap();
            assert_eq!(now, want, "{degrees} {end:?}");
            assert!((now.design.as_ref().unwrap().models[0].at[0] - (p.design.as_ref().unwrap().models[0].at[0] - 13.4)).abs() < 1e-9);
        }
    }
}

/// The version 25 fixture's bar as version 32 holds it. The fixture is written from
/// here with `write_the_fixture`.
#[test]
fn version_32_holds_the_length_between_the_jaws() {
    let v32 = include_str!("../../../tests/fixtures/project-v32-bar.json");
    let file: Value = serde_json::from_str(v32).unwrap();
    assert_eq!(file["project"]["base"], json!({ "thickness": 6.0, "material": "hardwood", "held": "axis", "farEnd": "tailstock" }));
    let p = project_from_file_json(v32).unwrap();
    assert_eq!(p, sample_on_the_axis());
    assert_eq!(p, project_from_file_json(include_str!("../../../tests/fixtures/project-v25-axis.json")).unwrap());
    let now = v32.replace("\"formatVersion\": 32", &format!("\"formatVersion\": {PROJECT_FORMAT_VERSION}"));
    assert_eq!(project_to_file_json(&p).trim(), now.trim());
}

#[test]
#[ignore]
fn write_the_fixture() {
    let to = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/project-v32-bar.json");
    std::fs::write(to, project_to_file_json(&sample_on_the_axis()) + "\n").unwrap();
}

/// A bar 100 long pocketed near its middle, on a machine that has `far_end`.
fn bar_of_a_hundred(far_end: Option<FarEnd>) -> Project {
    let mut p = sized(bar(vec![pocket("cut", 0, 1.0)]));
    p.design.as_mut().unwrap().width = 100.0;
    let axis = p.machine.axis.as_mut().unwrap();
    axis.far_chuck_diameter = axis.chuck_diameter;
    has(p, far_end)
}

const TWO: Option<FarEnd> = Some(FarEnd::Chuck);

/// What the bar is after the migration, and how long.
fn becomes(file: &Value) -> (Bar, f64, Vec<String>) {
    let p = read(file);
    (*p.base.held.bar().unwrap(), p.design.as_ref().unwrap().placed_size().0, refusals(&p, 0))
}

fn not_said(far_end: Option<SetUpOn>) -> Bar {
    Bar { far_end, length_not_said: true, ..Bar::default() }
}

/// Where what a chuck held was not said no step was cut, and none is now: the
/// length is to be said. What was said is off it all the same.
#[test]
fn a_hold_that_was_not_said_leaves_the_length_to_be_said() {
    for (has, near, far, held, on, long) in [
        (None, None, None, false, None, 100.0),
        (None, None, None, true, Some(SetUpOn::Tailstock), 100.0),
        (TWO, None, Some(4.9), true, Some(SetUpOn::Chuck), 95.1),
        (TWO, Some(13.4), None, true, Some(SetUpOn::Chuck), 86.6),
        (TWO, None, None, true, Some(SetUpOn::Chuck), 100.0),
    ] {
        let p = bar_of_a_hundred(has);
        assert_eq!(becomes(&saved(&p, near, far, held)), (not_said(on), long, vec![LENGTH_NOT_SAID.to_string()]), "{has:?} {near:?} {far:?}");
    }
    // Said, it is cut.
    let (bar, long, refused) = becomes(&saved(&bar_of_a_hundred(TWO), Some(13.4), Some(4.9), true));
    assert_eq!((bar, long, refused), (Bar { far_end: Some(SetUpOn::Chuck), ..Bar::default() }, 81.7, Vec::new()));
}

/// So much of it in a second chuck and its far end free at once: refused before,
/// whatever the machine has, and refused now.
#[test]
fn a_bar_that_contradicted_itself_is_refused_still() {
    for has in [None, Some(FarEnd::Tailstock), Some(FarEnd::Nothing), TWO] {
        for far in [0.0, 10.0, 98.0] {
            let (bar, _, refused) = becomes(&saved(&bar_of_a_hundred(has), Some(2.0), Some(far), false));
            assert_eq!((bar, refused), (not_said(Some(SetUpOn::Chuck)), vec![LENGTH_NOT_SAID.to_string()]), "{has:?} {far}");
        }
    }
}

/// A bar in a second chuck that the machine does not have, a tailstock or nothing
/// there, was refused and is; and one on a tailstock whose machine has nothing.
#[test]
fn a_bar_and_a_machine_that_did_not_agree_are_refused_still() {
    for has in [None, Some(FarEnd::Tailstock), Some(FarEnd::Nothing)] {
        let (bar, long, refused) = becomes(&saved(&bar_of_a_hundred(has), Some(2.0), Some(10.0), true));
        assert_eq!((bar, long), (Bar { far_end: Some(SetUpOn::Chuck), ..Bar::default() }, 88.0));
        assert!(refused.len() == 1 && refused[0].starts_with("The bar was set up in a second chuck, and the machine's settings have "), "{refused:?}");
    }
    assert_eq!(becomes(&saved(&bar_of_a_hundred(Some(FarEnd::Nothing)), Some(2.0), None, true)).2, [NO_FAR_END]);
    // Free beside a second chuck.
    assert_eq!(becomes(&saved(&bar_of_a_hundred(TWO), Some(2.0), None, false)).2, [NOT_IN_SECOND_CHUCK]);
}

/// A bar whose chucks were said to hold all of it was refused as it was read, and
/// is in the same words. Where the machine had no second chuck it was read, and no
/// step of it cut.
#[test]
fn a_bar_too_short_for_what_held_it_is_not_opened_as_one_that_cuts() {
    let said = |has: Option<FarEnd>, near: f64, far: Option<f64>, held: bool| saved(&bar_of_a_hundred(has), Some(near), far, held);
    for near in [100.0, 130.5] {
        assert_eq!(not_read(&said(None, near, None, false)), format!("{near} mm of the bar are in the chuck and the bar is 100 mm long: nothing of it sticks out to be cut"));
    }
    for far in [85.0, 120.0] {
        assert_eq!(
            not_read(&said(TWO, 15.0, Some(far), true)),
            format!("15 mm of the bar are in the chuck and {far} mm in the second chuck, and the bar is 100 mm long: nothing of it is left between them to be cut")
        );
    }
    let (bar, long, refused_now) = becomes(&saved(&bar_of_a_hundred(None), Some(15.0), Some(90.0), true));
    assert_eq!((bar, long, refused_now), (not_said(Some(SetUpOn::Chuck)), 85.0, vec![LENGTH_NOT_SAID.to_string()]));
}

/// Reversed, a bar further in than the step its end stands on was not cut.
#[test]
fn a_bar_said_to_be_further_in_than_the_jaws_take_is_not_cut() {
    let mut p = bar_of_a_hundred(TWO);
    let axis = p.machine.axis.as_mut().unwrap();
    (axis.jaws, axis.chuck_diameter, axis.far_chuck_diameter) = (None, None, None);
    for (on, takes) in [(HeldOn::Inner, 10.1), (HeldOn::Outer, 4.9)] {
        p.base.held.bar_mut().unwrap().held_on = on;
        for (near, far, cut) in [(takes, takes, true), (takes + 0.1, takes, false), (takes, takes + 0.1, false), (0.0, 1.0, true)] {
            let refused = becomes(&saved(&p, Some(near), Some(far), true)).2;
            assert_eq!(refused, if cut { Vec::new() } else { vec![LENGTH_NOT_SAID.to_string()] }, "{on:?} {near} {far}");
        }
    }
}

/// A bar longer than the 4th axis takes was not read and is not. One that is only
/// so with what the jaws take in, more than was said to be in them, is opened, and
/// asks for its length.
#[test]
fn a_bar_too_long_with_what_the_jaws_take_in_is_opened_and_not_cut() {
    let with = |long: f64, near: f64| {
        let mut p = bar_of_a_hundred(None);
        p.machine.axis = None;
        p.design.as_mut().unwrap().width = long;
        saved(&p, Some(near), None, false)
    };
    assert_eq!(not_read(&with(201.0, 13.4)), "the bar is 201 mm long, and the 4th axis takes one of 200 mm at most");
    assert_eq!(becomes(&with(200.0, 13.4)), (Bar::default(), 186.6, Vec::new()));
    assert_eq!(becomes(&with(200.0, 5.0)), (not_said(None), 195.0, vec![LENGTH_NOT_SAID.to_string()]));
}

#[test]
fn what_is_no_length_is_refused_in_words() {
    let p = bar_of_a_hundred(TWO);
    let with = |key: &str, value: Value| {
        let mut file = saved(&p, Some(13.4), Some(4.9), true);
        file["project"]["base"][key] = value;
        not_read(&file)
    };
    assert!(with("inChuck", json!("15")).contains("how much of the bar is in the chuck is a number of mm"));
    assert!(with("inFarChuck", json!(false)).contains("how much of the bar is in the second chuck is a number of mm"));
    assert_eq!(with("inChuck", json!(-1.0)), "how much of the bar is in the chuck must be 0 mm or more");
    assert_eq!(with("inFarChuck", json!(-0.1)), "how much of the bar is in the second chuck must be 0 mm or more");
    assert!(with("tailstock", json!("yes")).contains("whether the bar's free end is on the tailstock is true or false"));
}

/// Of a board nothing changes but the version.
#[test]
fn a_board_is_as_it_was() {
    let p = crate::project::tests::sample_with_outline_shapes();
    let mut file: Value = serde_json::from_str(&project_to_file_json(&p)).unwrap();
    file["formatVersion"] = json!(31);
    let mut now = crate::axis::between_the_jaws(file.clone()).unwrap();
    assert_eq!(now["formatVersion"], json!(32));
    now["formatVersion"] = json!(31);
    assert_eq!(now, file);
    // A bar's old fields said of a board are still refused, by the board's own words.
    file["project"]["base"]["inChuck"] = json!(0);
    assert!(refused(&file.to_string()).contains("\"inChuck\" is no longer said of a bar"));
}
