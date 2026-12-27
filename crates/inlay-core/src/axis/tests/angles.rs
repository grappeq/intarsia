//! The angle of each step.

use super::*;
use crate::axis::{step_angles, StepAngle};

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
