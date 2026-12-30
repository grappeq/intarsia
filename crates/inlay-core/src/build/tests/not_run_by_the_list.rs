//! What a lathe profile whose file is not to be run, as only the simulation finds, leaves to
//! the steps below it, besides that they were checked as if it had been
//! (`checked_as_if_cut`): the same as one that gives no file (`refused_by_moves`). In the
//! list, in the files saved from it and in a step shown by itself. The rules are in
//! `timeline/not_run.rs`.

use super::super::counts::MADE_TO_ASK;
use super::driven::{facing, hole_of, of, out, sticks, two};
use super::driven_stems::{into_far, stems, stepped_far};
use super::lathe_roughed::mill_of;
use super::parts_above::with_askew;
use super::turning_tasks::{lathe, part_off, to, Far, Scene};
use super::*;
use crate::axis::BarShape;
use crate::lathe::tests::shapes::turned;
use crate::sim::{ProblemKind, SimProblem};
use crate::timeline::{export_given, from_the_list, timeline_given, Cache, Timeline};

/// A part of 6 set straight by `turn` on a bar of 46 whose far end is free, under a collet of
/// 8, with a bit so short that the collet comes down on the bar beside the part.
pub(super) fn held(turn: f64, steps: Vec<Step>) -> Scene {
    let bar = Scene::bar_of(BarShape::Round, Far::Free, [46.0, 14.0]);
    let mut scene = with_askew(bar, &turned(&[[0.0, 5.0], [6.0, 5.0]], 48), turn, 22.0);
    crate::axis::tests::over_the_bit(&mut scene.p, 8.0, 40.0, 8.0);
    scene.p.tools.push(Tool { id: "stub".into(), length: Some(5.0), flute_length: Some(4.5), ..mill_of("", 3.175) });
    scene.steps(steps)
}

pub(super) fn with(id: &str, tool: &str) -> Step {
    lathe(id, |task| task.clearing_tool_ids = vec![tool.into()])
}

pub(super) fn list(scene: &Scene, cache: &mut Cache) -> Timeline {
    timeline_given(&scene.p, cache, None, &scene.parts).unwrap()
}

/// What the file of step `index` warns of.
pub(super) fn warned(t: &Timeline, index: usize) -> Vec<String> {
    t.steps[index].part.as_deref().unwrap().as_ref().unwrap().warnings.clone()
}

fn of_the_bar(lines: &[String]) -> Vec<String> {
    lines.iter().filter(|line| line.contains(" sticks out ")).cloned().collect()
}

/// The bar of [`held`] past its neck.
fn all_of_it() -> String {
    out("The bar", "27.97", "2")
}

/// A holder that only the simulation finds to hit the bar: in the list, in the list's file,
/// in one saved for the parting off alone and for both, and in the step shown by itself,
/// whichever is asked for first. The stock is cut with each step once.
#[test]
fn a_holder_that_hits_leaves_the_bar_standing_for_the_step_below() {
    let scene = held(-30.0, vec![with("turned", "stub"), part_off("x", |_| ())]);
    // Built by itself the profile has a file, and nothing is known of the holder.
    assert!(of(&scene, "turned").is_ok());
    assert_eq!(sticks(&scene, "x"), [""; 0]);

    let mut cache = Cache::default();
    let mut saved = |ids: &[&str]| {
        let ids: Vec<String> = ids.iter().map(|id| id.to_string()).collect();
        of_the_bar(&export_given(&scene.p, &ids, &mut cache, &scene.parts).unwrap().warnings)
    };
    let named = [format!("x: {}", all_of_it())];
    assert_eq!(saved(&["x"]), named);
    assert_eq!(saved(&["turned", "x"]), named);
    assert_eq!(saved(&["turned"]), [""; 0]);

    let t = list(&scene, &mut cache);
    assert!(t.steps[0].errors.is_empty() && t.steps[0].part.as_deref().unwrap().is_ok());
    assert!(t.steps[0].problems.iter().any(|problem| problem.kind == ProblemKind::StickOut), "{:?}", t.steps[0].problems);
    assert_eq!(of_the_bar(&warned(&t, 1)), [all_of_it()]);
    let file = t.files[0].built.as_ref().unwrap();
    assert_eq!(of_the_bar(&file.warnings), named);
    let shown = from_the_list(&scene.p, "x", &mut cache, None, &scene.parts).unwrap().unwrap();
    assert_eq!(of_the_bar(&shown.preview.built.warnings), [all_of_it()]);
    assert_eq!(cache.cuts, 2);

    // Its moves are those it has with nothing wrong above it, and it is the same file twice.
    let x = t.steps[1].part.as_deref().unwrap().as_ref().unwrap();
    let alone = build_listed(&scene.p, "x", Part::Pocket, None, None, &scene.parts).unwrap();
    assert_eq!(x.program.moves, alone.program.moves);
    let mut anew = cache.clone();
    anew.drop_builds();
    assert_eq!(list(&scene, &mut anew), t);
}

