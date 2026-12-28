//! The foot of a wall beside a face that is swept round the bar, and what stands beside it: no
//! more stays there than counts as reached, or it is said, and nothing is said that does not.
//! Judged by the file read back, against all of the part.

use super::lathe_roughed::{mill_of, whole};
use super::picked_faces_along::{in_the_bar, uncut, RIDGE};
use super::picked_faces_feet::walled_where_a_cell_ends;
use super::picked_faces_round::{at_once, cuts_of, hold_beside, round, scene, tools_of, turns};
use super::turning_tasks::Scene;
use super::*;
use crate::around::{RoundMove, Stroke};
use crate::axis::BarShape;
use crate::lathe::faces::tests::shapes::{along, hexagon, stair, way, Part as Shape3, Section};
use crate::lathe::faces::{Moves, STAYS};
use crate::model::Triangle;

/// How far a place, as the bar first lies, is from the mill at the least on the way of a cut that
/// comes within 0.15 of it: asked every fortieth of a degree and every 0.02 mm.
fn stays(p: [f64; 3], m: &RoundMove, r: f64) -> f64 {
    let Stroke { from, to, turned } = m.stroke;
    let near = |at: [f64; 3], [x, y, z]: [f64; 3]| {
        let aside = ((at[0] - x).hypot(at[1] - y) - r).max(0.0);
        if aside > 0.15 { f64::INFINITY } else { aside.hypot((z - at[2]).max(0.0)) }
    };
    let of = |angle: f64| {
        let (sin, cos) = angle.to_radians().sin_cos();
        [p[0], p[1] * cos - p[2] * sin, p[1] * sin + p[2] * cos]
    };
    if !turns(m) && from[1] == to[1] {
        // The least far along it, straight from where the place comes under the rim on.
        let at = of(turned[0]);
        let aside = (at[1] - from[1]).abs();
        let half = (r * r - aside * aside).max(0.0).sqrt();
        let share = |x: f64| if to[0] == from[0] { 0.0 } else { ((x - from[0]) / (to[0] - from[0])).clamp(0.0, 1.0) };
        let there = |t: f64| near(at, [0, 1, 2].map(|k| from[k] + (to[k] - from[k]) * t));
        return [at[0], at[0] - half, at[0] + half].into_iter().map(share).chain([0.0, 1.0]).map(there).fold(f64::INFINITY, f64::min);
    }
    let count = ((turned[1] - turned[0]).abs() / 0.025).max((to[1] - from[1]).abs() / 0.02).max((to[0] - from[0]).abs() / 0.02).ceil().max(1.0) as usize;
    (0..=count).map(|i| i as f64 / count as f64).map(|t| near(of(turned[0] + (turned[1] - turned[0]) * t), [0, 1, 2].map(|k| from[k] + (to[k] - from[k]) * t))).fold(f64::INFINITY, f64::min)
}

/// The most that stays at the rims of the faces `picked`, asked every 0.03.
fn tips(scene: &Scene, file: &Built, part: &Shape3, picked: &[[usize; 2]]) -> f64 {
    let tools = tools_of(file);
    let cuts = cuts_of(scene, file);
    let mut most = 0.0f64;
    for [band, side] in picked {
        let face = in_the_bar(&part.triangles[part.faces[*band][*side].clone()]);
        // The cut that came to one place comes to the next as a rule.
        let mut last = 0;
        for side in crate::surface::rim(&face) {
            let [a, b] = [side % 3, (side + 1) % 3].map(|k| face[side / 3][k]);
            let long = (0..3).map(|k| (b[k] - a[k]).powi(2)).sum::<f64>().sqrt();
            let count = (long / 0.03).ceil() as usize;
            for i in 0..=count {
                let p = [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * i as f64 / count as f64);
                let mut least = f64::INFINITY;
                for k in (last..cuts.len()).chain(0..last) {
                    let (m, r) = (&cuts[k], tools[&cuts[k].tool].diameter / 2.0);
                    if m.stroke.from[0].min(m.stroke.to[0]) - r - 0.15 > p[0] || m.stroke.from[0].max(m.stroke.to[0]) + r + 0.15 < p[0] {
                        continue;
                    }
                    least = least.min(stays(p, m, r));
                    if least <= 0.02 {
                        last = k;
                        break;
                    }
                }
                most = most.max(least);
            }
        }
    }
    most
}

