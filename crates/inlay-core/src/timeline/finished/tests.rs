//! The marks of material left: which share a place and which do not, what the next
//! moves take of one on an upright wall, and where it lies once the material is
//! spun.

use super::*;
use crate::turn::{Axis, Turn};

const RADIUS: f64 = 1.5;
const BOARD: (f64, f64) = (100.0, 100.0);

/// A wall at `at` that looks out at `angle` degrees, with 0.4 mm left on it at
/// 3 mm below the stock's top.
fn wall(at: [f64; 2], angle: f64) -> Group {
    let (sin, cos) = angle.to_radians().sin_cos();
    group_of(&[Mark::on_wall(at, [cos, sin], 0.4, -3.0, 0.2)])
}

fn group_of(marks: &[Mark]) -> Group {
    let mut left = Marks::of_left(BOARD);
    marks.iter().for_each(|mark| left.add(*mark));
    Group { step: "f".into(), model: 1, lying: Lying::FIRST, stretch: 0, least: 0.02, left, cut: Marks::of_cuts(BOARD) }
}

/// What is left of each mark after a ball `wide` mm across goes along Y at `x`, its
/// tip at `z`.
fn along_y(group: &mut Group, wide: f64, x: f64, z: f64) -> Vec<f64> {
    let went = Segment { from: [x, 5.0, z], to: [x, 15.0, z], rapid: false, feed: 600.0, tool: 1, rpm: 12000, line: 1, turns: None };
    group.cut_by(&[went], &HashMap::from([(1, ToolProfile::ball(wide))]));
    let left = group.left.values().map(|mark| mark.most).collect();
    left
}

/// What is left after a ball goes by with its edge `off` the wall and its tip at
/// `z`, along the wall.
fn after(at: [f64; 2], angle: f64, off: f64, z: f64) -> Option<f64> {
    let (sin, cos) = angle.to_radians().sin_cos();
    let axis = [at[0] + (RADIUS + off) * cos, at[1] + (RADIUS + off) * sin];
    let end = |far: f64| [axis[0] - far * sin, axis[1] + far * cos, z];
    let mut group = wall(at, angle);
    let went = Segment { from: end(-5.0), to: end(5.0), rapid: false, feed: 600.0, tool: 1, rpm: 12000, line: 1, turns: None };
    group.cut_by(&[went], &HashMap::from([(1, ToolProfile::ball(2.0 * RADIUS))]));
    let left = group.left.values().next().map(|mark| mark.most);
    left
}

#[test]
fn a_wall_is_thinned_as_far_as_the_tool_reaches_in() {
    for angle in [0.0, 17.3, 133.0] {
        for at in [[10.0, 10.0], [21.37, 17.803]] {
            // With the ball's widest at the place or below it.
            assert_eq!(after(at, angle, 0.0, -5.0), None, "{angle}");
            // Never told as less than what stands, and by an eighth more at most.
            let some = after(at, angle, 0.1, -5.0).unwrap();
            assert!((0.1 - 1e-9..=0.1 * 8.0 / 7.0 + 1e-9).contains(&some), "{angle}: {some}");
            // Beyond what is left, or over it, nothing goes.
            assert_eq!(after(at, angle, 0.41, -5.0), Some(0.4), "{angle}");
            assert_eq!(after(at, angle, 0.0, -2.9), Some(0.4), "{angle}");
        }
    }
}

/// Spun on the bed, the place and the way out of the part go with the material.
#[test]
fn a_wall_looks_the_way_the_material_was_spun() {
    let spun = |degrees: u16| Lie::FIRST.turned(Turn::by(Axis::Z, degrees));
    let size = [75.0, 65.0, 12.0];
    let mut group = wall([10.0, 20.0], 17.3);
    let was = *group.left.values().next().unwrap();
    group.spun(spun(180), size, 1);
    let is = *group.left.values().next().unwrap();
    assert!((is.at[0] - 65.0).abs() < 1e-9 && (is.at[1] - 45.0).abs() < 1e-9, "{is:?}");
    assert!((is.out[0] + was.out[0]).abs() < 1e-9 && (is.out[1] + was.out[1]).abs() < 1e-9, "{is:?}");
    assert_eq!((is.most, is.part, group.stretch), (was.most, was.part, 1));
    group.spun(Lie::FIRST, size, 2);
    let back = *group.left.values().next().unwrap();
    assert!((back.at[0] - 10.0).abs() < 1e-9 && (back.out[1] - was.out[1]).abs() < 1e-9, "{back:?}");
}

