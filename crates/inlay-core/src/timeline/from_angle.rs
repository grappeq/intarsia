//! The stock at a point of the list, whole, and in a list with a slant seen
//! with the bar turned to any angle.
//!
//! The pictures a [`super::Timeline`] holds are of the stock as it lies at
//! each point, thinned. What is seen from another angle is worked out from the
//! whole stock when it is asked for (`crate::views::by_angle`), which costs
//! about what a turn there costs, and so is kept by nobody.

use std::rc::Rc;

use super::{keys_of, taken_through, Cache, DISPLAY_CELLS};
use crate::against::Grid;
use crate::axis::Angle;
use crate::parts::Parts;
use crate::project::Project;
use crate::sim::HeightMap;
use crate::timeline::Workpiece;
use crate::turn::Rotation;

/// The stock seen from above with the bar turned to an angle, thinned as the
/// list's pictures are: X to the right and Y to the back from the lower left
/// corner of the bar as it is seen so.
#[derive(Debug, Clone, PartialEq)]
pub struct SeenAtAngle {
    pub angle: Angle,
    /// Row by row from the first cell, `nx` by `ny`: per cell the lowest of
    /// its block, mm below the highest the uncut bar reaches at the angle,
    /// `-thickness` where the material is open.
    pub heights: Vec<f32>,
    pub nx: usize,
    pub ny: usize,
    /// The size of a cell, mm, the list's, and where the first begins: its
    /// middle is at `start + cell / 2`.
    pub cell: f64,
    pub start: [f64; 2],
    /// How high the uncut bar stands at the angle, mm.
    pub thickness: f64,
    /// The rotation of the first lie into how the bar lies at the angle.
    pub rotation: Rotation,
}

/// The stock at point `at` of the list of `project` (0 the fresh stock, `n`
/// after step `n`) seen with the bar turned to `angle`, whatever angle it is
/// at there. None for a list not laid from the axis, whose faces the list's
/// pictures show, and for a point the list does not have.
///
/// At the angle the bar is at, the stock's own heights; at any other what a
/// turn there now would bring up: by a box seen across more material than
/// stands, never less.
///
/// `cache` as [`super::wood_before`] takes it: where it holds the stock at that
/// point, as it does of the last steps of a list that was taken through and of
/// the point asked of last, nothing is built or cut.
pub fn seen_at_angle(project: &Project, at: usize, angle: Angle, cache: &mut Cache, parts: &Parts) -> Option<SeenAtAngle> {
    if at > project.steps.len() || !crate::turn::laid_from_the_axis(project) {
        return None;
    }
    let seen = stock_at(project, at, cache, parts)?.seen_at(angle)?;
    let grid = Grid::of(project)?;
    let stride = grid.nx.max(grid.ny).div_ceil(DISPLAY_CELLS).max(1);
    let (heights, nx, ny) = thinned(&seen.map, stride);
    Some(SeenAtAngle {
        angle,
        heights,
        nx,
        ny,
        cell: seen.map.cell * stride as f64,
        start: seen.map.start,
        thickness: seen.thickness,
        rotation: seen.lying.rotation(),
    })
}

/// The stock at point `at` of the list, whole: from `cache`, or taken through
/// the steps up to there, going on from what it holds. None where the stock
/// cannot be worked out.
pub(super) fn stock_at(project: &Project, at: usize, cache: &mut Cache, parts: &Parts) -> Option<Rc<Workpiece>> {
    let Some(last) = at.checked_sub(1) else {
        return Some(Rc::new(Workpiece::first(project, Grid::of(project)?, false, 1)));
    };
    let key = *keys_of(project, parts).keys.get(last)?;
    let kept = |cache: &Cache| cache.outcomes.get(&key).and_then(|outcome| outcome.after.clone());
    if let Some(stock) = kept(cache) {
        return Some(stock);
    }
    // The fresh stock as it was checked stays.
    let first = cache.first.take();
    let gone = taken_through(project, cache, None, parts, at);
    cache.first = first.or(cache.first.take());
    gone.ok()?;
    kept(cache)
}

/// The lowest of each block of `stride` by `stride` cells, as the list's
/// pictures have it, and how many blocks there are each way.
fn thinned(map: &HeightMap, stride: usize) -> (Vec<f32>, usize, usize) {
    let (nx, ny) = (map.nx.div_ceil(stride), map.ny.div_ceil(stride));
    let mut lowest = vec![f32::INFINITY; nx * ny];
    for (j, row) in map.z.chunks(map.nx).enumerate() {
        for (i, z) in row.iter().enumerate() {
            let block = &mut lowest[j / stride * nx + i / stride];
            *block = block.min(*z);
        }
    }
    (lowest, nx, ny)
}

#[cfg(test)]
mod tests;
