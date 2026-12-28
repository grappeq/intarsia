//! What a file says of the steps above its own that turn the bar and are not in it: its steps
//! were checked on the bar as those cut it. In every way to a file, and not where the file has
//! them too. The rules are in `timeline/not_in_the_file.rs`.

use super::driven::{facing, hole_of, holed_at};
use super::not_run_by_the_list::{held, list, with};
use super::turning_tasks::{lathe, part_off, to, Far, Scene};
use super::*;
use crate::axis::BarShape;
use crate::lathe::tests::shapes::turned;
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

/// The line below `one` alone.
fn of(one: &str) -> String {
    format!("\"{one}\" above is not in this file, and this step was checked as if it had been cut. Run its file first.")
}

fn all_of(names: &str) -> String {
    format!("{names} above are not in this file, and this step was checked as if they had been cut. Run their files first.")
}

fn problem_of(one: &str) -> String {
    format!("\"{one}\" above has a problem, and this step was checked as if its file had been cut. Mend that step first.")
}

/// Each line that says on what a step was checked.
fn said(built: &Built) -> Vec<String> {
    built.warnings.iter().filter(|line| line.contains("was checked as if")).cloned().collect()
}

fn named(id: &str, line: String) -> String {
    format!("{id}: {line}")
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

/// A drilling that starts 2 deep, where the profile above turned the bar away: with the
/// profile not cut its rapid down goes through the bar, and its moves are the same. Saved
/// alone it says so, and saved with the profile, or in the list's file, it does not.
#[test]
fn a_drilling_saved_without_the_profile_above_it_says_so() {
    let mut hole = hole_of(5.0);
    let Task::Drill { start_depth, .. } = &mut hole.task else { panic!() };
    *start_depth = 2.0;
    let mut scene = holed_at(held(-30.0, vec![with("turned", "t-endmill"), hole]), [25.0, 7.0]);
    scene.p.tools.push(twist_drill());
    let mut cache = Cache::default();
    let alone = saved(&scene, &mut cache, &["x"]);
    assert_eq!(alone.warnings[0], named("x", of("turned")));
    assert_eq!(said(&alone).len(), 1);
    assert_eq!(said(&saved(&scene, &mut cache, &["turned", "x"])), [""; 0]);
    let t = list(&scene, &mut cache);
    assert_eq!((t.files.len(), t.files[0].complete, said(file(&t, 0))), (1, true, vec![]));
    assert!(t.steps.iter().all(|went| went.errors.is_empty() && went.problems.is_empty()), "{:?}", t.files[0].problems);

    scene.p.steps[0].suppressed = true;
    let mut cache = Cache::default();
    let t = list(&scene, &mut cache);
    assert_eq!(t.steps[1].problems.iter().map(|problem| problem.kind).collect::<Vec<_>>(), [ProblemKind::Rapid]);
    let without = saved(&scene, &mut cache, &["x"]);
    assert_eq!(without.program.moves, alone.program.moves);
    assert_eq!(said(&without), [""; 0]);
}

/// A flat at a slant between a profile and a parting off, and the parting off itself, which
/// was cut on the bar the profile left. Whichever is asked for first, and a file's lines and
/// moves are what they were.
#[test]
fn each_file_without_the_profile_says_so() {
    let scene = held(-30.0, vec![with("turned", "t-endmill"), to("t", 37.5), flat("flat", 0.5), flat("deeper", 1.0), part_off("x", |_| ())]);
    let mut cache = Cache::default();
    for id in ["flat", "deeper", "x"] {
        assert_eq!(said(&shown(&scene, &mut cache, id)), [of("turned")], "{id}");
        assert_eq!(said(&saved(&scene, &mut cache, &[id])), [named(id, of("turned"))], "{id}");
    }
    let both = ["flat", "x"].map(|id| named(id, of("turned")));
    assert_eq!(said(&saved(&scene, &mut cache, &["flat", "x"])), both);
    assert_eq!(said(&saved(&scene, &mut Cache::default(), &["flat", "x"])), both);
    assert_eq!(said(&shown(&scene, &mut cache, "turned")), [""; 0]);
    for ids in [&["turned"][..], &["turned", "deeper"], &["turned", "flat", "deeper", "x"]] {
        assert_eq!(said(&saved(&scene, &mut cache, ids)), [""; 0], "{ids:?}");
    }
    let t = list(&scene, &mut cache);
    assert_eq!((t.files.len(), t.files[0].complete, said(file(&t, 0))), (1, true, vec![]));
    // Cut on the bar as the profile turned it, once, and with no problem found.
    assert!(t.steps.iter().all(|went| went.errors.is_empty() && went.problems.is_empty()), "{:?}", t.files[0].problems);
    assert!(t.snapshots[1] != t.snapshots[0]);
    assert_eq!(cache.cuts, 4);

    let own = t.steps[2].part.as_deref().unwrap().as_ref().unwrap();
    let alone = build_listed(&scene.p, "flat", Part::Pocket, None, None, &scene.parts).unwrap();
    let out = shown(&scene, &mut cache, "flat");
    assert_eq!((&out.gcode, &out.program.moves), (&own.gcode, &own.program.moves));
    assert_eq!((&own.gcode, &own.program.moves), (&alone.gcode, &alone.program.moves));
    // First of what it warns of, and the rest as it was.
    assert_eq!(said(own), [""; 0]);
    assert_eq!(out.warnings[1..], own.warnings);
}

/// A parting off above, of the part further out: the profile nearer the chuck was checked
/// with its slot there. With two above, the one that is in the file is not named.
#[test]
fn a_parting_off_above_is_named_too() {
    let part = turned(&[[0.0, 5.0], [12.0, 5.0]], 48);
    let bar = Scene::bar_of(BarShape::Round, Far::Free, [66.0, 14.0]).with(&part, 18.0, [0.0; 2]).with(&part, 45.0, [0.0; 2]);
    let scene = bar.steps(vec![lathe("far", |task| task.model = 2), part_off("off", |task| task.model = 2), lathe("near", |task| (task.model, task.to) = (1, Some(10.0)))]);
    let mut cache = Cache::default();
    let t = list(&scene, &mut cache);
    assert!(t.steps.iter().all(|went| went.errors.is_empty() && went.problems.is_empty()), "{:?}", t.steps.iter().map(|went| (&went.errors, &went.problems)).collect::<Vec<_>>());
    assert_eq!(said(&saved(&scene, &mut cache, &["near"])), [named("near", all_of("\"far\" and \"off\""))]);
    assert_eq!(said(&saved(&scene, &mut cache, &["far", "near"])), [named("near", of("off"))]);
    assert_eq!(said(&shown(&scene, &mut cache, "off")), [of("far")]);
}

/// A step done by hand splits the list, and the later file does not have the profile. On the
/// axis such a step is an inlay's, and is refused.
#[test]
fn a_later_file_of_a_list_split_by_hand_says_so() {
    let inlay = crate::project::tests::sample().steps.into_iter().find(|step| step.task.is_inlay()).unwrap();
    let glue = Step { id: "glue".into(), name: "glue".into(), region_ids: Vec::new(), task: Task::Glue { inlay_id: "inlay".into() }, ..facing() };
    let inlay = Step { id: "inlay".into(), name: "inlay".into(), region_ids: Vec::new(), ..inlay };
    let scene = held(0.0, vec![with("turned", "t-endmill"), inlay, glue, flat("flat", 0.5), flat("deeper", 1.0)]);
    let mut cache = Cache::default();
    let t = list(&scene, &mut cache);
    assert_eq!((t.files.len(), t.files[1].complete), (2, true));
    assert_eq!(said(file(&t, 0)), [""; 0]);
    assert_eq!(said(file(&t, 1)), ["flat", "deeper"].map(|id| named(id, of("turned"))));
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
        let after_name: Vec<String> = own.iter().map(|line| named("flat", line.clone())).collect();
        assert_eq!(said(&saved(&scene, found, &["flat"])), after_name);
        own
    };
    assert_eq!(lines(&mut cache), [all_of("\"one\", \"two\" and \"three\"")]);
    for (planted, own) in [(0, "\"two\" and \"three\""), (1, "\"one\" and \"three\"")] {
        let mut found = cache.clone();
        found.kept_of(&scene.p, &scene.parts, planted).0.push(SimProblem::new(ProblemKind::Rapid, 1, "planted"));
        assert_eq!(lines(&mut found), [all_of(own), problem_of(["one", "two"][planted])]);
        found.kept_of(&scene.p, &scene.parts, planted).0.clear();
        assert_eq!(lines(&mut found), lines(&mut cache));
    }
    let mut found = cache.clone();
    (0..3).for_each(|index| found.kept_of(&scene.p, &scene.parts, index).0.push(SimProblem::new(ProblemKind::Rapid, 1, "planted")));
    let all = lines(&mut found);
    assert!(all.len() == 1 && all[0].contains(" above have problems, "), "{all:?}");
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
        assert_eq!(said(&shown(&scene, &mut cache, "flat")), [of("two")], "{how}");
        assert_eq!(said(&saved(&scene, &mut cache, &["flat"])), [named("flat", of("two"))], "{how}");
    }
}

