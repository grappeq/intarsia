//! Parting off at a part's far end: what it leaves, held against the part as in
//! `part_off_cut`, and the order it may stand in. On a bar 14 across.

use super::driven::{cuts, drawn, hole_of, holed_at, of, of_necks, sticks, two, INTO_A_NECK};
use super::lathe_finished::{OVER, UNDER};
use super::lathe_roughed::{cut, cut_as_built, furthest_under, mill_of, moves_of, outline, reads_back, round_bar, scene_of, stands, whole, BAR, CELL, LOW, R};
use super::part_off_cut::list;
use super::parts_above::with_askew;
use super::turning_tasks::{lathe, part_off, to, Far, Scene, NOTHING};
use super::*;
use crate::around::{cut_into, lines_of, Around, RoundMove, Stroke};
use crate::axis::BarShape;
use crate::build::part_off::NOTHING_AT_THE_FAR_END;
use crate::lathe::tests::shapes::{about_the_axis, turned};
use crate::model::Triangle;
use crate::project::{project_from_file_json, project_to_file_json};
use crate::sim::ProblemKind;
use crate::timeline::{timeline_given, Cache};
use crate::turn::tests::pocket;

const LONG: f64 = 20.0;
const HIGH: f64 = LOW + LONG;
/// How wide the slot is.
const WIDE: f64 = 1.25 * 2.0 * R;

fn square() -> Vec<[f64; 2]> {
    vec![[0.0, 6.0], [10.0, 6.0], [10.0, 5.0], [LONG, 5.0]]
}

/// A far end that is half a ball of 5.
fn domed() -> Vec<[f64; 2]> {
    let mut out = vec![[0.0, 5.0]];
    out.extend((0..=24).rev().map(|i| std::f64::consts::FRAC_PI_2 * f64::from(i) / 24.0).map(|t| [LONG - 5.0 + 5.0 * t.cos(), 5.0 * t.sin()]));
    out
}

/// One that comes to a blunt point of 0.3.
fn coned() -> Vec<[f64; 2]> {
    vec![[0.0, 5.0], [LONG - 4.7, 5.0], [LONG, 0.3]]
}

pub(super) fn far_off(id: &str, model: u32, neck: f64) -> Step {
    part_off(id, |task| (task.model, task.neck, task.end) = (model, neck, End::Far))
}

fn near_off(id: &str, model: u32, neck: f64) -> Step {
    part_off(id, |task| (task.model, task.neck) = (model, neck))
}

/// What the step cut into the part at the most.
fn into(triangles: &[Triangle], stock: &Around) -> Option<f64> {
    let bar = round_bar(CELL);
    let part: Vec<Triangle> = triangles.iter().map(|t| t.map(|[x, y, z]| [x + LOW, y, z])).collect();
    cut_into(&lines_of(&part, &bar), &bar.map().z, stock, 0.01).map(|cut| cut.most)
}

/// As thick as asked over the slot, the end face at its place and square, nothing of the
/// part cut, and the bar as it was on both sides.
#[test]
fn a_neck_stands_at_the_square_far_face() {
    let part = turned(&square(), 90);
    for (neck, tool) in [(2.0, "t-endmill"), (5.3, "t-endmill"), (2.0, "narrow")] {
        let step = part_off("x", |task| (task.neck, task.tool_id, task.end) = (neck, Some(tool.into()), End::Far));
        let scene = scene_of(&part, Far::Tailstock, step);
        let file = whole(&scene, "x");
        let (stock, problems) = cut_as_built(&scene, &file, CELL);
        assert_eq!(problems, []);
        let width = file.program.tools[0].tool.diameter;
        let [most, least] = stands(&stock, HIGH, HIGH + 0.7 * width);
        assert!(least >= neck / 2.0 - UNDER && most <= neck / 2.0 + OVER, "{neck} {tool}: {most} {least}");
        assert_eq!(stands(&stock, 0.0, HIGH), [7.0; 2]);
        assert_eq!(stands(&stock, HIGH + 1.25 * width + CELL, BAR[0]), [7.0; 2]);
        assert_eq!(into(&part, &stock), None);
        assert_eq!(file.parted, [Parted { model: 1, neck, at: HIGH, end: End::Far }]);
        assert_eq!(file.means, Means { neck: Some(Neck { from: HIGH, to: HIGH + 1.25 * width, across: neck }), ..Means::default() });
        assert!(file.warnings.is_empty() && file.left_standing.is_empty(), "{:?}", file.warnings);
        assert!(file.before.contains(&format!("\"part1.step\" hangs on a neck of {} mm at its far end, 36 mm from the jaws' tips. Stop the spindle, then saw it.", num(neck))), "{:?}", file.before);
        assert_eq!(serde_json::to_value(&file).unwrap()["parted"], serde_json::json!([{ "model": 1, "neck": neck, "at": 36.0, "end": "far" }]));
    }
}

/// 0 and below 0 cut the bar in two beside the end face. The tip goes as far past the axis
/// as was asked and there alone; anywhere else it stays over it.
#[test]
fn right_through_and_past_the_axis() {
    let near = HIGH + R;
    for profile in [square(), domed(), coned()] {
        let part = about_the_axis(&turned(&profile, 90), 7.0);
        for (neck, lowest) in [(0.0, 0.001), (-0.3, -0.3), (-1.0, -1.0), (-0.0002, -0.001)] {
            let scene = scene_of(&part, Far::Chuck(3.0), far_off("x", 1, neck));
            let file = whole(&scene, "x");
            let (stock, problems) = cut_as_built(&scene, &file, CELL);
            assert_eq!(problems, [], "{neck}");
            assert_eq!(into(&part, &stock), None);
            assert!(furthest_under(&stock, &outline(&part)).0 < 0.003, "{:?}", furthest_under(&stock, &outline(&part)));
            assert!(stands(&stock, HIGH, HIGH + 2.0 * R - CELL)[0] < 0.0011, "{:?}", stands(&stock, HIGH, HIGH + 2.0 * R - CELL));
            let moves = moves_of(&scene.p, &file, 1);
            let low = |m: &RoundMove| m.stroke.from[2].min(m.stroke.to[2]);
            assert!((moves.iter().map(low).fold(f64::INFINITY, f64::min) - lowest).abs() < 1e-9, "{neck}");
            for m in moves.iter().filter(|m| low(m) < 0.0009) {
                assert!([m.stroke.from[0], m.stroke.to[0]].iter().all(|x| (x - near).abs() < 0.0011), "{m:?}");
            }
            assert_eq!(file.parted, [Parted { model: 1, neck: 0.0, at: HIGH, end: End::Far }]);
            assert!(file.before.iter().any(|line| line == "\"part1.step\" is cut free at its far end, 36 mm from the jaws' tips: only the chuck holds it then. Nothing drives the bar past it, and what of that does not reach the second chuck is loose."), "{:?}", file.before);
            assert!(file.left_standing.is_empty(), "{:?}", file.left_standing);
            let [from, to] = file.means.to_the_axis.unwrap();
            assert!((from - near).abs() < 0.012 && (to - (HIGH + WIDE - R)).abs() < 0.012, "{from} {to}");
        }
    }
}

