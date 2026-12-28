//! How much a cut of a lathe profile on picked faces takes at once, held against its row's depth
//! by the file read back ([`super::taken_at_once`]), under all of the mill's disc: at the foot of
//! a wall the finish comes a hair further than the roughing did, and what stands there is as high
//! as the bar.

use super::lathe_roughed::mill_of;
use super::picked_faces_along::{hold_beside, scene};
use super::picked_faces_feet::tips;
use super::taken_at_once::{straight_down, taken};
use super::turning_tasks::Scene;
use super::*;
use crate::axis::BarShape;
use crate::build::turning_tasks::Lathe;
use crate::lathe::faces::STAYS;
use crate::lathe::faces::tests::shapes::{along, hexagon, tapered_hexagon, way, Part as Shape3};

/// A strip no wider than this under the mill's rim is not told: the lines are a tenth apart.
const NARROW: f64 = 0.12;

/// Holds that no cut takes more at once than the row's depth, of what is wider than [`NARROW`].
pub(super) fn holds_the_depth(scene: &Scene, file: &Built, along: [f64; 2]) {
    let depth = file.program.tools.iter().map(|tool| tool.tool.cutting[0].stepdown).fold(0.0, f64::max);
    let (most, times) = &taken(scene, file, along, &[NARROW], depth + 0.06)[0];
    assert!(*times == 0, "{:.2} mm at once, {times} times, where the row says {depth}: line {} at {:?}", most.by, most.line, most.at);
}

/// A hexagon with a collar 3 mm long and 2 mm higher round it, all of its thin sides picked on one
/// side of that.
pub(super) fn collared(turned: f64) -> (Shape3, Vec<[usize; 2]>) {
    let (thin, thick) = (hexagon(3.5, 0.8, 6), hexagon(5.5, 0.8, 6));
    let part = along(&[(0.0, thin.clone()), (10.0, thin.clone()), (10.0, thick.clone()), (13.0, thick), (13.0, thin.clone()), (24.0, thin)]);
    (part.turned(turned), (0..12).map(|side| [0, side]).collect())
}

/// A round neck with a cone beside it that goes up from it.
pub(super) fn coned() -> (Shape3, Vec<[usize; 2]>) {
    let round = |radius: f64| ((0..48).map(|i| way(7.5 * i as f64).map(|v| v * radius)).collect::<Vec<_>>(), vec![48]);
    (along(&[(0.0, round(3.5)), (7.0, round(3.5)), (9.0, round(6.0)), (12.0, round(6.0))]), vec![[0, 0], [1, 0]])
}

/// With the mill of 4 mm as the tester had it: 2 mm deep and 1.6 mm aside.
pub(super) fn with_four(scene: &mut Scene) {
    let mut four = mill_of("four", 4.0);
    (four.cutting[0].stepdown, four.cutting[0].stepover) = (2.0, 1.6);
    scene.p.tools.push(four);
}

pub(super) fn only(mill: &str) -> impl Fn(&mut Lathe) + '_ {
    move |task| task.clearing_tool_ids = vec![mill.to_string()]
}

fn beside_a_collar(mill: &str, turned: f64) {
    let (part, picked) = collared(turned);
    let scene = scene(&part, &picked, BarShape::Round, 14.0, only(mill));
    let (file, _) = hold_beside(&scene, &part, &picked, 0.03, STAYS);
    // At the narrow mill's many lines that takes a minute.
    if mill != "narrow" {
        let most = tips(&scene, &file, &part, &picked);
        assert!(most <= STAYS + 0.001, "{most} at a foot");
    }
    holds_the_depth(&scene, &file, [25.0, 60.0]);
    assert_eq!(file.notes, [""; 0]);
}

#[test]
fn a_wide_mill_beside_a_collar() {
    beside_a_collar("wide", 0.0);
}

#[test]
fn a_wide_mill_beside_a_collar_turned() {
    beside_a_collar("wide", 17.3);
}

