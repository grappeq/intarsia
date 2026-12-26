//! What still drives the bar and how far it sticks out once a step above has turned it
//! thin or cut it off, and what a neck covers of the part. On a bar 14 across.

use super::lathe_finished::{OVER, UNDER};
use super::lathe_roughed::{cut_as_built, mill_of, scene_of, stands, whole, BAR, CELL, LOW};
use super::part_off_cut::list;
use super::turning_tasks::{lathe, part_off, to, Far, Scene};
use super::*;
use crate::axis::BarShape;
use crate::lathe::tests::shapes::turned;
use crate::timeline::{timeline_given, Cache};
use crate::turn::tests::{contour, pocket, step};

/// Part 1 from 20 to 35 and part 2 from 45 to 60.
pub(super) fn two(far: Far, steps: Vec<Step>) -> Scene {
    let part = turned(&[[0.0, 5.0], [15.0, 5.0]], 48);
    let mut scene = Scene::bar_of(BarShape::Round, far, BAR).with(&part, 20.0, [0.0; 2]).with(&part, 45.0, [0.0; 2]).steps(steps);
    scene.p.tools.push(twist_drill());
    scene
}

/// With its drawn shape 0 from `from` to `to` along the bar.
pub(super) fn drawn(mut scene: Scene, from: f64, to: f64) -> Scene {
    scene.p.design.as_mut().unwrap().regions[0].outer = vec![[from, 4.0], [to, 5.0], [to, 9.5], [from, 10.0]];
    scene
}

pub(super) fn of(scene: &Scene, id: &str) -> Result<Vec<String>, Vec<String>> {
    build_listed(&scene.p, id, Part::Pocket, None, None, &scene.parts).map(|built| built.warnings)
}

fn second(id: &str) -> Step {
    lathe(id, |task| task.model = 2)
}

pub(super) fn facing() -> Step {
    let task = Task::Facing { above: 0.0, above_auto: false, depth: 1.0, start_depth: 0.0, margin: 0.0, margin_auto: false, tool_id: Some("t-endmill".into()), pattern: Default::default(), direction: Default::default(), stop: Default::default(), stop_past: 0.0 };
    step("x", vec![0], task)
}

fn holes() -> Step {
    step("x", vec![0], Task::Drill { depth: Some(3.0), depth_of: DrillDepth::Point, start_depth: 0.0, pause: 0, tool_id: Some("t-drill".into()) })
}

/// A round hole of 3 drawn at `x`.
fn with_a_hole(mut scene: Scene, x: f64) -> Scene {
    let hole = drawn_circle(0, [x, 7.0], 3.0);
    scene.p.design.as_mut().unwrap().regions[0].outer = hole.outer;
    scene
}

pub(super) const ON_A_NECK: &str = "\"off\" above leaves only a neck to drive the bar past its slot, and this step cuts there: move this step above it.";
const IN_TWO: &str = "\"off\" above cuts the bar in two, and nothing is cut after that: move this step above it.";

/// Right through, the piece past the slot is loose: nothing is cut any more, the part
/// beside it nor the bar in the chuck.
#[test]
fn nothing_is_cut_of_a_bar_cut_in_two() {
    let off = |model: u32| part_off("off", |task| (task.model, task.neck) = (model, 0.0));
    let refused = |scene: Scene| assert_eq!(of(&scene, "x"), Err(vec![IN_TWO.to_string()]));
    refused(two(Far::Tailstock, vec![off(1), second("x")]));
    refused(two(Far::Tailstock, vec![off(1), part_off("x", |task| task.model = 2)]));
    // Nearer the chuck too.
    refused(two(Far::Tailstock, vec![off(2), lathe("x", |_| ())]));
    refused(drawn(two(Far::Tailstock, vec![off(2), pocket("x", 0, 2.0)]), 24.0, 31.0));
    refused(drawn(two(Far::Tailstock, vec![off(1), pocket("x", 0, 2.0)]), 65.0, 72.0));
    // Suppressed it cuts nothing, and a turn of the bar is no cut.
    let mut scene = two(Far::Tailstock, vec![off(1), to("t", 90.0), second("x")]);
    assert_eq!(crate::turn::refusals(&scene.p, 1), [""; 0]);
    scene.p.steps[0].suppressed = true;
    assert!(of(&scene, "x").is_ok(), "{:?}", of(&scene, "x"));
}

/// On a neck nothing past the slot is cut, whatever it is; nearer the chuck it is.
#[test]
fn nothing_is_cut_past_a_neck() {
    let off = |model: u32| part_off("off", |task| task.model = model);
    let refused = |scene: Scene| assert_eq!(of(&scene, "x"), Err(vec![ON_A_NECK.to_string()]));
    let allowed = |scene: Scene| assert!(of(&scene, "x").is_ok(), "{:?}", of(&scene, "x"));
    refused(two(Far::Tailstock, vec![off(1), second("x")]));
    refused(two(Far::Free, vec![off(1), second("x")]));
    refused(two(Far::Tailstock, vec![off(1), part_off("x", |task| task.model = 2)]));
    for at in [42.0, 66.0] {
        for step in [pocket("x", 0, 2.0), contour("x", 0, vec![]), facing()] {
            refused(drawn(two(Far::Tailstock, vec![off(1), step]), at, at + 6.0));
        }
        refused(with_a_hole(two(Far::Tailstock, vec![off(1), holes()]), at));
    }
    allowed(two(Far::Tailstock, vec![off(2), lathe("x", |_| ())]));
    allowed(two(Far::Tailstock, vec![off(2), part_off("x", |_| ())]));
    for step in [pocket("x", 0, 2.0), contour("x", 0, vec![]), facing()] {
        allowed(drawn(two(Far::Tailstock, vec![off(2), step]), 24.0, 31.0));
    }
    allowed(with_a_hole(two(Far::Tailstock, vec![off(2), holes()]), 28.0));
}

