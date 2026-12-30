//! The part of a tool that is asked about, and where a line out from the axis
//! lies in it.
//!
//! The tool stands upright. A point is in it where it is no further from the
//! tool's middle than its radius, and no lower than its underside there; the
//! part asked about may begin and end at a height over the tip.
//!
//! Every tool but a corner rounding one is a solid with no hollow, so a line
//! has one stretch in it, worked out outright. A corner rounding bit is hollow
//! under its wings, so a line may come out and in again: it is followed
//! inwards by steps that can not pass its surface.

use crate::geom::length;
use crate::sim::ToolProfile;
use crate::toolpath::P3;
use crate::views::walk::SLIVER;

/// Under this a line is taken as level, or upright.
const LEVEL: f64 = 1e-9;

/// For how many steps at most a line is followed along the surface of a corner
/// rounding bit, each no shorter than [`SLIVER`]: from there on it is left
/// standing. One that grazes the rounding takes one or two thousand.
const MOST_STEPS: usize = 8192;

/// A part of a tool, upright, its heights counted from the tip.
#[derive(Debug, Clone, PartialEq)]
pub struct Body {
    profile: ToolProfile,
    /// The heights over the tip it begins and ends at.
    from: f64,
    to: f64,
}

impl Body {
    /// All of a tool, its straight side above for as far as it goes.
    pub fn whole(tool: &ToolProfile) -> Body {
        Body { profile: tool.clone(), from: 0.0, to: f64::INFINITY }
    }

    /// The part of a tool with cutting edges, `flutes` long from the tip.
    pub fn edges(tool: &ToolProfile, flutes: f64) -> Body {
        Body { to: flutes, ..Body::whole(tool) }
    }

    /// The part of a tool above its edges, which end `flutes` over the tip.
    pub fn above_edges(tool: &ToolProfile, flutes: f64) -> Body {
        Body { from: flutes, ..Body::whole(tool) }
    }

    /// An upright cylinder from `from` over the tip upwards: a shank, a
    /// holder, the spindle.
    pub fn cylinder(radius: f64, from: f64) -> Body {
        Body { from, ..Body::whole(&ToolProfile::flat(2.0 * radius)) }
    }

    pub(super) fn radius(&self) -> f64 {
        self.profile.radius
    }

    /// Whether it is all of a tool with a flat end and an upright side.
    pub(super) fn is_flat(&self) -> bool {
        let tool = &self.profile;
        tool.ball <= 0.0 && tool.round <= 0.0 && tool.slope <= LEVEL && self.from <= 0.0 && self.to == f64::INFINITY
    }

    /// The lowest of it, over the tip.
    fn lowest(&self) -> f64 {
        self.from.max(0.0)
    }

    /// Between which angles, degrees from straight up towards the back, a line
    /// out from the axis may come into the body before it is `sweeps` out,
    /// with the tip at `tip`. None where it can not. A whole turn where the
    /// body stands over the axis.
    pub(super) fn seen(&self, tip: P3, sweeps: f64) -> Option<(f64, f64)> {
        let (low, high) = (tip[1] - self.radius(), tip[1] + self.radius());
        let floor = tip[2] + self.lowest();
        if floor >= sweeps || low >= sweeps || high <= -sweeps {
            return None;
        }
        if floor <= 0.0 && low <= 0.0 && high >= 0.0 {
            return Some((0.0, 360.0));
        }
        // What of it lies in the circle has no hollow and the axis is outside
        // it, so it is seen between two of its corners: where its sides, its
        // underside and the circle meet.
        let circle = |v: f64| (sweeps * sweeps - v * v).max(0.0).sqrt();
        let mut all: Vec<[f64; 2]> = Vec::with_capacity(8);
        let mut corner = |u: f64, v: f64| {
            if u >= low - LEVEL && u <= high + LEVEL && v >= floor - LEVEL && length(u, v) <= sweeps + LEVEL {
                all.push([u, v]);
            }
        };
        for side in [low, high] {
            corner(side, floor);
            if side.abs() < sweeps {
                corner(side, circle(side));
                corner(side, -circle(side));
            }
        }
        if floor.abs() < sweeps {
            corner(-circle(floor), floor);
            corner(circle(floor), floor);
        }
        if all.is_empty() {
            return None;
        }
        let middle = all.iter().fold([0.0; 2], |sum, at| [sum[0] + at[0], sum[1] + at[1]]);
        let ahead = middle[0].atan2(middle[1]).to_degrees();
        let (mut from, mut to) = (0.0f64, 0.0f64);
        for [u, v] in all {
            let off = (u.atan2(v).to_degrees() - ahead + 180.0).rem_euclid(360.0) - 180.0;
            (from, to) = (from.min(off), to.max(off));
        }
        Some((ahead + from, ahead + to))
    }

    /// The line out from the axis that goes `s` to the back and `c` up for
    /// each mm along it, with the tool's tip at `tip`.
    pub(super) fn ray(&self, s: f64, c: f64, tip: P3) -> Ray {
        let [mut lo, mut hi] = over(c, tip[2] + self.lowest());
        if self.to.is_finite() {
            let [a, b] = under(c, tip[2] + self.to);
            (lo, hi) = (lo.max(a), hi.min(b));
        }
        Ray { s, c, per: if s.abs() < LEVEL { 0.0 } else { 1.0 / s }, lo, hi }
    }

