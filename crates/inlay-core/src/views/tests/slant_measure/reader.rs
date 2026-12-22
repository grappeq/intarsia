//! Two readers of a bar's views at any angle about X, for measuring only:
//! nothing outside these tests calls them, and no list turns to a slant.
//!
//! The bar's cross-section is looked at from its middle: `y` across and `z`
//! up as it first lay. A view at `angle` degrees has `u` across and `v` up
//! as the bar lies turned by that angle about X. Its map holds heights below
//! the highest the bar reaches there, one row of cells for each step along
//! `u`, laid the same way from the middle in every view, so that two views
//! half a turn apart meet cell for cell.
//!
//! - **The walk** ([`walk`]): down each column of the view that comes up, box
//!   by box, every other view asked whether the box lies wholly above it.
//! - **The squares** ([`squares`]): each cross-section drawn once on squares,
//!   a bit each, by every view, and any number of views read from it.
//!
//! Both ask the same question of a box: its lowest corner, as the view sees
//! it, against the highest of the cells it stands over.

use crate::sim::HeightMap;

/// As `cubes.rs` has it: what lies less than this into a surface, or over a
/// cell beside, mm, is no material.
pub const SLIVER: f64 = 1e-4;

/// A bar `len` long along X, `deep` and `thick` across as it first lay.
#[derive(Clone, Copy, Debug)]
pub struct Bar {
    pub len: f64,
    pub deep: f64,
    pub thick: f64,
    pub cell: f64,
}

/// The bar as cut from one direction.
#[derive(Clone)]
pub struct View {
    pub angle: f64,
    pub map: HeightMap,
}

/// The cosine and sine of an angle in degrees.
fn turn(angle: f64) -> (f64, f64) {
    let (s, c) = angle.to_radians().sin_cos();
    (c, s)
}

/// The highest of a rectangle `2a` by `2b` turned by `c`, `s`, over `u` from
/// `u0` to `u1`, seen from its middle.
fn roof(a: f64, b: f64, (c, s): (f64, f64), u0: f64, u1: f64) -> f64 {
    let wide = a * c.abs() + b * s.abs();
    let peak = (a * s.signum() * c - b * c.signum() * s).clamp(u0.min(wide), u1.max(-wide));
    let u = peak.clamp(-wide, wide);
    let by = |n: f64, d: f64| if d.abs() < 1e-9 { f64::INFINITY } else { n / d.abs() };
    by(a - u * c * s.signum(), s).min(by(b + u * s * c.signum(), c))
}

impl Bar {
    /// Half as wide, and half as high, as the bar is seen at an angle.
    pub fn half(&self, angle: f64) -> [f64; 2] {
        let (c, s) = turn(angle);
        let (a, b) = (self.deep / 2.0, self.thick / 2.0);
        [a * c.abs() + b * s.abs(), a * s.abs() + b * c.abs()]
    }

    /// Cells that cover `2 half` mm, laid from the middle.
    fn across(&self, half: f64) -> usize {
        (2.0 * half / self.cell - 1e-6).ceil().max(1.0) as usize
    }

    /// The uncut bar seen at an angle: over each cell the highest it reaches.
    pub fn fresh(&self, angle: f64) -> View {
        let [wide, high] = self.half(angle);
        let (nx, ny) = (crate::sim::cells_along(self.len, self.cell), self.across(wide));
        let start = -(ny as f64) * self.cell / 2.0;
        let mut map = HeightMap::on(self.cell, nx, ny);
        map.start = [0.0, start];
        for (j, row) in map.z.chunks_mut(nx).enumerate() {
            let u = start + j as f64 * self.cell;
            row.fill((roof(self.deep / 2.0, self.thick / 2.0, turn(angle), u, u + self.cell) - high) as f32);
        }
        View { angle, map }
    }

    /// The lowest the bar reaches over each row of cells of the view at
    /// `angle`, below its highest: the roof half a turn round.
    fn floor(&self, angle: f64, ny: usize) -> Vec<f64> {
        let high = self.half(angle)[1];
        let start = -(ny as f64) * self.cell / 2.0;
        let row = |j: usize| {
            let u = start + j as f64 * self.cell;
            -roof(self.deep / 2.0, self.thick / 2.0, turn(angle), -u - self.cell, -u) - high
        };
        (0..ny).map(row).collect()
    }
}

/// The rows of a view that `u` from `u0` to `u1` stands over: none where it
/// lies wholly beside the bar.
fn over(map: &HeightMap, u0: f64, u1: f64) -> Option<(usize, usize)> {
    let at = |u: f64| ((u - map.start[1]) / map.cell).floor();
    let (a, b) = (at(u0 + SLIVER), at(u1 - SLIVER));
    (b >= 0.0 && a < map.ny as f64).then(|| (a.max(0.0) as usize, (b as usize).min(map.ny - 1)))
}

/// Half the width of a box one cell wide, seen turned by `c`, `s`.
fn reach(cell: f64, (c, s): (f64, f64)) -> f64 {
    cell / 2.0 * (c.abs() + s.abs())
}

