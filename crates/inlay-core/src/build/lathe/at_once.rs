//! How much a pass of the finish takes at once ([`Finish`]): no more than its row's depth, but
//! for a strip at the mill's rim, up to a tenth of its diameter wide along the bar, which may be
//! as high as it stands.
//!
//! - **With its rim over the axis a mill leaves a bulge** beside a wall: at a tenth of its
//!   diameter from it, and next to the axis, one a fifth of the diameter high. The turn onto the
//!   axis takes it, and the rim's own pass meets the roughing's, further out by the allowance.
//! - **What stands** is asked of the bar as every pass so far left it, all under the mill but the
//!   tenth at both sides ([`FlatMill::stands_along`]), with the ridges between its turns that no
//!   pass has gone over since ([`Bar`]).
//! - **Where that is too much** the same way is gone first at heights a depth apart, from the top
//!   down; a short place is gone down to in one spiral. A turn onto the axis is made at each
//!   height. The pass that was planned comes last and is not changed.
//! - **Not held** is every cut with more left for the finish than a row's depth: beside a step of
//!   the part of a tenth of a millimetre or less one took 0.8 mm where its row says 0.3. The build
//!   says so ([`may_take_more`]).
//! - **Nothing added is under the way that was planned**, so it cuts nothing the finish does not,
//!   and what stays at the end is the same.

use super::super::num;
use super::super::turned_path::TurnedPath;
use super::along::{Along, LEAST, ONE};
use super::finish::{joined, Finish};
use super::rough::BEFORE;
use crate::lathe::{FlatMill, Heights, Outline};

/// Over a row's depth by no more than this a cut takes no more than that, mm.
pub(super) const NO_MORE: f64 = 0.05;
/// How wide a strip at the rim may be taken as high as it stands, of the mill's diameter.
pub(super) const STRIP: f64 = 0.1;
/// How often one short place is gone down to before it is gone over at each height.
const SPIRALS: usize = 3;
/// A ridge lower than this is not counted, mm: on a cylinder that is no thin neck a mill leaves
/// none as high.
const COUNTS: f64 = 0.03;
/// It is worked out at places of a slope no further apart in height than this, mm.
const PART: f64 = 0.5;

/// What is said where `allowance` is left for the finish of `finishing`, the mills that make it,
/// each with its row's depth: with more left than that one may take more at once. Of several, the
/// one with the least depth is named: to leave no more than that is enough for all.
pub(in super::super) fn may_take_more<'a>(allowance: f64, finishing: impl Iterator<Item = (&'a str, f64)>) -> Option<String> {
    let (name, depth) = finishing.min_by(|a, b| a.1.total_cmp(&b.1))?;
    let [left, depth_said] = [num(allowance), num(depth)];
    (allowance > depth + 1e-9).then(|| {
        format!("{left} mm is left for the finish, more than the {depth_said} mm \"{name}\" goes down at a time: at a small step of the part it may take more than that at once. Leave {depth_said} mm or less for the finish.")
    })
}

/// The bar as the passes so far left it.
#[derive(Clone)]
pub(in super::super) struct Bar {
    /// As it is reckoned, cut all round at every place a mill came to.
    pub(in super::super) left: Outline,
    /// As high as it may stand on part of the way round: with the ridges between the turns.
    pub(in super::super) high: Outline,
}

impl Bar {
    pub(in super::super) fn of(left: Outline) -> Bar {
        Bar { high: left.clone(), left }
    }

    /// Cut by one pass along `way`, between two places of which the bar turns as often as `turns`
    /// says. It turns once besides at both ends, at the foot of each wall and at the `stops`.
    pub(in super::super) fn gone(&mut self, mill: FlatMill, way: &Heights, stops: &[f64], turns: &dyn Fn([f64; 2], [f64; 2]) -> f64) {
        self.gone_in(mill, way, way, stops, turns);
    }

    /// The same where the pass goes along `way` in more `pieces` than that has, each at its own
    /// speed: what is reckoned hangs on nothing of them, and the ridges do.
    fn gone_in(&mut self, mill: FlatMill, way: &Heights, pieces: &Heights, stops: &[f64], turns: &dyn Fn([f64; 2], [f64; 2]) -> f64) {
        let raised = with_ridges(mill, pieces, turns);
        let even = raised.is_none() && self.high == self.left;
        self.left = mill.left_along(way, &self.left);
        let Some(raised) = raised else {
            self.high = if even { self.left.clone() } else { mill.left_along(way, &self.high) };
            return;
        };
        self.high = mill.left_along(&raised, &self.high);
        let points = way.points();
        let feet = points.windows(2).filter(|w| w[1][0] - w[0][0] < ONE).map(|w| if w[0][1] < w[1][1] { w[0] } else { w[1] });
        let stops = stops.iter().filter_map(|x| Some([*x, way.at(*x)?]));
        for [x, height] in [points[0], points[points.len() - 1]].into_iter().chain(feet).chain(stops) {
            self.high = mill.left_along(&Heights::level(x, x, height), &self.high);
        }
    }
}

