//! One way of a mill along a groove, cut depth by depth: of the grooves' step and of a thread on
//! the bar ([`super::super::bar_thread`]).
//!
//! - **How much is taken at once** is held by how the passes lie: each is at every place no more
//!   than the row's depth under the one before, and the first as far under what stands there.
//! - **From the far end towards the chuck.** Then up, back over the bar, and down again.
//! - **Into material at the material's angle**: on past where it is down, back to where it began,
//!   and off. A stretch too short for that it goes to and fro.

use std::f64::consts::TAU;

use super::super::turned_path::{thousandth, thousandth_up, TurnedPath};
use crate::geom::length;

/// What stands less than this over where a mill goes is nothing to cut, mm: for the first, and for
/// one after it, which leaves alone what the ridge and the walls' unevenness are.
pub(super) const NOTHING: [f64; 2] = [0.004, 0.05];
/// Straight down a mill stops so far over what stands, mm.
const OVER: f64 = 0.05;
/// A step down in the way no higher than this is gone down at once, mm.
const GENTLE: f64 = 0.05;
/// Stretches nearer to one another than this and the mill's width are cut as one, mm.
const JOINED: f64 = 1.0;
/// How often a mill goes to and fro to come down before it goes straight down.
const LEGS: usize = 40;
/// How far the file's moves may be off the places of a way, mm.
const STRAIGHT: f64 = 0.001;

/// A place of a way: along the bar, the bar's angle in degrees, and how low the tip goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in super::super) struct Place {
    pub(in super::super) x: f64,
    pub(in super::super) angle: f64,
    pub(in super::super) low: f64,
}

/// The same angle within one turn from 0.
pub(in super::super) fn within_a_turn(angle: f64) -> f64 {
    thousandth(angle.rem_euclid(360.0))
}

/// How far it is from one place of a way to another at `radius` from the axis, mm.
pub(super) fn far(a: &Place, b: &Place, radius: f64) -> f64 {
    length(b.x - a.x, (b.angle - a.angle) / 360.0 * TAU * radius)
}

/// How a mill goes into material: no deeper at once than its row says, and so far down for each mm.
#[derive(Debug, Clone, Copy)]
pub(in super::super) struct Into {
    pub(in super::super) stepdown: f64,
    pub(in super::super) slope: f64,
    pub(in super::super) width: f64,
    pub(in super::super) twice: bool,
}

/// What is left over a depth by no more than this is not gone over again, mm.
const NONE: f64 = 1e-6;

/// How a way is gone down, as the mill goes and as a file says it.
struct Down {
    run: Vec<Place>,
    /// The stretches in which there is anything to cut.
    all: Vec<[usize; 2]>,
    /// How high material stands at each place.
    tops: Vec<f64>,
    /// The most that is over a place, and in how many depths it is taken.
    deep: f64,
    count: usize,
}

impl Down {
    /// See [`cut`]. None where there is nothing to cut.
    fn of(into: &Into, run: &[Place], tops: &[[f64; 2]], nothing: f64) -> Option<Down> {
        let run: Vec<Place> = run.iter().rev().map(|p| Place { x: thousandth(p.x), angle: thousandth(p.angle), low: thousandth_up(p.low) }).collect();
        let known: Vec<f64> = tops.iter().rev().map(|[top, _]| *top).collect();
        let all = stretches(&run, into.width, |i| known[i] - run[i].low > nothing);
        let most: Vec<f64> = tops.iter().rev().map(|[_, most]| *most).collect();
        let mut tops: Vec<f64> = run.iter().map(|place| place.low).collect();
        for i in all.iter().flat_map(|[from, end]| *from..=*end) {
            tops[i] = most[i];
        }
        let deep = run.iter().zip(&tops).map(|(place, top)| top - place.low).fold(0.0, f64::max);
        let count = (deep / into.stepdown - 1e-9).ceil().max(1.0) as usize;
        (!all.is_empty()).then_some(Down { run, all, tops, deep, count })
    }

