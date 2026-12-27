//! What a mill does not come down to.

use super::shapes::{hollowed, slotted, tapered_hexagon};
use crate::lathe::faces::reached::unreached;
use crate::lathe::faces::{most_unreached, reaches, Tip, STAYS};

const ANYWHERE: [f64; 2] = [f64::NEG_INFINITY, f64::INFINITY];

#[test]
fn every_face_of_a_hexagon_is_reached() {
    for by in [0.0, 23.7] {
        let part = tapered_hexagon().turned(by);
        let tip = Tip::new(&part.triangles);
        for run in part.faces.iter().flatten() {
            for radius in [0.5, 1.5875, 3.0] {
                assert_eq!(unreached(&tip, &part.face(run), radius, ANYWHERE), []);
            }
        }
    }
}

/// An end face looks along the bar: at no angle is it up.
#[test]
fn an_end_face_is_not_reached() {
    let part = tapered_hexagon();
    let left = unreached(&Tip::new(&part.triangles), &part.face(&part.ends[1]), 1.0, ANYWHERE);
    assert!(!left.is_empty() && left.iter().all(|left| left.by == f64::INFINITY));
}

/// The hollow of [`hollowed`] in a bar of 12, turned by `by`, and what stays of it.
fn stays_in_a_hollow([hollow, deep]: [f64; 2], by: f64, radius: f64) -> Vec<f64> {
    let part = hollowed(6.0, hollow, deep, 40).turned(by);
    unreached(&Tip::new(&part.triangles), &part.face(&part.faces[0][0]), radius, ANYWHERE).iter().map(|left| left.by).collect()
}

#[test]
fn a_hollow_is_reached_by_a_mill_that_goes_round_in_it() {
    assert_eq!(stays_in_a_hollow([5.0, 9.0], 101.3, 1.0), [0.0; 0]);
}

/// Less than half round, a wide one comes to all of it with its rim, the bar leant.
#[test]
fn a_shallow_hollow_is_reached_by_a_wide_mill() {
    assert_eq!(stays_in_a_hollow([5.0, 9.0], 0.0, 4.5), [0.0; 0]);
    assert_eq!(stays_in_a_hollow([5.0, 9.0], 101.3, 4.5), [0.0; 0]);
}

/// More than half round, 3.74 wide at its mouth and 2.7 deep: the rim of a wide one comes no
/// nearer than the circle over the mouth, which is 0.83 short of its bottom.
#[test]
fn a_deep_hollow_is_reached_by_a_narrow_mill_alone() {
    assert_eq!(stays_in_a_hollow([2.0, 5.0], 101.3, 0.5), [0.0; 0]);
    let most = stays_in_a_hollow([2.0, 5.0], 101.3, 4.5).into_iter().fold(0.0, f64::max);
    assert!((0.8..1.5).contains(&most), "{most}");
}

#[test]
fn a_slot_narrower_than_the_mill_is_not_reached() {
    let part = slotted().turned(-41.0);
    let tip = Tip::new(&part.triangles);
    let floor = part.face(&part.faces[0][2]);
    assert_eq!(unreached(&tip, &floor, 1.9, ANYWHERE), []);
    let left = unreached(&tip, &floor, 2.1, ANYWHERE);
    assert!(!left.is_empty() && left.iter().all(|left| left.by > STAYS));
    // Its walls face each other across the bar: the mill's side cuts one that is up with
    // the bar turned, where nothing is over it.
    let wall = part.face(&part.faces[0][1]);
    assert!(!unreached(&tip, &wall, 1.9, ANYWHERE).is_empty());
}

/// What holds the bar keeps the mill's middle off the end of a face. With its rim there it
/// still reaches all of an open one, side by side; in a slot the corners stay.
#[test]
fn a_mill_held_off_leaves_what_it_does_not_reach() {
    let part = tapered_hexagon();
    let tip = Tip::new(&part.triangles);
    let face = part.face(&part.faces[1][0]);
    let left = unreached(&tip, &face, 2.0, [f64::NEG_INFINITY, 27.5]);
    assert!(!left.is_empty() && left.iter().all(|left| left.at[0] > 29.5), "{left:?}");
    assert_eq!(unreached(&tip, &face, 2.0, [f64::NEG_INFINITY, 28.0]), []);
    let part = slotted();
    let (tip, floor) = (Tip::new(&part.triangles), part.face(&part.faces[0][2]));
    assert!(!unreached(&tip, &floor, 1.9, [1.9, 20.0]).is_empty());
    assert_eq!(unreached(&tip, &floor, 1.9, [0.0, 20.0]), []);
}

/// The one place said of a face is none where all of it is reached, and else one of those that
/// stay.
#[test]
fn the_most_that_stays_is_of_a_place_that_stays() {
    let (slot, hollow) = (slotted().turned(-41.0), hollowed(6.0, 2.0, 5.0, 40).turned(101.3));
    for (part, face, radius, along) in [(&slot, [0, 2], 1.9, ANYWHERE), (&slot, [0, 2], 2.1, ANYWHERE), (&slot, [0, 1], 1.9, ANYWHERE), (&slot, [0, 2], 1.9, [1.9, 20.0]), (&hollow, [0, 0], 0.5, ANYWHERE), (&hollow, [0, 0], 3.0, ANYWHERE)] {
        let (tip, face) = (Tip::new(&part.triangles), part.face(&part.faces[face[0]][face[1]]));
        let (all, most) = (unreached(&tip, &face, radius, along), most_unreached(&tip, &face, radius, along));
        assert_eq!(most.is_none(), all.is_empty());
        assert_eq!(reaches(&tip, &face, radius, along), all.is_empty());
        assert!(most.is_none_or(|most| all.contains(&most)), "{most:?}");
    }
}
