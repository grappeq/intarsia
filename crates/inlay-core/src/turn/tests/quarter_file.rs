//! The project file of version 24: a turn by hand about X, Y or Z, by 90,
//! 180 or 270 degrees.

use super::*;
use crate::file::FileError;
use crate::project::tests::*;
use crate::project::{project_from_file_json, project_to_file_json, PROJECT_FORMAT_VERSION};

/// [`file::sample_with_turns`] with a spin a quarter round on the bed after
/// its first turn over, and at the end a quarter turn about X, one about Y
/// by 270 degrees, suppressed, and a spin half round: what the version 24
/// fixture holds.
pub(crate) fn sample_with_quarter_turns() -> Project {
    let mut p = file::sample_with_turns();
    p.steps.insert(2, step("t-z", Vec::new(), Task::Turn(Turn::by(Axis::Z, 90))));
    p.steps.push(step("t-x90", Vec::new(), Task::Turn(Turn::by(Axis::X, 90))));
    let mut y = step("t-y270", Vec::new(), Task::Turn(Turn::by(Axis::Y, 270)));
    y.suppressed = true;
    p.steps.push(y);
    p.steps.push(step("t-z180", Vec::new(), Task::Turn(Turn::by(Axis::Z, 180))));
    p.validate().unwrap();
    p
}

/// Version 24 lets a turn be about `z` and by 90 or 270 degrees. The
/// fixtures load as the samples and are written back the same but for the
/// version; a version 23 file becomes the same but for the version. The one test of
/// this version's fixtures: to renumber it, rename the fixtures and the
/// numbers here.
#[test]
fn version_24_fixtures_load_and_are_what_version_23_becomes() {
    macro_rules! both {
        ($name:literal) => {
            (
                include_str!(concat!("../../../tests/fixtures/project-v24", $name, ".json")),
                Some(include_str!(concat!("../../../tests/fixtures/project-v23", $name, ".json"))),
            )
        };
    }
    for ((v24, v23), sample) in [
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
        (both!("-turns"), file::sample_with_turns()),
        (both!("-locate"), crate::locate::tests::file::sample_with_locating_holes()),
        (both!("-bottom-shapes"), version::sample_with_bottom_shapes()),
        ((include_str!("../../../tests/fixtures/project-v24-quarter-turns.json"), None), sample_with_quarter_turns()),
    ] {
        assert!(v24.contains("\"formatVersion\": 24"));
        let project = project_from_file_json(v24).unwrap();
        assert_eq!(project, sample);
        // Written back the same but for the version.
        let now = v24.replace("\"formatVersion\": 24", &format!("\"formatVersion\": {PROJECT_FORMAT_VERSION}"));
        assert_eq!(project_to_file_json(&project).trim(), now.trim());
        if let Some(v23) = v23 {
            // A version 23 file has no turn about Z nor by a quarter, and
            // reads as it is.
            assert_eq!(project_from_file_json(v23).unwrap(), sample);
            assert_eq!(v23.replace("\"formatVersion\": 23", "\"formatVersion\": 24").trim(), v24.trim());
            assert!(!v23.contains("\"about\": \"z\"") && !v23.contains("\"angle\": 90") && !v23.contains("\"angle\": 270"));
        }
    }
    // The turns as the file has them: an axis and an angle.
    let file: serde_json::Value =
        serde_json::from_str(include_str!("../../../tests/fixtures/project-v24-quarter-turns.json")).unwrap();
    let task = |id: &str| file["project"]["steps"].as_array().unwrap().iter().find(|s| s["id"] == id).unwrap()["task"].clone();
    assert_eq!(task("t-z"), serde_json::json!({ "type": "turn", "about": "z", "angle": 90 }));
    assert_eq!(task("t-x90"), serde_json::json!({ "type": "turn", "about": "x", "angle": 90 }));
    assert_eq!(task("t-y270"), serde_json::json!({ "type": "turn", "about": "y", "angle": 270 }));
    assert_eq!(task("t-z180"), serde_json::json!({ "type": "turn", "about": "z", "angle": 180 }));
}

