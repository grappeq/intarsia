//! A tab held against the stock: cut into from the other side, thinned or
//! cut away, by a step known or not, after one turn or two; tabs laid by
//! spacing on parts that are not rectangles; the same answers warm and
//! cold; nothing new in a list with no turn.

use super::joins::{contour, long_tabs, tabbed, LONG, REBATE};
use super::*;
use crate::between::stands::{reversed, Stands};
use crate::between::web::List;
use crate::between::{JointKind, StillJoined, TabsHeld};
use crate::timeline::tests::stock_after;

/// The tab across which the rebate runs, as the material first lay: on the
/// tool's centre line, halfway along where it lifts.
const TAB: [f64; 2] = [30.0, 8.41];

fn near(at: [f64; 2], to: [f64; 2]) -> bool {
    (at[0] - to[0]).abs() < 0.1 && (at[1] - to[1]).abs() < 0.1
}

/// What the contour of the brass case holds of its tabs.
fn held(t: &Timeline) -> &TabsHeld {
    let long = t.steps.iter().find(|w| w.step_id == "long").unwrap();
    long.tabs_held.as_ref().expect("its tabs held")
}

/// A rebate 0.6 deep across one tab, from side 2: that tab is cut into, 0.4
/// left of 1.0, the other three whole, and nothing is warned of.
fn a_tab_thinned_from_side_2(about: Axis, second: f64) {
    let (p, maps) = tabbed(about, second, Some(0.6));
    let t = run(&p, &maps);
    let held = held(&t);
    assert_eq!((held.tabs, held.whole, held.gone, held.cut_into.len(), held.more), (4, 3, 0, 1, 0), "{held:#?}");
    let cut = &held.cut_into[0];
    assert!(near(cut.at, TAB), "{cut:?}");
    assert_eq!((cut.as_cut, cut.left, cut.side, cut.step_id.as_deref()), (1.0, Some(0.4), Some(2), Some("four")));
    for went in &t.steps {
        assert!(!went.warnings.iter().any(|w| w.starts_with("Nothing is left") || w.starts_with("Stops")) || (second < 3.0 && went.step_id == "two"), "{}: {:?}", went.step_id, went.warnings);
    }
    assert!(t.steps[4].short_of.is_none(), "a tab thinned is no web");
    // The plate is still joined by it, 0.4 thick.
    let joined = t.models[0].turned.still_joined.as_ref().unwrap();
    assert_eq!((joined.places, joined.tabs), (if second < 3.0 { 6 } else { 4 }, 4), "{joined:#?}");
    let thinned: Vec<_> = joined.list.iter().filter(|j| j.tab.as_ref().is_some_and(|tab| tab.cut_into_by.is_some())).collect();
    assert_eq!(thinned.len(), 1, "{joined:#?}");
    let tab = thinned[0].tab.as_ref().unwrap();
    assert_eq!((thinned[0].thickest, thinned[0].thinnest), (0.4, 0.4));
    assert_eq!((tab.step_id.as_str(), tab.as_cut, tab.left, tab.cut_into_from, tab.cut_into_by.as_deref()), ("long", 1.0, 0.4, Some(2), Some("four")));
    assert!((thinned[0].at[0] - 30.0).abs() < 0.5, "{:?}", thinned[0]);
    // The page reads it on the step.
    let json = serde_json::to_value(held).unwrap();
    assert_eq!(json["cutInto"][0]["asCut"], 1.0);
    assert_eq!(json["cutInto"][0]["stepId"], "four");
}

#[test]
fn a_tab_thinned_from_side_2_is_a_fact_about_y() {
    a_tab_thinned_from_side_2(Axis::Y, 3.0);
}

#[test]
fn a_tab_thinned_from_side_2_is_a_fact_about_x() {
    a_tab_thinned_from_side_2(Axis::X, 3.0);
}

#[test]
fn a_tab_thinned_beside_the_webs_is_a_fact_and_no_web() {
    a_tab_thinned_from_side_2(Axis::Y, 2.64);
}

