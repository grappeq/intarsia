//! The file of a lathe profile on picked faces that goes round the bar, held against the part
//! and not against the heights it was planned by, as `picked_faces_along` holds one that goes
//! along it: by places all over the part, and by the round stock.

use std::collections::HashMap;

use super::lathe_roughed::{moves_of, whole};
use super::picked_faces::faces_of;
use super::picked_faces_along::{all_over, in_the_bar, least_about, listed, over, scene as along_the_bar, uncut, RIDGE, ROUND, UNDER};
use super::turning_tasks::{to, Scene};
use super::*;
use crate::around::{cut_into, lines_of, run_meaning, Around, RoundMove, Stroke};
use crate::axis::{module_of, turned_otherwise, BarShape, InFile};
use crate::lathe::faces::tests::shapes::{along, hexagon, hollowed, slotted, tapered_hexagon, way, Part as Shape3, Section};
use crate::lathe::faces::{Moves, STAYS};
use crate::lathe::tests::shapes::Chance;
use crate::model::Triangle;
use crate::toolpath::Move;

/// A round section of `radius` in so many sides, a face all round.
pub(super) fn round(radius: f64, sides: usize) -> Section {
    ((0..sides).map(|i| way(360.0 * i as f64 / sides as f64).map(|v| v * radius)).collect(), vec![sides])
}

pub(super) fn scene(part: &Shape3, picked: &[[usize; 2]], shape: BarShape, thick: f64, change: impl Fn(&mut Lathe)) -> Scene {
    let mut scene = along_the_bar(part, picked, shape, thick, change);
    faces_of(&mut scene).moves = Moves::Round;
    scene
}

fn triangles_of(part: &Shape3, picked: &[[usize; 2]]) -> Vec<Triangle> {
    in_the_bar(&picked.iter().flat_map(|[band, side]| part.triangles[part.faces[*band][*side].clone()].to_vec()).collect::<Vec<_>>())
}

pub(super) fn tools_of(file: &Built) -> HashMap<u32, Tool> {
    file.program.tools.iter().map(|t| (t.number, t.tool.clone())).collect()
}

pub(super) fn cuts_of(scene: &Scene, file: &Built) -> Vec<RoundMove> {
    moves_of(&scene.p, file, module_of(&scene.p).a_sign).into_iter().filter(|m| !m.rapid).collect()
}

pub(super) fn turns(m: &RoundMove) -> bool {
    m.stroke.turned[0] != m.stroke.turned[1]
}

/// The furthest the `cuts` go under a place of `all`, and the most they leave of one of `faces`:
/// a move that turns the bar or goes across it asked every tenth of a degree of it.
fn judged(cuts: &[RoundMove], tools: &HashMap<u32, Tool>, all: &[Triangle], faces: &[Triangle], beside: f64) -> [f64; 2] {
    let sorted = |triangles: &[Triangle], by: f64| {
        let mut places = all_over(triangles, by);
        places.sort_by(|a, b| a[0].total_cmp(&b[0]));
        places
    };
    let (all, faces) = (sorted(all, 0.7), sorted(faces, 0.31));
    let (mut under, mut left) = (f64::NEG_INFINITY, vec![f64::INFINITY; faces.len()]);
    for m in cuts {
        let r = tools[&m.tool].diameter / 2.0;
        let Stroke { from, to, turned } = m.stroke;
        let [low, high] = [from[0].min(to[0]) - r - beside, from[0].max(to[0]) + r + beside];
        let near = |places: &[[f64; 3]]| places.partition_point(|p| p[0] < low)..places.partition_point(|p| p[0] <= high);
        let (all, at) = (&all[near(&all)], near(&faces));
        let of = |p: &[f64; 3], (sin, cos): (f64, f64)| [p[0], p[1] * cos - p[2] * sin, p[1] * sin + p[2] * cos];
        if !turns(m) && from[1] == to[1] {
            let still = turned[0].to_radians().sin_cos();
            all.iter().filter_map(|p| over(of(p, still), m, r - UNDER)).for_each(|over| under = under.max(-over));
            faces[at.clone()].iter().zip(&mut left[at]).for_each(|(p, left)| *left = left.min(over(of(p, still), m, r + beside).map_or(f64::INFINITY, |over| over.max(0.0))));
            continue;
        }
        let count = ((turned[1] - turned[0]).abs() / 0.1).max((to[1] - from[1]).abs() / 0.05).ceil().max(1.0) as usize;
        for i in 0..=count {
            let t = i as f64 / count as f64;
            let part = |a: f64, b: f64| a + (b - a) * t;
            let [x, y, z] = [0, 1, 2].map(|k| part(from[k], to[k]));
            let now = part(turned[0], turned[1]).to_radians().sin_cos();
            let is = |p: [f64; 3], r: f64| ((p[0] - x).hypot(p[1] - y) <= r).then_some(z - p[2]);
            all.iter().filter_map(|p| is(of(p, now), r - UNDER)).for_each(|over| under = under.max(-over));
            faces[at.clone()].iter().zip(&mut left[at.clone()]).for_each(|(p, left)| *left = left.min(is(of(p, now), r + beside).map_or(f64::INFINITY, |over| over.max(0.0))));
        }
    }
    [under, left.into_iter().fold(f64::NEG_INFINITY, f64::max)]
}

