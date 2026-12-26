//! The page gives a part once, and a step that turns the bar is held against it.

use serde_json::{json, Value};

use super::scene::{hand_over, lathe, part, step, turned, whole_list};
use crate::{model_map_of, model_maps_lacking_of, stock_timeline_now, MODEL_MAPS};

fn info(project: &Value) -> Value {
    serde_json::from_str(&stock_timeline_now(&project.to_string()).ok().unwrap().info()).unwrap()
}

fn lacking(project: &Value) -> String {
    model_maps_lacking_of(&project.to_string()).unwrap()
}

fn give(project: &Value) {
    model_map_of(&part(), &project["design"]["models"][0].to_string(), &project.to_string()).unwrap();
}

const UNCHECKED: &str = "not checked against the part";

/// The part's lines are kept in the call that makes its own map, the page asks for no
/// more, and the list is checked: no step says it is not, and the part says what is left.
#[test]
fn a_part_given_once_is_checked_round_the_bar() {
    let project = whole_list();
    hand_over(&project);
    assert_eq!(lacking(&project), "[]");
    let info = info(&project);
    for step in info["steps"].as_array().unwrap() {
        assert_eq!((&step["errors"], &step["problems"]), (&json!([]), &json!([])), "{}", step["stepId"]);
        assert!(!step["warnings"].to_string().contains(UNCHECKED), "{}", step["warnings"]);
        assert!(step["against"][0].get("notCheckedRound").is_none() && step["against"][0].get("cutRound").is_none(), "{}", step["against"]);
    }
    let part = &info["models"][0];
    assert!(part.get("notCheckedRoundSteps").is_none(), "{part}");
}

/// A list that turns the bar only between its cuts wants none, though it is laid from
/// the axis; once a profile is in it the part is named again, and given it lacks nothing.
/// So it is once the profile is suppressed.
#[test]
fn a_part_is_named_again_once_its_list_turns_the_bar_as_it_cuts() {
    let to = step("t", json!({ "type": "turn", "to": 28.6 }));
    let locked = turned(vec![to.clone()]);
    give(&locked);
    assert_eq!((lacking(&locked), MODEL_MAPS.with(|maps| maps.borrow().len())), ("[]".into(), 1));
    let round = turned(vec![to.clone(), lathe()]);
    assert_eq!(lacking(&round), "[1]");
    give(&round);
    assert_eq!(lacking(&round), "[]");
    let mut suppressed = lathe();
    suppressed["suppressed"] = json!(true);
    assert_eq!(lacking(&turned(vec![to, suppressed])), "[]");
}

/// With the part's own map at hand and its lines not, the step's line for the part says
/// that it was not checked, and so does the part's; given then, neither does.
#[test]
fn a_part_whose_lines_are_not_at_hand_is_marked() {
    let project = turned(vec![lathe()]);
    hand_over(&project);
    MODEL_MAPS.with(|maps| {
        // The part's own map alone, on the grid of this list.
        let of: inlay_core::project::Project = serde_json::from_value(project.clone()).unwrap();
        let placed = of.design.as_ref().unwrap().models[0].clone();
        let key = super::key(&of, &placed).unwrap();
        let grid = inlay_core::between::laying::Laying::of(&of).unwrap().first();
        let triangles = crate::triangles_of(&part());
        let own = inlay_core::against::ModelMap::new(&triangles, &placed, grid, 14.0).unwrap();
        let mut only = inlay_core::against::Maps::default();
        only.keep(own).unwrap();
        assert!(maps.replace(only).get(&key).is_some());
    });
    let went = info(&project);
    let against = &went["steps"][0]["against"][0];
    assert_eq!((&against["notCheckedRound"], against.get("cutRound")), (&json!(true), None));
    assert!(went["steps"][0]["warnings"].to_string().contains(UNCHECKED));
    let summary = &went["models"][0];
    assert_eq!((&summary["notCheckedRoundSteps"], summary.get("leftRound")), (&json!(["round"]), None));

    assert_eq!(lacking(&project), "[1]");
    give(&project);
    let went = info(&project);
    assert!(went["steps"][0]["against"][0].get("notCheckedRound").is_none() && went["models"][0].get("notCheckedRoundSteps").is_none());
    assert!(!went["steps"][0]["warnings"].to_string().contains(UNCHECKED));
}

/// What stands on the part reaches the page, how thick and how much: nothing cut into it
/// where the whole of it is turned, and the bar on its collar where only the rest is.
#[test]
fn what_is_left_round_the_bar_reaches_the_page() {
    let mut project = turned(vec![lathe()]);
    hand_over(&project);
    let turned = info(&project);
    assert!(turned["models"][0].get("tiedRound").is_none() && turned["models"][0].get("drawnRound").is_none());
    // Not turned to size, up to where the profile's stretch begins.
    project["steps"][0]["task"]["from"] = json!(5.0);
    let part = &info(&project)["models"][0];
    let over = &part["leftRound"]["overOutline"];
    // The bar of 7 on the collar of 5, its first and last cells left out.
    let volume = std::f64::consts::PI * (49.0 - 25.0) * 4.8;
    assert!((over["most"].as_f64().unwrap() - 2.0).abs() < 0.02, "{part}");
    assert!((over["volume"].as_f64().unwrap() - volume).abs() < 0.06 * volume, "{part} {volume}");
    assert!(part["leftRound"].get("forOtherSteps").is_none(), "{part}");
}

/// Turned to size and parted off, the part has nothing left on it seen round, wherever its
/// ends fall between the cells: not the neck, the slot's far side or the rest of the bar.
/// Nor do the flat views say any.
fn nothing_is_left(low: f64) {
    let mut project = turned(vec![lathe(), super::scene::part_off()]);
    project["design"]["models"][0]["at"][0] = json!(low);
    hand_over(&project);
    let part = &info(&project)["models"][0];
    assert!(part.get("leftRound").is_none() && part.get("notCheckedRoundSteps").is_none(), "{part}");
    assert_eq!(part["end"], json!({ "left": null, "leftSloped": null, "cutInto": null }));
}

#[test]
fn a_part_turned_to_size_with_its_ends_between_two_cells_has_nothing_left_on_it() {
    nothing_is_left(16.0);
}

#[test]
fn a_part_turned_to_size_with_its_ends_inside_a_cell_has_nothing_left_on_it() {
    nothing_is_left(16.03);
}
