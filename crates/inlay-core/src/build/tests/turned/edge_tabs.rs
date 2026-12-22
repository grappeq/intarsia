//! The tabs held and what still joins a part once an edge has been cut
//! (`docs/design/setups-plan.md`, slice 5c): the plate of [`super::edge_web`]
//! contoured right through from above, one tab at its front over a hole into
//! the front edge, the others clear of it.

use super::edge_web::{board, drilled, milled, on_front, pocket, run, said, FRONT, RIGHT};
use super::through_a_list::{turn, OFF, WHOLE};
use crate::between::{JointKind, TabsHeld};
use crate::geom::fixtures::{circle, rect};
use crate::project::{Setup, Side, Step, TabAt, TabsBy, Task};
use crate::timeline::Timeline;
use crate::turn::Axis;

/// How deep the holes go to pass right under the front tab, into the plate.
const PAST: f64 = 9.0;
/// The front tab, at the middle of the plate's front.
const AT_X: f64 = 30.0;

/// The plate's outline contoured through, with three tabs `thick` thick, 3
/// wide: at the middle of its front, of its right side and of its back.
fn around(thick: f64) -> Step {
    let mut step = pocket("around", 1.0);
    step.task = Task::Contour {
        tabs: true,
        tabs_by: TabsBy::Hand,
        tabs_at: [0.5, 1.5, 2.5].map(|at| TabAt { shape: 0, ring: 0, at }).to_vec(),
        tabs_free: Vec::new(),
        side: Side::Outside,
        depth: None,
        start_depth: 0.0,
        tool_id: Some("t-endmill".into()),
    };
    step.setup = Some(Setup { tab_width: 3.0, tab_thickness: thick, ..Setup::default() });
    step
}

fn outline() -> Vec<[f64; 2]> {
    rect(10.0, 6.0, 50.0, 36.0)
}

fn step<'a>(t: &'a Timeline, id: &str) -> &'a crate::timeline::StepRun {
    t.steps.iter().find(|s| s.step_id == id).unwrap()
}

fn held(t: &Timeline) -> &TabsHeld {
    step(t, "around").tabs_held.as_ref().unwrap()
}

/// What the contour is warned of its tabs.
fn warned(t: &Timeline) -> Vec<String> {
    step(t, "around").warnings.iter().filter(|w| w.starts_with("Nothing is left") || w.starts_with("Perhaps")).cloned().collect()
}

/// The hole milled into the front edge between the heights `from` and `to`
/// above the face underneath, under the front tab.
fn hole(from: f64, to: f64) -> Vec<[f64; 2]> {
    rect(AT_X - 10.0, from, AT_X + 10.0, to)
}