/// The rebate `depth` deep, 1 or more: nothing is left of that tab, the
/// step that made it is warned, and the plate hangs on three.
fn a_tab_cut_away_from_side_2(about: Axis, depth: f64) {
    let (p, maps) = tabbed(about, 3.0, Some(depth));
    let t = run(&p, &maps);
    let held = held(&t);
    assert_eq!((held.tabs, held.whole, held.gone), (4, 3, 1), "{depth}: {held:#?}");
    let cut = &held.cut_into[0];
    assert!(near(cut.at, TAB), "{cut:?}");
    assert_eq!((cut.as_cut, cut.left, cut.side, cut.step_id.as_deref()), (1.0, None, Some(2), Some("four")));
    let long = t.steps.iter().find(|w| w.step_id == "long").unwrap();
    assert_eq!(
        long.warnings.iter().filter(|w| w.starts_with("Nothing")).collect::<Vec<_>>(),
        vec!["Nothing is left of 1 of its tabs, at X 30 Y 8.41 mm: \"four\" cut it away from side 2."],
        "{depth}"
    );
    assert!(t.steps[4].warnings.iter().all(|w| !w.starts_with("Nothing")), "{:?}", t.steps[4].warnings);
    let joined = t.models[0].turned.still_joined.as_ref().unwrap();
    assert_eq!((joined.places, joined.tabs, joined.others, joined.thinnest), (3, 3, 0, Some(1.0)), "{depth}: {joined:#?}");
    assert!(joined.list.iter().all(|j| !near(j.at, [30.0, 9.99])), "{joined:#?}");
}

#[test]
fn a_tab_cut_away_from_side_2_by_1_is_warned_of() {
    a_tab_cut_away_from_side_2(Axis::Y, 1.0);
}

#[test]
fn a_tab_cut_away_from_side_2_by_1_2_is_warned_of() {
    a_tab_cut_away_from_side_2(Axis::Y, 1.2);
}

#[test]
fn a_tab_cut_away_from_side_2_turned_about_x_is_warned_of() {
    a_tab_cut_away_from_side_2(Axis::X, 1.0);
}

/// A part contoured right through, its tabs laid by spacing, the material
/// turned and pocketed elsewhere: it is joined by its tabs alone, each
/// whole, 1 thick, and no other material.
fn joined_by_spaced_tabs(part: (PlacedModel, Vec<Triangle>), outline: Vec<[f64; 2]>, about: Axis) -> StillJoined {
    let region = DesignRegion { outer: outline, ..shape(18, [0.0, 0.0, 1.0, 1.0]) };
    let (p, maps) = material(&[part], vec![region, shape(10, [2.0, 2.0, 8.0, 8.0])], vec![contour("round", vec![18], Vec::new()), turn("t", about), pocket("two", vec![10], 1.0)]);
    let t = run(&p, &maps);
    let round = &t.steps[0];
    let laid = round.part.as_deref().unwrap().as_ref().unwrap().tabs.len();
    assert!(laid >= 3, "{laid}");
    let held = round.tabs_held.as_ref().expect("its tabs held");
    assert_eq!((held.tabs, held.whole, held.gone), (laid, laid, 0), "{held:#?}");
    let joined = t.models[0].turned.still_joined.clone().unwrap();
    assert_eq!((joined.places, joined.tabs, joined.others, joined.thinnest), (laid, laid, 0, Some(1.0)), "{about:?}: {joined:#?}");
    for joint in &joined.list {
        assert_eq!((joint.kind, joint.thickest, joint.thinnest), (JointKind::Tab, 1.0, 1.0), "{joint:?}");
    }
    assert!(t.models[0].cut_loose.is_none());
    joined
}

/// A pentagon of no symmetry, 46 by 17, as its own frame has it.
const PENTAGON: [[f64; 2]; 5] = [[4.0, 1.0], [46.0, 0.0], [40.0, 15.0], [18.0, 17.0], [0.0, 11.0]];

