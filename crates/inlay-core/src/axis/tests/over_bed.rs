//! A bar that would hit the bed as it turns, by the two heights of the
//! machine that say between them how far the axis stands over it.

use super::round::{rect, round_bar};
use super::run::{all_round, by_hand, turned_bar};
use super::slant::facing;
use super::*;
use crate::build::{build, Part};
use crate::timeline::timeline;
use crate::turn::refusals;

/// `p` with the holder `over` mm over the bed with Z fully up, and 120 over
/// the axis.
fn over_bed(mut p: Project, over: Option<f64>) -> Project {
    p.machine.holder_above_bed = over;
    p
}

/// `run`'s bar, 44.03 by 16.02, reaches 23.427 from the axis, cut at the
/// quarter angles and faced at a slant, and a round one 40 across 20. A
/// hundredth less than it needs gives no file; clear, the file is the one
/// made with nothing typed. The chuck is small (`over_bed_chucks`).
#[test]
fn a_bar_that_would_hit_the_bed_as_it_turns_gives_no_file() {
    let mut steps = all_round();
    steps.extend([to("t30", 30.0), facing("face", 0.2)]);
    let mut flat = turned_bar(steps);
    flat.base.held = Held::Axis(Bar { in_chuck: Some(0.0), ..Bar::default() });
    flat.machine.axis.as_mut().unwrap().chuck_diameter = Some(4.0);
    let mut round = round_bar(40.0, vec![rect([20.0, 14.0, 40.0, 25.0])], vec![pocket("cut", 0, 4.0)]);
    round.machine.axis.as_mut().unwrap().chuck_diameter = Some(4.0);
    for (p, hits, clear, reaches, stands) in [(flat, 143.42, 143.43, "23.43", "23.42"), (round, 140.0, 140.01, "20", "20")] {
        let low = over_bed(p.clone(), Some(hits));
        low.validate().unwrap();
        let why = format!("The bar would hit the bed as it turns: it reaches {reaches} mm from the 4th axis, which stands {stands} mm over the bed by the machine's settings: with Z fully up the flat bottom of the nut that grips the tool is {} mm over the bed and 120 mm over the axis.", said(hits));
        for (at, step) in p.steps.iter().enumerate() {
            let want: Vec<String> = if step.task.cuts() { vec![why.clone()] } else { Vec::new() };
            assert_eq!(refusals(&low, at), want, "{}", step.id);
            if step.task.cuts() {
                assert_eq!(build(&low, &step.id, Part::Pocket).unwrap_err(), [why.clone()]);
            }
        }
        assert!(timeline(&low).unwrap().files.iter().all(|file| file.built.is_none()));
        let file = |p: &Project| {
            let t = timeline(p).unwrap();
            assert!(t.files[0].errors.is_empty(), "{:?}", t.files[0].errors);
            t.files[0].built.as_ref().unwrap().gcode.clone()
        };
        // Clear of it, and not known.
        assert_eq!(file(&over_bed(p.clone(), Some(clear))), file(&p));
        // On the bed there is no axis to stand over it.
        let bed = by_hand(&low);
        assert!((0..bed.steps.len()).all(|at| refusal(&bed, at).is_none()));
    }
}

/// Two heights that put the axis under the bed are no two that were measured.
#[test]
fn an_axis_no_higher_than_the_bed_is_refused_as_a_number_to_measure_again() {
    for over in [120.0, 60.0] {
        let p = over_bed(turned_bar(all_round()), Some(over));
        assert_eq!(
            refusal(&p, 0).unwrap(),
            format!("The machine's settings put the 4th axis no higher than the bed: with Z fully up the flat bottom of the nut that grips the tool is {over} mm over the bed and 120 mm over the axis. Measure both again.")
        );
    }
}
