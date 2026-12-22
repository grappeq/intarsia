//! Every call that hands a file's text to the page, held to the lock of the
//! 4th axis; and every call of the crate, said to be one or not.

use inlay_core::axis::NOT_GIVEN_OUT;
use inlay_core::project::Project;
use serde_json::{json, Value};

use super::scene::{on_axis, on_bed, CUTS};
use super::*;
use crate::{export_steps_now, preview_part_now, stock_timeline_now, StockTimeline};

/// The calls whose answer carries a file's text: `PocketPreview.info` of
/// what `previewPart` makes, `StockTimeline.info` (the stock's files and the
/// inlays' own) of what `stockTimeline` makes, and `exportSteps`. Each is
/// called in [`handed`].
const OF_TEXT: [&str; 3] = ["PocketPreview::info", "StockTimeline::info", "export_steps"];

/// Every other function the page can call: none has a file's text, or
/// anything a file could be made from as text, in its answer.
const OF_NO_TEXT: &[&str] = &[
    "core_version",
    "import_svg",
    "import_dxf",
    "project_from_file",
    "project_to_file",
    "design_thumbnail",
    "offset_shapes",
    "model_fingerprint",
    "model_checks",
    "model_outline",
    "model_features",
    "model_features_noted",
    "model_features_of_face",
    "model_unreached",
    "match_features",
    "carried_levels",
    "model_refitted",
    "model_mesh",
    "starter_library",
    "library_from_file",
    "library_to_file",
    // The tool list for other apps, not a file to cut with.
    "export_makera",
    "export_fusion",
    "plan_makera_import",
    "apply_makera_import",
    "suggest_feeds",
    "suggest_stops",
    "suggest_entry",
    "check_row",
    "needs_attention",
    "suggest_name",
    "cam_name_problem",
    "validate_tool",
    "scallop_height",
    "stepover_for_scallop",
    "set_progress",
    // What it makes gives the text by `info` alone. Paths are segments.
    "preview_part",
    "PocketPreview::heights",
    "PocketPreview::path",
    "stock_timeline",
    "StockTimeline::heights",
    "StockTimeline::owners",
    "StockTimeline::unders",
    "StockTimeline::floors",
    "StockTimeline::against",
    "StockTimeline::against_kinds",
    "StockTimeline::path",
    "StockTimeline::seen_from",
    "StockTimeline::seen_from_heights",
    "StockTimeline::underside",
    "StockTimeline::against_below",
    "StockTimeline::against_below_kinds",
    "StockTimeline::grid_start",
    "StockTimeline::grid_size",
    "StockTimeline::thickness_as_it_lies",
    "StockTimeline::left",
    "StockTimeline::thickness_at",
    "facing_start",
    "chamfer_plan",
    "one_track_widths",
    "step_wood",
    "step_cuts",
    "check_fit",
    "FitCheck::info",
    "FitCheck::gap",
    "FitCheck::plug_under",
    "FitCheck::face",
    "FitCheck::base",
    "ModelAreas::new",
    "ModelAreas::flat_heights",
    "ModelAreas::areas_at",
    "nearest_face",
    "face_page",
    "step_sides",
    "found_again",
    "thread_numbers",
    "material_held",
];

