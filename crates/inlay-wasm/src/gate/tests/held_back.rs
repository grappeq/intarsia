//! A file below a step that turns the bar in its cuts says nothing of that step's file being
//! held back, as none is, in every call of the page that gives it: the flat of a list with a
//! profile above it. The rules are in `inlay-core/src/timeline/held_back.rs`.

use super::*;
use crate::round_maps::scene::{hand_over, lathe, step, turned, whole_list};

/// A file with its text, that says of no step above that it is not to be had.
fn says_nothing_of_it(built: &Value) {
    assert!(built["gcode"].as_str().unwrap().len() > 100 && built.get("notGivenOut").is_none(), "{built}");
    let warnings = built["warnings"].to_string();
    assert!(!warnings.contains("was checked as if") && !warnings.contains("not given out"), "{warnings}");
}

#[test]
fn the_flat_below_a_profile_says_nothing_of_a_file_held_back() {
    let project = whole_list();
    hand_over(&project);
    let text = project.to_string();
    for id in ["flat", "off"] {
        says_nothing_of_it(&parsed(&preview_part_now(&text, id, "pocket").ok().unwrap().info())["built"]);
    }
    says_nothing_of_it(&parsed(&export_steps_now(&text, r#"["flat"]"#).unwrap()));
    says_nothing_of_it(&parsed(&stock_timeline_now(&text).ok().unwrap().info())["files"][0]["built"]);
}

/// The list split by a glue-up, which a bar refuses: both its files are given out.
#[test]
fn both_files_of_a_split_list_are_given_out() {
    let inlay = step("inlay", json!({ "type": "flat", "pocketDepth": 2.0, "allowance": 0.1, "clearingToolIds": ["t-endmill"] }));
    let glue = step("glue", json!({ "type": "glue", "inlayId": "inlay" }));
    let flat = step("flat", json!({ "type": "facing", "depth": 0.5, "toolId": "t-endmill" }));
    let project = turned(vec![lathe(), inlay, glue, flat]);
    hand_over(&project);
    let info = parsed(&stock_timeline_now(&project.to_string()).ok().unwrap().info());
    let files = info["files"].as_array().unwrap();
    assert_eq!(files.len(), 2);
    given_turning(&files[0]["built"], "with the profile");
    files.iter().for_each(|file| says_nothing_of_it(&file["built"]));
    assert_eq!((&files[1]["complete"], &files[1]["problems"]), (&json!(true), &json!([])));
}
