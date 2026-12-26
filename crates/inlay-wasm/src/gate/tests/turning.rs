//! A list with a step that turns the bar in its cuts, as the core itself builds it: no
//! call of the page or of an agent gives its file's text, of one step or of several, and
//! all else is there.

use super::*;
use crate::round_maps::scene::{hand_over, lathe, part_off, turned, whole_list};

/// The steps of `project` that cut, and whether their own file turns the bar in a cut.
fn cuts_of(project: &Value) -> Vec<(String, bool)> {
    let of = |step: &Value| {
        let kind = step["task"]["type"].as_str().unwrap().to_string();
        (kind != "turn").then(|| (step["id"].as_str().unwrap().to_string(), kind != "facing"))
    };
    project["steps"].as_array().unwrap().iter().filter_map(of).collect()
}

/// A line of a file, `text` having none of the core's.
fn has_no_line_of(text: &str, lines: &[String], what: &str) {
    assert!(!lines.iter().any(|line| text.contains(line.as_str())), "{what}");
    assert!(!text.contains("G93") && !text.contains("G92.4"), "{what}");
}

/// The lines of every file of the list as the core writes them.
fn lines_of(project: &Value) -> Vec<String> {
    let of: Project = serde_json::from_value(project.clone()).unwrap();
    let parts = crate::parts_for(&of);
    let list = inlay_core::timeline::timeline_given(&of, &mut Default::default(), None, &parts).unwrap();
    let lines: Vec<String> = list.files.iter().flat_map(|file| file.built.as_ref().unwrap().gcode.lines()).filter(|line| line.starts_with('G') && line.len() >= 12).map(str::to_string).collect();
    // It does cut while the bar turns.
    assert!(lines.iter().filter(|line| line.contains(" A") && !line.starts_with("G0")).count() > 20);
    lines
}

fn held_back_everywhere(project: &Value) {
    hand_over(project);
    let lines = lines_of(project);
    let cuts = cuts_of(project);
    let text = project.to_string();

    // By step: the panel's own file, with its simulation.
    for (id, turns) in &cuts {
        let preview = preview_part_now(&text, id, "pocket").ok().unwrap();
        let info = preview.info();
        let read = parsed(&info);
        if *turns {
            has_no_line_of(&info, &lines, id);
            held_back(&read["built"], id);
        } else {
            assert!(read["built"]["gcode"].as_str().unwrap().contains("\nG0 A28.600") && read["built"].get("notGivenOut").is_none(), "{id}");
        }
        assert!(!preview.path().is_empty() && !preview.heights().is_empty() && read["problems"].is_array(), "{id}");
    }

    // The list: its one file, and every step's checks, moves and stock.
    let timeline = stock_timeline_now(&text).ok().unwrap();
    let info = timeline.info();
    has_no_line_of(&info, &lines, "StockTimeline::info");
    let read = parsed(&info);
    let files = read["files"].as_array().unwrap();
    assert_eq!(files.len(), 1);
    held_back(&files[0]["built"], "StockTimeline::info");
    assert_eq!((&files[0]["complete"], &files[0]["errors"], &files[0]["problems"]), (&json!(true), &json!([]), &json!([])));
    for (k, step) in read["steps"].as_array().unwrap().iter().enumerate() {
        assert_eq!((&step["errors"], &step["problems"]), (&json!([]), &json!([])), "{}", step["stepId"]);
        let of = |(id, _): &&(String, bool)| step["stepId"] == id.as_str();
        if cuts.iter().find(of).is_some() {
            assert!(!timeline.path(k).is_empty() && step["feedMinutes"].as_f64().unwrap() > 0.0, "{}", step["stepId"]);
            assert!(timeline.heights(k) != timeline.heights(k + 1), "{}", step["stepId"]);
            assert_eq!(step["against"][0]["model"], 1);
        }
    }

    // To be saved: each step alone, each two, and all of them.
    let ids: Vec<&str> = cuts.iter().map(|(id, _)| id.as_str()).collect();
    let mut picked: Vec<Vec<&str>> = ids.iter().map(|id| vec![*id]).collect();
    picked.extend((0..ids.len()).flat_map(|a| (a + 1..ids.len()).map(move |b| (a, b))).map(|(a, b)| vec![ids[a], ids[b]]));
    picked.push(ids.clone());
    for some in picked {
        let turns = cuts.iter().any(|(id, turns)| *turns && some.contains(&id.as_str()));
        match export_steps_now(&text, &json!(some).to_string()) {
            Err(why) => assert!(turns && why == TURNING_CUT_NOT_GIVEN_OUT, "{some:?}: {why}"),
            Ok(built) => assert!(!turns && parsed(&built)["gcode"].as_str().unwrap().contains("\nG0 A28.600"), "{some:?}"),
        }
    }
}

#[test]
fn no_file_of_a_lathe_profile_is_given_out() {
    held_back_everywhere(&turned(vec![lathe()]));
}

#[test]
fn no_file_of_a_parting_off_is_given_out() {
    held_back_everywhere(&turned(vec![part_off()]));
}

/// The two with a flat at a locked angle between them: the flat's own file is given, and
/// none that has either of the others in it.
#[test]
fn no_joined_file_with_either_in_it_is_given_out() {
    held_back_everywhere(&whole_list());
}