fn parsed(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

/// Every answer with a file in it, by the call and what it was asked for,
/// and the files in it.
fn handed(project: &Value) -> Vec<(String, Value, Vec<Value>)> {
    let text = project.to_string();
    let mut out = Vec::new();
    // A step's own file, the one that clears only what is left as the list
    // makes it too.
    for id in CUTS {
        let info = parsed(&preview_part_now(&text, id, "pocket").ok().unwrap().info());
        out.push((format!("PocketPreview::info {id}"), info.clone(), vec![info["built"].clone()]));
    }
    let info = parsed(&stock_timeline_now(&text).ok().unwrap().info());
    let files = info["files"].as_array().unwrap().iter().map(|file| file["built"].clone()).collect();
    out.push(("StockTimeline::info".into(), info, files));
    // One step at a time, and on the axis all of them, which are one file.
    let mut picked: Vec<Vec<&str>> = CUTS.map(|id| vec![id]).to_vec();
    if project["base"]["held"] == "axis" {
        picked.push(CUTS.to_vec());
    }
    for ids in picked {
        let built = parsed(&export_steps_now(&text, &json!(ids).to_string()).ok().unwrap());
        out.push((format!("export_steps {ids:?}"), built.clone(), vec![built]));
    }
    for call in OF_TEXT {
        assert!(out.iter().any(|(what, ..)| what.starts_with(call)), "{call} is not called");
    }
    out
}

/// The moves of the files of a project as the core writes them, each line
/// long enough to be nothing else.
fn moves_of(project: &Value) -> Vec<String> {
    let project: Project = serde_json::from_value(project.clone()).unwrap();
    let timeline = inlay_core::timeline::timeline(&project).unwrap();
    let lines: Vec<String> = timeline
        .files
        .iter()
        .flat_map(|file| file.built.as_ref().unwrap().gcode.lines())
        .filter(|line| line.starts_with('G') && line.len() >= 8)
        .map(str::to_string)
        .collect();
    assert!(lines.len() > 50, "{lines:?}");
    lines
}

/// On the axis every call that hands out a file gives its text empty and
/// says why, and the rest of it as it is: the files are built whole, with
/// their times, and nothing in any answer is a line of one.
#[test]
fn no_text_of_a_file_on_the_axis_is_handed_out() {
    let project = on_axis();
    let moves = moves_of(&project);
    for (what, answer, files) in handed(&project) {
        assert!(!files.is_empty(), "{what}");
        for built in files {
            assert_eq!(built["gcode"], "", "{what}");
            assert_eq!(built["notGivenOut"], NOT_GIVEN_OUT, "{what}");
            assert!(built["stats"]["minutes"].as_f64().unwrap() > 0.0, "{what}");
            assert!(built["stats"]["lines"].as_u64().unwrap() > 50, "{what}");
            assert!(built["fileName"].as_str().is_some_and(|name| !name.is_empty()), "{what}");
        }
        let answer = answer.to_string();
        assert!(!moves.iter().any(|line| answer.contains(line.as_str())), "{what}");
    }
    let timeline = stock_timeline_now(&project.to_string()).ok().unwrap();
    let info = parsed(&timeline.info());
    assert_eq!(info["files"].as_array().unwrap().len(), 1);
    assert_eq!(info["files"][0]["complete"], true, "{}", info["files"][0]["errors"]);
    // The path drawn, the stock and the problems are there.
    for (at, step) in info["steps"].as_array().unwrap().iter().enumerate() {
        assert_eq!((&step["errors"], &step["problems"]), (&json!([]), &json!([])), "{step}");
        assert_eq!(timeline.path(at).is_empty(), step["turnsOnAxis"] == true, "{step}");
        assert!(!timeline.heights(at + 1).is_empty());
    }
    assert!(!preview_part_now(&project.to_string(), "back", "pocket").ok().unwrap().path().is_empty());
}

/// The same shapes on the bed, turned by hand: each call gives the text, and
/// no reason beside it.
#[test]
fn on_the_bed_every_call_gives_the_text() {
    let project = on_bed();
    let moves = moves_of(&project);
    let handed = handed(&project);
    let files = |call: &str| handed.iter().filter(|(what, ..)| what.starts_with(call)).flat_map(|(.., files)| files).count();
    assert_eq!((files("PocketPreview::info"), files("StockTimeline::info"), files("export_steps")), (5, 4, 5));
    for (what, _, files) in &handed {
        for built in files {
            let text = built["gcode"].as_str().unwrap();
            assert!(moves.iter().any(|line| text.contains(line.as_str())), "{what}");
            assert!(built.get("notGivenOut").is_none(), "{what}");
        }
    }
}

/// An inlay's own file, its plug's board, is behind the gate too. No inlay
/// is made on the axis, so the bed's is handed out by the axis's gate.
#[test]
fn an_inlays_own_file_is_behind_the_gate() {
    let mut inlay = on_bed();
    inlay["steps"] = json!([{"id": "j", "name": "Inlay", "material": "hardwood", "regionIds": [0],
        "task": {"type": "flat", "pocketDepth": 2.0, "allowance": 0.1, "clearingToolIds": ["t-endmill"]}}]);
    let project: Project = serde_json::from_value(inlay).unwrap();
    let axis: Project = serde_json::from_value(on_axis()).unwrap();
    let of = |gate: &Project| {
        let timeline = inlay_core::timeline::timeline(&project).unwrap();
        parsed(&StockTimeline { gate: Gate::of(gate), ..StockTimeline::of(timeline, &project) }.info())
    };
    let (bed, axis) = (of(&project), of(&axis));
    let built = |info: &Value| -> Vec<Value> {
        info["parts"].as_array().unwrap().iter().map(|part| part["built"].clone()).filter(|built| !built.is_null()).collect()
    };
    let (bed, axis) = (built(&bed), built(&axis));
    assert_eq!((bed.len(), axis.len()), (1, 1));
    for (bed, axis) in bed.iter().zip(&axis) {
        assert!(bed["gcode"].as_str().unwrap().len() > 100 && bed.get("notGivenOut").is_none());
        assert_eq!((&axis["gcode"], &axis["notGivenOut"]), (&json!(""), &json!(NOT_GIVEN_OUT)));
    }
}

/// The other calls that take a project, or are of its timeline, and answer
/// in words: none has a line of a file in its answer.
#[test]
fn no_other_call_has_a_line_of_a_file_in_its_answer() {
    let project = on_axis();
    let moves = moves_of(&project);
    let text = project.to_string();
    let mut said = vec![
        crate::project_to_file(&text).ok().unwrap(),
        crate::project_from_file(&crate::project_to_file(&text).ok().unwrap()).ok().unwrap(),
        crate::model_checks(&text).ok().unwrap(),
        crate::sides::sides(&text).unwrap(),
        crate::sides::found(&text).unwrap(),
        crate::axis::held(&text).unwrap(),
        crate::pages::page(&text, "back").unwrap(),
    ];
    for id in CUTS {
        said.extend(crate::step_cuts_of(&text, id).unwrap());
        said.extend(crate::step_wood_of(&text, id, None).unwrap());
        said.extend(crate::chamfer_plan(&text, id).ok().unwrap());
    }
    let timeline = stock_timeline_now(&text).ok().unwrap();
    for at in 0..=8 {
        said.push(timeline.left(at, 0.0, 0.0, 80.0, 40.0));
        said.extend(timeline.seen_from(at, "back"));
    }
    for answer in said {
        assert!(!moves.iter().any(|line| answer.contains(line.as_str())), "{answer}");
    }
}

/// The code of each file of the crate but its tests, by the file's name.
fn sources() -> Vec<(String, String)> {
    fn read(folder: &std::path::Path, out: &mut Vec<(String, String)>) {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                read(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let text = std::fs::read_to_string(&path).unwrap().replace("\r\n", "\n");
                // The tests of a file are at its end.
                let code = text.split("\n#[cfg(test)]\nmod tests").next().unwrap().to_string();
                out.push((path.file_name().unwrap().to_str().unwrap().to_string(), code));
            }
        }
    }
    let mut out = Vec::new();
    read(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut out);
    out.retain(|(name, code)| !matches!(name.as_str(), "tests.rs" | "scene.rs") && !code.contains("#![cfg(test)]"));
    out.sort();
    assert!(out.len() > 8, "{}", out.len());
    out
}

