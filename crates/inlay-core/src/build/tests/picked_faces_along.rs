//! The file of a lathe profile on picked faces that goes along the bar, held against the part
//! and not against the heights it was planned by.
//!
//! - **By places** ([`Judged`]): the file is read back, and each of its cuts is held against
//!   places all over the part: how deep under one the mill's underside went while it was over
//!   it, and how near it came to each place of the picked faces. Both are said exactly.
//! - **By the round stock**, on cells of 0.1: the bar cut with the file, against the part's own
//!   lines round the axis, and how much a cut takes at once.

use std::collections::HashMap;

use super::lathe_roughed::{mill_of, moves_of, whole};
use super::picked_faces::{hexagon_with, pick};
use super::taken_at_once::straight_down;
use super::turning_tasks::{lathe, to, Far, Scene};
use super::*;
use crate::around::{cut_into, lines_of, run_meaning, Around, RoundMove};
use crate::axis::{module_of, BarShape, InFile};
use crate::lathe::faces::tests::shapes::{along, hexagon, hollowed, slotted, tapered_hexagon, way, Part as Shape3};
use crate::lathe::faces::{Faces, Moves, STAYS};
use crate::lathe::tests::shapes::about_the_axis;
use crate::model::Triangle;
use crate::timeline::{timeline_given, Cache};
use crate::toolpath::Move;
use crate::views::Shape;

/// Where the part's low end is along the bar.
pub(super) const LOW: f64 = 30.0;
/// How far under a place the mill may go by what the numbers are rounded by, mm: a place
/// across the bar is said to the thousandth, and so is the angle.
pub(super) const UNDER: f64 = 0.0011;

/// The part in a bar of `shape`, `thick` across, with the step "x" on the faces `picked`.
pub(super) fn scene(part: &Shape3, picked: &[[usize; 2]], shape: BarShape, thick: f64, change: impl Fn(&mut Lathe)) -> Scene {
    let picked = picked.iter().map(|[band, side]| pick(&part.triangles, part.faces[*band][*side].clone())).collect();
    let faces = Faces { moves: Moves::Along, picked };
    let step = lathe("x", |task| {
        task.faces = Some(faces.clone());
        change(task);
    });
    let mut scene = Scene::bar_of(shape, Far::Tailstock, [100.0, thick]).with(&part.triangles, LOW, [0.0; 2]);
    scene.p.tools.extend([mill_of("wide", 6.0), mill_of("narrow", 2.0)]);
    scene.steps(vec![step])
}

/// Places on triangles no further apart than `by`, a hair off their edges.
pub(super) fn all_over(triangles: &[Triangle], by: f64) -> Vec<[f64; 3]> {
    let mut out = Vec::new();
    for t in triangles {
        let long = |a: usize, b: usize| (0..3).map(|k| (t[a][k] - t[b][k]).powi(2)).sum::<f64>().sqrt();
        // Row by row along its longest side, up to the corner across from it.
        let k = (0..3).max_by(|a, b| long(*a, (a + 1) % 3).total_cmp(&long(*b, (b + 1) % 3))).unwrap();
        let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
        let side = long(k, (k + 1) % 3);
        let half = (side + long((k + 1) % 3, (k + 2) % 3) + long((k + 2) % 3, k)) / 2.0;
        let wide = 2.0 * (half * (half - side) * (half - long((k + 1) % 3, (k + 2) % 3)) * (half - long((k + 2) % 3, k))).max(0.0).sqrt() / side;
        let rows = (wide / by).ceil().max(1.0) as usize;
        for i in 0..=rows {
            let v = i as f64 / rows as f64;
            let n = (side * (1.0 - v) / by).ceil().max(1.0) as usize;
            for j in 0..=n {
                let u = (1.0 - v) * j as f64 / n as f64;
                out.push([0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * u + (c[k] - a[k]) * v));
            }
        }
    }
    out
}

/// What the file did to places of the part.
struct Judged {
    /// The furthest its cuts went under a place of the part.
    under: f64,
    /// The most that stays on a place of the picked faces.
    left: f64,
}

pub(super) fn in_the_bar(triangles: &[Triangle]) -> Vec<Triangle> {
    triangles.iter().map(|t| t.map(|[x, y, z]| [x + LOW, y, z])).collect()
}

