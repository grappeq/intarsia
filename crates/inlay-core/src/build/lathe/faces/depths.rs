//! A line along the bar cut depth by depth: how the mill goes in, and along what way each
//! pass goes.
//!
//! - **A pass goes along the way or at its own height, whichever is higher**, and takes no more
//!   than the row's depth: the first is that much under the most that stands along the line,
//!   the last is the way itself.
//!   What is under the rim by less than half a cell of the bar is not counted for that
//!   ([`super::stock::Standing::tops`]). Where a pass would take more than the row's depth of
//!   such a sliver, the line is cut by what stands under all of the mill instead
//!   ([`super::stock::Standing::least_at_once`]).
//! - **It goes in at the lowest place** and climbs out from there both ways: where nothing
//!   stands straight down, and else down a ramp along the line, to and fro, as steep as the
//!   step's setting for the material says. With that at 0 it goes straight down, at the row's
//!   plunge, as every step does.
//! - **Steeper down than the ramp** it goes along the way only over what it has cut: at a rise
//!   that falls off steeper on its far side a pass ends on top, and what is past it is gone
//!   into anew.
//! - **From one cut to the next of a line** it lifts over what stands between.

use super::super::super::turned_path::{thousandth, thousandth_up, TurnedPath};
use crate::lathe::faces::{height_at, Way};

/// Material no higher than this over a pass is none, mm: the bar is known by its cells.
const SKIN: f64 = 0.03;
/// How far over what stands a mill goes down at the plunge, and over it to the side, mm.
const OVER: f64 = 0.05;
const HOP: f64 = 0.3;
/// Two cuts no further apart than this along a line are one, mm, and further apart than this
/// the mill goes over the bar from one to the other.
const APART: f64 = 4.0;
const FAR: f64 = 25.0;
/// The least length of a line a ramp is laid over where there is more, and where there is no
/// more than the second it goes straight down, mm.
const RAMP: [f64; 2] = [2.0, 0.3];
/// The most ways to and fro of a ramp.
const LEGS: usize = 400;
/// An upright step no higher than this is none, mm.
const STEP: f64 = 0.005;

/// How a mill goes into material.
#[derive(Debug, Clone, Copy)]
pub(super) struct Into {
    /// The most a pass takes, mm.
    pub(super) stepdown: f64,
    /// How far down it goes for each mm along a ramp, or whatever the way is counted in; 0
    /// straight down.
    pub(super) slope: f64,
    /// How much of what the way is counted in is a mm: 1 along the bar, and round it, where a
    /// way goes by the bar's angle, so many degrees.
    pub(super) mm: f64,
}

/// What a line is cut with: a mill that goes along a way, wherever that lies on the bar.
pub(super) trait Goes {
    /// Where it is along the way, and how high over the axis.
    fn along(&self) -> f64;
    fn height(&self) -> f64;
    /// At the height of travel to over a place of the way, and down to just over the bar.
    fn over(&mut self, x: f64);
    /// Straight to a place of the way, through material.
    fn cut(&mut self, x: f64, z: f64);
}

impl Goes for TurnedPath {
    fn along(&self) -> f64 {
        TurnedPath::along(self)
    }

    fn height(&self) -> f64 {
        TurnedPath::height(self)
    }

    fn over(&mut self, x: f64) {
        TurnedPath::over(self, x);
    }

    fn cut(&mut self, x: f64, z: f64) {
        TurnedPath::cut(self, x, z);
    }
}

/// A mill that only says where it would go, from a height it is clear of all of the bar at.
pub(super) struct Dry {
    pub(super) clear: f64,
    pub(super) at: [f64; 2],
}

impl Goes for Dry {
    fn along(&self) -> f64 {
        self.at[0]
    }

    fn height(&self) -> f64 {
        self.at[1]
    }

    fn over(&mut self, x: f64) {
        self.at = [thousandth(x), self.clear];
    }

    fn cut(&mut self, x: f64, z: f64) {
        self.at = [thousandth(x), thousandth_up(z)];
    }
}

/// What cutting a line came to.
#[derive(Debug, Default)]
pub(super) struct Went {
    /// Every straight cut made, from place to place along the bar and up from the axis.
    pub(super) pieces: Vec<[[f64; 2]; 2]>,
    /// How often it went straight down into material, there being no room for a ramp.
    pub(super) plunged: usize,
}

