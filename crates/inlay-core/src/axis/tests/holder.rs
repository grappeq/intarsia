//! The spindle's housing kept off the chuck and the tailstock, where it is
//! over them, through how far the bit sticks out. On `run`'s bar, 60.04 long, 44.03 deep and 16.02 thick, cut at 0 and
//! 180 by a drawn step and at 90 and 270 by one on a part's shapes of that
//! edge. No shape is a rectangle.

use super::no_walls::no_walls;
use super::places::{from_x, name, pocketed, refused, up_to_x, HELD, SIDES};
use super::run::{all_round, by_hand, turned_bar, DRAWN};
use super::*;
use crate::build::{build, preview, Part, Preview};
use crate::sim::ProblemKind;
use crate::stick_out::{settle, Held as Asks, StickOut};
use crate::timeline::timeline;
use crate::turn::tests::edges::SIZE;

/// `outer` moved across to where its straight end lies over the middle of
/// the bar turned to `degrees`: seen 44.03 across at 0 and 180, its middle
/// 22.015 up the page, and 16.02 at 90 and 270, its middle at 8.01, where
/// the ends of `from_x` and `up_to_x`, from 3 to 13, are already.
pub(super) fn over_the_middle(degrees: f64, outer: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    let by = if degrees % 180.0 == 0.0 { 14.0 } else { 0.0 };
    outer.into_iter().map(|[x, y]| [x, y + by]).collect()
}

/// `p` with a bit `length` long of which nothing else is known, gripped by
/// 10 mm. The collet, no wider than the
/// bit, stands 2 out of a housing 20 across.
pub(super) fn bit(mut p: Project, length: f64) -> Project {
    (p.tools[0].flute_length, p.tools[0].length) = (None, Some(length));
    over_the_bit(&mut p, 3.0, 2.0, 20.0);
    p.machine.min_grip = Some(10.0);
    p
}

pub(super) fn one(list: &[StickOut]) -> (Option<f64>, Option<f64>, bool) {
    let [StickOut { least, most, fits, .. }] = list else { panic!("{list:?}") };
    (*least, *most, *fits)
}

/// The step built, simulated and in the list says one range, in its header
/// and before a run, and is the same file twice.
fn says(p: &Project, least: Option<f64>, most: f64, words: &str) {
    let built = build(p, "cut", Part::Pocket).unwrap();
    assert_eq!(one(&built.stick_out), (least, Some(most), true));
    let line = format!("{} must stick out {words} mm.", name(p));
    assert!(built.before.contains(&line), "{:?}", built.before);
    assert!(built.gcode.contains(&format!("\n(T1 stick out {words} mm)\n")), "{}", built.gcode);
    // A pocket 4 deep asks 5 of the bar: less than the two places do.
    let alone = preview(p, "cut", Part::Pocket).unwrap();
    assert_eq!(alone.problems, []);
    if least.is_some() {
        assert_eq!(alone.built.stick_out, built.stick_out);
        assert_eq!(alone.built.gcode, built.gcode);
    }
    let t = timeline(p).unwrap();
    assert!(t.files[0].complete && t.files[0].errors.is_empty() && t.files[0].problems.is_empty(), "{:?} {:?}", t.files[0].errors, t.files[0].problems);
    let file = t.files[0].built.as_ref().unwrap();
    assert_eq!(one(&file.stick_out), one(&alone.built.stick_out));
    assert_eq!(file.gcode, timeline(p).unwrap().files[0].built.as_ref().unwrap().gcode);
}

/// The tip 4 under the top of the bar is 8.01 - 4 = 4.01 over the axis where
/// it lies flat, and 22.015 - 4 = 18.015 where it stands. The tool passes 3
/// mm from the tailstock, and the housing, 10 in radius, reaches over the
/// tailstock's top, 35 over the axis: it must be 37 over it, 2 over the
/// collet, and the bit stick out 35 - 4.01 = 30.99 or 35 - 18.015 = 16.985.
#[test]
fn a_cut_beside_the_tailstock_asks_for_the_housing_to_be_over_it() {
    for (degrees, region) in SIDES {
        let at = |x: f64| bit(pocketed(degrees, region, over_the_middle(degrees, up_to_x(x)), true), 60.0);
        let (least, words) = if degrees % 180.0 == 0.0 { (30.99, "31 to 50") } else { (16.99, "17 to 50") };
        says(&at(SIZE[0] - 3.0), Some(least), 50.0, words);
        // Where the housing does not reach over it nothing is asked: the
        // tool's middle 1.5875 inside the shape, 13 mm off is 14.6.
        says(&at(SIZE[0] - 13.0), None, 50.0, "at most 50");
    }
}

