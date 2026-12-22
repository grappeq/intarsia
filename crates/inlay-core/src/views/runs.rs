//! What the views at right angles leave of each column of the view up: the
//! runs of its cubes that hold material by every view along the two other
//! axes, made at the turn from the cubes ([`super::cubes`]).
//!
//! A view is one height for each cell, so a hole into an edge that stays
//! inside the thickness is not in the view from above, nor in the underside.
//! The runs hold it: a column over such a hole has two, one above it and one
//! below. What stands in a column at any step of the stretch is its runs cut
//! down to what lies between its top and its underside as they are then
//! ([`crate::between::stands`]).
//!
//! - **Made once for a stretch**: no view at right angles changes while a
//!   face is up. Only a column of which such a view took a cube has runs,
//!   none of them where no cube is left; where no such view has cut there
//!   are no [`Runs`] at all.
//! - **An end of a run** is where the next cube is taken, and holds which
//!   face of the material the view that took it is of ([`Cubes::taker`]). A
//!   run that reaches the first or the last cube of the column has no end
//!   there: the material goes on to the column's own top or underside.
//! - **By a view's own cuts alone** ([`super::own`]): a cube that is gone
//!   from an edge's view only because a turn lowered it by the cut of
//!   another face is that face's, not the edge's.
//!
//! **What it costs**: a bit and a half for each cell of the view up, 4 bytes
//! for each column with runs, and 12 bytes a run and 4 a list for each list
//! of runs that differs from the column's before it along X and along Y.
//! Along a hole the columns share one list, so on two million cells it is
//! under 0.4 MB beside the columns, and at most 8 MB with every column cut
//! by straight holes.

use super::cubes::Cubes;
use crate::sheet::Block;
use crate::turn::{Face, Lie};

/// A run of cubes of a column that hold material by the views at right
/// angles, as heights of the view up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Run {
    /// The upper face of its first cube, and the lower face of its last.
    pub top: f32,
    pub bottom: f32,
    /// The face of the material, as it first lay, from which the cube above
    /// the first was taken, and the one below the last. None where there is
    /// no such cube: the run goes on to the material's own face.
    pub over: Option<Face>,
    pub beneath: Option<Face>,
}

/// The runs of the columns of the view up: see the module's notes.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Runs {
    /// A bit for each cell: whether its column has runs kept; and how many
    /// have before each word of it.
    kept: Vec<u64>,
    before: Vec<u32>,
    /// For each column kept, in the order of the cells, its list.
    list: Vec<u32>,
    /// Where each list ends among `runs`; it starts where the one before ends.
    ends: Vec<u32>,
    runs: Vec<Run>,
}

impl Runs {
    /// The runs of the columns of the view of the face up as `lie`, by the
    /// views at right angles to it in `cubes`. None where none has cut.
    pub(super) fn of(cubes: &Cubes, lie: Lie) -> Option<Runs> {
        if !cubes.across(lie) {
            return None;
        }
        let block = cubes.block();
        let (n, lying) = (block.n, block.lying(lie));
        let [(xa, xf), (ya, yf), (za, zf)] = Block::axes(lie);
        let ([nx, ny], layers) = (lying.n, lying.layers);
        // A cube of the block, `k` down from the face up; its own inverse.
        let layer = |k: usize| if zf { k } else { layers - 1 - k };
        let mut out = Runs { kept: vec![0; (nx * ny).div_ceil(64)], before: Vec::new(), list: Vec::new(), ends: Vec::new(), runs: Vec::new() };
        // The cubes the views along Y took, a line of columns along Y for
        // each column of the grid; those the views along X took, for its row.
        let mut along_y: Vec<Line> = (0..nx).map(|_| Line::new(layers)).collect();
        // The list of the column last kept in each column of the grid.
        let mut above = vec![u32::MAX; nx];
        let mut made: Vec<Run> = Vec::new();
        for j in 0..ny {
            let mut along_x = Line::new(layers);
            for i in 0..nx {
                let mut c = [0usize; 3];
                c[xa] = if xf { i } else { n[xa] - 1 - i };
                c[ya] = if yf { j } else { n[ya] - 1 - j };
                along_x.read(cubes, xa, c, za, &layer);
                along_y[i].read(cubes, ya, c, za, &layer);
                let (a, b) = (&along_x.taken, &along_y[i].taken);
                if a.is_empty() && b.is_empty() {
                    continue;
                }
                let taker = |k: usize| {
                    let mut c = c;
                    c[za] = layer(k);
                    cubes.taker(c, za)
                };
                made.clear();
                between(a, b, layers, |from, to| {
                    made.push(Run {
                        top: lying.face(block.cell, from) as f32,
                        bottom: lying.face(block.cell, to) as f32,
                        over: (from > 0).then(|| taker(from - 1)).flatten(),
                        beneath: (to < layers).then(|| taker(to)).flatten(),
                    });
                });
                let beside = out.list.last().copied();
                let known = [Some(above[i]), beside].into_iter().flatten().find(|&l| l != u32::MAX && out.runs_of(l) == made);
                let list = known.unwrap_or_else(|| {
                    out.runs.extend_from_slice(&made);
                    out.ends.push(out.runs.len() as u32);
                    out.ends.len() as u32 - 1
                });
                above[i] = list;
                out.list.push(list);
                let at = j * nx + i;
                out.kept[at / 64] |= 1 << (at % 64);
            }
        }
        let mut before = 0;
        for word in &out.kept {
            out.before.push(before);
            before += word.count_ones();
        }
        Some(out)
    }