/// Tabs 7 thick, the hole from 2 to 6 up through the front one, cut after
/// it or before it, or with the material turned over at the end: 3 of it is
/// left, above and below the hole, to a cell for each end at the hole. Cut
/// into from the edge's side, by no step, and not warned of. The plate is
/// joined by it so.
fn a_tab_with_a_hole_through_it(size: [f64; 3]) {
    for order in ["hole after", "hole before", "over"] {
        let mut p = board(size, outline(), &[hole(2.0, 6.0)], &[]);
        let mill = on_front(vec![milled("mill", FRONT, PAST)]);
        p.steps = if order == "hole before" { [mill, vec![around(7.0)]].concat() } else { [vec![around(7.0)], mill].concat() };
        if order == "over" {
            p.steps.push(turn("over", Axis::X, 180));
        }
        let t = run(&p);
        let held = held(&t);
        assert_eq!((held.tabs, held.whole, held.gone, held.cut_into.len()), (3, 2, 0, 1), "{order}: {held:?}");
        let cut = &held.cut_into[0];
        assert!((cut.left.unwrap() - 3.0).abs() < if size == WHOLE { 1e-9 } else { 0.1 }, "{order}: {cut:?}");
        assert_eq!((cut.as_cut, cut.said_to, cut.perhaps_cut_through), (7.0, Some(0.1), false), "{order}");
        assert_eq!((cut.side, cut.step_id.as_deref()), (Some(2), None), "{order}");
        assert!((cut.at[0] - AT_X).abs() < 0.1, "{order}: {cut:?}");
        assert!(warned(&t).is_empty(), "{order}: {:?}", warned(&t));
        let json = serde_json::to_value(cut).unwrap();
        assert_eq!((json["saidTo"].as_f64(), json["side"].as_u64()), (Some(0.1), Some(2)));
        assert!(json.get("stepId").is_none() && json.get("perhapsCutThrough").is_none());

        let joined = said(&t).still_joined.as_ref().unwrap();
        assert_eq!((joined.places, joined.tabs, joined.thinnest, joined.said_to), (3, 3, cut.left, Some(0.1)), "{order}: {joined:#?}");
        let joint = &joined.list[0];
        assert_eq!((joint.kind, joint.thickest, joint.thinnest, joint.said_to, joint.perhaps_cut_through), (JointKind::Tab, cut.left.unwrap(), cut.left.unwrap(), Some(0.1), false), "{order}");
        let tab = joint.tab.as_ref().unwrap();
        assert_eq!((tab.left_said_to, tab.cut_into_from, tab.cut_into_by.as_deref()), (Some(0.1), Some(2), None), "{order}");
        for whole in &joined.list[1..] {
            assert_eq!((whole.thickest, whole.said_to), (7.0, None), "{order}");
        }
        // The thickness said to, and what is left of the tab, each under a
        // name of its own in one object.
        let json = serde_json::to_value(joint).unwrap();
        assert_eq!((json["saidTo"].as_f64(), json["leftSaidTo"].as_f64(), json["cutIntoFrom"].as_u64()), (Some(0.1), Some(0.1), Some(2)));
    }
}

#[test]
fn a_tab_with_a_hole_from_an_edge_through_it_whole_cells() {
    a_tab_with_a_hole_through_it(WHOLE);
}

#[test]
fn a_tab_with_a_hole_from_an_edge_through_it_off_whole_cells() {
    a_tab_with_a_hole_through_it(OFF);
}

/// The hole takes the whole of the front tab, 3 thick: nothing is left, the
/// contour is warned with the edge's side and no step, and the plate is
/// joined by the two others alone. The same where another hole takes the
/// rest of the column, so that no cube of it is left.
#[test]
fn a_tab_a_hole_from_an_edge_takes_whole_is_gone() {
    for whole_column in [false, true] {
        let mut p = board(WHOLE, outline(), &[hole(0.0, if whole_column { 16.0 } else { 6.0 })], &[]);
        p.steps = vec![around(3.0)];
        p.steps.extend(on_front(vec![milled("mill", FRONT, PAST)]));
        let t = run(&p);
        let held = held(&t);
        assert_eq!((held.tabs, held.whole, held.gone), (3, 2, 1), "{held:?}");
        let cut = &held.cut_into[0];
        assert_eq!((cut.left, cut.said_to, cut.perhaps_cut_through, cut.side, cut.step_id.as_deref()), (None, None, false, Some(2), None));
        assert_eq!(warned(&t), ["Nothing is left of 1 of its tabs, at X 30 Y 4.41 mm: it was cut away from side 2."]);
        let joined = said(&t).still_joined.as_ref().unwrap();
        assert_eq!((joined.places, joined.tabs, joined.thinnest, joined.said_to), (2, 2, Some(3.0), None), "{joined:#?}");
        assert!(joined.list.iter().all(|j| j.at[1] > 6.5), "{joined:#?}");
    }
}