/// `way` as high as `mill` would have to go along it to leave, cut all round, what it leaves at
/// the top of its ridges. None where no ridge of it counts.
fn with_ridges(mill: FlatMill, way: &Heights, turns: &dyn Fn([f64; 2], [f64; 2]) -> f64) -> Option<Heights> {
    #[cfg(test)]
    if super::NO_RIDGES.get() {
        return None;
    }
    let mut points = Vec::new();
    let mut any = false;
    for w in way.points().windows(2) {
        let [a, b] = [w[0], w[1]];
        let long = b[0] - a[0];
        // How far along the mill goes a turn, and how much it climbs a mm.
        let (turn, climb) = (if long < ONE { 0.0 } else { long / turns(b, a) }, (b[1] - a[1]) / long);
        // Up a wall it leaves none.
        if turn == 0.0 {
            points.extend([a, b]);
            continue;
        }
        // How high it is changes with the radius, not evenly.
        let parts = ((b[1] - a[1]).abs() / PART).ceil().max(1.0) as u32;
        points.extend((0..=parts).map(|i| {
            let part = f64::from(i) / f64::from(parts);
            let [x, height] = if i == parts { b } else { [a[0] + long * part, a[1] + (b[1] - a[1]) * part] };
            let ridge = ridge(mill, height, climb.abs(), turn);
            any |= ridge > COUNTS;
            [x, if ridge > COUNTS { height + ridge } else { height }]
        }));
    }
    any.then(|| Heights::along(points))
}

/// How much higher than at `height` a mill would have to go to leave, cut all round, the top of
/// the ridge it leaves going `turn` along the bar as that turns once, and climbing by `climb` a mm.
fn ridge(mill: FlatMill, height: f64, climb: f64, turn: f64) -> f64 {
    // The radius it leaves at `at` from where it is `height` high, once it has gone `on` from there.
    let leaves = |at: f64, on: f64| mill.leaves(height + on * climb, at - on).unwrap_or(f64::INFINITY);
    let halved = |[mut low, mut high]: [f64; 2], is_low: &dyn Fn(f64) -> bool| {
        for _ in 0..40 {
            let middle = (low + high) / 2.0;
            *(if is_low(middle) { &mut low } else { &mut high }) = middle;
        }
        [low, high]
    };
    // Where it touches the slope from there: neither a little before nor on does it leave less.
    const NEAR: f64 = 1e-6;
    let [at, _] = halved([0.0, mill.radius - NEAR], &|at| leaves(at, NEAR) >= leaves(at, -NEAR));
    // That place is cut a turn apart, and the most stays where the two cuts leave as much.
    let [_, before] = halved([-turn, 0.0], &|before| leaves(at, before) > leaves(at, before + turn));
    let beside = mill.leaves(0.0, at).unwrap_or(0.0);
    (leaves(at, before + turn).powi(2) - beside * beside).max(0.0).sqrt() - height.max(0.0)
}