/// An ordinary list says nothing of it, simulates each step once, keeps one file for each
/// and makes no moves only to ask. With a problem of any kind put to the profile the parting
/// off warns, and nothing is cut again; a problem of the flat's is nothing to it.
#[test]
fn an_ordinary_list_says_nothing_and_any_problem_counts() {
    let steps = vec![with("turned", "t-endmill"), to("t", 37.5), Step { id: "flat".into(), ..facing() }, part_off("x", |_| ())];
    let mut scene = held(0.0, steps);
    scene.p.steps[2].region_ids = Vec::new();
    let (asked, mut cache) = (MADE_TO_ASK.get(), Cache::default());
    let ordinary = list(&scene, &mut cache);
    assert!(ordinary.steps.iter().all(|went| went.errors.is_empty() && went.problems.is_empty()), "{:?}", ordinary.files[0].problems);
    assert_eq!(of_the_bar(&warned(&ordinary, 3)), [""; 0]);
    assert_eq!(of_the_bar(&ordinary.files[0].built.as_ref().unwrap().warnings), [""; 0]);
    assert_eq!((cache.cuts, cache.files_kept(), MADE_TO_ASK.get()), (3, 3, asked));

    use ProblemKind::*;
    for kind in [Rapid, Bottom, Flutes, Shank, NoTool, StickOut, GluedIn, Turning, ToAxis, ThinNeck] {
        let mut found = cache.clone();
        found.kept_of(&scene.p, &scene.parts, 0).0.push(SimProblem::new(kind, 1, "planted"));
        let t = list(&scene, &mut found);
        assert_eq!(of_the_bar(&warned(&t, 3)), [all_of_it()], "{kind:?}");
        // The flat says that it was checked as if the profile had been cut, and no more.
        assert_eq!(warned(&t, 2)[1..], warned(&ordinary, 2), "{kind:?}");
        // Asked again, the file is the one that is kept.
        let again = list(&scene, &mut found);
        assert!(std::rc::Rc::ptr_eq(again.steps[3].part.as_ref().unwrap(), t.steps[3].part.as_ref().unwrap()));
        assert_eq!((found.cuts, MADE_TO_ASK.get()), (3, asked));
        // And the finding gone, so is what was said for it.
        found.kept_of(&scene.p, &scene.parts, 0).0.clear();
        assert_eq!(list(&scene, &mut found), ordinary);
    }
    let mut found = cache.clone();
    found.kept_of(&scene.p, &scene.parts, 2).0.push(SimProblem::new(Rapid, 1, "planted"));
    assert_eq!(of_the_bar(&warned(&list(&scene, &mut found), 3)), [""; 0]);

    // A bit too short for the profile that the list puts on the parting off, which asks more
    // of it: the profile's own file is not to be run either.
    for (least, said) in [(50.0, vec![all_of_it()]), (20.0, vec![])] {
        let mut found = cache.clone();
        for (index, least) in [(0, least), (3, 60.0)] {
            found.kept_of(&scene.p, &scene.parts, index).1.iter_mut().for_each(|held| held.least = least);
        }
        let t = list(&scene, &mut found);
        assert!(t.steps[0].problems.is_empty() && !t.steps[3].problems.is_empty());
        assert_eq!(of_the_bar(&warned(&t, 3)), said);
    }
}

