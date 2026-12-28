//! What a step leaves along the middles of its grooves, in words. What it leaves beside them is
//! found by the check of the cut bar against the part, as for every step.

use std::f64::consts::TAU;

use super::super::num;
use super::way::{Course, Place};
use crate::sim::ToolProfile;

/// What stays by no more than this is not said, mm: grooves alike differ in depth by as much.
const SAID: f64 = 0.05;

/// Why something stays.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Why {
    /// The part is deeper there than its grooves, which no mill goes under.
    Deeper,
    /// No mill of the step comes down there.
    TooWide,
}

/// A stretch in which something stays.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Stays {
    why: Why,
    along: [f64; 2],
    by: f64,
}

/// A run of a way as a mill cut it, and that mill.
pub(super) type Done<'a> = (&'a ToolProfile, Vec<Place>);

/// What stays along the middle of `course` after the runs `done`, at whose places the bar `stood` so
/// high.
pub(super) fn along(course: &Course, done: &[Done], stood: &[f64]) -> Vec<Stays> {
    let mut out: Vec<Stays> = Vec::new();
    let mut before = None;
    for (at, stood) in course.middle.iter().zip(stood) {
        let place = course.place(*at);
        let (floor, stands) = (place.low, least(done, &place, *stood, course.radius));
        let part = course.surface(*at).unwrap_or(-course.land(at[0]));
        let (by, why) = (stands - part, if stands <= floor + SAID { Why::Deeper } else { Why::TooWide });
        if by <= SAID {
            before = None;
            continue;
        }
        match out.last_mut().filter(|_| before == Some(why)) {
            Some(last) => (last.along[1], last.by) = (at[0], last.by.max(by)),
            None => out.push(Stays { why, along: [at[0]; 2], by }),
        }
        before = Some(why);
    }
    out
}

/// How high material still stands at a place of the sheet, where it stood `most` high: under all
/// that the mills went over.
fn least(done: &[Done], at: &Place, most: f64, radius: f64) -> f64 {
    let round = |p: &Place| (p.angle - at.angle) / 360.0 * TAU * radius;
    let mut least = most;
    for (mill, run) in done {
        for w in run.windows(2) {
            let [a, b] = [&w[0], &w[1]].map(|p| [p.x - at.x, round(p)]);
            if a[0].min(b[0]) > mill.radius || a[0].max(b[0]) < -mill.radius {
                continue;
            }
            let way = [b[0] - a[0], b[1] - a[1]];
            let square = way[0] * way[0] + way[1] * way[1];
            let share = if square > 0.0 { (-(a[0] * way[0] + a[1] * way[1]) / square).clamp(0.0, 1.0) } else { 0.0 };
            let off = (a[0] + way[0] * share).hypot(a[1] + way[1] * share);
            if let Some(rises) = mill.height(off) {
                least = least.min(w[0].low + (w[1].low - w[0].low) * share + rises);
            }
        }
    }
    least
}

/// What is said of all of it, places counted from the part's `low` end: once of what grooves
/// alike have at the same place.
pub(super) fn said(mut all: Vec<Stays>, low: f64) -> Vec<String> {
    all.sort_by(|a, b| a.along[0].total_cmp(&b.along[0]).then(a.along[1].total_cmp(&b.along[1])));
    let mut told: Vec<Stays> = Vec::new();
    for one in all {
        match told.iter_mut().find(|other| other.why == one.why && one.along[0] <= other.along[1]) {
            Some(other) => (other.along[1], other.by) = (other.along[1].max(one.along[1]), other.by.max(one.by)),
            None => told.push(one),
        }
    }
    let tenth = |v: f64| num((v * 10.0).round() / 10.0 + 0.0);
    let line = |Stays { why, along: [from, to], by }: &Stays| {
        let [from, to] = [from, to].map(|x| tenth(x - low));
        let place = if from == to { format!("at {from} mm") } else { format!("from {from} to {to} mm") };
        let why = match why {
            Why::Deeper => "the part is deeper there than its grooves.",
            Why::TooWide => "no mill of this step comes down there. A narrower one after the others may.",
        };
        format!("Up to {} mm is left {place}: {why}", num(((by - 0.01) * 10.0).ceil() / 10.0))
    };
    told.iter().map(line).collect()
}