/// Of a facing of all the bar the part is what is said.
#[test]
fn a_facing_of_all_the_bar_is_refused_after_a_parting_off() {
    let all = Step { region_ids: Vec::new(), ..facing() };
    assert!(of(&two(Far::Tailstock, vec![part_off("off", |_| ()), all]), "x").unwrap_err().join(" ").contains("is parted off by \"off\" above"));
}

/// A flat of a part past the slot, with the bar locked at a slant.
#[test]
fn a_flat_past_a_neck_is_refused() {
    let (one, part, _) = list(Far::Tailstock, 2.0);
    let steps = |model: u32| vec![part_off("off", |task| task.model = model), one.p.steps[1].clone(), one.p.steps[2].clone()];
    let of_flat = |model: u32, at: [f64; 2]| {
        let mut scene = Scene::bar_of(BarShape::Round, Far::Tailstock, BAR).with(&turned(&[[0.0, 5.0], [12.0, 5.0]], 48), at[0], [0.0; 2]).with(&part, at[1], [0.0; 2]);
        let angle = crate::axis::Angle::of(28.6).unwrap();
        let design = scene.p.design.as_mut().unwrap();
        let seen = crate::turn::direction::features_of_direction(&part, None, &design.models[1], [BAR[0], BAR[1], BAR[1]], BarShape::Round, angle).unwrap();
        let outline = seen.shapes.into_iter().find(|shape| shape.feature.kind == FeatureKind::Outline).unwrap();
        design.regions.push(DesignRegion { id: 100, color: None, layer: 12, outer: outline.region.outer, holes: outline.region.holes, open: false, feature: Some(outline.feature) });
        let scene = scene.steps(steps(model));
        of(&scene, "flat")
    };
    assert_eq!(of_flat(1, [20.0, 45.0]), Err(vec![ON_A_NECK.to_string()]));
    // The part parted off lies past it.
    assert!(of_flat(1, [60.0, 20.0]).is_ok());
}

/// The neck that a profile leaves at a held far end is all that drives what lies past
/// it: a step that cuts there says so, and how thick it is.
#[test]
fn a_step_past_the_neck_of_a_profile_is_warned_of() {
    let says = |neck: &str| format!("This step cuts past the neck that \"turned\" above leaves, {neck} mm thick at 35 mm from the bar's end in the chuck: only that neck drives the bar there. Move this step above it.");
    let first = |neck: f64| lathe("turned", move |task| task.neck = neck);
    let past = |scene: &Scene| of(scene, "x").unwrap().into_iter().filter(|line| line.contains("cuts past the neck")).collect::<Vec<_>>();
    for (neck, said) in [(2.0, "2"), (6.4, "6.4")] {
        assert_eq!(past(&two(Far::Tailstock, vec![first(neck), second("x")])), [says(said)]);
    }
    assert_eq!(past(&two(Far::Chuck(6.0), vec![first(2.0), part_off("x", |task| task.model = 2)])), [says("2")]);
    for step in [pocket("x", 0, 2.0), contour("x", 0, vec![]), facing()] {
        assert_eq!(past(&drawn(two(Far::Tailstock, vec![first(2.0), step.clone()]), 46.0, 53.0)), [says("2")]);
        // On the part itself, up to near its end.
        assert_eq!(past(&drawn(two(Far::Tailstock, vec![first(2.0), step]), 24.0, 33.0)), [""; 0]);
    }
    assert_eq!(past(&with_a_hole(two(Far::Tailstock, vec![first(2.0), holes()]), 50.0)), [says("2")]);
    // Its own part again, its parting off, the part before the neck; and in the right order.
    assert_eq!(past(&two(Far::Tailstock, vec![first(2.0), lathe("x", |_| ())])), [""; 0]);
    assert_eq!(past(&two(Far::Tailstock, vec![first(2.0), part_off("x", |_| ())])), [""; 0]);
    assert_eq!(past(&two(Far::Tailstock, vec![second("turned"), lathe("x", |_| ())])), [""; 0]);
    // No neck is left: the stretch ends in the part, the step is suppressed, or the
    // neck is as thick as the bar.
    assert_eq!(past(&two(Far::Tailstock, vec![lathe("turned", |task| task.to = Some(12.0)), second("x")])), [""; 0]);
    assert_eq!(past(&two(Far::Tailstock, vec![first(14.0), second("x")])), [""; 0]);
    let mut scene = two(Far::Tailstock, vec![first(2.0), second("x")]);
    scene.p.steps[0].suppressed = true;
    assert_eq!(past(&scene), [""; 0]);
}

/// Through the list, a step above changed: what was kept of the one below is not given.
#[test]
fn a_step_below_is_built_again_when_one_above_changes() {
    let mut scene = drawn(two(Far::Tailstock, vec![lathe("turned", |_| ()), pocket("x", 0, 2.0)]), 46.0, 53.0);
    let mut cache = Cache::default();
    // What it is refused for, and what the list's file says of the neck above it.
    let mut went = |p: &Project| {
        let t = timeline_given(p, &mut cache, None, &scene.parts).unwrap();
        let said: Vec<String> = t.files.iter().filter_map(|file| file.built.as_ref()).flat_map(|built| built.warnings.clone()).collect();
        let thick = said.iter().filter(|line| line.contains("cuts past the neck")).map(|line| line.split(" mm thick").next().unwrap().rsplit(' ').next().unwrap().to_string());
        (t.steps[1].errors.clone(), thick.collect::<Vec<_>>())
    };
    let warned = |thick: &str| (Vec::new(), vec![thick.to_string()]);
    let refused = |why: &str| (vec![why.to_string()], Vec::new());
    assert_eq!(went(&scene.p), warned("2"));
    scene.p.steps[0] = lathe("turned", |task| task.neck = 5.0);
    assert_eq!(went(&scene.p), warned("5"));
    scene.p.steps[0] = part_off("off", |_| ());
    assert_eq!(went(&scene.p), refused(ON_A_NECK));
    scene.p.steps[0] = part_off("off", |task| task.neck = 0.0);
    assert_eq!(went(&scene.p), refused(IN_TWO));
    scene.p.steps[0].suppressed = true;
    assert_eq!(went(&scene.p), (vec![], vec![]));
}

