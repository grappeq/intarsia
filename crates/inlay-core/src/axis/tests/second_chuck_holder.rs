//! The spindle's housing kept off the second chuck through how far the
//! bit sticks out. As in `holder`,
//! the tip 4 under the top of the bar is 4.01 over the axis at 0 and 180 and
//! 18.015 at 90 and 270; the housing is 20 across, 2 over the collet. The second chuck is 64
//! across, wider than the first: its top is 32 over the axis.

use super::holder::{bit, one, over_the_middle};
use super::places::{name, pocketed, refused, up_to_x, SIDES};
use super::run::DRAWN;
use super::second_chuck::{in_second, FAR, TIPS};
use super::*;
use crate::build::{build, preview, Part};
use crate::timeline::timeline;

/// A pocket that ends `beside` the second chuck's jaws' tips, cut with a bit
/// `length` long gripped by 10.
fn beside(degrees: f64, region: u32, beside: f64, length: f64) -> Project {
    let mut p = pocketed(degrees, region, over_the_middle(degrees, up_to_x(TIPS - beside)), false);
    p.machine.axis.as_mut().unwrap().far_chuck_diameter = Some(64.0);
    in_second(bit(p, length), FAR)
}

fn least(p: &Project) -> Option<f64> {
    let built = build(p, "cut", Part::Pocket).unwrap();
    assert_eq!(built.gcode, build(p, "cut", Part::Pocket).unwrap().gcode);
    let alone = preview(p, "cut", Part::Pocket).unwrap();
    assert_eq!(alone.problems, []);
    let t = timeline(p).unwrap();
    assert!(t.files[0].complete && t.files[0].errors.is_empty());
    let (least, most, fits) = one(&built.stick_out);
    assert_eq!((most, fits), (Some(50.0), true));
    least
}

/// 32 + 2 over the axis: 32 - 4.01 = 27.99 and 32 - 18.015 = 13.985. Out of
/// the housing's reach nothing is asked.
#[test]
fn a_cut_beside_the_second_chuck_asks_for_the_housing_to_be_over_it() {
    for (degrees, region) in SIDES {
        let want = if degrees % 180.0 == 0.0 { 27.99 } else { 13.99 };
        assert_eq!(least(&beside(degrees, region, 3.0, 60.0)), Some(want), "{degrees}");
        assert_eq!(least(&beside(degrees, region, 13.0, 60.0)), None, "{degrees}");
    }
}

#[test]
fn a_bit_too_short_for_the_housing_to_keep_off_the_second_chuck_gives_no_file() {
    for (degrees, region) in SIDES {
        let (length, least) = if degrees % 180.0 == 0.0 { (37.0, 28) } else { (23.0, 14) };
        let p = beside(degrees, region, 3.0, length);
        assert_eq!(refused(&p), [format!("The housing over {} would pass nearer than the 2 mm kept off the second chuck's jaws: the bit must stick out at least {least} mm, but it is {length} mm long and the collet grips at least 10 mm.", name(&p))]);
        build(&beside(degrees, region, 3.0, length + 1.0), "cut", Part::Pocket).unwrap();
        // Two shorter, it would hit it.
        let p = beside(degrees, region, 3.0, length - 2.0);
        let [why] = refused(&p).try_into().unwrap();
        assert!(why.starts_with(&format!("The housing over {} would hit the second chuck's jaws: ", name(&p))), "{why}");
    }
}

/// A housing 30 in radius from 20 up reaches it from further off: 29.99 less
/// 20.
#[test]
fn a_wide_housing_is_kept_off_the_second_chuck_from_further_off() {
    let mut p = beside(0.0, DRAWN, 13.0, 60.0);
    over_the_bit(&mut p, 10.0, 20.0, 60.0);
    assert_eq!(one(&build(&p, "cut", Part::Pocket).unwrap().stick_out), (Some(9.99), Some(50.0), true));
    p.tools[0].length = Some(19.0);
    assert_eq!(refused(&p), [format!("The housing over {} would pass nearer than the 2 mm kept off the second chuck's jaws: the bit must stick out at least 10 mm, but it is 19 mm long and the collet grips at least 10 mm.", name(&p))]);
}