/// How high the mill, `r` in radius, is over a place at the least while that is under it; the
/// place as it is with the bar turned.
pub(super) fn over(p: [f64; 3], m: &RoundMove, r: f64) -> Option<f64> {
    let (a, b) = if m.stroke.from[0] <= m.stroke.to[0] { (m.stroke.from, m.stroke.to) } else { (m.stroke.to, m.stroke.from) };
    let aside = (p[1] - a[1]).abs();
    if p[0] + r < a[0] || p[0] - r > b[0] || aside > r {
        return None;
    }
    let half = (r * r - aside * aside).sqrt();
    let (low, high) = (a[0].max(p[0] - half), b[0].min(p[0] + half));
    if low > high {
        return None;
    }
    let at = |x: f64| if b[0] > a[0] { a[2] + (b[2] - a[2]) * ((x - a[0]) / (b[0] - a[0])) } else { a[2].min(b[2]) };
    Some(at(low).min(at(high)) - p[2])
}

/// `beside`: how far beside the mill a place still counts as cut, at the foot of a wall.
fn judged(scene: &Scene, file: &Built, part: &Shape3, picked: &[[usize; 2]], beside: f64) -> Judged {
    let radius: HashMap<u32, f64> = file.program.tools.iter().map(|t| (t.number, t.tool.diameter / 2.0)).collect();
    let cuts: Vec<RoundMove> = moves_of(&scene.p, file, module_of(&scene.p).a_sign).into_iter().filter(|m| !m.rapid).collect();
    let sorted = |mut places: Vec<[f64; 3]>| {
        places.sort_by(|a, b| a[0].total_cmp(&b[0]));
        places
    };
    let all = sorted(all_over(&in_the_bar(&part.triangles), 0.7));
    let faces: Vec<Triangle> = picked.iter().flat_map(|[band, side]| part.triangles[part.faces[*band][*side].clone()].to_vec()).collect();
    let faces = sorted(all_over(&in_the_bar(&faces), 0.23));
    let (mut under, mut left) = (f64::NEG_INFINITY, vec![f64::INFINITY; faces.len()]);
    for still in cuts.chunk_by(|a, b| a.stroke.turned == b.stroke.turned) {
        let (sin, cos) = still[0].stroke.turned[0].to_radians().sin_cos();
        let turned = |places: &[[f64; 3]]| -> Vec<[f64; 3]> { places.iter().map(|p| [p[0], p[1] * cos - p[2] * sin, p[1] * sin + p[2] * cos]).collect() };
        let (all, faces) = (turned(&all), turned(&faces));
        for m in still {
            let r = radius[&m.tool];
            let [low, high] = [m.stroke.from[0].min(m.stroke.to[0]) - r - beside, m.stroke.from[0].max(m.stroke.to[0]) + r + beside];
            let near = |places: &[[f64; 3]]| places.partition_point(|p| p[0] < low)..places.partition_point(|p| p[0] <= high);
            all[near(&all)].iter().filter_map(|p| over(*p, m, r - UNDER)).for_each(|over| under = under.max(-over));
            let at = near(&faces);
            faces[at.clone()].iter().zip(&mut left[at]).for_each(|(p, left)| *left = left.min(over(*p, m, r + beside).unwrap_or(f64::INFINITY)));
        }
    }
    let left = left.into_iter().fold(f64::NEG_INFINITY, f64::max);
    Judged { under, left }
}

pub(super) fn uncut(scene: &Scene, cell: f64) -> Around {
    let thick = scene.p.base.thickness;
    let shape = match crate::views::Shape::of(&scene.p).unwrap() {
        Shape::Round { .. } => Shape::Round { diameter: thick },
        square => square,
    };
    Around::uncut(shape, 100.0, cell)
}

/// Holds the file against everything it is to be, `ridge` the most left on the faces, and
/// gives it with the bar as it leaves it.
fn hold(scene: &Scene, part: &Shape3, picked: &[[usize; 2]], ridge: f64) -> (Built, Around) {
    hold_beside(scene, part, picked, ridge, 0.003)
}

