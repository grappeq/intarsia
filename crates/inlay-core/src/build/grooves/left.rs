//! What a step leaves in its grooves, in words: the part itself held against its mills' ways, from
//! wall to wall. The list's check of the cut bar against the part does not stand in for it: what
//! stands in a groove is "for other steps" there, and no fault (`around/left.rs`).

use super::super::num;
use super::passes::Place;
use super::way::{up, Course};
use crate::geom::length;
use crate::sim::ToolProfile;

/// What stays by no more than this and the ridge is not said, mm: grooves alike differ in depth by
/// as much.
const SAID: f64 = 0.05;
const RIDGE: f64 = 0.02;
/// What is less than this under the land is taken for land, mm: of flat pieces it lies that much
/// deeper between their edges.
const LAND: f64 = 0.1;
/// How far apart the places from wall to wall are, and those past a groove's end, mm.
const APART: f64 = 0.05;
/// So near to a wall nothing is measured, mm: under a mill over the axis the bar turns, and a wall
/// is left so thick at its foot by a mill as wide as the groove.
pub(super) const WALL: f64 = 0.07;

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

/// A move of a mill from one place to the next.
type Leg<'a> = (&'a ToolProfile, [Place; 2]);

/// What stays in `course` after the runs `done`, at whose middle the bar `stood` so high and to
/// either side of which the mills `reached` so far, with `ridge` left on purpose between their
/// ways. Only where along the bar it was `asked`.
pub(super) fn of(course: &Course, done: &[Done], (stood, reached): (&[f64], &[[f64; 2]]), ridge: f64, asked: [f64; 2]) -> Vec<Stays> {
    let beside = reached.iter().flatten().any(|by| by.abs() > WALL);
    let ridge = SAID.max(ridge + SAID - RIDGE);
    let mut out: Vec<Stays> = Vec::new();
    let mut before = [false; 2];
    for (at, aside, i) in places(course) {
        let reach = |mill: &ToolProfile| mill.radius + course.groove.width * aside[0].abs();
        let near = |mill: &ToolProfile, w: &[Place]| w[0].x.min(w[1].x) < at[0] + reach(mill) && w[0].x.max(w[1].x) > at[0] - reach(mill);
        let legs: Vec<Leg> = done.iter().flat_map(|(mill, run)| run.windows(2).filter(|w| near(mill, w)).map(|w| (*mill, [w[0], w[1]]))).collect();
        let most = if (asked[0]..=asked[1]).contains(&at[0]) { across(course, &legs, (at, aside), stood[i], (reached[i], ridge), beside) } else { [0.0; 2] };
        for (k, why) in [Why::Deeper, Why::TooWide].into_iter().enumerate() {
            match out.iter_mut().rev().find(|last| last.why == why).filter(|_| before[k] && most[k] > 0.0) {
                Some(last) => (last.along[1], last.by) = (at[0], last.by.max(most[k])),
                None if most[k] > 0.0 => out.push(Stays { why, along: [at[0]; 2], by: most[k] }),
                None => {}
            }
            before[k] = most[k] > 0.0;
        }
    }
    out
}

/// How far 1 mm beside the middle goes along the bar and across it, and how much further the bar is
/// turned for it, in radians.
type Aside = [f64; 3];

/// The places of a groove's middle, and those on from each end of it to the wall there: with what
/// is beside them, and which place of the middle that is. An open end is looked at along the part's end face
/// too, for what stands in its corner is beside no place of the middle.
fn places(course: &Course) -> Vec<([f64; 2], Aside, usize)> {
    let last = course.middle.len() - 1;
    let square = |i: usize| [-course.goes(i)[1] * course.radius, -course.goes(i)[0], 0.0];
    let on = |i: usize, way: f64| {
        let ([x, angle], goes) = (course.middle[i], course.goes(i));
        let steps = (1..=(course.groove.width / APART) as usize).map(move |k| way * k as f64 * APART);
        let mut on: Vec<_> = steps.map(move |by| [x + goes[0] * by, angle + goes[1] * by]).take_while(|at| course.surface(*at).and(under_the_land(course, *at, square(i), 0.0, WALL)).is_some()).map(|at| (at, square(i), i)).collect();
        if on.is_empty() && goes[0].abs() > 0.05 {
            on.push(([x, angle], [0.0, 0.0, 1.0 / goes[0] / course.radius.max(0.1)], i));
        }
        on
    };
    let middle = (0..=last).map(|i| (course.middle[i], square(i), i));
    on(0, -1.0).into_iter().rev().chain(middle).chain(on(last, 1.0)).collect()
}

/// Along the bar and across it, a place `beside` one of the middle, and the bar's angle for it.
fn beside_it(at: [f64; 2], aside: Aside, beside: f64) -> [f64; 3] {
    [at[0] + beside * aside[0], beside * aside[1], up(at[1] + beside * aside[2])]
}

/// The highest the part stands there and `near` it, or none where that is the land and no longer
/// the groove.
fn under_the_land(course: &Course, at: [f64; 2], aside: Aside, beside: f64, near: f64) -> Option<f64> {
    let [x, across, angle] = beside_it(at, aside, beside);
    let part = course.part(angle, [x, across], near)?;
    (part < (course.land_at(x).powi(2) - across * across).max(0.0).sqrt() - LAND).then_some(part)
}

