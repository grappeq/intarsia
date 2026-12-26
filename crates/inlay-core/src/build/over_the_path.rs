//! What of the stock stands over the path of a ball end mill, and round it:
//! how much the ball takes at once, how high material stands beside its
//! edges and its shank, and how far down it may come fast.
//!
//! The stock is as the steps before left it, and what the path itself takes on
//! its way is not taken off it. So nothing here is said lower than it is.

use super::*;
use crate::toolpath::P3;

/// Of the ball's width, the ring at its rim whose material does not count for
/// how much it takes at once: a skin no thicker is a light cut, taken at its
/// whole height wherever walls are finished.
const LIGHT: f64 = 0.1;

/// More than a pass takes by less than this, mm, is not told of: what the
/// stock's grid and the curves of the files before leave.
const SPARE: f64 = 0.05;

/// Squares of cells this many wide are asked for their highest first.
const BLOCK: usize = 16;

/// How wide the squares are that say over what a path goes, mm.
const SQUARE: f64 = 2.0;

/// The stock, and a ball end mill that goes over it.
pub(super) struct OverThePath<'a> {
    map: &'a HeightMap,
    /// The highest of each square of [`BLOCK`] cells, row by row.
    blocks: Vec<f32>,
    across: usize,
    tool: &'a Tool,
    radius: f64,
    /// How far up the tool its edges and its narrow part end, each with how
    /// far from the axis material higher than that is in the way.
    lengths: Vec<(f64, f64)>,
    /// How far the tool went since the last look, mm.
    gone: f64,
    /// The most that stands over what the ball leaves, mm.
    pub(super) most: f64,
    /// Of the material too high beside it: by how much, how deep the tip
    /// is there, how far up the tool is free, and from how deep the material
    /// stands.
    short: Option<[f64; 4]>,
    /// The deepest of the tip, mm below the stock's top.
    pub(super) deepest: f64,
    squares: std::collections::BTreeSet<(i64, i64)>,
}

/// How far up `tool` its edges and its narrow part end, each with how far from
/// its axis material higher than that is in the way.
fn lengths_of(tool: &Tool) -> Vec<(f64, f64)> {
    let edges = tool.flute_length.map(|flutes| (flutes, tool.diameter / 2.0 + super::reach::BESIDE_A_BAND));
    let shank = sim::Shank::of(tool).map(|shank| (shank.from, shank.diameter / 2.0));
    edges.into_iter().chain(shank).collect()
}

/// Why `tool` cannot go `depth` deep into a stock nothing is known of: it is
/// taken to stand at its surface.
pub(super) fn past_the_edges(tool: &Tool, depth: f64) -> Option<String> {
    if let Some(flutes) = tool.flute_length.filter(|&flutes| depth > flutes) {
        return Some(format!(
            "The cut goes {} mm deep, but the cutting edges of \"{}\" are only {} mm long.",
            num(depth),
            tool.name,
            num(flutes)
        ));
    }
    let shank = sim::Shank::of(tool).filter(|shank| depth > shank.from)?;
    Some(format!(
        "The cut goes {} mm deep, but \"{}\" is as wide as its shank, {} mm, from {} mm up.",
        num(depth),
        tool.name,
        num(shank.diameter),
        num(shank.from)
    ))
}

impl<'a> OverThePath<'a> {
    pub(super) fn new(map: &'a HeightMap, tool: &'a Tool) -> Self {
        let across = map.nx.div_ceil(BLOCK).max(1);
        let mut blocks = vec![f32::NEG_INFINITY; across * map.ny.div_ceil(BLOCK).max(1)];
        for (iy, row) in map.z.chunks(map.nx.max(1)).enumerate() {
            for (ix, &z) in row.iter().enumerate() {
                let block = &mut blocks[iy / BLOCK * across + ix / BLOCK];
                *block = block.max(z);
            }
        }
        Self {
            map,
            blocks,
            across,
            tool,
            radius: tool.diameter / 2.0,
            lengths: lengths_of(tool),
            gone: f64::INFINITY,
            most: 0.0,
            short: None,
            deepest: 0.0,
            squares: Default::default(),
        }
    }

