//! The stock of a bar cut while it turns: how far from the axis material may
//! stand, for each place along the bar and each direction round it. The
//! round stock of `docs/design/turning-plan.md`.
//!
//! **What it holds** ([`Around`]). A line goes out from the axis for each cell
//! along the bar, at the cell's middle, and each step round it. Each line has
//! one number, and no material stands further out along it. Along X the cells
//! are those of every view, from the same start. Direction 0 is up as the bar
//! first lay, and they count as [`crate::axis::Angle`] does: at 90 the back
//! face is up.
//!
//! **What it cannot hold**: a cut that takes the middle of a line and leaves
//! its end. The end stands, so the line stays as long as it was, fuller than
//! the bar is. While a stretch of cuts is taken, [`Cutting`] remembers such
//! gaps, so that a line is cut back over them once its end goes.
//!
//! **A corner of a rectangular bar** falls between two of its lines, which both
//! end short of it by up to half a cell. So such a bar has four lines more,
//! one straight at each corner (`corners`), cut and asked as every other.
//!
//! **Beside the flat views** of a bar cut at fixed angles too, it is lowered by
//! them line by line (`from_flat`), and they by it (`views::walk::sectors`).
//!
//! **The frame of the tool.** X counts along the bar from its low end, as in
//! every view. Y and Z are the file's, from the axis: Y to the back, Z up. The
//! bar stands at an angle ([`Stroke::turned`]).
//!
//! **Never less than stands.** A line is cut back only over what the tool's
//! body held at some instant. What lies within [`SLIVER`] of the body counts
//! as in it, as in the walk; nothing else is rounded towards less material.

use crate::sim::{cells_along, HeightMap};
use crate::toolpath::P3;
use crate::views::walk::SLIVER;
use crate::views::Shape;

mod bar_angles;
mod body;
mod corners;
mod cutting;
mod from_flat;
mod furthest;
mod left;
mod part;
mod reach;
mod round_at_once;
mod run;
mod shown;
mod stroke;
mod thin;

pub use bar_angles::BarAngles;
pub(crate) use bar_angles::{stroke_of, turns_the_bar};
#[cfg(test)]
pub(crate) use bar_angles::tests as bar_angles_tests;
pub use body::Body;
pub use cutting::Cutting;
pub use left::{left_on, LeftRound, RoundLeft};
pub use part::{both_lines_of, cut_into, lines_of, CutRound};
pub use run::{rapid_slack, run, run_meaning, smaller, Ran, RoundMove};
pub use shown::{Shown, MOST_SHOWN};
pub use stroke::Stroke;

use body::{Beside, Ray};
use cutting::Gaps;

/// The round stock of a bar.
#[derive(Debug, Clone, PartialEq)]
pub struct Around {
    /// A column for each cell along the bar and a row for each step round it,
    /// row 0 up as the bar first lay. The numbers count down from the circle
    /// the bar sweeps: 0 there, minus its radius at the axis. The rows are
    /// steps of an angle, so `cell`, and every place across, is of X alone.
    map: HeightMap,
    /// How far from the axis the bar reaches as it turns, mm.
    sweeps: f64,
    /// The sine and cosine of each row's direction, then those of the corners.
    directions: Vec<[f64; 2]>,
    /// The numbers of the lines at the bar's corners, as the map's: a row for
    /// each corner, which count on from the map's rows.
    corners: Vec<f32>,
    /// Of each row, those of the corners too, the number no cut has shortened.
    whole: Vec<f32>,
}

/// Material found in a tool's body: see [`Around::held`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Held {
    /// How far along the bar, from its low end, mm.
    pub along: f64,
    /// The direction round the bar, degrees as [`crate::axis::Angle`] counts.
    pub round: f64,
    /// How much of the line there stands in the body, mm along the line.
    pub by: f64,
}

/// How many steps go round a bar that reaches `sweeps` mm from the axis: a
/// multiple of four, so many that a step at that circle is no longer than a
/// cell.
fn steps_round(sweeps: f64, cell: f64) -> usize {
    let quarter = std::f64::consts::FRAC_PI_2 * sweeps / cell;
    4 * (quarter - 1e-9).ceil().max(1.0) as usize
}

