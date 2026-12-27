//! What a file that is given out says of the steps above it that turn the bar and whose own
//! files the lock holds back: it was checked on the bar as they cut it. In every file that is
//! given out, and in none that is held back itself. While the lock gives every file out, none
//! says anything of it. The rules are in `timeline/held_back.rs`.

use super::driven::facing;
use super::not_run_by_the_list::{held, list, with};
use super::turning_tasks::{lathe, part_off, to, Scene};
use super::*;
use crate::axis::{not_given_out, TURNING_CUTS_GIVEN_OUT};
use crate::sim::{ProblemKind, SimProblem};
use crate::timeline::{export_given, from_the_list, Cache, Timeline};

/// A facing of all the bar, `depth` deep.
fn flat(id: &str, depth: f64) -> Step {
    let mut step = Step { id: id.into(), name: id.into(), region_ids: Vec::new(), ..facing() };
    if let Task::Facing { depth: own, .. } = &mut step.task {
        *own = depth;
    }
    step
}

/// The line below `one` alone. Nothing once the lock gives such files out.
fn of(one: &str) -> String {
    let line = format!("\"{one}\" above is not given out, and this step was checked as if its file had been cut.");
    if TURNING_CUTS_GIVEN_OUT { String::new() } else { line }
}

fn all_of(names: &str) -> String {
    let line = format!("{names} above are not given out, and this step was checked as if their files had been cut.");
    if TURNING_CUTS_GIVEN_OUT { String::new() } else { line }
}

fn problem_of(one: &str) -> String {
    format!("\"{one}\" above has a problem, and this step was checked as if its file had been cut. Mend that step first.")
}

/// Each line that says on what a step was checked.
fn said(built: &Built) -> Vec<String> {
    built.warnings.iter().filter(|line| line.contains("was checked as if") || line.contains("not given out")).cloned().collect()
}

fn named(id: &str, line: String) -> Vec<String> {
    if line.is_empty() { Vec::new() } else { vec![format!("{id}: {line}")] }
}

fn saved(scene: &Scene, cache: &mut Cache, ids: &[&str]) -> Built {
    let ids: Vec<String> = ids.iter().map(|id| id.to_string()).collect();
    export_given(&scene.p, &ids, cache, &scene.parts).unwrap()
}

fn shown(scene: &Scene, cache: &mut Cache, id: &str) -> Built {
    from_the_list(&scene.p, id, cache, None, &scene.parts).unwrap().unwrap().preview.built
}

fn file(t: &Timeline, at: usize) -> &Built {
    t.files[at].built.as_ref().unwrap()
}

/// The flat at a slant between a profile and a parting off says it by itself, saved alone and
/// saved with another flat, whichever is asked for first. The files with a turning cut in
/// them say nothing of it, nor do the steps' files as the list keeps them, and the lines and
/// moves of a file are what they were.
#[test]
fn a_flat_below_a_profile_that_is_held_back_says_so() {
    let scene = held(-30.0, vec![with("turned", "t-endmill"), to("t", 37.5), flat("flat", 0.5), flat("deeper", 1.0), part_off("x", |_| ())]);
    let mut cache = Cache::default();
    let both = [named("flat", of("turned")), named("deeper", of("turned"))].concat();
    assert_eq!(said(&shown(&scene, &mut cache, "flat")).concat(), of("turned"));
    assert_eq!(said(&saved(&scene, &mut cache, &["flat"])), named("flat", of("turned")));
    assert_eq!(said(&saved(&scene, &mut cache, &["flat", "deeper"])), both);
    assert_eq!(said(&saved(&scene, &mut cache, &["flat", "x"])), [""; 0]);
    for id in ["turned", "x"] {
        assert_eq!(said(&shown(&scene, &mut cache, id)), [""; 0], "{id}");
        assert_eq!(said(&saved(&scene, &mut cache, &[id])), [""; 0], "{id}");
    }
    let t = list(&scene, &mut cache);
    assert_eq!((t.files.len(), said(file(&t, 0))), (1, Vec::new()));
    // A warning alone, and nothing is cut again for it.
    assert!(t.steps.iter().all(|went| went.errors.is_empty() && went.problems.is_empty()), "{:?}", t.files[0].problems);
    assert_eq!(cache.cuts, 4);
    assert_eq!(said(&saved(&scene, &mut Cache::default(), &["flat", "deeper"])), both);

    let own = t.steps[2].part.as_deref().unwrap().as_ref().unwrap();
    let alone = build_listed(&scene.p, "flat", Part::Pocket, None, None, &scene.parts).unwrap();
    let out = shown(&scene, &mut cache, "flat");
    assert_eq!(said(own), [""; 0]);
    assert_eq!((&out.gcode, &out.program.moves), (&own.gcode, &own.program.moves));
    assert_eq!((&own.gcode, &own.program.moves), (&alone.gcode, &alone.program.moves));
    // First of what it warns of, and the rest as it was.
    let first = usize::from(!TURNING_CUTS_GIVEN_OUT);
    assert_eq!(out.warnings[first..], own.warnings);
}

