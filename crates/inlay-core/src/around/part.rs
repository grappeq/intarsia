//! A part as the round stock sees it, and what a cut took of it.
//!
//! For each line of the round stock, how far from the axis the part reaches
//! along it, from the part's triangles as it lies in the bar. A step cut into
//! the part where a line stands nearer the axis than the part reaches.
//!
//! **It is the flat check turned round** ([`crate::against::difference`]),
//! with its limits:
//!
//! - A line is held against the lowest of it and its eight neighbours, so a
//!   wall of the part that falls between two lines gives nothing, and beside a
//!   line the part is not on nothing counts: along its ends.
//! - Where the part is hollow under its outermost it is not seen, and how deep
//!   a cut goes there counts the hollow, down to the axis at most.
//! - A wall that stands along a line, upright under the tool, gives nothing.

use serde::Serialize;

use super::Around;
use crate::against::HAIR;
use crate::geom::length;
use crate::model::Triangle;

/// Lines within this of the deepest, mm, are where it is deepest.
pub(super) const AS_DEEP: f64 = 1e-4;

/// A cut into a part, found on the round stock.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CutRound {
    /// How deep at most, mm towards the axis, to a ten-thousandth.
    pub most: f64,
    /// Where that is: mm along the bar from its low end, to a hundredth, and
    /// degrees round it as [`crate::axis::Angle`] counts, to a tenth.
    pub along: f64,
    pub round: f64,
    /// How much of the part's surface is cut into, mm².
    pub area: f64,
}

/// For each line of `like`, in the order of its map, the least that a part
/// reaches along it and its eight neighbours: its number as the map's are,
/// counted from the circle swept, and NaN where it is on none of one of them.
/// `part` is its triangles as it lies in the bar as that first lay: X along the
/// bar from its low end, Y to the back and Z up from the axis.
pub fn lines_of(part: &[Triangle], like: &Around) -> Vec<f32> {
    let [least, _] = both_lines_of(part, like);
    least
}

/// The lines of [`lines_of`], and beside them the most that the part reaches along
/// each line and those of its eight neighbours it is on: what material left on it
/// is held against ([`super::left_on`]). NaN there where it is on none of the nine.
pub fn both_lines_of(part: &[Triangle], like: &Around) -> [Vec<f32>; 2] {
    let (nx, rows) = (like.map().nx, like.map().ny);
    let mut out = vec![f32::NAN; nx * rows];
    for triangle in part.iter().filter(|t| t.iter().flatten().all(|v| v.is_finite())) {
        lay(triangle, like, &mut out);
    }
    // `f32::max` passes over a NaN, so beside the part's end it takes the lines it is on.
    [of_nine(&out, nx, rows, |a, b| if a.is_nan() || b.is_nan() { f32::NAN } else { a.min(b) }), of_nine(&out, nx, rows, f32::max)]
}

/// Lays one triangle: on each line it crosses, how far out it does, where that
/// is further than what was there.
fn lay(triangle: &Triangle, like: &Around, out: &mut [f32]) {
    let map = like.map();
    let (nx, rows) = (map.nx, map.ny);
    let low = triangle.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
    let high = triangle.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);
    let column = |x: f64| map.column_of(x).floor().clamp(0.0, nx as f64) as usize;
    for i in column(low)..(column(high) + 1).min(nx) {
        let Some([p, q]) = sliced(triangle, map.centre(i, 0)[0]) else {
            continue;
        };
        let (dy, dz) = (q[0] - p[0], q[1] - p[1]);
        let furthest = length(p[0], p[1]).max(length(q[0], q[1]));
        let across = p[0] * dz - p[1] * dy;
        let step = 360.0 / rows as f64;
        let from = p[0].atan2(p[1]).to_degrees();
        let by = (q[0].atan2(q[1]).to_degrees() - from + 180.0).rem_euclid(360.0) - 180.0;
        // A hair wide of its ends, so that no line falls between two triangles.
        let first = (from.min(from + by) / step - 1e-6).ceil() as i64;
        let last = (from.max(from + by) / step + 1e-6).floor() as i64;
        for k in first..=last {
            let row = k.rem_euclid(rows as i64) as usize;
            let [s, c] = like.directions[row];
            let turn = s * dz - c * dy;
            // A piece that runs along the line itself reaches to its far end.
            let reach = if turn.abs() < 1e-12 { furthest } else { (across / turn).clamp(0.0, furthest) };
            let slot = &mut out[row * nx + i];
            *slot = slot.max((reach - like.sweeps()) as f32);
        }
    }
}