/// Holds the file against everything it is to be, `ridge` the most left on the faces, and
/// gives it with the bar as it leaves it. The flat ones of the faces are `flat`.
pub(super) fn hold(scene: &Scene, part: &Shape3, picked: &[[usize; 2]], flat: &[[usize; 2]], ridge: f64) -> (Built, Around) {
    hold_beside(scene, part, picked, flat, ridge, 0.003)
}

pub(super) fn hold_beside(scene: &Scene, part: &Shape3, picked: &[[usize; 2]], flat: &[[usize; 2]], ridge: f64, beside: f64) -> (Built, Around) {
    let file = whole(scene, "x");
    let index = scene.p.steps.iter().position(|step| step.id == "x").unwrap();
    let zero = InFile::of(&scene.p).unwrap().unwrap().zero(crate::turn::lyings(&scene.p)[index].size_in(&scene.p));
    let mut stock = uncut(scene, 0.1);
    // With no cut the bar turns, and the mill goes fast, only over the bar's own circle.
    let mut height = f64::INFINITY;
    for m in &file.program.moves {
        match m {
            Move::Turn { a } => assert!(a.abs() <= 360.0 && height > stock.sweeps(), "{a} at {height}"),
            Move::ToolChange { .. } => height = f64::INFINITY,
            Move::Rapid { to } => {
                assert!(to[2] - zero[2] > stock.sweeps());
                height = to[2] - zero[2];
            }
            Move::Feed { to, .. } => height = to[2] - zero[2],
            Move::FeedTurn { to, a, .. } => {
                assert!(a.abs() <= 360.0);
                height = to[2] - zero[2];
            }
            _ => {}
        }
    }
    let (cuts, tools) = (cuts_of(scene, &file), tools_of(&file));
    let all = in_the_bar(&part.triangles);
    let [under, left] = judged(&cuts, &tools, &all, &triangles_of(part, picked), beside);
    assert!(under <= UNDER, "{under} into the part");
    assert!(left <= ridge + 1e-6, "{left} left on the faces");
    // The flat ones by the cuts that do not turn the bar alone.
    if !flat.is_empty() {
        let still: Vec<RoundMove> = cuts.iter().filter(|m| !turns(m)).cloned().collect();
        let left = judged(&still, &tools, &[], &triangles_of(part, flat), beside)[1];
        assert!(left <= ridge + 1e-6, "{left} left on the flat ones with the bar still");
    }
    // It turns no wider than it says, over each group.
    let mut at: Vec<f64> = cuts.iter().flat_map(|m| m.stroke.turned).collect();
    at.sort_by(f64::total_cmp);
    let widest = at[at.len() - 1] - at[0];
    if file.bar_turns.len() == 1 {
        assert!((widest - file.bar_turns[0]).abs() < 0.006, "{widest} {:?}", file.bar_turns);
    }

    // By the round stock.
    let lines = lines_of(&all, &stock);
    let before = stock.map().z.clone();
    let moves = moves_of(&scene.p, &file, module_of(&scene.p).a_sign);
    let ran = run_meaning(&mut stock.cutting(), &moves, &tools, module_of(&scene.p).turn_rate, None, None);
    assert_eq!(ran.problems, []);
    assert_eq!(cut_into(&lines, &before, &stock, 0.02), None);
    assert!(moves.iter().all(|m| m.asks() <= module_of(&scene.p).turn_rate * 1.001));
    assert_eq!(file, whole(scene, "x"));
    (file, stock)
}

