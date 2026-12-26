//! What a file, as it is written, leaves on the faces its step was to go
//! over: any moves of a ball held against the part, whatever laid them.
//!
//! The faces themselves are looked at, in places a quarter of a pass apart,
//! and at each it is asked how far the nearest the ball comes to it is. That
//! is the material left there, measured square to the face, with no map
//! between: it hangs on no cell, and a steep face is looked at as closely as a
//! level one. A ridge's top may lie between two places: one of a pass left out
//! is told up to a quarter lower than it is. What the ball could not have reached is passed over: it is no
//! fault of the passes ([`Why`]). Where everything is gone over, upright walls
//! are asked in the same way where the tool comes beside them ([`super::walls`]).

use crate::finish::left::{others, why, Why};
use crate::finish::measure::Swept;
use crate::finish::passes::Asked;
use crate::finish::surface::Surface;
use crate::finish::walls::{height, walls, way_out};
use crate::model::Triangle;
use crate::toolpath::P3;

/// The most places looked at in one step's faces: over more surface than that
/// they lie further apart.
const MOST_PLACES: f64 = 1_500_000.0;

/// The moves are taken by strips of the part, about so many to a strip, so
/// that what is kept of them at once has a bound.
const MOVES: usize = 200_000;

/// A place more is left at than was allowed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub at: P3,
    /// The way the face looks there, up, or of a wall level and out of the part.
    pub normal: P3,
    /// How much is left, mm, square to the face: the ball's diameter where it
    /// is that or more.
    pub left: f64,
    /// How much of the face the place stands for, seen from above, mm², and of a
    /// wall of the material left on it.
    pub area: f64,
}

/// How far apart passes are laid for a ridge, about, mm.
fn apart(radius: f64, ridge: f64) -> f64 {
    let ridge = ridge.min(radius);
    2.0 * (2.0 * radius * ridge - ridge * ridge).sqrt()
}

/// Every place of the faces `asked` for that the moves could have cut and on
/// which more than `allowed` is left. The moves are of the ball's tip, in the
/// frame of the part.
pub fn looked(asked: &Asked, moves: &[(P3, P3)], allowed: f64, mut each: impl FnMut(Place)) {
    let (Some(surface), Some(others)) = (Surface::new(asked), others(asked.part)) else { return };
    let mut faces: Vec<(&Triangle, P3)> = asked.part.iter().zip(&surface.faces).filter_map(|(t, face)| Some((t, (*face)?))).collect();
    faces.extend(walls(&surface));
    let apart = apart(asked.radius, asked.ridge);
    let area: f64 = faces.iter().map(|(t, n)| across(t, along(*n)).abs()).sum();
    let every = (apart / 4.0).max((area / MOST_PLACES).sqrt());

    // Strips along the longer side of the faces.
    let span = |k: usize| {
        let of = || faces.iter().flat_map(|(t, _)| t.iter().map(|p| p[k]));
        (of().fold(f64::INFINITY, f64::min), of().fold(f64::NEG_INFINITY, f64::max))
    };
    let spans = [span(0), span(1)];
    let k = usize::from(spans[1].1 - spans[1].0 > spans[0].1 - spans[0].0);
    let (low, high) = spans[k];
    if low > high {
        return;
    }
    let strips = moves.len().div_ceil(MOVES).max(1);
    let edge = |i: usize| match i {
        0 => f64::NEG_INFINITY,
        i if i == strips => f64::INFINITY,
        i => low + (high - low) * i as f64 / strips as f64,
    };
    let radius = asked.radius + asked.tolerance;
    for strip in 0..strips {
        let (from, to) = (edge(strip), edge(strip + 1));
        // What comes near enough to a place to be asked of it.
        let by = 4.0 * asked.radius;
        let mut swept = Swept::new(asked.radius, 2.0 * apart);
        for (a, b) in moves.iter().filter(|(a, b)| a[k].max(b[k]) >= from - by && a[k].min(b[k]) <= to + by) {
            swept.add(&[*a, *b]);
        }
        let mut last = 0;
        for (t, face) in &faces {
            if t.iter().all(|p| p[k] < from) || t.iter().all(|p| p[k] >= to) {
                continue;
            }
            let d = along(*face);
            let wall = face[2] == 0.0;
            let seen = every * every / face[d].abs() * if wall { 1.0 / height(t) } else { face[2] };
            places(t, *face, d, every, |p| {
                if p[k] < from || p[k] >= to || !surface.in_bound([p[0], p[1]]) {
                    return;
                }
                if wall {
                    // From which side is asked where neither is known to do.
                    let near = |side: f64, last: &mut usize| swept.within_beside(p, [p[0] + side * radius * face[0], p[1] + side * radius * face[1]], allowed, last);
                    if near(1.0, &mut last) || near(-1.0, &mut last) {
                        return;
                    }
                    let Some(normal) = way_out(&surface, p, *face) else { return };
                    let left = swept.left_beside(p);
                    if left > allowed {
                        each(Place { at: p, normal, left, area: seen * left });
                    }
                    return;
                }
                let axis = [p[0] + radius * face[0], p[1] + radius * face[1]];
                if swept.within(p, axis, allowed, &mut last) {
                    return;
                }
                let left = swept.left_round(p);
                if left > allowed && why(&surface, &others, p, *face) == Why::Rough {
                    each(Place { at: p, normal: *face, left, area: seen });
                }
            });
        }
    }
}

/// The axis a face looks along the most.
pub(super) fn along(n: P3) -> usize {
    (0..3).max_by(|&i, &j| n[i].abs().total_cmp(&n[j].abs())).unwrap_or(2)
}

/// The area of a triangle seen along the axis `d`, with a sign.
fn across(t: &Triangle, d: usize) -> f64 {
    let (i, j) = ((d + 1) % 3, (d + 2) % 3);
    ((t[1][i] - t[0][i]) * (t[2][j] - t[0][j]) - (t[1][j] - t[0][j]) * (t[2][i] - t[0][i])) / 2.0
}

/// The places of a triangle, facing `n`, on the lines of a grid `every` apart
/// that runs through all the part, seen along the axis `d`: so a face of many
/// slivers is looked at as closely as one of few triangles, and no closer.
pub(super) fn places(t: &Triangle, n: P3, d: usize, every: f64, mut each: impl FnMut(P3)) {
    let (i, j) = ((d + 1) % 3, (d + 2) % 3);
    let (low, high) = t.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), p| (l.min(p[j]), h.max(p[j])));
    // Off the round numbers, where a part's edges and the passes lie.
    const OFF: f64 = 0.377;
    let first = |v: f64| (v / every - OFF).ceil();
    let at = |line: f64| (line + OFF) * every;
    let mut line = first(low);
    while at(line) < high {
        let v = at(line);
        let (mut from, mut to) = (f64::INFINITY, f64::NEG_INFINITY);
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            if (a[j] <= v) != (b[j] <= v) {
                let u = a[i] + (v - a[j]) / (b[j] - a[j]) * (b[i] - a[i]);
                (from, to) = (from.min(u), to.max(u));
            }
        }
        let mut place = first(from);
        while from <= to && at(place) < to {
            let mut p = [0.0; 3];
            (p[i], p[j]) = (at(place), v);
            p[d] = t[0][d] - (n[i] * (p[i] - t[0][i]) + n[j] * (p[j] - t[0][j])) / n[d];
            each(p);
            place += 1.0;
        }
        line += 1.0;
    }
}
