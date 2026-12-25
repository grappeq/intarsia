//! The spindle's housing over the stepped jaws, on `run`'s bar cut 4 deep: from
//! 2 mm before each stretch along the bar it is to be 2 mm above it. The
//! collet is 2 under the housing, so that a bit is to stick out what the
//! stretch's circle is over its tip.

use super::holder::one;
use super::jaws_scene::{beside, corner, jaw, jawed, tip, End, GRIPPED};
use super::places::{name, refused, SIDES};
use super::run::{all_round, turned_bar};
use super::second_chuck::in_second;
use super::slant::facing;
use super::*;
use crate::build::{build, preview, Part};
use crate::gcode::Segment;
use crate::stick_out::{OnAxis, Side};
use crate::timeline::timeline;
use crate::toolpath::ProgramTool;
use crate::turn::tests::edges::SIZE;

/// Where each stretch begins from the tips back, the chuck's body last, and
/// how far past the gripped side it reaches.
const TIP: [(f64, f64); 3] = [(0.0, 6.0), (8.0, 13.0), (15.0, 22.0)];

fn up(value: f64) -> f64 {
    (value * 100.0 - 1e-6).ceil() / 100.0
}

/// The step is given with a bit that can stick out no more than `least`, which
/// is what its file says it must, or nothing where that is 0, and the same file
/// twice.
fn given(p: &Project, least: f64, what: &str) {
    let built = build(p, "cut", Part::Pocket).unwrap_or_else(|why| panic!("{what}: {why:?}"));
    assert_eq!(one(&built.stick_out).0, (least > 0.0).then_some(least), "{what}");
    assert_eq!(built.gcode, build(p, "cut", Part::Pocket).unwrap().gcode, "{what}");
}

/// Off each limit along the bar the housing asks what the stretch before it
/// does, and a tenth nearer what that stretch does: with a bit that long the
/// step is given, and with one a tenth shorter refused.
fn at_each_stretch(end: End, on: HeldOn, stretches: &[(f64, f64)]) {
    for side in SIDES {
        let mut before = 0.0;
        for &(from, past) in stretches {
            let what = format!("{end:?} {on:?} {side:?} {from}");
            let limit = end.reach() + 2.0 - from;
            given(&beside(end, side, limit, 80.0, on), before, &what);
            let least = up(corner(GRIPPED, past) - tip(side.0));
            given(&beside(end, side, limit - 0.1, 80.0, on), least, &what);
            given(&beside(end, side, limit - 0.1, least, on), least, &what);
            let p = beside(end, side, limit - 0.1, least - 0.1, on);
            let [why] = refused(&p).try_into().unwrap();
            let words = said((least * 10.0 - 1e-6).ceil() / 10.0);
            assert!(why.starts_with(&format!("The housing over {} would pass nearer than the 2 mm kept off {}: the bit must stick out at least {words} mm, ", name(&p), end.words())), "{what}: {why}");
            before = least;
        }
    }
}

#[test]
fn the_usual_way_in_each_step_is_asked_as_the_first_chucks_housing_comes_over_it() {
    at_each_stretch(End::First, HeldOn::Tip, &TIP);
}

#[test]
fn the_usual_way_in_each_step_is_asked_as_the_second_chucks_housing_comes_over_it() {
    at_each_stretch(End::Second, HeldOn::Tip, &TIP);
}

#[test]
fn reversed_the_jaws_are_one_circle_from_the_tips() {
    for end in End::BOTH {
        at_each_stretch(end, HeldOn::Inner, &[(0.0, 13.0)]);
        at_each_stretch(end, HeldOn::Outer, &[(0.0, 6.0)]);
    }
}

