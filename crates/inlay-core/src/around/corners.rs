//! The lines straight at the corners of a rectangular bar, which lie between
//! the steps round it, and what no cut has come near: there the bar is known
//! outright, and not to within half a cell.

use super::cutting::Gaps;
use super::{out, Around};
use crate::views::walk::SLIVER;

impl Around {
    /// The number of a line by its place: those of the map, then the corners'.
    #[inline]
    pub(super) fn number(&self, index: usize) -> f32 {
        let of_map = self.map.z.len();
        if index < of_map { self.map.z[index] } else { self.corners[index - of_map] }
    }

    /// The numbers of the lines at the corners, a row for each corner.
    pub(crate) fn corners(&self) -> &[f32] {
        &self.corners
    }

    /// How many rows there are, those of the corners with them.
    pub(super) fn rows(&self) -> usize {
        self.directions.len()
    }

    /// The numbers of a row, one of a corner too.
    pub(super) fn numbers(&self, row: usize) -> &[f32] {
        let (nx, ny) = (self.map.nx, self.map.ny);
        if row < ny { &self.map.z[row * nx..][..nx] } else { &self.corners[(row - ny) * nx..][..nx] }
    }

    pub(super) fn numbers_mut(&mut self, row: usize) -> &mut [f32] {
        let (nx, ny) = (self.map.nx, self.map.ny);
        if row < ny { &mut self.map.z[row * nx..][..nx] } else { &mut self.corners[(row - ny) * nx..][..nx] }
    }

    /// The direction of a row of a corner, degrees from 0 up to 360.
    pub(super) fn corner_direction(&self, row: usize) -> f64 {
        let [s, c] = self.directions[row];
        s.atan2(c).to_degrees().rem_euclid(360.0)
    }

    /// Whether no cut has come within a cell of where a line ends: neither the
    /// line nor one that ends so near it is shorter than the uncut bar's, or has
    /// one of `gaps` in it.
    pub(super) fn untouched(&self, gaps: &Gaps, index: usize) -> bool {
        let (nx, ny) = (self.map.nx, self.map.ny);
        let (i, row) = (index % nx, index / nx);
        let whole = |row: usize| {
            let columns = i.saturating_sub(1)..(i + 2).min(nx);
            columns.into_iter().all(|i| self.number(row * nx + i) >= self.whole[row] - SLIVER as f32 && !gaps.any(row * nx + i))
        };
        // The lines come nearer together towards the axis.
        let step = std::f64::consts::TAU / ny as f64;
        let near = (self.map.cell / (out(self.sweeps, self.whole[row]) * step)).ceil().min(ny as f64) as i64;
        let at = self.direction(row) * ny as f64 / 360.0;
        whole(row) && (at.floor() as i64 - near..=at.ceil() as i64 + near).all(|k| whole(k.rem_euclid(ny as i64) as usize))
    }
}
