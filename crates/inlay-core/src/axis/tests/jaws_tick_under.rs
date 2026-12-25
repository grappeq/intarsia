//! How far a caliper's reading may be under what is worked out: as far as a rod
//! sits into the hollow grips, and not as far as another face of the jaws is
//! off. The jaws are the module's defaults on a rod where their own numbers are
//! what is asked, and otherwise the made-up one.

use super::jaws_scene::jaw;
use super::round::round_bar;
use super::run::{all_round, turned_bar};
use super::*;
use crate::build::{build, Part};
use crate::timeline::timeline;
use crate::turn::refusals;

/// A rod in the module's own jaws, said to be on the face `on`.
fn rod(across: f64, on: HeldOn) -> Project {
    let mut p = round_bar(across, Vec::new(), Vec::new());
    p.machine.axis = None;
    p.base.held.bar_mut().unwrap().held_on = on;
    p
}

/// `run`'s bar in the made-up jaw, the usual way in: 56.03, 70.03 and 88.03.
fn made_up() -> Project {
    let mut p = turned_bar(all_round());
    p.machine.axis.as_mut().unwrap().jaws = Some(jaw().into());
    p
}

fn read(mut p: Project, readings: &[f64]) -> Project {
    let ticked = Ticked { readings: Readings::new(readings).unwrap(), of: TickedFor::now(&p).unwrap() };
    p.base.held.bar_mut().unwrap().jaws_checked = Some(ticked);
    p
}

fn counts(p: &Project, readings: &[f64]) -> bool {
    is_ticked(&read(p.clone(), readings))
}

fn too_small(was: &str, now: &str) -> String {
    format!("The chuck's jaws were checked at {was} mm across, and by the machine's settings they are {now} mm across on this bar, from their tips back: more than 4 mm under is too small for this face of the jaws. Check which face holds the bar, and the jaw's sizes in the machine's settings, then measure there again and tick those. No step is cut on the axis until then.")
}

/// Every step that cuts is refused with `why` alone, by itself and in the list.
fn refused(p: &Project, why: &str) {
    for (at, step) in p.steps.iter().enumerate().filter(|(_, step)| step.task.cuts()) {
        assert_eq!(refusals(p, at), [why]);
        assert_eq!(build(p, &step.id, Part::Pocket).unwrap_err(), [why]);
    }
    assert!(timeline(p).unwrap().files.iter().all(|file| file.built.is_none()));
}

fn is_cut(p: &Project) {
    let list = timeline(p).unwrap();
    assert!(list.files.iter().all(|file| file.complete && file.errors.is_empty()));
}

/// The jaws the usual way in, read at their tips, where the reversed inner face
/// is said to hold the rod: they reach 73 across where 55.2 is counted.
#[test]
fn the_usual_way_in_read_at_the_tips_is_not_the_reversed_inner_face() {
    let p = rod(20.0, HeldOn::Inner);
    assert!(counts(&p, &[55.2]) && !counts(&p, &[38.4]));
    // As a step is refused, on the made-up jaw: 56.03 at the tips, 70.03 said.
    let mut p = made_up();
    p.base.held.bar_mut().unwrap().held_on = HeldOn::Inner;
    refused(&read(p, &[56.03]), &too_small("56.03", "70.03"));
}

#[test]
fn readings_of_next_to_nothing_are_refused() {
    assert!(!counts(&rod(20.0, HeldOn::Tip), &[1.0, 1.0, 1.0]));
    refused(&read(made_up(), &[1.0, 1.0, 1.0]), &too_small("1, 1 and 1", "56.03, 70.03 and 88.03"));
}

/// 73 is worked out across the widest step of a 20 mm rod's jaws, and 70.5 read.
#[test]
fn a_rod_that_sits_into_the_hollow_grips_counts() {
    let p = rod(20.0, HeldOn::Tip);
    assert!(counts(&p, &[38.4, 55.2, 70.5]) && counts(&p, &[35.9, 52.7, 70.5]));
}

/// Of each reading: 0.05 over and 4 under count, a hundredth more does not.
#[test]
fn a_reading_counts_from_4_under_to_a_twentieth_over() {
    let now = [56.03, 70.03, 88.03];
    let with = |at: usize, by: f64| {
        let mut readings = now;
        readings[at] += by;
        read(made_up(), &readings)
    };
    for at in 0..3 {
        for by in [0.05, -4.0] {
            assert!(is_ticked(&with(at, by)), "{at} {by}");
        }
        for by in [0.06, -4.01] {
            assert!(!is_ticked(&with(at, by)), "{at} {by}");
        }
    }
    is_cut(&with(2, -4.0));
    is_cut(&with(0, 0.05));
    refused(&with(1, -4.01), &too_small("56.03, 66.02 and 88.03", "56.03, 70.03 and 88.03"));
}

/// Readings of a bar of another size are said to be that, however small.
#[test]
fn what_was_read_of_another_bar_is_said_before_that_it_is_too_small() {
    let mut p = read(made_up(), &[56.03, 70.03, 88.03]);
    p.base.thickness = 54.0;
    let why = refusals(&p, 0).concat();
    assert!(why.starts_with("The chuck's jaws were checked on a bar of another size: "), "{why}");
}

/// What a caliper reads of the module's jaws on each face, wherever it is laid,
/// with the rod sitting into the grips or not, against each other face said to
/// hold the rod. All of it is refused but what no reading can tell: the usual
/// way in reads at its tips as the reversed outer face does, and at its middle
/// step as the inner one.
#[test]
fn a_wrong_face_is_refused_but_where_it_reads_the_same() {
    for across in [6.0, 10.0, 20.0, 30.0, 40.0] {
        let faces = [HeldOn::Tip, HeldOn::Inner, HeldOn::Outer];
        let now = |on: HeldOn| set_on(&rod(across, on)).unwrap().readings.list().to_vec();
        let mut same = Vec::new();
        for said in faces {
            let p = rod(across, said);
            for really in faces.into_iter().filter(|on| *on != said) {
                for sunk in [0.0, 2.5] {
                    for (place, read) in now(really).iter().map(|r| r - sunk).enumerate() {
                        // Three are asked of the usual way in: the one circle of
                        // reversed jaws is all there is to read three times.
                        if counts(&p, &vec![read; now(said).len()]) {
                            same.push((said, really, place));
                        }
                    }
                }
            }
        }
        same.dedup();
        assert_eq!(same, [(HeldOn::Inner, HeldOn::Tip, 1), (HeldOn::Outer, HeldOn::Tip, 0)], "{across}");
    }
}
