//! What is said where a step that turns the bar has a file that is not to be run and the
//! stock was cut with it all the same: by the steps below it, which were checked as if it had
//! been run; by a profile above a parting off that says nothing of the profile's neck; and
//! which of two necks is named. The rules are in `timeline/not_run.rs` and `build/driven.rs`.

use super::driven::{barrel, covers, cuts, facing, hole_of, holed_at, of_necks, two};
use super::lathe_roughed::mill_of;
use super::not_run_by_the_list::{held, list, warned, with};
use super::parts_above::with_askew;
use super::refused_by_moves;
use super::turning_tasks::{lathe, part_off, to, Far, Scene};
use super::*;
use crate::axis::BarShape;
use crate::lathe::tests::shapes::turned;
use crate::sim::{ProblemKind, SimProblem};
use crate::timeline::{export_given, from_the_list, Cache, Timeline};

const AS_IF: &str = "\"turned\" above has a problem, and this step was checked as if its file had been cut. Mend that step first.";

fn as_if(lines: &[String]) -> Vec<String> {
    lines.iter().filter(|line| line.contains("was checked as if")).cloned().collect()
}

fn both(one: &str, two: &str) -> String {
    format!("\"{one}\" and \"{two}\" above have problems, and this step was checked as if their files had been cut. Mend those steps first.")
}

/// A facing of all the bar.
fn flat() -> Step {
    Step { id: "flat".into(), name: "flat".into(), region_ids: Vec::new(), ..facing() }
}

/// Puts a problem to step `index` of the list that `cache` keeps.
fn plant(scene: &Scene, cache: &mut Cache, index: usize) {
    cache.kept_of(&scene.p, &scene.parts, index).0.push(SimProblem::new(ProblemKind::Rapid, 1, "planted"));
}

fn saved(scene: &Scene, cache: &mut Cache, ids: &[&str]) -> Built {
    let ids: Vec<String> = ids.iter().map(|id| id.to_string()).collect();
    export_given(&scene.p, &ids, cache, &scene.parts).unwrap()
}

fn shown(scene: &Scene, cache: &mut Cache, id: &str) -> Built {
    from_the_list(&scene.p, id, cache, None, &scene.parts).unwrap().unwrap().preview.built
}

/// What the whole list's one file says.
fn file(t: &Timeline) -> &Built {
    t.files[0].built.as_ref().unwrap()
}

/// The collet hits the bar as the profile turns it, which only the list finds. The flat at a
/// slant and the parting off below were checked on the turned bar: each says so, once, in
/// every file that is given out, whichever is asked for first, and no move is another.
#[test]
fn a_step_below_a_holder_that_hits_says_what_it_was_checked_on() {
    let steps = |tool: &str| vec![with("turned", tool), to("t", 37.5), flat(), part_off("x", |_| ())];
    let scene = held(-30.0, steps("stub"));
    let named = |ids: &[&str]| -> Vec<String> { ids.iter().map(|id| format!("{id}: {AS_IF}")).collect() };
    let mut cache = Cache::default();
    assert_eq!(as_if(&saved(&scene, &mut cache, &["flat"]).warnings), named(&["flat"]));
    assert_eq!(as_if(&saved(&scene, &mut cache, &["flat", "x"]).warnings), named(&["flat", "x"]));
    assert_eq!(as_if(&saved(&scene, &mut cache, &["turned"]).warnings), [""; 0]);
    assert_eq!(as_if(&shown(&scene, &mut cache, "flat").warnings), [AS_IF]);
    let mut other = Cache::default();
    assert_eq!(as_if(&shown(&scene, &mut other, "x").warnings), [AS_IF]);
    assert_eq!(as_if(&shown(&scene, &mut cache, "turned").warnings), [""; 0]);
    let t = list(&scene, &mut cache);
    assert_eq!(t.steps[0].problems.iter().filter(|problem| problem.kind == ProblemKind::StickOut).count(), 1);
    assert_eq!([0, 2, 3].map(|index| as_if(&warned(&t, index)).len()), [0, 1, 1]);
    assert_eq!(as_if(&file(&t).warnings), named(&["flat", "x"]));
    // Said, and no problem of the steps' own. Each cut the stock once.
    assert!([2, 3].iter().all(|&index| t.steps[index].problems.is_empty() && t.steps[index].errors.is_empty()));
    assert_eq!(cache.cuts, 3);

    for (index, id) in [(2, "flat"), (3, "x")] {
        let own = t.steps[index].part.as_deref().unwrap().as_ref().unwrap();
        let alone = build_listed(&scene.p, id, Part::Pocket, None, None, &scene.parts).unwrap();
        assert_eq!((&own.program.moves, &own.gcode), (&alone.program.moves, &alone.gcode));
    }
    let mut anew = cache.clone();
    anew.drop_builds();
    assert_eq!(list(&scene, &mut anew), t);
    assert_eq!(list(&scene, &mut other), t);

    // With a bit long enough nothing is said.
    let good = list(&held(-30.0, steps("t-endmill")), &mut Cache::default());
    assert_eq!(as_if(&file(&good).warnings), [""; 0]);
    assert!(good.steps.iter().all(|went| went.problems.is_empty()));
}

