//! The chuck and the holder at a slant, through the build and the list: what
//! a facing there cuts of the bar in the jaws, how near the chuck it passes,
//! and how far its bit must stick out over the bar as it stands turned. The
//! bar is 60.04 long, 44.03 deep and 16.02 thick: turned to 30 degrees its
//! highest corner is (44.03 sin 30 + 16.02 cos 30) / 2 = 17.944 over the axis,
//! where the face first up lies 8.01 over it.

use super::no_walls::{no_walls, with_walls};
use super::run::turned_bar;
use super::slant::facing;
use super::*;
use crate::build::{build, preview, Part};
use crate::timeline::{export, timeline, Cache, Timeline};

/// The bar with `held` of it in a chuck `chuck` across, 2 mm kept off it.
fn in_a_chuck(steps: Vec<Step>, held: f64, chuck: f64) -> Project {
    let mut p = turned_bar(steps);
    p.base.held = Held::Axis(Bar { in_chuck: Some(held), ..Bar::default() });
    let axis = p.machine.axis.as_mut().unwrap();
    (axis.chuck_diameter, axis.clearance) = (Some(chuck), Some(2.0));
    p.validate().unwrap();
    p
}

/// Turned to `degrees` and faced 2 deep: 15.944 over the axis at 30.
fn faced(degrees: f64, held: f64, chuck: f64) -> Project {
    in_a_chuck(vec![to("t", degrees), facing("f", 2.0)], held, chuck)
}

/// What the facing says instead of a file, built alone, shown and in the
/// list, whose stock it leaves as it was.
fn refused(p: &Project) -> String {
    // With the wall standing it is laid clear of all of it.
    with_walls(|| build(p, "f", Part::Pocket).unwrap());
    let why = build(p, "f", Part::Pocket).unwrap_err();
    assert_eq!(preview(p, "f", Part::Pocket).unwrap_err(), why);
    let t = timeline(p).unwrap();
    assert_eq!(t.steps[1].errors, why);
    assert!(t.steps[1].segments.is_empty() && !t.files[0].complete && t.files[0].built.is_none());
    assert!(t.snapshots[1].heights == t.snapshots[2].heights);
    assert!(export(p, &["f".to_string()], &mut Cache::default()).is_err());
    let [why] = why.try_into().unwrap();
    why
}

/// Laid with no wall a facing at a slant reaches over all of the bar, the
/// stretch in the jaws too: it passes well over the small chuck and is refused for the bar.
#[test]
fn a_facing_at_a_slant_that_reaches_the_stretch_in_the_jaws_gives_no_file() {
    let _open = no_walls();
    for degrees in [30.0, 101.5, 210.0, 337.5] {
        for held in [12.0, 0.7] {
            let p = faced(degrees, held, 4.0);
            assert_eq!(refused(&p), format!("\"{}\" would cut the {held} mm of the bar that the chuck's jaws hold, and no step may cut there.", p.tools[0].name), "{degrees}");
        }
    }
}

/// None of the bar in the jaws, a facing laid with no wall passes over the chuck by 15.944
/// less its radius: too near, into it, and as far off as is kept. Off the face
/// as it first lay the last would be in it too.
#[test]
fn a_facing_at_a_slant_is_kept_off_the_chuck() {
    let _open = no_walls();
    let at = |chuck: f64| faced(30.0, 0.0, chuck);
    let name = |p: &Project| format!("\"{}\"", p.tools[0].name);
    let p = at(30.0);
    assert_eq!(refused(&p), format!("{} passes 0.9 mm from the chuck's jaws, and 2 mm are kept off them.", name(&p)));
    let p = at(32.0);
    assert_eq!(refused(&p), format!("{} would hit the chuck's jaws: 2 mm are kept off them.", name(&p)));
    assert!(refused(&at(27.96)).contains("passes 1.9 mm from the chuck's jaws"));
    let p = at(27.88);
    let files = || {
        let t = timeline(&p).unwrap();
        assert!(t.files[0].complete && t.steps[1].errors.is_empty() && t.steps[1].problems.is_empty(), "{:?}", t.steps[1].errors);
        t.files[0].built.as_ref().unwrap().gcode.clone()
    };
    assert_eq!(files(), files());
}