/// Where the mill's edge touches the blunt point of a cone to the thousandth, as one of 2 or 3
/// does on a part at a whole number, the bar is through all the same: no pin as thick as the
/// point stays.
#[test]
fn right_through_beside_a_blunt_point_leaves_no_pin() {
    for (tool, low) in [("narrow", LOW), ("three", LOW + 0.3), ("t-endmill", LOW + 0.0005), ("t-endmill", LOW)] {
        for end in [End::Chuck, End::Far] {
            let part = about_the_axis(&turned(&[[0.0, 0.3], [4.7, 5.0], [LONG - 4.7, 5.0], [LONG, 0.3]], 90), 7.0);
            let step = part_off("x", |task| (task.neck, task.end, task.tool_id) = (0.0, end, Some(tool.into())));
            let mut scene = Scene::bar_of(BarShape::Round, Far::Tailstock, BAR).with(&part, low, [0.0; 2]).steps(vec![step]);
            scene.p.tools.extend([mill_of("narrow", 2.0), mill_of("three", 3.0)]);
            let file = whole(&scene, "x");
            let (stock, problems) = cut_as_built(&scene, &file, CELL);
            assert_eq!(problems, [], "{tool} {end:?}");
            let bar = round_bar(CELL);
            let placed: Vec<Triangle> = part.iter().map(|t| t.map(|[x, y, z]| [x + low, y, z])).collect();
            assert_eq!(cut_into(&lines_of(&placed, &bar), &bar.map().z, &stock, 0.01).map(|cut| cut.most), None);
            let [from, to] = if end == End::Chuck { [low - 1.2, low - CELL] } else { [low + LONG + CELL, low + LONG + 1.2] };
            assert!(stands(&stock, from, to)[0] < 0.0011, "{tool} {end:?} {low}: {:?}", stands(&stock, from, to));
        }
    }
}

/// What of `part`, its low end at `low`, was cut at the most.
fn cut_of(part: &[Triangle], low: f64, stock: &Around) -> Option<f64> {
    let bar = round_bar(CELL);
    let placed: Vec<Triangle> = part.iter().map(|t| t.map(|[x, y, z]| [x + low, y, z])).collect();
    cut_into(&lines_of(&placed, &bar), &bar.map().z, stock, 0.01).map(|cut| cut.most)
}

/// A part that comes to a blunt point of a radius of `point` at both its ends, a slope to it.
fn blunt(point: f64) -> Vec<Triangle> {
    let long = 5.0 - point;
    about_the_axis(&turned(&[[0.0, point], [long, 5.0], [LONG - long, 5.0], [LONG, point]], 90), 7.0)
}

fn with_mills(mut scene: Scene) -> Scene {
    scene.p.tools.extend([mill_of("narrow", 2.0), mill_of("three", 3.0)]);
    scene
}

/// The same with the tip past the axis: it is under the axis beside the point alone, never over
/// the part, and the bar is through with no pin.
#[test]
fn past_the_axis_beside_a_blunt_point() {
    for (tool, low, point) in [("narrow", LOW, 0.3), ("three", LOW + 0.3, 0.3), ("t-endmill", LOW + 0.0005, 0.3), ("t-endmill", LOW, 0.3), ("narrow", LOW, 0.8)] {
        for neck in [-0.3, -1.0] {
            let part = blunt(point);
            let step = part_off("x", |task| (task.neck, task.end, task.tool_id) = (neck, End::Far, Some(tool.into())));
            let scene = with_mills(Scene::bar_of(BarShape::Round, Far::Tailstock, BAR).with(&part, low, [0.0; 2]).steps(vec![step]));
            let file = whole(&scene, "x");
            let (stock, problems) = cut_as_built(&scene, &file, CELL);
            assert_eq!(problems, [], "{tool} {low}");
            assert_eq!(cut_of(&part, low, &stock), None);
            let high = low + LONG;
            assert!(stands(&stock, high + CELL, high + 1.2)[0] < 0.0011, "{tool} {low}: {:?}", stands(&stock, high + CELL, high + 1.2));
            let radius = file.program.tools[0].tool.diameter / 2.0;
            let under: Vec<RoundMove> = moves_of(&scene.p, &file, 1).into_iter().filter(|m| m.stroke.from[2].min(m.stroke.to[2]) < 0.0).collect();
            assert!((under.iter().map(|m| m.stroke.to[2]).fold(0.0, f64::min) - neck).abs() < 1e-9);
            // Down, once round, and up.
            assert_eq!(under.len(), 3, "{under:?}");
            assert!(under.iter().all(|m| [m.stroke.from[0], m.stroke.to[0]].iter().all(|x| x - radius >= high - 1e-9 && x - radius < high + 0.0021)), "{under:?}");
        }
    }
}

