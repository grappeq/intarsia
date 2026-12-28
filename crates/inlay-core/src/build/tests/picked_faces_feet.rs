//! The foot of a wall beside a picked face, where a round mill leaves tips between two lines
//! that end at it: a square bar with a shoulder, each of its sides picked, upright and level as
//! it lies. Judged by the file read back, against all of the part.

use std::collections::HashMap;

use super::lathe_roughed::{mill_of, moves_of};
use super::picked_faces_along::{hold_beside, in_the_bar, over, scene, RIDGE};
use super::turning_tasks::Scene;
use super::*;
use crate::around::RoundMove;
use crate::axis::{module_of, BarShape};
use crate::lathe::faces::tests::shapes::{along, slotted, stair, way, Part as Shape3, Section};
use crate::lathe::faces::STAYS;

fn square(half: f64) -> Section {
    (vec![[-half, half], [half, half], [half, -half], [-half, -half]], vec![1; 4])
}

/// 6 across for 14 mm, then 9.2: face `[0, side]` ends at the shoulder's foot.
fn shouldered() -> Shape3 {
    along(&[(0.0, square(3.0)), (14.0, square(3.0)), (14.0, square(4.6)), (24.0, square(4.6))])
}

/// The most that stays at the rims of the faces `picked`, asked every 0.01, by how far a place
/// is from the mill.
pub(super) fn tips(scene: &Scene, file: &Built, part: &Shape3, picked: &[[usize; 2]]) -> f64 {
    let radius: HashMap<u32, f64> = file.program.tools.iter().map(|t| (t.number, t.tool.diameter / 2.0)).collect();
    let cuts: Vec<RoundMove> = moves_of(&scene.p, file, module_of(&scene.p).a_sign).into_iter().filter(|m| !m.rapid).collect();
    let mut most = 0.0f64;
    for [band, side] in picked {
        let face = in_the_bar(&part.triangles[part.faces[*band][*side].clone()]);
        for side in crate::surface::rim(&face) {
            let [a, b] = [side % 3, (side + 1) % 3].map(|k| face[side / 3][k]);
            let long = (0..3).map(|k| (b[k] - a[k]).powi(2)).sum::<f64>().sqrt();
            let count = (long / 0.01).ceil() as usize;
            for i in 0..=count {
                let p = [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * i as f64 / count as f64);
                let stays = |m: &RoundMove| {
                    let (sin, cos) = m.stroke.turned[0].to_radians().sin_cos();
                    let at = [p[0], p[1] * cos - p[2] * sin, p[1] * sin + p[2] * cos];
                    let r = radius[&m.tool];
                    // Off by more and more to its side.
                    (0..=150).map(|i| f64::from(i) * 0.001).find_map(|by| over(at, m, r + by + 1e-6).map(|up| by.hypot(up.max(0.0)))).unwrap_or(f64::INFINITY)
                };
                let mut least = f64::INFINITY;
                for m in &cuts {
                    let near = |k: usize| m.stroke.from[k].min(m.stroke.to[k]) - 6.0 < p[k] && m.stroke.from[k].max(m.stroke.to[k]) + 6.0 > p[k];
                    if near(0) {
                        least = least.min(stays(m));
                        if least <= 0.004 {
                            break;
                        }
                    }
                }
                most = most.max(least);
            }
        }
    }
    most
}

/// With a mill so wide and lines so far apart, as a share of it: nothing is cut into, no more
/// stays than counts as reached, and nothing is said.
fn cut_to_the_foot(part: &Shape3, picked: &[[usize; 2]], diameter: f64, stepover: f64) -> Built {
    cut_to_the_foot_within(part, picked, diameter, stepover, RIDGE)
}

fn cut_to_the_foot_within(part: &Shape3, picked: &[[usize; 2]], diameter: f64, stepover: f64, ridge: f64) -> Built {
    cut_to_the_foot_after(part, picked, diameter, stepover, ridge, None)
}

/// The same with so much left for the finish, where that is said.
fn cut_to_the_foot_after(part: &Shape3, picked: &[[usize; 2]], diameter: f64, stepover: f64, ridge: f64, allowance: Option<f64>) -> Built {
    let mut scene = scene(part, picked, BarShape::Round, 15.0, |task| {
        task.clearing_tool_ids = vec!["own".into()];
        task.allowance = allowance.unwrap_or(task.allowance);
    });
    let mut mill = mill_of("own", diameter);
    mill.cutting.iter_mut().for_each(|row| row.stepover = diameter * stepover);
    scene.p.tools.push(mill);
    let (file, _) = hold_beside(&scene, part, picked, ridge, STAYS);
    let most = tips(&scene, &file, part, picked);
    assert!(most <= STAYS + 0.001, "{most} at a foot");
    assert_eq!(file.warnings, [""; 0]);
    file
}