fn pentagon() -> (PlacedModel, Vec<Triangle>, Vec<[f64; 2]>) {
    let ring: Vec<[f64; 2]> = PENTAGON.to_vec();
    let mut part = band(&ring, T, &ring, 0.0);
    part.extend(cap(&ring, T));
    part.extend(cap_down(&ring, 0.0));
    let at = [40.0, 20.0];
    (placed(1, at, [46.0, 17.0, T]), part, ring.iter().map(|p| [p[0] + at[0], p[1] + at[1]]).collect())
}

/// An L 40 by 40, its arms 16 wide: the corner a round bit leaves in the
/// angle outside it holds nothing.
fn l_part() -> (PlacedModel, Vec<Triangle>, Vec<[f64; 2]>) {
    let ring: Vec<[f64; 2]> = vec![[0.0, 0.0], [40.0, 0.0], [40.0, 16.0], [16.0, 16.0], [16.0, 40.0], [0.0, 40.0]];
    let mut part = band(&ring, T, &ring, 0.0);
    part.extend(cap(&ring, T));
    part.extend(cap_down(&ring, 0.0));
    let at = [40.0, 10.0];
    (placed(1, at, [40.0, 40.0, T]), part, ring.iter().map(|p| [p[0] + at[0], p[1] + at[1]]).collect())
}

#[test]
fn a_pentagon_with_tabs_laid_by_spacing_is_joined_by_them_about_y() {
    let (placed, part, outline) = pentagon();
    joined_by_spaced_tabs((placed, part), outline, Axis::Y);
}

#[test]
fn a_pentagon_with_tabs_laid_by_spacing_is_joined_by_them_about_x() {
    let (placed, part, outline) = pentagon();
    joined_by_spaced_tabs((placed, part), outline, Axis::X);
}

#[test]
fn an_l_with_tabs_laid_by_spacing_is_joined_by_them_not_by_its_corner() {
    let (placed, part, outline) = l_part();
    let joined = joined_by_spaced_tabs((placed, part), outline, Axis::Y);
    // Along the edge, each about as long as the strip the tool lifts over,
    // 3 and its diameter; one in the inner angle, at X 56 Y 26, runs on along
    // both walls with the corner the bit leaves there, which joins only
    // through the tab.
    let corner = |at: [f64; 2]| (at[0] - 56.0).hypot(at[1] - 26.0) < 4.0;
    for joint in &joined.list {
        let most = if corner(joint.at) { 10.0 } else { 6.5 };
        assert!(joint.length > 4.0 && joint.length < most, "{joint:?}");
    }
}

/// A list with no part checked still holds its tabs against the stock.
#[test]
fn tabs_are_held_with_no_part_checked() {
    let (p, _) = tabbed(Axis::Y, 3.0, Some(0.6));
    let t = run(&p, &Maps::default());
    let held = held(&t);
    assert_eq!((held.tabs, held.whole, held.cut_into[0].left), (4, 3, Some(0.4)));
    assert!(t.models.is_empty() || t.models[0].turned.still_joined.is_none());
}

/// The same answers twice, warm and cold, and after an edit of a step above
/// the turn as a cold taking through of the edited list gives them.
#[test]
fn what_joins_and_the_tabs_are_the_same_warm_and_cold_and_after_an_edit() {
    let (mut p, maps) = tabbed(Axis::Y, 2.64, Some(0.6));
    let mut cache = Cache::default();
    let cold = run_in(&p, &maps, &mut cache);
    let warm = run_in(&p, &maps, &mut cache);
    assert_eq!(cold.models, warm.models);
    assert_eq!(cold.steps, warm.steps);
    assert!(cold.models[0].turned.still_joined.is_some() && cold.steps[1].tabs_held.is_some());
    // Side 1's ends cut to 2.8: 0.56 stands in the webs.
    if let Task::Pocket { depth, .. } = &mut p.steps[0].task {
        *depth = 2.8;
    }
    let edited = run_in(&p, &maps, &mut cache);
    let fresh = run(&p, &maps);
    assert_eq!(edited.models, fresh.models);
    assert_eq!(edited.steps, fresh.steps);
    let joined = edited.models[0].turned.still_joined.as_ref().unwrap();
    assert_eq!((joined.places, joined.others, joined.thinnest), (6, 2, Some(0.4)), "{joined:#?}");
    assert!(joined.list.iter().filter(|j| j.kind == JointKind::Other).all(|j| j.thickest == 0.56), "{joined:#?}");
    // A tab warning is said once, however often the list is taken through.
    let (q, maps) = tabbed(Axis::Y, 3.0, Some(1.0));
    let once = run_in(&q, &maps, &mut cache);
    let twice = run_in(&q, &maps, &mut cache);
    assert_eq!(once.steps, twice.steps);
    assert_eq!(twice.steps[1].warnings.iter().filter(|w| w.starts_with("Nothing")).count(), 1);
}

