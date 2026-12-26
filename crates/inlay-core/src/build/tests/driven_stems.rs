//! What is said of a cut into the stem that a lathe profile leaves at its part's low end,
//! and of a second profile of a part that goes past the neck of the first. On a bar 14
//! across, with a part from 20 to 35 and the next from 45 to 60.

use super::driven::{cuts, drawn, facing, hole_of, holed_at, of, of_necks, two};
use super::lathe_roughed::{cut, cut_as_built, mill_of, moves_of, round_bar, stands, whole, BAR, CELL};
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
    format!("This step cuts into the stem that \"{name}\" above leaves, {thick} mm thick at 20 mm from the bar's end in the chuck: only that stem drives the part. Keep this step clear of it.")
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
    assert_eq!((faced(3.5), faced(5.5)), (vec![], vec![into("turned", THICK)]));
    // One that only touches the part is none of it.
    assert_eq!(stems(&drawn(two(Far::Tailstock, vec![first(), pocket("x", 0, 3.5)]), 13.0, 20.5)), [into("turned", THICK)]);
}

/// The profile of another part cuts into it with the slot of its neck.
#[test]
fn the_slot_of_the_part_before_is_a_cut_into_the_stem() {
    let part = |long: f64| turned(&[[0.0, 5.0], [long, 5.0]], 48);
    let of_place = |at: f64| {
        let scene = Scene::bar_of(BarShape::Round, Far::Tailstock, BAR).with(&part(15.0), 40.0, [0.0; 2]).with(&part(10.0), at, [0.0; 2]);
        stems(&scene.steps(vec![lathe("turned", |_| ()), lathe("x", |task| task.model = 2)]))
    };
    // Its slot ends 4.17 past its part, and the stem begins 3.17 before the other.
    assert_eq!(of_place(22.0), [""; 0]);
    assert_eq!(of_place(25.0), [into("turned", THICK).replace("at 20", "at 40")]);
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
    assert_eq!(said(vec![first(), lathe("x", |task| task.neck = 1.0)]), [""; 0]);
    // Parted off above, over the neck in the slot.
    assert_eq!(said(vec![first(), part_off("off", |_| ()), hole_of(5.5)]), [""; 0]);
    // A parting off that is refused or suppressed did not.
    assert_eq!(said(vec![first(), part_off("off", |task| task.tool_id = None), hole_of(5.5)]), [into("turned", THICK)]);
    assert_eq!(said(vec![first(), Step { suppressed: true, ..part_off("off", |_| ()) }, hole_of(5.5)]), [into("turned", THICK)]);
    // One of the other part leaves this one on its stem.
    assert_eq!(said(vec![first(), part_off("off", |task| task.model = 2), hole_of(5.5)]), [into("turned", THICK)]);
    // The stretch begins inside the part, the profile is suppressed or refused, or its stem
    // is as thick as the bar.
    assert_eq!(said(vec![lathe("turned", |task| task.from = Some(3.0)), hole_of(5.5)]), [""; 0]);
    assert_eq!(said(vec![Step { suppressed: true, ..first() }, hole_of(5.5)]), [""; 0]);
    assert_eq!(said(vec![lathe("turned", |task| task.clearing_tool_ids.clear()), hole_of(5.5)]), [""; 0]);
    assert_eq!(said(vec![lathe("turned", |task| task.neck = 14.0), hole_of(5.5)]), [""; 0]);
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

/// Of two the one with a file to run is named, and one alone whether it has or not.
#[test]
fn a_stem_with_no_file_to_run_is_named_last() {
    let scene = stepped(vec![lathe("thin", |_| ()), with("wide", "wide", |_| ()), hole_of(13.0)], 18.4);
    let file = whole(&scene, "x");
    let below = |not_run: &[usize]| crate::build::below_not_run(&scene.p, 2, &file, &scene.parts, not_run).map(|told| told.warnings.into_iter().filter(|line| line.contains("the stem")).collect::<Vec<_>>());
    assert_eq!(below(&[0]), None);
    assert_eq!(below(&[1]).map(|said| said.iter().map(|line| line.contains("\"thin\" above leaves, 5.3")).collect()), Some(vec![true]));
    assert_eq!(below(&[0, 1]), None);
}

/// Through the list a step above changed is seen by the one below, and its file is the same
/// but for what it says.
#[test]
fn a_step_below_is_told_again_when_the_profile_changes() {
    let mut scene = holed_at(two(Far::Tailstock, vec![lathe("turned", |_| ()), hole_of(13.0)]), [18.4, 7.0]);
    let mut cache = Cache::default();
    let mut went = |p: &Project| {
        let t = timeline_given(p, &mut cache, None, &scene.parts).unwrap();
        let built = t.steps[1].part.as_ref().unwrap().as_ref().as_ref().unwrap().clone();
        (built.warnings.iter().filter(|line| line.contains("the stem")).cloned().collect::<Vec<_>>(), built.gcode)
    };
    let (said, gcode) = went(&scene.p);
    assert_eq!(said, [into("turned", THICK)]);
    scene.p.steps[0] = lathe("turned", |task| task.neck = 11.0);
    assert_eq!(went(&scene.p), (vec![into("turned", "11")], gcode.clone()));
    scene.p.steps[0] = lathe("turned", |task| task.from = Some(3.0));
    assert_eq!(went(&scene.p), (vec![], gcode));
}

/// The first profile of a part leaves its neck, and the second of the same part goes past the
/// slot that is in, through bar as thick as it was.
#[test]
fn a_second_profile_that_goes_past_the_neck_of_the_first_is_warned_of() {
    let scene = |steps: Vec<Step>| one(Far::Tailstock, steps);
    let after = |first: Step, second: Step| of_necks(&scene(vec![first, second]));
    let six = |neck: f64| with("turned", "wide", move |task| task.neck = neck);
    for neck in [2.0, 1.0, 6.0] {
        assert_eq!(after(six(2.0), with("x", "eight", move |task| task.neck = neck)), [cuts("past", "turned", "2")]);
        assert_eq!(after(six(2.0), with("x", "wide", move |task| (task.neck, task.allowance) = (neck, 0.6))), [cuts("past", "turned", "2")]);
        // Within the slot of the first: the same mill, a narrower one, less left for the
        // finish, a stretch that ends in the part.
        for tool in ["wide", "t-endmill"] {
            assert_eq!(after(six(2.0), with("x", tool, move |task| (task.neck, task.allowance) = (neck, 0.0))), [""; 0]);
            assert_eq!(after(six(2.0), with("x", tool, move |task| task.neck = neck)), [""; 0]);
        }
        assert_eq!(after(six(2.0), with("x", "eight", move |task| (task.neck, task.to) = (neck, Some(12.0)))), [""; 0]);
    }
    // In a slot that a third made as wide, with a neck no thicker, it cuts nothing more; with
    // a thicker one it does.
    let third = |neck: f64| of_necks(&scene(vec![with("between", "eight", move |task| task.neck = neck), six(2.0), with("x", "eight", |_| ())]));
    assert_eq!(third(2.0), [""; 0]);
    assert_eq!(third(5.0), [cuts("past", "turned", "2")]);
    // In the other order the first is told nothing.
    assert_eq!(after(with("turned", "eight", |_| ()), with("x", "wide", |_| ())), [""; 0]);

    // The bar is as thick as it was past the slot of the first, and the second turns it.
    let scene = scene(vec![six(2.0), with("x", "eight", |_| ())]);
    let [first, second] = ["turned", "x"].map(|id| whole(&scene, id));
    let (stock, problems) = cut(&scene.p, &first, &moves_of(&scene.p, &first, 1), round_bar(CELL));
    assert_eq!((problems, stands(&stock, 42.8, 45.1)), (vec![], [7.0; 2]));
    assert!((stands(&stock, 36.0, 39.0)[0] - 1.0).abs() < 0.011);
    let (stock, _) = cut(&scene.p, &second, &moves_of(&scene.p, &second, 1), stock);
    assert!(stands(&stock, 42.8, 45.1)[0] < 5.0, "{:?}", stands(&stock, 42.8, 45.1));
    assert_eq!(whole(&scene, "x"), second);
}
