//! What is said of a cut into the stem that a lathe profile leaves at its part's low end,
//! and of a profile of a part that goes past the neck at its far end. On a bar 14
//! across, with a part from 20 to 35 and the next from 45 to 60. The stem at the far end is
//! tried in `lathe_far_stem`.

use super::driven::{cuts, drawn, facing, hole_of, holed_at, of, of_necks, two};
use super::lathe_roughed::{cut_as_built, mill_of, stands, whole, BAR, CELL};
use super::part_off_far::far_off;
use super::turning_tasks::{lathe, part_off, to, Far, Scene};
use super::*;
use crate::axis::BarShape;
use crate::lathe::tests::shapes::turned;
use crate::timeline::{timeline_given, Cache};
use crate::turn::tests::{contour, pocket};

pub(super) fn stems(scene: &Scene) -> Vec<String> {
    of(scene, "x").unwrap().into_iter().filter(|line| line.contains("the stem")).collect()
}

/// What stands before a square end of a radius of 5 with a mill of 3.175.
pub(super) const THICK: &str = "9.6";

pub(super) fn into(name: &str, thick: &str) -> String {
    format!("This step cuts into the stem that \"{name}\" above leaves, {thick} mm thick at 20 mm from the jaws' tips: only that stem drives the part. Keep this step clear of it.")
}

/// The same of the stem at the far end, 35.
pub(super) fn into_far(name: &str, thick: &str) -> String {
    format!("This step cuts into the stem that \"{name}\" above leaves, {thick} mm thick at 35 mm from the jaws' tips: only that stem joins the part to what holds the bar's far end. Keep this step clear of it.")
}

/// A part from 20 to 35, of a radius of 3 over its last 4 mm: at its far end a mill of 6
/// leaves a stem 5 across, one of 3.175 5.31 and one of 2 5.75.
pub(super) fn stepped_far(steps: Vec<Step>, at: [f64; 2]) -> Scene {
    let part = turned(&[[0.0, 5.0], [11.0, 5.0], [11.0, 3.0], [15.0, 3.0]], 48);
    let mut scene = Scene::bar_of(BarShape::Round, Far::Tailstock, BAR).with(&part, 20.0, [0.0; 2]);
    scene.p.tools.push(twist_drill());
    scene.p.tools.extend([mill_of("wide", 6.0), mill_of("narrow", 2.0)]);
    holed_at(scene, at).steps(steps)
}

fn with(name: &str, tool: &str, change: impl Fn(&mut Lathe)) -> Step {
    lathe(name, |task| {
        task.clearing_tool_ids = vec![tool.into()];
        change(task);
    })
}

/// The first of the parts alone in the bar.
fn one(far: Far, steps: Vec<Step>) -> Scene {
    let mut scene = Scene::bar_of(BarShape::Round, far, BAR).with(&turned(&[[0.0, 5.0], [15.0, 5.0]], 48), 20.0, [0.0; 2]).steps(steps);
    scene.p.tools.extend([twist_drill(), mill_of("wide", 6.0), mill_of("eight", 8.0)]);
    scene
}