/// With no turn, nothing of this is said: no field in the JSON of a part,
/// no tabs held, no warning.
#[test]
fn a_list_with_no_turn_says_nothing_of_it() {
    let (mut p, maps) = tabbed(Axis::Y, 3.0, None);
    p.steps.truncate(2);
    let t = run(&p, &maps);
    assert_eq!(t.models[0].turned, Default::default());
    let json = serde_json::to_value(&t.models[0]).unwrap();
    assert!(json.get("stillJoined").is_none() && json.get("sides").is_none(), "{json}");
    assert!(t.steps.iter().all(|w| w.tabs_held.is_none() && !w.warnings.iter().any(|s| s.starts_with("Nothing"))));
    // A turn left out is no turn.
    let (mut q, maps) = tabbed(Axis::Y, 3.0, Some(1.0));
    q.steps[2].suppressed = true;
    let t = timeline_with(&q, &mut Cache::default(), Some(&maps)).unwrap();
    assert!(t.steps.iter().all(|w| w.tabs_held.is_none()));
    assert!(t.models[0].turned.still_joined.is_none());
}

/// The brass case with tabs, the rebate `depth` deep across one tab, the
/// rebate's step taken as one whose moves are not known (as a step done by
/// hand is): the tabs held as the list leaves them, of the contour.
fn cut_by_a_step_not_known(depth: f64) -> (TabsHeld, Vec<String>) {
    let (p, _) = tabbed(Axis::Y, 3.0, Some(depth));
    let mut cache = Cache::default();
    let t = timeline_with(&p, &mut cache, None).unwrap();
    let stock = stock_after(&cache, &p, 4).expect("kept");
    let lies = crate::turn::lies(&p);
    let stands = Stands::of(&stock, reversed(&lies)).unwrap();
    let mut steps = t.steps.clone();
    steps[4].by_hand = true;
    let list = List { lies: &lies, steps: &steps, files: &t.files, size: crate::views::size_of(&p) };
    let tabs = crate::between::tabs::tabs(&list, &stands, stock.lie());
    let mut held = crate::between::tabs::of_steps(&tabs, &p, &steps);
    assert_eq!(held.len(), 1);
    let (index, held, said) = held.remove(0);
    assert_eq!(index, 1);
    (held, said)
}

/// A tab cut away by a step whose cutter is not found is said cut into,
/// with no step, and warned of; one thinned so is said cut into, with what
/// is left, and not warned of.
#[test]
fn a_tab_cut_by_a_step_not_known_is_said_cut_into_with_no_step() {
    let (held, said) = cut_by_a_step_not_known(1.0);
    assert_eq!((held.tabs, held.whole, held.gone, held.cut_into.len()), (4, 3, 1, 1), "{held:#?}");
    let cut = &held.cut_into[0];
    assert!(near(cut.at, TAB), "{cut:?}");
    assert_eq!((cut.as_cut, cut.left, cut.side, cut.step_id.as_deref()), (1.0, None, None, None));
    assert_eq!(said, vec!["Nothing is left of 1 of its tabs, at X 30 Y 8.41 mm: it was cut away, by no step that can be named."]);
    let json = serde_json::to_value(&held).unwrap();
    assert!(json["cutInto"][0].get("stepId").is_none() && json["cutInto"][0].get("side").is_none(), "{json}");
    let (held, said) = cut_by_a_step_not_known(0.6);
    assert_eq!((held.tabs, held.whole, held.gone), (4, 3, 0), "{held:#?}");
    assert_eq!((held.cut_into[0].left, held.cut_into[0].step_id.as_deref()), (Some(0.4), None));
    assert!(said.is_empty(), "{said:?}");
}