/// A step done by hand splits the list, and the later file holds no turning cut: it is given
/// out and says it. On the axis such a step is an inlay's, and is refused.
#[test]
fn a_later_file_of_a_list_split_by_hand_says_so() {
    let inlay = crate::project::tests::sample().steps.into_iter().find(|step| step.task.is_inlay()).unwrap();
    let glue = Step { id: "glue".into(), name: "glue".into(), region_ids: Vec::new(), task: Task::Glue { inlay_id: "inlay".into() }, ..facing() };
    let inlay = Step { id: "inlay".into(), name: "inlay".into(), region_ids: Vec::new(), ..inlay };
    let scene = held(0.0, vec![with("turned", "t-endmill"), inlay, glue, flat("flat", 0.5), flat("deeper", 1.0)]);
    let mut cache = Cache::default();
    let t = list(&scene, &mut cache);
    assert_eq!(t.files.len(), 2);
    assert!(t.files[1].complete && not_given_out(&file(&t, 1).gcode).is_none());
    assert_eq!(not_given_out(&file(&t, 0).gcode).is_some(), !TURNING_CUTS_GIVEN_OUT);
    assert_eq!(said(file(&t, 0)), [""; 0]);
    assert_eq!(said(file(&t, 1)), [named("flat", of("turned")), named("deeper", of("turned"))].concat());
    // From what is kept the same is said, once.
    assert_eq!(list(&scene, &mut cache), t);
}

/// Several above are named in one line. One with a problem of its own is named by that line
/// and not by this one, and comes to this one once it is mended.
#[test]
fn each_step_above_is_named_in_one_of_the_two_lines() {
    let scene = held(0.0, vec![with("one", "t-endmill"), with("two", "t-endmill"), with("three", "t-endmill"), flat("flat", 0.5)]);
    let mut cache = Cache::default();
    list(&scene, &mut cache);
    let lines = |found: &mut Cache| {
        let own = said(&shown(&scene, found, "flat"));
        let after_name: Vec<String> = own.iter().map(|line| format!("flat: {line}")).collect();
        assert_eq!(said(&saved(&scene, found, &["flat"])), after_name);
        own
    };
    let some = |all: [String; 2]| all.into_iter().filter(|line| !line.is_empty()).collect::<Vec<_>>();
    assert_eq!(lines(&mut cache), some([all_of("\"one\", \"two\" and \"three\""), String::new()]));
    for (planted, own) in [(0, "\"two\" and \"three\""), (1, "\"one\" and \"three\"")] {
        let mut found = cache.clone();
        found.kept_of(&scene.p, &scene.parts, planted).0.push(SimProblem::new(ProblemKind::Rapid, 1, "planted"));
        assert_eq!(lines(&mut found), some([all_of(own), problem_of(["one", "two"][planted])]));
        found.kept_of(&scene.p, &scene.parts, planted).0.clear();
        assert_eq!(lines(&mut found), lines(&mut cache));
    }
    let mut found = cache.clone();
    (0..3).for_each(|index| found.kept_of(&scene.p, &scene.parts, index).0.push(SimProblem::new(ProblemKind::Rapid, 1, "planted")));
    assert_eq!(lines(&mut found).len(), 1);
}

/// A turning step that is refused, suppressed or stopped by an internal error cut nothing: it
/// is not named, beside one that is.
#[test]
fn a_step_that_cut_nothing_is_not_named() {
    let refused = lathe("one", |task| task.clearing_tool_ids.clear());
    for how in ["refused", "suppressed", "stopped"] {
        let one = if how == "refused" { refused.clone() } else { with("one", "t-endmill") };
        let mut scene = held(0.0, vec![one, with("two", "t-endmill"), flat("flat", 0.5)]);
        scene.p.steps[0].suppressed = how == "suppressed";
        let mut cache = Cache::default();
        if how == "stopped" {
            list(&scene, &mut cache);
            cache.no_angle_said("one");
            assert!(list(&scene, &mut cache).steps[0].errors[0].starts_with("Internal error: "));
        }
        assert_eq!(said(&shown(&scene, &mut cache, "flat")).concat(), of("two"), "{how}");
        assert_eq!(said(&saved(&scene, &mut cache, &["flat"])), named("flat", of("two")), "{how}");
    }
}

/// A flat above the profile, a suppressed flat shown as if it were in the list, and lists
/// with no turning step: on the bar and on the bed.
#[test]
fn only_a_step_below_one_says_it() {
    let mut scene = held(0.0, vec![flat("above", 0.5), with("turned", "t-endmill"), flat("below", 1.0)]);
    let mut cache = Cache::default();
    assert_eq!(said(&shown(&scene, &mut cache, "above")), [""; 0]);
    assert_eq!(said(&saved(&scene, &mut cache, &["above", "below"])), named("below", of("turned")));
    scene.p.steps[2].suppressed = true;
    assert_eq!(said(&shown(&scene, &mut cache, "below")).concat(), of("turned"));

    let mut scene = held(0.0, vec![flat("one", 0.5), flat("two", 1.0)]);
    for on_bed in [false, true] {
        if on_bed {
            scene.p.base.held = crate::axis::Held::Bed;
        }
        let mut cache = Cache::default();
        let t = list(&scene, &mut cache);
        assert_eq!((t.files.len(), said(file(&t, 0))), (1, Vec::new()));
        assert_eq!(saved(&scene, &mut cache, &["one", "two"]).warnings, file(&t, 0).warnings);
        assert_eq!(said(&saved(&scene, &mut cache, &["two"])), [""; 0]);
    }
}
