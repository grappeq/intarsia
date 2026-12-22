//! A second reader of a bar's views at any angle about X, for measuring only:
//! what the core's walk (`views/walk.rs`) is compared with. Nothing outside
//! these tests calls it.
//!
//! **The squares** ([`squares`]): each cross-section is drawn once on squares,
//! a bit each, by every view, and any number of views read from it. The frame
//! is the walk's. It asks the same question of a square as the walk of a box:
//! its lowest corner, as the view sees it, against the highest of the cells it
//! stands over.

use crate::sim::HeightMap;
use crate::views::walk::{Bar, Rectangle, Section, View, SLIVER};

/// The cosine and sine of an angle in degrees.
fn turn(angle: f64) -> (f64, f64) {
    let (s, c) = angle.to_radians().sin_cos();
    (c, s)
}

/// The rows of a view that `u` from `u0` to `u1` stands over: none where it
/// lies wholly beside the bar.
fn over(map: &HeightMap, u0: f64, u1: f64) -> Option<(usize, usize)> {
    let at = |u: f64| ((u - map.start[1]) / map.cell).floor();
    let (a, b) = (at(u0 + SLIVER), at(u1 - SLIVER));
    (b >= 0.0 && a < map.ny as f64).then(|| (a.max(0.0) as usize, (b as usize).min(map.ny - 1)))
}

/// Half the width of a square one cell wide, seen turned by `c`, `s`.
fn reach(cell: f64, (c, s): (f64, f64)) -> f64 {
    cell / 2.0 * (c.abs() + s.abs())
}

/// The squares of one cross-section: `n[1]` rows up of `n[0]` squares, a bit
/// each, laid from the middle of the bar turned by `frame` degrees.
struct Squares {
    n: [usize; 2],
    words: usize,
    bits: Vec<u64>,
}

impl Squares {
    fn clear(&mut self, b: usize, from: usize, to: usize) {
        let row = &mut self.bits[b * self.words..(b + 1) * self.words];
        let (first, last) = (from / 64, to / 64);
        let (low, high) = (!0u64 << (from % 64), !0u64 >> (63 - to % 64));
        if first == last {
            row[first] &= !(low & high);
        } else {
            row[first] &= !low;
            row[first + 1..last].fill(0);
            row[last] &= !high;
        }
    }

    /// Clears every square that lies wholly within `u0` to `u1` and above
    /// `v0`, up to `v1`, of a view turned by `c`, `s` against the squares.
    fn clear_above(&mut self, cell: f64, (c, s): (f64, f64), [u0, u1, v0, v1]: [f64; 4], [open0, open1]: [bool; 2]) {
        let r = reach(cell, (c, s)) - SLIVER;
        let start = self.n.map(|n| -(n as f64) * cell / 2.0);
        let ends = [-u0 * s + v0 * c, -u0 * s + v1 * c, -u1 * s + v0 * c, -u1 * s + v1 * c];
        let of = |v: f64| ((v - start[1]) / cell).floor().clamp(0.0, self.n[1] as f64 - 1.0) as usize;
        let (low, high) = (ends.iter().copied().fold(f64::MAX, f64::min), ends.iter().copied().fold(f64::MIN, f64::max));
        for b in of(low - 2.0 * cell)..=of(high + 2.0 * cell) {
            let up = start[1] + (b as f64 + 0.5) * cell;
            // The middles along the row that lie far enough in: each bound
            // `k * middle >= least`.
            let (mut from, mut to) = (f64::MIN, f64::MAX);
            let mut bound = |k: f64, least: f64| {
                if k.abs() < 1e-9 {
                    if least > 0.0 {
                        to = f64::MIN;
                    }
                } else if k > 0.0 {
                    from = from.max(least / k);
                } else {
                    to = to.min(least / k);
                }
            };
            if !open0 {
                bound(c, u0 + r + up * s);
            }
            if !open1 {
                bound(-c, r - u1 - up * s);
            }
            bound(s, v0 + r - up * c);
            let a = ((from - start[0]) / cell - 0.5).ceil().max(0.0);
            let z = ((to - start[0]) / cell - 0.5).floor().min(self.n[0] as f64 - 1.0);
            if a <= z {
                self.clear(b, a as usize, z as usize);
            }
        }
    }

    /// Clears what a view with heights `z` over its rows says is gone. A
    /// square is gone where its lowest corner lies above the highest cell it
    /// stands over: so for each run of cells of one height, the squares above
    /// that height within the widest stretch round it that stands no higher.
    /// Runs of uncut cells away from a cut take only air.
    fn draw(&mut self, cell: f64, turned: (f64, f64), z: &[f32], fresh: &[f32], high: f64, runs: &mut Vec<[usize; 3]>) {
        let ny = z.len();
        let start = -(ny as f64) * cell / 2.0;
        let cut = |j: usize| z[j] < fresh[j];
        // Runs whose stretch has not ended, higher ones first: the first cell
        // of the stretch, a cell of the run, and whether a cut is near.
        runs.clear();
        for j in 0..=ny {
            let here = z.get(j).copied().unwrap_or(f32::INFINITY);
            let near = j < ny && (j.saturating_sub(2)..(j + 3).min(ny)).any(cut);
            let mut from = j;
            while let Some(&[first, at, was]) = runs.last() {
                if z[at] > here {
                    break;
                }
                runs.pop();
                from = first;
                if z[at] == here {
                    runs.push([first, at, was | usize::from(near)]);
                    break;
                }
                if was == 1 {
                    let across = [start + first as f64 * cell, start + j as f64 * cell];
                    self.clear_above(cell, turned, [across[0], across[1], f64::from(z[at]) + high, high], [first == 0, j == ny]);
                }
            }
            if j < ny && runs.last().is_none_or(|&[_, at, _]| z[at] != here) {
                runs.push([from, j, usize::from(near)]);
            }
        }
    }

