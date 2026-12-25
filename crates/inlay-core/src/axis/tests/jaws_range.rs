//! How far the jaws travel, typed once as where their inner end comes to: the
//! three ranges it gives, what is warned of outside them, where the jaws are
//! counted then, and the face a new bar starts on. On round bars.

use super::holder::over_the_middle;
use super::jaws_scene::{corner, jaw, jawed};
use super::round::round_bar;
use super::*;
use crate::build::{build, build_combined, Part};
use crate::timeline::timeline;

/// A round bar `across`, held on `on` by jaws whose inner end comes `from` the
/// axis at the nearest and `to` at the furthest.
fn held(across: f64, on: HeldOn, from: Option<f64>, to: Option<f64>) -> Project {
    let mut p = round_bar(across, Vec::new(), Vec::new());
    let axis = p.machine.axis.as_mut().unwrap();
    (axis.jaws_from, axis.jaws_to) = (from, to);
    let p = jawed(p, on);
    p.validate().unwrap();
    p
}

/// The usual way in the inner end grips: 2 to 20. Reversed the short end is the
/// inner one, and the inner riser is 9 further out, the outer 16.
#[test]
fn one_travel_gives_each_face_its_own_range() {
    for (on, low, high, way) in [
        (HeldOn::Tip, 4.0, 40.0, "the usual way in"),
        (HeldOn::Inner, 22.0, 58.0, "reversed on their inner step"),
        (HeldOn::Outer, 36.0, 72.0, "reversed on their outer step"),
    ] {
        let warned = |across: f64| range_warning(&held(across, on, Some(2.0), Some(20.0)));
        assert_eq!((warned(low), warned(high), warned((low + high) / 2.0)), (None, None, None), "{on:?}");
        assert_eq!(warned(low - 0.1).unwrap(), format!("The bar is {} mm across where the chuck's jaws grip, and {way} they close to {low} mm at the least. They are counted there.", said(low - 0.1)));
        assert_eq!(warned(high + 0.1).unwrap(), format!("The bar is {} mm across where the chuck's jaws grip, and {way} they open to {high} mm at the most. They are counted as on the bar.", said(high + 0.1)));
        // Either end is asked alone, and none where neither is typed.
        assert_eq!(range_warning(&held(low - 0.1, on, None, Some(20.0))), None);
        assert_eq!(range_warning(&held(high + 0.1, on, Some(2.0), None)), None);
        assert!(range_warning(&held(low - 0.1, on, Some(2.0), None)).is_some());
        assert!(range_warning(&held(high + 0.1, on, None, Some(20.0))).is_some());
        assert_eq!(range_warning(&held(low - 0.1, on, None, None)), None);
    }
}

/// Never nearer the axis than they come, nor than the bar.
#[test]
fn outside_the_range_the_jaws_are_counted_where_they_come_nearest() {
    let set = |across: f64, on: HeldOn| set_on(&held(across, on, Some(2.0), Some(20.0))).unwrap();
    for (across, on, gripped, past) in [
        (10.0, HeldOn::Inner, 11.0, 13.0),
        (22.0, HeldOn::Inner, 11.0, 13.0),
        (30.0, HeldOn::Inner, 15.0, 13.0),
        (10.0, HeldOn::Outer, 18.0, 6.0),
        (3.0, HeldOn::Tip, 2.0, 22.0),
        (50.0, HeldOn::Tip, 25.0, 22.0),
    ] {
        let set = set(across, on);
        assert!((set.furthest() - corner(gripped, past)).abs() < 1e-9, "{across} {on:?}");
        let last = *set.readings.list().last().unwrap();
        assert!((last - 2.0 * (gripped + past)).abs() < 1e-9, "{across} {on:?}");
    }
}

/// A new bar starts on the only face that holds it, and else the usual way in.
#[test]
fn a_new_bar_starts_on_the_only_face_that_holds_it() {
    let start = |across: f64, from: Option<f64>, to: Option<f64>| starts_on(&held(across, HeldOn::Tip, from, to));
    // 4 to 16, 22 to 34 and 36 to 48 across.
    let apart = |across: f64| start(across, Some(2.0), Some(8.0));
    for (across, want) in [
        (4.0, HeldOn::Tip),
        (16.0, HeldOn::Tip),
        (19.0, HeldOn::Tip),
        (22.0, HeldOn::Inner),
        (34.0, HeldOn::Inner),
        (35.0, HeldOn::Tip),
        (36.0, HeldOn::Outer),
        (48.0, HeldOn::Outer),
        (60.0, HeldOn::Tip),
    ] {
        assert_eq!(apart(across), want, "{across}");
    }
    // Two faces hold it, or it is not known.
    assert_eq!(start(30.0, Some(2.0), Some(20.0)), HeldOn::Tip);
    assert_eq!(start(50.0, Some(2.0), Some(20.0)), HeldOn::Tip);
    assert_eq!(start(70.0, Some(2.0), Some(20.0)), HeldOn::Outer);
    assert_eq!(start(25.0, None, Some(8.0)), HeldOn::Tip);
    assert_eq!(start(25.0, Some(2.0), None), HeldOn::Tip);
    let mut none = held(25.0, HeldOn::Tip, Some(2.0), Some(8.0));
    none.machine.axis.as_mut().unwrap().jaws = Some(SaidJaws::None);
    assert_eq!(starts_on(&none), HeldOn::Tip);
}

/// Warned of and built: of a step in its own file, and once in a file of two.
#[test]
fn a_bar_outside_the_range_is_warned_of_and_cut() {
    let shape = |y: f64| over_the_middle(90.0, vec![[24.0, y], [37.0, y + 1.5], [35.0, y + 9.0], [26.0, y + 8.0]]);
    let mut p = round_bar(24.0, vec![shape(4.0), shape(9.0)], vec![pocket("a", 0, 2.0), pocket("b", 1, 3.0)]);
    p.machine.axis.as_mut().unwrap().jaws_to = Some(9.0);
    let p = jawed(p, HeldOn::Tip);
    let line = range_warning(&p).unwrap();
    assert!(build(&p, "a", Part::Pocket).unwrap().warnings.contains(&line));
    let file = build_combined(&p, &["a".into(), "b".into()]).unwrap();
    assert_eq!(file.warnings.iter().filter(|w| w.contains(&line)).count(), 1, "{:?}", file.warnings);
    let t = timeline(&p).unwrap();
    assert!(t.steps.iter().all(|s| s.errors.is_empty()), "{:?}", t.steps[0].errors);
    // Of the file, as the bar's swing is.
    let of_the_file = &t.files[0].built.as_ref().unwrap().warnings;
    assert_eq!(of_the_file.iter().filter(|w| w.contains(&line)).count(), 1, "{of_the_file:?}");
    assert!(t.files[0].complete);
    assert_eq!(jaw().steps().len(), 3);
}