/// The most a cut takes off at once, up from the mill's underside, and the most one straight
/// down does, but for a sliver under its rim.
pub(super) fn at_once(scene: &Scene, file: &Built) -> [f64; 2] {
    let tools = tools_of(file);
    let mut stock = uncut(scene, 0.2);
    let mut most = [0.0f64; 2];
    for m in moves_of(&scene.p, file, module_of(&scene.p).a_sign) {
        let before = stock.clone();
        run_meaning(&mut stock.cutting(), std::slice::from_ref(&m), &tools, 1800.0, None, None);
        if m.rapid {
            assert!(before == stock, "a rapid cuts");
            continue;
        }
        let Stroke { from, to, turned } = m.stroke;
        let down = from[..2] == to[..2] && !turns(&m);
        let r = tools[&m.tool].diameter / 2.0;
        let map = stock.map();
        let columns: Vec<usize> = (0..map.nx).filter(|column| (map.centre(*column, 0)[0] - (from[0] + to[0]) / 2.0).abs() < r + (from[0] - to[0]).abs()).collect();
        for t in [0.0, 0.5, 1.0] {
            let part = |a: f64, b: f64| a + (b - a) * t;
            let [x, y, _] = [0, 1, 2].map(|k| part(from[k], to[k]));
            for row in 0..map.ny {
                let (side, up) = (stock.direction(row) - part(turned[0], turned[1])).to_radians().sin_cos();
                if up < 0.6 {
                    continue;
                }
                for &column in &columns {
                    // What just comes under the rim is not counted.
                    if (map.centre(column, 0)[0] - x).hypot(stock.at(column, row) * side - y) > 0.85 * r {
                        continue;
                    }
                    let taken = (before.at(column, row) - stock.at(column, row)) * up;
                    most[usize::from(down)] = most[usize::from(down)].max(taken);
                }
            }
        }
    }
    most
}

/// A rounded corner turns the bar by its own 60 degrees, no pass takes more than the row's
/// depth, and none plunges into the bar.
#[test]
fn a_rounded_corner() {
    let part = tapered_hexagon().turned(17.3);
    let scene = scene(&part, &[[1, 3]], BarShape::Round, 14.0, |_| ());
    let (file, stock) = hold(&scene, &part, &[[1, 3]], &[], RIDGE);
    assert!((file.bar_turns[0] - 60.0).abs() < 0.1 && file.bar_turns.len() == 1, "{:?}", file.bar_turns);
    assert_eq!(least_about(&stock, 17.3 + 90.0 + 180.0, 90.0), 7.0);
    assert!(file.program.moves.iter().any(|m| matches!(m, Move::FeedTurn { .. })));
    let [along, down] = at_once(&scene, &file);
    assert!(along <= file.program.tools[0].tool.cutting[0].stepdown + 0.06, "{along} at once");
    assert!(down <= 0.1, "{down} straight down");
    assert_eq!((&file.warnings[..], &file.notes[..]), (&[][..], &[][..]));
}

