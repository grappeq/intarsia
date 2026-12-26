//! What a lathe profile and a parting off are to the part as a whole: the faces a profile
//! comes to are not said to be reached by no side, a part that is not all in the bar is said,
//! and two parts of one file are told apart.

use super::turning_tasks::{lathe, part_off, to, Far, Scene, BAR, LOW};
use super::*;
use crate::axis::BarShape;
use crate::lathe::tests::shapes::{test_part, turned};
use crate::model::Triangle;
use crate::turn::unreached::unreached;

fn round_bar(part: &[Triangle], steps: Vec<Step>) -> Scene {
    Scene::bar(BarShape::Round, Far::Tailstock).with(part, LOW, [0.0; 2]).steps(steps)
}

/// The area no side reaches of `part`, with a turn in the list and `more` steps, mm².
fn not_reached(part: &[Triangle], more: Vec<Step>) -> f64 {
    let scene = round_bar(part, [vec![to("t", 37.5)], more].concat());
    unreached(&scene.p, 1, part, None).unwrap().area
}

/// A square of 4 across in the middle of a part, from 8 to 12 along it, closed all round.
fn hollow() -> Vec<Triangle> {
    let part = turned(&[[8.0, 2.0], [12.0, 2.0]], 4);
    part.into_iter().map(|[a, b, c]| [a, c, b]).collect()
}

#[test]
fn a_turned_face_is_reached() {
    let part = turned(&test_part(), 90);
    let without = not_reached(&part, vec![]);
    assert!(without > 100.0, "{without}");
    assert_eq!(not_reached(&part, vec![lathe("x", |_| ())]), 0.0);
    // One switched off, and one of another part, come to nothing of it.
    let off = Step { suppressed: true, ..lathe("x", |_| ()) };
    assert_eq!(not_reached(&part, vec![off]), without);
}

/// Of a part turned over half its length the other half stays.
#[test]
fn a_face_past_the_stretch_is_not() {
    let part = turned(&[[0.0, 5.0], [20.0, 5.0]], 48);
    let all = not_reached(&part, vec![]);
    let half = not_reached(&part, vec![lathe("x", |task| task.to = Some(10.0))]);
    assert!((half - all / 2.0).abs() < 0.05 * all, "{half} of {all}");
}

/// What lies inside a turned part, and the flats of one that is not round, are not turned.
#[test]
fn what_is_further_in_is_not_reached_by_turning() {
    let part = [turned(&[[0.0, 5.0], [20.0, 5.0]], 48), hollow()].concat();
    // Four sides of 2.83 by 4 and two ends of 8.
    let inside = 4.0 * 8f64.sqrt() * 4.0 + 16.0;
    let said = not_reached(&part, vec![lathe("x", |_| ())]);
    assert!((said - inside).abs() < 0.02 * inside, "{said} for {inside}");
    let square = turned(&[[0.0, 6.0], [20.0, 6.0]], 4);
    let said = not_reached(&square, vec![lathe("x", |_| ())]);
    let under = not_reached(&square, vec![]);
    assert!(under > 0.0 && said > 0.9 * under, "{said} of {under}");
}

/// The part reaches past the bar's far end: its parting off says so as its profile does, and
/// says nothing of a part that is in it.
#[test]
fn a_parting_off_says_that_the_part_is_not_all_in_the_bar() {
    let part = turned(&[[0.0, 5.0], [40.0, 5.0]], 48);
    let at = |low: f64| {
        let scene = Scene::bar(BarShape::Round, Far::Free).with(&part, low, [0.0; 2]).steps(vec![part_off("x", |_| ())]);
        let warnings = build_listed(&scene.p, "x", Part::Pocket, None, None, &scene.parts).unwrap().warnings;
        warnings.into_iter().filter(|line| line.contains("out of the bar")).collect::<Vec<_>>()
    };
    assert_eq!(at(LOW), [""; 0]);
    let said = at(BAR[0] - 30.0);
    assert!(said.len() == 1 && said[0].starts_with("\"part1.step\" reaches 10 mm out of the bar"), "{said:?}");
}

#[test]
fn two_parts_of_one_name_are_told_apart_by_their_places() {
    let part = turned(&[[0.0, 5.0], [10.0, 5.0]], 48);
    let why = |same: bool| {
        let mut scene = Scene::bar(BarShape::Round, Far::Tailstock).with(&part, 20.0, [0.0; 2]).with(&part, 31.0, [0.0; 2]).steps(vec![lathe("x", |_| ()), part_off("y", |task| task.model = 2)]);
        if same {
            scene.p.design.as_mut().unwrap().models.iter_mut().for_each(|part| part.name = "a.step".into());
        }
        [scene.why("x").join(" "), scene.why("y").join(" ")]
    };
    let [turns, parts] = why(true);
    assert!(turns.contains("\"a.step\" at 31 mm is in the way: this step would cut it as it turns \"a.step\" at 20 mm."), "{turns}");
    assert!(parts.contains("\"a.step\" at 20 mm is in the way: the slot at the low end of \"a.step\" at 31 mm would cut it."), "{parts}");
    let [turns, _] = why(false);
    assert!(turns.contains("\"part2.step\" is in the way: this step would cut it as it turns \"part1.step\"."), "{turns}");
}
