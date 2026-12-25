//! The caliper's readings: asked before any step is cut where a jaw is typed,
//! and of no account any more once the jaw, the face or the bar is another. On
//! `run`'s bar, gripped 22.015 from the axis: 56.03, 70.03 and 88.03 across.

use super::jaws_scene::{jaw, steps, ticked, THICK};
use super::run::{all_round, turned_bar};
use super::slant::facing;
use super::*;
use crate::build::{build, Part};
use crate::project::{project_from_file_json, project_to_file_json};
use crate::timeline::timeline;
use crate::turn::refusals;

fn unticked(on: HeldOn) -> Project {
    let mut steps = all_round();
    steps.extend([to("t30", 30.0), facing("face", 0.2)]);
    let mut p = turned_bar(steps);
    p.machine.axis.as_mut().unwrap().jaws = Some(jaw().into());
    p.base.held.bar_mut().unwrap().held_on = on;
    p.validate().unwrap();
    p
}

/// `p` with `readings` ticked for its jaws as they stand now.
fn with(mut p: Project, readings: &[f64]) -> Project {
    let ticked = Ticked { readings: Readings::new(readings).unwrap(), of: TickedFor::now(&p).unwrap() };
    p.base.held.bar_mut().unwrap().jaws_checked = Some(ticked);
    p
}

/// Every step that cuts is refused with one line, which is given back.
fn refused(p: &Project) -> String {
    let mut lines = Vec::new();
    for (at, step) in p.steps.iter().enumerate() {
        let why = refusals(p, at);
        if step.task.cuts() {
            assert_eq!(build(p, &step.id, Part::Pocket).unwrap_err(), why);
            lines.extend(why);
        } else {
            assert_eq!(why, Vec::<String>::new());
        }
    }
    assert!(timeline(p).unwrap().files.iter().all(|file| file.built.is_none()));
    assert_eq!(lines.len(), 5);
    lines.dedup();
    lines.try_into().map(|[line]: [String; 1]| line).unwrap()
}

fn is_cut(p: &Project) {
    let t = timeline(p).unwrap();
    assert!(t.files[0].complete && t.files[0].errors.is_empty(), "{:?}", t.files[0].errors);
}

fn not_checked(now: &str) -> String {
    format!("The chuck's jaws are not checked on this bar: by the machine's settings a caliper reads no more than {now} mm across them, from their tips back, and not more than 4 mm under that. Measure them there and tick it. No step is cut on the axis until then.")
}

fn no_longer(was: &str, now: &str) -> String {
    format!("The chuck's jaws were checked at {was} mm across, and by the machine's settings they are {now} mm across on this bar, from their tips back: measure them there again and tick those. No step is cut on the axis until then.")
}

const SIZES: &str = "for other sizes of a jaw than the machine's settings have";

fn of_another(how: &str, now: &str) -> String {
    format!("The chuck's jaws were checked {how}: check them again. By the machine's settings a caliper reads no more than {now} mm across them on this bar, from their tips back, and not more than 4 mm under that. It does not show how far a step stands out or how thick a jaw is: measure those with care. No step is cut on the axis until it is ticked again.")
}

#[test]
fn not_ticked_no_step_is_cut_and_the_line_gives_what_to_read() {
    for (on, now) in [(HeldOn::Tip, "56.03, 70.03 and 88.03"), (HeldOn::Inner, "70.03"), (HeldOn::Outer, "56.03")] {
        let p = unticked(on);
        assert_eq!(refused(&p), not_checked(now));
        is_cut(&ticked(p));
    }
}

