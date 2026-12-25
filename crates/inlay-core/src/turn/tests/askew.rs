//! A part turned in its place by an angle that is no whole number of quarter
//! turns, with the bar at 90 or 270 degrees: it is not cut there, and one
//! error says so.

use super::flat::{bar_with, flat_part, flat_placed, ids_at, turn_to, BAR};
use super::*;
use crate::axis::{Angle, BarShape, Held};
use crate::project::PlacedModel;
use crate::turn::direction::features_of_direction;

/// The part of `flat` turned by `turn` in its place.
fn placed(turn: f64) -> PlacedModel {
    let (part, _) = flat_part(30.0);
    crate::parts::sized(&part, &PlacedModel { turn, at: [18.0, 1.0], ..flat_placed(&part) })
}

fn said(at: &str) -> String {
    format!("\"flat.step\" is turned by 23 degrees in its place: its shapes are not cut with the bar turned to {at}. Turn it by a whole number of quarter turns in its place, or cut it with the bar at another angle.")
}

/// At 90 and 270 it has no shapes, in the words a step on them has; at 0, 180
/// and a slant it has, and turned by a quarter it has everywhere.
#[test]
fn a_part_turned_by_23_has_no_shapes_at_90_and_270() {
    let (part, faces) = flat_part(30.0);
    for (size, shape) in [(BAR, BarShape::Rectangular), ([120.0, 44.0, 44.0], BarShape::Round)] {
        let of = |turn: f64, degrees: f64| {
            let placed = PlacedModel { lift: 5.0 + (size[2] - BAR[2]) / 2.0, at: if turn == 90.0 { [18.0, 3.0] } else { [18.0, 1.0] }, ..placed(turn) };
            features_of_direction(&part, Some(&faces), &placed, size, shape, Angle::of(degrees).unwrap())
        };
        assert_eq!(of(23.0, 90.0).unwrap_err(), said("90°"));
        assert_eq!(of(23.0, 270.0).unwrap_err(), said("270°"));
        for degrees in [0.0, 180.0, 30.0, 89.999] {
            assert!(!of(23.0, degrees).unwrap().shapes.is_empty(), "{degrees}");
        }
        for degrees in [90.0, 270.0] {
            assert!(!of(90.0, degrees).unwrap().shapes.is_empty(), "{degrees}");
        }
    }
}

/// A step that holds a shape of a direction of such a part, whichever angle it
/// is of, says the one thing where the bar is at 90 or 270, and points to no
/// shapes that are not there. The shapes of 90 are those of the part before it
/// was turned.
#[test]
fn a_step_on_its_shapes_at_90_and_270_has_one_true_error() {
    let part = flat_part(30.0);
    let mut p = bar_with(&part, flat_placed(&part.0), BAR, BarShape::Rectangular, &[], &[30.0, 90.0, 270.0], Vec::new());
    p.design.as_mut().unwrap().models = vec![placed(23.0)];
    for of in [30.0, 90.0, 270.0] {
        let shape = ids_at(&p, of)[0];
        for (degrees, at) in [(90.0, "90°"), (270.0, "270°")] {
            for tied in [false, true] {
                let mut cut = pocket("cut", shape, 1.0);
                cut.from_model = tied.then(Default::default);
                p.steps = vec![turn_to("t", degrees), cut];
                assert_eq!(refusals(&p, 1), [said(at)], "{of} {degrees}");
                assert_eq!(crate::build::build(&p, "cut", crate::build::Part::Pocket).unwrap_err(), [said(at)]);
            }
        }
    }
    // Stood on an edge by hand on the bed there is no angle to name.
    p.base.held = Held::Bed;
    p.steps = vec![step("t", Vec::new(), Task::Turn(Turn::by(Axis::X, 90))), pocket("cut", ids_at(&p, 30.0)[0], 1.0)];
    let bed = refusals(&p, 1);
    assert!(bed.len() == 1 && bed[0].starts_with("\"flat.step\" is turned by 23 degrees in its place: seen from an edge it is not built yet."), "{bed:?}");
}

/// A part that does not stand inside the bar has no shapes of the edge to point
/// to either.
#[test]
fn a_step_on_a_part_out_of_the_bar_at_90_has_one_error() {
    let part = flat_part(30.0);
    let mut p = bar_with(&part, flat_placed(&part.0), BAR, BarShape::Rectangular, &[], &[90.0], Vec::new());
    p.design.as_mut().unwrap().models[0].at[1] = 30.0;
    p.steps = vec![turn_to("t", 90.0), pocket("cut", ids_at(&p, 90.0)[0], 1.0)];
    let said = refusals(&p, 1);
    assert_eq!(said, ["\"flat.step\" does not stand inside the bar with the back face up: a step on its shapes is not cut after the turn. Place the part inside the bar, or move the step above the turn."]);
}
