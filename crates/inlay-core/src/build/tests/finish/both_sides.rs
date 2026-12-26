//! A part finished from both faces: what stands beside it between the two cuts is
//! told of the part and of the pocket that stops short, and not of a finishing,
//! which has no depth to type and is not there to free the part.

use super::*;
use crate::build::tests::turned::both_faces::{checked, placed, tied, turns, with_both_faces};
use crate::build::tests::turned::{Over, Size};
use crate::geom::fixtures::circle;
use crate::model::fixtures::{band, cap};

/// A lens, longer than wide, 10 mm thick, each face domed by `sag`, its rim upright.
fn lens(sag: f64) -> Vec<Triangle> {
    let (rings, sides, radius) = (10, 48, 14.0);
    let ring = |i: usize| {
        let r = radius * i as f64 / rings as f64;
        let line: Vec<_> = circle(0.0, 0.0, r, sides).into_iter().map(|[x, y]| [20.0 + 1.3 * x, 14.0 + 0.9 * y]).collect();
        (line, sag * (r / radius).powi(2))
    };
    let mut part = cap(&ring(1).0, 10.0 - ring(1).1);
    part.extend(cap_down(&ring(1).0, ring(1).1));
    for i in 1..rings {
        let ((a, za), (b, zb)) = (ring(i), ring(i + 1));
        part.extend(band(&a, 10.0 - za, &b, 10.0 - zb));
        part.extend(band(&b, zb, &a, za));
    }
    let (rim, z) = ring(rings);
    part.extend(band(&rim, 10.0 - z, &rim, z));
    part
}

/// A lens in 12 mm, finished from its top, turned over, and finished from
/// underneath, with a pocket down to the part and 5 mm round it before each where
/// `cleared`.
fn list(over: Over, turn: f64, cleared: bool, sag: f64) -> Timeline {
    let part = lens(sag);
    let mut placing = placed(&part, [12.0, 9.0], 1.0);
    placing.turn = turn;
    let placing = crate::parts::sized(&part, &placing);
    let (mut p, [top, under], _) = with_both_faces(&part, &placing, Size::Whole);
    let pocket = |id: &str, shape: u32| {
        let mut step = tied(id, vec![shape]);
        let tie = step.from_model.as_mut().unwrap();
        (tie.to_model, tie.margin) = (Some(ToModel::default()), 5.0);
        step
    };
    let finish = |id: &str, shape: u32| {
        let mut step = finishing(id, vec![shape]);
        step.task = Task::Finish(Finish { tool_id: Some("t-ball".into()), ridge: 0.03, ..Finish::default() });
        step
    };
    p.steps.extend(cleared.then(|| pocket("p", top)));
    p.steps.push(finish("f", top));
    p.steps.extend(turns(over));
    p.steps.extend(cleared.then(|| pocket("q", under)));
    p.steps.push(finish("g", under));
    p.tools.push(Tool { flute_length: Some(20.0), ..ball_end() });
    p.validate().unwrap();
    let (maps, parts) = checked(&p, &part);
    let t = timeline_given(&p, &mut Cache::default(), Some(&maps), &parts).unwrap();
    assert!(t.steps.iter().all(|s| s.errors.is_empty()), "{:?}", t.steps.iter().map(|s| &s.errors).collect::<Vec<_>>());
    t
}

/// The steps told that they stop short of another side's cut.
fn stop(t: &Timeline) -> Vec<&str> {
    let told = |s: &&crate::timeline::StepRun| s.short_of.is_some() || s.warnings.iter().any(|w| w.starts_with("Stops "));
    t.steps.iter().filter(told).map(|s| s.step_id.as_str()).collect()
}

#[test]
fn a_finishing_is_not_told_that_it_stops_short_of_the_other_side() {
    for (over, turn) in [(Over::X, 0.0), (Over::Y, 27.0)] {
        let t = list(over, turn, false, 3.0);
        assert_eq!(stop(&t), Vec::<&str>::new(), "{turn}: {:?}", t.steps.last().unwrap().warnings);
        // What stands between the two is told of the part, by no step.
        let left = t.models[0].turned.left_between.as_ref().unwrap();
        assert_eq!((left.between, &left.last_cut), ([1, 2], &None), "{turn}: {left:?}");
        assert!(left.thickest > 3.0 && left.largest.iter().all(|place| place.last_cut.is_none()), "{turn}: {left:?}");
    }
}

/// With a pocket down to the part before the finishing, the pocket is told,
/// though the finishing cut beside the part after it.
#[test]
fn the_pocket_before_a_finishing_is_told_that_it_stops_short() {
    let t = list(Over::X, 27.0, true, 3.0);
    assert_eq!(stop(&t), ["q"], "{:?}", t.steps.iter().map(|s| (&s.step_id, &s.warnings)).collect::<Vec<_>>());
    let short = t.steps.iter().find(|s| s.step_id == "q").unwrap().short_of.clone().unwrap();
    let left = t.models[0].turned.left_between.as_ref().unwrap();
    let said = left.last_cut.as_ref().unwrap();
    assert_eq!((said.step_id.as_str(), said.short_by, said.meets), ("q", short.short_by, short.meets), "{left:?}");
    assert!(short.from_side == 1 && short.short_by > 3.0 && short.meets > short.short_by, "{short:?}");
}

/// Two finishings that go down past a thin rim from either side until they meet cut
/// the part loose, and the second is told so.
#[test]
fn a_finishing_that_cuts_the_part_loose_is_told() {
    let t = list(Over::Y, 27.0, false, 4.9);
    let g = t.steps.last().unwrap();
    assert!(g.cut_loose.len() == 1 && g.warnings.iter().any(|w| w.starts_with("The part \"part.step\" is cut free")), "{:?}", g.warnings);
    assert_eq!(stop(&t), Vec::<&str>::new());
}
