//! Jaws whose furthest corner would hit the bed as they turn. `run`'s bar: the
//! usual way in they reach 44.3 from the axis, reversed on the inner step
//! 35.37, and the chuck's body, not typed, 25. The collet is 120 over the axis
//! with Z fully up.

use super::jaws_scene::{corner, jawed, GRIPPED};
use super::run::{all_round, turned_bar};
use super::second_chuck::in_second;
use super::slant::facing;
use super::*;
use crate::build::{build, Part};
use crate::timeline::timeline;
use crate::turn::refusals;

fn on(face: HeldOn, stands: f64, body: [Option<f64>; 2], two: bool) -> Project {
    let mut steps = all_round();
    steps.extend([to("t30", 30.0), facing("face", 0.2)]);
    let mut p = turned_bar(steps);
    p.machine.holder_above_bed = Some(120.0 + stands);
    if two {
        p = in_second(p, 4.0);
    }
    let axis = p.machine.axis.as_mut().unwrap();
    [axis.chuck_diameter, axis.far_chuck_diameter] = body;
    let p = jawed(p, face);
    p.validate().unwrap();
    p
}

fn said_at(p: &Project) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for (at, step) in p.steps.iter().enumerate() {
        let why = refusals(p, at);
        if !step.task.cuts() {
            assert_eq!(why, Vec::<String>::new());
            continue;
        }
        if !why.is_empty() {
            assert_eq!(build(p, &step.id, Part::Pocket).unwrap_err(), why);
        }
        all.extend(why);
    }
    assert_eq!(timeline(p).unwrap().files[0].built.is_none(), !all.is_empty());
    all.dedup();
    all
}

#[test]
fn jaws_that_reach_the_bed_give_no_file_where_the_chucks_body_is_clear_of_it() {
    for (face, past, words) in [(HeldOn::Tip, 22.0, "44.3"), (HeldOn::Inner, 13.0, "35.38"), (HeldOn::Outer, 6.0, "28.46")] {
        let reaches = corner(GRIPPED, past);
        let stands = |by: f64| ((reaches + by) * 100.0).round() / 100.0;
        assert_eq!(said_at(&on(face, stands(0.1), [None; 2], false)), Vec::<String>::new());
        let hits = stands(-0.1);
        let [why] = said_at(&on(face, hits, [None; 2], false)).try_into().unwrap();
        assert!(why.starts_with(&format!("The chuck's jaws would hit the bed as they turn: they reach {words} mm from the 4th axis, which stands {} mm over the bed ", said(hits))), "{why}");
        // The body alone would have passed.
        let mut bare = on(face, hits, [Some(50.0); 2], false);
        bare.machine.axis.as_mut().unwrap().jaws = Some(SaidJaws::None);
        assert_eq!(said_at(&bare), Vec::<String>::new());
    }
}

/// A body wider than the jaws is what reaches the bed, at either chuck.
#[test]
fn a_body_wider_than_the_jaws_is_asked_as_it_was() {
    let line = |p: &Project| said_at(p).concat();
    assert!(line(&on(HeldOn::Tip, 49.0, [Some(100.0), None], false)).starts_with("The chuck's jaws would hit the bed as they turn: they reach 50 mm "));
    assert!(line(&on(HeldOn::Tip, 49.0, [None, Some(100.0)], true)).starts_with("The second chuck's jaws would hit the bed as they turn: they reach 50 mm "));
    assert_eq!(line(&on(HeldOn::Tip, 44.5, [None, None], true)), "");
    // Both reach alike, and the first is said.
    assert!(line(&on(HeldOn::Tip, 44.0, [None, None], true)).starts_with("The chuck's jaws would hit the bed "));
}
