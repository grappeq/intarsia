//! A step's own preview in a list that turns the bar in its cuts says what the list says of
//! it, and no call says that a cut was given to a flat stock.

use inlay_core::build::{self, Part};
use inlay_core::sim::TURNS_ON_FLAT;

use super::*;
use crate::round_maps::scene::{hand_over, lathe, part_off, step, turned, whole_list};
use crate::{build_parts_lacking_of, export_steps_now, preview_of, preview_part_now, stock_timeline_now, BuildParts, BUILD_PARTS};

fn read(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

fn project_of(project: &Value) -> Project {
    serde_json::from_value(project.clone()).unwrap()
}

/// As the page asks for it.
fn previewed(project: &Value, id: &str) -> PocketPreview {
    preview_part_now(&project.to_string(), id, "pocket").ok().unwrap()
}

/// As it was before: by itself on a fresh flat board.
fn by_itself(project: &Value, id: &str) -> build::Preview {
    let of = project_of(project);
    build::preview_given(&of, id, Part::Pocket, &parts_for(&of)).unwrap()
}

/// How many steps have cut the stock of the list that is kept.
fn cuts() -> usize {
    TIMELINE.with(|kept| kept.borrow().cuts)
}

/// The move on a line of a file, of a path as the page has it: its ends and whether it is a
/// rapid.
fn move_on(path: &[f32], line: &Value) -> Vec<f32> {
    let line = line.as_f64().unwrap() as f32;
    path.chunks(9).find(|m| m[8] == line).unwrap_or_else(|| panic!("no move on line {line}"))[..7].to_vec()
}

/// The preview of step `id` has every finding of the list and no other, each problem at the
/// same move, and the stock and the bar after the step. What both say, as JSON.
fn says_what_the_list_says(project: &Value, id: &str) -> (Value, Value) {
    let preview = previewed(project, id);
    let info = read(&preview.info());
    let list = stock_timeline_now(&project.to_string()).ok().unwrap();
    let all = read(&list.info());
    let k = all["steps"].as_array().unwrap().iter().position(|went| went["stepId"] == id).unwrap();
    let went = all["steps"][k].clone();
    assert_eq!(went["errors"], json!([]), "{id}");
    let (own, of_list) = (info["problems"].as_array().unwrap(), went["problems"].as_array().unwrap());
    assert_eq!(own.len(), of_list.len(), "{id}: {own:?} {of_list:?}");
    for (own, of_list) in own.iter().zip(of_list) {
        assert_eq!((&own["kind"], &own["message"]), (&of_list["kind"], &of_list["message"]), "{id}");
        assert_eq!(move_on(&preview.path(), &own["line"]), move_on(&list.path(k), &of_list["line"]), "{id}");
    }
    assert_eq!((&info["checks"], &info["against"], &info["fromList"]), (&went["warnings"], &went["against"], &json!(true)), "{id}");
    assert_eq!(info["built"]["stats"], went["stats"], "{id}");
    let grid = list.grid_size(k + 1);
    assert_eq!((&info["cell"], json!([info["nx"], info["ny"]]), &info["start"]), (&all["cell"], json!(grid), &json!(list.grid_start(k + 1))), "{id}");
    assert_eq!(info["simulatedCell"], all["simulatedCell"], "{id}");
    assert!(preview.heights() == list.heights(k + 1), "{id}");
    let same = |own: Option<Vec<f32>>, of_list: Vec<f32>| own.unwrap_or_default().iter().map(|v| v.to_bits()).eq(of_list.iter().map(|v| v.to_bits()));
    assert_eq!(preview.round_grid().unwrap_or_default(), list.round_grid(k + 1), "{id}");
    assert!(same(preview.round_radii(), list.round_radii(k + 1)) && same(preview.round_against(), list.round_against(k + 1)), "{id}");
    (info, went)
}

/// The profile, a flat at a slant and the parting off, each before the list was taken
/// through and after: by itself the first and the last said what the list does not. After
/// the list nothing is cut again, and after a preview the list cuts nothing again. The file
/// is the one that saving the step alone writes.
#[test]
fn a_step_that_turns_the_bar_is_shown_on_the_round_stock() {
    let project = whole_list();
    hand_over(&project);
    for id in ["round", "off"] {
        let was = by_itself(&project, id);
        assert!(was.problems.iter().any(|problem| problem.message == TURNS_ON_FLAT), "{id}");
    }
    // The first asked for takes the list through, and that is all that is ever cut.
    let from = cuts();
    let first = previewed(&project, "off").info();
    assert_eq!(cuts(), from + 3);
    for id in ["round", "flat", "off"] {
        let (info, _) = says_what_the_list_says(&project, id);
        assert_eq!(info["problems"], json!([]), "{id}");
        let preview = previewed(&project, id);
        assert!(preview.round_grid().is_some() && preview.round_radii().is_some() && preview.round_against().is_some(), "{id}");
    }
    assert_eq!(previewed(&project, "off").info(), first);
    assert_eq!(cuts(), from + 3);

    let of = project_of(&project);
    let parts = parts_for(&of);
    TIMELINE.with(|kept| {
        let mut kept = kept.borrow_mut();
        for id in ["round", "flat", "off"] {
            let shown = from_the_list(&of, id, &mut kept, None, &parts).unwrap().unwrap().preview.built;
            let saved = inlay_core::timeline::export_given(&of, &[id.to_string()], &mut kept, &parts).unwrap();
            assert!(shown.gcode.len() > 1000);
            assert_eq!(less_names(&shown.gcode), less_names(&saved.gcode), "{id}");
            // What is the step's alone has its name before it in a saved file.
            let named = format!("{id}: ");
            let unnamed: Vec<&str> = saved.before.iter().map(|line| line.strip_prefix(&named).unwrap_or(line)).collect();
            assert_eq!(shown.before, unnamed, "{id}");
            assert_eq!(shown.stick_out, saved.stick_out, "{id}");
        }
    });
}

/// A file less its title, which has the place in the list of what is saved, and the comment
/// that names each step of a saved file.
fn less_names(gcode: &str) -> Vec<&str> {
    gcode.lines().filter(|line| !line.starts_with("(Test board - ") && !line.starts_with("(Step ")).collect()
}

/// A facing below the profile that thins the neck left at the tailstock: by itself it had
/// nothing to say of the neck or of the part, and the list has both.
#[test]
fn a_flat_that_thins_the_neck_and_cuts_the_part_says_so_by_itself_too() {
    let deep = step("deep", json!({ "type": "facing", "depth": 6.5, "toolId": "t-endmill" }));
    let project = turned(vec![lathe(), deep]);
    hand_over(&project);
    let was = by_itself(&project, "deep");
    assert_eq!((was.problems.len(), was.checks.len()), (0, 0));
    let (info, _) = says_what_the_list_says(&project, "deep");
    let kinds: Vec<&Value> = info["problems"].as_array().unwrap().iter().map(|problem| &problem["kind"]).collect();
    assert!(kinds.contains(&&json!("thin-neck")), "{info}");
    assert!(info["checks"].to_string().contains("Cuts into the part"), "{}", info["checks"]);
    assert!(info["against"][0]["cutInto"].is_object(), "{}", info["against"]);
}

/// A pocket in what was turned away already, with a bit that sticks out as far as it can:
/// by itself the corners of a flat board were in the holder's way.
#[test]
fn a_flat_below_the_profile_does_not_meet_what_was_turned_away() {
    let mut pocket = step("pocket", json!({ "type": "pocket", "depth": 4.0, "clearingToolIds": ["short"] }));
    pocket["regionIds"] = json!([0]);
    let mut project = turned(vec![lathe(), pocket]);
    project["design"]["regions"] = json!([{ "id": 0, "outer": [[17.0, 5.0], [24.0, 4.2], [25.0, 9.0], [18.0, 9.6]], "holes": [] }]);
    let mut short = project["tools"][0].clone();
    (short["id"], short["name"], short["fluteLength"], short["shankDiameter"], short["length"]) = (json!("short"), json!("short"), json!(4.0), json!(3.175), json!(4.5));
    project["tools"].as_array_mut().unwrap().push(short);
    hand_over(&project);
    let was = by_itself(&project, "pocket");
    assert!(was.problems.iter().any(|problem| problem.kind.name() == "stick-out"), "{:?}", was.problems);
    let (info, _) = says_what_the_list_says(&project, "pocket");
    assert_eq!(info["problems"], json!([]));
}

/// A flat above the profile is shown out of the list too, on the bar as round as it is; the
/// bar is not seen round yet, as the list has it. For any step of such a list the page is
/// asked for the parts of all of it.
#[test]
fn a_flat_above_the_profile_has_no_round_bar_yet() {
    let flat = step("flat", json!({ "type": "facing", "depth": 3.0, "toolId": "t-endmill" }));
    let project = turned(vec![flat, lathe()]);
    BUILD_PARTS.with(|parts| parts.replace(BuildParts::default()));
    assert_eq!(build_parts_lacking_of(&project.to_string(), Some("flat")).unwrap(), "[1]");
    hand_over(&project);
    let (info, _) = says_what_the_list_says(&project, "flat");
    assert!(info["checks"].to_string().contains("Cuts into the part"), "{}", info["checks"]);
    let preview = previewed(&project, "flat");
    assert!(preview.round_grid().is_none() && preview.round_radii().is_none() && preview.round_against().is_none());
}

/// A suppressed profile is shown as the list would have it with the profile in it, twice the
/// same, and what is kept of the list stays: nothing of it is cut again.
#[test]
fn a_suppressed_profile_is_shown_as_if_it_were_in_the_list() {
    let mut project = whole_list();
    hand_over(&project);
    let within = previewed(&project, "round");
    project["steps"][0]["suppressed"] = json!(true);
    // The parting off alone turns the bar: the list stays laid from the axis.
    hand_over(&project);
    stock_timeline_now(&project.to_string()).ok().unwrap();
    let from = cuts();
    let shown = previewed(&project, "round");
    assert_eq!((shown.info(), shown.round_radii()), (within.info(), within.round_radii()));
    assert_eq!(previewed(&project, "round").info(), shown.info());
    let list = stock_timeline_now(&project.to_string()).ok().unwrap();
    assert_eq!((cuts(), &read(&list.info())["steps"][0]["suppressed"]), (from, &json!(true)));

}

/// The one step of a list that turns the bar, suppressed: the page is asked for the maps of
/// the list with it in it, those of the list as it is kept beside them, and it is checked
/// against the part as it is when it is not suppressed. So with a quarter turn above it, a
/// slant, and a second suppressed one beside it.
#[test]
fn the_only_profile_of_a_list_is_checked_while_it_is_suppressed() {
    let to = |angle: f64| step("t", json!({ "type": "turn", "to": angle }));
    let flat = step("flat", json!({ "type": "facing", "depth": 3.0, "toolId": "t-endmill" }));
    for (before, after) in [(vec![], vec![]), (vec![to(90.0), flat.clone()], vec![]), (vec![to(28.6), flat], vec![part_off()])] {
        let within = turned([before.clone(), vec![lathe()]].concat());
        crate::MODEL_MAPS.with(|maps| maps.replace(Default::default()));
        hand_over(&within);
        let is = previewed(&within, "round");

        crate::MODEL_MAPS.with(|maps| maps.replace(Default::default()));
        let mut project = turned([before, vec![lathe()], after].concat());
        for step in project["steps"].as_array_mut().unwrap() {
            if step["id"] == "round" || step["id"] == "off" {
                step["suppressed"] = json!(true);
            }
        }
        hand_over(&project);
        assert_eq!(crate::model_maps_lacking_of(&project.to_string()).unwrap(), "[]");
        let shown = previewed(&project, "round");
        let (info, own) = (read(&shown.info()), read(&is.info()));
        assert!(!info["checks"].to_string().contains("not checked against the part"), "{}", info["checks"]);
        assert!(info["against"][0].is_object() && info["against"][0].get("notCheckedRound").is_none(), "{}", info["against"]);
        assert_eq!((&info["against"], &info["checks"], &info["problems"]), (&own["against"], &own["checks"], &own["problems"]));
        let bits = |of: &PocketPreview| of.round_against().map(|against| against.iter().map(|v| v.to_bits()).collect::<Vec<_>>());
        assert!(bits(&shown).is_some() && bits(&shown) == bits(&is));
        // The list as it is goes on from its own maps.
        let list = read(&stock_timeline_now(&project.to_string()).ok().unwrap().info());
        assert!(!list.to_string().contains("not checked against the part"), "{list}");
        assert_eq!(crate::model_maps_lacking_of(&project.to_string()).unwrap(), "[]");
    }
}

/// Every call of the crate that simulates, or answers from a stock that was, on a list that
/// turns the bar: `previewPart` of both parts, `stockTimeline`, `exportSteps`, `checkFit`,
/// `stepWood` and `fromAngle`. None has the words of a cut given to a flat stock.
#[test]
fn no_call_says_that_a_turning_cut_was_given_to_a_flat_stock() {
    let mut project = turned(vec![lathe(), part_off()]);
    hand_over(&project);
    let text = project.to_string();
    let of = project_of(&project);
    let parts = parts_for(&of);
    let mut said = vec![stock_timeline_now(&text).ok().unwrap().info()];
    for id in ["round", "off"] {
        said.push(previewed(&project, id).info());
        said.push(export_steps_now(&text, &json!([id]).to_string()).unwrap_err());
        // `previewPart` of a plug, and `checkFit`, which has no answer without one.
        said.push(preview_of(&of, id, Part::Plug, &parts).err().unwrap().join("\n"));
        said.push(format!("{:?}", crate::step_wood_of(&text, id, None)));
    }
    said.push(export_steps_now(&text, r#"["round", "off"]"#).unwrap_err());
    let angle = crate::from_angle::from_angle(&text, 2, 37.5).ok().unwrap();
    said.push(angle.map(|seen| seen.info()).unwrap_or_default());
    // On the bed the step is refused before there is a file.
    let base = project["base"].as_object_mut().unwrap();
    base.retain(|key, _| !["held", "bar", "inChuck", "tailstock", "inFarChuck", "heldOn"].contains(&key.as_str()));
    let bed = project_of(&project);
    assert!(by_the_list(&bed, "round").is_none());
    said.push(preview_of(&bed, "round", Part::Pocket, &parts).err().unwrap().join("\n"));
    for answer in said {
        assert!(!answer.contains(TURNS_ON_FLAT) && !answer.contains("Internal error"), "{answer}");
    }
}

/// A list that turns the bar only between its cuts is previewed as it was: by itself, with
/// nothing of the list beside it.
#[test]
fn a_step_on_a_flat_stock_is_previewed_as_it_was() {
    let flat = step("flat", json!({ "type": "facing", "depth": 0.5, "toolId": "t-endmill" }));
    let project = turned(vec![step("t", json!({ "type": "turn", "to": 28.6 })), flat]);
    let preview = previewed(&project, "flat");
    let info = read(&preview.info());
    assert!(["fromList", "start", "against"].iter().all(|name| info.get(name).is_none()), "{info}");
    // Its heights are not thinned.
    assert!(info["simulatedCell"].is_f64() && info["simulatedCell"] == info["cell"], "{info}");
    assert!(preview.round_grid().is_none() && preview.round_radii().is_none() && preview.round_against().is_none());
    assert!(*preview.preview == by_itself(&project, "flat"));
}

/// A profile with so short a bit that the collet hits the bar, which only the list finds:
/// its file is not to be run, and the parting off below warns of the bar that then still
/// stands, shown by itself as in the list's file, whichever is asked for first.
#[test]
fn a_step_below_a_file_not_to_be_run_warns_in_every_call() {
    let mut round = lathe();
    round["task"]["clearingToolIds"] = json!(["stub"]);
    let mut project = turned(vec![round, part_off()]);
    for name in ["tailstock", "inFarChuck", "heldOn"] {
        project["base"].as_object_mut().unwrap().remove(name);
    }
    project["machine"]["holderDiameter"] = json!(5.0);
    // Further from the jaws, for the wider collet.
    project["design"]["width"] = json!(42.0);
    project["design"]["models"][0]["at"] = json!([22.0, 2.0]);
    let mut stub = project["tools"][0].clone();
    (stub["id"], stub["name"], stub["fluteLength"], stub["length"]) = (json!("stub"), json!("stub"), json!(2.5), json!(3.0));
    project["tools"].as_array_mut().unwrap().push(stub);
    hand_over(&project);
    let from = cuts();
    let of = project_of(&project);
    let alone = build::build_given(&of, "off", Part::Pocket, None, None, &parts_for(&of)).unwrap();
    let said = |built: &Value| built["warnings"].as_array().unwrap().iter().filter(|line| line.as_str().unwrap().contains("The bar sticks out 23.97 mm")).count();
    assert_eq!(said(&read(&previewed(&project, "off").info())["built"]), 1);
    let list = read(&stock_timeline_now(&project.to_string()).ok().unwrap().info());
    let kinds: Vec<&Value> = list["steps"][0]["problems"].as_array().unwrap().iter().map(|problem| &problem["kind"]).collect();
    assert!(kinds.contains(&&json!("stick-out")) && list["steps"][0]["errors"] == json!([]), "{}", list["steps"][0]);
    assert_eq!(said(&list["files"][0]["built"]), 1);
    assert_eq!(cuts(), from + 2);
    // By itself, as no call of the page has it, it is not known.
    assert_eq!(said(&json!({ "warnings": alone.warnings })), 0);
}