/// With a mill so wide and lines and sweeps so far apart, as a share of it: nothing is cut into,
/// no more stays than counts as reached, and nothing is said.
fn cut_to_the_foot(part: &Shape3, picked: &[[usize; 2]], diameter: f64, stepover: f64, ridge: f64) -> Built {
    let mut scene = scene(part, picked, BarShape::Round, 15.0, |task| task.clearing_tool_ids = vec!["own".into()]);
    let mut mill = mill_of("own", diameter);
    mill.cutting.iter_mut().for_each(|row| row.stepover = diameter * stepover);
    scene.p.tools.push(mill);
    let (file, _) = hold_beside(&scene, part, picked, &[], ridge, STAYS);
    assert!(file.gcode.contains("G93"), "no cut turns the bar");
    let most = tips(&scene, &file, part, picked);
    assert!(most <= STAYS + 0.001, "{most} at a foot");
    assert_eq!(file.warnings, [""; 0]);
    file
}

/// How far the flats of a round section lie inside the curve they stand for.
fn flats(radius: f64, sides: usize) -> f64 {
    radius * (1.0 - (180.0 / sides as f64).to_radians().cos())
}

/// A shoulder right round the bar: the last sweep comes up to it all round, and no line along
/// the bar is needed.
#[test]
fn an_upright_shoulder_round_the_bar() {
    let part = along(&[(0.0, round(4.0, 60)), (14.0, round(4.0, 60)), (14.0, round(6.0, 60)), (20.0, round(6.0, 60))]).turned(33.0);
    let file = cut_to_the_foot(&part, &[[0, 0]], 3.175, 0.9, 0.02 + flats(4.0, 60) + 0.001);
    assert_eq!(file.notes, [""; 0]);
}

/// The lines along the bar for what sweeps leave beside a wall are not left out where a cell of the
/// bar ends at it: up to 0.137 mm was seen to stay there, with nothing said.
fn a_foot_where_a_cell_of_the_bar_ends(diameter: f64, turned: f64) {
    let file = cut_to_the_foot(&walled_where_a_cell_ends(turned), &[[0, 0]], diameter, 0.4, STAYS);
    assert_eq!(file.notes, ["Where the mill does not come to all of a curved face as the bar turns, as in a hollow, it cuts along the bar."]);
}

#[test]
fn a_foot_where_a_cell_ends_with_a_mill_of_four() {
    a_foot_where_a_cell_of_the_bar_ends(4.0, 77.0);
}

#[test]
fn a_foot_where_a_cell_ends_with_a_mill_of_six() {
    a_foot_where_a_cell_of_the_bar_ends(6.0, -41.0);
}

/// A bar whose shoulder runs at a slant round it, its wall straight up from it everywhere: a sweep
/// comes to it at two angles at the most, and lines along the bar take what is between.
fn slanted(sides: usize, by: f64) -> Shape3 {
    let mut part = along(&[(0.0, round(4.0, sides)), (12.0, round(4.0, sides)), (12.0, round(6.0, sides)), (18.0, round(6.0, sides))]);
    part.triangles.iter_mut().flatten().filter(|p| p[0] > 1.0).for_each(|p| p[0] += by * p[2] / p[1].hypot(p[2]));
    part
}

#[test]
fn a_shoulder_at_a_slant() {
    let part = slanted(48, 0.4).turned(71.0);
    let file = cut_to_the_foot(&part, &[[0, 0]], 3.0, 0.9, STAYS);
    // What is left beside the wall is gone down through by no more than the row's depth at once.
    let scene = scene(&part, &[[0, 0]], BarShape::Round, 15.0, |_| ());
    let most = at_once(&scene, &file);
    assert!(most.iter().all(|most| *most <= file.program.tools[0].tool.cutting[0].stepdown + 0.06), "{most:?}");
}

