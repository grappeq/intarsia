//! What of a part may stand over a triangle of it, found without a walk over
//! all of the part.
//!
//! A part of curved faces has as many triangles that look down as look up,
//! hundreds of thousands of each, and each of the second is held against
//! those of the first whose shadow's box meets its own. The boxes are sorted
//! into layers of squares: a layer for each size of box along X and along Y,
//! its squares no smaller than its boxes, so that a box begins in one square
//! and ends in it or in the next. Each is kept once, in the square it begins
//! in, whatever its size: the memory is a few numbers a triangle, and a
//! triangle as large as the part, or long and thin, is one of a layer of its
//! like and in no small one's way.
//!
//! What is given is what a walk over all of them gives, in the same order.

use std::collections::BTreeMap;

use super::bounds_of;
use crate::geom::Point;
use crate::model::Triangle;
use crate::toolpath::P3;

/// A triangle that may stand over another, with its shadow's box (least x,
/// least y, most x, most y) and its top.
pub(super) type Standing = (Triangle, [f64; 4], f64);

/// Whether one that may stand over a triangle from `low` to `high` is near
/// it: its top higher than the triangle's foot, and the boxes of their
/// shadows sharing more than a side.
pub(super) fn near(over: &Standing, low: P3, high: P3) -> bool {
    let (_, b, top) = over;
    !(*top <= low[2] + 1e-9 || b[0] >= high[0] || b[2] <= low[0] || b[1] >= high[1] || b[3] <= low[1])
}

/// The box round all of the shadows is counted in 2 to this many steps along
/// each axis, and a layer's square is 2 to some lesser power of them.
const STEPS: u32 = 16;

/// Boxes of about one size.
struct Layer {
    /// A step's place shifted right by this is its square's, along X and Y.
    shift: [u32; 2],
    /// The first square that a box of the layer begins in, along X and Y, and
    /// how many squares there are from it to the last.
    first: [u32; 2],
    count: [u32; 2],
    /// Where each square's triangles begin in `items`, square by square.
    starts: Vec<u32>,
    items: Vec<u32>,
}

/// Every triangle that may stand over another.
pub(super) struct Over {
    all: Vec<Standing>,
    low: [f64; 2],
    step: [f64; 2],
    layers: Vec<Layer>,
}

impl Over {
    /// Of triangles with finite corners.
    pub fn new(triangles: &[Triangle]) -> Over {
        let all: Vec<Standing> = triangles
            .iter()
            .map(|d| {
                let (low, high) = bounds_of(d);
                (*d, [low[0], low[1], high[0], high[1]], high[2])
            })
            .collect();
        let (mut low, mut high) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for (_, b, _) in &all {
            low = [low[0].min(b[0]), low[1].min(b[1])];
            high = [high[0].max(b[2]), high[1].max(b[3])];
        }
        // All in a line, the box has no width, and any step will do.
        let step = [0, 1].map(|a| ((high[a] - low[a]) / f64::from(1u32 << STEPS)).max(1e-9));
        let mut over = Over { all, low, step, layers: Vec::new() };
        let begins: Vec<[u32; 2]> = over.all.iter().map(|(_, b, _)| over.steps([b[0], b[1]])).collect();
        let mut sizes: BTreeMap<[u32; 2], Vec<u32>> = BTreeMap::new();
        for (i, (_, b, _)) in over.all.iter().enumerate() {
            let end = over.steps([b[2], b[3]]);
            // The least square of which the box takes no more than two.
            let shift = [0, 1].map(|a| (0..=STEPS).find(|s| (end[a] >> s) - (begins[i][a] >> s) <= 1).unwrap_or(STEPS));
            sizes.entry(shift).or_default().push(i as u32);
        }
        over.layers = sizes.into_iter().map(|(shift, of)| Layer::new(shift, &of, &begins)).collect();
        over
    }

    /// The step a point lies in along X and Y, the first or the last where it
    /// lies off them all. A place further along is never in an earlier step,
    /// so boxes that meet have a step in common, wherever they lie.
    fn steps(&self, p: Point) -> [u32; 2] {
        [0, 1].map(|a| (((p[a] - self.low[a]) / self.step[a]).max(0.0) as u32).min((1 << STEPS) - 1))
    }

    /// Those [`near`] a triangle, in the order they were given in.
    pub fn near(&self, t: &Triangle) -> Vec<Standing> {
        let (low, high) = bounds_of(t);
        let (from, to) = (self.steps([low[0], low[1]]), self.steps([high[0], high[1]]));
        let mut found: Vec<u32> = Vec::new();
        for layer in &self.layers {
            // A box that ends in a square may begin in the one before it.
            let from = [0, 1].map(|a| (from[a] >> layer.shift[a]).saturating_sub(1).max(layer.first[a]));
            let to = [0, 1].map(|a| (to[a] >> layer.shift[a]).min(layer.first[a] + layer.count[a] - 1));
            if from[0] > to[0] {
                continue;
            }
            for y in from[1]..=to[1] {
                // The squares of a row are side by side, and so are theirs.
                let (a, b) = (layer.square([from[0], y]), layer.square([to[0], y]));
                let items = &layer.items[layer.starts[a] as usize..layer.starts[b + 1] as usize];
                found.extend(items.iter().filter(|&&i| near(&self.all[i as usize], low, high)));
            }
        }
        found.sort_unstable();
        found.into_iter().map(|i| self.all[i as usize]).collect()
    }

    /// How many numbers the layers keep, all together.
    #[cfg(test)]
    pub fn kept(&self) -> usize {
        self.layers.iter().map(|l| l.starts.len() + l.items.len()).sum()
    }
}

impl Layer {
    /// The layer of the triangles `of`, at least one, which begin at the
    /// steps `begins`.
    fn new(mut shift: [u32; 2], of: &[u32], begins: &[[u32; 2]]) -> Layer {
        let (mut first, mut last) = ([u32::MAX; 2], [0; 2]);
        for &i in of {
            for a in 0..2 {
                first[a] = first[a].min(begins[i as usize][a] >> shift[a]);
                last[a] = last[a].max(begins[i as usize][a] >> shift[a]);
            }
        }
        // No more squares than twice the triangles: larger ones, of which a
        // box still takes no more than two.
        let count = loop {
            let count = [last[0] - first[0] + 1, last[1] - first[1] + 1];
            if u64::from(count[0]) * u64::from(count[1]) <= 2 * of.len() as u64 {
                break count;
            }
            let a = usize::from(count[1] > count[0]);
            (shift[a], first[a], last[a]) = (shift[a] + 1, first[a] >> 1, last[a] >> 1);
        };
        let squares = count[0] as usize * count[1] as usize;
        let mut layer = Layer { shift, first, count, starts: vec![0; squares + 1], items: vec![0; of.len()] };
        let square = |layer: &Layer, i: u32| layer.square([0, 1].map(|a| begins[i as usize][a] >> shift[a]));
        for &i in of {
            let s = square(&layer, i);
            layer.starts[s + 1] += 1;
        }
        for s in 0..squares {
            layer.starts[s + 1] += layer.starts[s];
        }
        let mut next = layer.starts.clone();
        for &i in of {
            let s = square(&layer, i);
            layer.items[next[s] as usize] = i;
            next[s] += 1;
        }
        layer
    }

    /// The place in `starts` of a square of the layer.
    fn square(&self, at: [u32; 2]) -> usize {
        (at[1] - self.first[1]) as usize * self.count[0] as usize + (at[0] - self.first[0]) as usize
    }
}