pub(super) fn hold_beside(scene: &Scene, part: &Shape3, picked: &[[usize; 2]], ridge: f64, beside: f64) -> (Built, Around) {
    let file = whole(scene, "x");
    // No cut turns the bar, and it turns only over the bar's own circle.
    assert!(!file.program.moves.iter().any(|m| matches!(m, Move::FeedTurn { .. })));
    assert!(!file.gcode.lines().any(|line| line.contains("G1") && line.contains('A') || line.contains("G93")), "{}", file.gcode);
    assert!(file.interpreted.segments.iter().all(|s| s.turns.is_none()));
    let zero = InFile::of(&scene.p).unwrap().unwrap().zero(crate::turn::lyings(&scene.p)[0].size_in(&scene.p));
    let mut stock = uncut(scene, 0.1);
    let mut height = f64::INFINITY;
    for m in &file.program.moves {
        match m {
            Move::Turn { a } => assert!(a.abs() <= 360.0 && height > stock.sweeps(), "{a} at {height}"),
            Move::ToolChange { .. } => height = f64::INFINITY,
            Move::Rapid { to } | Move::Feed { to, .. } => height = to[2] - zero[2],
            _ => {}
        }
    }
    let judged = judged(scene, &file, part, picked, beside);
    assert!(judged.under <= UNDER, "{} into the part", judged.under);
    assert!(judged.left <= ridge + 1e-6, "{} left on the faces", judged.left);

    // By the round stock, a cut at a time.
    let lines = lines_of(&in_the_bar(&part.triangles), &stock);
    let before = stock.map().z.clone();
    let tools: HashMap<u32, Tool> = file.program.tools.iter().map(|t| (t.number, t.tool.clone())).collect();
    let moves = moves_of(&scene.p, &file, module_of(&scene.p).a_sign);
    let ran = run_meaning(&mut stock.cutting(), &moves, &tools, module_of(&scene.p).turn_rate, None, None);
    assert_eq!(ran.problems, []);
    assert_eq!(cut_into(&lines, &before, &stock, 0.02), None);
    assert_eq!(file, whole(scene, "x"));
    (file, stock)
}

/// The most a cut takes off at once, up from the mill's underside, and the most one straight
/// down does, but for a sliver under its rim.
fn at_once(scene: &Scene, file: &Built) -> [f64; 2] {
    let tools: HashMap<u32, Tool> = file.program.tools.iter().map(|t| (t.number, t.tool.clone())).collect();
    let mut stock = uncut(scene, 0.2);
    let mut most = [0.0f64; 2];
    for m in moves_of(&scene.p, file, module_of(&scene.p).a_sign) {
        let before = stock.clone();
        run_meaning(&mut stock.cutting(), std::slice::from_ref(&m), &tools, 1800.0, None, None);
        if m.rapid {
            assert!(before == stock, "a rapid cuts");
            continue;
        }
        let down = m.stroke.from[..2] == m.stroke.to[..2];
        let map = stock.map();
        for row in 0..map.ny {
            let (side, up) = (stock.direction(row) - m.stroke.turned[0]).to_radians().sin_cos();
            if up < 0.6 {
                continue;
            }
            for column in 0..map.nx {
                // What just comes under the rim is not counted.
                let x = map.centre(column, 0)[0];
                let along = x - x.clamp(m.stroke.from[0].min(m.stroke.to[0]), m.stroke.from[0].max(m.stroke.to[0]));
                if along.hypot(stock.at(column, row) * side - m.stroke.to[1]) > 0.85 * tools[&m.tool].diameter / 2.0 {
                    continue;
                }
                let taken = (before.at(column, row) - stock.at(column, row)) * up;
                most[usize::from(down)] = most[usize::from(down)].max(taken);
            }
        }
    }
    most
}

/// How far from the axis the bar stands at the least within `by` degrees of a direction.
pub(super) fn least_about(stock: &Around, degrees: f64, by: f64) -> f64 {
    let map = stock.map();
    let rows = (0..map.ny).filter(|row| ((stock.direction(*row) - degrees + 540.0).rem_euclid(360.0) - 180.0).abs() <= by);
    rows.flat_map(|row| (0..map.nx).map(move |column| (column, row))).map(|(column, row)| stock.at(column, row)).fold(f64::INFINITY, f64::min)
}

/// The ridge of the row, and how far the flats of a rounding of 0.5 in steps of 10 degrees lie
/// inside the curve they stand for: the ridge is over the curve.
pub(super) const RIDGE: f64 = 0.02 + ROUND;
pub(super) const ROUND: f64 = 0.0019;

