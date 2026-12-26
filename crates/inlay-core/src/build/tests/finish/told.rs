//! What the check of a finishing step's file found, told where it is and as long
//! as it is there: with the material spun on the bed after it, with a second
//! finishing beside it, and with two parts in one step.

use super::checked::{block, point, says, small, step, without, List, LEAVES};
use super::file::hill_block;
use super::*;
use crate::finish_step::Along;
use crate::toolpath::{Move, P3};
use crate::turn::{Axis, Face, Turn};

/// Turns by hand, one after another, each about an axis by an angle.
fn turned(by: &[(Axis, u16)]) -> Vec<Step> {
    let one = |(i, &(about, angle)): (usize, &(Axis, u16))| {
        let mut step = crate::turn::tests::turn(&format!("t{i}"), about);
        step.task = Task::Turn(Turn::by(about, angle));
        step
    };
    by.iter().enumerate().map(one).collect()
}

/// A slope that falls one way, not the same from its other side.
fn slope() -> Vec<Triangle> {
    block(&[[-12.0, 2.0], [-4.0, 2.0], [5.0, 5.0], [12.0, 5.0]])
}

/// The passes near one place are left out and the start of the file cuts in by
/// 0.05 mm, and then the material is spun so that the same face is up in
/// another lie: both are told at the end, and in the check after the last turn,
/// where they are on the drawing.
fn told_after(by: &[(Axis, u16)], wide: f64) {
    let mut list = List::of(&slope(), 17.3, small(Along::X, false, 0.02), wide);
    list.p.steps.extend(turned(by));
    let right = list.run();
    assert_eq!((right.models[0].end.left_sloped, right.models[0].end.cut_into), (None, None), "{by:?}");
    let middle = point(&right, "f", 0.5);
    let t = list.made_wrong("", move |i, _, to| {
        without(middle[1], 0.3)(i, 0, to);
        if i < 40 {
            to[2] -= 0.05;
        }
    });
    let its = &t.models[0];
    let side = its.turned.sides.iter().rev().find_map(|side| side.end.filter(|_| side.face == Some(Face::Top))).unwrap();
    let last = t.steps.last().unwrap().against[0].held;
    for end in [its.end, side, last] {
        let left = end.left_sloped.unwrap_or_else(|| panic!("{by:?}: {end:?}"));
        assert!(left.most > 0.045 && (left.at[1] - middle[1]).abs() < 0.7, "{by:?}: {left:?}, not at {middle:?}");
        assert!((0.02..0.0501).contains(&end.cut_into.unwrap().most), "{by:?}: {end:?}");
    }
}

#[test]
fn what_is_left_is_told_after_half_a_turn_on_the_bed() {
    told_after(&[(Axis::Z, 180)], 0.0);
}

#[test]
fn what_is_left_is_told_after_a_quarter_turn_on_the_bed_of_a_large_board() {
    told_after(&[(Axis::Z, 90)], 333.37);
}

#[test]
fn what_is_left_is_told_after_a_turn_over_x_and_one_over_y() {
    told_after(&[(Axis::X, 180), (Axis::Y, 180)], 333.37);
}

/// Spun, and gone over again: what the first left is gone and is not told, at
/// the second step or at the end.
#[test]
fn what_a_step_after_the_spin_takes_is_not_told() {
    let mut list = List::of(&slope(), 17.3, small(Along::X, false, 0.02), 333.37);
    list.p.steps.extend(turned(&[(Axis::Z, 180)]));
    let mut again = finishing("g", list.p.steps[0].region_ids.clone());
    again.task = Task::Finish(small(Along::Y, false, 0.01));
    list.p.steps.push(again);
    let middle = point(&list.run(), "f", 0.5);
    let t = list.made_wrong("ridge of 0.02", without(middle[1], 0.3));
    let held = |id: &str| step(&t, id).against[0].held.left_sloped;
    assert!(held("f").unwrap().most > 0.045 && held("t0").unwrap().most > 0.045);
    assert_eq!((held("g"), t.models[0].end.left_sloped), (None, None));
}

/// Two slopes either side of a narrow flat, each finished by a step of its own, on
/// a board so large that one square of the marks lies over both: the first leaves
/// some tenths on its slope, the second less on the other. The more is told.
#[test]
fn a_later_step_that_leaves_less_beside_it_does_not_hide_the_more() {
    let roof = block(&[[-12.0, 2.0], [-0.1, 11.0], [0.1, 11.0], [12.0, 2.0]]);
    // The part lies 15 mm in: its ridge three quarters into a square of the marks.
    let (ridge, square) = (27.0, 27.0 / 9.75);
    let (p, parts, faces, _) = on_faces(&roof, 12.0, &["t-endmill"], to(0.0));
    let middle = |id: u32| {
        let ring = &p.design.as_ref().unwrap().regions.iter().find(|r| r.id == id).unwrap().outer;
        ring.iter().map(|q| q[0]).sum::<f64>() / ring.len() as f64
    };
    let on = |right: bool| -> Vec<u32> { faces.iter().copied().filter(|&id| (middle(id) > ridge) == right).collect() };
    let (left, right) = (on(false), on(true));
    assert_eq!((left.len(), right.len()), (1, 1));
    let mut p = finished(&p, false);
    let design = p.design.as_mut().unwrap();
    (design.width, design.height) = (square * 100_000.0_f64.sqrt(), square * 100_000.0_f64.sqrt());
    of(&mut p).task = Task::Finish(small(Along::Y, false, 0.02));
    of(&mut p).region_ids = left;
    let mut second = finishing("g", right);
    second.task = Task::Finish(small(Along::Y, false, 0.01));
    p.steps.push(second);
    let mut list = List::with(p, parts, &roof);
    list.run();
    list.cache.alter_finishing(|built| {
        let first = built.notes.iter().any(|n| n.contains("ridge of 0.02"));
        for m in &mut built.program.moves {
            let Move::Feed { to, .. } = m else { continue };
            // A pass runs straight, so its ends are all of it.
            let raised = if first { ridge - 2.2..ridge - 0.7 } else { ridge + 1.05..ridge + 1.5 };
            if raised.contains(&to[0]) {
                to[2] += 1.5;
            }
        }
    });
    let t = list.run();
    let of = |id: &str| step(&t, id).against[0].held.left_sloped.unwrap();
    let (first, then) = (of("f"), of("g"));
    assert!(first.most > 0.1 && says(step(&t, "g"), LEAVES).len() == 1, "{first:?} {:?}", step(&t, "g").warnings);
    assert!(then.most > 0.8 * first.most, "{then:?} hides {first:?}");
}