/// Along a thin point nearly as long as the mill is wide the core of half a millimetre is more than a
/// shallow row takes at once: it goes down in depths over the point, none of them to the axis, and
/// only then past the axis, in one plunge beside the end face. No pin stays.
#[test]
fn past_the_axis_beside_a_long_thin_point_goes_a_depth_at_a_time() {
    let pin = vec![[0.0, 5.0], [LONG - 3.5, 5.0], [LONG - 3.5, 0.1], [LONG, 0.08]];
    let slender = vec![[0.0, 5.0], [LONG - 5.0, 5.0], [LONG - 3.5, 0.3], [LONG, 0.05]];
    for profile in [pin, slender] {
        let part = about_the_axis(&turned(&profile, 90), 7.0);
        for (neck, stepdown) in [(-0.3, 0.3), (-1.0, 0.3), (-1.0, 0.2)] {
            let step = part_off("x", |task| (task.neck, task.end, task.tool_id) = (neck, End::Far, Some("shallow".into())));
            let mut scene = scene_of(&part, Far::Tailstock, step);
            let mut mill = mill_of("shallow", 4.0);
            mill.cutting[0].stepdown = stepdown;
            scene.p.tools.push(mill);
            let file = whole(&scene, "x");
            let moves = moves_of(&scene.p, &file, 1);
            let low = |m: &RoundMove| m.stroke.from[2].min(m.stroke.to[2]);
            let first = moves.iter().position(|m| low(m) < 0.0009).unwrap();
            // The depths before it: along over the point with the mill's middle over the axis, as no
            // other move of the slot or the finish goes.
            let depths: Vec<&RoundMove> = moves[..first].iter().filter(|m| !m.rapid && m.stroke.from[1] == 0.0 && m.stroke.to[1] == 0.0 && m.stroke.to[0] < m.stroke.from[0].min(HIGH + 1.0)).collect();
            assert!(!depths.is_empty(), "{neck} {stepdown}: no depth before the last");
            assert!(depths.iter().all(|m| low(m) >= stepdown), "{depths:?}");
            // Up to the plunge the bar holds, by no less than a depth of the row.
            let held = cut(&scene.p, &file, &moves[..first], round_bar(CELL)).0;
            assert!(stands(&held, 0.0, BAR[0])[1] >= stepdown - 0.011, "{:?}", stands(&held, 0.0, BAR[0]));

            // Down, once round and up are all that is under the axis, beside the end face alone.
            let under: Vec<usize> = (0..moves.len()).filter(|i| low(&moves[*i]) < 0.0).collect();
            assert_eq!(under, [first, first + 1, first + 2]);
            assert!((moves[first].stroke.to[2] - neck).abs() < 1e-9, "{:?}", moves[first]);
            assert_eq!(moves.iter().filter(|m| m.stroke.to[2] < 0.0 && m.stroke.to[2] < m.stroke.from[2]).count(), 1);
            assert!(under.iter().all(|i| [moves[*i].stroke.from[0], moves[*i].stroke.to[0]].iter().all(|x| (0.0..0.0021).contains(&(x - 2.0 - HIGH + 1e-9)))), "{:?}", &moves[first..first + 3]);

            let (stock, problems) = cut_as_built(&scene, &file, CELL);
            assert_eq!(problems, [], "{neck} {stepdown}");
            assert_eq!(into(&part, &stock), None);
            assert!(furthest_under(&stock, &outline(&part)).0 < 0.003, "{:?}", furthest_under(&stock, &outline(&part)));
            let free = stands(&stock, HIGH + CELL, HIGH + 4.0 - CELL);
            assert!(free[0] < 0.0011, "{neck} {stepdown}: {free:?}");
            reads_back(&file);
            assert_eq!(file, whole(&scene, "x"));
        }
    }
}

/// The plunge that cuts the bar in two is the one that goes past the axis: from over all that
/// stands there down to its depth, a depth of the row a turn at the most and no faster than
/// the row plunges, once round, and up to the axis for the way over the point. Beside the end
/// face the mill does not come down again.
#[test]
fn it_goes_past_the_axis_in_the_plunge_that_severs() {
    for profile in [square(), domed(), coned()] {
        let part = about_the_axis(&turned(&profile, 90), 7.0);
        for neck in [-0.0002, -0.2, -0.3, -1.0] {
            let scene = scene_of(&part, Far::Tailstock, far_off("x", 1, neck));
            let file = whole(&scene, "x");
            let moves = moves_of(&scene.p, &file, 1);
            let first = moves.iter().position(|m| m.stroke.to[2] < 0.0).unwrap();
            let Stroke { from, to, turned: [a, b] } = moves[first].stroke;
            let turns = (b - a).abs() / 360.0;
            assert!(from[2] >= 0.5 && from[0] == to[0] && to[1] == 0.0, "{:?}", moves[first]);
            assert!((from[2] - to[2]) / turns <= 0.62 * 1.01 + 0.002, "{:?}", moves[first]);
            let row = &scene.p.tools.iter().find(|tool| tool.id == "t-endmill").unwrap().cutting[0];
            let minutes = moves[first].minutes(1800.0).unwrap();
            assert!((from[2] - to[2]) / minutes <= row.plunge * 1.01, "{:?}", moves[first]);
            // The core of 0.5 round the axis goes past the mill at the row's feed at the most.
            assert!(turns * std::f64::consts::TAU * 0.5 / minutes <= row.feed * 1.01, "{:?}", moves[first]);
            let round = &moves[first + 1].stroke;
            assert!(round.from == round.to && (round.turned[1] - round.turned[0]).abs() >= 359.99, "{round:?}");
            let up = &moves[first + 2].stroke;
            assert!(up.turned[0] == up.turned[1] && up.to[2] >= 0.001 && up.to[..2] == up.from[..2], "{up:?}");
            // From there on it only goes along and up, over the axis, and lifts once at the end.
            let (last, after) = moves[first + 3..].split_last().unwrap();
            assert!(last.rapid && after.iter().all(|m| !m.rapid && m.stroke.to[2] >= 0.001 && m.stroke.to[0] <= m.stroke.from[0]), "{after:?}");
            // Up to it the bar still holds.
            let held = cut(&scene.p, &file, &moves[..first], round_bar(CELL)).0;
            assert!(stands(&held, 0.0, BAR[0])[1] >= 0.5 - UNDER);
        }
    }
}

/// A neck thinner than the blunt point it joins, where the mill's edge touches that to the
/// thousandth: it is as thin as asked up to the point, at both ends of a part.
#[test]
fn a_neck_beside_a_blunt_point_is_as_thin_as_asked() {
    for (tool, low) in [("narrow", LOW), ("three", LOW + 0.3), ("t-endmill", LOW + 0.0005), ("t-endmill", LOW)] {
        for (end, neck, point) in [(End::Chuck, 1.0, 0.8), (End::Far, 1.0, 0.8), (End::Far, 2.0, 1.4), (End::Far, 2.0, 0.3)] {
            let part = blunt(point);
            let step = part_off("x", |task| (task.neck, task.end, task.tool_id) = (neck, end, Some(tool.into())));
            let scene = with_mills(Scene::bar_of(BarShape::Round, Far::Tailstock, BAR).with(&part, low, [0.0; 2]).steps(vec![step]));
            let file = whole(&scene, "x");
            let (stock, problems) = cut_as_built(&scene, &file, CELL);
            assert_eq!(problems, [], "{tool} {end:?}");
            assert_eq!(cut_of(&part, low, &stock), None);
            let [from, to] = if end == End::Chuck { [low - 1.2, low - CELL] } else { [low + LONG + CELL, low + LONG + 1.2] };
            let [most, least] = stands(&stock, from, to);
            assert!(least >= neck / 2.0 - UNDER && most <= neck / 2.0 + OVER, "{tool} {end:?} {low} {neck} {point}: {most} {least}");
            reads_back(&file);
            assert_eq!(file, whole(&scene, "x"));
        }
    }
}

