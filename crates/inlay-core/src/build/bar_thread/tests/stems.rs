//! What the steps below a thread are told of a stem and a neck that the thread ran on over: as thick
//! as its root, and by whom, where that is thinner than they were left.

use super::super::driven::{drawn as drawn_from, hole_of, holed_at, of_necks};
use super::super::part_off_far::far_off;
use super::super::turning_tasks::{lathe, part_off};
use super::drawn_cut::drawn;
use super::*;
use crate::build::{below_not_run, End};
use crate::drawn_threads::tests::{End as DrawnEnd, Screw};
use crate::timeline::{timeline_given, Cache};
use crate::turn::tests::pocket;

/// How long the part is.
const LONG: f64 = 18.0;
/// The peg of an M5 × 1, and of an M6 × 1.
const M5: f64 = 2.47;
const M6: f64 = 2.97;

/// A shoulder with a peg at its far end.
fn far_peg(peg: f64) -> [[f64; 2]; 4] {
    [[0.0, 5.0], [8.0, 5.0], [8.0, peg], [LONG, peg]]
}

/// A thread of 1 mm pitch over all of the far peg.
fn on_far(name: &str, diameter: f64) -> Step {
    Step { id: name.into(), name: name.into(), ..thread(8.0, LONG, |task| task.diameter = diameter) }
}

fn turned_down() -> Step {
    lathe("turned", |_| ())
}

/// The second part, turned below all.
fn second(id: &str) -> Step {
    lathe(id, |task| task.model = 2)
}

/// The part with its peg from 30 to 48, and a cylinder of 10 from 60 to 75.
fn two(peg: f64, steps: Vec<Step>) -> Scene {
    beside(turned(&far_peg(peg), 120), 14.0, 5.0, steps)
}

fn beside(part: Vec<Triangle>, thick: f64, other: f64, steps: Vec<Step>) -> Scene {
    let mut scene = of_the(part, Far::Tailstock, thick, turned_down()).with(&turned(&[[0.0, other], [15.0, other]], 48), 60.0, [0.0; 2]);
    scene.p.tools.push(twist_drill());
    scene.steps(steps)
}

fn of(scene: &Scene, id: &str) -> Vec<String> {
    let file = build_listed(&scene.p, id, Part::Pocket, None, None, &scene.parts).unwrap_or_else(|why| panic!("{id}: {why:?}"));
    about(file.warnings)
}

fn about(lines: Vec<String>) -> Vec<String> {
    lines.into_iter().filter(|line| line.contains("the stem")).collect()
}

fn past(thread: &str, root: &str, above: &str) -> String {
    format!("This step cuts past the stem that \"turned\" above leaves and the thread of \"{thread}\" above cuts down to {root} mm, at 48 mm from the jaws' tips: only that stem drives the bar there. Move this step above \"{above}\".")
}

/// Left over 4 mm by its profile, and by an M6; taken under it by an M5.
#[test]
fn a_far_stem_that_the_thread_takes_under_4_is_told_past_it() {
    assert_eq!(of(&two(M5, vec![turned_down(), second("last")]), "last"), [""; 0]);
    let scene = two(M5, vec![turned_down(), on_far("thread", 5.0), second("last")]);
    assert_eq!(of(&scene, "last"), [past("thread", "3.7", "thread")]);
    assert_eq!(of(&two(M6, vec![turned_down(), on_far("thread", 6.0), second("last")]), "last"), [""; 0]);
    // By the bed's side of the bar: on the other part, on this one and before it.
    let flat = |from: f64, to: f64| of(&drawn_from(two(M5, vec![turned_down(), on_far("thread", 5.0), pocket("x", 0, 2.5)]), from, to), "x");
    assert_eq!(flat(61.0, 72.0), [past("thread", "3.7", "thread")]);
    assert_eq!((flat(31.0, 36.0), flat(8.0, 20.0)), (vec![], vec![]));
    // A parting off of the other part, and not that of this end.
    assert_eq!(of(&two(M5, vec![turned_down(), on_far("thread", 5.0), part_off("x", |task| task.model = 2)]), "x"), [past("thread", "3.7", "thread")]);
    assert_eq!(of(&two(M5, vec![turned_down(), on_far("thread", 5.0), far_off("x", 1, 2.0)]), "x"), [""; 0]);
}