/// Behind the chuck's face all is as tall as the tallest of the jaws and the
/// chuck's body, whose width is the default where none is typed: 25 here, less
/// than any of the jaws. A second chuck's body is its own.
#[test]
fn behind_the_jaws_the_chucks_body_counts_where_it_is_taller() {
    for end in End::BOTH {
        for on in [HeldOn::Tip, HeldOn::Inner] {
            let side = SIDES[1];
            let (jaws, limit) = (corner(GRIPPED, if on == HeldOn::Tip { 22.0 } else { 13.0 }), end.reach() + 2.0 - 20.0);
            let at = |off: f64, body: Option<f64>| {
                let mut p = beside(end, side, off, 80.0, on);
                let axis = p.machine.axis.as_mut().unwrap();
                if end == End::First { axis.chuck_diameter = body } else { axis.far_chuck_diameter = body };
                one(&build(&p, "cut", Part::Pocket).unwrap().stick_out).0.unwrap_or(0.0)
            };
            let (of_jaws, of_body) = (up(jaws - tip(side.0)), up(60.0 - tip(side.0)));
            for body in [None, Some(3.0), Some(2.0 * jaws - 0.02)] {
                assert_eq!(at(limit - 0.1, body), of_jaws, "{end:?} {on:?} {body:?}");
            }
            assert_eq!(at(limit, Some(120.0)), of_jaws, "{end:?} {on:?}");
            assert_eq!(at(limit - 0.1, Some(120.0)), of_body, "{end:?} {on:?}");
            // Without end: over all of the jaws and far behind them.
            assert_eq!(at(4.0, Some(120.0)), of_body, "{end:?} {on:?}");
        }
    }
}

/// The jaws stand by the larger side of a rectangular bar whichever is up: with
/// the lower side up the tip is 14.005 lower, and the bit sticks out as much
/// more.
#[test]
fn a_rectangular_bars_low_side_asks_for_more() {
    for end in End::BOTH {
        let at = |side| one(&build(&beside(end, side, 20.0, 80.0, HeldOn::Tip), "cut", Part::Pocket).unwrap().stick_out).0.unwrap();
        assert!((at(SIDES[0]) - at(SIDES[1]) - (SIZE[1] - SIZE[2]) / 2.0).abs() < 0.011, "{end:?}");
    }
}

/// Nearer than what is kept it would pass, and lower than the jaws hit.
#[test]
fn a_housing_lower_than_the_jaws_is_said_to_hit_them() {
    for end in End::BOTH {
        for side in SIDES {
            let needs = up(corner(GRIPPED, 6.0) - tip(side.0));
            let line = |short: f64| {
                // Over the first step alone, which is 8 long.
                let p = beside(end, side, end.reach() - 3.0, needs - short, HeldOn::Tip);
                let [why] = refused(&p).try_into().unwrap();
                why.replace(&name(&p), "T")
            };
            assert!(line(1.9).starts_with(&format!("The housing over T would pass nearer than the 2 mm kept off {}: ", end.words())), "{}", line(1.9));
            assert!(line(2.1).starts_with(&format!("The housing over T would hit {}: ", end.words())), "{}", line(2.1));
        }
    }
}

/// Between two chucks the one that asks for more is what counts: a cut nearer
/// the first asks its third step there and the second's first alone. The 40 of
/// the right side reach the second chuck from 21.9 off the first.
#[test]
fn over_both_chucks_at_once_the_larger_need_counts() {
    let side = SIDES[2];
    let at = |off: f64, housing: [f64; 2]| {
        let mut p = in_second(beside(End::First, side, off, 80.0, HeldOn::Tip), 0.0);
        (p.machine.spindle_left, p.machine.spindle_right) = (Some(housing[0]), Some(housing[1]));
        one(&build(&p, "cut", Part::Pocket).unwrap().stick_out).0.unwrap_or(0.0)
    };
    let needs = |past: f64| up(corner(GRIPPED, past) - tip(side.0));
    // The cut's bit goes from 21.9 to 21.9 + 9 - 3.175 off the first chuck,
    // which is 32.3 and more off the second.
    assert_eq!(at(21.9, [30.0, 5.0]), needs(13.0));
    assert_eq!(at(21.9, [30.0, 28.0]), needs(13.0));
    assert_eq!(at(21.9, [5.0, 40.0]), needs(13.0));
    assert_eq!(at(21.9, [5.0, 32.0]), needs(6.0));
    assert_eq!(at(21.9, [30.0, 60.0]), needs(22.0));
    assert_eq!(at(21.9, [45.0, 32.0]), needs(22.0));
    assert_eq!(at(21.9, [5.0, 5.0]), 0.0);
}

