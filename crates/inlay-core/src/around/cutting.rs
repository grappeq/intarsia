//! Cuts taken from the round stock, one after another.

use std::collections::HashMap;

use super::furthest::{Furthest, Under};
use super::round_at_once::Turning;
use super::{most, out, Around, Body, Held, Stroke};
use crate::sim::ToolProfile;
use crate::toolpath::P3;
use crate::views::walk::SLIVER;

/// A round stock while a stretch of cuts is taken from it: all the cuts of a
/// step, of one tool or of several.
///
/// A tool that comes at a line from beside takes its middle first and leaves
/// its end, which goes a moment later, or never. The stock has one number a
/// line and can only say that the end stands. So for as long as the stretch
/// is cut the gaps taken out of each line are kept beside it: once the end
/// goes, the line is cut back over the gap too. Without that a bar turned one
/// way under a tool beside the axis would be left larger than the same bar
/// turned the other way.
///
/// They are let go with the stretch, and the lines with a gap still in them
/// then stand full. That takes nine bytes a line while it lasts, and some more
/// for the few lines with several gaps apart.
pub struct Cutting<'a> {
    stock: &'a mut Around,
    gaps: Gaps,
    /// What the lines stand to, by sixteens, so that most are passed by unseen.
    furthest: Furthest,
    /// What of the bar is under the tool, kept from one place to the next.
    under: Under,
    /// The same bar by the cuts of stretches like this alone, where it is
    /// kept. It takes every cut too, on the lines that differ from the first
    /// as the stretch begins. On any other line both do the same from there on,
    /// and it is left as it was. None where no line differs.
    own: Option<Box<Cutting<'a>>>,
}

/// A stretch of a line that is gone, mm from the axis, nearer in than where
/// the line ends. The same twice: nowhere.
type Gap = [f32; 2];

pub(super) struct Gaps {
    /// Of each line the gap furthest out.
    outer: Vec<Gap>,
    /// Whether the line has more of them, further in; and those, from the
    /// outside in.
    several: Vec<bool>,
    inner: HashMap<usize, Vec<Gap>>,
}

impl Gaps {
    pub(super) fn none(lines: usize) -> Gaps {
        Gaps { outer: vec![[0.0; 2]; lines], several: vec![false; lines], inner: HashMap::new() }
    }

    /// Whether a line has any.
    pub(super) fn any(&self, line: usize) -> bool {
        let [near, far] = self.outer[line];
        far > near
    }

