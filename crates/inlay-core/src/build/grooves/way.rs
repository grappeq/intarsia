//! The ways of a mill along a groove, and how low its tip goes on them.
//!
//! - **The way is the groove's middle**, or beside it for a mill narrower than the groove, the
//!   mill's middle always over the bar's axis. The outermost ways are as far aside as the part lets
//!   the mill down, found at each place by trying ([`Course::beside`]).
//! - **As low as the part lets it** ([`Tip::heights_along`]), asked of all of the part, and never
//!   deeper than the groove is under the land.
//! - **Past both ends straight on**, until the part holds the mill up at its land, or nothing of
//!   it stands under the mill, or the mill may go no further along the bar.

use std::f64::consts::TAU;

use super::super::turned_path::thousandth;
use crate::geom::length;
use crate::grooves::Groove;
use crate::lathe::faces::{Cutter, Stand, Tip};
use crate::lathe::Outline;
use crate::sim::ToolProfile;

/// How far apart the places of a middle are, mm, and those tried past its ends.
const APART: f64 = 0.25;
/// How much narrower a mill is taken than it is, so that one as wide as its groove stands on
/// the floor and not on the walls: it cuts so much into either at the most, mm.
const NARROWER: f64 = 0.004;
/// Within this of the land a mill is held up by it, and so far over the floor it is off it, mm.
const HELD: f64 = 0.02;
const OFF: f64 = 0.05;
/// A groove wider than its mill by less than this to either side is cut in one way, mm.
const AS_WIDE: f64 = 0.02;
/// How far aside of the middle the one way of a mill as wide as its groove is tried where the walls
/// hold the mill up on it, mm: a middle is found within so much.
const ASIDE: [f64; 4] = [0.005, 0.01, 0.015, 0.02];
/// The way past an end goes this far along the bar at the least for each mm of it.
const SLOWEST: f64 = 0.02;
/// The steps in which a way is tried further and further aside, mm; and what lifts a mill by more
/// than this for each mm aside is a wall.
const ACROSS: f64 = 0.025;
const STEEP: f64 = 5.0;
/// The most ways of a mill to either side of a middle.
pub(super) const MOST_WAYS: usize = 30;
/// So much nearer to the middle than it might the outermost way goes, mm: it need not lie as far
/// aside at a place as at the next.
const NEARER: f64 = 0.005;

/// A place of a way: along the bar, the bar's angle in degrees, and how low the tip goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Place {
    pub(super) x: f64,
    pub(super) angle: f64,
    pub(super) low: f64,
}

/// A way in the stretches in which it goes under the land.
#[derive(Debug, Default)]
pub(super) struct Way {
    pub(super) runs: Vec<Vec<Place>>,
    /// How much further along the bar it would go past its low end and its high one, if it might.
    pub(super) short: [Option<f64>; 2],
}

/// A groove to be cut.
pub(super) struct Course<'a> {
    pub(super) groove: &'a Groove,
    tip: &'a Tip,
    outline: &'a Outline,
    /// The middle at places evenly apart, X and the angle round the bar in radians.
    pub(super) middle: Vec<[f64; 2]>,
    /// How far its floor is from the axis, halfway along it.
    pub(super) radius: f64,
    /// How low the tip goes past its low end and its high one.
    past: [f64; 2],
}

/// The bar's angle that has a place of the sheet up.
pub(super) fn up(angle: f64) -> f64 {
    90.0 - angle.to_degrees()
}

/// The same angle within one turn from 0.
pub(super) fn within_a_turn(angle: f64) -> f64 {
    thousandth(angle.rem_euclid(360.0))
}

/// The mill the heights are asked with.
pub(super) fn narrower(cutter: &Cutter) -> Cutter {
    let ToolProfile { radius, tip_radius, slope, ball, .. } = cutter.profile;
    let less = |r: f64| if slope > 0.0 { r } else { (r - NARROWER).max(r / 2.0) };
    let ball = if ball > 0.0 { less(ball) } else { 0.0 };
    Cutter { profile: ToolProfile { radius: less(radius), tip_radius: less(tip_radius), ball, ..cutter.profile.clone() }, shank: cutter.shank }
}