/// A line as it is cut.
pub(super) struct Line<'a, P> {
    pub(super) path: &'a mut P,
    pub(super) into: Into,
    /// Places along the way, the first and last of it among them, and how high material stands
    /// under the mill at each.
    pub(super) places: &'a [f64],
    pub(super) tops: Vec<f64>,
    pub(super) way: &'a Way,
    /// Whether the mill is over this line, down from the height of travel.
    down: bool,
    /// Whether it is cut for strips that stand along it: by short passes.
    strips: bool,
    went: Went,
}

/// The places along a way it is asked at, no further apart than `cell`.
pub(super) fn places(way: &Way, cell: f64) -> Vec<f64> {
    let (Some(first), Some(last)) = (way.first(), way.last()) else { return Vec::new() };
    let count = ((last[0] - first[0]) / cell).ceil().max(1.0);
    let mut out: Vec<f64> = (0..=count as usize).map(|i| thousandth(first[0] + (last[0] - first[0]) * i as f64 / count)).collect();
    out.dedup();
    out
}

/// The most that stands over the way at any of the `places`.
pub(super) fn most_over(way: &Way, places: &[f64], tops: &[f64]) -> f64 {
    places.iter().zip(tops).filter_map(|(x, top)| Some(top - height_at(way, *x)?)).fold(f64::NEG_INFINITY, f64::max)
}

impl<'a, P: Goes> Line<'a, P> {
    pub(super) fn new(path: &'a mut P, into: Into, way: &'a Way, places: &'a [f64], tops: Vec<f64>) -> Line<'a, P> {
        Line { path, into, places, tops, way, down: false, strips: false, went: Went::default() }
    }

    /// For narrow strips of the bar that stand higher along the line than its row's depth, as at the
    /// foot of a wall: a pass goes no further beside one than to where it is free to come down, and
    /// comes down no lower there than it goes.
    pub(super) fn of_strips(self) -> Line<'a, P> {
        Line { strips: true, ..self }
    }

    /// Cuts the line down to its way. With `whole` all of the way is gone along at the end, and
    /// else only where material stands over it.
    pub(super) fn cut(mut self, whole: bool) -> Went {
        let heights: Vec<f64> = self.places.iter().map(|x| height_at(self.way, *x).unwrap_or(f64::INFINITY)).collect();
        let over = || self.tops.iter().zip(&heights).filter(|(top, height)| **top > **height + SKIN);
        let top = over().map(|(top, _)| *top).fold(f64::NEG_INFINITY, f64::max);
        let low = over().map(|(_, height)| *height).fold(f64::INFINITY, f64::min);
        if top > low {
            let count = ((top - low) / self.into.stepdown - 1e-6).ceil().max(1.0);
            for k in 1..count as usize {
                let at = top - (top - low) * k as f64 / count;
                let pass = no_lower(self.way, at);
                self.pass(&pass, false);
            }
        }
        let way = self.way.clone();
        if whole || top > low {
            self.pass(&way, whole);
        }
        self.went
    }

    /// How high material stands at a place, by those asked beside it.
    fn top(&self, x: f64) -> f64 {
        let after = self.places.partition_point(|at| *at < x);
        let near = [after.saturating_sub(1), after.min(self.places.len() - 1)];
        if self.places[near[1]] == x { self.tops[near[1]] } else { self.tops[near[0]].max(self.tops[near[1]]) }
    }

    fn pass(&mut self, pass: &Way, whole: bool) {
        // Where there is something to cut, by the places first and last.
        let mut runs: Vec<[usize; 2]> = Vec::new();
        if whole {
            runs.push([0, self.places.len() - 1]);
        } else {
            for (i, (x, top)) in self.places.iter().zip(&self.tops).enumerate() {
                if height_at(pass, *x).is_none_or(|height| *top <= height + SKIN) {
                    continue;
                }
                match runs.last_mut() {
                    Some(last) if x - self.places[last[1]] <= APART * self.into.mm => last[1] = i,
                    _ => runs.push([i, i]),
                }
            }
            for run in &mut runs {
                // One place more, where nothing stands, and as many as a ramp has to have.
                *run = [run[0].saturating_sub(1), (run[1] + 1).min(self.places.len() - 1)];
                // For a strip that is enough, where it comes down free at the lower end of it.
                let height = run.map(|i| low_at(pass, self.places[i]));
                if self.strips && (0..2).any(|k| height[k] <= height[1 - k] + STEP && self.tops[run[k]] <= height[k] + SKIN) {
                    continue;
                }
                while self.places[run[1]] - self.places[run[0]] < RAMP[0] * self.into.mm && *run != [0, self.places.len() - 1] {
                    *run = [run[0].saturating_sub(1), (run[1] + 1).min(self.places.len() - 1)];
                }
            }
        }
        let mut hollows: Vec<Hollow> = runs.iter().flat_map(|[first, last]| hollows(&between(pass, self.places[*first], self.places[*last]), self.into.slope)).collect();
        // From the end the mill is nearer to.
        if let (true, Some(first), Some(last)) = (self.down, hollows.first(), hollows.last()) {
            if (self.path.along() - last.way[last.way.len() - 1][0]).abs() < (self.path.along() - first.way[0][0]).abs() {
                hollows.reverse();
            }
        }
        for hollow in hollows {
            self.hollow(&hollow);
        }
    }