/// Where a triangle is cut by the plane across the bar at `x`: the two ends of
/// the cut, across and up. None where the plane only touches it.
fn sliced(triangle: &Triangle, x: f64) -> Option<[[f64; 2]; 2]> {
    let mut ends = [[0.0; 2]; 2];
    let mut n = 0;
    for k in 0..3 {
        let (a, b) = (triangle[k], triangle[(k + 1) % 3]);
        if (a[0] <= x) != (b[0] <= x) {
            let t = (x - a[0]) / (b[0] - a[0]);
            ends[n] = [a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
            n += 1;
        }
    }
    (n == 2).then_some(ends)
}

/// The one that `pick` takes of each line and its eight neighbours, round the bar
/// past the last row to the first: NaN at the bar's ends.
fn of_nine(all: &[f32], nx: usize, rows: usize, pick: impl Fn(f32, f32) -> f32) -> Vec<f32> {
    let mut along = vec![f32::NAN; all.len()];
    for (from, to) in all.chunks(nx).zip(along.chunks_mut(nx)) {
        for (i, three) in from.windows(3).enumerate() {
            to[i + 1] = pick(pick(three[0], three[1]), three[2]);
        }
    }
    let mut out = vec![f32::NAN; all.len()];
    for row in 0..rows {
        let (before, after) = ((row + rows - 1) % rows, (row + 1) % rows);
        for i in 0..nx {
            out[row * nx + i] = pick(pick(along[before * nx + i], along[row * nx + i]), along[after * nx + i]);
        }
    }
    out
}

/// What was cut of a part whose lines are `part` ([`lines_of`]) between two
/// states of one bar: at each line from where it stood before, or from the part
/// where that is lower, to where it stands now, where that comes to `smallest`
/// or more. The numbers of `before` are those of its map.
pub fn cut_into(part: &[f32], before: &[f32], after: &Around, smallest: f64) -> Option<CutRound> {
    let map = after.map();
    let nx = map.nx;
    if part.len() != map.z.len() || before.len() != map.z.len() {
        return None;
    }
    let least = smallest as f32 - HAIR;
    let arc = std::f64::consts::TAU / map.ny as f64 * map.cell;
    let (mut most, mut at, mut area) = (0.0f64, Vec::new(), 0.0);
    for (index, ((&part, &before), &now)) in part.iter().zip(before).zip(&map.z).enumerate() {
        let taken = part.min(before) - now;
        if part.is_nan() || taken < least {
            continue;
        }
        let taken = f64::from(taken);
        area += (after.sweeps() + f64::from(part)).max(0.0) * arc;
        if taken > most + AS_DEEP {
            (most, at) = (taken, vec![index]);
        } else if taken >= most - AS_DEEP {
            most = most.max(taken);
            at.push(index);
        }
    }
    let index = middle_of(after, at)?;
    Some(CutRound {
        most: rounded(most, 1e4),
        along: rounded(map.centre(index % nx, 0)[0], 100.0),
        round: rounded(after.direction(index / nx), 10.0) % 360.0,
        area: rounded(area, 100.0),
    })
}

pub(super) fn rounded(v: f64, scale: f64) -> f64 {
    (v * scale).round() / scale + 0.0
}

/// Of the lines `at`, by their places in the map, the one nearest their middle,
/// round the bar as along it.
pub(super) fn middle_of(after: &Around, at: Vec<usize>) -> Option<usize> {
    let (map, nx) = (after.map(), after.map().nx);
    let n = at.len() as f64;
    let place = |index: usize| {
        let [s, c] = after.directions[index / nx];
        [map.centre(index % nx, 0)[0], s * after.sweeps(), c * after.sweeps()]
    };
    let middle = at.iter().fold([0.0; 3], |sum, &index| {
        let p = place(index);
        [0, 1, 2].map(|k| sum[k] + p[k] / n)
    });
    let off = |index: usize| place(index).iter().zip(middle).map(|(a, b)| (a - b) * (a - b)).sum::<f64>();
    at.into_iter().min_by(|a, b| off(*a).total_cmp(&off(*b)))
}

impl CutRound {
    /// What a step says that cut into the part `name`.
    pub fn said(&self, name: &str) -> String {
        let to = |v: f64, places: usize| {
            let s = format!("{v:.places$}");
            if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s }
        };
        let area = if self.area < 0.1 { "less than 0.1 mm²".to_string() } else { format!("about {} mm²", to(self.area, usize::from(self.area < 10.0))) };
        format!(
            "Cuts into the part \"{name}\": up to {} mm deep, the deepest {} mm along the bar and {} degrees round it, over {area}.",
            to(self.most, 2),
            to(self.along, 1),
            to(self.round, 1)
        )
    }
}
