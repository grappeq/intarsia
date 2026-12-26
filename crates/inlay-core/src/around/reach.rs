//! How far out the material of a round stock stands, kept by blocks of its
//! lines, and what it asks of the holder over the tool.
//!
//! A pass is taken at a great many places, and at most of them the holder is
//! far over the bar, or over material that asks no more than it has asked
//! already. The furthest line of each block is kept, so that a block that can
//! say nothing new is passed over without a look at its lines, as
//! `crate::sim::holder` does on a flat map.

use std::ops::Range;

use super::{out, Around};
use crate::sim::{holder_margin, Holder, CLEARANCE};
use crate::toolpath::P3;

/// Lines along each side of a block.
const BLOCK: usize = 16;

/// Places at which the holder is measured between two countings anew of the
/// blocks it is over, which cuts have lowered since.
const RECOUNT: usize = 256;

/// How much less than the holder needs is passed over, mm: the furthest line of
/// a bar passes under the tool a hair off upright, and is a hair lower there
/// than it is long. Little beside [`CLEARANCE`]. So much goes unsaid of a round
/// bar and of a corner of an uncut one, which has a line of its own, and a
/// thousandth more on cells of 0.25 mm for how far the bar turns between two
/// places it is asked at. A corner that cuts have made falls between two lines,
/// and is read low by up to half a cell.
const HAIR: f64 = 0.005;

/// The furthest out any line of each block stands, or more: cuts only shorten
/// a line, so what was counted before a cut holds after it.
pub(super) struct Reach {
    blocks_x: usize,
    /// How many blocks go round the bar. Those past them are of one row each, a
    /// corner's.
    round: usize,
    /// As the map's numbers, blocks row by row.
    tops: Vec<f32>,
    /// A cut may have shortened its lines since it was counted.
    stale: Vec<bool>,
    /// The most of each column of blocks, or more.
    along: Vec<f32>,
    since: usize,
}

/// What stands over a tool: the holder, no narrower than the tool's shank, and
/// the spindle over it as the holder's height and its own radius. Each is
/// widened by what a map of cells may miss of a wall.
pub(super) struct Over {
    holder: f64,
    spindle: Option<(f64, f64)>,
}

impl Over {
    pub(super) fn of(holder: Holder, shank_diameter: f64, cell: f64) -> Over {
        let margin = holder_margin(cell);
        Over {
            holder: holder.radius.max(shank_diameter / 2.0) + margin,
            spindle: holder.spindle.map(|(height, radius)| (height, radius + margin)),
        }
    }

    pub(super) fn radius(&self) -> f64 {
        self.spindle.map_or(self.holder, |(_, radius)| radius.max(self.holder))
    }

    /// Which of `columns` can ask more than `most` where no line reaches higher over the
    /// tip than `high`, the clearance with it: under the spindle alone a line asks less,
    /// by how tall the holder is. All where the spindle may ask, else those under the
    /// holder.
    fn columns(&self, stock: &Around, x: f64, columns: Range<usize>, high: f64, most: f64) -> Range<usize> {
        if self.spindle.is_some_and(|(tall, _)| high - tall > most) {
            return columns;
        }
        // A column more to each side than the holder is over.
        let at = |x: f64| stock.map.column_of(x).clamp(0.0, stock.map.nx as f64);
        let (first, last) = (at(x - self.holder).floor() as usize, at(x + self.holder).ceil() as usize);
        columns.start.max(first.saturating_sub(1))..columns.end.min(last + 1)
    }
}

/// A bar the holder is asked over, some of whose cuts may not be taken yet.
pub(super) trait Bar {
    /// The bar for where its lines lie, and with no less standing than does.
    fn laid(&self) -> &Around;
    /// The bar as it stands.
    fn stands(&mut self) -> &Around;
}

impl Bar for &Around {
    fn laid(&self) -> &Around {
        self
    }

    fn stands(&mut self) -> &Around {
        self
    }
}

impl Reach {
    pub(super) fn of(stock: &Around) -> Reach {
        let blocks_x = stock.map.nx.div_ceil(BLOCK);
        let round = stock.map.ny.div_ceil(BLOCK);
        let count = blocks_x * (round + stock.rows() - stock.map.ny);
        let mut reach = Reach { blocks_x, round, tops: vec![0.0; count], stale: vec![true; count], along: vec![0.0; blocks_x], since: 0 };
        reach.count_columns(stock, 0..blocks_x);
        reach
    }

