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

use crate::turn::Lie;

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
/// them along X and Y: 0 along an axis the lie keeps as the first lie had
/// it, the grid's offset along one it reverses. A lie that does not keep the
/// edges along X and Y (a quarter turn, not built) starts at 0.
pub fn start(lie: Lie, size: [f64; 3], cell: f64, [nx, ny]: [usize; 2]) -> [f64; 2] {
    let [w, h, _] = lie.size(size);
    let (x, y) = lie.plan_flips().unwrap_or((false, false));
    [if x { offset(w, cell, nx) } else { 0.0 }, if y { offset(h, cell, ny) } else { 0.0 }]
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
