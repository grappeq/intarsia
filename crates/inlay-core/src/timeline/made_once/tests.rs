//! A preview after the list, and the list after a preview, are as each is from nothing.

use std::cell::Cell;

use super::*;
use crate::build::tests::golden::golden_projects;
use crate::build::tests::{floor_then_notch, project, vcarve_project};
use crate::locate::tests::{locate, plate, turned};
use crate::locate::With;
use crate::project::Step;
use crate::timeline::{timeline_given, Timeline};
use crate::tools::{CuttingSettings, Material};
use crate::turn::tests::{board, contour, pocket, step, turn};
use crate::turn::{Axis, Turn};

/// What `work` gives, and how many files were built for it.
fn counted<T>(work: impl FnOnce() -> T) -> (T, usize) {
    let built = Rc::new(Cell::new(0));
    let seen = built.clone();
    let came = progress::watch(move |r| seen.set(seen.get() + usize::from(r.stage == Stage::Paths && (r.done, r.total) == (0, 0))), work);
    (came, built.get())
}

fn list(p: &Project, cache: &RefCell<Cache>, parts: &Parts) -> Result<Timeline, Vec<String>> {
    timeline_given(p, &mut cache.borrow_mut(), None, parts)
}

/// A list without the names of its steps' own files: what is kept of a step has the name it
/// was made with, and the list names every file it gives out itself.
fn unnamed(of: &Timeline) -> Timeline {
    let mut of = of.clone();
    for step in &mut of.steps {
        if let Some(Ok(built)) = step.part.as_deref() {
            step.part = Some(Rc::new(Ok(Built { file_name: String::new(), ..built.clone() })));
        }
    }
    of
}

/// What is not the same of two lists, in a few words.
fn unlike(a: &Result<Timeline, Vec<String>>, b: &Result<Timeline, Vec<String>>) -> Option<String> {
    let (Ok(a), Ok(b)) = (a, b) else { return (a != b).then(|| "one is refused".to_string()) };
    let (a, b) = (&unnamed(a), &unnamed(b));
    if a == b {
        return None;
    }
    let of_steps = a.steps.iter().zip(&b.steps).filter(|(a, b)| a != b).map(|(a, b)| match (a.part.as_deref(), b.part.as_deref()) {
        (Some(Ok(x)), Some(Ok(y))) => format!(
            "step {}: gcode {} before {} warnings {} notes {} others {}",
            a.step_id,
            x.gcode == y.gcode,
            x.before == y.before,
            x.warnings == y.warnings,
            x.notes == y.notes,
            StepLike(a) == StepLike(b)
        ),
        (x, y) => format!("step {}: {:?} and {:?}", a.step_id, x.map(|x| x.as_ref().err()), y.map(|y| y.as_ref().err())),
    });
    let said: Vec<String> = of_steps.collect();
    Some(format!("{said:?}, files {} parts {}", a.files == b.files, a.parts == b.parts))
}

/// A step as it went but for its own file.
#[derive(Debug)]
struct StepLike<'a>(&'a crate::timeline::StepRun);

impl PartialEq for StepLike<'_> {
    fn eq(&self, other: &Self) -> bool {
        let bare = |of: &crate::timeline::StepRun| crate::timeline::StepRun { part: None, ..of.clone() };
        bare(self.0) == bare(other.0)
    }
}

/// Both parts of every step of `p` that cuts.
fn asked(p: &Project) -> Vec<(&str, Part)> {
    p.steps.iter().filter(|s| s.task.cuts()).flat_map(|s| [(s.id.as_str(), Part::Pocket), (s.id.as_str(), Part::Plug)]).collect()
}

/// As [`own_preview`], to be held against one built anew.
fn own(p: &Project, id: &str, part: Part, cache: &RefCell<Cache>, parts: &Parts) -> Result<Preview, Vec<String>> {
    own_preview(p, id, part, cache, parts).map(|preview| (*preview).clone())
}

/// Every preview of a project as it is built anew, and how many builds each took.
type Anew = Vec<(Result<Preview, Vec<String>>, usize)>;