impl Finish<'_> {
    /// Where nothing stands under `mill` as a pass along `way` goes down first, with the ridges
    /// that a reckoning of what is `left` does not hold.
    pub(super) fn rests(&self, mill: FlatMill, way: &Heights, left: &Outline) -> f64 {
        let x = way.points().last().map_or(0.0, |last| last[0]);
        mill.lowest_at(left, x) + self.rough.max(self.cutting.stepdown / 4.0) + BEFORE
    }

    /// How high the bar stands under the mill along a pass, with the strip left out.
    ///
    /// Where the pass begins, and down a wall, it goes depth by depth itself, and what it cuts
    /// there is gone for all that comes after. It is not for what comes before: on top of a wall
    /// the mill meets all that stands, and the bar is asked anew from the foot on. A step of a
    /// thousandth in the way is a wall too.
    fn stands(&self, along: &Along, way: &Heights, bar: &Bar) -> Heights {
        let points = way.points();
        let mut end = points.len() - 1;
        let down_to = |[x, height]: [f64; 2], left: &Outline| along.mill.left_along(&Heights::level(x, x, height), left);
        let mut left = if along.past_the_end(points[end][0]) { bar.high.clone() } else { down_to(points[end], &bar.high) };
        // From the end the pass begins at, wall by wall.
        let mut found: Vec<Heights> = Vec::new();
        for i in (0..=end).rev() {
            let foot = i.checked_sub(1).map(|i| points[i]).filter(|foot| points[i][0] - foot[0] < ONE && foot[1] < points[i][1]);
            if i == 0 || foot.is_some() {
                found.push(along.mill.stands_along(&left, points[i][0], points[end][0], 2.0 * STRIP * along.mill.radius));
            }
            if let Some(foot) = foot {
                left = down_to(foot, &left);
                end = i - 1;
            }
        }
        Heights::along(found.iter().rev().flat_map(|one| one.points().iter().copied()).collect())
    }

    /// One pass besides those planned, and what it leaves.
    fn besides(&self, out: &mut TurnedPath, along: &Along, way: &Heights, bar: &mut Bar) {
        let turns = |from, to| self.turns(along.mill, from, to);
        along.pass(out, way, self.rests(along.mill, way, &bar.left), &bar.left, &[], &turns);
        bar.gone(along.mill, way, &[], &turns);
    }

    /// Cuts what a pass along `way` would take too much of at once, down to what it may. The bar
    /// is as this finds it, and then as this leaves it.
    pub(super) fn down_to_depth(&self, out: &mut TurnedPath, along: &Along, way: &Heights, bar: &mut Bar) {
        #[cfg(test)]
        if super::ALL_AT_ONCE.get() {
            return;
        }
        let (points, stepdown) = (way.points(), self.cutting.stepdown);
        let mut went: Vec<f64> = Vec::new();
        loop {
            let high = self.stands(along, way, bar);
            let near = |[from, to]: [f64; 2]| went.iter().filter(|x| **x >= from - self.cutting.stepover && **x <= to + self.cutting.stepover).count();
            let short = high.over(way, stepdown + NO_MORE).into_iter().rev().find(|place| place[1] - place[0] <= self.cutting.stepover && near(*place) < SPIRALS);
            let Some([from, to]) = short else { break };
            // Where the most stands over the way: at a wall its foot, the first of its place.
            let by = |x: f64| high.at(x).unwrap_or(0.0) - way.at(x).unwrap_or(0.0);
            let places = points.iter().map(|p| p[0]).filter(|x| *x > from && *x < to).chain([to]);
            let x = places.fold(from, |most, x| if by(x) > by(most) + NO_MORE { x } else { most });
            self.besides(out, along, &Heights::level(x, x, way.at(x).unwrap_or(0.0)), bar);
            went.push(x);
        }
        self.at_each_depth(out, along, way, bar);
    }

    /// Whether a pass along `way` takes too much at once where it goes on further a turn than a
    /// strip that may be cut as high as it stands.
    pub(super) fn takes_too_much(&self, along: &Along, way: &Heights, bar: &Bar) -> bool {
        let deep = self.stands(along, way, bar).over(way, self.cutting.stepdown + NO_MORE);
        let strip = 2.0 * STRIP * along.mill.radius;
        way.points().windows(2).filter(|w| w[1][0] - w[0][0] > strip * self.turns(along.mill, w[1], w[0])).any(|w| deep.iter().any(|[from, to]| *from < w[1][0] && *to > w[0][0]))
    }

    /// The same at heights a depth apart alone: nothing is cut down to `way` itself.
    pub(super) fn at_each_depth(&self, out: &mut TurnedPath, along: &Along, way: &Heights, bar: &mut Bar) {
        #[cfg(test)]
        if super::ALL_AT_ONCE.get() {
            return;
        }
        let (points, stepdown) = (way.points(), self.cutting.stepdown);
        let mut high = self.stands(along, way, bar);
        let depths = (high.highest(points[0][0], points[points.len() - 1][0]) / stepdown).ceil() as u32;
        for depth in (1..=depths).rev() {
            let over = Heights::along(points.iter().map(|[x, height]| [*x, height + f64::from(depth) * stepdown]).collect());
            let places = joined(high.over(&over, NO_MORE), self.cutting.stepover);
            for [from, to] in places.iter().rev() {
                self.besides(out, along, &over.between(*from, *to), bar);
            }
            if !places.is_empty() {
                high = self.stands(along, way, bar);
            }
        }
    }

    /// At which heights the mill goes onto the axis at each of the `feet` as its rim goes along
    /// `way`, the lowest of each last. The bar is as it is before that, and then as the pass
    /// leaves it, which goes along in `pieces` and turns it once at the `stops` too.
    pub(super) fn slides(&self, rim: &Along, way: &Heights, pieces: &Heights, feet: &[[f64; 2]], stops: &[f64], bar: &mut Bar) -> Vec<Vec<f64>> {
        let stepdown = self.cutting.stepdown;
        let axis = FlatMill { off: 0.0, ..rim.mill };
        let end = way.points()[way.points().len() - 1][0];
        let turns = |from, to| self.turns(rim.mill, from, to);
        let mut found = vec![Vec::new(); feet.len()];
        for (i, [x, height]) in feet.iter().enumerate().rev() {
            // The rim may stand lower beside a slope than the middle.
            let lowest = height.max(way.at(*x).unwrap_or(0.0)).max(LEAST);
            // The bar when the rim has come as far as there.
            let mut then = bar.clone();
            then.gone_in(rim.mill, &way.between(*x, end), &pieces.between(*x, end), stops, &turns);
            let stands = axis.stands_along(&then.high, *x, *x, 2.0 * STRIP * axis.radius).lowest();
            #[cfg(test)]
            let stands = if super::ALL_AT_ONCE.get() { 0.0 } else { stands };
            let more = ((stands - lowest - NO_MORE) / stepdown).ceil().max(1.0) as u32 - 1;
            found[i] = (0..=more).rev().map(|depth| lowest + f64::from(depth) * stepdown).collect();
            bar.gone(axis, &Heights::level(*x, *x, lowest), &[], &turns);
        }
        bar.gone_in(rim.mill, way, pieces, stops, &turns);
        found
    }
}
