//! A part's surface by its triangles: which of them are joined, side to side, and where it has
//! gaps. Where a triangle is missing nothing says the part is there, and a mill that is held up
//! by the part alone goes into it.
//!
//! - **Two sides are one** where both their corners are the same to the bit: the reader of a
//!   part gives a corner the same number in every face that has it, and a part is placed corner
//!   by corner. What is left alone by that is joined where it lies within [`NEAR`] of another
//!   that is, as where a file or a placing rounds a corner two ways.
//! - **A side may be had by more than two**: two bodies that touch along an edge have it four
//!   times. They are joined two by two, and one that is left over is a gap.

use std::collections::HashMap;

use crate::model::Triangle;
use crate::toolpath::P3;

/// How far apart two corners may be and still be one where they are not to the bit, mm. A gap
/// no wider than this lets no mill in.
const NEAR: f64 = 1e-3;

/// Where a part's surface has gaps, from and to along the bar: sides that one triangle only
/// has. None of a surface that is closed.
pub fn gaps(part: &[Triangle]) -> Option<(f64, f64)> {
    joined(part).err()
}

/// Of each side of each triangle, the side of another that it is joined to; or where the gaps
/// are. Side `k` of triangle `t` is `3 * t + k`, from its corner `k` to the next. A triangle
/// two of whose corners are one is passed over, and so is a side no longer than [`NEAR`] that
/// is alone: theirs are `usize::MAX`.
pub(crate) fn joined(part: &[Triangle]) -> Result<Vec<usize>, (f64, f64)> {
    let (mut joined, alone) = joined_to_the_bit(part);
    let ends = |side: usize| [side % 3, (side + 1) % 3].map(|k| part[side / 3][k]);
    // Those left alone, by the cell their middles are in.
    let mut cells: HashMap<[i64; 3], Vec<usize>> = HashMap::new();
    let mut left = 0;
    for side in alone {
        let [p, q] = ends(side);
        if near(p, q) {
            continue;
        }
        let cell = [0, 1, 2].map(|k| ((p[k] + q[k]) / 2.0 / NEAR).floor() as i64);
        let other = (0..27).find_map(|i| {
            let there = cells.get_mut(&[cell[0] + i % 3 - 1, cell[1] + i / 3 % 3 - 1, cell[2] + i / 9 - 1])?;
            let same = |other: &usize| {
                let [a, b] = ends(*other);
                near(a, p) && near(b, q) || near(a, q) && near(b, p)
            };
            there.iter().position(same).map(|at| there.remove(at))
        });
        if let Some(other) = other {
            (joined[side], joined[other]) = (other, side);
            left -= 1;
        } else {
            cells.entry(cell).or_default().push(side);
            left += 1;
        }
    }
    if left == 0 {
        return Ok(joined);
    }
    let places = cells.into_values().flatten().flat_map(|side| ends(side).map(|p| p[0]));
    Err(places.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), x| (low.min(x), high.max(x))))
}

/// The sides of `triangles` that one of them alone has, counted as [`joined`] does and in their
/// order: the rim of a face.
pub(crate) fn rim(triangles: &[Triangle]) -> Vec<usize> {
    joined_to_the_bit(triangles).1
}

/// Which sides are one to the bit, and in their order those that are alone.
fn joined_to_the_bit(part: &[Triangle]) -> (Vec<usize>, Vec<usize>) {
    let mut joined = vec![usize::MAX; part.len() * 3];
    let mut single = HashMap::new();
    for (t, corners) in part.iter().enumerate() {
        let sides = [0, 1, 2].map(|k| in_order(corners[k], corners[(k + 1) % 3]).map(|p| p.map(bits)));
        if sides.iter().any(|[p, q]| p == q) {
            continue;
        }
        for (k, side) in sides.into_iter().enumerate() {
            if let Some(other) = single.remove(&side) {
                joined[3 * t + k] = other;
                joined[other] = 3 * t + k;
            } else {
                single.insert(side, 3 * t + k);
            }
        }
    }
    let mut alone: Vec<usize> = single.into_values().collect();
    alone.sort_unstable();
    (joined, alone)
}

fn near(p: P3, q: P3) -> bool {
    (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f64>() <= NEAR * NEAR
}

/// A number to the bit, 0 and -0 as one.
fn bits(v: f64) -> u64 {
    (v + 0.0).to_bits()
}

fn in_order(p: P3, q: P3) -> [P3; 2] {
    if p <= q { [p, q] } else { [q, p] }
}

#[cfg(test)]
mod tests;
