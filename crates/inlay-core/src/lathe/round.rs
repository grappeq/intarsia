//! Where a part is round about the bar's axis, asked of its triangles.

use std::f64::consts::TAU;

use super::outline::{settled, Outline};
use crate::model::Triangle;

/// How far inside the outline the part may stand and still count as on it.
const WITHIN: f64 = 0.05;
/// How much of the turn it must stand there for.
const SHARE: f64 = 0.1;
/// Places asked are never further apart than this.
const APART: f64 = 0.25;
/// Stretches between the triangles' corners shorter than this are not asked one
/// by one, but every [`BETWEEN`].
const SHORT: f64 = 0.01;
const BETWEEN: f64 = 0.05;
/// How near a change is found where no corner of a triangle marks it.
const FOUND: f64 = 0.002;

/// A stretch along the bar over which the part is round, or is not.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoundStretch {
    pub from: f64,
    pub to: f64,
    /// Whether the part stands within 0.05 mm of its outline over a tenth of the
    /// turn or more, or over the share of it that is asked for.
    pub round: bool,
}

/// Where the part is round, from its low end to its other. A gap in the part is
/// in no stretch. `outline` is that of the same triangles.
///
/// It is asked between the triangles' corners, every 0.25 mm at least. A change
/// between two places asked is found by halving, and lies at a corner where there
/// is one: a shoulder is met to the bit. What is shorter than 0.01 mm along the
/// bar may be missed.
pub fn round_along(triangles: &[Triangle], outline: &Outline) -> Vec<RoundStretch> {
    round_for(triangles, outline, SHARE)
}

/// The same with another `share` of the turn, 0 to 1, for which it must stand on its outline.
pub fn round_for(triangles: &[Triangle], outline: &Outline, share: f64) -> Vec<RoundStretch> {
    let is_round = |near: &[&Triangle], outline: &Outline, x: f64| Some(share_at(near, outline, x)? >= share);
    let mut triangles = settled(triangles);
    triangles.retain(|t| least(t) < most(t));
    triangles.sort_by(|a, b| least(a).total_cmp(&least(b)));
    let mut corners: Vec<f64> = triangles.iter().flatten().map(|p| p[0]).collect();
    corners.sort_by(f64::total_cmp);
    corners.dedup();
    let places = asked(&corners);
    let (Some(first), Some(end)) = (corners.first(), corners.last()) else { return Vec::new() };

    // Those that reach over from one place asked to the next.
    let mut near: Vec<&Triangle> = Vec::new();
    let mut rest = triangles.iter().peekable();
    let mut out = Vec::new();
    let (mut from, mut was) = (*first, None);
    for i in 0..places.len() {
        let (here, next) = (places[i], places.get(i + 1).copied().unwrap_or(places[i]));
        near.retain(|t| most(t) >= here);
        while let Some(t) = rest.next_if(|t| least(t) <= next) {
            if most(t) >= here {
                near.push(t);
            }
        }
        if i == 0 {
            was = is_round(&near, outline, here);
        }
        let mut lo = here;
        // More than one change may lie between two places: each found is gone on from.
        while is_round(&near, outline, next) != was {
            let mut hi = next;
            while hi - lo > FOUND {
                let middle = (lo + hi) / 2.0;
                if is_round(&near, outline, middle) == was {
                    lo = middle;
                } else {
                    hi = middle;
                }
            }
            let at = corners.get(corners.partition_point(|x| *x < lo)).copied().filter(|x| *x <= hi).unwrap_or(hi);
            ends_at(&mut out, from, at, was);
            (from, was, lo) = (at, is_round(&near, outline, hi), hi);
        }
    }
    ends_at(&mut out, from, *end, was);
    out
}

/// The least share of the turn, 0 to 1, over which the part stands within 0.05 mm of its `outline`,
/// anywhere from one place along the bar to another. None where no place there could be asked.
pub fn least_round(triangles: &[Triangle], outline: &Outline, from: f64, to: f64) -> Option<f64> {
    let mut triangles = settled(triangles);
    triangles.retain(|t| least(t) < most(t) && most(t) >= from && least(t) <= to);
    triangles.sort_by(|a, b| least(a).total_cmp(&least(b)));
    let mut corners: Vec<f64> = triangles.iter().flatten().map(|p| p[0]).filter(|x| (from..=to).contains(x)).chain([from, to]).collect();
    corners.sort_by(f64::total_cmp);
    corners.dedup();
    let mut near: Vec<&Triangle> = Vec::new();
    let mut rest = triangles.iter().peekable();
    let shares = asked(&corners).into_iter().map(|x| {
        near.retain(|t| most(t) >= x);
        near.extend(std::iter::from_fn(|| rest.next_if(|t| least(t) <= x)).filter(|t| most(t) >= x));
        share_at(&near, outline, x).unwrap_or(0.0)
    });
    shares.reduce(f64::min)
}

