//! A place no tool goes: a cylinder that lies along X, as the chuck of a
//! 4th axis and its tailstock are, and how near a tool, or its holder,
//! passes to it.
//!
//! A tool is an upright cylinder as wide as its widest, from its tip upward
//! with no top; its holder the same from as far up as the bit sticks out.
//! How near two such come is worked out from their true shapes, the round of
//! the tool against the round and the end of the place. Both are convex, so
//! how near they are along a straight move falls to one least and rises
//! again, and that least is searched for to far less than a micrometre.
//!
//! It knows nothing of a project: what the places of one are is
//! [`crate::axis`]'s to say.

use super::Holder;
use crate::geom::length;
use crate::toolpath::P3;

/// How much nearer than what is kept a pass may be and still keep it, mm: a
/// file is written to the micrometre.
pub const SAME: f64 = 0.001;

/// Nearer than this a pass does not keep `keep`: that much less [`SAME`], or
/// half of it where so little is kept. More than nothing for any `keep`, so
/// that what hits a place never keeps off it.
pub(crate) fn kept(keep: f64) -> f64 {
    keep - SAME.min(keep / 2.0)
}

/// What stands over a bit held in `holder`, as upright cylinders: how wide
/// each is from its middle, and how far over the holder's underside it
/// begins. The holder, never narrower than the bit's `shank` across, and the
/// spindle over it.
pub(crate) fn over_a_bit(holder: Holder, shank: f64) -> [Option<(f64, f64)>; 2] {
    [Some((holder.radius.max(shank / 2.0), 0.0)), holder.spindle.map(|(height, radius)| (radius, height))]
}

/// A cylinder along X that no tool goes near.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    /// Where it begins and ends along X, mm; infinite where nothing passes
    /// behind it.
    pub from: f64,
    pub to: f64,
    /// Where its middle lies, Y and Z.
    pub middle: [f64; 2],
    pub radius: f64,
}

/// Where an upright cylinder stands from a [`Place`]: its middle past the
/// nearer end along X, 0 within the ends; its middle from the place's across,
/// Y; and its underside over the place's middle, 0 where it reaches below.
#[derive(Debug, Clone, Copy)]
struct Stand {
    past: f64,
    beside: f64,
    over: f64,
}

impl Place {
    fn stand(&self, [x, y, z]: P3) -> Stand {
        Stand {
            past: (self.from - x).max(x - self.to).max(0.0),
            beside: (y - self.middle[0]).abs(),
            over: (z - self.middle[1]).max(0.0),
        }
    }

    /// How near the place is to a point of the cylinder's underside `along`
    /// towards its end and `across` towards its middle, or straight over it.
    fn from_point(&self, s: Stand, along: f64, across: f64) -> f64 {
        let round = length((s.beside - across).max(0.0), s.over) - self.radius;
        length((s.past - along).max(0.0), round.max(0.0))
    }

    /// The angle round a cylinder of `radius` of the point of it nearest the
    /// place, and how near that is. 0 is towards the place's end, a quarter
    /// turn towards its middle.
    fn nearest_round(&self, s: Stand, radius: f64) -> (f64, f64) {
        if s.past <= 0.0 {
            return (QUARTER, self.from_point(s, 0.0, radius));
        }
        least(0.0, QUARTER, |a| self.from_point(s, radius * a.cos(), radius * a.sin()))
    }

    /// How near a tool of `radius` comes to the place on the straight move
    /// from `from` to `to`, mm, 0 where it hits it: said only where that is
    /// less than `than`.
    pub fn nearer(&self, than: f64, radius: f64, from: P3, to: P3) -> Option<f64> {
        // No nearer than a box round the move, which tells most moves apart.
        let all = self.of_all(from, to);
        if self.from_point(all, radius, radius) >= than {
            return None;
        }
        let (_, near) = least(0.0, 1.0, |t| self.nearest_round(self.stand(on(from, to, t)), radius).1);
        (near < than).then_some(near)
    }

    /// How near a tool comes that goes across at the height `z` and is not
    /// known to pass beside the place: straight over it.
    pub fn over(&self, z: f64) -> f64 {
        (z - self.middle[1] - self.radius).max(0.0)
    }