    /// How low the mill goes at a place in the depth `k`, counted from 1.
    fn to(&self, k: usize, i: usize) -> f64 {
        let low = self.run[i].low;
        if k == self.count { low } else { low.max(self.tops[i] - self.deep * k as f64 / self.count as f64) }
    }
}

/// In how many depths [`cut`] goes down at each place of a run, 0 where there is nothing to cut.
pub(in super::super) fn depths(into: &Into, run: &[Place], tops: &[[f64; 2]], nothing: f64) -> Vec<usize> {
    let Some(down) = Down::of(into, run, tops, nothing) else { return vec![0; run.len()] };
    let at = |i: usize| (0..down.count).take_while(|k| down.to(*k, i) > down.run[i].low + NONE).count();
    (0..run.len()).rev().map(at).collect()
}

/// How low [`cut`] goes over the places of a run, depth after depth.
pub(super) struct Depths {
    /// How low everything under the mill is at each place once so many depths are cut, and first how high
    /// it stands before.
    pub(super) to: Vec<Vec<f64>>,
    /// At which places the mill goes over the bar in each depth: those with something to cut, and what it
    /// goes over between and beside them.
    pub(super) over: Vec<Vec<bool>>,
}

impl Depths {
    /// None where there is nothing to cut.
    pub(super) fn of(into: &Into, run: &[Place], tops: &[[f64; 2]], nothing: f64) -> Option<Depths> {
        let down = Down::of(into, run, tops, nothing)?;
        let places = 0..run.len();
        let stands = places.clone().map(|i| down.tops[i].max(down.run[i].low)).collect();
        let mut to: Vec<Vec<f64>> = std::iter::once(stands).chain((1..=down.count).map(|k| places.clone().map(|i| down.to(k, i)).collect())).collect();
        let mut over: Vec<Vec<bool>> = to.windows(2).map(|depth| {
            let mut over = vec![false; run.len()];
            for [from, end] in stretches(&down.run, into.width, |i| depth[0][i] > depth[1][i] + NONE) {
                over[from..=end].fill(true);
            }
            over
        }).collect();
        to.iter_mut().for_each(|to| to.reverse());
        over.iter_mut().for_each(|over| over.reverse());
        Some(Depths { to, over })
    }
}

/// The passes over a run of a way, at whose places material stands as high as `tops`, as it is
/// known and at the most. Whether there was anything to cut, more than `nothing`.
pub(in super::super) fn cut(path: &mut TurnedPath, into: &Into, run: &[Place], tops: &[[f64; 2]], nothing: f64) -> bool {
    let Some(down) = Down::of(into, run, tops, nothing) else { return false };
    let Down { run, all, tops, count, .. } = &down;
    let mut stands: Vec<f64> = run.iter().zip(tops).map(|(place, top)| top.max(place.low)).collect();
    let furthest = tops.iter().copied().fold(0.0, f64::max);
    for k in 1..=*count {
        let to: Vec<Place> = run.iter().enumerate().map(|(i, p)| Place { low: down.to(k, i), ..*p }).collect();
        for [from, end] in stretches(run, into.width, |i| stands[i] > to[i].low + NONE) {
            follow(path, &legs(&to[from..=end], stands[from..=end].to_vec(), into), into.slope, furthest);
        }
        stands = to.iter().map(|p| p.low).collect();
    }
    for [from, end] in all.iter().filter(|_| into.twice) {
        follow(path, &run[*from..=*end], into.slope, furthest);
    }
    true
}

/// The stretches of a run in which something is `wanted`, by their first place and their last: with
/// one more to each side, and as one where little lies between two.
fn stretches(run: &[Place], width: f64, wanted: impl Fn(usize) -> bool) -> Vec<[usize; 2]> {
    let mut out: Vec<[usize; 2]> = Vec::new();
    for i in (0..run.len()).filter(|i| wanted(*i)) {
        let next = (i + 1).min(run.len() - 1);
        match out.last_mut() {
            Some([_, end]) if far(&run[*end], &run[i], run[i].low.max(0.0)) <= width + JOINED => *end = next,
            _ => out.push([i.saturating_sub(1), next]),
        }
    }
    out
}

