//! A lathe profile roughed with one mill: depth by depth from the bar inwards,
//! and once along the outline as it is left for the finish.
//!
//! - **How low the tip may go** at each place is one function, asked once for
//!   the skin: [`FlatMill::lowest_along`]. No move is planned under it.
//! - **What stands** is asked the same way of the bar as those before left it:
//!   where the tip would come to rest on it. A stretch is cut where that is over
//!   the depth, so a second mill cuts only what the first left.
//! - **At each depth** the mill goes down at the end nearest the bar's free end,
//!   over a turn or more, or past the bar's end with nothing under it; one turn
//!   there; along towards the chuck; one turn; up.
//! - **No pass takes more than the row's depth**: the depths are counted from the
//!   highest that stands where there is something to take, and a place left out of
//!   one stands lower than that already.

use super::super::turned_path::{thousandth_up, TurnedPath};
use super::limits::Limits;
use crate::lathe::{FlatMill, Heights, Outline};
use crate::tools::CuttingSettings;

/// What stands less than this over where the tip may go is left, mm. More than
/// the outline and the heights are rounded by.
const SKIN: f64 = 0.01;
/// How far past where something stands a pass goes, mm.
const PAST: f64 = 0.5;
/// How far over what stands the bar begins to turn as the mill goes down, mm,
/// besides the ridges.
const BEFORE: f64 = 0.05;
/// A stretch shorter than this is one place.
const ONE: f64 = 1e-6;

/// One mill's roughing.
pub(super) struct Rough<'a> {
    pub(super) mill: FlatMill,
    pub(super) cutting: &'a CuttingSettings,
    pub(super) limits: &'a Limits,
    /// Where its middle may be along the bar.
    pub(super) middles: [f64; 2],
    /// The most a ridge between two turns stands on what is left for the finish.
    pub(super) ridge: f64,
}