fn anew(p: &Project, parts: &Parts) -> Anew {
    asked(p).into_iter().map(|(id, part)| counted(|| build::preview_given(p, id, part, parts))).collect()
}

/// Every preview of `p` out of `cache` is the one built anew, `anew`. How many files were
/// built for those the list shares.
fn previews_are(p: &Project, cache: &RefCell<Cache>, parts: &Parts, anew: &Anew, what: &str) -> usize {
    let mut built = 0;
    for ((id, part), (anew, _)) in asked(p).into_iter().zip(anew) {
        let (kept, took) = counted(|| own(p, id, part, cache, parts));
        if kept != *anew {
            let said = |of: &Result<Preview, Vec<String>>| of.as_ref().map(|x| (x.built.file_name.clone(), x.built.before.clone(), x.built.warnings.clone(), x.built.notes.clone(), x.problems.len())).map_err(Clone::clone);
            panic!("{what}: {id} {part:?}:\n{:?}\n{:?}\ngcode {}", said(&kept), said(anew), kept.as_ref().ok().map(|x| &x.built.gcode) == anew.as_ref().ok().map(|x| &x.built.gcode));
        }
        let index = p.steps.iter().position(|s| s.id == id).unwrap();
        built += if is_shared(p, index, part, parts) { took } else { 0 };
    }
    built
}

fn previews_hold(p: &Project, cache: &RefCell<Cache>, parts: &Parts, what: &str) {
    previews_are(p, cache, parts, &anew(p, parts), what);
}

/// The list of `p` through `cache` is as from nothing.
fn list_holds(p: &Project, cache: &RefCell<Cache>, parts: &Parts, what: &str) {
    let (warm, cold) = (list(p, cache, parts), list(p, &RefCell::default(), parts));
    assert_eq!(unlike(&warm, &cold), None, "{what}");
}

/// Of the steps of `p`, the files the list makes for itself and a preview shares.
fn shared(p: &Project, parts: &Parts) -> Vec<(String, Part)> {
    let of = |(id, part): (&str, Part)| {
        let index = p.steps.iter().position(|s| s.id == id).unwrap();
        (!p.steps[index].suppressed && is_shared(p, index, part, parts)).then(|| (id.to_string(), part))
    };
    asked(p).into_iter().filter_map(of).collect()
}

/// Both ways round: the previews after the list, which build nothing, and the list after the
/// previews, which has the last pocket and the last plug from them.
fn both_ways(p: &Project, parts: &Parts, what: &str) {
    let anew = anew(p, parts);
    let of_the_list = RefCell::default();
    let (alone, took) = counted(|| list(p, &of_the_list, parts));
    // A suppressed step is not made by the list.
    let none_left_out = alone.is_ok() && p.steps.iter().all(|s| !s.suppressed);
    let built = previews_are(p, &of_the_list, parts, &anew, &format!("{what}, after the list"));
    assert!(built == 0 || !none_left_out, "{what}: built again after the list");

    let cache = RefCell::default();
    previews_are(p, &cache, parts, &anew, &format!("{what}, before the list"));
    // The last one of each the two share, and how many builds it is.
    let last = |part: Part| {
        let at = asked(p).into_iter().zip(&anew).filter(|((id, of), _)| *of == part && is_shared(p, p.steps.iter().position(|s| s.id == *id).unwrap(), part, parts));
        at.last().map_or(0, |((id, _), (anew, builds))| {
            assert!(own(p, id, part, &cache, parts) == *anew, "{what}: {id}");
            *builds
        })
    };
    let had = last(Part::Pocket) + last(Part::Plug);
    let (after, more) = counted(|| list(p, &cache, parts));
    assert_eq!(unlike(&after, &alone), None, "{what}: the list after the previews");
    if none_left_out {
        assert_eq!(had + more, took, "{what}: built by the list again");
        let (fresh, cache) = (of_the_list.into_inner(), cache.into_inner());
        assert_eq!((cache.redone, cache.cuts, cache.builds.len(), cache.plugs.len()), (fresh.redone, fresh.cuts, fresh.builds.len(), fresh.plugs.len()), "{what}");
        assert!(cache.made.pocket.is_none() && cache.made.plug.is_none(), "{what}");
    }
}