/// The way over the places `to`, at which material `stands` so high, until all of it is as low as
/// they are.
fn legs(to: &[Place], mut stands: Vec<f64>, &Into { slope, width, .. }: &Into) -> Vec<Place> {
    let is_down = |stands: &[f64], i: usize| stands[i] <= to[i].low;
    let mut at = Place { low: if is_down(&stands, 0) { to[0].low } else { stands[0] + OVER }, ..to[0] };
    let mut out = vec![at];
    let (mut from, mut back) = (0, false);
    for leg in 0.. {
        // On to the last place that is not down and past it, or back to the first.
        let open = |stands: &[f64]| (0..to.len()).filter(|i| !is_down(stands, *i)).collect::<Vec<_>>();
        let mut end = if back { open(&stands).first().map_or(from, |first| from.min(*first)) } else { to.len() - 1 };
        // Back by a width of the mill at the least, for a short way is hardly a way down.
        while back && end > 0 && far(&to[end], &to[from], to[from].low.max(0.0)) < width {
            end -= 1;
        }
        let (mut reached, stood) = (Vec::new(), stands.clone());
        let step = |i: usize| if back { i - 1 } else { i + 1 };
        let mut i = from;
        while i != end {
            i = step(i);
            let free = at.low.min(stands[i]);
            let down = slope * far(&at, &to[i], to[i].low.max(0.0));
            let low = if leg >= LEGS || free - to[i].low <= GENTLE { to[i].low } else { to[i].low.max(free - down) };
            at = Place { low, ..to[i] };
            stands[i] = stands[i].min(low);
            reached.push(at);
        }
        let left = open(&stands);
        if let Some(last) = left.last().filter(|_| !back) {
            // No further than where it is down again.
            reached.truncate((last + 1 - from).max(1));
            at = reached[reached.len() - 1];
            let gone = from + reached.len() + 1;
            stands[gone..].copy_from_slice(&stood[gone..]);
        }
        from = if back { end } else { from + reached.len() };
        out.extend(reached);
        if !back && left.is_empty() {
            return out;
        }
        back = !back;
    }
    out
}

/// Goes over places one after the other, down to the first and up from the last. By what turns the
/// bar in material the slowest cut is told, and not by what goes down steeper than `slope`, which
/// the plunge holds back.
fn follow(path: &mut TurnedPath, places: &[Place], slope: f64, furthest: f64) {
    let places = straight(places);
    let first = places[0];
    let angle = within_a_turn(first.angle);
    path.face(angle);
    path.over(first.x);
    path.straight(first.x, first.low);
    let turns = first.angle - angle;
    for w in places.windows(2) {
        let [last, place] = [w[0], w[1]];
        let gentle = last.low - place.low <= slope * far(&last, &place, place.low.max(0.0)) + STRAIGHT;
        let counts = gentle && place.angle != last.angle && last.low.min(place.low) < furthest;
        path.sweep(place.x, place.low, 0.0, place.angle - turns, furthest, counts);
    }
    path.up();
}

/// The places without those that lie on a straight line between others.
fn straight(places: &[Place]) -> Vec<Place> {
    let mut out = vec![places[0]];
    let mut from = 0;
    let point = |p: &Place| [p.x, p.angle.to_radians() * p.low.max(1.0), p.low];
    let on = |from: usize, to: usize| {
        let (a, b) = (point(&places[from]), point(&places[to]));
        let way = [0, 1, 2].map(|k| b[k] - a[k]);
        let square: f64 = way.iter().map(|v| v * v).sum();
        places[from + 1..to].iter().all(|p| {
            let p = [0, 1, 2].map(|k| point(p)[k] - a[k]);
            let share = if square > 0.0 { (0..3).map(|k| p[k] * way[k]).sum::<f64>() / square } else { 0.0 };
            (0.0..=1.0).contains(&share) && (0..3).map(|k| (p[k] - way[k] * share).powi(2)).sum::<f64>().sqrt() <= STRAIGHT
        })
    };
    for i in 1..places.len() {
        if i + 1 == places.len() || !on(from, i + 1) {
            out.push(places[i]);
            from = i;
        }
    }
    out
}
