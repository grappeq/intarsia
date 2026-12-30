//! What a lathe profile finishes, held against the part: its file as it reads
//! back, cut from the round stock, on a bar 14 across.
//!
//! **The error of the stock** on its cells of 0.1 mm: a number of it is that of
//! the cell's middle. On a cylinder it has no error, up to the wall beside it. A
//! slope is measured square to itself against the outline at the same middle, and
//! has none there either; [`OFF`] is for where a cell lies over a corner.

use std::collections::HashMap;

use super::lathe_roughed::{cut, cut_as_built, falls_under, furthest_under, mill_of, moves_of, outline, round_bar, scene_of, stands, test_scene, whole, BAR, CELL, LOW, OFF, R};
use super::turning_tasks::{lathe, to, Far, Scene};
use super::*;
use crate::around::{cut_into, lines_of, Around, RoundMove, Stroke};
use crate::axis::BarShape;
use crate::lathe::tests::shapes::{about_the_axis, test_part, turned, Chance};
use crate::lathe::Outline;
use crate::model::Triangle;
use crate::views::Shape;

/// How far a cylinder may stand over its radius, and under it: a place is said to
/// the thousandth.
pub(super) const OVER: f64 = 0.01;
pub(super) const UNDER: f64 = 0.001;
const GROOVE: &str = "Groove at 31 mm, 2 wide and 1.5 deep: too narrow for this mill.";

fn whole_part() -> Outline {
    outline(&turned(&test_part(), 90))
}

/// Each stretch of `stock` stands at its radius, from wall to wall.
fn stand_at(stock: &Around, low: f64, cylinders: &[[f64; 3]]) {
    for &[from, to, radius] in cylinders {
        let [most, least] = stands(stock, low + from, low + to);
        assert!(least >= radius - UNDER && most <= radius + OVER, "{from} to {to} at {radius}: {least} to {most}");
    }
}

#[test]
fn the_test_part_is_finished_to_its_outline() {
    let scene = test_scene(Far::Free, |_| ());
    let file = whole(&scene, "x");
    let (stock, problems) = cut_as_built(&scene, &file, CELL);
    assert_eq!(problems, []);
    stand_at(&stock, LOW, &[[0.0, 8.0, 6.0], [8.0, 18.0, 4.0], [18.0, 23.0, 6.0], [23.1, 26.1, 4.0], [26.2, 31.0, 6.0], [33.0, 38.0, 6.0], [48.1, 52.4, 5.5]]);
    let part = whole_part();
    let under = furthest_under(&stock, &part);
    assert!(under.0 < 0.003, "{under:?}");
    // The cone from where the mill reaches it, and the dome to its tip: the ridge
    // of 0.02, and what the ways of the mill are rounded by.
    let map = stock.map();
    for column in 0..map.nx {
        let x = (column as f64 + 0.5) * map.cell;
        if !(40.8..47.9).contains(&(x - LOW)) && !(52.6..58.0).contains(&(x - LOW)) {
            continue;
        }
        let square = ((part.at(x + 0.02) - part.at(x - 0.02)) / 0.04).atan().cos();
        let most = (0..map.ny).map(|row| stock.at(column, row)).fold(0.0, f64::max);
        assert!((most - part.at(x)) * square < 0.02 + 0.008, "{}: {most}", x - LOW);
    }
    // No button before the tip.
    assert!(stands(&stock, LOW + 58.0, LOW + 59.5)[0] < 0.01);
    // The narrow groove stands as it was, and the foot of the cone.
    assert!(stands(&stock, LOW + 31.0, LOW + 33.0)[1] > 5.99);
    assert_eq!(file.warnings[0], GROOVE);
    assert_eq!(file.warnings[1], "Corner at 38 mm, 2.49 wide: up to 0.8 mm stays on the part, out of this mill's reach.");
    assert_eq!(file.left_standing[0], LeftStanding { from: 31.0, to: 33.0, deep: 1.5, groove: true, neck: false });
    let json = serde_json::to_value(&file).unwrap();
    assert_eq!(json["leftStanding"][1]["groove"], false);
}

