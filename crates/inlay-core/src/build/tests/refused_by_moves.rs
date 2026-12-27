//! What a lathe profile that is refused only once its moves are made leaves to the steps
//! below it: a bit too short, more travel than there is, the housing over the jaws. Its
//! file is not given, and it does not count as cut (`build/counts.rs`). On a bar 14 across.

use super::super::counts::MADE_TO_ASK;
use super::driven::{cuts, hole_of, holed_at, of, of_necks, out, sticks, two};
use super::lathe_roughed::{mill_of, whole, BAR, LOW};
use super::parts_above::with_askew;
use super::turning_tasks::{lathe, part_off, Far, Scene};
use super::*;
use crate::axis::BarShape;
use crate::lathe::tests::shapes::turned;
use crate::model::Triangle;
use crate::parts::Parts;
use crate::timeline::{timeline_given, Cache};

/// `mill`, too short to be held at all.
fn short(mut mill: Tool) -> Tool {
    (mill.id, mill.length, mill.flute_length) = ("short".into(), Some(8.0), Some(12.0));
    mill
}

/// With a mill of 3.175 that is too short, one of 6 and one of 6 too short.
pub(super) fn with_mills(mut scene: Scene) -> Scene {
    let wide = short(mill_of("", 6.0));
    scene.p.tools.extend([short(mill_of("", 3.175)), mill_of("wide", 6.0), Tool { id: "wide-short".into(), ..wide }]);
    scene
}

pub(super) fn with(id: &str, tool: &str, change: impl Fn(&mut crate::build::Lathe)) -> Step {
    lathe(id, |task| {
        task.clearing_tool_ids = vec![tool.into()];
        change(task);
    })
}

fn cylinder(long: f64) -> Vec<Triangle> {
    turned(&[[0.0, 5.0], [long, 5.0]], 48)
}

/// A part of 30 set straight by `turn`, on a bar whose far end is free.
fn one(turn: f64, steps: Vec<Step>) -> Scene {
    one_at(LOW, turn, steps)
}

/// The same with the part from `low` on.
fn one_at(low: f64, turn: f64, steps: Vec<Step>) -> Scene {
    with_mills(with_askew(Scene::bar_of(BarShape::Round, Far::Free, BAR), &cylinder(30.0), turn, low)).steps(steps)
}

#[track_caller]
fn refused(scene: &Scene, id: &str, why: &str) {
    let went = of(scene, id);
    assert!(went.as_ref().is_err_and(|lines| lines.iter().any(|line| line.contains(why))), "{went:?}");
}

fn all_of_it() -> [String; 1] {
    [out("The bar", "73.97", "2")]
}

/// A parting off below: the bar past the part still stands on its neck.
#[test]
fn the_bar_past_a_part_whose_profile_has_no_file_still_stands() {
    for turn in [0.0, -30.0] {
        let steps = |tool: &str| vec![with("turned", tool, |_| ()), part_off("x", |_| ())];
        assert_eq!(sticks(&one(turn, steps("t-endmill")), "x"), [""; 0]);
        let scene = one(turn, steps("short"));
        refused(&scene, "turned", "too short for the collet");
        assert_eq!(sticks(&scene, "x"), all_of_it());
        // The profile goes past the bar's end, the parting off does not.
        let mut scene = one(turn, steps("t-endmill"));
        scene.p.machine.travel[0] = 60.0;
        refused(&scene, "turned", "further than the");
        assert_eq!(sticks(&scene, "x"), all_of_it());
        // The housing over a bit of 20 comes too near the jaws; that over the other does not.
        let mut scene = one_at(LOW - 10.0, turn, steps("stub"));
        crate::axis::tests::over_the_bit(&mut scene.p, 3.0, 1.0, 60.0);
        scene.p.tools.push(Tool { id: "stub".into(), length: Some(20.0), flute_length: Some(12.0), ..mill_of("", 3.175) });
        refused(&scene, "turned", "The housing over");
        assert_eq!(sticks(&scene, "x"), [out("The bar", "83.97", "2")]);
        // One above it that does give a file turned it away, and one below it.
        for tools in [["short", "t-endmill"], ["t-endmill", "short"]] {
            let [a, b] = tools;
            let scene = one(turn, vec![with("turned", a, |_| ()), with("again", b, |_| ()), part_off("x", |_| ())]);
            assert_eq!(sticks(&scene, "x"), [""; 0]);
        }
    }
}

/// A profile of a stretch below: the same of the bar it leaves.
#[test]
fn a_profile_below_one_with_no_file_counts_all_the_bar() {
    let thin = turned(&[[0.0, 6.0], [2.0, 6.0], [2.0, 2.0], [60.0, 2.0]], 48);
    let of = |tool: &str| {
        let steps = vec![with("above", tool, |_| ()), lathe("x", |task| task.to = Some(20.0))];
        sticks(&with_mills(Scene::bar_of(BarShape::Round, Far::Free, BAR).with(&thin, LOW, [0.0; 2])).steps(steps), "x")
    };
    assert_eq!(of("t-endmill"), [out("The bar", "58", "4")]);
    assert_eq!(of("short"), [out("The bar", "68", "4")]);
}