impl Rough<'_> {
    /// How low the tip may go.
    pub(super) fn lowest(&self) -> Heights {
        self.mill.lowest_along(&self.limits.skin, self.middles[0], self.middles[1])
    }

    /// Whether anything stands for it to cut of what is `left`.
    pub(super) fn finds_any(&self, left: &Outline) -> bool {
        !self.stands(left).over(&self.lowest(), SKIN).is_empty()
    }

    /// Where the tip would come to rest on what is left.
    fn stands(&self, left: &Outline) -> Heights {
        self.mill.lowest_along(left, self.middles[0], self.middles[1])
    }

    /// Cuts down to the skin what is `left` of the bar. Gives what then is.
    pub(super) fn cut(&self, out: &mut TurnedPath, mut left: Outline) -> Outline {
        let lowest = self.lowest();
        let mut stands = self.stands(&left);
        let top = stands.over(&lowest, SKIN).iter().map(|[a, b]| stands.highest(*a, *b)).fold(0.0, f64::max);
        for depth in 1.. {
            let height = thousandth_up(top - f64::from(depth) * self.cutting.stepdown);
            if height <= lowest.lowest() + SKIN {
                break;
            }
            let passes = self.at_a_depth(&lowest, &stands, height);
            let before = left.clone();
            for &[from, to] in passes.iter().rev() {
                let way = Heights::level(from, to, height);
                self.pass(out, &way, &stands, &before, self.cutting.stepdown / 4.0);
                left = self.mill.left_along(&way, &left);
            }
            stands = stands.lowered(&passes, height);
        }
        let before = left.clone();
        for [from, to] in joined(stands.over(&lowest, SKIN), self.middles).into_iter().rev() {
            let way = lowest.between(from, to);
            self.pass(out, &way, &stands, &before, self.ridge);
            left = self.mill.left_along(&way, &left);
        }
        left
    }

    /// The stretches cut at one height, in order along the bar.
    fn at_a_depth(&self, lowest: &Heights, stands: &Heights, height: f64) -> Vec<[f64; 2]> {
        let there = stands.over(&Heights::level(self.middles[0], self.middles[1], height), SKIN);
        let mut found = Vec::new();
        for [from, to] in lowest.low(height) {
            if to - from < ONE {
                if stands.at(from).is_some_and(|high| high > height + SKIN) {
                    found.push([from, from]);
                }
                continue;
            }
            let within = there.iter().map(|[a, b]| [a.max(from), b.min(to)]).filter(|[a, b]| b - a > ONE).collect();
            found.extend(joined(within, [from, to]));
        }
        found
    }

    /// One pass along `way`, from its end nearest the bar's free end. The tip would
    /// rest on `stands`, and the bar is as `left`.
    fn pass(&self, out: &mut TurnedPath, way: &Heights, stands: &Heights, left: &Outline, ridge: f64) {
        let mut points: Vec<[f64; 2]> = way.points().to_vec();
        points.reverse();
        let first = points[0];
        out.over(first[0]);
        // Whether the bar has turned once where the mill stands.
        let mut whole = self.past_the_end(first[0]);
        if whole {
            out.straight(first[0], first[1]);
        } else {
            let ridges = ridge.max(self.ridge).max(self.cutting.stepdown / 4.0);
            let rests = stands.at(first[0]).unwrap_or(0.0) + ridges + BEFORE;
            if rests < out.height() {
                out.straight(first[0], rests.max(first[1]));
            }
        }
        if !whole {
            self.down(out, first, left);
            whole = true;
        }
        for w in points.windows(2) {
            let [from, to] = [w[0], w[1]];
            if from[0] - to[0] >= ONE {
                let furthest = self.furthest(left, from, to);
                out.turn(to[0], to[1], self.turns(from, to, ridge), furthest);
                whole = false;
            } else if to[1] < from[1] {
                self.down(out, to, left);
                whole = true;
            } else {
                // Up a wall: what the mill cut at its foot, it cut all round.
                if !whole {
                    out.turn(from[0], from[1], 1.0, self.furthest(left, from, from));
                }
                out.straight(to[0], to[1]);
                whole = true;
            }
        }
        let last = points[points.len() - 1];
        if !whole && !self.past_the_end(last[0]) {
            out.turn(last[0], last[1], 1.0, self.furthest(left, last, last));
        }
        out.up();
    }

    /// Down to a place where the mill stands, a turn or more for each depth of the
    /// row, and once round there.
    fn down(&self, out: &mut TurnedPath, to: [f64; 2], left: &Outline) {
        let furthest = self.furthest(left, to, to);
        let deep = out.height() - to[1];
        if deep > 0.0 {
            out.turn(to[0], to[1], (deep / self.cutting.stepdown).max(1.0), furthest);
        }
        out.turn(to[0], to[1], 1.0, furthest);
    }

    /// Whether the mill is past the bar's end all over.
    fn past_the_end(&self, x: f64) -> bool {
        x - self.mill.radius > self.limits.long
    }

    /// How many times the bar turns as the mill goes along from one place to
    /// another: by the row's stepover a turn or as much less as the `ridge` asks,
    /// and a turn at least for each depth it goes down.
    fn turns(&self, from: [f64; 2], to: [f64; 2], ridge: f64) -> f64 {
        let (along, up) = ((from[0] - to[0]).abs(), to[1] - from[1]);
        let slope = up.abs().atan2(along);
        let way = [from[1], to[1]].map(|radius| {
            let advance = self.mill.advance(slope.to_degrees(), radius, ridge, self.cutting.stepover);
            // No way so short that the ridge is held: beside the axis it leaves one.
            advance.unwrap_or(self.mill.radius / 4.0).min(self.cutting.stepover)
        });
        let turns = along.hypot(up) / way[0].min(way[1]);
        turns.max(-up / self.cutting.stepdown)
    }

    /// How far from the axis what is `left` reaches where the mill cuts it, going
    /// from one place to another. None where it cuts nothing.
    fn furthest(&self, left: &Outline, from: [f64; 2], to: [f64; 2]) -> Option<f64> {
        const ACROSS: i32 = 12;
        let radius = self.mill.radius;
        let steps = ((from[0] - to[0]).abs() / (radius / 2.0)).ceil().max(1.0) as i32;
        let middles = (0..=steps).map(|i| f64::from(i) / f64::from(steps)).map(|t| [0, 1].map(|k| from[k] + (to[k] - from[k]) * t));
        let mut most: Option<f64> = None;
        for [x, height] in middles {
            for i in -ACROSS..=ACROSS {
                let along = 0.999 * radius * f64::from(i) / f64::from(ACROSS);
                let there = left.at(x + along);
                if self.mill.leaves(height, along).is_some_and(|leaves| there > leaves + 0.002) {
                    most = Some(most.map_or(there, |most| most.max(there)));
                }
            }
        }
        most
    }
}

/// `stretches` in order along the bar, each longer by [`PAST`] at both ends as far
/// as `within` goes, those that then meet as one.
fn joined(stretches: Vec<[f64; 2]>, within: [f64; 2]) -> Vec<[f64; 2]> {
    let mut found: Vec<[f64; 2]> = Vec::new();
    for [from, to] in stretches {
        let (from, to) = ((from - PAST).max(within[0]), (to + PAST).min(within[1]));
        match found.last_mut() {
            Some(last) if from <= last[1] => last[1] = last[1].max(to),
            _ => found.push([from, to]),
        }
    }
    found
}
