//! A part's level edges with a bevel or a rounding, and what of it cannot be
//! seen from above, from its faces once it is placed (`docs/formats.md`, "A
//! model's part"), as [`crate::holes`] reads them.
//!
//! Which way a face looks is read from the part's solid, once for a face:
//! a point just off its largest triangle on one side lies in the part, and
//! just off it on the other does not. A file's winding says nothing of it;
//! the triangles of one face are wound alike.
//!
//! **An edge** is one of these, looking up all over:
//!
//! - a bevel: a sloped plane, or a cone on an upright axis, its angle off
//!   upright that of its slope;
//! - a rounding: a cylinder on a level axis, a torus on an upright axis or a
//!   sphere, convex, the part on the side of its centre, a quarter round
//!   from its top down to its foot.
//!
//! Its top meets the part's top at a level line, with the part under it and
//! nothing over it, and its foot meets a wall that goes down: beside its
//! foot, just below it, is air. A draft on a pocket's wall, which goes down
//! to the pocket's floor, is no edge, nor is a fillet at the foot of a wall,
//! which is concave. Edges of one kind, angle or radius, top and foot are
//! taken together, and their union seen from above is a band: a band that
//! is a whole ring, one outer ring round one hole, of the width that its
//! top, foot and angle give, is a shape of kind `edge`. Its side is where
//! its faces look: away from its hole, an outside edge, whose shape is its
//! outer ring filled, where the corner was before it was shaped; into its
//! hole, an inside edge, whose shape is its hole filled. A band that is not
//! a ring is a bevel or rounding along part of an edge, which a chamfer does
//! not cut, and is named.
//!
//! **Not reached from above**: what looks down, above the part's bottom,
//! and what looks up under something of the part higher, by its area.
//!
//! **Sloped or curved**: a face that is none of the above, nor of a hole,
//! nor upright, nor level, which a cut to the model is for, later.

use crate::geom::boolean::union;
use crate::geom::{distance, Point, Region, Ring};
use crate::holes::{cross, dot, norm, unit, z_range, FaceKind, Reading, UPRIGHT};
use crate::model::Triangle;
use crate::project::{EdgeShape, Side};
use crate::toolpath::P3;

/// A level edge, as it lies in the stock.
#[derive(Debug, Clone, PartialEq)]
pub struct Edge {
    /// Where the sharp corner was seen from above: the band's outer ring
    /// filled, for an outside edge, its hole filled for an inside one.
    pub region: Region,
    /// The height of the part's top it is shaped from, and of its foot.
    pub top: f64,
    pub floor: f64,
    pub edge: EdgeShape,
}

/// What faces tell of a part beyond its holes.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Seen {
    pub edges: Vec<Edge>,
    /// How much of the part's faces cannot be reached from above, mm².
    pub unreached: f64,
    pub notes: Vec<String>,
}

/// Two edges are of one band where their tops and their feet are within
/// this of each other, mm, and their radii.
const SAME: f64 = 0.01;

/// The least a bevel is off upright, degrees: a face steeper than this is a
/// wall with draft. A bevel of 10° needs a V-bit of 20°, the narrowest a
/// chamfer is cut with; a draft of a few degrees, as a mould's, is cut
/// with the wall, by a contour or to the model later.
pub const LEAST_BEVEL: f64 = 10.0;

/// Two bevels are of one band where their angles are within this, degrees.
const SAME_ANGLE: f64 = 0.1;

/// How far off a face the solid is asked which side is the part's, mm.
const OFF: f64 = 0.01;

/// How far beside an edge's foot and top the solid is asked what is there,
/// mm.
const BESIDE: f64 = 0.05;

/// A rounding is a quarter round where its height is its radius within
/// this, mm, and a band is of its width where its area is within this share
/// of its width along it.
const QUARTER: f64 = 0.05;
const BAND: f64 = 0.05;

/// Sentences of what faces tell that is no shape, each of a kind of its
/// own, for the part's card.
pub fn edge_in_part(count: usize) -> String {
    format!("A bevel or rounding along part of an edge only: {count}, not cut by a chamfer.")
}

pub fn unreached_note(area: f64) -> String {
    let area = if area < 1.0 { "under 1".to_string() } else { format!("{}", area.round()) };
    format!("Not reached from above: {area} mm² of faces that look down or lie under what is higher.")
}

pub fn sloped_note(count: usize) -> String {
    let faces = if count == 1 { "1 face".to_string() } else { format!("{count} faces") };
    format!("Sloped or curved: {faces}, cut to the model later.")
}

/// What a face is, as an edge.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Shaped {
    /// Its angle off upright, degrees.
    Bevel(f64),
    Rounding(f64),
}

/// A face that may be of an edge.
struct Candidate {
    face: usize,
    shaped: Shaped,
    top: f64,
    floor: f64,
}

/// The edges of a part read by `reading`, after its holes, what of it is not
/// reached from above and its sloped or curved faces.
pub(crate) fn edges_in(reading: &Reading) -> Seen {
    let (faces, placing) = (reading.faces, reading.placing);
    let sin = UPRIGHT.sin();
    // Which way each face's triangles look, as they are wound: out of the
    // part, or into it. None where the solid does not say.
    let looks: Vec<Option<f64>> = faces
        .iter()
        .enumerate()
        .map(|(i, f)| if reading.kept[i] { looks_out(reading, reading.of(f)) } else { None })
        .collect();
    // Each triangle's way out of the part, as a unit, and its area.
    let outward = |i: usize| -> Vec<(Triangle, P3, f64)> {
        let sign = looks[i].unwrap_or(1.0);
        reading
            .of(&faces[i])
            .iter()
            .filter_map(|t| {
                let n = winding(t);
                let a = norm(n) / 2.0;
                (a > 1e-12).then(|| (*t, unit([n[0] * sign, n[1] * sign, n[2] * sign]), a))
            })
            .collect()
    };

    // What is not reached from above.
    let mut unreached = 0.0;
    let mut all_unreached = vec![false; faces.len()];
    for (i, look) in looks.iter().enumerate() {
        if look.is_none() {
            continue;
        }
        let mut counted = 0;
        let triangles = outward(i);
        for (t, n, a) in &triangles {
            let c = centroid(t);
            let hidden = if n[2] < -sin {
                c[2] > reading.bottom + crate::model::LEVEL
            } else if n[2] > sin {
                !reading.solid().clear_above([c[0], c[1], c[2] + 1e-3])
            } else {
                false
            };
            if hidden {
                unreached += a;
                counted += 1;
            }
        }
        all_unreached[i] = !triangles.is_empty() && counted == triangles.len();
    }

    // Each face that may be of an edge, with its top and foot held against
    // the solid.
    let told = reading.told.borrow().clone();
    let mut candidates: Vec<Candidate> = Vec::new();
    for (i, face) in faces.iter().enumerate() {
        if told[i] || looks[i].is_none() {
            continue;
        }
        let triangles = outward(i);
        if triangles.is_empty() || triangles.iter().any(|(_, n, _)| n[2] < -sin) {
            continue;
        }
        let ts: Vec<Triangle> = triangles.iter().map(|t| t.0).collect();
        let (floor, top) = z_range(&ts);
        if top - floor <= crate::model::LEVEL {
            continue;
        }
        let axis = face.axis.map(|a| unit(placing.direction(a)));
        let at = face.at.map(|a| placing.point(a));
        let up = |d: &P3| d[2].abs() >= UPRIGHT.cos();
        let level = |d: &P3| d[2].abs() <= sin;
        // The side of the face its centre of curvature is on, at a point.
        let convex = |centre: &dyn Fn(P3) -> P3| {
            triangles.iter().all(|(t, n, _)| {
                let c = centroid(t);
                let o = centre(c);
                dot(*n, [c[0] - o[0], c[1] - o[1], c[2] - o[2]]) > 0.0
            })
        };
        let shaped = match face.kind {
            FaceKind::Plane => {
                let nz = triangles.iter().map(|(_, n, a)| n[2] * a).sum::<f64>()
                    / triangles.iter().map(|(_, _, a)| a).sum::<f64>();
                (nz > sin && nz < UPRIGHT.cos()).then(|| Shaped::Bevel(nz.asin().to_degrees()))
            }
            FaceKind::Cone => {
                let upright = axis.is_some_and(|d| up(&d));
                let all_up = triangles.iter().all(|(_, n, _)| n[2] > sin && n[2] < UPRIGHT.cos());
                (upright && all_up).then(|| {
                    let semi = face
                        .semi_angle
                        .filter(|s| *s > 0.0 && *s < std::f64::consts::FRAC_PI_2)
                        .map(f64::to_degrees);
                    Shaped::Bevel(semi.unwrap_or_else(|| {
                        let nz = triangles.iter().map(|(_, n, a)| n[2] * a).sum::<f64>()
                            / triangles.iter().map(|(_, _, a)| a).sum::<f64>();
                        nz.asin().to_degrees()
                    }))
                })
            }
            FaceKind::Cylinder => match (axis, at, face.radius) {
                (Some(d), Some(at), Some(r)) if level(&d) => {
                    let centre = |p: P3| {
                        let t = dot([p[0] - at[0], p[1] - at[1], p[2] - at[2]], d);
                        [at[0] + d[0] * t, at[1] + d[1] * t, at[2] + d[2] * t]
                    };
                    convex(&centre).then_some(Shaped::Rounding(r))
                }
                _ => None,
            },
            FaceKind::Torus => match (axis, at, face.radius, face.minor) {
                (Some(d), Some(at), Some(big), Some(r)) if up(&d) => {
                    let centre = |p: P3| {
                        let w = [p[0] - at[0], p[1] - at[1]];
                        let l = w[0].hypot(w[1]).max(1e-12);
                        [at[0] + w[0] / l * big, at[1] + w[1] / l * big, at[2]]
                    };
                    convex(&centre).then_some(Shaped::Rounding(r))
                }
                _ => None,
            },
            FaceKind::Sphere => match (at, face.radius) {
                (Some(at), Some(r)) => convex(&|_| at).then_some(Shaped::Rounding(r)),
                _ => None,
            },
            FaceKind::Other => None,
        };
        let Some(shaped) = shaped else {
            continue;
        };
        if matches!(shaped, Shaped::Bevel(a) if a < LEAST_BEVEL - 1e-9) {
            continue;
        }
        if let Shaped::Rounding(r) = shaped {
            if (top - floor - r).abs() > QUARTER {
                continue;
            }
        }
        if !ends_as_an_edge(reading, &triangles, top, floor) {
            continue;
        }
        candidates.push(Candidate {
            face: i,
            shaped,
            top,
            floor,
        });
    }

    // Edges of one kind, top and foot together, and the bands they make.
    let mut groups: Vec<Vec<&Candidate>> = Vec::new();
    for c in &candidates {
        let same = |g: &Vec<&Candidate>| {
            let o = g[0];
            (o.top - c.top).abs() <= SAME
                && (o.floor - c.floor).abs() <= SAME
                && match (o.shaped, c.shaped) {
                    (Shaped::Bevel(a), Shaped::Bevel(b)) => (a - b).abs() <= SAME_ANGLE,
                    (Shaped::Rounding(a), Shaped::Rounding(b)) => (a - b).abs() <= SAME,
                    _ => false,
                }
        };
        match groups.iter_mut().find(|g| same(g)) {
            Some(g) => g.push(c),
            None => groups.push(vec![c]),
        }
    }
    let mut edges = Vec::new();
    let mut in_part = 0;
    for group in groups {
        // The middles of the faces that go round an upright axis, which a
        // band of a dome or a cone to a point covers.
        let middles: Vec<Point> = group
            .iter()
            .filter_map(|c| {
                let f = &faces[c.face];
                matches!(f.kind, FaceKind::Cone | FaceKind::Sphere | FaceKind::Torus)
                    .then(|| f.at.map(|a| placing.point(a)))
                    .flatten()
                    .map(|a| [a[0], a[1]])
            })
            .collect();
        let mut cap = false;
        let (top, floor, shaped) = (group[0].top, group[0].floor, group[0].shaped);
        // To a millionth, so that a bevel of 45° is 3 wide and not a hair
        // less: what is written stays as the file has it.
        let millionth = |v: f64| (v * 1e6).round() / 1e6;
        let shaped = match shaped {
            Shaped::Bevel(angle) => Shaped::Bevel(millionth(angle)),
            Shaped::Rounding(r) => Shaped::Rounding(millionth(r)),
        };
        let width = millionth(match shaped {
            Shaped::Bevel(angle) => (top - floor) * angle.to_radians().tan(),
            Shaped::Rounding(r) => r,
        });
        let triangles: Vec<(Triangle, P3, f64)> = group.iter().flat_map(|c| outward(c.face)).collect();
        // Seen from above, all its triangles in one union, so that two
        // faces meet where their triangles do.
        let seen: Vec<Region> = triangles
            .iter()
            .filter_map(|(t, _, _)| {
                let ring: Ring = t.iter().map(|p| [p[0], p[1]]).collect();
                (crate::geom::ring_area(&ring).abs() > 1e-9).then(|| Region::new(ring))
            })
            .collect();
        for band in union(&seen) {
            let whole = band.holes.len() == 1 && {
                let along = (perimeter(&band.outer) + perimeter(&band.holes[0])) / 2.0;
                (band.area() - width * along).abs() <= BAND * band.area()
            };
            let side = whole
                .then(|| side_of(&band, &triangles, width))
                .flatten();
            // A band round no hole, or round one of next to nothing, that
            // covers its own axis is a dome or a cone to a point: no edge,
            // but a curved face.
            let closed = band.holes.is_empty()
                || band.holes.iter().all(|h| crate::geom::ring_area(h).abs() < (0.1 * width).powi(2));
            if closed && middles.iter().any(|m| Region::new(band.outer.clone()).contains(*m)) {
                cap = true;
                continue;
            }
            match side {
                Some(side) => edges.push(Edge {
                    region: Region::new(match side {
                        Side::Inside => band.holes[0].clone(),
                        _ => band.outer.clone(),
                    }),
                    top,
                    floor,
                    edge: EdgeShape {
                        side,
                        width,
                        angle: match shaped {
                            Shaped::Bevel(a) => Some(a),
                            Shaped::Rounding(_) => None,
                        },
                        radius: match shaped {
                            Shaped::Rounding(r) => Some(r),
                            Shaped::Bevel(_) => None,
                        },
                    },
                }),
                None => in_part += 1,
            }
        }
        if !cap {
            for c in &group {
                reading.told.borrow_mut()[c.face] = true;
            }
        }
    }

    // What is sloped or curved, and none of the above.
    let told = reading.told.borrow();
    let sloped = faces
        .iter()
        .enumerate()
        .filter(|(i, f)| {
            if told[*i] || all_unreached[*i] || !reading.kept[*i] {
                return false;
            }
            let normals: Vec<P3> = reading
                .of(f)
                .iter()
                .map(winding)
                .filter(|n| norm(*n) > 2e-12)
                .map(unit)
                .collect();
            let upright = normals.iter().all(|n| n[2].abs() <= sin);
            let flat = normals.iter().all(|n| n[2].abs() >= UPRIGHT.cos());
            !normals.is_empty() && !upright && !flat
        })
        .count();

    let mut notes = Vec::new();
    if in_part > 0 {
        notes.push(edge_in_part(in_part));
    }
    if unreached >= 0.01 {
        notes.push(unreached_note(unreached));
    }
    if sloped > 0 {
        notes.push(sloped_note(sloped));
    }
    Seen {
        edges,
        unreached,
        notes,
    }
}