/// The same where a profile above with a wider mill left its stem further into the part than the
/// step's own mill would, and so the step finishes the slope from there: as thin as asked up to the
/// point. Beside the thickest of the points the step alone would finish none of the slope.
#[test]
fn a_neck_beside_a_blunt_point_below_a_wider_profile_is_as_thin_as_asked() {
    for (tool, low) in [("narrow", LOW), ("three", LOW + 0.3), ("t-endmill", LOW + 0.0005), ("t-endmill", LOW)] {
        // Under a mill of 3 the thickest point's slope is as high as under the wide one: no further.
        let points = [(3.0, 2.2), (1.0, 0.8), (2.0, 1.4), (2.0, 0.3)];
        for (neck, point) in points.into_iter().skip(usize::from(tool != "narrow")) {
            let part = blunt(point);
            let off = || part_off("x", |task| (task.neck, task.end, task.tool_id) = (neck, End::Far, Some(tool.into())));
            let scene = |steps: Vec<Step>| {
                let mut scene = with_mills(Scene::bar_of(BarShape::Round, Far::Tailstock, BAR).with(&part, low, [0.0; 2]).steps(steps));
                scene.p.tools.push(mill_of("wide", 6.0));
                scene
            };
            let below = scene(vec![lathe("p", |task| task.clearing_tool_ids = vec!["wide".into()]), off()]);
            let file = whole(&below, "x");
            // It goes further into the part than by itself: as far as the wide mill's stem of 2.5.
            let nearest = |file: &Built| low + LONG - file.interpreted.segments.iter().filter(|s| !s.rapid).map(|s| s.to[0]).fold(f64::INFINITY, f64::min);
            assert!((nearest(&file) - (2.5 - point)).abs() < 0.02, "{tool} {point}: {}", nearest(&file));
            assert!(nearest(&file) > nearest(&whole(&scene(vec![off()]), "x")) + 0.1, "{tool} {point}");

            // On the bar as it was, which the step counts from, and on what the profile leaves.
            let profile = whole(&below, "p");
            let (turned_down, problems) = cut_as_built(&below, &profile, CELL);
            assert_eq!(problems, [], "{tool} {point}");
            for bar in [round_bar(CELL), turned_down] {
                let (stock, problems) = cut(&below.p, &file, &moves_of(&below.p, &file, 1), bar);
                assert_eq!(problems, [], "{tool} {point}");
                assert_eq!(cut_of(&part, low, &stock), None);
                let high = low + LONG;
                let [most, least] = stands(&stock, high + CELL, high + 1.2);
                assert!(least >= neck / 2.0 - UNDER && most <= neck / 2.0 + OVER, "{tool} {low} {neck} {point}: {most} {least}");
            }
            reads_back(&file);
            assert_eq!(file, whole(&below, "x"));
        }
    }
}

/// A dome and a cone are finished down to where they come to the neck's radius.
#[test]
fn a_rounded_far_end_is_finished_down_to_the_neck() {
    for (profile, at) in [(domed(), HIGH - 5.0 + 24f64.sqrt()), (coned(), HIGH - 0.7)] {
        let part = about_the_axis(&turned(&profile, 90), 7.0);
        let is = outline(&part);
        let scene = scene_of(&part, Far::Tailstock, far_off("x", 1, 2.0));
        let file = whole(&scene, "x");
        let (stock, problems) = cut_as_built(&scene, &file, CELL);
        assert_eq!(problems, []);
        assert_eq!(into(&part, &stock), None);
        assert!((file.parted[0].at - at).abs() < 0.01, "{:?} {at}", file.parted);
        let map = stock.map();
        let mut asked = 0;
        for column in (0..(HIGH / CELL) as usize).rev() {
            let x = (column as f64 + 0.5) * map.cell;
            let fine = is.at(x);
            if fine > 2.3 {
                break;
            }
            let most = (0..map.ny).map(|row| stock.at(column, row)).fold(0.0, f64::max);
            let square = ((is.at(x + 0.02) - is.at(x - 0.02)) / 0.04).atan().cos();
            assert!((most - fine.max(1.0)) * square < 0.041, "at {}: {most} on {fine}", x - LOW);
            asked += 1;
        }
        assert!(asked > 3);
        let [most, least] = stands(&stock, HIGH, HIGH + 1.4 * R);
        assert!(least >= 1.0 - UNDER && most <= 1.0 + OVER, "{most} {least}");
        assert!(file.left_standing.is_empty(), "{:?}", file.left_standing);
    }
}

/// On its side of the axis for both signs of A and towards the chuck on every pass, the bar's
/// top going to the mill: it climbs as every other step does. The place further from the
/// part comes first, and nothing is cut thinner than the core before the last depth.
#[test]
fn it_climbs_and_leaves_the_core_for_the_last() {
    for profile in [square(), domed()] {
        let part = turned(&profile, 60);
        let mut files = Vec::new();
        for a_sign in [1, -1] {
            let mut scene = scene_of(&part, Far::Tailstock, far_off("x", 1, -0.2));
            scene.p.machine.axis.as_mut().unwrap().a_sign = Some(a_sign);
            let file = whole(&scene, "x");
            let moves = moves_of(&scene.p, &file, a_sign);
            for m in moves.iter().filter(|m| !m.rapid) {
                let Stroke { from, to, turned } = m.stroke;
                assert!(turned[1] <= turned[0] && to[0] <= from[0], "{m:?}");
                assert!([from[1], to[1]].iter().all(|y| (0.0..R + 0.0011).contains(y)), "{m:?}");
                assert!(m.asks() <= 1800.0);
                let (down, turns) = (from[2] - to[2], (turned[1] - turned[0]).abs() / 360.0);
                assert!(turns == 0.0 || down <= 0.62 * turns * 1.01 + 0.002, "{m:?}");
            }
            let mut first: Vec<f64> = moves.iter().filter(|m| !m.rapid).map(|m| m.stroke.from[0]).collect();
            first.dedup();
            assert!((first[0] - (HIGH + WIDE - R)).abs() < 0.002 && (first[1] - (HIGH + R + 0.2)).abs() < 0.002, "{first:?}");
            // The bar holds until the mill first comes nearer the axis than the core.
            let last = moves.iter().position(|m| m.stroke.to[2] < 0.49).unwrap();
            let held = cut(&scene.p, &file, &moves[..last], round_bar(CELL)).0;
            assert!(stands(&held, 0.0, BAR[0])[1] >= 0.5 - UNDER);
            files.push(file);
        }
        let mirrored = |file: &Built| file.gcode.lines().filter(|line| !line.starts_with('(')).map(|line| line.replace(" A-", " A")).collect::<Vec<_>>();
        assert_eq!(mirrored(&files[0]), mirrored(&files[1]));
    }
}