/// A tab laid over a rebate an earlier step cut right through, from the
/// same face: nothing is left of it, and the earlier step is named.
#[test]
fn a_tab_laid_where_an_earlier_step_cut_through_is_said_cut_away_by_it() {
    let (p, maps) = material(
        &[(placed(1, [10.0, 10.0], [100.0, 40.0, T]), plate(100.0, 40.0, T))],
        vec![shape(10, LEFT), shape(11, RIGHT), shape(16, LONG), shape(17, REBATE)],
        vec![pocket("one", vec![10, 11], 3.0), pocket("first", vec![17], T), contour("long", vec![16], long_tabs()), turn("t", Axis::Y), pocket("two", vec![10, 11], 3.0)],
    );
    let t = run(&p, &maps);
    let held = held(&t);
    assert_eq!((held.tabs, held.whole, held.gone), (4, 3, 1), "{held:#?}");
    assert_eq!((held.cut_into[0].side, held.cut_into[0].step_id.as_deref()), (Some(1), Some("first")));
    let long = t.steps.iter().find(|w| w.step_id == "long").unwrap();
    assert_eq!(long.warnings.iter().filter(|w| w.starts_with("Nothing")).count(), 1, "{:?}", long.warnings);
}

/// After a second turn: a tab thinned from side 2 before it, or from the
/// face it was cut from by side 3, is said cut into by that step, with
/// what is left.
fn tab_after_two_turns(turns: [Axis; 2], from_side_3: bool) {
    let mut steps = vec![pocket("one", vec![10, 11], 3.0), contour("long", vec![16], long_tabs()), turn("t", turns[0]), pocket("two", vec![10, 11], 3.0)];
    if !from_side_3 {
        steps.push(pocket("four", vec![17], 0.6));
    }
    steps.push(turn("u", turns[1]));
    // From the face the tab was cut from, 5.6 deep: 0.4 of the tab is left.
    steps.push(pocket("three", vec![if from_side_3 { 17 } else { 12 }], if from_side_3 { 5.6 } else { 1.0 }));
    let (p, maps) = material(
        &[(placed(1, [10.0, 10.0], [100.0, 40.0, T]), plate(100.0, 40.0, T))],
        vec![shape(10, LEFT), shape(11, RIGHT), shape(12, [112.0, 52.0, 118.0, 58.0]), shape(16, LONG), shape(17, REBATE)],
        steps,
    );
    let t = run(&p, &maps);
    let held = held(&t);
    let why = format!("{turns:?} {from_side_3}");
    assert_eq!((held.tabs, held.whole, held.gone, held.cut_into.len()), (4, 3, 0, 1), "{why}: {held:#?}");
    let cut = &held.cut_into[0];
    assert!(near(cut.at, TAB), "{why}: {cut:?}");
    let by = if from_side_3 { (Some(3), Some("three")) } else { (Some(2), Some("four")) };
    assert_eq!((cut.left, cut.side, cut.step_id.as_deref()), (Some(0.4), by.0, by.1), "{why}");
    let joined = t.models[0].turned.still_joined.as_ref().unwrap();
    assert_eq!((joined.places, joined.tabs, joined.others, joined.thinnest), (4, 4, 0, Some(0.4)), "{why}: {joined:#?}");
}

#[test]
fn after_turns_about_x_then_y_a_tab_thinned_from_side_2_is_said() {
    tab_after_two_turns([Axis::X, Axis::Y], false);
}

#[test]
fn after_turns_about_x_then_y_a_tab_thinned_from_side_3_is_said() {
    tab_after_two_turns([Axis::X, Axis::Y], true);
}

#[test]
fn after_two_turns_about_y_a_tab_thinned_from_side_3_is_said() {
    tab_after_two_turns([Axis::Y, Axis::Y], true);
}