    /// Raises `out`, a height for each row of a view turned by `c`, `s`
    /// against the squares, to the top of every square left.
    fn read(&self, cell: f64, (c, s): (f64, f64), map: &HeightMap, high: f64, out: &mut [f32]) {
        let (r, w) = (reach(cell, (c, s)), self.words);
        let start = self.n.map(|n| -(n as f64) * cell / 2.0);
        for b in 0..self.n[1] {
            for k in 0..w {
                let here = self.bits[b * w + k];
                if here == 0 {
                    continue;
                }
                // Only a square with none beside it on some side can be the
                // highest over a cell.
                let of = |b: usize, k: usize| self.bits[b * w + k];
                let left = here << 1 | if k > 0 { of(b, k - 1) >> 63 } else { 0 };
                let right = here >> 1 | if k + 1 < w { of(b, k + 1) << 63 } else { 0 };
                let below = if b > 0 { of(b - 1, k) } else { 0 };
                let above = if b + 1 < self.n[1] { of(b + 1, k) } else { 0 };
                let mut edge = here & !(left & right & below & above);
                while edge != 0 {
                    let a = k * 64 + edge.trailing_zeros() as usize;
                    edge &= edge - 1;
                    let (x, y) = (start[0] + (a as f64 + 0.5) * cell, start[1] + (b as f64 + 0.5) * cell);
                    let (u, v) = (x * c - y * s, x * s + y * c);
                    if let Some((from, to)) = over(map, u - r, u + r) {
                        let top = (v + r - high) as f32;
                        for z in &mut out[from..=to] {
                            *z = z.max(top);
                        }
                    }
                }
            }
        }
    }
}

/// Cross-sections drawn at once, so that a view's rows are read a stretch at
/// a time and not a cell of each.
const AT_ONCE: usize = 16;

/// Draws each cross-section on squares laid at `frame` degrees by every view
/// of `views` and by the uncut bar, and lowers each of `reads` to what is
/// left as it sees it. A read view that has cut is to be in `views` too.
/// Returns the bytes held beside the views meanwhile.
pub fn squares(bar: &Bar<Rectangle>, views: &[View], frame: f64, reads: &mut [View]) -> usize {
    let cell = bar.cell;
    let n = bar.section.half(frame).map(|half| (2.0 * half / cell - 1e-6).ceil().max(1.0) as usize);
    let words = n[0].div_ceil(64);
    let mut whole = Squares { n, words, bits: vec![!0; words * n[1]] };
    for b in 0..n[1] {
        if n[0] % 64 != 0 {
            whole.bits[(b + 1) * words - 1] = !0 >> (64 - n[0] % 64);
        }
    }
    // The four faces of the bar.
    let Rectangle { deep, thick } = bar.section;
    for (angle, half) in [(0.0, thick), (90.0, deep), (180.0, thick), (270.0, deep)] {
        let far = deep + thick;
        whole.clear_above(cell, turn(angle - frame), [-far, far, half / 2.0, far], [true, true]);
    }
    let of = |view: &View| (turn(view.angle - frame), bar.section.half(view.angle)[1]);
    let fresh: Vec<Vec<f32>> = views.iter().map(|v| Bar { len: cell, ..*bar }.fresh(v.angle).map.z).collect();
    let mut columns: Vec<Vec<f32>> = views.iter().map(|v| vec![0.0; v.map.ny * AT_ONCE]).collect();
    let mut tops: Vec<Vec<f32>> = reads.iter().map(|v| vec![0.0; v.map.ny * AT_ONCE]).collect();
    let mut drawn = Squares { n, words, bits: whole.bits.clone() };
    let mut runs = Vec::new();
    let nx = views.first().map_or(0, |v| v.map.nx);
    for x in (0..nx).step_by(AT_ONCE) {
        let wide = AT_ONCE.min(nx - x);
        for (view, column) in views.iter().zip(&mut columns) {
            let ny = view.map.ny;
            for (j, row) in view.map.z.chunks(nx).enumerate() {
                for (k, z) in row[x..x + wide].iter().enumerate() {
                    column[k * ny + j] = *z;
                }
            }
        }
        for k in 0..wide {
            drawn.bits.copy_from_slice(&whole.bits);
            for ((view, column), fresh) in views.iter().zip(&columns).zip(&fresh) {
                let (turned, high) = of(view);
                let ny = view.map.ny;
                drawn.draw(cell, turned, &column[k * ny..(k + 1) * ny], fresh, high, &mut runs);
            }
            for (view, top) in reads.iter().zip(&mut tops) {
                let ((c, s), high) = of(view);
                let out = &mut top[k * view.map.ny..(k + 1) * view.map.ny];
                out.fill(-2.0 * high as f32);
                drawn.read(cell, (c, s), &view.map, high, out);
            }
        }
        for (view, top) in reads.iter_mut().zip(&tops) {
            let ny = view.map.ny;
            for (j, row) in view.map.z.chunks_mut(nx).enumerate() {
                for (k, z) in row[x..x + wide].iter_mut().enumerate() {
                    *z = z.min(top[k * ny + j]);
                }
            }
        }
    }
    let floats: usize = columns.iter().chain(&tops).chain(&fresh).map(|c| c.len() * 4).sum();
    floats + (whole.bits.len() + drawn.bits.len()) * 8 + runs.capacity() * 24
}
