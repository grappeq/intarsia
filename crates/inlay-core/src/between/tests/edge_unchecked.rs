//! An edge up on two sides, cut on both, with the part's map for neither
//! lie at hand (`between::end`): both sides are named as not checked, nothing
//! is said as found from that edge, and the rest of the end is as it is with
//! the maps.

use super::*;
use crate::between::edge_maps::give;
use crate::between::end::NOT_CHECKED_ON_EDGE;
use crate::between::{SideCheck, TurnedCheck};
use crate::project::{FacingStop, Step};
use crate::turn::{Face, Turn};

/// The whole front edge faced `depth` below where it stood at first.
fn facing(id: &str, depth: f64) -> Step {
    let task = Task::Facing {
        above: 0.0,
        above_auto: false,
        depth,
        start_depth: 0.0,
        margin: 2.0,
        margin_auto: false,
        pattern: Pattern::Raster,
        direction: PassDirection::Longer,
        stop: FacingStop::Edge,
        stop_past: 0.0,
        tool_id: Some("t-endmill".into()),
    };
    step(id, Vec::new(), task)
}

fn quarter(id: &str, about: Axis, angle: u16) -> Step {
    let mut to = turn(id, about);
    to.task = Task::Turn(Turn::by(about, angle));
    to
}

/// A plate 100 by 40 whose front stands `back` from the material's front
/// edge: a pocket 1 deep into it from above, the material stood on the front
/// edge and faced `first` deep, spun a quarter round on the bed and faced
/// `second` deep, laid down again, and a pocket 2 deep into the plate.
fn stood_twice(back: f64, first: f64, second: f64) -> (Project, Maps, PlacedModel, Vec<Triangle>) {
    let (placing, part) = (placed(1, [10.0, back], [100.0, 40.0, T]), plate(100.0, 40.0, T));
    let shapes = vec![shape(10, [20.0, 20.0, 40.0, 35.0]), shape(11, [70.0, 20.0, 90.0, 35.0])];
    let start = vec![pocket("one", vec![10], 1.0), quarter("up", Axis::X, 270), facing("a", first), quarter("spin", Axis::Z, 90), facing("b", second)];
    let (mut p, maps) = material(&[(placing.clone(), part.clone())], shapes, Vec::new());
    // Of the two quarter turns about a level axis, the one that lays it down.
    for about in [Axis::X, Axis::Y] {
        p.steps = start.clone();
        p.steps.extend([quarter("down", about, 90), pocket("two", vec![11], 2.0)]);
        if matches!(crate::turn::lies(&p).last().unwrap().up(), Face::Top | Face::Bottom) {
            break;
        }
    }
    p.validate().unwrap();
    let lies = crate::turn::lies(&p);
    assert!(lies[2].up() == Face::Front && lies[4].up() == Face::Front && lies[2] != lies[4], "{lies:?}");
    assert!(matches!(lies[6].up(), Face::Top | Face::Bottom), "laid down: {lies:?}");
    (p, maps, placing, part)
}

/// The side of the list step `k` cuts on, as said of the part.
fn side_of<'t>(p: &Project, turned: &'t TurnedCheck, k: usize) -> &'t SideCheck {
    let number = crate::turn::side_numbers(p)[k];
    turned.sides.iter().find(|s| s.side == number).unwrap_or_else(|| panic!("no side {number}: {:?}", turned.sides))
}

/// The plate cut into on the front edge by the facings `first` and `second`
/// deep, its front `back` from that edge: with both maps the end of the edge
/// holds `held`; with neither, both sides are named and hold nothing, and all
/// else said of the part is the same.
fn neither_map(back: f64, first: f64, second: f64, held: Option<f64>) {
    let why = format!("back {back}, faced {first} then {second}");
    let (p, own_only, placing, part) = stood_twice(back, first, second);
    let mut all = own_only.clone();
    give(&mut all, &p, &part, &placing);
    assert_eq!(all.len(), 3, "{why}: its own map and one for each lie");
    let with = run(&p, &all);
    let without = run(&p, &own_only);
    let numbers = crate::turn::side_numbers(&p);
    let (a, b) = (numbers[2], numbers[4]);
    assert_ne!(a, b, "{why}");

    // With the maps: nothing named, and the end of the edge read on its last
    // side.
    let full = &with.models[0].turned;
    assert!(full.not_checked_on.is_empty(), "{why}: {:?}", full.not_checked_on);
    let end = side_of(&p, full, 4).end.unwrap_or_else(|| panic!("{why}: the edge's end is not read"));
    match (held, end.cut_into) {
        (Some(deep), Some(cut)) => assert!((cut.most - deep).abs() < 0.05, "{why}: {cut:?}"),
        (None, None) => {}
        other => panic!("{why}: {other:?}"),
    }

    // Without: both sides named, in words, nothing found from the edge.
    let none = &without.models[0].turned;
    assert_eq!(none.not_checked_on, [a, b], "{why}");
    let names = format!("{NOT_CHECKED_ON_EDGE}: side {a}, side {b}.");
    // Beside whatever the end leaves unsaid with the maps too.
    assert_eq!(none.not_said, [vec![names], full.not_said.clone()].concat(), "{why}");
    for k in [2, 4] {
        let side = side_of(&p, none, k);
        assert_eq!(side.face, Some(Face::Front), "{why}");
        assert!(side.not_checked && side.tied.is_none() && side.faced.is_none() && side.drawn.is_none() && side.end.is_none() && side.places.is_none(), "{why}: {side:?}");
        assert!(without.steps[k].against.is_empty(), "{why}: {:?}", without.steps[k].against);
    }

    // The rest of the end is as with the maps: the faces' own checks, the
    // end seen from the face first up, and what stands between the sides and
    // what still joins, which are said again once a face is up.
    let others = |t: &TurnedCheck| t.sides.iter().filter(|s| s.face != Some(Face::Front)).cloned().collect::<Vec<_>>();
    assert_eq!(others(none), others(full), "{why}");
    assert_eq!(none.sides.len(), full.sides.len(), "{why}");
    let faces = others(none);
    let cut = |s: &SideCheck| s.end.and_then(|end| end.cut_into).is_some();
    assert!(faces.iter().filter(|s| cut(s)).count() > 0, "{why}: the pockets cut into the plate: {faces:?}");
    assert_eq!(none.left_between, full.left_between, "{why}");
    assert_eq!(none.still_joined, full.still_joined, "{why}");
    assert_eq!((none.between_unsaid, full.between_unsaid), (None, None), "{why}");
    assert_eq!(without.models[0].end, with.models[0].end, "{why}");
    assert_eq!(without.models[0].cut_loose, with.models[0].cut_loose, "{why}");
    for k in [0, 6] {
        assert_eq!(without.steps[k].against, with.steps[k].against, "{why}: step {k}");
        assert!(!with.steps[k].against.is_empty(), "{why}: step {k}");
    }
}

#[test]
fn an_edge_up_twice_with_neither_map_the_first_cut_the_deeper() {
    neither_map(0.0, 1.0, 0.5, Some(1.0));
}

#[test]
fn an_edge_up_twice_with_neither_map_the_second_cut_the_deeper() {
    neither_map(0.0, 0.5, 1.0, Some(1.0));
}

/// The plate 10 back from the edge, so that neither facing reaches it: the
/// sides are named all the same, since nothing was looked for.
#[test]
fn an_edge_up_twice_with_neither_map_and_no_cut_into_the_part() {
    neither_map(10.0, 1.0, 0.5, None);
}