/// Lowers `up` to the top of the material by every view of `views`: each
/// column to the first box none of them says is gone, its own height where
/// that is the box it lies in; right through where there is none. Returns
/// how many boxes were asked.
pub fn walk(bar: &Bar, views: &[View], up: &mut View) -> usize {
    let (nx, ny, cell) = (up.map.nx, up.map.ny, bar.cell);
    let high = bar.half(up.angle)[1];
    let floors = bar.floor(up.angle, ny);
    let turned: Vec<_> = views.iter().map(|v| (turn(v.angle - up.angle), bar.half(v.angle)[1])).collect();
    let layers = (2.0 * high / cell).ceil() as usize + 1;
    // The columns of a row that start at each box, as chains.
    let none = u32::MAX;
    let (mut head, mut next) = (vec![none; layers + 1], vec![none; nx]);
    let mut active: Vec<u32> = Vec::with_capacity(nx);
    let mut asked = 0;
    for j in 0..ny {
        let row = &mut up.map.z[j * nx..(j + 1) * nx];
        let (mut first, mut last) = (layers, 0);
        for (i, z) in row.iter().enumerate() {
            let m = ((-f64::from(*z) / cell).max(0.0) as usize).min(layers);
            (next[i], head[m]) = (head[m], i as u32);
            (first, last) = (first.min(m), last.max(m));
        }
        let u = up.map.start[1] + (j as f64 + 0.5) * cell;
        let end = ((-floors[j] - SLIVER) / cell).ceil().max(0.0) as usize;
        for m in first..=last.max(end) {
            let mut i = std::mem::replace(&mut head[m.min(layers)], none);
            while i != none {
                active.push(i);
                i = next[i as usize];
            }
            if m >= end {
                for i in active.drain(..) {
                    row[i as usize] = row[i as usize].min(-2.0 * high as f32);
                }
                continue;
            }
            if active.is_empty() {
                continue;
            }
            asked += active.len();
            // The box, as each view sees it: the rows it stands over, and
            // its lowest corner.
            let v = high - (m as f64 + 0.5) * cell;
            let mut asks: Vec<([&[f32]; 3], f32)> = Vec::with_capacity(views.len());
            let mut beside = false;
            for (view, &((c, s), top)) in views.iter().zip(&turned) {
                let (uc, vc, r) = (u * c - v * s, u * s + v * c, reach(cell, (c, s)));
                let Some((a, b)) = over(&view.map, uc - r, uc + r) else {
                    beside = true;
                    break;
                };
                let of = |k: usize| &view.map.z[k.min(b) * nx..(k.min(b) + 1) * nx];
                asks.push(([of(a), of(a + 1), of(a + 2)], (vc - r - top + SLIVER) as f32));
            }
            if beside {
                continue;
            }
            let upper = -(m as f64 * cell) as f32;
            active.retain(|&i| {
                let i = i as usize;
                let gone = asks.iter().any(|([a, b, c], low)| a[i] <= *low && b[i] <= *low && c[i] <= *low);
                if !gone {
                    row[i] = row[i].min(upper);
                }
                gone
            });
        }
    }
    asked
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
pub fn squares(bar: &Bar, views: &[View], frame: f64, reads: &mut [View]) -> usize {
    let cell = bar.cell;
    let n = bar.half(frame).map(|half| bar.across(half));
    let words = n[0].div_ceil(64);
    let mut whole = Squares { n, words, bits: vec![!0; words * n[1]] };
    for b in 0..n[1] {
        if n[0] % 64 != 0 {
            whole.bits[(b + 1) * words - 1] = !0 >> (64 - n[0] % 64);
        }
    }
    // The four faces of the bar.
    for (angle, half) in [(0.0, bar.thick), (90.0, bar.deep), (180.0, bar.thick), (270.0, bar.deep)] {
        let far = bar.deep + bar.thick;
        whole.clear_above(cell, turn(angle - frame), [-far, far, half / 2.0, far], [true, true]);
    }
    let of = |view: &View| (turn(view.angle - frame), bar.half(view.angle)[1]);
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

/// Whether the material the views leave holds the point `u`, `v` as seen at
/// `angle`, itself and what lies within two slivers of it: the cuts as each
/// view holds them, with nothing rounded between views.
pub fn stands(bar: &Bar, cuts: &[View], angle: f64, [u, v]: [f64; 2], x: usize) -> bool {
    let near = 2.0 * SLIVER;
    let (c, s) = turn(angle);
    let (y, z) = (u * c + v * s, -u * s + v * c);
    y.abs() + near <= bar.deep / 2.0
        && z.abs() + near <= bar.thick / 2.0
        && cuts.iter().all(|view| {
            let (c, s) = turn(view.angle);
            let (u, v) = (y * c - z * s, y * s + z * c + near - bar.half(view.angle)[1]);
            [u - near, u + near].into_iter().all(|u| {
                let j = ((u - view.map.start[1]) / view.map.cell).floor();
                j < 0.0 || j >= view.map.ny as f64 || v <= f64::from(view.map.z[j as usize * view.map.nx + x])
            })
        })
}