/// The chuck's top is 25 over the axis: 25 - 4.01 = 20.99, 25 - 18.015 =
/// 6.985.
#[test]
fn a_cut_beside_the_chuck_asks_for_the_housing_to_be_over_it() {
    for (degrees, region) in SIDES {
        let at = |x: f64| bit(pocketed(degrees, region, over_the_middle(degrees, from_x(x)), false), 60.0);
        let (least, words) = if degrees % 180.0 == 0.0 { (20.99, "21 to 50") } else { (6.99, "7 to 50") };
        says(&at(HELD + 3.0), Some(least), 50.0, words);
        says(&at(HELD + 13.0), None, 50.0, "at most 50");
    }
}

/// The same with a bit gripped by 10 mm of which too little is left, by the
/// tailstock and by the chuck.
#[test]
fn a_bit_too_short_for_the_housing_to_keep_off_them_gives_no_file() {
    for (degrees, region) in SIDES {
        let flat = degrees % 180.0 == 0.0;
        let tailstock = |length: f64| bit(pocketed(degrees, region, over_the_middle(degrees, up_to_x(SIZE[0] - 3.0)), true), length);
        let chuck = |length: f64| bit(pocketed(degrees, region, over_the_middle(degrees, from_x(HELD + 3.0)), false), length);
        let (length, least) = if flat { (40.0, 31) } else { (26.0, 17) };
        let p = tailstock(length);
        assert_eq!(refused(&p), [format!("The housing over {} would pass nearer than the 2 mm kept off the tailstock: the bit must stick out at least {least} mm, but it is {length} mm long and the collet grips at least 10 mm.", name(&p))]);
        build(&tailstock(length + 1.0), "cut", Part::Pocket).unwrap();
        let (length, least) = if flat { (30.0, 21) } else { (16.0, 7) };
        let p = chuck(length);
        assert_eq!(refused(&p), [format!("The housing over {} would pass nearer than the 2 mm kept off the chuck's jaws: the bit must stick out at least {least} mm, but it is {length} mm long and the collet grips at least 10 mm.", name(&p))]);
        build(&chuck(length + 1.0), "cut", Part::Pocket).unwrap();
    }
}

/// The housing alone asks: 30 in radius from 20 mm up it reaches the tailstock
/// from 25 mm further off than the collet, 5 in radius, does, and asks 32.99
/// less those 20. No wider than the collet it asks nothing.
#[test]
fn the_wider_the_housing_the_further_off_it_asks() {
    let mut p = bit(pocketed(0.0, DRAWN, over_the_middle(0.0, up_to_x(SIZE[0] - 13.0)), true), 60.0);
    over_the_bit(&mut p, 10.0, 20.0, 10.0);
    assert_eq!(one(&build(&p, "cut", Part::Pocket).unwrap().stick_out), (None, Some(50.0), true));
    over_the_bit(&mut p, 10.0, 20.0, 60.0);
    assert_eq!(one(&build(&p, "cut", Part::Pocket).unwrap().stick_out), (Some(12.99), Some(50.0), true));
}

/// What would hit is said, and that it would, by how far the bit can stick
/// out. The housing's underside must be 35 - 4.01 = 30.99 over the tip not to
/// hit the tailstock, and 32.99 to keep 2 off it: 2 over the collet it asks 28.99
/// and 30.99 of the bit, and 20 over it 10.99 and 12.99. The collet is never
/// over the tailstock in a file, and behind the wall is asked the same.
#[test]
fn it_is_said_whether_the_housing_would_hit_or_would_pass_too_near() {
    let at = |beside: f64, [collet, below, housing]: [f64; 3], length: f64| {
        let mut p = bit(pocketed(0.0, DRAWN, over_the_middle(0.0, up_to_x(SIZE[0] - beside)), true), length);
        over_the_bit(&mut p, collet, below, housing);
        let [why] = refused(&p).try_into().unwrap();
        let (said, rest) = why.split_once(": ").unwrap();
        assert!(rest.starts_with("the bit must stick out at least "), "{why}");
        said.replace(&name(&p), "it")
    };
    // 10 of each length is gripped.
    let near = " would pass nearer than the 2 mm kept off the tailstock";
    let (low, high) = ([3.0, 2.0, 20.0], [10.0, 20.0, 60.0]);
    assert_eq!(at(3.0, low, 38.0), "The housing over it would hit the tailstock");
    assert_eq!(at(3.0, low, 39.5), format!("The housing over it{near}"));
    // Out of the collet's reach, 5 in radius, and in the housing's, 30.
    assert_eq!(at(13.0, high, 20.0), "The housing over it would hit the tailstock");
    assert_eq!(at(13.0, high, 22.0), format!("The housing over it{near}"));
    // Both reach it, and the collet is what asks the most.
    let _open = no_walls();
    let both = [20.0, 20.0, 60.0];
    assert_eq!(at(3.0, both, 20.0), "The collet of it would hit the tailstock");
    assert_eq!(at(3.0, both, 41.5), format!("The collet of it{near}"));
}

