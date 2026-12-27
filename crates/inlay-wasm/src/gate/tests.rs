//! Every call that hands a file's text to the page: it gives the text of a
//! file at locked angles, on the bed and on the 4th axis, and holds back one
//! that cuts while the bar turns; and every call of the crate, said to be one
//! or not.

use std::rc::Rc;

use inlay_core::axis::TURNING_CUT_NOT_GIVEN_OUT;
use inlay_core::project::Project;
use serde_json::{json, Value};

use super::scene::{at_slants, on_axis, on_bed, CUTS, SLANT_CUTS};
use super::*;

mod held_back;
mod turning;

use crate::{export_steps_now, preview_part_now, stock_timeline_now, PocketPreview, StockTimeline};

/// The calls whose answer carries a file's text: `PocketPreview.info` of
/// what `previewPart` makes, `StockTimeline.info` (the stock's files and the
/// inlays' own) of what `stockTimeline` makes, and `exportSteps`. The first
/// two are called in [`handed`], the last in [`exported`].
const OF_TEXT: [&str; 3] = ["PocketPreview::info", "StockTimeline::info", "export_steps"];

/// Every other function the page can call: none has a file's text, or
/// anything a file could be made from as text, in its answer.
const OF_NO_TEXT: &[&str] = &[
    "core_version",
    "turned_outline",
    "StockTimeline::round_grid",
    "StockTimeline::round_radii",
    "StockTimeline::round_against",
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
    "model_features_of_angle",
    "model_unreached",
    "match_features",
    "match_scaled",
    "carried_levels",
    "model_refitted",
    "model_scaled",
    "model_mesh",
    "model_turned",
    "model_angles",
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
    "PocketPreview::round_grid",
    "PocketPreview::round_radii",
    "PocketPreview::round_against",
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
    "from_angle",
    "StockAtAngle::info",
    "StockAtAngle::heights",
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
    "angle_page",
    "angle_bringing_up",
    "step_sides",
    "found_again",
    "thread_numbers",
    "material_held",
    "jaws_on_bar",
    "reach_on_bar",
    "clearances_on_bar",
    "model_map_key",
    "model_map_kept",
    "model_map",
    "model_maps_lacking",
    "build_parts_lacking",
    "build_part_keep",
    "build_part_kept",
];