/// As thick as the file of the thread leaves the bar there.
#[test]
fn the_stem_is_as_thick_as_the_thread_leaves_it() {
    let mut scene = in_a(Far::Tailstock, 14.0, &far_peg(M5), Step { id: "x".into(), ..on_far("thread", 5.0) });
    scene.p.steps.insert(0, turned_down());
    let (_, cut) = cut(&scene);
    let least = (0..24).map(|k| cut.stands(LONG + 0.2, f64::from(k) / 24.0, 3.0)).fold(f64::INFINITY, f64::min);
    assert!((2.0 * least - 3.7).abs() < 0.02, "{least}");
}

/// One below the step that asks, suppressed, refused, not to be run, or that ends short of the stem.
#[test]
fn a_thread_that_is_not_cut_there_thins_nothing() {
    let last = |steps: Vec<Step>| of(&two(M5, steps), "last");
    assert_eq!(last(vec![turned_down(), second("last"), on_far("thread", 5.0)]), [""; 0]);
    assert_eq!(last(vec![turned_down(), Step { suppressed: true, ..on_far("thread", 5.0) }, second("last")]), [""; 0]);
    let refused = |change: fn(&mut BarThread)| {
        let mut step = on_far("thread", 5.0);
        let Task::BarThread(task) = &mut step.task else { unreachable!() };
        change(task);
        last(vec![turned_down(), step, second("last")])
    };
    assert_eq!(refused(|task| task.tool_id = Some("flat".into())), [""; 0]);
    // For its V alone, which is told only as it is built.
    assert_eq!(refused(|task| task.tool_id = Some("narrow".into())), [""; 0]);
    assert_eq!(refused(|task| task.to = Some(LONG - 2.0)), [""; 0]);
    // Only by the list.
    let scene = two(M5, vec![turned_down(), on_far("thread", 5.0), second("last")]);
    let file = build_listed(&scene.p, "last", Part::Pocket, None, None, &scene.parts).unwrap();
    let told = below_not_run(&scene.p, 2, &file, &scene.parts, &[1]).unwrap();
    assert_eq!(about(told.warnings), [""; 0]);
}

/// Of two threads the one that leaves less, wherever in the list; and a stem that is thin by its
/// profile already is moved above that, for above the thread alone it is told again.
#[test]
fn the_step_to_mend_is_named() {
    let [coarse, fine] = [("coarse", 1.0), ("fine", 0.8)].map(|(name, pitch)| {
        let mut step = on_far(name, 5.0);
        let Task::BarThread(task) = &mut step.task else { unreachable!() };
        task.pitch = pitch;
        step
    });
    for two_of in [[coarse.clone(), fine.clone()], [fine, coarse]] {
        let steps = std::iter::once(turned_down()).chain(two_of).chain([second("last")]).collect();
        assert_eq!(of(&two(M5, steps), "last"), [past("coarse", "3.7", "coarse")]);
    }
    let thin = |steps: Vec<Step>| of(&two(2.22, steps), "last");
    let by_itself = thin(vec![turned_down(), second("last")]);
    assert!(matches!(&by_itself[..], [one] if one.contains("that \"turned\" above leaves, 3") && one.ends_with("Move this step above it.")), "{by_itself:?}");
    assert_eq!(thin(vec![turned_down(), on_far("thread", 4.5), second("last")]), [past("thread", "3.2", "turned")]);
}