    /// How far a bit must stick out of its holder for one of what stands
    /// [`over_a_bit`], `radius` from its middle and `up` over the holder's
    /// underside, to pass the place by `keep` on the straight move of the
    /// tip from `from` to `to`, mm: said only where that is more than `than`
    /// and than 0. None where it passes beside the place, however far the
    /// bit sticks out.
    pub fn least_out(&self, keep: f64, (radius, up): (f64, f64), from: P3, to: P3, than: f64) -> Option<f64> {
        let than = than.max(0.0);
        let all = self.of_all(from, to);
        let lowest = from[2].min(to[2]) - self.middle[1];
        let round = (self.radius + keep).powi(2) - (all.beside - radius).max(0.0).powi(2);
        if all.past - radius >= keep || round <= 0.0 || round.sqrt() - lowest - up <= than {
            return None;
        }
        // No more than standing nowhere but where the move is nearest each
        // way: it tells most moves apart that pass as near as one before.
        let all = Stand { over: 0.0, ..all };
        if self.nearest_round(all, radius).1 >= keep || self.clear_at(all, radius, keep) - lowest - up <= than {
            return None;
        }
        // Where along the move it is not past the place beside it.
        let low = |t: f64| Stand { over: 0.0, ..self.stand(on(from, to, t)) };
        let near = |t: f64| self.nearest_round(low(t), radius).1;
        let (nearest, by) = least(0.0, 1.0, near);
        let kept = kept(keep);
        if by >= kept {
            return None;
        }
        let (first, last) = (edge(nearest, 0.0, |t| near(t) < kept), edge(nearest, 1.0, |t| near(t) < kept));
        let (_, most) = least(first, last, |t| {
            let tip = on(from, to, t)[2] - self.middle[1];
            tip + up - self.clear_at(low(t), radius, keep)
        });
        (-most > than).then_some(-most)
    }

    /// How high over the place's middle the underside of a cylinder of
    /// `radius` must be to pass it by `keep`, standing where, low enough, it
    /// is nearer.
    fn clear_at(&self, s: Stand, radius: f64, keep: f64) -> f64 {
        // Over a point of the underside, 0 where it is not over the place.
        let over = |along: f64, across: f64| {
            let short = (s.past - along).max(0.0);
            let round = self.radius + (keep * keep - short * short).max(0.0).sqrt();
            (round * round - (s.beside - across).max(0.0).powi(2)).max(0.0).sqrt()
        };
        if s.past <= 0.0 {
            return over(0.0, radius);
        }
        let near = |a: f64| self.from_point(s, radius * a.cos(), radius * a.sin()) < keep;
        let (nearest, _) = self.nearest_round(s, radius);
        let (first, last) = (edge(nearest, 0.0, near), edge(nearest, QUARTER, near));
        -least(first, last, |a| -over(radius * a.cos(), radius * a.sin())).1
    }

    /// The nearest a move's points stand each way, taken apart.
    fn of_all(&self, from: P3, to: P3) -> Stand {
        let (a, b) = (self.stand(from), self.stand(to));
        // Past the one end at first and the other at last, it passes over.
        let through = from[0].min(to[0]) <= self.to && from[0].max(to[0]) >= self.from;
        let astride = (from[1] - self.middle[0]) * (to[1] - self.middle[0]) <= 0.0;
        Stand {
            past: if through { 0.0 } else { a.past.min(b.past) },
            beside: if astride { 0.0 } else { a.beside.min(b.beside) },
            over: a.over.min(b.over),
        }
    }
}

const QUARTER: f64 = std::f64::consts::FRAC_PI_2;

fn on(from: P3, to: P3, t: f64) -> P3 {
    [0, 1, 2].map(|k| from[k] + (to[k] - from[k]) * t)
}

/// Where between `low` and `high` `f` is least, and that least: `f` falls to
/// it and rises after, level nowhere else.
pub(crate) fn least(low: f64, high: f64, f: impl Fn(f64) -> f64) -> (f64, f64) {
    const GOLDEN: f64 = 0.618_033_988_749_894_9;
    let (mut a, mut b) = (low, high);
    let (mut c, mut d) = (b - GOLDEN * (b - a), a + GOLDEN * (b - a));
    let (mut fc, mut fd) = (f(c), f(d));
    for _ in 0..45 {
        if fc <= fd {
            (b, d, fd) = (d, c, fc);
            c = b - GOLDEN * (b - a);
            fc = f(c);
        } else {
            (a, c, fc) = (c, d, fd);
            d = a + GOLDEN * (b - a);
            fd = f(d);
        }
    }
    [(low, f(low)), (high, f(high)), (d, fd)].into_iter().fold((c, fc), |best, at| if at.1 < best.1 { at } else { best })
}

/// The furthest from `within`, where `holds` does, towards `end` that it
/// still does.
fn edge(within: f64, end: f64, holds: impl Fn(f64) -> bool) -> f64 {
    if holds(end) {
        return end;
    }
    let (mut inside, mut outside) = (within, end);
    for _ in 0..45 {
        let middle = (inside + outside) / 2.0;
        if holds(middle) {
            inside = middle;
        } else {
            outside = middle;
        }
    }
    inside
}

#[cfg(test)]
mod tests;
