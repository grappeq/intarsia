//! The stock of a list with a step that turns the bar in its cuts: turned by
//! it, met as turned by the steps after it, and the same every time.

use super::*;
use crate::timeline::tests::stock_after;

fn with_after() -> Vec<Step> {
    let mut rest = facing("h", 1.0);
    if let Task::Facing { above_auto, .. } = &mut rest.task {
        *above_auto = true;
    }
    [faced_then_turned(), vec![to("t50", 50.0), rest, to("t0 again", 0.0), pocket("top", DRAWN, 3.0)]].concat()
}

fn same(a: &Timeline, b: &Timeline) {
    assert!(a.snapshots == b.snapshots, "the snapshots");
    let files = |t: &Timeline| t.files.iter().map(|f| (f.complete, f.built.as_ref().map(|b| b.gcode.clone()))).collect::<Vec<_>>();
    assert!(files(a) == files(b), "the files");
    for (a, b) in a.steps.iter().zip(&b.steps) {
        assert_eq!((&a.errors, &a.warnings, &a.problems, a.feed_minutes, a.air_minutes), (&b.errors, &b.warnings, &b.problems, b.feed_minutes, b.air_minutes), "{}", a.step_id);
    }
}

/// The bar is as large as it was turned all round, there and nowhere else, the
/// step says no fault of an angle, and a facing at another angle that takes its
/// height from the stock finds the corner beside the turned stretch.
#[test]
fn the_steps_after_it_meet_the_bar_as_turned() {
    let p = bar(with_after());
    let mut cache = Cache::default();
    let t = run_with(&p, None, &mut cache, &turned(7.0, 30.0, 40.0));
    went_well(&t);
    let file = t.files[0].built.as_ref().unwrap();
    assert!(file.gcode.contains("G93") && file.interpreted.turning.len() == 3);
    for degrees in [0.0, 33.0, 90.0, 201.5, 312.0] {
        for along in [29.0, 35.0, 41.0] {
            let r = stands(&cache, &p, 3, along, degrees);
            assert!((7.0 - 1e-3..7.0 + 1e-3).contains(&r), "{along} at {degrees}: {r}");
        }
        assert!(stands(&cache, &p, 3, 45.0, degrees) > 8.0);
    }
    // Seen from the side up after it, and again after two turns.
    for index in [3, 6, 7] {
        let stock = stock_after(&cache, &p, index).unwrap();
        let z = f64::from(stock.map.sample(35.0, DEEP / 2.0).unwrap());
        assert!((z - (7.0 - THICK / 2.0)).abs() < 0.02, "{index}: {z}");
        // Nothing stands beside the turned stretch.
        assert!(f64::from(stock.map.sample(35.0, DEEP / 2.0 + 9.0).unwrap()) < -THICK + 0.01);
    }
    let going = step_of(&t, TURNED);
    assert!(going.feed_minutes.unwrap() > 1.0 && going.air_minutes.unwrap() < going.feed_minutes.unwrap());
}

/// The same twice, from a cache and with none.
#[test]
fn it_comes_out_the_same_every_time() {
    let p = bar(with_after());
    let path = turned(6.5, 34.0, 38.5);
    let mut cache = Cache::default();
    let first = run_with(&p, None, &mut cache, &path);
    same(&first, &run_with(&p, None, &mut Cache::default(), &path));
    same(&first, &timeline_with(&p, &mut cache, None).unwrap());
    // Gone on from a step after it, and from it.
    for id in ["top", "h"] {
        let mut other = p.clone();
        other.steps.retain(|step| step.id != id);
        let shorter = timeline_with(&other, &mut cache, None).unwrap();
        assert!(shorter.steps.len() < first.steps.len());
        same(&first, &timeline_with(&p, &mut cache, None).unwrap());
    }
}

/// A list where it stands in no other place than a pocket did, with cuts at
/// one angle alone: nothing of it goes to a round stock.
#[test]
fn a_step_that_does_not_turn_is_cut_as_it_was() {
    let p = bar(faced_then_turned());
    let plain = |path: &mut Path| {
        path.rapid(35.0, 0.0, 25.0);
        path.feed(35.0, 0.0, 5.0);
        path.feed(40.0, 2.0, 5.0);
    };
    let mut cache = Cache::default();
    let t = run_with(&p, None, &mut cache, &plain);
    went_well(&t);
    let stock = stock_after(&cache, &p, 3).unwrap();
    // The bar as the flat views alone have it.
    let segments = &step_of(&t, TURNED).segments;
    let mut flat = (*stock_after(&cache, &p, 2).unwrap()).clone();
    let tools = t.files[0].built.as_ref().unwrap().program.tools.iter().map(|t| (t.number, t.tool.clone())).collect();
    let touched = super::super::super::swept(&flat.map, segments, &tools);
    assert_eq!(swept(&flat, segments, &tools, false), touched);
    crate::sim::simulate_segments(&mut flat.map, segments, &tools, THICK);
    flat.after_cut(touched);
    assert!(flat.map == stock.map);
}

/// In a list of quarter angles alone there is no round stock: the cut takes
/// nothing off, and it is said.
#[test]
fn a_list_not_laid_from_the_axis_says_an_internal_error() {
    let p = bar(vec![pocket(TURNED, WIDE, 1.0)]);
    let t = run_with(&p, None, &mut Cache::default(), &turned(7.0, 30.0, 40.0));
    let went = &t.steps[0];
    let said = went.problems.iter().filter(|problem| problem.kind == ProblemKind::Turning && problem.message == TURNS_ON_FLAT);
    assert_eq!(said.count(), 3, "{:?}", went.problems);
}

/// Short straight cuts round a curve, with the bar standing between two cuts
/// that turn it, stay straight in the file of the list: G93 times no arc. The
/// facing before it and the stock after it are as ever.
#[test]
fn a_curve_cut_in_a_step_that_turns_stays_straight() {
    let p = bar(faced_then_turned());
    let t = run_with(&p, None, &mut Cache::default(), &|path: &mut Path| {
        path.rapid(35.0, 0.0, 25.0);
        path.feed(35.0, 0.0, 7.5);
        path.turn(35.0, 0.0, 7.5, 12.0);
        for k in 1..=24 {
            let (s, c) = (f64::from(k) * 3.75).to_radians().sin_cos();
            path.feed(35.0 + 4.0 * s, 4.0 - 4.0 * c, 7.5);
        }
        path.turn(39.0, 4.0, 7.5, 20.0);
    });
    went_well(&t);
    let gcode = &t.files[0].built.as_ref().unwrap().gcode;
    let timed = gcode.split("G93").nth(1).unwrap().split("G94").next().unwrap();
    assert!(!timed.contains("G2 ") && !timed.contains("G3 ") && timed.lines().count() > 20, "{timed}");
}
