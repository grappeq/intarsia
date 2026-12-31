//! From where to where along the bar a thread goes, and what holds the V up.
//!
//! - **Beside the stretch** that is the part's outline as a round body, which is never inside the
//!   part, under all of the cutter and its shank. In the stretch it is the peg, which does not hold
//!   up its own thread.
//! - **The stretch goes on** where the outline only falls from its end to the thread's root or
//!   lower ([`runs_on`]): through a chamfer into the air, or into a relief groove. There the V's middle goes
//!   on by half the groove's width, so that the last of it is cut from both its sides.
//! - **Of a thread drawn on the part** the part itself holds the V up besides, each pass on its own
//!   line ([`Along::on_the_part`]): so what is drawn shallower than the root stays so.

use std::f64::consts::TAU;

use super::super::grooves::passes::Place;
use super::super::turning_tasks::SAME_PLACE;
use super::across::{Across, Pass};
use super::numbers::Numbers;
use crate::lathe::faces::{Cutter, Tip};
use crate::lathe::Outline;

/// How far apart the places of a way are at the most: along the way, and along the bar, mm.
const APART: [f64; 2] = [0.5, 0.05];
/// An outline that falls by less than this over so much of the bar is a peg of its own, and no
/// chamfer, mm.
const FALLS: f64 = 0.02;
const LEVEL: f64 = 0.35;
/// The longest an outline may take to fall to the root, in pitches: a longer one is a cone.
const LONGEST: f64 = 3.0;
/// So far over the peg's skin a V still goes, mm: the bar may stand so much over it.
pub(super) const OVER: f64 = 0.05;
/// A V no more than this over where it is to be is down, mm.
pub(super) const DOWN: f64 = 0.005;
/// Where a drawn part holds the V up by less than this the numbers count, mm: that much is how its
/// triangles lie. The check of the cut bar finds what goes deeper into a part than that.
const ROUGH: f64 = 0.05;
/// A pass that the part holds up over more than this of a pass's own height for the most part, as in
/// the corner of a root that is drawn round, goes higher up its flank by steps of `HIGHER`, and by
/// so much of the pitch at the most, mm. So half as much again is left for how the triangles lie.
const CORNER: f64 = 0.035;
const HIGHER: f64 = 0.01;
const HIGHEST: f64 = 0.1;
/// At about how many places that is asked.
const ASKED: usize = 200;

/// Where on from `end` of a peg, `way` along the bar, its outline is no further out than `root`,
/// falling all the way there. None where it does not.
fn runs_on(outline: &Outline, end: f64, way: f64, [root, skin]: [f64; 2], pitch: f64) -> Option<f64> {
    let mut points: Vec<[f64; 2]> = outline.points().to_vec();
    if way < 0.0 {
        points.reverse();
    }
    let on = |x: f64| (x - end) * way;
    let (mut last, mut fell) = ([end, skin], [end, skin]);
    for p in points.into_iter().filter(|p| on(p[0]) >= -SAME_PLACE) {
        if p[1] > last[1] + FALLS {
            return None;
        }
        // Where on the piece it is so far out.
        let at = |out: f64| last[0] + (p[0] - last[0]) * ((last[1] - out) / (last[1] - p[1])).clamp(0.0, 1.0);
        let next = if p[1] <= fell[1] - FALLS { at(fell[1] - FALLS) } else { p[0] };
        if (next - fell[0]) * way > LEVEL {
            return None;
        }
        if p[1] <= root {
            let there = at(root);
            return (on(there) <= LONGEST * pitch).then_some(there);
        }
        if p[1] <= fell[1] - FALLS {
            fell = p;
        }
        last = p;
    }
    (on(last[0]) <= LONGEST * pitch).then_some(last[0])
}

/// The stretch of a thread, and what stands beside it.
pub(super) struct Along<'a> {
    pub(super) cutter: &'a Cutter,
    outline: &'a Outline,
    /// What of the outline holds up the V: straight pieces of it, in order.
    beside: Vec<[[f64; 2]; 2]>,
    /// As asked for.
    asked: [f64; 2],
    /// Where at each end the outline is down at the root, where the stretch goes on there.
    pub(super) on: [Option<f64>; 2],
    /// Between where the V's middle is wanted.
    span: [f64; 2],
    /// How far out the peg reaches.
    skin: f64,
    /// Half the groove's width at the peg's skin.
    pub(super) half: f64,
    /// The part, where the thread is drawn on it, and how much nearer the axis than that it is cut.
    drawn: Option<(&'a Tip, f64)>,
}

