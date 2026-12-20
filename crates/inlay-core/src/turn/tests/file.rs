//! The project file of version 21: a turn as a step.

use super::*;
use crate::file::FileError;
use crate::project::tests::*;
use crate::project::{project_from_file_json, project_to_file_json, PROJECT_FORMAT_VERSION};

/// The sample with a turn over about Y after its first inlay, and one about
/// X, suppressed, at the end.
pub(crate) fn sample_with_turns() -> Project {
    let mut project = sample();
    let mut over_x = turn("t-x", Axis::X);
    over_x.suppressed = true;
    project.steps.insert(1, turn("t-y", Axis::Y));
    project.steps.push(over_x);
    project
}

/// Version 21 lets a step turn the material over (`task.type` `turn`). The
/// fixtures load as the samples and are written back the same but for the
/// version; a version 20 file becomes the same but for the version. The one test of
/// this version's fixtures: to renumber it, rename the fixtures and the
/// numbers here.
#[test]
fn version_21_fixtures_load_and_are_what_version_20_becomes() {
    macro_rules! both {
        ($name:literal) => {
            (
                include_str!(concat!("../../../tests/fixtures/project-v21", $name, ".json")),
                Some(include_str!(concat!("../../../tests/fixtures/project-v20", $name, ".json"))),
            )
        };
    }
    for ((v21, v20), sample) in [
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
        ((include_str!("../../../tests/fixtures/project-v21-turns.json"), None), sample_with_turns()),
    ] {
        assert!(v21.contains("\"formatVersion\": 21"));
        let project = project_from_file_json(v21).unwrap();
        assert_eq!(project, sample);
        // Written back the same but for the version.
        let now = v21.replace("\"formatVersion\": 21", &format!("\"formatVersion\": {PROJECT_FORMAT_VERSION}"));
        assert_eq!(project_to_file_json(&project).trim(), now.trim());
        if let Some(v20) = v20 {
            // A version 20 file has no turn, and reads as it is.
            assert_eq!(project_from_file_json(v20).unwrap(), sample);
            assert_eq!(v20.replace("\"formatVersion\": 20", "\"formatVersion\": 21").trim(), v21.trim());
            assert!(!v20.contains("\"type\": \"turn\""));
        }
    }
    // A turn as the file has it: an axis and an angle, nothing else.
    let file: serde_json::Value =
        serde_json::from_str(include_str!("../../../tests/fixtures/project-v21-turns.json")).unwrap();
    let task = |id: &str| file["project"]["steps"].as_array().unwrap().iter().find(|s| s["id"] == id).unwrap()["task"].clone();
    assert_eq!(task("t-y"), serde_json::json!({ "type": "turn", "about": "y", "angle": 180 }));
    assert_eq!(task("t-x"), serde_json::json!({ "type": "turn", "about": "x", "angle": 180 }));
}

/// A version 20 project, with no turn, reads as it is and is written back
/// at the version now with nothing else changed.
#[test]
fn a_version_20_project_reads_as_it_is() {
    let v20 = include_str!("../../../tests/fixtures/project-v20.json");
    let project = project_from_file_json(v20).unwrap();
    assert!(!project.steps.iter().any(|s| matches!(s.task, Task::Turn(_))));
    assert_eq!(first_turn(&project), None);
    let now = format!("\"formatVersion\": {PROJECT_FORMAT_VERSION}");
    assert_eq!(project_to_file_json(&project), v20.replace("\"formatVersion\": 20", &now));
}

/// The text of the sample with turns, with its first turn's task as `task`.
fn with_turn_task(task: &str) -> String {
    let text = project_to_file_json(&sample_with_turns());
    let mut file: serde_json::Value = serde_json::from_str(&text).unwrap();
    file["project"]["steps"][1]["task"] = serde_json::from_str(task).unwrap();
    serde_json::to_string_pretty(&file).unwrap()
}

