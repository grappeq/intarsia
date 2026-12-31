//! A lathe profile finished with one mill: the part's outline itself, over what
//! the roughing left.
//!
//! - **The rim over the axis** goes over the whole outline, as low as it may, so
//!   that nothing is left higher than the tip under the middle of the mill
//!   wherever that then goes onto the axis: with its middle there a mill may never
//!   go lower than with its rim.
//! - **Onto the axis for a turn** ([`Stop::slide`]) goes the mill at the foot of a
//!   wall, where the rim leaves a rise ([`Finish::feet`]).
//! - **Along with its middle over the axis** it goes where the rim cannot hold the
//!   ridge, or only by shorter ways than the middle ([`Finish::for_the_middle`]):
//!   at the tip of a dome.
//! - **No more at once than the row's depth** is taken by any of these passes
//!   ([`at_once`](super::at_once)).
//! - **What is there to take** is asked of what the passes before really left. So a
//!   later mill cuts only the places those before it did not reach.

use std::cell::RefCell;
use std::collections::HashMap;

use super::super::turned_path::TurnedPath;
use super::along::{Along, Stop};
use super::at_once::Bar;
use super::limits::Limits;
use super::rough::{PAST, SKIN};
use crate::geom::length;
use crate::lathe::{left_over, FlatMill, Heights, Outline};
use crate::tools::CuttingSettings;

/// What a mill of the step left standing over the part no later one is sent for,
/// mm. It is as much as is said.
const LEFT: f64 = 0.05;
/// The most a ridge stands on a cylinder, mm, however wide the row's stepover.
const ON_A_CYLINDER: f64 = 0.01;
/// How steep a way counts as a slope, degrees.
const SLOPE: f64 = 0.5;
/// How far from a foot, mm, it is asked whether the way rises there, and by how
/// much it is to.
const BESIDE: f64 = 0.1;
const RISES: f64 = 0.004;
/// How far up a slope from its foot the middle goes over it, mm, and how much a wall
/// rises at the least for its way.
const FOOT: f64 = 0.35;
const STEEP: f64 = 5.0;
/// Stretches nearer than this are gone over as one, mm.
const NEAR: f64 = 0.3;
/// A slope is cut in two until its ends are no further apart in height, mm, where
/// one of them is the rim's and the other the middle's.
const FINE: f64 = 0.1;

/// One mill's finish.
pub(super) struct Finish<'a> {
    /// With its rim over the axis.
    pub(super) mill: FlatMill,
    pub(super) cutting: &'a CuttingSettings,
    pub(super) limits: &'a Limits,
    /// Where its middle may be along the bar.
    pub(super) middles: [f64; 2],
    /// The most the finish leaves standing on a slope.
    pub(super) ridge: f64,
    /// The most the roughing's ridges stand.
    pub(super) rough: f64,
    /// Whether it is the first mill of the step that finishes.
    pub(super) first: bool,
    /// The ways a turn worked out already: each is asked for many times.
    pub(super) advances: Advances,
}

/// By the mill's place, the slope, the radius and the ridge, to the bit.
pub(super) type Advances = RefCell<HashMap<[u64; 4], Option<f64>>>;

/// What one mill is to do: worked out whole before any of it is cut.
pub(super) struct Planned {
    rim: Vec<Heights>,
    feet: Vec<[f64; 2]>,
    middle: Vec<Heights>,
    /// The bar once the rim has gone over it, and once all is done.
    after_the_rim: Outline,
    pub(super) left: Outline,
}