/// Into the stem at the low end: beside the thread's own reach it is told still, for there it
/// stands as the profile left it.
#[test]
fn a_cut_into_the_low_stem_is_told_how_thin_the_thread_made_it() {
    let low = [[0.0, M6], [10.0, M6], [10.0, 4.0], [15.0, 4.0]];
    let scene = |thread: Option<Step>, x: f64, depth: f64| {
        let steps = std::iter::once(turned_down()).chain(thread).chain([hole_of(depth)]).collect();
        of(&holed_at(beside(turned(&low, 120), 14.0, 5.0, steps), [x, 7.0]), "x")
    };
    let m6 = |to: f64| Step { id: "thread".into(), name: "thread".into(), ..thread(0.0, to, |_| ()) };
    let whole = |is: &str| format!("This step cuts into the stem that \"turned\" above leaves{is} at 30 mm from the jaws' tips: only that stem drives the part. Keep this step clear of it.");
    let threaded = || [whole(" and the thread of \"thread\" above cuts down to 4.69 mm,")];
    for x in [28.4, 27.2] {
        assert_eq!(scene(None, x, 13.0), [whole(", 5.23 mm thick")]);
        assert_eq!(scene(Some(m6(10.0)), x, 13.0), threaded());
        // Into what the profile left, and no nearer the axis than the root.
        assert_eq!(scene(Some(m6(10.0)), x, 4.5), threaded());
        assert_eq!(scene(Some(m6(10.0)), x, 4.0), [""; 0]);
    }
    // A thread at the other end of the peg does not come there.
    let mut off = m6(10.0);
    let Task::BarThread(task) = &mut off.task else { unreachable!() };
    task.from = Some(3.0);
    assert_eq!(scene(Some(off), 28.4, 13.0), [whole(", 5.23 mm thick")]);
}

/// The same thread drawn on the part on to its face, and cut a tenth thinner than that: by the root as
/// it is cut.
fn a_drawn_thread_thins_the_stem(thinner: f64, root: &str) {
    let screw = Screw { end: DrawnEnd::Face, ..Screw::of(5.0, 1.0) };
    let mut scene = drawn(&screw.part(0.01), Far::Tailstock, |task| task.thinner = thinner);
    scene.p.tools.push(twist_drill());
    let mut scene = scene.with(&turned(&[[0.0, 3.0], [15.0, 3.0]], 48), 60.0, [0.0; 2]);
    scene.p.steps.push(second("last"));
    assert_eq!(of(&scene, "last"), [past("x", root, "x").replace("at 48", "at 42")], "{thinner}");
    scene.p.steps[1].suppressed = true;
    assert_eq!(of(&scene, "last"), [""; 0]);
}

#[test]
fn a_drawn_thread_thins_the_stem_as_one_by_its_numbers() {
    a_drawn_thread_thins_the_stem(0.0, "3.77");
}

#[test]
fn a_drawn_thread_cut_thinner_thins_the_stem_by_as_much_more() {
    a_drawn_thread_thins_the_stem(0.1, "3.67");
}

/// Of the stems that the thread runs on over it says so, and of another part's, which only the V's side
/// comes into, that it is to be kept clear of that. Past 30 to 40 the V goes to 43.45, and the stem
/// before 45 begins at 41.83.
#[test]
fn a_stem_that_the_thread_does_not_run_over_is_told_of_as_by_any_step() {
    let at = |second_at: f64| {
        let peg = turned(&[[0.0, M6], [10.0, M6]], 120);
        let scene = of_the(peg, Far::Tailstock, 12.0, thread(0.0, 10.0, |_| ())).with(&turned(&[[0.0, 5.0], [15.0, 5.0]], 48), second_at, [0.0; 2]);
        of(&scene.steps(vec![turned_down(), Step { name: "second".into(), ..second("second") }, thread(0.0, 10.0, |_| ())]), "x")
    };
    let runs_over = |x: u32, does: &str| format!("This step cuts into the stem that \"turned\" above leaves, 5.23 mm thick at {x} mm from the jaws' tips: only that stem {does}. The thread runs on over it and leaves 4.69 mm, as thick as its root.");
    let own = [runs_over(30, "drives the part"), runs_over(40, "joins the part to what holds the bar's far end")];
    let other = "This step cuts into the stem that \"second\" above leaves, 9.6 mm thick at 45 mm from the jaws' tips: only that stem drives the part. Keep this step clear of it.".to_string();
    let mut said = at(45.0);
    said.sort();
    let mut wanted = [&own[..], &[other]].concat();
    wanted.sort();
    assert_eq!(said, wanted);
    let mut said = at(50.0);
    said.sort();
    assert_eq!(said, own);
}