impl<'a> Along<'a> {
    /// Of the stretch `asked`, the root and the peg's skin so far from the axis, the groove `half`
    /// as wide to each side at the skin.
    pub(super) fn of(outline: &'a Outline, cutter: &'a Cutter, asked: [f64; 2], out: [f64; 2], pitch: f64, half: f64) -> Along<'a> {
        let on = [(asked[0], -1.0), (asked[1], 1.0)].map(|(end, way)| runs_on(outline, end, way, out, pitch));
        let [low, high] = [on[0].map_or(asked[0] + SAME_PLACE, |x| x - SAME_PLACE), on[1].map_or(asked[1] - SAME_PLACE, |x| x + SAME_PLACE)];
        let mut beside = Vec::new();
        for [a, b] in outline.points().windows(2).map(|w| [w[0], w[1]]) {
            let at = |x: f64| if b[0] > a[0] { [x, a[1] + (b[1] - a[1]) * ((x - a[0]) / (b[0] - a[0])).clamp(0.0, 1.0)] } else { b };
            if a[1].max(b[1]) > out[1] + FALLS || b[0] <= low || a[0] >= high {
                // Nothing further out than the peg is of the peg.
                beside.push([a, b]);
                continue;
            }
            beside.extend((a[0] < low).then(|| [a, at(low)]));
            beside.extend((b[0] > high).then(|| [at(high), b]));
        }
        let span = [on[0].map_or(asked[0], |x| x - half), on[1].map_or(asked[1], |x| x + half)];
        Along { cutter, outline, beside, asked, on, span, skin: out[1], half, drawn: None }
    }

    /// The same of a thread that is drawn on the `part`, cut so much `nearer` the axis. The V's middle
    /// goes past both its ends, as far as the part lets it.
    pub(super) fn drawn_on(self, part: &'a Tip, nearer: f64) -> Along<'a> {
        let ends = [0, 1].map(|k| self.on[k].unwrap_or(self.asked[k]));
        Along { drawn: Some((part, nearer)), span: [ends[0] - self.half, ends[1] + self.half], ..self }
    }

    /// The least height of the tip by the part a thread is drawn on, from one place of a pass to
    /// another. None where nothing of the part is under the V.
    fn by_the_part(&self, (part, nearer): (&Tip, f64), aside: f64, turns: &Turns, ends: [f64; 2]) -> Option<f64> {
        let places = part.heights_along(self.cutter, &ends.map(|x| [x, turns.up(x - aside)]));
        places.iter().flatten().map(|place| place[2]).reduce(f64::max).map(|most| most - nearer)
    }

    /// The same as a pass so `low` goes by it: no lower than it lets the V by more than its triangles
    /// may lie wrong by.
    fn on_the_part(&self, Pass { aside, low }: Pass, turns: &Turns, ends: [f64; 2]) -> f64 {
        let held = self.drawn.and_then(|drawn| self.by_the_part(drawn, aside, turns, ends));
        held.filter(|held| *held > low + ROUGH).unwrap_or(f64::NEG_INFINITY)
    }

    /// The places of a pass from `from` to `to`, evenly apart.
    fn places(&self, [from, to]: [f64; 2], low: f64, turns: &Turns) -> Vec<f64> {
        let step = (APART[0] / (TAU * low / turns.lead).hypot(1.0)).min(APART[1]);
        let count = ((to - from) / step).ceil().max(2.0) as usize;
        (0..=count).map(|i| from + (to - from) * i as f64 / count as f64).collect()
    }

    /// A pass beside the middle of a drawn groove as it is to go: see [`CORNER`]. The V goes against
    /// the flank where that begins, and what is drawn round between that and the root stays.
    pub(super) fn out_of_the_corner(&self, pass: Pass, across: &Across, turns: &Turns) -> Pass {
        let Some(drawn) = self.drawn.filter(|_| pass.aside != 0.0) else { return pass };
        let places = self.places([self.asked[0] + self.half, self.asked[1] - self.half], pass.low, turns);
        let least = across.aside(pass.low);
        let every = (places.len() / ASKED).max(1);
        for k in 0..=(HIGHEST * across.numbers.pitch / HIGHER) as usize {
            let low = pass.low + HIGHER * k as f64;
            let one = Pass { aside: pass.aside + pass.aside.signum() * (across.aside(low) - least), low };
            let mut held: Vec<f64> = places.windows(2).step_by(every).filter_map(|w| self.by_the_part(drawn, one.aside, turns, [w[0], w[1]])).collect();
            held.sort_by(f64::total_cmp);
            if held.get(held.len() / 2).is_none_or(|most| *most <= low + CORNER) {
                return one;
            }
        }
        pass
    }

    /// The least height of the tip that keeps the cutter out of what is beside the stretch, with
    /// its middle anywhere between two places. Nothing there: without end below.
    fn held(&self, [from, to]: [f64; 2]) -> f64 {
        let Cutter { profile, shank } = self.cutter;
        let mut most = f64::NEG_INFINITY;
        // A piece is straight and an underside nowhere hollow: the most is at an end of the piece or
        // under a corner of the underside.
        let corners = [from - profile.radius, from - profile.tip_radius, from, to, to + profile.tip_radius, to + profile.radius];
        for [a, b] in self.beside.iter().filter(|[a, b]| a[0] <= corners[5] && b[0] >= corners[0]) {
            for x in corners.iter().map(|x| x.clamp(a[0], b[0])).chain([a[0], b[0]]) {
                let off = (from - x).max(x - to).max(0.0);
                let out = if b[0] > a[0] { a[1] + (b[1] - a[1]) * (x - a[0]) / (b[0] - a[0]) } else { a[1].max(b[1]) };
                most = most.max(profile.height(off).map_or(f64::NEG_INFINITY, |rises| out - rises));
            }
        }
        // The shank is over the peg too, and is to clear all of it.
        let shank = shank.map_or(f64::NEG_INFINITY, |shank| self.outline.furthest(from - shank.diameter / 2.0, to + shank.diameter / 2.0) - shank.from);
        most.max(shank)
    }

    /// The way of one pass along one groove: from the stretch's low end to its high one, as far as
    /// the V is not held over the peg. `turns` says how the groove lies.
    pub(super) fn way(&self, pass: Pass, turns: &Turns) -> Vec<Place> {
        let places = self.places(self.span, pass.low, turns);
        let (at, count) = (|i: usize| places[i], places.len() - 1);
        let held: Vec<f64> = places.windows(2).map(|w| [w[0], w[1]]).map(|ends| self.held(ends).max(self.on_the_part(pass, turns, ends))).collect();
        let place = |i: usize| {
            let low = held[i.saturating_sub(1)..(i + 1).min(count)].iter().copied().fold(pass.low, f64::max);
            Place { x: at(i), angle: turns.up(at(i) - pass.aside), low }
        };
        let all: Vec<Place> = (0..=count).map(place).collect();
        let goes = |place: &&Place| place.low <= self.skin + OVER;
        // From where it is the lowest out to both sides.
        let deepest = (0..all.len()).min_by(|a, b| all[*a].low.total_cmp(&all[*b].low).then(a.abs_diff(count / 2).cmp(&b.abs_diff(count / 2)))).unwrap_or(0);
        let (before, after) = (all[..deepest].iter().rev().take_while(goes).count(), all[deepest..].iter().take_while(goes).count());
        all[deepest - before..deepest + after].to_vec()
    }

    /// The first place of a way and the last at which its tip, that is to go so `low`, is down.
    pub(super) fn down(&self, way: &[Place], low: f64) -> Option<[f64; 2]> {
        let down = |place: &&Place| place.low <= low + DOWN;
        Some([way.iter().find(down)?.x, way.iter().rev().find(down)?.x])
    }

    /// From where to where the thread is whole, of a way on the groove's middle whose tip is to go
    /// so `low`: where the V is down half a groove's width to both sides. None where it is nowhere.
    pub(super) fn whole(&self, way: &[Place], low: f64) -> Option<[f64; 2]> {
        let [first, last] = self.down(way, low)?;
        let whole = [(first + self.half).max(self.asked[0]), (last - self.half).min(self.asked[1])];
        (whole[1] > whole[0]).then_some(whole)
    }
}

/// How a groove lies along the bar.
#[derive(Debug, Clone, Copy)]
pub(super) struct Turns {
    /// From one turn to its next, mm.
    pub(super) lead: f64,
    /// 1 for a right hand, -1 for a left one.
    pub(super) hand: f64,
    /// Where along the bar its middle is at the back of the bar as that first lies.
    pub(super) at: f64,
}

impl Turns {
    /// One of the grooves of a thread, counted from 0.
    pub(super) fn of(numbers: &Numbers, start: u32) -> Turns {
        let (lead, hand) = (numbers.lead(), numbers.hand);
        Turns { lead, hand, at: numbers.at - hand * lead * f64::from(start) / f64::from(numbers.starts) }
    }

    /// The bar's angle, in degrees, that has the groove's middle up at `x`.
    ///
    /// A right hand goes round the way it goes on: with X along the bar, Y to the back and Z up, a
    /// place further along by a quarter of the lead is a quarter of a turn on from the back to the top.
    fn up(&self, x: f64) -> f64 {
        90.0 - self.hand * (x - self.at) / self.lead * 360.0
    }
}