/// The stem goes from 16.835 to 20.
#[test]
fn a_cut_into_the_stem_of_a_part_is_warned_of() {
    let first = || lathe("turned", |_| ());
    let of_hole = |far: Far, at: [f64; 2], depth: f64| stems(&holed_at(one(far, vec![first(), hole_of(depth)]), at));
    for far in [Far::Tailstock, Far::Free] {
        // Through the axis, 4 over it and 5; beside it.
        assert_eq!(of_hole(far, [18.4, 7.0], 13.0), [into("turned", THICK)]);
        assert_eq!(of_hole(far, [18.4, 7.0], 3.0), [into("turned", THICK)]);
        assert_eq!(of_hole(far, [18.4, 7.0], 2.0), [""; 0]);
        assert_eq!(of_hole(far, [18.4, 13.5], 13.0), [""; 0]);
        // In the part and in the whole bar before the stem, clear of it and over its end.
        assert_eq!(of_hole(far, [21.6, 7.0], 13.0), [""; 0]);
        assert_eq!(of_hole(far, [21.2, 7.0], 13.0), [into("turned", THICK)]);
        assert_eq!(of_hole(far, [15.2, 7.0], 13.0), [""; 0]);
        assert_eq!(of_hole(far, [15.6, 7.0], 13.0), [into("turned", THICK)]);
        // As thick as it is said to be: what the file leaves of the bar there.
        let scene = one(far, vec![first()]);
        let (stock, _) = cut_as_built(&scene, &whole(&scene, "turned"), CELL);
        assert!((2.0 * stands(&stock, 17.0, 20.0)[1] - 9.6).abs() < 0.02, "{:?}", stands(&stock, 17.0, 20.0));
    }
    // Beside a dome the mills come down to half the part's thickness.
    let round = |x: f64| (25.0 - (x - 5.0).powi(2)).max(0.0).sqrt();
    let mut dome: Vec<[f64; 2]> = (0..=20).map(|i| f64::from(i) * 0.25).map(|x| [x, round(x)]).collect();
    dome.push([15.0, 5.0]);
    let of_dome = |depth: f64| {
        let mut scene = Scene::bar_of(BarShape::Round, Far::Free, BAR).with(&turned(&dome, 60), 20.0, [0.0; 2]).steps(vec![first(), hole_of(depth)]);
        scene.p.tools.push(twist_drill());
        stems(&holed_at(scene, [18.4, 7.0]))
    };
    assert_eq!(of_dome(5.0), [into("turned", "4.65")]);
    assert_eq!(of_dome(4.0), [""; 0]);
    // Every kind of flat step just below the part, from underneath too.
    let deep = |mut step: Step| {
        match &mut step.task {
            Task::Contour { depth, .. } => *depth = Some(6.5),
            Task::Facing { depth, .. } => *depth = 6.5,
            _ => {}
        }
        step
    };
    for step in [pocket("x", 0, 6.5), pocket("x", 0, 3.5), deep(contour("x", 0, vec![])), deep(facing())] {
        for degrees in [0.0, 180.0] {
            assert_eq!(stems(&drawn(two(Far::Tailstock, vec![first(), to("t", degrees), step.clone()]), 16.0, 19.8)), [into("turned", THICK)], "{degrees}");
        }
        // On the part itself, however deep; above the profile.
        assert_eq!(stems(&drawn(two(Far::Tailstock, vec![first(), step.clone()]), 24.0, 31.0)), [""; 0]);
        assert_eq!(stems(&drawn(two(Far::Tailstock, vec![step, lathe("turned", |_| ())]), 16.0, 19.8)), [""; 0]);
    }
    // A flat of the part that runs out past its end takes no more of the stem than of the
    // part, up to half as far from the axis as that reaches.
    let flat = |depth: f64, from: f64| stems(&drawn(two(Far::Tailstock, vec![first(), pocket("x", 0, depth)]), from, 31.0));
    for from in [13.0, 17.0, 19.0] {
        assert_eq!(flat(3.5, from), [""; 0]);
        assert_eq!(flat(4.4, from), [""; 0]);
        assert_eq!(flat(4.6, from), [into("turned", THICK)]);
        assert_eq!(flat(6.5, from), [into("turned", THICK)]);
    }
    // All of the bar faced at a slant.
    let faced = |deep: f64| {
        let mut step = Step { region_ids: Vec::new(), ..facing() };
        let Task::Facing { depth, .. } = &mut step.task else { unreachable!() };
        *depth = deep;
        stems(&two(Far::Tailstock, vec![first(), to("t", 28.6), step]))
    };
    assert_eq!((faced(3.5), faced(5.5)), (vec![], vec![into("turned", THICK), into_far("turned", THICK)]));
    // One that only touches the part is none of it.
    assert_eq!(stems(&drawn(two(Far::Tailstock, vec![first(), pocket("x", 0, 3.5)]), 13.0, 20.5)), [into("turned", THICK)]);
}

/// The stem of a part is in the way of the mills past the end of the one before it, where that
/// is the thinner of the two.
#[test]
fn the_profile_of_the_part_before_is_a_cut_into_the_stem() {
    let part = |long: f64, radius: f64| turned(&[[0.0, radius], [long, radius]], 48);
    let of_place = |at: f64, radius: f64| {
        let scene = Scene::bar_of(BarShape::Round, Far::Tailstock, BAR).with(&part(15.0, 5.0), 40.0, [0.0; 2]).with(&part(10.0, radius), at, [0.0; 2]);
        stems(&scene.steps(vec![lathe("turned", |_| ()), lathe("x", |task| task.model = 2)]))
    };
    // Its mill goes 3.17 past its part, and the stem begins 3.17 before the other.
    assert_eq!(of_place(23.6, 3.0), [""; 0]);
    assert_eq!(of_place(25.0, 3.0), [into("turned", THICK).replace("at 20", "at 40")]);
    assert_eq!(of_place(25.0, 5.0), [""; 0]);
}

/// Where there is no stem, and where cutting it is what the step is for.
#[test]
fn nothing_is_said_of_a_stem_that_is_not_there() {
    let said = |steps: Vec<Step>| stems(&holed_at(two(Far::Tailstock, steps), [18.4, 7.0]));
    let first = || lathe("turned", |_| ());
    assert_eq!(said(vec![first(), hole_of(5.5)]), [into("turned", THICK)]);
    // Its own parting off and a second profile of it.
    assert_eq!(said(vec![first(), part_off("x", |_| ())]), [""; 0]);
    assert_eq!(said(vec![first(), part_off("x", |task| task.neck = 0.0)]), [""; 0]);
    assert_eq!(said(vec![first(), lathe("x", |_| ())]), [""; 0]);
    // Parted off above, over the neck in the slot.
    assert_eq!(said(vec![first(), part_off("off", |_| ()), hole_of(5.5)]), [""; 0]);
    // A parting off that is refused or suppressed did not.
    assert_eq!(said(vec![first(), part_off("off", |task| task.tool_id = None), hole_of(5.5)]), [into("turned", THICK)]);
    assert_eq!(said(vec![first(), Step { suppressed: true, ..part_off("off", |_| ()) }, hole_of(5.5)]), [into("turned", THICK)]);
    // One of the other part leaves this one on its stem.
    assert_eq!(said(vec![first(), part_off("off", |task| task.model = 2), hole_of(5.5)]), [into("turned", THICK)]);
    // The stretch begins inside the part, or the profile is suppressed or refused.
    assert_eq!(said(vec![lathe("turned", |task| task.from = Some(3.0)), hole_of(5.5)]), [""; 0]);
    assert_eq!(said(vec![Step { suppressed: true, ..first() }, hole_of(5.5)]), [""; 0]);
    assert_eq!(said(vec![lathe("turned", |task| task.clearing_tool_ids.clear()), hole_of(5.5)]), [""; 0]);
}