/// A neck is told of however thick it is, so the step goes above the parting off.
#[test]
fn a_neck_is_as_thin_as_the_thread_below_its_parting_off_made_it() {
    let rod = turned(&[[0.0, M6], [15.0, M6]], 120);
    let of_it = |neck: f64| {
        let m6 = Step { id: "thread".into(), name: "thread".into(), ..thread(5.0, 15.0, |_| ()) };
        let scene = beside(rod.clone(), 5.94, 2.5, vec![far_off("off", 1, neck), m6, second("x")]);
        of_necks(&scene)
    };
    assert_eq!(of_it(4.9), ["This step cuts past the neck that \"off\" above leaves and the thread of \"thread\" above cuts down to 4.69 mm, at 45 mm from the jaws' tips: only that neck drives the bar there. Move this step above \"off\"."]);
    // As it was typed, where the thread left it.
    assert_eq!(of_it(3.125), ["This step cuts past the neck that \"off\" above leaves, 3.125 mm thick at 45 mm from the jaws' tips: only that neck drives the bar there. Move this step above it."]);
}

/// Where a profile and a thread both leave less than the neck asked for, it is told of the one that
/// leaves the least: with a neck as thin as that the other is content.
#[test]
fn a_neck_that_cannot_be_left_names_what_left_the_least() {
    let refused = |peg: f64, diameter: f64, pitch: f64, neck: f64| {
        let mut step = on_far("thread", diameter);
        let Task::BarThread(task) = &mut step.task else { unreachable!() };
        task.pitch = pitch;
        let off = part_off("off", |task| (task.neck, task.end) = (neck, End::Far));
        build_listed(&two(peg, vec![turned_down(), step, off]).p, "off", Part::Pocket, None, None, &two(peg, Vec::new()).parts).unwrap_err()
    };
    let of_profile = refused(M6, 6.0, 1.0, 5.0);
    assert!(matches!(&of_profile[..], [one] if one.contains("\"turned\" above turns the bar down to 2.97 mm")), "{of_profile:?}");
    // A thread so coarse that its root is under half the peg.
    let of_thread = refused(M5, 5.0, 2.2, 3.0);
    assert!(matches!(&of_thread[..], [one] if one.contains("the thread of \"thread\" above goes 2.1")), "{of_thread:?}");
}

/// Through the list a changed thread is seen by the flat step below it, whose moves stay as they
/// were; and the files are the same twice.
#[test]
fn a_step_below_is_told_again_when_the_thread_changes() {
    let mut scene = drawn_from(two(M5, vec![turned_down(), on_far("thread", 5.0), pocket("x", 0, 2.5)]), 61.0, 72.0);
    let went = |scene: &Scene, cache: &mut Cache| {
        let t = timeline_given(&scene.p, cache, None, &scene.parts).unwrap();
        let built = t.steps[2].part.as_ref().unwrap().as_ref().as_ref().unwrap();
        (about(built.warnings.clone()), built.gcode.clone())
    };
    let mut cache = Cache::default();
    let (said, gcode) = went(&scene, &mut cache);
    assert_eq!(said, [past("thread", "3.7", "thread")]);
    assert_eq!(went(&scene, &mut Cache::default()), (said.clone(), gcode.clone()));
    scene.p.steps[1].suppressed = true;
    assert_eq!(went(&scene, &mut cache), (vec![], gcode.clone()));
    scene.p.steps[1].suppressed = false;
    let Task::BarThread(task) = &mut scene.p.steps[1].task else { unreachable!() };
    task.thinner = 0.1;
    assert_eq!(went(&scene, &mut cache), (vec![past("thread", "3.6", "thread")], gcode));
}