#[test]
fn a_side_that_is_level() {
    cut_to_the_foot(&shouldered(), &[[0, 0]], 3.175, 0.4);
}

#[test]
fn a_side_that_stands_upright() {
    cut_to_the_foot(&shouldered(), &[[0, 1]], 3.175, 0.4);
}

#[test]
fn a_side_that_looks_down() {
    cut_to_the_foot(&shouldered(), &[[0, 2]], 3.175, 0.4);
}

#[test]
fn the_other_side_that_stands_upright() {
    cut_to_the_foot(&shouldered(), &[[0, 3]], 3.175, 0.4);
}

#[test]
fn lines_as_far_apart_as_the_mill_is_wide() {
    let file = cut_to_the_foot(&shouldered().turned(33.0), &[[0, 1]], 2.0, 1.0);
    // What is cut at the foot alone is cut there alone: few lines go over all of the face.
    let across = |long: f64| {
        let cuts = file.interpreted.segments.iter().filter(|s| !s.rapid && (s.to[0] - s.from[0]).abs() > long);
        cuts.map(|s| (s.to[1] * 1000.0).round() as i64).collect::<std::collections::BTreeSet<_>>().len()
    };
    assert!(across(10.0) <= 8 && across(0.5) > 12, "{} {}", across(10.0), across(0.5));
}

#[test]
fn a_narrow_mill() {
    cut_to_the_foot(&shouldered().turned(-20.0), &[[0, 3]], 1.0, 0.8);
}

#[test]
fn a_mill_wider_than_the_face() {
    cut_to_the_foot(&shouldered().turned(5.0), &[[0, 1], [0, 2]], 8.0, 0.5);
}

/// The shoulder runs at a slant across the side picked, level or upright.
#[test]
fn a_foot_at_a_slant() {
    let slanted = |k: usize, by: f64| {
        let mut part = shouldered();
        part.triangles.iter_mut().flatten().for_each(|p| p[0] += by * p[k]);
        // Its low end at 0 again.
        let low = part.triangles.iter().flatten().map(|p| p[0]).fold(f64::INFINITY, f64::min);
        part.triangles.iter_mut().flatten().for_each(|p| p[0] -= low);
        part.turned(71.0)
    };
    cut_to_the_foot(&slanted(1, 0.5), &[[0, 0]], 3.0, 0.9);
    cut_to_the_foot(&slanted(2, -0.8), &[[0, 1]], 2.0, 0.7);
}

/// Between two shoulders, and round: the foot is an arc.
#[test]
fn a_round_neck() {
    let round = |radius: f64| -> Section { ((0..36).map(|i| way(10.0 * f64::from(i)).map(|v| v * radius)).collect(), vec![9, 27]) };
    let part = along(&[(0.0, round(6.0)), (6.0, round(6.0)), (6.0, round(4.0)), (14.0, round(4.0)), (14.0, round(5.5)), (20.0, round(5.5))]);
    // Its flats are 0.0152 deep, and the ridge is over the curve.
    cut_to_the_foot_within(&part, &[[2, 0]], 3.0, 0.9, 0.0355);
}

/// The walls of a slot run along the bar, and leave no tips: its floor takes the lines it did.
#[test]
fn a_wall_along_the_bar_takes_no_more_lines() {
    let file = cut_to_the_foot(&slotted().turned(12.0), &[[0, 2]], 2.0, 0.9);
    let zero = file.interpreted.segments.iter().filter(|s| !s.rapid && s.from[0] != s.to[0]);
    let mut across: Vec<i64> = zero.map(|s| (s.to[1] * 1000.0).round() as i64).collect();
    across.sort_unstable();
    across.dedup();
    assert!(across.len() <= 8, "{across:?}");
}

/// Both steps of a stair and each alone, going down and going up: the lines go over both, down
/// the step in between, and what they leave at its foot is no more than elsewhere.
#[test]
fn a_stair() {
    for [first, last] in [[6.0, 4.0], [4.0, 6.0]] {
        let part = stair(first, last).turned(14.0);
        cut_to_the_foot(&part, &[[0, 0], [2, 0]], 4.0, 0.4);
        cut_to_the_foot(&part, &[[if first < last { 0 } else { 2 }, 0]], 4.0, 0.9);
    }
}