/// Of a radius of 3, 5 and 3 over 20 mm.
pub(super) fn barrel() -> Vec<[f64; 2]> {
    vec![[0.0, 3.0], [10.0, 5.0], [20.0, 3.0]]
}

pub(super) fn covers(warnings: &[String]) -> Vec<&String> {
    warnings.iter().filter(|line| line.starts_with("The neck of ")).collect()
}

/// A neck of 8 stands over the last 5 mm of it, by a millimetre at its end.
#[test]
fn what_a_wide_neck_covers_of_the_part_is_said() {
    let part = turned(&barrel(), 90);
    let says = |from: &str, to: &str, deep: &str| format!("The neck of 8 mm covers the part from {from} to {to} mm: up to {deep} mm stays on it. Leave a thinner neck.");
    let whole_of = |far: Far, steps: Vec<Step>| {
        let scene = Scene::bar_of(BarShape::Round, far, BAR).with(&part, LOW, [0.0; 2]).steps(steps);
        whole(&scene, "x")
    };
    let wide = |task: &mut crate::build::Lathe| task.neck = 8.0;
    let off = || part_off("off", |_| ());
    let file = whole_of(Far::Tailstock, vec![lathe("x", wide), off()]);
    assert_eq!(covers(&file.warnings), [&says("15.25", "20", "1")]);
    let place = serde_json::to_value(&file).unwrap()["leftStanding"].as_array().unwrap().last().unwrap().clone();
    assert_eq!((place["neck"].clone(), place["to"].clone(), place["deep"].clone()), (true.into(), 20.0.into(), 1.0.into()));
    // It stands there.
    let scene = scene_of(&part, Far::Tailstock, lathe("x", wide));
    let [most, least] = stands(&cut_as_built(&scene, &whole(&scene, "x"), CELL).0, LOW + 15.5, LOW + 20.0);
    assert!(least >= 4.0 - UNDER && most <= 4.0 + OVER, "{most} {least}");
    // With no parting off to clear the stem, at the low end as well.
    assert_eq!(covers(&whole_of(Far::Tailstock, vec![lathe("x", wide)]).warnings), [&says("0", "4.76", "1"), &says("15.25", "20", "1")]);
    assert_eq!(covers(&whole_of(Far::Free, vec![lathe("x", wide)]).warnings), [&says("0", "4.76", "1")]);
    // Of a stretch inside the part, as much as is in it. The mill's edge towards
    // the chuck lies over the part where that is a little thicker than the neck.
    assert_eq!(covers(&whole_of(Far::Tailstock, vec![lathe("x", |task| (task.neck, task.from, task.to) = (8.0, Some(6.0), Some(18.0)))]).warnings), [&says("15.21", "18", "0.64")]);
    // The parting off's own neck.
    let file = whole_of(Far::Tailstock, vec![part_off("x", |task| task.neck = 8.0)]);
    assert_eq!(covers(&file.warnings), [&says("0", "4.76", "1")]);
    assert_eq!(file.left_standing.len(), 1);
    // The necks as they come, on this part and on one with a dome at both ends.
    let round = |x: f64| (25.0 - (x - 5.0).powi(2)).max(0.0).sqrt();
    let mut domes: Vec<[f64; 2]> = (0..=20).map(|i| f64::from(i) * 0.25).map(|x| [x, round(x)]).collect();
    domes.extend((0..=20).rev().map(|i| f64::from(i) * 0.25).map(|x| [20.0 - x, round(x)]));
    for part in [part, turned(&domes, 90)] {
        for step in [lathe("x", |_| ()), part_off("x", |_| ())] {
            let file = whole(&scene_of(&part, Far::Tailstock, step), "x");
            assert!(file.left_standing.iter().all(|place| !(place.from == 0.0 || place.to == 20.0)), "{:?}", file.left_standing);
            assert!(covers(&file.warnings).is_empty(), "{:?}", file.warnings);
        }
    }
}

/// A point so long that even the neck as it comes covers over a millimetre of it.
#[test]
fn a_long_point_inside_the_neck_is_said() {
    let part = turned(&[[0.0, 5.0], [10.0, 5.0], [20.0, 0.0]], 90);
    let file = whole(&scene_of(&part, Far::Tailstock, lathe("x", |_| ())), "x");
    assert_eq!(covers(&file.warnings), ["The neck of 2 mm covers the part from 18.1 to 20 mm: up to 1 mm stays on it. Leave a thinner neck."]);
}

pub(super) fn sticks(scene: &Scene, id: &str) -> Vec<String> {
    of(scene, id).unwrap().into_iter().filter(|line| line.contains(" sticks out ")).collect()
}

pub(super) fn out(of: &str, by: &str, thick: &str) -> String {
    format!("{of} sticks out {by} mm past where it is {thick} mm thick, with its far end free: over 5 times as far. It may bend away from the mill. Hold the bar's far end.")
}

/// All the bar past the thin place counts, to where it ends, and not the stretch alone.
#[test]
fn all_the_bar_past_a_thin_place_counts() {
    let thin = turned(&[[0.0, 6.0], [2.0, 6.0], [2.0, 2.0], [60.0, 2.0]], 48);
    let of = |far: Far, steps: Vec<Step>| sticks(&Scene::bar_of(BarShape::Round, far, BAR).with(&thin, LOW, [0.0; 2]).steps(steps), "x");
    let short = || lathe("x", |task| task.to = Some(20.0));
    assert_eq!(of(Far::Free, vec![short()]), [out("The bar", "68", "4")]);
    assert_eq!(of(Far::Tailstock, vec![short()]), [""; 0]);
    assert_eq!(of(Far::Free, vec![lathe("x", |_| ())]), [out("\"part1.step\"", "58", "4")]);
    // Made thin by a profile above, and turned at its thick end alone; and with the bar
    // past the part turned away by one above.
    let thick = || lathe("x", |task| (task.from, task.to) = (Some(40.0), Some(50.0)));
    let above = |to: Option<f64>| lathe("above", move |task| task.to = to);
    assert_eq!(of(Far::Free, vec![above(Some(20.0)), thick()]), [out("The bar", "68", "4")]);
    assert_eq!(of(Far::Free, vec![above(None), thick()]), [out("The bar", "58", "4")]);
}

