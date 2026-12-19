//! What the list keeps of the files after a turn on a locator hole, and of
//! pin holes, is not kept past a change they hang on.

use super::*;

/// Every file the list made, with its errors, and what each step said.
fn made(t: &Timeline) -> Vec<String> {
    let files = t.files.iter().map(|f| {
        format!("{:?} {:?} {:?}", f.step_ids, f.errors, f.built.as_ref().map(|b| (&b.file_name, &b.gcode, &b.before)))
    });
    let parts = t.parts.iter().map(|f| format!("{} {:?} {:?}", f.step_id, f.errors, f.built.as_ref().map(|b| &b.gcode)));
    let steps = t.steps.iter().map(|s| format!("{} {:?} {:?}", s.step_id, s.problems, s.errors));
    files.chain(parts).chain(steps).collect()
}

/// After `first`, the list of `then` with what it kept is as it is from
/// nothing.
fn holds(first: &Project, then: &Project, what: &str) {
    let mut cache = Cache::default();
    let before = timeline_with(first, &mut cache, None).unwrap();
    let warm = timeline_with(then, &mut cache, None).unwrap();
    let cold = through(then);
    assert_eq!(made(&warm), made(&cold), "{what}");
    assert_ne!(made(&before), made(&cold), "{what}: nothing changed");
}

fn located() -> Project {
    plate(vec![
        locate("l", vec![2, 3], With::Probe, "t-d6"),
        pocket("a", 0, 1.0),
        turned("t", Axis::Y, 2, Some(3)),
        pocket("b", 0, 1.5),
    ])
}

fn set_origin(p: &Project, origin: Option<TurnOrigin>) -> Project {
    let mut p = p.clone();
    let Task::Turn(turn) = &mut p.steps[2].task else { panic!() };
    turn.origin = origin;
    p
}

#[test]
fn a_changed_or_removed_turn_origin_is_built_anew() {
    let p = located();
    holds(&p, &set_origin(&p, None), "removed");
    holds(&set_origin(&p, None), &p, "added");
    holds(&p, &set_origin(&p, Some(TurnOrigin { hole: 3, second: Some(2) })), "the other hole");
    holds(&p, &set_origin(&p, Some(TurnOrigin { hole: 2, second: None })), "no second");
    holds(&p, &set_origin(&p, Some(TurnOrigin { hole: 2, second: Some(2) })), "refused");
}

#[test]
fn a_change_of_the_locator_holes_is_built_anew_after_the_turn() {
    let p = located();
    let mut wider = p.clone();
    let Task::Locate(l) = &mut wider.steps[0].task else { panic!() };
    l.diameter = 8.0;
    l.tool_id = Some("t-endmill".into());
    holds(&p, &wider, "wider");
    let mut blind = p.clone();
    let Task::Locate(l) = &mut blind.steps[0].task else { panic!() };
    l.depth = Some(3.0);
    holds(&p, &blind, "blind");
    let mut moved = p.clone();
    let circle = moved.design.as_mut().unwrap().regions.iter_mut().find(|r| r.id == 2).unwrap();
    circle.outer.iter_mut().for_each(|v| v[0] += 4.0);
    holds(&p, &moved, "moved");
}

#[test]
fn pin_holes_follow_the_turn_below_them_and_the_files_after_it_their_name() {
    let pins = |about| {
        plate(vec![locate("p", vec![4], With::Pins, "t-d41"), pocket("a", 0, 1.0), turn("t", about), pocket("b", 0, 1.0)])
    };
    holds(&pins(Axis::Y), &pins(Axis::X), "the other axis");
    let mut renamed = pins(Axis::Y);
    renamed.steps[0].name = "Dowels".into();
    holds(&pins(Axis::Y), &renamed, "renamed");
    let mut no_turn = pins(Axis::Y);
    no_turn.steps[2].suppressed = true;
    holds(&pins(Axis::Y), &no_turn, "no turn");
}