/// The shoulders at their places, with the first of the bar in the jaws, and as far
/// on as the part is moved; with nothing left for the finish as well.
#[test]
fn a_shoulder_stands_square_at_its_place() {
    for (low, degrees, a_sign, allowance) in [(LOW, 0.0, 1, 0.2), (LOW + 3.0, 37.3, -1, 0.0)] {
        let part = about_the_axis(&turned(&[[0.0, 6.0], [8.0, 6.0], [8.0, 4.0], [18.0, 4.0], [18.0, 5.0], [26.0, 5.0]], 90), 11.0);
        let long = 50.0;
        let mut scene = Scene::bar_of(BarShape::Round, Far::Free, [long, BAR[1]]).with(&part, low, [0.0; 2]).steps(vec![to("t", degrees), lathe("x", |task| task.allowance = allowance)]);
        scene.p.machine.axis.as_mut().unwrap().a_sign = Some(a_sign);
        let file = whole(&scene, "x");
        let (stock, problems) = cut(&scene.p, &file, &moves_of(&scene.p, &file, a_sign), Around::uncut(Shape::Round { diameter: BAR[1] }, long, CELL));
        assert_eq!(problems, []);
        assert!(file.left_standing.is_empty(), "{:?}", file.left_standing);
        // The far face is flat too: no button on it.
        stand_at(&stock, low, &[[0.0, 8.0, 6.0], [8.0, 18.0, 4.0], [18.0, 26.0, 5.0], [26.0, 27.5, 0.0]]);
        let shoulder = falls_under(&stock, 5.9, low + 4.0);
        assert!((shoulder - (low + 8.0)).abs() < 1e-6, "{shoulder}");
        assert_eq!(stands(&stock, 0.0, low - 2.0 * R), [7.0, 7.0]);
    }
}

/// A path one radius of the mill too far towards the chuck cuts into the shoulder,
/// and is found as the card finds it. The built one is not.
#[test]
fn a_shoulder_cut_into_is_found() {
    let scene = test_scene(Far::Free, |task| task.to = Some(20.0));
    let file = whole(&scene, "x");
    let part: Vec<Triangle> = turned(&test_part(), 90).iter().map(|t| t.map(|[x, y, z]| [x + LOW, y, z])).collect();
    let bar = round_bar(CELL);
    let lines = lines_of(&part, &bar);
    let found = |by: f64| {
        let mut moves = moves_of(&scene.p, &file, 1);
        moves.iter_mut().for_each(|m| (m.stroke.from[0], m.stroke.to[0]) = (m.stroke.from[0] + by, m.stroke.to[0] + by));
        cut_into(&lines, &bar.map().z, &cut(&scene.p, &file, &moves, bar.clone()).0, 0.05)
    };
    assert_eq!(found(0.0), None);
    let deep = found(-R).unwrap();
    assert!((deep.most - 2.0).abs() < 0.02 && (deep.along - (LOW + 8.0)).abs() < R + CELL, "{deep:?}");
}

/// Without going onto the axis the mill leaves a rise before the wall: 0.30 at the
/// wall itself at a radius of 4, and at a cell's middle what its rim says there.
#[test]
fn without_the_slide_a_corner_is_left() {
    let scene = test_scene(Far::Free, |task| task.to = Some(20.0));
    let file = whole(&scene, "x");
    let mut moves = moves_of(&scene.p, &file, 1);
    let corner = |moves: &[RoundMove]| stands(&cut(&scene.p, &file, moves, round_bar(0.05)).0, LOW + 8.0, LOW + 8.05);
    let built = corner(&moves);
    assert!(built[0] < 4.0 + OVER && built[1] > 4.0 - UNDER, "{built:?}");
    let mut slides = 0;
    for m in &mut moves {
        for y in [&mut m.stroke.from[1], &mut m.stroke.to[1]] {
            if *y < R {
                *y = 1.588;
                slides += 1;
            }
        }
    }
    assert!(slides > 0);
    let rises = |along: f64| 4.0f64.hypot(1.588 - (R * R - (R - along).powi(2)).sqrt());
    assert!((rises(0.0) - 4.30).abs() < 0.005);
    let left = corner(&moves);
    assert!((left[0] - rises(0.025)).abs() < 0.01 && left[0] > 4.2, "{left:?} {}", rises(0.025));
}