/// Two parts in one step, a pass left out over each, and a file that says its own
/// path leaves something on the first between passes: that is not said twice,
/// and it hides neither the other part's nor more on the first.
#[test]
fn a_warning_of_one_part_hides_none_of_another() {
    let (p, parts) = super::stock::beside(8.0);
    let mut list = List::with(p, parts, &hill_block());
    let middle = point(&list.run(), "f", 0.25)[1];
    let raise = without(middle, 0.3);
    for (says_of_first, told) in [(5.0, 1), (0.01, 2)] {
        list.cache = Cache::default();
        list.run();
        list.cache.alter_finishing(|built| {
            built.left_between = vec![(1, says_of_first)];
            for m in &mut built.program.moves {
                if let Move::Feed { to, .. } = m {
                    raise(0, 0, to);
                }
            }
        });
        let t = list.run();
        for part in &t.models {
            assert!(part.end.left_sloped.unwrap().most > 0.045, "{:?}", part.end);
        }
        let said = says(step(&t, "f"), LEAVES);
        assert_eq!(said.len(), told, "{said:?}");
        // The second part begins 38 mm along the board.
        let along = |said: &String| said.split(" at X ").nth(1).unwrap().split(' ').next().unwrap().parse::<f64>().unwrap();
        assert_eq!(said.iter().filter(|said| along(said) > 38.0).count(), 1, "{said:?}");
    }
}

/// The moves in a pocket kept 0.1 mm further from its left wall, at `wall`, than
/// the ball needs.
fn off_the_wall(wall: f64) -> impl Fn(usize, usize, &mut P3) {
    move |_, _, to| if to[2] < -2.1 && to[0] < wall + 1.6 { to[0] = wall + 1.6 }
}

/// Everything gone over, the walls too: a right file is not blamed for them. One
/// that stays 0.1 mm off a wall the roughing left material on is told of 0.1 mm
/// there, on small cells and on large ones, which show none of it; and the next
/// step that goes along it, with the material spun, takes it.
fn walls_are_asked(wide: f64) {
    let (p, parts) = down_placed(&plate_with_pocket(), placing(0.0, [21.37, 17.803]), 12.0, &["t-endmill"], to(0.3));
    let mut p = finished(&p, false);
    if wide > 0.0 {
        let design = p.design.as_mut().unwrap();
        (design.width, design.height) = (wide, wide);
    }
    of(&mut p).task = Task::Finish(small(Along::X, true, 0.02));
    p.steps.extend(turned(&[(Axis::Z, 180)]));
    let mut again = finishing("g", p.steps[0].region_ids.clone());
    again.task = Task::Finish(small(Along::Y, true, 0.03));
    p.steps.push(again);
    let mut list = List::with(p, parts, &plate_with_pocket());
    let right = list.run();
    for id in ["f", "g"] {
        assert_eq!(says(step(&right, id), LEAVES), Vec::<String>::new(), "{id}");
    }
    let wall = 21.37 + 10.0;
    let t = list.made_wrong("ridge of 0.02", off_the_wall(wall));
    assert_eq!(says(step(&t, "f"), LEAVES).len(), 1);
    assert!(step(&t, "f").warnings.iter().any(|w| w.starts_with("Leaves up to 0.1 mm of material on the faces it goes over, the most at X 31.4 ")), "{:?}", step(&t, "f").warnings);
    assert_eq!(says(step(&t, "g"), LEAVES), Vec::<String>::new());
    // The next step has taken it: what is left is as after the right file.
    assert_eq!(step(&t, "g").against[0].held, step(&right, "g").against[0].held);
    assert_eq!(t.models[0].end, right.models[0].end);
}

#[test]
fn a_wall_the_ball_stays_off_is_told_as_material_left() {
    walls_are_asked(0.0);
}

#[test]
fn a_wall_the_ball_stays_off_is_told_as_material_left_on_a_large_board() {
    walls_are_asked(900.0);
}

/// A wall the roughing cut clean has nothing on it where the cells are fine
/// enough to show it, however far the ball stays off.
#[test]
fn a_wall_cut_clean_before_is_not_told_of() {
    let mut list = List::of(&plate_with_pocket(), 0.0, small(Along::X, true, 0.02), 0.0);
    let t = list.made_wrong("", off_the_wall(21.37 + 10.0));
    assert_eq!(says(step(&t, "f"), LEAVES), Vec::<String>::new());
}