    /// The gaps of a line, from the outside in.
    pub(super) fn of(&self, line: usize) -> impl Iterator<Item = [f64; 2]> + '_ {
        let inner = if self.several[line] { self.inner.get(&line) } else { None };
        let all = std::iter::once(&self.outer[line]).chain(inner.into_iter().flatten());
        all.filter(|[near, far]| far > near).map(|gap| gap.map(f64::from))
    }

    /// How long the longest piece of the stretch from `lo` to `hi` of a line is
    /// that no gap takes.
    pub(super) fn longest_between(&self, line: usize, lo: f64, hi: f64) -> f64 {
        let (mut end, mut most) = (hi, 0.0f64);
        for [near, far] in self.of(line) {
            most = most.max(end - far.max(lo));
            end = end.min(near);
        }
        most.max(end - lo)
    }

    /// Takes the stretch from `lo` to `hi` out of a line that stands to
    /// `stands`, which is drawn in where its end goes. Says whether it held
    /// more than a sliver of material.
    pub(super) fn take(&mut self, line: usize, stands: &mut f64, lo: f64, hi: f64) -> bool {
        let [near, far] = self.outer[line].map(f64::from);
        let some = far > near;
        if hi >= *stands - SLIVER {
            let taken = lo < *stands - SLIVER;
            *stands = stands.min(lo);
            if some && *stands <= far + SLIVER {
                *stands = stands.min(near);
                self.outer[line] = [0.0; 2];
                self.draw_in(line, stands);
            }
            return taken;
        }
        if !some {
            self.outer[line] = [lo as f32, hi as f32];
            return hi - lo > SLIVER;
        }
        if lo <= far + SLIVER && hi >= near - SLIVER && !self.several[line] {
            let (lo, hi) = (near.min(lo), far.max(hi));
            self.outer[line] = [lo as f32, hi as f32];
            return hi - lo > far - near + SLIVER;
        }
        self.take_among(line, lo, hi)
    }

    /// Whether every gap of a line is known to begin at `at` or further out: where there
    /// is none, or one. Of several the outermost may be too short to say there is any.
    pub(super) fn all_past(&self, line: usize, at: f64) -> bool {
        !self.several[line] && (!self.any(line) || f64::from(self.outer[line][0]) >= at)
    }

    /// Lets the one gap of a line go, which ended nearer in.
    pub(super) fn let_go(&mut self, line: usize) {
        self.outer[line] = [0.0; 2];
    }

    /// The line was drawn in over its outermost gap: over the next too where
    /// it has come to it.
    fn draw_in(&mut self, line: usize, stands: &mut f64) {
        if !self.several[line] {
            return;
        }
        let mut inner = self.inner.remove(&line).unwrap_or_default();
        while let Some([near, _]) = inner.first().filter(|[_, far]| *stands <= f64::from(*far) + SLIVER) {
            *stands = stands.min(f64::from(*near));
            inner.remove(0);
        }
        if !inner.is_empty() {
            self.outer[line] = inner.remove(0);
        }
        self.keep(line, inner);
    }

    /// Takes a stretch out of a line that has a gap apart from it, or several.
    fn take_among(&mut self, line: usize, lo: f64, hi: f64) -> bool {
        let taken = self.longest_between(line, lo, hi) > SLIVER;
        let mut all: Vec<[f64; 2]> = self.of(line).collect();
        let (mut lo, mut hi) = (lo, hi);
        all.retain(|[near, far]| {
            let apart = lo > *far + SLIVER || hi < *near - SLIVER;
            if !apart {
                (lo, hi) = (lo.min(*near), hi.max(*far));
            }
            apart
        });
        let place = all.partition_point(|[near, _]| *near > hi);
        all.insert(place, [lo, hi]);
        let mut all = all.into_iter().map(|gap| gap.map(|at| at as f32));
        self.outer[line] = all.next().unwrap_or_default();
        self.keep(line, all.collect());
        taken
    }

    fn keep(&mut self, line: usize, inner: Vec<Gap>) {
        self.several[line] = !inner.is_empty();
        if inner.is_empty() {
            self.inner.remove(&line);
        } else {
            self.inner.insert(line, inner);
        }
    }
}

impl<'a> Cutting<'a> {
    pub(super) fn new(stock: &'a mut Around) -> Cutting<'a> {
        let furthest = Furthest::of(stock, None);
        Cutting::with(stock, furthest)
    }

    fn with(stock: &'a mut Around, furthest: Furthest) -> Cutting<'a> {
        let gaps = Gaps::none(stock.map.z.len() + stock.corners.len());
        Cutting { stock, gaps, furthest, under: Under::default(), own: None }
    }

    /// Of a stock that other cuts have lowered, with `own` beside it, which
    /// has none of theirs in it and takes each cut as well. Only the lines on
    /// which the two differ now are cut in `own`: what is to be read of any
    /// other after the stretch is in `stock`.
    pub(crate) fn beside(stock: &'a mut Around, own: &'a mut Around) -> Cutting<'a> {
        let numbers = |of: &Around| of.map.z.iter().chain(&of.corners).copied().collect::<Vec<f32>>();
        let differ: Vec<bool> = numbers(stock).iter().zip(numbers(own)).map(|(a, b)| *a != b).collect();
        let own = differ.contains(&true).then(|| {
            let furthest = Furthest::of(own, Some(differ));
            Box::new(Cutting::with(own, furthest))
        });
        Cutting { own, ..Cutting::new(stock) }
    }

    /// The stock as it stands.
    pub fn stock(&self) -> &Around {
        self.stock
    }

    #[cfg(test)]
    pub(super) fn gaps(&self) -> &Gaps {
        &self.gaps
    }

    #[cfg(test)]
    pub(super) fn own(&self) -> Option<&Cutting<'a>> {
        self.own.as_deref()
    }