/// The groove the first mill is too wide for is cut to its floor by a second, which
/// goes nowhere but there and to the foot of the cone.
#[test]
fn a_second_mill_cuts_the_groove_the_first_cannot() {
    let triangles = turned(&test_part(), 90);
    let mut scene = scene_of(&triangles, Far::Free, lathe("x", |task| task.clearing_tool_ids = vec!["t-endmill".into(), "thin".into()]));
    scene.p.tools.push(mill_of("thin", 1.5));
    let file = whole(&scene, "x");
    let (stock, problems) = cut_as_built(&scene, &file, CELL);
    assert_eq!(problems, []);
    stand_at(&stock, LOW, &[[8.0, 18.0, 4.0], [23.1, 26.1, 4.0], [31.0, 33.0, 4.5], [33.0, 38.0, 6.0]]);
    assert!(furthest_under(&stock, &whole_part()).0 < 0.003);
    assert!(file.left_standing.iter().all(|place| !place.groove && place.deep < 0.4), "{:?}", file.left_standing);
    assert!(file.warnings[0].starts_with("Corner at 38 mm, ") && file.warnings[0].ends_with("out of these mills' reach."), "{:?}", file.warnings);
    let second = file.program.tools[1].number;
    for m in moves_of(&scene.p, &file, 1).iter().filter(|m| !m.rapid && m.tool == second) {
        let x = m.stroke.to[0] - LOW;
        assert!((30.0..34.0).contains(&x) || (37.0..44.0).contains(&x), "{x}");
    }
}

/// On its side of the axis for both signs of A, on the way onto the axis too: the
/// bar's top goes to the mill, which goes towards the chuck.
#[test]
fn the_mill_stands_on_the_side_the_top_moves_to() {
    let mut files = Vec::new();
    for a_sign in [1, -1] {
        let mut scene = test_scene(Far::Free, |task| task.from = Some(16.0));
        scene.p.machine.axis.as_mut().unwrap().a_sign = Some(a_sign);
        let file = whole(&scene, "x");
        let moves = moves_of(&scene.p, &file, a_sign);
        let mut slides = 0;
        let cuts: Vec<&RoundMove> = moves.iter().filter(|m| !m.rapid).collect();
        for (i, m) in cuts.iter().enumerate() {
            let Stroke { from, to, turned } = m.stroke;
            assert!(turned[1] <= turned[0] && to[0] <= from[0], "{m:?}");
            assert!((0.0..R + 0.0011).contains(&to[1]) && (0.0..R + 0.0011).contains(&from[1]), "{m:?}");
            if to[1] < from[1] {
                // Over one turn onto the axis, one more there, and back.
                slides += 1;
                let next = cuts[i + 1].stroke;
                assert!((turned[0] - turned[1] - 360.0).abs() < 0.002 && to[1] == 0.0 && from[..1] == to[..1] && from[2] == to[2], "{m:?}");
                assert!((next.turned[0] - next.turned[1] - 360.0).abs() < 0.002 && next.from == next.to && next.from == to, "{next:?}");
                let back = cuts[i + 2].stroke;
                assert!(back.to[1] >= R && back.turned[0] == back.turned[1] && back.to[2] == to[2], "{back:?}");
            }
        }
        // The walls at 18 and 23, both of the wide groove at once.
        assert!(slides >= 2, "{slides}");
        // That at 38 has the cone beside it: the middle comes down the cone to it and
        // stands there for one turn more.
        let there = |m: &&RoundMove| {
            let Stroke { from, to, turned } = m.stroke;
            from == to && to[1] == 0.0 && (to[0] - (LOW + 38.0 + R)).abs() < 0.01 && turned[0] - turned[1] >= 360.0 - 0.002
        };
        assert!(cuts.iter().any(|m| there(&m)), "{:?}", cuts.iter().filter(|m| m.stroke.to[1] == 0.0 && m.stroke.from == m.stroke.to).map(|m| m.stroke).collect::<Vec<_>>());
        files.push(file);
    }
    let mirrored = |file: &Built| file.gcode.lines().filter(|line| !line.starts_with('(')).map(|line| line.replace(" A-", " A")).collect::<Vec<_>>();
    assert_eq!(mirrored(&files[0]), mirrored(&files[1]));
}