/// A list changed and changed back, through one cache: the list alone, a preview of every
/// step alone, and the two after one another.
fn through(lists: &[(&str, Project)], parts: &Parts, what: &str) {
    let from_nothing: Vec<_> = lists.iter().map(|(_, p)| (p, anew(p, parts), list(p, &RefCell::default(), parts))).collect();
    let first = &from_nothing[0];
    for ((name, _), then) in lists.iter().zip(&from_nothing).skip(1) {
        let what = format!("{what}, {name}");
        for (previews, listed) in [(true, true), (true, false), (false, true)] {
            let cache = RefCell::default();
            for (p, anew, cold) in [first, then, first] {
                if previews {
                    previews_are(p, &cache, parts, anew, &what);
                }
                if listed {
                    assert_eq!(unlike(&list(p, &cache, parts), cold), None, "{what}");
                    previews_are(p, &cache, parts, anew, &what);
                }
            }
        }
    }
}

/// `p` with its steps moved, renamed, suppressed and one put before them.
fn changed(p: &Project) -> Vec<(&'static str, Project)> {
    let with = |change: &dyn Fn(&mut Vec<Step>)| {
        let mut p = p.clone();
        change(&mut p.steps);
        p
    };
    let ways = vec![
        ("as it is", p.clone()),
        ("moved", with(&|s| s.rotate_left(1))),
        ("renamed", with(&|s| s.iter_mut().last().unwrap().name = "Otherwise".into())),
        ("the first suppressed", with(&|s| s[0].suppressed = true)),
        ("the last suppressed", with(&|s| s.iter_mut().last().unwrap().suppressed = true)),
        ("one before", with(&|s| s.insert(0, pocket("before", 1, 0.5)))),
    ];
    ways.into_iter().filter(|(_, p)| p.validate().is_ok()).collect()
}

/// Every project of the golden files, a share of them a test.
fn goldens(share: usize) {
    let mut some = 0;
    for (name, p, parts) in golden_projects().into_iter().skip(share).step_by(6) {
        both_ways(&p, &parts, name);
        some += shared(&p, &parts).len();
    }
    assert!(some > 10, "{some}");
}

#[test]
fn golden_files_are_the_same_shared_1() {
    goldens(0);
}

#[test]
fn golden_files_are_the_same_shared_2() {
    goldens(1);
}

#[test]
fn golden_files_are_the_same_shared_3() {
    goldens(2);
}

#[test]
fn golden_files_are_the_same_shared_4() {
    goldens(3);
}

#[test]
fn golden_files_are_the_same_shared_5() {
    goldens(4);
}

#[test]
fn golden_files_are_the_same_shared_6() {
    goldens(5);
}

/// The steps of `p` with step `at` changed by `change`.
fn with(p: &Project, at: usize, change: impl FnOnce(&mut Step)) -> Project {
    let mut p = p.clone();
    change(&mut p.steps[at]);
    p
}

/// A pocket, a contour with tabs, a V-carve with its plug and loose inserts, on shapes that
/// are no rectangles too.
#[test]
fn drawn_steps_moved_renamed_suppressed_and_put_back_are_as_built_now() {
    let mut p = vcarve_project(true);
    p.base.thickness = 6.0;
    let mut inserts = project().steps[0].clone();
    (inserts.id, inserts.name, inserts.region_ids) = ("inserts".into(), "Inserts".into(), vec![0]);
    p.steps[0].region_ids = vec![1];
    p.steps.extend([inserts, pocket("a", 1, 1.0), contour("c", 1, Vec::new())]);
    let all: Vec<Part> = shared(&p, &Parts::none()).into_iter().map(|(_, part)| part).collect();
    assert_eq!(all.iter().filter(|part| **part == Part::Plug).count(), 2);
    assert_eq!(all.len(), 6);
    both_ways(&p, &Parts::none(), "drawn");
    through(&changed(&p), &Parts::none(), "drawn");
}

/// The golden project called `name`.
fn golden(name: &str) -> (Project, Parts) {
    let (_, p, parts) = golden_projects().into_iter().find(|(of, ..)| *of == name).unwrap();
    (p, parts)
}