/// Of several above it a step names each, in one line; one with a problem of its own is told
/// of those above it as well. A step that cut nothing, refused or suppressed, is not named,
/// nor is a flat.
#[test]
fn each_step_names_all_above_it_that_are_not_to_be_run() {
    let steps = vec![with("one", "t-endmill"), with("two", "t-endmill"), flat(), part_off("x", |_| ())];
    let scene = held(0.0, steps);
    let mut cache = Cache::default();
    let ordinary = list(&scene, &mut cache);
    let of_one = AS_IF.replace("turned", "one");
    let of_two = AS_IF.replace("turned", "two");
    let all = both("one", "two");
    let told = |t: &Timeline| [0, 1, 2, 3].map(|index| as_if(&warned(t, index)).concat());
    assert_eq!(told(&ordinary), [""; 4]);
    for (planted, said) in [
        (vec![0], ["", &of_one, &of_one, &of_one]),
        (vec![1], ["", "", &of_two, &of_two]),
        (vec![0, 1], ["", &of_one, &all, &all]),
        (vec![2, 3], [""; 4]),
    ] {
        let mut found = cache.clone();
        planted.iter().for_each(|&index| plant(&scene, &mut found, index));
        let t = list(&scene, &mut found);
        assert_eq!(told(&t), said, "{planted:?}");
        assert_eq!(found.cuts, cache.cuts);
        assert_eq!(list(&scene, &mut found), t);
        // Mended, nothing is said any more.
        planted.iter().for_each(|&index| found.kept_of(&scene.p, &scene.parts, index).0.clear());
        assert_eq!(list(&scene, &mut found), ordinary);
    }

    let mut suppressed = held(0.0, vec![with("turned", "stub"), flat(), part_off("x", |_| ())]);
    suppressed.p.steps[0].suppressed = true;
    assert_eq!(as_if(&file(&list(&suppressed, &mut Cache::default())).warnings), [""; 0]);
    let refused = held(0.0, vec![lathe("turned", |task| task.clearing_tool_ids.clear()), flat(), part_off("x", |_| ())]);
    let t = list(&refused, &mut Cache::default());
    assert!(!t.steps[0].errors.is_empty());
    assert_eq!(as_if(&file(&t).warnings), [""; 0]);
}

/// A profile that the list made and could not cut, for an internal error, took nothing off the
/// stock: no step below it says it was checked as if it had, and the bar past the part still
/// stands. In the list, in a file saved from it and in a step shown by itself.
#[test]
fn a_step_stopped_by_an_internal_error_is_not_taken_as_cut() {
    let scene = held(-30.0, vec![with("turned", "t-endmill"), flat(), part_off("x", |_| ())]);
    let mut cache = Cache::default();
    let good = list(&scene, &mut cache);
    let stands = |lines: &[String]| lines.iter().filter(|line| line.contains("The bar sticks out ")).count();
    assert!(good.steps.iter().all(|went| went.errors.is_empty()) && good.snapshots[1] != good.snapshots[0]);
    assert_eq!(stands(&warned(&good, 2)), 0);

    cache.no_angle_said("turned");
    let t = list(&scene, &mut cache);
    assert!(t.steps[0].errors.len() == 1 && t.steps[0].errors[0].starts_with("Internal error: "), "{:?}", t.steps[0].errors);
    assert!(t.steps[0].part.as_deref().unwrap().is_ok() && t.steps[0].segments.is_empty());
    assert_eq!(t.snapshots[1], t.snapshots[0]);
    assert!(t.files[0].built.is_none() && t.steps[1].errors.is_empty() && t.steps[2].errors.is_empty());
    assert_eq!([1, 2].map(|index| as_if(&warned(&t, index)).len()), [0, 0]);
    assert_eq!(stands(&warned(&t, 2)), 1, "{:?}", warned(&t, 2));
    for built in [saved(&scene, &mut cache, &["x"]), shown(&scene, &mut cache, "x")] {
        assert_eq!((as_if(&built.warnings).len(), stands(&built.warnings)), (0, 1), "{:?}", built.warnings);
    }
}