impl Finish<'_> {
    /// How far `mill` may go a turn: [`FlatMill::advance`].
    fn advance(&self, mill: FlatMill, slope: f64, radius: f64, ridge: f64) -> Option<f64> {
        let key = [mill.off, slope, radius, ridge].map(f64::to_bits);
        *self.advances.borrow_mut().entry(key).or_insert_with(|| mill.advance(slope, radius, ridge, self.cutting.stepover))
    }

    fn on_the_axis(&self) -> FlatMill {
        FlatMill { off: 0.0, ..self.mill }
    }

    fn lowest(&self, mill: FlatMill, over: &Outline) -> Heights {
        mill.lowest_along(over, self.middles[0], self.middles[1])
    }

    /// What is `left` where the finish is to take it, and the part elsewhere: what
    /// stands there is not looked for.
    fn to_take(&self, left: &Outline) -> Outline {
        let [from, to] = self.limits.finished;
        left.between(from, to, &self.limits.fine)
    }

    /// What it does with the bar as it is `left`. None where it finds nothing.
    pub(super) fn planned(&self, left: &Outline) -> Option<Planned> {
        let (rim, axis) = (self.mill, self.on_the_axis());
        let [low, on_axis] = [rim, axis].map(|mill| self.lowest(mill, &self.limits.fine));
        let least = if self.first { SKIN } else { LEFT };
        let to_take = self.to_take(left);
        // A later mill goes only where a place is left that would be said.
        let places = if self.first { Vec::new() } else { left_over(&self.limits.fine, &to_take) };
        let counts = |[from, to]: &[f64; 2]| self.first || places.iter().any(|place| from - rim.radius < place.to && to + rim.radius > place.from);
        let of = |mill: FlatMill, low: &Heights| self.lowest(mill, &to_take).over(low, least).into_iter().filter(counts).collect::<Vec<_>>();
        let (stands, over_the_axis) = (of(rim, &low), of(axis, &on_axis));
        let mut middle = common(&self.for_the_middle(&on_axis), &over_the_axis);

        let gone = |mill: FlatMill, ways: &[Heights], left: &Outline| ways.iter().fold(left.clone(), |left, way| mill.left_along(way, &left));
        let ways = |of: &Heights, stretches: &[[f64; 2]]| stretches.iter().map(|[a, b]| of.between(*a, *b)).collect::<Vec<_>>();
        let own = self.widened(&stands, &low);
        let mut then = gone(rim, &ways(&low, &own), left);

        // Of what it went over, and of what those before it left by as much as counts.
        let mine = joined([own.clone(), over_the_axis].concat(), 0.0);
        let still = |left: &Outline, by: f64| -> Vec<[f64; 2]> {
            let over = self.lowest(axis, &self.to_take(left)).over(&on_axis, by);
            over.into_iter().filter(|a| mine.iter().any(|b| a[0] <= b[1] && b[0] <= a[1])).collect()
        };
        let mut feet: Vec<[f64; 2]> = still(&then, SKIN).iter().flat_map(|stretch| self.feet(&on_axis, *stretch)).collect();
        // Up a slope from its foot the middle goes on: the rim comes to the foot in less
        // than a turn, and leaves a strip on the slope that is not in `then`.
        middle.extend(feet.iter().flat_map(|foot| self.up_the_slopes(&on_axis, *foot)));
        feet.retain(|[x, _]| !middle.iter().any(|[a, b]| (*a..=*b).contains(x)));
        for [x, height] in &feet {
            then = axis.left_along(&Heights::level(*x, *x, *height), &then);
        }
        middle.extend(still(&then, self.ridge.max(1.2 * SKIN)));
        let middle = joined(middle, NEAR);

        // The rim goes first wherever the middle is to go.
        let all = [own, feet.iter().map(|[x, _]| [*x, *x]).collect(), middle.clone()].concat();
        let rim_ways = ways(&low, &joined(all, 0.0));
        let middle = ways(&on_axis, &middle);
        if rim_ways.is_empty() {
            return None;
        }
        let after_the_rim = gone(rim, &rim_ways, left);
        let slid: Vec<Heights> = feet.iter().map(|[x, height]| Heights::level(*x, *x, *height)).collect();
        let left = gone(axis, &middle, &gone(axis, &slid, &after_the_rim));
        Some(Planned { rim: rim_ways, feet, middle, after_the_rim, left })
    }

    /// Cuts what was `planned` from the `bar`, and gives how that then is.
    pub(super) fn cut(&self, out: &mut TurnedPath, planned: &Planned, bar: Bar) -> Bar {
        let rim = Along { mill: self.mill, cutting: self.cutting, long: self.limits.long, past: 0.0 };
        let axis = Along { mill: self.on_the_axis(), ..rim };
        let left = &bar.left;
        // The bar as each pass leaves it.
        let mut now = bar.clone();
        for way in planned.rim.iter().rev() {
            let points = way.points();
            let within = |x: f64| x >= points[0][0] && x <= points[points.len() - 1][0];
            self.down_to_depth(out, &rim, way, &mut now);
            let feet: Vec<[f64; 2]> = planned.feet.iter().filter(|[x, _]| within(*x)).copied().collect();
            // Once round where the middle is to begin, so that it finds nothing there.
            let begins: Vec<f64> = planned.middle.iter().filter_map(|way| way.points().last()).map(|at| at[0]).filter(|x| within(*x)).collect();
            let turned: Vec<f64> = feet.iter().map(|[x, _]| *x).chain(begins.iter().copied()).collect();
            let pieces = self.fine_enough(way);
            let heights = self.slides(&rim, way, &pieces, &feet, &turned, &mut now);
            let slides = feet.iter().zip(&heights).map(|([x, _], heights)| Stop { x: *x, slide: Some((heights, &planned.after_the_rim)) });
            let stops: Vec<Stop> = slides.chain(begins.iter().map(|x| Stop { x: *x, slide: None })).collect();
            rim.pass(out, &pieces, self.rests(rim.mill, way, left), left, &stops, &|from, to| self.turns(self.mill, from, to));
        }
        out.onto_the_axis(true);
        for way in planned.middle.iter().rev() {
            self.down_to_depth(out, &axis, way, &mut now);
            let turns = |from, to| self.turns(axis.mill, from, to);
            axis.pass(out, way, self.rests(axis.mill, way, &planned.after_the_rim), &planned.after_the_rim, &[], &turns);
            now.gone(axis.mill, way, &[], &turns);
        }
        out.onto_the_axis(false);
        Bar { left: planned.left.clone(), ..now }
    }

    /// The stretches longer by [`PAST`] at both ends, but not up a wall.
    fn widened(&self, stretches: &[[f64; 2]], low: &Heights) -> Vec<[f64; 2]> {
        let by = |x: f64, way: f64| {
            let to = (x + way * PAST).clamp(self.middles[0], self.middles[1]);
            if low.highest(x.min(to), x.max(to)) > low.at(x).unwrap_or(0.0) + LEFT { x } else { to }
        };
        joined(stretches.iter().map(|[a, b]| [by(*a, -1.0), by(*b, 1.0)]).collect(), 0.0)
    }

    /// Where in a stretch the way comes to the foot of a wall or of a slope: the
    /// lowest near it, with a rise beside it. Beside where its way ends the bar
    /// stands. The mill's edge then meets what rises.
    fn feet(&self, way: &Heights, [from, to]: [f64; 2]) -> Vec<[f64; 2]> {
        let mut places: Vec<f64> = way.points().iter().map(|p| p[0]).filter(|x| (from..=to).contains(x)).chain([from, to]).collect();
        places.sort_by(f64::total_cmp);
        places.dedup();
        let foot = |x: f64| {
            let height = way.at(x)?;
            let by = [x - BESIDE, x + BESIDE].map(|x| way.at(x).unwrap_or(f64::INFINITY) - height);
            let rises = by.map(|by| by > RISES);
            (by[0].min(by[1]) > -RISES && rises != [false; 2]).then_some(([x, height], rises))
        };
        // Places so near one another are one foot where the same side rises: the one
        // nearest to it, and between two slopes the lowest. Between two walls that
        // stand a little further apart than the mill is wide each has its own.
        let mut found: Vec<([f64; 2], [bool; 2])> = Vec::new();
        for (at, rises) in places.into_iter().filter_map(foot) {
            match found.last_mut() {
                Some((last, sides)) if at[0] - last[0] < BESIDE && *sides == rises && (rises != [true; 2] || at[1] != last[1]) => {
                    let nearer = if rises == [true; 2] { at[1] < last[1] } else { rises[1] };
                    if nearer {
                        *last = at;
                    }
                }
                _ => found.push((at, rises)),
            }
        }
        found.into_iter().map(|(at, _)| at).collect()
    }

    /// The first of each slope that rises beside a foot, no wall, along `way`.
    fn up_the_slopes(&self, way: &Heights, [x, height]: [f64; 2]) -> Vec<[f64; 2]> {
        let to = [x - FOOT, x + FOOT].map(|to| to.clamp(self.middles[0], self.middles[1]));
        let slopes = to.into_iter().filter(|to| {
            let rise = way.at(x + (to - x).signum() * BESIDE).map_or(0.0, |high| high - height);
            (to - x).abs() > BESIDE && rise > BESIDE * SLOPE.to_radians() && rise < BESIDE * STEEP
        });
        slopes.map(|to| [x.min(to), x.max(to)]).collect()
    }

    /// Where along `way`, that of the middle over the axis, the slope is one that
    /// the rim does not finish.
    fn for_the_middle(&self, way: &Heights) -> Vec<[f64; 2]> {
        let mut found = Vec::new();
        for w in way.points().windows(2) {
            let mut open = vec![[w[0], w[1]]];
            while let Some([a, b]) = open.pop() {
                let slope = (b[1] - a[1]).abs().atan2(b[0] - a[0]).to_degrees();
                if b[0] - a[0] <= 0.0 || slope < SLOPE {
                    continue;
                }
                // A little more than is left to it by the rim.
                let is = [a, b].map(|at| self.is_the_middles((slope + 3.0).min(89.0), (at[1] * 0.98 - 0.05).max(0.0)));
                if is[0] == is[1] || (b[1] - a[1]).abs() < FINE {
                    if is[0] || is[1] {
                        found.push([a[0], b[0]]);
                    }
                    continue;
                }
                let half = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
                open.extend([[half, b], [a, half]]);
            }
        }
        let mut found = joined(found, NEAR);
        // A stretch as low as a ridge is none.
        found.retain(|[a, b]| way.highest(*a, *b) - way.between(*a, *b).lowest() > self.ridge / 2.0);
        found
    }

    /// Whether the rim leaves the ridge standing on a slope however short its way
    /// a turn, or needs a shorter one than the middle.
    fn is_the_middles(&self, slope: f64, radius: f64) -> bool {
        let way = |mill: FlatMill| self.advance(mill, slope, radius, self.ridge);
        match (way(self.mill), way(self.on_the_axis())) {
            (None, _) => true,
            (Some(rim), Some(middle)) => rim < 0.9 * middle,
            (Some(_), None) => false,
        }
    }

    /// The rim's way with a slope that is partly the middle's cut in two there, so
    /// that each part goes at its own speed.
    fn fine_enough(&self, way: &Heights) -> Heights {
        let mut points: Vec<[f64; 2]> = Vec::new();
        for w in way.points().windows(2) {
            let mut open = vec![[w[0], w[1]]];
            while let Some([a, b]) = open.pop() {
                let slope = (b[1] - a[1]).abs().atan2(b[0] - a[0]).to_degrees();
                let split = b[0] > a[0] && slope >= SLOPE && (b[1] - a[1]).abs() >= FINE && self.left_to_the_middle(slope, a) != self.left_to_the_middle(slope, b);
                if split {
                    let half = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
                    open.extend([[half, b], [a, half]]);
                } else {
                    points.push(a);
                }
            }
        }
        points.extend(way.points().last());
        Heights::along(points)
    }

    /// Whether what the rim touches from a place of its way is finished by the
    /// middle after it.
    fn left_to_the_middle(&self, slope: f64, [x, height]: [f64; 2]) -> bool {
        const ACROSS: i32 = 48;
        let fine = &self.limits.fine;
        let across = (-ACROSS..=ACROSS).map(|i| self.mill.radius * f64::from(i) / f64::from(ACROSS));
        let near = across.filter_map(|along| Some((self.mill.leaves(height, along)? - fine.at(x + along), fine.at(x + along))));
        let touched = near.reduce(|least, one| if one.0 < least.0 { one } else { least }).map_or(height, |(_, radius)| radius);
        self.is_the_middles((slope - 3.0).max(0.0), touched * 1.02 + 0.05)
    }

    /// How many times the bar turns as `mill` goes from one place of its way to
    /// another.
    pub(super) fn turns(&self, mill: FlatMill, from: [f64; 2], to: [f64; 2]) -> f64 {
        let (along, up) = ((from[0] - to[0]).abs(), to[1] - from[1]);
        let slope = up.abs().atan2(along).to_degrees();
        let stepover = self.cutting.stepover;
        let shortest = |mill: FlatMill, ridge: f64| {
            let ways = [from[1], to[1]].map(|radius| self.advance(mill, slope, radius, ridge));
            ways[0].zip(ways[1]).map(|(a, b)| a.min(b))
        };
        let way = if slope < SLOPE {
            shortest(mill, self.ridge.min(ON_A_CYLINDER)).unwrap_or(mill.radius / 4.0)
        } else if mill.off == 0.0 {
            shortest(mill, self.ridge).unwrap_or(self.ridge)
        } else if self.left_to_the_middle(slope, from) && self.left_to_the_middle(slope, to) {
            shortest(mill, self.rough).unwrap_or(mill.radius / 4.0)
        } else {
            // Where neither is better by much the middle comes after it too.
            let own = shortest(mill, self.ridge).unwrap_or(0.0);
            own.max(shortest(self.on_the_axis(), self.ridge).unwrap_or(0.0))
        };
        let turns = length(along, up) / way.min(stepover).max(1e-3);
        turns.max(-up / self.cutting.stepdown)
    }
}

/// `stretches` in order along the bar, those nearer than `near` as one.
pub(super) fn joined(mut stretches: Vec<[f64; 2]>, near: f64) -> Vec<[f64; 2]> {
    stretches.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let mut found: Vec<[f64; 2]> = Vec::new();
    for [from, to] in stretches {
        match found.last_mut() {
            Some(last) if from <= last[1] + near => last[1] = last[1].max(to),
            _ => found.push([from, to]),
        }
    }
    found
}

/// What two lists of stretches have in common.
fn common(a: &[[f64; 2]], b: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let both = a.iter().flat_map(|a| b.iter().map(|b| [a[0].max(b[0]), a[1].min(b[1])]));
    both.filter(|[from, to]| to > from).collect()
}
