//! The spindle's housing kept off the second chuck through how far the
//! bit sticks out, and what its height leaves of the travel. As in `holder`,
//! the tip 4 under the top of the bar is 4.01 over the axis at 0 and 180 and
//! 18.015 at 90 and 270; the housing is 20 across, 2 over the collet. The second chuck is 64
//! across, wider than the first: its top is 32 over the axis.

use super::holder::{bit, one, over_the_middle};
use super::places::{from_x, name, pocketed, refused, up_to_x, SIDES};
use super::run::{turned_bar, DRAWN, UNDER};
use super::second_chuck::{in_second, FAR, TIPS};
use super::*;
use crate::build::{build, preview, Part};
use crate::timeline::timeline;

/// A pocket that ends `beside` the second chuck's jaws' tips, cut with a bit
/// `length` long gripped by 10.
fn beside(degrees: f64, region: u32, beside: f64, length: f64, top: f64) -> Project {
    let mut p = pocketed(degrees, region, over_the_middle(degrees, up_to_x(TIPS - beside)), false);
    p.machine.axis.as_mut().unwrap().far_chuck_diameter = Some(64.0);
    in_second(bit(p, length, top), FAR)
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
        assert_eq!(least(&beside(degrees, region, 3.0, 60.0, 120.0)), Some(want), "{degrees}");
        assert_eq!(least(&beside(degrees, region, 13.0, 60.0, 120.0)), Some(0.0), "{degrees}");
    }
}

#[test]
fn a_bit_too_short_for_the_housing_to_keep_off_the_second_chuck_gives_no_file() {
    for (degrees, region) in SIDES {
        let (length, least) = if degrees % 180.0 == 0.0 { (37.0, 28) } else { (23.0, 14) };
        let p = beside(degrees, region, 3.0, length, 120.0);
        assert_eq!(refused(&p), [format!("The housing over {} would pass nearer than the 2 mm kept off the second chuck's jaws: the bit must stick out at least {least} mm, but it is {length} mm long and the collet grips at least 10 mm.", name(&p))]);
        build(&beside(degrees, region, 3.0, length + 1.0, 120.0), "cut", Part::Pocket).unwrap();
        // Two shorter, it would hit it.
        let p = beside(degrees, region, 3.0, length - 2.0, 120.0);
        let [why] = refused(&p).try_into().unwrap();
        assert!(why.starts_with(&format!("The housing over {} would hit the second chuck's jaws: ", name(&p))), "{why}");
    }
}

/// A housing 30 in radius from 20 up reaches it from further off: 29.99 less
/// 20.
#[test]
fn a_wide_housing_is_kept_off_the_second_chuck_from_further_off() {
    let mut p = beside(0.0, DRAWN, 13.0, 60.0, 120.0);
    over_the_bit(&mut p, 10.0, 20.0, 60.0);
    assert_eq!(one(&build(&p, "cut", Part::Pocket).unwrap().stick_out), (Some(9.99), Some(50.0), true));
    p.tools[0].length = Some(19.0);
    assert_eq!(refused(&p), [format!("The housing over {} would pass nearer than the 2 mm kept off the second chuck's jaws: the bit must stick out at least 10 mm, but it is 19 mm long and the collet grips at least 10 mm.", name(&p))]);
}

/// The tool travels 28.427 over the axis: from a collet 56 over it 27.5 is
/// left, and 28 are asked.
#[test]
fn a_machine_too_low_over_the_second_chuck_gives_no_file() {
    let p = beside(180.0, UNDER, 3.0, 60.0, 56.0);
    assert_eq!(refused(&p), [format!("The housing over {} would pass nearer than the 2 mm kept off the second chuck's jaws: the bit must stick out at least 28 mm, and at most 27.5 mm for the Carvera Air to lift it 28.43 mm over the 4th axis, clear of the bar as it turns, with Z fully up.", name(&p))]);
    assert_eq!(one(&build(&beside(180.0, UNDER, 3.0, 60.0, 56.5), "cut", Part::Pocket).unwrap().stick_out), (Some(27.99), Some(28.07), true));
    // So low that nothing is lifted over it.
    let mut p = pocketed(0.0, DRAWN, from_x(25.0), false);
    p.machine.axis.as_mut().unwrap().far_chuck_diameter = Some(64.0);
    let p = in_second(bit(p, 60.0, 26.0), FAR);
    assert_eq!(refused(&p), [format!("With Z fully up the flat bottom of the nut that grips the tool is 26 mm over the 4th axis, too low for the Carvera Air to lift {} 28.43 mm over it, clear of the bar as it turns.", name(&p))]);
}

/// A bit put in is lifted 5 over the bar, 28.427 over the axis: from a holder
/// 58.5 over it that leaves 30 of it to stick out, beside a chuck that sweeps 32.
#[test]
fn a_bit_too_long_to_be_lifted_over_the_bar_between_two_chucks_is_refused() {
    let at = |edges: f64| {
        let mut p = turned_bar(vec![pocket("top", DRAWN, 4.0)]);
        p.base.held.bar_mut().unwrap().in_chuck = Some(0.0);
        p.design.as_mut().unwrap().regions[0].outer = vec![[24.0, 5.0], [36.0, 6.5], [37.0, 14.0], [26.0, 17.0]];
        let mut p = bit(p, 60.0, 58.5);
        p.tools[0].flute_length = Some(edges);
        p.machine.axis.as_mut().unwrap().far_chuck_diameter = Some(64.0);
        in_second(p, 0.0)
    };
    let p = at(30.5);
    assert_eq!(build(&p, "top", Part::Pocket).unwrap_err(), [format!("{} must stick out at least 30.5 mm to keep its cutting edges out of the holder, and at most 30 mm for the Carvera Air to lift it 28.43 mm over the 4th axis, clear of the bar as it turns, with Z fully up.", name(&p))]);
    build(&at(30.0), "top", Part::Pocket).unwrap();
}
