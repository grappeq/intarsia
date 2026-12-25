//! A turn of more than one move in the project file, since version 24:
//! `{ "type": "turn", "moves": [...] }`, written as its fewest moves; a turn
//! of one move as it always was.

use super::*;
use crate::file::FileError;
use crate::project::{project_from_file_json, project_to_file_json};
use crate::turn::tests::quarter_file::sample_with_quarter_turns;

/// The text of the sample with quarter turns, with the task of step `t-z`
/// as `task`.
fn with_turn(task: serde_json::Value) -> String {
    let mut file: serde_json::Value = serde_json::from_str(&project_to_file_json(&sample_with_quarter_turns())).unwrap();
    let steps = file["project"]["steps"].as_array_mut().unwrap();
    steps.iter_mut().find(|s| s["id"] == "t-z").unwrap()["task"] = task;
    serde_json::to_string_pretty(&file).unwrap()
}

/// The turn of step `t-z` of a project.
fn turn_of_step(p: &Project) -> Turn {
    p.steps.iter().find_map(|s| match s.task {
        Task::Turn(t) if s.id == "t-z" => Some(t),
        _ => None,
    }).unwrap()
}

/// The task of step `t-z` as the file writes it.
fn written(p: &Project) -> serde_json::Value {
    let file: serde_json::Value = serde_json::from_str(&project_to_file_json(p)).unwrap();
    file["project"]["steps"].as_array().unwrap().iter().find(|s| s["id"] == "t-z").unwrap()["task"].clone()
}

/// A turn of two moves is read as the moves done in order, written as its
/// fewest moves, and read again the same; written as fewest it is written
/// back to the byte.
#[test]
fn a_turn_of_moves_is_read_written_as_its_fewest_moves_and_read_again() {
    let two = serde_json::json!({ "type": "turn", "moves": [{ "about": "x", "angle": 270 }, { "about": "z", "angle": 90 }] });
    let text = with_turn(two.clone());
    let read = project_from_file_json(&text).unwrap();
    let turn = turn_of_step(&read);
    assert_eq!(turn, Turn::of_moves(&[Move { about: Axis::X, angle: 270 }, Move { about: Axis::Z, angle: 90 }]));
    assert_eq!(written(&read), two);
    assert_eq!(project_to_file_json(&read).trim(), text.trim());
    assert_eq!(project_from_file_json(&project_to_file_json(&read)).unwrap(), read);
    // Three moves that two make are written as the two; 90.0 is 90.
    let three = serde_json::json!({ "type": "turn", "moves": [{ "about": "z", "angle": 90 }, { "about": "y", "angle": 90.0 }, { "about": "z", "angle": 180 }] });
    let read = project_from_file_json(&with_turn(three)).unwrap();
    let fewest = written(&read);
    assert!(fewest["moves"].as_array().unwrap().len() == 2, "{fewest}");
    let again = project_from_file_json(&project_to_file_json(&read)).unwrap();
    assert_eq!(turn_of_step(&again), turn_of_step(&read));
    assert_eq!(lies(&again), lies(&read));
    // One move in the list is written in the form of one move; two that
    // make one, so too.
    for (moves, about, angle) in [
        (serde_json::json!([{ "about": "y", "angle": 180 }]), "y", 180),
        (serde_json::json!([{ "about": "x", "angle": 90 }, { "about": "x", "angle": 90 }]), "x", 180),
        (serde_json::json!([{ "about": "z", "angle": 90 }, { "about": "z", "angle": 180 }]), "z", 270),
    ] {
        let read = project_from_file_json(&with_turn(serde_json::json!({ "type": "turn", "moves": moves }))).unwrap();
        assert_eq!(written(&read), serde_json::json!({ "type": "turn", "about": about, "angle": angle }), "{moves}");
    }
}

/// Moves that come to no change are read as a turn, which begins a side;
/// written as a spin a quarter left and back, and read again the same.
#[test]
fn moves_that_come_to_no_change_are_a_turn_written_as_a_spin_and_back() {
    let read = project_from_file_json(&with_turn(serde_json::json!({ "type": "turn", "moves": [{ "about": "y", "angle": 180 }, { "about": "y", "angle": 180 }] }))).unwrap();
    assert!(turn_of_step(&read).moves().is_empty());
    let at = read.steps.iter().position(|s| s.id == "t-z").unwrap();
    assert_eq!(side_numbers(&read)[at], side_numbers(&read)[at - 1] + 1);
    assert_eq!(lies(&read)[at], lies(&read)[at - 1]);
    assert_eq!(
        written(&read),
        serde_json::json!({ "type": "turn", "moves": [{ "about": "z", "angle": 90 }, { "about": "z", "angle": 270 }] })
    );
    let again = project_from_file_json(&project_to_file_json(&read)).unwrap();
    assert_eq!(again, read);
}

