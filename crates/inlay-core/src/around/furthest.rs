//! What the lines of a round stock stand to by sixteens, so that a cut passes by
//! those it cannot reach without a look at each.
//!
//! A tool that goes round and round takes little of what is under it: most of the
//! lines were cut as deep already. Sixteen lines side by side of a row are passed by
//! where the one that stands furthest is not in the tool, on the widest of the tool
//! over them ([`super::body::Ray::passes`]). Nothing changes by it: each of them would
//! be found not to be in the tool by the same numbers.

use std::ops::Range;

use super::body::Beside;
use super::{Around, Lines};

/// How many lines are passed by at once.
pub(super) const SIDE: usize = 16;

/// The number of the line that stands furthest of each block of a row, as the lines
/// stand now.
pub(super) struct Furthest {
    /// Blocks in a row, and the numbers row by row.
    blocks: usize,
    most: Vec<f32>,
    /// The lines that count. None where all do.
    only: Option<Vec<bool>>,
}

impl Furthest {
    /// Of all the lines of `stock`, or of those that count in `only`.
    pub(super) fn of(stock: &Around, only: Option<Vec<bool>>) -> Furthest {
        let blocks = stock.map.nx.div_ceil(SIDE);
        let mut furthest = Furthest { blocks, most: vec![0.0; blocks * stock.rows()], only };
        for row in 0..stock.rows() {
            for block in 0..blocks {
                furthest.count(row, block, stock.numbers(row));
            }
        }
        furthest
    }

    #[cfg(test)]
    pub(super) fn is_right(&self, stock: &Around) -> bool {
        self.most == Furthest::of(stock, self.only.clone()).most
    }

    /// Whether a line counts.
    #[inline]
    pub(super) fn counts(&self, line: usize) -> bool {
        self.only.as_ref().is_none_or(|only| only[line])
    }

    /// The number of the furthest line of a block: under every number where none counts.
    #[inline]
    pub(super) fn of_block(&self, row: usize, block: usize) -> f32 {
        self.most[row * self.blocks + block]
    }

    /// Counts a block anew, `numbers` being those of its row.
    pub(super) fn count(&mut self, row: usize, block: usize, numbers: &[f32]) {
        let first = block * SIDE;
        let some = &numbers[first..(first + SIDE).min(numbers.len())];
        let most = match &self.only {
            None => some.iter().fold(f32::NEG_INFINITY, |most, z| if *z > most { *z } else { most }),
            Some(only) => {
                let counts = &only[row * numbers.len() + first..];
                some.iter().zip(counts).filter(|(_, counts)| **counts).fold(f32::NEG_INFINITY, |most, (z, _)| most.max(*z))
            }
        };
        self.most[row * self.blocks + block] = most;
    }
}

/// The cells along the bar under a tool, and the blocks they are in.
#[derive(Default)]
pub(super) struct Under {
    /// The tool's radius and where its middle is along the bar.
    at: Option<[f64; 2]>,
    pub(super) columns: Vec<(usize, Beside)>,
    pub(super) blocks: Vec<Sixteen>,
}

/// The cells under a tool that are in one block.
pub(super) struct Sixteen {
    pub(super) block: usize,
    /// Which of [`Under::columns`].
    pub(super) columns: Range<usize>,
    /// Half as wide as the tool is over the widest of them.
    pub(super) half: f64,
}

impl Under {
    /// Under a tool of `radius` with its middle at `x`.
    pub(super) fn at(&mut self, lines: &Lines, radius: f64, x: f64) -> &Under {
        if self.at == Some([radius, x]) {
            return self;
        }
        self.at = Some([radius, x]);
        self.columns.clear();
        self.columns.extend(lines.columns_under(radius, x));
        self.blocks.clear();
        for (k, (i, beside)) in self.columns.iter().enumerate() {
            match self.blocks.last_mut() {
                Some(some) if some.block == i / SIDE => {
                    some.columns.end = k + 1;
                    some.half = some.half.max(beside.half);
                }
                _ => self.blocks.push(Sixteen { block: i / SIDE, columns: k..k + 1, half: beside.half }),
            }
        }
        self
    }
}