    /// Cuts along a stretch that is gone into at its lowest and climbed out of both ways.
    fn hollow(&mut self, hollow: &Hollow) {
        let Hollow { way, floor } = hollow;
        let (first, last) = (way[0][0], way[way.len() - 1][0]);
        let free = |line: &Line<P>, x: f64| line.top(x) <= low_at(way, x) + SKIN;
        let near = |line: &Line<P>, x: f64| if line.down { (x - line.path.along()).abs() } else { x };
        // An end of the floor where nothing stands is gone into straight down; of two alike the
        // nearer. Then it goes on over all of the floor from there.
        let mut ends = *floor;
        if near(self, ends[1]) < near(self, ends[0]) {
            ends.reverse();
        }
        if !free(self, ends[0]) && free(self, ends[1]) {
            ends.reverse();
        }
        let from = ends[0];
        // Which way the floor lies from there.
        let to_the_high = if floor[0] == floor[1] { from - first <= last - from } else { from == floor[0] };
        let start = if free(self, from) || self.into.slope <= 0.0 {
            self.go_over(from, way);
            self.go(from, low_at(way, from));
            from
        } else {
            self.ramp(way, *floor, to_the_high)
        };
        // Up the short side first, back over what is cut, and then all the rest.
        let (near_end, far_end) = if to_the_high { (first, last) } else { (last, first) };
        self.follow(way, start, near_end);
        self.follow(way, near_end, start);
        self.follow(way, start, far_end);
        for (x, top) in self.places.iter().zip(&mut self.tops) {
            if (first..=last).contains(x) {
                *top = top.min(height_at(way, *x).unwrap_or(f64::INFINITY));
            }
        }
    }

    /// Down a ramp to and fro over the floor of a hollow, or that and some of its sides where it
    /// is short. Says where it ends, down on the way with all of the ramp cut off.
    fn ramp(&mut self, way: &Way, floor: [f64; 2], to_the_high: bool) -> f64 {
        let ramp = RAMP.map(|long| long * self.into.mm);
        let mut wide = widened(way, floor, f64::NEG_INFINITY, ramp[0]);
        if wide[1] - wide[0] < ramp[1] {
            // Beside a step lower than what is to go, over it: a little down it each way.
            wide = widened(way, floor, self.top(floor[0]).max(self.top(floor[1])) + SKIN, ramp[0]);
        }
        let [low, high] = wide;
        let lowest = along(way, low, high).iter().map(|p| p[1]).fold(f64::INFINITY, f64::min);
        let tops = || self.places.iter().zip(&self.tops).filter(|(x, _)| (low..=high).contains(*x)).map(|(_, top)| *top);
        let top = tops().fold(self.top(low).max(self.top(high)), f64::max) + SKIN;
        let wanted = ((top - lowest) / self.into.slope).max(ramp[0]);
        // Of a long floor only so much that it is down after one way there and one back.
        let long = (high - low).min((wanted / 2.0 * 1.001).max(ramp[0]));
        let legs = (wanted / long).ceil();
        if long < ramp[1] || legs > LEGS as f64 {
            self.went.plunged += 1;
            let from = if to_the_high { floor[0] } else { floor[1] };
            self.go_over(from, way);
            self.go(from, low_at(way, from));
            return from;
        }
        let ends = if to_the_high { [low, thousandth(low + long)] } else { [high, thousandth(high - long)] };
        self.go_over(ends[0], way);
        let mut height = top.min(self.path.height());
        loop {
            for [from, to] in [ends, [ends[1], ends[0]]] {
                let after = height - (to - from).abs() * self.into.slope;
                for [x, z] in no_lower_than_a_slope(way, [from, height], [to, after]) {
                    self.go(x, z);
                }
                height = after;
            }
            if height <= lowest {
                return ends[0];
            }
        }
    }

