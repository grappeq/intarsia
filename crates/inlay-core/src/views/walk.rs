//! The stock of a bar read at any angle about X, from the views it was cut
//! in: what `cubes` does for quarter turns, for a list with a slant in it.
//! `docs/design/setups-plan.md`, "The walk, and where two cuts meet".
//!
//! **The frame.** The cross-section is looked at from its middle: `y` across
//! and `z` up as the bar first lay. A view at `angle` degrees has `u` across
//! and `v` up as the bar lies turned by that angle about X. Its map holds
//! heights below the highest the bar reaches there ([`Section::half`]), a row
//! of cells for each step along `u`, laid the same way from the middle in
//! every view ([`Bar::fresh`]), so that two views half a turn apart meet cell
//! for cell. Along X every view has the same cells.
//!
//! **What a view says**: over each of its cells, that no material stands
//! above its height. What stands is what no view says is gone.
//!
//! **The walk** ([`walk_beside`]) goes down each column of the view that comes up,
//! box by box, each a cell wide and a cell high. A box is gone where some
//! view says all of it is, its lowest corner against the highest of the cells
//! it stands over; or where the views say so between them, each of a part of
//! it ([`rules`]), which is asked only of a box no one view takes whole. The
//! first box left is where the material begins: the cell is lowered to that
//! box's upper face, or keeps its own height where that is lower.
//!
//! **A bar cut while it turned** has a round stock beside the views
//! ([`crate::around`]). It is asked of each box as they are ([`sectors`]).
//!
//! **Never less than stands.** A box is passed only where every point of it
//! is held as cut by some view, or lies outside the bar. What lies within
//! [`SLIVER`] of a surface counts as cut; nothing else is rounded towards
//! less material.

use std::borrow::Borrow;

use crate::sim::{cells_along, HeightMap};

pub(in crate::views) mod rules;
pub(in crate::views) mod sectors;

use rules::Rules;
use sectors::{Sectors, Seen};

/// As `cubes` has it: what lies less than this into a surface, or over a
/// cell beside, mm, is no material.
pub(crate) const SLIVER: f64 = 1e-4;

/// The shape of a bar's cross-section, convex, with its middle on the axis,
/// and the same seen from half a turn round.
pub(crate) trait Section {
    /// Half as wide, and half as high, as it is seen at `angle` degrees.
    fn half(&self, angle: f64) -> [f64; 2];

    /// The highest it reaches over `u` from `u0` to `u1`, seen at `angle`,
    /// from its middle; beside it, no lower than its edge there.
    fn roof(&self, angle: f64, u0: f64, u1: f64) -> f64;
}

/// A rectangular section, `deep` across and `thick` high as it first lay.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rectangle {
    pub deep: f64,
    pub thick: f64,
}

impl Section for Rectangle {
    fn half(&self, angle: f64) -> [f64; 2] {
        let (c, s) = turn(angle);
        let (a, b) = (self.deep / 2.0, self.thick / 2.0);
        [a * c.abs() + b * s.abs(), a * s.abs() + b * c.abs()]
    }

    fn roof(&self, angle: f64, u0: f64, u1: f64) -> f64 {
        let (c, s) = turn(angle);
        let (a, b) = (self.deep / 2.0, self.thick / 2.0);
        let wide = a * c.abs() + b * s.abs();
        let peak = (a * s.signum() * c - b * c.signum() * s).clamp(u0.min(wide), u1.max(-wide));
        let u = peak.clamp(-wide, wide);
        let by = |n: f64, d: f64| if d.abs() < 1e-9 { f64::INFINITY } else { n / d.abs() };
        by(a - u * c * s.signum(), s).min(by(b + u * s * c.signum(), c))
    }
}

/// A bar `len` mm long along X, on cells of `cell` mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Bar<S> {
    pub len: f64,
    pub cell: f64,
    pub section: S,
}

/// The bar as cut from one direction.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct View {
    pub angle: f64,
    pub map: HeightMap,
}

/// The cosine and sine of an angle in degrees.
fn turn(angle: f64) -> (f64, f64) {
    let (s, c) = angle.to_radians().sin_cos();
    (c, s)
}