/// A flat alone is cut as along the bar, to the byte.
#[test]
fn a_flat_alone_has_no_a_in_a_cut() {
    let part = tapered_hexagon().turned(17.3);
    let round = whole(&scene(&part, &[[1, 0]], BarShape::Round, 14.0, |_| ()), "x");
    let along = whole(&along_the_bar(&part, &[[1, 0]], BarShape::Round, 14.0, |_| ()), "x");
    assert_eq!(round.gcode, along.gcode);
    assert!(!round.gcode.contains("G93"));
}

/// A flat with the corners beside it, at any angle and with the axis counting the other way.
#[test]
fn a_flat_with_the_corners_beside_it() {
    let part = tapered_hexagon().turned(-28.6);
    let picked = [[1, 3], [1, 4], [1, 5]];
    let mut scene = scene(&part, &picked, BarShape::Round, 14.0, |_| ());
    scene.p.machine.axis.as_mut().unwrap().a_sign = Some(-1);
    let (file, _) = hold(&scene, &part, &picked, &[[1, 4]], RIDGE);
    assert!((file.bar_turns[0] - 120.0).abs() < 0.1 && file.bar_turns.len() == 1, "{:?}", file.bar_turns);
    assert_eq!(file.notes, [""; 0]);
}

/// All of the tapered hexagon.
#[test]
fn all_of_the_tapered_hexagon() {
    let part = tapered_hexagon();
    let picked: Vec<[usize; 2]> = (0..2).flat_map(|band| (0..12).map(move |side| [band, side])).collect();
    let flat: Vec<[usize; 2]> = picked.iter().filter(|[_, side]| side % 2 == 0).copied().collect();
    let scene = scene(&part, &picked, BarShape::Round, 14.0, |_| ());
    let (file, _) = hold(&scene, &part, &picked, &flat, RIDGE);
    assert!(file.bar_turns.len() == 1 && file.bar_turns[0] <= 360.0, "{:?}", file.bar_turns);
    assert_eq!(file.notes, [""; 0]);
}

/// The taper's corner alone at a fine ridge.
#[test]
fn a_leaning_corner_at_a_fine_ridge() {
    let part = tapered_hexagon().turned(140.2);
    let scene = scene(&part, &[[0, 5]], BarShape::Round, 14.0, |task| task.ridge = 0.005);
    hold(&scene, &part, &[[0, 5]], &[], 0.005 + ROUND);
}

/// Round, with a collar at one end of it: the mill comes to the foot of that and not into it.
#[test]
fn a_round_face_with_a_wall_beside_it() {
    let part = along(&[(0.0, round(4.0, 48)), (14.0, round(4.0, 48)), (14.0, round(6.0, 48)), (20.0, round(6.0, 48))]).turned(33.0);
    let scene = scene(&part, &[[0, 0]], BarShape::Round, 14.0, |_| ());
    let (file, stock) = hold(&scene, &part, &[[0, 0]], &[], RIDGE + 0.007);
    assert!((file.bar_turns[0] - 360.0).abs() < 0.01, "{:?}", file.bar_turns);
    assert_eq!((&file.warnings[..], &file.notes[..]), (&[][..], &[][..]));
    let map = stock.map();
    let over = (0..map.nx).filter(|column| (44.05..60.0).contains(&map.centre(*column, 0)[0])).flat_map(|column| (0..map.ny).map(move |row| (column, row)));
    assert!(over.map(|(column, row)| stock.at(column, row)).all(|r| r == 7.0));
}

