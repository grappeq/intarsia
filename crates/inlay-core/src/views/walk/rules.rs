//! Whether a box no one view takes whole is gone all the same, each view
//! holding a part of it as cut.
//!
//! What the views leave of the box is worked out exactly, as shapes with
//! corners: the box within the bar and below its own column's height, then of
//! each view in turn what lies below its heights, row by row, until nothing
//! is left or every view was asked. Since nothing is rounded, the order of
//! the views does not matter and each is asked once.
//!
//! - **Two opposite views** are asked together by this: half a turn apart
//!   their rows are the same, so over each the two leave what lies between a
//!   top and an underside. Each surface is taken [`NEAR`] lower than it is,
//!   half of [`THROUGH`], so that a row the two have opened, by the rule of
//!   the whole stock, leaves nothing.
//! - **Two that are not opposite** leave nothing where their cuts overlap
//!   within the box, however little.
//!
//! - **The round stock**, of a bar cut while it turned, is asked last, of what
//!   the views leave ([`Seen::leaves`]).
//!
//! It is on the safe side: the box stands where any point of it is left. A
//! point of material deeper than [`NEAR`] under every surface is never cut
//! off, and a shape that comes to more corners than there is room for is left
//! as it was, uncut.
//!
//! Most boxes the walk stops at hold plain material. So a few points of the
//! box are asked first: one that no view holds as cut, and the box stands. And
//! a column cut to the same heights as the one asked before it, in every row
//! the shape can reach into however little, has the same answer.

use super::sectors::{Seen, Span};
use super::{turn, Bar, Section, Turned, View};
use crate::geom::length;
use crate::sim::THROUGH;

/// How far under a surface material begins, mm.
pub(super) const NEAR: f64 = THROUGH / 2.0;

/// What a line cuts off a shape less deep than this, mm, is the rounding of
/// the sums and not a part of it.
const TOUCH: f64 = 1e-9;

/// The corners there is room for: a box has 4, and each line adds one at most.
pub(in crate::views) const ROOM: usize = 24;

/// A convex shape by its corners, in turn.
#[derive(Clone, Copy)]
pub(in crate::views) struct Shape {
    n: usize,
    at: [[f64; 2]; ROOM],
}

impl Shape {
    /// The box `cell` wide and high about `[u, v]`.
    pub(in crate::views) fn square([u, v]: [f64; 2], cell: f64) -> Shape {
        let r = cell / 2.0;
        let mut at = [[0.0; 2]; ROOM];
        at[..4].copy_from_slice(&[[u - r, v - r], [u + r, v - r], [u + r, v + r], [u - r, v + r]]);
        Shape { n: 4, at }
    }

    pub(in crate::views) fn corners(&self) -> &[[f64; 2]] {
        &self.at[..self.n]
    }

    /// What of the shape lies no further than `d` along `[a, b]`; None where
    /// nothing does. The shape as it was where what lies there has more corners
    /// than there is room for.
    pub(in crate::views) fn within(&self, [a, b]: [f64; 2], d: f64) -> Option<Shape> {
        let mut past = [0.0; ROOM];
        let (mut least, mut most) = (f64::INFINITY, f64::NEG_INFINITY);
        for (past, [u, v]) in past.iter_mut().zip(self.corners()) {
            *past = a * u + b * v - d;
            (least, most) = (least.min(*past), most.max(*past));
        }
        if least >= -TOUCH {
            return None;
        }
        if most <= TOUCH {
            return Some(*self);
        }
        let mut out = Shape { n: 0, at: [[0.0; 2]; ROOM] };
        for k in 0..self.n {
            let to = (k + 1) % self.n;
            let ([p, q], [f, g]) = ([self.at[k], self.at[to]], [past[k], past[to]]);
            let crossing = (f < 0.0 && g > 0.0) || (f > 0.0 && g < 0.0);
            if out.n + usize::from(f <= 0.0) + usize::from(crossing) > ROOM {
                return Some(*self);
            }
            if f <= 0.0 {
                out.at[out.n] = p;
                out.n += 1;
            }
            if crossing {
                let t = f / (f - g);
                out.at[out.n] = [p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])];
                out.n += 1;
            }
        }
        Some(out)
    }
}