/// What is not a turn of moves is refused in words.
#[test]
fn a_turn_of_moves_of_another_form_is_refused_in_words() {
    let move_ = |about: serde_json::Value, angle: serde_json::Value| serde_json::json!({ "about": about, "angle": angle });
    for (task, words) in [
        (serde_json::json!({ "type": "turn", "moves": [], }), "a turn's \"moves\" holds one move or more"),
        (serde_json::json!({ "type": "turn", "moves": { "about": "x", "angle": 90 } }), "a turn's \"moves\" is a list of moves"),
        (serde_json::json!({ "type": "turn", "moves": [move_("x".into(), 90.into())], "about": "x" }), "a turn has \"moves\", or \"about\" and \"angle\" for one move, not both"),
        (serde_json::json!({ "type": "turn", "moves": [move_("x".into(), 90.into())], "angle": 90 }), "not both"),
        // Written as null beside the moves is written all the same.
        (serde_json::json!({ "type": "turn", "moves": [move_("x".into(), 90.into())], "about": null }), "not both"),
        (serde_json::json!({ "type": "turn", "moves": [move_("x".into(), 90.into())], "angle": null }), "not both"),
        (serde_json::json!({ "type": "turn", "moves": [move_("x".into(), 90.into())], "about": null, "angle": null }), "not both"),
        // And with no moves, a null is no axis nor angle said.
        (serde_json::json!({ "type": "turn", "about": null, "angle": 180 }), "a turn says the axis it goes about"),
        (serde_json::json!({ "type": "turn", "about": "y", "angle": null }), "a turn says its angle"),
        (serde_json::json!({ "type": "turn", "moves": [move_("w".into(), 90.into())] }), "a turn is about \"x\", \"y\" or \"z\", not \"w\""),
        (serde_json::json!({ "type": "turn", "moves": [move_("x".into(), 45.into())] }), "a turn by 45 degrees is not built"),
        (serde_json::json!({ "type": "turn", "moves": [move_("x".into(), 90.into()), move_("z".into(), 0.into())] }), "a turn by 0 degrees is not built"),
        (serde_json::json!({ "type": "turn", "moves": [{ "about": "x" }] }), "a turn says its angle"),
        (serde_json::json!({ "type": "turn", "moves": [{ "angle": 90 }] }), "a turn says the axis it goes about"),
        (serde_json::json!({ "type": "turn", "moves": [{ "about": "x", "angle": 90, "to": 30 }] }), "move 1 of a turn has \"about\" and \"angle\" alone, not \"to\""),
        (serde_json::json!({ "type": "turn", "moves": [move_("x".into(), 90.into()), "z"] }), "move 2 of a turn is { \"about\""),
        (serde_json::json!({ "type": "turn", "moves": [move_("x".into(), 90.into())], "spin": 1 }), "not \"spin\""),
        (
            serde_json::json!({ "type": "turn", "moves": [move_("x".into(), 270.into()), move_("z".into(), 90.into())], "origin": { "hole": 0 } }),
            "only a turn over, about X or Y by 180 degrees, takes its origin on a locator hole",
        ),
        (serde_json::json!({ "type": "turn", "moves": [move_("y".into(), 180.into())], "to": 90 }), "a turn has \"to\", an angle on the 4th axis, or \"about\" and \"angle\" or \"moves\", by hand, not both"),
    ] {
        match project_from_file_json(&with_turn(task.clone())) {
            Err(FileError::Invalid(said)) => assert!(said.contains(words), "{task}: {said}"),
            other => panic!("{task}: {other:?}"),
        }
    }
    // An origin on moves that come to one turn over is read.
    let over = serde_json::json!({ "type": "turn", "moves": [move_("x".into(), 90.into()), move_("x".into(), 90.into())], "origin": { "hole": 0 } });
    let read = project_from_file_json(&with_turn(over)).unwrap();
    assert_eq!(turn_of_step(&read).origin.map(|o| o.hole), Some(0));
    assert_eq!(written(&read), serde_json::json!({ "type": "turn", "about": "x", "angle": 180, "origin": { "hole": 0 } }));
}

/// Every fixture with a turn reads and is written back to the byte but for its
/// version: a turn of one move keeps its form.
#[test]
fn every_fixture_with_a_turn_is_written_back_to_the_byte() {
    for text in [
        include_str!("../../../tests/fixtures/project-v28-turns.json"),
        include_str!("../../../tests/fixtures/project-v28-quarter-turns.json"),
        include_str!("../../../tests/fixtures/project-v28-locate.json"),
        include_str!("../../../tests/fixtures/project-v28-bottom-shapes.json"),
    ] {
        let read = project_from_file_json(text).unwrap();
        assert!(read.steps.iter().any(|s| matches!(s.task, Task::Turn(_))));
        let now = format!("\"formatVersion\": {}", crate::project::PROJECT_FORMAT_VERSION);
        assert_eq!(project_to_file_json(&read).trim(), text.replace("\"formatVersion\": 28", &now).trim());
    }
}
