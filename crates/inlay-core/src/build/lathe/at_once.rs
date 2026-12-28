//! How much a pass of the finish takes at once ([`Finish`]): no more than its row's depth, but
//! for a strip at the mill's rim, up to a tenth of its diameter wide along the bar, which may be
//! as high as it stands.
//!
//! - **With its rim over the axis a mill leaves a bulge** beside a wall: at a tenth of its
//!   diameter from it, and next to the axis, one a fifth of the diameter high. The turn onto the
//!   axis takes it, and the rim's own pass meets the roughing's, further out by the allowance.
//! - **What stands** is asked of the bar as every pass so far left it, all under the mill but the
//!   tenth at both sides ([`FlatMill::stands_along`]).
//! - **Where that is too much** the same way is gone first at heights a depth apart, from the top
//!   down; a short place is gone down to in one spiral. A turn onto the axis is made at each
//!   height. The pass that was planned comes last and is not changed.
//! - **Not counted** are the ridges the roughing leaves on a slope: where one still stands, a
//!   cut takes more by up to that, half of what is left for the finish at the most.
//! - **Nothing added is under the way that was planned**, so it cuts nothing the finish does not,
//!   and what stays at the end is the same.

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
    fn stands(&self, along: &Along, way: &Heights, left: &Outline) -> Heights {
        let points = way.points();
        let mut end = points.len() - 1;
        let down_to = |[x, height]: [f64; 2], left: &Outline| along.mill.left_along(&Heights::level(x, x, height), left);
        let mut left = if along.past_the_end(points[end][0]) { left.clone() } else { down_to(points[end], left) };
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
    fn besides(&self, out: &mut TurnedPath, along: &Along, way: &Heights, left: &mut Outline) {
        along.pass(out, way, self.rests(along.mill, way, left), left, &[], &|from, to| self.turns(along.mill, from, to));
        *left = along.mill.left_along(way, left);
    }

    /// Cuts what a pass along `way` would take too much of at once, down to what it may. The bar
    /// is as it is `left`, and then as this leaves it.
    pub(super) fn down_to_depth(&self, out: &mut TurnedPath, along: &Along, way: &Heights, left: &mut Outline) {
        #[cfg(test)]
        if super::ALL_AT_ONCE.get() {
            return;
        }
        let (points, stepdown) = (way.points(), self.cutting.stepdown);
        let mut went: Vec<f64> = Vec::new();
        loop {
            let high = self.stands(along, way, left);
            let near = |[from, to]: [f64; 2]| went.iter().filter(|x| **x >= from - self.cutting.stepover && **x <= to + self.cutting.stepover).count();
            let short = high.over(way, stepdown + NO_MORE).into_iter().rev().find(|place| place[1] - place[0] <= self.cutting.stepover && near(*place) < SPIRALS);
            let Some([from, to]) = short else { break };
            // Where the most stands over the way: at a wall its foot, the first of its place.
            let by = |x: f64| high.at(x).unwrap_or(0.0) - way.at(x).unwrap_or(0.0);
            let places = points.iter().map(|p| p[0]).filter(|x| *x > from && *x < to).chain([to]);
            let x = places.fold(from, |most, x| if by(x) > by(most) + NO_MORE { x } else { most });
            self.besides(out, along, &Heights::level(x, x, way.at(x).unwrap_or(0.0)), left);
            went.push(x);
        }
        self.at_each_depth(out, along, way, left);
    }

    /// Whether a pass along `way` takes too much at once where it goes on further a turn than a
    /// strip that may be cut as high as it stands.
    pub(super) fn takes_too_much(&self, along: &Along, way: &Heights, left: &Outline) -> bool {
        let deep = self.stands(along, way, left).over(way, self.cutting.stepdown + NO_MORE);
        let strip = 2.0 * STRIP * along.mill.radius;
        way.points().windows(2).filter(|w| w[1][0] - w[0][0] > strip * self.turns(along.mill, w[1], w[0])).any(|w| deep.iter().any(|[from, to]| *from < w[1][0] && *to > w[0][0]))
    }

    /// The same at heights a depth apart alone: nothing is cut down to `way` itself.
    pub(super) fn at_each_depth(&self, out: &mut TurnedPath, along: &Along, way: &Heights, left: &mut Outline) {
        #[cfg(test)]
        if super::ALL_AT_ONCE.get() {
            return;
        }
        let (points, stepdown) = (way.points(), self.cutting.stepdown);
        let mut high = self.stands(along, way, left);
        let depths = (high.highest(points[0][0], points[points.len() - 1][0]) / stepdown).ceil() as u32;
        for depth in (1..=depths).rev() {
            let over = Heights::along(points.iter().map(|[x, height]| [*x, height + f64::from(depth) * stepdown]).collect());
            let places = joined(high.over(&over, NO_MORE), self.cutting.stepover);
            for [from, to] in places.iter().rev() {
                self.besides(out, along, &over.between(*from, *to), left);
            }
            if !places.is_empty() {
                high = self.stands(along, way, left);
            }
        }
    }

    /// At which heights the mill goes onto the axis at each of the `feet` as its rim goes along
    /// `way`, the lowest of each last. The bar is as it is `left` before that, and then as the
    /// pass leaves it.
    pub(super) fn slides(&self, rim: &Along, way: &Heights, feet: &[[f64; 2]], left: &mut Outline) -> Vec<Vec<f64>> {
        let stepdown = self.cutting.stepdown;
        let axis = FlatMill { off: 0.0, ..rim.mill };
        let end = way.points()[way.points().len() - 1][0];
        let mut found = vec![Vec::new(); feet.len()];
        for (i, [x, height]) in feet.iter().enumerate().rev() {
            // The rim may stand lower beside a slope than the middle.
            let lowest = height.max(way.at(*x).unwrap_or(0.0)).max(LEAST);
            // The bar when the rim has come as far as there.
            let then = rim.mill.left_along(&way.between(*x, end), left);
            let stands = axis.stands_along(&then, *x, *x, 2.0 * STRIP * axis.radius).lowest();
            #[cfg(test)]
            let stands = if super::ALL_AT_ONCE.get() { 0.0 } else { stands };
            let more = ((stands - lowest - NO_MORE) / stepdown).ceil().max(1.0) as u32 - 1;
            found[i] = (0..=more).rev().map(|depth| lowest + f64::from(depth) * stepdown).collect();
            *left = axis.left_along(&Heights::level(*x, *x, lowest), left);
        }
        *left = rim.mill.left_along(way, left);
        found
    }
}
