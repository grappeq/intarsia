//! How deep a cut is said where it takes away the very edge of the part as it
//! is seen: from another direction than the cut's, the columns there are empty,
//! and the depth is counted from the part's top there down to its lowest point,
//! millimetres of it for a tenth cut too deep. That is the limit `edge_maps`
//! names of how deep a cut is said, older than the slants: it errs toward more,
//! and the cut is a true one. A prism of five faces is faced at 0, 72 and 144,
//! each to its face but the one at 72.

use crate::axis::tests::no_walls::no_walls;
use super::slant::*;
use super::slant_checked::*;
use super::*;
use crate::against::Found;
use crate::axis::tests::slant::facing;
use crate::between::edge_maps::give;
use crate::views::tests::round::to;

/// How far the prism's faces are from its own axis, and where that is from the
/// bar's, to the back and up.
const FACES: f64 = 5.0;
const AXIS: [f64; 2] = [0.5, 0.3];
const ENDS: [f64; 2] = [40.0, 52.0];

/// How far its corners are from its axis.
fn corners() -> f64 {
    FACES / 36f64.to_radians().cos()
}

/// The prism, lying along the bar with a face up.
fn prism() -> (Vec<Triangle>, PlacedModel) {
    let ring: Vec<[f64; 2]> = (0..5)
        .map(|i| {
            let (sin, cos) = f64::to_radians(72.0 * f64::from(i) - 36.0).sin_cos();
            [DEEP / 2.0 + AXIS[0] + corners() * sin, THICK / 2.0 + AXIS[1] + corners() * cos]
        })
        .collect();
    let [near, far] = ENDS;
    let at = |x: f64, i: usize| [x, ring[i % 5][0], ring[i % 5][1]];
    let mut part: Vec<Triangle> = Vec::new();
    for i in 0..5 {
        part.push([at(near, i), at(far, i), at(far, i + 1)]);
        part.push([at(near, i), at(far, i + 1), at(near, i + 1)]);
    }
    for i in 1..4 {
        part.push([at(near, 0), at(near, i + 1), at(near, i)]);
        part.push([at(far, 0), at(far, i), at(far, i + 1)]);
    }
    let bound = |axis: usize, pick: fn(f64, f64) -> f64, from: f64| part.iter().flatten().map(|p| p[axis]).fold(from, pick);
    let low = [0, 1, 2].map(|axis| bound(axis, f64::min, f64::INFINITY));
    let size = [0, 1, 2].map(|axis| bound(axis, f64::max, f64::NEG_INFINITY) - low[axis]);
    let placed = PlacedModel { lift: low[2], ..placed(1, [low[0], low[1]], size) };
    (part, placed)
}

/// Its face that comes up at `degrees` faced, `past` too deep.
fn faced(id: &str, degrees: f64, past: f64) -> [Step; 2] {
    let (s, c) = degrees.to_radians().sin_cos();
    let above = (DEEP * s.abs() + THICK * c.abs()) / 2.0 - (AXIS[0] * s + AXIS[1] * c);
    [to(&format!("to {id}"), degrees), facing(id, above - FACES + past)]
}

fn prism_faced(past: f64) -> Timeline {
    let steps = [faced("a", 0.0, 0.0), faced("b", 72.0, past), faced("c", 144.0, 0.0)].concat();
    let (part, placed) = prism();
    let (p, mut maps) = holding(held_free(steps), &part, &placed);
    give(&mut maps, &p, &part, &placed);
    let t = went(&p, &maps);
    assert!(t.models[0].turned.not_checked_on.is_empty());
    t
}

fn ends(t: &Timeline) -> Vec<Option<Found>> {
    t.models[0].turned.sides.iter().map(|side| side.end.unwrap().cut_into).collect()
}

/// Faced to its faces, the prism is cut into from nowhere.
#[test]
fn a_prism_faced_to_its_faces_is_not_cut_into() {
    let _open = no_walls();
    let t = prism_faced(0.0);
    assert_eq!(ends(&t), [None; 3]);
    for id in ["a", "b", "c"] {
        assert_eq!(cut_into(&t, id), None, "{id}");
    }
}