/// Cuts the bar with `moves`, and holds that nothing stands under the middle of the
/// mill higher than its tip but a ridge wherever it goes onto the axis: its edge
/// cuts and its middle does not. How often it went there.
fn the_middle_never_cuts(file: &Built, moves: &[RoundMove], mut stock: Around) -> usize {
    let tools: HashMap<u32, Tool> = file.program.tools.iter().map(|t| (t.number, t.tool.clone())).collect();
    let onto = |m: &RoundMove| m.stroke.to[1] < 0.3 && !m.rapid;
    let mut asked = 0;
    // What is cut beside the axis, then what is over it, by turns.
    for stretch in moves.chunk_by(|a, b| onto(a) == onto(b)) {
        for m in stretch.iter().filter(|m| onto(m)) {
            let map = stock.map();
            let column = (m.stroke.to[0] / map.cell) as usize;
            let stood = (0..map.ny).map(|row| stock.at(column, row)).fold(0.0, f64::max);
            assert!(stood <= m.stroke.to[2] + 0.03, "{m:?}: {stood}");
            asked += 1;
        }
        crate::around::run_meaning(&mut stock.cutting(), stretch, &tools, 1800.0, None, Some([0.0, f64::INFINITY]));
    }
    asked
}

#[test]
fn the_middle_of_the_mill_never_cuts() {
    let mut scene = scene_of(&turned(&test_part(), 90), Far::Free, lathe("x", |task| (task.from, task.clearing_tool_ids) = (Some(20.0), vec!["t-endmill".into(), "thin".into()])));
    scene.p.tools.push(mill_of("thin", 1.5));
    let file = whole(&scene, "x");
    assert!(the_middle_never_cuts(&file, &moves_of(&scene.p, &file, 1), round_bar(CELL)) > 10);
}

/// No faster than the axis turns, and the mill no faster than its feed, onto the
/// axis as well.
#[test]
fn the_finish_keeps_to_the_axis_and_the_row() {
    for (rate, feed) in [(1800.0, 600.0), (700.0, 40.0), (1800.0, 5.0)] {
        let mut scene = test_scene(Far::Free, |task| task.from = Some(34.0));
        scene.p.machine.axis.as_mut().unwrap().turn_rate = Some(rate);
        scene.p.tools[0].cutting[0].feed = feed;
        let file = whole(&scene, "x");
        let mut slides = 0;
        for m in moves_of(&scene.p, &file, 1).iter().filter(|m| !m.rapid) {
            let Stroke { from, to, turned } = m.stroke;
            assert!(m.asks() <= rate, "{m:?}");
            let minutes = m.minutes(f64::INFINITY).unwrap();
            let way = (0..3).map(|k| (to[k] - from[k]).powi(2)).sum::<f64>().sqrt();
            assert!(way / minutes <= feed.max(90.0) * 1.002 && (to[2] < from[2] || way / minutes <= feed * 1.002), "{m:?}");
            let turns = (turned[1] - turned[0]).abs() / 360.0;
            assert!(turns * std::f64::consts::TAU * from[2].min(to[2]).max(0.0) / minutes <= feed * 1.002, "{m:?}");
            slides += usize::from(to[1] < from[1]);
        }
        assert!(slides > 0);
    }
}