/// The most that stays from wall to wall at a place of the middle, of each reason: how high it is,
/// and where a mill is too wide its width if that is less. Of a mill as wide as the groove, which
/// goes on the middle alone, the corners on a round floor are not counted: they stand no higher
/// than the floor's middle. Between the outermost ways, `reached`, the `ridge` is no fault.
fn across(course: &Course, legs: &[Leg], (at, aside): ([f64; 2], Aside), stood: f64, (reached, ridge): ([f64; 2], f64), beside_too: bool) -> [f64; 2] {
    let part = |beside: f64| Some((beside, under_the_land(course, at, aside, beside, WALL)?));
    let side = |way: f64| {
        let mut all: Vec<(f64, f64)> = (1..=(0.75 * course.groove.width / APART) as usize).map_while(|k| part(way * k as f64 * APART)).collect();
        // And one right at the wall.
        let last = all.last().map_or(0.0, |(beside, _)| *beside);
        all.extend((1..8).rev().find_map(|k| part(last + way * APART * f64::from(k) / 8.0)));
        all
    };
    // A hole right through has nothing under it.
    let middle = (0.0, course.surface(at).unwrap_or(-course.land(at[0])));
    let all: Vec<(f64, f64)> = side(-1.0).into_iter().rev().chain([middle]).chain(side(1.0)).collect();
    let (floor, last) = (course.place(at).low, all.len() - 1);
    let (mut most, mut high) = ([0.0f64; 2], vec![0.0; all.len()]);
    for (i, (beside, part)) in all.iter().enumerate() {
        let [x, y, angle] = beside_it(at, aside, *beside);
        // Over the land it is not in the groove; on the middle, all of it is in the mill's way.
        let out = if *beside == 0.0 { stood } else { stood.min(course.land_at(x)) };
        let top = (out * out - y * y).max(0.0).sqrt();
        let stays = |high: f64| high < top && !legs.iter().any(|leg| is_cut(leg, [x, y, high], angle));
        // Flat pieces of a round floor lie under it between their edges.
        let deeper = if *beside == 0.0 { *part < floor - SAID / 2.0 } else { length(*part, y) < floor - LAND };
        let said = if !deeper && reached[0] < *beside && *beside < reached[1] { ridge } else { SAID };
        let mut stands = part + said;
        let is_left = stays(stands);
        for step in [APART, APART / 5.0] {
            while is_left && stays(stands + step) {
                stands += step;
            }
        }
        // In a hole a ball's underside stands over the floor beside its tip.
        let as_low = stands * (beside * aside[2]).cos() <= floor + if deeper { course.groove.depth / 2.0 } else { said };
        if is_left && (!as_low || !deeper && (beside_too || *beside == 0.0)) {
            high[i] = stands - part;
        } else if is_left && deeper {
            most[0] = most[0].max(stands - part);
        }
    }
    // As wide as it stands so high at the least.
    for (i, one) in high.iter().enumerate().filter(|(_, one)| **one > 0.0) {
        let from = (0..i).rev().take_while(|k| high[*k] >= *one).last().unwrap_or(i);
        let to = (i..=last).take_while(|k| high[*k] >= *one).last().unwrap_or(i);
        let walls = f64::from(u8::from(from == 0) + u8::from(to == last)) * WALL;
        most[1] = most[1].max(one.min(all[to].0 - all[from].0 + walls + APART / 2.0));
    }
    if most[1] <= SAID {
        most[1] = 0.0;
    }
    most
}

/// Whether a mill takes a place of the bar as it stands turned to `angle`: asked where on its leg
/// the mill's middle comes the nearest to it.
fn is_cut((mill, [a, b]): &Leg, [x, across, high]: [f64; 3], angle: f64) -> bool {
    let (out, up) = (length(across, high), angle + across.atan2(high).to_degrees());
    let off = |place: &Place| [place.x - x, (place.angle - up).to_radians() * out];
    let (from, to) = (off(a), off(b));
    let way = [to[0] - from[0], to[1] - from[1]];
    let square = way[0] * way[0] + way[1] * way[1];
    let share = if square > 0.0 { (-(from[0] * way[0] + from[1] * way[1]) / square).clamp(0.0, 1.0) } else { 0.0 };
    let (sin, cos) = ((from[1] + way[1] * share) / out.max(1e-9)).sin_cos();
    let rises = mill.height(length(from[0] + way[0] * share, out * sin));
    rises.is_some_and(|rises| out * cos >= a.low + (b.low - a.low) * share + rises)
}

/// What is said of all of it, places counted from the part's `low` end: a line for each reason, and
/// what grooves alike have at the same place as one place.
pub(super) fn said(mut all: Vec<Stays>, low: f64) -> Vec<String> {
    all.sort_by(|a, b| a.along[0].total_cmp(&b.along[0]).then(a.along[1].total_cmp(&b.along[1])));
    let tenth = |v: f64| num((v * 10.0).round() / 10.0 + 0.0);
    let line = |why: Why, words: &str| {
        let mut places: Vec<[f64; 2]> = Vec::new();
        for one in all.iter().filter(|one| one.why == why) {
            match places.last_mut().filter(|last| one.along[0] <= last[1]) {
                Some(last) => last[1] = last[1].max(one.along[1]),
                None => places.push(one.along),
            }
        }
        let most = all.iter().filter(|one| one.why == why).map(|one| one.by).fold(0.0, f64::max);
        let [from, to] = [places.first()?[0], places.last()?[1]].map(|x| tenth(x - low));
        let place = if from == to { format!("at {from} mm") } else { format!("from {from} to {to} mm") };
        let many = if places.len() > 1 { format!("in {} places ", places.len()) } else { String::new() };
        Some(format!("Up to {} mm is left {many}{place}: {words}", num(((most - 0.01) * 10.0).ceil() / 10.0)))
    };
    [line(Why::Deeper, "the part is deeper there than its grooves."), line(Why::TooWide, "no mill of this step comes down there. A narrower one after the others may.")].into_iter().flatten().collect()
}
