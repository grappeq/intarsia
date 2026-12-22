//! A part that a cut on an edge leaves joined nowhere (`docs/design/setups-plan.md`,
//! slice 5c) is said to be free, on the last step that cut on an edge; one
//! joined nowhere for another reason is not.

use super::edge_web::{board, milled, on_front, pocket, run, run_with, said, FRONT};
use super::through_a_list::{turn, OFF, WHOLE};
use crate::geom::fixtures::rect;
use crate::model::fixtures::{band, cap, cap_down};
use crate::model::Triangle;
use crate::project::{DesignRegion, Project, Setup, Side, Step, TabsBy, Task};
use crate::timeline::Timeline;
use crate::turn::Axis;

const FREE: &str = "Nothing joins the part \"plate\" to the rest of the material after the cuts made standing on an edge: it is free, or held by less than a cell.";

/// The plate's outline contoured `depth` deep, or right through, with no tabs.
fn around(depth: impl Into<Option<f64>>) -> Step {
    let mut step = pocket("around", 1.0);
    step.task = Task::Contour {
        tabs: false,
        tabs_by: TabsBy::Hand,
        tabs_at: Vec::new(),
        tabs_free: Vec::new(),
        side: Side::Outside,
        depth: depth.into(),
        start_depth: 0.0,
        tool_id: Some("t-endmill".into()),
    };
    step.setup = Some(Setup::default());
    step
}

/// The board with the plate's outline, a wide hole into the front edge
/// between the heights `from` and `to`, and a mill long enough to pass under
/// the plate.
fn floored(size: [f64; 3], from: f64, to: f64) -> Project {
    let mut p = board(size, rect(10.0, 6.0, 50.0, 36.0), &[rect(0.0, from, size[0], to)], &[]);
    p.tools.iter_mut().find(|t| t.id == "t-endmill").unwrap().flute_length = Some(50.0);
    p.machine.travel = [900.0, 900.0];
    p
}

/// The steps told that a part is free.
fn told(t: &Timeline) -> Vec<&str> {
    t.steps.iter().flat_map(|s| s.warnings.iter().filter(|w| **w == FREE).map(|_| s.step_id.as_str())).collect()
}

fn loose(t: &Timeline) -> bool {
    t.models.iter().find(|m| m.model == 2).unwrap().cut_loose.is_some()
}

/// Contoured to 4 from the bottom, the floor then milled away from the front
/// edge: joined nowhere, cut loose by no step, and said on the mill. The same
/// with the material turned over at the end. A floor of 0.4 left holds it.
fn a_floor_taken_from_an_edge(size: [f64; 3], over: bool) {
    for (from, to, free) in [(0.0, size[2] - 12.0, true), (0.0, size[2] - 12.4, false), (0.4, 6.0, false)] {
        let mut p = floored(size, from, to);
        p.steps = vec![around(12.0)];
        p.steps.extend(on_front(vec![milled("mill", FRONT, 42.0)]));
        p.steps.extend(over.then(|| turn("over", Axis::Y, 180)));
        let t = run(&p);
        let why = format!("{size:?} {from}..{to} {over}");
        assert!(!loose(&t), "{why}");
        assert_eq!(said(&t).still_joined.as_ref().unwrap().places == 0, free, "{why}");
        assert_eq!(told(&t), if free { vec!["mill"] } else { vec![] }, "{why}");
    }
}

#[test]
fn a_part_whose_floor_a_cut_from_an_edge_takes_is_said_to_be_free_whole_cells() {
    a_floor_taken_from_an_edge(WHOLE, false);
}

#[test]
fn a_part_whose_floor_a_cut_from_an_edge_takes_is_said_to_be_free_off_whole_cells() {
    a_floor_taken_from_an_edge(OFF, false);
}

#[test]
fn a_part_whose_floor_a_cut_from_an_edge_takes_is_said_to_be_free_turned_over() {
    a_floor_taken_from_an_edge(OFF, true);
}

/// Of two steps on an edge, it is said on the last.
#[test]
fn a_part_freed_from_an_edge_is_said_so_on_the_last_step_on_an_edge() {
    let mut p = floored(WHOLE, 0.0, 6.0);
    p.steps = vec![around(12.0)];
    p.steps.extend(on_front(vec![milled("mill", FRONT, 42.0), milled("again", FRONT, 5.0)]));
    assert_eq!(told(&run(&p)), ["again"]);
}