/// By a profile of another part.
#[test]
fn a_place_made_thin_on_another_part_counts() {
    let thin = turned(&[[0.0, 5.0], [2.0, 5.0], [2.0, 2.0], [12.0, 2.0], [12.0, 5.0], [15.0, 5.0]], 48);
    let part = turned(&[[0.0, 5.0], [15.0, 5.0]], 48);
    let scene = |steps: Vec<Step>| Scene::bar_of(BarShape::Round, Far::Free, [66.0, 14.0]).with(&thin, 20.0, [0.0; 2]).with(&part, 45.0, [0.0; 2]).steps(steps);
    let above = || lathe("above", |task| task.to = Some(13.0));
    assert_eq!(sticks(&scene(vec![above(), second("x")]), "x"), [out("\"part2.step\"", "38", "4")]);
    assert_eq!(sticks(&scene(vec![second("x")]), "x"), [""; 0]);
    let mut list = scene(vec![above(), second("x")]);
    list.p.steps[0].suppressed = true;
    assert_eq!(sticks(&list, "x"), [""; 0]);
}

/// A slot cut to a neck with the bar still past the part is said. The part alone, all
/// past it turned away, is what a neck is for.
#[test]
fn a_neck_with_a_long_bar_past_it_is_said() {
    let part = turned(&[[0.0, 5.0], [30.0, 5.0]], 48);
    let of = |far: Far, steps: Vec<Step>| sticks(&Scene::bar_of(BarShape::Round, far, BAR).with(&part, LOW, [0.0; 2]).steps(steps), "x");
    let off = |neck: f64| part_off("x", move |task| task.neck = neck);
    let turned_to = |to: Option<f64>| lathe("turned", move |task| task.to = to);
    // From the slot, 3.97 before the part, to the end of the bar.
    assert_eq!(of(Far::Free, vec![off(2.0)]), [out("The bar", "73.97", "2")]);
    assert_eq!(of(Far::Free, vec![turned_to(Some(25.0)), off(5.0)]), [out("The bar", "73.97", "5")]);
    assert_eq!(of(Far::Free, vec![turned_to(None), off(2.0)]), [""; 0]);
    assert_eq!(of(Far::Tailstock, vec![off(2.0)]), [""; 0]);
    let mut list = Scene::bar_of(BarShape::Round, Far::Free, BAR).with(&part, LOW, [0.0; 2]).steps(vec![turned_to(None), off(2.0)]);
    list.p.steps[0].suppressed = true;
    assert_eq!(sticks(&list, "x"), [out("The bar", "73.97", "2")]);
}

#[test]
fn a_step_past_a_neck_is_the_same_file_twice() {
    let scene = two(Far::Tailstock, vec![lathe("turned", |_| ()), second("x")]);
    assert_eq!(whole(&scene, "x"), whole(&scene, "x"));
}

/// A path of the file as it is written, line by line: over the bar, the angle turned
/// alone and called back, all of it is above the circle the bar sweeps. Below that a
/// rapid goes nowhere but straight up.
fn keeps_over(scene: &Scene, sweeps: f64) {
    let file = whole(scene, "x");
    let word = |line: &str, letter: char| line.split_whitespace().find_map(|word| word.strip_prefix(letter)?.parse::<f64>().ok());
    let mut z = f64::INFINITY;
    let (mut over, mut called, mut turned) = (0, 0, 0);
    for line in file.gcode.lines().filter(|line| !line.starts_with('(') && !line.contains("G53")) {
        let to = word(line, 'Z').unwrap_or(z);
        if line.starts_with("G92.4") {
            assert!(z > sweeps, "{line} at {z}");
            called += 1;
        } else if line.starts_with("G0 ") {
            let along = word(line, 'X').is_some() || word(line, 'Y').is_some();
            if along || word(line, 'A').is_some() {
                assert!(z > sweeps && to > sweeps, "{line} at {z}");
                over += usize::from(along);
                turned += usize::from(!along);
            }
            assert!(to > sweeps, "{line}");
        }
        z = to;
    }
    assert!(over > 5 && called > 5 && turned > 0, "{over} {called} {turned}");
}

#[test]
fn no_travel_nor_unwinding_goes_below_the_bar() {
    let part = turned(&barrel(), 48);
    let two_mills = lathe("x", |task| task.clearing_tool_ids.push("narrow".into()));
    keeps_over(&scene_of(&part, Far::Free, two_mills), 7.0);
    keeps_over(&scene_of(&part, Far::Free, part_off("x", |_| ())), 7.0);
    keeps_over(&scene_of(&part, Far::Tailstock, part_off("x", |task| task.neck = 0.0)), 7.0);
    // After a profile above, a square bar, and A turned the other way.
    for a_sign in [1, -1] {
        let mut scene = Scene::bar_of(BarShape::Rectangular, Far::Free, [48.0, 12.0]).with(&part, LOW, [0.0; 2]).steps(vec![lathe("turned", |_| ()), to("t", 28.6), lathe("x", |task| task.clearing_tool_ids = vec!["narrow".into()])]);
        scene.p.tools.push(mill_of("narrow", 2.0));
        scene.p.machine.axis.as_mut().unwrap().a_sign = Some(a_sign);
        keeps_over(&scene, 6.0 * 2f64.sqrt());
    }
}

pub(super) const INTO_A_NECK: &str = "\"off\" above leaves only a neck to drive the bar past its slot, and this step cuts into it: move this step above it.";

pub(super) fn hole_of(depth: f64) -> Step {
    step("x", vec![0], Task::Drill { depth: Some(depth), depth_of: DrillDepth::Point, start_depth: 0.0, pause: 0, tool_id: Some("t-drill".into()) })
}

