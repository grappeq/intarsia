//! Which triangles of a part are those of a shape of the drawing: a shape is
//! an area seen from above and says no triangles.

use crate::finish::fence::Fence;
use crate::finish::kernel::Kernel;
use crate::finish::path::{less, size};
use crate::finish::surface::facing;
use crate::geom::{Point, Region};
use crate::model::{upright, Triangle};

/// How far outside a face's own heights a place of it may be read, mm.
const HEIGHT: f64 = 0.01;

/// The ball that asks whether a place is seen from above, mm.
const THIN: f64 = 1e-3;

/// How far apart a triangle is looked at, mm, and in how many rows at most.
const EVERY: f64 = 0.25;
const ROWS: f64 = 60.0;

/// Those of `part` whose middles lie inside `own` and in none of `others`.
pub fn inside(part: &[Triangle], own: &[Region], others: &[Region]) -> Vec<usize> {
    let (own, others) = (Fence::new(own), Fence::new(others));
    let is = |t: &Triangle| own.inside(middle(t)) && !others.inside(middle(t));
    (0..part.len()).filter(|&i| is(&part[i])).collect()
}

/// Those of `part` that a face makes whose area seen from above is `area`,
/// between the heights `low` and `high`: each that does not stand upright and
/// is seen from above somewhere in the area at such a height. One that runs on
/// under something, or out of the area, is taken whole.
pub fn seen_in(part: &[Triangle], area: &[Region], low: f64, high: f64) -> Vec<usize> {
    let Some(thin) = Kernel::new(part, THIN) else { return Vec::new() };
    let fence = Fence::new(area);
    let (low, high) = (low - HEIGHT, high + HEIGHT);
    let points = || area.iter().flat_map(Region::rings).flatten();
    let least = points().fold([f64::INFINITY; 2], |m, p| [m[0].min(p[0]), m[1].min(p[1])]);
    let most = points().fold([f64::NEG_INFINITY; 2], |m, p| [m[0].max(p[0]), m[1].max(p[1])]);
    let may = |t: &Triangle| {
        let over = |i: usize, from: f64, to: f64| t.iter().any(|p| p[i] >= from) && t.iter().any(|p| p[i] <= to);
        over(0, least[0], most[0]) && over(1, least[1], most[1]) && over(2, low, high)
    };
    let picked = |t: &Triangle| {
        if !may(t) || upright(t) {
            return false;
        }
        let Some(face) = facing(t) else { return false };
        let is = |s: f64, w: f64| {
            let [x, y, z] = [0, 1, 2].map(|i| t[0][i] + s * (t[1][i] - t[0][i]) + w * (t[2][i] - t[0][i]));
            (low..=high).contains(&z)
                && fence.inside([x, y])
                && thin.tip(x, y).is_none_or(|tip| tip <= z + HEIGHT + 2.0 * THIN / face[2])
        };
        if is(1.0 / 3.0, 1.0 / 3.0) {
            return true;
        }
        let long = (0..3).map(|i| size(less(t[(i + 1) % 3], t[i]))).fold(0.0, f64::max);
        let rows = (long / EVERY).ceil().clamp(2.0, ROWS) as usize;
        (0..rows).any(|a| {
            (0..rows - a).any(|b| is((a as f64 + 1.0 / 3.0) / rows as f64, (b as f64 + 1.0 / 3.0) / rows as f64))
        })
    };
    (0..part.len()).filter(|&i| picked(&part[i])).collect()
}

fn middle(t: &Triangle) -> Point {
    [0, 1].map(|i| (t[0][i] + t[1][i] + t[2][i]) / 3.0)
}