/// Whether a face's triangles, wound as they are, look out of the part (1)
/// or into it (-1), by the solid just off its largest triangles.
fn looks_out(reading: &Reading, ts: &[Triangle]) -> Option<f64> {
    let mut by_size: Vec<(&Triangle, P3, f64)> = ts
        .iter()
        .map(|t| {
            let n = winding(t);
            (t, n, norm(n))
        })
        .filter(|(_, _, a)| *a > 1e-12)
        .collect();
    by_size.sort_by(|a, b| b.2.total_cmp(&a.2));
    let solid = reading.solid();
    by_size.iter().take(4).find_map(|(t, n, _)| {
        let (c, n) = (centroid(t), unit(*n));
        let at = |s: f64| [c[0] + n[0] * s, c[1] + n[1] * s, c[2] + n[2] * s];
        match (solid.holds(at(OFF)), solid.holds(at(-OFF))) {
            (false, true) => Some(1.0),
            (true, false) => Some(-1.0),
            _ => None,
        }
    })
}

/// Whether a face, its triangles with their ways out, ends as an edge does:
/// at its top, the part just under it and nothing just over it, and for a
/// bevel the part's top going on level from it; beside its foot, just under
/// it, air, where a wall goes down from it.
fn ends_as_an_edge(reading: &Reading, triangles: &[(Triangle, P3, f64)], top: f64, floor: f64) -> bool {
    let solid = reading.solid();
    let (mut feet, mut tops) = (Vec::new(), Vec::new());
    for (t, n, _) in triangles {
        let h = [n[0], n[1]];
        let l = h[0].hypot(h[1]);
        // The middles of the triangle's sides along its foot or its top,
        // a hair into the triangle: a corner of it may be a corner of the
        // part, where a point beside it is beside another face, and a side
        // may be a point, where a rounding's corner comes to one.
        for k in 0..3 {
            let (a, b, o) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
            let m = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, (a[2] + b[2]) / 2.0];
            let toward = [o[0] - m[0], o[1] - m[1]];
            let pull = 0.001 / toward[0].hypot(toward[1]).max(0.001);
            let p = [m[0] + toward[0] * pull, m[1] + toward[1] * pull, m[2]];
            if a[2].max(b[2]) <= floor + SAME && l > 0.1 {
                feet.push((p, [h[0] / l, h[1] / l]));
            }
            if a[2].min(b[2]) >= top - SAME {
                tops.push((p, if l > 0.1 { Some([h[0] / l, h[1] / l]) } else { None }));
            }
        }
        // A face that comes to its top at a point, as an eighth of a
        // sphere at a rounded corner: that point, a hair into the triangle.
        let c = centroid(t);
        for p in t.iter().filter(|p| p[2] >= top - SAME) {
            if t.iter().filter(|q| q[2] >= top - SAME).count() == 1 {
                let toward = [c[0] - p[0], c[1] - p[1]];
                let pull = 0.001 / toward[0].hypot(toward[1]).max(0.001);
                tops.push(([p[0] + toward[0] * pull, p[1] + toward[1] * pull, p[2]], None));
            }
        }
    }
    if feet.is_empty() || tops.is_empty() {
        return false;
    }
    // Of points along it, four in five: where it meets another face at a
    // corner, beside it is that face's.
    let spread = |n: usize| (n / 16).max(1);
    let most = |passed: usize, of: usize| passed * 5 >= of * 4;
    let d = BESIDE;
    let feet: Vec<_> = feet.iter().step_by(spread(feet.len())).collect();
    let tops: Vec<_> = tops.iter().step_by(spread(tops.len())).collect();
    let foot = feet
        .iter()
        .filter(|(p, h)| !solid.holds([p[0] + h[0] * d, p[1] + h[1] * d, floor - d]))
        .count();
    let head = tops.iter().filter(|(p, h)| {
        let under = solid.holds([p[0], p[1], top - d]) && !solid.holds([p[0], p[1], top + d]);
        // The top going on level, into the part from a bevel's top.
        let level = h.is_none_or(|h| {
            let q = [p[0] - h[0] * d, p[1] - h[1] * d];
            solid.holds([q[0], q[1], top - d]) && solid.clear_above([q[0], q[1], top + d])
        });
        under && level
    });
    let head = head.count();
    most(foot, feet.len()) && most(head, tops.len())
}

/// Which side of a band its faces look: into its hole, an inside edge, or
/// away from it, an outside one. None where they do not say it alike.
fn side_of(band: &Region, triangles: &[(Triangle, P3, f64)], width: f64) -> Option<Side> {
    let hole = Region::new(band.holes[0].clone());
    let step = (width / 4.0).min(BESIDE);
    let (mut inward, mut outward) = (0usize, 0usize);
    // The box round the band, which is quick to ask before the band is.
    let (low, high) = band.outer.iter().fold(([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]), |(l, h), p| {
        ([l[0].min(p[0]), l[1].min(p[1])], [h[0].max(p[0]), h[1].max(p[1])])
    });
    let within = |c: Point| c[0] >= low[0] && c[0] <= high[0] && c[1] >= low[1] && c[1] <= high[1];
    for (t, n, _) in triangles {
        let h = [n[0], n[1]];
        let l = h[0].hypot(h[1]);
        if l < 0.1 {
            continue;
        }
        let c = centroid(t);
        let c: Point = [c[0], c[1]];
        if !within(c) || !band.contains(c) {
            continue;
        }
        let q = [c[0] + h[0] / l * step, c[1] + h[1] / l * step];
        // How far from the hole, less than nothing inside it: a step from a
        // triangle beside the hole may take it into the hole.
        let from_hole = |p: Point| {
            let d = hole.distance_to_boundary(p);
            if hole.contains(p) {
                -d
            } else {
                d
            }
        };
        if from_hole(q) < from_hole(c) {
            inward += 1;
        } else {
            outward += 1;
        }
    }
    let all = inward + outward;
    if all == 0 {
        None
    } else if inward * 10 >= all * 9 {
        Some(Side::Inside)
    } else if outward * 10 >= all * 9 {
        Some(Side::Outside)
    } else {
        None
    }
}