    /// The rows of a row of blocks.
    fn rows(&self, stock: &Around, by: usize) -> Range<usize> {
        let ny = stock.map.ny;
        match by.checked_sub(self.round) {
            None => by * BLOCK..((by + 1) * BLOCK).min(ny),
            Some(corner) => ny + corner..ny + corner + 1,
        }
    }

    /// Counts anew what of the columns of blocks `columns` was cut.
    fn count_columns(&mut self, stock: &Around, columns: Range<usize>) {
        for bx in columns {
            let mut most = f32::NEG_INFINITY;
            for block in (bx..self.tops.len()).step_by(self.blocks_x) {
                self.count(stock, block);
                most = most.max(self.tops[block]);
            }
            self.along[bx] = most;
        }
    }

    fn count(&mut self, stock: &Around, block: usize) {
        if !self.stale[block] {
            return;
        }
        let x0 = block % self.blocks_x * BLOCK;
        let mut top = f32::NEG_INFINITY;
        for row in self.rows(stock, block / self.blocks_x) {
            for &z in &stock.numbers(row)[x0..(x0 + BLOCK).min(stock.map.nx)] {
                top = top.max(z);
            }
        }
        (self.tops[block], self.stale[block]) = (top, false);
    }

    /// The columns of blocks within `radius` of the stretch from `a` to `b`
    /// along the bar: none past its ends.
    fn columns(&self, stock: &Around, a: f64, b: f64, radius: f64) -> Range<usize> {
        let nx = stock.map.nx as f64;
        let first = stock.map.column_of(a.min(b) - radius).floor().clamp(0.0, nx) as usize;
        let last = stock.map.column_of(a.max(b) + radius).ceil().clamp(0.0, nx) as usize;
        if first >= last { 0..0 } else { first / BLOCK..last.div_ceil(BLOCK) }
    }

    /// Whether any material within `radius` of the stretch from `a` to `b`
    /// along the bar stands further than `floor` from the axis: only such can
    /// come over that height, however the bar is turned.
    pub(super) fn beyond(&mut self, stock: &Around, [a, b]: [f64; 2], radius: f64, floor: f64) -> bool {
        let columns = self.columns(stock, a, b, radius);
        for block in 0..self.tops.len() {
            if !columns.contains(&(block % self.blocks_x)) || out(stock.sweeps, self.tops[block]) <= floor {
                continue;
            }
            self.count(stock, block);
            if out(stock.sweeps, self.tops[block]) > floor {
                return true;
            }
        }
        false
    }

    /// Whether `over` may ask more than `least` of the tool on a way from `a`
    /// to `b` along the bar whose lowest place is `lowest`.
    pub(super) fn asks(&mut self, stock: &Around, over: &Over, along: [f64; 2], lowest: f64, least: f64) -> bool {
        self.beyond(stock, along, over.radius(), least + HAIR + lowest - CLEARANCE)
    }

    /// A cut may have shortened lines within `radius` of the stretch from `a`
    /// to `b`.
    pub(super) fn cut(&mut self, stock: &Around, [a, b]: [f64; 2], radius: f64) {
        for bx in self.columns(stock, a, b, radius) {
            self.stale.iter_mut().skip(bx).step_by(self.blocks_x).for_each(|stale| *stale = true);
        }
    }