/// One flat of the hexagon: the bar is held still for all of it, the rest of the bar stands,
/// and no cut takes more than the row's depth, nor plunges into the bar.
#[test]
fn one_flat() {
    let part = tapered_hexagon().turned(17.3);
    let scene = scene(&part, &[[1, 0]], BarShape::Round, 14.0, |_| ());
    let (file, stock) = hold(&scene, &part, &[[1, 0]], 0.0015);
    assert_eq!(file.bar_turns, [0.0]);
    assert_eq!(least_about(&stock, 17.3 + 180.0, 110.0), 7.0);
    let row = &file.program.tools[0].tool.cutting[0];
    let [along, down] = at_once(&scene, &file);
    assert!(along <= row.stepdown + 0.06, "{along} at once, the row says {}", row.stepdown);
    assert!(down <= 0.08, "{down} straight down");
    assert_eq!(file.warnings, [""; 0]);
    assert_eq!(file.notes, [""; 0]);
}

/// A rounded corner turns the bar by its own 60 degrees.
#[test]
fn a_rounded_corner() {
    let part = tapered_hexagon();
    let scene = scene(&part, &[[1, 3]], BarShape::Round, 14.0, |_| ());
    let (file, _) = hold(&scene, &part, &[[1, 3]], RIDGE);
    assert!((file.bar_turns[0] - 60.0).abs() < 0.1 && file.bar_turns.len() == 1, "{:?}", file.bar_turns);
}

/// Two flats with the corner between them, at any angle and with the axis counting the other
/// way.
#[test]
fn two_flats_and_the_corner_between() {
    let part = tapered_hexagon().turned(-28.6);
    let picked = [[1, 2], [1, 3], [1, 4]];
    let mut scene = scene(&part, &picked, BarShape::Round, 14.0, |_| ());
    scene.p.machine.axis.as_mut().unwrap().a_sign = Some(-1);
    scene.p.steps.insert(0, to("t", 41.0));
    let file = whole(&scene, "x");
    let judged = judged(&scene, &file, &part, &picked, 0.003);
    assert!(judged.under <= UNDER && judged.left <= RIDGE, "{} {}", judged.under, judged.left);
    assert!((file.bar_turns[0] - 60.0).abs() < 0.1 && file.bar_turns.len() == 1, "{:?}", file.bar_turns);
}

/// Two places that do not touch: each is turned over by itself.
#[test]
fn two_groups_that_do_not_touch() {
    let part = tapered_hexagon().turned(5.0);
    let picked = [[1, 1], [1, 6]];
    let scene = scene(&part, &picked, BarShape::Round, 14.0, |_| ());
    let (file, stock) = hold(&scene, &part, &picked, RIDGE);
    assert_eq!(file.bar_turns.len(), 2, "{:?}", file.bar_turns);
    assert!((file.bar_turns[0] - 60.0).abs() < 0.1 && file.bar_turns[1] == 0.0, "{:?}", file.bar_turns);
    assert_eq!(least_about(&stock, 5.0 + 290.0, 25.0), 7.0);
}

/// All round the hexagon and its taper, at a fine ridge.
#[test]
fn all_of_the_tapered_hexagon() {
    let part = tapered_hexagon();
    let picked: Vec<[usize; 2]> = (0..2).flat_map(|band| (0..12).map(move |side| [band, side])).collect();
    let mut scene = hexagon_with(&picked, |task| task.ridge = 0.005);
    scene.p.tools.push(mill_of("narrow", 2.0));
    let (file, _) = hold(&scene, &part, &picked, 0.005 + ROUND);
    assert_eq!(file.bar_turns, [360.0]);
}

/// A face all round turns the bar all round, and one that is not by what it is round.
#[test]
fn a_round_face_all_round_and_one_that_is_not() {
    let round = |faces: Vec<usize>| {
        let count = faces.iter().sum::<usize>();
        ((0..count).map(|i| way(360.0 * i as f64 / count as f64).map(|v| v * 5.0)).collect::<Vec<_>>(), faces)
    };
    let turns = |faces: Vec<usize>| {
        let part = along(&[(0.0, round(faces.clone())), (8.0, round(faces))]).turned(4.0);
        whole(&scene(&part, &[[0, 0]], BarShape::Round, 14.0, |_| ()), "x").bar_turns
    };
    assert_eq!(turns(vec![36]), [360.0]);
    assert_eq!(turns(vec![72]), [360.0]);
    let most = turns(vec![30, 6]);
    assert!(most.len() == 1 && (most[0] - 300.0).abs() < 1.0, "{most:?}");
}