    /// The cells whose middles lie within `by` of `at` and stand higher than
    /// `above`, each with how far it is and how high it stands.
    fn cells(&self, at: Point, by: f64, above: f64, mut each: impl FnMut(f64, f64)) {
        let map = self.map;
        // The first and the last whose middle may be so near.
        let span = |low: f64, high: f64, n: usize| {
            let first = (low - 0.5).ceil().max(0.0);
            let last = (high - 0.5).floor().min(n as f64 - 1.0);
            (first <= last).then_some((first as usize, last as usize))
        };
        let Some((x0, x1)) = span(map.column_of(at[0] - by), map.column_of(at[0] + by), map.nx) else { return };
        let Some((y0, y1)) = span(map.row_of(at[1] - by), map.row_of(at[1] + by), map.ny) else { return };
        let high = |bx: usize, by: usize| self.blocks[by * self.across + bx] as f64 > above;
        for by_block in y0 / BLOCK..=y1 / BLOCK {
            for bx in x0 / BLOCK..=x1 / BLOCK {
                if !high(bx, by_block) {
                    continue;
                }
                for iy in y0.max(by_block * BLOCK)..=y1.min(by_block * BLOCK + BLOCK - 1) {
                    for ix in x0.max(bx * BLOCK)..=x1.min(bx * BLOCK + BLOCK - 1) {
                        let z = map.z[iy * map.nx + ix] as f64;
                        if z <= above {
                            continue;
                        }
                        let far = distance(map.centre(ix, iy), at);
                        if far <= by {
                            each(far, z);
                        }
                    }
                }
            }
        }
    }

    /// How low the tip may come fast at `at`: `over` above the material that
    /// stands there, at every place under the ball. Far below everything where
    /// none does. A cell counts wherever in it its material may be.
    pub(super) fn fast_to(&self, at: Point, over: f64) -> f64 {
        let (radius, aside) = (self.radius, self.map.cell * std::f64::consts::FRAC_1_SQRT_2 + sim::RAPID_SLACK);
        let mut low = f64::NEG_INFINITY;
        self.cells(at, radius + aside, f64::NEG_INFINITY, |far, z| {
            let near = (far - aside).max(0.0);
            low = low.max(z - (radius - (radius * radius - near * near).sqrt()));
        });
        low + over
    }

    /// Looks at the stock where the ball's tip goes from one place to another,
    /// cutting.
    pub(super) fn cut(&mut self, from: P3, to: P3) {
        let every = self.map.cell.max(self.radius / 8.0);
        let long = distance([from[0], from[1]], [to[0], to[1]]) + (to[2] - from[2]).abs();
        if self.gone + long < every {
            self.gone += long;
            // What stands beside the tool is held to a hair, at every place.
            self.beside(to);
            return;
        }
        let steps = (long / every).ceil().max(1.0) as usize;
        for i in 1..=steps {
            let t = i as f64 / steps as f64;
            self.look([0, 1, 2].map(|k| from[k] + t * (to[k] - from[k])));
        }
        self.gone = 0.0;
    }

    fn look(&mut self, tip: P3) {
        let (at, radius) = ([tip[0], tip[1]], self.radius);
        self.squares.insert(((at[1] / SQUARE).floor() as i64, (at[0] / SQUARE).floor() as i64));
        let mut most = self.most;
        self.cells(at, radius * (1.0 - 2.0 * LIGHT), tip[2] + most, |far, z| {
            most = most.max(z - tip[2] - (radius - (radius * radius - far * far).sqrt()));
        });
        self.most = most;
        self.beside(tip);
    }

    /// Looks at what stands beside the edges and the narrow part of the tool.
    fn beside(&mut self, tip: P3) {
        let at = [tip[0], tip[1]];
        self.deepest = self.deepest.max(-tip[2]);
        for k in 0..self.lengths.len() {
            let (length, within) = self.lengths[k];
            let mut high = f64::NEG_INFINITY;
            self.cells(at, within, tip[2] + length, |_, z| high = high.max(z));
            let from = (-high).max(0.0);
            let short = -tip[2] - from - length;
            if high.is_finite() && super::reach::lacks(short, from) && self.short.is_none_or(|worst| short > worst[0]) {
                self.short = Some([short, -tip[2], from + length, from]);
            }
        }
    }

    /// Why the tool does not reach, where material stands higher beside it
    /// than its edges or its narrow part are long.
    pub(super) fn too_short(&self) -> Option<String> {
        let round = |v: f64| (v * 100.0).round() / 100.0;
        self.short.map(|[_, depth, reach, from]| super::reach::reaches_only(self.tool, round(depth), round(reach), round(from)))
    }

    /// How much more than one pass of `stepdown` stands over the path, where it
    /// is more, to a tenth of a mm.
    pub(super) fn more_than(&self, stepdown: f64) -> Option<f64> {
        (self.most > stepdown + SPARE).then(|| (self.most * 10.0).round() / 10.0)
    }

    /// Over what the path goes, as squares that do not overlap.
    pub(super) fn over(&self) -> Vec<Region> {
        let mut runs: Vec<(i64, i64, i64)> = Vec::new();
        for &(row, column) in &self.squares {
            match runs.last_mut() {
                Some(last) if last.0 == row && last.2 == column => last.2 += 1,
                _ => runs.push((row, column, column + 1)),
            }
        }
        let square = |(row, from, to): (i64, i64, i64)| {
            let [x0, x1, y0, y1] = [from, to, row, row + 1].map(|v| v as f64 * SQUARE);
            Region::new(vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]])
        };
        runs.into_iter().map(square).collect()
    }
}