/// Two profiles of a part, the last not to be run: a cut clear of its thinner stem and into
/// the one that is there says so, in the step's file and in a saved one.
#[test]
fn a_stem_of_a_file_not_to_be_run_hides_none_that_is_there() {
    let by = |id: &str, tool: &str| lathe(id, |task| task.clearing_tool_ids = vec![tool.into()]);
    // 2.6 over the axis: the one is 2.65 from it, and the other 2.5.
    let scene = stepped_far(vec![by("two", "t-endmill"), by("one", "wide"), hole_of(4.4)], [36.4, 7.0]);
    assert_eq!(stems(&scene), [into_far("two", "5.3")]);
    let mut cache = Cache::default();
    let into = |lines: &[String]| -> Vec<String> { lines.iter().filter(|line| line.contains(" the stem that ")).cloned().collect() };
    let ordinary = list(&scene, &mut cache);
    assert!(ordinary.steps.iter().all(|went| went.problems.is_empty()), "{:?}", ordinary.steps[1].problems);
    assert_eq!(into(&warned(&ordinary, 2)), [into_far("two", "5.3")]);
    for (index, said) in [(1, vec![into_far("two", "5.3")]), (0, vec![])] {
        let mut found = cache.clone();
        found.kept_of(&scene.p, &scene.parts, index).0.push(SimProblem::new(ProblemKind::Rapid, 1, "planted"));
        let t = list(&scene, &mut found);
        assert_eq!(into(&warned(&t, 2)), said);
        let id = scene.p.steps[2].id.clone();
        let saved = export_given(&scene.p, &[id], &mut found, &scene.parts).unwrap();
        assert_eq!(into(&saved.warnings).len(), said.len());
        assert_eq!(found.cuts, 3);
    }
}

/// A profile below one that is not to be run counts all of the bar too.
#[test]
fn a_profile_below_counts_all_the_bar() {
    let thin = turned(&[[0.0, 6.0], [2.0, 6.0], [2.0, 2.0], [24.0, 2.0]], 48);
    let steps = vec![lathe("above", |_| ()), lathe("x", |task| task.to = Some(10.0))];
    let scene = Scene::bar_of(BarShape::Round, Far::Free, [54.0, 14.0]).with(&thin, 16.0, [0.0; 2]).steps(steps);
    let mut cache = Cache::default();
    assert_eq!(of_the_bar(&warned(&list(&scene, &mut cache), 1)), [out("The bar", "22", "4")]);
    cache.kept_of(&scene.p, &scene.parts, 0).0.push(SimProblem::new(ProblemKind::Shank, 1, "planted"));
    assert_eq!(of_the_bar(&warned(&list(&scene, &mut cache), 1)), [out("The bar", "36", "4")]);
}

/// A parting off that is not to be run makes no step below it say less: one past its slot is
/// refused as it was, a profile refused so turned nothing away, and one nearer the chuck
/// says the same after the line that it was checked as if that had been cut.
#[test]
fn a_parting_off_not_to_be_run_changes_nothing_below() {
    let steps = vec![part_off("off", |task| task.model = 2), lathe("past", |task| task.model = 2), lathe("near", |task| task.to = Some(10.0)), part_off("x", |_| ())];
    let scene = two(Far::Free, steps);
    let mut cache = Cache::default();
    let was = list(&scene, &mut cache);
    assert!(!was.steps[1].errors.is_empty());
    // To the end of the bar: neither the parting off nor the refused profile is counted.
    assert_eq!(of_the_bar(&warned(&was, 3)), [out("The bar", "69.97", "2")]);
    cache.kept_of(&scene.p, &scene.parts, 0).0.push(SimProblem::new(ProblemKind::Rapid, 1, "planted"));
    let t = list(&scene, &mut cache);
    assert_eq!(t.steps[1].errors, was.steps[1].errors);
    assert_eq!([2, 3].map(|index| warned(&t, index)[1..].to_vec()), [2, 3].map(|index| warned(&was, index)));
}
