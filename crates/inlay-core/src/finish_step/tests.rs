//! The step as a project file holds it, and version 30 of the file.

use serde_json::{json, Value};

use super::*;
use crate::file::FileError;
use crate::project::tests::sample_with_to_model;
use crate::project::{project_from_file_json, project_to_file_json, Project, Step, Task, PROJECT_FORMAT_VERSION};

const V30: &str = include_str!("../../tests/fixtures/project-v30-finish.json");

/// The sample with a pocket down to the part, and after it two steps that
/// finish the same part: one as it comes, one with everything said.
fn sample_with_finish() -> Project {
    let mut p = sample_with_to_model();
    let pocket = p.steps.iter().find(|s| s.id == "m-to-model").unwrap().clone();
    let finish = |id: &str, name: &str, finish: Finish| Step {
        id: id.into(),
        name: name.into(),
        task: Task::Finish(finish),
        from_model: Some(FromModel { to_model: Some(ToModel::default()), ..FromModel::default() }),
        ..pocket.clone()
    };
    p.steps.push(finish("m-finish", "Finish to the model", Finish::default()));
    let said = Finish { along: Along::Y, ridge: 0.02, everything: true, tool_id: Some("t-endmill".into()) };
    p.steps.push(finish("m-finish-all", "Finish everything", said));
    p
}

/// Writes the fixture from the sample. Run by hand, once, never to mend a
/// failing test.
#[test]
#[ignore]
fn write_the_fixture() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/project-v30-finish.json");
    std::fs::write(path, project_to_file_json(&sample_with_finish())).unwrap();
}

/// The file of the sample with the task and the tie of its last step but one
/// `change`d.
fn read_with(change: impl Fn(&mut Value)) -> Result<Project, FileError> {
    let mut file: Value = serde_json::from_str(V30).unwrap();
    let steps = file["project"]["steps"].as_array_mut().unwrap();
    change(&mut steps.iter_mut().find(|s| s["id"] == "m-finish").unwrap()["task"]);
    project_from_file_json(&file.to_string())
}

fn step_of(p: &Project) -> &Step {
    p.steps.iter().find(|s| s.id == "m-finish").unwrap()
}

#[test]
fn the_fixture_is_the_sample_and_is_written_back_as_it_was() {
    let p = project_from_file_json(V30).unwrap();
    assert_eq!(p, sample_with_finish());
    let now = V30.replace("\"formatVersion\": 30", &format!("\"formatVersion\": {PROJECT_FORMAT_VERSION}"));
    assert_eq!(project_to_file_json(&p).trim(), now.trim());
}

/// What the page writes of a step, to the letter.
#[test]
fn the_step_is_written_so() {
    let p = sample_with_finish();
    let task = |id: &str| {
        let file: Value = serde_json::from_str(&project_to_file_json(&p)).unwrap();
        file["project"]["steps"].as_array().unwrap().iter().find(|s| s["id"] == id).unwrap()["task"].clone()
    };
    assert_eq!(
        task("m-finish"),
        json!({ "type": "finish", "along": "x", "ridge": 0.01, "everything": false, "toolId": null, "fromModel": { "toModel": {} } })
    );
    assert_eq!(
        task("m-finish-all"),
        json!({ "type": "finish", "along": "y", "ridge": 0.02, "everything": true, "toolId": "t-endmill", "fromModel": { "toModel": {} } })
    );
}

/// What a file leaves out is the default, and a step is tied to the model
/// and goes down to the part whether its file says so or not.
#[test]
fn what_is_left_out_is_the_default_and_the_step_is_always_down_to_the_part() {
    let plain = json!({ "type": "finish" });
    for task in [
        plain.clone(),
        json!({ "type": "finish", "fromModel": null }),
        json!({ "type": "finish", "fromModel": {} }),
        json!({ "type": "finish", "fromModel": { "toModel": {} } }),
    ] {
        let p = read_with(|t| *t = task.clone()).unwrap();
        assert_eq!(p, sample_with_finish(), "{task}");
    }
    assert_eq!(Finish::default(), Finish { along: Along::X, ridge: 0.01, everything: false, tool_id: None });
    // What the tie does say is kept.
    let p = read_with(|t| *t = json!({ "type": "finish", "fromModel": { "margin": 3.0, "toModel": { "allowance": 0.2 } } })).unwrap();
    let tie = step_of(&p).from_model.clone().unwrap();
    assert_eq!((tie.margin, tie.to_model.unwrap().allowance), (3.0, 0.2));
    // The project handed over by the page is read by the same rule.
    let handed: Step = serde_json::from_value({
        let mut step = serde_json::to_value(step_of(&sample_with_finish())).unwrap();
        step["task"] = plain;
        step
    })
    .unwrap();
    assert_eq!(handed, *step_of(&sample_with_finish()));
}

#[test]
fn what_no_such_step_can_be_is_refused_as_the_file_is_read() {
    for ridge in [json!(0.0), json!(-0.01)] {
        match read_with(|t| t["ridge"] = ridge.clone()) {
            Err(FileError::Invalid(e)) => assert!(e.contains("the ridge finishing leaves between passes must be greater than 0"), "{e}"),
            other => panic!("{ridge}: {other:?}"),
        }
    }
    // A pocket's third direction is none of its own.
    for (field, bad) in [("along", json!("longer")), ("ridge", json!("0.01")), ("ridge", Value::Null), ("everything", json!(1))] {
        assert!(read_with(|t| t[field] = bad.clone()).is_err(), "{field} {bad}");
    }
    let mut p = sample_with_finish();
    for ridge in [f64::NAN, f64::INFINITY] {
        p.steps.iter_mut().find(|s| s.id == "m-finish").unwrap().task = Task::Finish(Finish { ridge, ..Finish::default() });
        assert!(p.validate().is_err(), "{ridge}");
    }
}

/// A file of version 29 opens as it was, and is written back the same but
/// for the version, the height nothing reads and the bar told from the jaws' tips, one with sizes of the 4th axis
/// and one with a pocket down to the part among them.
#[test]
fn a_file_of_version_29_changes_in_its_number_alone() {
    let to_model = include_str!("../../tests/fixtures/project-v28-to-model.json").replace("\"formatVersion\": 28", "\"formatVersion\": 29");
    for v29 in [include_str!("../../tests/fixtures/project-v29-swept.json"), to_model.as_str()] {
        let mut then: Value = serde_json::from_str(v29).unwrap();
        assert_eq!(then["formatVersion"], json!(29));
        let mut now: Value = serde_json::from_str(&project_to_file_json(&project_from_file_json(v29).unwrap())).unwrap();
        assert_eq!(now["formatVersion"], json!(PROJECT_FORMAT_VERSION));
        assert_eq!(migrate(then.clone()).unwrap()["formatVersion"], json!(30));
        then = serde_json::from_str(&crate::axis::tests::was::said_from_the_tips(v29)).unwrap();
        (then["formatVersion"], now["formatVersion"]) = (Value::Null, Value::Null);
        if let Some(axis) = then.pointer_mut("/project/machine/axis").and_then(Value::as_object_mut) {
            axis.remove("axisBelowTop");
        }
        assert_eq!(then, now);
    }
}