impl Around {
    /// The bar uncut, `len` mm long, on cells of `cell` mm along it: each line
    /// as long as the bar's own section is along it.
    pub fn uncut(shape: Shape, len: f64, cell: f64) -> Around {
        let sweeps = shape.swept() / 2.0;
        let (nx, rows) = (cells_along(len, cell), steps_round(sweeps, cell));
        let mut map = HeightMap::on(cell, nx, rows);
        let mut directions = Vec::with_capacity(rows);
        let mut whole = Vec::with_capacity(rows);
        for (k, row) in map.z.chunks_mut(nx).enumerate() {
            let degrees = k as f64 * 360.0 / rows as f64;
            let (s, c) = degrees.to_radians().sin_cos();
            directions.push([s, c]);
            whole.push(Around::whole(shape, degrees));
            row.fill(whole[k]);
        }
        // A corner is on the circle swept.
        let at = shape.corners();
        let corners = vec![0.0; nx * at.len()];
        whole.resize(rows + at.len(), 0.0);
        directions.extend(at.iter().map(|degrees| <[f64; 2]>::from(degrees.to_radians().sin_cos())));
        Around { map, sweeps, directions, corners, whole }
    }

    /// The number of a line in the direction `degrees` that no cut has
    /// shortened.
    pub(crate) fn whole(shape: Shape, degrees: f64) -> f32 {
        // The line is straight up with the bar turned to its direction.
        (shape.roof_over(degrees, 0.0, 0.0) - shape.swept() / 2.0).min(0.0) as f32
    }

    /// The same bar with the numbers `z` in place of its own, and `corners` in
    /// place of those of its corners.
    pub(crate) fn with(&self, z: Vec<f32>, corners: Vec<f32>) -> Around {
        assert_eq!((z.len(), corners.len()), (self.map.z.len(), self.corners.len()), "a number for each line");
        let HeightMap { cell, nx, ny, start, .. } = self.map;
        Around { map: HeightMap { z, cell, nx, ny, start }, corners, ..self.clone() }
    }

    /// The numbers as a map of heights: a column for each cell along the bar,
    /// a row for each step round it, counted down from the circle swept.
    pub fn map(&self) -> &HeightMap {
        &self.map
    }

    /// How far from the axis the bar reaches as it turns, mm: what the
    /// numbers of [`Around::map`] count down from.
    pub fn sweeps(&self) -> f64 {
        self.sweeps
    }

    /// The direction of a row, degrees from 0 up to 360.
    pub fn direction(&self, row: usize) -> f64 {
        if row >= self.map.ny {
            return self.corner_direction(row);
        }
        row as f64 * 360.0 / self.map.ny as f64
    }

    /// The row whose direction is nearest to `degrees`.
    pub fn row(&self, degrees: f64) -> usize {
        (degrees.rem_euclid(360.0) / 360.0 * self.map.ny as f64).round() as usize % self.map.ny
    }

    /// How far from the axis material may stand, mm, at a place `along` the
    /// bar from its low end and in the direction `degrees` round it, by the
    /// line nearest to it. None past the ends of the bar.
    pub fn distance(&self, along: f64, degrees: f64) -> Option<f64> {
        let column = self.map.column_of(along);
        (column >= 0.0 && column < self.map.nx as f64).then(|| self.at(column as usize, self.row(degrees)))
    }

    /// The same of a cell along the bar and a row.
    pub fn at(&self, column: usize, row: usize) -> f64 {
        out(self.sweeps, self.number(row * self.map.nx + column))
    }

    /// Takes a stretch of cuts: see [`Cutting`].
    pub fn cutting(&mut self) -> Cutting<'_> {
        Cutting::new(self)
    }

    /// The most of any line that stands in `body` with the tool's tip at `tip`
    /// and the bar at `turned` degrees. None where no line stands in it by more
    /// than [`SLIVER`]. Whether a line has a gap further in is not known here,
    /// and it is taken as full: ask [`Cutting::held`] while a stretch is cut.
    pub fn held(&self, body: &Body, tip: P3, turned: f64) -> Option<Held> {
        self.most_held(None, body, tip, turned, |_, _| true)
    }

    /// The same all along a move: the most at any of the places the move is
    /// taken at.
    pub fn held_along(&self, body: &Body, stroke: &Stroke) -> Option<Held> {
        most(self.stamps(stroke).filter_map(|(tip, turned)| self.held(body, tip, turned)))
    }

    /// The places a move is taken at, the first and the last with them: so
    /// close that no point of the tool moves more than half a cell against
    /// the bar from one to the next.
    fn stamps(&self, stroke: &Stroke) -> impl Iterator<Item = (P3, f64)> {
        let (stroke, count) = (*stroke, (stroke.reaches(self.sweeps) / (self.map.cell / 2.0)).ceil().max(1.0) as usize);
        // A move that goes nowhere is one place.
        let count = if stroke.stands() { 0 } else { count };
        (0..=count).map(move |k| stroke.at(if count == 0 { 0.0 } else { k as f64 / count as f64 }))
    }

    /// The most of any line that `counts`, of those that stand in `body`: asked
    /// of its place, and whether its end is in it.
    fn most_held(&self, gaps: Option<&Gaps>, body: &Body, tip: P3, turned: f64, counts: impl Fn(usize, bool) -> bool) -> Option<Held> {
        let mut found: Option<(usize, f64)> = None;
        self.lines().under(body, tip, turned, |index, ray, beside| {
            let stands = out(self.sweeps, self.number(index));
            body.held(ray, beside, tip, stands, |lo, hi| {
                let by = gaps.map_or(hi - lo, |gaps| gaps.longest_between(index, lo, hi));
                if by > SLIVER && found.is_none_or(|(_, most)| by > most) && counts(index, hi >= stands - SLIVER) {
                    found = Some((index, by));
                }
            });
        });
        found.map(|(index, by)| Held {
            along: self.map.centre(index % self.map.nx, 0)[0],
            round: self.direction(index / self.map.nx),
            by,
        })
    }

    fn lines(&self) -> Lines<'_> {
        Lines { nx: self.map.nx, rows: self.map.ny, cell: self.map.cell, start: self.map.start[0], sweeps: self.sweeps, directions: &self.directions }
    }
}

