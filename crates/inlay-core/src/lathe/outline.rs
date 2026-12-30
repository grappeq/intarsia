//! The outline of a part: how far it reaches from the bar's axis at each place
//! along it, all the way round.
//!
//! **Only the edges of the triangles matter.** A triangle cut across at one place
//! is a straight line, and the point of a line furthest from the axis is one of
//! its ends, which lie on the triangle's edges. So the outline is the highest of
//! the edges' radii, worked out and not sampled.
//!
//! **An edge that leans round the axis** has a radius that is a hyperbola along
//! the bar, sagging between its ends. It is stood in for by chords, whose ends
//! are on the curve. The curve bends upwards everywhere, so a chord is never
//! under it: the outline is never inside the triangles. How far a chord stands
//! over the curve is worked out at the place where that is most ([`chords`]), and
//! it is cut in two until it is [`SAG`] at most.

use std::collections::HashSet;

use super::chain::{along, envelope, joined, pieces, steps, values, At, Which};
use crate::geom::length;
use crate::model::Triangle;
use crate::toolpath::P3;

/// How far the outline may stand over the triangles.
const SAG: f64 = 0.0005;
/// Places along the bar nearer to one another than this are one place. A
/// shoulder's corners come out of the reader and of the turning into the bar with
/// the last digits not the same, and it must stay upright.
const ONE_PLACE: f64 = 1e-5;
/// No more than this is drawn together to one place, however close the corners
/// follow one another.
const DRAWN: f64 = 1e-4;

/// How far a part reaches from the axis at each place along the bar.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Outline {
    /// From the part's low end to its other, at 0 before and after it.
    points: Vec<At>,
}

/// A corner of an outline: a place along the bar with the radius just before it
/// and just after. The two differ at a shoulder and at the part's ends.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corner {
    pub x: f64,
    pub before: f64,
    pub after: f64,
}

impl Outline {
    /// The outline of a part's triangles, X along the bar and Y and Z from its
    /// axis. Where the part has a gap along X it is 0.
    pub fn of(triangles: &[Triangle]) -> Outline {
        let mut lines = Vec::new();
        let mut upright = Vec::new();
        let mut seen = HashSet::new();
        for t in settled(triangles) {
            for [p, q] in [[t[0], t[1]], [t[1], t[2]], [t[2], t[0]]] {
                let [p, q] = if p <= q { [p, q] } else { [q, p] };
                if !seen.insert([p, q].map(|p| p.map(f64::to_bits))) {
                    continue;
                }
                if p[0] == q[0] {
                    upright.push([p[0], out_of(p).max(out_of(q))]);
                } else {
                    chords(p, q, &mut lines);
                }
            }
        }
        let first = joined(&envelope(&lines, Which::Highest));
        // An upright face always meets others at its rim, unless the mesh is open
        // there. Then it is given the thickness of one place, not left out.
        upright.retain(|[x, r]| *r > values(&first, *x).fold(0.0, f64::max) + 1e-6);
        if upright.is_empty() {
            return Outline { points: first };
        }
        lines.extend(upright.iter().map(|[x, r]| [[x - ONE_PLACE / 2.0, *r], [x + ONE_PLACE / 2.0, *r]]));
        Outline { points: joined(&envelope(&lines, Which::Highest)) }
    }

    /// The outline of a plain round bar.
    pub fn bar(from: f64, to: f64, radius: f64) -> Outline {
        Outline::of_lines(&[[[from, radius], [to, radius]]])
    }

    pub(super) fn of_lines(lines: &[[At; 2]]) -> Outline {
        Outline { points: joined(&envelope(lines, Which::Highest)) }
    }

    pub(super) fn of_points(points: Vec<At>) -> Outline {
        Outline { points }
    }

    /// Its points in order along the bar, each a place and a radius, with straight
    /// pieces between them. Two at one place are an upright step.
    pub fn points(&self) -> &[[f64; 2]] {
        &self.points
    }

    /// Where it begins and ends along the bar; None with no part.
    pub fn ends(&self) -> Option<(f64, f64)> {
        Some((self.points.first()?[0], self.points.last()?[0]))
    }

    /// The radius at a place: the greater one at an upright step, 0 past the ends.
    pub fn at(&self, x: f64) -> f64 {
        values(&self.points, x).fold(0.0, f64::max)
    }