fn winding(t: &Triangle) -> P3 {
    let (a, b, c) = (t[0], t[1], t[2]);
    cross([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [c[0] - a[0], c[1] - a[1], c[2] - a[2]])
}

fn centroid(t: &Triangle) -> P3 {
    [
        (t[0][0] + t[1][0] + t[2][0]) / 3.0,
        (t[0][1] + t[1][1] + t[2][1]) / 3.0,
        (t[0][2] + t[1][2] + t[2][2]) / 3.0,
    ]
}

fn perimeter(ring: &[Point]) -> f64 {
    (0..ring.len()).map(|i| distance(ring[i], ring[(i + 1) % ring.len()])).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::{features_with, Found};
    use crate::geom::fixtures::{circle, rect};
    use crate::holes::{FaceKind, PartFace};
    use crate::model::fixtures::{band, cap, cap_down, inside_out};
    use crate::project::{FeatureKind, PlacedModel, Up};

    const MARGIN: f64 = 6.0;

    fn placing(up: Up, turn: f64, at: [f64; 2], lift: f64) -> PlacedModel {
        PlacedModel {
            id: 1,
            fingerprint: "0123456789abcdef".repeat(4),
            name: "part.step".into(),
            body: None,
            up,
            turn,
            at,
            lift,
            size: [40.0, 30.0, 10.0],
        }
    }

    fn face(kind: FaceKind) -> PartFace {
        PartFace {
            kind,
            first: 0,
            count: 0,
            reversed: false,
            normal: None,
            axis: None,
            at: None,
            radius: None,
            semi_angle: None,
            minor: None,
            sweep: None,
            area: None,
            meets: Vec::new(),
        }
    }

    fn plane(normal: [f64; 3]) -> PartFace {
        PartFace {
            normal: Some(normal),
            ..face(FaceKind::Plane)
        }
    }

    fn round(kind: FaceKind, axis: [f64; 3], at: [f64; 3], radius: f64) -> PartFace {
        PartFace {
            axis: Some(axis),
            at: Some(at),
            radius: Some(radius),
            ..face(kind)
        }
    }

    /// A part made face by face: its triangles, and its faces with their
    /// runs of them.
    #[derive(Default, Clone)]
    struct Made {
        triangles: Vec<Triangle>,
        faces: Vec<PartFace>,
    }

    impl Made {
        fn add(&mut self, f: PartFace, ts: Vec<Triangle>) {
            if ts.is_empty() {
                return;
            }
            self.faces.push(PartFace {
                first: self.triangles.len(),
                count: ts.len(),
                ..f
            });
            self.triangles.extend(ts);
        }

        /// A band between two rectangles of four corners, side by side, each
        /// side a plane of its own, `normal` of each side given.
        fn sides(&mut self, a: &[Point], za: f64, b: &[Point], zb: f64, normal: impl Fn(usize) -> [f64; 3]) {
            let all = band(a, za, b, zb);
            for k in 0..4 {
                self.add(plane(normal(k)), all[2 * k..2 * k + 2].to_vec());
            }
        }

        fn found(&self, placed: &PlacedModel) -> crate::features::Features {
            features_with(&self.triangles, Some(&self.faces), placed, MARGIN).unwrap()
        }

        /// As placed with `up` up: its triangles and faces put in the axes
        /// of a file in which it stood so.
        fn laid(&self, up: Up) -> Made {
            let back = |p: [f64; 3]| up.unstand(p);
            Made {
                triangles: self.triangles.iter().map(|t| t.map(back)).collect(),
                faces: self
                    .faces
                    .iter()
                    .map(|f| PartFace {
                        normal: f.normal.map(back),
                        axis: f.axis.map(back),
                        at: f.at.map(back),
                        ..f.clone()
                    })
                    .collect(),
            }
        }
    }

    /// The outward normal of side `k` of a rectangle as `rect` makes it,
    /// tilted up by `up` (its z), or inward with `inward`.
    fn side_normal(k: usize, up: f64, inward: bool) -> [f64; 3] {
        let out = [[0.0, -1.0], [1.0, 0.0], [0.0, 1.0], [-1.0, 0.0]][k];
        let s = if inward { -1.0 } else { 1.0 };
        let h = (1.0 - up * up).sqrt();
        [out[0] * s * h, out[1] * s * h, up]
    }

    /// A block 40 by 30 by 10 whose top edges are bevelled all round,
    /// `width` wide at `angle` degrees off upright.
    fn bevelled_block(width: f64, angle: f64) -> Made {
        let drop = width / angle.to_radians().tan();
        let (outer, top) = (rect(0.0, 0.0, 40.0, 30.0), rect(width, width, 40.0 - width, 30.0 - width));
        let mut m = Made::default();
        m.add(plane([0.0, 0.0, 1.0]), cap(&top, 10.0));
        let nz = angle.to_radians().sin();
        m.sides(&top, 10.0, &outer, 10.0 - drop, |k| side_normal(k, nz, false));
        m.sides(&outer, 10.0 - drop, &outer, 0.0, |k| side_normal(k, 0.0, false));
        m.add(plane([0.0, 0.0, -1.0]), cap_down(&outer, 0.0));
        m
    }

    fn edges_of(found: &[Found]) -> Vec<&Found> {
        found.iter().filter(|f| f.feature.kind == FeatureKind::Edge).collect()
    }

    fn area(ring: &[Point]) -> f64 {
        crate::geom::ring_area(ring).abs()
    }

    /// A 45° bevel all round a block's top, 1.5 wide: one edge, outside,
    /// its shape the block's outline where the corner was, from the top at
    /// 10 to its foot at 8.5. If this fails, a chamfer is run where the
    /// edge is not, or as wide or as steep as it is not.
    #[test]
    fn a_bevel_all_round_outside_is_an_edge() {
        let found = bevelled_block(1.5, 45.0).found(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0));
        assert_eq!(found.notes, Vec::<String>::new());
        let edges = edges_of(&found.shapes);
        assert_eq!(edges.len(), 1, "{:?}", found.shapes);
        let (edge, shape) = (edges[0], edges[0].feature.edge.unwrap());
        assert_eq!(shape.side, Side::Outside);
        assert!((shape.width - 1.5).abs() < 1e-9 && (shape.angle.unwrap() - 45.0).abs() < 1e-6, "{shape:?}");
        assert_eq!(shape.radius, None);
        assert!((edge.feature.top.unwrap() - 10.0).abs() < 1e-9 && (edge.feature.floor - 8.5).abs() < 1e-9);
        assert!((area(&edge.region.outer) - 1200.0).abs() < 1e-6);
        assert!(edge.feature.key.starts_with("edge@") && edge.feature.key.ends_with("/w1.50"), "{}", edge.feature.key);
        edge.feature.validate().unwrap();
        // A steeper one, 30° off upright.
        let found = bevelled_block(1.0, 30.0).found(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0));
        let shape = edges_of(&found.shapes)[0].feature.edge.unwrap();
        assert!((shape.angle.unwrap() - 30.0).abs() < 1e-6 && (shape.width - 1.0).abs() < 1e-9, "{shape:?}");
        assert!((edges_of(&found.shapes)[0].feature.floor - (10.0 - 1.0 / 30f64.to_radians().tan())).abs() < 1e-9);
    }

    /// A plate 40 by 30 by 10 with a pocket 20 by 14 down to 6, its mouth
    /// either bevelled 1 wide at 45° or its walls drafted by `draft`
    /// degrees off upright down to its floor.
    fn pocket(bevel: bool, draft: f64) -> Made {
        let (plate, floor) = (rect(0.0, 0.0, 40.0, 30.0), rect(10.0, 8.0, 30.0, 22.0));
        let grow = |by: f64| rect(10.0 - by, 8.0 - by, 30.0 + by, 22.0 + by);
        let mut m = Made::default();
        let mouth = if bevel { grow(1.0) } else { grow(4.0 * draft.to_radians().tan()) };
        m.add(plane([0.0, 0.0, 1.0]), band(&plate, 10.0, &mouth, 10.0));
        if bevel {
            let nz = 45f64.to_radians().sin();
            m.sides(&mouth, 10.0, &floor, 9.0, |k| side_normal(k, nz, true));
            m.sides(&floor, 9.0, &floor, 6.0, |k| side_normal(k, 0.0, true));
        } else {
            let nz = draft.to_radians().sin();
            m.sides(&mouth, 10.0, &floor, 6.0, |k| side_normal(k, nz, true));
        }
        m.add(plane([0.0, 0.0, 1.0]), cap(&floor, 6.0));
        m.sides(&plate, 10.0, &plate, 0.0, |k| side_normal(k, 0.0, false));
        m.add(plane([0.0, 0.0, -1.0]), cap_down(&plate, 0.0));
        m
    }

    /// A pocket's mouth bevelled all round: an inside edge, its shape the
    /// pocket where the corner was. A pocket whose walls are drafted by 2°
    /// down to its floor: no edge, and its walls sloped faces. If this
    /// fails, a chamfer is run down a whole drafted wall, the bit's tip into
    /// the pocket's floor, or an inside bevel is cut outside it.
    #[test]
    fn a_bevel_round_a_pockets_mouth_is_an_inside_edge_and_a_draft_is_none() {
        let placed = placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0);
        let found = pocket(true, 0.0).found(&placed);
        assert_eq!(found.notes, Vec::<String>::new());
        let edges = edges_of(&found.shapes);
        assert_eq!(edges.len(), 1);
        let shape = edges[0].feature.edge.unwrap();
        assert_eq!(shape.side, Side::Inside);
        assert!((shape.width - 1.0).abs() < 1e-9 && (shape.angle.unwrap() - 45.0).abs() < 1e-6);
        assert!((area(&edges[0].region.outer) - 280.0).abs() < 1e-6);
        assert!((edges[0].feature.floor - 9.0).abs() < 1e-9);
        let found = pocket(false, 2.0).found(&placed);
        assert!(edges_of(&found.shapes).is_empty());
        assert_eq!(found.notes, [sloped_note(4)]);
    }

    /// A 90° countersink round a hole right through: an inside edge round
    /// the hole's circle, as wide as the countersink is beyond the hole,
    /// from the plate's top to where it meets the hole's wall. If this
    /// fails, a countersink is cut round another circle, or to another
    /// depth.
    #[test]
    fn a_countersink_is_an_inside_bevel_round_its_hole() {
        let (plate, sink, narrow) = (circle(0.0, 0.0, 20.0, 64), circle(0.0, 0.0, 6.0, 64), circle(0.0, 0.0, 3.0, 64));
        let mut m = Made::default();
        m.add(round(FaceKind::Cylinder, [0.0, 0.0, 1.0], [0.0, 0.0, 0.0], 20.0), band(&plate, 10.0, &plate, 0.0));
        m.add(plane([0.0, 0.0, 1.0]), band(&plate, 10.0, &sink, 10.0));
        m.add(
            PartFace {
                semi_angle: Some(45f64.to_radians()),
                reversed: true,
                ..round(FaceKind::Cone, [0.0, 0.0, 1.0], [0.0, 0.0, 7.0], 3.0)
            },
            band(&sink, 10.0, &narrow, 7.0),
        );
        m.add(
            PartFace {
                reversed: true,
                ..round(FaceKind::Cylinder, [0.0, 0.0, 1.0], [0.0, 0.0, 0.0], 3.0)
            },
            band(&narrow, 7.0, &narrow, 0.0),
        );
        m.add(plane([0.0, 0.0, -1.0]), inside_out(&band(&plate, 0.0, &narrow, 0.0)));
        let found = m.found(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0));
        assert_eq!(found.notes, Vec::<String>::new());
        let edges = edges_of(&found.shapes);
        assert_eq!(edges.len(), 1);
        let (edge, shape) = (edges[0], edges[0].feature.edge.unwrap());
        assert_eq!(shape.side, Side::Inside);
        assert!((shape.width - 3.0).abs() < 1e-9 && (shape.angle.unwrap() - 45.0).abs() < 1e-9, "{shape:?}");
        assert!((edge.feature.top.unwrap() - 10.0).abs() < 1e-9 && (edge.feature.floor - 7.0).abs() < 1e-9);
        assert!(edge.region.outer.iter().all(|p| (distance(*p, [20.0, 20.0]) - 3.0).abs() < 0.01));
        // As the page gets it.
        assert_eq!(
            serde_json::to_value(&edge.feature).unwrap(),
            serde_json::json!({"model": 1, "key": "edge@0.00,0.00,7.00/w3.00", "kind": "edge", "top": 10.0, "floor": 7.0, "edge": {"side": "inside", "width": 3.0, "angle": 45.0}})
        );
        // And the hole below it right through.
        assert!(found.shapes.iter().any(|f| f.feature.hole.is_some_and(|h| h.diameter == 6.0)));
    }

    /// A block 40 by 30 by 10 with all its edges but the bottom ones
    /// rounded to `r`: the top edges are quarter cylinders, the upright
    /// ones quarter cylinders too, and the top corners eighths of a sphere;
    /// each arc in `steps` facets.
    fn rounded_block(r: f64, steps: usize) -> Made {
        rounded_box([0.0, 0.0, 40.0, 30.0], 0.0, 10.0, r, steps, true).0
    }

    /// As [`rounded_block`], a box over `[x0, y0, x1, y1]` from `z0` up to
    /// `h`, with its bottom or open there, to stand on a floor; and the ring
    /// of its foot.
    fn rounded_box(at: [f64; 4], z0: f64, h: f64, r: f64, steps: usize, bottom: bool) -> (Made, Vec<Point>) {
        let (x0, y0, w, d) = (at[0], at[1], at[2] - at[0], at[3] - at[1]);
        let quarter = std::f64::consts::FRAC_PI_2;
        // The rounded rectangle inset by `inset` with corners of radius `c`:
        // its points, and of each point which face it begins, a side (0 to
        // 3) or a corner (4 to 7).
        let ring = |c: f64| -> (Vec<Point>, Vec<usize>) {
            let corners = [[x0 + w - r, y0 + r], [x0 + w - r, y0 + d - r], [x0 + r, y0 + d - r], [x0 + r, y0 + r]];
            let (mut points, mut of) = (Vec::new(), Vec::new());
            for (k, o) in corners.iter().enumerate() {
                let from = (k as f64 - 1.0) * quarter;
                for s in 0..=steps {
                    let a = from + s as f64 / steps as f64 * quarter;
                    points.push([o[0] + c * a.cos(), o[1] + c * a.sin()]);
                    of.push(if s < steps { 4 + k } else { (k + 1) % 4 });
                }
            }
            (points, of)
        };
        // At each level of the rounding: inset r(1 - cos θ), corner r cos θ,
        // height h - r + r sin θ.
        let levels: Vec<(Vec<Point>, Vec<usize>, f64)> = (0..=steps)
            .map(|s| {
                let t = s as f64 / steps as f64 * quarter;
                let (points, of) = ring(r * t.cos());
                (points, of, h - r + r * t.sin())
            })
            .collect();
        let n = levels[0].0.len();
        let mut m = Made::default();
        // The top.
        let top = &levels[steps].0;
        m.add(plane([0.0, 0.0, 1.0]), (1..n - 1).map(|i| [[top[0][0], top[0][1], h], [top[i][0], top[i][1], h], [top[i + 1][0], top[i + 1][1], h]]).collect());
        // The rounding, face by face: segment i of each level's ring.
        let strip = |i: usize, lo: usize| -> Vec<Triangle> {
            let j = (i + 1) % n;
            let (a, b) = (&levels[lo], &levels[lo + 1]);
            let at = |p: Point, z: f64| [p[0], p[1], z];
            vec![
                [at(a.0[i], a.2), at(a.0[j], a.2), at(b.0[j], b.2)],
                [at(a.0[i], a.2), at(b.0[j], b.2), at(b.0[i], b.2)],
            ]
        };
        let corners = [[x0 + w - r, y0 + r], [x0 + w - r, y0 + d - r], [x0 + r, y0 + d - r], [x0 + r, y0 + r]];
        let along = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        for f in 0..8 {
            let segments: Vec<usize> = (0..n).filter(|&i| levels[0].1[i] == f).collect();
            let ts: Vec<Triangle> = segments.iter().flat_map(|&i| (0..steps).flat_map(move |lo| strip(i, lo))).collect();
            let shape = if f >= 4 {
                let o = corners[f - 4];
                round(FaceKind::Sphere, [0.0, 0.0, 1.0], [o[0], o[1], h - r], r)
            } else {
                // Side f runs from corner f - 1 to corner f.
                let o = corners[(f + 3) % 4];
                round(FaceKind::Cylinder, along[f], [o[0], o[1], h - r], r)
            };
            m.add(shape, ts);
        }
        // The upright walls below, and their rounded corners.
        let base = &levels[0].0;
        for f in 0..8 {
            let ts: Vec<Triangle> = (0..n)
                .filter(|&i| levels[0].1[i] == f)
                .flat_map(|i| {
                    let j = (i + 1) % n;
                    let at = |p: Point, z: f64| [p[0], p[1], z];
                    vec![
                        [at(base[i], h - r), at(base[j], h - r), at(base[j], z0)],
                        [at(base[i], h - r), at(base[j], z0), at(base[i], z0)],
                    ]
                })
                .collect();
            let shape = if f >= 4 {
                let o = corners[f - 4];
                round(FaceKind::Cylinder, [0.0, 0.0, 1.0], [o[0], o[1], z0], r)
            } else {
                plane(side_normal(f, 0.0, false))
            };
            m.add(shape, ts);
        }
        if bottom {
            m.add(plane([0.0, 0.0, -1.0]), (1..n - 1).map(|i| [[base[0][0], base[0][1], z0], [base[i + 1][0], base[i + 1][1], z0], [base[i][0], base[i][1], z0]]).collect());
        }
        (m, base.clone())
    }

    /// A block whose top edges are rounded to 2 all round, straight along
    /// its sides and over its corners: one rounding, outside, its radius 2;
    /// and a disc rounded round its top, on a torus: one rounding round a
    /// curve. If this fails, a corner-rounding bit is run where the
    /// rounding is not, or one of another radius is let through.
    #[test]
    fn a_rounding_all_round_on_straight_edges_and_on_a_curve_is_an_edge() {
        let block = rounded_block(2.0, 6);
        let found = block.found(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0));
        assert_eq!(found.notes, Vec::<String>::new());
        let edges = edges_of(&found.shapes);
        assert_eq!(edges.len(), 1, "{:?}", found.shapes.iter().map(|f| &f.feature).collect::<Vec<_>>());
        let shape = edges[0].feature.edge.unwrap();
        assert_eq!((shape.side, shape.radius, shape.angle), (Side::Outside, Some(2.0), None));
        assert!((shape.width - 2.0).abs() < 1e-9);
        assert!((edges[0].feature.floor - 8.0).abs() < 1e-9);
        assert!(edges[0].feature.key.ends_with("/r2.00"));
        // A disc of 20, its top edge rounded to 2.
        let mut m = Made::default();
        let rings: Vec<(Vec<Point>, f64)> = (0..=6)
            .map(|s| {
                let t = s as f64 / 6.0 * std::f64::consts::FRAC_PI_2;
                (circle(0.0, 0.0, 18.0 + 2.0 * t.cos(), 64), 8.0 + 2.0 * t.sin())
            })
            .collect();
        m.add(plane([0.0, 0.0, 1.0]), cap(&rings[6].0, 10.0));
        m.add(
            PartFace {
                minor: Some(2.0),
                ..round(FaceKind::Torus, [0.0, 0.0, 1.0], [0.0, 0.0, 8.0], 18.0)
            },
            (0..6).flat_map(|s| band(&rings[s].0, rings[s].1, &rings[s + 1].0, rings[s + 1].1)).collect(),
        );
        m.add(round(FaceKind::Cylinder, [0.0, 0.0, 1.0], [0.0, 0.0, 0.0], 20.0), band(&rings[0].0, 8.0, &rings[0].0, 0.0));
        m.add(plane([0.0, 0.0, -1.0]), cap_down(&rings[0].0, 0.0));
        let found = m.found(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0));
        assert_eq!(found.notes, Vec::<String>::new());
        let edges = edges_of(&found.shapes);
        assert_eq!(edges.len(), 1);
        let shape = edges[0].feature.edge.unwrap();
        assert_eq!((shape.side, shape.radius), (Side::Outside, Some(2.0)));
        assert!(edges[0].region.outer.iter().all(|p| (distance(*p, [20.0, 20.0]) - 20.0).abs() < 0.01));
    }

    /// A bevel along one side of a block only: named, and no shape. If this
    /// fails, a chamfer goes round the whole block and bevels sides the
    /// model has square.
    #[test]
    fn a_bevel_along_part_of_an_edge_is_named() {
        let mut m = Made::default();
        let (w, drop) = (1.5, 1.5);
        let q = |x: f64, y: f64, z: f64| [x, y, z];
        m.add(plane([0.0, 0.0, 1.0]), vec![[q(0.0, w, 10.0), q(40.0, w, 10.0), q(40.0, 30.0, 10.0)], [q(0.0, w, 10.0), q(40.0, 30.0, 10.0), q(0.0, 30.0, 10.0)]]);
        let s = std::f64::consts::FRAC_1_SQRT_2;
        m.add(plane([0.0, -s, s]), vec![[q(0.0, 0.0, 10.0 - drop), q(40.0, 0.0, 10.0 - drop), q(40.0, w, 10.0)], [q(0.0, 0.0, 10.0 - drop), q(40.0, w, 10.0), q(0.0, w, 10.0)]]);
        m.add(plane([0.0, -1.0, 0.0]), vec![[q(0.0, 0.0, 0.0), q(40.0, 0.0, 0.0), q(40.0, 0.0, 10.0 - drop)], [q(0.0, 0.0, 0.0), q(40.0, 0.0, 10.0 - drop), q(0.0, 0.0, 10.0 - drop)]]);
        m.add(plane([0.0, 1.0, 0.0]), vec![[q(0.0, 30.0, 0.0), q(0.0, 30.0, 10.0), q(40.0, 30.0, 10.0)], [q(0.0, 30.0, 0.0), q(40.0, 30.0, 10.0), q(40.0, 30.0, 0.0)]]);
        for x in [0.0, 40.0] {
            let pts = [q(x, 0.0, 0.0), q(x, 30.0, 0.0), q(x, 30.0, 10.0), q(x, w, 10.0), q(x, 0.0, 10.0 - drop)];
            m.add(plane([if x == 0.0 { -1.0 } else { 1.0 }, 0.0, 0.0]), (1..4).map(|i| [pts[0], pts[i], pts[i + 1]]).collect());
        }
        m.add(plane([0.0, 0.0, -1.0]), cap_down(&rect(0.0, 0.0, 40.0, 30.0), 0.0));
        let found = m.found(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0));
        assert!(edges_of(&found.shapes).is_empty());
        assert_eq!(found.notes, [edge_in_part(1)]);
    }

    /// A disc with a bevel round its top, of one angle, but 1 wide round one
    /// half and 1.5 round the other: not one edge, and named. If this fails,
    /// a chamfer is run round the whole disc at one width, too narrow on
    /// one half or cutting into the other.
    #[test]
    fn a_bevel_of_two_widths_round_a_ring_is_named() {
        let n = 64;
        let at = |r: f64, k: usize, z: f64| {
            let a = k as f64 / n as f64 * std::f64::consts::TAU;
            [r * a.cos(), r * a.sin(), z]
        };
        // Each half: from k0 to k1, its foot at radius 18 + w, 10 - w high.
        let mut m = Made::default();
        let mut bottom: Vec<Point> = Vec::new();
        for (k0, w) in [(0usize, 1.0), (32, 1.5)] {
            let cone: Vec<Triangle> = (k0..k0 + 32)
                .flat_map(|k| {
                    let (t0, t1) = (at(18.0, k, 10.0), at(18.0, k + 1, 10.0));
                    let (f0, f1) = (at(18.0 + w, k, 10.0 - w), at(18.0 + w, k + 1, 10.0 - w));
                    vec![[t0, t1, f1], [t0, f1, f0]]
                })
                .collect();
            m.add(
                PartFace {
                    semi_angle: Some(45f64.to_radians()),
                    ..round(FaceKind::Cone, [0.0, 0.0, -1.0], [0.0, 0.0, 10.0], 18.0)
                },
                cone,
            );
            let wall: Vec<Triangle> = (k0..k0 + 32)
                .flat_map(|k| {
                    let (a0, a1) = (at(18.0 + w, k, 10.0 - w), at(18.0 + w, k + 1, 10.0 - w));
                    let (b0, b1) = (at(18.0 + w, k, 0.0), at(18.0 + w, k + 1, 0.0));
                    vec![[a0, a1, b1], [a0, b1, b0]]
                })
                .collect();
            m.add(round(FaceKind::Cylinder, [0.0, 0.0, 1.0], [0.0, 0.0, 0.0], 18.0 + w), wall);
            bottom.extend((k0..=k0 + 32).map(|k| {
                let p = at(18.0 + w, k, 0.0);
                [p[0], p[1]]
            }));
        }
        // Where the two halves meet, an upright step between them.
        for k in [0usize, 32] {
            let (a, b) = (at(19.0, k, 9.0), at(19.5, k, 8.5));
            let (a0, b0) = (at(19.0, k, 0.0), at(19.5, k, 0.0));
            let along = at(1.0, k, 0.0);
            m.add(plane([-along[1], along[0], 0.0]), vec![[a, a0, b0], [a, b0, b]]);
        }
        m.add(plane([0.0, 0.0, 1.0]), cap(&circle(0.0, 0.0, 18.0, n), 10.0).into_iter().collect());
        m.add(plane([0.0, 0.0, -1.0]), (0..bottom.len()).map(|i| {
            let (p, q) = (bottom[i], bottom[(i + 1) % bottom.len()]);
            [[0.0, 0.0, 0.0], [q[0], q[1], 0.0], [p[0], p[1], 0.0]]
        }).collect());
        let found = m.found(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0));
        assert!(edges_of(&found.shapes).is_empty(), "{:?}", edges_of(&found.shapes));
        assert_eq!(found.notes, [edge_in_part(2)]);
    }

    /// A block whose bottom edges are bevelled: they look down, are no
    /// edge, and are not reached from above, by their area. If this fails,
    /// a chamfer is run round the top for a bevel at the bottom.
    #[test]
    fn a_bevel_on_the_bottom_edge_is_not_reached() {
        let block = bevelled_block(1.5, 45.0);
        let flipped = Made {
            triangles: block.triangles.iter().map(|t| t.map(|p| [p[0], p[1], 10.0 - p[2]])).collect(),
            faces: block
                .faces
                .iter()
                .map(|f| PartFace {
                    normal: f.normal.map(|n| [n[0], n[1], -n[2]]),
                    ..f.clone()
                })
                .collect(),
        };
        let found = flipped.found(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0));
        assert!(edges_of(&found.shapes).is_empty());
        // Four sides 1.5 × √2 wide, their lengths along the middle.
        let bevels = 2.0 * (38.5 + 28.5) * 1.5 * 2f64.sqrt();
        assert!((found.unreached - bevels).abs() < 1e-6, "{} {bevels}", found.unreached);
        assert_eq!(found.notes, [unreached_note(bevels)]);
        assert_eq!(found.notes[0], "Not reached from above: 284 mm² of faces that look down or lie under what is higher.");
    }

    /// A rounded pocket whose floor meets its wall in a fillet: concave,
    /// no edge, and a curved face. If this fails, a corner-rounding bit is
    /// run along the foot of a wall, into the floor.
    #[test]
    fn a_fillet_at_the_foot_of_a_wall_is_no_edge() {
        let plate = circle(0.0, 0.0, 20.0, 64);
        let rings: Vec<(Vec<Point>, f64)> = (0..=6)
            .map(|s| {
                let t = s as f64 / 6.0 * std::f64::consts::FRAC_PI_2;
                (circle(0.0, 0.0, 5.0 + t.cos(), 64), 5.0 - t.sin())
            })
            .collect();
        let mut m = Made::default();
        m.add(round(FaceKind::Cylinder, [0.0, 0.0, 1.0], [0.0, 0.0, 0.0], 20.0), band(&plate, 10.0, &plate, 0.0));
        m.add(plane([0.0, 0.0, 1.0]), band(&plate, 10.0, &rings[0].0, 10.0));
        m.add(
            PartFace {
                reversed: true,
                ..round(FaceKind::Cylinder, [0.0, 0.0, 1.0], [0.0, 0.0, 5.0], 6.0)
            },
            band(&rings[0].0, 10.0, &rings[0].0, 5.0),
        );
        m.add(
            PartFace {
                minor: Some(1.0),
                ..round(FaceKind::Torus, [0.0, 0.0, 1.0], [0.0, 0.0, 5.0], 5.0)
            },
            (0..6).flat_map(|s| band(&rings[s].0, rings[s].1, &rings[s + 1].0, rings[s + 1].1)).collect(),
        );
        m.add(plane([0.0, 0.0, 1.0]), cap(&rings[6].0, 4.0));
        m.add(plane([0.0, 0.0, -1.0]), cap_down(&plate, 0.0));
        let found = m.found(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0));
        assert!(edges_of(&found.shapes).is_empty());
        assert!(found.notes.contains(&sloped_note(1)), "{:?}", found.notes);
    }

    /// A block with a bevel all round its top and a pocket with a bevel
    /// round its mouth, of one width and angle at one height: two edges,
    /// one outside and one inside. If this fails, two edges are cut as one,
    /// or one of them not at all.
    #[test]
    fn two_bevels_at_one_height_are_two_edges() {
        let (outer, top) = (rect(0.0, 0.0, 40.0, 30.0), rect(1.0, 1.0, 39.0, 29.0));
        let (mouth, floor) = (rect(9.0, 7.0, 31.0, 23.0), rect(10.0, 8.0, 30.0, 22.0));
        let nz = 45f64.to_radians().sin();
        let mut m = Made::default();
        m.add(plane([0.0, 0.0, 1.0]), band(&top, 10.0, &mouth, 10.0));
        m.sides(&top, 10.0, &outer, 9.0, |k| side_normal(k, nz, false));
        m.sides(&outer, 9.0, &outer, 0.0, |k| side_normal(k, 0.0, false));
        m.sides(&mouth, 10.0, &floor, 9.0, |k| side_normal(k, nz, true));
        m.sides(&floor, 9.0, &floor, 6.0, |k| side_normal(k, 0.0, true));
        m.add(plane([0.0, 0.0, 1.0]), cap(&floor, 6.0));
        m.add(plane([0.0, 0.0, -1.0]), cap_down(&outer, 0.0));
        let found = m.found(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0));
        assert_eq!(found.notes, Vec::<String>::new());
        let mut sides: Vec<(Side, f64)> = edges_of(&found.shapes)
            .iter()
            .map(|e| (e.feature.edge.unwrap().side, area(&e.region.outer)))
            .collect();
        sides.sort_by(|a, b| a.1.total_cmp(&b.1));
        assert_eq!(sides, [(Side::Inside, 280.0), (Side::Outside, 1200.0)]);
    }

    /// The bevelled block stood on its side in its file, placed with that
    /// side up, turned by 37° and lifted: the same edge, and the same key
    /// wherever it is moved, turned or lifted. If this fails, an edge is
    /// lost when its part is turned, or found where it is not.
    #[test]
    fn an_edge_is_found_on_a_part_stood_on_its_side_and_turned() {
        let block = bevelled_block(1.5, 45.0);
        for up in [Up::PlusY, Up::MinusX, Up::MinusZ] {
            let file = block.laid(up);
            let keys: Vec<String> = [(0.0, [0.0, 0.0], 0.0), (37.0, [12.0, 5.0], 0.0), (37.0, [3.0, 40.0], 2.5)]
                .iter()
                .map(|(turn, at, lift)| {
                    let found = file.found(&placing(up, *turn, *at, *lift));
                    assert_eq!(found.notes, Vec::<String>::new(), "{up:?} {turn}");
                    let edges = edges_of(&found.shapes);
                    assert_eq!(edges.len(), 1, "{up:?} {turn}");
                    let shape = edges[0].feature.edge.unwrap();
                    assert_eq!(shape.side, Side::Outside);
                    assert!((shape.width - 1.5).abs() < 1e-6 && (shape.angle.unwrap() - 45.0).abs() < 1e-6);
                    assert!((area(&edges[0].region.outer) - 1200.0).abs() < 1e-3);
                    assert!((edges[0].feature.floor - (8.5 + lift)).abs() < 1e-6);
                    edges[0].feature.key.clone()
                })
                .collect();
            assert!(keys.iter().all(|k| *k == keys[0]), "{keys:?}");
        }
    }

    /// A tied chamfer with a V-bit of 90° on the bevelled block's edge, which
    /// lies on the part's outline with waste beside it: the bit's flank goes
    /// down the bevel, its tip running beside the outline where the corner
    /// was, the bevel 1.5 wide at the top. If this fails, the bit runs on
    /// the wrong side of the edge, or at a depth that leaves a bevel of
    /// another width than the model's.
    #[test]
    fn a_tied_chamfer_on_an_edge_runs_down_its_bevel() {
        use crate::build::{build, Part};
        let block = bevelled_block(1.5, 45.0);
        let placed = PlacedModel {
            id: 1,
            ..placing(Up::PlusZ, 0.0, [10.0, 10.0], 0.0)
        };
        let found = block.found(&placed);
        let mut project = crate::project::tests::sample_with_model_shapes();
        project.base.thickness = 10.0;
        let design = project.design.as_mut().unwrap();
        design.models = vec![placed];
        design.regions.retain(|r| r.feature.is_none());
        let mut edge_id = 0;
        for (i, f) in found.shapes.iter().enumerate() {
            let id = 100 + i as u32;
            if f.feature.kind == FeatureKind::Edge {
                edge_id = id;
            }
            design.regions.push(crate::project::DesignRegion {
                id,
                color: None,
                layer: 1,
                outer: f.region.outer.clone(),
                holes: f.region.holes.clone(),
                open: false,
                feature: Some(crate::project::Feature { model: 1, ..f.feature.clone() }),
            });
        }
        let mut step = project.steps.iter().find(|s| s.id == "m-chamfer").unwrap().clone();
        step.region_ids = vec![edge_id];
        let mut bit = crate::tools::fixtures::v_bit();
        bit.tip_angle = Some(90.0);
        bit.cutting = crate::tools::fixtures::end_mill().cutting;
        project.tools.retain(|t| t.id != "t-vbit");
        project.tools.push(bit);
        project.steps = vec![step];
        let built = build(&project, "m-chamfer", Part::Pocket).unwrap();
        let outline = Region::new(rect(10.0, 10.0, 50.0, 40.0));
        let mut deepest = (0.0f64, 0.0f64);
        for s in built.interpreted.segments.iter().filter(|s| !s.rapid) {
            let q = s.to;
            // How far outside the outline the tip is, and how deep.
            let aside = if outline.contains([q[0], q[1]]) {
                -outline.distance_to_boundary([q[0], q[1]])
            } else {
                outline.distance_to_boundary([q[0], q[1]])
            };
            if q[2] < deepest.0 {
                deepest = (q[2], aside);
            }
        }
        let (depth, aside) = (-deepest.0, deepest.1);
        // The tip beside the outline, outside it, in the waste; the flank
        // of 45° meeting the top 1.5 inside it.
        assert!(aside >= -1e-6, "{aside}");
        // Its tip is 0.1 across: the flank begins 0.05 from the axis.
        assert!((depth - aside - (1.5 - 0.05)).abs() < 0.01, "{depth} {aside}");
        // As deep as the bevel and the tip clearance below it.
        assert!((depth - 1.5 - crate::project::DEFAULT_TIP_CLEARANCE).abs() < 0.01, "{depth}");
    }

    /// A shelf over a floor: what lies under it is not reached from above,
    /// by its area, as is the shelf's underside. If this fails, the card
    /// says nothing of an undercut.
    #[test]
    fn an_undercut_is_not_reached_from_above() {
        // A plate 40 by 30, 10 thick, with a slot cut in under its top from
        // one side, as `model::fixtures::undercut` has it: a floor at 3 from
        // x = 20 on, of which up to x = 30 lies under a shelf at 6.
        let mut m = Made::default();
        let plate = rect(0.0, 0.0, 40.0, 30.0);
        m.sides(&plate, 3.0, &plate, 0.0, |k| side_normal(k, 0.0, false));
        m.add(plane([0.0, 0.0, -1.0]), cap_down(&plate, 0.0));
        m.add(plane([0.0, 0.0, 1.0]), cap(&rect(0.0, 0.0, 30.0, 30.0), 10.0));
        m.add(plane([0.0, 0.0, 1.0]), cap(&rect(20.0, 0.0, 40.0, 30.0), 3.0));
        m.add(plane([0.0, 0.0, -1.0]), cap_down(&rect(20.0, 0.0, 30.0, 30.0), 6.0));
        let found = m.found(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0));
        // The shelf's underside, 10 by 30, and the floor under it.
        assert!((found.unreached - 600.0).abs() < 1e-6, "{}", found.unreached);
        assert_eq!(found.notes, [unreached_note(600.0)]);
    }

    /// Each sentence of what faces tell is of the kind its words say, and
    /// of none the page sorts before it (`web/src/model/notes.ts`). If this
    /// fails, the card counts an edge in part among holes not reached.
    #[test]
    fn every_note_of_edges_is_of_its_own_kind() {
        for (note, marker) in [
            (edge_in_part(2), "not cut by a chamfer"),
            (unreached_note(790.4), "Not reached from above:"),
            (unreached_note(0.2), "under 1 mm²"),
            (sloped_note(12), "Sloped or curved:"),
            (sloped_note(1), "1 face,"),
        ] {
            assert!(note.contains(marker), "{note}");
            for other in ["not reached", "is not cut from above", "its bottom is not given", "faces do not fit", "faces could not be read", "the triangles are believed"] {
                assert!(!note.contains(other), "{note}");
            }
        }
        assert_eq!(unreached_note(790.4), "Not reached from above: 790 mm² of faces that look down or lie under what is higher.");
        assert_eq!(sloped_note(12), "Sloped or curved: 12 faces, cut to the model later.");
        assert_eq!(edge_in_part(2), "A bevel or rounding along part of an edge only: 2, not cut by a chamfer.");
    }

    /// A part as the reader gives it, its numbers read as the page hands
    /// them on.
    fn real(json: &str) -> Made {
        let file: serde_json::Value = serde_json::from_str(json).unwrap();
        let numbers: Vec<f64> = file["triangles"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap() as f32 as f64).collect();
        Made {
            triangles: numbers
                .as_chunks::<9>()
                .0
                .iter()
                .map(|c| [[c[0], c[1], c[2]], [c[3], c[4], c[5]], [c[6], c[7], c[8]]])
                .collect(),
            faces: crate::holes::parse_faces(&file["faces"].to_string()).unwrap().unwrap(),
        }
    }

    /// A real hole right through with its mouth chamfered 1 wide at 45°:
    /// an inside edge round the hole; and the other real parts, of holes
    /// and flat faces only, have no edge and say nothing of edges. If this
    /// fails, the first real chamfered hole is not chamfered, or a part
    /// with none is said to have sloped faces.
    #[test]
    fn real_parts_have_the_edges_they_have() {
        let placed = PlacedModel {
            size: [60.0, 40.0, 10.0],
            ..placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0)
        };
        let found = real(include_str!("../tests/fixtures/faces/chamfmouth.json")).found(&placed);
        assert_eq!(found.notes, Vec::<String>::new());
        let edges = edges_of(&found.shapes);
        assert_eq!(edges.len(), 1);
        let shape = edges[0].feature.edge.unwrap();
        assert_eq!(shape.side, Side::Inside);
        assert!((shape.width - 1.0).abs() < 1e-3 && (shape.angle.unwrap() - 45.0).abs() < 1e-3, "{shape:?}");
        assert!((edges[0].feature.top.unwrap() - 10.0).abs() < 1e-3 && (edges[0].feature.floor - 9.0).abs() < 1e-3);
        assert!(edges[0].region.outer.iter().all(|p| (distance(*p, [30.0, 20.0]) - 3.0).abs() < 0.01));
        for json in [
            include_str!("../tests/fixtures/faces/counterbore.json"),
            include_str!("../tests/fixtures/faces/point-118.json"),
            include_str!("../tests/fixtures/faces/through-hole.json"),
            include_str!("../tests/fixtures/faces/two-halves.json"),
            include_str!("../tests/fixtures/faces/coaxial.json"),
        ] {
            let part = real(json);
            let (low, high) = crate::model::extent(&part.triangles).unwrap();
            let found = part.found(&PlacedModel {
                size: [high[0] - low[0], high[1] - low[1], high[2] - low[2]],
                ..placed.clone()
            });
            assert!(edges_of(&found.shapes).is_empty());
            assert!(found.notes.iter().all(|n| !n.starts_with("Sloped") && !n.starts_with("A bevel")), "{:?}", found.notes);
        }
    }

    /// A block with one top edge rounded, all of it tilted by 5°: the
    /// rounding's top is not level, and it is no edge but a curved face. If
    /// this fails, a corner-rounding bit is run at one height along an edge
    /// that falls away under it.
    #[test]
    fn a_rounding_whose_top_is_not_level_is_no_edge() {
        let r = 2.0;
        let steps = 6;
        let quarter = std::f64::consts::FRAC_PI_2;
        // The profile across the rounded edge, in y and z.
        let profile: Vec<[f64; 2]> = (0..=steps)
            .map(|s| {
                let a = s as f64 / steps as f64 * quarter;
                [r - r * a.cos(), 10.0 - r + r * a.sin()]
            })
            .collect();
        let tilt = |p: [f64; 3]| {
            let (s, c) = 5f64.to_radians().sin_cos();
            [p[0] * c - p[2] * s, p[1], p[0] * s + p[2] * c]
        };
        let q = |x: f64, y: f64, z: f64| tilt([x, y, z]);
        let mut m = Made::default();
        let rounding: Vec<Triangle> = (0..steps)
            .flat_map(|i| {
                let (a, b) = (profile[i], profile[i + 1]);
                vec![[q(0.0, a[0], a[1]), q(40.0, a[0], a[1]), q(40.0, b[0], b[1])], [q(0.0, a[0], a[1]), q(40.0, b[0], b[1]), q(0.0, b[0], b[1])]]
            })
            .collect();
        m.add(round(FaceKind::Cylinder, tilt([1.0, 0.0, 0.0]), q(0.0, r, 10.0 - r), r), rounding);
        m.add(plane(tilt([0.0, 0.0, 1.0])), vec![[q(0.0, r, 10.0), q(40.0, r, 10.0), q(40.0, 30.0, 10.0)], [q(0.0, r, 10.0), q(40.0, 30.0, 10.0), q(0.0, 30.0, 10.0)]]);
        m.add(plane([0.0, -1.0, 0.0]), vec![[q(0.0, 0.0, 0.0), q(40.0, 0.0, 0.0), q(40.0, 0.0, 10.0 - r)], [q(0.0, 0.0, 0.0), q(40.0, 0.0, 10.0 - r), q(0.0, 0.0, 10.0 - r)]]);
        m.add(plane([0.0, 1.0, 0.0]), vec![[q(0.0, 30.0, 0.0), q(0.0, 30.0, 10.0), q(40.0, 30.0, 10.0)], [q(0.0, 30.0, 0.0), q(40.0, 30.0, 10.0), q(40.0, 30.0, 0.0)]]);
        for x in [0.0, 40.0] {
            let mut ring = vec![q(x, 0.0, 0.0)];
            ring.extend(profile.iter().map(|p| q(x, p[0], p[1])));
            ring.extend([q(x, 30.0, 10.0), q(x, 30.0, 0.0)]);
            m.add(plane(tilt([if x == 0.0 { -1.0 } else { 1.0 }, 0.0, 0.0])), (1..ring.len() - 1).map(|i| [ring[0], ring[i], ring[i + 1]]).collect());
        }
        m.add(plane(tilt([0.0, 0.0, -1.0])), cap_down(&rect(0.0, 0.0, 40.0, 30.0), 0.0).into_iter().map(|t| t.map(|p| q(p[0], p[1], p[2]))).collect());
        let found = m.found(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0));
        assert!(edges_of(&found.shapes).is_empty());
        // The rounding and the top, sloped and curved; the bottom, tilted,
        // looks down.
        // and its upper side, its draft looking up, are sloped.
        assert!(found.notes.contains(&sloped_note(3)), "{:?}", found.notes);
    }

    /// A tool as a chamfer takes it, with cutting numbers.
    fn vee(angle: f64, diameter: f64) -> crate::tools::Tool {
        let mut bit = crate::tools::fixtures::v_bit();
        bit.id = "t-edge".into();
        bit.name = format!("{angle}° V Ø{diameter}");
        bit.tip_angle = Some(angle);
        bit.diameter = diameter;
        bit.cutting = crate::tools::fixtures::end_mill().cutting;
        bit
    }

    fn rounder(corner: f64, tip: Option<f64>) -> crate::tools::Tool {
        let mut bit = crate::tools::fixtures::fillet_bit();
        bit.id = "t-edge".into();
        bit.name = format!("R{corner} corner rounding");
        bit.corner_radius = Some(corner);
        bit.tip_diameter = tip;
        bit.diameter = 2.0 * (corner + tip.unwrap_or(0.0) / 2.0);
        bit
    }

    /// How high a bit's surface is above its tip at `rho` from its axis.
    fn lift_of(bit: &crate::tools::Tool, rho: f64) -> Option<f64> {
        let tip = bit.tip_diameter.unwrap_or(0.0) / 2.0;
        if rho > bit.diameter / 2.0 + 1e-9 {
            return None;
        }
        Some(match bit.kind {
            crate::tools::ToolKind::CornerRound => {
                let r = bit.corner_radius.unwrap();
                let out = (rho - tip).clamp(0.0, r);
                (r * r - (r - out) * (r - out)).max(0.0).sqrt()
            }
            _ => (rho - tip).max(0.0) / (bit.tip_angle.unwrap() / 2.0).to_radians().tan(),
        })
    }

    /// A project with a tied chamfer, its part's shapes with their ids, and
    /// what its build gives.
    type Chamfered = (crate::project::Project, Vec<(u32, Found)>, Result<crate::build::Built, Vec<String>>);

    /// A part placed at (10, 10) in stock `thickness` thick, its shapes
    /// written, and a chamfer tied to the model on its edge or edges with
    /// `bit`: the project, the shapes' ids, and what the build gives.
    fn chamfered(
        made: &Made,
        thickness: f64,
        bit: crate::tools::Tool,
    ) -> Chamfered {
        let placed = PlacedModel {
            id: 1,
            ..placing(Up::PlusZ, 0.0, [10.0, 10.0], 0.0)
        };
        let found = made.found(&placed);
        let mut project = crate::project::tests::sample_with_model_shapes();
        project.base.thickness = thickness;
        let design = project.design.as_mut().unwrap();
        design.models = vec![placed];
        design.regions.retain(|r| r.feature.is_none());
        let mut shapes = Vec::new();
        for (i, f) in found.shapes.iter().enumerate() {
            let id = 100 + i as u32;
            design.regions.push(crate::project::DesignRegion {
                id,
                color: None,
                layer: 1,
                outer: f.region.outer.clone(),
                holes: f.region.holes.clone(),
                open: false,
                feature: Some(crate::project::Feature { model: 1, ..f.feature.clone() }),
            });
            shapes.push((id, f.clone()));
        }
        let mut step = project.steps.iter().find(|s| s.id == "m-chamfer").unwrap().clone();
        step.region_ids = shapes.iter().filter(|(_, f)| f.feature.kind == FeatureKind::Edge).map(|(id, _)| *id).collect();
        assert!(!step.region_ids.is_empty(), "{:?}", found.notes);
        if let crate::project::Task::Chamfer { tool_id, .. } = &mut step.task {
            *tool_id = Some(bit.id.clone());
        }
        project.tools.retain(|t| t.id != bit.id);
        project.tools.push(bit);
        project.steps = vec![step];
        let built = crate::build::build(&project, "m-chamfer", crate::build::Part::Pocket);
        (project, shapes, built)
    }

    /// The bit run along a built file's cutting moves, held against the
    /// part: the most it cuts below the part's top anywhere, and, over the
    /// band of each of `edges` away from its corners, the most the surface
    /// it leaves is off the model's. Seen on a grid of `step` over where it
    /// cut.
    fn carved(made: &Made, built: &crate::build::Built, bit: &crate::tools::Tool, thickness: f64, edges: &[&Found]) -> (f64, f64) {
        let placed = placing(Up::PlusZ, 0.0, [10.0, 10.0], 0.0);
        let laid = placed.place(&made.triangles);
        let solid = crate::holes::Solid::new(&laid);
        // Where the axis is, every tenth of a millimetre along the moves.
        let mut axis: Vec<P3> = Vec::new();
        for s in built.interpreted.segments.iter().filter(|s| !s.rapid) {
            let (a, b) = (s.from, s.to);
            let n = (distance([a[0], a[1]], [b[0], b[1]]).max((a[2] - b[2]).abs()) / 0.1).ceil().max(1.0) as usize;
            for k in 0..=n {
                let t = k as f64 / n as f64;
                axis.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, thickness + a[2] + (b[2] - a[2]) * t]);
            }
        }
        let reach = bit.diameter / 2.0;
        let cell = reach.max(0.5);
        let mut grid: std::collections::HashMap<(i64, i64), Vec<P3>> = std::collections::HashMap::new();
        for q in &axis {
            grid.entry(((q[0] / cell).floor() as i64, (q[1] / cell).floor() as i64)).or_default().push(*q);
        }
        let (low, high) = axis.iter().fold(([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]), |(l, h), q| {
            ([l[0].min(q[0]), l[1].min(q[1])], [h[0].max(q[0]), h[1].max(q[1])])
        });
        let step = 0.1;
        let (mut gouge, mut off) = (0.0f64, 0.0f64);
        let mut x = low[0] - reach;
        while x <= high[0] + reach {
            let mut y = low[1] - reach;
            while y <= high[1] + reach {
                let (cx, cy) = ((x / cell).floor() as i64, (y / cell).floor() as i64);
                let mut cut = f64::INFINITY;
                for gx in cx - 1..=cx + 1 {
                    for gy in cy - 1..=cy + 1 {
                        for q in grid.get(&(gx, gy)).into_iter().flatten() {
                            if let Some(l) = lift_of(bit, distance([x, y], [q[0], q[1]])) {
                                cut = cut.min(q[2] + l);
                            }
                        }
                    }
                }
                if let (true, Some(top)) = (cut.is_finite(), solid.top_at(x, y)) {
                    gouge = gouge.max(top - cut);
                    for e in edges {
                        let shape = e.feature.edge.unwrap();
                        let d = e.region.distance_to_boundary([x, y]);
                        let wood = (shape.side == Side::Inside) != e.region.contains([x, y]);
                        let corner = e.region.outer.iter().any(|c| distance(*c, [x, y]) < shape.width + reach + 0.5);
                        if wood && d > 0.05 && d < shape.width - 0.05 && !corner {
                            off = off.max((top - cut).abs());
                        }
                    }
                }
                y += step;
            }
            x += step;
        }
        (gouge, off)
    }

    /// The lower tier of a part, 40 by 30 and 10 high, its top edge bevelled
    /// 1 wide at 45° all round, and on it an upper tier `inset` in from the
    /// outline rising to 15.
    fn stepped(inset: f64) -> Made {
        let (outer, top, tier) = (
            rect(0.0, 0.0, 40.0, 30.0),
            rect(1.0, 1.0, 39.0, 29.0),
            rect(inset, inset, 40.0 - inset, 30.0 - inset),
        );
        let nz = 45f64.to_radians().sin();
        let mut m = Made::default();
        m.add(plane([0.0, 0.0, 1.0]), cap(&tier, 15.0));
        m.sides(&tier, 15.0, &tier, 10.0, |k| side_normal(k, 0.0, false));
        m.add(plane([0.0, 0.0, 1.0]), band(&top, 10.0, &tier, 10.0));
        m.sides(&top, 10.0, &outer, 9.0, |k| side_normal(k, nz, false));
        m.sides(&outer, 9.0, &outer, 0.0, |k| side_normal(k, 0.0, false));
        m.add(plane([0.0, 0.0, -1.0]), cap_down(&outer, 0.0));
        m
    }

    /// A bevel round a lower tier, with an upper tier 3 mm in from it rising
    /// 5 mm higher: a 90° V-bit 12 mm wide would cut the upper tier's wall
    /// from 12 mm up, and is refused with a width of bit that passes; one
    /// that wide passes, and so does the wide one with the upper tier 8 mm
    /// in, cutting nothing of the part but the bevel. If this fails, the
    /// bit's cone cuts a strip off the upper tier's wall all round.
    #[test]
    fn a_chamfer_is_held_against_what_stands_higher_on_its_wood_side() {
        let (_, _, built) = chamfered(&stepped(3.0), 15.0, vee(90.0, 12.0));
        let said = built.unwrap_err();
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].contains("would cut into the wall of shape") && said[0].ends_with("choose a bit no more than 6.4 mm wide."), "{said:?}");
        for (inset, bit) in [(3.0, vee(90.0, 6.4)), (8.0, vee(90.0, 12.0))] {
            let part = stepped(inset);
            let (_, shapes, built) = chamfered(&part, 15.0, bit.clone());
            let built = built.unwrap_or_else(|e| panic!("{inset}: {e:?}"));
            let edges: Vec<&Found> = shapes.iter().map(|(_, f)| f).filter(|f| f.feature.kind == FeatureKind::Edge).collect();
            let (gouge, off) = carved(&part, &built, &bit, 15.0, &edges);
            assert!(gouge < 0.02, "{inset}: {gouge}");
            assert!(off < 0.05, "{inset}: {off}");
        }
    }

    /// A plate whose top edges are rounded to 2 all round, with a
    /// corner-rounding bit of 2, with a tip and without: built, and cut to
    /// the rounding and nothing else of the part. If this fails, every
    /// outside rounding is refused for the bit that fits it, or the bit
    /// cuts the part off its model.
    #[test]
    fn an_outside_rounding_on_the_outline_is_rounded() {
        let part = rounded_block(2.0, 8);
        for tip in [Some(2.0), None] {
            let bit = rounder(2.0, tip);
            let (_, shapes, built) = chamfered(&part, 10.0, bit.clone());
            let built = built.unwrap_or_else(|e| panic!("{tip:?}: {e:?}"));
            let edges: Vec<&Found> = shapes.iter().map(|(_, f)| f).filter(|f| f.feature.kind == FeatureKind::Edge).collect();
            let (gouge, off) = carved(&part, &built, &bit, 10.0, &edges);
            assert!(gouge < 0.03, "{tip:?}: {gouge}");
            assert!(off < 0.05, "{tip:?}: {off}");
        }
    }

    /// A plate 60 by 40 by 10 with a pocket down to 3 and in it a boss 20 by
    /// 16 up to 8, its top edges and corners rounded to 1.
    fn boss_in_a_pocket() -> Made {
        let (plate, pocket) = (rect(0.0, 0.0, 60.0, 40.0), rect(8.0, 6.0, 52.0, 34.0));
        let (boss, foot) = rounded_box([20.0, 12.0, 40.0, 28.0], 3.0, 8.0, 1.0, 6, false);
        // The pocket's floor between its wall and the boss's foot, each
        // point of the foot seen from the boss's middle on the wall.
        let around: Vec<Point> = foot
            .iter()
            .map(|p| {
                let (dx, dy) = (p[0] - 30.0, p[1] - 20.0);
                let t = (22.0 / dx.abs().max(1e-12)).min(14.0 / dy.abs().max(1e-12));
                [30.0 + dx * t, 20.0 + dy * t]
            })
            .collect();
        let mut m = Made::default();
        m.add(plane([0.0, 0.0, 1.0]), band(&plate, 10.0, &pocket, 10.0));
        m.sides(&pocket, 10.0, &pocket, 3.0, |k| side_normal(k, 0.0, true));
        m.add(plane([0.0, 0.0, 1.0]), band(&around, 3.0, &foot, 3.0));
        m.sides(&plate, 10.0, &plate, 0.0, |k| side_normal(k, 0.0, false));
        m.add(plane([0.0, 0.0, -1.0]), cap_down(&plate, 0.0));
        for f in boss.faces {
            m.add(f.clone(), boss.triangles[f.first..f.first + f.count].to_vec());
        }
        m
    }

    /// A plate 60 by 40 by 10 with a pocket 30 by 20 down to 4, its mouth
    /// rounded to `r` all round, sharp in its corners.
    fn pocket_with_a_rounded_mouth(r: f64, steps: usize) -> Made {
        let (x0, y0, x1, y1) = (15.0, 10.0, 45.0, 30.0);
        let plate = rect(0.0, 0.0, 60.0, 40.0);
        let grown = |by: f64| rect(x0 - by, y0 - by, x1 + by, y1 + by);
        let quarter = std::f64::consts::FRAC_PI_2;
        let levels: Vec<(Vec<Point>, f64)> = (0..=steps)
            .map(|s| {
                let t = s as f64 / steps as f64 * quarter;
                (grown(r * (1.0 - t.cos())), 10.0 - r + r * t.sin())
            })
            .collect();
        let mut m = Made::default();
        m.add(plane([0.0, 0.0, 1.0]), band(&plate, 10.0, &levels[steps].0, 10.0));
        let corners = grown(r);
        let along = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], [0.0, -1.0, 0.0]];
        for k in 0..4 {
            let ts: Vec<Triangle> = (0..steps)
                .flat_map(|s| band(&levels[s].0, levels[s].1, &levels[s + 1].0, levels[s + 1].1)[2 * k..2 * k + 2].to_vec())
                .collect();
            let c = corners[k];
            m.add(round(FaceKind::Cylinder, along[k], [c[0], c[1], 10.0 - r], r), ts);
        }
        let pocket = grown(0.0);
        m.sides(&pocket, 10.0 - r, &pocket, 4.0, |k| side_normal(k, 0.0, true));
        m.add(plane([0.0, 0.0, 1.0]), cap(&pocket, 4.0));
        m.sides(&plate, 10.0, &plate, 0.0, |k| side_normal(k, 0.0, false));
        m.add(plane([0.0, 0.0, -1.0]), cap_down(&plate, 0.0));
        m
    }

    /// A rounding round a boss in a pocket and round a pocket's mouth, each
    /// with the corner-rounding bit of its radius: built, and cut to the
    /// rounding and nothing else; the pocket's corners, which a round bit
    /// cannot reach into, said. If this fails, a rounding on a boss is
    /// refused for the bit that fits it, or the bit cuts the part.
    #[test]
    fn a_rounding_on_a_boss_and_round_a_pockets_mouth_is_rounded() {
        for tip in [Some(2.0), None] {
            let boss = boss_in_a_pocket();
            let bit = rounder(1.0, tip);
            let (_, shapes, built) = chamfered(&boss, 10.0, bit.clone());
            let built = built.unwrap_or_else(|e| panic!("{tip:?}: {e:?}"));
            let edges: Vec<&Found> = shapes.iter().map(|(_, f)| f).filter(|f| f.feature.kind == FeatureKind::Edge).collect();
            assert_eq!(edges.len(), 1);
            let (gouge, off) = carved(&boss, &built, &bit, 10.0, &edges);
            assert!(gouge < 0.03 && off < 0.05, "{tip:?}: {gouge} {off}");
            assert!(!built.warnings.iter().any(|w| w.contains("left in its corners")), "{:?}", built.warnings);
            let mouth = pocket_with_a_rounded_mouth(1.5, 8);
            let bit = rounder(1.5, tip);
            let (_, shapes, built) = chamfered(&mouth, 10.0, bit.clone());
            let built = built.unwrap_or_else(|e| panic!("{tip:?}: {e:?}"));
            let edges: Vec<&Found> = shapes.iter().map(|(_, f)| f).filter(|f| f.feature.kind == FeatureKind::Edge).collect();
            assert_eq!((edges.len(), edges[0].feature.edge.unwrap().side), (1, Side::Inside));
            let (gouge, off) = carved(&mouth, &built, &bit, 10.0, &edges);
            assert!(gouge < 0.03 && off < 0.05, "{tip:?}: {gouge} {off}");
            assert!(
                built.warnings.iter().any(|w| w.contains("of the rounding of shape") && w.contains("left in its corners")),
                "{:?}",
                built.warnings
            );
        }
    }

    /// A pocket's mouth bevelled 1.5 wide at 45°, with a V-bit of 90° and
    /// 12 mm: what it leaves in the pocket's four corners is said, by its
    /// area and how much wood, as a pocket says what it leaves; round the
    /// block's outside, nothing is left and nothing said. If this fails,
    /// wood stands in the corners of a chamfered pocket without a word.
    #[test]
    fn what_a_chamfer_leaves_in_the_corners_of_a_mouth_is_said() {
        let (_, _, built) = chamfered(&pocket(true, 0.0), 10.0, vee(90.0, 12.0));
        let built = built.unwrap();
        let said: Vec<&String> = built.warnings.iter().filter(|w| w.contains("left in its corners")).collect();
        assert_eq!(said.len(), 1, "{:?}", built.warnings);
        // Of the mouth 1 wide here: up to its corner's diagonal less its
        // side, 0.41 of its width, over about its width squared a corner.
        let words: Vec<&str> = said[0].split(' ').collect();
        let area: f64 = words[0].parse().unwrap();
        assert!(area > 2.0 && area < 4.0, "{}", said[0]);
        assert!(said[0].contains("a round bit does not reach into a corner."), "{}", said[0]);
        let (_, _, built) = chamfered(&bevelled_block(1.5, 45.0), 10.0, vee(90.0, 12.0));
        assert!(!built.unwrap().warnings.iter().any(|w| w.contains("left in its corners")));
    }

    /// A countersink over a hole that ends in a point: the V-bit's tip runs
    /// over the hole, which is air: built. If this fails, a countersink
    /// over a drilled hole is refused for a floor it does not have.
    #[test]
    fn a_countersink_over_a_pointed_hole_is_cut() {
        let (plate, sink, narrow) = (circle(0.0, 0.0, 20.0, 64), circle(0.0, 0.0, 6.0, 64), circle(0.0, 0.0, 3.0, 64));
        let tip = 4.0 - 3.0 / 59f64.to_radians().tan();
        let mut m = Made::default();
        m.add(round(FaceKind::Cylinder, [0.0, 0.0, 1.0], [0.0, 0.0, 0.0], 20.0), band(&plate, 10.0, &plate, 0.0));
        m.add(plane([0.0, 0.0, 1.0]), band(&plate, 10.0, &sink, 10.0));
        m.add(
            PartFace {
                semi_angle: Some(45f64.to_radians()),
                reversed: true,
                ..round(FaceKind::Cone, [0.0, 0.0, 1.0], [0.0, 0.0, 7.0], 3.0)
            },
            band(&sink, 10.0, &narrow, 7.0),
        );
        m.add(
            PartFace {
                reversed: true,
                ..round(FaceKind::Cylinder, [0.0, 0.0, 1.0], [0.0, 0.0, 4.0], 3.0)
            },
            band(&narrow, 7.0, &narrow, 4.0),
        );
        m.add(
            PartFace {
                semi_angle: Some(59f64.to_radians()),
                reversed: true,
                ..round(FaceKind::Cone, [0.0, 0.0, 1.0], [0.0, 0.0, 4.0], 3.0)
            },
            (0..64).map(|i| [[narrow[i][0], narrow[i][1], 4.0], [narrow[(i + 1) % 64][0], narrow[(i + 1) % 64][1], 4.0], [0.0, 0.0, tip]]).collect(),
        );
        m.add(plane([0.0, 0.0, -1.0]), cap_down(&plate, 0.0));
        let found = m.found(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0));
        assert!(found.shapes.iter().any(|f| f.feature.kind == FeatureKind::Hole));
        let bit = vee(90.0, 12.0);
        let (_, shapes, built) = chamfered(&m, 10.0, bit.clone());
        let built = built.unwrap();
        let edges: Vec<&Found> = shapes.iter().map(|(_, f)| f).filter(|f| f.feature.kind == FeatureKind::Edge).collect();
        let (gouge, _) = carved(&m, &built, &bit, 10.0, &edges);
        assert!(gouge < 0.02, "{gouge}");
    }

    /// A hole of 10 right through with its mouth rounded to 1.5, the
    /// rounding in many facets, as the reader meshes it at its finest: one
    /// inside rounding round the hole. If this fails, a rounded mouth read
    /// finely is named as a rounding along part of an edge.
    #[test]
    fn a_finely_meshed_rounded_mouth_is_an_edge() {
        let steps = 63;
        let n = 128;
        let plate = circle(30.0, 20.0, 20.0, n);
        let rings: Vec<(Vec<Point>, f64)> = (0..=steps)
            .map(|s| {
                let t = s as f64 / steps as f64 * std::f64::consts::FRAC_PI_2;
                (circle(30.0, 20.0, 5.0 + 1.5 * (1.0 - t.cos()), n), 8.5 + 1.5 * t.sin())
            })
            .collect();
        let mut m = Made::default();
        m.add(round(FaceKind::Cylinder, [0.0, 0.0, 1.0], [30.0, 20.0, 0.0], 20.0), band(&plate, 10.0, &plate, 0.0));
        m.add(plane([0.0, 0.0, 1.0]), band(&plate, 10.0, &rings[steps].0, 10.0));
        m.add(
            PartFace {
                minor: Some(1.5),
                ..round(FaceKind::Torus, [0.0, 0.0, 1.0], [30.0, 20.0, 8.5], 6.5)
            },
            (0..steps).flat_map(|s| band(&rings[s].0, rings[s].1, &rings[s + 1].0, rings[s + 1].1)).collect(),
        );
        m.add(
            PartFace {
                reversed: true,
                ..round(FaceKind::Cylinder, [0.0, 0.0, 1.0], [30.0, 20.0, 0.0], 5.0)
            },
            band(&rings[0].0, 8.5, &rings[0].0, 0.0),
        );
        m.add(plane([0.0, 0.0, -1.0]), inside_out(&band(&plate, 0.0, &rings[0].0, 0.0)));
        let found = m.found(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0));
        assert_eq!(found.notes, Vec::<String>::new());
        let edges = edges_of(&found.shapes);
        assert_eq!(edges.len(), 1);
        let shape = edges[0].feature.edge.unwrap();
        assert_eq!((shape.side, shape.radius), (Side::Inside, Some(1.5)));
    }

    /// A block whose walls are drafted by 5° all the way down to its bottom,
    /// and one bevelled at 10°: the draft is no edge but four sloped faces;
    /// the bevel of 10° is an edge. A dome on a round boss and a cone coming
    /// to a point on one: sloped or curved, and no edge in part. If this
    /// fails, a drafted wall is offered as a bevel no V-bit cuts, or a dome
    /// is said to be an edge.
    #[test]
    fn a_draft_a_dome_and_a_cone_to_a_point_are_no_edges() {
        let drafted = |angle: f64| {
            let inset = 10.0 * angle.to_radians().tan();
            let (top, outer) = (rect(inset, inset, 40.0 - inset, 30.0 - inset), rect(0.0, 0.0, 40.0, 30.0));
            let mut m = Made::default();
            m.add(plane([0.0, 0.0, 1.0]), cap(&top, 10.0));
            m.sides(&top, 10.0, &outer, 0.0, |k| side_normal(k, angle.to_radians().sin(), false));
            m.add(plane([0.0, 0.0, -1.0]), cap_down(&outer, 0.0));
            m
        };
        let found = drafted(5.0).found(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0));
        assert!(edges_of(&found.shapes).is_empty());
        assert_eq!(found.notes, [sloped_note(4)]);
        let found = bevelled_block(1.0, 10.0).found(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0));
        assert_eq!(edges_of(&found.shapes).len(), 1, "{:?}", found.notes);
        // A boss of 8 standing 4 on a plate, its top a half ball, or a cone
        // to a point.
        for dome in [true, false] {
            let (plate, foot) = (rect(-20.0, -20.0, 20.0, 20.0), circle(0.0, 0.0, 8.0, 64));
            let mut m = Made::default();
            let rings: Vec<(Vec<Point>, f64)> = (0..=8)
                .map(|s| {
                    let t = s as f64 / 8.0;
                    if dome {
                        let a = t * std::f64::consts::FRAC_PI_2;
                        (circle(0.0, 0.0, (8.0 * a.cos()).max(1e-3), 64), 14.0 + 8.0 * a.sin())
                    } else {
                        (circle(0.0, 0.0, (8.0 * (1.0 - t)).max(1e-3), 64), 14.0 + 4.0 * t)
                    }
                })
                .collect();
            m.add(
                if dome {
                    round(FaceKind::Sphere, [0.0, 0.0, 1.0], [0.0, 0.0, 14.0], 8.0)
                } else {
                    PartFace {
                        semi_angle: Some(2f64.atan()),
                        ..round(FaceKind::Cone, [0.0, 0.0, -1.0], [0.0, 0.0, 14.0], 8.0)
                    }
                },
                (0..8).flat_map(|s| band(&rings[s].0, rings[s].1, &rings[s + 1].0, rings[s + 1].1)).collect(),
            );
            m.add(round(FaceKind::Cylinder, [0.0, 0.0, 1.0], [0.0, 0.0, 10.0], 8.0), band(&foot, 14.0, &foot, 10.0));
            let square: Vec<Point> = (0..64)
                .map(|k| {
                    let a = k as f64 / 64.0 * std::f64::consts::TAU;
                    let (c, s) = (a.cos(), a.sin());
                    let m = c.abs().max(s.abs());
                    [20.0 * c / m, 20.0 * s / m]
                })
                .collect();
            m.add(plane([0.0, 0.0, 1.0]), band(&square, 10.0, &foot, 10.0));
            m.sides(&plate, 10.0, &plate, 0.0, |k| side_normal(k, 0.0, false));
            m.add(plane([0.0, 0.0, -1.0]), cap_down(&plate, 0.0));
            let found = m.found(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0));
            assert!(edges_of(&found.shapes).is_empty());
            assert_eq!(found.notes, [sloped_note(1)], "{dome}");
        }
    }

    /// A block with a bevel round its top and a pocket with a bevel round
    /// its mouth, their feet at one height, as `features_with` writes them:
    /// one key, the second with its number. The block's bevel taken off in
    /// the file: the pocket's bevel is the pocket's, and the block's is
    /// lost, whatever the numbers of their keys. If this fails, the step
    /// that shaped the block's outside shapes the pocket's mouth.
    #[test]
    fn keys_numbered_in_their_order_are_not_trusted() {
        let both = |outside: bool| {
            let (outer, top) = (rect(0.0, 0.0, 40.0, 30.0), rect(1.0, 1.0, 39.0, 29.0));
            let (mouth, floor) = (rect(9.0, 7.0, 31.0, 23.0), rect(10.0, 8.0, 30.0, 22.0));
            let nz = 45f64.to_radians().sin();
            let mut m = Made::default();
            if outside {
                m.add(plane([0.0, 0.0, 1.0]), band(&top, 10.0, &mouth, 10.0));
                m.sides(&top, 10.0, &outer, 9.0, |k| side_normal(k, nz, false));
                m.sides(&outer, 9.0, &outer, 0.0, |k| side_normal(k, 0.0, false));
            } else {
                m.add(plane([0.0, 0.0, 1.0]), band(&outer, 10.0, &mouth, 10.0));
                m.sides(&outer, 10.0, &outer, 0.0, |k| side_normal(k, 0.0, false));
            }
            m.sides(&mouth, 10.0, &floor, 9.0, |k| side_normal(k, nz, true));
            m.sides(&floor, 9.0, &floor, 6.0, |k| side_normal(k, 0.0, true));
            m.add(plane([0.0, 0.0, 1.0]), cap(&floor, 6.0));
            m.add(plane([0.0, 0.0, -1.0]), cap_down(&outer, 0.0));
            m
        };
        let placed = placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0);
        let was = both(true).found(&placed).shapes;
        let now = both(false).found(&placed).shapes;
        let edges = |s: &[Found]| -> Vec<(usize, Side, String)> {
            s.iter()
                .enumerate()
                .filter(|(_, f)| f.feature.kind == FeatureKind::Edge)
                .map(|(i, f)| (i, f.feature.edge.unwrap().side, f.feature.key.clone()))
                .collect()
        };
        let (old_edges, new_edges) = (edges(&was), edges(&now));
        assert_eq!(old_edges.len(), 2);
        assert!(old_edges.iter().any(|(_, _, k)| k.ends_with("#2")), "{old_edges:?}");
        assert_eq!(new_edges.len(), 1);
        let old: Vec<_> = was.iter().map(|f| (f.region.clone(), f.feature.clone())).collect();
        let found = crate::matching::match_features(&old, &now);
        for (i, side, _) in &old_edges {
            let expected = (*side == Side::Inside).then_some(new_edges[0].0);
            assert_eq!(found[*i], expected, "{side:?}");
        }
    }
}
