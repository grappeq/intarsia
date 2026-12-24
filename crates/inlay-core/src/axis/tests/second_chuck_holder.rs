//! The holder and the spindle kept off the second chuck through how far the
//! bit sticks out, and what its height leaves of the travel. As in `holder`,
//! the tip 4 under the top of the bar is 4.01 over the axis at 0 and 180 and
//! 18.015 at 90 and 270; the holder is 20 across. The second chuck is 64
//! across, wider than the first: its top is 32 over the axis.

use super::holder::{bit, one, over_the_middle};
use super::no_walls::no_walls;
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

/// 32 + 2 over the axis: 34 - 4.01 = 29.99 and 34 - 18.015 = 15.985. Out of
/// the holder's reach nothing is asked.
#[test]
fn a_cut_beside_the_second_chuck_asks_for_the_holder_to_be_over_it() {
    let _open = no_walls();
    for (degrees, region) in SIDES {
        let want = if degrees % 180.0 == 0.0 { 29.99 } else { 15.99 };
        assert_eq!(least(&beside(degrees, region, 3.0, 60.0, 120.0)), Some(want), "{degrees}");
        assert_eq!(least(&beside(degrees, region, 13.0, 60.0, 120.0)), Some(0.0), "{degrees}");
    }
}

#[test]
fn a_bit_too_short_for_its_holder_to_keep_off_the_second_chuck_gives_no_file() {
    let _open = no_walls();
    for (degrees, region) in SIDES {
        let (length, least) = if degrees % 180.0 == 0.0 { (39.0, 30) } else { (25.0, 16) };
        let p = beside(degrees, region, 3.0, length, 120.0);
        assert_eq!(refused(&p), [format!("The holder of {} would pass nearer than the 2 mm kept off the second chuck's jaws: the bit must stick out at least {least} mm, but it is {length} mm long and the holder grips at least 10 mm.", name(&p))]);
        build(&beside(degrees, region, 3.0, length + 1.0, 120.0), "cut", Part::Pocket).unwrap();
        // Two shorter, it would hit it.
        let p = beside(degrees, region, 3.0, length - 2.0, 120.0);
        let [why] = refused(&p).try_into().unwrap();
        assert!(why.starts_with(&format!("The holder of {} would hit the second chuck's jaws: ", name(&p))), "{why}");
    }
}

/// The spindle, 30 in radius from 20 up, reaches it where the holder, 5 in
/// radius, does not: 29.99 less 20.
#[test]
fn the_spindle_is_kept_off_the_second_chuck_too() {
    let _open = no_walls();
    let mut p = beside(0.0, DRAWN, 13.0, 60.0, 120.0);
    p.machine.holder_diameter = Some(10.0);
    (p.machine.holder_height, p.machine.spindle_diameter) = (Some(20.0), Some(60.0));
    assert_eq!(one(&build(&p, "cut", Part::Pocket).unwrap().stick_out), (Some(9.99), Some(50.0), true));
    p.tools[0].length = Some(19.0);
    assert_eq!(refused(&p), [format!("The spindle over {} would pass nearer than the 2 mm kept off the second chuck's jaws: the bit must stick out at least 10 mm, but it is 19 mm long and the holder grips at least 10 mm.", name(&p))]);
}

/// The tool travels 5 over the second chuck, 37 over the axis: from a holder
/// 66 over it 29 is left, and 30 are asked.
#[test]
fn a_machine_too_low_over_the_second_chuck_gives_no_file() {
    let _open = no_walls();
    let p = beside(180.0, UNDER, 3.0, 60.0, 66.0);
    assert_eq!(refused(&p), [format!("The holder of {} would pass nearer than the 2 mm kept off the second chuck's jaws: the bit must stick out at least 30 mm, and at most 29 mm for the Carvera Air to lift it 37 mm over the 4th axis, clear of the second chuck, with Z fully up.", name(&p))]);
    assert_eq!(one(&build(&beside(180.0, UNDER, 3.0, 60.0, 67.0), "cut", Part::Pocket).unwrap().stick_out), (Some(29.99), Some(30.0), true));
    // So low that nothing is lifted over it.
    let mut p = pocketed(0.0, DRAWN, from_x(25.0), false);
    p.machine.axis.as_mut().unwrap().far_chuck_diameter = Some(64.0);
    let p = in_second(bit(p, 60.0, 35.0), FAR);
    assert_eq!(refused(&p), [format!("With Z fully up the flat bottom of the nut that grips the tool is 35 mm over the 4th axis, too low for the Carvera Air to lift {} 37 mm over it, clear of the second chuck.", name(&p))]);
}

/// A bit put in is lifted 5 over the second chuck, 37 over the axis: from a
/// holder 67 over it that leaves 30 of it to stick out.
#[test]
fn a_bit_too_long_to_be_lifted_over_the_second_chuck_is_refused() {
    let at = |edges: f64| {
        let mut p = turned_bar(vec![pocket("top", DRAWN, 4.0)]);
        p.base.held.bar_mut().unwrap().in_chuck = Some(0.0);
        p.design.as_mut().unwrap().regions[0].outer = vec![[24.0, 5.0], [36.0, 6.5], [37.0, 14.0], [26.0, 17.0]];
        let mut p = bit(p, 60.0, 67.0);
        p.tools[0].flute_length = Some(edges);
        p.machine.axis.as_mut().unwrap().far_chuck_diameter = Some(64.0);
        in_second(p, 0.0)
    };
    let p = at(30.5);
    assert_eq!(build(&p, "top", Part::Pocket).unwrap_err(), [format!("{} must stick out at least 30.5 mm to keep its cutting edges out of the holder, and at most 30 mm for the Carvera Air to lift it 37 mm over the 4th axis, clear of the second chuck, with Z fully up.", name(&p))]);
    build(&at(30.0), "top", Part::Pocket).unwrap();
}