    /// Grown by what is left for the finish: outwards by `by`, and by as much both
    /// ways along the bar, so that a shoulder keeps it too. On a slope that is
    /// more, square to the surface: 1.41 times as much at 45 degrees. A gap in the
    /// part stays one, less `by` at each side.
    pub fn grown(&self, by: f64) -> Outline {
        let by = by.max(0.0);
        let mut lines = Vec::new();
        for [a, b] in pieces(&self.points) {
            if a[1] <= 0.0 && b[1] <= 0.0 {
                continue;
            }
            // The upper side of what a square of twice `by` sweeps along the piece.
            let at = |p: At, x: f64| [p[0] + x, p[1] + by];
            if b[1] >= a[1] {
                lines.extend([[at(a, -by), at(b, -by)], [at(b, -by), at(b, by)]]);
            } else {
                lines.extend([[at(a, -by), at(a, by)], [at(a, by), at(b, by)]]);
            }
        }
        Outline::of_lines(&lines)
    }

    /// The further out of the two at each place.
    pub fn with(&self, other: &Outline) -> Outline {
        let lines: Vec<[At; 2]> = pieces(&self.points).chain(pieces(&other.points)).filter(|[a, b]| a[1] > 0.0 || b[1] > 0.0).collect();
        Outline::of_lines(&lines)
    }

    /// Itself from one place to another, and `other` before and after that.
    pub fn between(&self, from: f64, to: f64, other: &Outline) -> Outline {
        let cut = |outline: &Outline, from: f64, to: f64| -> Vec<[At; 2]> {
            let within = pieces(&outline.points).map(|line| [line[0][0].max(from), line[1][0].min(to)].map(|x| [x, along(&line, x)]));
            within.filter(|[a, b]| b[0] > a[0] && (a[1] > 0.0 || b[1] > 0.0)).collect()
        };
        let mut lines = cut(other, f64::NEG_INFINITY, from);
        lines.extend(cut(self, from, to));
        lines.extend(cut(other, to, f64::INFINITY));
        Outline::of_lines(&lines)
    }

    /// The furthest it reaches from one place to another, 0 where it is not.
    pub fn furthest(&self, from: f64, to: f64) -> f64 {
        let within = self.points.iter().filter(|p| (from..=to).contains(&p[0])).map(|p| p[1]);
        within.chain([self.at(from), self.at(to)]).fold(0.0, f64::max)
    }

    /// Its corners, for the ends of a stretch to be picked from: its two ends, its
    /// shoulders, and where it bends. A rounding is made of many short pieces, and
    /// has a corner only where it begins and ends.
    pub fn corners(&self) -> Vec<Corner> {
        corners(&self.points)
    }

    /// Its upright steps: the place, the radius just before and just after.
    pub(super) fn steps(&self) -> impl Iterator<Item = (f64, f64, f64)> + '_ {
        steps(&self.points)
    }
}

/// The corners of a chain: see [`Outline::corners`].
pub(super) fn corners(points: &[At]) -> Vec<Corner> {
    let kept = thinned(points, 0.01);
    let turn = |i: usize| -> f64 {
        let [a, b] = [[kept[i - 1], kept[i]], [kept[i], kept[i + 1]]].map(|[p, q]| (q[1] - p[1]).atan2(q[0] - p[0]));
        b - a
    };
    let long = |i: usize| length(kept[i + 1][0] - kept[i][0], kept[i + 1][1] - kept[i][1]);
    let last = kept.len().saturating_sub(1);
    // A bend of a rounding cut into chords: the rounding that would stand there is
    // nowhere further from the chords than a reader's may be. 0 for any other.
    let facet = |i: usize| -> f64 {
        if i == 0 || i == last {
            return 0.0;
        }
        let bend = turn(i);
        let sagitta = long(i - 1).min(long(i)) * bend.abs() / 8.0;
        if bend.abs() < 0.6 && sagitta <= 0.025 { bend } else { 0.0 }
    };
    let corner = |i: usize| {
        if i == 0 || i == last {
            return true;
        }
        if turn(i).abs() < 0.035 {
            return false;
        }
        // Within a rounding there is another such bend on both sides. The
        // rounding's last chord ends at a corner of its own, and is no longer than
        // the one before it.
        let [low, high] = [i - 1, i + 1].map(|j| facet(i) * facet(j) > 0.0);
        let within = (low && high) || (low && long(i) <= 1.2 * long(i - 1)) || (high && long(i - 1) <= 1.2 * long(i));
        !within
    };
    let mut found: Vec<Corner> = Vec::new();
    for i in (0..kept.len()).filter(|i| corner(*i)) {
        let [x, r] = kept[i];
        match found.last_mut() {
            Some(at) if at.x == x => at.after = r,
            _ => found.push(Corner { x, before: r, after: r }),
        }
    }
    found
}