/// A parting off cuts the stock too: a step nearer the chuck was checked with its slot there.
#[test]
fn a_step_below_a_parting_off_not_to_be_run_says_so() {
    let scene = two(Far::Free, vec![part_off("turned", |task| task.model = 2), lathe("near", |task| task.to = Some(10.0)), part_off("x", |_| ())]);
    let mut cache = Cache::default();
    let was = list(&scene, &mut cache);
    assert_eq!(as_if(&file(&was).warnings), [""; 0]);
    plant(&scene, &mut cache, 0);
    let t = list(&scene, &mut cache);
    for index in [1, 2] {
        let mut lines = warned(&t, index);
        assert_eq!(lines.remove(0), AS_IF);
        assert_eq!(lines, warned(&was, index));
    }
}

/// A profile whose neck of 8 covers the low end of its part, set straight by a turn that is
/// no quarter, and a parting off below it.
fn wide(off: Step) -> Scene {
    let bar = Scene::bar_of(BarShape::Round, Far::Free, [54.0, 14.0]);
    refused_by_moves::with_mills(with_askew(bar, &turned(&barrel(), 90), -30.0, 16.0)).steps(vec![lathe("turned", |task| task.neck = 8.0), off])
}

const COVERS: &str = "The neck of 8 mm covers the part from 0 to 4.76 mm: up to 1 mm stays on it. Leave a thinner neck.";

/// The places a neck covers that a file says.
fn necks(built: &Built) -> Vec<[f64; 2]> {
    built.left_standing.iter().filter(|place| place.neck).map(|place| [place.from, place.to]).collect()
}

/// The profile says it with its place where the parting off is refused, before its moves are
/// made or once they are, or has a file that is not to be run.
#[test]
fn a_neck_that_no_parting_off_clears_is_said_by_the_profile() {
    let says = |scene: &Scene, cache: &mut Cache| {
        let t = list(scene, cache);
        let own = t.steps[0].part.as_deref().unwrap().as_ref().unwrap();
        for built in [own, &shown(scene, cache, "turned")] {
            assert_eq!(covers(&built.warnings), [COVERS]);
            assert_eq!(necks(built), [[0.0, 4.762]]);
        }
        let named = format!("turned: {COVERS}");
        for built in [file(&t), &saved(scene, cache, &["turned"])] {
            assert_eq!(built.warnings.iter().filter(|line| **line == named).count(), 1, "{:?}", built.warnings);
            assert_eq!(necks(built), [[0.0, 4.762]]);
        }
        let alone = build_listed(&scene.p, "turned", Part::Pocket, None, None, &scene.parts).unwrap();
        assert_eq!((&own.program.moves, &own.gcode), (&alone.program.moves, &alone.gcode));
        t
    };
    for tool in [None, Some("short".to_string())] {
        let scene = wide(part_off("x", |task| task.tool_id = tool.clone()));
        let t = says(&scene, &mut Cache::default());
        assert!(!t.steps[1].errors.is_empty());
    }

    let scene = wide(part_off("x", |_| ()));
    let mut cache = Cache::default();
    let good = list(&scene, &mut cache);
    assert!(good.steps.iter().all(|went| went.errors.is_empty() && went.problems.is_empty()), "{:?}", good.files[0].problems);
    let quiet = |t: &Timeline| assert!(necks(file(t)).is_empty() && !file(t).warnings.iter().any(|line| line.contains("covers the part")), "{:?}", file(t).warnings);
    quiet(&good);
    let cut = cache.cuts;
    plant(&scene, &mut cache, 1);
    says(&scene, &mut cache);
    assert_eq!(cache.cuts, cut);
    cache.kept_of(&scene.p, &scene.parts, 1).0.clear();
    assert_eq!(list(&scene, &mut cache), good);
    // The profile's own problem is nothing to its neck: the parting off clears it.
    plant(&scene, &mut cache, 0);
    quiet(&list(&scene, &mut cache));
}

/// A parting off with as thick a neck says it itself, and no one else does.
#[test]
fn a_good_parting_off_says_once_what_its_neck_covers() {
    let scene = wide(part_off("x", |task| task.neck = 8.0));
    let t = list(&scene, &mut Cache::default());
    let said: Vec<&String> = file(&t).warnings.iter().filter(|line| line.contains("covers the part")).collect();
    assert_eq!(said, [&format!("x: {COVERS}")]);
    assert_eq!(necks(file(&t)).len(), 1);
}

