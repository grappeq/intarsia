//! A file below a step that turns the bar in its cuts, given without that step, says so to
//! the page in every call that gives it: the flat and the parting off of a list with a profile
//! above them. The rules are in `inlay-core/src/timeline/not_in_the_file.rs`.

use super::*;
use crate::round_maps::scene::{hand_over, lathe, step, turned, whole_list};

const LINE: &str = "\"round\" above is not in this file, and this step was checked as if it had been cut. Run its file first.";

/// What a file given with its text warns of the steps above that are not in it.
fn said(built: &Value) -> Vec<String> {
    assert!(built["gcode"].as_str().unwrap().len() > 100 && built.get("notGivenOut").is_none(), "{built}");
    let lines = built["warnings"].as_array().unwrap().iter().map(|line| line.as_str().unwrap().to_string());
    lines.filter(|line| line.contains("not in this file")).collect()
}

#[test]
fn a_file_without_the_profile_above_it_says_so_to_the_page() {
    let project = whole_list();
    hand_over(&project);
    let text = project.to_string();
    let export = |ids: Value| parsed(&export_steps_now(&text, &ids.to_string()).unwrap());
    for id in ["flat", "off"] {
        assert_eq!(said(&parsed(&preview_part_now(&text, id, "pocket").ok().unwrap().info())["built"]), [LINE], "{id}");
        assert_eq!(said(&export(json!([id]))), [format!("{id}: {LINE}")], "{id}");
    }
    assert_eq!(said(&export(json!(["round", "flat"]))), [""; 0]);
    assert_eq!(said(&parsed(&stock_timeline_now(&text).ok().unwrap().info())["files"][0]["built"]), [""; 0]);
}

/// The list split by a glue-up, which a bar refuses: both its files are given out, and the
/// later says that the profile is not in it.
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
    assert_eq!([0, 1].map(|at| said(&files[at]["built"])), [vec![], vec![format!("flat: {LINE}")]]);
    assert_eq!((&files[1]["complete"], &files[1]["problems"]), (&json!(true), &json!([])));
}