    /// Tells `each` the stretches of a line in the body, from the one furthest
    /// out inwards, as how far from the axis they begin and end, of what of
    /// the line is nearer the axis than `stands`.
    #[inline]
    pub(super) fn held(&self, ray: &Ray, beside: &Beside, tip: P3, stands: f64, mut each: impl FnMut(f64, f64)) {
        let across = ray.across(tip[1], beside.half);
        let (lo, hi) = (ray.lo.max(across[0]), ray.hi.min(across[1]).min(stands));
        if lo >= hi {
            return;
        }
        let tool = &self.profile;
        if tool.ball > 0.0 {
            let [a, b] = ball(tool.ball, ray, beside, tip, across);
            let (lo, hi) = (lo.max(a), hi.min(b));
            if lo < hi {
                each(lo, hi);
            }
        } else if tool.round > 0.0 {
            self.rounding(ray, beside, tip, [lo, hi], each);
        } else if tool.slope > LEVEL {
            let [a, b] = cone(tool, ray, beside, tip, [lo, hi]);
            if a < b {
                each(a, b);
            }
        } else {
            each(lo, hi);
        }
    }

    /// The same of a corner rounding bit, between `lo` and `hi`. Over the top
    /// of its rounding it is as wide as it gets, and the line is in it for one
    /// stretch. Under that it is within the circle the middle of the rounding
    /// goes round the tool, and further from that middle than its radius. How
    /// far a point is from there is known outright, on either side, so a step
    /// that long passes nothing.
    fn rounding(&self, ray: &Ray, beside: &Beside, tip: P3, [lo, hi]: [f64; 2], mut each: impl FnMut(f64, f64)) {
        // The two parts meet at the top of the rounding: a line that goes on
        // from one into the other is told as one stretch.
        let mut last: Option<[f64; 2]> = None;
        let mut join = |lo: f64, hi: f64| {
            last = match last {
                Some([near, far]) if hi >= near - LEVEL => Some([lo, far]),
                before => {
                    if let Some([near, far]) = before {
                        each(near, far);
                    }
                    Some([lo, hi])
                }
            };
        };
        let (round, middle) = (self.profile.round, self.profile.tip_radius + self.profile.round);
        let above = over(ray.c, tip[2] + round);
        let under = under(ray.c, tip[2] + round);
        let above = [above[0].max(lo), above[1].min(hi)];
        // A line that goes up is over it last, so furthest out.
        if ray.c >= 0.0 && above[0] < above[1] {
            join(above[0], above[1]);
        }
        let within = middle * middle - beside.off * beside.off;
        if within > 0.0 {
            let across = ray.across(tip[1], within.sqrt());
            self.under_the_rounding(ray, beside, tip, [lo.max(under[0]).max(across[0]), hi.min(under[1]).min(across[1])], &mut join);
        }
        if ray.c < 0.0 && above[0] < above[1] {
            join(above[0], above[1]);
        }
        if let Some([lo, hi]) = last {
            each(lo, hi);
        }
    }

    /// The part of [`Self::rounding`] under the top of the rounding.
    fn under_the_rounding(&self, ray: &Ray, beside: &Beside, tip: P3, [lo, hi]: [f64; 2], each: &mut impl FnMut(f64, f64)) {
        if lo >= hi {
            return;
        }
        let (round, middle) = (self.profile.round, self.profile.tip_radius + self.profile.round);
        let inside = |r: f64| {
            let off = (beside.off * beside.off + (r * ray.s - tip[1]).powi(2)).sqrt();
            let (out, up) = (middle - off, r * ray.c - tip[2]);
            (out * out + up * up).sqrt() - round
        };
        let mut r = hi;
        let mut end = None;
        for _ in 0..MOST_STEPS {
            let deep = inside(r);
            match end {
                None if deep >= -SLIVER => end = Some(r),
                Some(end_at) if deep < -SLIVER => {
                    each(r, end_at);
                    end = None;
                }
                _ => {}
            }
            if r <= lo {
                break;
            }
            r = (r - deep.abs().max(SLIVER)).max(lo);
        }
        if let Some(end) = end.filter(|end| *end > r) {
            each(r, end);
        }
    }
}

/// Where a line that goes `c` up for each mm is at `height` or over it, from
/// where to where along it. One that is level is not over a height it is at.
fn over(c: f64, height: f64) -> [f64; 2] {
    if c.abs() < LEVEL {
        return if height < -LEVEL { [0.0, f64::INFINITY] } else { [f64::INFINITY, 0.0] };
    }
    let at = height / c;
    if c > 0.0 {
        [at.max(0.0), f64::INFINITY]
    } else {
        [0.0, at]
    }
}

/// The same at `height` or under it. One that is level is under a height it is
/// at, so that between over and under nothing is passed by.
fn under(c: f64, height: f64) -> [f64; 2] {
    if c.abs() < LEVEL {
        return if height >= -LEVEL { [0.0, f64::INFINITY] } else { [f64::INFINITY, 0.0] };
    }
    over(-c, -height)
}

