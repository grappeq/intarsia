//! The check against the parts through a spin a quarter round on the bed:
//! what is left between the sides, what still joins, the tabs held and the
//! step told it stops short, said after a spin as the same list says them
//! without it; and a list that spins twice and turns over about X as the
//! list that turns over about Y.

use super::joins::tabbed;
use super::*;
use crate::turn::Turn;

fn spin(id: &str, angle: u16) -> Step {
    step(id, Vec::new(), Task::Turn(Turn::by(Axis::Z, angle)))
}

/// A value with every place (`at`) taken out, at any depth: a place is
/// found as the cell nearest the middle of a set of cells, and where two
/// are as near, which is said hangs on the order the cells are read in.
fn without_places(mut v: serde_json::Value) -> serde_json::Value {
    match &mut v {
        serde_json::Value::Object(map) => {
            map.remove("at");
            for value in map.values_mut() {
                *value = without_places(value.take());
            }
        }
        serde_json::Value::Array(list) => {
            for value in list.iter_mut() {
                *value = without_places(value.take());
            }
        }
        _ => {}
    }
    v
}

fn json<T: serde::Serialize>(v: &T) -> serde_json::Value {
    without_places(serde_json::to_value(v).unwrap())
}

/// The brass case with a spin at the end: what is left between the sides,
/// the step told it stops short, and side 2's own check, said as without
/// the spin, the spun side taking over side 2's end; the web is still in the
/// difference handed out, from above and from below.
#[test]
fn the_brass_case_spun_at_the_end_says_what_it_said() {
    let (p, maps) = brass(Axis::Y, 2.64);
    let kept = run(&p, &maps);
    for angle in [90, 270] {
        let mut q = p.clone();
        q.steps.push(spin("s", angle));
        let t = run(&q, &maps);
        let (part, was) = (&t.models[0], &kept.models[0]);
        assert_eq!(json(&part.turned.left_between), json(&was.turned.left_between), "{angle}");
        let (left, was_left) = (part.turned.left_between.as_ref().unwrap(), was.turned.left_between.as_ref().unwrap());
        // The two places are as large: which is said first may differ.
        let near = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).abs() < 0.2 && (a[1] - b[1]).abs() < 0.2;
        assert!(was_left.largest.iter().any(|w| near(left.at, w.at)), "{angle}: {left:?}");
        assert!(left.largest.iter().all(|l| was_left.largest.iter().any(|w| near(l.at, w.at))), "{angle}: {left:?}");
        assert!(inside(left.at, LEFT) || inside(left.at, RIGHT), "{angle}: {left:?}");
        assert_eq!(json(&t.steps[2].short_of), json(&kept.steps[2].short_of), "{angle}");
        assert_eq!(t.steps[2].warnings, kept.steps[2].warnings, "{angle}");
        // Side 3 is side 2 spun: it has the end side 2 had.
        assert_eq!(part.turned.sides.len(), 3);
        assert_eq!(part.turned.sides[2].face, Some(Face::Bottom));
        assert_eq!(json(&part.turned.sides[2].end), json(&was.turned.sides[1].end), "{angle}");
        assert_eq!(json(&part.turned.sides[2].places), json(&was.turned.sides[1].places), "{angle}");
        assert!(part.turned.sides[1].end.is_none());
        assert_eq!(json(&part.end), json(&was.end), "{angle}");
        let shot = t.snapshots.last().unwrap();
        assert_eq!((shot.nx, shot.ny), (t.ny, t.nx));
        let most = most_between(&shot.against, &shot.against_kinds).expect("left between in the difference");
        assert!((most - 0.36).abs() < 1e-3, "{most}");
        let below = shot.below.as_ref().expect("the face underneath");
        assert!((most_between(&below.against, &below.kinds).unwrap() - 0.36).abs() < 1e-3);
    }
}