    fn runs_of(&self, list: u32) -> &[Run] {
        let list = list as usize;
        let from = if list == 0 { 0 } else { self.ends[list - 1] as usize };
        &self.runs[from..self.ends[list] as usize]
    }

    /// The runs of the column of cell `at` of the view up, from the top
    /// down: none of them where no cube is left. None where no view at right
    /// angles took a cube of it.
    pub(crate) fn at(&self, at: usize) -> Option<&[Run]> {
        let (word, bit) = (self.kept[at / 64], 1u64 << (at % 64));
        if word & bit == 0 {
            return None;
        }
        let k = self.before[at / 64] + (word & (bit - 1)).count_ones();
        Some(self.runs_of(self.list[k as usize]))
    }

    /// How many columns have runs, and the bytes held.
    #[cfg(test)]
    pub(crate) fn held(&self) -> (usize, usize) {
        let words = self.before.len() + self.list.len() + self.ends.len();
        (self.list.len(), self.kept.len() * 8 + words * 4 + self.runs.len() * std::mem::size_of::<Run>())
    }
}

/// The cubes that the views along one axis took of the columns on a line
/// along that axis: the same for every column of a stretch of the line.
struct Line {
    /// The layers of cubes gone, from the face up, first and one past the
    /// last of each, in order.
    taken: Vec<(usize, usize)>,
    /// The places along the axis, as the block counts them, `taken` holds
    /// for: first and last.
    holds: (i32, i32),
    /// The layers the views took any cube of on this line: all, unread.
    layers: (usize, usize),
}

impl Line {
    fn new(layers: usize) -> Line {
        Line { taken: Vec::new(), holds: (0, -1), layers: (0, layers) }
    }

    /// Brings `taken` to the column through cube `c`, whose place along `za`
    /// is not read, on this line along `axis`.
    fn read(&mut self, cubes: &Cubes, axis: usize, mut c: [usize; 3], za: usize, layer: &impl Fn(usize) -> usize) {
        let at = c[axis] as i32;
        if (self.holds.0..=self.holds.1).contains(&at) {
            return;
        }
        let end = cubes.block().n[axis] as i32 - 1;
        self.taken.clear();
        self.holds = (0, end);
        let mut any: Option<(usize, usize)> = None;
        for k in self.layers.0..self.layers.1 {
            c[za] = layer(k);
            let (first, last) = cubes.range(axis, c);
            if (first, last) == (0, end) {
                continue;
            }
            any = Some((any.map_or(k, |a| a.0), k + 1));
            // Where the first is past the last, every cube is gone.
            if first <= last {
                if at < first {
                    self.holds.1 = self.holds.1.min(first - 1);
                } else if at > last {
                    self.holds.0 = self.holds.0.max(last + 1);
                } else {
                    self.holds = (self.holds.0.max(first), self.holds.1.min(last));
                    continue;
                }
            }
            match self.taken.last_mut() {
                Some((_, to)) if *to == k => *to = k + 1,
                _ => self.taken.push((k, k + 1)),
            }
        }
        self.layers = any.unwrap_or((0, 0));
    }
}

/// Gives `run` each stretch of `layers` layers, first and one past the last,
/// in neither `a` nor `b`, both in order.
fn between(a: &[(usize, usize)], b: &[(usize, usize)], layers: usize, mut run: impl FnMut(usize, usize)) {
    let (mut a, mut b) = (a.iter().peekable(), b.iter().peekable());
    let mut from = 0;
    loop {
        let next = match (a.peek(), b.peek()) {
            (Some(x), Some(y)) if x.0 <= y.0 => a.next(),
            (Some(_), None) => a.next(),
            _ => b.next(),
        };
        let Some(&(first, end)) = next else { break };
        if first > from {
            run(from, first);
        }
        from = from.max(end);
    }
    if from < layers {
        run(from, layers);
    }
}