/// A waist no wider than half the mill is refused, and soon: to look for a way in there is none
/// of took minutes.
#[test]
fn a_waist_the_mill_does_not_fit_is_refused() {
    let round = |radius: f64| -> Section { ((0..72).map(|i| way(5.0 * f64::from(i)).map(|v| v * radius)).collect(), vec![72]) };
    let part = along(&[(0.0, round(5.0)), (9.0, round(5.0)), (9.0, round(3.0)), (11.0, round(3.0)), (11.0, round(5.0)), (20.0, round(5.0))]);
    let scene = |mills: &[&str]| {
        let mut scene = scene(&part, &[[2, 0]], BarShape::Round, 16.0, |task| task.clearing_tool_ids = mills.iter().map(|id| id.to_string()).collect());
        scene.p.tools.extend([mill_of("four", 4.0), mill_of("fits", 1.5)]);
        scene
    };
    let began = std::time::Instant::now();
    for mills in [&["four"][..], &["wide", "four"]] {
        let why = scene(mills).why("x");
        assert!(why.len() == 1 && why[0].contains(" cannot come down to all of a picked face: 2 mm of material would stay on it "), "{why:?}");
    }
    // It takes under a second: the rest is for a busy machine.
    assert!(began.elapsed().as_secs() < 20, "{:?}", began.elapsed());
    // Before one that fits it finds nothing to cut.
    let file = super::lathe_roughed::whole(&scene(&["four", "fits"]), "x");
    assert_eq!((file.warnings, file.program.tools.len()), (Vec::new(), 1));
}

/// A body of its own that stands on a face makes no edge in it, so its foot is not asked for: the
/// face goes on under it, where no mill comes, and is refused for that.
#[test]
fn a_face_with_another_body_on_it_is_refused() {
    let raised = |top: f64| -> Section { (vec![[-1.0, top], [1.0, top], [1.0, 3.0], [-1.0, 3.0]], vec![1; 4]) };
    let mut part = along(&[(0.0, square(3.0)), (24.0, square(3.0))]);
    let mut on = along(&[(0.0, raised(5.0)), (2.0, raised(5.0))]).triangles;
    on.iter_mut().flatten().for_each(|p| p[0] += 11.0);
    part.triangles.extend(on);
    let scene = scene(&part, &[[0, 0]], BarShape::Round, 15.0, |task| task.clearing_tool_ids = vec!["narrow".into()]);
    let why = scene.why("x");
    assert!(why.len() == 1 && why[0].contains(" cannot come down to all of a picked face: "), "{why:?}");
}

/// A flat along a round part, with the round to both sides of it one face, that ends at a wall where
/// one of the bar's cells does: the bar's low end is 30 before the part's, and a cell is 0.3.
pub(super) fn walled_where_a_cell_ends(turned: f64) -> Shape3 {
    let section = |radius: f64, flat: f64| -> Section {
        let corner = |i: usize| {
            let at = way(3.75 * i as f64 - 90.0);
            let far = if at[1] > 0.0 { radius.min(flat / at[1]) } else { radius };
            at.map(|v| v * far)
        };
        ((0..96).map(corner).collect(), vec![48, 48])
    };
    along(&[(0.0, section(5.0, 3.2)), (12.0, section(5.0, 3.2)), (12.0, section(6.5, 9.0)), (17.0, section(6.5, 9.0))]).turned(turned)
}

/// What two lines leave there between them is thinner than from there to the middle of the cell, up
/// to 0.107 mm. The lines for it were left out as with nothing to cut, and nothing was said.
#[test]
fn a_foot_where_a_cell_of_the_bar_ends() {
    let part = walled_where_a_cell_ends;
    for (diameter, turned) in [(4.0, 77.0), (4.0, -41.0), (6.0, -41.0)] {
        cut_to_the_foot_within(&part(turned), &[[0, 0]], diameter, 0.4, STAYS);
    }
    // With next to nothing left for the finish the roughing's lines come to the places too, but the
    // mill goes only over parts of them.
    for allowance in [0.0, 0.03] {
        cut_to_the_foot_after(&part(77.0), &[[0, 0]], 4.0, 0.4, STAYS, Some(allowance));
    }
}