#[test]
fn a_mill_beside_a_collar() {
    beside_a_collar("t-endmill", -28.6);
}

#[test]
fn a_narrow_mill_beside_a_collar() {
    beside_a_collar("narrow", 0.0);
}

/// One flat of a hexagon, whose lines end in the free at one end and within the bar at the other.
#[test]
fn one_flat() {
    let part = tapered_hexagon().turned(17.3);
    let scene = scene(&part, &[[1, 0]], BarShape::Round, 14.0, |_| ());
    let (file, _) = hold_beside(&scene, &part, &[[1, 0]], 0.0015, 0.003);
    holds_the_depth(&scene, &file, [25.0, 65.0]);
}

/// The finish goes up a cone on lines that end one beside another past the part's end.
#[test]
fn a_neck_and_a_cone() {
    let (part, picked) = coned();
    let mut scene = scene(&part, &picked, BarShape::Round, 16.0, only("four"));
    with_four(&mut scene);
    let (file, _) = hold_beside(&scene, &part, &picked, 0.03, 0.003);
    holds_the_depth(&scene, &file, [25.0, 48.0]);
}

/// All round the hexagon and its taper, where lines end at one another.
#[test]
fn a_tapered_hexagon() {
    let part = tapered_hexagon().turned(5.0);
    let picked: Vec<[usize; 2]> = (0..2).flat_map(|band| (0..12).map(move |side| [band, side])).collect();
    let scene = scene(&part, &picked, BarShape::Round, 14.0, |_| ());
    let (file, _) = hold_beside(&scene, &part, &picked, 0.03, 0.003);
    holds_the_depth(&scene, &file, [25.0, 65.0]);
}

/// The file of a hexagon with a collar whose walls lean by 0.04, a thin side and the wall beside it
/// picked, with a mill of 6 that goes a millimetre deep: the most a move down takes at once, of what
/// is wider than 0.05, and the most any does. A strip as wide as the wall leans stands at its foot,
/// and no way was found to it that takes less.
fn beside_a_leaning_wall(ramp: f64) -> (Built, [f64; 2]) {
    let (thin, thick) = (hexagon(3.5, 0.8, 6), hexagon(5.5, 0.8, 6));
    let part = along(&[(0.0, thin.clone()), (10.0, thin.clone()), (10.04, thick.clone()), (12.96, thick), (13.0, thin.clone()), (24.0, thin)]).turned(17.3);
    let mut scene = scene(&part, &[[0, 0], [1, 0]], BarShape::Round, 14.0, only("six"));
    let mut six = mill_of("six", 6.0);
    six.cutting[0].stepdown = 1.0;
    scene.p.tools.push(six);
    scene.p.setup.ramp_angle = ramp;
    let file = super::lathe_roughed::whole(&scene, "x");
    assert_eq!(file, super::lathe_roughed::whole(&scene, "x"));
    let most = [straight_down(&scene, &file, [25.0, 60.0], 0.05), taken(&scene, &file, [25.0, 60.0], &[0.05], 1.06).remove(0).0];
    (file, most.map(|most| most.by))
}

/// Where no way of cutting a line holds the row's depth the file says so.
#[test]
fn a_cut_that_takes_more_is_said() {
    let (file, [_, most]) = beside_a_leaning_wall(5.0);
    assert_eq!(file.notes, ["Once a cut takes more material at once than its row's 1 mm: up to 1.8 mm."]);
    assert!((1.7..2.0).contains(&most), "{most}");
}

/// Where the mill goes straight in it goes down that wall too, 0.04 along the bar on the way.
#[test]
fn a_cut_down_a_leaning_wall_is_said() {
    let (file, [down, _]) = beside_a_leaning_wall(0.0);
    assert!((1.7..2.0).contains(&down), "{down}");
    assert_eq!(file.notes, ["2 times a cut takes more material at once than its row's 1 mm: up to 1.9 mm."]);
}