    /// Whether what is kept of the lines by sixteens is as they stand.
    #[cfg(test)]
    pub(super) fn furthest_is_right(&self) {
        assert!(self.furthest.is_right(self.stock));
    }

    /// Takes a move of `tool` from the stock. Says whether any material was
    /// taken, what is gone out of the middle of a line with it.
    ///
    /// The tool stands still at one place after another, so close that no
    /// point of it moves more than half a cell against the bar between two.
    /// What it takes between them is left standing: far under a cell.
    pub fn cut(&mut self, tool: &ToolProfile, stroke: &Stroke) -> bool {
        let places: Vec<(P3, f64)> = self.stock.stamps(stroke).collect();
        self.take(&Body::whole(tool), &places, false)
    }

    /// As [`Cutting::cut`], at some of the places of one move, which follow one another.
    /// `taken` is what the places before them said.
    pub(super) fn take(&mut self, body: &Body, places: &[(P3, f64)], taken: bool) -> bool {
        // Whether the second copy gives any is asked by none.
        if let Some(own) = &mut self.own {
            own.take(body, places, true);
        }
        if let Some(turning) = Turning::of(body, places, self.stock.sweeps) {
            return turning.take(self.stock, &mut self.gaps, &mut self.furthest, taken);
        }
        places.iter().fold(taken, |taken, (tip, turned)| self.stamp(body, *tip, *turned) | taken)
    }

    /// Takes what the body holds with its tip at `tip` and the bar at `turned`
    /// degrees.
    fn stamp(&mut self, body: &Body, tip: P3, turned: f64) -> bool {
        let Around { map, sweeps, directions, corners, .. } = &mut *self.stock;
        let (sweeps, z, of_map) = (*sweeps, &mut map.z, map.nx * map.ny);
        let (gaps, furthest) = (&mut self.gaps, &mut self.furthest);
        let lines = super::Lines { nx: map.nx, rows: map.ny, cell: map.cell, start: map.start[0], sweeps, directions };
        let mut taken = false;
        let under = self.under.at(&lines, body.radius(), tip[0]);
        if under.columns.is_empty() {
            return false;
        }
        lines.rows_under(body, tip, turned, |row, ray| {
            let first = row * lines.nx;
            let row_z = if first < of_map { &mut z[first..first + lines.nx] } else { &mut corners[first - of_map..first - of_map + lines.nx] };
            for some in &under.blocks {
                if ray.passes(tip[1], some.half, out(sweeps, furthest.of_block(row, some.block))) {
                    continue;
                }
                let mut drawn_in = false;
                for (i, beside) in &under.columns[some.columns.clone()] {
                    if !furthest.counts(first + i) {
                        continue;
                    }
                    let z = &mut row_z[*i];
                    let stood = out(sweeps, *z);
                    let mut stands = stood;
                    body.held(ray, beside, tip, stood, |lo, hi| taken |= gaps.take(first + i, &mut stands, lo, hi));
                    if stands < stood {
                        *z = z.min((stands - sweeps) as f32);
                        drawn_in = true;
                    }
                }
                if drawn_in {
                    furthest.count(row, some.block, row_z);
                }
            }
        });
        taken
    }

    /// As [`Around::held`], with the gaps taken since the stretch began known
    /// to be gone: a tool stands free in the place it has just cut.
    pub fn held(&self, body: &Body, tip: P3, turned: f64) -> Option<Held> {
        self.stock.most_held(Some(&self.gaps), body, tip, turned, |_, _| true)
    }

    /// The same all along a move.
    pub fn held_along(&self, body: &Body, stroke: &Stroke) -> Option<Held> {
        most(self.stock.stamps(stroke).filter_map(|(tip, turned)| self.held(body, tip, turned)))
    }

    /// The same, of the material alone that no cut has come near: at the ends of
    /// lines, for one that ends whole may be gone further in, by a flat view's cut.
    pub(super) fn untouched_along(&self, body: &Body, stroke: &Stroke) -> Option<Held> {
        let counts = |index: usize, end: bool| end && self.stock.untouched(&self.gaps, index);
        most(self.stock.stamps(stroke).filter_map(|(tip, turned)| self.stock.most_held(Some(&self.gaps), body, tip, turned, counts)))
    }
}
