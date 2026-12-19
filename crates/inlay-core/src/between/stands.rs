//! What stands of the stock at the end of a list that turns the material,
//! cell by cell, every view counted: what is left between the sides, what
//! still joins a part and what is left of a tab read it.
//!
//! Every side is cut on the one sheet of cells ([`crate::sheet`]): a cell
//! seen from the other face is the very same cell. So each cell is read as
//! the views hold it, its top less its underside, open where every view has
//! it open, and nothing is taken from the cells beside it. A ledge or a lip
//! one cell wide reads as thick as it is.

use crate::sim::THROUGH;
use crate::timeline::Workpiece;

/// The stock at the end, in the frame of the side up.
pub(crate) struct Stands<'a> {
    z: &'a [f32],
    under: &'a [f32],
    pub nx: usize,
    pub ny: usize,
    pub cell: f64,
    /// Where the grid's first cell begins, mm.
    start: [f64; 2],
}

impl<'a> Stands<'a> {
    /// Of a stock after a turn; None before a turn.
    pub(crate) fn of(stock: &'a Workpiece) -> Option<Stands<'a>> {
        let (under, _) = stock.underside()?;
        let map = &stock.map;
        Some(Stands { z: &map.z, under, nx: map.nx, ny: map.ny, cell: map.cell, start: map.start })
    }

    /// Of a top and an underside given cell by cell, on the grid of `part`:
    /// for the tests of the rules that read the stock.
    #[cfg(test)]
    pub(crate) fn given(z: &'a [f32], under: &'a [f32], part: &crate::against::ModelMap) -> Stands<'a> {
        let grid = part.grid();
        assert_eq!((z.len(), under.len()), (grid.nx * grid.ny, grid.nx * grid.ny));
        Stands { z, under, nx: grid.nx, ny: grid.ny, cell: grid.cell, start: grid.start }
    }

    /// The top and the underside at cell `c`.
    pub(crate) fn faces(&self, c: usize) -> (f32, f32) {
        (self.z[c], self.under[c])
    }

    /// How thick the material is at cell `c`.
    pub(crate) fn thick(&self, c: usize) -> f32 {
        self.z[c] - self.under[c]
    }

    /// Whether cell `c` is open by every view.
    pub(crate) fn open(&self, c: usize) -> bool {
        self.thick(c) <= THROUGH as f32
    }

    /// Whether material stands at cell `c`.
    pub(crate) fn stands(&self, c: usize) -> bool {
        !self.open(c)
    }

    /// Whether `part`'s map is on this grid, its start counted: its cells
    /// are these.
    pub(crate) fn fits(&self, part: &crate::against::ModelMap) -> bool {
        let grid = part.grid();
        (grid.cell, grid.nx, grid.ny, grid.start) == (self.cell, self.nx, self.ny, self.start)
    }

    /// The middle of cell `c`, mm, in the frame of the side up.
    pub(crate) fn centre(&self, c: usize) -> [f64; 2] {
        [crate::sheet::middle(self.start[0], self.cell, c % self.nx), crate::sheet::middle(self.start[1], self.cell, c / self.nx)]
    }
}

/// The four cells beside cell `c` of a grid `nx` by `ny`, those on it.
pub(crate) fn beside(c: usize, nx: usize, ny: usize) -> impl Iterator<Item = usize> {
    let (i, j) = (c % nx, c / nx);
    [(i > 0).then(|| c - 1), (i + 1 < nx).then(|| c + 1), (j > 0).then(|| c - nx), (j + 1 < ny).then(|| c + nx)].into_iter().flatten()
}
