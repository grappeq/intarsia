//! The cells of the map under a straight move, and which of them the move
//! cannot change: so that a file of a million short moves is not worked out
//! at every cell of the box round each of them.
//!
//! What is passed over here never changes a result, to the last bit: the
//! rows and columns hold every cell a tool of that reach can be over, and
//! are gone through in the order the box was, and a cell is passed over only
//! where the lowest the tool could get there is no lower than it stands.
//! `under/tests.rs` holds that against the plain loops over the whole box.

use std::ops::Range;

use super::{HeightMap, ToolProfile};
use crate::toolpath::P3;

/// How much further out than the reach asked for a row's columns go, mm, and
/// how much of a cell more at each end: far more than numbers lose here, and
/// than the hairs the tool's edge is let reach past its radius.
const HAIR: f64 = 1e-6;

/// Under this much along Y, mm, where a move crosses a row is not worked
/// out: the row is taken as wide as the move and the reach allow. A file
/// says no move along Y shorter than a thousandth but one of 0.
const LEVEL: f64 = 1e-4;

/// How far above a cell the lowest the tool could get there must be for the
/// cell to be passed over without working out how low it does get, mm: more
/// than the two ways of working it out can differ by.
const CLEAR: f64 = 1e-3;

/// The cells within a reach of a straight move, row by row.
pub(super) struct Under {
    /// The rows, and the columns of the box the move and its reach lie in.
    pub(super) rows: Range<usize>,
    columns: Range<usize>,
    /// Where the move begins, and how far it goes along X and Y.
    from: [f64; 2],
    along: [f64; 2],
    reach: f64,
    /// How far up Y the side of what is swept to lower X lies from the axis;
    /// the other side as far down.
    turn: f64,
    start: [f64; 2],
    cell: f64,
}

impl HeightMap {
    /// The cells whose middles lie within `reach` of the move `from` -> `to`,
    /// seen from above, and a hair round them. None where the move and its
    /// reach end before the map begins.
    pub(super) fn under(&self, from: P3, to: P3, reach: f64) -> Option<Under> {
        if from[0].max(to[0]) + reach < self.start[0] || from[1].max(to[1]) + reach < self.start[1] {
            return None;
        }
        let first = |k: usize| ((from[k].min(to[k]) - reach - self.start[k]) / self.cell).floor().max(0.0) as usize;
        let end = |k: usize, n: usize| ((from[k].max(to[k]) + reach - self.start[k]) / self.cell).ceil().min(n as f64) as usize;
        let along = [to[0] - from[0], to[1] - from[1]];
        let reach = reach + HAIR;
        let length = (along[0] * along[0] + along[1] * along[1]).sqrt();
        // Up where the move goes up along X and Y both, or down along both.
        let up = if along[0] * along[1] < 0.0 { -along[0].abs() } else { along[0].abs() };
        Some(Under {
            rows: first(1)..end(1, self.ny),
            columns: first(0)..end(0, self.nx),
            from: [from[0], from[1]],
            along,
            reach,
            turn: if length > 0.0 { up / length * reach } else { 0.0 },
            start: self.start,
            cell: self.cell,
        })
    }
}

impl Under {
    /// The columns of row `iy` under the move.
    #[inline]
    pub(super) fn columns(&self, iy: usize) -> Range<usize> {
        let up = crate::sheet::middle(self.start[1], self.cell, iy) - self.from[1];
        let [dx, dy] = self.along;
        let (low, high) = if dy.abs() < LEVEL {
            // The nearest the axis comes to the row, taken all along the move.
            let off = (up - dy.min(0.0)).min(0.0) + (up - dy.max(0.0)).max(0.0);
            let half = (self.reach * self.reach - off * off).max(0.0).sqrt();
            (dx.min(0.0) - half, dx.max(0.0) + half)
        } else {
            // The part of the move within reach of the row.
            let (a, b) = ((up - self.reach) / dy, (up + self.reach) / dy);
            let (a, b) = (a.min(b).max(0.0), a.max(b).min(1.0));
            if a.is_nan() || b.is_nan() || a > b {
                return 0..0;
            }
            // How far the reach goes along X from the axis at `t` is a
            // circle's chord, so the furthest it goes along the row is where
            // the row crosses the straight side of what is swept, or at the
            // end of the move nearest that.
            let at = |t: f64| {
                let off = up - t * dy;
                (t * dx, (self.reach * self.reach - off * off).max(0.0).sqrt())
            };
            let (left, right) = (at(((up - self.turn) / dy).clamp(a, b)), at(((up + self.turn) / dy).clamp(a, b)));
            (left.0 - left.1, right.0 + right.1)
        };
        // Column `i` has its middle half a cell past where it begins.
        let column = |x: f64| (self.from[0] + x - self.start[0]) / self.cell - 0.5;
        let first = (column(low) - HAIR).ceil().max(0.0) as usize;
        let end = (column(high) + HAIR).floor() + 1.0;
        first.max(self.columns.start)..(end.max(0.0) as usize).min(self.columns.end)
    }
}

/// The lowest `tool` could get over a cell on a move, without working out how
/// low it does get.
pub(super) struct Bound<'a> {
    tool: &'a ToolProfile,
    /// The lowest its tip gets, as the sweep works its height out.
    tip: f64,
    /// Whether nothing the sweep works out can be under `tip` by a bit: a
    /// rounding's is looked for at places a hair past the ends of a stretch.
    exact: bool,
    /// One over twice the squared length of the move from above; 0 for one
    /// that goes nowhere across.
    over: f64,
}

impl<'a> Bound<'a> {
    pub(super) fn of(tool: &'a ToolProfile, a: f64, z0: f64, dz: f64) -> Self {
        Bound { tool, tip: z0.min(z0 + dz), exact: tool.round == 0.0, over: if a > 0.0 { 0.5 / a } else { 0.0 } }
    }

    /// Whether the move leaves a cell that stands at `stood` as it is: its
    /// squared distance to the axis is `a t² + b t + c` along the move.
    #[inline]
    pub(super) fn leaves(&self, stood: f32, a: f64, b: f64, c: f64) -> bool {
        // The underside is nowhere lower than the tip.
        if self.exact && self.tip as f32 >= stood {
            return true;
        }
        // Nor lower than it is where the axis comes nearest, as it rises
        // outwards.
        let room = stood as f64 + CLEAR - self.tip;
        if room <= 0.0 {
            return true;
        }
        let t = (-b * self.over).clamp(0.0, 1.0);
        let near = ((a * t + b) * t + c).max(0.0);
        let tool = self.tool;
        if tool.ball > 0.0 {
            // R − sqrt(R² − r²) > room, for a room less than R.
            let short = tool.ball - room;
            return short > 0.0 && short * short > tool.ball * tool.ball - near;
        }
        if tool.round > 0.0 {
            return tool.height(near.sqrt()).is_some_and(|h| h > room);
        }
        tool.slope > 0.0 && {
            let out = tool.tip_radius + room / tool.slope;
            near > out * out
        }
    }
}

#[cfg(test)]
mod tests;