/// Steps on a part's shapes, which hang on the steps beside them.
#[test]
fn tied_steps_moved_renamed_suppressed_and_put_back_are_as_built_now() {
    for name in ["joined-tied-pockets-and-a-tied-chamfer", "joined-tied-pocket-and-tied-contour", "tied-drill-through-a-counterbores-floor"] {
        let (p, parts) = golden(name);
        through(&changed(&p), &parts, name);
    }
}

/// A step down to the part is built again once its part is at hand, and refused again
/// without it.
#[test]
fn a_file_made_without_the_part_is_not_taken_once_the_part_is_at_hand() {
    let (p, parts) = golden("down-to-the-part-one-tool-two-hollows");
    assert_eq!(shared(&p, &parts).len(), 1);
    for listed in [false, true] {
        let cache = RefCell::default();
        for at_hand in [&Parts::none(), &parts, &Parts::none(), &parts] {
            if listed {
                list_holds(&p, &cache, at_hand, "the part comes and goes");
            }
            previews_hold(&p, &cache, at_hand, "the part comes and goes");
        }
    }
    assert!(build::build_given(&p, "p", Part::Pocket, None, None, &parts).is_ok());
}

/// A piece of a split area runs out into the floor a pocket above it clears, or does not: the
/// file of the one hangs on the other.
#[test]
fn a_pocket_that_runs_out_into_what_one_above_it_clears_follows_that_one() {
    let (p, outline, _) = floor_then_notch();
    let floor = p.steps[0].from_model.as_ref().unwrap().levels[&outline][0].clone();
    let typed = |start| [(outline, [(floor.clone(), crate::project::LevelEnds { start, depth: None })].into())].into();
    let lists = [
        ("as it is", p.clone()),
        ("the floor from lower", with(&p, 0, |s| s.from_model.as_mut().unwrap().level_cuts = typed(Some(1.0)))),
        ("the floor suppressed", with(&p, 0, |s| s.suppressed = true)),
        ("the floor with no tool", with(&p, 0, |s| if let Task::Pocket { clearing_tool_ids, .. } = &mut s.task { clearing_tool_ids.clear() })),
        ("the floor after", Project { steps: p.steps.iter().rev().cloned().collect(), ..p.clone() }),
    ];
    let gcode = |p: &Project| build::build(p, "b", Part::Pocket).unwrap().gcode;
    assert!(lists[1..].iter().all(|(_, then)| gcode(then) != gcode(&p)));
    through(&lists, &Parts::none(), "a notch");
}

/// A facing of what stands above the surface is cut by the rows of the material of the inlay
/// it trims, which may stand anywhere in the list.
#[test]
fn a_facing_follows_the_material_of_the_inlay_it_trims() {
    let mut p = vcarve_project(true);
    let soft = CuttingSettings { material: Material::SOFTWOOD, feed: 1234.0, ..p.tools[0].cutting[0].clone() };
    p.tools[0].cutting.push(soft);
    let soft = CuttingSettings { material: Material::SOFTWOOD, ..p.tools[1].cutting[0].clone() };
    p.tools[1].cutting.push(soft);
    let trim = step(
        "trim",
        vec![0, 1],
        serde_json::from_value(serde_json::json!({"type": "facing", "above": 2.0, "depth": 0.0, "margin": 3.0, "toolId": "t-endmill"})).unwrap(),
    );
    for steps in [vec![p.steps[0].clone(), trim.clone()], vec![trim, p.steps[0].clone()]] {
        let p = Project { steps, ..p.clone() };
        assert!(shared(&p, &Parts::none()).contains(&("trim".to_string(), Part::Pocket)));
        let inlay = p.steps.iter().position(|s| s.id == "j").unwrap();
        let then = with(&p, inlay, |s| s.material = Material::SOFTWOOD);
        let gcode = |p: &Project| build::build(p, "trim", Part::Pocket).unwrap().gcode;
        assert_ne!(gcode(&p), gcode(&then));
        through(&[("as it is", p), ("another material", then)], &Parts::none(), "a facing");
    }
}