/// A stretch inside the part is cut square to both its ends, and nothing past them.
#[test]
fn a_stretch_is_finished_to_its_ends() {
    let scene = test_scene(Far::Free, |task| (task.from, task.to) = (Some(9.5), Some(17.0)));
    let file = whole(&scene, "x");
    let (stock, problems) = cut_as_built(&scene, &file, CELL);
    assert_eq!(problems, []);
    stand_at(&stock, LOW, &[[9.5, 17.0, 4.0]]);
    assert_eq!((stands(&stock, 0.0, LOW + 9.5), stands(&stock, LOW + 17.0, BAR[0])), ([7.0; 2], [7.0; 2]));
    assert!(file.left_standing.is_empty(), "{:?}", file.left_standing);
}

/// The stem at a held far end stands half as thick as the part beside it, and the dome is
/// finished down to it. None of it is said as left.
#[test]
fn a_held_end_keeps_its_stem() {
    let stem = whole_part().furthest(LOW + 58.0 - 2.0 * R, LOW + 58.0) / 2.0;
    for far in [Far::Tailstock, Far::Chuck(3.0)] {
        let scene = test_scene(far, |task| task.from = Some(34.0));
        let file = whole(&scene, "x");
        let (stock, problems) = cut_as_built(&scene, &file, CELL);
        assert_eq!(problems, []);
        let [most, least] = stands(&stock, LOW + 58.0, LOW + 59.5);
        assert!(least >= stem - UNDER && most < stem + 0.11, "{most} {least} {stem}");
        assert!(furthest_under(&stock, &whole_part()).0 < 0.003);
        assert!(stands(&stock, LOW + 57.0, LOW + 57.1)[0] < whole_part().at(LOW + 57.0) + 0.04);
        assert!(file.left_standing.iter().all(|place| place.from < 41.0), "{:?}", file.left_standing);
        assert!(!file.warnings.iter().any(|w| w.contains("sticks out")));
    }
}

/// A bar over five times as long as it is thick past a place, with nothing holding
/// its far end.
#[test]
fn a_bar_that_sticks_out_too_far_is_said() {
    let said = |far: Far, long: f64, radius: f64| {
        let part = turned(&[[0.0, 6.0], [2.0, 6.0], [2.0, radius], [long, radius]], 36);
        let scene = Scene::bar_of(BarShape::Round, far, [LOW + long + 8.0, BAR[1]]).with(&part, LOW, [0.0; 2]).steps(vec![lathe("x", |_| ())]);
        whole(&scene, "x").warnings
    };
    assert_eq!(said(Far::Free, 24.0, 2.0), ["\"part1.step\" sticks out 22 mm past where it is 4 mm thick, with its far end free: over 5 times as far. It may bend away from the mill. Hold the bar's far end."]);
    assert_eq!(said(Far::Free, 21.0, 2.0), [""; 0]);
    assert_eq!(said(Far::Tailstock, 24.0, 2.0), [""; 0]);
}

/// More places than are said one by one.
#[test]
fn the_deepest_places_are_said_first_and_the_rest_counted() {
    let mut profile = vec![[0.0, 6.0]];
    for (i, deep) in [0.3, 1.2, 0.6, 0.9, 0.4, 1.0].into_iter().enumerate() {
        let x = 4.0 + 4.0 * i as f64;
        profile.extend([[x, 6.0], [x, 6.0 - deep], [x + 1.0 + deep, 6.0 - deep], [x + 1.0 + deep, 6.0]]);
    }
    profile.push([30.0, 6.0]);
    let scene = scene_of(&turned(&profile, 60), Far::Free, lathe("x", |_| ()));
    let file = whole(&scene, "x");
    assert_eq!(file.left_standing.len(), 6);
    let groove = |at: f64, wide: f64, deep: f64| format!("Groove at {at} mm, {wide} wide and {deep} deep: too narrow for this mill.");
    let more = "2 more places are not cut down to the part: up to 0.4 mm stays there.".to_string();
    assert_eq!(file.warnings, [groove(8.0, 2.2, 1.2), groove(24.0, 2.0, 1.0), groove(16.0, 1.9, 0.9), groove(12.0, 1.6, 0.6), more]);
}

