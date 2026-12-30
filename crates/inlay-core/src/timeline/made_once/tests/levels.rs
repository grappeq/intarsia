//! Where a level of an outline starts hangs on what other steps leave on the floor round it:
//! its own step is made again as those change, whether the levels have keys or not.

use super::*;
use crate::build::tests::a_level_in_an_l;
use crate::project::LevelEnds;

/// `lists`, of which each cuts step `id` otherwise than the first, through one cache. The
/// first is one list, and the rest what becomes of it.
fn each_cuts_otherwise(lists: &[(&str, Project)], id: &str, parts: &Parts, what: &str) {
    let gcode = |p: &Project| build::build_given(p, id, Part::Pocket, None, None, parts).unwrap().gcode;
    let first = gcode(&lists[0].1);
    for (name, p) in &lists[1..] {
        assert_ne!(gcode(p), first, "{what}, {name}: nothing changes");
    }
    through(lists, parts, what);
    // And from what each became to each of the others.
    through(&lists[1..], parts, what);
}

fn leave(s: &mut Step, leave: f64) {
    s.from_model.as_mut().unwrap().leave = leave;
}

/// A part from before version 10, whose levels have no keys: two pockets on its outline, of
/// which one leaves half a millimetre on the floors. The two, and the project with others.
fn no_keys() -> (Step, Step, impl Fn(Vec<Step>) -> Project, Parts) {
    let (p, parts) = golden("down-to-the-part-without-its-part");
    let of = |id: &str| p.steps.iter().find(|s| s.id == id).unwrap().clone();
    let (mut other, own) = (of("m-pocket"), of("m-lost"));
    leave(&mut other, 0.5);
    let outline = own.region_ids.iter().find(|id| other.region_ids.contains(id)).unwrap();
    let areas = p.design.as_ref().unwrap().regions.iter().find(|r| r.id == *outline).unwrap().feature.as_ref().unwrap().areas.clone();
    assert!(areas.iter().all(|area| area.key.is_empty()) && areas.len() > 1);
    (other, own, move |steps| Project { steps, ..p.clone() }, parts)
}

#[test]
fn a_pocket_on_levels_without_keys_follows_what_another_leaves_until_it_is_deleted() {
    let (other, own, of_steps, parts) = no_keys();
    let both = of_steps(vec![other, own.clone()]);
    let lists = [
        ("both", both.clone()),
        ("the other deleted", of_steps(vec![own])),
        ("the other leaving more", with(&both, 0, |s| leave(s, 0.8))),
    ];
    each_cuts_otherwise(&lists, "m-lost", &parts, "no keys");
}

#[test]
fn a_pocket_on_levels_without_keys_follows_another_put_above_or_below_it() {
    let (other, own, of_steps, parts) = no_keys();
    let lists = [("alone", of_steps(vec![own.clone()])), ("one above", of_steps(vec![other.clone(), own.clone()])), ("one below", of_steps(vec![own, other]))];
    each_cuts_otherwise(&lists, "m-lost", &parts, "no keys");
}

/// What may change nothing of its cuts is as built now too.
#[test]
fn a_pocket_on_levels_without_keys_is_as_built_now_once_another_is_moved_or_suppressed() {
    let (other, own, of_steps, parts) = no_keys();
    let both = of_steps(vec![other.clone(), own.clone()]);
    let lists = [
        ("both", both.clone()),
        ("the other suppressed", with(&both, 0, |s| s.suppressed = true)),
        ("the other moved", of_steps(vec![own, other])),
        ("the other leaving nothing", with(&both, 0, |s| leave(s, 0.0))),
    ];
    through(&lists, &parts, "no keys");
}

/// Levels with keys, one round the other, each by a step of its own. The inner one starts
/// where the other leaves the floor over it: typed to end short of it, leaving some on it, or
/// not there.
#[test]
fn a_pocket_on_a_level_with_a_key_follows_what_another_leaves() {
    let (both, outline, outer) = a_level_in_an_l();
    let of_steps = |steps: Vec<Step>| Project { steps, ..both.clone() };
    let (a, b) = (both.steps[0].clone(), both.steps[1].clone());
    let typed = |depth: f64| {
        let end = LevelEnds { start: None, depth: Some(depth) };
        with(&both, 0, |s| s.from_model.as_mut().unwrap().level_cuts = [(outline, [(outer.clone(), end)].into())].into())
    };
    let lists = [
        ("both", both.clone()),
        ("the other typed short", typed(2.6)),
        ("shorter", typed(1.9)),
        ("the other leaving some", with(&both, 0, |s| leave(s, 0.5))),
        ("the other deleted", of_steps(vec![b.clone()])),
        ("the other suppressed", with(&both, 0, |s| s.suppressed = true)),
        ("the other moved", of_steps(vec![b, a])),
    ];
    each_cuts_otherwise(&lists, "b", &Parts::none(), "keys");
    let rest = [("both", both.clone()), ("the other renamed", with(&both, 0, |s| s.name = "Otherwise".into()))];
    through(&rest, &Parts::none(), "keys");
}
