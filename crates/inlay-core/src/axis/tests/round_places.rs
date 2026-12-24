//! A round bar beside the chuck and the tailstock: what comes too near them
//! is refused as on a rectangular one, and what a bit must stick out is
//! reckoned from the axis. The bar is 40 across unless said, its crown 20
//! over the axis, and 60 long, 12 of it in the chuck.

use super::holder::{bit, one};
use super::no_walls::{no_walls, with_walls};
use super::places::{from_x, is_built, name, pocketed, up_to_x, HELD};
use super::round::round_bar;
use super::run::{BACK, FRONT};
use super::*;
use crate::build::{build, Part};
use crate::timeline::timeline;

/// Turned to `degrees`, `outer` pocketed `depth` deep.
fn round(across: f64, degrees: f64, depth: f64, outer: Vec<[f64; 2]>, tailstock: bool) -> Project {
    let mut p = round_bar(across, vec![outer], vec![to("t", degrees), pocket("cut", 0, depth)]);
    p.base.held = Held::Axis(Bar { shape: BarShape::Round, in_chuck: Some(HELD), tailstock, in_far_chuck: None, slanted: None });
    p.validate().unwrap();
    p
}

/// `outer`, drawn from 3 to 13 up the page, over the middle of a bar.
fn middle(across: f64, outer: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    outer.into_iter().map(|[x, y]| [x, y + across / 2.0 - 8.0]).collect()
}

/// A bar 44.03 across turned to an edge of the part, one of its shapes
/// pocketed there.
fn on_an_edge(degrees: f64, region: u32, outer: Vec<[f64; 2]>, tailstock: bool) -> Project {
    let mut p = pocketed(degrees, region, outer, tailstock);
    p.base.held = Held::Axis(Bar { shape: BarShape::Round, in_chuck: Some(HELD), tailstock, in_far_chuck: None, slanted: None });
    p.base.thickness = p.design.as_ref().unwrap().height;
    p.validate().unwrap();
    p
}

/// The bar at each quarter with `outer` pocketed 4 deep, and its length.
fn all(outer: impl Fn(f64) -> Vec<[f64; 2]>, tailstock: bool) -> Vec<Project> {
    vec![
        round(40.0, 0.0, 4.0, middle(40.0, outer(60.0)), tailstock),
        round(40.0, 180.0, 4.0, middle(40.0, outer(60.0)), tailstock),
        on_an_edge(90.0, BACK, outer(60.04), tailstock),
        on_an_edge(270.0, FRONT, outer(60.04), tailstock),
    ]
}

fn is_refused(p: &Project, want: &str) {
    // Nor does the wall let through what they refused.
    with_walls(|| assert!(build(p, "cut", Part::Pocket).is_err()));
    let why = [format!("{} {want}", name(p))];
    assert_eq!(build(p, "cut", Part::Pocket).unwrap_err(), why);
    let t = timeline(p).unwrap();
    assert!(t.steps[1].errors == why && t.files[0].built.is_none(), "{:?}", t.steps[1].errors);
}

#[test]
fn a_pocket_beside_the_chuck_is_held_to_what_is_kept() {
    let _open = no_walls();
    let at = |past: f64| all(|_| from_x(HELD + past), false);
    at(-3.0).iter().for_each(|p| is_refused(p, "would hit the chuck's jaws: 2 mm are kept off them."));
    at(0.8).iter().for_each(|p| is_refused(p, "passes 0.8 mm from the chuck's jaws, and 2 mm are kept off them."));
    at(2.0).iter().chain(&at(3.0)).for_each(is_built);
}

#[test]
fn a_pocket_beside_the_tailstock_is_held_to_what_is_kept() {
    let _open = no_walls();
    let at = |short: f64| all(|long| up_to_x(long - short), true);
    at(0.0).iter().for_each(|p| is_refused(p, "would hit the tailstock: 2 mm are kept off it."));
    at(0.8).iter().for_each(|p| is_refused(p, "passes 0.8 mm from the tailstock, and 2 mm are kept off it."));
    at(2.0).iter().chain(&at(3.0)).for_each(is_built);
}

