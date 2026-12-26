//! The one search under the mill that all of the reach stands on: the highest
//! tip height a piece of outline asks for, or the smallest radius a piece of the
//! mill's way leaves.
//!
//! With the tip at `h` the mill leaves `sqrt(h² + g²)` at `d` along from its
//! middle ([`FlatMill::leaves`]). So an outline of radius `R` there asks for a tip
//! of `sqrt(R² - g²)` at least, and the tip height is the highest of that over
//! the mill's width; and what is left at a place is the lowest of
//! `sqrt(h² + g²)` over the middles that reach it. Both are the highest of
//! `±V² - g²`, with `V` going straight along a chain.
//!
//! **Nothing is missed between samples**, since none are taken blindly. Over each
//! piece the search knows a number that `±V² - g²` cannot pass ([`Part::bound`]).
//! A piece whose bound is no higher than what is found already is done with; any
//! other is cut in two. What is given back is the bound, not the best that was
//! found, so it errs to the side of leaving material.

use super::chain::{along, pieces, At};
use super::reach::FlatMill;

/// How much less than the highest a piece must be worth to be passed by, mm²: far more
/// than the last digits of a worth, and next to nothing.
const UNDER: f64 = 1e-9;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Want {
    /// The tip height an outline asks for.
    Height,
    /// The radius a way of tip heights leaves.
    Radius,
}

pub(super) struct Search<'a> {
    pub mill: FlatMill,
    /// The outline, or the tip heights.
    pub chain: &'a [At],
    pub want: Want,
    /// What is asked is asked for a stretch at once: its middle, and half its
    /// length. A height is that which every middle in the stretch may have, so
    /// the mill counts as near as any brings it. A radius is that which every
    /// place in the stretch is cut down to, so it counts as far.
    pub middle: f64,
    pub half: f64,
    /// The places on the chain that count.
    pub from: f64,
    pub to: f64,
    /// How exact the answer is to be.
    pub within: f64,
}

pub(super) struct Found {
    /// The height or the radius: never too low, too high by `within` at most.
    pub value: f64,
    /// The place on the chain that settles it.
    pub at: f64,
}

/// An end of a part of a piece: the place, the value of the chain, how far along
/// from the mill's middle, and the same as an angle round the mill.
#[derive(Clone, Copy)]
struct End {
    x: f64,
    v: f64,
    d: f64,
    turn: f64,
}

/// A part of a piece over which the distance from the mill's middle grows or
/// shrinks evenly, or stays.
struct Part {
    a: End,
    b: End,
    bound: f64,
}

