//! The grid of a stock that a list turns to slants as well as to lies.

use super::{Grid, FINEST_CELL, MOST_CELLS};
use crate::axis::BarShape;
use crate::sim::{cells_along, HeightMap};
use crate::turn::Lying;

impl Grid {
    /// As [`Grid::of_lies`], for a list that lies as `lyings`, a slant among
    /// them or none, of a stock whose section is `shape`: the cell for the
    /// largest the first lie or any of `lyings` is seen from above, so that
    /// no view holds more cells than about [`MOST_CELLS`]. With no slant
    /// among them the grid [`Grid::of_lies`] gives, to the bit.
    ///
    /// Its cells across are those of the stock as it first lies. How the
    /// cells of a view at a slant lie is not said here.
    pub fn of_lyings(size: [f64; 3], shape: BarShape, lyings: impl IntoIterator<Item = Lying>) -> Grid {
        let cell_of = |[a, b, _]: [f64; 3]| HeightMap::cell_for(a, b, MOST_CELLS, FINEST_CELL);
        let cell = lyings.into_iter().map(|lying| cell_of(lying.size(size, shape))).fold(cell_of(size), f64::max);
        Grid { cell, nx: cells_along(size[0], cell), ny: cells_along(size[1], cell), start: [0.0; 2] }
    }
}

#[cfg(test)]
mod tests;