/// The bar on a chuck out of the way, cut a facing to a pass by a bit `length`
/// long gripped by 10 in a holder 20 across.
fn in_a_holder(steps: Vec<Step>, length: f64) -> Project {
    let mut p = in_a_chuck(steps, 0.0, 1.0);
    p.machine.axis.as_mut().unwrap().clearance = Some(0.5);
    (p.tools[0].flute_length, p.tools[0].length) = (None, Some(length));
    p.tools[0].cutting.iter_mut().for_each(|row| row.stepdown = 20.0);
    over_the_bit(&mut p, 20.0, 20.0, 20.0);
    p.machine.min_grip = Some(10.0);
    p.validate().unwrap();
    p
}

/// The least the one bit of the one file must stick out.
fn least(t: &Timeline) -> f64 {
    for went in &t.steps {
        assert!(went.errors.is_empty() && went.problems.is_empty(), "{:?} {:?}", went.errors, went.problems);
    }
    assert!(t.files.len() == 1 && t.files[0].complete);
    let [one] = t.files[0].built.as_ref().unwrap().stick_out.as_slice() else { panic!() };
    assert!(one.fits);
    one.least.unwrap()
}

/// Faced 8 deep in one pass at 30, the collet goes beside the corner that is
/// up, 8 over the tip, and is kept 1 off it. A bit with 8 to give is not long
/// enough for that.
#[test]
fn a_bit_too_short_for_a_facing_at_a_slant_is_said_on_the_step() {
    let fresh = |length: f64| in_a_holder(vec![to("t30", 30.0), facing("f", 8.0)], length);
    let asked = least(&timeline(&fresh(40.0)).unwrap());
    assert!((8.94..=9.0 + 1e-3).contains(&asked), "{asked}");
    let p = fresh(18.0);
    let t = timeline(&p).unwrap();
    let said: Vec<&String> = t.steps[1].problems.iter().map(|problem| &problem.message).collect();
    assert_eq!(said, [&format!("\"{}\" must stick out 9 mm to keep the collet off the bar, but it is 18 mm long and the collet grips at least 10 mm.", p.tools[0].name)]);
    assert!(!t.files[0].problems.is_empty() || !t.files[0].complete);
}

/// With the face first up taken 4 down before that turn the corner is
/// 4 cos 30 = 3.464 lower, and the bit is asked that much less than 9, up to
/// two cells: it is the bar as it stands turned that is read, neither the box
/// round it nor the bar as it first lay. Read with no wall: beside one the bar
/// is left as high as it was, under the collet, which is asked to stand over
/// that however the rest was lowered.
#[test]
fn a_facing_at_a_slant_keeps_the_holder_off_the_bar_as_it_stands_turned() {
    let _open = no_walls();
    let lowered = |length: f64| in_a_holder(vec![facing("top", 4.0), to("t30", 30.0), facing("f", 8.0)], length);
    let t = timeline(&lowered(40.0)).unwrap();
    let (asked, want) = (least(&t), 9.0 - 4.0 * 30f64.to_radians().cos());
    assert!(asked >= want - 1e-3 && asked <= want + 2.0 * t.simulated_cell, "{asked} against {want}");
    let beside = with_walls(|| least(&timeline(&lowered(40.0)).unwrap()));
    assert!((8.94..=9.0 + 1e-3).contains(&beside), "{beside}");
    // A bit with 8 to give is long enough here.
    least(&timeline(&lowered(18.0)).unwrap());
}

/// With Z fully down the holder is 180 - 130 = 50 over the axis, and the tip
/// 15.944 over it: 34.06 of the bit, not the 43.99 of a cut 2 below the face
/// as it first lay.
#[test]
fn how_far_down_a_facing_at_a_slant_reaches_is_reckoned_from_the_bar_as_it_stands() {
    let mut p = in_a_holder(vec![to("t30", 30.0), facing("f", 2.0)], 60.0);
    p.machine.axis.as_mut().unwrap().axis_below_top = Some(180.0);
    p.machine.travel_z = 130.0;
    let asked = least(&timeline(&p).unwrap());
    assert!((asked - 34.06).abs() < 0.011, "{asked}");
    // A bit too short to reach it gives no file.
    p.tools[0].length = Some(44.0);
    let t = timeline(&p).unwrap();
    let why = build(&p, "f", Part::Pocket).unwrap_err();
    assert!(why[0].contains("to reach 2 mm below the top of the bar: at the bottom of the Carvera Air's Z travel it must stick out 34.1 mm, but it is 44 mm long"), "{why:?}");
    assert!(t.steps[1].errors == why && t.files[0].built.is_none());
}