/// Adds a stretch. A place asked right on a corner may be given the wrong side of
/// it, and leaves a stretch of no length, which is none.
fn ends_at(out: &mut Vec<RoundStretch>, from: f64, to: f64, round: Option<bool>) {
    let Some(round) = round.filter(|_| to > from) else { return };
    match out.last_mut() {
        Some(last) if last.to == from && last.round == round => last.to = to,
        _ => out.push(RoundStretch { from, to, round }),
    }
}

fn least(t: &Triangle) -> f64 {
    t[0][0].min(t[1][0]).min(t[2][0])
}

fn most(t: &Triangle) -> f64 {
    t[0][0].max(t[1][0]).max(t[2][0])
}

/// The places asked: none on a corner of a triangle.
fn asked(corners: &[f64]) -> Vec<f64> {
    let mut places: Vec<f64> = Vec::new();
    for w in corners.windows(2) {
        let long = w[1] - w[0];
        if long >= SHORT {
            let parts = (long / APART).ceil();
            places.extend((0..parts as usize).map(|i| w[0] + long * (i as f64 + 0.5) / parts));
        } else if places.last().is_none_or(|p| w[0] - p >= BETWEEN) {
            places.push(w[0] + long / 2.0);
        }
    }
    places
}

/// How much of the turn the part stands on its outline for at `x`, 0 to 1; None where there is no part.
fn share_at(triangles: &[&Triangle], outline: &Outline, x: f64) -> Option<f64> {
    let radius = outline.at(x);
    if radius <= 0.0 {
        return None;
    }
    let ring = radius - WITHIN;
    if ring <= 0.0 {
        return Some(1.0);
    }
    let mut arcs: Vec<[f64; 2]> = Vec::new();
    for t in triangles {
        let mut ends = [[0.0; 2]; 2];
        let mut n = 0;
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            if (a[0] < x) != (b[0] < x) {
                let share = (x - a[0]) / (b[0] - a[0]);
                ends[n.min(1)] = [a[1] + (b[1] - a[1]) * share, a[2] + (b[2] - a[2]) * share];
                n += 1;
            }
        }
        if n == 2 {
            outside(ends, ring, &mut arcs);
        }
    }
    arcs.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let (mut sum, mut reached) = (0.0, 0.0f64);
    for [from, to] in arcs {
        sum += (to - from.max(reached)).max(0.0);
        reached = reached.max(to);
    }
    Some(sum / TAU)
}

/// The directions in which a line cut from the part lies outside the circle
/// `ring`, as arcs within 0 to a whole turn.
fn outside([p, q]: [[f64; 2]; 2], ring: f64, arcs: &mut Vec<[f64; 2]>) {
    let d = [q[0] - p[0], q[1] - p[1]];
    let square = d[0] * d[0] + d[1] * d[1];
    let along = p[0] * d[0] + p[1] * d[1];
    let over = p[0] * p[0] + p[1] * p[1] - ring * ring;
    let root = along * along - square * over;
    if square == 0.0 {
        return;
    }
    let mut parts = vec![[0.0, 1.0]];
    if root > 0.0 {
        let root = root.sqrt();
        parts = vec![[0.0, ((-along - root) / square).min(1.0)], [((-along + root) / square).max(0.0), 1.0]];
    }
    for [s, t] in parts.into_iter().filter(|[s, t]| t > s) {
        let at = |s: f64| [p[0] + d[0] * s, p[1] + d[1] * s];
        let (a, b) = (at(s), at(t));
        let from = a[1].atan2(a[0]);
        let by = (a[0] * b[1] - a[1] * b[0]).atan2(a[0] * b[0] + a[1] * b[1]);
        let from = (from + by.min(0.0)).rem_euclid(TAU);
        let to = from + by.abs();
        arcs.push([from, to.min(TAU)]);
        if to > TAU {
            arcs.push([0.0, to - TAU]);
        }
    }
}