    /// How far the tool must stick out of `over` with its tip at `tip` and the
    /// bar at `turned` degrees, where that is more than `least`, else `least`:
    /// from the highest any line reaches under it there. A line is taken as
    /// full up to where it ends, so a hollow under it asks no less.
    ///
    /// How far out the lines stand is asked of the bar only where what is counted of
    /// them does not say enough: a cut not taken yet is taken then, and no sooner.
    pub(super) fn least(&mut self, bar: &mut impl Bar, over: &Over, tip: P3, turned: f64, least: f64) -> f64 {
        let stock = bar.laid();
        let columns = self.columns(stock, tip[0], tip[0], over.radius());
        if columns.is_empty() {
            return least;
        }
        let (nx, rows, sweeps) = (stock.map.nx, stock.map.ny, stock.sweeps);
        let furthest = self.along[columns.clone()].iter().copied().fold(f32::NEG_INFINITY, f32::max);
        if out(sweeps, furthest) - tip[2] + CLEARANCE <= least + HAIR {
            return least;
        }
        self.since += 1;
        if self.since >= RECOUNT {
            self.since = 0;
            self.count_columns(bar.stands(), columns.clone());
        }
        let turned = turned.rem_euclid(360.0);
        let (ts, tc) = turned.to_radians().sin_cos();
        let half_block = (BLOCK as f64 / 2.0) * 360.0 / rows as f64;
        let mut most = least;
        for by in 0..self.tops.len() / self.blocks_x {
            let stock = bar.laid();
            let rows = self.rows(stock, by);
            // The nearest to straight up any row of the block is.
            let half_block = if by < self.round { half_block } else { 0.0 };
            let middle = stock.direction(rows.start) + half_block - turned;
            let off = ((middle + 180.0).rem_euclid(360.0) - 180.0).abs();
            let steep = (off - half_block).max(0.0).to_radians().cos().max(0.0);
            // How high a line comes over the tip, the clearance with it, or more: a hair more
            // than the steepest of them is.
            let high = |top: f64| top * (steep + 1e-9) - tip[2] + CLEARANCE;
            // The furthest of any row, first: mostly the spindle asks nothing at all.
            let under = over.columns(stock, tip[0], columns.start * BLOCK..(columns.end * BLOCK).min(nx), high(out(sweeps, furthest)), most);
            for bx in under.start / BLOCK..under.end.div_ceil(BLOCK) {
                let top = out(sweeps, self.tops[by * self.blocks_x + bx]);
                if top * steep - tip[2] + CLEARANCE <= most + HAIR {
                    continue;
                }
                let columns = over.columns(bar.laid(), tip[0], bx * BLOCK..((bx + 1) * BLOCK).min(nx), high(top), most);
                if columns.is_empty() {
                    continue;
                }
                // What asks no more before the last cuts are taken asks none after them.
                let before = under_block(bar.laid(), over, (tip, [ts, tc]), (rows.clone(), columns.clone()), most);
                if before > most {
                    most = under_block(bar.stands(), over, (tip, [ts, tc]), (rows.clone(), columns), most);
                }
            }
        }
        most
    }
}

/// How far the tool must stick out of `over` with its tip at `tip`, and the bar's angle
/// by its sine and cosine, for the lines of some rows and columns: `most` where they ask
/// no more.
fn under_block(stock: &Around, over: &Over, (tip, [ts, tc]): (P3, [f64; 2]), (rows, columns): (Range<usize>, Range<usize>), mut most: f64) -> f64 {
    for row in rows {
        let [rs, rc] = stock.directions[row];
        let (s, c) = (rs * tc - rc * ts, rc * tc + rs * ts);
        for i in columns.clone() {
            let stands = stock.at(i, row);
            if stands * c.max(0.0) - tip[2] + CLEARANCE <= most {
                continue;
            }
            let beside = stock.map.centre(i, 0)[0] - tip[0];
            // The highest of the line within `radius` of the tool.
            let under = |radius: f64| {
                let half = radius * radius - beside * beside;
                if half < 0.0 {
                    return None;
                }
                let half = half.sqrt();
                let [near, far] = if s.abs() < 1e-9 {
                    if tip[1].abs() > half {
                        return None;
                    }
                    [0.0, stands]
                } else {
                    let (a, b) = ((tip[1] - half) / s, (tip[1] + half) / s);
                    [a.min(b).max(0.0), a.max(b).min(stands)]
                };
                (near <= far && stands > 0.0).then_some(if c > 0.0 { far * c } else { near * c })
            };
            if let Some(height) = under(over.holder) {
                most = most.max(height - tip[2] + CLEARANCE);
            }
            if let Some((tall, radius)) = over.spindle {
                if let Some(height) = under(radius) {
                    most = most.max(height - tip[2] + CLEARANCE - tall);
                }
            }
        }
    }
    most
}

#[cfg(test)]
pub(super) mod as_it_was;
