//! What the jaws sweep along the bar for each face that can grip it, and what a
//! caliper reads across them, worked out by hand from the staircase.

use super::jaws_scene::{corner, jaw, steps, GRIPPED};
use super::round::round_bar;
use super::run::turned_bar;
use super::slant::facing;
use super::*;
use crate::turn::as_it_lies;

fn near(got: f64, want: f64) {
    assert!((got - want).abs() < 1e-9, "{got} is not {want}");
}

/// Of `set`: where each stretch ends, its circle, and what is read across it.
fn is(set: &Set, want: &[(f64, f64, f64)], most_in: Option<f64>) {
    assert_eq!((set.stretches().len(), set.readings.list().len()), (want.len(), want.len()));
    let mut from = 0.0;
    for ((stretch, reads), (to, radius, read)) in set.stretches().iter().zip(set.readings.list()).zip(want) {
        near(stretch.from, from);
        near(stretch.to, *to);
        near(stretch.radius, *radius);
        near(*reads, *read);
        from = *to;
    }
    near(set.furthest(), want.iter().map(|want| want.1).fold(0.0, f64::max));
    assert_eq!(set.most_in.is_some(), most_in.is_some());
    near(set.most_in.unwrap_or(0.0), most_in.unwrap_or(0.0));
}

/// A bar 24 across is gripped 12 from the axis. The usual way in the jaw climbs
/// from the tips back, 8, 7 and 5 long; reversed it is one circle all along its
/// 20, and the bar's end is on the step behind the riser: 20 less 5, or 12. The
/// corner is 5 to the side of the middle: hypot(18, 5) and so on.
#[test]
fn each_face_of_a_jaw_has_its_own_stretches() {
    let [a, b, c] = [18.681_541_692_269_4, 25.495_097_567_963_9, 34.365_680_554_879_2];
    is(&Set::of(&jaw(), HeldOn::Tip, 12.0).unwrap(), &[(8.0, a, 36.0), (15.0, b, 50.0), (20.0, c, 68.0)], None);
    is(&Set::of(&jaw(), HeldOn::Inner, 12.0).unwrap(), &[(20.0, b, 50.0)], Some(15.0));
    is(&Set::of(&jaw(), HeldOn::Outer, 12.0).unwrap(), &[(20.0, a, 36.0)], Some(8.0));
    assert_eq!(Set::of(&jaw(), HeldOn::Outermost, 12.0), None);
    assert_eq!(jaw().faces().collect::<Vec<_>>(), [HeldOn::Tip, HeldOn::Inner, HeldOn::Outer]);
}

/// The risers are named from the short end: a fourth step leaves the inner and
/// the outer what they are and gives one further out, and two have the inner
/// alone.
#[test]
fn a_jaw_of_four_steps_and_one_of_two() {
    let four = Jaws::new(&steps(&[[5.0, 23.5], [6.0, 20.0], [7.0, 12.0], [9.0, 5.0]]), 8.0).unwrap();
    let at = |past: f64| f64::hypot(10.0 + past, 4.0);
    is(&Set::of(&four, HeldOn::Tip, 10.0).unwrap(), &[(3.5, at(5.0), 30.0), (11.5, at(11.0), 42.0), (18.5, at(18.0), 56.0), (23.5, at(27.0), 74.0)], None);
    is(&Set::of(&four, HeldOn::Inner, 10.0).unwrap(), &[(23.5, at(18.0), 56.0)], Some(18.5));
    is(&Set::of(&four, HeldOn::Outer, 10.0).unwrap(), &[(23.5, at(11.0), 42.0)], Some(11.5));
    is(&Set::of(&four, HeldOn::Outermost, 10.0).unwrap(), &[(23.5, at(5.0), 30.0)], Some(3.5));
    let two = Jaws::new(&steps(&[[6.0, 20.0], [7.0, 12.0]]), 8.0).unwrap();
    is(&Set::of(&two, HeldOn::Tip, 10.0).unwrap(), &[(8.0, at(6.0), 32.0), (20.0, at(13.0), 46.0)], None);
    is(&Set::of(&two, HeldOn::Inner, 10.0).unwrap(), &[(20.0, at(6.0), 32.0)], Some(8.0));
    assert_eq!(two.faces().collect::<Vec<_>>(), [HeldOn::Tip, HeldOn::Inner]);
}

/// A round bar is gripped at half its diameter and a rectangular one at half
/// its larger side, whichever side is up and at any slant.
#[test]
fn the_bar_says_where_the_jaws_grip() {
    let set = |mut p: Project| {
        p.machine.axis.as_mut().unwrap().jaws = Some(jaw().into());
        set_on(&p).unwrap()
    };
    let round = set(round_bar(33.0, Vec::new(), Vec::new()));
    near(round.furthest(), corner(16.5, 22.0));
    near(round.readings.list()[0], 45.0);
    for degrees in [0.0, 90.0, 180.0, 270.0, 30.0, 101.5, 247.5] {
        let turned = turned_bar(vec![to("t", degrees), facing("f", 1.0)]);
        near(set(as_it_lies(&turned, 1).into_owned()).furthest(), corner(GRIPPED, 22.0));
    }
    // Thicker than it is deep.
    let mut flat = turned_bar(Vec::new());
    flat.base.thickness = 51.0;
    near(set(flat).furthest(), corner(25.5, 22.0));
}

#[test]
fn with_no_jaw_typed_and_on_the_bed_there_are_none() {
    let p = turned_bar(Vec::new());
    assert_eq!((set_on(&p), range_warning(&p)), (None, None));
    let mut bed = p;
    bed.machine.axis.as_mut().unwrap().jaws = Some(jaw().into());
    bed.base.held = Held::Bed;
    assert_eq!((set_on(&bed), range_warning(&bed), starts_on(&bed)), (None, None, HeldOn::Tip));
}
