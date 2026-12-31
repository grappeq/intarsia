//! One pass of a mill along the bar while it turns, from the end nearest the
//! bar's free end towards the chuck: what the roughing and the finish are both
//! made of.
//!
//! **The bar turns once wherever the mill stood**: where it went down, before it
//! goes up a wall, and where the pass ends.
//!
//! **And where the way bends upwards so much** that a strip would be left on part of the
//! way round, higher than [`NO_MORE`]: a foot of a slope, and a slope that goes level or
//! less steep on its way down ([`Along::bends`]). What is reckoned to be left is cut all the way
//! round, so what stands over that is taken by the next pass on top of its own depth.
//! A strip no wider than the finish may take as high as it stands ([`STRIP`]) is left.

use super::super::turned_path::TurnedPath;
use super::at_once::{NO_MORE, STRIP};
use crate::lathe::{FlatMill, Heights, Outline};
use crate::tools::CuttingSettings;

/// A stretch shorter than this is one place.
pub(super) const ONE: f64 = 1e-6;
/// How low a tip goes with the mill's middle over the axis, mm. At the axis itself
/// it would go no way at all as the bar turns, and a file has no speed for that.
pub(super) const LEAST: f64 = 0.001;

/// A mill over the bar.
pub(super) struct Along<'a> {
    pub(super) mill: FlatMill,
    pub(super) cutting: &'a CuttingSettings,
    /// How long the bar is.
    pub(super) long: f64,
    /// How far past the axis the tip goes where a pass goes down first, all in that one
    /// plunge, before it comes up to the pass's way: 0 for no further down than the way.
    pub(super) past: f64,
}

/// A place on the way at which the bar turns once, whatever comes before and
/// after it.
pub(super) struct Stop<'a> {
    pub(super) x: f64,
    /// Where the mill goes onto the axis there and back: the heights of its tip then, one
    /// after the other and none under where it stands, and the bar as the pass leaves it.
    pub(super) slide: Option<(&'a [f64], &'a Outline)>,
}

