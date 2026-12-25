//! What a step that turns the bar in its cuts says is wrong with it, through a
//! list.

use super::*;

fn faults(path: &dyn Fn(&mut Path)) -> Vec<(ProblemKind, String)> {
    let p = bar(faced_then_turned());
    let t = run_with(&p, None, &mut Cache::default(), path);
    assert!(t.steps[3].errors.is_empty(), "{:?}", t.steps[3].errors);
    assert!(t.files[0].complete && t.files[0].errors.is_empty(), "{:?}", t.files[0].errors);
    let file: Vec<_> = t.files[0].problems.iter().map(|p| p.line).collect();
    assert_eq!(file, step_of(&t, TURNED).problems.iter().map(|p| p.line).collect::<Vec<_>>());
    step_of(&t, TURNED).problems.iter().map(|p| (p.kind, p.message.clone())).collect()
}

/// A rapid down onto what was turned says nothing, nor one that lifts out of
/// it at the angle it ended at; one to the same height beside it does.
fn a_rapid(x: f64, degrees: f64, said: bool) {
    let found = faults(&move |path: &mut Path| {
        turned(7.0, 32.0, 32.4)(path);
        path.turn_to(degrees);
        path.rapid(32.2, 0.0, 25.0);
        path.rapid(x, 0.0, 9.0);
    });
    let of_a_rapid = |(kind, words): &(ProblemKind, String)| *kind == ProblemKind::Rapid && words.starts_with("a rapid move goes through material ");
    assert!(found.len() == usize::from(said) && found.iter().all(of_a_rapid), "{found:?}");
}

#[test]
fn a_rapid_onto_what_was_turned_says_nothing() {
    a_rapid(32.2, 75.0, false);
}

/// The bar is 8 thick from the axis at 0, and 22 at 90.
#[test]
fn a_rapid_beside_it_is_said_nothing_of_at_0() {
    a_rapid(45.0, 0.0, false);
}

#[test]
fn a_rapid_beside_it_goes_through_material_at_90() {
    a_rapid(45.0, 90.0, true);
}

#[test]
fn a_rapid_beside_it_goes_through_material_at_a_slant() {
    a_rapid(45.0, 247.5, true);
}

/// Down past the axis, and a part of a turn there.
fn past_the_axis(path: &mut Path) {
    path.rapid(35.0, 0.0, 25.0);
    path.feed(35.0, 0.0, -0.4);
    path.turn(35.0, 0.0, -0.4, 80.0);
}

#[test]
fn a_tip_at_the_axis_is_said_through_a_list() {
    let said = faults(&past_the_axis);
    // The bar's corner stands 23.4 from the axis, over edges of 22.
    let short = "material stands beside the tool above its cutting edges, which are 22.00 mm long";
    assert_eq!(said, [(ProblemKind::ToAxis, "the tool goes 0.40 mm past the axis: the bar is cut through".into()), (ProblemKind::Flutes, short.into())]);
}

/// The step is cut ahead for a facing after it that takes its height from the
/// stock. What is wrong with it is said by the step still, and once.
#[test]
fn a_step_cut_ahead_of_the_list_still_says_what_is_wrong_with_it() {
    let mut rest = facing("h", 1.0);
    if let Task::Facing { above_auto, .. } = &mut rest.task {
        *above_auto = true;
    }
    let p = bar([faced_then_turned(), vec![to("t50", 50.0), rest]].concat());
    let t = run_with(&p, None, &mut Cache::default(), &past_the_axis);
    let said = |id: &str| step_of(&t, id).problems.iter().map(|p| p.kind).collect::<Vec<_>>();
    assert_eq!((said(TURNED), said("h")), (vec![ProblemKind::ToAxis, ProblemKind::Flutes], vec![]));
    assert!(step_of(&t, "h").starts_above.is_some());
}