/// So steep a slant that the mill does not come to all of its foot, over flats so coarse: as much
/// as stays is said.
#[test]
fn what_stays_at_a_steep_shoulder_is_said() {
    let part = slanted(36, -2.4).turned(20.0);
    let scene = scene(&part, &[[0, 0]], BarShape::Round, 15.0, |task| task.clearing_tool_ids = vec!["narrow".into()]);
    let (file, _) = hold_beside(&scene, &part, &[[0, 0]], &[], 0.15, 0.15);
    let most = tips(&scene, &file, &part, &[[0, 0]]);
    let said: f64 = file.warnings[0].strip_suffix(" mm from the part's low end. A narrower mill after the others may reach it.").unwrap().split(' ').next().unwrap().parse().unwrap();
    assert!(file.warnings.len() == 1 && said > STAYS && (most - said).abs() < 0.015, "{most} and {:?}", file.warnings);
}

/// A corner with a shoulder at its end, of a bar that is not round.
#[test]
fn a_shoulder_beside_a_corner() {
    let (thin, thick) = (hexagon(4.0, 1.5, 9), hexagon(5.6, 1.5, 9));
    let part = along(&[(0.0, thin.clone()), (12.0, thin), (12.0, thick.clone()), (18.0, thick)]).turned(-47.0);
    cut_to_the_foot(&part, &[[0, 1]], 3.0, 0.8, RIDGE + 0.006);
    cut_to_the_foot(&part, &[[0, 0], [0, 1], [0, 2]], 3.0, 0.8, RIDGE + 0.006);
}

/// Round but for a boss that stands up from its side, along all of it, at sweeps as far apart
/// as they go: between two of them tips stay at the foot of its walls, which lines take.
fn bossed(degrees: f64) -> Shape3 {
    let (sides, radius) = (60, 4.5);
    let mut corners: Vec<[f64; 2]> = (0..=sides).map(|i| way(30.0 + 300.0 * i as f64 / sides as f64).map(|v| v * radius)).collect();
    let half = radius * 30f64.to_radians().sin();
    corners.extend([[-half, 6.0], [half, 6.0]]);
    let section: Section = (corners, vec![sides, 1, 1, 1]);
    along(&[(0.0, section.clone()), (15.0, section)]).turned(degrees)
}

#[test]
fn a_boss_along_the_bar() {
    let file = cut_to_the_foot(&bossed(71.0), &[[0, 0]], 3.175, 1.0, STAYS);
    assert_eq!(file.notes[0], "Where the mill does not come to all of a curved face as the bar turns, as in a hollow, it cuts along the bar.");
}

/// Both steps of a round stair and each alone, going down and going up: what is left at the
/// foot of the step between them is no more than elsewhere, and nothing is said to stay.
#[test]
fn a_round_stair() {
    for [first, last] in [[6.0, 4.0], [4.0, 6.0]] {
        let part = along(&[(0.0, round(first, 60)), (10.0, round(first, 60)), (10.0, round(last, 60)), (20.0, round(last, 60))]).turned(14.0);
        let ridge = 0.02 + flats(6.0, 60) + 0.001;
        cut_to_the_foot(&part, &[[0, 0], [2, 0]], 4.0, 0.6, ridge);
        cut_to_the_foot(&part, &[[if first < last { 0 } else { 2 }, 0]], 4.0, 0.9, ridge);
    }
}

/// Two arcs about the axis, one further out than the other, and upright walls between them:
/// each is swept to the wall beside it.
#[test]
fn a_stair_round_the_bar() {
    let arc = |from: f64, radius: f64| (0..=24).map(move |i| way(from + 180.0 * f64::from(i) / 24.0).map(|v| v * radius));
    let section: Section = (arc(0.0, 4.0).chain(arc(180.0, 5.5)).collect(), vec![24, 1, 24, 1]);
    let part = along(&[(0.0, section.clone()), (14.0, section)]).turned(25.0);
    cut_to_the_foot(&part, &[[0, 0], [0, 2]], 3.0, 0.8, STAYS);
}

/// A level stair with a flat side picked beside a curved one: the flat's own feet are cut too.
#[test]
fn a_flat_with_a_foot_beside_a_curve() {
    let part = stair(4.0, 6.0).turned(14.0);
    let file = |moves| {
        let mut scene = scene(&part, &[[0, 0], [2, 0]], BarShape::Round, 15.0, |_| ());
        super::picked_faces::faces_of(&mut scene).moves = moves;
        whole(&scene, "x")
    };
    // With no curve it is the file along the bar.
    let (round, along) = (file(Moves::Round), file(Moves::Along));
    assert_eq!((round.gcode, round.warnings, round.bar_turns), (along.gcode, along.warnings, along.bar_turns));
}

