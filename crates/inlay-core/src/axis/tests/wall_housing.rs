//! The spindle's housing over what holds the bar. The collet is kept off a
//! wall at any height (`wall_holder`); the wide housing over it may stand over
//! a chuck or a tailstock, and is kept off it by how high it is: by how far
//! the collet stands out below it and the bit out of the collet. On `run`'s
//! bar, as in `wall`, cut 4 deep: the tip is 4.01 over the axis at 0 and 180,
//! 18.015 at 90 and 270. The collet is 20 across, so that a bit's middle stays
//! 12 off a wall, and the housing, 32 in radius, is then over all of what is
//! there.

use super::holder::{one, over_the_middle};
use super::places::{from_x, name, pocketed, refused, up_to_x, HELD, SIDES};
use super::run::turned_bar;
use super::second_chuck::{in_second, TIPS};
use super::slant::facing;
use super::wall::{line, near, CHUCK};
use super::*;
use crate::build::{build, preview, Part};
use crate::timeline::timeline;
use crate::turn::tests::edges::SIZE;

const SECOND: &str = "the second chuck's jaws";
const TAILSTOCK: &str = "the tailstock";

/// What is at an end, and how far from the axis it reaches.
const ENDS: [(&str, f64); 3] = [(CHUCK, 25.0), (SECOND, 32.0), (TAILSTOCK, 35.0)];

/// How far over the axis the tip goes.
fn tip(degrees: f64) -> f64 {
    if degrees % 180.0 == 0.0 { 4.01 } else { 18.015 }
}

/// A pocket whose bit's middle comes `off` the wall of `what`, cut with a bit
/// `long` long of which nothing else is known and 10 are gripped, the collet
/// `below` under the housing.
fn beside(what: &str, (degrees, region): (f64, u32), off: f64, long: f64, below: f64) -> Project {
    // The bit's middle is its radius inside the end of a shape.
    let r = 3.175 / 2.0;
    let outer = match what {
        CHUCK => from_x(HELD + off - r),
        SECOND => up_to_x(TIPS - off + r),
        _ => up_to_x(SIZE[0] - off + r),
    };
    let mut p = pocketed(degrees, region, over_the_middle(degrees, outer), what == TAILSTOCK);
    if what == SECOND {
        p.machine.axis.as_mut().unwrap().far_chuck_diameter = Some(64.0);
        p = in_second(p, SIZE[0] - TIPS);
    }
    (p.tools[0].flute_length, p.tools[0].length) = (None, Some(long));
    over_the_bit(&mut p, 20.0, below, 64.0);
    p.machine.min_grip = Some(10.0);
    p.validate().unwrap();
    p
}

/// The step is given alone, shown and in the list, the same file twice, and
/// says that its bit must stick out `least` or more.
fn given(p: &Project, least: f64, what: &str) {
    let built = build(p, "cut", Part::Pocket).unwrap_or_else(|why| panic!("{what}: {why:?}"));
    let most = ((p.tools[0].length.unwrap() - 10.0) * 100.0).round() / 100.0;
    assert_eq!(one(&built.stick_out), (Some(least), Some(most), true), "{what}");
    assert_eq!(built.gcode, build(p, "cut", Part::Pocket).unwrap().gcode, "{what}");
    assert_eq!(preview(p, "cut", Part::Pocket).unwrap().problems, [], "{what}");
    let t = timeline(p).unwrap();
    assert!(t.steps[1].errors.is_empty() && t.files[0].complete && t.files[0].problems.is_empty(), "{what}: {:?} {:?}", t.steps[1].errors, t.files[0].problems);
}

fn housing_line(p: &Project, what: &str, hits: bool, least: &str) -> String {
    let would = if hits { format!("hit {what}") } else { format!("pass nearer than the 2 mm kept off {what}") };
    let long = said(p.tools[0].length.unwrap());
    format!("The housing over {} would {would}: the bit must stick out at least {least} mm, but it is {long} mm long and the collet grips at least 10 mm.", name(p))
}

/// The collet as near the wall as it may be, and the housing over the jaws or
/// the tailstock. Its underside is to be 2 over what is there; the collet's
/// bottom is 2 lower, so the bit sticks out as much as what is there is over
/// the tip. To the hundredth it is given with that much and not with less.
#[test]
fn the_housing_over_what_holds_the_bar_is_given_where_it_is_high_enough() {
    for side in SIDES {
        for (what, reaches) in ENDS {
            let least = ((reaches - tip(side.0)) * 100.0 - 1e-6).ceil() / 100.0;
            let words = said((least * 10.0 - 1e-6).ceil() / 10.0);
            let at = |out: f64| beside(what, side, 12.0, 10.0 + out, 2.0);
            let told = format!("{} {what}", side.0);
            given(&at(40.0), least, &told);
            given(&at(least), least, &told);
            let p = at(least - 0.01);
            assert_eq!(refused(&p), [housing_line(&p, what, false, &words)], "{told}");
            // 2 less and it would hit.
            let p = at(least - 2.02);
            assert_eq!(refused(&p), [housing_line(&p, what, true, &words)], "{told}");
        }
    }
}