/// The brass case contoured with four tabs, a rebate across one from side 2,
/// then spun: the tabs held, what still joins the plate, and what is left
/// between, as without the spin.
#[test]
fn tabs_and_what_still_joins_are_said_after_a_spin_as_before() {
    let (p, maps) = tabbed(Axis::Y, 2.64, Some(0.6));
    let kept = run(&p, &maps);
    for angle in [90, 270] {
        let mut q = p.clone();
        q.steps.push(spin("s", angle));
        let t = run(&q, &maps);
        let long = |t: &Timeline| t.steps.iter().find(|w| w.step_id == "long").unwrap().clone();
        assert_eq!(json(&long(&t).tabs_held), json(&long(&kept).tabs_held), "{angle}");
        assert!(long(&t).tabs_held.unwrap().cut_into.len() == 1, "{angle}");
        assert_eq!(long(&t).warnings, long(&kept).warnings, "{angle}");
        let (part, was) = (&t.models[0].turned, &kept.models[0].turned);
        assert_eq!(json(&part.still_joined), json(&was.still_joined), "{angle}");
        assert_eq!(json(&part.left_between), json(&was.left_between), "{angle}");
        let joined = part.still_joined.as_ref().unwrap();
        for (j, k) in joined.list.iter().zip(&was.still_joined.as_ref().unwrap().list) {
            assert!((j.at[0] - k.at[0]).abs() < 0.2 && (j.at[1] - k.at[1]).abs() < 0.2, "{angle}: {j:?} against {k:?}");
        }
    }
}

/// Spun twice a quarter round, then turned over about X: the material lies
/// as turned over about Y once. What is left between the sides, the step
/// told it stops short, and the tabs held are said as in that list, but for
/// the number of the side the second face is cut on.
#[test]
fn two_spins_and_a_turn_over_say_what_a_turn_over_says() {
    for angle in [90, 270] {
        let (once, maps) = tabbed(Axis::Y, 2.64, Some(0.6));
        let mut spun = once.clone();
        let at = spun.steps.iter().position(|s| s.id == "t").unwrap();
        spun.steps.splice(at..=at, [spin("s1", angle), spin("s2", angle), turn("t", Axis::X)]);
        let (a, b) = (run(&spun, &maps), run(&once, &maps));
        let (left, was) = (a.models[0].turned.left_between.as_ref().unwrap(), b.models[0].turned.left_between.as_ref().unwrap());
        assert_eq!((left.places, left.thickest, left.area, left.between), (was.places, was.thickest, was.area, [1, 4]), "{angle}");
        assert_eq!(was.between, [1, 2]);
        let (cut, was_cut) = (left.last_cut.as_ref().unwrap(), was.last_cut.as_ref().unwrap());
        assert_eq!((cut.step_id.as_str(), cut.short_by, cut.meets, cut.side), (was_cut.step_id.as_str(), was_cut.short_by, was_cut.meets, 4), "{angle}");
        let short = |t: &Timeline| t.steps.iter().find(|w| w.step_id == "two").unwrap().short_of.clone().unwrap();
        let (s, w) = (short(&a), short(&b));
        assert_eq!((s.from_side, s.places, s.short_by, s.meets), (w.from_side, w.places, w.short_by, w.meets), "{angle}");
        let held = |t: &Timeline| t.steps.iter().find(|w| w.step_id == "long").unwrap().tabs_held.clone().unwrap();
        let (h, k) = (held(&a), held(&b));
        assert_eq!((h.tabs, h.whole, h.gone, h.more), (k.tabs, k.whole, k.gone, k.more), "{angle}");
        assert_eq!((h.cut_into[0].as_cut, h.cut_into[0].left, h.cut_into[0].side), (k.cut_into[0].as_cut, k.cut_into[0].left, Some(4)), "{angle}");
        // The stock at the end, as handed out: the same.
        assert_eq!(a.snapshots.last().unwrap().heights, b.snapshots.last().unwrap().heights, "{angle}");
    }
}