impl Along<'_> {
    /// One pass along `way`, whose last point it begins at. Nothing stands over
    /// `rests` where it goes down first, and the bar is as `left`. `turns` says
    /// how many times the bar turns between two places of the way.
    pub(super) fn pass(&self, out: &mut TurnedPath, way: &Heights, rests: f64, left: &Outline, stops: &[Stop], turns: &dyn Fn([f64; 2], [f64; 2]) -> f64) {
        let mut points = with_stops(way, stops);
        if self.mill.off == 0.0 {
            points.iter_mut().for_each(|(at, _)| at[1] = at[1].max(LEAST));
        }
        let first = points[0].0;
        out.over(first[0]);
        // Whether the bar has turned once where the mill stands.
        let mut whole = self.past_the_end(first[0]);
        if whole {
            out.straight(first[0], first[1]);
        } else {
            if rests < out.height() {
                out.straight(first[0], rests.max(first[1]));
            }
            if self.past > 0.0 {
                self.down_past_the_axis(out, first, left);
            } else {
                self.down(out, first, left);
            }
            whole = true;
        }
        self.stop(out, &points[0], left, &mut whole);
        // How often the bar turns on each piece of the way, and where it turns once besides.
        let turned: Vec<f64> = points.windows(2).map(|w| if w[0].0[0] - w[1].0[0] >= ONE { turns(w[0].0, w[1].0) } else { 0.0 }).collect();
        let bends = self.bends(&points, &turned);
        for (i, w) in points.windows(2).enumerate() {
            let [from, to] = [w[0].0, w[1].0];
            if from[0] - to[0] >= ONE {
                if bends[i] && !whole {
                    out.turn(from[0], from[1], 1.0, self.furthest(left, from, from));
                }
                out.turn(to[0], to[1], turned[i], self.furthest(left, from, to));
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
            self.stop(out, &w[1], left, &mut whole);
        }
        let last = points[points.len() - 1].0;
        if !whole && !self.past_the_end(last[0]) {
            out.turn(last[0], last[1], 1.0, self.furthest(left, last, last));
        }
        out.up();
    }

    /// At which points of a way the bar is to turn once because the way bends upwards there.
    /// `turned` is how often it turns on each piece.
    ///
    /// Where a way begins to climb, what the mill's front met in the turn before is cut on
    /// the rest of the way round only from further up. A way that came down and goes level is
    /// the same gone the other way, so it is asked of the way from its other end.
    fn bends(&self, points: &[([f64; 2], Option<&Stop>)], turned: &[f64]) -> Vec<bool> {
        let last = points.len() - 1;
        // Where the bar turns once in any case, or the mill goes up or down a wall.
        let stands = |i: usize| i == 0 || i == last || points[i].1.is_some() || turned[i - 1] == 0.0 || turned[i] == 0.0;
        let mut pieces = Bends { at: points.iter().map(|(at, _)| *at).collect(), turned: turned.to_vec(), stands: (0..=last).map(stands).collect() };
        let strip = 2.0 * STRIP * self.mill.radius;
        let up = pieces.climbs(strip);
        pieces.at.reverse();
        pieces.turned.reverse();
        pieces.stands.reverse();
        let down = pieces.climbs(strip);
        up.into_iter().zip(down.into_iter().rev()).map(|(up, down)| up || down).collect()
    }

    /// What is done at a place of the way where it is to stop.
    fn stop(&self, out: &mut TurnedPath, (at, stop): &([f64; 2], Option<&Stop>), left: &Outline, whole: &mut bool) {
        let Some(stop) = stop else { return };
        if !*whole {
            out.turn(at[0], at[1], 1.0, self.furthest(left, *at, *at));
            *whole = true;
        }
        if let Some((heights, left)) = stop.slide {
            let on = Along { mill: FlatMill { off: 0.0, ..self.mill }, ..*self };
            for height in heights.iter().map(|height| height.max(at[1])) {
                out.straight(at[0], height);
                out.slide(on.furthest(left, [at[0], height], [at[0], height]));
            }
            out.straight(at[0], at[1]);
        }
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

    /// The same on past the axis, with the bar turning as fast as for what is cut on the way
    /// there, and with it standing back up to the place.
    fn down_past_the_axis(&self, out: &mut TurnedPath, to: [f64; 2], left: &Outline) {
        let furthest = self.furthest(left, to, to);
        // At the axis itself there is no speed to say.
        let low = -self.past.max(LEAST);
        out.turn(to[0], low, ((out.height() - low) / self.cutting.stepdown).max(1.0), furthest);
        out.turn(to[0], low, 1.0, furthest);
        out.straight(to[0], to[1]);
    }

    /// Whether the mill is past the bar's end all over.
    pub(super) fn past_the_end(&self, x: f64) -> bool {
        x - self.mill.radius > self.long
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

/// The points of a way from one of its ends, how often the bar turns between them, and at which
/// it turns once in any case.
struct Bends {
    at: Vec<[f64; 2]>,
    turned: Vec<f64>,
    stands: Vec<bool>,
}

impl Bends {
    /// At which points the way begins to climb, or to climb more, so that more than
    /// [`NO_MORE`] would stand there: how far it climbs in the turn after the point, beyond
    /// what it climbed in the turn before it.
    ///
    /// What stands is no wider than the way along the bar since the bar last turned once. So on
    /// a curve of many short pieces it turns again only where it has gone on by more than a
    /// `strip` that may be cut as high as it stands. Beside a place where it turns in any case
    /// that is no more than [`NO_MORE`].
    fn climbs(&self, strip: f64) -> Vec<bool> {
        let mut found = vec![false; self.at.len()];
        // Where the bar last turned once, and as far on from there no other turn is made.
        let mut last = (self.at[0][0], NO_MORE);
        for i in 0..self.at.len() {
            if self.stands[i] {
                last = (self.at[i][0], NO_MORE);
                continue;
            }
            let [before, at, after] = [self.at[i - 1], self.at[i], self.at[i + 1]];
            let slope = |from: [f64; 2], to: [f64; 2]| (to[1] - from[1]).max(0.0) / (to[0] - from[0]).abs();
            if (at[0] - last.0).abs() <= last.1 || slope(at, after) <= slope(before, at) + ONE {
                continue;
            }
            // The highest it comes to in the turn after, and where it was a turn before.
            let highest = self.within_a_turn(i, true).fold(at[1], f64::max);
            let was = self.within_a_turn(i, false).last().unwrap_or(at[1]);
            if highest - at[1] - (at[1] - was).max(0.0) > NO_MORE {
                found[i] = true;
                last = (at[0], strip);
            }
        }
        found
    }

    /// The heights of the way within one turn of the bar on from a point, or back from it, and
    /// no further than where the bar turns once in any case.
    fn within_a_turn(&self, from: usize, on: bool) -> impl Iterator<Item = f64> + '_ {
        let mut i = from;
        let mut left = 1.0;
        std::iter::from_fn(move || {
            if left <= 0.0 || i != from && self.stands[i] {
                return None;
            }
            let (next, turned) = if on { (i + 1, self.turned[i]) } else { (i - 1, self.turned[i - 1]) };
            let [here, there] = [self.at[i][1], self.at[next][1]];
            let part = (left / turned).min(1.0);
            (i, left) = (next, left - turned);
            Some(here + (there - here) * part)
        })
    }
}

/// The points of a way from its far end to its low one, each with the stop made
/// there. One that lies between two points becomes a point.
fn with_stops<'a, 'b>(way: &Heights, stops: &'a [Stop<'b>]) -> Vec<([f64; 2], Option<&'a Stop<'b>>)> {
    let mut points: Vec<_> = way.points().iter().rev().map(|at| (*at, None)).collect();
    for stop in stops {
        let lowest = (0..points.len()).filter(|i| (points[*i].0[0] - stop.x).abs() < ONE).min_by(|a, b| points[*a].0[1].total_cmp(&points[*b].0[1]));
        match (lowest, way.at(stop.x)) {
            (Some(i), _) => points[i].1 = Some(stop),
            (None, Some(height)) => {
                let i = points.iter().take_while(|(at, _)| at[0] > stop.x).count();
                points.insert(i, ([stop.x, height], Some(stop)));
            }
            (None, None) => {}
        }
    }
    points
}