/// Of a turn, one by hand about X, Y or Z by 90, 180 or 270 degrees is
/// read: any other is refused when it is read, in plain words that say what
/// is taken.
#[test]
fn a_turn_not_built_yet_is_refused_in_words() {
    for (task, words) in [
        (r#"{ "type": "turn", "about": "y", "angle": 45.5 }"#, "a turn by 45.5 degrees is not built: by hand the material is turned by 90, 180 or 270 degrees"),
        (r#"{ "type": "turn", "about": "z", "angle": 360 }"#, "a turn by 360 degrees is not built"),
        (r#"{ "type": "turn", "about": "x", "angle": -90 }"#, "a turn by -90 degrees is not built"),
        (r#"{ "type": "turn", "about": "y", "angle": 0 }"#, "a turn by 0 degrees is not built"),
        (r#"{ "type": "turn", "to": 90 }"#, "a turn of the 4th axis to an angle is not built yet"),
        (r#"{ "type": "turn", "about": "x", "to": 90 }"#, "a turn of the 4th axis to an angle is not built yet"),
        (r#"{ "type": "turn", "about": "w", "angle": 180 }"#, "a turn is about \"x\", \"y\" or \"z\", not \"w\""),
        (r#"{ "type": "turn", "angle": 180 }"#, "a turn says the axis it goes about"),
        (r#"{ "type": "turn", "about": "y" }"#, "a turn says its angle: 90, 180 or 270 degrees"),
        (r#"{ "type": "turn", "about": "y", "turnedOver": true }"#, "a turn says its angle"),
        (r#"{ "type": "turn", "about": "y", "angle": null }"#, "a turn says its angle"),
        (r#"{ "type": "turn", "about": "y", "angle": "180" }"#, "a turn's angle is a number of degrees, as 90, 180 or 270"),
        (r#"{ "type": "turn", "about": "x", "angle": [180] }"#, "a turn's angle is a number of degrees"),
        (r#"{ "type": "turn", "about": "x", "angle": true }"#, "a turn's angle is a number of degrees"),
        (r#"{ "type": "turn", "about": 1, "angle": 180 }"#, "a turn is about \"x\", \"y\" or \"z\", written as text"),
    ] {
        match project_from_file_json(&with_turn_task(task)) {
            Err(FileError::Invalid(said)) => assert!(said.contains(words), "{task}: {said}"),
            other => panic!("{task}: {other:?}"),
        }
    }
    // As the file writes it, it reads; 180.0 is 180.
    let fine = with_turn_task(r#"{ "type": "turn", "about": "x", "angle": 180.0 }"#);
    let read = project_from_file_json(&fine).unwrap();
    assert_eq!(read.steps[1].task, Task::Turn(Turn::over(Axis::X)));
}

/// A turn is a step by hand: it has no tool and ends a file.
#[test]
fn a_turn_is_done_by_hand_and_ends_a_file() {
    let task = Task::Turn(Turn::over(Axis::Y));
    assert!(task.is_by_hand() && !task.is_inlay() && task.tool_ids().is_empty());
    let p = board(vec![pocket("a", 0, 1.0), pocket("b", 1, 1.0), turn("t", Axis::Y), pocket("c", 0, 1.0)]);
    assert_eq!(crate::timeline::file_numbers(&p), vec![Some(1), Some(1), None, Some(2)]);
    p.validate().unwrap();
    // Suppressed, it neither has a file nor ends one.
    let mut q = p.clone();
    q.steps[2].suppressed = true;
    assert_eq!(crate::timeline::file_numbers(&q), vec![Some(1), Some(1), None, Some(1)]);
}

/// A turn with a field it does not have is refused on reading, in words
/// that name the field: a later form of the turn, as several moves in one
/// step, is never read as its first move alone, which would be a wrong lie.
#[test]
fn a_turn_with_a_field_it_does_not_have_is_refused_naming_it() {
    for (task, words) in [
        (r#"{ "type": "turn", "about": "x", "angle": 90, "then": [{ "about": "z", "angle": 90 }] }"#, "not \"then\""),
        (r#"{ "type": "turn", "about": "z", "angle": 270, "speed": null }"#, "not \"speed\""),
        (r#"{ "type": "turn", "about": "z", "angle": 90, "b": 1, "a": 2 }"#, "not \"a\" or \"b\""),
    ] {
        match project_from_file_json(&with_turn_task(task)) {
            Err(FileError::Invalid(said)) => {
                assert!(said.contains(words) && said.contains("a turn has \"about\" and \"angle\", or \"moves\", and \"origin\" alone"), "{task}: {said}")
            }
            other => panic!("{task}: {other:?}"),
        }
    }
    // Moves beside an axis and an angle: refused, never read as either.
    match project_from_file_json(&with_turn_task(r#"{ "type": "turn", "about": "y", "angle": 180, "moves": [] }"#)) {
        Err(FileError::Invalid(said)) => assert!(said.contains("a turn has \"moves\", or \"about\" and \"angle\" for one move, not both"), "{said}"),
        other => panic!("{other:?}"),
    }
    // Its own fields read as they always did.
    let fine = with_turn_task(r#"{ "type": "turn", "about": "z", "angle": 90 }"#);
    assert_eq!(project_from_file_json(&fine).unwrap().steps[1].task, Task::Turn(Turn::by(Axis::Z, 90)));
    // As the page or an agent hands a step over, the same.
    let step = r#"{ "id": "t", "name": "t", "material": "hardwood", "regionIds": [], "task": { "type": "turn", "about": "x", "angle": 90, "then": 1 } }"#;
    let said = serde_json::from_str::<crate::project::Step>(step).unwrap_err().to_string();
    assert!(said.contains("not \"then\""), "{said}");
}