impl Search<'_> {
    /// None where no part of the chain is within reach.
    pub fn run(&self) -> Option<Found> {
        let mut best = (f64::NEG_INFINITY, 0.0);
        let mut open: Vec<Part> = Vec::new();
        if self.want == Want::Radius {
            // A way may be one place only, or go down and up again at one.
            let first = self.chain.partition_point(|p| p[0] < self.from);
            for p in self.chain[first..].iter().take_while(|p| p[0] <= self.to) {
                self.better(&mut best, &self.end(p[0], p[1]));
            }
        }
        let first = self.chain.partition_point(|p| p[0] <= self.from).saturating_sub(1);
        let past = self.chain.partition_point(|p| p[0] < self.to);
        // The stretch of each piece that counts.
        let near = || {
            let all = pieces(&self.chain[first..(past + 1).min(self.chain.len()).max(first)]);
            all.map(|piece| (piece, piece[0][0].max(self.from), piece[1][0].min(self.to))).filter(|(_, from, to)| to > from)
        };
        // One place of each: the highest is no lower than any of them.
        let least = near().fold(f64::NEG_INFINITY, |least, (piece, from, _)| {
            let v = along(&piece, from);
            if self.at_most(v) <= least { least } else { least.max(self.worth_at(from, v)) }
        }) - UNDER;
        for (piece, from, to) in near() {
            if self.no_higher_than(least, &piece, [from, to]) {
                continue;
            }
            let mut last = self.end(from, along(&piece, from));
            self.better(&mut best, &last);
            for x in self.breaks().into_iter().filter(|x| *x > from && *x < to).chain([to]) {
                let next = self.end(x, along(&piece, x));
                self.better(&mut best, &next);
                open.push(self.part(last, next));
                last = next;
            }
        }
        if best.0 == f64::NEG_INFINITY {
            return None;
        }
        let mut bound = best.0;
        while let Some(part) = open.pop() {
            if part.bound <= best.0 || self.apart(part.bound, best.0) <= self.within || (part.b.turn - part.a.turn).abs() < 1e-9 {
                bound = bound.max(part.bound);
                continue;
            }
            let middle = self.halfway(&part);
            self.better(&mut best, &middle);
            open.push(self.part(part.a, middle));
            open.push(self.part(middle, part.b));
        }
        // A radius that was found can be cut to: no need to stay away from it.
        let value = if self.want == Want::Height { bound.max(best.0).max(0.0).sqrt() } else { (-best.0).max(0.0).sqrt() };
        Some(Found { value, at: best.1 })
    }

    /// What the value `v` is worth at the most, wherever it is.
    fn at_most(&self, v: f64) -> f64 {
        if self.want == Want::Height { v * v } else { -(v * v) }
    }

    /// What a place with the value `v` is worth, as [`Search::worth`] says it of its end.
    fn worth_at(&self, x: f64, v: f64) -> f64 {
        let gap = self.mill.gap(self.off(x));
        self.at_most(v) - gap * gap
    }

    /// Whether nothing on a piece between two places is worth as much as `least`:
    /// even the best value on it does not come to it at the place nearest to the mill.
    /// Such a piece settles nothing, and its angles are not worked out.
    ///
    /// **Nothing is lost of what the search errs by** to the side of leaving material: with
    /// the piece gone into, the answer is the same to the bit. The first bound of a part of
    /// it ([`Search::bound`]) is that same best value at the nearest place, but of the part
    /// alone, so it is no higher than that of the whole piece, which is under `least` here.
    /// The best found before any part is looked at is [`UNDER`] over `least`. So each part
    /// would be done with at once, and its bound would raise nothing.
    fn no_higher_than(&self, least: f64, piece: &[At; 2], [from, to]: [f64; 2]) -> bool {
        let (a, b) = (along(piece, from), along(piece, to));
        let v = if self.want == Want::Height { a.max(b) } else { a.min(b) };
        self.at_most(v) < least || self.worth_at(self.middle.clamp(from, to), v) < least
    }

    /// The ends of a stretch, in order, at which the distance from the mill stops
    /// going evenly, and where the mill's rim leaves the axis.
    fn breaks(&self) -> [f64; 5] {
        let near = if self.want == Want::Height { self.half } else { 0.0 };
        let shift = if self.want == Want::Height { self.half } else { -self.half };
        let rim = (self.mill.over_the_axis() + shift).max(near);
        [self.middle - rim, self.middle - near, self.middle, self.middle + near, self.middle + rim]
    }

    /// How far a place counts as being from the mill's middle.
    fn off(&self, x: f64) -> f64 {
        let off = (x - self.middle).abs();
        let d = if self.want == Want::Height { off - self.half } else { off + self.half };
        d.clamp(0.0, self.mill.radius)
    }

    fn end(&self, x: f64, v: f64) -> End {
        let d = self.off(x);
        End { x, v, d, turn: (d / self.mill.radius).asin() }
    }

    fn worth(&self, e: &End) -> f64 {
        let gap = self.mill.gap(e.d);
        let v = e.v * e.v;
        (if self.want == Want::Height { v } else { -v }) - gap * gap
    }

    fn better(&self, best: &mut (f64, f64), e: &End) {
        let worth = self.worth(e);
        if worth > best.0 {
            *best = (worth, e.x);
        }
    }

    /// How far apart two worths are as heights or radii.
    fn apart(&self, bound: f64, best: f64) -> f64 {
        match self.want {
            Want::Height => bound.max(0.0).sqrt() - best.max(0.0).sqrt(),
            Want::Radius => (-best).max(0.0).sqrt() - (-bound).max(0.0).sqrt(),
        }
    }

    fn halfway(&self, part: &Part) -> End {
        let (a, b) = (part.a, part.b);
        let turn = (a.turn + b.turn) / 2.0;
        let d = self.mill.radius * turn.sin();
        let share = ((d - a.d) / (b.d - a.d)).clamp(0.0, 1.0);
        End { x: a.x + (b.x - a.x) * share, v: a.v + (b.v - a.v) * share, d, turn }
    }

    fn part(&self, a: End, b: End) -> Part {
        Part { a, b, bound: self.bound(&a, &b) }
    }

    /// What `±V² - g²` cannot pass between two ends.
    ///
    /// The lower of two bounds. The first takes the best `V` with the smallest
    /// `g`, wherever each is. The second goes by the angle `t` round the mill, `d
    /// = r sin t`, by which both are smooth: a function lies no higher over the
    /// chord of its ends than an eighth of the square of the stretch, times the
    /// most that it bends downwards.
    fn bound(&self, a: &End, b: &End) -> f64 {
        let ends = self.worth(a).max(self.worth(b));
        if a.d == b.d {
            // Only V changes, and its square bends upwards. A smallest radius is
            // the smaller end, V being nowhere under 0.
            return ends;
        }
        let r = self.mill.radius;
        let gap = self.mill.gap(a.d.min(b.d));
        let most = a.v.max(b.v);
        let v = if self.want == Want::Height { most * most } else { -(a.v.min(b.v).powi(2)) };
        let first = v - gap * gap;
        let slope = (b.v - a.v) / (b.d - a.d);
        let (low, high) = (a.turn.min(b.turn), a.turn.max(b.turn));
        let of_v = match self.want {
            Want::Height => 2.0 * most * slope.max(0.0) * r * high.sin(),
            Want::Radius => 2.0 * (slope * r * low.cos()).powi(2) + 2.0 * most * (-slope).max(0.0) * r * high.sin(),
        };
        let widest = self.mill.gap(a.d.max(b.d));
        let of_g = if widest > 0.0 { 2.0 * (r * high.sin()).powi(2) + 2.0 * widest * r * low.cos() } else { 0.0 };
        let second = ends + (high - low).powi(2) / 8.0 * (of_v + of_g);
        first.min(second).max(ends)
    }
}

#[cfg(test)]
mod tests;