/// The text of the sample with quarter turns, with the task of step `id`
/// as `task`.
fn with_task(id: &str, task: serde_json::Value) -> String {
    let mut file: serde_json::Value = serde_json::from_str(&project_to_file_json(&sample_with_quarter_turns())).unwrap();
    let steps = file["project"]["steps"].as_array_mut().unwrap();
    steps.iter_mut().find(|s| s["id"] == id).unwrap()["task"] = task;
    serde_json::to_string_pretty(&file).unwrap()
}

/// Every axis by every angle a turn by hand takes is read, and written back
/// as it was read.
#[test]
fn every_turn_by_hand_is_read_and_written_back() {
    for (about, axis) in [("x", Axis::X), ("y", Axis::Y), ("z", Axis::Z)] {
        for angle in [90, 180, 270] {
            let text = with_task("t-z", serde_json::json!({ "type": "turn", "about": about, "angle": angle }));
            let read = project_from_file_json(&text).unwrap();
            let at = read.steps.iter().position(|s| s.id == "t-z").unwrap();
            assert_eq!(read.steps[at].task, Task::Turn(Turn::by(axis, angle)), "{about} {angle}");
            assert_eq!(project_to_file_json(&read).trim(), text.trim(), "{about} {angle}");
        }
    }
    // 90.0 is 90.
    let read = project_from_file_json(&with_task("t-z", serde_json::json!({ "type": "turn", "about": "y", "angle": 270.0 }))).unwrap();
    assert!(read.steps.iter().any(|s| s.task == Task::Turn(Turn::by(Axis::Y, 270))));
}

/// A locator hole as the origin of a turn is read only on a turn over,
/// about X or Y by 180 degrees: on a quarter turn or a spin it is refused
/// in words.
#[test]
fn an_origin_on_a_turn_that_is_not_a_turn_over_is_refused_in_words() {
    let origin = serde_json::json!({ "hole": 0 });
    for (about, angle) in [("x", 90), ("x", 270), ("y", 90), ("y", 270), ("z", 90), ("z", 180), ("z", 270)] {
        let task = serde_json::json!({ "type": "turn", "about": about, "angle": angle, "origin": origin });
        match project_from_file_json(&with_task("t-z", task)) {
            Err(FileError::Invalid(said)) => assert!(
                said.contains("only a turn over, about X or Y by 180 degrees, takes its origin on a locator hole"),
                "{about} {angle}: {said}"
            ),
            other => panic!("{about} {angle}: {other:?}"),
        }
    }
    for about in ["x", "y"] {
        let task = serde_json::json!({ "type": "turn", "about": about, "angle": 180, "origin": origin });
        let read = project_from_file_json(&with_task("t-z", task)).unwrap();
        let turn = read.steps.iter().find_map(|s| match s.task {
            Task::Turn(t) if s.id == "t-z" => Some(t),
            _ => None,
        });
        assert_eq!(turn.and_then(|t| t.origin).map(|o| o.hole), Some(0), "{about}");
    }
}

/// A file from a newer version of the app is refused in words, never read
/// as far as this one understands it: a file at version 28 is said to be
/// from a newer version, with the version this one reads up to. So an app
/// at version 26 says the same of a file at 27, in place of leaving the scale of
/// a part out and cutting it at the wrong size.
#[test]
fn a_file_from_a_newer_version_is_refused_in_words() {
    let v27 = include_str!("../../../tests/fixtures/project-v27-quarter-turns.json");
    let v28 = v27.replace("\"formatVersion\": 27", "\"formatVersion\": 28");
    assert_ne!(v28, v27);
    match project_from_file_json(&v28) {
        Err(e @ FileError::NewerVersion { found: 28, supported: 27 }) => assert_eq!(
            e.to_string(),
            "This file was written by a newer version of the app (format 28; this version reads up to 27)."
        ),
        other => panic!("{other:?}"),
    }
    let plain = include_str!("../../../tests/fixtures/project-v27.json").replace("\"formatVersion\": 27", "\"formatVersion\": 28");
    assert!(matches!(project_from_file_json(&plain), Err(FileError::NewerVersion { found: 28, supported: 27 })));
}
