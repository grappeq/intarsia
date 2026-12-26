//! What refuses parting off.

use super::turning_tasks::{part_off, scene, to, Far, Scene, LOW, PART_OFF_NOT_BUILT};
use super::*;
use crate::axis::BarShape;
use crate::build::NOTHING_HOLDS;
use crate::lathe::tests::shapes::{about_the_axis, turned};

#[test]
fn right_through_needs_something_to_hold_the_part() {
    let part = turned(&[[0.0, 6.0], [20.0, 5.0], [40.0, 6.0]], 36);
    let why = |far: Far, neck: f64, degrees: f64| Scene::bar(BarShape::Round, far).with(&part, LOW, [0.0; 2]).steps(vec![to("t", degrees), part_off("x", |task| task.neck = neck)]).why("x");
    for degrees in [0.0, 143.0] {
        assert_eq!(why(Far::Free, 0.0, degrees), [NOTHING_HOLDS]);
        assert_eq!(why(Far::Free, 2.0, degrees), [PART_OFF_NOT_BUILT]);
        assert_eq!(why(Far::Tailstock, 0.0, degrees), [PART_OFF_NOT_BUILT]);
        assert_eq!(why(Far::Chuck(8.0), 0.0, degrees), [PART_OFF_NOT_BUILT]);
    }
}

/// The slot lies in the waste at the part's low end and is a mill and a quarter
/// wide: that much further from the jaws than a profile's stretch has to begin.
#[test]
fn the_slot_keeps_off_the_jaws() {
    let part = about_the_axis(&turned(&[[0.0, 6.0], [40.0, 4.0]], 40), 8.1);
    let missing = |low: f64, step: Step| {
        let why = Scene::bar(BarShape::Rectangular, Far::Free).with(&part, low, [0.0; 2]).steps(vec![step]).why("x").join(" ");
        why.split(" mm too near the chuck's jaws").next().filter(|said| *said != why).map(|said| said.rsplit(' ').next().unwrap().parse::<f64>().unwrap())
    };
    let slot = missing(10.0, part_off("x", |_| ())).unwrap();
    let stretch = missing(10.0, super::turning_tasks::lathe("x", |_| ())).unwrap();
    assert!((slot - stretch - 1.25 * 3.175).abs() < 0.0101, "{slot} {stretch}");
    assert!(missing(10.0 + slot - 0.02, part_off("x", |_| ())).is_some());
    assert_eq!(missing(10.0 + slot + 0.001, part_off("x", |_| ())), None);
}

/// The part's far end is not cut: what holds the bar there may be next to it.
#[test]
fn the_far_end_may_lie_by_what_holds_the_bar() {
    let part = turned(&[[0.0, 6.0], [40.0, 6.0]], 36);
    let scene = Scene::bar(BarShape::Round, Far::Tailstock).with(&part, 59.5, [0.0; 2]).steps(vec![part_off("x", |_| ())]);
    assert_eq!(scene.why("x"), [PART_OFF_NOT_BUILT]);
}

/// A square neck of material is cut off as a round one is: nothing about it is
/// asked to be round.
#[test]
fn a_part_that_is_not_round_is_parted_off_too() {
    let square = about_the_axis(&turned(&[[0.0, 6.0], [40.0, 6.0]], 4), 17.0);
    let scene = Scene::bar(BarShape::Round, Far::Tailstock).with(&square, LOW, [1.0, 2.0]).steps(vec![part_off("x", |_| ())]);
    assert_eq!(scene.why("x"), [PART_OFF_NOT_BUILT]);
    assert_eq!(super::turning_tasks::scene(vec![part_off("x", |_| ())]).why("x"), scene.why("x"));
}
