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

/// The bar of 60 mm with `base` and `axis` said too.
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
        for on in ["tailstock", "chuck"] {
            let (base, axis) = (json!({ "farEnd": on }), json!({ "farEnd": far_end, "farChuckDiameter": 48.5 }));
            let read = project_from_file_json(&with(base, axis.clone())).unwrap();
            let text = project_to_file_json(&read);
            let written: Value = serde_json::from_str(&text).unwrap();
            assert_eq!((&written["formatVersion"], &written["project"]["machine"]["axis"]), (&json!(PROJECT_FORMAT_VERSION), &axis));
            assert_eq!(written["project"]["base"]["farEnd"], json!(on));
            assert_eq!(project_from_file_json(&text).unwrap(), read);
        }
    }
    let text = project_to_file_json(&bar(Vec::new()));
    assert!(!text.contains("farEnd") && !text.contains("lengthNotSaid") && !text.contains("farChuckDiameter"));
    let read = project_from_file_json(&with(json!({ "farEnd": null }), json!({ "farEnd": null }))).unwrap();
    assert_eq!((read.base.held.bar().unwrap().far_end, module_of(&read).far_end), (None, FarEnd::Tailstock));
}

#[test]
fn what_cannot_be_at_the_far_end_is_refused_in_words() {
    let words = "the 4th axis: what is at the far end of its module is \"tailstock\", \"chuck\" or \"none\"";
    for wrong in [json!("Chuck"), json!(""), json!("nothing"), json!(1), json!(true), json!(["chuck"])] {
        let said = refused(&with(json!({}), json!({ "farEnd": wrong })));
        assert!(said.contains(words) && !said.contains("expected"), "{said}");
    }
}

/// The header says how long the bar is free and between what, written as it
/// stands, and nothing of what the jaws hold.
#[test]
fn the_header_says_between_what_the_bar_is_free() {
    let line = |p: &Project| {
        let gcode = whole(p).gcode;
        assert!(gcode.lines().all(|line| line.len() <= MAX_LINE_LENGTH) && lint_on_axis(&gcode).is_empty());
        assert!(!gcode.contains("in the chuck") && !gcode.contains("in the second chuck"), "{gcode}");
        gcode.lines().find(|line| line.starts_with("(Bar: ")).unwrap().to_string()
    };
    let p = turned_bar(all_round());
    assert_eq!(line(&in_second(p.clone(), 6.5)), "(Bar: rectangular, 53.54 mm between the jaws, 44.03 wide, 16.02 thick)");
    assert_eq!(line(&p), "(Bar: rectangular, 60.04 mm out of the jaws, 44.03 wide, 16.02 thick)");
    let mut on_tailstock = p.clone();
    on_tailstock.base.held.bar_mut().unwrap().far_end = Some(SetUpOn::Tailstock);
    assert_eq!(line(&on_tailstock), "(Bar: rectangular, 60.04 mm from the jaws to the tailstock, 44.03 wide, 16.02 thick)");
    // The longest numbers there are.
    let long = "Bar: rectangular, 1123.456 mm from the jaws to the tailstock, 1123.456 wide, 1123.456 thick";
    assert!(long.len() + 2 <= MAX_LINE_LENGTH && comment_line(long) == format!("({long})"));
}