/// A flat above the profile, a suppressed flat shown as if it were in the list, and lists
/// with no turning step: on the bar and on the bed.
#[test]
fn only_a_step_below_one_says_it() {
    let mut scene = held(0.0, vec![flat("above", 0.5), with("turned", "t-endmill"), flat("below", 1.0)]);
    let mut cache = Cache::default();
    assert_eq!(said(&shown(&scene, &mut cache, "above")), [""; 0]);
    assert_eq!(said(&saved(&scene, &mut cache, &["above", "below"])), [named("below", of("turned"))]);
    scene.p.steps[2].suppressed = true;
    assert_eq!(said(&shown(&scene, &mut cache, "below")), [of("turned")]);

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

/// A pocket of what is left that finds nothing below the profile has a file that turns no A,
/// none to run: it says nothing of the profile.
#[test]
fn a_file_that_is_none_to_run_says_nothing_of_it() {
    let mut left = crate::turn::tests::pocket("left", 0, 0.5);
    let Task::Pocket { rest, .. } = &mut left.task else { panic!() };
    *rest = true;
    let scene = held(0.0, vec![flat("flat", 0.5), with("turned", "t-endmill"), left]);
    let mut cache = Cache::default();
    let own = shown(&scene, &mut cache, "left");
    assert!(crate::axis::not_to_run(scene.p.base.held, &own).is_some());
    assert_eq!(said(&own), [""; 0]);
}