/// A round hole of 3 drawn at a place.
pub(super) fn holed_at(mut scene: Scene, at: [f64; 2]) -> Scene {
    scene.p.design.as_mut().unwrap().regions[0].outer = drawn_circle(0, at, 3.0).outer;
    scene
}

/// On a bar 100 long, as it was found: the hole takes the neck away.
#[test]
fn a_cut_into_the_neck_of_a_parting_off_is_refused() {
    let part = turned(&[[0.0, 5.0], [15.0, 5.0]], 48);
    let scene = |steps: Vec<Step>| {
        let mut scene = Scene::bar_of(BarShape::Round, Far::Tailstock, [100.0, 14.0]).with(&part, 20.0, [0.0; 2]).with(&part, 45.0, [0.0; 2]).steps(steps);
        scene.p.tools.push(twist_drill());
        scene
    };
    let off = |neck: f64| part_off("off", move |task| (task.model, task.neck) = (2, neck));
    let into = || Err(vec![INTO_A_NECK.to_string()]);
    assert_eq!(of(&holed_at(scene(vec![off(2.0), hole_of(13.0)]), [43.4, 7.0]), "x"), into());
    // From underneath as well, and beside the axis as far as the drill reaches the neck.
    assert_eq!(of(&holed_at(scene(vec![off(2.0), to("t", 180.0), hole_of(13.0)]), [43.4, 7.0]), "x"), into());
    assert_eq!(of(&holed_at(scene(vec![off(2.0), hole_of(13.0)]), [43.4, 9.3]), "x"), into());
    let allowed = |scene: Scene| assert!(of(&scene, "x").is_ok(), "{:?}", of(&scene, "x"));
    allowed(holed_at(scene(vec![off(2.0), hole_of(13.0)]), [43.4, 9.7]));
    // Down to 1.5 over the axis: over a neck of 2 and into one of 4.
    allowed(holed_at(scene(vec![off(2.0), hole_of(5.5)]), [43.4, 7.0]));
    assert_eq!(of(&holed_at(scene(vec![off(4.0), hole_of(5.5)]), [43.4, 7.0]), "x"), into());
    // Before the slot, which begins at 41.03.
    allowed(holed_at(scene(vec![off(2.0), hole_of(13.0)]), [39.4, 7.0]));
    // A flat that runs out over the slot.
    allowed(drawn(scene(vec![off(2.0), pocket("x", 0, 3.0)]), 24.0, 44.5));
    assert_eq!(of(&drawn(scene(vec![off(2.0), pocket("x", 0, 6.5)]), 24.0, 44.5), "x"), into());
}

/// The part with a flat at 28.6 degrees, 3.5 from the axis, cleared round it over the
/// slot of the part after it.
#[test]
fn a_flat_at_a_slant_over_the_slot_is_asked_of_the_neck() {
    let (one, part, _) = list(Far::Tailstock, 2.0);
    let after = turned(&[[0.0, 5.0], [12.0, 5.0]], 48);
    let of_neck = |neck: f64| {
        let mut scene = Scene::bar_of(BarShape::Round, Far::Tailstock, BAR).with(&after, 48.5, [0.0; 2]).with(&part, 20.0, [0.0; 2]);
        let angle = crate::axis::Angle::of(28.6).unwrap();
        let design = scene.p.design.as_mut().unwrap();
        for (at, triangles) in [&after, &part].into_iter().enumerate() {
            let seen = crate::turn::direction::features_of_direction(triangles, None, &design.models[at], [BAR[0], BAR[1], BAR[1]], BarShape::Round, angle).unwrap();
            let outline = seen.shapes.into_iter().find(|shape| shape.feature.kind == FeatureKind::Outline).unwrap();
            design.regions.push(DesignRegion { id: 99 + at as u32, color: None, layer: 11 + at as u32, outer: outline.region.outer, holes: outline.region.holes, open: false, feature: Some(outline.feature) });
        }
        let mut flat = one.p.steps[2].clone();
        flat.from_model.as_mut().unwrap().margin = 4.0;
        let scene = scene.steps(vec![part_off("off", move |task| task.neck = neck), one.p.steps[1].clone(), flat]);
        of(&scene, "flat")
    };
    assert!(of_neck(2.0).is_ok(), "{:?}", of_neck(2.0));
    assert_eq!(of_neck(9.0), Err(vec![INTO_A_NECK.to_string()]));
}

pub(super) fn of_necks(scene: &Scene) -> Vec<String> {
    of(scene, "x").unwrap().into_iter().filter(|line| line.contains("drives the bar")).collect()
}

pub(super) fn cuts(how: &str, name: &str, neck: &str) -> String {
    let there = if how == "into" { "past it" } else { "there" };
    format!("This step cuts {how} the neck that \"{name}\" above leaves, {neck} mm thick at 35 mm from the bar's end in the chuck: only that neck drives the bar {there}. Move this step above it.")
}

#[test]
fn a_cut_into_the_neck_of_a_profile_is_warned_of() {
    let first = || lathe("turned", |_| ());
    let of_hole = |at: [f64; 2], depth: f64| of_necks(&holed_at(two(Far::Tailstock, vec![first(), hole_of(depth)]), at));
    assert_eq!(of_hole([37.0, 7.0], 13.0), [cuts("into", "turned", "2")]);
    assert_eq!(of_hole([37.0, 7.0], 5.0), [""; 0]);
    assert_eq!(of_hole([37.0, 11.0], 13.0), [""; 0]);
    // In the part, clear of its end and over it.
    assert_eq!(of_hole([33.4, 7.0], 13.0), [""; 0]);
    assert_eq!(of_hole([33.8, 7.0], 13.0), [cuts("into", "turned", "2")]);
    // A flat that runs out over the slot, above the neck and through it.
    let flat = |depth: f64| of_necks(&drawn(two(Far::Tailstock, vec![first(), pocket("x", 0, depth)]), 26.0, 38.5));
    assert_eq!(flat(3.0), [""; 0]);
    assert_eq!(flat(6.5), [cuts("into", "turned", "2")]);
}