/// A collet that stands out far enough below the housing has it over them
/// however little of the bit sticks out: nothing is asked of the bit for them.
#[test]
fn a_housing_far_over_the_collet_asks_nothing_of_the_bit() {
    for side in SIDES {
        for (what, reaches) in ENDS {
            let clear = reaches + 2.0 - tip(side.0);
            let asks = |below: f64| one(&build(&beside(what, side, 12.0, 60.0, below), "cut", Part::Pocket).unwrap().stick_out).0.unwrap_or(0.0);
            assert_eq!(asks(clear), 0.0, "{} {what}", side.0);
            assert!((asks(clear - 1.5) - 1.5).abs() < 0.011, "{} {what}", side.0);
        }
    }
}

/// How high the housing is, and that it is there, moves nothing at the wall:
/// a hundredth nearer it is the collet that is refused, and that alone is said.
#[test]
fn nearer_the_wall_it_is_the_collet_that_is_said() {
    for side in SIDES {
        for (what, _) in ENDS {
            for long in [60.0, 11.0] {
                let p = beside(what, side, 11.99, long, 2.0);
                assert_eq!(refused(&p), [near("The collet of ", &p.tools[0].name, what, "12")], "{} {what}", side.0);
            }
            let p = beside(what, side, 9.0, 60.0, 40.0);
            assert_eq!(refused(&p), [line("The collet of ", &p.tools[0].name, what, "12")], "{} {what}", side.0);
        }
    }
}

/// At a slant, faced from wall to wall between two chucks: the bar as it lies
/// turned is what the tip is over the axis by. The passes go over the axis, so
/// that the housing is over the highest of the jaws.
#[test]
fn a_facing_at_a_slant_asks_for_the_housing_to_be_over_the_jaws() {
    for degrees in [30.0, 101.5, 247.5, 337.0] {
        let at = |long: f64, housing: f64| {
            let mut p = in_second(turned_bar(vec![to("t", degrees), facing("f", 2.0)]), 10.0);
            p.base.held.bar_mut().unwrap().in_chuck = Some(HELD);
            (p.tools[0].flute_length, p.tools[0].length) = (None, Some(long));
            over_the_bit(&mut p, 3.0, 1.0, housing);
            p.machine.min_grip = Some(10.0);
            p.validate().unwrap();
            p
        };
        let (s, c) = f64::to_radians(degrees).sin_cos();
        let over = (SIZE[1] * s.abs() + SIZE[2] * c.abs()) / 2.0 - 2.0;
        // 2 over the 25 of the jaws, the collet 1 lower.
        let want = 27.0 - 1.0 - over;
        assert!(want > 3.0, "{want}");
        let built = build(&at(60.0, 50.0), "f", Part::Pocket).unwrap();
        let least = one(&built.stick_out).0.unwrap();
        assert!((least - want).abs() < 0.011, "{degrees}: {least} {want}");
        assert_eq!(built.gcode, build(&at(60.0, 50.0), "f", Part::Pocket).unwrap().gcode);
        build(&at(10.0 + least, 50.0), "f", Part::Pocket).unwrap();
        let p = at(9.9 + least, 50.0);
        let why = build(&p, "f", Part::Pocket).unwrap_err();
        assert!(why.len() == 1 && why[0].starts_with(&format!("The housing over {} would pass nearer than the 2 mm kept off the chuck's jaws: the bit must stick out at least ", name(&p))), "{why:?}");
        let t = timeline(&p).unwrap();
        assert!(t.steps[1].errors == why && t.files[0].built.is_none());
        // However wide it is the facing is laid alike.
        let moves = |p: &Project| build(p, "f", Part::Pocket).unwrap().gcode.lines().filter(|line| !line.starts_with('(')).map(String::from).collect::<Vec<_>>();
        assert_eq!(moves(&at(60.0, 50.0)), moves(&at(60.0, 3.0)), "{degrees}");
        assert_eq!(moves(&at(60.0, 50.0)), moves(&at(60.0, 200.0)), "{degrees}");
    }
}
