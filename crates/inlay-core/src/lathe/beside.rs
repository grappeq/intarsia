//! A cylinder of a part that lies along the bar beside its axis: what a part
//! that is not on the axis is told by.

use std::collections::{HashMap, HashSet};
use std::f64::consts::{PI, TAU};

use crate::geom::length;
use crate::model::Triangle;

/// How straight along the bar a face lies, mm: its corners seen along the bar
/// are no further than this from one line.
const STRAIGHT: f64 = 1e-4;
/// How near two corners are one, seen along the bar, mm.
const ONE: f64 = 1e-3;
/// The most and the least two faces of a cylinder side by side turn from one
/// another, radians: ten sides and more.
const BEND: [f64; 2] = [0.005, 0.65];
/// How near the middles that two pairs of faces have are one, mm.
const NEAR: f64 = 0.05;
/// How much of the turn has to be of the cylinder.
const SHARE: f64 = 0.1;
/// By how much less than half the turn a cylinder may be away in one piece and still goes round its
/// middle, radians: a strap's round end is just half of one, and does not.
const LESS: f64 = 0.05;
/// How near the axis the middle of any of them counts, mm. A part one cylinder of which lies within
/// 0.05 mm of its outline for a tenth of the turn is turned, and that is so up to 1.02 mm off. There
/// the rounding of a corner is not told from half a cylinder with something beside it, and it is
/// rather said for nothing than not: a box on the axis so rounded that it is nearly round is said to
/// lie off it.
const TURNED: f64 = 1.1;
/// Less than this along the bar is no place, mm.
const SHORT: f64 = 0.01;

/// How far off the axis the middle of the largest cylinder of the part lies that
/// runs along the bar somewhere from `from` to `to`, mm. A hole is none, and neither
/// is the rounding of a corner far off the axis: its middle is not the part's. None where the part has
/// no such cylinder.
pub fn beside_the_axis(triangles: &[Triangle], from: f64, to: f64) -> Option<f64> {
    // A mesh whose triangles all look inwards is one turned inside out.
    let inside_out = triangles.iter().map(volume).sum::<f64>() < 0.0;
    let cell = |p: [f64; 2]| p.map(|v| (v / ONE).round() as i64);
    // Each once: a face of a cylinder is two triangles or more.
    let mut seen = HashSet::new();
    let lying: Vec<Lying> = triangles.iter().filter_map(|t| face(t, from, to)).collect();
    let mut faces: Vec<[[f64; 2]; 2]> = lying.iter().map(|one| one.line).collect();
    faces.iter_mut().filter(|_| inside_out).for_each(|line| line.reverse());
    faces.retain(|line| seen.insert(line.map(cell)));
    // Side by side: one ends where the next begins, the part to its left.
    let mut begins: HashMap<[i64; 2], Vec<usize>> = HashMap::new();
    for (i, face) in faces.iter().enumerate() {
        begins.entry(cell(face[0])).or_default().push(i);
    }
    // Of each pair its circle and its corners.
    let mut pairs: Vec<(Circle, [[f64; 2]; 3])> = Vec::new();
    for a in &faces {
        let [cy, cz] = cell(a[1]);
        let next = (-1..=1).flat_map(|i| (-1..=1).map(move |j| [cy + i, cz + j])).filter_map(|c| begins.get(&c)).flatten();
        for b in next.map(|i| &faces[*i]).filter(|b| near(a[1], b[0], ONE)) {
            pairs.extend(middle(a[0], a[1], b[1]).map(|circle| (circle, [a[0], a[1], b[1]])));
        }
    }
    // The largest: of all with as much of the turn as counts that are the part's own.
    let mut most: Option<Circle> = None;
    let mut not: Vec<Circle> = Vec::new();
    for (one, _) in &pairs {
        let (at, radius, _) = *one;
        let asked = |(middle, r, _): &Circle| near(*middle, at, ONE) && (r - radius).abs() < ONE;
        if most.is_some_and(|most| radius <= most.1 + NEAR) || not.iter().any(asked) {
            continue;
        }
        let same = || pairs.iter().filter(|((middle, r, _), _)| near(*middle, at, NEAR) && (r - radius).abs() < NEAR);
        let enough = same().map(|((.., turn), _)| turn).sum::<f64>() >= SHARE * TAU;
        let own = || near(at, [0.0; 2], TURNED) || goes_round(at, same().flat_map(|(_, corners)| corners)) || alone(&lying, at, radius);
        if enough && own() {
            most = Some(*one);
        } else if enough {
            not.push(*one);
        }
    }
    most.map(|([y, z], ..)| length(y, z))
}