fn turned_by(id: &str, neck: f64, tool: &str) -> Step {
    lathe(id, |task| (task.neck, task.clearing_tool_ids) = (neck, vec![tool.into()]))
}

/// With a mill of 6, "wide", and one of 8, "eight".
fn with_mills(mut scene: Scene) -> Scene {
    scene.p.tools.extend([mill_of("wide", 6.0), mill_of("eight", 8.0)]);
    scene
}

/// One warning, of what is left there.
#[test]
fn of_two_profiles_of_a_part_the_thinnest_neck_is_said() {
    let after = |necks: [f64; 2], tools: [&str; 2], step: Step| with_mills(two(Far::Tailstock, vec![turned_by("one", necks[0], tools[0]), turned_by("two", necks[1], tools[1]), step]));
    let same = ["t-endmill"; 2];
    assert_eq!(of_necks(&after([6.0, 2.0], same, second("x"))), [cuts("past", "two", "2")]);
    assert_eq!(of_necks(&after([2.0, 6.0], same, second("x"))), [cuts("past", "one", "2")]);
    assert_eq!(of_necks(&after([2.0, 2.0], same, second("x"))), [cuts("past", "one", "2")]);
    // One to 39.17 along the bar, the other to 42.7. A hole 2.5 over the axis.
    let hole = |necks: [f64; 2], x: f64| of_necks(&holed_at(after(necks, ["t-endmill", "wide"], hole_of(4.5)), [x, 7.0]));
    assert_eq!(hole([2.0, 6.0], 37.0), [""; 0]);
    assert_eq!(hole([2.0, 6.0], 41.0), [cuts("past", "one", "2")]);
    assert_eq!(hole([6.0, 2.0], 41.0), [""; 0]);
    assert_eq!(hole([6.0, 4.0], 41.0), [""; 0]);
}

/// But where its slot goes further than that of the first (`driven_stems`).
#[test]
fn a_second_profile_of_the_part_is_told_nothing_of_its_neck() {
    for necks in [[2.0, 2.0], [2.0, 6.0], [6.0, 2.0]] {
        for mills in [["wide", "t-endmill"], ["wide", "wide"]] {
            let scene = with_mills(two(Far::Tailstock, vec![turned_by("turned", necks[0], mills[0]), turned_by("x", necks[1], mills[1])]));
            assert_eq!(of_necks(&scene), [""; 0]);
        }
    }
}

/// A refused profile turned nothing: not the bar past its part, no neck and no stem.
#[test]
fn a_refused_profile_leaves_the_bar_as_it_was() {
    let part = turned(&[[0.0, 5.0], [30.0, 5.0]], 48);
    let no_mill = || lathe("turned", |task| task.clearing_tool_ids.clear());
    let of_steps = |far: Far, steps: Vec<Step>| Scene::bar_of(BarShape::Round, far, BAR).with(&part, LOW, [0.0; 2]).steps(steps);
    let off = |neck: f64| part_off("x", move |task| task.neck = neck);
    let whole_bar = [out("The bar", "73.97", "2")];
    assert_eq!(sticks(&of_steps(Far::Free, vec![no_mill(), off(2.0)]), "x"), whole_bar);
    // Another part is in its way, and it says so itself.
    let mut scene = Scene::bar_of(BarShape::Round, Far::Free, BAR).with(&part, LOW, [0.0; 2]).with(&turned(&[[0.0, 5.0], [10.0, 5.0]], 48), 60.0, [0.0; 2]).steps(vec![lathe("turned", |_| ()), off(2.0)]);
    assert!(of(&scene, "turned").unwrap_err()[0].contains("is in the way"));
    assert_eq!(sticks(&scene, "x"), whole_bar);
    // Its mill has no feed; its part is beside the axis.
    scene = of_steps(Far::Free, vec![turned_by("turned", 2.0, "wide"), off(2.0)]);
    scene.p.tools.push(mill_of("wide", 6.0));
    assert_eq!(sticks(&scene, "x"), [""; 0]);
    scene.p.tools.last_mut().unwrap().cutting[0].feed = 0.0;
    assert!(of(&scene, "turned").is_err());
    assert_eq!(sticks(&scene, "x"), whole_bar);
    // The stem: a neck of 6 beside one of 5 that was never turned.
    assert!(of(&of_steps(Far::Free, vec![lathe("turned", |_| ()), off(6.0)]), "x").unwrap_err()[0].starts_with("A neck of 6 mm cannot be left"));
    assert!(of(&of_steps(Far::Free, vec![no_mill(), off(6.0)]), "x").is_ok());
    // The neck: a slot that would reach the other part.
    let scene = with_mills(two(Far::Tailstock, vec![turned_by("turned", 2.0, "eight"), second("x")]));
    assert!(of(&scene, "turned").unwrap_err()[0].contains("is in the way"));
    assert_eq!(of_necks(&scene), [""; 0]);
    // Refused for the neck of a parting off above it.
    let part = turned(&[[0.0, 5.0], [10.0, 5.0]], 48);
    let mut scene = Scene::bar_of(BarShape::Round, Far::Free, BAR);
    for low in [20.0, 40.0, 60.0] {
        scene = scene.with(&part, low, [0.0; 2]);
    }
    let last = || lathe("turned", |task| task.model = 3);
    let middle = || part_off("off", |task| task.model = 2);
    let mut scene = scene.steps(vec![middle(), last(), off(2.0)]);
    assert!(of(&scene, "turned").is_err());
    assert_eq!(sticks(&scene, "x"), [out("The bar", "69.97", "2")]);
    scene.p.steps = vec![last(), middle(), off(2.0)];
    assert_eq!(sticks(&scene, "x"), [out("The bar", "53.97", "2")]);
}