/// Steps after a turn: their places, their sides, and the words of their headers.
#[test]
fn steps_after_a_turn_follow_the_turns_above_them() {
    let by = |id: &str, about, angle| step(id, Vec::new(), Task::Turn(Turn::by(about, angle)));
    let on_two_sides = |turns: Vec<Step>| {
        let mut steps = vec![pocket("a", 1, 1.0)];
        steps.extend(turns);
        steps.extend([pocket("b", 1, 1.5), contour("c", 0, Vec::new())]);
        board(steps)
    };
    let p = on_two_sides(vec![turn("t", Axis::Y)]);
    both_ways(&p, &Parts::none(), "after a turn");
    let mut lists = changed(&p);
    lists.push(("turned about X", on_two_sides(vec![turn("t", Axis::X)])));
    lists.push(("the turn suppressed", with(&p, 1, |s| s.suppressed = true)));
    through(&lists, &Parts::none(), "after a turn");
    // To the same lie by other turns: the header says the last.
    let (one, other) = (on_two_sides(vec![by("t", Axis::Z, 90), by("u", Axis::Z, 180)]), on_two_sides(vec![by("t", Axis::Z, 180), by("u", Axis::Z, 90)]));
    assert_eq!(crate::turn::lyings(&one)[3], crate::turn::lyings(&other)[3]);
    let gcode = |p: &Project| build::build(p, "b", Part::Pocket).unwrap().gcode;
    assert_ne!(gcode(&one), gcode(&other));
    through(&[("one way", one), ("another way", other)], &Parts::none(), "spun");
}

/// An inlay is refused once the material has been cut on an edge, and is not where the step
/// that cut it there is left out.
#[test]
fn an_inlay_after_a_cut_on_an_edge_is_refused_only_while_that_cut_is_in_the_list() {
    let by = |id: &str, angle| step(id, Vec::new(), Task::Turn(Turn::by(Axis::X, angle)));
    let face = step("face", Vec::new(), serde_json::from_value(serde_json::json!({"type": "facing", "depth": 0.5, "toolId": "t-endmill"})).unwrap());
    let mut inlay = project().steps[0].clone();
    inlay.region_ids = vec![0];
    let p = board(vec![by("t", 90), face, by("u", 270), inlay]);
    let then = with(&p, 1, |s| s.suppressed = true);
    let pocket = |p: &Project| build::build(p, "j", Part::Pocket).is_ok();
    assert_eq!((pocket(&p), pocket(&then)), (false, true));
    through(&[("cut on the edge", p), ("not cut there", then)], &Parts::none(), "an inlay");
}

/// Locating holes and the board under them, which hang on the turn below; and a file measured
/// from a locator hole.
#[test]
fn locating_holes_follow_the_turn_below_them_and_the_files_after_it_the_holes() {
    let pins = |turns: Vec<Step>| {
        let mut steps = vec![pocket("a", 1, 0.5), locate("p", vec![4], With::Pins, "t-d41")];
        steps.extend(turns);
        steps.push(pocket("b", 1, 1.0));
        plate(steps)
    };
    let p = pins(vec![turn("t", Axis::Y)]);
    assert!(shared(&p, &Parts::none()).contains(&("p".to_string(), Part::Plug)));
    both_ways(&p, &Parts::none(), "pins");
    let quarter = step("t", Vec::new(), Task::Turn(Turn::by(Axis::Z, 90)));
    let mut lists = changed(&p);
    lists.extend([("about X", pins(vec![turn("t", Axis::X)])), ("a quarter", pins(vec![quarter])), ("no turn", pins(Vec::new()))]);
    through(&lists, &Parts::none(), "pins");
    through(&lists[lists.len() - 2..], &Parts::none(), "refused pins");
    let p = plate(vec![locate("l", vec![2, 3], With::Probe, "t-d6"), pocket("a", 1, 1.0), turned("t", Axis::Y, 2, Some(3)), pocket("b", 1, 1.5)]);
    both_ways(&p, &Parts::none(), "located");
    through(&changed(&p), &Parts::none(), "located");
}

