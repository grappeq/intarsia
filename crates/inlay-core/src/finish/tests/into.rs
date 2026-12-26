//! How deep a move goes into the part, against shapes whose answer is known.

use super::parts::{drawn_out, irregular, less, nearest, seen, size, Chance, Put};
use crate::finish::into::{into, Into};
use crate::finish::kernel::Kernel;
use crate::model::Triangle;
use crate::toolpath::P3;

const RADIUS: f64 = 1.5;

fn deepest(part: &[Triangle], from: P3, to: P3, least: f64) -> Option<Into> {
    let kernel = Kernel::new(part, RADIUS).unwrap();
    let mut worst: Option<Into> = None;
    into(&kernel, RADIUS, from, to, least, |found| {
        assert!(found.depth >= least && found.area > 0.0, "{found:?}");
        if worst.is_none_or(|w| found.depth > w.depth) {
            worst = Some(found);
        }
    });
    worst
}

/// A floor, a slope up from it at 0 of so many degrees, and a floor on top.
fn slope(degrees: f64) -> Vec<Triangle> {
    let far = 6.0 / degrees.to_radians().tan();
    drawn_out(&[[-8.0, 0.0], [0.0, 0.0], [far, 6.0], [far + 8.0, 6.0]], 8.0)
}

/// A pass too low over a slope is in it by the cosine of that, square to the
/// slope, whichever way the pass and the part lie; and one that is not too low
/// is not in it.
#[test]
fn a_low_pass_over_a_slope_is_as_deep_as_it_is_low_square_to_the_slope() {
    for degrees in [5.0_f64, 30.0, 60.0, 80.0] {
        for turn in [0.0, 27.0, 90.0] {
            let put = Put(turn, [3.0, -2.0]);
            let part = put.part(&slope(degrees));
            let (sin, cos) = degrees.to_radians().sin_cos();
            // The ball on the slope at a height of 2 to 3.5 along it, and
            // across it.
            let on = |up: f64, y: f64, low: f64| {
                let at = put.at(up / degrees.to_radians().tan() - RADIUS * sin, y);
                [at[0], at[1], up + RADIUS * cos - RADIUS - low]
            };
            for (from, to) in [((2.6, -3.0), (3.5, 2.0)), ((3.0, -3.0), (3.0, 3.0))] {
                let found = |low: f64| deepest(&part, on(from.0, from.1, low), on(to.0, to.1, low), 0.004);
                assert_eq!(found(-1e-5), None, "{degrees} at {turn}");
                let deep = found(0.05).unwrap();
                assert!((deep.depth - 0.05 * cos).abs() < 1e-4, "{degrees} at {turn}: {deep:?}");
                // It is a place of the part.
                assert!(nearest(deep.at, &part) < 1e-9, "{degrees} at {turn}: {deep:?}");
            }
        }
    }
}

/// A tool a hundredth in the side of a tall wall is a hundredth deep and not as
/// deep as the wall is high, also with the ball's middle far under its top;
/// past its own radius in the wall there is no way out but up.
#[test]
fn a_tool_in_a_walls_side_is_as_deep_as_it_is_in_it() {
    // A floor and a wall 9 high at 0.
    let part = Put(31.0, [0.0, 0.0]).part(&drawn_out(&[[-8.0, 0.0], [0.0, 0.0], [0.0, 9.0], [8.0, 9.0]], 6.0));
    let at = |x: f64, y: f64| {
        let p = Put(31.0, [0.0, 0.0]).at(x, y);
        [p[0], p[1], 0.001]
    };
    let kernel = Kernel::new(&part, RADIUS).unwrap();
    for deep in [0.01, 0.3, 1.2] {
        let (from, to) = (at(deep - RADIUS, -2.0), at(deep - RADIUS, 2.0));
        assert!(kernel.deepest(from, to).unwrap().into > 7.0);
        let found = deepest(&part, from, to, 0.005).unwrap();
        assert!((found.depth - deep).abs() < 1e-5, "{deep}: {found:?}");
    }
    assert!(deepest(&part, at(1.0, -2.0), at(1.0, 2.0), 0.005).unwrap().depth > 8.9);
    assert_eq!(deepest(&part, at(-RADIUS - 1e-5, -2.0), at(-RADIUS - 1e-5, 2.0), 0.005), None);
}

/// Over parts of every kind: what is said is never more than the way up, and
/// as deep as the ball is by its distance from each triangle, at places thrown
/// along the move.
#[test]
fn it_is_as_deep_as_the_distances_to_the_triangles_say() {
    let mut chance = Chance(5);
    let mut met = 0;
    for (name, part) in irregular() {
        let kernel = Kernel::new(&part, RADIUS).unwrap();
        let [x0, y0, x1, y1] = seen(&part, 0.0);
        for _ in 0..40 {
            let mut at = || [x0 + chance.next() * (x1 - x0), y0 + chance.next() * (y1 - y0)];
            let (a, b) = (at(), at());
            let low = 0.3 * chance.next();
            let (Some(za), Some(zb)) = (kernel.tip(a[0], a[1]), kernel.tip(b[0], b[1])) else { continue };
            // A short way of it, that the most of is known along.
            let to = [0, 1].map(|i| a[i] + 0.03 * (b[i] - a[i]));
            let (from, to) = ([a[0], a[1], za - low], [to[0], to[1], za + 0.03 * (zb - za) - low]);
            let Some(found) = deepest(&part, from, to, 0.01) else { continue };
            let up = kernel.deepest(from, to).unwrap().into;
            assert!(found.depth <= up + 1e-6, "{name}: {found:?} and {up}");
            for t in [0.0, 0.25, 0.5, 0.75, 1.0] {
                let tip = [0, 1, 2].map(|i| from[i] + t * (to[i] - from[i]));
                let middle = [tip[0], tip[1], tip[2] + RADIUS];
                let ball = RADIUS - nearest(middle, &part);
                // The ball alone, where its middle is outside: no deeper.
                if kernel.tip(tip[0], tip[1]).is_some_and(|z| z - tip[2] < RADIUS / 2.0) && size(less(from, to)) < 0.5 {
                    assert!(found.depth >= ball.min(kernel.tip(tip[0], tip[1]).unwrap() - tip[2]) - 1e-6, "{name}: {found:?}, and the ball is {ball}");
                    met += 1;
                }
            }
        }
    }
    assert!(met > 200, "{met}");
}