/// Round but for a boss that stands up from its side: what is beside that is cut along the bar.
#[test]
fn a_round_face_with_a_boss_beside_it() {
    let (sides, radius) = (60, 4.5);
    let mut corners: Vec<[f64; 2]> = (0..=sides).map(|i| way(30.0 + 300.0 * i as f64 / sides as f64).map(|v| v * radius)).collect();
    let half = radius * 30f64.to_radians().sin();
    corners.extend([[-half, 6.0], [half, 6.0]]);
    let section = (corners, vec![sides, 1, 1, 1]);
    let part = along(&[(0.0, section.clone()), (15.0, section)]).turned(71.0);
    let scene = scene(&part, &[[0, 0]], BarShape::Round, 15.0, |_| ());
    // Beside the boss as much stays as counts as reached.
    let (file, _) = hold(&scene, &part, &[[0, 0]], &[], STAYS + 0.01);
    assert!(file.bar_turns.len() == 1 && file.bar_turns[0] < 301.0, "{:?}", file.bar_turns);
    assert_eq!(file.warnings, [""; 0]);
    assert_eq!(file.notes[0], "Where the mill does not come to all of a curved face as the bar turns, as in a hollow, it cuts along the bar.");
}

/// A corner on both sides of the direction the angles are counted from.
#[test]
fn a_range_across_the_start_of_the_turn() {
    let part = tapered_hexagon().turned(-31.0);
    let scene = scene(&part, &[[1, 1]], BarShape::Round, 14.0, |_| ());
    let (file, _) = hold(&scene, &part, &[[1, 1]], &[], RIDGE);
    assert!((file.bar_turns[0] - 60.0).abs() < 0.1, "{:?}", file.bar_turns);
}

/// Two corners that do not touch: each is swept by itself, and the bar between stands.
#[test]
fn two_groups_that_do_not_touch() {
    let part = tapered_hexagon().turned(5.0);
    let picked = [[1, 1], [1, 7]];
    let scene = scene(&part, &picked, BarShape::Round, 14.0, |_| ());
    let (file, stock) = hold(&scene, &part, &picked, &[], RIDGE);
    assert!(file.bar_turns.len() == 2 && file.bar_turns.iter().all(|turns| (turns - 60.0).abs() < 0.1), "{:?}", file.bar_turns);
    assert_eq!(least_about(&stock, 5.0 + 120.0, 25.0), 7.0);
    assert_eq!(least_about(&stock, 5.0 + 300.0, 25.0), 7.0);
    let cuts = cuts_of(&scene, &file);
    let within = |angle: f64| [-5.0, 175.0].iter().any(|from| (-0.01..=60.01).contains(&(angle - from).rem_euclid(360.0)) || (angle - from).rem_euclid(360.0) > 359.99);
    assert!(cuts.iter().flat_map(|m| m.stroke.turned).all(within));
}

/// A wide mill before a narrow one, in a round face between two walls that the wide one does not
/// fit between.
#[test]
fn two_mills_each_what_the_one_before_left() {
    let part = along(&[(0.0, round(4.0, 36)), (12.0, round(4.0, 36)), (12.0, round(6.0, 36)), (14.0, round(6.0, 36)), (14.0, round(4.5, 36)), (18.0, round(4.5, 36)), (18.0, round(6.0, 36)), (20.0, round(6.0, 36))]).turned(3.0);
    let picked = [[0, 0], [4, 0]];
    let both = |mills: &[&str]| scene(&part, &picked, BarShape::Round, 14.0, |task| task.clearing_tool_ids = mills.iter().map(|id| id.to_string()).collect());
    let two = both(&["wide", "t-endmill"]);
    let (file, _) = hold(&two, &part, &picked, &[], RIDGE + 0.012);
    assert_eq!(file.program.tools.len(), 2);
    let narrow = file.program.tools[1].number;
    // The narrow one goes into the groove alone.
    assert!(cuts_of(&two, &file).iter().filter(|m| m.tool == narrow).all(|m| m.stroke.to[0] > 44.0 && m.stroke.to[0] < 48.0));
    let (file, _) = hold(&both(&["t-endmill", "narrow"]), &part, &picked, &[], RIDGE + 0.012);
    assert_eq!(file.program.tools.len(), 1);
    assert_eq!(file.notes, ["\"flat 2\" finds nothing left to cut."]);
}