/// A bar faced at a slant is cut from wall to wall, and the housing is over the
/// whole of both chucks: how the jaws stand does not turn with the bar.
#[test]
fn at_a_slant_the_jaws_stand_as_they_do_at_every_angle() {
    for degrees in [30.0, 101.5, 247.5] {
        let mut p = in_second(turned_bar(vec![to("t", degrees), facing("f", 2.0)]), 0.0);
        p.base.held.bar_mut().unwrap().in_chuck = Some(0.0);
        (p.tools[0].flute_length, p.tools[0].length) = (None, Some(90.0));
        over_the_bit(&mut p, 3.0, 2.0, 3.0);
        (p.machine.spindle_left, p.machine.spindle_right) = (Some(30.0), Some(1.5));
        let p = jawed(p, HeldOn::Tip);
        p.validate().unwrap();
        let built = build(&p, "f", Part::Pocket).unwrap();
        assert_eq!(built.gcode, build(&p, "f", Part::Pocket).unwrap().gcode);
        let (s, c) = f64::to_radians(degrees).sin_cos();
        let floor = (SIZE[1] * s.abs() + SIZE[2] * c.abs()) / 2.0 - 2.0;
        let least = one(&built.stick_out).0.unwrap();
        assert!((least - (corner(GRIPPED, 22.0) - floor)).abs() < 0.011, "{degrees}: {least}");
    }
}

/// The list on all four sides in one file asks what its lowest cut under the
/// jaws does, the same as shown and exported, and twice the same.
#[test]
fn one_file_of_all_sides_asks_the_most_of_them() {
    let mut p = turned_bar(all_round());
    (p.tools[0].flute_length, p.tools[0].length) = (None, Some(90.0));
    over_the_bit(&mut p, 3.0, 2.0, 3.0);
    (p.machine.spindle_left, p.machine.spindle_right) = (Some(30.0), Some(40.0));
    let p = jawed(p, HeldOn::Tip);
    p.validate().unwrap();
    let file = || {
        let t = timeline(&p).unwrap();
        assert!(t.files[0].complete && t.files[0].errors.is_empty() && t.files[0].problems.is_empty(), "{:?} {:?}", t.files[0].errors, t.files[0].problems);
        t.files[0].built.clone().unwrap()
    };
    let alone = ["top", "back", "under", "front"].map(|id| one(&preview(&p, id, Part::Pocket).unwrap().built.stick_out).0.unwrap());
    assert_eq!(one(&file().stick_out).0.unwrap(), alone.into_iter().fold(0.0, f64::max));
    assert_eq!(file().gcode, file().gcode);
}

fn moved(from: [f64; 3], to: [f64; 3], rapid: bool) -> Segment {
    Segment { from, to, rapid, feed: 0.0, tool: 1, rpm: 0, line: 7, turns: None }
}

/// A rapid is asked what a cut along the same way is.
#[test]
fn a_rapid_is_asked_as_a_cut_is() {
    for end in End::BOTH {
        let p = beside(end, SIDES[0], 20.0, 80.0, HeldOn::Tip);
        let places = Places::of(&p, SIZE).unwrap().unwrap();
        let tools = [ProgramTool { number: 1, tool: p.tools[0].clone() }];
        let asked = |from: [f64; 3], to: [f64; 3], rapid: bool| {
            let mut on_axis = OnAxis::of(&places);
            on_axis.keep_off(&places, &[moved(from, to, rapid)], &tools, &p.machine).unwrap();
            on_axis
        };
        let x = |off: f64| if end == End::First { off } else { SIZE[0] - off };
        let (from, to) = ([x(30.0), 3.0, 9.0], [x(9.5), 31.0, 2.5]);
        assert_eq!(asked(from, to, true), asked(from, to, false));
        assert_ne!(asked(from, to, true), OnAxis::of(&places));
    }
}

