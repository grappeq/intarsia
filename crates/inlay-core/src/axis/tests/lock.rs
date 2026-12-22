//! The lock, held shut, and the angle of each step.

use super::*;
use crate::axis::{not_given_out, step_angles, StepAngle, GIVEN_OUT, NOT_GIVEN_OUT};
use crate::project::Project;

/// Turned by slice 6k alone, after the tries on the machine: no file with an
/// A is given out before them.
#[test]
fn files_for_the_axis_are_not_given_out() {
    const { assert!(!GIVEN_OUT) };
    assert_eq!(NOT_GIVEN_OUT, "Not given out: the 4th axis has not been tried on this machine.");
    let axis = sized(bar(vec![pocket("a", 0, 1.0)]));
    assert_eq!(not_given_out(&axis), Some(NOT_GIVEN_OUT));
    // With no turn in the list too, and whatever is typed of the module.
    assert_eq!(not_given_out(&bar(Vec::new())), Some(NOT_GIVEN_OUT));
    let bed = Project { base: crate::project::BaseStock { held: Held::Bed, ..axis.base.clone() }, ..axis };
    assert_eq!(not_given_out(&bed), None);
}

#[test]
fn each_step_has_the_angle_it_is_cut_at() {
    let mut p = sized(bar(vec![
        pocket("a", 0, 1.0),
        to("t90", 90.0),
        pocket("b", 0, 1.0),
        to("again", 90.0),
        to("t180", 180.0),
        pocket("c", 1, 1.0),
        to("t-90", -90.0),
    ]));
    p.steps[4].suppressed = true;
    let said: Vec<_> = step_angles(&p)
        .unwrap()
        .into_iter()
        .map(|StepAngle { angle, turns_on_axis, turns_to }| (angle.degrees(), turns_on_axis, turns_to.map(Angle::degrees)))
        .collect();
    assert_eq!(
        said,
        [
            (0.0, false, None),
            (90.0, true, Some(90.0)),
            (90.0, false, None),
            (90.0, true, Some(90.0)),
            // Suppressed: it turns nothing, and says where it would.
            (90.0, true, Some(180.0)),
            (90.0, false, None),
            (270.0, true, Some(270.0)),
        ]
    );
    p.base.held = Held::Bed;
    assert_eq!(step_angles(&p), None);
}