/// What the simulation asks of the bar is held beside what the tailstock
/// asks: the most of the two, whichever way round, however often it is taken
/// in.
#[test]
fn the_simulations_least_never_lowers_what_the_tailstock_asks() {
    let p = bit(pocketed(0.0, DRAWN, over_the_middle(0.0, up_to_x(SIZE[0] - 3.0)), true), 60.0);
    let mut built = build(&p, "cut", Part::Pocket).unwrap();
    let as_built = built.clone();
    let asks = |least: f64| [Asks { tool: p.tools[0].clone(), least, line: 40 }];
    for (found, least) in [(vec![], 30.99), (asks(5.0).to_vec(), 30.99), (asks(41.0).to_vec(), 41.0), (asks(30.0).to_vec(), 30.99)] {
        assert_eq!(settle(&mut built, &found), []);
        assert_eq!(one(&built.stick_out), (Some(least), Some(50.0), true));
    }
    assert_eq!(built, as_built);
    // Past what the bit has, it is the bar that asks it.
    let [problem] = settle(&mut built, &asks(51.0)).try_into().unwrap();
    assert_eq!((problem.kind, problem.line), (ProblemKind::StickOut, 40));
    assert_eq!(problem.message, format!("{} must stick out 51 mm to keep the collet and the housing off the bar, but it is 60 mm long and the collet grips at least 10 mm.", name(&p)));
    // And the other bound of it still falls to the tailstock.
    assert_eq!(settle(&mut built, &asks(5.0)), []);
    assert_eq!(built, as_built);
}

/// The one file of a list asks the most any of its steps asks alone: each
/// side with its own places, the ways between them too.
#[test]
fn a_joined_file_asks_the_most_of_its_steps() {
    let mut p = turned_bar(all_round());
    p.base.held = Held::Axis(Bar { far_end: Some(SetUpOn::Tailstock), ..Bar::default() });
    let p = bit(super::was::holding(p, 3.0), 60.0);
    let alone: Vec<Preview> = ["top", "back", "under", "front"].map(|id| preview(&p, id, Part::Pocket).unwrap()).into();
    let leasts: Vec<f64> = alone.iter().map(|a| one(&a.built.stick_out).0.unwrap()).collect();
    let most = leasts.iter().copied().fold(0.0, f64::max);
    // Not all of them the material's alone, a mm over each depth.
    assert!(leasts.iter().zip([5.0, 10.0, 7.0, 14.0]).any(|(least, of_the_bar)| *least > of_the_bar + 1.0), "{leasts:?}");
    let t = timeline(&p).unwrap();
    assert!(t.files[0].problems.is_empty() && t.files[0].errors.is_empty());
    assert_eq!(one(&t.files[0].built.as_ref().unwrap().stick_out), (Some(most), Some(50.0), true));
}

/// On the bed nothing of the axis is read or asked, whatever the machine
/// says of it.
#[test]
fn on_the_bed_the_axis_bounds_nothing() {
    let mut p = by_hand(&bit(turned_bar(all_round()), 60.0));
    let without = build(&p, "back", Part::Pocket).unwrap();
    assert!(without.on_axis.is_none());
    assert_eq!(one(&without.stick_out), (None, Some(50.0), true));
    p.machine.axis = None;
    let bare = build(&p, "back", Part::Pocket).unwrap();
    assert_eq!((bare.stick_out, bare.gcode), (without.stick_out, without.gcode));
}