    /// Along a way from one place to another, either way.
    fn follow(&mut self, way: &Way, from: f64, to: f64) {
        if from == to {
            return;
        }
        let mut places = along(way, from.min(to), from.max(to));
        if to < from {
            places.reverse();
        }
        for [x, z] in places {
            self.go(x, z);
        }
    }

    /// To over a place, clear of what stands there and on the way there, and down to just over
    /// it, for a `pass`.
    fn go_over(&mut self, x: f64, pass: &Way) {
        let here = self.path.along();
        let stands = self.top(x);
        if self.down && x == here {
            // Down from where it is.
        } else if self.down && (x - here).abs() <= FAR * self.into.mm {
            let [low, high] = [here.min(x), here.max(x)];
            let part = all_between(self.way, low, high).into_iter().map(|p| p[1]);
            let tops = self.places.iter().zip(&self.tops).filter(|(at, _)| (low..=high).contains(*at)).map(|(_, top)| *top);
            let over = part.chain(tops).chain([self.top(here), stands]).fold(f64::NEG_INFINITY, f64::max) + HOP;
            let over = over.max(self.path.height());
            self.go(here, over);
            self.go(x, over);
        } else {
            self.path.over(x);
            self.down = true;
        }
        let way = if self.strips { low_at(pass, x) } else { height_at(self.way, x).unwrap_or(f64::NEG_INFINITY) };
        let height = way.max(stands) + OVER;
        if height < self.path.height() {
            self.go(x, height);
        }
    }

    fn go(&mut self, x: f64, z: f64) {
        let from = [self.path.along(), self.path.height()];
        self.path.cut(x, z);
        let to = [self.path.along(), self.path.height()];
        if from != to {
            self.went.pieces.push([from, to]);
        }
    }
}

/// A stretch of a pass that is gone into at its floor and climbed out of both ways.
#[derive(Debug, Clone, PartialEq)]
struct Hollow {
    way: Way,
    /// From where to where it goes neither up nor down steeper than the ramp; one place of it
    /// where there is no such stretch.
    floor: [f64; 2],
}

/// A way in stretches with one floor each: it is parted where it goes down steeper than `slope`
/// after it went up steeper. In one, all floor, where the mill goes straight down.
fn hollows(way: &Way, slope: f64) -> Vec<Hollow> {
    let (Some(first), Some(last)) = (way.first(), way.last()) else { return Vec::new() };
    if slope <= 0.0 {
        return vec![Hollow { way: way.clone(), floor: [first[0], last[0]] }];
    }
    let steep = |a: [f64; 2], b: [f64; 2]| {
        let (long, up) = (b[0] - a[0], b[1] - a[1]);
        if up.abs() <= STEP || up.abs() <= slope * long { 0 } else if up > 0.0 { 1 } else { -1 }
    };
    let mut out = Vec::new();
    // Where the stretch begins, where its floor does and where it went up first.
    let (mut begins, mut floor, mut rose): (usize, usize, Option<usize>) = (0, 0, None);
    let mut close = |begins: usize, floor: usize, rose: Option<usize>, end: usize| {
        out.push(Hollow { way: way[begins..=end].to_vec(), floor: [way[floor][0], way[rose.unwrap_or(end)][0]] });
    };
    for i in 1..way.len() {
        match steep(way[i - 1], way[i]) {
            1 => rose = rose.or(Some(i - 1)),
            -1 => {
                if rose.is_some() {
                    close(begins, floor, rose, i - 1);
                    (begins, rose) = (i - 1, None);
                }
                floor = i;
            }
            _ => {}
        }
    }
    close(begins, floor, rose, way.len() - 1);
    out
}

/// A floor and as much beside it as makes it long enough for a ramp, up its sides but for
/// upright ones that go higher than `over`.
fn widened(way: &Way, [low, high]: [f64; 2], over: f64, enough: f64) -> [f64; 2] {
    let short = ((enough - (high - low)) / 2.0).max(0.0);
    if short == 0.0 {
        return [low, high];
    }
    let (mut from, mut to) = (way[0][0], way[way.len() - 1][0]);
    for w in way.windows(2).filter(|w| w[0][0] == w[1][0] && (w[1][1] - w[0][1]).abs() > STEP && w[0][1].max(w[1][1]) > over) {
        // At the floor itself it is a wall before it where it falls, and one past it where it
        // rises.
        let (x, falls) = (w[0][0], w[1][1] < w[0][1]);
        if x < low || (x == low && falls) {
            from = from.max(x);
        } else if x > high || (x == high && !falls) {
            to = to.min(x);
        }
    }
    [thousandth((low - short).max(from)), thousandth((high + short).min(to))]
}