/// Cut loose by a step from a face, by the contour right through before the
/// cut on the edge, or after it down to the floor it took: that step's own
/// warning says it, and it is not said twice.
#[test]
fn a_part_a_step_cut_loose_is_not_said_to_be_free_again() {
    let mill = || on_front(vec![milled("mill", FRONT, 42.0)]);
    for steps in [[vec![around(None)], mill()].concat(), [mill(), vec![around(12.0)]].concat()] {
        let mut p = floored(WHOLE, 0.0, 4.0);
        p.steps = steps;
        let t = run(&p);
        assert!(loose(&t));
        assert_eq!(said(&t).still_joined.as_ref().unwrap().places, 0);
        assert!(told(&t).is_empty());
    }
}

/// A plate 40 by 30 by 16, with a window right through it or without.
fn plate(window: bool) -> Vec<Triangle> {
    let outer = rect(0.0, 0.0, 40.0, 30.0);
    let mut solid = band(&outer, 16.0, &outer, 0.0);
    if window {
        let inner = rect(10.0, 9.0, 30.0, 21.0);
        solid.extend(band(&outer, 16.0, &inner, 16.0));
        solid.extend(band(&inner, 0.0, &inner, 16.0));
        solid.extend(band(&outer, 0.0, &inner, 0.0));
    } else {
        solid.extend(cap(&outer, 16.0));
        solid.extend(cap_down(&outer, 0.0));
    }
    solid
}

/// Joined nowhere, and not freed by the cut on the edge: a part that fills
/// the material, whole or with a way through it, with a hole into the front
/// edge inside it, one that opens underneath, or one that cuts a slice off it
/// right down; and a part whose margin, the last of the rest of the material,
/// is milled off from the edge.
#[test]
fn a_part_that_is_all_there_is_of_the_material_is_not_said_to_be_free() {
    for window in [false, true] {
        for (hole, deep) in [(rect(4.0, 4.0, 34.0, 9.0), 12.0), (rect(4.0, 0.0, 34.0, 5.0), 12.0), (rect(4.0, -3.0, 9.0, 19.0), 32.0)] {
            let mut p = board([40.0, 30.0, 16.0], rect(1.0, 1.0, 3.0, 3.0), &[hole], &[]);
            p.design.as_mut().unwrap().models[1].at = [0.0, 0.0];
            p.tools.iter_mut().find(|t| t.id == "t-endmill").unwrap().flute_length = Some(50.0);
            p.machine.travel = [900.0, 900.0];
            p.steps = on_front(vec![milled("mill", FRONT, deep)]);
            let t = run_with(&p, &plate(window));
            assert_eq!(said(&t).still_joined.as_ref().unwrap().places, 0, "{window} {deep}");
            assert!(told(&t).is_empty(), "{window} {deep}");
        }
    }
    // The ends of the margin, where the bit leaves its corners standing on the
    // edge, are cut through from above first.
    let mut p = board([40.0, 36.0, 16.0], rect(-3.0, -3.0, 5.0, 6.0), &[rect(-4.0, -4.0, 44.0, 20.0)], &[]);
    let regions = &mut p.design.as_mut().unwrap().regions;
    regions.push(DesignRegion { id: 1, outer: rect(35.0, -3.0, 43.0, 6.0), ..regions[0].clone() });
    p.design.as_mut().unwrap().models[1].at = [0.0, 6.0];
    p.machine.travel = [900.0, 900.0];
    let ends = Step { region_ids: vec![0, 1], ..pocket("ends", 16.0) };
    p.steps = vec![ends.clone(), turn("over", Axis::X, 180), turn("back", Axis::X, 180)];
    assert_eq!(said(&run(&p)).still_joined.as_ref().unwrap().places, 1);
    p.steps = vec![ends];
    p.steps.extend(on_front(vec![milled("mill", FRONT, 6.0)]));
    let t = run(&p);
    let joined = said(&t).still_joined.as_ref().unwrap();
    assert_eq!(joined.places, 0, "{joined:#?}");
    assert!(told(&t).is_empty());
}
