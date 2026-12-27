//! Faces cut in one go, and how far the bar turns for them.

use super::shapes::{along, hexagon, tapered_hexagon};
use crate::lathe::faces::groups;

/// The groups of a hexagon's faces, each by its faces, where it begins and how far it turns.
fn of(picked: &[[usize; 2]]) -> Vec<(Vec<usize>, f64, f64)> {
    let part = tapered_hexagon();
    let round = |v: f64| (v * 100.0).round() / 100.0;
    let all = groups(&part.of(picked)).into_iter();
    all.map(|group| (group.faces.iter().map(|one| one.face).collect(), round(group.from) % 360.0, round(group.turns))).collect()
}

#[test]
fn the_bar_turns_as_far_as_the_faces_need() {
    assert_eq!(of(&[[1, 0]]), [(vec![0], 0.0, 0.0)]);
    assert_eq!(of(&[[1, 1]]), [(vec![0], 0.0, 60.0)]);
    // Two flats with the corner between, whatever order they are picked in.
    assert_eq!(of(&[[1, 2], [1, 1], [1, 0]]), [(vec![0, 1, 2], 0.0, 60.0)]);
    // Without it, and on opposite sides, each by itself.
    assert_eq!(of(&[[1, 0], [1, 2]]), [(vec![0], 0.0, 0.0), (vec![1], 60.0, 0.0)]);
    assert_eq!(of(&[[1, 0], [1, 6]]), [(vec![0], 0.0, 0.0), (vec![1], 180.0, 0.0)]);
    // The taper beside a flat looks the same way about the axis.
    assert_eq!(of(&[[0, 0], [1, 0], [0, 1]]), [(vec![0, 1, 2], 0.0, 60.0)]);
}

/// A flat and the corners on both sides of it, over the angle 0.
#[test]
fn a_group_may_go_past_a_whole_turn() {
    assert_eq!(of(&[[1, 0], [1, 1], [1, 11]]), [(vec![0, 1, 2], 300.0, 120.0)]);
    let group = groups(&tapered_hexagon().of(&[[1, 0], [1, 1], [1, 11]])).remove(0);
    let from: Vec<f64> = group.faces.iter().map(|one| one.from.round()).collect();
    assert_eq!(from, [360.0, 360.0, 300.0]);
}

#[test]
fn all_of_a_hexagon_is_one_whole_turn() {
    let all: Vec<[usize; 2]> = (0..2).flat_map(|band| (0..12).map(move |side| [band, side])).collect();
    let groups = of(&all);
    assert_eq!((groups.len(), groups[0].0.len(), groups[0].2), (1, 24, 360.0));
}

/// The corners of two sharp flats are one edge, but the flats look two ways.
#[test]
fn flats_that_meet_at_a_sharp_corner_are_two_groups() {
    let sharp = |x: f64| {
        let (corners, _) = hexagon(4.0, 1e-9, 1);
        (x, (corners.into_iter().step_by(2).collect(), vec![1; 6]))
    };
    let part = along(&[sharp(0.0), sharp(10.0)]);
    let groups = groups(&part.of(&[[0, 0], [0, 1]]));
    assert_eq!(groups.len(), 2);
}