/// A tool much narrower than what is on a wall, through the middle of it: what is
/// outside of its way stands, and so all of it is told, until that is gone too.
#[test]
fn a_narrow_tool_through_the_middle_leaves_the_outside() {
    let mut group = group_of(&[Mark::on_wall([10.0, 10.0], [1.0, 0.0], 2.0, -3.0, 0.2)]);
    // From 0.9 to 1.9 mm out: the outermost tenth stands.
    assert_eq!(along_y(&mut group, 1.0, 11.4, -5.0), [2.0]);
    // From 1.7 to 2.7 mm out, and what is left is within the first way.
    let left = along_y(&mut group, 1.0, 12.2, -5.0);
    assert!(left.len() == 1 && (0.9..=0.9 * 8.0 / 7.0).contains(&left[0]), "{left:?}");
    assert_eq!(along_y(&mut group, 1.0, 10.5, -5.0), Vec::<f64>::new());
}

/// In one square seen from above: a floor and the wall over it, a wall at two
/// heights, and either side of a thin rib. The worst of them taken, the other is
/// told still.
#[test]
fn what_is_cut_apart_shares_no_mark() {
    let at = [10.0, 10.0];
    let wall = Mark::on_wall(at, [1.0, 0.0], 0.4, -3.0, 0.2);
    let floor = Mark { at: [10.2, 10.0], most: 0.25, area: 0.1, part: -9.0, stands: -8.75, up: 1.0, ..Mark::default() };
    let below = Mark { most: 0.3, stands: 0.3, part: -8.9, ..wall };
    let behind = Mark { most: 0.3, stands: 0.3, out: [-1.0, 0.0], ..wall };
    for (other, z, stays) in [(floor, -8.0, 0.25), (below, -5.0, 0.3), (behind, -5.0, 0.3)] {
        for marks in [[wall, other], [other, wall]] {
            let mut group = group_of(&marks);
            assert_eq!(group.left.values().count(), 2, "{other:?}");
            assert_eq!(along_y(&mut group, 3.0, 11.5, z), [stays], "{other:?}");
        }
    }
}

/// Walls with more places than are kept: the stretches of height grow until there
/// are few enough, and a mark for many heights is not taken before the lowest is.
#[test]
fn many_marks_are_kept_by_longer_stretches_of_height() {
    let mut left = Marks::of_left(BOARD);
    // 20,000 squares, 20 mm high.
    for i in 0..800_000 {
        let (square, z) = (i / 40, f64::from(i % 40) * -0.5 - 0.25);
        let at = [f64::from(square % 200) * 0.5 + 0.1, f64::from(square / 200) * 0.5 + 0.1];
        left.add(Mark::on_wall(at, [1.0, 0.0], if z > -1.0 { 0.4 } else { 0.3 }, z, 0.001));
    }
    let count = left.values().count();
    assert!((50_000..=200_000).contains(&count), "{count}");
    let mut group = Group { left, ..group_of(&[]) };
    // A ball 10 mm deep along the first wall takes the marks above it alone.
    let first = |group: &Group| -> Vec<(f64, f64)> { group.left.values().filter(|m| m.at == [0.1, 20.1]).map(|m| (m.part, m.most)).collect() };
    let was = first(&group);
    assert!((was.last().unwrap().0 + 0.25).abs() < 4.0 && was.iter().any(|m| m.1 == 0.4) && was[0].0 == -19.75, "{was:?}");
    let went = Segment { from: [1.6, 15.0, -11.5], to: [1.6, 25.0, -11.5], rapid: false, feed: 600.0, tool: 1, rpm: 12000, line: 1, turns: None };
    group.cut_by(&[went], &HashMap::from([(1, ToolProfile::ball(3.0))]));
    let is = first(&group);
    assert_eq!(is, was.iter().copied().filter(|m| m.0 < -10.0).collect::<Vec<_>>());
    assert!(is.len() < was.len() && !is.is_empty(), "{is:?}");
}
