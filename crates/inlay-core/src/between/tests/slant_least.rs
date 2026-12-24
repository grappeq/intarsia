//! The least cut into a part that is said at a slant: as deep as the project's
//! smallest difference, and no deeper for the slant or for the cell, which at
//! the usual cell is as large. The depth is that of the file, whose heights are
//! written to a thousandth of a mm: at a slant the depth of a face is no round
//! number, so that what is cut lies up to half a thousandth from what was
//! asked. An overcut of the smallest difference and that half a thousandth is
//! always said, on the step and at the end.

use crate::axis::tests::no_walls::no_walls;
use super::slant_checked::*;
use super::*;
use crate::views::tests::round::to;

/// How far a height of a file lies from the one asked at the most, mm.
const WRITTEN: f64 = 0.0005;

/// A block whose top comes up at `degrees`, its middle 3 mm nearer that face
/// than the axis, 2 across.
fn block(degrees: f64, round: bool) -> Block {
    let (s, c) = degrees.to_radians().sin_cos();
    let (above, across) = if round { (2.0, 1.0) } else { (3.0, 2.0) };
    Block { degrees, middle: [30.0, above * s + across * c, above * c - across * s], round }
}

/// How deep the step and the end say the block faced `past` too deep is cut
/// into, the smallest difference said being `smallest`.
fn said(block: &Block, past: f64, smallest: f64) -> [Option<f64>; 2] {
    let mut steps = block.faced(past);
    steps.push(to("back", 180.0));
    let (mut p, _) = block.own(steps);
    p.check.smallest = smallest;
    let (part, placed) = block.part();
    let mut maps = crate::timeline::tests::maps_of(&p, &[(1, part.clone())]);
    crate::between::edge_maps::give(&mut maps, &p, &part, &placed);
    let t = run(&p, &maps);
    assert!(t.models[0].turned.not_checked_on.is_empty());
    assert!(t.simulated_cell < 0.0531, "{}", t.simulated_cell);
    [slant::cut_into(&t, "f"), end_cut(&t, 2)].map(|found| found.map(|found| found.most))
}

/// An overcut of the smallest difference and as much as a height is written
/// beside is said, no deeper than it is; one of the smallest difference itself
/// where the file cuts that deep, and not where it comes short of it.
fn the_least_is_said(degrees: f64, round: bool) {
    const LEAST: f64 = crate::project::Check::SMALLEST;
    let block = block(degrees, round);
    let is_near = |found: Option<f64>, past: f64| assert!((found.expect("said") - past).abs() < WRITTEN + 1e-4, "{found:?}, not {past}");
    said(&block, LEAST + WRITTEN, LEAST).into_iter().for_each(|found| is_near(found, LEAST + WRITTEN));
    // What the file cuts of the same, read with a smaller difference said.
    let cut = said(&block, LEAST, 0.01);
    cut.into_iter().for_each(|found| is_near(found, LEAST));
    for (cut, said) in cut.into_iter().zip(said(&block, LEAST, LEAST)) {
        assert_eq!(said, cut.filter(|cut| *cut > LEAST - 5e-5), "{cut:?}");
    }
    assert_eq!(said(&block, LEAST - 2.0 * WRITTEN - 1e-4, LEAST), [None; 2]);
}

#[test]
fn the_least_cut_into_a_face_at_half_a_degree_is_said() {
    let _open = no_walls();
    the_least_is_said(0.5, false);
}

#[test]
fn the_least_cut_into_a_face_at_45_is_said() {
    let _open = no_walls();
    the_least_is_said(45.0, false);
}

#[test]
fn the_least_cut_into_a_face_a_thousandth_beside_90_is_said() {
    let _open = no_walls();
    the_least_is_said(90.001, false);
}

#[test]
fn the_least_cut_into_a_face_at_210_is_said() {
    let _open = no_walls();
    the_least_is_said(210.0, false);
}

#[test]
fn the_least_cut_at_half_a_degree_in_a_round_bar_is_said() {
    let _open = no_walls();
    the_least_is_said(0.5, true);
}

#[test]
fn the_least_cut_at_45_in_a_round_bar_is_said() {
    let _open = no_walls();
    the_least_is_said(45.0, true);
}

#[test]
fn the_least_cut_a_thousandth_beside_90_in_a_round_bar_is_said() {
    let _open = no_walls();
    the_least_is_said(90.001, true);
}

#[test]
fn the_least_cut_at_210_in_a_round_bar_is_said() {
    let _open = no_walls();
    the_least_is_said(210.0, true);
}

/// In a list of quarter angles alone it is the same.
#[test]
fn the_least_cut_into_a_face_at_90_is_said_in_a_list_of_quarter_angles() {
    let _open = no_walls();
    the_least_is_said(90.0, false);
}