/// A line out from the axis as it stands in the machine.
pub(super) struct Ray {
    /// How far it goes to the back, and up, for each mm along it.
    s: f64,
    c: f64,
    /// One over `s`, 0 where it is upright.
    per: f64,
    /// Between how far out it is at the heights of the body.
    pub(super) lo: f64,
    pub(super) hi: f64,
}

impl Ray {
    pub(super) fn misses(&self) -> bool {
        self.lo >= self.hi
    }

    /// Whether no line like it that stands no further than `most`, beside the tool's
    /// middle where that is no wider than `half` to either side of `y`, can be in the
    /// body: the first thing [`Body::held`] asks of each line, and a line nearer in or
    /// a tool narrower there only draws its two ends together.
    #[inline]
    pub(super) fn passes(&self, y: f64, half: f64, most: f64) -> bool {
        if most <= self.lo {
            return true;
        }
        let [near, far] = self.across(y, half);
        self.lo.max(near) >= self.hi.min(far).min(most)
    }

    /// Between how far out it is within `half` to either side of `y`.
    #[inline]
    pub(super) fn across(&self, y: f64, half: f64) -> [f64; 2] {
        if self.per == 0.0 {
            return if y.abs() < half - LEVEL { [0.0, f64::INFINITY] } else { [f64::INFINITY, 0.0] };
        }
        let (a, b) = ((y - half) * self.per, (y + half) * self.per);
        [a.min(b).max(0.0), a.max(b)]
    }
}

/// How a cell along the bar lies beside the tool's middle.
pub(super) struct Beside {
    /// How far off along X.
    off: f64,
    /// Half as wide as the tool is there, across.
    pub(super) half: f64,
}

impl Beside {
    /// None beside the tool.
    pub(super) fn of(radius: f64, off: f64) -> Option<Beside> {
        (off.abs() < radius).then(|| Beside { off, half: (radius * radius - off * off).sqrt() })
    }
}

/// Between how far out a line is in a ball end mill of radius `ball`, its
/// tip at `tip`: in the ball, or over its middle `across` the tool. The two
/// make one stretch, for the tool has no hollow.
fn ball(ball: f64, ray: &Ray, beside: &Beside, tip: P3, across: [f64; 2]) -> [f64; 2] {
    let above = over(ray.c, tip[2] + ball);
    let above = [above[0].max(across[0]), above[1].min(across[1])];
    let (y, z) = (tip[1], tip[2] + ball);
    // Along the line, where it is nearest to the ball's middle.
    let near = y * ray.s + z * ray.c;
    let deep = near * near - (beside.off * beside.off + y * y + z * z - ball * ball);
    if deep <= 0.0 {
        return above;
    }
    let root = deep.sqrt();
    let round = [(near - root).max(0.0), near + root];
    if above[0] >= above[1] {
        round
    } else if round[0] >= round[1] {
        above
    } else {
        [round[0].min(above[0]), round[1].max(above[1])]
    }
}

/// Between how far out a line is in the cone of a V cutter, of what of it is
/// from `lo` to `hi`, where it is over the tip and within its side.
fn cone(tool: &ToolProfile, ray: &Ray, beside: &Beside, tip: P3, [lo, hi]: [f64; 2]) -> [f64; 2] {
    // In the cone is where slope * (from the middle) is no more than the
    // height over the point the cone runs down to, `short` under the tip:
    // squared, a r² + 2 b r + c <= 0.
    let (k, short) = (tool.slope * tool.slope, tool.slope * tool.tip_radius);
    let foot = tip[2] - short;
    let a = k * ray.s * ray.s - ray.c * ray.c;
    let b = foot * ray.c - k * tip[1] * ray.s;
    let c = k * (beside.off * beside.off + tip[1] * tip[1]) - foot * foot;
    let none = [f64::INFINITY, 0.0];
    if a.abs() < 1e-14 * (1.0 + k) {
        // As steep as the cone's side: it crosses it once.
        if b.abs() < 1e-14 * (1.0 + k) {
            return if c <= 0.0 { [lo, hi] } else { none };
        }
        let at = -c / (2.0 * b);
        return if b > 0.0 { [lo, hi.min(at)] } else { [lo.max(at), hi] };
    }
    let deep = b * b - a * c;
    if a > 0.0 && deep <= 0.0 {
        return none;
    }
    // The two places it crosses, worked out so that nothing is lost where
    // one of them is far off.
    let far = -(b + deep.max(0.0).sqrt().copysign(b));
    let (one, other) = (far / a, if far == 0.0 { 0.0 } else { c / far });
    let (first, last) = (one.min(other), one.max(other));
    if a > 0.0 {
        [lo.max(first), hi.min(last)]
    } else if ray.c > 0.0 {
        // Steeper than the cone's side: in the cone past the second, and
        // before the first in the one that stands on its head below, which
        // lies under the tip. A line that goes down has them the other way.
        [lo.max(last), hi]
    } else {
        [lo, hi.min(first)]
    }
}
