//! Locating holes and a turn's origin in the project file, version 22.

use super::*;
use crate::file::FileError;
use crate::project::tests::*;
use crate::project::{project_from_file_json, project_to_file_json, PROJECT_FORMAT_VERSION};

/// A project with locator holes for the probe, a turn measured from one,
/// pin holes and a turn after them: what the version 22 fixture holds.
pub(crate) fn sample_with_locating_holes() -> Project {
    let mut p = plate(vec![
        locate("l", vec![2, 3], With::Probe, "t-d6"),
        pocket("a", 0, 1.0),
        turned("t", Axis::Y, 2, Some(3)),
        locate("p", vec![4], With::Pins, "t-d41"),
        pocket("b", 1, 1.5),
        turn("u", Axis::X),
        pocket("c", 0, 1.0),
    ]);
    let Task::Locate(l) = &mut p.steps[0].task else { panic!() };
    l.depth = Some(4.0);
    // Its holes drawn as squares, whose corners the file writes as they are.
    for region in &mut p.design.as_mut().unwrap().regions {
        let [x, y] = centre(&Region { outer: region.outer.clone(), holes: Vec::new() });
        if (2..=4).contains(&region.id) {
            let (x, y) = (x.round(), y.round());
            region.outer = vec![[x - 1.5, y - 1.5], [x + 1.5, y - 1.5], [x + 1.5, y + 1.5], [x - 1.5, y + 1.5]];
        }
    }
    p
}

/// Version 22 lets a step cut locating holes (`task.type` `locate`) and a
/// turn measure the files after it from one (`origin`). The fixtures load
/// as the samples and are written back the same but for the version; a
/// version 21 file becomes the same but for the version. The one test of this version's
/// fixtures: to renumber it, rename the fixtures and the numbers here.
#[test]
fn version_22_fixtures_load_and_are_what_version_21_becomes() {
    macro_rules! both {
        ($name:literal) => {
            (
                include_str!(concat!("../../../tests/fixtures/project-v22", $name, ".json")),
                Some(include_str!(concat!("../../../tests/fixtures/project-v21", $name, ".json"))),
            )
        };
    }
    for ((v22, v21), sample) in [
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
        (both!("-turns"), crate::turn::tests::file::sample_with_turns()),
        ((include_str!("../../../tests/fixtures/project-v22-locate.json"), None), sample_with_locating_holes()),
    ] {
        assert!(v22.contains("\"formatVersion\": 22"));
        let project = project_from_file_json(v22).unwrap();
        assert_eq!(project, sample);
        // Written back the same but for the version.
        let now = v22.replace("\"formatVersion\": 22", &format!("\"formatVersion\": {PROJECT_FORMAT_VERSION}"));
        assert_eq!(project_to_file_json(&project).trim(), now.trim());
        if let Some(v21) = v21 {
            // A version 21 file has no locating holes, and reads as it is.
            assert_eq!(project_from_file_json(v21).unwrap(), sample);
            assert_eq!(v21.replace("\"formatVersion\": 21", "\"formatVersion\": 22").trim(), v22.trim());
            assert!(!v21.contains("\"locate\"") && !v21.contains("\"origin\": {\n"));
        }
    }
    // Locating holes and a turn's origin as the file has them.
    let file: serde_json::Value =
        serde_json::from_str(include_str!("../../../tests/fixtures/project-v22-locate.json")).unwrap();
    let task = |id: &str| file["project"]["steps"].as_array().unwrap().iter().find(|s| s["id"] == id).unwrap()["task"].clone();
    assert_eq!(
        task("l"),
        serde_json::json!({ "type": "locate", "with": "probe", "diameter": 6.0, "depth": 4.0, "boardDepth": 6.0, "toolId": "t-d6" })
    );
    assert_eq!(
        task("p"),
        serde_json::json!({ "type": "locate", "with": "pins", "diameter": 4.1, "depth": null, "boardDepth": 6.0, "toolId": "t-d41" })
    );
    assert_eq!(task("t"), serde_json::json!({ "type": "turn", "about": "y", "angle": 180, "origin": { "hole": 2, "second": 3 } }));
    assert_eq!(task("u"), serde_json::json!({ "type": "turn", "about": "x", "angle": 180 }));
}

/// The text of the sample with locating holes, with the task of step
/// `index` changed by `change`.
fn with_task(index: usize, change: impl Fn(&mut serde_json::Value)) -> String {
    let text = project_to_file_json(&sample_with_locating_holes());
    let mut file: serde_json::Value = serde_json::from_str(&text).unwrap();
    change(&mut file["project"]["steps"][index]["task"]);
    serde_json::to_string_pretty(&file).unwrap()
}

#[test]
fn a_project_file_with_what_locating_holes_cannot_be_is_refused_in_words() {
    use serde_json::json;
    for (index, key, value, words) in [
        (0, "with", json!("magnet"), "locating holes are found again with \"probe\" or \"pins\", not \"magnet\""),
        (3, "depth", json!(2), "pin holes go right through the stock: they take no depth"),
        (0, "diameter", json!(0), "the diameter of locating holes must be greater than 0"),
        (0, "depth", json!(-1), "the depth of locating holes must be greater than 0"),
        (2, "origin", json!("corner"), "a turn's origin is a locator hole"),
        (2, "origin", json!({ "hole": "two" }), "a locator hole is named by the id of its shape, a whole number"),
        (2, "origin", json!({ "hole": 2, "angle": 3 }), "a turn's origin holds \"hole\" and \"second\" only, not \"angle\""),
    ] {
        let text = with_task(index, |task| task[key] = value.clone());
        match project_from_file_json(&text) {
            Err(FileError::Invalid(said)) => assert!(said.contains(words), "{key} {value}: {said}"),
            other => panic!("{key} {value}: {other:?}"),
        }
    }
}