/// Holes that leave a cell of the front tab, or two: under one hole said to
/// a cell, between two said to two. No more than what it is said to: perhaps
/// cut through, on the tab and on what joins the plate, and the contour is
/// warned. A cell more, and it is not.
#[test]
fn a_tab_left_no_thicker_than_it_is_said_to_is_perhaps_cut_through() {
    for (holes, left, to, perhaps) in [
        (vec![hole(0.05, 6.0)], 0.05, 0.05, true),
        (vec![hole(0.1, 6.0)], 0.1, 0.05, false),
        (vec![hole(0.0, 3.2), hole(3.3, 7.0)], 0.1, 0.1, true),
    ] {
        let mut p = board(WHOLE, outline(), &holes, &[]);
        p.steps = vec![around(5.0)];
        p.steps.extend(on_front((0..holes.len()).map(|k| milled(["mill", "mill 2"][k], FRONT + k as u32, PAST)).collect()));
        let t = run(&p);
        let why = format!("{left} {to}");
        let cut = &held(&t).cut_into[0];
        assert!((cut.left.unwrap() - left).abs() < 1e-9, "{why}: {cut:?}");
        assert_eq!((cut.said_to, cut.perhaps_cut_through, cut.side), (Some(to), perhaps, Some(2)), "{why}");
        let words = format!("Perhaps cut through by the cut from side 2: 1 of its tabs, at X 30 Y 4.41 mm. {left} mm, to {to} mm, is left of it.");
        assert_eq!(warned(&t), if perhaps { vec![words] } else { vec![] }, "{why}");
        let joint = &said(&t).still_joined.as_ref().unwrap().list[0];
        assert_eq!((joint.thinnest, joint.said_to, joint.perhaps_cut_through), (left, Some(to), perhaps), "{why}: {joint:?}");
        assert_eq!(joint.thickest_said_to, Some(to), "{why}: {joint:?}");
    }
}

/// A round hole, 5 across, drilled along the front tab's middle, a tab 7
/// thick and as long along the front as the tool lifted: it takes the most
/// at its axis, and beside it the tab stands as cut, so the plate holds by
/// the whole tab there.
#[test]
fn a_round_hole_along_a_tab_leaves_it_thinnest_at_its_axis() {
    let mut p = board(WHOLE, outline(), &[circle(AT_X, 3.5, 2.5, 64)], &[]);
    p.steps = vec![around(7.0)];
    p.steps.extend(on_front(vec![drilled("drill", FRONT, PAST)]));
    let t = run(&p);
    let cut = &held(&t).cut_into[0];
    assert!((cut.left.unwrap() - 2.0).abs() <= 0.1 && cut.said_to == Some(0.1), "{cut:?}");
    let joint = said(&t).still_joined.as_ref().unwrap().list[0].clone();
    assert_eq!(Some(joint.thinnest), cut.left);
    assert!(joint.thickest > 2.0 && !joint.perhaps_cut_through, "{joint:?}");
    assert!(warned(&t).is_empty());
}

/// Nothing cut round the plate, a hole from the front edge up to it: it is
/// joined all round, the thinnest over the hole, 11 of 16 above and below it.
#[test]
fn material_a_hole_runs_through_joins_by_what_stands_above_and_below_it() {
    let mut p = board(WHOLE, outline(), &[hole(4.0, 9.0)], &[]);
    p.steps = on_front(vec![milled("mill", FRONT, 6.0)]);
    let t = run(&p);
    let joined = said(&t).still_joined.as_ref().unwrap();
    assert_eq!((joined.places, joined.others, joined.thinnest, joined.said_to), (1, 1, Some(11.0), Some(0.1)), "{joined:#?}");
    let joint = &joined.list[0];
    assert_eq!((joint.kind, joint.thickest, joint.said_to, joint.perhaps_cut_through), (JointKind::Other, 16.0, Some(0.1), false));
}

/// The plate held by one bridge, half of it cut down from above to 0.151 and
/// half of it three slivers a cell thick between two holes from the right
/// edge, 0.15 added up and said to four cells. It holds by the first, which is
/// exact: not perhaps cut through, though the thinnest beside it is said to
/// more than that.
#[test]
fn an_exact_thickness_is_not_doubted_for_what_the_thinnest_beside_it_is_said_to() {
    let moat = vec![[28.0, 6.0], [10.0, 6.0], [10.0, 36.0], [50.0, 36.0], [50.0, 6.0], [32.0, 6.0], [32.0, 1.0], [55.0, 1.0], [55.0, 41.0], [5.0, 41.0], [5.0, 1.0], [28.0, 1.0]];
    let mut p = board(WHOLE, moat, &[], &[rect(8.0, -3.0, 15.95, 9.0), rect(0.05, -3.0, 7.95, 9.0)]);
    p.tools.iter_mut().find(|t| t.id == "t-endmill").unwrap().flute_length = Some(50.0);
    let regions = &mut p.design.as_mut().unwrap().regions;
    regions.push(crate::project::DesignRegion { id: 1, outer: rect(24.0, -2.0, 30.0, 9.0), ..regions[0].clone() });
    p.steps = vec![pocket("moat", 16.0), turn("right", Axis::Y, 270), milled("low", RIGHT, 30.0), milled("high", RIGHT + 1, 30.0), turn("back", Axis::Y, 90)];
    p.steps.push(Step { region_ids: vec![1], ..pocket("bridge", 15.849) });
    let t = run(&p);
    let joined = said(&t).still_joined.as_ref().unwrap();
    assert_eq!((joined.places, joined.thinnest, joined.said_to), (1, Some(0.15), Some(0.2)), "{joined:#?}");
    let joint = &joined.list[0];
    assert_eq!((joint.thickest, joint.thickest_said_to, joint.thinnest, joint.said_to, joint.perhaps_cut_through), (0.151, None, 0.15, Some(0.2), false), "{joint:?}");
}