impl<S: Section> Bar<S> {
    /// How a view at an angle is laid across: how many rows, and where the
    /// first begins, as many to each side of the axis.
    pub(super) fn rows(&self, angle: f64) -> (usize, f64) {
        let ny = (2.0 * self.section.half(angle)[0] / self.cell - 1e-6).ceil().max(1.0) as usize;
        (ny, -(ny as f64) * self.cell / 2.0)
    }

    /// Panics where a view is not laid as [`Bar::fresh`] lays it: read a row
    /// off, material that stands would be said gone.
    fn hold_laid(&self, View { angle, map }: &View) {
        let (ny, start) = self.rows(*angle);
        assert!(map.nx == cells_along(self.len, self.cell) && map.cell == self.cell, "a view not on the cells of the bar");
        assert!(map.ny == ny && map.start == [0.0, start], "a view not laid from the axis: {} rows from {:?}, not {ny} from {start}", map.ny, map.start);
    }

    /// The uncut bar seen at an angle: over each cell the highest it reaches.
    pub(crate) fn fresh(&self, angle: f64) -> View {
        let high = self.section.half(angle)[1];
        let nx = cells_along(self.len, self.cell);
        let (ny, start) = self.rows(angle);
        let mut map = HeightMap::on(self.cell, nx, ny);
        map.start = [0.0, start];
        for (j, row) in map.z.chunks_mut(nx).enumerate() {
            let u = start + j as f64 * self.cell;
            row.fill((self.section.roof(angle, u, u + self.cell) - high).min(0.0) as f32);
        }
        View { angle, map }
    }

    /// The lowest the bar reaches over the row of cells from `u`, seen at
    /// `angle`, from its middle: the roof half a turn round.
    fn floor(&self, angle: f64, u: f64) -> f64 {
        -self.section.roof(angle + 180.0, -u - self.cell, -u)
    }
}

/// How a view is turned against the one that comes up, and how high above
/// the middle its heights are counted from.
#[derive(Clone, Copy)]
struct Turned {
    c: f64,
    s: f64,
    top: f64,
}

impl Turned {
    /// Where a point of the view that comes up lies in this one.
    fn at(&self, [u, v]: [f64; 2]) -> [f64; 2] {
        [u * self.c - v * self.s, u * self.s + v * self.c]
    }
}

/// The rows of a view that `u` from `u0` to `u1` stands over: none where it
/// lies wholly beside the bar.
fn over(map: &HeightMap, u0: f64, u1: f64) -> Option<(usize, usize)> {
    let at = |u: f64| ((u - map.start[1]) / map.cell).floor();
    let (a, b) = (at(u0 + SLIVER), at(u1 - SLIVER));
    (b >= 0.0 && a < map.ny as f64).then(|| (a.max(0.0) as usize, (b as usize).min(map.ny - 1)))
}

/// [`walk_beside`] of a bar with no round stock.
#[cfg(test)]
pub(crate) fn walk<S: Section>(bar: &Bar<S>, views: &[impl Borrow<View>], up: &mut View) -> usize {
    walk_beside(bar, views, None, up)
}

