//! A chuck whose jaws would hit the bed as they turn, the first and a second
//! one, by the two heights that say how far the axis stands over it: the
//! holder is 120 over the axis with Z fully up. The bar's own circle is in
//! `over_bed`; `run`'s bar here reaches 23.427 from the axis.

use super::run::{all_round, turned_bar};
use super::second_chuck::in_second;
use super::slant::facing;
use super::*;
use crate::build::{build, Part};
use crate::timeline::timeline;
use crate::turn::refusals;

/// The bar cut at the quarter angles and faced at a slant, on chucks that
/// sweep `first` and `second`, not typed where None, with `has` at the far
/// end, over an axis `stands` over the bed. A second chuck holds 4 mm of it.
fn on(first: Option<f64>, has: Option<FarEnd>, second: Option<f64>, stands: f64) -> Project {
    let mut steps = all_round();
    steps.extend([to("t30", 30.0), facing("face", 0.2)]);
    let mut p = turned_bar(steps);
    p.machine.holder_above_bed = Some(120.0 + stands);
    let axis = p.machine.axis.as_mut().unwrap();
    (axis.chuck_diameter, axis.far_end, axis.far_chuck_diameter) = (first, has, second);
    if has == Some(FarEnd::Chuck) {
        p.base.held = in_second(p.clone(), 4.0).base.held;
    }
    p.validate().unwrap();
    p
}

fn line(what: &str, reaches: f64, stands: f64) -> String {
    format!(
        "The {what} jaws would hit the bed as they turn: they reach {reaches} mm from the 4th axis, which stands {stands} mm over the bed by the machine's settings: with Z fully up the flat bottom of the collet is {} mm over the bed and 120 mm over the axis.",
        said(120.0 + stands)
    )
}

/// Every step that cuts is refused with `line` alone, and no turn.
fn is_refused(p: &Project, line: &str) {
    for (at, step) in p.steps.iter().enumerate() {
        let want: Vec<String> = if step.task.cuts() { vec![line.to_string()] } else { Vec::new() };
        assert_eq!(refusals(p, at), want, "{}", step.id);
        if step.task.cuts() {
            assert_eq!(build(p, &step.id, Part::Pocket).unwrap_err(), [line], "{}", step.id);
        }
    }
    assert!(timeline(p).unwrap().files.iter().all(|file| file.built.is_none()));
}

/// Nothing is said of the bed.
fn is_clear(p: &Project) {
    for at in 0..p.steps.len() {
        assert_eq!(refusals(p, at), Vec::<String>::new());
    }
}

#[test]
fn a_chuck_typed_to_sweep_down_to_the_bed_gives_no_file() {
    is_refused(&on(Some(110.0), None, None, 48.0), &line("chuck's", 55.0, 48.0));
    // As far as the bed is too, and a hundredth clear is clear.
    is_refused(&on(Some(110.0), None, None, 55.0), &line("chuck's", 55.0, 55.0));
    is_clear(&on(Some(110.0), None, None, 55.01));
}

/// The default is the chuck's body without its jaws, which is not enough to
/// say that it clears the bed: it is asked for before that.
#[test]
fn a_chucks_sweep_not_typed_is_asked_for_before_the_bed() {
    for stands in [24.5, 48.0] {
        is_refused(&on(None, None, None, stands), jaws_words::NO_SWEEP);
    }
}

/// It turns with the bar it holds. A bar not in it is refused for that first.
#[test]
fn a_second_chuck_typed_to_sweep_down_to_the_bed_gives_no_file() {
    let p = |stands: f64| on(Some(60.0), Some(FarEnd::Chuck), Some(97.0), stands);
    let why = line("second chuck's", 48.5, 48.0);
    is_refused(&p(48.0), &why);
    is_clear(&p(48.51));
    for stands in [48.0, 48.51] {
        let mut free = p(stands);
        let bar = free.base.held.bar_mut().unwrap();
        (bar.tailstock, bar.in_far_chuck) = (false, None);
        is_refused(&free, NOT_IN_SECOND_CHUCK);
    }
}

/// Nor is a second one's taken from the first's. Typed as wide, it is the
/// first that is named.
#[test]
fn a_second_sweep_not_typed_is_asked_for_and_as_wide_the_first_is_named() {
    for first in [94.0, 110.0] {
        is_refused(&on(Some(first), Some(FarEnd::Chuck), None, 48.0), jaws_words::NO_FAR_SWEEP);
    }
    is_refused(&on(Some(110.0), Some(FarEnd::Chuck), Some(110.0), 48.0), &line("chuck's", 55.0, 48.0));
    is_clear(&on(Some(94.0), Some(FarEnd::Chuck), Some(94.0), 48.0));
}

/// Neither a second chuck's sweep where the machine has none, nor a tailstock,
/// which does not turn.
#[test]
fn what_does_not_turn_at_the_far_end_is_not_asked() {
    for has in [None, Some(FarEnd::Tailstock), Some(FarEnd::Nothing)] {
        let mut p = on(Some(50.0), has, Some(110.0), 30.0);
        p.machine.axis.as_mut().unwrap().tailstock_diameter = Some(90.0);
        is_clear(&p);
        if has != Some(FarEnd::Nothing) {
            p.base.held.bar_mut().unwrap().tailstock = true;
            is_clear(&p);
        }
    }
}

/// The widest is named, and the bar where a chuck is no wider.
#[test]
fn the_widest_of_what_turns_is_what_is_said() {
    let bar = |first: f64, second: f64| refusal(&on(Some(first), Some(FarEnd::Chuck), Some(second), 20.0), 0).unwrap();
    assert!(bar(4.0, 46.8).starts_with("The bar would hit the bed as it turns: it reaches 23.43 mm "));
    assert_eq!(bar(4.0, 47.0), line("second chuck's", 23.5, 20.0));
    assert_eq!(bar(48.0, 47.0), line("chuck's", 24.0, 20.0));
}

#[test]
fn with_either_height_not_typed_no_chuck_is_held_to_the_bed() {
    let p = on(Some(110.0), Some(FarEnd::Chuck), Some(300.0), 48.0);
    let mut over = p.clone();
    over.machine.holder_above_bed = None;
    is_clear(&over);
    let mut below = p;
    below.machine.axis.as_mut().unwrap().axis_below_top = None;
    assert_eq!(refusal(&below, 0).unwrap(), AXIS_BELOW_TOP);
}