/// The measures above find the slot half a mill too near, and a tip past the axis along the
/// point of a dome is a fault of the run.
#[test]
fn a_planted_wrong_cut_is_found() {
    let part = turned(&domed(), 60);
    let scene = scene_of(&part, Far::Tailstock, far_off("x", 1, -0.3));
    let file = whole(&scene, "x");
    let by = |along: f64| {
        let mut moves = moves_of(&scene.p, &file, 1);
        moves.iter_mut().for_each(|m| (m.stroke.from[0], m.stroke.to[0]) = (m.stroke.from[0] - along, m.stroke.to[0] - along));
        let (stock, problems) = cut(&scene.p, &file, &moves, round_bar(CELL));
        (into(&part, &stock), problems.iter().any(|p| p.kind == ProblemKind::ToAxis))
    };
    assert_eq!(by(0.0), (None, false));
    let (most, to_the_axis) = by(R);
    assert!(most.unwrap() > 1.0 && to_the_axis);
}

/// Not round, off the axis, and drawn off the square: the slot is where the part itself ends.
#[test]
fn a_part_off_the_square_is_parted_off_where_it_ends() {
    let shape = about_the_axis(&turned(&[[0.0, 5.0], [LONG, 5.0]], 4), 17.0);
    for turn in [0.0, -30.0, 17.0] {
        for neck in [2.0, -0.3] {
            let scene = with_askew(Scene::bar_of(BarShape::Round, Far::Tailstock, BAR), &shape, turn, LOW).steps(vec![to("t", 37.3), far_off("x", 1, neck)]);
            let file = whole(&scene, "x");
            let (stock, problems) = cut_as_built(&scene, &file, CELL);
            assert_eq!(problems, [], "{turn} {neck}");
            assert_eq!(file.parted[0].at, HIGH);
            assert_eq!(stands(&stock, 0.0, HIGH - CELL), [7.0; 2]);
            let [most, least] = stands(&stock, HIGH + CELL, HIGH + 1.4 * R);
            let is = neck.max(0.0) / 2.0;
            assert!(least >= is - UNDER && most <= is + OVER, "{turn} {neck}: {most} {least}");
        }
    }
}

#[test]
fn a_file_is_the_same_twice_and_reads_back() {
    for neck in [2.0, 0.0, -0.3] {
        let scene = scene_of(&turned(&domed(), 60), Far::Tailstock, far_off("x", 1, neck));
        let [first, second] = [0, 1].map(|_| whole(&scene, "x"));
        reads_back(&first);
        assert_eq!(first, second);
    }
}

/// The numbers of each end, and the end in the project file: left out where it is the chuck's.
#[test]
fn what_the_file_may_hold() {
    let went = |end: End, neck: f64| {
        let mut p = two(Far::Tailstock, Vec::new()).p;
        p.steps = vec![part_off("x", |task| (task.neck, task.end) = (neck, end))];
        p.validate()
    };
    for neck in [-1.0, -0.3, 0.0, 0.5, 50.0] {
        assert_eq!(went(End::Far, neck), Ok(()));
    }
    for neck in [-1.01, 0.4, 50.1, f64::NAN] {
        assert!(went(End::Far, neck).unwrap_err().contains("at the far end must be from -1 to 0, or from 0.5 to 50 mm"), "{neck}");
    }
    assert_eq!(went(End::Chuck, 0.0), Ok(()));
    assert!(went(End::Chuck, -0.3).unwrap_err().contains("Below 0 it may be at the part's far end alone"));
    let p = two(Far::Tailstock, vec![near_off("a", 1, 2.0), far_off("b", 1, -0.25)]).p;
    let json = project_to_file_json(&p);
    let file: serde_json::Value = serde_json::from_str(&json).unwrap();
    let task = |i: usize| file["project"]["steps"][i]["task"].clone();
    assert_eq!(task(0), serde_json::json!({ "type": "part_off", "model": 1, "toolId": "t-endmill", "neck": 2.0 }));
    assert_eq!(task(1), serde_json::json!({ "type": "part_off", "model": 1, "toolId": "t-endmill", "neck": -0.25, "end": "far" }));
    assert_eq!(project_from_file_json(&json).unwrap(), p);
}

/// A free far end has nothing to part off from. With too little room beside what holds it
/// the step is refused, with how much is missing.
#[test]
fn it_needs_a_held_far_end_and_room() {
    let part = turned(&[[0.0, 5.0], [LONG, 5.0]], 48);
    for neck in [2.0, 0.0, -0.3] {
        assert_eq!(scene_of(&part, Far::Free, far_off("x", 1, neck)).why("x"), [NOTHING_AT_THE_FAR_END]);
        for far in [Far::Tailstock, Far::Chuck(8.0)] {
            let why = |low: f64| Scene::bar_of(BarShape::Round, far, BAR).with(&part, low, [0.0; 2]).steps(vec![far_off("x", 1, neck)]).why("x");
            let end = if let Far::Chuck(holds) = far { BAR[0] - holds } else { BAR[0] };
            let said = why(end - LONG);
            assert!(said.len() == 1 && said[0].starts_with("The slot at the part's far end is ") && said[0].contains(" mm too near "), "{said:?}");
            let missing: f64 = said[0].split(" mm too near").next().unwrap().rsplit(' ').next().unwrap().parse().unwrap();
            assert!(missing > WIDE, "{missing}");
            assert_eq!(why(end - LONG - missing - 0.001), NOTHING);
            assert_eq!(why(end - LONG - missing + 0.02).len(), 1);
        }
    }
}

/// Where the slot would come to what holds the bar's far end the step is refused, and names it;
/// where it just does not, no edge of the mill comes there. Of a rounded part drawn off the
/// square, whose box ends past it.
#[test]
fn the_slot_stays_off_the_walls_of_what_holds_the_far_end() {
    let part = about_the_axis(&turned(&domed(), 60), 11.0);
    for (far, end, wall) in [(Far::Tailstock, BAR[0], "the tailstock"), (Far::Chuck(8.0), BAR[0] - 8.0, "chuck")] {
        for neck in [2.0, 0.0, -0.3] {
            let scene = |low: f64| with_askew(Scene::bar_of(BarShape::Round, far, BAR), &part, -30.0, low).steps(vec![far_off("x", 1, neck)]);
            // Its slot past the wall, up to it and nearer than may be.
            for past in [WIDE, 0.5, 0.0] {
                let said = scene(end - LONG - WIDE + past).why("x");
                assert!(said.len() == 1 && said[0].starts_with("The slot at the part's far end is ") && said[0].contains(wall), "{said:?}");
            }
            let missing: f64 = scene(end - LONG - WIDE).why("x")[0].split(" mm too near").next().unwrap().rsplit(' ').next().unwrap().parse().unwrap();
            let fits = scene(end - LONG - WIDE - missing - 0.01);
            let moves = moves_of(&fits.p, &whole(&fits, "x"), 1);
            let edge = moves.iter().map(|m| m.stroke.from[0].max(m.stroke.to[0]) + R).fold(0.0, f64::max);
            assert!(edge < end && edge > end - missing - 0.03, "{edge} {end} {missing}");
        }
    }
}