/// Built twice the file is the same, and it cuts while the bar turns.
#[test]
fn a_finished_file_is_the_same_twice() {
    let scene = test_scene(Far::Free, |task| task.clearing_tool_ids.push("narrow".into()));
    let [first, second] = [0, 1].map(|_| whole(&scene, "x"));
    super::lathe_roughed::reads_back(&first);
    assert_eq!(first, second);
    assert!(first.interpreted.segments.iter().any(|s| !s.rapid && s.turns.is_some()));
}

/// A part by chance: cylinders, slopes and shoulders of 0.8 to 6 in radius, with its
/// far end free or held. Nothing is cut into, and what stands over it by more than
/// the ridges is said, and is there where it is said.
fn by_chance(seed: u64, mills: &[&str], far: Far) {
    let mut chance = Chance(seed);
    let (mut x, mut r) = (0.0, chance.between(3.0, 6.0));
    let mut profile = vec![[x, r]];
    let mut last = 2;
    while x < 22.0 {
        // No two shoulders at one place.
        let kind = (chance.next() * if last == 2 { 2.0 } else { 3.0 }) as usize;
        last = kind;
        if kind != 2 {
            x += chance.between(0.5, 5.0);
        }
        if kind != 0 {
            r = chance.between(0.8, 6.0);
        }
        profile.push([x, r]);
    }
    let triangles = turned(&profile, 90);
    let long = LOW + x + 7.0;
    let mut scene = Scene::bar_of(BarShape::Round, far, [long, BAR[1]]).with(&triangles, LOW, [0.0; 2]).steps(vec![lathe("x", |task| task.clearing_tool_ids = mills.iter().map(|id| id.to_string()).collect())]);
    scene.p.tools.push(mill_of("narrow", 2.0));
    let file = whole(&scene, "x");
    let bar = Around::uncut(Shape::Round { diameter: BAR[1] }, long, CELL);
    let moves = moves_of(&scene.p, &file, 1);
    the_middle_never_cuts(&file, &moves, bar.clone());
    let (stock, problems) = cut(&scene.p, &file, &moves, bar);
    assert_eq!(problems, [], "{profile:?}");
    let part = outline(&triangles);
    let under = furthest_under(&stock, &part);
    assert!(under.0 < OFF, "{under:?} {profile:?}");
    let map = stock.map();
    let (low, high) = ((LOW / map.cell) as usize, ((LOW + x) / map.cell) as usize);
    for column in low..high {
        let at = (column as f64 + 0.5) * map.cell;
        let over = (0..map.ny).map(|row| stock.at(column, row)).fold(0.0, f64::max) - part.furthest(at - CELL, at + CELL);
        let said = file.left_standing.iter().any(|place| at - LOW > place.from - 0.2 && at - LOW < place.to + 0.2);
        assert!(over < 0.05 + 0.03 || said, "{} over by {over}: {:?} {profile:?}", at - LOW, file.left_standing);
    }
    for place in file.left_standing.iter().filter(|place| place.to - place.from > 0.3) {
        let columns = ((LOW + place.from) / map.cell) as usize..=((LOW + place.to) / map.cell) as usize;
        let most = columns.map(|column| stock.at(column, 0) - part.at((column as f64 + 0.5) * map.cell)).fold(0.0, f64::max);
        assert!(most > place.deep * 0.6 - 0.05, "{place:?}: {most} {profile:?}");
    }
}

macro_rules! by_chance {
    ($($name:ident: $seed:expr, $mills:expr, $far:expr;)*) => {$(
        #[test]
        fn $name() {
            by_chance($seed, &$mills, $far);
        }
    )*};
}

by_chance! {
    a_part_by_chance_1: 11, ["t-endmill"], Far::Free;
    a_part_by_chance_2: 29, ["narrow"], Far::Tailstock;
    a_part_by_chance_3: 47, ["t-endmill", "narrow"], Far::Free;
    a_part_by_chance_4: 83, ["narrow"], Far::Free;
    a_part_by_chance_5: 131, ["t-endmill"], Far::Free;
    a_part_by_chance_6: 197, ["narrow", "t-endmill"], Far::Tailstock;
}