/// By no more than 0.05 mm over, each of them, and none missing. How far
/// under one may be is `jaws_tick_under`'s.
#[test]
fn a_reading_no_larger_than_worked_out_counts() {
    let p = unticked(HeldOn::Tip);
    is_cut(&with(p.clone(), &[56.03, 70.03, 88.03]));
    for read in [[56.08, 69.98, 88.08], [56.03, 69.0, 88.03], [52.5, 66.1, 84.1]] {
        is_cut(&with(p.clone(), &read));
    }
    let now = "56.03, 70.03 and 88.03";
    for (wrong, was) in [
        ([56.09, 70.03, 88.03], "56.09, 70.03 and 88.03"),
        ([56.03, 70.09, 88.03], "56.03, 70.09 and 88.03"),
        // One over is not made up for by the others.
        ([50.0, 70.09, 80.0], "50, 70.09 and 80"),
        ([56.03, 70.03, 88.09], "56.03, 70.03 and 88.09"),
    ] {
        assert_eq!(refused(&with(p.clone(), &wrong)), no_longer(was, now));
    }
    assert_eq!(refused(&with(p.clone(), &[56.03, 70.03])), no_longer("56.03 and 70.03", now));
    assert_eq!(refused(&with(p, &[70.03])), no_longer("70.03", now));
}

/// A bar said to be on another face than it is on reads otherwise there: each
/// face of the jaw has its own readings, though the range may hold the bar on
/// all of them.
#[test]
fn another_face_or_bar_or_jaw_unticks() {
    let change = |change: &dyn Fn(&mut Project)| {
        let mut p = ticked(unticked(HeldOn::Tip));
        is_cut(&p);
        change(&mut p);
        refused(&p)
    };
    let was = "56.03, 70.03 and 88.03";
    let face = |on: HeldOn| change(&|p| p.base.held.bar_mut().unwrap().held_on = on);
    assert_eq!(face(HeldOn::Inner), no_longer(was, "70.03"));
    assert_eq!(face(HeldOn::Outer), no_longer(was, "56.03"));
    // The bar's larger side is its thickness now. What was read is less than is
    // worked out, and was read of something else.
    assert_eq!(change(&|p| p.base.thickness = 44.23), of_another("on a bar of another size", "56.23, 70.23 and 88.23"));
    let jaws = |list: &[[f64; 2]]| change(&|p| p.machine.axis.as_mut().unwrap().jaws = Some(Jaws::new(&steps(list), THICK).unwrap().into()));
    assert_eq!(jaws(&[[6.1, 20.0], [7.0, 12.0], [9.0, 5.0]]), of_another(SIZES, "56.23, 70.23 and 88.23"));
    // The same in all, split otherwise.
    assert_eq!(jaws(&[[6.0, 20.0], [8.0, 12.0], [8.0, 5.0]]), of_another(SIZES, "56.03, 72.03 and 88.03"));
    assert_eq!(jaws(&[[6.0, 20.0], [6.0, 12.0], [9.0, 5.0]]), no_longer(was, "56.03, 68.03 and 86.03"));
    assert_eq!(jaws(&[[6.0, 20.0], [7.0, 12.0]]), no_longer(was, "56.03 and 70.03"));
    // Where the jaws stand moves with how near they come.
    assert_eq!(change(&|p| p.machine.axis.as_mut().unwrap().jaws_from = Some(23.0)), of_another("with another nearest place to the axis than is typed", "58, 72 and 90"));
}

/// What a caliper reads nothing of does not untick: how long the bar is, how
/// it lies, how much of it is in the jaws.
#[test]
fn what_moves_no_jaw_leaves_it_ticked() {
    let mut p = ticked(unticked(HeldOn::Inner));
    p.base.held.bar_mut().unwrap().in_chuck = Some(3.5);
    let slant = p.steps.iter().position(|step| step.id == "t30").unwrap();
    p.steps[slant] = to("t30", 40.0);
    (0..p.steps.len()).for_each(|at| assert_eq!(refusals(&p, at), Vec::<String>::new()));
    let read = project_from_file_json(&project_to_file_json(&p)).unwrap();
    assert_eq!((&read.base, &read.machine), (&p.base, &p.machine));
    is_cut(&read);
}

/// With no jaw typed nothing is asked, whatever the bar says of one.
#[test]
fn with_no_jaw_typed_no_reading_is_asked() {
    for mut p in [unticked(HeldOn::Outer), with(unticked(HeldOn::Outer), &[11.0])] {
        p.machine.axis.as_mut().unwrap().jaws = Some(SaidJaws::None);
        is_cut(&p);
    }
}