/// Of two parts on a bar, each with a profile and a parting off: only the profile of the one
/// whose parting off is refused, or not to be run, says what its neck covers.
#[test]
fn of_two_parts_the_one_not_parted_off_says_what_its_neck_covers() {
    let part = turned(&barrel(), 90);
    let profile = |id: &str, model: u32| lathe(id, |task| (task.model, task.neck, task.to) = (model, 8.0, (model == 1).then_some(15.0)));
    let off = |id: &str, model: u32, tool: Option<&str>| part_off(id, |task| (task.model, task.tool_id) = (model, tool.map(String::from)));
    let scene = |near: Option<&str>, far: Option<&str>| {
        let bar = Scene::bar_of(BarShape::Round, Far::Free, [90.0, 14.0]).with(&part, 20.0, [0.0; 2]).with(&part, 55.0, [0.0; 2]);
        bar.steps(vec![profile("near", 1), profile("far", 2), off("far off", 2, far), off("near off", 1, near)])
    };
    let said = |t: &Timeline| -> Vec<String> { file(t).warnings.iter().filter(|line| line.contains(" covers the part ")).map(|line| line.split(':').next().unwrap().to_string()).collect() };
    let mill = Some("t-endmill");

    let good = scene(mill, mill);
    let mut cache = Cache::default();
    let t = list(&good, &mut cache);
    assert!(t.steps.iter().all(|went| went.errors.is_empty()), "{:?}", t.steps.iter().map(|went| &went.errors).collect::<Vec<_>>());
    assert_eq!(said(&t), [""; 0]);
    for (planted, name) in [(2, "far"), (3, "near")] {
        let mut found = cache.clone();
        plant(&good, &mut found, planted);
        let t = list(&good, &mut found);
        assert_eq!((said(&t), necks(file(&t)).len()), (vec![name.to_string()], 1), "{:?}", file(&t).warnings);
    }
    for (scene, name, refused) in [(scene(mill, None), "far", 2), (scene(None, mill), "near", 3)] {
        let t = list(&scene, &mut Cache::default());
        assert!(!t.steps[refused].errors.is_empty());
        assert_eq!((said(&t), necks(file(&t)).len()), (vec![name.to_string()], 1), "{:?}", file(&t).warnings);
    }
}

/// Two profiles of a part leave a neck each and one of them is refused for its moves: a cut
/// into both or past both names the one that is there, in either order.
#[test]
fn of_two_necks_the_one_that_is_there_is_named() {
    let said = |first: (&str, f64), second: (&str, f64), at: f64| {
        let one = |id: &str, (tool, neck): (&str, f64)| refused_by_moves::with(id, tool, |task| task.neck = neck);
        let scene = refused_by_moves::with_mills(two(Far::Tailstock, vec![one("one", first), one("two", second), hole_of(13.0)]));
        of_necks(&holed_at(scene, [at, 7.0]))
    };
    for (at, how) in [(37.0, "into"), (50.0, "past")] {
        assert_eq!(said(("t-endmill", 2.0), ("t-endmill", 4.0), at), [cuts(how, "one", "2")]);
        assert_eq!(said(("short", 2.0), ("t-endmill", 4.0), at), [cuts(how, "two", "4")]);
        assert_eq!(said(("t-endmill", 2.0), ("short", 4.0), at), [cuts(how, "one", "2")]);
        assert_eq!(said(("short", 4.0), ("t-endmill", 2.0), at), [cuts(how, "two", "2")]);
        assert_eq!(said(("t-endmill", 4.0), ("short", 2.0), at), [cuts(how, "one", "4")]);
        assert_eq!(said(("short", 2.0), ("short", 4.0), at), [""; 0]);
    }
}