/// How many points of a box are asked before its shape is.
const POINTS: usize = 9;

/// A line the bar lies within, as the view that comes up sees it: the way
/// across it, and how far along that the bar reaches.
type Face = ([f64; 2], f64);

/// The rules for the boxes of one walk: [`Rules::at`] a box, then
/// [`Rules::gone`] for each column that stops at it.
pub(super) struct Rules<'a, S> {
    bar: &'a Bar<S>,
    views: &'a [&'a View],
    turned: &'a [Turned],
    round: Option<&'a Seen<'a>>,
    /// The angle of the view that comes up, and how high above the middle its
    /// heights are counted from.
    angle: f64,
    high: f64,
    /// The sides of the bar: one on each of the four it first lay with, which
    /// are those of a rectangle, and one on the side of the box, which is
    /// where a round one ends beside it.
    faces: [Face; 5],
    /// The middle of the box, and what of it is in the bar, once asked for.
    middle: [f64; 2],
    inside: Option<Option<Shape>>,
    /// Of each point asked of the box, the least height of its own column
    /// that leaves it, and as much for each view, with the view's row there.
    own: Vec<f32>,
    asks: Vec<(&'a [f32], f32)>,
    /// The same of the round stock; empty where there is none.
    round_asks: Vec<(&'a [f32], f32)>,
    /// The sectors of it the box lies over, once a shape is asked for.
    span: Span,
    /// The point that was left the last time one was.
    lucky: usize,
    /// Every row of a view that the box, or a rounding beside it, lies over:
    /// all the heights its shape is cut by but the column's own. Empty until
    /// a shape is asked for.
    rows: Vec<&'a [f32]>,
    /// The heights the last column whose shape was worked out has under the
    /// box, its own first, and whether nothing was left of it.
    under: Vec<f32>,
    last: Option<bool>,
}

impl<'a, S: Section> Rules<'a, S> {
    pub(super) fn new(bar: &'a Bar<S>, views: &'a [&'a View], turned: &'a [Turned], round: Option<&'a Seen<'a>>, angle: f64) -> Self {
        let high = bar.section.half(angle)[1];
        let faces = [0.0, 90.0, 180.0, 270.0, 0.0].map(|to| face(bar, angle, to));
        Rules {
            bar,
            views,
            turned,
            round,
            angle,
            high,
            faces,
            middle: [0.0; 2],
            inside: None,
            own: Vec::new(),
            asks: Vec::new(),
            round_asks: Vec::new(),
            span: Span::default(),
            lucky: 0,
            rows: Vec::new(),
            under: Vec::new(),
            last: None,
        }
    }

    /// Goes to the box about `middle`.
    pub(super) fn at(&mut self, middle: [f64; 2]) {
        self.middle = middle;
        // The angle at which what lies at `middle` is straight up.
        self.faces[4] = face(self.bar, self.angle, self.angle + middle[0].atan2(middle[1]).to_degrees());
        self.inside = None;
        self.last = None;
        self.lucky = 0;
        self.rows.clear();
        self.own.clear();
        self.asks.clear();
        self.round_asks.clear();
        // The lower ones first: material is mostly there.
        for k in 0..POINTS {
            let off = |k: usize| (k as f64 - 1.0) * 0.49 * self.bar.cell;
            let p = [middle[0] + off(k % 3), middle[1] + off(k / 3)];
            if !self.faces.iter().all(|&([a, b], d)| a * p[0] + b * p[1] <= d) {
                continue;
            }
            let asks = self.asks.len();
            for (view, turned) in self.views.iter().zip(self.turned) {
                let [u, v] = turned.at(p);
                let map = &view.map;
                let j = ((u - map.start[1]) / map.cell).floor();
                if j < 0.0 || j >= map.ny as f64 {
                    break;
                }
                let j = j as usize;
                self.asks.push((&map.z[j * map.nx..(j + 1) * map.nx], (v - turned.top + NEAR) as f32));
            }
            if self.asks.len() == asks + self.views.len() {
                self.own.push((p[1] - self.high + NEAR) as f32);
                self.round_asks.extend(self.round.map(|round| (round.row_at(p), (length(p[0], p[1]) + NEAR) as f32)));
            } else {
                self.asks.truncate(asks);
            }
        }
    }

    /// Whether nothing is left of the box in column `i`, whose own height is
    /// `z`.
    pub(super) fn gone(&mut self, i: usize, z: f32) -> bool {
        let n = self.views.len();
        let (own, points, round) = (&self.own, &self.asks, &self.round_asks);
        let left = |k: usize| z >= own[k] && points[k * n..(k + 1) * n].iter().chain(round.get(k)).all(|(row, least)| row[i] >= *least);
        if self.lucky < own.len() && left(self.lucky) {
            return false;
        }
        if let Some(k) = (0..own.len()).find(|&k| left(k)) {
            self.lucky = k;
            return false;
        }
        if self.rows.is_empty() {
            self.reach();
        }
        let heights = || std::iter::once(z).chain(self.rows.iter().map(|row| row[i]));
        if let Some(gone) = self.last {
            if heights().eq(self.under.iter().copied()) {
                return gone;
            }
        }
        let (square, faces) = (Shape::square(self.middle, self.bar.cell), &self.faces);
        let inside = self.inside.get_or_insert_with(|| faces.iter().try_fold(square, |shape, &(along, d)| shape.within(along, d)));
        let own = inside.and_then(|shape| shape.within([0.0, 1.0], f64::from(z) + self.high - NEAR));
        let gone = !own.is_some_and(|shape| self.left(&shape, 0, i));
        self.under.clear();
        self.under.extend(heights());
        self.last = Some(gone);
        gone
    }

    /// Finds the rows the box lies over in each view. [`Rules::left`] reads no
    /// other: what it asks about is never larger than the box.
    fn reach(&mut self) {
        for (View { map, .. }, turned) in self.views.iter().zip(self.turned) {
            let u = turned.at(self.middle)[0];
            let r = self.bar.cell / 2.0 * (turned.c.abs() + turned.s.abs()) + TOUCH;
            let at = |u: f64| ((u - map.start[1]) / map.cell).floor();
            let (a, b) = (at(u - r).max(0.0), at(u + r).min(map.ny as f64 - 1.0));
            if a <= b {
                self.rows.extend((a as usize..=b as usize).map(|j| &map.z[j * map.nx..(j + 1) * map.nx]));
            }
        }
        if let Some(round) = self.round {
            self.span = round.over(self.middle, self.bar.cell / 2.0 + TOUCH);
            self.rows.extend(round.rows(self.span));
        }
    }

    /// Whether the views from the `k`th on, and the round stock, leave anything of `shape` in
    /// column `i`.
    fn left(&self, shape: &Shape, k: usize, i: usize) -> bool {
        let (Some(View { map, .. }), Some(&Turned { c, s, top })) = (self.views.get(k), self.turned.get(k)) else {
            return self.round.is_none_or(|round| round.leaves(shape, self.span, i));
        };
        let (mut from, mut to, mut most) = (f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        for [u, v] in shape.corners() {
            let across = u * c - v * s;
            (from, to, most) = (from.min(across), to.max(across), most.max(u * s + v * c));
        }
        let at = |u: f64| ((u - map.start[1]) / map.cell).floor();
        let (a, b) = (at(from), at(to));
        let height = |j: usize| f64::from(map.z[j * map.nx + i]) + top - NEAR;
        // A view that takes nothing of the shape leaves it in one piece.
        if a >= 0.0 && b < map.ny as f64 && (a as usize..=b as usize).all(|j| height(j) >= most) {
            return self.left(shape, k + 1, i);
        }
        let (a, b) = (a.max(0.0), b.min(map.ny as f64 - 1.0));
        if a > b {
            return false;
        }
        (a as usize..=b as usize).any(|j| {
            let from = map.start[1] + j as f64 * map.cell;
            shape
                .within([s, c], height(j))
                .and_then(|shape| shape.within([-c, s], -from))
                .and_then(|shape| shape.within([c, -s], from + map.cell))
                .is_some_and(|shape| self.left(&shape, k + 1, i))
        })
    }
}

/// The line the bar ends at on the side that is up at the angle `to`, as the
/// view at `angle` sees it.
fn face<S: Section>(bar: &Bar<S>, angle: f64, to: f64) -> Face {
    let (c, s) = turn(to - angle);
    ([s, c], bar.section.half(to)[1] - NEAR)
}