/// In square stock, whose corners stand further out than its sides.
#[test]
fn square_stock() {
    let part = tapered_hexagon().turned(17.3);
    let picked = [[1, 0], [1, 1]];
    let scene = scene(&part, &picked, BarShape::Rectangular, 14.0, |_| ());
    let (file, _) = hold(&scene, &part, &picked, &[[1, 0]], RIDGE);
    // Asked of the finer lines: the round stock takes what is left of one cut through its middle
    // for all of it.
    super::picked_faces_taken::holds_the_depth(&scene, &file, [25.0, 65.0]);
    let down = super::taken_at_once::straight_down(&scene, &file, [25.0, 65.0], 0.05);
    assert!(down.by <= 0.1, "{down:?}");
}

/// A hollow is cut along the bar, to the byte as with the mill moving so, and that is said.
#[test]
fn a_hollow_is_cut_along_the_bar() {
    let part = hollowed(6.0, 4.0, 7.0, 24).turned(64.0);
    let coarse = |task: &mut Lathe| task.ridge = 0.05;
    let round = whole(&scene(&part, &[[0, 0]], BarShape::Round, 14.0, coarse), "x");
    let along = whole(&along_the_bar(&part, &[[0, 0]], BarShape::Round, 14.0, coarse), "x");
    assert_eq!((&round.gcode, &round.bar_turns, &round.warnings), (&along.gcode, &along.bar_turns, &along.warnings));
    assert_eq!(round.notes.last().unwrap(), "Where the mill does not come to all of a curved face as the bar turns, as in a hollow, it cuts along the bar.");
}

/// The round side of a bar with a slot in it, beside the slot's edges.
#[test]
fn a_round_side_beside_a_hollow() {
    let part = hollowed(6.0, 4.0, 7.0, 48).turned(-15.0);
    let scene = scene(&part, &[[0, 1]], BarShape::Round, 14.0, |_| ());
    let (file, _) = hold(&scene, &part, &[[0, 1]], &[], RIDGE + 0.003);
    assert_eq!(file.warnings, [""; 0]);
}

/// Faces off the axis, by chance: a bar of many sides whose sections differ from end to end, so
/// that each leans and bends otherwise.
fn by_chance(seed: u64) {
    let mut chance = Chance(seed);
    let sides = 40;
    let (off, wide) = (way(chance.between(0.0, 360.0)).map(|v| v * chance.between(0.0, 1.2)), [chance.between(3.2, 4.6), chance.between(3.2, 4.6)]);
    let section = |by: f64| -> Section {
        let corners = (0..sides).map(|i| {
            let [y, z] = way(360.0 * i as f64 / sides as f64);
            [off[0] + y * (wide[0] - by), off[1] + z * (wide[1] - by)]
        });
        (corners.collect(), vec![9, 11, 20])
    };
    let lean = chance.between(0.0, 0.5);
    let part = along(&[(0.0, section(lean)), (chance.between(5.0, 9.0), section(0.0)), (16.0, section(0.0))]).turned(chance.between(0.0, 360.0));
    let picked = [[0, 0], [1, 0]];
    let scene = scene(&part, &picked, BarShape::Round, 14.0, |task| task.ridge = 0.03);
    // How far a flat of so many sides lies inside the curve.
    let (file, _) = hold(&scene, &part, &picked, &[], 0.03 + 4.6 * (1.0 - (180.0 / sides as f64).to_radians().cos()));
    assert_eq!(file.warnings, [""; 0]);
}

#[test]
fn by_chance_1() {
    by_chance(3);
}

#[test]
fn by_chance_2() {
    by_chance(17);
}

#[test]
fn by_chance_3() {
    by_chance(2026);
}