/// The collet hits the bar beside the slot, which only the list finds. It is reported at the
/// step; those below say that they were checked as if it had been cut; and it left no neck, and
/// cleared no stem of the profile above it.
#[test]
fn a_far_end_with_a_problem_that_the_list_finds_does_not_count() {
    let part = turned(&[[0.0, 5.0], [15.0, 5.0]], 48);
    let run = |tool: &str, at: f64| {
        let off = part_off("off", |task| (task.neck, task.end, task.tool_id) = (2.0, End::Far, Some(tool.into())));
        let mut scene = with_askew(Scene::bar_of(BarShape::Round, Far::Tailstock, BAR), &part, -30.0, 20.0).with(&part, 45.0, [0.0; 2]).steps(vec![lathe("turned", |_| ()), off, hole_of(5.5)]);
        crate::axis::tests::over_the_bit(&mut scene.p, 8.0, 40.0, 8.0);
        scene.p.tools.extend([twist_drill(), Tool { id: "stub".into(), length: Some(5.0), flute_length: Some(4.5), ..mill_of("", 3.175) }]);
        let scene = holed_at(scene, [at, 7.0]);
        // By itself it has a file, and nothing is known of the collet.
        assert!(of(&scene, "off").is_ok());
        let t = timeline_given(&scene.p, &mut Cache::default(), None, &scene.parts).unwrap();
        let hits = t.steps[1].problems.iter().any(|problem| problem.kind == ProblemKind::StickOut);
        let counts = crate::build::counts::counts_as_cut(&t.steps[1]);
        let below = t.steps[2].part.as_deref().unwrap().as_ref().unwrap().warnings.clone();
        assert!(t.steps[2].errors.is_empty());
        (hits, counts, [" the neck that ", " the stem that ", "was checked as if"].map(|what| below.iter().filter(|line| line.contains(what)).count()))
    };
    // Past the slot, and into the stem over the neck.
    assert_eq!([50.0, 37.0].map(|at| run("t-endmill", at)), [(false, true, [1, 0, 0]), (false, true, [0, 0, 0])]);
    assert_eq!([50.0, 37.0].map(|at| run("stub", at)), [(true, false, [0, 0, 1]), (true, false, [0, 1, 1])]);
}

/// Another part in the slot, a neck thicker than a profile above leaves, and one that joins
/// nothing, each told of the far end.
#[test]
fn what_else_refuses_it_names_the_far_end() {
    let part = turned(&[[0.0, 5.0], [15.0, 5.0]], 48);
    for (at, refused) in [(35.0 + WIDE + 0.02, false), (35.0 + WIDE - 0.05, true)] {
        let scene = Scene::bar_of(BarShape::Round, Far::Tailstock, BAR).with(&part, 20.0, [0.0; 2]).with(&part, at, [0.0; 2]).steps(vec![far_off("x", 1, 2.0)]);
        let says = "\"part2.step\" is in the way: the slot at the far end of \"part1.step\" would cut it. Move one of them along the bar.";
        assert_eq!(scene.why("x"), if refused { vec![says.to_string()] } else { Vec::new() }, "{at}");
    }
    let after = |suppressed: bool| two(Far::Tailstock, vec![Step { suppressed, ..lathe("turned", |_| ()) }, far_off("x", 1, 6.0)]).why("x");
    assert_eq!(after(false), ["A neck of 6 mm cannot be left: \"turned\" above turns the bar down to 5 mm beside the part's far end. Leave a neck of 5 mm or less."]);
    assert_eq!(after(true), NOTHING);
    // A cup, open at its far end.
    let cup = {
        let mut cup = turned(&[[0.0, 6.0], [LONG, 6.0]], 48);
        cup.retain(|t| t.iter().any(|p| p[0] < LONG));
        let at = |x: f64, r: f64, j: usize| {
            let turn = std::f64::consts::TAU * (j % 48) as f64 / 48.0;
            [x, r * turn.cos(), r * turn.sin()]
        };
        for j in 0..48 {
            let [a, b, c, d] = [at(LONG, 6.0, j), at(LONG, 6.0, j + 1), at(LONG, 1.5, j + 1), at(LONG, 1.5, j)];
            let [e, f] = [at(12.0, 1.5, j), at(12.0, 1.5, j + 1)];
            cup.extend([[b, a, c], [c, a, d], [c, d, f], [f, d, e], [f, e, [12.0, 0.0, 0.0]]]);
        }
        about_the_axis(&cup, 13.0)
    };
    // Cut all the same: the bar may still be solid there.
    let scene = scene_of(&cup, Far::Tailstock, far_off("x", 1, 2.0));
    let file = whole(&scene, "x");
    assert_eq!(file.warnings, ["\"part1.step\" has a hole at its far end as wide as the neck of 2 mm: the neck holds the part only while that hole is not cut."]);
    let (stock, problems) = cut_as_built(&scene, &file, CELL);
    assert_eq!(problems, []);
    let [most, least] = stands(&stock, HIGH, HIGH + 0.7 * 2.0 * R);
    assert!(least >= 1.0 - UNDER && most <= 1.0 + OVER, "{most} {least}");
    assert_eq!(stands(&stock, 0.0, HIGH), [7.0; 2]);
    assert_eq!(scene_of(&cup, Far::Tailstock, far_off("x", 1, 0.0)).why("x"), NOTHING);
    assert_eq!(scene_of(&cup, Far::Tailstock, near_off("x", 1, 2.0)).why("x"), NOTHING);
}

/// The far end first, then the chuck's. Right through at both nothing holds the part.
#[test]
fn the_far_end_is_parted_first() {
    let why = |steps: Vec<Step>| two(Far::Tailstock, steps).why("x");
    for (far, near, refused) in [(2.0, 2.0, false), (2.0, 0.0, false), (0.0, 2.0, false), (-0.3, 2.0, false), (0.0, 0.0, true), (-0.3, 0.0, true)] {
        let said = why(vec![far_off("far", 1, far), near_off("x", 1, near)]);
        assert_eq!(said, if refused { vec![NOTHING_HOLDS.to_string()] } else { Vec::new() }, "{far} {near}");
    }
    let after = "\"part1.step\" is parted off by \"near\" above, and nothing of it is cut after that: move this step above it.";
    for near in [2.0, 0.0] {
        assert_eq!(why(vec![near_off("near", 1, near), far_off("x", 1, 2.0)]), [after]);
    }
    assert_eq!(why(vec![far_off("far", 1, 2.0), far_off("x", 1, 0.0)]), ["\"part1.step\" is parted off at its far end already, by \"far\" above."]);
    // Its own profile's stem there is this step's to cut.
    assert_eq!(why(vec![lathe("turned", |_| ()), far_off("x", 1, 1.0)]), NOTHING);
}