/// The slot is from 41.03 to 45. Each tool counts as wide as it is where it cuts.
#[test]
fn a_tapered_tool_counts_as_wide_as_it_cuts() {
    let round = Tool { id: "t-round".into(), tip_diameter: Some(1.0), corner_radius: Some(1.0), cutting: v_bit().cutting, flute_length: Some(8.0), ..Tool::new("Round", ToolKind::CornerRound, 3.0) };
    let scene = |step: Step, to: f64| {
        let mut scene = drawn(two(Far::Tailstock, vec![part_off("off", |task| task.model = 2), step]), 24.0, to);
        scene.p.tools.extend([ball_end(), round.clone()]);
        scene.p.tools.iter_mut().for_each(|tool| if tool.cutting.is_empty() { tool.cutting = end_mill().cutting });
        of(&scene, "x")
    };
    let chamfer = |tool: &str| step("x", vec![0], Task::Chamfer { side: Side::Outside, width: 0.5, start_depth: 0.0, tip_clearance: 0.2, tool_id: Some(tool.into()) });
    let around = |tool: &str, deep: f64| {
        let mut step = contour("x", 0, vec![]);
        let Task::Contour { depth, tool_id, .. } = &mut step.task else { unreachable!() };
        (*depth, *tool_id) = (Some(deep), Some(tool.into()));
        step
    };
    let refused = || Err(vec![ON_A_NECK.to_string()]);
    #[track_caller]
    fn allowed(went: Result<Vec<String>, Vec<String>>) {
        assert!(went.is_ok(), "{went:?}");
    }
    // Before the slot, over it, and over the part past it.
    allowed(scene(chamfer("t-vbit"), 40.0));
    allowed(scene(chamfer("t-vbit"), 43.5));
    assert_eq!(scene(chamfer("t-vbit"), 44.9), refused());
    allowed(scene(chamfer("t-round"), 42.9));
    assert_eq!(scene(chamfer("t-round"), 43.4), refused());
    // A ball is 0.9 to its side at a depth of 0.3, and 1.5 at one of 3.
    allowed(scene(around("t-ball", 0.3), 43.1));
    assert_eq!(scene(around("t-ball", 0.3), 43.4), refused());
    assert_eq!(scene(around("t-ball", 3.0), 43.1), refused());
    // A flat end is as wide at any depth.
    allowed(scene(around("t-endmill", 0.3), 41.3));
    assert!(scene(around("t-endmill", 0.3), 41.9).is_err());
}

/// Moves here and there, with every kind of tool, against the points of the tool one by
/// one: a cut that comes in is found, and one found comes in but for 0.05 mm.
#[test]
fn what_a_cut_comes_into_is_what_its_tool_sweeps() {
    let mut file = whole(&two(Far::Tailstock, vec![lathe("x", |_| ())]), "x");
    let kinds = [
        Tool::new("flat", ToolKind::FlatEnd, 3.0),
        Tool::new("ball", ToolKind::BallEnd, 3.0),
        Tool { tip_diameter: Some(0.4), tip_angle: Some(60.0), ..Tool::new("v", ToolKind::VBit, 5.0) },
        Tool { tip_diameter: Some(1.0), corner_radius: Some(1.2), ..Tool::new("round", ToolKind::CornerRound, 3.4) },
        Tool { tip_angle: Some(118.0), ..Tool::new("drill", ToolKind::Drill, 2.5) },
    ];
    let mut seed = 7u64;
    let mut some = |low: f64, high: f64| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        low + (high - low) * (seed >> 33) as f64 / (1u64 << 31) as f64
    };
    let over = [4.0, 8.0];
    let (mut found, mut clear) = (0, 0);
    for round in 0..500 {
        let tool = &kinds[round % kinds.len()];
        let (radius, profile) = (some(0.5, 4.0), tool.profile());
        let from = [some(0.0, 12.0), some(-5.0, 5.0), some(-1.0, 5.0)];
        let to = if round % 7 == 0 { [from[0], from[1], some(-1.0, 5.0)] } else { [some(0.0, 12.0), some(-5.0, 5.0), some(-1.0, 5.0)] };
        file.program.tools[0].tool = tool.clone();
        let mut cut = file.interpreted.segments.iter().find(|s| !s.rapid).unwrap().clone();
        (cut.from, cut.to, cut.tool) = (from, to, file.program.tools[0].number);
        file.interpreted.segments = vec![cut].into();
        let comes = |radius: f64| crate::build::driven::Cuts { axis: [0.0; 2], built: &file }.come_into(over, radius);
        let mut nearest = f64::INFINITY;
        for t in (0..=60).map(|i| f64::from(i) / 60.0) {
            let at = [0, 1, 2].map(|k| from[k] + (to[k] - from[k]) * t);
            for r in (0..=12).map(|i| profile.radius * f64::from(i) / 12.0) {
                let up = at[2] + profile.height(r).unwrap();
                for (sin, cos) in (0..32).map(|i| (f64::from(i) * std::f64::consts::TAU / 32.0).sin_cos()) {
                    if (over[0]..=over[1]).contains(&(at[0] + r * cos)) {
                        nearest = nearest.min((at[1] + r * sin).hypot(up.max(0.0)));
                    }
                }
            }
        }
        // The points are up to so far apart.
        if nearest < radius - 0.03 {
            assert!(comes(radius), "{} {from:?} {to:?} {radius} {nearest}", tool.name);
            found += 1;
        } else if nearest > radius + 0.45 {
            assert!(!comes(radius), "{} {from:?} {to:?} {radius} {nearest}", tool.name);
            clear += 1;
        }
    }
    assert!(found > 100 && clear > 100, "{found} {clear}");
}