/// The face at 72 cut 0.1 too deep: the step and its side say 0.1. Seen from
/// 144 that face falls away steeply to the part's edge, where the cut at 72 from
/// above and the one at 0 from below have met: the column is empty, and the depth
/// said there is the part's whole height under it. The facings at 0 and 144 are
/// told of nothing. 0 is a face, read as every side leaves it at the end, and so
/// sees the cut too.
#[test]
fn at_the_edge_of_the_part_as_a_slant_sees_it_a_cut_is_said_as_deep_as_the_part_is_high() {
    let _open = no_walls();
    let t = prism_faced(0.1);
    let (step, ends) = (cut_into(&t, "b").unwrap(), ends(&t));
    assert!((step.most - 0.1).abs() < 2e-3 && (ends[1].unwrap().most - 0.1).abs() < 2e-3, "{step:?} {ends:?}");
    assert_eq!((cut_into(&t, "a"), cut_into(&t, "c")), (None, None));
    assert!(ends[0].is_some() && t.models[0].turned.sides.iter().all(|side| side.drawn.is_some() == (side.side == 2)));
    let found = ends[2].unwrap();
    // From its corner 108 degrees off the face up down to the one underneath.
    let high = corners() * (1.0 + 108f64.to_radians().cos());
    assert!((found.most - high).abs() < 0.2, "{found:?}, not {high}");
    // All of the face as it is seen from there, and not its edge alone.
    let wide = corners() * (108f64.to_radians().sin() - 36f64.to_radians().sin());
    assert!((found.area - 12.0 * wide).abs() < 4.0, "{found:?}, not {wide} wide");
    // At the edge of the part, on the page of the bar at 144.
    let (s, c) = 144f64.to_radians().sin_cos();
    let edge = (DEEP * c.abs() + THICK * s.abs()) / 2.0 + AXIS[0] * c - AXIS[1] * s - corners() * 108f64.to_radians().sin();
    assert!(found.at[1] > edge && found.at[1] < edge + 0.2, "{found:?}, the edge at {edge}");
}

/// The same with no slant in the list: a block faced 0.3 too deep at 0 and to
/// its face at 90. Seen from the back its uppermost 0.3 are gone, and the depth
/// said there is all of its width.
#[test]
fn in_a_list_of_quarter_angles_it_is_said_so_too() {
    let _open = no_walls();
    let size = [9.0, 7.0, 4.0];
    for past in [0.3, 0.0] {
        // Its top 5 under the bar's, its back 11 inside the bar's.
        let steps = vec![to("t0", 0.0), facing("top", 5.0 + past), to("t90", 90.0), facing("back", 11.0)];
        let (p, maps) = with_part_at(size, steps);
        let t = went(&p, &maps);
        assert!(t.models[0].turned.sides.iter().all(|side| side.angle.is_none() && !side.not_checked));
        let on_its_edge = t.models[0].turned.sides[1].end.unwrap().cut_into;
        if past == 0.0 {
            assert_eq!((on_its_edge, cut_into(&t, "top")), (None, None));
            continue;
        }
        assert!((cut_into(&t, "top").unwrap().most - past).abs() < 1e-3);
        assert!((on_its_edge.unwrap().most - size[1]).abs() < 0.1, "{on_its_edge:?}");
        assert_eq!(cut_into(&t, "back"), None);
    }
}

/// The bar with a block `size` large square in it, its middle on the bar's
/// across it and its top 5 under the bar's.
fn with_part_at(size: [f64; 3], steps: Vec<Step>) -> (Project, Maps) {
    let block = plate(size[0], size[1], size[2]);
    let by = PlacedModel { lift: THICK - 5.0 - size[2], ..placed(1, [30.0, (DEEP - size[1]) / 2.0 + 7.515], size) };
    let (p, mut maps) = holding(held_free(steps), &block, &by);
    give(&mut maps, &p, &block, &by);
    (p, maps)
}
