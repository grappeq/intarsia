//! The round stock at one point of a list as it is drawn: how far from the axis
//! material stands, and how that differs from the parts, thinned.
//!
//! - **Along the bar** a block is a whole number of cells. **Round it** a row shown is a
//!   direction, and takes in the lines nearer to it than to any other shown, so the
//!   directions shown are evenly apart whatever is left out.
//! - **Of a block the furthest out** is shown, a line at a corner of a rectangular bar
//!   with them: no less than stands.
//! - **The difference counts as the check does**: material left as [`super::left_on`]
//!   says it, a cut as [`super::cut_into`] does, from the smallest difference said. Of a
//!   block that holds both a cut is shown before any material left, so that a thin cut
//!   is not lost beside a thick rest: as in the flat views' picture
//!   ([`crate::against::thinned`]).

use super::left::{outline_of, says_left};
use super::Around;
use crate::against::HAIR;

/// The most numbers handed out of one kind.
pub const MOST_SHOWN: usize = 200_000;

/// The round stock at one point of a list, thinned to be drawn.
#[derive(Debug, Clone)]
pub struct Shown {
    pub columns: usize,
    pub rows: usize,
    /// How long a column is along the bar, mm, and where the first begins.
    pub cell: f64,
    pub start: f64,
    /// The circle the bar sweeps, mm from the axis.
    pub reaches: f64,
    /// Row by row, row `k` in the direction `k * 360 / rows`: how far from the axis
    /// material stands, mm, 0 where the bar is cut through or ends.
    pub radii: Vec<f32>,
    /// As many: over 0 for material left on a part, under 0 for a cut into it, 0 where
    /// neither is said, NaN off every part. Empty where no part is checked.
    pub against: Vec<f32>,
}

/// Two are the same when every number is, "no part here" being the same as itself.
impl PartialEq for Shown {
    fn eq(&self, other: &Self) -> bool {
        let same = |a: &[f32], b: &[f32]| a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits());
        (self.columns, self.rows) == (other.columns, other.rows)
            && [self.cell, self.start, self.reaches].map(f64::to_bits) == [other.cell, other.start, other.reaches].map(f64::to_bits)
            && same(&self.radii, &other.radii)
            && same(&self.against, &other.against)
    }
}

/// How many cells along the bar are one, and how many rows are shown, of `nx` cells by
/// `rows` directions, for no more than `most` numbers. The rows are a multiple of four,
/// as the stock's are, so that each quarter turn is one of them.
fn thinned_to(nx: usize, rows: usize, most: usize) -> (usize, usize) {
    if nx * rows <= most {
        return (1, rows);
    }
    let stride = ((nx * rows) as f64 / most as f64).sqrt().ceil() as usize;
    // Of a bar far longer than it is round, more cells are one.
    let stride = stride.max(nx.div_ceil(most / 4));
    (stride, (most / nx.div_ceil(stride) / 4 * 4).clamp(4, rows))
}

impl Shown {
    /// Of the stock `now`. `parts` are the lines of each part checked that are at hand
    /// ([`super::both_lines_of`]), None where no part is checked; `smallest` is the
    /// smallest difference said.
    pub fn of(now: &Around, parts: Option<&[[&[f32]; 2]]>, smallest: f64) -> Shown {
        Shown::within(now, parts, smallest, MOST_SHOWN)
    }

    pub(super) fn within(now: &Around, parts: Option<&[[&[f32]; 2]]>, smallest: f64, most: usize) -> Shown {
        let map = now.map();
        let nx = map.nx;
        let (stride, rows) = thinned_to(nx, map.ny, most);
        let columns = nx.div_ceil(stride);
        let row_of = |degrees: f64| (degrees * rows as f64 / 360.0).round() as usize % rows;

        let mut radii = vec![0.0f32; columns * rows];
        for row in 0..now.rows() {
            let shown = &mut radii[row_of(now.direction(row)) * columns..][..columns];
            for (block, numbers) in shown.iter_mut().zip(now.numbers(row).chunks(stride)) {
                *block = numbers.iter().fold(*block, |most, z| most.max(super::out(now.sweeps(), *z) as f32));
            }
        }

        let against = parts.map_or_else(Vec::new, |parts| {
            let mut against = vec![f32::NAN; columns * rows];
            for part in parts.iter().filter(|part| part.iter().all(|lines| lines.len() == map.z.len())) {
                let outline = outline_of(part[1], nx);
                for row in 0..map.ny {
                    let shown = &mut against[row_of(now.direction(row)) * columns..][..columns];
                    for i in 0..nx {
                        let at = row * nx + i;
                        let differs = differs([part[0][at], part[1][at], outline[i], map.z[at]], now.sweeps(), smallest);
                        let block = &mut shown[i / stride];
                        if worse(differs, *block) {
                            *block = differs;
                        }
                    }
                }
            }
            against
        });
        Shown { columns, rows, cell: map.cell * stride as f64, start: map.start[0], reaches: now.sweeps(), radii, against }
    }
}

/// What is said of one line: the part's `least` and `most` round it, how far out the part
/// reaches anywhere round the bar, and where the stock stands, each counted from the
/// circle swept.
fn differs([least, most, outline, stands]: [f32; 4], sweeps: f64, smallest: f64) -> f32 {
    if least.is_nan() {
        return f32::NAN;
    }
    if least - stands >= smallest as f32 - HAIR {
        return stands - least;
    }
    let from_the_axis = [most, outline, stands].map(|z| (sweeps + f64::from(z)).max(0.0));
    if says_left(from_the_axis, smallest).contains(&true) { stands - most } else { 0.0 }
}

/// Whether `a` is to be shown and not `b`: a cut before material left, and of either the more.
fn worse(a: f32, b: f32) -> bool {
    if a.is_nan() || b.is_nan() {
        return b.is_nan() && !a.is_nan();
    }
    if a < 0.0 || b < 0.0 { a < b } else { a > b }
}
