//! Both steps that turn the bar on a part that is set in it askew, tilted or at another
//! size than its file, and the roughing of a square bar below a quarter turn: each file
//! cut from the round stock and held against the part as it is known to lie, not as the
//! core places it.

use super::lathe_finished::{OVER, UNDER};
use super::lathe_roughed::{cut, falls_under, furthest_under, moves_of, outline, round_bar, stands, whole, BAR, CELL, LOW, R};
use super::turning_tasks::{lathe, part_off, to, Far, Scene};
use super::*;
use crate::around::{cut_into, lines_of, Around};
use crate::axis::BarShape;
use crate::holes::Placing;
use crate::lathe::tests::shapes::{about_the_axis, turned};
use crate::model::Triangle;
use crate::project::Up;
use crate::scaled::scaled_about;
use crate::views::Shape;
use std::collections::HashMap;
use std::rc::Rc;

/// Two cylinders with a groove between them and a cone to a blunt end: no end like the
/// other.
const PROFILE: [[f64; 2]; 7] = [[0.0, 5.0], [6.0, 5.0], [6.0, 4.0], [14.0, 4.0], [14.0, 5.5], [20.0, 5.5], [26.0, 3.0]];

/// How a part lies: the side up, its tilt, its turn, and how many times its file's size it is.
struct Lies {
    up: Up,
    tilt: Option<[f64; 2]>,
    turn: f64,
    scale: f64,
}

fn part() -> Vec<Triangle> {
    about_the_axis(&turned(&PROFILE, 90), 11.0)
}

/// The scene with the part of `PROFILE` along the bar's axis, its low end at `LOW`: its file
/// has it as [`Lies`] says it is brought back from.
fn scene(lies: &Lies, steps: Vec<Step>) -> Scene {
    let mut scene = Scene::bar_of(BarShape::Round, Far::Free, BAR).with(&part(), LOW, [0.0; 2]);
    let half = BAR[1] / 2.0;
    let model = scene.p.design.as_mut().unwrap().models.last_mut().unwrap();
    (model.up, model.tilt, model.turn) = (lies.up, lies.tilt, lies.turn);
    let stance = model.stance();
    let (sin, cos) = lies.turn.to_radians().sin_cos();
    let in_the_file = |[x, y, z]: [f64; 3], size: f64| stance.unstand([x * cos + y * sin, y * cos - x * sin, z].map(|v| v * size));
    let at_size = |size: f64| part().iter().map(|t| t.map(|p| in_the_file(p, size))).collect::<Vec<Triangle>>();
    // First as large as in its file, with the middle of its low end where it is to be.
    let file = at_size(1.0 / lies.scale);
    *model = crate::parts::sized(&file, model);
    let got = Placing::of(model, &file).unwrap().point([0.0; 3]);
    let want = [LOW, half, half];
    (model.at, model.lift) = ([0, 1].map(|k| model.at[k] + want[k] - got[k]), model.lift + want[2] - got[2]);
    let mut handed = file;
    if lies.scale != 1.0 {
        let large = at_size(1.0);
        *model = scaled_about(&handed, &large, model, lies.scale, want, false).unwrap().placed;
        handed = large;
    }
    let (id, own) = (model.id, Rc::new(crate::parts::placed(&handed, model)));
    scene.parts.insert(id, own);
    scene.p.validate().unwrap();
    scene.steps(steps)
}

/// The profile and then the parting off, on one bar: each cylinder at its radius, the
/// shoulders and both ends at their places, the cone on the part, the neck in its slot, and
/// nothing cut of the part.
fn is_cut_as_it_lies(lies: Lies) {
    let scene = scene(&lies, vec![to("t", 28.6), lathe("turned", |_| ()), part_off("x", |_| ())]);
    let truth: Vec<Triangle> = part().iter().map(|t| t.map(|[x, y, z]| [x + LOW, y, z])).collect();
    let fresh = round_bar(CELL);
    let of_the_part = |stock: &Around| cut_into(&lines_of(&truth, &fresh), &fresh.map().z, stock, 0.01).map(|cut| cut.most);
    let holds = |stock: &Around| {
        assert_eq!(of_the_part(stock), None);
        for [from, to, radius] in [[0.0, 6.0, 5.0], [6.0, 14.0, 4.0], [14.0, 20.0, 5.5]] {
            let [most, least] = stands(stock, LOW + from, LOW + to);
            assert!(least >= radius - UNDER && most <= radius + OVER, "{from} to {to}: {least} to {most}");
        }
        assert!((falls_under(stock, 4.9, LOW + 1.0) - (LOW + 6.0)).abs() < 1e-6);
        let is = outline(&part());
        assert!(furthest_under(stock, &is).0 < 0.003, "{:?}", furthest_under(stock, &is));
        // The cone, from its foot on: 0.02 and what the ways are rounded by, square to it.
        let square = 6.0 / 6.5;
        for column in ((LOW + 20.2) / CELL) as usize..((LOW + 25.9) / CELL) as usize {
            let most = (0..stock.map().ny).map(|row| stock.at(column, row)).fold(0.0, f64::max);
            let x = (column as f64 + 0.5) * CELL;
            assert!((most - is.at(x)) * square < 0.028, "{x}: {most} on {}", is.at(x));
        }
        // Past the free end nothing is left.
        assert!(stands(stock, LOW + 26.0, LOW + 27.5)[0] < OVER);
    };

    let file = whole(&scene, "turned");
    let (stock, problems) = cut(&scene.p, &file, &moves_of(&scene.p, &file, 1), fresh.clone());
    assert_eq!(problems, []);
    holds(&stock);
    // The mill stops beside the square end: the bar is a little thinner than the part there,
    // and as it was before that.
    let [most, least] = stands(&stock, LOW - R, LOW);
    assert!(least > 4.79 && most < 5.0, "{least} {most}");
    assert_eq!(stands(&stock, 0.0, LOW - 2.0 * R - CELL), [7.0; 2]);

    let off = whole(&scene, "x");
    assert!((off.parted[0].at - LOW).abs() < 0.002, "{:?}", off.parted);
    let (stock, problems) = cut(&scene.p, &off, &moves_of(&scene.p, &off, 1), stock);
    assert_eq!(problems, []);
    holds(&stock);
    let [most, least] = stands(&stock, LOW - 2.0, LOW);
    assert!(least >= 1.0 - UNDER && most <= 1.0 + OVER, "{least} {most}");
    assert_eq!(stands(&stock, 0.0, LOW - 2.5 * R - CELL), [7.0; 2]);
    assert_eq!([whole(&scene, "turned"), whole(&scene, "x")], [file, off]);
}