/// The taper alone, that leans along the bar.
#[test]
fn a_taper() {
    let part = tapered_hexagon().turned(140.2);
    let picked = [[0, 4], [0, 5]];
    let scene = scene(&part, &picked, BarShape::Round, 14.0, |_| ());
    let (file, _) = hold(&scene, &part, &picked, RIDGE);
    let along = at_once(&scene, &file)[0];
    assert!(along <= file.program.tools[0].tool.cutting[0].stepdown + 0.06, "{along}");
    // Asked of the finer lines: the round stock takes what is left of one cut through its middle
    // for all of it.
    let down = straight_down(&scene, &file, [25.0, 65.0], 0.05);
    assert!(down.by <= 0.1, "{down:?}");
}

/// A flat 9 wide under a mill of 3.175.
#[test]
fn a_face_wider_than_the_mill() {
    let part = along(&[(0.0, hexagon(8.0, 0.4, 4)), (12.0, hexagon(8.0, 0.4, 4))]).turned(11.0);
    let scene = scene(&part, &[[0, 0]], BarShape::Round, 22.0, |_| ());
    let (file, _) = hold(&scene, &part, &[[0, 0]], 0.0015);
    assert_eq!(file.bar_turns, [0.0]);
}

/// The faces of a slot 4 wide beside one another, a mill of 6 before one of 3.175: the wide one
/// cuts the top beside the slot, and the narrow one its floor and no more.
#[test]
fn two_mills_each_what_the_one_before_left() {
    let part = slotted().turned(101.3);
    // The floor and the two tops beside it: faces 0, 2 and 4.
    let picked = [[0, 0], [0, 2], [0, 4]];
    let both = |mills: &[&str]| scene(&part, &picked, BarShape::Round, 14.0, |task| task.clearing_tool_ids = mills.iter().map(|id| id.to_string()).collect());
    let two = both(&["wide", "t-endmill"]);
    let (file, _) = hold(&two, &part, &picked, RIDGE);
    assert_eq!(file.program.tools.len(), 2);
    // Where the narrow one goes across the bar: over the slot alone.
    let narrow = file.program.tools[1].number;
    let zero = InFile::of(&two.p).unwrap().unwrap().zero(crate::turn::lyings(&two.p)[0].size_in(&two.p));
    let cuts = file.interpreted.segments.iter().filter(|s| s.tool == narrow && !s.rapid);
    assert!(cuts.map(|s| (s.to[1] - zero[1]).abs()).fold(0.0, f64::max) <= 0.42);
    // With one that finds nothing after it.
    let (file, _) = hold(&both(&["t-endmill", "narrow"]), &part, &picked, RIDGE);
    assert_eq!(file.program.tools.len(), 1);
    assert_eq!(file.notes, ["\"flat 2\" finds nothing left to cut."]);
}

/// A flat with a boss on it that is not picked: the mill comes to the foot of the boss and not
/// into it, and what stands over the boss stays.
#[test]
fn a_flat_beside_a_boss() {
    let (thin, thick) = (hexagon(4.0, 0.5, 4), hexagon(5.5, 0.5, 4));
    let part = along(&[(0.0, thin.clone()), (12.0, thin.clone()), (12.0, thick.clone()), (18.0, thick), (18.0, thin.clone()), (28.0, thin)]).turned(33.0);
    let picked = [[0, 0], [4, 0]];
    let scene = scene(&part, &picked, BarShape::Round, 14.0, |_| ());
    // A round mill leaves a little between two lines at the foot of a wall, no more than counts
    // as reached.
    let (file, stock) = hold_beside(&scene, &part, &picked, 0.0015, STAYS);
    assert_eq!(file.warnings, [""; 0]);
    let map = stock.map();
    let over: Vec<f64> = (0..map.nx).filter(|column| (42.05..47.95).contains(&map.centre(*column, 0)[0])).flat_map(|column| (0..map.ny).map(move |row| (column, row))).map(|(column, row)| stock.at(column, row)).collect();
    assert!(over.iter().all(|r| *r == 7.0));
}

