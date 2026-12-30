//! What the round stock says of a box of the walk: [`crate::around::Around`]
//! asked beside the flat views.
//!
//! The round stock says how far out material may stand along lines from the
//! axis. A box lies over the sectors between them, and of a sector is said the
//! furthest from the axis material may stand anywhere in it ([`Sectors`]):
//!
//! - No less than along either of its two lines.
//! - **A line no cut has shortened says nothing**, nor do the sectors beside
//!   it: between two such lines a corner of the bar stands out past both, and
//!   what the bar itself is, the walk knows.
//! - **A ridge between two lines** that stand higher than their neighbours is
//!   taken to go on rising from each as it rose to it, by a cell at most.
//!
//! A box is gone where in every sector under it nothing stands as far out as
//! its nearest corner ([`Seen::takes`]). One gone in part is cut by the
//! sectors exactly, with what the flat views leave of it ([`Seen::leaves`]).

use super::rules::{Shape, NEAR};
use super::{turn, SLIVER};
use crate::around::Around;
use crate::geom::length;
use crate::views::Shape as Section;

/// How far from the axis material may stand in each sector between two lines
/// of a round stock.
pub(in crate::views) struct Sectors {
    pub(super) nx: usize,
    pub(super) cell: f64,
    /// How many there are round the bar, and the degrees of each.
    count: usize,
    step: f64,
    /// Of each sector, from the line of its number to the next, and each cell
    /// along: mm from the axis, infinite where it is not known to be cut.
    reach: Vec<f32>,
}

impl Sectors {
    /// Of a round stock by the cuts it is to speak for, of a bar of `section`.
    pub(in crate::views) fn of(round: &Around, section: Section) -> Sectors {
        let map = round.map();
        let (nx, count) = (map.nx, map.ny);
        let whole: Vec<f32> = (0..count).map(|row| Around::whole(section, round.direction(row))).collect();
        let mut reach = Vec::with_capacity(nx * count);
        for k in 0..count {
            let [before, a, b, after] = [count - 1, 0, 1, 2].map(|by| (k + by) % count);
            for i in 0..nx {
                if map.at(i, a) >= whole[a] || map.at(i, b) >= whole[b] {
                    reach.push(f32::INFINITY);
                    continue;
                }
                let [before, a, b, after] = [before, a, b, after].map(|row| round.at(i, row));
                let ridge = (a - before).min(b - after).clamp(0.0, map.cell);
                reach.push((a.max(b) + ridge) as f32);
            }
        }
        Sectors { nx, cell: map.cell, count, step: 360.0 / count as f64, reach }
    }

    /// How far out material may stand in a sector, at a cell along.
    #[cfg(test)]
    pub(in crate::views) fn reach_at(&self, sector: usize, i: usize) -> f64 {
        f64::from(self.row(sector)[i])
    }

    fn row(&self, sector: usize) -> &[f32] {
        &self.reach[sector * self.nx..(sector + 1) * self.nx]
    }
}

/// The sectors a box lies over: the first, and how many on from it.
#[derive(Clone, Copy, Default)]
pub(super) struct Span {
    first: usize,
    count: usize,
}

/// The sectors as the view that comes up sees them.
pub(super) struct Seen<'a> {
    sectors: &'a Sectors,
    angle: f64,
    /// The sine and cosine of the way each sector's first line leans across
    /// from upright, and of its middle.
    lines: Vec<[f64; 2]>,
    middles: Vec<[f64; 2]>,
}

impl<'a> Seen<'a> {
    pub(super) fn at(sectors: &'a Sectors, angle: f64) -> Seen<'a> {
        let leans = |on: f64| {
            let lean = |k: usize| {
                let (c, s) = turn((k as f64 + on) * sectors.step - angle);
                [s, c]
            };
            (0..sectors.count).map(lean).collect()
        };
        Seen { sectors, angle, lines: leans(0.0), middles: leans(0.5) }
    }

    /// The sectors that the box reaching `r` to each side of `[u, v]` lies
    /// over: all of them where the axis is in it.
    pub(super) fn over(&self, [u, v]: [f64; 2], r: f64) -> Span {
        let Sectors { count, step, .. } = *self.sectors;
        if u.abs() <= r && v.abs() <= r {
            return Span { first: 0, count };
        }
        let middle = u.atan2(v).to_degrees();
        let (mut from, mut to) = (0.0f64, 0.0f64);
        for [a, b] in [[-r, -r], [r, -r], [r, r], [-r, r]] {
            let off = ((u + a).atan2(v + b).to_degrees() - middle + 180.0).rem_euclid(360.0) - 180.0;
            (from, to) = (from.min(off), to.max(off));
        }
        let at = |off: f64| ((self.angle + middle + off) / step).floor() as i64;
        let (from, to) = (at(from), at(to));
        Span { first: from.rem_euclid(count as i64) as usize, count: ((to - from) as usize + 1).min(count) }
    }

    /// The numbers of the sectors of a span, a slice along the bar for each.
    pub(super) fn rows(&self, span: Span) -> impl Iterator<Item = &'a [f32]> {
        let sectors = self.sectors;
        (span.first..span.first + span.count).map(move |k| sectors.row(k % sectors.count))
    }

    /// The numbers of the sector a point lies in.
    pub(super) fn row_at(&self, point: [f64; 2]) -> &'a [f32] {
        self.rows(Span { count: 1, ..self.over(point, 0.0) }).next().expect("one sector")
    }

    /// What says whether a box `cell` large about `middle` is gone: the
    /// sectors under it, and how far out material may stand in them where it
    /// is.
    pub(super) fn ask(&self, middle: [f64; 2]) -> (Span, f32) {
        let r = self.sectors.cell / 2.0;
        let [u, v] = middle.map(|at| (at.abs() - r).max(0.0));
        (self.over(middle, r - SLIVER), (length(u, v) + SLIVER) as f32)
    }

    /// Whether the round stock says all of a box is gone, `ask`ed for it.
    pub(super) fn takes(&self, (span, low): (Span, f32), i: usize) -> bool {
        self.rows(span).all(|row| row[i] <= low)
    }

    /// Whether the round stock leaves anything of a shape that lies over the
    /// sectors of `span`, in column `i`. The arc a sector ends at is taken as
    /// the line that touches it in its middle.
    pub(super) fn leaves(&self, shape: &Shape, span: Span, i: usize) -> bool {
        (span.first..span.first + span.count).any(|k| {
            let (k, next) = (k % self.sectors.count, (k + 1) % self.sectors.count);
            let ([s, c], [t, d]) = (self.lines[k], self.lines[next]);
            shape
                .within([-c, s], 0.0)
                .and_then(|shape| shape.within([d, -t], 0.0))
                .is_some_and(|shape| shape.within(self.middles[k], f64::from(self.sectors.row(k)[i]) - NEAR).is_some())
        })
    }
}