const LOOSE: &str = "\"far\" above cuts the bar through, and this step cuts past its slot: that piece is loose. Move this step above it.";

/// The part itself is cut on, past the slot nothing where the bar is in two, and with a neck
/// it is warned of. One that is suppressed or refused changes nothing.
#[test]
fn the_steps_after_a_far_end() {
    // Part 1 ends at 35, its slot at 38.97.
    let of_hole = |neck: f64, x: f64, depth: f64| of(&holed_at(two(Far::Tailstock, vec![far_off("far", 1, neck), hole_of(depth)]), [x, 7.0]), "x");
    let flat = |neck: f64, from: f64, to: f64| of(&drawn(two(Far::Tailstock, vec![far_off("far", 1, neck), pocket("x", 0, 3.0)]), from, to), "x").map(|said| said.into_iter().filter(|line| !line.contains("rounds inside corners")).collect::<Vec<_>>());
    for neck in [2.0, 0.0, -0.3] {
        assert_eq!(of_hole(neck, 28.0, 5.0), Ok(Vec::new()), "{neck}");
        assert_eq!(flat(neck, 24.0, 37.0), Ok(Vec::new()), "{neck}");
    }
    for neck in [0.0, -0.3] {
        assert_eq!(of_hole(neck, 50.0, 5.0), Err(vec![LOOSE.to_string()]));
        assert_eq!(flat(neck, 30.0, 42.0), Err(vec![LOOSE.to_string()]));
        // The pin that is left on the loose piece, from 38.175 on.
        assert_eq!(of_hole(neck, 37.2, 13.0), Err(vec![LOOSE.to_string()]));
        assert_eq!(of_hole(neck, 36.6, 13.0), Ok(Vec::new()));
        let second = |step: Step| of(&two(Far::Tailstock, vec![far_off("far", 1, neck), step]), "x");
        assert_eq!(second(lathe("x", |task| task.model = 2)), Err(vec![LOOSE.to_string()]));
        assert_eq!(second(near_off("x", 2, 2.0)), Err(vec![LOOSE.to_string()]));
        assert_eq!(second(far_off("x", 2, 2.0)), Err(vec![LOOSE.to_string()]));
    }
    let necks = |step: Step, at: [f64; 2]| of_necks(&holed_at(two(Far::Tailstock, vec![far_off("far", 1, 2.0), step]), at));
    assert_eq!(necks(hole_of(5.0), [50.0, 7.0]), [cuts("past", "far", "2")]);
    assert_eq!(necks(hole_of(13.0), [37.0, 7.0]), [cuts("into", "far", "2")]);
    assert_eq!(necks(hole_of(5.0), [37.0, 7.0]), [""; 0]);
    assert_eq!(necks(near_off("x", 2, 2.0), [50.0, 7.0]), [cuts("past", "far", "2")]);
    // A profile of the part goes no nearer the axis than its stem, and no further along than
    // the slot with the same mill; into a neck thicker than what it leaves, and past the slot
    // with a wider one.
    let profile = |neck: f64, tool: &str| {
        let mut scene = two(Far::Tailstock, vec![far_off("far", 1, neck), lathe("x", |task| task.clearing_tool_ids = vec![tool.into()])]);
        scene.p.tools.push(mill_of("wide", 6.0));
        of_necks(&scene)
    };
    assert_eq!(profile(5.0, "t-endmill"), [""; 0]);
    assert_eq!(profile(9.8, "t-endmill"), [cuts("into", "far", "9.8")]);
    assert_eq!(profile(5.0, "wide"), [cuts("past", "far", "5")]);
}

/// Suppressed, with no mill, or with one too short to be held, which only its moves tell.
#[test]
fn a_far_end_that_does_not_count_changes_nothing() {
    let not_cut = |neck: f64| {
        let with = |change: &dyn Fn(&mut Step)| {
            let mut step = far_off("far", 1, neck);
            change(&mut step);
            step
        };
        let tool = |id: Option<&str>| {
            let id = id.map(str::to_string);
            move |step: &mut Step| if let Task::PartOff(off) = &mut step.task { off.tool_id = id.clone() }
        };
        [with(&|step| step.suppressed = true), with(&tool(None)), with(&tool(Some("short")))]
    };
    let scene = |steps: Vec<Step>| super::refused_by_moves::with_mills(two(Far::Tailstock, steps));
    for far in not_cut(0.0) {
        assert_eq!(scene(vec![far.clone(), near_off("x", 1, 0.0)]).why("x"), NOTHING);
        assert_eq!(scene(vec![far.clone(), near_off("x", 2, 2.0)]).why("x"), NOTHING);
        assert_eq!(of(&holed_at(scene(vec![far, hole_of(5.0)]), [50.0, 7.0]), "x"), Ok(Vec::new()));
    }
    for far in not_cut(2.0) {
        assert_eq!(of_necks(&holed_at(scene(vec![far, hole_of(5.0)]), [50.0, 7.0])), [""; 0]);
    }
}

/// Two parts, part 2 the further out.
#[test]
fn several_parts_on_one_bar() {
    let went = |steps: Vec<Step>| of(&two(Far::Tailstock, steps), "x");
    // The further one freed at its far end, all nearer the chuck still hangs on that alone.
    assert_eq!(went(vec![far_off("far", 2, 0.0), near_off("x", 1, 0.0)]), Err(vec![NOTHING_HOLDS.to_string()]));
    assert_eq!(went(vec![far_off("far", 2, 2.0), near_off("x", 1, 0.0)]), Ok(Vec::new()));
    assert_eq!(went(vec![far_off("far", 2, 0.0), near_off("x", 1, 2.0)]).map(|said| said.len()), Ok(1));
    // One after the other from the far end in.
    let steps = |last: Step| vec![far_off("a", 2, 0.0), near_off("b", 2, 2.0), last];
    assert!(went(steps(far_off("x", 1, 2.0))).is_ok());
    // Right through there, part 2 is loose: that is said.
    let loose = "\"a\" above cuts the bar through further out: nothing holds the piece between the two once this step cuts it off. Leave a neck.";
    assert_eq!(went(steps(far_off("x", 1, 0.0))), Ok(vec![loose.to_string()]));
    // With part 2 still on its neck at the far end that holds it.
    assert_eq!(went(vec![far_off("a", 2, 2.0), near_off("b", 2, 2.0), far_off("x", 1, 0.0)]), Ok(Vec::new()));
    // Into the neck by the chuck and past it as before.
    assert_eq!(of(&holed_at(two(Far::Tailstock, vec![near_off("off", 2, 2.0), hole_of(13.0)]), [43.4, 7.0]), "x"), Err(vec![INTO_A_NECK.to_string()]));
}