/// Two profiles of a part, the one of the thin neck with no file: a cut that is clear of
/// that and comes into the neck that is there says so.
#[test]
fn a_neck_that_is_not_cut_hides_none_that_is() {
    let hole = |first: (&str, f64), second: (&str, f64), at: f64, depth: f64| {
        let steps = vec![with("one", first.0, |task| task.neck = first.1), with("two", second.0, |task| task.neck = second.1), hole_of(depth)];
        of_necks(&holed_at(with_mills(two(Far::Tailstock, steps)), [at, 7.0]))
    };
    // 1.5 over the axis.
    assert_eq!(hole(("t-endmill", 2.0), ("t-endmill", 4.0), 37.0, 5.5), [""; 0]);
    assert_eq!(hole(("short", 2.0), ("t-endmill", 4.0), 37.0, 5.5), [cuts("into", "two", "4")]);
    assert_eq!(hole(("t-endmill", 4.0), ("short", 2.0), 37.0, 5.5), [cuts("into", "one", "4")]);
    assert_eq!(hole(("t-endmill", 2.0), ("short", 4.0), 37.0, 5.5), [""; 0]);
    assert_eq!(hole(("short", 2.0), ("short", 4.0), 37.0, 5.5), [""; 0]);
    // Past the slot that is there, in the wider one that is not.
    assert_eq!(hole(("wide", 2.0), ("t-endmill", 2.0), 41.0, 4.5), [""; 0]);
    assert_eq!(hole(("wide-short", 2.0), ("t-endmill", 2.0), 41.0, 4.5), [cuts("past", "two", "2")]);
}

/// What such a profile did not leave: its neck, its stem and a thin bar. Only how far the low
/// end is finished, which is of the moves, goes by it as by one with a file.
#[test]
fn a_profile_with_no_file_left_no_neck_no_stem_and_no_thin_bar() {
    let hole = |tool: &str| of_necks(&holed_at(with_mills(two(Far::Tailstock, vec![with("turned", tool, |_| ()), hole_of(13.0)])), [37.0, 7.0]));
    assert_eq!(hole("t-endmill"), [cuts("into", "turned", "2")]);
    assert_eq!(hole("short"), [""; 0]);
    // The stem: a thicker neck is refused only below one that gives a file.
    let off = |tool: Option<&str>| {
        let first = tool.map(|tool| with("turned", tool, |_| ()));
        of(&one(0.0, first.into_iter().chain([part_off("x", |task| task.neck = 6.0)]).collect()), "x")
    };
    assert!(off(None).is_ok());
    assert!(off(Some("short")).is_ok());
    assert!(off(Some("t-endmill")).unwrap_err()[0].starts_with("A neck of 6 mm cannot be left"));
    // As far along a sloping end as the wider mill's stem goes, and no less than without.
    let slope = turned(&[[0.0, 1.0], [12.0, 5.0], [30.0, 5.0]], 48);
    let furthest = |tool: Option<&str>| {
        let first = tool.map(|tool| with("turned", tool, |_| ()));
        let scene = with_mills(Scene::bar_of(BarShape::Round, Far::Free, BAR).with(&slope, LOW, [0.0; 2])).steps(first.into_iter().chain([part_off("x", |_| ())]).collect());
        let file = whole(&scene, "x");
        file.interpreted.segments.iter().filter(|s| !s.rapid).map(|s| s.to[0]).fold(f64::NEG_INFINITY, f64::max)
    };
    assert!(furthest(Some("wide-short")) > furthest(None) + 0.1);
    assert_eq!(furthest(Some("wide-short")), furthest(Some("wide")));
    let thin = turned(&[[0.0, 5.0], [2.0, 5.0], [2.0, 2.0], [12.0, 2.0], [12.0, 5.0], [15.0, 5.0]], 48);
    let beside = |tool: Option<&str>| {
        let first = tool.map(|tool| with("above", tool, |task| task.to = Some(13.0)));
        let scene = Scene::bar_of(BarShape::Round, Far::Free, [66.0, 14.0]).with(&thin, 20.0, [0.0; 2]).with(&cylinder(15.0), 45.0, [0.0; 2]);
        sticks(&with_mills(scene).steps(first.into_iter().chain([lathe("x", |task| task.model = 2)]).collect()), "x")
    };
    assert_eq!(beside(None), [""; 0]);
    assert_eq!(beside(Some("short")), [""; 0]);
    assert_eq!(beside(Some("t-endmill")), [out("\"part2.step\"", "38", "4")]);
}

/// Past a parting off a profile is refused for that already: what its moves would be
/// refused for as well changes nothing below.
#[test]
fn one_past_a_parting_off_is_left_out_either_way() {
    let said = |tool: &str| {
        let scene = Scene::bar_of(BarShape::Round, Far::Free, BAR).with(&cylinder(10.0), 20.0, [0.0; 2]).with(&cylinder(10.0), 40.0, [0.0; 2]).with(&cylinder(10.0), 60.0, [0.0; 2]);
        sticks(&with_mills(scene).steps(vec![part_off("off", |task| task.model = 2), with("turned", tool, |task| task.model = 3), part_off("x", |_| ())]), "x")
    };
    assert_eq!(said("t-endmill"), [out("The bar", "69.97", "2")]);
    assert_eq!(said("short"), said("t-endmill"));
}