/// Faces on both sides of the direction the angles are counted from.
#[test]
fn a_range_across_the_start_of_the_turn() {
    let part = tapered_hexagon();
    let picked = [[1, 11], [1, 0], [1, 1]];
    let scene = scene(&part, &picked, BarShape::Round, 14.0, |_| ());
    let (file, _) = hold(&scene, &part, &picked, RIDGE);
    assert!((file.bar_turns[0] - 120.0).abs() < 0.2 && file.bar_turns.len() == 1, "{:?}", file.bar_turns);
}

/// In square stock, whose corners stand further out than its sides.
#[test]
fn square_stock() {
    let part = tapered_hexagon().turned(17.3);
    let picked = [[1, 0], [1, 1]];
    let scene = scene(&part, &picked, BarShape::Rectangular, 14.0, |_| ());
    let (file, _) = hold(&scene, &part, &picked, RIDGE);
    let [along, down] = at_once(&scene, &file);
    assert!(along <= file.program.tools[0].tool.cutting[0].stepdown + 0.06 && down <= 0.1, "{along} {down}");
}

/// A bar no thicker than the part has nothing over its faces.
#[test]
fn a_bar_with_nothing_over_the_faces() {
    let part = Shape3 { triangles: about_the_axis(&slotted().triangles, 0.0), ..slotted() };
    let scene = scene(&part, &[[0, 6]], BarShape::Rectangular, 8.0, |_| ());
    // The part is wider than the bar, but not over that face.
    assert!(scene.why("x")[0].contains("out of the bar") || scene.why("x")[0].contains("nothing to cut"), "{:?}", scene.why("x"));
}

/// The list `scene` is as the page runs it, with the part's own lines at hand.
pub(super) fn listed(scene: &Scene) -> crate::timeline::Timeline {
    let p = &scene.p;
    let placed = p.design.as_ref().unwrap().models[0].clone();
    let own: Vec<Triangle> = scene.parts.of(&placed).unwrap().triangles().to_vec();
    let mut maps = crate::timeline::tests::maps_of(p, &[(1, own.clone())]);
    crate::between::edge_maps::give(&mut maps, p, &own, &placed);
    crate::between::round_maps::give_round(&mut maps, p, &own, &placed);
    timeline_given(p, &mut Cache::default(), Some(&maps), &scene.parts).unwrap()
}

/// Through the list, joined with a pocket after it: the stock is cut round the bar, nothing is
/// wrong, nothing is cut of the part, and the joined file says what the step's does.
#[test]
fn through_the_list_nothing_is_wrong() {
    let part = tapered_hexagon().turned(17.3);
    let picked = [[1, 0], [1, 1], [1, 6]];
    let mut scene = scene(&part, &picked, BarShape::Round, 14.0, |_| ());
    scene.p.steps.push(to("t", 90.0));
    let t = listed(&scene);
    let went = &t.steps[0];
    assert!(went.errors.is_empty() && went.problems.is_empty(), "{:?} {:?}", went.errors, went.problems);
    assert_eq!(went.warnings, [""; 0]);
    assert_eq!(went.against[0].round.cut_round, None);
    assert!(!went.against[0].round.not_checked_round);
    assert!(t.files.iter().all(|file| file.complete && file.errors.is_empty()), "{:?}", t.files[0].errors);
    let built = t.files[0].built.as_ref().unwrap();
    assert_eq!(built.bar_turns, whole(&scene, "x").bar_turns);
    // What stands on the part after it is seen round, and what a flat view holds of it is cut
    // too: the bar is drawn as it was turned.
    assert!(t.snapshots.last().unwrap().round.is_some());
}

/// The same moves a millimetre too low cut into the part, and the list says so: that it says
/// nothing above is no silence.
#[test]
fn a_cut_into_the_part_is_said() {
    let part = tapered_hexagon().turned(17.3);
    let picked = [[1, 0], [1, 1]];
    let scene = scene(&part, &picked, BarShape::Round, 14.0, |_| ());
    let file = whole(&scene, "x");
    let mut stock = uncut(&scene, 0.1);
    let lines = lines_of(&in_the_bar(&part.triangles), &stock);
    let before = stock.map().z.clone();
    let mut moves = moves_of(&scene.p, &file, 1);
    moves.iter_mut().filter(|m| !m.rapid).for_each(|m| (m.stroke.from[2], m.stroke.to[2]) = (m.stroke.from[2] - 1.0, m.stroke.to[2] - 1.0));
    let tools: HashMap<u32, Tool> = file.program.tools.iter().map(|t| (t.number, t.tool.clone())).collect();
    run_meaning(&mut stock.cutting(), &moves, &tools, 1800.0, None, None);
    let cut = cut_into(&lines, &before, &stock, 0.05).unwrap();
    assert!((0.95..1.15).contains(&cut.most), "{cut:?}");
}

