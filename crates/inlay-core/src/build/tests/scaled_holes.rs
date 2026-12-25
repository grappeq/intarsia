//! What a drilling and a thread on a part's hole say once the part is another
//! size: what they say of a new file's hole that wide. The steps keep their
//! drill, their thread and their typed numbers; where the tool no longer fits
//! they say so.

use super::thread::{tied_thread, with_thread_holes};
use super::tied_drill_chamfer::tied_drilling;
use super::*;
use crate::model::fixtures::{band, inside_out};
use crate::model::Triangle;
use crate::project::{HoleEnd, PlacedModel, Up};
use crate::scaled::carried::{carried, Scaling};
use crate::scaled::scaled_about;

/// A plate 2 mm thick on a 32-sided outline with a hole of 3.3 mm, the M4
/// thread's drill, right through its middle, `by` times as large.
fn plate(by: f64) -> Vec<Triangle> {
    let outer = crate::geom::fixtures::circle(0.0, 0.0, 6.0, 32);
    let hole = crate::geom::fixtures::circle(0.0, 0.0, 1.65, 32);
    let mut part = band(&outer, 2.0, &outer, 0.0);
    part.extend(band(&outer, 2.0, &hole, 2.0));
    part.extend(inside_out(&band(&hole, 2.0, &hole, 0.0)));
    part.extend(inside_out(&band(&outer, 0.0, &hole, 0.0)));
    part.iter().map(|t| t.map(|p| p.map(|v| v * by))).collect()
}

/// The part's hole drilled and then threaded, in a stock 6 mm thick, the part
/// made `by` times as large after the steps were: the steps hold the shape the
/// hole is known again as, and are not changed.
fn at_the_size(by: f64) -> Project {
    let mut p = with_thread_holes(Vec::new());
    p.steps = vec![tied_drilling("d", vec![90], "t-drill33"), tied_thread("t", vec![90], false)];
    p.base.thickness = 6.0;
    let part = plate(1.0);
    let was = PlacedModel { id: 1, fingerprint: "6".repeat(64), name: "plate.step".into(), body: None, up: Up::PlusZ, tilt: None, scale: 1.0, turn: 10.0, at: [24.0, 14.0], lift: 0.0, size: [1.0; 3] };
    let was = crate::parts::sized(&part, &was);
    let old = crate::features::features(&part, &was).unwrap();
    let i = old.iter().position(|f| f.feature.hole.is_some()).unwrap();
    let (now, region) = if by == 1.0 {
        (was, old[i].clone())
    } else {
        let about = [30.0, 20.0, 0.0];
        let got = scaled_about(&part, &plate(by), &was, by, about, true).unwrap();
        let new = crate::features::features(&plate(by), &got.placed).unwrap();
        let olds: Vec<_> = old.iter().map(|f| (f.region.clone(), f.feature.clone())).collect();
        let known = carried(&p, &Scaling { before: &was, after: &got.placed, from: about, to: got.about }, &olds, &new);
        (got.placed, new[known.matches[i].expect("the hole is kept")].clone())
    };
    assert_eq!(region.feature.hole.unwrap().end, HoleEnd::Through);
    assert!((region.feature.hole.unwrap().diameter - 3.3 * by).abs() < 0.02);
    let design = p.design.as_mut().unwrap();
    let mut of_the_part = design.regions.iter().find(|r| r.feature.is_some()).unwrap().clone();
    of_the_part.id = 90;
    (of_the_part.outer, of_the_part.holes, of_the_part.feature) = (region.region.outer, region.region.holes, Some(region.feature));
    design.regions = vec![of_the_part];
    design.models.retain(|m| m.id != 1);
    design.models.push(now);
    p.validate().unwrap();
    p
}

/// What the drilling and the thread come to: their warnings with a file, or
/// why there is none.
fn come_to(p: &Project) -> [Result<Vec<String>, Vec<String>>; 2] {
    let timeline = crate::timeline::timeline(p).unwrap();
    ["d", "t"].map(|id| {
        let run = timeline.steps.iter().find(|s| s.step_id == id).unwrap();
        match run.part.as_deref() {
            Some(Ok(built)) if run.errors.is_empty() => Ok(built.warnings.clone()),
            Some(Err(errors)) => Err(errors.clone()),
            _ => Err(run.errors.clone()),
        }
    })
}

/// Of the size in its file, and at 101 %, a hole 0.03 mm wider, the drill and
/// the thread fit as they are, and the files say nothing of the hole's width.
#[test]
fn at_101_percent_the_drill_and_the_thread_still_fit() {
    for by in [1.0, 1.01] {
        let [drilled, threaded] = come_to(&at_the_size(by));
        let (drilled, threaded) = (drilled.unwrap(), threaded.unwrap());
        for said in drilled.iter().chain(&threaded) {
            assert!(!said.contains("wide"), "{by}: {said}");
        }
    }
}

/// At 120 % the drill is narrower than the hole and the thread is a trace in
/// it: both files are given, each saying so, as of a new file's hole.
#[test]
fn a_hole_grown_past_the_drill_and_the_thread_is_said() {
    let [drilled, threaded] = come_to(&at_the_size(1.2));
    let (drilled, threaded) = (drilled.unwrap(), threaded.unwrap());
    assert!(drilled.iter().any(|w| w.contains("is a hole wider than \"Ø3.3 Drill\", which is 3.3 mm: it comes out 3.3 mm wide")), "{drilled:?}");
    assert!(threaded.iter().any(|w| w.contains("is a hole 3.9") && w.contains("wants 3.24 to 3.42 mm: the thread comes out about")), "{threaded:?}");
}

/// At 300 % nothing is left for the thread: no file, and it says so.
#[test]
fn a_hole_grown_past_the_threads_own_width_gives_no_thread() {
    let [drilled, threaded] = come_to(&at_the_size(3.0));
    assert!(drilled.unwrap().iter().any(|w| w.contains("is a hole wider than")));
    let why = threaded.unwrap_err();
    assert!(why.iter().any(|e| e.contains("nothing is left for an M4 thread")), "{why:?}");
}

/// Smaller, the drill would cut into the part, from 2 % on, and at 50 % the
/// thread mill does not go in: no file, and they say so.
#[test]
fn a_hole_smaller_than_the_drill_gives_no_file() {
    for by in [0.98, 0.5] {
        let [drilled, _] = come_to(&at_the_size(by));
        let why = drilled.unwrap_err();
        assert!(why.iter().any(|e| e.contains("it would cut into the part round it")), "{by}: {why:?}");
    }
    let [_, threaded] = come_to(&at_the_size(0.5));
    let why = threaded.unwrap_err();
    assert!(why.iter().any(|e| e.contains("it does not go in")), "{why:?}");
}

/// The steps are as they were made at every size, the typed numbers too, and
/// the files come out the same twice.
#[test]
fn the_steps_keep_their_settings_and_the_files_are_the_same_twice() {
    let at_first = at_the_size(1.0).steps;
    for by in [1.01, 1.2] {
        let p = at_the_size(by);
        assert_eq!(p.steps, at_first);
        for id in ["d", "t"] {
            let file = || {
                let timeline = crate::timeline::timeline(&p).unwrap();
                let run = timeline.steps.iter().find(|s| s.step_id == id).unwrap();
                run.part.as_deref().unwrap().as_ref().unwrap().gcode.clone()
            };
            assert_eq!(file(), file());
        }
    }
}