/// Lists as they are made: nothing is refused and nothing said of a neck.
#[test]
fn an_ordinary_list_is_told_nothing_of_necks() {
    let quiet = |steps: Vec<Step>, far: Far| {
        let ids: Vec<String> = steps.iter().map(|step| step.id.clone()).collect();
        let mut scene = with_mills(two(far, Vec::new()));
        let regions = &mut scene.p.design.as_mut().unwrap().regions;
        regions.truncate(1);
        regions[0].id = 1;
        // Of each part a flat that runs out over both its ends, and a hole.
        for (id, low) in [(1, 20.0), (3, 45.0)] {
            let flat = DesignRegion { id, outer: vec![[low - 2.0, 1.0], [low + 17.0, 1.0], [low + 17.0, 12.5], [low - 2.0, 13.0]], ..regions[0].clone() };
            regions.push(flat);
            regions.push(drawn_circle(id + 1, [low + 7.0, 7.0], 3.0));
        }
        regions.remove(0);
        let scene = scene.steps(steps);
        for id in &ids {
            let said = of(&scene, id).unwrap_or_else(|why| panic!("{id}: {why:?}"));
            assert!(!said.iter().any(|line| line.contains("drives the bar")), "{id}: {said:?}");
        }
    };
    let part = |model: u32| {
        let of_it = |name: &str| format!("{name}{model}");
        let shape = 2 * model - 1;
        vec![
            lathe(&of_it("rough"), |task| (task.model, task.clearing_tool_ids) = (model, vec!["t-endmill".into()])),
            lathe(&of_it("finish"), |task| (task.model, task.to) = (model, Some(15.0))),
            pocket(&of_it("flat"), shape, 3.5),
            step(&of_it("hole"), vec![shape + 1], Task::Drill { depth: None, depth_of: DrillDepth::Point, start_depth: 0.0, pause: 0, tool_id: Some("t-drill".into()) }),
            part_off(&of_it("off"), |task| task.model = model),
        ]
    };
    quiet(part(1), Far::Tailstock);
    quiet(part(2), Far::Tailstock);
    quiet(part(2), Far::Free);
    quiet(part(2).into_iter().chain(part(1)).collect(), Far::Tailstock);
}

/// What a profile says of its stem hangs on the parting off below it: with one added,
/// suppressed, brought back and taken away, what the list keeps the profile's file by
/// changes, and with it what the file says.
#[test]
fn a_profile_is_built_again_when_its_parting_off_below_changes() {
    let mut scene = Scene::bar_of(BarShape::Round, Far::Tailstock, [48.0, 14.0]).with(&turned(&[[0.0, 3.0], [4.0, 3.4], [4.0, 5.0], [16.0, 5.0]], 48), LOW, [0.0; 2]).steps(vec![lathe("x", |task| task.neck = 8.0)]);
    let kept = |scene: &Scene| (crate::turn::key(&scene.p, 0), covers(&of(scene, "x").unwrap()).len());
    let (alone, said) = kept(&scene);
    assert_eq!(said, 1);
    scene.p.steps.push(part_off("off", |_| ()));
    let (below, said) = kept(&scene);
    assert_eq!(said, 0);
    assert_ne!(below, alone);
    scene.p.steps[1].suppressed = true;
    assert_eq!(kept(&scene), (alone.clone(), 1));
    scene.p.steps[1].suppressed = false;
    assert_eq!(kept(&scene), (below, 0));
    scene.p.steps.pop();
    assert_eq!(kept(&scene), (alone, 1));
}

/// A profile above that comes to be refused by the rows of its own step: what the steps
/// below it are kept by says so.
#[test]
fn a_step_is_kept_by_all_of_the_profile_above_it() {
    let mut scene = two(Far::Tailstock, vec![lathe("turned", |_| ()), second("x")]);
    assert_eq!(of_necks(&scene).len(), 1);
    let was = crate::turn::key(&scene.p, 1);
    scene.p.steps[0].cut_overrides.insert("t-endmill".into(), crate::project::CutOverride { feed: Some(0.0), ..Default::default() });
    assert!(of(&scene, "turned").is_err());
    assert_eq!(of_necks(&scene), [""; 0]);
    assert_ne!(crate::turn::key(&scene.p, 1), was);
}

/// A profile is built with the parts asked for it and no others: its own and those that
/// the steps above it turn.
#[test]
fn a_profile_asks_for_the_parts_of_the_others() {
    let thin = turned(&[[0.0, 5.0], [2.0, 5.0], [2.0, 1.5], [12.0, 1.5], [12.0, 5.0], [15.0, 5.0]], 48);
    let part = |long: f64| turned(&[[0.0, 5.0], [long, 5.0]], 48);
    let scene = Scene::bar_of(BarShape::Round, Far::Free, [48.0, 14.0]).with(&part(2.0), 10.5, [0.0; 2]).with(&thin, 16.0, [0.0; 2]).with(&part(6.0), 41.0, [0.0; 2])
        .steps(vec![lathe("above", |task| (task.model, task.to) = (2, Some(13.0))), lathe("x", |task| task.model = 3), Step { suppressed: true, ..part_off("off", |task| task.model = 3) }]);
    let asked = [0, 1, 2].map(|i| crate::parts::wanted_by(&scene.p, &scene.p.steps[i]));
    assert_eq!(asked, [vec![2], vec![3, 2], vec![3, 2]]);
    let wanted = crate::parts::wanted(&scene.p);
    assert_eq!(wanted, [2, 3]);
    let whole = sticks(&scene, "x");
    assert_eq!(whole, [out("\"part3.step\"", "29", "3")]);
    let given = |ids: &[u32]| {
        let models = &scene.p.design.as_ref().unwrap().models;
        let mut parts = crate::parts::Parts::none();
        ids.iter().for_each(|id| parts.insert(*id, scene.parts.of(&models[*id as usize - 1]).unwrap().clone().into()));
        let t = timeline_given(&scene.p, &mut Cache::default(), None, &parts).unwrap();
        let errors: Vec<usize> = t.steps.iter().take(2).map(|step| step.errors.len()).collect();
        let said = t.files.iter().filter_map(|file| file.built.as_ref()).flat_map(|built| built.warnings.clone()).filter(|line| line.contains(&whole[0])).count();
        (errors, said)
    };
    assert_eq!(given(&wanted), (vec![0, 0], 1));
    // By its own alone the thin place is not known: the step that made it gives no file.
    assert_eq!(given(&[3]), (vec![1, 0], 0));
}