/// A part of a radius of 3 and, 4 mm on, of 5: the stem of the mill of 3.175 is 5.31 across,
/// and that of one of 6, which reaches to 14, is 5.
fn stepped(steps: Vec<Step>, x: f64) -> Scene {
    let part = turned(&[[0.0, 3.0], [4.0, 3.0], [4.0, 5.0], [15.0, 5.0]], 48);
    let mut scene = Scene::bar_of(BarShape::Round, Far::Tailstock, BAR).with(&part, 20.0, [0.0; 2]);
    scene.p.tools.extend([twist_drill(), mill_of("wide", 6.0)]);
    let design = scene.p.design.as_mut().unwrap();
    design.regions.truncate(1);
    holed_at(scene, [x, 7.0]).steps(steps)
}

#[test]
fn of_two_profiles_of_a_part_the_thinnest_stem_is_said() {
    let thin = || lathe("thin", |_| ());
    let wide = || with("wide", "wide", |_| ());
    for order in [[thin(), wide()], [wide(), thin()]] {
        let said = |x: f64, depth: f64| stems(&stepped(order.iter().cloned().chain([hole_of(depth)]).collect(), x));
        assert_eq!(said(18.4, 13.0), [into("wide", "5")]);
        assert_eq!(said(15.2, 5.0), [into("wide", "5")]);
        assert_eq!(said(18.4, 4.0), [""; 0]);
    }
}

/// Of two the one that counts as cut is named, and none where neither does.
#[test]
fn a_stem_with_no_file_to_run_is_not_named() {
    let scene = stepped(vec![lathe("thin", |_| ()), with("wide", "wide", |_| ()), hole_of(13.0)], 18.4);
    let file = whole(&scene, "x");
    let below = |not_run: &[usize]| crate::build::below_not_run(&scene.p, 2, &file, &scene.parts, not_run).map(|told| told.warnings.into_iter().filter(|line| line.contains("the stem")).collect::<Vec<_>>());
    assert_eq!(below(&[0]), None);
    assert_eq!(below(&[1]).map(|said| said.iter().map(|line| line.contains("\"thin\" above leaves, 5.3")).collect()), Some(vec![true]));
    assert_eq!(below(&[0, 1]), Some(vec![]));
}

/// Through the list a step above changed is seen by the one below, and its file is the same
/// but for what it says.
#[test]
fn a_step_below_is_told_again_when_the_profile_changes() {
    let mut scene = holed_at(two(Far::Tailstock, vec![lathe("turned", |_| ()), hole_of(13.0)]), [18.4, 7.0]);
    scene.p.tools.push(mill_of("wide", 6.0));
    let mut cache = Cache::default();
    let mut went = |p: &Project| {
        let t = timeline_given(p, &mut cache, None, &scene.parts).unwrap();
        let built = t.steps[1].part.as_ref().unwrap().as_ref().as_ref().unwrap().clone();
        (built.warnings.iter().filter(|line| line.contains("the stem")).cloned().collect::<Vec<_>>(), built.gcode)
    };
    let (said, gcode) = went(&scene.p);
    assert_eq!(said, [into("turned", THICK)]);
    scene.p.steps[0] = with("turned", "wide", |_| ());
    assert_eq!(went(&scene.p), (vec![into("turned", "8.35")], gcode.clone()));
    scene.p.steps[0] = lathe("turned", |task| task.from = Some(3.0));
    assert_eq!(went(&scene.p), (vec![], gcode));
}

/// The far end parted off above, a profile of the part that goes past that slot turns bar that
/// only the neck drives; one within it says nothing.
#[test]
fn a_profile_that_goes_past_the_neck_of_its_own_part_is_warned_of() {
    let after = |tool: &str, to: Option<f64>| of_necks(&one(Far::Tailstock, vec![far_off("turned", 1, 2.0), with("x", tool, move |task| task.to = to)]));
    // The slot ends 3.97 past the part, and the mills go as far as they are wide.
    assert_eq!(after("t-endmill", None), [""; 0]);
    assert_eq!(after("wide", None), [cuts("past", "turned", "2")]);
    assert_eq!(after("eight", None), [cuts("past", "turned", "2")]);
    assert_eq!(after("eight", Some(12.0)), [""; 0]);
    // The profile above, it is told nothing.
    assert_eq!(of_necks(&one(Far::Tailstock, vec![with("x", "eight", |_| ()), far_off("off", 1, 2.0)])), [""; 0]);
}