/// How low a way is at a place, the lower of the two at an upright step.
fn low_at(way: &Way, x: f64) -> f64 {
    let there = way.iter().filter(|p| p[0] == x).map(|p| p[1]).reduce(f64::min);
    there.or_else(|| height_at(way, x)).unwrap_or(f64::INFINITY)
}

/// What of a way is from one place along the bar to another, both to the thousandth and on it,
/// as a pass goes along it. Of an upright step at an end of it that is no end of the way the
/// side within alone.
fn between(way: &Way, from: f64, to: f64) -> Way {
    let mut out = all_between(way, from, to);
    if way[0][0] < from {
        let outside = out.iter().skip(1).take_while(|p| p[0] == from).count();
        out.drain(..outside);
    }
    if way[way.len() - 1][0] > to {
        let outside = out.iter().rev().skip(1).take_while(|p| p[0] == to).count();
        out.truncate(out.len() - outside);
    }
    out
}

/// The same as the mill goes along it from the one place to the other: from the foot of an
/// upright step at an end of it, whichever way that goes.
fn along(way: &Way, from: f64, to: f64) -> Way {
    let mut out = all_between(way, from, to);
    let outside = out.windows(2).take_while(|w| w[1][0] == from && w[1][1] < w[0][1]).count();
    out.drain(..outside);
    let outside = out.windows(2).rev().take_while(|w| w[0][0] == to && w[0][1] < w[1][1]).count();
    out.truncate(out.len() - outside);
    out
}

fn all_between(way: &Way, from: f64, to: f64) -> Way {
    let mut out: Way = way.iter().filter(|p| (from..=to).contains(&p[0])).copied().collect();
    if out.first().is_none_or(|p| p[0] > from) {
        out.insert(0, [from, height_at(way, from).unwrap_or(f64::INFINITY)]);
    }
    if out.last().is_none_or(|p| p[0] < to) {
        out.push([to, height_at(way, to).unwrap_or(f64::INFINITY)]);
    }
    out
}

/// A way, no lower than a height.
fn no_lower(way: &Way, height: f64) -> Way {
    let (first, last) = (way[0][0], way[way.len() - 1][0]);
    no_lower_than_a_slope(way, [first, height], [last, height])
}

/// What of a way is from `from` to `to`, in the order it is gone along from the one to the
/// other, no lower than straight between the two. Every place of it is to the thousandth along
/// the bar: where the two cross it goes straight from the one before to the one after, which is
/// over both.
fn no_lower_than_a_slope(way: &Way, from: [f64; 2], to: [f64; 2]) -> Way {
    let line = |x: f64| if to[0] == from[0] { from[1].max(to[1]) } else { from[1] + (to[1] - from[1]) * ((x - from[0]) / (to[0] - from[0])) };
    let mut out: Way = Vec::new();
    let mut before: Option<[f64; 2]> = None;
    for p in along(way, from[0].min(to[0]), from[0].max(to[0])) {
        if let Some(a) = before.filter(|a| p[0] > a[0]) {
            let (over_a, over_p) = (a[1] - line(a[0]), p[1] - line(p[0]));
            if (over_a > 0.0) != (over_p > 0.0) {
                let x = a[0] + (p[0] - a[0]) * (over_a / (over_a - over_p));
                for x in [(x * 1000.0).floor() / 1000.0, (x * 1000.0).ceil() / 1000.0] {
                    if x > a[0] && x < p[0] {
                        out.push([x, line(x).max(a[1] + (p[1] - a[1]) * ((x - a[0]) / (p[0] - a[0])))]);
                    }
                }
            }
        }
        out.push([p[0], p[1].max(line(p[0]))]);
        before = Some(p);
    }
    out.dedup();
    // Straight on where the way is under the slope all along.
    let on: Vec<bool> = out.iter().map(|p| p[1] <= line(p[0])).collect();
    let mut at = 0;
    out.retain(|_| {
        at += 1;
        at < 2 || at == on.len() || !(on[at - 2] && on[at - 1] && on[at])
    });
    if to[0] < from[0] {
        out.reverse();
    }
    out
}

#[cfg(test)]
mod tests;