/// The functions the page can call, as they are in the crate's code: every
/// `pub fn`, one of a type with the type's name before it.
fn calls() -> Vec<String> {
    let mut out = Vec::new();
    for (_, code) in sources() {
        let mut of = String::new();
        for line in code.lines() {
            if let Some(rest) = line.strip_prefix("impl ") {
                of = format!("{}::", rest.trim_end_matches(" {"));
            }
            let name = |rest: &str| rest.split(['(', '<']).next().unwrap().to_string();
            if let Some(rest) = line.strip_prefix("pub fn ") {
                out.push(name(rest));
            } else if let Some(rest) = line.trim_start().strip_prefix("pub fn ") {
                out.push(format!("{of}{}", name(rest)));
            }
        }
    }
    out.sort();
    out
}

/// Every call of the crate is said to hand out a file's text or not: one
/// that is added fails here until it is in a list above, and one that hands
/// out text is then called in [`handed`].
#[test]
fn every_call_is_said_to_carry_a_files_text_or_not() {
    let calls = calls();
    let mut said: Vec<String> = OF_TEXT.iter().chain(OF_NO_TEXT).map(|name| name.to_string()).collect();
    said.sort();
    let new: Vec<_> = calls.iter().filter(|name| !said.contains(name)).collect();
    let gone: Vec<_> = said.iter().filter(|name| !calls.contains(name)).collect();
    assert!(
        new.is_empty() && gone.is_empty(),
        "New calls: {new:?}. Gone: {gone:?}. A call whose answer has a file's text gives it through Gate and goes in OF_TEXT and in handed(); any other goes in OF_NO_TEXT."
    );
    assert_eq!(calls.len(), said.len(), "a name is there twice");
}

/// Outside the gate no code of the crate names a file's text, and a `Built`
/// goes into an answer by the gate alone.
#[test]
fn a_built_file_is_handed_out_by_the_gate_alone() {
    let mut by_the_gate = 0;
    for (name, code) in sources().into_iter().filter(|(name, _)| name != "gate.rs") {
        for line in code.lines().map(str::trim).filter(|line| !line.starts_with("//")) {
            for word in [".gcode", "\"gcode\"", "carvera", "post::", "Built", "to_json(&built)", "to_string(&built)", "to_value(&built)", ".program"] {
                assert!(!line.contains(word), "{name}: {line}");
            }
            if line.contains("\"built\":") {
                assert!(line.contains("gate.built("), "{name}: {line}");
            }
            by_the_gate += line.matches("gate.built(").count() + line.matches(").built(").count();
        }
    }
    // A step's own file, the stock's, an inlay's and the export's.
    assert_eq!(by_the_gate, 4);
}
