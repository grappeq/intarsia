//! What stands of the stock at the end of a list that turns the material,
//! cell by cell, every view counted: what still joins a part and what is
//! left of a tab read it.
//!
//! The face underneath is brought into the frame of the side up by the
//! cell-to-cell rule of the views, which finds a cut from the other side
//! where it is to within half a cell, under one cell. Where the stock's size
//! is not a whole number of cells, two cuts that meet from both sides then
//! leave a sliver one cell wide along their edges, cut from one face only,
//! that the material does not have. So a cell that is cut from a face and
//! lies beside an open cell is not taken to stand here: it is what the
//! mirror's half cell leaves, or one cell off the edge of material that goes
//! on, which says nothing of what holds.

use crate::sim::THROUGH;
use crate::timeline::Workpiece;

/// A face has cut a cell where the stock stands more than this below it, mm.
const HAIR: f32 = 1e-4;

/// The stock at the end, in the frame of the side up.
pub(crate) struct Stands<'a> {
    z: &'a [f32],
    under: &'a [f32],
    t: f32,
    pub nx: usize,
    pub ny: usize,
    pub cell: f64,
}

impl<'a> Stands<'a> {
    /// Of a stock after a turn; None before.
    pub(crate) fn of(stock: &'a Workpiece) -> Option<Stands<'a>> {
        let (under, t) = stock.underside()?;
        let map = &stock.map;
        Some(Stands { z: &map.z, under, t, nx: map.nx, ny: map.ny, cell: map.cell })
    }

    /// How thick the material is at cell `c`: its top less its underside.
    pub(crate) fn thick(&self, c: usize) -> f32 {
        self.z[c] - self.under[c]
    }

    /// Whether cell `c` is open by every view.
    pub(crate) fn open(&self, c: usize) -> bool {
        self.thick(c) <= THROUGH as f32
    }

    /// Whether either face has cut cell `c`.
    fn cut(&self, c: usize) -> bool {
        self.z[c] < -HAIR || self.under[c] > -self.t + HAIR
    }

    /// Whether material stands at cell `c`, as what holds is read: not open,
    /// and not a cell cut from a face beside an open one (see the module's
    /// notes).
    pub(crate) fn stands(&self, c: usize) -> bool {
        !self.open(c) && !(self.cut(c) && self.beside(c).any(|n| self.open(n)))
    }

    /// The four cells beside cell `c`, those on the grid.
    pub(crate) fn beside(&self, c: usize) -> impl Iterator<Item = usize> {
        beside(c, self.nx, self.ny)
    }

    /// The middle of cell `c`, mm, in the frame of the side up.
    pub(crate) fn centre(&self, c: usize) -> [f64; 2] {
        [((c % self.nx) as f64 + 0.5) * self.cell, ((c / self.nx) as f64 + 0.5) * self.cell]
    }
}

/// The four cells beside cell `c` of a grid `nx` by `ny`, those on it.
pub(crate) fn beside(c: usize, nx: usize, ny: usize) -> impl Iterator<Item = usize> {
    let (i, j) = (c % nx, c / nx);
    [(i > 0).then(|| c - 1), (i + 1 < nx).then(|| c + 1), (j > 0).then(|| c - nx), (j + 1 < ny).then(|| c + nx)].into_iter().flatten()
}