/// A part that stands past the faces' end, nearer than the mill goes past it: the mill stops
/// short of it, and it is not cut.
#[test]
fn a_part_beside_the_faces_is_not_cut() {
    let part = tapered_hexagon();
    let picked = [[1, 0], [1, 1]];
    let own = scene(&part, &picked, BarShape::Round, 14.0, |_| ());
    let beside = own.with(&crate::lathe::tests::shapes::turned(&[[0.0, 6.0], [10.0, 6.0]], 48), 61.7, [0.0; 2]);
    let (_, stock) = hold(&beside, &part, &picked, RIDGE);
    let map = stock.map();
    let past = (0..map.nx).filter(|column| map.centre(*column, 0)[0] > 61.75).flat_map(|column| (0..map.ny).map(move |row| (column, row)));
    assert!(past.map(|(column, row)| stock.at(column, row)).all(|r| r == 7.0));
}

/// Of two steps one after the other the second finds the bar as it was put in: what a step
/// above took it cuts again, in air, and no more.
#[test]
fn joined_with_another_each_keeps_its_own_angles() {
    let part = tapered_hexagon();
    let mut scene = scene(&part, &[[1, 0]], BarShape::Round, 14.0, |_| ());
    let mut second = scene.p.steps[0].clone();
    (second.id, second.name) = ("y".into(), "y".into());
    let Task::Lathe(task) = &mut second.task else { unreachable!() };
    task.faces.as_mut().unwrap().picked = vec![pick(&part.triangles, part.faces[1][5].clone())];
    scene.p.steps.push(second);
    let t = listed(&scene);
    assert!(t.steps.iter().all(|went| went.errors.is_empty() && went.problems.is_empty() && went.warnings.is_empty()), "{:?}", t.steps.iter().map(|went| (&went.errors, &went.problems, &went.warnings)).collect::<Vec<_>>());
    assert_eq!(t.files.len(), 1);
    let built = t.files[0].built.as_ref().unwrap();
    assert_eq!(built.bar_turns.len(), 2);
    assert!(built.gcode.lines().filter(|line| line.contains('A') && line.starts_with('G')).all(|line| line.starts_with("G0")), "{}", built.gcode);
}

/// A hollow along the bar, whose sides the mill's rim cuts.
#[test]
fn a_hollow() {
    let part = hollowed(6.0, 4.0, 7.0, 48).turned(64.0);
    let scene = scene(&part, &[[0, 0]], BarShape::Round, 14.0, |_| ());
    let (file, _) = hold(&scene, &part, &[[0, 0]], 0.03);
    assert_eq!(file.warnings, [""; 0]);
}

/// With the ramp set to 0 the mill goes straight down, no more than the row's depth at once.
#[test]
fn straight_down_where_the_ramp_is_none() {
    let part = tapered_hexagon().turned(17.3);
    let mut scene = scene(&part, &[[1, 0]], BarShape::Round, 14.0, |_| ());
    scene.p.setup.ramp_angle = 0.0;
    let (file, _) = hold(&scene, &part, &[[1, 0]], 0.0015);
    let most = at_once(&scene, &file)[1];
    assert!(most > 0.3 && most <= file.program.tools[0].tool.cutting[0].stepdown + 0.06, "{most}");
}

/// A slot no wider than the mill and a hair: the roughing does not come into it, and the finish
/// goes down it depth by depth.
#[test]
fn a_slot_as_wide_as_the_mill_is_cut_depth_by_depth() {
    let part = slotted().turned(-20.0);
    let mut scene = scene(&part, &[[0, 2]], BarShape::Round, 14.0, |task| task.clearing_tool_ids = vec!["just".into()]);
    scene.p.tools.push(mill_of("just", 3.98));
    // Its sides are 0.02 off the mill between them.
    let (file, _) = hold_beside(&scene, &part, &[[0, 2]], 0.0015, 0.0205);
    let [along, down] = at_once(&scene, &file);
    assert!(along <= file.program.tools[0].tool.cutting[0].stepdown + 0.06 && down <= 0.1, "{along} {down}");
    assert_eq!(file.warnings, [""; 0]);
}
