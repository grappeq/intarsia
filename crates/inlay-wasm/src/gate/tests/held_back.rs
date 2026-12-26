//! A file that is given out below a step whose own file is held back says so in every call
//! of the page that gives it: the flat of a list with a profile above it. The rules are in
//! `inlay-core/src/timeline/held_back.rs`.

use super::*;
use crate::round_maps::scene::{hand_over, lathe, step, turned, whole_list};

const LINE: &str = "\"round\" above is not given out, and this step was checked as if its file had been cut.";

/// The lines of a given-out file that say on what a step was checked.
fn said(built: &Value) -> Vec<&str> {
    assert!(built["gcode"].as_str().unwrap().len() > 100 && built.get("notGivenOut").is_none(), "{built}");
    built["warnings"].as_array().unwrap().iter().filter_map(Value::as_str).filter(|line| line.contains("was checked as if")).collect()
}

#[test]
fn the_flat_below_a_profile_says_what_it_was_checked_on() {
    let project = whole_list();
    hand_over(&project);
    let text = project.to_string();
    let own = parsed(&preview_part_now(&text, "flat", "pocket").ok().unwrap().info());
    assert_eq!(said(&own["built"]), [LINE]);
    let saved = parsed(&export_steps_now(&text, r#"["flat"]"#).unwrap());
    assert_eq!(said(&saved), [format!("flat: {LINE}")]);
    // Not in the list's one file, which is held back itself, nor in the parting off's own.
    let list = stock_timeline_now(&text).ok().unwrap().info();
    let off = preview_part_now(&text, "off", "pocket").ok().unwrap().info();
    assert!(!list.contains("was checked as if") && !off.contains("was checked as if"));
}

/// The list split by a glue-up, which a bar refuses: its second file is given out.
#[test]
fn the_later_file_of_a_split_list_says_it() {
    let inlay = step("inlay", json!({ "type": "flat", "pocketDepth": 2.0, "allowance": 0.1, "clearingToolIds": ["t-endmill"] }));
    let glue = step("glue", json!({ "type": "glue", "inlayId": "inlay" }));
    let flat = step("flat", json!({ "type": "facing", "depth": 0.5, "toolId": "t-endmill" }));
    let project = turned(vec![lathe(), inlay, glue, flat]);
    hand_over(&project);
    let info = parsed(&stock_timeline_now(&project.to_string()).ok().unwrap().info());
    let files = info["files"].as_array().unwrap();
    assert_eq!(files.len(), 2);
    held_back(&files[0]["built"], "with the profile");
    assert!(!files[0].to_string().contains("was checked as if"));
    assert_eq!(said(&files[1]["built"]), [format!("flat: {LINE}")]);
    assert_eq!((&files[1]["complete"], &files[1]["problems"]), (&json!(true), &json!([])));
}