/// With the ramp set to 0 the mill goes straight down, no more than the row's depth at once.
#[test]
fn straight_down_where_the_ramp_is_none() {
    let part = tapered_hexagon().turned(17.3);
    let mut scene = scene(&part, &[[1, 1]], BarShape::Round, 14.0, |_| ());
    scene.p.setup.ramp_angle = 0.0;
    let (file, _) = hold(&scene, &part, &[[1, 1]], &[], RIDGE);
    let most = at_once(&scene, &file);
    assert!(most[1] > 0.3 && most.iter().all(|most| *most <= file.program.tools[0].tool.cutting[0].stepdown + 0.06), "{most:?}");
}

/// Through the list, joined with a pocket after it: nothing is wrong, nothing is cut of the
/// part, and the joined file says what the step's does.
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
    assert_eq!(t.files[0].built.as_ref().unwrap().bar_turns, whole(&scene, "x").bar_turns);
}

/// The file's angles are held against the step's own: one that is another, one too few and one
/// too many are each found, in a file that cuts with the bar still and with it turning.
#[test]
fn a_file_turned_otherwise_than_its_step_is_found() {
    let part = tapered_hexagon();
    let scene = scene(&part, &[[1, 0], [1, 1]], BarShape::Round, 14.0, |_| ());
    let file = whole(&scene, "x");
    let wrong = |read: &crate::gcode::Interpreted, segments: &[crate::gcode::Segment]| turned_otherwise(&scene.p, 0, &file, read, segments);
    let read = &file.interpreted;
    assert_eq!(wrong(read, &read.segments), None);
    assert_eq!(crate::axis::misturned_at(&scene.p, 0, &file.gcode, read, &read.segments), None);
    let mut other = read.segments.to_vec();
    other.iter_mut().filter_map(|s| s.turns.as_mut()).nth(20).unwrap()[1] += 0.01;
    assert!(wrong(read, &other).unwrap().contains("the step has it at A"));
    // A line along the flat at another angle.
    let mut other = read.clone();
    let still = other.turns.iter_mut().find(|turn| turn.a == 0.0).unwrap();
    still.a = 1.0;
    assert!(wrong(&other, &other.segments).unwrap().contains("A1.000, and the step has it at A0.000 there"));
    let cut = read.segments.iter().rposition(|s| s.turns.is_some()).unwrap();
    assert!(wrong(read, &read.segments[..cut]).unwrap().contains("has none after line"));
    let more = [&read.segments[..], &read.segments[cut - 1..=cut]].concat();
    assert!(wrong(read, &more).unwrap().contains("no such cut"));
}

/// The slot's floor and tops are flat, and are cut along the bar however the mill moves.
#[test]
fn flats_in_a_slot() {
    let part = slotted().turned(101.3);
    let picked = [[0, 0], [0, 2], [0, 4]];
    let scene = scene(&part, &picked, BarShape::Round, 14.0, |_| ());
    let (file, _) = hold(&scene, &part, &picked, &picked, RIDGE);
    assert!(!file.gcode.contains("G93"));
}

/// How long the build takes at the ridge picked faces start with, of the tapered hexagon and of
/// one 32 mm long, by how many of its faces are picked; run by hand, in a release build.
#[test]
#[ignore]
fn how_long_it_takes() {
    let long = hexagon(5.0, 1.5, 8);
    let long = along(&[(0.0, long.clone()), (32.0, long)]);
    let all = |bands: usize| (0..bands).flat_map(|band| (0..12).map(move |side| [band, side])).collect::<Vec<_>>();
    for (name, part, picked) in [("tapered", &tapered_hexagon(), all(2)), ("a flat", &long, vec![[0, 0]]), ("a corner", &long, vec![[0, 1]]), ("all", &long, all(1))] {
        for moves in [Moves::Along, Moves::Round] {
            let mut scene = scene(part, &picked, BarShape::Round, 14.0, |task| task.ridge = 0.005);
            faces_of(&mut scene).moves = moves;
            let began = std::time::Instant::now();
            let file = whole(&scene, "x");
            println!("{name}, {moves:?}: {:.2} s, {} lines, {:.1} minutes on the machine", began.elapsed().as_secs_f64(), file.gcode.lines().count(), file.stats.minutes);
        }
    }
}