/// The same with a file that is not to be run. The thicker neck cut after the thinner is
/// found too thin, and that one does not count either: once the thinner is mended or left
/// out it does, and is named.
#[test]
fn of_two_necks_that_of_a_file_not_to_be_run_is_not_named() {
    for (at, how) in [(37.0, "into"), (50.0, "past")] {
        for (necks, said) in [
            ([2.0, 4.0], [vec![cuts(how, "one", "2")], vec![], vec![cuts(how, "one", "2")]]),
            ([4.0, 2.0], [vec![cuts(how, "two", "2")], vec![cuts(how, "two", "2")], vec![cuts(how, "one", "4")]]),
        ] {
            let neck = |id: &str, neck: f64| lathe(id, |task| task.neck = neck);
            let scene = holed_at(two(Far::Tailstock, vec![neck("one", necks[0]), neck("two", necks[1]), hole_of(13.0)]), [at, 7.0]);
            let mut cache = Cache::default();
            list(&scene, &mut cache);
            for (planted, said) in [None, Some(0), Some(1)].into_iter().zip(said) {
                let mut found = cache.clone();
                planted.iter().for_each(|&index| plant(&scene, &mut found, index));
                let into: Vec<String> = warned(&list(&scene, &mut found), 2).into_iter().filter(|line| line.contains(" the neck that ")).collect();
                assert_eq!(into, said, "{necks:?} {planted:?}");
            }
            // With the first left out the second counts.
            let mut without = Scene { p: scene.p.clone(), parts: scene.parts.clone() };
            without.p.steps[0].suppressed = true;
            assert_eq!(of_necks(&without), [cuts(how, "two", if necks[1] == 4.0 { "4" } else { "2" })]);
        }
    }
}

/// Three, the thinnest cut last and not to be run: the next is named, not the thickest.
#[test]
fn of_three_necks_the_next_is_named() {
    let neck = |id: &str, neck: f64| lathe(id, |task| task.neck = neck);
    let mut scene = holed_at(two(Far::Tailstock, vec![neck("three", 4.0), neck("two", 3.0), neck("one", 2.0), hole_of(13.0)]), [37.0, 7.0]);
    scene.p.tools.push(mill_of("wide", 6.0));
    let mut cache = Cache::default();
    list(&scene, &mut cache);
    plant(&scene, &mut cache, 2);
    let lines = warned(&list(&scene, &mut cache), 3);
    assert!(lines.contains(&cuts("into", "two", "3")), "{lines:?}");
}

/// Whatever is found of a step, the steps below it are the same files, move for move: also
/// a parting off below a profile that was refused for the slot of the step found faulty, which
/// would finish the part's end as far as that profile's stem reached if it asked again. The
/// moves of the second build are held to the first's by an assertion in `below_not_run`.
#[test]
fn no_step_told_again_has_other_moves() {
    let bar = Scene::bar_of(BarShape::Round, Far::Tailstock, [66.0, 14.0]);
    let two_parts = bar.with(&turned(&[[0.0, 2.0], [6.0, 5.0], [10.0, 5.0]], 48), 20.0, [0.0; 2]).with(&turned(&[[0.0, 5.0], [10.0, 5.0]], 48), 38.0, [0.0; 2]);
    let refused_for_the_slot = refused_by_moves::with_mills(two_parts).steps(vec![
        part_off("far off", |task| (task.model, task.neck) = (2, 6.0)),
        refused_by_moves::with("past", "wide", |task| (task.model, task.neck) = (1, 2.0)),
        part_off("near off", |task| (task.model, task.neck) = (1, 1.0)),
    ]);
    let ordinary = two(Far::Tailstock, vec![lathe("one", |task| task.neck = 4.0), lathe("two", |_| ()), hole_of(3.0), part_off("off", |_| ())]);
    for (scene, refused) in [(refused_for_the_slot, Some(1)), (ordinary, None)] {
        let mut cache = Cache::default();
        let files = |t: &Timeline| -> Vec<Option<(Vec<_>, String)>> {
            t.steps.iter().map(|went| went.part.as_deref()?.as_ref().ok().map(|built| (built.program.moves.clone(), built.gcode.clone()))).collect()
        };
        let first = list(&scene, &mut cache);
        let was = files(&first);
        assert_eq!(was.iter().position(Option::is_none), refused, "{:?}", first.steps.iter().map(|went| &went.errors).collect::<Vec<_>>());
        for index in (0..was.len()).filter(|index| Some(*index) != refused) {
            let mut found = cache.clone();
            plant(&scene, &mut found, index);
            let t = list(&scene, &mut found);
            assert!(files(&t) == was, "other moves with step {index} not to be run");
            // What a parting off leaves standing is of those moves too.
            for at in (0..was.len()).filter(|&at| matches!(scene.p.steps[at].task, Task::PartOff(_)) && was[at].is_some()) {
                let left = |t: &Timeline| t.steps[at].part.as_deref().unwrap().as_ref().unwrap().left_standing.clone();
                assert_eq!(left(&t), left(&first));
            }
            assert_eq!(file(&t).gcode, file(&first).gcode);
        }
    }
}
