//! A bar cut through by moves of all kinds, on the cells the list has.

use super::*;

/// The mill's radius, and as far off the axis as a file says its rim over it.
const RIM: f64 = 1.588;

/// What the step says of the bar cut through; it says no word of a tip at the axis.
fn said(p: &Project, path: &dyn Fn(&mut Path)) -> Vec<String> {
    let t = run_with(p, None, &mut Cache::default(), path);
    assert!(t.steps.iter().filter(|went| went.step_id != TURNED).all(|went| went.problems.is_empty()), "{:?}", t.steps.iter().map(|went| &went.problems).collect::<Vec<_>>());
    step_of(&t, TURNED).problems.iter().filter(|p| p.kind == ProblemKind::ToAxis).map(|p| {
        let text = t.files[0].built.as_ref().unwrap().gcode.lines().nth(p.line as usize - 1).unwrap().to_string();
        assert!(text.contains('A') || text.contains('Z'), "{text}");
        p.message.clone()
    }).collect()
}

fn groove(x: f64, beside: f64, height: f64, degrees: f64) -> impl Fn(&mut Path) {
    move |path| {
        path.rapid(x, beside, 25.0);
        path.feed(x, beside, height);
        path.turn(x, beside, height, degrees);
    }
}

/// With the rim over the axis no point of the mill is over it, and the tip is never
/// asked. The bar is cut through all the same.
#[test]
fn a_cut_with_the_rim_over_the_axis_is_seen_by_the_stock() {
    let p = bar(faced_then_turned());
    assert_eq!(said(&p, &groove(35.0, RIM, 0.0, 400.0)), ["the bar is cut through 35.0 mm from its end in the chuck, with material on both sides of it"]);
    // A tenth and more is left, or a part of the way round.
    assert_eq!(said(&p, &groove(35.0, RIM, 0.06, 400.0)), [""; 0]);
    assert_eq!(said(&p, &groove(35.0, RIM, 0.0, 150.0)), [""; 0]);
}

/// With the middle over it the tip says so, once, and not the stock again.
#[test]
fn a_tip_at_the_axis_is_not_said_twice() {
    let p = bar(faced_then_turned());
    assert_eq!(said(&p, &groove(35.0, 0.0, -0.1, 400.0)), ["the tool goes 0.10 mm past the axis: the bar is cut through"]);
}

/// All the bar past a place turned away is no bar cut through; a rest of it past the
/// cut is.
#[test]
fn what_is_turned_away_to_the_end_is_not_cut_off() {
    let p = bar(faced_then_turned());
    let to_the_end = |from: f64| {
        move |path: &mut Path| {
            path.rapid(from, RIM, 25.0);
            path.feed(from, RIM, 0.0);
            path.turn(from, RIM, 0.0, 400.0);
            path.turn(50.0, RIM, 0.0, 400.0 + 360.0 * (from - 50.0));
            path.turn(50.0, RIM, 0.0, 800.0 + 360.0 * (from - 50.0));
        }
    };
    assert_eq!(said(&p, &to_the_end(60.5)), [""; 0]);
    let rest = said(&p, &to_the_end(56.0));
    assert!(rest.len() == 1 && rest[0].starts_with("the bar is cut through 53.0 mm"), "{rest:?}");
}

/// Cut through once it is said by the step that did it, and not by one that goes over
/// the place again.
#[test]
fn a_place_cut_through_already_is_not_said_again() {
    let p = bar([faced_then_turned(), vec![to("t70", 70.0), facing("over", 1.0)]].concat());
    let t = run_with(&p, None, &mut Cache::default(), &groove(35.0, RIM, 0.0, 400.0));
    let kinds = |id: &str| step_of(&t, id).problems.iter().filter(|p| p.kind == ProblemKind::ToAxis).count();
    assert_eq!((kinds(TURNED), kinds("over")), (1, 0));
    assert!(t.files[0].problems.iter().any(|p| p.kind == ProblemKind::ToAxis));
}