/// The chain with the points left out that it passes within `near` of.
fn thinned(points: &[At], near: f64) -> Vec<At> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let mut keep = vec![false; points.len()];
    keep[0] = true;
    keep[points.len() - 1] = true;
    let mut open = vec![(0, points.len() - 1)];
    while let Some((a, b)) = open.pop() {
        let ([x0, r0], [x1, r1]) = (points[a], points[b]);
        let (dx, dr) = (x1 - x0, r1 - r0);
        let square = dx * dx + dr * dr;
        let far = |p: &At| {
            let t = if square > 0.0 { (((p[0] - x0) * dx + (p[1] - r0) * dr) / square).clamp(0.0, 1.0) } else { 0.0 };
            length(p[0] - x0 - t * dx, p[1] - r0 - t * dr)
        };
        let most = (a + 1..b).map(|i| (i, far(&points[i]))).fold((a, near), |most, at| if at.1 > most.1 { at } else { most });
        if most.0 > a {
            keep[most.0] = true;
            open.extend([(a, most.0), (most.0, b)]);
        }
    }
    points.iter().zip(keep).filter(|(_, keep)| *keep).map(|(p, _)| *p).collect()
}

fn out_of(p: P3) -> f64 {
    length(p[1], p[2])
}

/// The triangles with places along the bar that are one drawn together, to the
/// bit. One with a corner that is no number is left out, as the model does.
pub(super) fn settled(triangles: &[Triangle]) -> Vec<Triangle> {
    let mut out: Vec<Triangle> = triangles.iter().filter(|t| t.iter().flatten().all(|v| v.is_finite())).copied().collect();
    let mut places: Vec<f64> = out.iter().flatten().map(|p| p[0]).collect();
    places.sort_by(f64::total_cmp);
    places.dedup();
    let mut to = places.clone();
    for i in 1..places.len() {
        if places[i] - places[i - 1] <= ONE_PLACE && places[i] - to[i - 1] <= DRAWN {
            to[i] = to[i - 1];
        }
    }
    for p in out.iter_mut().flatten() {
        p[0] = to[places.partition_point(|x| *x < p[0])];
    }
    out
}

/// The radius along an edge as chords, none more than [`SAG`] over the curve.
fn chords(p: P3, q: P3, lines: &mut Vec<[At; 2]>) {
    let (dy, dz) = (q[1] - p[1], q[2] - p[2]);
    let long = length(dy, dz);
    if long == 0.0 {
        lines.push([[p[0], out_of(p)], [q[0], out_of(q)]]);
        return;
    }
    // Seen along the bar the edge is a line at `near` from the axis. The radius
    // `w` along it from its nearest point is length(near, w).
    let start = (p[1] * dy + p[2] * dz) / long;
    let near = (p[1] * dz - p[2] * dy).abs() / long;
    let end = start + long;
    let radius = |w: f64| length(near, w);
    let place = |w: f64| p[0] + (q[0] - p[0]) * ((w - start) / long);
    let mut open = vec![([start, out_of(p)], [end, out_of(q)])];
    while let Some((a, b)) = open.pop() {
        // Furthest under the chord where the curve goes as steeply as it does.
        let steep = (b[1] - a[1]) / (b[0] - a[0]);
        let flat = (1.0 - steep * steep).max(0.0).sqrt();
        let w = if flat > 0.0 { near * steep / flat } else { 0.0 }.clamp(a[0], b[0]);
        let over = a[1] + steep * (w - a[0]) - radius(w);
        if over > SAG && w > a[0] && w < b[0] {
            let middle = [w, radius(w)];
            open.extend([(a, middle), (middle, b)]);
        } else {
            let at = |c: At| [if c[0] == start { p[0] } else if c[0] == end { q[0] } else { place(c[0]) }, c[1]];
            lines.push([at(a), at(b)]);
        }
    }
}