/// Cut through at its far end the bar sticks out from there, held far end or not.
#[test]
fn a_bar_cut_through_sticks_out() {
    let thin = turned(&[[0.0, 6.0], [2.0, 6.0], [2.0, 2.0], [40.0, 2.0]], 48);
    let of = |neck: f64, steps: &[Step], suppressed: bool| {
        let far = Step { suppressed, ..far_off("far", 1, neck) };
        let steps = std::iter::once(far).chain(steps.iter().cloned()).collect();
        sticks(&Scene::bar_of(BarShape::Round, Far::Tailstock, BAR).with(&thin, LOW, [0.0; 2]).steps(steps), "x")
    };
    let says = |by: &str, thick: &str| format!("The bar sticks out {by} mm past where it is {thick} mm thick, with its far end cut free by \"far\" above: over 5 times as far. It may bend away from the mill. Move this step above that one.");
    let short = [lathe("x", |task| task.to = Some(30.0))];
    assert_eq!(of(0.0, &short, false), [says("38", "4")]);
    assert_eq!(of(-0.3, &short, false), [says("38", "4")]);
    assert_eq!(of(2.0, &short, false), [""; 0]);
    assert_eq!(of(0.0, &short, true), [""; 0]);
    // The part alone on its neck is what a neck is for. A bar with another part past it is not.
    assert_eq!(of(0.0, &[near_off("x", 1, 2.0)], false), [""; 0]);
    let of_two = sticks(&two(Far::Tailstock, vec![far_off("far", 2, 0.0), near_off("x", 1, 2.0)]), "x");
    assert_eq!(of_two, [says("43.97", "2")]);
}

/// A far parting off below clears what the stem of a profile covers of its part there.
#[test]
fn the_stem_of_a_profile_covers_nothing_once_it_is_parted_off() {
    let covers = |slope: f64, steps: Vec<Step>| {
        let part = turned(&[[0.0, 5.0], [10.0, 5.0], [20.0, slope]], 90);
        let scene = Scene::bar_of(BarShape::Round, Far::Tailstock, BAR).with(&part, LOW, [0.0; 2]).steps(steps);
        whole(&scene, "x").warnings.into_iter().filter(|line| line.contains(" covers the part from ")).collect::<Vec<_>>()
    };
    let profile = || lathe("x", |_| ());
    assert_eq!(covers(0.0, vec![profile()]).len(), 1);
    assert_eq!(covers(0.0, vec![profile(), far_off("far", 1, 2.0)]), [""; 0]);
    assert_eq!(covers(0.0, vec![profile(), near_off("near", 1, 2.0)]).len(), 1);
    let own = covers(3.0, vec![far_off("x", 1, 8.0)]);
    assert_eq!(own, ["The neck of 8 mm covers the part from 15.25 to 20 mm: up to 1 mm stays on it. Leave a thinner neck."]);
}

/// The profile, the far end, a flat at a slant on the part and the parting off by the chuck in
/// one list, each on what the one before left: nothing is wrong, and nothing of the part is cut.
fn one_list(neck: f64) {
    let (mut scene, part, _) = list(Far::Tailstock, 2.0);
    // The profile first, then the flat it makes room for.
    scene.p.steps.insert(1, far_off("far", 1, neck));
    scene.p.validate().unwrap();
    let p = &scene.p;
    let placed = p.design.as_ref().unwrap().models[0].clone();
    let own: Vec<Triangle> = scene.parts.of(&placed).unwrap().triangles().to_vec();
    let mut maps = crate::timeline::tests::maps_of(p, &[(1, own.clone())]);
    crate::between::edge_maps::give(&mut maps, p, &own, &placed);
    crate::between::round_maps::give_round(&mut maps, p, &own, &placed);
    let t = timeline_given(p, &mut Cache::default(), Some(&maps), &scene.parts).unwrap();
    for went in &t.steps {
        assert!(went.errors.is_empty() && went.problems.is_empty(), "{}: {:?} {:?}", went.step_id, went.errors, went.problems);
        assert!(went.against.iter().all(|against| against.round.cut_round.is_none()), "{}: {:?}", went.step_id, went.against);
    }
    let file = t.files[0].built.as_ref().unwrap();
    let high = LOW + 24.0;
    assert_eq!(file.parted, [Parted { model: 1, neck: neck.max(0.0), at: high, end: End::Far }, Parted { model: 1, neck: 2.0, at: LOW, end: End::Chuck }]);
    let bar = Around::uncut(crate::views::Shape::Round { diameter: BAR[1] }, 48.0, CELL);
    // Of a joined file no step means to go to the axis: that is asked of each by itself above.
    let (stock, _) = cut(p, file, &moves_of(p, file, 1), bar.clone());
    let lines = lines_of(&part.iter().map(|t| t.map(|[x, y, z]| [x + LOW, y, z])).collect::<Vec<_>>(), &bar);
    assert_eq!(cut_into(&lines, &bar.map().z, &stock, 0.02), None);
    let [most, least] = stands(&stock, high, high + 1.4 * R);
    let is = neck.max(0.0) / 2.0;
    assert!(least >= is - UNDER && most <= is + OVER, "{most} {least}");
}

#[test]
fn a_list_with_a_neck_at_both_ends() {
    one_list(2.0);
}

#[test]
fn a_list_with_the_far_end_cut_through() {
    one_list(-0.3);
}

/// Another mill than the profile's: the rounding is finished as far as that one's stem reached.
#[test]
fn it_finishes_as_far_as_the_stem_of_the_profile() {
    let part = turned(&domed(), 60);
    let nearest = |tool: &str| {
        let steps = vec![lathe("p", |task| task.clearing_tool_ids = vec![tool.into()]), part_off("x", |task| (task.tool_id, task.end) = (Some("narrow".into()), End::Far))];
        let mut scene = Scene::bar_of(BarShape::Round, Far::Tailstock, BAR).with(&part, LOW, [0.0; 2]).steps(steps);
        scene.p.tools.extend([mill_of("narrow", 2.0), mill_of("wide", 6.0)]);
        HIGH - whole(&scene, "x").interpreted.segments.iter().filter(|s| !s.rapid).map(|s| s.to[0]).fold(f64::INFINITY, f64::min)
    };
    let meets = |r: f64| 5.0 - (25.0 - r * r).sqrt();
    // Half of what the part reaches within the mill's width of its end.
    assert!((nearest("wide") - meets(2.5)).abs() < 0.02, "{}", nearest("wide"));
    assert!((nearest("t-endmill") - meets(4.655 / 2.0)).abs() < 0.02, "{}", nearest("t-endmill"));
}
