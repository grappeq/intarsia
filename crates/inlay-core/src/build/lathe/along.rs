//! One pass of a mill along the bar while it turns, from the end nearest the
//! bar's free end towards the chuck: what the roughing and the finish are both
//! made of.
//!
//! **The bar turns once wherever the mill stood**: where it went down, before it
//! goes up a wall, at a lowest place between two slopes, and where the pass ends. So
//! no strip is left on part of the way round.

use super::super::turned_path::TurnedPath;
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
            self.down(out, first, left);
            whole = true;
        }
        self.stop(out, &points[0], left, &mut whole);
        // How often the bar has turned since the way came down a slope, at the height it ended at.
        let mut lowest: Option<f64> = None;
        for w in points.windows(2) {
            let [from, to] = [w[0].0, w[1].0];
            if from[0] - to[0] >= ONE {
                // Up a slope from the lowest place between two, the bar turned once there.
                if to[1] > from[1] && !whole && lowest.is_some_and(|turned| turned < 1.0) {
                    out.turn(from[0], from[1], 1.0, self.furthest(left, from, from));
                }
                let turned = turns(from, to);
                out.turn(to[0], to[1], turned, self.furthest(left, from, to));
                lowest = if to[1] < from[1] { Some(0.0) } else if to[1] == from[1] { lowest.map(|before| before + turned) } else { None };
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

    /// The bar as it is `left`, cut besides at the places a pass along `way` goes down to depth
    /// by depth: where it begins, and down a wall.
    pub(super) fn gone_down(&self, way: &Heights, left: &Outline) -> Outline {
        let points = way.points();
        let begins = points.last().filter(|last| !self.past_the_end(last[0]));
        let walls = points.windows(2).filter(|w| w[1][0] - w[0][0] < ONE && w[0][1] < w[1][1]).map(|w| &w[0]);
        walls.chain(begins).fold(left.clone(), |left, [x, height]| self.mill.left_along(&Heights::level(*x, *x, *height), &left))
    }

    /// Whether the mill is past the bar's end all over.
    fn past_the_end(&self, x: f64) -> bool {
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