struct Chance(u64);

impl Chance {
    fn next(&mut self, low: f64, high: f64) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        low + (high - low) * ((self.0 >> 33) as f64 / (1u64 << 31) as f64)
    }
}

/// Held to the rule itself, asked at a thousand places of each of many moves,
/// slanted ones and moves along the bar, across it and straight down, on jaws
/// of two to four steps.
#[test]
fn what_a_move_asks_is_the_most_any_place_of_it_does() {
    let mut chance = Chance(5);
    let mut asked = 0;
    for round in 0..4000 {
        let count = 2 + round % 3;
        let mut out = 30.0;
        let list: Vec<JawStep> = (0..count)
            .map(|_| {
                out -= chance.next(1.0, 7.0);
                JawStep { wide: chance.next(3.0, 12.0), out }
            })
            .collect();
        let jaws = Jaws::new(&list, chance.next(4.0, 16.0)).unwrap();
        let on = jaws.faces().nth(round % count).unwrap();
        let set = Set::of(&jaws, on, chance.next(4.0, 30.0)).unwrap();
        let side = if round % 2 == 0 { Side::Left } else { Side::Right };
        let (tips, axis, body) = (chance.next(-20.0, 60.0), chance.next(-30.0, 0.0), chance.next(5.0, 60.0));
        let (reach, high, keep) = (chance.next(4.0, 60.0), chance.next(1.0, 20.0), chance.next(0.5, 4.0));
        let over = HousingOver::new(&set, side, tips, axis, body, Some((reach, high)));
        let mut point = || {
            let off = chance.next(-5.0, 70.0);
            [if side == Side::Left { tips + off } else { tips - off }, chance.next(-40.0, 40.0), axis + chance.next(-5.0, 40.0)]
        };
        let (from, mut to) = (point(), point());
        match round % 5 {
            0 => to = [from[0], from[1], to[2]],
            1 => to[2] = from[2],
            _ => {}
        }
        let mut circles: Vec<(f64, f64)> = set.stretches().iter().map(|s| (s.from, s.radius)).collect();
        circles.push((list[0].out, body.max(set.furthest())));
        let mut want: f64 = 0.0;
        for k in 0..=1000 {
            let at = |axis: usize| from[axis] + (to[axis] - from[axis]) * f64::from(k) / 1000.0;
            let off = if side == Side::Left { at(0) - tips } else { tips - at(0) };
            for (begins, radius) in &circles {
                if off - reach + begins < keep - 0.001 {
                    want = want.max(radius + keep - high - (at(2) - axis));
                }
            }
        }
        let got = over.least_out(keep, from, to, 0.0).unwrap_or(0.0);
        // Between two of the places the tip moves no more than this.
        let step = (to[2] - from[2]).abs() / 1000.0;
        assert!(got >= want - 1e-9 && got <= want + step + 1e-9, "{round}: {got} {want}");
        asked += usize::from(want > 0.0);
        // Only what is more than is known already is said.
        assert_eq!(over.least_out(keep, from, to, got), None);
    }
    assert!(asked > 1500, "{asked}");
}

/// A side of the housing no wider than the collet is none, and asks nothing.
#[test]
fn a_side_no_wider_than_the_collet_is_none_over_the_jaws() {
    let set = Set::of(&jaw(), HeldOn::Tip, 12.0).unwrap();
    let over = HousingOver::new(&set, Side::Left, 0.0, 0.0, 25.0, None);
    assert_eq!(over.least_out(2.0, [3.0, 0.0, 0.0], [9.0, 0.0, 0.0], 0.0), None);
    let mut p = beside(End::First, SIDES[0], 20.0, 80.0, HeldOn::Tip);
    p.machine.spindle_left = Some(1.5);
    assert_eq!(one(&build(&p, "cut", Part::Pocket).unwrap().stick_out).0, None);
}
