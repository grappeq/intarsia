//! How high a part really stands over a stretch of the stock, and how low it
//! goes: not at the centres of cells, as the rest of a [`super::ModelMap`]
//! has it, but the highest and the lowest of its triangles anywhere there. A
//! rib too narrow to lie under any centre, and the top of a dome between two
//! of them, are counted. Kept coarsely, a number for each tile of [`TILE`] by
//! `TILE` cells: what is read is never lower than the part, and may be of a
//! part of it up to two tiles and a cell beyond what was asked for.

use super::{Grid, Window};
use crate::model::Triangle;

/// How many cells along a side a tile has.
const TILE: usize = 4;

/// The highest and the lowest of a part in each tile of its map's window, in
/// the stock's Z, NaN where it has nothing. Each tile takes in a cell beyond
/// itself to every side, so that the part's edge past the last centre counts.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Crests {
    /// Tiles in a row.
    across: usize,
    high: Vec<f32>,
    /// Empty where the lowest is the part's bottom everywhere.
    low: Vec<f32>,
}

/// The least and the most of coordinate `axis` of a polygon.
fn span(polygon: &[[f64; 3]], axis: usize) -> (f64, f64) {
    polygon.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| (lo.min(p[axis]), hi.max(p[axis])))
}

/// What of a polygon lies from `from` to `to` along `axis`, into `out`.
fn between(polygon: &[[f64; 3]], axis: usize, [from, to]: [f64; 2], out: &mut Vec<[f64; 3]>, spare: &mut Vec<[f64; 3]>) {
    let half = |polygon: &[[f64; 3]], inside: &dyn Fn(f64) -> f64, out: &mut Vec<[f64; 3]>| {
        out.clear();
        for (k, &a) in polygon.iter().enumerate() {
            let b = polygon[(k + 1) % polygon.len()];
            let (da, db) = (inside(a[axis]), inside(b[axis]));
            if da >= 0.0 {
                out.push(a);
            }
            if (da >= 0.0) != (db >= 0.0) {
                let t = da / (da - db);
                out.push([0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t));
            }
        }
    };
    half(polygon, &|v| v - from, spare);
    half(spare, &|v| to - v, out);
}

impl Crests {
    /// Of the triangles `part` as they lie in the stock, mm above its bottom,
    /// over `window` of `grid`. `flat` where its underside is its bottom all over.
    pub(super) fn of(part: &[Triangle], grid: Grid, window: Window, thickness: f64, flat: bool) -> Crests {
        let across = window.w.div_ceil(TILE);
        let rows = window.h.div_ceil(TILE);
        let mut high = vec![f32::NAN; across * rows];
        let mut low = if flat { Vec::new() } else { high.clone() };
        if high.is_empty() {
            return Crests::default();
        }
        let (cell, tile) = (grid.cell, grid.cell * TILE as f64);
        // Where the first tile's own cells begin.
        let origin = [grid.start[0] + window.x0 as f64 * cell, grid.start[1] + window.y0 as f64 * cell];
        let reach = |axis: usize, k: usize| {
            let from = origin[axis] + k as f64 * tile;
            [from - cell, from + tile + cell]
        };
        // The tiles a stretch reaches, one more to a side than it can.
        let tiles = |axis: usize, (lo, hi): (f64, f64), n: usize| {
            let first = ((lo - cell - origin[axis]) / tile).floor() - 1.0;
            let last = ((hi + cell - origin[axis]) / tile).floor() + 2.0;
            (first.max(0.0) as usize).min(n)..(last.max(0.0) as usize).min(n)
        };
        let (mut row, mut piece, mut spare) = (Vec::new(), Vec::new(), Vec::new());
        for t in part.iter().filter(|t| t.iter().flatten().all(|v| v.is_finite())) {
            let (bottom, top) = span(t, 2);
            let (bottom, top) = ((bottom - thickness) as f32, (top - thickness) as f32);
            for j in tiles(1, span(t, 1), rows) {
                between(t, 1, reach(1, j), &mut row, &mut spare);
                if row.is_empty() {
                    continue;
                }
                for i in tiles(0, span(&row, 0), across) {
                    let k = j * across + i;
                    if high[k] >= top && low.get(k).is_none_or(|low| *low <= bottom) {
                        continue;
                    }
                    between(&row, 0, reach(0, i), &mut piece, &mut spare);
                    if piece.is_empty() {
                        continue;
                    }
                    let (l, h) = span(&piece, 2);
                    high[k] = high[k].max((h - thickness) as f32);
                    if let Some(low) = low.get_mut(k) {
                        *low = low.min((l - thickness) as f32);
                    }
                }
            }
        }
        Crests { across, high, low }
    }

    /// These of the map's window `from`, as [`super::ModelMap::seen`] brings
    /// the part across: `to` is the window it comes to, `read` the cell each
    /// of its cells is read from, and `over` that the part is upside down in a
    /// stock `thickness` thick. `bottom` is the part's, before.
    pub(super) fn seen(&self, from: Window, to: Window, read: impl Fn(usize, usize) -> (usize, usize), over: Option<f32>, bottom: f32) -> Crests {
        let across = to.w.div_ceil(TILE);
        let count = across * to.h.div_ceil(TILE);
        let mut high = vec![f32::NAN; count];
        let mut low = if over.is_none() && self.low.is_empty() { Vec::new() } else { high.clone() };
        for j in 0..to.h {
            for i in 0..to.w {
                let (x, y) = read(to.x0 + i, to.y0 + j);
                if x < from.x0 || y < from.y0 || x >= from.x0 + from.w || y >= from.y0 + from.h {
                    continue;
                }
                let at = ((y - from.y0) / TILE) * self.across + (x - from.x0) / TILE;
                let (h, k) = (self.high[at], (j / TILE) * across + i / TILE);
                if h.is_nan() {
                    continue;
                }
                let l = self.low.get(at).copied().unwrap_or(bottom);
                let (h, l) = over.map_or((h, l), |thickness| (-thickness - l, -thickness - h));
                high[k] = high[k].max(h);
                if let Some(low) = low.get_mut(k) {
                    *low = low.min(l);
                }
            }
        }
        Crests { across, high, low }
    }

    /// The highest of the part over the rectangle `[x0, y0, x1, y1]` of the
    /// stock, never less than it is. None where it has nothing there.
    pub(super) fn highest_in(&self, grid: Grid, window: Window, [x0, y0, x1, y1]: [f64; 4]) -> Option<f64> {
        if self.high.is_empty() {
            return None;
        }
        // The tiles that reach it, each a cell beyond its own.
        let tiles = |lo: f64, hi: f64, start: f64, first: usize, n: usize| {
            let at = |v: f64| ((v - start) / grid.cell - first as f64) / TILE as f64;
            let margin = 1.0 / TILE as f64;
            let from = (at(lo) - margin).floor().max(0.0) as usize;
            let to = ((at(hi) + margin).floor() + 1.0).max(0.0) as usize;
            from.min(n)..to.min(n)
        };
        let columns = tiles(x0, x1, grid.start[0], window.x0, self.across);
        let rows = tiles(y0, y1, grid.start[1], window.y0, self.high.len() / self.across);
        rows.flat_map(|j| columns.clone().map(move |i| j * self.across + i))
            .map(|k| self.high[k])
            .filter(|z| !z.is_nan())
            .reduce(f32::max)
            .map(f64::from)
    }
}

#[cfg(test)]
mod tests;
