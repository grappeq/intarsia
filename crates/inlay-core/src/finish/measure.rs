//! How much of the material a path leaves on the part.

use std::collections::BTreeMap;

use crate::finish::path::off_line;
use crate::geom::{length, Point};
use crate::toolpath::P3;

/// The stretches of a path, by where they are.
pub struct Swept {
    stretches: Vec<(P3, P3)>,
    squares: BTreeMap<(i64, i64), Vec<u32>>,
    side: f64,
    radius: f64,
}

impl Swept {
    /// For a ball of `radius`, found again within `side` of where it is.
    pub fn new(radius: f64, side: f64) -> Self {
        Self { stretches: Vec::new(), squares: BTreeMap::new(), side, radius }
    }

    pub fn add(&mut self, points: &[P3]) {
        for pair in points.windows(2) {
            let index = self.stretches.len() as u32;
            self.stretches.push((pair[0], pair[1]));
            // The squares it passes, a square at a time.
            let long = crate::geom::distance([pair[0][0], pair[0][1]], [pair[1][0], pair[1][1]]);
            let steps = (2.0 * long / self.side).ceil().max(1.0) as usize;
            let mut last = None;
            for i in 0..=steps {
                let t = i as f64 / steps as f64;
                let square = self.square([0, 1].map(|k| pair[0][k] + t * (pair[1][k] - pair[0][k])));
                if last != Some(square) {
                    self.squares.entry(square).or_default().push(index);
                    last = Some(square);
                }
            }
        }
    }

    fn square(&self, at: Point) -> (i64, i64) {
        ((at[0] / self.side).floor() as i64, (at[1] / self.side).floor() as i64)
    }

    /// How far the nearest the ball comes to a point of the part is, where
    /// the ball that touches it has its axis at `axis`. Only what passes
    /// near there is asked, so the answer is never too small, up to the
    /// ball's diameter, which is also said where nothing does.
    pub fn left(&self, point: P3, axis: Point) -> f64 {
        let (i, j) = self.square(axis);
        // The ball's middle is its tip raised by its radius.
        let below = [point[0], point[1], point[2] - self.radius];
        let mut nearest = f64::INFINITY;
        for square in (i - 1..=i + 1).flat_map(|i| (j - 1..=j + 1).map(move |j| (i, j))) {
            for &index in self.squares.get(&square).into_iter().flatten() {
                let (a, b) = self.stretches[index as usize];
                nearest = nearest.min(off_line(below, a, b));
            }
        }
        (nearest - self.radius).min(2.0 * self.radius)
    }

    /// Whether no more than `by` is left at a point, as [`left`](Self::left)
    /// has it. `last` is the stretch that was near the point asked of before,
    /// which is mostly near this one: it is asked first, and kept.
    pub fn within(&self, point: P3, axis: Point, by: f64, last: &mut usize) -> bool {
        let below = [point[0], point[1], point[2] - self.radius];
        self.near(axis, last, |&(a, b)| off_line(below, a, b) - self.radius <= by)
    }

    /// Whether `near` holds of a stretch by `axis`, the one it last held of
    /// first.
    fn near(&self, axis: Point, last: &mut usize, near: impl Fn(&(P3, P3)) -> bool) -> bool {
        let near = |index: usize| self.stretches.get(index).is_some_and(&near);
        if near(*last) {
            return true;
        }
        let (i, j) = self.square(axis);
        let round = [(0, 0), (-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (-1, 1), (1, -1), (1, 1)];
        let mut all = round.iter().filter_map(|(di, dj)| self.squares.get(&(i + di, j + dj))).flatten();
        let found = all.find(|&&index| near(index as usize));
        found.inspect(|&&index| *last = index as usize).is_some()
    }

    /// Whether no more than `by` is left at a point of a wall, as
    /// [`left_beside`](Self::left_beside) has it, with `last` as
    /// [`within`](Self::within) keeps it. `axis` is where the tool's axis is
    /// beside the point: only what passes near there is asked, so a false is
    /// to be asked again.
    pub fn within_beside(&self, point: P3, axis: Point, by: f64, last: &mut usize) -> bool {
        self.near(axis, last, |&(a, b)| off_tool(point, self.radius, a, b) - self.radius <= by)
    }

    /// How far the nearest the tool comes to a point beside it is: the ball, or
    /// the tool above the ball's middle, which is as wide. No more than the
    /// ball's diameter, which is also said where nothing comes near.
    pub fn left_beside(&self, point: P3) -> f64 {
        let far = 3.0 * self.radius;
        let ((i0, j0), (i1, j1)) = (self.square([point[0] - far, point[1] - far]), self.square([point[0] + far, point[1] + far]));
        let mut nearest = far;
        for square in (i0..=i1).flat_map(|i| (j0..=j1).map(move |j| (i, j))) {
            for &index in self.squares.get(&square).into_iter().flatten() {
                let (a, b) = self.stretches[index as usize];
                nearest = nearest.min(off_tool(point, self.radius, a, b));
            }
        }
        nearest - self.radius
    }

    /// As [`left`](Self::left), of a place the ball does not touch: whatever
    /// pass comes nearest to it is looked for as far round it as one may leave
    /// less than the ball's diameter.
    pub fn left_round(&self, point: P3) -> f64 {
        let below = [point[0], point[1], point[2] - self.radius];
        let far = 3.0 * self.radius;
        let ((i0, j0), (i1, j1)) = (self.square([point[0] - far, point[1] - far]), self.square([point[0] + far, point[1] + far]));
        let mut nearest = far;
        for square in (i0..=i1).flat_map(|i| (j0..=j1).map(move |j| (i, j))) {
            for &index in self.squares.get(&square).into_iter().flatten() {
                let (a, b) = self.stretches[index as usize];
                nearest = nearest.min(off_line(below, a, b));
            }
        }
        nearest - self.radius
    }
}

/// How far a point is from the line up from the middle of a ball of `radius`,
/// which is the tool's axis there, wherever the tip is between `a` and `b`.
fn off_tool(point: P3, radius: f64, a: P3, b: P3) -> f64 {
    let p = [point[0], point[1], point[2] - radius];
    let (e, w) = ([0, 1, 2].map(|i| b[i] - a[i]), [0, 1, 2].map(|i| p[i] - a[i]));
    let at = |t: f64| {
        let t = t.clamp(0.0, 1.0);
        let off = [0, 1, 2].map(|i| w[i] - t * e[i]);
        // Above the ball's middle only how far it is to the side counts.
        length(length(off[0], off[1]), off[2].min(0.0))
    };
    // It falls and then rises along the way: its least is where the ball is
    // nearest, where the axis is, or where the middle is as high as the point.
    let share = |top: f64, whole: f64| if whole > 0.0 { top / whole } else { 0.0 };
    let flat = [e[0] * w[0] + e[1] * w[1], e[0] * e[0] + e[1] * e[1]];
    let level = if e[2] == 0.0 { 0.0 } else { w[2] / e[2] };
    [share(flat[0], flat[1]), share(flat[0] + e[2] * w[2], flat[1] + e[2] * e[2]), level].into_iter().map(at).fold(f64::INFINITY, f64::min)
}