/// A bar 80 across, its crown 40 over the axis: 2 deep is 13 over the jaws.
#[test]
fn a_cut_into_the_stretch_of_a_round_bar_in_the_jaws_is_refused() {
    let _open = no_walls();
    for degrees in [0.0, 180.0] {
        let at = |x: f64| round(80.0, degrees, 2.0, middle(80.0, from_x(x)), false);
        is_refused(&at(HELD - 1.0), "would cut the 12 mm of the bar that the chuck's jaws hold, and no step may cut there.");
        is_built(&at(HELD));
    }
}

fn least(p: Project) -> Option<f64> {
    let built = build(&bit(p, 60.0, 120.0), "cut", Part::Pocket).unwrap();
    let (least, most, fits) = one(&built.stick_out);
    assert_eq!((most, fits), (Some(50.0), true));
    least
}

/// The tip 4 below the crown is 20 - 4 = 16 over the axis. The housing, 10
/// in radius and 2 over the collet, reaches over the tailstock 3 mm off and
/// must be 35 + 2 over the axis: 37 - 16 - 2 = 19. Beside the chuck, 25 + 2:
/// 27 - 16 - 2 = 9.
#[test]
fn the_least_stick_out_beside_a_place_is_from_the_axis() {
    for degrees in [0.0, 180.0] {
        assert_eq!(least(round(40.0, degrees, 4.0, middle(40.0, up_to_x(57.0)), true)), Some(19.0));
        assert_eq!(least(round(40.0, degrees, 4.0, middle(40.0, from_x(HELD + 3.0)), false)), Some(9.0));
        // Out of the housing's reach nothing is asked.
        assert_eq!(least(round(40.0, degrees, 4.0, middle(40.0, up_to_x(47.0)), true)), Some(0.0));
    }
}

/// Off the middle the round of the tailstock is lower. The tool's middle is
/// 32.4125 + 1.5875 up the page at its nearest, 14 off the middle, and at 57
/// - 1.5875 along, 4.5875 before the tailstock. The rim of the housing, 10 in
/// radius, is over the tailstock's end sqrt(10^2 - 4.5875^2) = 8.886 nearer
/// the middle, 5.114 off it: sqrt(37^2 - 5.114^2) = 36.645 over the axis. The
/// tip, 8 below the crown, is 12 over it and the collet 2 under the housing:
/// 22.645, and the rim just short of the end asks 0.004 more. Up to 22.65.
#[test]
fn the_least_stick_out_off_the_middle_is_less() {
    let outer = vec![[43.0, 32.4125], [57.0, 32.4125], [57.0, 38.0], [45.0, 37.0]];
    assert_eq!(least(round(40.0, 0.0, 8.0, outer, true)), Some(22.65));
}

/// The reach is from the axis: with the holder 180 over it with Z fully up
/// and 130 of travel, it is 50 over it at its lowest, and a tip 16 over it
/// asks 34. Lifted 5 over the chuck, 30 over the axis, 150 is left. A bar 60
/// across: 30 - 4 = 26 asks 24, and lifted 5 over the bar, 35, 145 is left.
#[test]
fn the_reach_of_a_round_bar_is_reckoned_from_the_axis() {
    for (across, asked) in [(40.0, (34.0, 150.0)), (60.0, (24.0, 145.0))] {
        let mut p = round(across, 0.0, 4.0, middle(across, from_x(HELD + 20.0)), false);
        (p.tools[0].flute_length, p.tools[0].length) = (None, None);
        p.machine.travel_z = 130.0;
        p.machine.holder_above_bed = Some(900.0);
        p.machine.axis.as_mut().unwrap().axis_below_top = Some(180.0);
        assert_eq!(one(&build(&p, "cut", Part::Pocket).unwrap().stick_out), (Some(asked.0), Some(asked.1), true), "{across}");
    }
}