/// Lowers `up`, the view that comes up, to the top of the material by every
/// view of `views` and by the round stock, where there is one; a column with
/// none left to right through, twice half the bar's height below its highest.
/// `up` is the view as it was last cut, or [`Bar::fresh`] where its direction
/// never was; that it is in `views` too changes nothing. Panics where a view,
/// `up` too, is not laid as [`Bar::fresh`] lays it, or the round stock is not
/// on the cells of the bar. Returns how many boxes were asked, for measuring.
pub(in crate::views) fn walk_beside<S: Section>(bar: &Bar<S>, views: &[impl Borrow<View>], round: Option<&Sectors>, up: &mut View) -> usize {
    let views: Vec<&View> = views.iter().map(Borrow::borrow).collect();
    let (nx, ny, cell) = (up.map.nx, up.map.ny, bar.cell);
    let high = bar.section.half(up.angle)[1];
    views.iter().copied().chain([&*up]).for_each(|view| bar.hold_laid(view));
    let turned: Vec<Turned> = views
        .iter()
        .map(|v| {
            let (c, s) = turn(v.angle - up.angle);
            Turned { c, s, top: bar.section.half(v.angle)[1] }
        })
        .collect();
    assert!(round.is_none_or(|round| round.nx == nx && round.cell == cell), "a round stock not on the cells of the bar");
    let round = round.map(|round| Seen::at(round, up.angle));
    let mut rules = Rules::new(bar, &views, &turned, round.as_ref(), up.angle);
    let layers = (2.0 * high / cell).ceil() as usize + 1;
    // The columns of a row that start at each box, as chains.
    let none = u32::MAX;
    let (mut head, mut next) = (vec![none; layers + 1], vec![none; nx]);
    let mut active: Vec<u32> = Vec::with_capacity(nx);
    let mut stopped: Vec<u32> = Vec::with_capacity(nx);
    let mut asks: Vec<([&[f32]; 3], f32)> = Vec::with_capacity(views.len());
    let mut asked = 0;
    for j in 0..ny {
        let row = &mut up.map.z[j * nx..(j + 1) * nx];
        let (mut first, mut last) = (layers, 0);
        for (i, z) in row.iter().enumerate() {
            let m = ((-f64::from(*z) / cell).max(0.0) as usize).min(layers);
            (next[i], head[m]) = (head[m], i as u32);
            (first, last) = (first.min(m), last.max(m));
        }
        let left = up.map.start[1] + j as f64 * cell;
        let u = left + 0.5 * cell;
        // The first box wholly below the bar.
        let end = ((high - bar.floor(up.angle, left) - SLIVER) / cell).ceil().max(0.0) as usize;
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
            asks.clear();
            let mut beside = false;
            for (view, turned) in views.iter().zip(&turned) {
                let [uc, vc] = turned.at([u, v]);
                let r = cell / 2.0 * (turned.c.abs() + turned.s.abs());
                let Some((a, b)) = over(&view.map, uc - r, uc + r) else {
                    beside = true;
                    break;
                };
                let of = |k: usize| &view.map.z[k.min(b) * nx..(k.min(b) + 1) * nx];
                asks.push(([of(a), of(a + 1), of(a + 2)], (vc - r - turned.top + SLIVER) as f32));
            }
            if beside {
                continue;
            }
            let around = round.as_ref().map(|round| (round, round.ask([u, v])));
            active.retain(|&i| {
                let at = i as usize;
                let gone = asks.iter().any(|([a, b, c], low)| a[at] <= *low && b[at] <= *low && c[at] <= *low)
                    || around.is_some_and(|(round, ask)| round.takes(ask, at));
                if !gone {
                    stopped.push(i);
                }
                gone
            });
            if stopped.is_empty() {
                continue;
            }
            let upper = -(m as f64 * cell) as f32;
            rules.at([u, v]);
            for i in stopped.drain(..) {
                let z = &mut row[i as usize];
                if rules.gone(i as usize, *z) {
                    active.push(i);
                } else {
                    *z = z.min(upper);
                }
            }
        }
    }
    asked
}

/// [`underside_beside`] of a bar with no round stock.
#[cfg(test)]
pub(crate) fn underside<S: Section>(bar: &Bar<S>, views: &[impl Borrow<View>], below: &mut View) -> Vec<f32> {
    underside_beside(bar, views, None, below)
}

/// The underside of the bar as the side up sees it, a height for each cell
/// below the highest of the bar, where `below` is the view half a turn round
/// from the one up: as it was last cut, or fresh, not yet lowered. Lowers it
/// as [`walk_beside`] does and gives its heights in the cells of the view up.
/// A cell with no material left has its underside at 0, the highest of the
/// bar, exactly, and no other cell has.
pub(in crate::views) fn underside_beside<S: Section>(bar: &Bar<S>, views: &[impl Borrow<View>], round: Option<&Sectors>, below: &mut View) -> Vec<f32> {
    walk_beside(bar, views, round, below);
    from_below(bar, below)
}

/// The heights of the view half a turn round, `below`, as they are, as the
/// underside in the cells of the view up: see [`underside_beside`].
pub(super) fn from_below<S: Section>(bar: &Bar<S>, below: &View) -> Vec<f32> {
    let t = 2.0 * bar.section.half(below.angle)[1];
    let through = -t as f32;
    let under = |z: &f32| if *z <= through { 0.0 } else { (-t - f64::from(*z)) as f32 };
    below.map.z.chunks(below.map.nx).rev().flatten().map(under).collect()
}