/// At the foot of a slope nothing stands on part of the way round either, whichever way
/// the slope rises: once the rim alone left a strip of 0.1 mm there.
#[test]
fn the_foot_of_a_slope_is_finished_all_the_way_round() {
    // Slopes of 34 and 45 degrees, down to a neck of 3.
    let part = about_the_axis(&turned(&[[0.0, 5.0], [3.0, 5.0], [6.0, 3.0], [12.0, 3.0], [14.0, 5.0], [18.0, 5.0]], 90), 11.0);
    let scene = scene_of(&part, Far::Free, lathe("x", |_| ()));
    let (stock, problems) = cut_as_built(&scene, &whole(&scene, "x"), 0.05);
    assert_eq!(problems, []);
    let is = outline(&part);
    assert!(furthest_under(&stock, &is).0 < 0.003, "{:?}", furthest_under(&stock, &is));
    let map = stock.map();
    for column in ((LOW + 5.0) / map.cell) as usize..((LOW + 13.0) / map.cell) as usize {
        let x = (column as f64 + 0.5) * map.cell;
        let most = (0..map.ny).map(|row| stock.at(column, row)).fold(0.0, f64::max);
        assert!(most - is.at(x) < 0.04, "{}: {most} on {}", x - LOW, is.at(x));
    }
}

/// A square bar is finished as a round one is, at a slant to begin with and with A
/// turned the other way as well.
#[test]
fn a_square_bar_is_finished_round() {
    let part = turned(&[[0.0, 5.5], [10.0, 5.5], [10.0, 4.0], [18.0, 4.0]], 90);
    for (degrees, a_sign) in [(0.0, 1), (28.6, -1)] {
        let mut scene = Scene::bar_of(BarShape::Rectangular, Far::Free, [38.0, 12.0]).with(&part, LOW, [0.0; 2]).steps(vec![to("t", degrees), lathe("x", |_| ())]);
        scene.p.machine.axis.as_mut().unwrap().a_sign = Some(a_sign);
        let file = whole(&scene, "x");
        let bar = Around::uncut(Shape::Rectangular { deep: 12.0, thick: 12.0 }, 38.0, CELL);
        let (stock, problems) = cut(&scene.p, &file, &moves_of(&scene.p, &file, a_sign), bar);
        assert_eq!(problems, []);
        stand_at(&stock, LOW, &[[0.0, 10.0, 5.5], [10.0, 18.0, 4.0], [18.0, 21.0, 0.0]]);
        assert!(stands(&stock, 0.0, LOW - 2.0 * R)[1] > 5.99);
    }
}

/// A part set beside the axis but inside the bar comes out as thick as the circle it
/// sweeps, and nothing of it is cut, by the profile or by the parting off.
#[test]
fn a_part_beside_the_axis_is_not_cut_into() {
    let part = about_the_axis(&turned(&[[0.0, 5.0], [8.0, 5.0], [8.0, 4.0], [16.0, 4.0]], 90), 11.0);
    let off = [0.3, -0.4];
    for (step, cylinders) in [(lathe("x", |_| ()), vec![[0.0, 8.0, 5.5], [8.0, 16.0, 4.5]]), (super::turning_tasks::part_off("x", |_| ()), vec![[-2.0, 0.0, 1.0]])] {
        let scene = Scene::bar_of(BarShape::Round, Far::Free, BAR).with(&part, LOW, off).steps(vec![step]);
        let file = whole(&scene, "x");
        let (stock, problems) = cut_as_built(&scene, &file, CELL);
        assert_eq!(problems, []);
        // The corners of its 90 sides come within 0.004 of the furthest a circle would.
        for [from, to, radius] in cylinders {
            let [most, least] = stands(&stock, LOW + from, LOW + to);
            assert!(least >= radius - 0.004 - UNDER && most <= radius + OVER, "{from} to {to} at {radius}: {least} to {most}");
        }
        let bar = round_bar(CELL);
        let there: Vec<Triangle> = part.iter().map(|t| t.map(|[x, y, z]| [x + LOW, y + off[0], z + off[1]])).collect();
        assert_eq!(cut_into(&lines_of(&there, &bar), &bar.map().z, &stock, 0.01), None);
    }
}
