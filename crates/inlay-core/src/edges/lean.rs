//! Whether a bevel or a rounding of a tilted part leans.
//!
//! A part that is not tilted lies as its file has it, and what is within
//! [`UPRIGHT`] of level there is level. A tilted one leans by what it was
//! turned by: a bevel round a boss 20 wide that leans by 0.4° has its rim
//! 0.14 mm higher on one side, and taken for level it is cut that much past
//! the model there. So in a tilted part an edge is level only within what a
//! hole there is upright within ([`crate::holes::upright_within`]).
//!
//! An edge leans by the most of:
//!
//! - its axis off upright, of a cone or a torus, or off level, of a cylinder;
//! - the slope of the line at its top and of the one at its foot;
//! - the part's top beside it off level, where that is nearly level;
//! - of a cylinder, how far round it its top line is from its highest line.

use std::collections::HashMap;

use super::{winding, SAME};
use crate::geom::length;
use crate::holes::{norm, unit, z_range, FaceKind, PartFace, Placing, Reading, UPRIGHT};
use crate::model::{Triangle, LEVEL};
use crate::toolpath::P3;

/// A triangle's side, the same whichever way round it is taken.
type Line = ([u64; 3], [u64; 3]);

fn line(a: P3, b: P3) -> Line {
    let (a, b) = (a.map(f64::to_bits), b.map(f64::to_bits));
    if a <= b { (a, b) } else { (b, a) }
}

/// Whether a nearly level triangle of the part is level: of a tilted part
/// within its limit, or with its corners at one height to the rounding of the
/// reader's numbers, which of a sliver says nothing of how it lies.
pub(super) fn level(placing: &Placing, t: &Triangle) -> bool {
    let (n, (low, high)) = (winding(t), z_range(std::slice::from_ref(t)));
    placing.upright >= UPRIGHT || high - low <= LEVEL || n[2].abs() >= placing.upright.cos() * norm(n)
}

/// How near level a line is to be the top or the foot of an edge that leans,
/// and not one of its ends, radians: tilted two ways at once, a line may slope
/// by more than [`UPRIGHT`] where neither of its faces does.
const NEARLY: f64 = 2.0 * UPRIGHT;

/// What tells whether the edges of a tilted part lean.
pub(super) struct Leaning<'a> {
    part: &'a [Triangle],
    placing: &'a Placing,
    /// The part's nearly level triangles and its nearly upright ones, by
    /// their sides.
    flats: HashMap<Line, Vec<usize>>,
    walls: HashMap<Line, Vec<usize>>,
}

/// An edge that leans.
pub(super) struct Lean {
    /// By how much, radians.
    pub by: f64,
    /// It goes from a nearly level top down to a nearly upright wall: a bevel
    /// or a rounding, whatever else is asked of one that is level.
    pub an_edge: bool,
}

