//! A facing that cuts into a part, in one list with a step that cuts into it as
//! the bar turns: each keeps its own finding, under its own name and with its own
//! step, whichever of them comes first.

use super::*;
use crate::timeline::facing_into::tests::{named, said};

/// How far the part reaches from the axis: turned to 7, it is cut into by 0.5.
const PART: f64 = 7.5;
/// How far the facing goes into it.
const PAST: f64 = 0.3;

/// The facing `f` with the bar at `degrees`, `past` below the part's top there,
/// before or after the step that turns the bar; a corner is faced at a slant first, so
/// that the bar is laid from the axis.
fn list(degrees: f64, past: f64, first: bool) -> (Project, Maps) {
    let (s, c) = degrees.to_radians().sin_cos();
    let top = (DEEP / 2.0 * s.abs() + THICK / 2.0 * c.abs()) - PART;
    let own = [to("a", degrees), facing("f", top + past)];
    let turning = [to("t0", 0.0), pocket(TURNED, WIDE, 1.0)];
    let slant = vec![to("s", 337.5), facing("corner", 1.0)];
    let steps = [slant, if first { [own, turning] } else { [turning, own] }.concat()].concat();
    with_part(bar(steps), &prism(&round(PART), [20.0, 50.0]))
}

/// Each of the two has its own cut, in its own line, words and place in the summary.
fn told(t: &Timeline, degrees: f64, why: &str) {
    let part = &t.models[0];
    // The facing's, in the step's line, in what it says, for the part and for its side.
    let (went, line) = (step_of(t, "f"), said(t, "f"));
    let cut = went.against[0].cut_into.unwrap_or_else(|| panic!("{why}: not found"));
    assert!((cut.most - PAST).abs() < 5e-3 && went.against[0].round == TookRound::default(), "{why}: {:?}", went.against);
    assert_eq!(line.len(), 1, "{why}: {line:?}");
    assert_eq!(named(&line[0]).is_some(), degrees % 90.0 == 0.0, "{why}: {line:?}");
    let faced = part.faced.as_ref().unwrap();
    assert_eq!((faced.step_id.as_str(), faced.found), ("f", cut), "{why}");
    let sides: Vec<_> = part.turned.sides.iter().filter_map(|side| side.faced.as_ref()).collect();
    assert_eq!(sides, [faced], "{why}");
    // The turning step's, the same.
    let (went, line) = (step_of(t, TURNED), said(t, TURNED));
    let round = cut_round(t).unwrap_or_else(|| panic!("{why}: not found as it turned"));
    assert!((round.most - 0.5).abs() < 3e-3, "{why}: {round:?}");
    assert_eq!((went.against[0].cut_into, line), (None, vec![round.said("knob")]), "{why}");
    assert_eq!(part.round.drawn_round, Some(RoundBy { cut: round, step_id: TURNED.into() }), "{why}");
    // And nothing of either under any other name.
    assert_eq!((&part.tied, &part.drawn, &part.round.tied_round, &part.round.not_checked_round_steps), (&None, &None, &None, &vec![]), "{why}");
    assert!(part.turned.sides.iter().all(|side| side.tied.is_none() && side.drawn.is_none()), "{why}: {:?}", part.turned.sides);
    let page = serde_json::to_value(part).unwrap();
    assert_eq!((&page["faced"]["stepId"], &page["drawnRound"]["stepId"]), (&"f".into(), &TURNED.into()), "{why}");
}

/// The list, the facing first or last, taken through with the bar turned to `radius`.
fn went(degrees: f64, past: f64, first: bool, radius: f64) -> Timeline {
    let (p, maps) = list(degrees, past, first);
    let t = run_with(&p, Some(&maps), &mut Cache::default(), &turned(radius, 34.0, 36.0));
    went_well(&t);
    t
}

fn each_keeps_its_own(degrees: f64, first: bool) {
    let why = format!("{degrees}, the facing first: {first}");
    let t = went(degrees, PAST, first, 7.0);
    told(&t, degrees, &why);
    // The depth it names is clear of the part, in this list too.
    let top = THICK / 2.0 - PART;
    if let Some(depth) = named(&said(&t, "f")[0]) {
        assert!(depth > top - 0.03 && depth <= top + 1e-4, "{why}: {depth}");
        let t = went(degrees, depth - top, first, 7.0);
        assert_eq!((step_of(&t, "f").against[0].cut_into, &t.models[0].faced), (None, &None), "{why}: {depth}");
        assert_eq!(t.models[0].round.drawn_round.as_ref().unwrap().step_id, TURNED, "{why}");
    }
}

#[test]
fn a_facing_at_0_and_then_a_step_that_turns_each_keep_their_own_cut() {
    each_keeps_its_own(0.0, true);
}

#[test]
fn a_step_that_turns_and_then_a_facing_at_0_each_keep_their_own_cut() {
    each_keeps_its_own(0.0, false);
}

#[test]
fn a_facing_at_a_slant_and_then_a_step_that_turns_each_keep_their_own_cut() {
    each_keeps_its_own(30.0, true);
}

#[test]
fn a_step_that_turns_and_then_a_facing_at_a_slant_each_keep_their_own_cut() {
    each_keeps_its_own(30.0, false);
}

/// Where only one of the two cuts into the part, the other is told of nothing.
#[test]
fn neither_is_told_of_what_the_other_cut_alone() {
    let t = went(30.0, -0.02, false, 7.0);
    assert_eq!((&t.models[0].faced, step_of(&t, "f").against[0].cut_into, said(&t, "f")), (&None, None, vec![]));
    assert_eq!(t.models[0].round.drawn_round.as_ref().unwrap().step_id, TURNED);
    let t = went(30.0, PAST, false, PART + 0.02);
    assert_eq!((cut_round(&t), &t.models[0].round.drawn_round, said(&t, TURNED)), (None, &None, vec![]));
    assert_eq!(t.models[0].faced.as_ref().unwrap().step_id, "f");
}

/// The list's one file, with both steps in it, comes out the same twice.
#[test]
fn a_file_with_both_is_the_same_twice() {
    let file = || went(0.0, PAST, false, 7.0).files[0].built.as_ref().unwrap().gcode.clone();
    let first = file();
    assert!(first.contains("G93"));
    assert_eq!(first, file());
}

/// With the part's lines round the bar not at hand, the turning step is named as not
/// checked and the facing's cut is said as ever.
#[test]
fn a_facings_cut_is_said_beside_a_turning_step_not_checked() {
    let (p, maps) = list(0.0, PAST, false);
    let placed = p.design.as_ref().unwrap().models[0].clone();
    let part: Vec<Triangle> = prism(&round(PART), [20.0, 50.0]).iter().map(|t| t.map(|[x, y, z]| [x, y + DEEP / 2.0, z + THICK / 2.0])).collect();
    let mut without = maps_of(&p, &[(1, part.clone())]);
    give(&mut without, &p, &part, &placed);
    let key = round_key(&p, &placed).unwrap();
    assert!(maps.get(&key).is_some() && without.get(&key).is_none());
    let t = run_with(&p, Some(&without), &mut Cache::default(), &turned(7.0, 34.0, 36.0));
    let part = &t.models[0];
    assert_eq!((part.faced.as_ref().unwrap().step_id.as_str(), part.round.not_checked_round_steps.as_slice()), ("f", &[TURNED.to_string()][..]));
    assert_eq!((said(&t, "f").len(), said(&t, TURNED).len(), &part.drawn, &part.round.drawn_round), (1, 0, &None, &None));
    assert!(step_of(&t, TURNED).against[0].round.not_checked_round && !step_of(&t, "f").against[0].round.not_checked_round);
}