/// How far from the axis a number of the map says, of a bar that reaches
/// `sweeps`. At the axis it is 0 exactly.
fn out(sweeps: f64, z: f32) -> f64 {
    if z <= -(sweeps as f32) {
        0.0
    } else {
        sweeps + f64::from(z)
    }
}

/// The deepest of what was found, the first of those as deep.
fn most(found: impl Iterator<Item = Held>) -> Option<Held> {
    found.reduce(|most, one| if one.by > most.by { one } else { most })
}

/// Where the lines of a round stock lie, apart from how far out they stand.
struct Lines<'a> {
    nx: usize,
    /// The steps round; the directions past them are the corners'.
    rows: usize,
    cell: f64,
    start: f64,
    sweeps: f64,
    directions: &'a [[f64; 2]],
}

impl Lines<'_> {
    /// Every line that may come into `body`, the tool's tip at `tip` and the
    /// bar at `turned` degrees: its place in the map, how it stands in the
    /// machine, and how far beside the tool's middle it is along X.
    fn under(&self, body: &Body, tip: P3, turned: f64, mut each: impl FnMut(usize, &Ray, &Beside)) {
        let columns: Vec<(usize, Beside)> = self.columns_under(body.radius(), tip[0]).collect();
        if columns.is_empty() {
            return;
        }
        self.rows_under(body, tip, turned, |row, ray| {
            for (i, beside) in &columns {
                each(row * self.nx + i, ray, beside);
            }
        });
    }

    /// The cells along the bar under a tool of `radius` whose middle is at `x`.
    fn columns_under(&self, radius: f64, x: f64) -> impl Iterator<Item = (usize, Beside)> + '_ {
        let first = ((x - radius - self.start) / self.cell).floor().max(0.0) as usize;
        let last = ((x + radius - self.start) / self.cell).ceil().clamp(0.0, self.nx as f64) as usize;
        (first..last).filter_map(move |i| Some((i, Beside::of(radius, crate::sheet::middle(self.start, self.cell, i) - x)?)))
    }

    /// The rows of the lines of [`Lines::under`], and how each stands.
    fn rows_under(&self, body: &Body, tip: P3, turned: f64, mut each: impl FnMut(usize, &Ray)) {
        let Some((from, to)) = body.seen(tip, self.sweeps) else {
            return;
        };
        let (s, c) = turned.rem_euclid(360.0).to_radians().sin_cos();
        let rows = self.rows;
        let step = 360.0 / rows as f64;
        // The rows between, and one more to each side for the rounding.
        let from = ((from + turned.rem_euclid(360.0)) / step).floor() as i64 - 1;
        let to = ((to + turned.rem_euclid(360.0)) / step).ceil() as i64 + 1;
        let round = (from..=to.min(from + rows as i64 - 1)).map(|k| k.rem_euclid(rows as i64) as usize);
        for row in round.chain(rows..self.directions.len()) {
            // A direction stands straight up with the bar turned to it, and
            // leans to the back by as much as the bar falls short of it.
            let [rs, rc] = self.directions[row];
            let ray = body.ray(rs * c - rc * s, rc * c + rs * s, tip);
            if ray.misses() {
                continue;
            }
            each(row, &ray);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