/// Whether the cylinder is somewhere along the bar where no face of the part lies further out from
/// its middle: there it is the part, however little of the turn there is of it.
fn alone(lying: &[Lying], at: [f64; 2], radius: f64) -> bool {
    let out = |one: &Lying| one.line.map(|p| length(p[0] - at[0], p[1] - at[1]) - radius);
    let mut past: Vec<[f64; 2]> = lying.iter().filter(|one| out(one).iter().any(|far| *far > NEAR)).map(|one| one.span).collect();
    past.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let mut covered: Vec<[f64; 2]> = Vec::new();
    for [a, b] in past {
        match covered.last_mut() {
            Some(last) if a <= last[1] + SHORT => last[1] = last[1].max(b),
            _ => covered.push([a, b]),
        }
    }
    let its = lying.iter().filter(|one| out(one).iter().all(|far| far.abs() < NEAR)).map(|one| one.span);
    its.filter(|[a, b]| b - a > SHORT).any(|[a, b]| !covered.iter().any(|[c, d]| *c <= a + SHORT && *d >= b - SHORT))
}

/// Whether what there is of a cylinder, by its corners, goes round its middle: less than half the
/// turn is away in one piece. Of a bar with flats on it that is so, of a rounded corner it is not.
fn goes_round<'a>(at: [f64; 2], corners: impl Iterator<Item = &'a [f64; 2]>) -> bool {
    let mut angles: Vec<f64> = corners.map(|p| (p[1] - at[1]).atan2(p[0] - at[0])).collect();
    angles.sort_by(f64::total_cmp);
    let (Some(first), Some(last)) = (angles.first(), angles.last()) else { return false };
    let away = angles.windows(2).map(|w| w[1] - w[0]).fold(first + TAU - last, f64::max);
    away < PI - LESS
}

fn near(a: [f64; 2], b: [f64; 2], within: f64) -> bool {
    length(a[0] - b[0], a[1] - b[1]) < within
}

/// A triangle that lies along the bar.
struct Lying {
    /// It as it is seen from the bar's end, the part to its left.
    line: [[f64; 2]; 2],
    /// From where to where along the bar it is, of the stretch.
    span: [f64; 2],
}

/// The triangle as it lies along the bar. None for one that does not, or is not in the stretch.
fn face(t: &Triangle, from: f64, to: f64) -> Option<Lying> {
    let xs = t.map(|p| p[0]);
    let (low, high) = (xs[0].min(xs[1]).min(xs[2]), xs[0].max(xs[1]).max(xs[2]));
    if !(low < to && high > from) {
        return None;
    }
    let seen = t.map(|p| [p[1], p[2]]);
    let far = |i: usize, j: usize| length(seen[i][0] - seen[j][0], seen[i][1] - seen[j][1]);
    let (i, j) = [(0, 1), (1, 2), (2, 0)].into_iter().reduce(|a, b| if far(b.0, b.1) > far(a.0, a.1) { b } else { a })?;
    let (long, k) = (far(i, j), 3 - i - j);
    if long < ONE {
        return None;
    }
    let along = [(seen[j][0] - seen[i][0]) / long, (seen[j][1] - seen[i][1]) / long];
    let off = (seen[k][0] - seen[i][0]) * along[1] - (seen[k][1] - seen[i][1]) * along[0];
    if off.abs() > STRAIGHT {
        return None;
    }
    // The way out of the part, across the bar.
    let (u, v) = ([0, 1, 2].map(|a| t[1][a] - t[0][a]), [0, 1, 2].map(|a| t[2][a] - t[0][a]));
    let out = [u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    // The way out is to the right of a line with the part to its left.
    let right = out[0] * along[1] - out[1] * along[0];
    let line = if right > 0.0 { [seen[i], seen[j]] } else { [seen[j], seen[i]] };
    Some(Lying { line, span: [low.max(from), high.min(to)] })
}

/// Six times what a triangle adds to the part's volume, less than 0 where it
/// looks towards the place all is counted from.
fn volume([a, b, c]: &Triangle) -> f64 {
    a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])
}

/// The middle of a circle, its radius, and how much of the turn is of it.
type Circle = ([f64; 2], f64, f64);

/// The middle of the circle through three points in order round it, its radius,
/// and how much of the turn the two lines between them are. None where they are
/// of no cylinder, or of a hole, round which the part lies on the outside.
fn middle(p: [f64; 2], s: [f64; 2], q: [f64; 2]) -> Option<Circle> {
    let (a, b) = ([s[0] - p[0], s[1] - p[1]], [q[0] - s[0], q[1] - s[1]]);
    let cross = a[0] * b[1] - a[1] * b[0];
    let bend = cross.atan2(a[0] * b[0] + a[1] * b[1]);
    if !(BEND[0]..=BEND[1]).contains(&bend) {
        return None;
    }
    // Where the lines square to both in their middles meet.
    let share = ((b[0] + a[0]) * b[0] + (b[1] + a[1]) * b[1]) / (2.0 * cross);
    let at = [p[0] + a[0] / 2.0 - a[1] * share, p[1] + a[1] / 2.0 + a[0] * share];
    let radius = length(at[0] - s[0], at[1] - s[1]);
    Some((at, radius, bend))
}
