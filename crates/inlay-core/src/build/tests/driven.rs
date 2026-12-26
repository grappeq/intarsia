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
fn two(far: Far, steps: Vec<Step>) -> Scene {
    let part = turned(&[[0.0, 5.0], [15.0, 5.0]], 48);
    let mut scene = Scene::bar_of(BarShape::Round, far, BAR).with(&part, 20.0, [0.0; 2]).with(&part, 45.0, [0.0; 2]).steps(steps);
    scene.p.tools.push(twist_drill());
    scene
}

/// With its drawn shape 0 from `from` to `to` along the bar.
fn drawn(mut scene: Scene, from: f64, to: f64) -> Scene {
    scene.p.design.as_mut().unwrap().regions[0].outer = vec![[from, 4.0], [to, 5.0], [to, 9.5], [from, 10.0]];
    scene
}

fn of(scene: &Scene, id: &str) -> Result<Vec<String>, Vec<String>> {
    build_listed(&scene.p, id, Part::Pocket, None, None, &scene.parts).map(|built| built.warnings)
}

fn second(id: &str) -> Step {
    lathe(id, |task| task.model = 2)
}

fn facing() -> Step {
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

const ON_A_NECK: &str = "\"off\" above leaves only a neck to drive the bar past its slot, and this step cuts there: move this step above it.";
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
fn barrel() -> Vec<[f64; 2]> {
    vec![[0.0, 3.0], [10.0, 5.0], [20.0, 3.0]]
}

fn covers(warnings: &[String]) -> Vec<&String> {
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

fn sticks(scene: &Scene, id: &str) -> Vec<String> {
    of(scene, id).unwrap().into_iter().filter(|line| line.contains(" sticks out ")).collect()
}

fn out(of: &str, by: &str, thick: &str) -> String {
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