/// What a step was last generated as changes nothing it cuts: its file is taken, and the
/// note of what is cut otherwise since is told of now, both ways.
#[test]
fn a_file_taken_notes_what_changed_since_the_step_was_last_generated_now() {
    let (p, parts) = golden("joined-tied-pockets-and-a-tied-chamfer");
    let index = p.steps.iter().position(|s| s.id == "bore").unwrap();
    let shape = p.steps[index].region_ids[0];
    let other = with(&p, index, |s| s.from_model.as_mut().unwrap().built = [(shape, [0.0, 1.25])].into());
    let noted = |p: &Project| own(p, "bore", Part::Pocket, &RefCell::default(), &parts).unwrap().built.notes;
    assert!(noted(&other).iter().any(|note| note.starts_with(crate::heights::SINCE_BUILT)));
    assert_ne!(noted(&p), noted(&other));
    for (first, then) in [(&p, &other), (&other, &p)] {
        let cache = RefCell::default();
        list(first, &cache, &parts).unwrap();
        let (_, built) = counted(|| own_preview(then, "bore", Part::Pocket, &cache, &parts));
        assert_eq!(built, 0);
        previews_hold(then, &cache, &parts, "after the list");
        let cache = RefCell::default();
        previews_hold(first, &cache, &parts, "first");
        previews_hold(then, &cache, &parts, "after a preview");
        // The list after a preview is told of now too.
        let cache = RefCell::default();
        previews_hold(first, &cache, &parts, "first");
        list_holds(then, &cache, &parts, "the list after a preview");
    }
}

/// The notes a tied step's file ends with beside that one stay where they are.
#[test]
fn the_other_notes_of_a_tied_step_keep_their_places() {
    let (p, parts) = golden("tied-pocket-left-above-the-floors");
    let shapes = p.steps[0].region_ids.clone();
    let then = with(&p, 0, |s| s.from_model.as_mut().unwrap().built = shapes.iter().map(|id| (*id, [0.0, 0.75])).collect());
    let built = build::build_given(&then, &p.steps[0].id, Part::Pocket, None, None, &parts).unwrap();
    let cache = RefCell::default();
    for of in [&p, &then, &p] {
        previews_hold(of, &cache, &parts, "left above the floors");
    }
    assert_eq!(build::noted_now(&then, 0, &built).as_ref(), Some(&built.notes));
    // A file that does not end as a build has it is not told again, but built.
    let notes = build::noted_now(&with(&p, 0, |s| s.from_model.as_mut().unwrap().leave = 0.7), 0, &built);
    assert!(notes.is_none() || notes.unwrap() != built.notes);
}

/// Previews with no list between hold the last pocket and the last plug alone, and those are
/// the very ones that were given out.
#[test]
fn the_cache_does_not_grow_under_previews_alone() {
    let mut p = vcarve_project(true);
    p.base.thickness = 6.0;
    p.steps.push(pocket("a", 1, 1.0));
    let cache: RefCell<Cache> = RefCell::default();
    let sizes = |cache: &RefCell<Cache>| {
        let cache = cache.borrow();
        [usize::from(cache.made.pocket.is_some()), usize::from(cache.made.plug.is_some()), cache.made.built_for.len(), cache.builds.len(), cache.plugs.len(), cache.outcomes.len()]
    };
    let own = |p: &Project, id: &str, part: Part| own_preview(p, id, part, &cache, &Parts::none()).unwrap();
    for k in 0..12 {
        let p = with(&p, 1, |s| *s = pocket("a", 1, 1.0 + 0.1 * k as f64));
        let p = with(&p, 0, |s| s.name = format!("Inlay {k}"));
        let (first, plug, last) = (own(&p, "j", Part::Pocket), own(&p, "j", Part::Plug), own(&p, "a", Part::Pocket));
        assert_eq!((Rc::strong_count(&first), Rc::strong_count(&plug), Rc::strong_count(&last)), (1, 2, 2));
        // The same asked for again is that one.
        assert!(Rc::ptr_eq(&own(&p, "a", Part::Pocket), &last));
        assert_eq!(sizes(&cache), [1, 1, 0, 0, 0, 0]);
    }
    // One that is not shared puts out what was held of its part.
    own_preview(&p, "a", Part::Plug, &cache, &Parts::none()).unwrap_err();
    assert_eq!(sizes(&cache), [1, 0, 0, 0, 0, 0]);
    // The list takes what it can use and lets go of the rest.
    let last = own(&p, "a", Part::Pocket);
    list(&p, &cache, &Parts::none()).unwrap();
    assert_eq!((sizes(&cache), Rc::strong_count(&last)), ([0, 0, 3, 2, 1, 2], 1));
    // One taken from the list is not held here beside it.
    assert_eq!((Rc::strong_count(&own(&p, "j", Part::Pocket)), sizes(&cache)[0]), (1, 0));
    // What was built for the steps that are gone is not said any more.
    p.steps.remove(0);
    list(&p, &cache, &Parts::none()).unwrap();
    assert_eq!(sizes(&cache), [0, 0, 1, 1, 0, 1]);
}