/// The list's own checks take the necks of the files that are given: with a neck that is
/// not cut they find what they find without that step.
#[test]
fn the_lists_checks_take_no_neck_of_a_profile_with_no_file() {
    let found = |first: Vec<Step>| {
        let mut scene = with_mills(Scene::bar_of(BarShape::Round, Far::Tailstock, [48.0, 14.0]).with(&cylinder(10.0), LOW, [0.0; 2]));
        scene.p.tools.push(twist_drill());
        let scene = holed_at(scene.steps(first.into_iter().chain([hole_of(13.0)]).collect()), [28.0, 7.0]);
        let t = timeline_given(&scene.p, &mut Cache::default(), None, &scene.parts).unwrap();
        let last = t.steps.last().unwrap();
        assert_eq!(last.errors, [""; 0]);
        last.problems.iter().map(|problem| format!("{:?}", problem.kind)).collect::<Vec<_>>()
    };
    let without = found(Vec::new());
    assert_eq!(found(vec![with("turned", "short", |_| ())]), without);
    assert_ne!(found(vec![with("turned", "t-endmill", |_| ())]), without);
}

/// With its part not at hand a profile gives no file, and turned nothing away.
#[test]
fn a_part_not_at_hand_leaves_the_bar_past_it() {
    let scene = Scene::bar_of(BarShape::Round, Far::Free, BAR).with(&cylinder(15.0), 17.0, [0.0; 2]).with(&cylinder(15.0), 45.0, [0.0; 2]);
    let scene = scene.steps(vec![lathe("turned", |task| task.model = 2), part_off("x", |_| ())]);
    assert_eq!(sticks(&scene, "x"), [out("The bar", "46.97", "2")]);
    let mut own = Parts::none();
    let placed = &scene.p.design.as_ref().unwrap().models[0];
    own.insert(1, scene.parts.of(placed).unwrap().clone().into());
    let scene = Scene { parts: own, ..scene };
    assert!(of(&scene, "turned").is_err());
    assert_eq!(sticks(&scene, "x"), [out("The bar", "72.97", "2")]);
}

/// Through the list: what is said below goes with the mill of the step above.
#[test]
fn a_parting_off_is_built_again_when_the_profile_above_loses_its_file() {
    let scene = with_mills(Scene::bar_of(BarShape::Round, Far::Free, [48.0, 14.0]).with(&cylinder(10.0), LOW, [0.0; 2]));
    let mut scene = scene.steps(vec![with("turned", "t-endmill", |_| ()), part_off("x", |_| ())]);
    let mut cache = Cache::default();
    let mut said = |scene: &Scene| {
        let t = timeline_given(&scene.p, &mut cache, None, &scene.parts).unwrap();
        let part = t.steps[1].part.clone().unwrap();
        part.as_ref().as_ref().unwrap().warnings.iter().filter(|line| line.contains(" sticks out ")).cloned().collect::<Vec<_>>()
    };
    assert_eq!(said(&scene), [""; 0]);
    scene.p.steps[0] = with("turned", "short", |_| ());
    assert_eq!(said(&scene), [out("The bar", "35.97", "2")]);
    scene.p.steps[0] = with("turned", "t-endmill", |_| ());
    assert_eq!(said(&scene), [""; 0]);
}

#[test]
fn a_step_below_a_profile_with_no_file_is_the_same_file_twice() {
    let scene = one(-30.0, vec![with("turned", "short", |_| ()), part_off("x", |_| ())]);
    assert_eq!(whole(&scene, "x"), whole(&scene, "x"));
}

/// What an ordinary list asks: nothing where each step was built in turn. Of a parting off
/// built by itself each profile above it is asked, once, and none where nothing hangs on it.
#[test]
fn the_moves_of_a_profile_are_not_made_twice() {
    let asked = |scene: &Scene, ids: &[&str]| {
        let before = MADE_TO_ASK.get();
        ids.iter().for_each(|id| assert!(of(scene, id).is_ok()));
        MADE_TO_ASK.get() - before
    };
    let list = || vec![with("rough", "wide", |_| ()), with("turned", "t-endmill", |_| ()), part_off("x", |_| ())];
    assert_eq!(asked(&one(0.0, list()), &["rough", "turned", "x"]), 0);
    // Another neck is asked for: the profiles stay as they were.
    let mut scene = one(0.0, list());
    scene.p.steps[2] = part_off("x", |task| task.neck = 3.0);
    assert_eq!(asked(&scene, &["x"]), 0);
    // On a bar that no test built before on this thread.
    let mut scene = one(-30.0, list());
    assert_eq!(asked(&scene, &["x", "x"]), 2);
    // The far end held, nothing sticks out.
    scene.p.base.held = Scene::bar_of(BarShape::Round, Far::Tailstock, BAR).p.base.held;
    assert_eq!(asked(&scene, &["x"]), 0);
}