fn parsed(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

/// Every answer that shows a file with all else there is of it, by the call
/// and what it was asked for, and the files in it. `cuts` are the steps of the
/// project that cut.
fn handed(project: &Value, cuts: &[&str]) -> Vec<(String, Value, Vec<Value>)> {
    let text = project.to_string();
    let mut out = Vec::new();
    // A step's own file, the one that clears only what is left as the list
    // makes it too.
    for id in cuts {
        let info = parsed(&preview_part_now(&text, id, "pocket").ok().unwrap().info());
        out.push((format!("PocketPreview::info {id}"), info.clone(), vec![info["built"].clone()]));
    }
    let info = parsed(&stock_timeline_now(&text).ok().unwrap().info());
    let files = info["files"].as_array().unwrap().iter().map(|file| file["built"].clone()).collect();
    out.push(("StockTimeline::info".into(), info, files));
    out
}

/// What `exportSteps` answers for a project, whose files are made to be
/// saved: of one step at a time, and on the axis of all of them too, which
/// are one file.
fn exported(project: &Value, cuts: &[&str]) -> Vec<(String, Result<Value, String>)> {
    let mut picked: Vec<Vec<&str>> = cuts.iter().map(|id| vec![*id]).collect();
    if project["base"]["held"] == "axis" {
        picked.push(cuts.to_vec());
    }
    let text = project.to_string();
    let export = |ids: &Vec<&str>| export_steps_now(&text, &json!(ids).to_string()).map(|built| parsed(&built));
    picked.iter().map(|ids| (format!("export_steps {ids:?}"), export(ids))).collect()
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

/// Each call gives the text of the files of `project` as the core writes it,
/// and no reason beside it. How many files each call of [`OF_TEXT`] gave, and
/// the texts.
fn given(project: &Value, cuts: &[&str]) -> ([usize; 3], Vec<String>) {
    let moves = moves_of(project);
    let mut handed = handed(project, cuts);
    for (what, answer) in exported(project, cuts) {
        let built = answer.unwrap();
        handed.push((what, built.clone(), vec![built]));
    }
    let mut texts = Vec::new();
    for (what, _, files) in &handed {
        for built in files {
            let text = built["gcode"].as_str().unwrap();
            assert!(moves.iter().any(|line| text.contains(line.as_str())), "{what}");
            assert!(built.get("notGivenOut").is_none(), "{what}");
            texts.push(text.to_string());
        }
    }
    let of: Project = serde_json::from_value(project.clone()).unwrap();
    for file in inlay_core::timeline::timeline(&of).unwrap().files {
        assert!(texts.contains(&file.built.unwrap().gcode));
    }
    (OF_TEXT.map(|call| handed.iter().filter(|(what, ..)| what.starts_with(call)).map(|(.., files)| files.len()).sum()), texts)
}

/// The shapes on the bed, turned by hand: each call gives the text.
#[test]
fn on_the_bed_every_call_gives_the_text() {
    let (files, texts) = given(&on_bed(), &CUTS);
    assert_eq!(files, [5, 4, 5]);
    assert!(texts.iter().all(|text| !text.contains("\nG0 A")));
}

/// The bar cut at 0, 90, 180 and 270: each call gives the text, the turns in
/// it, and the one file of the list has them all.
#[test]
fn on_the_axis_every_call_gives_the_text_at_quarter_angles() {
    let (files, texts) = given(&on_axis(), &CUTS);
    assert_eq!(files, [5, 1, 6]);
    assert!(texts.iter().all(|text| text.contains("\nG0 A")));
    let whole = |text: &&String| ["0", "90", "180", "270"].iter().all(|to| text.contains(&format!("\nG0 A{to}.000\n")));
    assert_eq!(texts.iter().filter(whole).count(), 2);
}

/// The bar cut at 37.5 and 210: the same.
#[test]
fn on_the_axis_every_call_gives_the_text_at_a_slant() {
    let (files, texts) = given(&at_slants(), &SLANT_CUTS);
    assert_eq!(files, [3, 1, 4]);
    // Its own preview and export, the list's file and the export of all.
    for turn in ["\nG0 A37.500\n", "\nG0 A210.000\n"] {
        assert_eq!(texts.iter().filter(|text| text.contains(turn)).count(), 4, "{turn}");
    }
}

/// An export the core refuses says the core's reasons, on the axis as on the
/// bed, and no line of the lock.
#[test]
fn an_export_on_the_axis_with_nothing_to_cut_says_the_cores_reason() {
    for ids in [json!(["t90"]), json!([])] {
        let of = |project: Value| export_steps_now(&project.to_string(), &ids.to_string()).unwrap_err();
        let said = of(on_axis());
        assert!(!said.is_empty() && !said.contains("Not given out"), "{said}");
    }
}

/// Puts a cut while the bar turns into a built file's text, before its end.
fn turning(built: &mut Built) {
    let (before, end) = built.gcode.rsplit_once("M30").unwrap();
    built.gcode = format!("{before}G1 X1.000 A5.000 F10\nM30{end}");
}

/// The text is left empty with the line beside it, and all else is there.
fn held_back(built: &Value, what: &str) {
    assert_eq!((&built["gcode"], &built["notGivenOut"]), (&json!(""), &json!(TURNING_CUT_NOT_GIVEN_OUT)), "{what}");
    assert!(built["stats"]["minutes"].as_f64().unwrap() > 0.0, "{what}");
    assert!(built["stats"]["lines"].as_u64().unwrap() > 50, "{what}");
    assert!(built["fileName"].as_str().is_some_and(|name| !name.is_empty()), "{what}");
}

/// A file that cuts while the bar turns: every call that hands out a file
/// gives its text empty and says why, and the rest of it as it is, with
/// nothing in the answer a line of it. A bed's file with such a line, which
/// the core never writes, is held back too.
#[test]
fn no_text_of_a_file_that_cuts_while_the_bar_turns_is_handed_out() {
    assert_eq!(TURNING_CUT_NOT_GIVEN_OUT, "Not given out: a cut while the bar turns has not been tried on this machine.");
    for (project, cuts) in [(on_axis(), &CUTS[..]), (at_slants(), &SLANT_CUTS[..]), (on_bed(), &CUTS[..])] {
        let moves = moves_of(&project);
        let text = project.to_string();
        let of: Project = serde_json::from_value(project).unwrap();
        // PocketPreview::info.
        for id in cuts {
            let PocketPreview { preview, gate, .. } = preview_part_now(&text, id, "pocket").ok().unwrap();
            let mut preview = (*preview).clone();
            turning(&mut preview.built);
            let preview = PocketPreview { preview: Rc::new(preview), gate, listed: None };
            let info = preview.info();
            held_back(&parsed(&info)["built"], id);
            assert!(!moves.iter().any(|line| info.contains(line.as_str())), "{id}");
            assert!(!preview.path().is_empty() && !preview.heights().is_empty(), "{id}");
        }
        // StockTimeline::info, the stock's files.
        let mut timeline = inlay_core::timeline::timeline(&of).unwrap();
        timeline.files.iter_mut().for_each(|file| turning(file.built.as_mut().unwrap()));
        let info = StockTimeline::of(timeline, &of).info();
        assert!(!moves.iter().any(|line| info.contains(line.as_str())));
        let info = parsed(&info);
        for file in info["files"].as_array().unwrap() {
            held_back(&file["built"], "StockTimeline::info");
            assert_eq!((&file["complete"], &file["errors"]), (&json!(true), &json!([])));
        }
        // What exportSteps asks of the file it has made.
        let ids = [cuts[0].to_string()];
        let mut built = inlay_core::timeline::export(&of, &ids, &mut Default::default()).unwrap();
        let gate = Gate::of(&of);
        assert_eq!(gate.passed(&built), Ok(()));
        turning(&mut built);
        assert_eq!(gate.passed(&built).unwrap_err(), TURNING_CUT_NOT_GIVEN_OUT);
        held_back(&gate.built(&built), "export_steps");
    }
}

/// An inlay's own file, its plug's board, is behind the gate too: given as it
/// is, and held back with a cut while turning in it.
#[test]
fn an_inlays_own_file_is_behind_the_gate() {
    let mut inlay = on_bed();
    inlay["steps"] = json!([{"id": "j", "name": "Inlay", "material": "hardwood", "regionIds": [0],
        "task": {"type": "flat", "pocketDepth": 2.0, "allowance": 0.1, "clearingToolIds": ["t-endmill"]}}]);
    let project: Project = serde_json::from_value(inlay).unwrap();
    let own = |turns: bool| {
        let mut timeline = inlay_core::timeline::timeline(&project).unwrap();
        if turns {
            timeline.parts.iter_mut().filter_map(|part| part.built.as_mut()).for_each(turning);
        }
        let info = parsed(&StockTimeline::of(timeline, &project).info());
        let built: Vec<Value> = info["parts"].as_array().unwrap().iter().map(|part| part["built"].clone()).filter(|built| !built.is_null()).collect();
        assert_eq!(built.len(), 1);
        built[0].clone()
    };
    let bed = own(false);
    assert!(bed["gcode"].as_str().unwrap().len() > 100 && bed.get("notGivenOut").is_none());
    held_back(&own(true), "an inlay's own");
}

/// A step that finds nothing left to cut has a file with no A, which no call
/// gives the text of, and why stands beside it. The list builds and simulates
/// it, and the files that turn A are given.
#[test]
fn a_file_on_the_axis_with_no_a_is_not_given_out() {
    let mut project = on_axis();
    // As deep as the step before cut it: nothing is left.
    project["steps"][1]["task"]["depth"] = json!(4.0);
    let text = project.to_string();
    let of: Project = serde_json::from_value(project.clone()).unwrap();
    let none = "None of its steps finds anything to cut: there is no file to run.";
    for id in CUTS {
        let built = parsed(&preview_part_now(&text, id, "pocket").ok().unwrap().info())["built"].clone();
        if id == "left" {
            assert_eq!((&built["gcode"], &built["notGivenOut"]), (&json!(""), &json!(none)));
        } else {
            assert!(built["gcode"].as_str().unwrap().contains("\nG0 A") && built.get("notGivenOut").is_none(), "{id}");
        }
    }
    let info = parsed(&stock_timeline_now(&text).ok().unwrap().info());
    assert_eq!((&info["files"][0]["complete"], &info["steps"][1]["errors"]), (&json!(true), &json!([])));
    assert!(info["files"][0]["built"]["gcode"].as_str().unwrap().contains("\nG0 A90.000"));
    // A file of the list with no A, were there one: the text is held back
    // there too, and a file made to be saved would be refused.
    let mut timeline = inlay_core::timeline::timeline(&of).unwrap();
    timeline.files[0].built = timeline.steps[1].part.as_ref().unwrap().as_ref().as_ref().ok().cloned();
    assert_eq!(Gate::of(&of).passed(timeline.files[0].built.as_ref().unwrap()).unwrap_err(), none);
    let info = parsed(&StockTimeline::of(timeline, &of).info());
    let built = &info["files"][0]["built"];
    assert_eq!((&built["gcode"], &built["notGivenOut"]), (&json!(""), &json!(none)));
    // The export refuses it in the same words, and gives what turns A.
    let export = |ids: Value| export_steps_now(&text, &ids.to_string());
    assert_eq!(export(json!(["left"])).unwrap_err(), none);
    assert!(parsed(&export(json!(["left", "back"])).unwrap())["gcode"].as_str().unwrap().contains("\nG0 A90.000"));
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
        crate::model_maps_lacking_of(&text).unwrap(),
        crate::build_parts_lacking_of(&text, None).unwrap(),
        crate::model_map_key_of(&project["design"]["models"][0].to_string(), &text).unwrap(),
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

/// The code of a file less each of its test modules, wherever they stand,
/// and the names of those that are files of their own. A module's block ends
/// at the first brace in the first column: where one of its texts has such a
/// brace, the rest of it is taken for code, and no code for a test. So is
/// anything else that is marked for tests alone.
fn less_tests(text: &str) -> (String, Vec<String>) {
    let (mut code, mut files) = (String::new(), Vec::new());
    let text = text.replace("\r\n", "\n");
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        let module = lines.peek().filter(|_| line == "#[cfg(test)]").and_then(|next| {
            let next = ["pub(crate) mod ", "mod "].iter().find_map(|start| next.strip_prefix(start))?;
            match next.strip_suffix(';') {
                Some(name) => Some((name.to_string(), true)),
                None => next.strip_suffix(" {").map(|name| (name.to_string(), false)),
            }
        });
        match module {
            Some((name, true)) => {
                lines.next();
                files.push(name);
            }
            Some((_, false)) => while lines.next().is_some_and(|line| line != "}") {},
            None => {
                code.push_str(line);
                code.push('\n');
            }
        }
    }
    (code, files)
}

/// The code of each file of the crate but its tests, by the file's name.
fn sources() -> Vec<(String, String)> {
    fn read(folder: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                read(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }
    let mut paths = Vec::new();
    read(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut paths);
    let (mut out, mut tests) = (Vec::new(), Vec::new());
    for path in paths {
        let text = std::fs::read_to_string(&path).unwrap();
        let (code, files) = less_tests(&text);
        // Where the modules a file names are: beside lib.rs, and in a folder
        // of the file's own name beside any other.
        let folder = if path.ends_with("lib.rs") { path.parent().unwrap().to_path_buf() } else { path.with_extension("") };
        for name in files {
            tests.extend([folder.join(format!("{name}.rs")), folder.join(name)]);
        }
        if !text.lines().any(|line| line == "#![cfg(test)]") {
            out.push((path, code));
        }
    }
    out.retain(|(path, _)| !tests.iter().any(|test| path.starts_with(test)));
    let mut out: Vec<(String, String)> = out.into_iter().map(|(path, code)| (path.file_name().unwrap().to_str().unwrap().to_string(), code)).collect();
    out.sort();
    assert!(out.len() > 8, "{}", out.len());
    out
}

/// What of `code` the page can call or read, whether it is marked for the
/// page or not: every `pub fn`, `async` and the like too, one of a type with
/// the type's name before it; every public field, which the page reads as a
/// getter; every public enum; and every block of functions of the page's own
/// that the core calls, which could be given a text.
fn calls_in(code: &str) -> Vec<String> {
    let mut out = Vec::new();
    let name = |rest: &str| rest.split(|c: char| !(c.is_alphanumeric() || c == '_')).next().unwrap().to_string();
    let (mut of, mut fields): (String, Option<String>) = (String::new(), None);
    for line in code.lines() {
        let indented = line.starts_with(' ');
        let mut line = line.trim_start();
        if line.starts_with("//") {
            continue;
        }
        // What it is marked with may stand on its own line.
        while line.starts_with("#[") {
            line = line.split_once(']').map_or("", |(_, rest)| rest.trim_start());
        }
        if line.starts_with("extern ") && line.ends_with('{') {
            out.push("extern".to_string());
        }
        if let Some(rest) = line.strip_prefix("impl ").filter(|_| !indented) {
            of = format!("{}::", rest.trim_end_matches(" {"));
        }
        if line == "}" && !indented {
            fields = None;
        }
        let Some(mut rest) = line.strip_prefix("pub ") else { continue };
        while let Some(less) = ["async ", "const ", "unsafe ", "extern \"C\" "].iter().find_map(|word| rest.strip_prefix(word)) {
            rest = less;
        }
        if let Some(rest) = rest.strip_prefix("fn ") {
            out.push(if indented { format!("{of}{}", name(rest)) } else { name(rest) });
        } else if let Some(rest) = rest.strip_prefix("enum ") {
            out.push(format!("enum {}", name(rest)));
        } else if let Some(rest) = rest.strip_prefix("struct ") {
            let of = name(rest);
            // Fields on the struct's own line, by their name, or by their type where they have none.
            let own = rest.match_indices("pub ").map(|(at, _)| format!("{of}.{}", name(&rest[at + 4..])));
            out.extend(own);
            fields = rest.ends_with('{').then_some(of);
        } else if let Some(of) = &fields {
            out.push(format!("{of}.{}", name(rest)));
        }
    }
    out
}

/// The functions the page can call, as they are in the crate's code.
fn calls() -> Vec<String> {
    let mut out: Vec<String> = sources().iter().flat_map(|(_, code)| calls_in(code)).collect();
    out.sort();
    out
}

/// The reading of the code itself, on a made-up file: a call after a test
/// module is seen, whatever a page can be given one by, and what is in a
/// test module is not.
#[test]
fn a_call_is_seen_wherever_it_stands_and_whatever_it_is() {
    let text = r##"
#[wasm_bindgen]
pub struct Shown {
    inner: u32,
    pub text: String,
    #[wasm_bindgen(readonly)]
    pub lines: u32,
    pub(crate) own: u32,
}

#[wasm_bindgen]
impl Shown {
    #[wasm_bindgen(getter)]
    pub fn info(&self) -> String {
        String::new()
    }
}

#[cfg(test)]
mod tests {
    pub fn only_a_test() {
    }
}

#[cfg(test)]
pub(crate) mod scene;

// pub fn said_in_a_comment()
#[wasm_bindgen(js_name = lateText)]
pub fn late_text(project_json: &str) -> String {
    String::new()
}

#[cfg(test)]
mod more_tests {
    pub fn another_test() {}
}

#[wasm_bindgen]
pub async fn later_text() -> String {
    String::new()
}

#[wasm_bindgen(js_name = onOneLine)] pub fn on_one_line<T>(of: T) {}
pub(crate) fn of_the_crate() {}
pub struct Pair(pub String, u32);
pub struct Closed {
    own: u32,
}
pub enum Kind {
    One = "one",
}
#[wasm_bindgen]
extern "C" {
    fn save(text: &str);
}
"##;
    let seen = ["Shown.text", "Shown.lines", "Shown::info", "late_text", "later_text", "on_one_line", "Pair.String", "enum Kind", "extern"];
    for text in [text.to_string(), text.replace('\n', "\r\n")] {
        let (code, files) = less_tests(&text);
        assert_eq!(files, ["scene"]);
        assert_eq!(calls_in(&code), seen);
    }
    // And of the crate itself, what stands after the first tests of lib.rs.
    let all = sources();
    let (_, lib) = all.iter().find(|(name, _)| name == "lib.rs").unwrap();
    assert!(lib.contains("pub fn build_part_kept(") && !lib.contains("mod model_map_tests"));
    assert!(all.iter().all(|(name, _)| !["tests.rs", "scene.rs", "room.rs", "held.rs"].contains(&name.as_str())));
}

/// Every call of the crate is said to hand out a file's text or not: one
/// that is added fails here until it is in a list above, and one that hands
/// out text is then called in [`handed`] or [`exported`].
#[test]
fn every_call_is_said_to_carry_a_files_text_or_not() {
    let calls = calls();
    let mut said: Vec<String> = OF_TEXT.iter().chain(OF_NO_TEXT).map(|name| name.to_string()).collect();
    said.sort();
    let new: Vec<_> = calls.iter().filter(|name| !said.contains(name)).collect();
    let gone: Vec<_> = said.iter().filter(|name| !calls.contains(name)).collect();
    assert!(
        new.is_empty() && gone.is_empty(),
        "New calls: {new:?}. Gone: {gone:?}. A call whose answer has a file's text gives it through Gate and goes in OF_TEXT and in handed() or exported(); any other goes in OF_NO_TEXT."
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
    // And the export refuses, once its file is built and before it is given.
    let all = sources();
    let (_, lib) = all.iter().find(|(name, _)| name == "lib.rs").unwrap();
    assert!(lib.contains("    gate.passed(&built)?;\n    Ok(gate.built(&built).to_string())\n"));
}