/// How far the tool must stick out is asked by the bar's corner as it comes
/// round, which the step's own pocket never meets.
#[test]
fn the_holder_is_kept_off_the_corner_that_comes_round() {
    let p = bar(faced_then_turned());
    let least = |path: &dyn Fn(&mut Path)| run_with(&p, None, &mut Cache::default(), path).steps[3].leasts[0].least;
    let corner = (DEEP / 2.0).hypot(THICK / 2.0);
    let turns = least(&turned(7.0, 35.0, 36.0));
    // The facing at 30 took a millimetre of one corner, and none of the others.
    assert!((turns - (corner - 7.0 + 1.0)).abs() < 0.02, "{turns}");
    let stands = least(&|path: &mut Path| {
        path.rapid(35.0, 0.0, 25.0);
        path.feed(35.0, 0.0, 7.0);
    });
    assert!((stands - (THICK / 2.0 - 7.0 + 1.0)).abs() < 0.02, "{stands}");
}

/// The module turns at a rate of its own. A cut that asks for more is counted
/// at that, and the step says so; one that does not says nothing.
#[test]
fn a_cut_that_asks_the_axis_for_more_than_it_has_is_counted_and_said() {
    let mut p = bar(faced_then_turned());
    let went = |p: &Project| {
        let t = run_with(p, None, &mut Cache::default(), &turned(7.0, 35.0, 36.0));
        let went = step_of(&t, TURNED);
        (went.feed_minutes.unwrap(), went.warnings.iter().filter(|w| w.contains("4th axis")).cloned().collect::<Vec<_>>())
    };
    p.machine.axis.as_mut().unwrap().turn_rate = Some(3600.0);
    let (own, none) = went(&p);
    assert_eq!(none, Vec::<String>::new());
    p.machine.axis.as_mut().unwrap().turn_rate = Some(360.0);
    let (slow, said) = went(&p);
    // Four turns at one a minute, against 44 mm round at 300 mm a minute.
    assert!((slow - own - 4.0 * (1.0 - 7.0 * std::f64::consts::TAU / 300.0)).abs() < 0.01, "{own} {slow}");
    assert_eq!(said, ["Asks the 4th axis to turn at up to 2456 degrees a minute, and it turns at 360 at the most. Those cuts are counted at that, and cut slower than their feed."]);
}

/// A cut over the jaws as the bar turns is refused by the wall, as any is.
#[test]
fn a_cut_over_what_holds_the_bar_is_refused() {
    let p = bar(faced_then_turned());
    let t = run_with(&p, None, &mut Cache::default(), &turned(7.0, 0.2, 6.0));
    assert!(!t.files[0].errors.is_empty() && !t.files[0].complete, "{:?}", t.files[0].errors);
}

/// A step that turns the bar in its cuts is at no one angle, and none is held
/// against it; without the cuts that turn, the same file is misturned.
#[test]
fn a_step_that_turns_is_not_held_to_the_angle_it_lies_at() {
    use crate::axis::misturned_at;
    let p = bar(faced_then_turned());
    let mut cache = Cache::default();
    let t = run_with(&p, None, &mut cache, &|path: &mut Path| {
        path.rapid(35.0, 0.0, 25.0);
        path.feed(35.0, 0.0, 7.5);
        path.turn(35.0, 0.0, 7.5, 75.0);
        path.feed(39.0, 0.0, 7.5);
    });
    went_well(&t);
    // The last cut has the bar standing, at the angle the turn ended at.
    assert!((stands(&cache, &p, 3, 39.0, 75.0) - 7.5).abs() < 1e-2);
    assert!(stands(&cache, &p, 3, 39.0, 285.0) > 20.0 && stands(&cache, &p, 3, 39.0, 0.0) > 7.9);
    let file = t.files[0].built.as_ref().unwrap();
    let segments = &step_of(&t, TURNED).segments;
    let said = |segments: &[Segment]| misturned_at(&p, 3, &file.gcode, &file.interpreted, segments.iter());
    assert_eq!(said(segments), None);
    let locked: Vec<Segment> = segments.iter().filter(|s| s.turns.is_none()).cloned().collect();
    assert!(locked.len() < segments.len() && said(&locked).is_some());
}