impl<'a> Course<'a> {
    pub(super) fn of(groove: &'a Groove, tip: &'a Tip, outline: &'a Outline) -> Course<'a> {
        let at = |x: f64| outline.at(x) - groove.depth;
        let all = &groove.middle;
        let radius = at((all[0][0] + all[all.len() - 1][0]) / 2.0).max(0.0);
        let far = |a: [f64; 2], b: [f64; 2]| length(b[0] - a[0], (b[1] - a[1]) * radius);
        let long: f64 = all.windows(2).map(|w| far(w[0], w[1])).sum();
        let count = (long / APART).ceil().max(1.0);
        let (mut middle, mut gone) = (vec![all[0]], 0.0);
        for w in all.windows(2) {
            let leg = far(w[0], w[1]);
            while middle.len() < count as usize && middle.len() as f64 * long / count <= gone + leg {
                let share = (middle.len() as f64 * long / count - gone) / leg;
                middle.push([0, 1].map(|k| w[0][k] + (w[1][k] - w[0][k]) * share));
            }
            gone += leg;
        }
        middle.push(all[all.len() - 1]);
        let mut course = Course { groove, tip, outline, middle, radius, past: [0.0; 2] };
        // Before a chamfer the land falls: what the groove's own floor is there counts.
        let ends = [course.middle[0], course.middle[course.middle.len() - 1]];
        course.past = ends.map(|[x, angle]| course.floor(x).max(course.surface([x, angle]).unwrap_or(0.0)));
        course
    }

    /// How far out the part reaches at a place of its middle or a hair beside it. None of a hole
    /// right through.
    pub(super) fn surface(&self, [x, angle]: [f64; 2]) -> Option<f64> {
        self.part(up(angle), [x, 0.0], 0.005)
    }

    /// The highest the part reaches within `radius` of a place along the bar and across it, with the
    /// bar turned to `angle`.
    pub(super) fn part(&self, angle: f64, [x, across]: [f64; 2], radius: f64) -> Option<f64> {
        self.tip.height(angle, Stand::at(x, across, radius))
    }

    /// The land there, and past the groove's ends that of its end.
    pub(super) fn land(&self, x: f64) -> f64 {
        let [low, high] = self.ends();
        // A hair inside, for at a shoulder two lands meet.
        self.outline.at(x.clamp(low + 0.01, high - 0.01))
    }

    /// The same, and no more than the part reaches there: before a chamfer the land falls.
    pub(super) fn land_at(&self, x: f64) -> f64 {
        self.land(x).min(self.outline.at(x))
    }

    /// A place of the sheet with the groove's floor there.
    pub(super) fn place(&self, [x, angle]: [f64; 2]) -> Place {
        Place { x, angle: up(angle), low: self.floor(x) }
    }

    fn ends(&self) -> [f64; 2] {
        [self.middle[0][0], self.middle[self.middle.len() - 1][0]]
    }

    /// The lowest a tip may go for the groove's depth.
    pub(super) fn floor(&self, x: f64) -> f64 {
        let [low, high] = self.ends();
        if x < low && self.past[0] > 0.0 { self.past[0] } else if x > high && self.past[1] > 0.0 { self.past[1] } else { self.land(x) - self.groove.depth }
    }

    /// Which way the middle goes at its place `i`, as long as 1 mm on the floor: from a width
    /// before to a width after, so that a bend does not throw the ways beside it about.
    pub(super) fn goes(&self, i: usize) -> [f64; 2] {
        let wide = (self.groove.width / APART).ceil() as usize;
        let [a, b] = [self.middle[i.saturating_sub(wide)], self.middle[(i + wide).min(self.middle.len() - 1)]];
        let long = length(b[0] - a[0], (b[1] - a[1]) * self.radius);
        [(b[0] - a[0]) / long, (b[1] - a[1]) / long]
    }

    /// How far beside each place of the middle the ways of a mill go, mm, from one side to the
    /// other: no further apart than its `stepover`, and with no more than `ridge` left between them.
    /// And whether they are further apart, for there are [`MOST_WAYS`] to a side.
    pub(super) fn beside(&self, cutter: &Cutter, stepover: f64, ridge: f64) -> (Vec<Vec<f64>>, bool) {
        let (count, profile) = (self.middle.len(), &cutter.profile);
        let free = self.groove.width / 2.0 - profile.radius_at(self.groove.depth);
        let room = [-1.0, 1.0].map(|side| {
            let there: Vec<f64> = (0..if free > AS_WIDE { count } else { 0 }).map(|i| self.room(i, side * free, cutter)).collect();
            (0..there.len()).map(|i| side * there[i.saturating_sub(1)..(i + 2).min(count)].iter().copied().fold(free, f64::min)).collect::<Vec<f64>>()
        });
        let widest = room.each_ref().map(|room| room.iter().fold(0.0f64, |most, by| most.max(by.abs())));
        if widest[0].max(widest[1]) <= AS_WIDE {
            return (vec![vec![0.0; count]], false);
        }
        let stands = |step: f64| profile.height(step / 2.0).unwrap_or(f64::INFINITY) + step * step / (8.0 * self.radius.max(0.1));
        let most = stepover.min(2.0 * free);
        let step = (0..=40).map(|i| most * 0.9f64.powi(i)).find(|step| stands(*step) <= ridge).unwrap_or(most * 0.01);
        // One of them on the middle, where a round floor is the deepest.
        let wanted = widest.map(|widest| (widest / step - 1e-9).ceil() as usize);
        let [low, high] = wanted.map(|wanted| wanted.min(MOST_WAYS));
        let way = |side: usize, k: usize, of: usize| room[side].iter().map(|by| by * k as f64 / of as f64).collect();
        let ways = (1..=low).rev().map(|k| way(0, k, low)).chain([vec![0.0; count]]).chain((1..=high).map(|k| way(1, k, high)));
        (ways.collect(), wanted != [low, high])
    }

    /// How far towards `most` beside place `i` of the middle, and halfway to the next, a mill comes
    /// before a wall lifts it: in steps outwards, and between the last two by halves.
    fn room(&self, i: usize, most: f64, cutter: &Cutter) -> f64 {
        let next = (i + 1).min(self.middle.len() - 1);
        // How low it comes. None where it stands on the land.
        let low = |beside: f64| {
            let [a, b] = [i, next].map(|i| self.moved(i, beside));
            [a, [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]].into_iter().try_fold(f64::NEG_INFINITY, |most, [x, angle]| {
                let low = self.tip.height_of(cutter, x, up(angle)).unwrap_or(f64::NEG_INFINITY).max(self.floor(x));
                (!self.held(&Place { x, angle: up(angle), low }, cutter)).then_some(most.max(low))
            })
        };
        let steps = (most.abs() / ACROSS).ceil().min(100.0);
        let step = most / steps;
        let Some(mut before) = low(0.0) else { return 0.0 };
        for k in 1..=steps as usize {
            let down = |beside: f64| low(beside).filter(|low| low - before <= STEEP * step.abs());
            if let Some(low) = down(step * k as f64) {
                before = low;
                continue;
            }
            let (mut free, mut wall) = (step * (k - 1) as f64, step * k as f64);
            for _ in 0..5 {
                let half = (free + wall) / 2.0;
                if down(half).is_some() { free = half } else { wall = half }
            }
            return (free.abs() - NEARER).max(0.0);
        }
        most.abs()
    }

    /// The place of the sheet `beside` place `i` of the middle.
    fn moved(&self, i: usize, beside: f64) -> [f64; 2] {
        let ([x, angle], [along, round]) = (self.middle[i], self.goes(i));
        [x - beside * round * self.radius, angle + beside * along / self.radius.max(1e-6)]
    }

    /// The way so far `beside` each place of the middle, the mill's middle `within` two places
    /// along the bar. The `one` way of a mill as wide as the groove goes a hair aside of it where it
    /// is held up the least.
    pub(super) fn way(&self, beside: &[f64], one: bool, cutter: &Cutter, within: [f64; 2]) -> Way {
        let (mut best, mut least) = self.way_at(beside, 0.0, cutter, within);
        for aside in ASIDE.iter().flat_map(|by| [*by, -by]).filter(|_| one) {
            if least == 0 {
                break;
            }
            let (way, held) = self.way_at(beside, aside, cutter, within);
            if held < least {
                (best, least) = (way, held);
            }
        }
        best
    }

    /// The way so far `beside` the middle and all of it `aside`, and at how many of the middle's
    /// places the mill is held up.
    fn way_at(&self, beside: &[f64], aside: f64, cutter: &Cutter, within: [f64; 2]) -> (Way, usize) {
        let last = self.middle.len() - 1;
        let points: Vec<[f64; 2]> = (0..=last).map(|i| self.moved(i, beside[i] + aside)).collect();
        let (mut along, mut held) = (Vec::new(), 0);
        for w in points.windows(2).filter(|w| w.iter().all(|p| (within[0]..=within[1]).contains(&p[0]))) {
            let places = self.lowest(cutter, [w[0], w[1]]);
            held += usize::from(places.iter().any(|place| self.held(place, cutter)));
            along.extend(places);
        }
        let (mut before, low) = self.past(cutter, points[0], self.goes(0).map(|by| -by), within, along.first());
        let (after, high) = self.past(cutter, points[last], self.goes(last), within, along.last());
        before.reverse();
        before.extend(along);
        before.extend(after);
        before.dedup();
        let mut runs: Vec<Vec<Place>> = Vec::new();
        for run in before.chunk_by(|a, b| self.held(a, cutter) == self.held(b, cutter)) {
            if run.len() > 1 && !self.held(&run[0], cutter) {
                runs.push(run.to_vec());
            }
        }
        (Way { runs, short: [low, high] }, held)
    }

    /// The places past an end of a way, on from it and no lower than at its `last` place, and how
    /// much further along the bar it would go.
    fn past(&self, cutter: &Cutter, end: [f64; 2], goes: [f64; 2], within: [f64; 2], last: Option<&Place>) -> (Vec<Place>, Option<f64>) {
        let least = last.filter(|place| !self.held(place, cutter)).map_or(f64::NEG_INFINITY, |place| place.low);
        let (mut out, mut at, radius) = (Vec::new(), end, cutter.profile.radius);
        let mut limit: Option<f64> = None;
        let most = (2.0 * radius + self.groove.width + 1.0) / goes[0].abs().max(SLOWEST) / APART;
        for _ in 0..most as usize {
            let next = [0, 1].map(|k| at[k] + goes[k] * APART);
            let far = next[0].clamp(within[0], within[1]);
            if limit.is_none() && far != next[0] {
                // The end itself may lie past it: then it is where the mill stopped.
                limit = Some(far);
            }
            let mut places = self.lowest(cutter, [at, next]);
            let held = places.iter().position(|place| self.held(place, cutter));
            places.truncate(held.unwrap_or(places.len()));
            places.iter_mut().for_each(|place| place.low = place.low.max(least));
            if limit.is_none() {
                out.extend(places);
            }
            at = next;
            if held.is_some() || self.outline.furthest(at[0] - radius, at[0] + radius) < self.floor(at[0]) + NARROWER {
                break;
            }
        }
        (out, limit.map(|limit| (at[0] - limit).abs()).filter(|short| *short > APART))
    }

    /// Whether the mill there stands on the land and not in the groove: on the edges beside it
    /// where it is wider.
    fn held(&self, place: &Place, cutter: &Cutter) -> bool {
        let (x, radius, floor) = (place.x, cutter.profile.radius, self.floor(place.x));
        let half = radius.min(self.groove.width / 2.0);
        // Past an end of the part or a step down, the land is what of it is still under the mill.
        let there = Some(self.outline.at(x)).filter(|there| *there > floor).unwrap_or_else(|| self.outline.furthest(x - radius, x + radius));
        let land = self.land(x).min(there.max(floor));
        place.low > floor + OFF && place.low > (land * land - half * half).max(0.0).sqrt() - HELD
    }

    /// How low the tip goes from one place of the sheet straight to another.
    fn lowest(&self, cutter: &Cutter, ends: [[f64; 2]; 2]) -> Vec<Place> {
        let ends = ends.map(|[x, angle]| [x, up(angle)]);
        let found = self.tip.heights_along(cutter, &ends);
        let at = |[x, angle]: [f64; 2], low: f64| Place { x, angle, low: low.max(self.floor(x)) };
        let free = |p: [f64; 2]| at(p, f64::NEG_INFINITY);
        let under = |end: [f64; 2]| found.iter().flat_map(|one| [one[0], one[one.len() - 1]]).any(|[x, angle, _]| [x, angle] == end);
        let mut out: Vec<Place> = Vec::new();
        out.extend((!under(ends[0])).then(|| free(ends[0])));
        out.extend(found.iter().flatten().map(|[x, angle, low]| at([*x, *angle], *low)));
        out.extend((!under(ends[1])).then(|| free(ends[1])));
        out
    }
}

/// How far it is from one place of a way to another at `radius` from the axis, mm.
pub(super) fn far(a: &Place, b: &Place, radius: f64) -> f64 {
    length(b.x - a.x, (b.angle - a.angle) / 360.0 * TAU * radius)
}