impl<'a> Leaning<'a> {
    /// None for a part with no tilt: nothing of it is said to lean.
    pub fn of(reading: &Reading<'a>) -> Option<Leaning<'a>> {
        if reading.placing.upright >= UPRIGHT {
            return None;
        }
        let (mut flats, mut walls): (HashMap<Line, Vec<usize>>, HashMap<Line, Vec<usize>>) = Default::default();
        for (i, t) in reading.part.iter().enumerate() {
            let n = winding(t);
            let up = n[2].abs() / norm(n).max(1e-12);
            let kind = match up {
                _ if norm(n) <= 1e-12 => continue,
                _ if up >= UPRIGHT.cos() => &mut flats,
                _ if up <= UPRIGHT.sin() => &mut walls,
                _ => continue,
            };
            for k in 0..3 {
                kind.entry(line(t[k], t[(k + 1) % 3])).or_default().push(i);
            }
        }
        Some(Leaning { part: reading.part, placing: reading.placing, flats, walls })
    }

    /// How a face that may be an edge leans, from `top` down to `floor`, its
    /// triangles with their ways out: None where it does not, and for one
    /// with no line at its top, a dome or a cone to a point, which is no edge
    /// however it stands.
    pub fn lean(&self, face: &PartFace, triangles: &[(Triangle, P3, f64)], top: f64, floor: f64) -> Option<Lean> {
        let placing = self.placing;
        let within = placing.upright;
        // Its own outline: the sides no two of its triangles share.
        let mut sides: HashMap<Line, (usize, P3, P3)> = HashMap::new();
        for (t, _, _) in triangles {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                sides.entry(line(a, b)).or_insert((0, a, b)).0 += 1;
            }
        }
        sides.retain(|_, s| s.0 == 1);
        if !sides.values().any(|(_, a, b)| a[2].max(b[2]) >= top - SAME) {
            return None;
        }
        let mut most: f64 = 0.0;

        let axis = face.axis.map(|a| unit(placing.direction(a)));
        match (face.kind, axis) {
            (FaceKind::Cone | FaceKind::Torus, Some(d)) => most = most.max(length(d[0], d[1]).min(1.0).asin()),
            (FaceKind::Cylinder, Some(d)) => {
                most = most.max(d[2].abs().min(1.0).asin());
                if let (Some(at), Some(r)) = (face.at.map(|a| placing.point(a)), face.radius) {
                    most = most.max(off_the_top(triangles, d, at, r, within));
                }
            }
            _ => {}
        }

        // The lines at its top and at its foot: beside the part's top in its
        // upper half, beside a wall in its lower one, or at its very top or
        // foot. Of each its slope, where it is nearly level.
        let own = face.first..face.first + face.count;
        let beside = |map: &HashMap<Line, Vec<usize>>, s: &Line| -> Vec<usize> {
            map.get(s).into_iter().flatten().copied().filter(|i| !own.contains(i)).collect()
        };
        let middle = (top + floor) / 2.0;
        let (mut tops, mut feet): (Vec<(f64, f64)>, Vec<(f64, f64)>) = Default::default();
        let (mut flat, mut wall): (Vec<usize>, Vec<usize>) = Default::default();
        for (key, (_, a, b)) in &sides {
            let (long, rise) = (norm([b[0] - a[0], b[1] - a[1], b[2] - a[2]]), (b[2] - a[2]).abs());
            if long < 1e-9 || rise > (long * NEARLY.sin()).max(LEVEL) {
                continue;
            }
            let slope = if rise > LEVEL { (rise / long).min(1.0).asin() } else { 0.0 };
            if a[2] + b[2] > 2.0 * middle {
                let near = beside(&self.flats, key);
                if !near.is_empty() || a[2].min(b[2]) >= top - SAME {
                    tops.push((long, slope));
                }
                flat.extend(near);
            } else {
                let near = beside(&self.walls, key);
                if !near.is_empty() || a[2].max(b[2]) <= floor + SAME {
                    feet.push((long, slope));
                }
                wall.extend(near);
            }
        }
        // By its longer pieces: a short one is of the reader's rounding.
        for line in [&tops, &feet] {
            let longest = line.iter().map(|l| l.0).fold(0.0, f64::max);
            most = line.iter().filter(|l| l.0 >= longest / 2.0).map(|l| l.1).fold(most, f64::max);
        }

        // The part's top beside it, taken as one plane: a sliver of it says
        // little of how it lies, and counts for as little. In the order of
        // the triangles, so that the sum is the same each time.
        flat.sort_unstable();
        flat.dedup();
        let sum = flat.iter().fold([0.0; 3], |sum: P3, &i| {
            let n = winding(&self.part[i]);
            let s = n[2].signum();
            [sum[0] + s * n[0], sum[1] + s * n[1], sum[2] + s * n[2]]
        });
        if norm(sum) > 1e-12 {
            let n = unit(sum);
            most = most.max(length(n[0], n[1]).min(1.0).asin());
        }
        (most > within).then_some(Lean { by: most, an_edge: !flat.is_empty() && !wall.is_empty() })
    }
}

/// Of a cylinder of radius `r` about `d` through `at`, how far round it,
/// radians, its corner nearest the line along its top is from that line: 0
/// where it is on it. A quarter round of an upright wall and a level top
/// ends there, to the rounding of the reader's numbers. 0 as well for one that goes on far down its other side, which
/// is no quarter round.
fn off_the_top(triangles: &[(Triangle, P3, f64)], d: P3, at: P3, r: f64, within: f64) -> f64 {
    let out = triangles.iter().fold([0.0; 2], |s, (_, n, a)| [s[0] + n[0] * a, s[1] + n[1] * a]);
    let across = [-d[1], d[0]];
    let sign = if across[0] * out[0] + across[1] * out[1] < 0.0 { -1.0 } else { 1.0 };
    let off = triangles
        .iter()
        .flat_map(|(t, _, _)| t)
        .map(|p| sign * (across[0] * (p[0] - at[0]) + across[1] * (p[1] - at[1])))
        .fold(f64::INFINITY, f64::min);
    if off.abs() <= LEVEL + r * within.sin() || off < -r / 2.0 {
        return 0.0;
    }
    (off.abs() / r).min(1.0).asin()
}

/// What is said of `count` faces of bevels or roundings that lean, by up to
/// `most` radians.
pub fn leaning_note(count: usize, most: f64) -> String {
    let faces = if count == 1 { "1 face".to_string() } else { format!("{count} faces") };
    format!(
        "Bevels or roundings that lean: {faces}, by up to {}°. A chamfer runs level, so they are no edges.",
        crate::holes::millimetres(most.to_degrees())
    )
}
