//! What the turn says of the locator holes its files are measured from.

use super::*;
use crate::sim::ProblemKind;

/// What the turn `id` says of its locator holes.
fn said_of(p: &Project, id: &str) -> Vec<String> {
    let t = through(p);
    went(&t, id).problems.iter().filter(|s| s.kind == ProblemKind::Locator).map(|s| s.message.clone()).collect()
}

/// Locator holes at shapes 2 and 3, `depth` deep or right through, then
/// `steps`, then a turn about Y measured from hole 2, with 3 the second.
fn holes(depth: Option<f64>, steps: Vec<Step>) -> Project {
    let mut l = locate("l", vec![2, 3], With::Probe, "t-d6");
    let Task::Locate(locate) = &mut l.task else { panic!() };
    locate.depth = depth;
    let mut list = vec![l];
    list.extend(steps);
    list.push(turned("t", Axis::Y, 2, Some(3)));
    list.push(pocket("b", 0, 1.0));
    plate(list)
}

#[test]
fn a_locator_hole_right_through_is_found_and_nothing_is_said() {
    assert_eq!(said_of(&holes(None, Vec::new()), "t"), Vec::<String>::new());
    // Nor with an end mill that clears it.
    let mut p = holes(None, Vec::new());
    let Task::Locate(l) = &mut p.steps[0].task else { panic!() };
    l.tool_id = Some("t-endmill".into());
    assert_eq!(said_of(&p, "t"), Vec::<String>::new());
}

#[test]
fn a_blind_locator_hole_is_not_open_on_the_side_the_turn_brings_up() {
    let said = said_of(&holes(Some(3.0), Vec::new()), "t");
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said[0].starts_with("The locator hole, of shape 2, which the files after this turn are measured from, is not open on side 2, now up: it is cut blind from another side, cut away, or not cut above the turn."), "{said:?}");
    assert!(said[1].starts_with("The second locator hole, of shape 3,"), "{said:?}");
    // Said on the turn, at its line 0, as a stand of material is.
    let t = through(&holes(Some(3.0), Vec::new()));
    assert!(went(&t, "t").problems.iter().filter(|s| s.kind == ProblemKind::Locator).all(|s| s.line == 0));
    assert_eq!(ProblemKind::Locator.name(), "locator");
}

/// Two turns about Y: side 3 is the face side 1 cut, with its files
/// measured from hole 2, cut `depth` deep from side 1, after `steps`.
fn on_side_3(depth: f64, steps: Vec<Step>) -> Project {
    let mut l = locate("l", vec![2], With::Probe, "t-d6");
    let Task::Locate(locate) = &mut l.task else { panic!() };
    locate.depth = Some(depth);
    let mut list = vec![l];
    list.extend(steps);
    list.push(turn("t", Axis::Y));
    list.push(turned("u", Axis::Y, 2, None));
    list.push(pocket("b", 0, 1.0));
    plate(list)
}

#[test]
fn a_blind_hole_the_side_up_cut_is_found_where_it_stands_deep_enough() {
    assert_eq!(said_of(&on_side_3(3.0, Vec::new()), "u"), Vec::<String>::new());
}

#[test]
fn a_locator_hole_too_shallow_to_probe_is_said() {
    let said = said_of(&on_side_3(1.5, Vec::new()), "u");
    assert_eq!(said.len(), 1, "{said:?}");
    // 1.5 mm at full width, and a little more where the drill's point
    // reaches inside the hole's edge.
    assert!(said[0].starts_with("The locator hole, of shape 2, stands only 1.5"), "{said:?}");
    assert!(said[0].ends_with(" mm deep in the material round it on side 3, now up, less than 2 mm: it is cut away round it, or too shallow to find with the probe."), "{said:?}");
}

#[test]
fn a_locator_hole_cut_away_round_it_is_said() {
    // A pocket over the hole, deeper than it: nothing stands round it.
    let said = said_of(&on_side_3(3.0, vec![pocket("a", 6, 4.0)]), "u");
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("is not open on side 3"), "{said:?}");
    // Shallower than it: a wall of 1 mm stands.
    let said = said_of(&on_side_3(3.0, vec![pocket("a", 6, 2.0)]), "u");
    assert!(said.len() == 1 && said[0].contains("stands only 1.0"), "{said:?}");
    // Cut after the turn that names it, the pocket is not seen at the turn.
    let mut p = on_side_3(3.0, Vec::new());
    p.steps.push(pocket("late", 6, 4.0));
    assert_eq!(said_of(&p, "u"), Vec::<String>::new());
}

#[test]
fn a_turn_whose_hole_cannot_be_found_says_nothing_of_it_on_the_stock() {
    // The files after it say why they cannot be measured from it.
    let mut p = holes(None, Vec::new());
    p.steps[0].suppressed = true;
    assert_eq!(said_of(&p, "t"), Vec::<String>::new());
    let t = through(&p);
    let file = t.files.iter().find(|f| f.step_ids.contains(&"b".to_string())).unwrap();
    assert!(!file.complete && !went(&t, "b").errors.is_empty());
}