#[test]
fn a_part_set_askew_is_turned_and_parted_off() {
    is_cut_as_it_lies(Lies { up: Up::PlusZ, tilt: None, turn: 33.0, scale: 1.0 });
}

#[test]
fn a_part_set_askew_on_another_side_is_turned_and_parted_off() {
    is_cut_as_it_lies(Lies { up: Up::MinusY, tilt: None, turn: 211.7, scale: 1.0 });
}

#[test]
fn a_tilted_part_is_turned_and_parted_off() {
    is_cut_as_it_lies(Lies { up: Up::PlusZ, tilt: Some([25.0, -35.0]), turn: 17.0, scale: 1.0 });
}

#[test]
fn a_part_made_larger_is_turned_and_parted_off() {
    is_cut_as_it_lies(Lies { up: Up::PlusZ, tilt: None, turn: 0.0, scale: 1.3 });
}

#[test]
fn a_tilted_part_made_smaller_is_turned_and_parted_off() {
    is_cut_as_it_lies(Lies { up: Up::PlusZ, tilt: Some([-50.0, 20.0]), turn: 123.4, scale: 0.7 });
}

/// The roughing of a stretch of a bar 12 square, turned to `degrees`
/// before its first cut: over the stretch the corners are gone and it is round, on both sides
/// they stand as they were, and no pass takes more than the row's depth of a corner.
fn corners_are_roughed(degrees: f64) {
    let long = 50.0;
    let part = turned(&[[0.0, 5.5], [10.0, 5.5], [10.0, 4.0], [24.0, 4.0]], 90);
    let scene = Scene::bar_of(BarShape::Rectangular, Far::Tailstock, [long, 12.0]).with(&part, LOW, [0.0; 2]).steps(vec![to("t", degrees), lathe("x", |task| task.to = Some(20.0))]);
    crate::build::lathe::ROUGH_ALONE.set(true);
    let [file, again] = [0, 1].map(|_| whole(&scene, "x"));
    crate::build::lathe::ROUGH_ALONE.set(false);
    assert_eq!(file, again);
    let bar = Around::uncut(Shape::Rectangular { deep: 12.0, thick: 12.0 }, long, CELL);
    let corner = 6.0 * 2f64.sqrt();
    let map = bar.map();
    let corners: Vec<usize> = (0..map.ny).filter(|row| bar.at(0, *row) > corner - 0.01).collect();
    assert!(corners.len() >= 4, "{corners:?}");

    let moves = moves_of(&scene.p, &file, 1);
    let (stock, problems) = cut(&scene.p, &file, &moves, bar.clone());
    assert_eq!(problems, []);
    for (from, to, radius) in [(0.0, 9.9, 5.5), (12.0, 18.4, 4.0)] {
        let [most, least] = stands(&stock, LOW + from, LOW + to);
        assert!(least >= radius + 0.199 && most < radius + 0.31, "{from}: {least} to {most}");
    }
    // Before the mill's edge and past it the bar is as it was, its corners too.
    for column in (0..((LOW - 2.0 * R) / CELL) as usize - 1).chain(((LOW + 20.0) / CELL) as usize + 1..map.nx) {
        assert!((0..map.ny).all(|row| stock.at(column, row) == bar.at(column, row)), "{column}");
    }
    let tools: HashMap<u32, Tool> = file.program.tools.iter().map(|t| (t.number, t.tool.clone())).collect();
    let (mut going, mut most) = (bar.clone(), 0.0f64);
    for pass in moves.chunk_by(|a, b| a.rapid == b.rapid).filter(|pass| !pass[0].rapid) {
        let before = going.clone();
        crate::around::run_meaning(&mut going.cutting(), pass, &tools, 1800.0, None, None);
        for column in 0..map.nx {
            most = corners.iter().map(|row| before.at(column, *row) - going.at(column, *row)).fold(most, f64::max);
        }
    }
    assert!(most > 0.5 && most < 0.62 * 1.25 + 0.03, "{most}");
}

#[test]
fn the_corners_of_a_square_bar_are_roughed_below_a_quarter_turn() {
    corners_are_roughed(90.0);
}

#[test]
fn the_corners_of_a_square_bar_are_roughed_below_three_quarter_turns() {
    corners_are_roughed(270.0);
}

#[test]
fn the_corners_of_a_square_bar_are_roughed_at_a_slant() {
    corners_are_roughed(37.3);
}