/// The furthest a cut goes under a place of `triangles`, asked every fiftieth of a degree a
/// cut turns the bar by: between the places of a sweep too.
fn under(scene: &Scene, file: &Built, triangles: &[Triangle]) -> f64 {
    let tools = tools_of(file);
    let places: Vec<[f64; 3]> = in_the_bar(triangles).iter().flat_map(|t| (0..=12).flat_map(move |i| (0..=12 - i).map(move |j| {
        let (u, v) = (f64::from(i) / 12.0, f64::from(j) / 12.0);
        [0, 1, 2].map(|k| t[0][k] + (t[1][k] - t[0][k]) * u + (t[2][k] - t[0][k]) * v)
    }))).collect();
    let mut most = f64::NEG_INFINITY;
    for m in cuts_of(scene, file) {
        let Stroke { from, to, turned } = m.stroke;
        let r = tools[&m.tool].diameter / 2.0 - 0.0011;
        let near: Vec<&[f64; 3]> = places.iter().filter(|p| p[0] >= from[0].min(to[0]) - r && p[0] <= from[0].max(to[0]) + r).collect();
        if near.is_empty() {
            continue;
        }
        let count = ((turned[1] - turned[0]).abs() / 0.02).max((0..2).map(|k| (to[k] - from[k]).abs() / 0.05).fold(0.0, f64::max)).ceil().max(1.0) as usize;
        for i in 0..=count {
            let t = i as f64 / count as f64;
            let [x, y, z] = [0, 1, 2].map(|k| from[k] + (to[k] - from[k]) * t);
            let (sin, cos) = (turned[0] + (turned[1] - turned[0]) * t).to_radians().sin_cos();
            for p in &near {
                if (p[0] - x).hypot(p[1] * cos - p[2] * sin - y) <= r {
                    most = most.max(p[1] * sin + p[2] * cos - z);
                }
            }
        }
    }
    most
}

/// Beside the curved face is a sharp crest that is not picked, whose ridge the mill's rim comes
/// by between one place of a sweep and the next, and past its end a thicker stretch off the axis:
/// neither is cut into, nor what of the bar stands over them away from the face.
fn a_neighbour(degrees: f64, crest: f64) {
    let mut corners: Vec<[f64; 2]> = (0..=40).map(|i| way(25.0 + 290.0 * f64::from(i) / 40.0).map(|v| v * 4.2)).collect();
    corners.push(way(-10.0).map(|v| v * crest));
    let thin: Section = (corners.clone(), vec![40, 1, 1]);
    let thick: Section = (corners.iter().map(|[y, z]| [y * 1.2 + 0.4, z * 1.2 - 0.3]).collect(), vec![40, 1, 1]);
    let part = along(&[(0.0, thin.clone()), (12.0, thin), (12.0, thick.clone()), (18.0, thick)]).turned(degrees);
    let scene = scene(&part, &[[0, 0]], BarShape::Round, 15.0, |_| ());
    let (file, stock) = hold_beside(&scene, &part, &[[0, 0]], &[], STAYS, STAYS);
    assert_eq!(file.warnings, [""; 0]);
    let beside: Vec<Triangle> = [part.faces[0][1].clone(), part.faces[0][2].clone(), part.faces[1][0].clone(), part.faces[2][0].clone(), part.faces[2][1].clone(), part.faces[2][2].clone()].into_iter().flat_map(|run| part.triangles[run].to_vec()).collect();
    let under = under(&scene, &file, &beside);
    assert!(under <= 0.0011, "{under} into what is beside the face, turned by {degrees}");
    let map = stock.map();
    let past = (0..map.nx).filter(|column| (42.1..60.0).contains(&map.centre(*column, 0)[0])).flat_map(|column| (0..map.ny).map(move |row| (column, row)));
    assert!(past.map(|(column, row)| stock.at(column, row)).all(|r| r == uncut(&scene, 0.1).sweeps()));
}

#[test]
fn a_neighbour_of_a_swept_face_is_not_cut_into() {
    a_neighbour(0.0, 5.6);
}

#[test]
fn a_lower_neighbour_is_not_cut_into() {
    a_neighbour(128.3, 5.0);
}

#[test]
fn a_neighbour_hardly_higher_than_the_face_is_not_cut_into() {
    a_neighbour(251.7, 4.6);
}