/// A preview takes a file only of the very project it is asked of: once another step is
/// changed it is built again, though the list keeps its file as it was; and taken again once
/// the change is taken back.
#[test]
fn a_preview_after_an_edit_of_another_step_is_built() {
    let p = board(vec![pocket("a", 1, 1.0), pocket("b", 0, 1.5), contour("c", 0, Vec::new())]);
    let then = with(&p, 0, |s| s.name = "Otherwise".into());
    let cache = RefCell::default();
    let built = |p: &Project, id: &str| counted(|| own(p, id, Part::Pocket, &cache, &Parts::none()).unwrap()).1;
    let listed = |p: &Project| counted(|| list(p, &cache, &Parts::none()).unwrap()).1;
    assert_eq!((listed(&p), built(&p, "a"), built(&p, "b"), built(&p, "c")), (3, 0, 0, 0));
    // The list builds the changed step alone, and that one is taken from it.
    assert_eq!((listed(&then), built(&then, "a"), built(&then, "b"), built(&then, "c")), (1, 0, 1, 1));
    assert_eq!((built(&p, "b"), built(&p, "a")), (0, 1));
    // The other way: the list has the preview of the project it is, and of no other.
    let cache = RefCell::default();
    let listed = |p: &Project| counted(|| list(p, &cache, &Parts::none()).unwrap()).1;
    own(&p, "b", Part::Pocket, &cache, &Parts::none()).unwrap();
    assert_eq!(listed(&then), 3);
    let cache = RefCell::default();
    own(&p, "b", Part::Pocket, &cache, &Parts::none()).unwrap();
    assert_eq!(counted(|| list(&p, &cache, &Parts::none()).unwrap()).1, 2);
}

/// A step that is made on the stock at its place, or that turns the bar, is not shared here:
/// built by itself it is another file than the list's.
#[test]
fn a_step_the_list_makes_on_the_stock_is_not_taken_here() {
    let (p, parts) = golden("rest-pocket-on-drawn-shapes-after-a-wider-one");
    let rest = p.steps.iter().position(|s| is_rest(&s.task)).unwrap();
    assert!(!is_shared(&p, rest, Part::Pocket, &parts));
    let cache = RefCell::default();
    let of_the_list = list(&p, &cache, &parts).unwrap().steps[rest].part.clone().unwrap();
    let alone = own_preview(&p, &p.steps[rest].id, Part::Pocket, &cache, &parts).unwrap();
    assert_ne!(of_the_list.as_ref().as_ref().unwrap().gcode, alone.built.gcode);
    previews_hold(&p, &cache, &parts, "what is left");
}

/// A bar on the 4th axis turned between its steps.
#[test]
fn steps_on_the_4th_axis_moved_and_put_back_are_as_built_now() {
    let to = |degrees| step("t", Vec::new(), Task::Turn(Turn::to(degrees).unwrap()));
    let p = crate::axis::tests::run::turned_bar(vec![pocket("a", 0, 1.0), to(180.0), pocket("b", 1, 1.5)]);
    assert_eq!(shared(&p, &Parts::none()).len(), 2);
    both_ways(&p, &Parts::none(), "a bar");
    through(&changed(&p), &Parts::none(), "a bar");
}

mod at_random;
mod levels;
