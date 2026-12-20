//! The one sheet: every side of the material is cut on one grid of cells.
//!
//! The grid of the first lie starts at the material's lower left corner as
//! it first lay, and has as many cells along each axis as the size rounds to
//! ([`crate::sim::cells_along`]), so it ends up to half a cell short of the
//! far edge, or past it: by `e = length - n · cell`. A lie that reverses an
//! axis against the first lie has that far edge at its low end, so its grid
//! starts at `e` along that axis, in the frame the material lies in: its cell
//! `i` is then exactly cell `n - 1 - i` of the first lie, and a cell seen
//! from the other face is the very same cell, not the nearest one. Two turns
//! about one axis bring the start back to 0. Where the size is a whole number
//! of cells, `e` is 0 to the bit, and every grid starts at 0.
//!
//! What turns a cell into millimetres, or millimetres into a cell, reads the
//! start: [`middle`] and [`cells_from`]. With the start at 0 both give the
//! very bits they gave without it.
//!
//! **In three directions** ([`Block`]): the cells of every view are faces of
//! one block of cubes, `cell` mm each way, fixed in the material: as many
//! along its width, depth and thickness as each rounds to, counted from its
//! left edge, its front edge and the face first up as it first lay. A lie's
//! grid starts at 0 along an axis of the lie that runs from the block's own
//! end of it, and at the block's offset along one that runs towards it; the
//! same of the upright, counted down from the face up ([`Lying`]). So a cell
//! of any lie is a column of whole cubes, and a cube is the same piece of
//! material in every view: spun a quarter round, a view's columns are the
//! rows of the view before.

use crate::sim::cells_along;
use crate::turn::Lie;

/// The material as a block of cubes of `cell` mm each way, fixed in it: `n`
/// along its width, depth and thickness as it first lay (`size`), counted
/// from its left edge, its front edge and the face first up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Block {
    pub cell: f64,
    pub size: [f64; 3],
    pub n: [usize; 3],
}

/// A view's grid on the [`Block`], the material lying as one lie has it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lying {
    /// The cells along the lie's X and Y.
    pub n: [usize; 2],
    /// Where the grid starts along X and Y, mm, in the frame the material
    /// lies in.
    pub start: [f64; 2],
    /// Along the upright: how many cubes stand from the face up to the face
    /// underneath, and how far below the face up the first cube's upper face
    /// lies, mm. The cubes' faces lie at heights `-(down + k · cell)`, `k`
    /// from 0 to `layers`, as the lie counts heights: 0 on the face up.
    pub layers: usize,
    pub down: f64,
}

impl Lying {
    /// The height of the `k`-th face of the cubes down from the face up, on
    /// cubes of `cell` mm: see [`Lying::down`].
    pub fn face(&self, cell: f64, k: usize) -> f64 {
        -(self.down + k as f64 * cell)
    }
}

impl Block {
    /// The block of a material `size` large as it first lay, on cubes of
    /// `cell` mm: as many along each side as the side rounds to.
    pub fn of(size: [f64; 3], cell: f64) -> Block {
        Block { cell, size, n: size.map(|length| cells_along(length, cell)) }
    }

    /// The block whose grid, the material lying as `lie`, is `nx` by `ny`
    /// cells: as [`Block::of`] along the upright, those along the two axes
    /// the lie has level.
    pub fn seen(size: [f64; 3], cell: f64, lie: Lie, [nx, ny]: [usize; 2]) -> Block {
        let mut block = Block::of(size, cell);
        let axes = Block::axes(lie);
        (block.n[axes[0].0], block.n[axes[1].0]) = (nx, ny);
        block
    }

    /// For the lie's X, its Y and its upright counted down from the face up,
    /// the axis of the block each runs along, and whether it runs from the
    /// block's own end of it: right from the left edge, back from the front
    /// edge, down from the face first up.
    pub(crate) fn axes(lie: Lie) -> [(usize, bool); 3] {
        const OWN: [i8; 3] = [1, 1, -1];
        let m = lie.rotation();
        let of = |d: [i8; 3]| {
            let k = (0..3).find(|&k| d[k] != 0).unwrap_or(0);
            (k, d[k] == OWN[k])
        };
        [of(m[0]), of(m[1]), of(m[2].map(|v| -v))]
    }

    /// The grid of the view of `lie` on the block: see [`Lying`].
    pub fn lying(&self, lie: Lie) -> Lying {
        let [x, y, z] = Block::axes(lie);
        let start = |(k, from): (usize, bool)| if from { 0.0 } else { offset(self.size[k], self.cell, self.n[k]) };
        Lying { n: [self.n[x.0], self.n[y.0]], start: [start(x), start(y)], layers: self.n[z.0], down: start(z) }
    }

    /// The cube of the block that cell `i`, `j` of the grid of `lie` holds,
    /// `k` cubes down from the face up: its place along the width, the
    /// depth and the thickness, counted as the block counts them. For the
    /// tests, which hold views cube by cube.
    #[cfg(test)]
    pub fn cube(&self, lie: Lie, [i, j, k]: [usize; 3]) -> [usize; 3] {
        let mut out = [0; 3];
        for ((axis, from), c) in Block::axes(lie).into_iter().zip([i, j, k]) {
            out[axis] = if from { c } else { self.n[axis] - 1 - c };
        }
        out
    }
}

/// Less than this, mm, is no offset: what `n · cell` rounds off of a size
/// that is a whole number of cells.
const CRUMB: f64 = 1e-9;

/// How far a grid of `n` cells of `cell` mm ends short of `length`, mm:
/// negative where it runs past it. Exactly 0 where the length is a whole
/// number of cells.
pub fn offset(length: f64, cell: f64, n: usize) -> f64 {
    let e = length - n as f64 * cell;
    if e.abs() < CRUMB {
        0.0
    } else {
        e
    }
}

/// Where the grid of a material `size` large as it first lay starts, along
/// X and Y in the frame it lies in as `lie`, on cells of `cell` mm, `n` of
/// them along its width and its depth as it first lay: 0 along an axis that
/// runs from the block's own end, the grid's offset along one that runs
/// towards it ([`Block::lying`]). For the tests, which hold each stock's
/// start to it.
#[cfg(test)]
pub fn start(lie: Lie, size: [f64; 3], cell: f64, n: [usize; 2]) -> [f64; 2] {
    Block::seen(size, cell, Lie::FIRST, n).lying(lie).start
}

/// The middle of cell `i` of a grid of `cell` mm that starts at `start`.
#[inline]
pub fn middle(start: f64, cell: f64, i: usize) -> f64 {
    start + (i as f64 + 0.5) * cell
}

/// Where `v` lies on a grid of `cell` mm that starts at `start`, in cells
/// from its start: cell `i` holds from `i` up to `i + 1`.
#[inline]
pub fn cells_from(start: f64, cell: f64, v: f64) -> f64 {
    (v - start) / cell
}

#[cfg(test)]
mod tests;
