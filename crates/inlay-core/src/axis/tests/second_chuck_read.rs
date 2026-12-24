//! What the project file holds of a second chuck: read, written back and
//! refused in words, and what a file's header says of it.

use serde_json::{json, Value};

use super::file::refused;
use super::run::{all_round, turned_bar};
use super::second_chuck::in_second;
use super::words::whole;
use super::*;
use crate::post::carvera::{comment_line, lint_on_axis, MAX_LINE_LENGTH};
use crate::project::{project_from_file_json, project_to_file_json, PROJECT_FORMAT_VERSION};

/// The bar of 60 mm, 15 of it in the chuck, with `base` and `axis` said too.
fn with(base: Value, axis: Value) -> String {
    let mut file: Value = serde_json::from_str(&project_to_file_json(&bar(Vec::new()))).unwrap();
    for (key, value) in base.as_object().unwrap() {
        file["project"]["base"][key] = value.clone();
    }
    file["project"]["machine"]["axis"] = axis;
    file.to_string()
}

/// Kept in the project's file as they are typed, and none of it written where none is
/// said.
#[test]
fn what_is_said_of_the_far_end_is_read_and_written_back() {
    for far_end in ["tailstock", "chuck", "none"] {
        let (base, axis) = (json!({ "tailstock": true, "inFarChuck": 12.5 }), json!({ "farEnd": far_end, "farChuckDiameter": 48.5 }));
        let read = project_from_file_json(&with(base, axis.clone())).unwrap();
        let text = project_to_file_json(&read);
        let written: Value = serde_json::from_str(&text).unwrap();
        assert_eq!((&written["formatVersion"], &written["project"]["machine"]["axis"]), (&json!(PROJECT_FORMAT_VERSION), &axis));
        assert_eq!((&written["project"]["base"]["inFarChuck"], &written["project"]["base"]["tailstock"]), (&json!(12.5), &json!(true)));
        assert_eq!(project_from_file_json(&text).unwrap(), read);
    }
    let text = project_to_file_json(&bar(Vec::new()));
    assert!(!text.contains("inFarChuck") && !text.contains("farEnd") && !text.contains("farChuckDiameter"));
    let read = project_from_file_json(&with(json!({ "inFarChuck": null }), json!({ "farEnd": null }))).unwrap();
    assert_eq!((read.base.held.bar().unwrap().in_far_chuck, module_of(&read).far_end), (None, FarEnd::Tailstock));
}

#[test]
fn what_cannot_be_at_the_far_end_is_refused_in_words() {
    let words = "the 4th axis: what is at the far end of its module is \"tailstock\", \"chuck\" or \"none\"";
    for wrong in [json!("Chuck"), json!(""), json!("nothing"), json!(1), json!(true), json!(["chuck"])] {
        let said = refused(&with(json!({}), json!({ "farEnd": wrong })));
        assert!(said.contains(words) && !said.contains("expected"), "{said}");
    }
    for wrong in [json!("12"), json!(false)] {
        assert!(refused(&with(json!({ "inFarChuck": wrong }), json!({}))).contains("how much of the bar is in the second chuck is a number of mm"));
    }
    assert_eq!(refused(&with(json!({ "inFarChuck": -0.1 }), json!({}))), "how much of the bar is in the second chuck must be 0 mm or more");
}

#[test]
fn how_much_is_in_the_second_chuck_is_not_said_on_the_bed() {
    let mut file: Value = serde_json::from_str(&project_to_file_json(&board(Vec::new()))).unwrap();
    file["project"]["base"]["inFarChuck"] = json!(0);
    assert!(refused(&file.to_string()).contains("the stock is held on the bed: \"inFarChuck\" is said of a bar on the 4th axis alone"));
}

/// Two stretches held that leave nothing between them, where the machine has
/// a second chuck; with another thing there, or the far end free, the project
/// is read (its steps are refused: `second_chuck_contradicted`).
#[test]
fn two_stretches_that_leave_nothing_between_them_are_refused() {
    for far_end in ["tailstock", "chuck", "none"] {
        let at = |far: f64, held: bool| with(json!({ "tailstock": held, "inFarChuck": far }), json!({ "farEnd": far_end }));
        assert!(project_from_file_json(&at(44.9, true)).is_ok());
        for far in [45.0, 70.0] {
            assert!(project_from_file_json(&at(far, false)).is_ok());
            if far_end != "chuck" {
                assert!(project_from_file_json(&at(far, true)).is_ok());
                continue;
            }
            assert_eq!(
                refused(&at(far, true)),
                format!("15 mm of the bar are in the chuck and {far} mm in the second chuck, and the bar is 60 mm long: nothing of it is left between them to be cut")
            );
        }
    }
}

/// The header says what each chuck holds and what is between them, written as
/// it stands, and with a tailstock or a free end what it said.
#[test]
fn the_header_says_what_is_in_the_second_chuck() {
    let line = |p: &Project| {
        let gcode = whole(p).gcode;
        assert!(gcode.lines().all(|line| line.len() <= MAX_LINE_LENGTH) && lint_on_axis(&gcode).is_empty());
        gcode.lines().find(|line| line.contains("of it in the chuck")).unwrap().to_string()
    };
    let p = turned_bar(all_round());
    assert_eq!(line(&in_second(p.clone(), 6.5)), "(2 mm of it in the chuck, 6.5 mm of it in the second chuck, 51.54 mm between the jaws)");
    let mut on_tailstock = p.clone();
    on_tailstock.base.held.bar_mut().unwrap().tailstock = true;
    for p in [&p, &on_tailstock] {
        assert_eq!(line(p), "(2 mm of it in the chuck, 58.04 mm out of the jaws)");
    }
    // The longest numbers there are.
    let long = "123.456 mm of it in the chuck, 123.456 mm of it in the second chuck, 753.088 mm between the jaws";
    assert!(long.len() + 2 <= MAX_LINE_LENGTH && comment_line(long) == format!("({long})"));
}