/// A step from the other face that thins a tab a hole passes through too is
/// the one named, with its side.
#[test]
fn a_tab_cut_from_a_face_and_from_an_edge_names_the_face_s_step() {
    let mut p = board(WHOLE, outline(), &[hole(2.0, 6.0)], &[]);
    let design = p.design.as_mut().unwrap();
    let rebate = crate::project::DesignRegion { id: 1, outer: rect(22.0, 0.0, 38.0, 6.0), ..design.regions[0].clone() };
    design.regions.push(rebate);
    p.steps = vec![around(7.0)];
    p.steps.extend(on_front(vec![milled("mill", FRONT, PAST)]));
    p.steps.extend([turn("over", Axis::X, 180), Step { region_ids: vec![1], ..pocket("under", 1.0) }]);
    let t = run(&p);
    let cut = &held(&t).cut_into[0];
    assert_eq!((cut.left, cut.said_to, cut.side, cut.step_id.as_deref()), (Some(2.0), Some(0.1), Some(4), Some("under")), "{cut:?}");
    let tab = said(&t).still_joined.as_ref().unwrap().list[0].tab.clone().unwrap();
    assert_eq!((tab.cut_into_from, tab.cut_into_by.as_deref()), (Some(4), Some("under")));
}

/// The tabs of a step cut standing on an edge are no columns of a face's
/// view: they are not held once the material is laid down, and the parts say
/// so, naming the step; the step itself is warned, whatever the list ends on.
#[test]
fn the_tabs_of_a_step_cut_on_an_edge_are_said_not_to_be_held() {
    let mut p = board(WHOLE, outline(), &[rect(20.0, 2.0, 40.0, 14.0)], &[]);
    p.tools.iter_mut().find(|t| t.id == "t-endmill").unwrap().flute_length = Some(50.0);
    let mut through = milled("on edge", FRONT, WHOLE[1]);
    through.task = around(1.0).task;
    if let Task::Contour { side, tabs_by, tabs_at, .. } = &mut through.task {
        (*side, *tabs_by, *tabs_at) = (Side::Inside, TabsBy::Spacing, Vec::new());
    }
    p.steps = on_front(vec![through]);
    let t = run(&p);
    let went = step(&t, "on edge");
    assert!(!went.part.as_deref().unwrap().as_ref().unwrap().tabs.is_empty());
    assert!(went.tabs_held.is_none());
    let said = crate::between::end::OWN_TABS_ON_EDGE.to_string();
    assert_eq!(went.warnings.iter().filter(|w| **w == said).count(), 1, "{:?}", went.warnings);
    let turned = &t.models.iter().find(|m| m.model == 2).unwrap().turned;
    assert_eq!(turned.not_said, ["The tabs cut standing on an edge are not held against the stock: \"on edge\"."]);
    assert!(turned.between_unsaid.is_none() && turned.still_joined.is_some());
    // With the edge up at the end they are among what is unsaid, as before.
    p.steps.pop();
    let t = run(&p);
    let turned = &t.models.iter().find(|m| m.model == 2).unwrap().turned;
    assert_eq!(turned.not_said, [crate::between::end::NOT_SAID_ON_EDGE.to_string()]);
    assert!(step(&t, "on edge").warnings.contains(&said));
}
