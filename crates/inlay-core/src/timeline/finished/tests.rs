//! The marks of material left on an upright wall: what the next moves take of
//! them, and where they lie once the material is spun.

use super::*;
use crate::turn::{Axis, Turn};

const RADIUS: f64 = 1.5;

/// A wall at `at` that looks out at `angle` degrees, with 0.4 mm left on it at
/// 3 mm below the stock's top.
fn wall(at: [f64; 2], angle: f64) -> Group {
    let (sin, cos) = angle.to_radians().sin_cos();
    let mark = Mark { at, most: 0.4, area: 0.2, part: -3.0, stands: -3.0, up: 0.0, out: [cos, sin], cell: 0.0 };
    let mut left = Marks::new();
    add(&mut left, SQUARE, mark);
    Group { step: "f".into(), model: 1, lying: Lying::FIRST, stretch: 0, side: SQUARE, least: 0.02, left, cut: Marks::new() }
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
    group.left.values().next().map(|mark| mark.most)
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
