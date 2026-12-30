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
//! **A plain edge** is a sharp one, neither bevelled nor rounded: a level
//! line where a level face of the part that looks up meets an upright wall
//! that goes down from it, all the way round a closed ring at one height.
//! Just under the line is the part and nothing of it is over it; into the
//! material from it the top goes on level; on its other
//! side, just under it, is air; and nothing of the part is over the air
//! there either, so that it is reached from above. The top rim of a round
//! hole, of a way through, of a pocket, the rim round the top of an island
//! and the part's outer top edge are plain edges, where they are sharp.
//! Its shape is the ring itself, filled, of width 0, its top and its foot
//! the line's height; its side is where the air is: inside the ring, as of
//! a hole or a pocket, an inside edge; outside it, as of the part's outline
//! or an island, an outside one.
//!
//! The rings are found from the tops of the part's upright triangles: each
//! level side of one that has the rest of its triangle below it is a piece,
//! held against the solid a quarter, a half and three quarters along it, a
//! [`HAIR`] over and under the piece's middle height, [`BESIDE`] and [`FAR`]
//! into the material: so a piece is level along itself, and the top beside
//! it over [`FAR`], to about the hair, half a degree, and a piece whose ends
//! are a few thousandths apart in height already fails. Pieces whose ends
//! meet, within [`MEET`] across and [`SAME`] in height, are stitched into
//! rings; a ring is kept where it closes, each of its corners the end of
//! two pieces and no more, its pieces within [`SAME`] of one height, and
//! they say its side alike. A rim with a bevel or a rounding is not one:
//! its wall's top meets no level face; and a ring that would lie on a
//! bevel's or rounding's foot or top line is dropped, so that no rim is two
//! shapes. A bevel more than about 84° off upright, all but level, is no
//! edge but a sloped face (its foot is not told), and its wall's top no
//! plain edge either, the top beside it not level within half a degree. A rim sharp along part of its length
//! only, or not level all round, as of a hole across a step between two
//! levels or of a rebate where it runs out to the side, closes no ring and
//! is no shape, nor named: nearly every part has some. A wall's foot, a
//! concave corner, is the bottom of its triangles and never a piece, nor is
//! an edge that looks down, nor one under something of the part.
//!
//! **Of a tilted part** ([`crate::tilt`]) an edge is upright, and its top
//! level, only within what a hole of it is upright within: a bevel or a
//! rounding that leans by more is no edge, and is named ([`lean`]), and a
//! sharp rim of a wall that does is no plain edge.
//!
//! **Not reached from above**: what looks down, above the part's bottom,
//! and what looks up under something of the part higher, by its area.
//!
//! **Sloped or curved**: a face that is none of the above, nor of a hole,
//! nor upright, nor level; and every face of a bevel or a rounding as well,
//! all round a rim or along part of it, named or a shape, beside its edge:
//! so a pocket may cut a bevel no V-bit of its angle is at hand for, and the
//! face is counted twice, once in its edge and once in a slope. Such
//! faces that hang together, sharing a corner, are one shape seen from
//! above ([`Surface`]): of what of them looks up and is reached from above,
//! each region big enough to be a floor, from its highest point to its
//! lowest. A pocket down to the part may be held to
//! such shapes.

use crate::geom::boolean::{difference, intersection, union};
use crate::geom::offset::total_area;
use crate::geom::{distance, length, Point, Region, Ring};
use crate::holes::{cross, dot, norm, unit, z_range, FaceKind, Reading, UPRIGHT};
use crate::model::Triangle;
use crate::progress::{self, Stage};
use crate::project::{EdgeShape, Side};
use crate::toolpath::P3;

mod lean;
mod over;
pub use lean::leaning_note;

/// A level edge, as it lies in the stock.
#[derive(Debug, Clone, PartialEq)]
pub struct Edge {
    /// Where the sharp corner was seen from above: the band's outer ring
    /// filled, for an outside edge, its hole filled for an inside one. Of a
    /// plain edge, its ring filled. Of an edge along part of a rim, the rim
    /// filled, or its hole: where the corner would be, along the stretch
    /// the band's foot, beyond it the rim as the part has it.
    pub region: Region,
    /// The height of the part's top it is shaped from, and of its foot: of
    /// a plain edge, both the height of its line.
    pub top: f64,
    pub floor: f64,
    /// Its `along` is never set here: the shape's ring is thinned when it is
    /// written, and its stretch is placed on that ring ([`Edge::stretch`]).
    pub edge: EdgeShape,
    /// Of an edge along part of a rim only: where its stretch lies.
    pub stretch: Option<Stretched>,
}

/// Where an edge along part of a rim lies: its band seen from above, and of
/// the stretch of its region's outer ring its foot runs along, one end, a
/// point halfway along it and the other end, which say which way round the
/// ring it goes.
#[derive(Debug, Clone, PartialEq)]
pub struct Stretched {
    pub band: Region,
    pub ends: [Point; 3],
}

/// Whether an edge is a plain one: sharp, of no width, neither a bevel nor
/// a rounding.
pub fn is_plain(edge: &EdgeShape) -> bool {
    edge.width == 0.0 && edge.angle.is_none() && edge.radius.is_none()
}

/// What faces tell of a part beyond its holes.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Seen {
    /// The edges with a bevel or a rounding, all round or along part of a
    /// rim.
    pub edges: Vec<Edge>,
    /// The plain edges, sharp all round.
    pub plain: Vec<Edge>,
    /// How much of the part's faces cannot be reached from above, mm².
    pub unreached: f64,
    pub notes: Vec<String>,
    /// How many bevels or roundings along part of an edge are no shape, which
    /// a note of [`edge_in_part`] counts.
    pub in_part: usize,
    /// The sloped or curved faces, as the shapes they make seen from above:
    /// see [`Surface`].
    pub surfaces: Vec<Surface>,
}

/// Sloped or curved faces of a part that hang together, as one shape seen
/// from above: what of them looks up and is reached from above, a region
/// of that of at least [`crate::model::FLOOR_AREA`]. A fillet round a
/// pocket's floor is a ring; a dome a disc; a face under an overhang is one
/// only where it is seen.
#[derive(Debug, Clone, PartialEq)]
pub struct Surface {
    /// Where it lies seen from above, as placed in the stock: its outer ring
    /// and its holes.
    pub region: Region,
    /// Its highest point and its lowest, of what of it is seen in the
    /// region, mm above the stock's bottom.
    pub top: f64,
    pub floor: f64,
    /// How many faces are seen in it.
    pub faces: usize,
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
/// own, for the part's row in the page's layers.
pub fn edge_in_part(count: usize) -> String {
    format!("A bevel or rounding along part of an edge that is not one even strip: {count}, not cut by a chamfer.")
}

pub fn unreached_note(area: f64) -> String {
    let area = if area < 1.0 { "under 1".to_string() } else { format!("{}", area.round()) };
    format!("Not reached from above: {area} mm² of faces that look down or lie under what is higher.")
}

/// The card's count of a part's sloped or curved faces, `count` of them,
/// `banded` of them the faces of bevels or roundings that are edges too, and
/// the `shapes` they make ([`Surface`]). Where they make none: whether any
/// of them is `seen` from above at all, or only in pieces too small.
pub fn sloped_note(count: usize, banded: usize, shapes: usize, seen: bool) -> String {
    let faces = if count == 1 { "1 face".to_string() } else { format!("{count} faces") };
    let faces = match banded {
        0 => faces,
        b if b >= count && count == 1 => format!("{faces}, of a bevel or rounding"),
        b if b >= count => format!("{faces}, of bevels or roundings"),
        b => format!("{faces}, {b} of them of bevels or roundings"),
    };
    match shapes {
        0 if seen => format!("Sloped or curved: {faces}, seen from above only in pieces too small to be shapes."),
        0 if count == 1 => format!("Sloped or curved: {faces}, not seen from above."),
        0 => format!("Sloped or curved: {faces}, none of them seen from above."),
        1 => format!("Sloped or curved: {faces}, as 1 shape a pocket down to the part can be held to."),
        n => format!("Sloped or curved: {faces}, as {n} shapes a pocket down to the part can be held to."),
    }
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
    // What looks up, down or level, within what the part is upright within.
    let sin = placing.upright.sin();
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
    // Of each face, its triangles that look up: what a sloped or curved one
    // is seen as, where nothing of the part stands over them. And every
    // triangle that looks down but for the bottom's: what may stand over.
    let mut up: Vec<Vec<Triangle>> = vec![Vec::new(); faces.len()];
    let mut over: Vec<Triangle> = Vec::new();
    for (i, look) in looks.iter().enumerate() {
        if look.is_none() {
            continue;
        }
        let mut counted = 0;
        let triangles = outward(i);
        for (t, n, a) in &triangles {
            let c = centroid(t);
            let hidden = if n[2] < -sin {
                let above = c[2] > reading.bottom + crate::model::LEVEL;
                if above {
                    over.push(*t);
                }
                above
            } else if n[2] > sin {
                up[i].push(*t);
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
    // Told of a tilted part as of any other, and then those that lean set
    // aside, so that they can be named: how many, and by how much at most.
    let leaning = lean::Leaning::of(reading);
    let mut leant = (0usize, 0.0f64);
    let nearly = UPRIGHT.sin();
    for (i, face) in faces.iter().enumerate() {
        if told[i] || looks[i].is_none() {
            continue;
        }
        let triangles = outward(i);
        if triangles.is_empty() || triangles.iter().any(|(_, n, _)| n[2] < -nearly) {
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
        let level = |d: &P3| d[2].abs() <= nearly;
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
                (nz > nearly && nz < UPRIGHT.cos()).then(|| Shaped::Bevel(nz.asin().to_degrees()))
            }
            FaceKind::Cone => {
                let upright = axis.is_some_and(|d| up(&d));
                let all_up = triangles.iter().all(|(_, n, _)| n[2] > nearly && n[2] < UPRIGHT.cos());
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
                        let l = length(w[0], w[1]).max(1e-12);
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
        let lean = leaning.as_ref().and_then(|l| l.lean(face, &triangles, top, floor));
        // One that leans by more than a little ends as no level edge does.
        if let Some(lean) = lean.as_ref().filter(|l| l.an_edge) {
            leant = (leant.0 + 1, leant.1.max(lean.by));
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
        if let Some(lean) = lean {
            leant = (leant.0 + 1, leant.1.max(lean.by));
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
    // The faces of the bands of bevels and roundings that are no cap: told
    // as edges, and sloped faces all the same.
    let mut banded = vec![false; faces.len()];
    // Each group's triangles seen from above, with its top: what a rim
    // filled is made of, for an edge along part of it.
    let from_above = |c: &Candidate| -> Vec<Region> {
        outward(c.face)
            .iter()
            .filter_map(|(t, _, _)| {
                let ring: Ring = t.iter().map(|p| [p[0], p[1]]).collect();
                (crate::geom::ring_area(&ring).abs() > 1e-9).then(|| Region::new(ring))
            })
            .collect()
    };
    let every_band: Vec<(f64, Vec<Region>)> = groups
        .iter()
        .map(|g| (g[0].top, g.iter().flat_map(|c| from_above(c)).collect()))
        .collect();
    // The rims filled at each top, worked out once for each.
    let mut filled_at: Vec<(f64, Rim)> = Vec::new();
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
            let shape = |side: Side| EdgeShape {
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
                along: None,
            };
            match side {
                Some(side) => edges.push(Edge {
                    region: Region::new(match side {
                        Side::Inside => band.holes[0].clone(),
                        _ => band.outer.clone(),
                    }),
                    top,
                    floor,
                    edge: shape(side),
                    stretch: None,
                }),
                None if whole => in_part += 1,
                None => {
                    let filled = match filled_at.iter().find(|(t, _)| (t - top).abs() <= SAME) {
                        Some((_, f)) => f,
                        None => {
                            filled_at.push((top, rim_filled(reading, top, &every_band)));
                            &filled_at.last().expect("pushed").1
                        }
                    };
                    match along_part(&band, &triangles, top, floor, width, filled) {
                        Some((region, side, ends)) => edges.push(Edge {
                            region,
                            top,
                            floor,
                            edge: shape(side),
                            stretch: Some(Stretched { band: band.clone(), ends }),
                        }),
                        None => in_part += 1,
                    }
                }
            }
        }
        if !cap {
            for c in &group {
                reading.told.borrow_mut()[c.face] = true;
                banded[c.face] = true;
            }
        }
    }

    // What is sloped or curved, and none of the above but a bevel's or a
    // rounding's faces: those are a slope too, beside their edge, so that a
    // pocket down to the part may cut a bevel no V-bit of its angle is at
    // hand for.
    let told = reading.told.borrow();
    let sloped: Vec<usize> = faces
        .iter()
        .enumerate()
        .filter(|(i, f)| {
            if (told[*i] && !banded[*i]) || all_unreached[*i] || !reading.kept[*i] {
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
            let flat = normals.iter().all(|n| n[2].abs() >= placing.upright.cos());
            !normals.is_empty() && !upright && !flat
        })
        .map(|(i, _)| i)
        .collect();
    let (surfaces, seen) = surfaces_of(reading, &sloped, &up, &over);

    let mut notes = Vec::new();
    if in_part > 0 {
        notes.push(edge_in_part(in_part));
    }
    if leant.0 > 0 {
        notes.push(leaning_note(leant.0, leant.1));
    }
    if unreached >= 0.01 {
        notes.push(unreached_note(unreached));
    }
    if !sloped.is_empty() {
        let of_bands = sloped.iter().filter(|i| banded[**i]).count();
        notes.push(sloped_note(sloped.len(), of_bands, surfaces.len(), seen));
    }
    // Never two shapes for one rim: a plain ring on the line of a bevel's or
    // a rounding's foot or top is that edge's.
    let plain = plain_edges(reading)
        .into_iter()
        .filter(|p| {
            // Within an edge's width of its ring, at its heights: of an edge
            // along part of a rim, of its band beside its stretch alone.
            !edges.iter().any(|e| {
                let reach = e.edge.width + SAME;
                let near = |c: Point| match &e.stretch {
                    Some(st) => st.band.contains(c) || st.band.distance_to_boundary(c) <= SAME,
                    None => e.region.distance_to_boundary(c) <= reach,
                };
                p.top >= e.floor - SAME && p.top <= e.top + SAME && p.region.outer.iter().all(|c| near(*c))
            })
        })
        .collect();
    Seen {
        edges,
        plain,
        unreached,
        notes,
        in_part,
        surfaces,
    }
}

/// Corners of two faces within this of each other, mm, along each axis, are
/// one corner: the faces hang together there. A few microns: what two
/// faces' own triangles leave between the ends of the edge they share.
const CORNER: f64 = 0.002;

/// The faces of `sloped`, by their place in it, in groups that hang
/// together: their triangles share a corner within [`CORNER`] along each
/// axis, whatever the order of the triangles. Faces that touch at one
/// corner alone hang together too. In the order of each group's first face.
fn hanging_together(reading: &Reading, sloped: &[usize]) -> Vec<Vec<usize>> {
    use std::collections::{HashMap, HashSet};
    let mut parent: Vec<usize> = (0..sloped.len()).collect();
    fn root(parent: &mut [usize], mut k: usize) -> usize {
        while parent[k] != k {
            parent[k] = parent[parent[k]];
            k = parent[k];
        }
        k
    }
    // Each corner kept in the cell of CORNER it lies in: two within CORNER
    // of each other along each axis lie in one cell or in cells side by
    // side, and each is held against every corner in those 27.
    let mut cells: HashMap<[i64; 3], Vec<(P3, usize)>> = HashMap::new();
    for (k, &face) in sloped.iter().enumerate() {
        // A corner is of half a dozen triangles of its face: once is enough.
        let mut had: HashSet<[u64; 3]> = HashSet::new();
        for t in reading.of(&reading.faces[face]) {
            for p in t {
                if !p.iter().all(|v| v.is_finite()) || !had.insert(p.map(f64::to_bits)) {
                    continue;
                }
                let cell = p.map(|v| (v / CORNER).floor() as i64);
                for m in 0..27 {
                    let near = [cell[0] + m % 3 - 1, cell[1] + m / 3 % 3 - 1, cell[2] + m / 9 - 1];
                    let Some(there) = cells.get(&near) else { continue };
                    for (q, other) in there {
                        if (0..3).all(|a| (p[a] - q[a]).abs() <= CORNER) {
                            let (a, b) = (root(&mut parent, k), root(&mut parent, *other));
                            if a != b {
                                parent[a.max(b)] = a.min(b);
                            }
                        }
                    }
                }
                cells.entry(cell).or_default().push((*p, k));
            }
        }
    }
    let mut groups: Vec<(usize, Vec<usize>)> = Vec::new();
    for k in 0..sloped.len() {
        let r = root(&mut parent, k);
        match groups.iter_mut().find(|(g, _)| *g == r) {
            Some((_, members)) => members.push(k),
            None => groups.push((r, vec![k])),
        }
    }
    groups.into_iter().map(|(_, members)| members).collect()
}

/// Of a triangle that looks up, `t`, what is seen from above, as its own
/// pieces: its shadow less the shadow of each triangle of `over` that
/// stands above it where the two shadows meet. Two triangles of a solid
/// cross nowhere, so where their shadows meet one is wholly above the
/// other: asked at the middle of what they share, which is convex.
fn seen_of(t: &Triangle, over: &[over::Standing]) -> Vec<Region> {
    let ring: Ring = t.iter().map(|p| [p[0], p[1]]).collect();
    if crate::geom::ring_area(&ring).abs() <= 1e-9 {
        return Vec::new();
    }
    let shadow = Region::new(ring);
    let z_of = |t: &Triangle, q: Point| -> f64 {
        let n = winding(t);
        t[0][2] - (n[0] * (q[0] - t[0][0]) + n[1] * (q[1] - t[0][1])) / n[2]
    };
    let (low, high) = bounds_of(t);
    let mut hiding: Vec<Region> = Vec::new();
    for one in over {
        if !over::near(one, low, high) {
            continue;
        }
        let d = &one.0;
        let ring: Ring = d.iter().map(|p| [p[0], p[1]]).collect();
        if crate::geom::ring_area(&ring).abs() <= 1e-9 {
            continue;
        }
        for shared in intersection(&shadow, &[Region::new(ring)]) {
            if shared.area() <= 1e-9 {
                continue;
            }
            let n = shared.outer.len() as f64;
            let middle = shared.outer.iter().fold([0.0, 0.0], |m, q| [m[0] + q[0] / n, m[1] + q[1] / n]);
            if z_of(d, middle) > z_of(t, middle) + 1e-6 {
                hiding.push(shared);
            }
        }
    }
    if hiding.is_empty() {
        vec![shadow]
    } else {
        difference(&shadow, &hiding)
    }
}

/// The lowest and the highest corner of a triangle, along each axis.
fn bounds_of(t: &Triangle) -> (P3, P3) {
    let mut low = t[0];
    let mut high = t[0];
    for p in &t[1..] {
        for a in 0..3 {
            low[a] = low[a].min(p[a]);
            high[a] = high[a].max(p[a]);
        }
    }
    (low, high)
}

/// The shapes `sloped`, faces of the part, make: those that hang together
/// ([`hanging_together`]) are one group, and each region of what of a
/// group's triangles that look up, `up`, is seen from above, nothing of the
/// part's triangles that look down, `over`, standing over it, of at least
/// [`crate::model::FLOOR_AREA`], is one [`Surface`]. Seen a piece at a time,
/// not a triangle at a time: a triangle that runs from under an overhang out
/// past it is seen past it alone. Its top and floor are the highest and the
/// lowest of what of it is seen, read on the triangles' planes at the
/// corners of the pieces seen. With whether anything of them is seen.
fn surfaces_of(reading: &Reading, sloped: &[usize], up: &[Vec<Triangle>], over: &[Triangle]) -> (Vec<Surface>, bool) {
    if sloped.is_empty() {
        return (Vec::new(), false);
    }
    // Something of them is seen from above, however small.
    let mut seen = false;
    // How far it is, for whoever watches: each triangle counts twice, held
    // against what stands over it and put in its region.
    let total = 2 * sloped.iter().map(|&i| up[i].len()).sum::<usize>();
    let pace = progress::every(total);
    let mut at = 0;
    if total > 0 {
        progress::report(Stage::Shapes, 0, total);
    }
    let over = over::Over::new(over);
    let mut out = Vec::new();
    for members in hanging_together(reading, sloped) {
        // Each piece seen, with the face it is of and its lowest and highest.
        let mut pieces: Vec<(Region, usize, f64, f64)> = Vec::new();
        for &k in &members {
            for t in &up[sloped[k]] {
                progress::turn(Stage::Shapes, at, total, pace);
                at += 1;
                let n = winding(t);
                // On its plane, and never past its own corners, which
                // rounding at the pieces' corners may ask for.
                let (lowest, highest) = bounds_of(t);
                for piece in seen_of(t, &over.near(t)) {
                    let z = |q: &Point| (t[0][2] - (n[0] * (q[0] - t[0][0]) + n[1] * (q[1] - t[0][1])) / n[2]).clamp(lowest[2], highest[2]);
                    let corners = piece.outer.iter().chain(piece.holes.iter().flatten());
                    let (low, high) = corners.fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), q| (l.min(z(q)), h.max(z(q))));
                    pieces.push((piece, k, low, high));
                }
            }
        }
        let held: usize = members.iter().map(|&k| up[sloped[k]].len()).sum();
        let from = at;
        at += held;
        if pieces.is_empty() {
            continue;
        }
        seen = true;
        let regions: Vec<Region> = union(&pieces.iter().map(|p| p.0.clone()).collect::<Vec<_>>())
            .into_iter()
            .filter(|r| r.area() >= crate::model::FLOOR_AREA)
            .collect();
        let boxes: Vec<[f64; 4]> = regions.iter().map(box_of).collect();
        let mut found: Vec<(f64, f64, Vec<usize>)> = vec![(f64::NEG_INFINITY, f64::INFINITY, Vec::new()); regions.len()];
        let each = progress::every(pieces.len());
        for (i, (piece, k, low, high)) in pieces.iter().enumerate() {
            if i % each == 0 {
                // The share of the group's triangles that its pieces so far are.
                progress::report(Stage::Shapes, from + (held as f64 * i as f64 / pieces.len() as f64) as usize, total);
            }
            // The region it lies in: the one it shares the most with where
            // more than one is near.
            let b = box_of(piece);
            let near: Vec<usize> = (0..regions.len())
                .filter(|&r| boxes[r][0] <= b[2] + 1e-6 && boxes[r][2] >= b[0] - 1e-6 && boxes[r][1] <= b[3] + 1e-6 && boxes[r][3] >= b[1] - 1e-6)
                .collect();
            let at = match near.as_slice() {
                [] => continue,
                [one] => *one,
                many => held_by(piece, many, &regions).unwrap_or_else(|| shares_most(piece, many, &regions)),
            };
            let f = &mut found[at];
            f.0 = f.0.max(*high);
            f.1 = f.1.min(*low);
            if !f.2.contains(k) {
                f.2.push(*k);
            }
        }
        for (region, (top, floor, of)) in regions.into_iter().zip(found) {
            if !(top.is_finite() && floor.is_finite()) {
                continue;
            }
            out.push(Surface { region, top, floor, faces: of.len() });
        }
    }
    (out, seen)
}

/// Of the regions `near` a piece, the one it shares the most with, the last
/// of those it shares as much with.
fn shares_most(piece: &Region, near: &[usize], regions: &[Region]) -> usize {
    let b = box_of(piece);
    let shared = |r: usize| {
        // Of nothing shared, the area is the same nothing either way: a sum
        // of none is -0.0, which is put before 0.0.
        let both = if clear_of(b, &regions[r]) { Vec::new() } else { intersection(piece, std::slice::from_ref(&regions[r])) };
        total_area(&both)
    };
    let shares = near.iter().map(|&r| (r, shared(r)));
    shares.max_by(|a, c| a.1.total_cmp(&c.1)).expect("not empty").0
}

/// Whether a region lies well clear of the box `b`: no side of it comes near
/// the box, nor does it hold the box whole.
fn clear_of(b: [f64; 4], region: &Region) -> bool {
    let b = [b[0] - WELL_IN, b[1] - WELL_IN, b[2] + WELL_IN, b[3] + WELL_IN];
    let beside = region.rings().all(|ring| {
        (0..ring.len()).all(|i| {
            let (p, q) = (ring[i], ring[(i + 1) % ring.len()]);
            p[0].max(q[0]) < b[0] || p[0].min(q[0]) > b[2] || p[1].max(q[1]) < b[1] || p[1].min(q[1]) > b[3]
        })
    });
    beside && !region.contains([b[0], b[1]])
}

/// How far from every side of a piece, and from the line each side is on,
/// its middle must lie for the middle to say which region holds it, and how
/// far a region's sides from a piece's box to be clear of it, mm: hundreds of
/// times what a union or an intersection rounds by.
const WELL_IN: f64 = 1e-3;

/// What [`shares_most`] gives, told at the piece's middle alone, for a piece
/// that is one of those `regions` are the union of. None where the middle
/// does not settle it.
///
/// All of a piece is seen from a disc of [`WELL_IN`] round such a middle, so
/// it is nowhere narrow but at its corners' tips: moved by what a union
/// rounds by, a few millionths, it still hangs together, and all of it but a
/// hundredth is in one region, the middle too. A piece with a neck, which a
/// union may part in two, has no such middle, nor has one so small or thin
/// that an intersection drops it as rounding and it shares nothing.
fn held_by(piece: &Region, near: &[usize], regions: &[Region]) -> Option<usize> {
    if !piece.holes.is_empty() {
        return None;
    }
    let ring = &piece.outer;
    let n = ring.len() as f64;
    let m = ring.iter().fold([0.0, 0.0], |m, q| [m[0] + q[0] / n, m[1] + q[1] / n]);
    let way = crate::geom::ring_area(ring).signum();
    let well_in = (0..ring.len()).all(|i| {
        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
        let off = (b[0] - a[0]) * (m[1] - a[1]) - (b[1] - a[1]) * (m[0] - a[0]);
        off * way >= WELL_IN * distance(a, b)
    });
    if !well_in {
        return None;
    }
    let mut holding = near.iter().filter(|&&r| regions[r].contains(m));
    match (holding.next(), holding.next()) {
        (Some(&r), None) => Some(r),
        _ => None,
    }
}

/// The box a region lies in, seen from above: least x, least y, most x,
/// most y.
fn box_of(region: &Region) -> [f64; 4] {
    region.outer.iter().fold([f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY], |b, p| {
        [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])]
    })
}

/// How far from a plain edge's line, up and down, the solid is asked what is
/// there, mm: a hair, so that a bevel or a rounding that begins at a wall's
/// top rises past it within [`BESIDE`] of the line.
const HAIR: f64 = 0.002;

/// How far into the material from a plain edge's line its top is asked to
/// be level as well, mm: within [`HAIR`] over this is about half a degree,
/// as level as [`UPRIGHT`] is upright.
const FAR: f64 = 0.2;

/// The ends of two pieces of a plain edge meet where they lie within this of
/// each other seen from above, mm, and within [`SAME`] in height.
const MEET: f64 = 1e-4;

/// A piece of a plain edge: a level side along the top of an upright
/// triangle, held against the solid, at its height, with the way to the air
/// beside it seen from above.
struct Piece {
    from: Point,
    to: Point,
    z: f64,
    air: Point,
}

/// The plain edges of a part read by `reading`: see the module's words.
fn plain_edges(reading: &Reading) -> Vec<Edge> {
    let solid = reading.solid();
    let sin = reading.placing.upright.sin();
    let d = BESIDE;
    let mut pieces: Vec<Piece> = Vec::new();
    for t in reading.part {
        let n = winding(t);
        let l = norm(n);
        if l < 1e-12 || n[2].abs() > sin * l {
            continue;
        }
        let h = [n[0], n[1]];
        let hl = length(h[0], h[1]);
        if hl < 1e-12 {
            continue;
        }
        let h = [h[0] / hl, h[1] / hl];
        for k in 0..3 {
            let (a, b, o) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
            if (a[2] - b[2]).abs() > SAME || o[2] >= a[2].min(b[2]) - crate::model::LEVEL {
                continue;
            }
            if distance([a[0], a[1]], [b[0], b[1]]) < MEET {
                continue;
            }
            let z = (a[2] + b[2]) / 2.0;
            let at = |s: f64| [a[0] + (b[0] - a[0]) * s, a[1] + (b[1] - a[1]) * s];
            // Which side of the wall the part is, at the middle, a hair
            // under the line.
            let m = at(0.5);
            let side = |p: Point, w: [f64; 2]| solid.holds([p[0] + w[0] * d, p[1] + w[1] * d, z - HAIR]);
            let into = match (side(m, h), side(m, [-h[0], -h[1]])) {
                (true, false) => h,
                (false, true) => [-h[0], -h[1]],
                _ => continue,
            };
            let sharp = [0.25, 0.5, 0.75].iter().all(|&s| {
                let p = at(s);
                let r = [p[0] - into[0] * d, p[1] - into[1] * d];
                // Into the material: the part under the line, its top going
                // on level, nothing over it.
                let material = [d, FAR].iter().all(|&far| {
                    let q = [p[0] + into[0] * far, p[1] + into[1] * far];
                    solid.holds([q[0], q[1], z - HAIR])
                        && !solid.holds([q[0], q[1], z + HAIR])
                        && solid.clear_above([q[0], q[1], z + HAIR])
                });
                // Beside it: air under the line, and nothing over it.
                let air = !solid.holds([r[0], r[1], z - HAIR]) && solid.clear_above([r[0], r[1], z + HAIR]);
                material && air
            });
            if sharp {
                pieces.push(Piece {
                    from: [a[0], a[1]],
                    to: [b[0], b[1]],
                    z,
                    air: [-into[0], -into[1]],
                });
            }
        }
    }
    rings_of(&pieces)
}

/// The rings that pieces of plain edges close, each a plain edge: see the
/// module's words.
fn rings_of(pieces: &[Piece]) -> Vec<Edge> {
    // The corners: the pieces' ends, those that meet as one. Seen from above
    // on a grid of squares as wide as they may be apart, each end is held
    // against the corners in its own square and those round it.
    let mut corners: Vec<(Point, f64)> = Vec::new();
    let mut grid: std::collections::HashMap<(i64, i64), Vec<usize>> = std::collections::HashMap::new();
    let square = |p: Point| ((p[0] / MEET).floor() as i64, (p[1] / MEET).floor() as i64);
    let mut corner_of = |p: Point, z: f64| -> usize {
        let (i, j) = square(p);
        for di in -1..=1 {
            for dj in -1..=1 {
                for &c in grid.get(&(i + di, j + dj)).into_iter().flatten() {
                    let (q, w) = corners[c];
                    if distance(p, q) <= MEET && (w - z).abs() <= SAME {
                        return c;
                    }
                }
            }
        }
        corners.push((p, z));
        grid.entry((i, j)).or_default().push(corners.len() - 1);
        corners.len() - 1
    };
    let ends: Vec<(usize, usize)> = pieces.iter().map(|p| (corner_of(p.from, p.z), corner_of(p.to, p.z))).collect();
    let mut at: Vec<Vec<usize>> = vec![Vec::new(); corners.len()];
    for (k, &(a, b)) in ends.iter().enumerate() {
        if a == b {
            continue;
        }
        at[a].push(k);
        at[b].push(k);
    }
    let mut used = vec![false; pieces.len()];
    let mut edges = Vec::new();
    for first in 0..pieces.len() {
        if used[first] || ends[first].0 == ends[first].1 {
            continue;
        }
        // Along the pieces from the first, from corner to corner, until it
        // closes or comes to a corner that is not of two pieces.
        let mut ring: Vec<usize> = vec![first];
        used[first] = true;
        let (start, mut corner) = ends[first];
        let mut closed = false;
        let mut whole = at[start].len() == 2;
        loop {
            if at[corner].len() != 2 {
                whole = false;
                break;
            }
            if corner == start {
                closed = true;
                break;
            }
            let next = at[corner].iter().copied().find(|&k| !used[k]);
            let Some(next) = next else {
                whole = false;
                break;
            };
            used[next] = true;
            ring.push(next);
            corner = if ends[next].0 == corner { ends[next].1 } else { ends[next].0 };
        }
        // The rest of a stretch that does not close, so that none of it is
        // taken for a ring from another of its pieces.
        if !closed {
            let mut stack: Vec<usize> = vec![start, corner];
            while let Some(c) = stack.pop() {
                for &k in &at[c] {
                    if !used[k] {
                        used[k] = true;
                        stack.push(ends[k].0);
                        stack.push(ends[k].1);
                    }
                }
            }
        }
        if !(closed && whole) || ring.len() < 3 {
            continue;
        }
        // The corners in order round the ring, and each piece's way along it.
        let mut points: Vec<Point> = Vec::with_capacity(ring.len());
        let mut along: Vec<bool> = Vec::with_capacity(ring.len());
        let mut c = start;
        for &k in &ring {
            points.push(corners[c].0);
            let forward = ends[k].0 == c;
            along.push(forward);
            c = if forward { ends[k].1 } else { ends[k].0 };
        }
        let heights: Vec<f64> = ring.iter().map(|&k| pieces[k].z).collect();
        let (low, high) = heights.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), z| (l.min(*z), h.max(*z)));
        if high - low > SAME {
            continue;
        }
        let area = crate::geom::ring_area(&points);
        if area.abs() < crate::model::FLOOR_AREA {
            continue;
        }
        // Each piece's air, outside the ring or inside it: of a ring round
        // counter-clockwise, outside is to the right of the way along it.
        let turn = area.signum();
        let (mut outside, mut inside) = (0usize, 0usize);
        for (i, &k) in ring.iter().enumerate() {
            let p = &pieces[k];
            let (a, b) = if along[i] { (p.from, p.to) } else { (p.to, p.from) };
            let right = [(b[1] - a[1]) * turn, -(b[0] - a[0]) * turn];
            if dot([right[0], right[1], 0.0], [p.air[0], p.air[1], 0.0]) > 0.0 {
                outside += 1;
            } else {
                inside += 1;
            }
        }
        let side = match (outside, inside) {
            (_, 0) => Side::Outside,
            (0, _) => Side::Inside,
            _ => continue,
        };
        if turn < 0.0 {
            points.reverse();
        }
        // The line's height as the file has it, to a millionth.
        let z = (heights.iter().sum::<f64>() / heights.len() as f64 * 1e6).round() / 1e6;
        edges.push(Edge {
            region: Region::new(points),
            top: z,
            floor: z,
            edge: EdgeShape {
                side,
                width: 0.0,
                angle: None,
                radius: None,
                along: None,
            },
            stretch: None,
        });
    }
    edges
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
        let l = length(h[0], h[1]);
        // The middles of the triangle's sides along its foot or its top,
        // a hair into the triangle: a corner of it may be a corner of the
        // part, where a point beside it is beside another face, and a side
        // may be a point, where a rounding's corner comes to one.
        for k in 0..3 {
            let (a, b, o) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
            let m = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, (a[2] + b[2]) / 2.0];
            let toward = [o[0] - m[0], o[1] - m[1]];
            let pull = 0.001 / length(toward[0], toward[1]).max(0.001);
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
                let pull = 0.001 / length(toward[0], toward[1]).max(0.001);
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
        let l = length(h[0], h[1]);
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

/// How far a band's foot may lie off the rim it runs along, mm, seen from
/// above: what the union of triangles leaves of a line they share.
const ON_THE_RIM: f64 = 0.01;

/// The rims of a part at the height `top` filled, seen from above: its level
/// faces there that look up, with the part under them and nothing over them,
/// and every band of edge faces whose top is at that height. Where a rim has
/// a bevel or a rounding along part of it, the rim filled is where the sharp
/// corner would be: along the band its foot, beyond it the rim as the part
/// has it, whatever bevel another band gives it there.
fn rim_filled(reading: &Reading, top: f64, bands: &[(f64, Vec<Region>)]) -> Rim {
    let solid = reading.solid();
    let cos = UPRIGHT.cos();
    let mut pieces: Vec<Region> = Vec::new();
    for t in reading.part {
        if t.iter().any(|p| (p[2] - top).abs() > SAME) {
            continue;
        }
        let n = winding(t);
        let l = norm(n);
        if l < 1e-12 || n[2].abs() < cos * l || !lean::level(reading.placing, t) {
            continue;
        }
        let c = centroid(t);
        if !(solid.holds([c[0], c[1], top - 10.0 * HAIR]) && !solid.holds([c[0], c[1], top + 10.0 * HAIR])) {
            continue;
        }
        let ring: Ring = t.iter().map(|p| [p[0], p[1]]).collect();
        if crate::geom::ring_area(&ring).abs() > 1e-9 {
            pieces.push(Region::new(ring));
        }
    }
    let level = union(&pieces);
    for (at, band) in bands {
        if (at - top).abs() <= SAME {
            pieces.extend(band.iter().cloned());
        }
    }
    // Closed by a hair: the top's triangles and a bevel's band meet along
    // lines a union may not quite join, leaving a slit along the bevel's top
    // or the band a piece of its own, and the bevel's faces would look into
    // the material. Then each point put back where the union had it.
    let exact = union(&pieces);
    let filled = joined(&exact);
    Rim { filled, level }
}

/// How far apart the pieces of a rim may lie and still be one, mm: well
/// within [`ON_THE_RIM`].
const JOINED: f64 = 1e-3;

/// `regions` closed by [`JOINED`], so that pieces a hair apart are one and a
/// slit a hair wide is none, with each point of what is left at the point
/// of `regions` it is within a few hairs of: the closing moves every point
/// a little and rounds a corner into several. Rings cleaned of what that
/// leaves by [`unslit`].
fn joined(regions: &[Region]) -> Vec<Region> {
    use std::collections::HashMap;
    let reach = 4.0 * JOINED;
    let cell = |p: Point| ((p[0] / reach).floor() as i64, (p[1] / reach).floor() as i64);
    let mut grid: HashMap<(i64, i64), Vec<Point>> = HashMap::new();
    for p in regions.iter().flat_map(|r| r.rings().flat_map(|g| g.iter().copied())) {
        grid.entry(cell(p)).or_default().push(p);
    }
    let back = |p: Point| -> Point {
        let (i, j) = cell(p);
        let mut best: Option<(f64, Point)> = None;
        for di in -1..=1 {
            for dj in -1..=1 {
                for q in grid.get(&(i + di, j + dj)).into_iter().flatten() {
                    let d = distance(p, *q);
                    if d <= reach && best.map_or(true, |(b, _)| d < b) {
                        best = Some((d, *q));
                    }
                }
            }
        }
        best.map_or(p, |(_, q)| q)
    };
    crate::geom::offset::close(regions, JOINED)
        .iter()
        .filter_map(|r| {
            unslit(&Region {
                outer: r.outer.iter().map(|p| back(*p)).collect(),
                holes: r.holes.iter().map(|h| h.iter().map(|p| back(*p)).collect()).collect(),
            })
        })
        .collect()
}

/// A region with what a union or a closing leaves in its rings taken out:
/// a point on the one before it, a run out along a line and back; a hole
/// of no area is none. None where nothing is left.
fn unslit(region: &Region) -> Option<Region> {
    const SLIT: f64 = 1e-6;
    let clean = |ring: &Ring| -> Option<Ring> {
        let mut ring = ring.clone();
        loop {
            let n = ring.len();
            if n < 3 {
                return None;
            }
            let back = (0..n).find(|&i| {
                let (a, b, c) = (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]);
                let (u, v) = ([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]);
                let (lu, lv) = (length(u[0], u[1]), length(v[0], v[1]));
                // A point on its neighbour, or one the ring turns back at.
                lu <= SLIT || lv <= SLIT || ((u[0] * v[1] - u[1] * v[0]).abs() <= SLIT * lu.max(lv) && u[0] * v[0] + u[1] * v[1] < 0.0)
            });
            match back {
                Some(i) => {
                    ring.remove(i);
                }
                None => break,
            }
        }
        (crate::geom::ring_area(&ring).abs() > SLIT).then_some(ring)
    };
    let outer = clean(&region.outer)?;
    Some(Region { outer, holes: region.holes.iter().filter_map(clean).collect() })
}

/// A part's rims at a height filled ([`rim_filled`]), and its level faces
/// there alone.
struct Rim {
    filled: Vec<Region>,
    level: Vec<Region>,
}

/// Of a band of edge faces that goes round no hole: the edge along part of
/// a rim it is, as its region, its side and the ends and middle of its
/// stretch; None where it is none. It is one where it is a clean strip:
/// its foot, where its faces meet the wall below them, one line with two
/// ends, the band as wide as its `width` along it (its area that width
/// times the mean of its foot's and its top's lengths); that foot lying on
/// a ring of the rim filled at its top (`filled`, see [`rim_filled`]), the
/// stretch of the ring between its ends as long as it; and its faces
/// looking to one side of that ring alike. Its region is that ring filled:
/// the ring round the rim filled, an outside edge, the material inside it,
/// or a hole of it, an inside edge.
fn along_part(
    band: &Region,
    triangles: &[(Triangle, P3, f64)],
    top: f64,
    floor: f64,
    width: f64,
    rim: &Rim,
) -> Option<(Region, Side, [Point; 3])> {
    if !band.holes.is_empty() || !(width > 0.0) {
        return None;
    }
    // Its own triangles: of a group, those within this band.
    let mine: Vec<&(Triangle, P3, f64)> = triangles
        .iter()
        .filter(|(t, _, _)| {
            let c = centroid(t);
            let c = [c[0], c[1]];
            band.contains(c) || band.distance_to_boundary(c) < 1e-6
        })
        .collect();
    // Its foot and its top are sides of its triangles that no other of its
    // triangles has: a rounding's facets near its top are nearly level, and
    // a face may be cut in strips near its top or foot, and their sides
    // within the band are of neither.
    let side_of = |a: P3, b: P3| {
        let (a, b) = (a.map(f64::to_bits), b.map(f64::to_bits));
        if a <= b {
            (a, b)
        } else {
            (b, a)
        }
    };
    let mut sides: std::collections::HashMap<([u64; 3], [u64; 3]), usize> = std::collections::HashMap::new();
    for (t, _, _) in &mine {
        for k in 0..3 {
            *sides.entry(side_of(t[k], t[(k + 1) % 3])).or_default() += 1;
        }
    }
    let (mut feet, mut tops, mut met) = (Vec::new(), 0.0, 0.0);
    for (t, _, _) in &mine {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            let (p, q) = ([a[0], a[1]], [b[0], b[1]]);
            if distance(p, q) < 1e-9 || sides[&side_of(a, b)] > 1 {
                continue;
            }
            if a[2].max(b[2]) <= floor + SAME {
                feet.push((p, q));
            }
            let m = [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0];
            if a[2].min(b[2]) >= top - SAME {
                tops += distance(p, q);
                if rim.level.iter().any(|r| r.distance_to_boundary(m) <= ON_THE_RIM) {
                    met += distance(p, q);
                }
            }
        }
    }
    // Its top meets the part's top: a band of faces that does not is no
    // bevel of a rim.
    if met < 0.9 * tops || tops <= 0.0 {
        return None;
    }
    let foot = chained(&feet)?;
    // As wide as its width along it, give or take what its ends make of
    // it: an end cut at a slant or on a curve by a neighbouring bevel,
    // rounding or wall is off a straight one by up to half a square of
    // the width.
    let long: f64 = foot.windows(2).map(|w| distance(w[0], w[1])).sum();
    if long <= 0.0 || (band.area() - width * (long + tops) / 2.0).abs() > BAND * band.area() + width * width {
        return None;
    }
    // The piece of the rim filled the band lies in, by a point well inside
    // it, and the ring of that piece its foot lies on.
    let inner = mine
        .iter()
        .max_by(|a, b| a.2.total_cmp(&b.2))
        .map(|(t, _, _)| {
            let c = centroid(t);
            [c[0], c[1]]
        })?;
    let piece = rim.filled.iter().find(|r| r.contains(inner))?;
    let off = |ring: &Ring| -> f64 {
        foot.iter()
            .chain(foot.windows(2).map(|w| [(w[0][0] + w[1][0]) / 2.0, (w[0][1] + w[1][1]) / 2.0]).collect::<Vec<_>>().iter())
            .map(|p| ring_distance(ring, *p))
            .fold(0.0, f64::max)
    };
    let (k, ring) = piece
        .rings()
        .enumerate()
        .map(|(k, ring)| (k, ring, off(ring)))
        .filter(|(_, _, d)| *d <= ON_THE_RIM)
        .min_by(|a, b| a.2.total_cmp(&b.2))
        .map(|(k, ring, _)| (k, ring.clone()))?;
    let side = if k == 0 { Side::Outside } else { Side::Inside };
    let region = Region::new(ring.clone());
    // Its faces look away from the material: out of the ring filled for an
    // outside edge, into it, a hole, for an inside one. Each face is judged
    // by the piece of the foot nearest it, and which side of that piece is
    // out of the ring filled: by the ring's boundary as a whole, a face near
    // a corner would be judged by the side round the corner.
    let step = (width / 4.0).min(BESIDE);
    let outward: Vec<(Point, Point, [f64; 2])> = foot
        .windows(2)
        .filter_map(|w| {
            let (p, q) = (w[0], w[1]);
            let l = distance(p, q);
            if l < 1e-9 {
                return None;
            }
            let (m, across) = ([(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0], [-(q[1] - p[1]) / l, (q[0] - p[0]) / l]);
            let left_in = region.contains([m[0] + across[0] * step, m[1] + across[1] * step]);
            Some((p, q, if left_in { [-across[0], -across[1]] } else { across }))
        })
        .collect();
    let (mut out, mut all) = (0usize, 0usize);
    for (t, n, _) in &mine {
        let l = length(n[0], n[1]);
        if l < 0.1 {
            continue;
        }
        let c = centroid(t);
        let c = [c[0], c[1]];
        let Some((_, _, away)) = outward
            .iter()
            .min_by(|a, b| crate::geom::point_segment_distance(c, a.0, a.1).total_cmp(&crate::geom::point_segment_distance(c, b.0, b.1)))
        else {
            continue;
        };
        all += 1;
        out += (n[0] * away[0] + n[1] * away[1] > 0.0) as usize;
    }
    let alike = if side == Side::Outside { out } else { all - out };
    if all == 0 || alike * 10 < all * 9 {
        return None;
    }
    // The stretch: the foot's ends and its middle, and the ring between the
    // ends the way through the middle as long as the foot.
    let (a, b) = (foot[0], foot[foot.len() - 1]);
    let middle = point_along(&foot, long / 2.0);
    let n = ring.len() as f64;
    let (pa, pm, pb) = (place_on(&ring, a), place_on(&ring, middle), place_on(&ring, b));
    let forward = |x: f64, y: f64| (y - x).rem_euclid(n);
    let (from, to) = if forward(pa, pm) <= forward(pa, pb) { (pa, pb) } else { (pb, pa) };
    let along = length_between(&ring, from, to);
    if (along - long).abs() > 0.01 * long + 0.05 {
        return None;
    }
    Some((region, side, [a, middle, b]))
}

/// Pieces of a line joined end to end, where they make one line with two
/// ends, each piece once: its points from one end to the other. None where
/// they branch, close or fall apart.
fn chained(pieces: &[(Point, Point)]) -> Option<Vec<Point>> {
    const NEAR: f64 = 1e-5;
    let mut corners: Vec<Point> = Vec::new();
    let mut grid: std::collections::HashMap<(i64, i64), Vec<usize>> = std::collections::HashMap::new();
    let square = |p: Point| ((p[0] / NEAR).floor() as i64, (p[1] / NEAR).floor() as i64);
    let mut corner_of = |p: Point| -> usize {
        let (i, j) = square(p);
        for di in -1..=1 {
            for dj in -1..=1 {
                for &c in grid.get(&(i + di, j + dj)).into_iter().flatten() {
                    if distance(p, corners[c]) <= NEAR {
                        return c;
                    }
                }
            }
        }
        corners.push(p);
        grid.entry((i, j)).or_default().push(corners.len() - 1);
        corners.len() - 1
    };
    let mut ends: Vec<(usize, usize)> = Vec::new();
    for &(p, q) in pieces {
        let (a, b) = (corner_of(p), corner_of(q));
        let key = (a.min(b), a.max(b));
        if a != b && !ends.contains(&key) {
            ends.push(key);
        }
    }
    if ends.is_empty() {
        return None;
    }
    let mut at: Vec<Vec<usize>> = vec![Vec::new(); corners.len()];
    for (k, &(a, b)) in ends.iter().enumerate() {
        at[a].push(k);
        at[b].push(k);
    }
    if at.iter().any(|e| e.len() > 2) {
        return None;
    }
    let loose: Vec<usize> = (0..corners.len()).filter(|&c| at[c].len() == 1).collect();
    let [first, _] = loose[..] else {
        return None;
    };
    let mut used = vec![false; ends.len()];
    let mut line = vec![corners[first]];
    let mut c = first;
    while let Some(&k) = at[c].iter().find(|&&k| !used[k]) {
        used[k] = true;
        c = if ends[k].0 == c { ends[k].1 } else { ends[k].0 };
        line.push(corners[c]);
    }
    used.iter().all(|u| *u).then_some(line)
}

/// The point `s` mm along a line from its first point.
fn point_along(line: &[Point], s: f64) -> Point {
    let mut left = s;
    for w in line.windows(2) {
        let d = distance(w[0], w[1]);
        if d >= left && d > 0.0 {
            let t = left / d;
            return [w[0][0] + (w[1][0] - w[0][0]) * t, w[0][1] + (w[1][1] - w[0][1]) * t];
        }
        left -= d;
    }
    line[line.len() - 1]
}

/// How far a point is from a closed ring, mm.
fn ring_distance(ring: &[Point], p: Point) -> f64 {
    let n = ring.len();
    (0..n)
        .map(|k| crate::geom::point_segment_distance(p, ring[k], ring[(k + 1) % n]))
        .fold(f64::INFINITY, f64::min)
}

/// The place on a closed ring nearest a point, counted as a tab's place is
/// ([`crate::project::TabAt`]): the edge, from 0, and how far along it. A
/// place a hair from a point of the ring is that point's.
pub(crate) fn place_on(ring: &[Point], p: Point) -> f64 {
    let n = ring.len();
    let mut best = (f64::INFINITY, 0.0);
    for k in 0..n {
        let (a, b) = (ring[k], ring[(k + 1) % n]);
        let d = [b[0] - a[0], b[1] - a[1]];
        let l2 = d[0] * d[0] + d[1] * d[1];
        let t = if l2 > 0.0 { (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / l2).clamp(0.0, 1.0) } else { 0.0 };
        let q = [a[0] + d[0] * t, a[1] + d[1] * t];
        let far = distance(p, q);
        if far < best.0 - 1e-12 {
            best = (far, k as f64 + t);
        }
    }
    let place = best.1;
    let near = place.round();
    let place = if (place - near).abs() < 1e-9 { near } else { place };
    place.rem_euclid(n as f64)
}

/// How long a closed ring is from the place `from` forward to the place
/// `to`, round past its last point where `to` is less, mm.
fn length_between(ring: &[Point], from: f64, to: f64) -> f64 {
    crate::project::stretch_points(&ring.to_vec(), from, to)
        .map_or(0.0, |line| line.windows(2).map(|w| distance(w[0], w[1])).sum())
}

/// How long a chord the way into a stretch at an end is read along, mm:
/// longer than any sliver a ring's thinning or a place a hair past a
/// corner leaves, short beside a bevel.
const LEAST_CHORD: f64 = 0.1;

/// An edge along part of a rim, as a stretch of its ring seen from above:
/// what the build, the check against the part and the matching of shapes
/// ask of where its band lies. Its points run from one end of the stretch
/// to the other along the ring.
#[derive(Debug, Clone, PartialEq)]
pub struct Stretch {
    pub points: Vec<Point>,
}

impl Stretch {
    /// The stretch of a part's edge, `region` its shape and `edge` what it
    /// says of itself: None for an edge all round, and for one whose places
    /// are off its ring.
    pub fn of(region: &Region, edge: &EdgeShape) -> Option<Stretch> {
        let along = edge.along?;
        crate::project::stretch_points(&region.outer, along.from, along.to).map(|points| Stretch { points })
    }

    /// How far a point is from the stretch, mm.
    pub fn distance(&self, p: Point) -> f64 {
        self.points
            .windows(2)
            .map(|w| crate::geom::point_segment_distance(p, w[0], w[1]))
            .fold(f64::INFINITY, f64::min)
    }

    /// Each end of the stretch, with the way into the stretch from it, a
    /// unit: along the chord to the point [`LEAST_CHORD`] along the stretch
    /// (or half of it, where it is shorter), so that a sliver of a last
    /// piece, an end a hair past a corner of the ring, does not turn it;
    /// the chord from the last corner within a hundredth of the end, so
    /// that a jog of the ring there, which a hundredth turns a tenth by
    /// several degrees, does not turn it either. None where the stretch has
    /// no length.
    pub fn ends(&self) -> Option<[(Point, [f64; 2]); 2]> {
        let long: f64 = self.points.windows(2).map(|w| distance(w[0], w[1])).sum();
        if self.points.len() < 2 || long <= 0.0 {
            return None;
        }
        let chord = LEAST_CHORD.min(long / 2.0);
        let hair = (0.01f64).min(chord / 2.0);
        let way = |points: &[Point]| -> Option<(Point, [f64; 2])> {
            let end = points[0];
            let (mut from, mut at, mut s) = (end, 0.0, 0.0);
            for w in points.windows(2) {
                s += distance(w[0], w[1]);
                if s > hair {
                    break;
                }
                (from, at) = (w[1], s);
            }
            let to = point_along(points, at + chord);
            let along = [to[0] - from[0], to[1] - from[1]];
            let l = length(along[0], along[1]);
            (l > 0.0).then(|| (end, [along[0] / l, along[1] / l]))
        };
        let back: Vec<Point> = self.points.iter().rev().copied().collect();
        Some([way(&self.points)?, way(&back)?])
    }

    /// Whether a point lies past an end of the stretch: nearest that end of
    /// all the stretch, give or take a [`LEAST_CHORD`], and on the far side
    /// of the line square to the stretch there ([`Stretch::ends`]).
    pub fn past_an_end(&self, p: Point) -> bool {
        self.past(p, false)
    }

    /// As [`Stretch::past_an_end`], and with `on_the_line`, a point on the
    /// line square to the stretch at an end but for the end itself as well.
    fn past(&self, p: Point, on_the_line: bool) -> bool {
        let Some(ends) = self.ends() else {
            return true;
        };
        let d = self.distance(p);
        ends.iter().any(|&(end, along)| {
            let (off, ahead) = (distance(p, end), (p[0] - end[0]) * along[0] + (p[1] - end[1]) * along[1]);
            off <= d + LEAST_CHORD && (ahead < -1e-9 || (on_the_line && ahead <= 1e-9 && off > 1e-9))
        })
    }

    /// Whether a point is within `width` of the stretch and past neither of
    /// its ends: in its band, on whichever side of the ring.
    pub fn covers(&self, p: Point, width: f64) -> bool {
        self.distance(p) <= width && !self.past_an_end(p)
    }

    /// The stretches of `tracks`, rings `aside` from the ring the stretch is
    /// on (its offsets, either way), that run beside the stretch: where they
    /// are `aside` from it, to a hair, and past neither of its ends; each
    /// as the rings go, and cut off where they leave it to a thousandth of
    /// a mm.
    pub fn runs_beside(&self, tracks: &[Region], aside: f64) -> Vec<Vec<Point>> {
        // A track round a square corner at an end runs on along the line
        // square to the stretch there, within a hair of the end: that is
        // the next side, none of the stretch, and a bit on it would stand
        // in the material by that hair.
        let reach = aside + 0.005 + 1e-3 * aside;
        let beside = |p: Point| self.distance(p) <= reach && !self.past(p, true);
        let mut out = Vec::new();
        for ring in tracks.iter().flat_map(Region::rings) {
            let n = ring.len();
            let mut points: Vec<Point> = Vec::new();
            for k in 0..n {
                let (a, b) = (ring[k], ring[(k + 1) % n]);
                let steps = (distance(a, b) / 0.25).ceil().max(1.0) as usize;
                for i in 0..steps {
                    let t = i as f64 / steps as f64;
                    points.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
                }
            }
            let m = points.len();
            let held: Vec<bool> = points.iter().map(|p| beside(*p)).collect();
            let Some(first_out) = held.iter().position(|h| !h) else {
                if m > 1 {
                    let mut run = points.clone();
                    run.push(points[0]);
                    out.push(run);
                }
                continue;
            };
            // Where a line from a place off it to one on it crosses its edge.
            let crossing = |off: Point, on: Point| {
                let (mut a, mut b) = (off, on);
                for _ in 0..30 {
                    let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
                    if beside(mid) {
                        b = mid;
                    } else {
                        a = mid;
                    }
                    if distance(a, b) < 1e-4 {
                        break;
                    }
                }
                b
            };
            let mut k = 1;
            while k <= m {
                let i = (first_out + k) % m;
                if !held[i] {
                    k += 1;
                    continue;
                }
                let before = points[(i + m - 1) % m];
                let mut run = vec![crossing(before, points[i])];
                let mut j = i;
                while held[j] {
                    run.push(points[j]);
                    k += 1;
                    j = (j + 1) % m;
                }
                run.push(crossing(points[j], points[(j + m - 1) % m]));
                run.dedup_by(|a, b| distance(*a, *b) < 1e-6);
                if run.len() >= 2 && run.windows(2).map(|w| distance(w[0], w[1])).sum::<f64>() > 1e-3 {
                    out.push(run);
                }
            }
        }
        out
    }

    /// Its band seen from above, `width` wide on the material's side of
    /// `region`, its outline: `side` says which.
    pub fn band(&self, region: &Region, side: Side, width: f64) -> Vec<Region> {
        let strip = crate::geom::offset::stroke(std::slice::from_ref(&self.points), false, width);
        let own = std::slice::from_ref(region);
        let near: Vec<Region> = strip
            .iter()
            .flat_map(|s| {
                if side == Side::Inside {
                    crate::geom::boolean::difference(s, own)
                } else {
                    crate::geom::boolean::intersection(s, own)
                }
            })
            .collect();
        // Past neither end: what a round end of the stroke adds is cut off
        // by the line square to the stretch at that end.
        let Some(ends) = self.ends() else {
            return Vec::new();
        };
        near.into_iter()
            .flat_map(|r| {
                let mut kept = vec![r];
                for (end, u) in ends {
                    let v = [-u[1], u[0]];
                    let far = 2.0 * width + 1.0;
                    let at = |a: f64, b: f64| [end[0] + u[0] * a + v[0] * b, end[1] + u[1] * a + v[1] * b];
                    let behind = Region::new(vec![at(-far, -far), at(0.0, -far), at(0.0, far), at(-far, far)]);
                    kept = kept.iter().flat_map(|k| crate::geom::boolean::difference(k, std::slice::from_ref(&behind))).collect();
                }
                kept
            })
            .collect()
    }
}

/// A part's faces as a reader of flat faces gives them, for tests: each run
/// of triangles side by side in one plane, one after another in `triangles`,
/// a plane face of its own. A curved surface made of flat triangles is then
/// a face for each triangle, or each pair in one plane.
#[cfg(test)]
pub(crate) fn plane_faces(triangles: &[Triangle]) -> Vec<crate::holes::PartFace> {
    let face = |first: usize, count: usize, normal: P3| crate::holes::PartFace {
        kind: FaceKind::Plane,
        first,
        count,
        reversed: false,
        normal: Some(normal),
        axis: None,
        at: None,
        radius: None,
        semi_angle: None,
        minor: None,
        sweep: None,
        area: None,
        meets: Vec::new(),
    };
    let mut faces = Vec::new();
    let mut first = 0;
    let mut normal = [0.0; 3];
    for (i, t) in triangles.iter().enumerate() {
        let w = winding(t);
        let n = if norm(w) > 1e-12 { unit(w) } else { normal };
        let along = dot([t[0][0] - triangles[first][0][0], t[0][1] - triangles[first][0][1], t[0][2] - triangles[first][0][2]], normal);
        if i > first && (dot(n, normal) < 1.0 - 1e-9 || along.abs() > 1e-9) {
            faces.push(face(first, i - first, normal));
            first = i;
        }
        if i == first {
            normal = n;
        }
    }
    if first < triangles.len() {
        faces.push(face(first, triangles.len() - first, normal));
    }
    faces
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::features::{features_with, Found};
    use crate::geom::fixtures::{circle, rect};
    use crate::holes::{FaceKind, PartFace};
    use crate::model::fixtures::{band, cap, cap_down, inside_out};
    use crate::project::{FeatureKind, PlacedModel, Up};

    mod leaning;
    mod over;
    mod slopes;

    fn placing(up: Up, turn: f64, at: [f64; 2], lift: f64) -> PlacedModel {
        PlacedModel {
            id: 1,
            fingerprint: "0123456789abcdef".repeat(4),
            name: "part.step".into(),
            body: None,
            up,
            tilt: None,
            scale: 1.0,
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

    pub(crate) fn plane(normal: [f64; 3]) -> PartFace {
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
    pub(crate) struct Made {
        pub(crate) triangles: Vec<Triangle>,
        pub(crate) faces: Vec<PartFace>,
    }

    impl Made {
        pub(crate) fn add(&mut self, f: PartFace, ts: Vec<Triangle>) {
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
        pub(crate) fn sides(&mut self, a: &[Point], za: f64, b: &[Point], zb: f64, normal: impl Fn(usize) -> [f64; 3]) {
            let all = band(a, za, b, zb);
            for k in 0..4 {
                self.add(plane(normal(k)), all[2 * k..2 * k + 2].to_vec());
            }
        }

        fn found(&self, placed: &PlacedModel) -> crate::features::Features {
            features_with(&self.triangles, Some(&self.faces), placed).unwrap()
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
    pub(crate) fn side_normal(k: usize, up: f64, inward: bool) -> [f64; 3] {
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

    /// Whether a shape is an edge with a bevel or a rounding: the chamfers
    /// these tests build cut those, and a plain edge is not cut yet.
    fn shaped(f: &Found) -> bool {
        f.feature.kind == FeatureKind::Edge && f.feature.edge.is_some_and(|e| !is_plain(&e))
    }

    /// The edges with a bevel or a rounding among a part's shapes.
    fn edges_of(found: &[Found]) -> Vec<&Found> {
        found.iter().filter(|f| shaped(f)).collect()
    }

    /// The plain edges among a part's shapes.
    fn plain_of(found: &[Found]) -> Vec<&Found> {
        found.iter().filter(|f| f.feature.edge.is_some_and(|e| is_plain(&e))).collect()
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
        assert_eq!(found.notes, [sloped_note(4, 4, 1, true)]);
        let edges = edges_of(&found.shapes);
        assert_eq!(edges.len(), 1, "{:?}", found.shapes);
        // Bevelled all round: no plain edge, at its top nor at its walls'.
        assert!(plain_of(&found.shapes).is_empty(), "{:?}", plain_of(&found.shapes));
        let (edge, shape) = (edges[0], edges[0].feature.edge.unwrap());
        assert_eq!(shape.side, Side::Outside);
        assert!((shape.width - 1.5).abs() < 1e-9 && (shape.angle.unwrap() - 45.0).abs() < 1e-6, "{shape:?}");
        assert_eq!(shape.radius, None);
        // All round: no stretch.
        assert_eq!(shape.along, None);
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
        assert_eq!(found.notes, [sloped_note(4, 4, 1, true)]);
        let edges = edges_of(&found.shapes);
        assert_eq!(edges.len(), 1);
        let shape = edges[0].feature.edge.unwrap();
        assert_eq!(shape.side, Side::Inside);
        assert!((shape.width - 1.0).abs() < 1e-9 && (shape.angle.unwrap() - 45.0).abs() < 1e-6);
        assert!((area(&edges[0].region.outer) - 280.0).abs() < 1e-6);
        assert!((edges[0].feature.floor - 9.0).abs() < 1e-9);
        let found = pocket(false, 2.0).found(&placed);
        assert!(edges_of(&found.shapes).is_empty());
        assert_eq!(found.notes, [sloped_note(4, 0, 1, true)]);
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
        assert_eq!(found.notes, [sloped_note(1, 1, 1, true)]);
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
    pub(crate) fn rounded_block(r: f64, steps: usize) -> Made {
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
        assert_eq!(found.notes, [sloped_note(8, 8, 1, true)]);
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
        assert_eq!(found.notes, [sloped_note(1, 1, 1, true)]);
        let edges = edges_of(&found.shapes);
        assert_eq!(edges.len(), 1);
        let shape = edges[0].feature.edge.unwrap();
        assert_eq!((shape.side, shape.radius), (Side::Outside, Some(2.0)));
        assert!(edges[0].region.outer.iter().all(|p| (distance(*p, [20.0, 20.0]) - 20.0).abs() < 0.01));
    }

    fn quad(a: P3, b: P3, c: P3, d: P3) -> Vec<Triangle> {
        vec![[a, b, c], [a, c, d]]
    }

    /// A block 40 by 30 by 10 whose top edge along y = 0 is bevelled at 45°,
    /// `w` wide, along each stretch of `strips` (from x, to x) only, sharp
    /// between them and beyond.
    fn side_bevelled(strips: &[(f64, f64)], w: f64) -> Made {
        let q = |x: f64, y: f64, z: f64| [x, y, z];
        let mut m = Made::default();
        // Where the rim is sharp, along y = 0.
        let mut sharp: Vec<(f64, f64)> = Vec::new();
        let mut x = 0.0;
        for &(x0, x1) in strips {
            if x0 > x {
                sharp.push((x, x0));
            }
            x = x1;
        }
        if x < 40.0 {
            sharp.push((x, 40.0));
        }
        let mut top = cap(&rect(0.0, w, 40.0, 30.0), 10.0);
        let mut front = quad(q(0.0, 0.0, 0.0), q(40.0, 0.0, 0.0), q(40.0, 0.0, 10.0 - w), q(0.0, 0.0, 10.0 - w));
        for &(a, b) in &sharp {
            top.extend(cap(&rect(a, 0.0, b, w), 10.0));
            front.extend(quad(q(a, 0.0, 10.0 - w), q(b, 0.0, 10.0 - w), q(b, 0.0, 10.0), q(a, 0.0, 10.0)));
        }
        m.add(plane([0.0, 0.0, 1.0]), top);
        m.add(plane([0.0, -1.0, 0.0]), front);
        let s = std::f64::consts::FRAC_1_SQRT_2;
        for &(x0, x1) in strips {
            m.add(plane([0.0, -s, s]), quad(q(x0, 0.0, 10.0 - w), q(x1, 0.0, 10.0 - w), q(x1, w, 10.0), q(x0, w, 10.0)));
            if x0 > 0.0 {
                m.add(plane([1.0, 0.0, 0.0]), vec![[q(x0, 0.0, 10.0 - w), q(x0, w, 10.0), q(x0, 0.0, 10.0)]]);
            }
            if x1 < 40.0 {
                m.add(plane([-1.0, 0.0, 0.0]), vec![[q(x1, 0.0, 10.0 - w), q(x1, 0.0, 10.0), q(x1, w, 10.0)]]);
            }
        }
        for (x, n) in [(0.0, -1.0), (40.0, 1.0)] {
            let cut = strips.iter().any(|&(a, b)| a <= x && x <= b);
            let mut pts = vec![q(x, 0.0, 0.0), q(x, 30.0, 0.0), q(x, 30.0, 10.0)];
            if cut {
                pts.extend([q(x, w, 10.0), q(x, 0.0, 10.0 - w)]);
            } else {
                pts.push(q(x, 0.0, 10.0));
            }
            if n > 0.0 {
                pts[1..].reverse();
            }
            m.add(plane([n, 0.0, 0.0]), (1..pts.len() - 1).map(|i| [pts[0], pts[i], pts[i + 1]]).collect());
        }
        m.add(plane([0.0, 1.0, 0.0]), quad(q(0.0, 30.0, 0.0), q(0.0, 30.0, 10.0), q(40.0, 30.0, 10.0), q(40.0, 30.0, 0.0)));
        m.add(plane([0.0, 0.0, -1.0]), cap_down(&rect(0.0, 0.0, 40.0, 30.0), 0.0));
        m
    }

    /// How a top edge of [`cornered`] is shaped: a bevel of 45° `w` wide, or
    /// a rounding of radius `r` in `steps` facets.
    #[derive(Clone, Copy)]
    enum Rimmed {
        Bevel(f64),
        Rounding(f64, usize),
    }

    impl Rimmed {
        /// Its profile across the edge, from the wall up to the top: how far
        /// in from the wall, at what height, on a block 10 high.
        fn profile(self) -> Vec<[f64; 2]> {
            match self {
                Rimmed::Bevel(w) => vec![[0.0, 10.0 - w], [w, 10.0]],
                Rimmed::Rounding(r, steps) => (0..=steps)
                    .map(|s| {
                        let a = s as f64 / steps as f64 * std::f64::consts::FRAC_PI_2;
                        [r - r * a.cos(), 10.0 - r + r * a.sin()]
                    })
                    .collect(),
            }
        }

        fn deep(self) -> f64 {
            match self {
                Rimmed::Bevel(w) => w,
                Rimmed::Rounding(r, _) => r,
            }
        }

        /// How far in from the wall it is at height `z`, on its true
        /// surface; 0 below its foot.
        fn inset(self, z: f64) -> f64 {
            let d = self.deep();
            if z < 10.0 - d - 1e-12 {
                return 0.0;
            }
            match self {
                Rimmed::Bevel(w) => z - (10.0 - w),
                Rimmed::Rounding(r, _) => {
                    let h = (z - (10.0 - r)).clamp(0.0, r);
                    r - (r * r - h * h).max(0.0).sqrt()
                }
            }
        }
    }

    /// A block 40 by 30 by 10 whose top edge along y = 0 (`front`) and
    /// along x = 0 (`left`) are shaped, each all along its side, the two
    /// meeting at the corner where their faces cross, as a mitre.
    fn cornered(front: Rimmed, left: Rimmed) -> Made {
        let (pf, pl) = (front.profile(), left.profile());
        let (df, dl) = (front.deep(), left.deep());
        let mut levels: Vec<f64> = pf.iter().chain(pl.iter()).map(|p| p[1]).collect();
        levels.sort_by(f64::total_cmp);
        levels.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        let (ff, fl) = (|z: f64| front.inset(z), |z: f64| left.inset(z));
        let corner = |z: f64| [fl(z), ff(z), z];
        let centre = [20.0, 15.0, 5.0];
        // Triangles of a polygon, turned to look out of the block.
        let fan = |pts: Vec<P3>| -> Vec<Triangle> {
            let mut pts = pts;
            pts.dedup_by(|a, b| (a[0] - b[0]).abs() + (a[1] - b[1]).abs() + (a[2] - b[2]).abs() < 1e-12);
            (1..pts.len().saturating_sub(1))
                .map(|i| {
                    let t = [pts[0], pts[i], pts[i + 1]];
                    let n = winding(&t);
                    let c = centroid(&t);
                    if n[0] * (c[0] - centre[0]) + n[1] * (c[1] - centre[1]) + n[2] * (c[2] - centre[2]) < 0.0 {
                        [t[0], t[2], t[1]]
                    } else {
                        t
                    }
                })
                .filter(|t| norm(winding(t)) > 1e-12)
                .collect()
        };
        let strips = |deep: f64, far: &dyn Fn(f64) -> P3| -> Vec<Triangle> {
            let mine: Vec<f64> = levels.iter().copied().filter(|z| *z >= 10.0 - deep - 1e-12).collect();
            mine.windows(2).flat_map(|w| fan(vec![corner(w[0]), far(w[0]), far(w[1]), corner(w[1])])).collect()
        };
        let mut m = Made::default();
        let front_faces = strips(df, &|z| [40.0, ff(z), z]);
        let left_faces = strips(dl, &|z| [fl(z), 30.0, z]);
        match front {
            Rimmed::Bevel(_) => m.add(plane(norm_of(winding(&front_faces[0]))), front_faces),
            Rimmed::Rounding(r, _) => m.add(round(FaceKind::Cylinder, [1.0, 0.0, 0.0], [0.0, r, 10.0 - r], r), front_faces),
        }
        match left {
            Rimmed::Bevel(_) => m.add(plane(norm_of(winding(&left_faces[0]))), left_faces),
            Rimmed::Rounding(r, _) => m.add(round(FaceKind::Cylinder, [0.0, 1.0, 0.0], [r, 0.0, 10.0 - r], r), left_faces),
        }
        m.add(plane([0.0, 0.0, 1.0]), cap(&rect(fl(10.0), ff(10.0), 40.0, 30.0), 10.0));
        m.add(plane([0.0, 0.0, -1.0]), cap_down(&rect(0.0, 0.0, 40.0, 30.0), 0.0));
        // The walls, each cut by the profiles that reach it.
        let down: Vec<f64> = levels.iter().rev().copied().collect();
        let mut front_wall = vec![[0.0, 0.0, 0.0], [40.0, 0.0, 0.0], [40.0, 0.0, 10.0 - df]];
        front_wall.extend(down.iter().filter(|z| **z <= 10.0 - df + 1e-12).map(|z| [fl(*z), 0.0, *z]));
        front_wall.push([0.0, 0.0, front_wall.last().unwrap()[2]]);
        m.add(plane([0.0, -1.0, 0.0]), fan(front_wall));
        let mut left_wall = vec![[0.0, 0.0, 0.0], [0.0, 30.0, 0.0], [0.0, 30.0, 10.0 - dl]];
        left_wall.extend(down.iter().filter(|z| **z <= 10.0 - dl + 1e-12).map(|z| [0.0, ff(*z), *z]));
        left_wall.push([0.0, 0.0, left_wall.last().unwrap()[2]]);
        m.add(plane([-1.0, 0.0, 0.0]), fan(left_wall));
        let mut right_wall = vec![[40.0, 0.0, 0.0], [40.0, 30.0, 0.0], [40.0, 30.0, 10.0]];
        right_wall.extend(pf.iter().rev().map(|p| [40.0, p[0], p[1]]));
        m.add(plane([1.0, 0.0, 0.0]), fan(right_wall));
        let mut back_wall = vec![[0.0, 30.0, 0.0], [40.0, 30.0, 0.0], [40.0, 30.0, 10.0]];
        back_wall.extend(pl.iter().rev().map(|p| [p[0], 30.0, p[1]]));
        m.add(plane([0.0, 1.0, 0.0]), fan(back_wall));
        m
    }

    /// The same part with each triangle of its flat faces split in four,
    /// `times` over: small triangles near a corner, as a reader gives.
    fn finer(made: &Made, times: usize) -> Made {
        let mut m = Made::default();
        for f in &made.faces {
            let mut ts: Vec<Triangle> = made.triangles[f.first..f.first + f.count].to_vec();
            if f.kind == FaceKind::Plane {
                for _ in 0..times {
                    let mid = |a: P3, b: P3| [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, (a[2] + b[2]) / 2.0];
                    ts = ts
                        .iter()
                        .flat_map(|t| {
                            let (ab, bc, ca) = (mid(t[0], t[1]), mid(t[1], t[2]), mid(t[2], t[0]));
                            [[t[0], ab, ca], [ab, t[1], bc], [ca, bc, t[2]], [ab, bc, ca]]
                        })
                        .collect();
                }
            }
            m.add(PartFace { first: 0, count: 0, ..f.clone() }, ts);
        }
        m
    }

    fn norm_of(n: P3) -> [f64; 3] {
        let l = norm(n);
        [n[0] / l, n[1] / l, n[2] / l]
    }

    /// Bevels of 45° along two sides of a block, 1.5 and 1 wide, mitred
    /// where they meet: both are edges along part of the rim, however the
    /// part is turned, each as long as its side. If this fails, a bevel
    /// whose end a neighbouring bevel cuts at a slant is named as no even
    /// strip, at some turns or at all.
    #[test]
    fn two_bevels_mitred_at_a_corner_are_two_edges_at_any_turn() {
        let coarse = cornered(Rimmed::Bevel(1.5), Rimmed::Bevel(1.0));
        let fine = finer(&coarse, 4);
        for (made, turn) in [(&coarse, 0.0), (&coarse, 37.0), (&coarse, 90.0), (&coarse, 213.0), (&coarse, 300.0), (&fine, 0.0), (&fine, 213.0)] {
            let found = made.found(&placing(Up::PlusZ, turn, [10.0, 10.0], 0.0));
            assert_eq!(found.notes, [sloped_note(2, 2, 1, true)], "turned {turn}");
            let edges = edges_of(&found.shapes);
            let mut widths: Vec<f64> = edges.iter().map(|e| e.feature.edge.unwrap().width).collect();
            widths.sort_by(f64::total_cmp);
            assert_eq!(widths, vec![1.0, 1.5], "turned {turn}");
            for e in &edges {
                let long: f64 = stretch_of(e).windows(2).map(|w| distance(w[0], w[1])).sum();
                // The narrower one's foot begins where the deeper one's
                // face goes on below it, 0.5 from the corner.
                let side = if e.feature.edge.unwrap().width == 1.5 { 40.0 } else { 29.5 };
                assert!((long - side).abs() < 1e-3, "turned {turn}: {long}");
            }
        }
    }

    /// A bevel of 2 along one side and a rounding of 3 along the next,
    /// meeting at the corner, as the project's test part has them: both are
    /// edges along part of the rim. If this fails, the rounding whose end
    /// the bevel cuts at a slant cannot be picked.
    #[test]
    fn a_bevel_and_a_rounding_meeting_at_a_corner_are_two_edges() {
        // In facets few and many: a reader's facets near the top of a
        // rounding are nearly level.
        for (steps, turn) in [(8, 0.0), (8, 37.0), (40, 0.0), (40, 37.0), (40, 213.0)] {
            let made = cornered(Rimmed::Bevel(2.0), Rimmed::Rounding(3.0, steps));
            let found = made.found(&placing(Up::PlusZ, turn, [10.0, 10.0], 0.0));
            assert_eq!(found.notes, [sloped_note(2, 2, 1, true)], "turned {turn}");
            let edges = edges_of(&found.shapes);
            assert_eq!(edges.len(), 2, "turned {turn}: {:?}", found.shapes);
            assert!(edges.iter().any(|e| e.feature.edge.unwrap().radius == Some(3.0)), "turned {turn}");
        }
    }

    /// Other edges meeting at a corner, their ends cut at a slant by each
    /// other: bevels of very different widths, two roundings, a rounding
    /// and a deeper bevel. Each is an edge, at each turn.
    #[test]
    fn edges_of_all_kinds_meeting_at_a_corner_are_edges() {
        let cases = [
            (Rimmed::Bevel(3.0), Rimmed::Bevel(0.5)),
            (Rimmed::Rounding(3.0, 40), Rimmed::Rounding(2.0, 40)),
            (Rimmed::Rounding(2.0, 40), Rimmed::Bevel(3.0)),
        ];
        for (k, (front, left)) in cases.into_iter().enumerate() {
            let made = cornered(front, left);
            for turn in [0.0, 37.0, 213.0] {
                let found = made.found(&placing(Up::PlusZ, turn, [10.0, 10.0], 0.0));
                assert_eq!(found.notes, [sloped_note(2, 2, 1, true)], "case {k} turned {turn}");
                assert_eq!(edges_of(&found.shapes).len(), 2, "case {k} turned {turn}");
            }
        }
    }

    /// A bevel along a stretch at a corner shorter than twice its width is
    /// found as one away from the corner is. If this fails, a short bevel
    /// that runs out at a corner is missed.
    #[test]
    fn a_short_bevel_at_a_corner_is_an_edge() {
        for (strip, turn) in [((0.0, 2.0), 0.0), ((0.0, 0.8), 0.0), ((39.2, 40.0), 0.0), ((0.0, 2.0), 37.0), ((18.0, 20.0), 0.0)] {
            let found = side_bevelled(&[strip], 1.5).found(&placing(Up::PlusZ, turn, [10.0, 10.0], 0.0));
            assert_eq!(found.notes, [sloped_note(1, 1, 1, true)], "{strip:?} turned {turn}");
            let edges = edges_of(&found.shapes);
            assert_eq!(edges.len(), 1, "{strip:?} turned {turn}");
            let long: f64 = stretch_of(edges[0]).windows(2).map(|w| distance(w[0], w[1])).sum();
            assert!((long - (strip.1 - strip.0)).abs() < 1e-3, "{strip:?} turned {turn}: {long}");
        }
    }

    /// [`side_bevelled`] along (10, 30) with a slot 2 deep near its back,
    /// from (5, 28.6) to (35, 29.4): a pocket whose sharp rim lies within a
    /// bevel's width of the block's back side, far from the bevel.
    fn slotted() -> Made {
        let w = 1.5;
        let base = side_bevelled(&[(10.0, 30.0)], w);
        let mut m = Made::default();
        for f in &base.faces {
            if f.normal == Some([0.0, 0.0, 1.0]) {
                continue;
            }
            m.add(PartFace { first: 0, count: 0, ..f.clone() }, base.triangles[f.first..f.first + f.count].to_vec());
        }
        let mut top = Vec::new();
        for r in [rect(0.0, w, 40.0, 28.6), rect(0.0, 29.4, 40.0, 30.0), rect(0.0, 28.6, 5.0, 29.4), rect(35.0, 28.6, 40.0, 29.4), rect(0.0, 0.0, 10.0, w), rect(30.0, 0.0, 40.0, w)] {
            top.extend(cap(&r, 10.0));
        }
        m.add(plane([0.0, 0.0, 1.0]), top);
        // Turned to look the way asked.
        let facing = |t: Triangle, n: [f64; 3]| {
            let k = winding(&t);
            if k[0] * n[0] + k[1] * n[1] + k[2] * n[2] < 0.0 {
                [t[0], t[2], t[1]]
            } else {
                t
            }
        };
        let q = |x: f64, y: f64, z: f64| [x, y, z];
        let walls = [
            (q(5.0, 28.6, 8.0), q(35.0, 28.6, 8.0), q(35.0, 28.6, 10.0), q(5.0, 28.6, 10.0), [0.0, 1.0, 0.0]),
            (q(5.0, 29.4, 8.0), q(35.0, 29.4, 8.0), q(35.0, 29.4, 10.0), q(5.0, 29.4, 10.0), [0.0, -1.0, 0.0]),
            (q(5.0, 28.6, 8.0), q(5.0, 29.4, 8.0), q(5.0, 29.4, 10.0), q(5.0, 28.6, 10.0), [1.0, 0.0, 0.0]),
            (q(35.0, 28.6, 8.0), q(35.0, 29.4, 8.0), q(35.0, 29.4, 10.0), q(35.0, 28.6, 10.0), [-1.0, 0.0, 0.0]),
        ];
        for (a, b, c, d, n) in walls {
            m.add(plane(n), quad(a, b, c, d).into_iter().map(|t| facing(t, n)).collect());
        }
        m.add(plane([0.0, 0.0, 1.0]), cap(&rect(5.0, 28.6, 35.0, 29.4), 8.0));
        m
    }

    /// A slot near the back of a block bevelled along part of its front:
    /// the slot's sharp rim is a plain edge, beside the bevel along the
    /// front. If this fails, a bevel along part of a rim takes away every
    /// plain edge within its width of any side of the rim.
    #[test]
    fn a_plain_edge_far_from_a_bevel_along_part_of_a_rim_is_kept() {
        let found = slotted().found(&placing(Up::PlusZ, 0.0, [10.0, 10.0], 0.0));
        assert_eq!(edges_of(&found.shapes).len(), 1, "{:?}", found.notes);
        let plain = plain_of(&found.shapes);
        assert!(plain.iter().any(|e| e.region.contains([30.0, 39.0])), "{:?}", plain.iter().map(|e| &e.region).collect::<Vec<_>>());
    }

    /// A block 40 by 30 by 10 whose top edge along y = 0 is rounded, of
    /// radius `r` in `steps` facets, along each stretch of `strips` (from
    /// x, to x) only, sharp between them and beyond.
    fn side_rounded(strips: &[(f64, f64)], r: f64, steps: usize) -> Made {
        let q = |x: f64, y: f64, z: f64| [x, y, z];
        let prof: Vec<(f64, f64)> = (0..=steps)
            .map(|k| {
                let t = k as f64 / steps as f64 * std::f64::consts::FRAC_PI_2;
                (r * (1.0 - t.cos()), 10.0 - r + r * t.sin())
            })
            .collect();
        let mut m = Made::default();
        let mut sharp: Vec<(f64, f64)> = Vec::new();
        let mut x = 0.0;
        for &(x0, x1) in strips {
            if x0 > x {
                sharp.push((x, x0));
            }
            x = x1;
        }
        if x < 40.0 {
            sharp.push((x, 40.0));
        }
        let mut top = cap(&rect(0.0, r, 40.0, 30.0), 10.0);
        let mut front = quad(q(0.0, 0.0, 0.0), q(40.0, 0.0, 0.0), q(40.0, 0.0, 10.0 - r), q(0.0, 0.0, 10.0 - r));
        for &(a, b) in &sharp {
            top.extend(cap(&rect(a, 0.0, b, r), 10.0));
            front.extend(quad(q(a, 0.0, 10.0 - r), q(b, 0.0, 10.0 - r), q(b, 0.0, 10.0), q(a, 0.0, 10.0)));
        }
        m.add(plane([0.0, 0.0, 1.0]), top);
        m.add(plane([0.0, -1.0, 0.0]), front);
        for &(x0, x1) in strips {
            let mut ts = Vec::new();
            for w in prof.windows(2) {
                ts.extend(quad(q(x0, w[0].0, w[0].1), q(x1, w[0].0, w[0].1), q(x1, w[1].0, w[1].1), q(x0, w[1].0, w[1].1)));
            }
            m.add(round(FaceKind::Cylinder, [1.0, 0.0, 0.0], [0.0, r, 10.0 - r], r), ts);
            let mut pts: Vec<P3> = prof.iter().map(|&(y, z)| q(x0, y, z)).collect();
            pts.push(q(x0, 0.0, 10.0));
            if x0 > 0.0 {
                m.add(plane([1.0, 0.0, 0.0]), (1..pts.len() - 1).map(|i| [pts[0], pts[i], pts[i + 1]]).collect());
            }
            let mut pts: Vec<P3> = prof.iter().map(|&(y, z)| q(x1, y, z)).collect();
            pts.push(q(x1, 0.0, 10.0));
            pts.reverse();
            if x1 < 40.0 {
                m.add(plane([-1.0, 0.0, 0.0]), (1..pts.len() - 1).map(|i| [pts[0], pts[i], pts[i + 1]]).collect());
            }
        }
        for (x, n) in [(0.0, -1.0), (40.0, 1.0)] {
            let cut = strips.iter().any(|&(a, b)| a <= x && x <= b);
            let mut pts = vec![q(x, 0.0, 0.0), q(x, 30.0, 0.0), q(x, 30.0, 10.0)];
            if cut {
                pts.push(q(x, r, 10.0));
                for &(y, z) in prof.iter().rev() {
                    pts.push(q(x, y, z));
                }
            } else {
                pts.push(q(x, 0.0, 10.0));
            }
            if n > 0.0 {
                pts[1..].reverse();
            }
            m.add(plane([n, 0.0, 0.0]), (1..pts.len() - 1).map(|i| [pts[0], pts[i], pts[i + 1]]).collect());
        }
        m.add(plane([0.0, 1.0, 0.0]), quad(q(0.0, 30.0, 0.0), q(0.0, 30.0, 10.0), q(40.0, 30.0, 10.0), q(40.0, 30.0, 0.0)));
        m.add(plane([0.0, 0.0, -1.0]), cap_down(&rect(0.0, 0.0, 40.0, 30.0), 0.0));
        m
    }

    /// A rounding of 2 along one side cut by a corner-rounding bit with no
    /// tip, the part turned or not: the bit cuts nowhere into the part, to
    /// a few thousandths, not even at the ends. If this fails, a run's first
    /// point stands a hair up the next side round the corner at its end,
    /// and the bit cuts into the steep foot of the rounding along the first
    /// millimetres of the side.
    #[test]
    fn a_rounding_along_part_of_a_rim_is_cut_without_a_gouge_at_its_ends() {
        let part = side_rounded(&[(0.0, 40.0)], 2.0, 24);
        let bit = rounder(2.0, None);
        for turn in [0.0, 71.0] {
            let (_, shapes, built) = chamfered_turned(&part, 10.0, bit.clone(), turn);
            let built = built.unwrap_or_else(|e| panic!("turned {turn}: {e:?}"));
            let edges: Vec<&Found> = shapes.iter().map(|(_, f)| f).filter(|f| shaped(f)).collect();
            assert_eq!(edges.len(), 1, "turned {turn}");
            let (gouge, _) = carved_turned(&part, &built, &bit, 10.0, &edges, turn);
            assert!(gouge < 0.005, "turned {turn}: {gouge}");
        }
    }

    /// A bevel along a stretch 1 long, the rim sharp past both ends: a bit
    /// too wide for it is refused, naming a bit no wider than will pass,
    /// and that bit, with a stepover it can take, cuts it, saying what is
    /// left at both ends. A rounding along a stretch shorter than any
    /// corner-rounding bit for it is refused, saying no bit of the kind
    /// passes. If this fails, the refusal names a bit that is refused in
    /// its turn, or says one end where both have material left.
    #[test]
    fn a_stretch_too_short_for_a_bit_names_one_that_passes_or_none() {
        let part = side_bevelled(&[(10.0, 11.0)], 1.5);
        let said = chamfered(&part, 10.0, vee(90.0, 6.0)).2.unwrap_err();
        assert_eq!(said.len(), 1, "{said:?}");
        let width: f64 = said[0]
            .strip_suffix(" mm wide.")
            .and_then(|t| t.rsplit("no more than ").next())
            .and_then(|t| t.parse().ok())
            .unwrap_or_else(|| panic!("{said:?}"));
        let mut bit = vee(90.0, width);
        for c in bit.cutting.iter_mut() {
            c.stepover = c.stepover.min(0.4 * width);
        }
        let built = chamfered(&part, 10.0, bit).2.unwrap_or_else(|e| panic!("{width}: {e:?}"));
        assert!(built.warnings.iter().any(|w| w.contains("is left at its ends,")), "{:?}", built.warnings);
        let said = chamfered(&side_rounded(&[(10.0, 13.0)], 2.0, 12), 10.0, rounder(2.0, None)).2.unwrap_err();
        assert_eq!(said, vec!["Along shape 100, \"R2 corner rounding\" would cut into the part past the ends of its rounding, wherever it ran: no bit of this kind passes there.".to_string()]);
    }

    /// Bits narrower than a bevel is wide, along a stretch 1 long, the rim
    /// sharp past both ends, the part turned or not: each cuts nowhere into
    /// the part past the ends. If this fails, the bit's body, as deep at its
    /// rim as at its axis, is let stand within a hair of an end's line, or a
    /// bit run on the far side of the band is not looked at across from it:
    /// the part past an end was sampled only within the bit's width of the
    /// stretch's own line.
    #[test]
    fn narrow_bits_along_a_short_stretch_cut_nowhere_into_the_part() {
        let part = side_bevelled(&[(19.5, 20.5)], 1.5);
        for turn in [0.0, 33.0] {
            for d in [0.9, 0.7, 0.6] {
                let mut bit = vee(90.0, d);
                for c in bit.cutting.iter_mut() {
                    c.stepover = d / 2.0;
                }
                let (_, shapes, built) = chamfered_turned(&part, 10.0, bit.clone(), turn);
                let built = built.unwrap_or_else(|e| panic!("Ø{d} turned {turn}: {e:?}"));
                let edges: Vec<&Found> = shapes.iter().map(|(_, f)| f).filter(|f| shaped(f)).collect();
                let (gouge, _) = carved_turned(&part, &built, &bit, 10.0, &edges, turn);
                assert!(gouge < 0.01, "Ø{d} turned {turn}: {gouge}");
            }
        }
    }

    /// A stretch whose ring jogs by four thousandths at its first end, as
    /// the outline of a part turned by a degree may: the way into it there
    /// is along it, and a rounding along a stretch 3 long from a corner of
    /// the part turned 359° is cut as at 1°. If this fails, the jog turns
    /// the line square to the stretch at that end by some degrees, a sliver
    /// of the part along the next side counts as past the end, and the
    /// stretch is refused for any bit.
    #[test]
    fn a_jog_at_an_end_of_a_stretch_does_not_turn_it() {
        let st = Stretch { points: vec![[0.0, 0.004], [0.0, 0.0], [3.0, 0.0]] };
        let [(_, first), (_, last)] = st.ends().unwrap();
        assert!((first[0] - 1.0).abs() < 1e-12 && first[1].abs() < 1e-12, "{first:?}");
        assert!((last[0] + 1.0).abs() < 1e-12 && last[1].abs() < 1e-12, "{last:?}");
        let part = side_rounded(&[(0.0, 3.0)], 2.0, 24);
        let bit = rounder(2.0, None);
        for turn in [1.0, 359.0] {
            let (_, shapes, built) = chamfered_turned(&part, 10.0, bit.clone(), turn);
            let built = built.unwrap_or_else(|e| panic!("turned {turn}: {e:?}"));
            let edges: Vec<&Found> = shapes.iter().map(|(_, f)| f).filter(|f| shaped(f)).collect();
            let (gouge, _) = carved_turned(&part, &built, &bit, 10.0, &edges, turn);
            assert!(gouge < 0.01, "turned {turn}: {gouge}");
        }
    }

    /// The stretch of an edge along part of a rim, as its shape has it.
    fn stretch_of(f: &Found) -> Vec<Point> {
        Stretch::of(&f.region, &f.feature.edge.unwrap()).unwrap().points
    }

    fn near(a: Point, b: Point) -> bool {
        distance(a, b) < 1e-6
    }

    /// The band of a stretch is as wide as asked on the material's side of
    /// the outline, and ends square at the ends of the stretch: along the
    /// lower side of a block, 40 by 1.5 inside it for an outside edge, and
    /// outside it for an inside one; and a place is past an end only beyond
    /// the line square to the stretch there. If this fails, the check
    /// against the part or the build takes the wrong cells as the bevel's.
    /// A stretch whose last piece is a sliver, its end a hair past a corner
    /// of the ring: its band and its ends are as they are without it. If
    /// this fails, the sliver turns the line square to the stretch at that
    /// end, and the band is cut short or comes out empty.
    #[test]
    fn a_sliver_at_an_end_of_a_stretch_does_not_turn_it() {
        let block = Region::new(rect(5.0, 5.0, 45.0, 35.0));
        let stretch = Stretch { points: vec![[5.0, 5.0], [45.0, 5.0], [45.0, 5.004]] };
        let area = stretch.band(&block, Side::Outside, 1.5).iter().map(Region::area).sum::<f64>();
        assert!((area - 60.0).abs() < 0.1, "{area}");
        assert!(!stretch.past_an_end([44.9, 6.0]) && stretch.past_an_end([45.1, 4.0]));
        let [_, (end, along)] = stretch.ends().unwrap();
        assert!(distance(end, [45.0, 5.004]) < 1e-12 && along[0] < -0.99, "{along:?}");
    }

    /// A chamfer on an edge whose stretch is so short it has no band to
    /// cut, as only a file changed by hand could hold: refused, saying so.
    /// If this fails, the chamfer cuts the edge all the way round, or the
    /// checks against the stock look at its whole ring.
    #[test]
    fn a_chamfer_on_an_edge_with_no_band_is_refused() {
        let (mut project, shapes, built) = chamfered(&side_bevelled(&[(10.0, 30.0)], 1.5), 10.0, vee(90.0, 6.0));
        assert!(built.is_ok(), "{built:?}");
        let id = shapes.iter().find(|(_, f)| f.feature.edge.is_some_and(|e| e.along.is_some())).unwrap().0;
        let region = project.design.as_mut().unwrap().regions.iter_mut().find(|r| r.id == id).unwrap();
        region.feature.as_mut().unwrap().edge.as_mut().unwrap().along = Some(crate::project::Along { from: 0.5, to: 0.5 + 1e-12 });
        let errors = crate::build::build(&project, "m-chamfer", crate::build::Part::Pocket).unwrap_err();
        assert_eq!(errors, vec![format!("Shape {id} has no band beside its stretch to cut, so it cannot be cut along it.")]);
    }

    #[test]
    fn a_stretch_has_its_band_and_its_ends() {
        let block = Region::new(rect(5.0, 5.0, 45.0, 35.0));
        let stretch = Stretch { points: vec![[5.0, 5.0], [45.0, 5.0]] };
        let area = |side: Side| stretch.band(&block, side, 1.5).iter().map(Region::area).sum::<f64>();
        assert!((area(Side::Outside) - 60.0).abs() < 0.05, "{}", area(Side::Outside));
        assert!((area(Side::Inside) - 60.0).abs() < 0.05, "{}", area(Side::Inside));
        assert!(stretch.past_an_end([4.9, 6.0]) && stretch.past_an_end([45.1, 4.0]));
        assert!(!stretch.past_an_end([5.1, 6.0]) && !stretch.past_an_end([20.0, 30.0]));
        assert!(stretch.covers([5.1, 6.0], 1.5) && !stretch.covers([5.1, 7.0], 1.5));
        // Round a corner: the offset of the block, 0.5 out, along the stretch
        // from end to end and no further.
        let track = crate::geom::offset::offset(std::slice::from_ref(&block), 0.5);
        let runs = stretch.runs_beside(&track, 0.5);
        assert_eq!(runs.len(), 1, "{runs:?}");
        let run = &runs[0];
        let ends = [run[0], run[run.len() - 1]];
        assert!(ends.iter().any(|e| distance(*e, [5.0, 4.5]) < 0.01) && ends.iter().any(|e| distance(*e, [45.0, 4.5]) < 0.01), "{run:?}");
        assert!(run.iter().all(|p| (p[1] - 4.5).abs() < 0.01), "{run:?}");
    }

    /// A bevel along one side of a block, end to end: an edge along part of
    /// the block's rim, outside, 1.5 wide at 45°, its shape the block's
    /// outline where the corner was, its stretch that side from one corner
    /// to the other, the way round its ring that runs along it. If this
    /// fails, a chamfer goes round the whole block and bevels sides the
    /// model has square, or none can be made of the bevel.
    #[test]
    fn a_bevel_along_one_side_of_a_block_is_an_edge_along_part_of_its_rim() {
        let found = side_bevelled(&[(0.0, 40.0)], 1.5).found(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0));
        assert_eq!(found.notes, [sloped_note(1, 1, 1, true)]);
        let edges = edges_of(&found.shapes);
        assert_eq!(edges.len(), 1, "{:?}", found.shapes);
        let (edge, shape) = (edges[0], edges[0].feature.edge.unwrap());
        assert_eq!(shape.side, Side::Outside);
        assert!((shape.width - 1.5).abs() < 1e-9 && (shape.angle.unwrap() - 45.0).abs() < 1e-6, "{shape:?}");
        assert!((edge.feature.top.unwrap() - 10.0).abs() < 1e-9 && (edge.feature.floor - 8.5).abs() < 1e-9);
        assert!((area(&edge.region.outer) - 1200.0).abs() < 1e-6, "{:?}", edge.region.outer);
        let along = shape.along.unwrap();
        assert!(along.from.fract() == 0.0 && along.to.fract() == 0.0, "{along:?}");
        let stretch = stretch_of(edge);
        assert_eq!(stretch.len(), 2, "{stretch:?}");
        assert!(near(stretch[0], [0.0, 0.0]) && near(stretch[1], [40.0, 0.0]), "{stretch:?}");
        // What it is keyed by is its band, not the whole outline.
        assert!(edge.feature.key.starts_with("edge@20.00,0.75,"), "{}", edge.feature.key);
        assert!(edge.feature.validate_on(&edge.region.outer).is_ok());
    }

    /// A bevel along the middle of one side, sharp at both ends: the same,
    /// its stretch from where it begins to where it ends. If this fails, a
    /// chamfer cuts the sharp rim beyond.
    #[test]
    fn a_bevel_along_the_middle_of_a_side_is_an_edge_along_that_stretch() {
        let found = side_bevelled(&[(10.0, 30.0)], 1.5).found(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0));
        assert_eq!(found.notes, [sloped_note(1, 1, 1, true)]);
        let edges = edges_of(&found.shapes);
        assert_eq!(edges.len(), 1, "{:?}", found.shapes);
        let shape = edges[0].feature.edge.unwrap();
        assert_eq!((shape.side, shape.width), (Side::Outside, 1.5));
        assert!((area(&edges[0].region.outer) - 1200.0).abs() < 1e-6);
        let stretch = stretch_of(edges[0]);
        assert!(near(stretch[0], [10.0, 0.0]) && near(*stretch.last().unwrap(), [30.0, 0.0]), "{stretch:?}");
        assert!(stretch.iter().all(|p| p[1].abs() < 1e-9 && p[0] >= 10.0 - 1e-9 && p[0] <= 30.0 + 1e-9), "{stretch:?}");
    }

    /// The same placed turned, lifted and moved: the stretch is the same
    /// side of the part, and its key the same. If this fails, a part moved
    /// or turned loses its chamfer's shape.
    #[test]
    fn an_edge_along_part_of_a_rim_keeps_its_key_when_the_part_is_moved() {
        let made = side_bevelled(&[(10.0, 30.0)], 1.5);
        let here = made.found(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0));
        let there = made.found(&placing(Up::PlusZ, 90.0, [50.0, 20.0], 2.0));
        let (a, b) = (edges_of(&here.shapes), edges_of(&there.shapes));
        assert_eq!((a.len(), b.len()), (1, 1));
        assert_eq!(a[0].feature.key, b[0].feature.key);
        let length = |f: &Found| stretch_of(f).windows(2).map(|w| distance(w[0], w[1])).sum::<f64>();
        assert!((length(a[0]) - 20.0).abs() < 1e-6 && (length(b[0]) - 20.0).abs() < 1e-6);
    }

    /// The same turned by any angle: one edge along the side, 20 mm long,
    /// with no note. If this fails, at some angles the top face and the
    /// bevel meet along a line their union leaves a slit in, and the bevel
    /// is named as no even strip and cannot be cut.
    #[test]
    fn a_bevel_along_part_of_a_rim_is_found_at_any_turn() {
        let made = side_bevelled(&[(10.0, 30.0)], 1.5);
        for turn in [7.0, 13.0, 30.0, 45.0, 60.0, 77.0, 120.0, 200.0, 311.0, -30.0] {
            let found = made.found(&placing(Up::PlusZ, turn, [10.0, 10.0], 0.0));
            assert_eq!(found.notes, [sloped_note(1, 1, 1, true)], "turned {turn}");
            let edges = edges_of(&found.shapes);
            assert_eq!(edges.len(), 1, "turned {turn}: {:?}", found.shapes);
            let long: f64 = stretch_of(edges[0]).windows(2).map(|w| distance(w[0], w[1])).sum();
            assert!((long - 20.0).abs() < 1e-3, "turned {turn}: {long}");
        }
    }

    /// A ring that runs out along a line and back is that ring without the
    /// run; a hole that is nothing but a line is none, and so is a region.
    #[test]
    fn a_slit_a_union_leaves_is_taken_out() {
        let square: Ring = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        let slit: Ring = vec![[0.0, 0.0], [5.0, 0.0], [5.0, 4.0], [5.0, 2.0], [5.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        let cleaned = unslit(&Region::new(slit)).unwrap();
        assert_eq!(cleaned.outer, vec![[0.0, 0.0], [5.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]]);
        let line: Ring = vec![[0.0, 0.0], [5.0, 0.0], [2.0, 0.0]];
        assert_eq!(unslit(&Region { outer: square.clone(), holes: vec![line.clone()] }).unwrap().holes, Vec::<Ring>::new());
        assert_eq!(unslit(&Region::new(line)), None);
    }

    /// Two squares a ten-thousandth apart are one rectangle, its corners
    /// where the squares had them; one with a slit a hair wide is one with
    /// none. If this fails, a bevel's band and the top beside it are two
    /// pieces of a rim, and the bevel is no edge.
    #[test]
    fn pieces_a_hair_apart_are_joined_with_their_corners_kept() {
        let a = Region::new(rect(0.0, 0.0, 10.0, 10.0));
        let b = Region::new(rect(10.0001, 0.0, 20.0, 10.0));
        let joined = joined(&[a, b]);
        assert_eq!(joined.len(), 1, "{joined:?}");
        let ring = &joined[0].outer;
        assert!((joined[0].area() - 200.0).abs() < 1e-2, "{}", joined[0].area());
        // Every point on the rectangle's sides, its four corners among them.
        let on_side = |p: &Point| p[0].abs() < 1e-9 || (p[0] - 20.0).abs() < 1e-9 || p[1].abs() < 1e-9 || (p[1] - 10.0).abs() < 1e-9;
        assert!(ring.iter().all(on_side), "{ring:?}");
        for q in [[0.0, 0.0], [0.0, 10.0], [20.0, 0.0], [20.0, 10.0]] {
            assert!(ring.iter().any(|p| distance(*p, q) < 1e-9), "{ring:?}");
        }
    }

    /// Two bevels along one side, with the rim sharp between them: two
    /// shapes of one ring, each along its own stretch, with keys of their
    /// own. If this fails, the two are one shape cut all along the side, or
    /// the second takes the first's place.
    #[test]
    fn two_bevels_on_one_rim_are_two_shapes() {
        let found = side_bevelled(&[(0.0, 15.0), (25.0, 40.0)], 1.5).found(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0));
        assert_eq!(found.notes, [sloped_note(2, 2, 2, true)]);
        let edges = edges_of(&found.shapes);
        assert_eq!(edges.len(), 2, "{:?}", found.shapes);
        assert_ne!(edges[0].feature.key, edges[1].feature.key);
        assert!(edges.iter().all(|e| !e.feature.key.contains('#')), "{:?}", edges.iter().map(|e| &e.feature.key).collect::<Vec<_>>());
        assert_eq!(edges[0].region, edges[1].region);
        let mut stretches: Vec<Vec<Point>> = edges.iter().map(|e| stretch_of(e)).collect();
        stretches.sort_by(|a, b| a[0][0].total_cmp(&b[0][0]));
        assert!(near(stretches[0][0], [0.0, 0.0]) && near(*stretches[0].last().unwrap(), [15.0, 0.0]), "{stretches:?}");
        assert!(near(stretches[1][0], [25.0, 0.0]) && near(*stretches[1].last().unwrap(), [40.0, 0.0]), "{stretches:?}");
    }

    /// A bevel along part of a side that is not one even strip, with a
    /// patch in its middle that is another face: named, and no shape; the
    /// patch, which ends as no edge does, is sloped. If this fails,
    /// a chamfer cuts a bevel the part has as it has not.
    #[test]
    fn a_bevel_along_part_of_an_edge_that_is_not_one_strip_is_named() {
        let w = 1.5;
        let q = |x: f64, y: f64| [x, y, 8.5 + y];
        let s = std::f64::consts::FRAC_1_SQRT_2;
        let mut m = Made::default();
        let mut base = side_bevelled(&[(10.0, 30.0)], w);
        // The bevel's face is the one of its slope: made again with a hole.
        let k = base.faces.iter().position(|f| f.normal == Some([0.0, -s, s])).unwrap();
        base.faces.remove(k);
        for f in &base.faces {
            m.add(f.clone(), base.triangles[f.first..f.first + f.count].to_vec());
        }
        let cell = |x0: f64, y0: f64, x1: f64, y1: f64| quad(q(x0, y0), q(x1, y0), q(x1, y1), q(x0, y1));
        let mut strip = cell(10.0, 0.0, 19.0, w);
        strip.extend(cell(21.0, 0.0, 30.0, w));
        strip.extend(cell(19.0, 0.0, 21.0, 0.5));
        strip.extend(cell(19.0, 1.0, 21.0, w));
        m.add(plane([0.0, -s, s]), strip);
        m.add(plane([0.0, -s, s]), cell(19.0, 0.5, 21.0, 1.0));
        let found = m.found(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0));
        assert!(edges_of(&found.shapes).is_empty(), "{:?}", edges_of(&found.shapes));
        assert_eq!(found.notes, [edge_in_part(1), sloped_note(2, 1, 1, true)]);
    }

    /// A disc with a bevel round its top, of one angle, but 1 wide round one
    /// half and 1.5 round the other: not one edge, but two along part of
    /// the rim, each along its half. If this fails, a chamfer is run round
    /// the whole disc at one width, too narrow on one half or cutting into
    /// the other.
    #[test]
    fn a_bevel_of_two_widths_round_a_ring_is_two_edges_along_part_of_it() {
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
        assert_eq!(found.notes, [sloped_note(2, 2, 1, true)]);
        let edges = edges_of(&found.shapes);
        assert_eq!(edges.len(), 2, "{edges:?}");
        let mut widths: Vec<f64> = edges.iter().map(|e| e.feature.edge.unwrap().width).collect();
        widths.sort_by(f64::total_cmp);
        assert_eq!(widths, [1.0, 1.5]);
        assert_ne!(edges[0].feature.key, edges[1].feature.key);
        for e in &edges {
            // Each along its half, the foot at 18 and its width out.
            let w = e.feature.edge.unwrap().width;
            let stretch = stretch_of(e);
            let long: f64 = stretch.windows(2).map(|p| distance(p[0], p[1])).sum();
            let half = 32.0 * 2.0 * (18.0 + w) * (std::f64::consts::PI / 64.0).sin();
            assert!((long - half).abs() < 0.01, "{w}: {long} {half}");
            // The disc placed with its box at the origin: its middle at 19.5.
            assert!(stretch.iter().all(|p| (distance(*p, [19.5, 19.5]) - 18.0 - w).abs() < 0.01), "{w}: {stretch:?}");
        }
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
        assert!(found.notes.contains(&sloped_note(1, 0, 1, true)), "{:?}", found.notes);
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
        assert_eq!(found.notes, [sloped_note(8, 8, 2, true)]);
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
                    assert_eq!(found.notes, [sloped_note(4, 4, 1, true)], "{up:?} {turn}");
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
            if shaped(f) {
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
            (leaning_note(2, 0.007), "lean"),
            (unreached_note(790.4), "Not reached from above:"),
            (unreached_note(0.2), "under 1 mm²"),
            (sloped_note(12, 0, 3, true), "Sloped or curved:"),
            (sloped_note(1, 0, 1, true), "1 face, as 1 shape "),
            (sloped_note(2, 0, 0, true), "Sloped or curved:"),
            (sloped_note(2, 0, 0, false), "Sloped or curved:"),
        ] {
            assert!(note.contains(marker), "{note}");
            for other in ["not reached", "is not cut from above", "its bottom is not given", "faces do not fit", "faces could not be read", "the triangles are believed"] {
                assert!(!note.contains(other), "{note}");
            }
        }
        assert_eq!(unreached_note(790.4), "Not reached from above: 790 mm² of faces that look down or lie under what is higher.");
        assert_eq!(sloped_note(12, 0, 3, true), "Sloped or curved: 12 faces, as 3 shapes a pocket down to the part can be held to.");
        assert_eq!(sloped_note(1, 0, 1, true), "Sloped or curved: 1 face, as 1 shape a pocket down to the part can be held to.");
        assert_eq!(sloped_note(5, 0, 0, true), "Sloped or curved: 5 faces, seen from above only in pieces too small to be shapes.");
        assert_eq!(sloped_note(1, 0, 0, true), "Sloped or curved: 1 face, seen from above only in pieces too small to be shapes.");
        assert_eq!(sloped_note(5, 0, 0, false), "Sloped or curved: 5 faces, none of them seen from above.");
        assert_eq!(sloped_note(1, 0, 0, false), "Sloped or curved: 1 face, not seen from above.");
        assert_eq!(edge_in_part(2), "A bevel or rounding along part of an edge that is not one even strip: 2, not cut by a chamfer.");
    }

    /// A part of flat faces made from a fixture's triangles: see
    /// [`plane_faces`].
    fn planar(triangles: Vec<Triangle>) -> Made {
        Made { faces: plane_faces(&triangles), triangles }
    }

    /// The sloped or curved faces among a part's shapes.
    fn surfaces_of(found: &[Found]) -> Vec<&Found> {
        found.iter().filter(|f| f.feature.kind == FeatureKind::Surface).collect()
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    /// The fillet's facet round the floor of `pocket_with_fillet`, four
    /// faces of a plane each, is one shape: a ring round the floor, from the
    /// walls' foot at 8 down to the floor at 6, keyed at the middle of the
    /// pocket on its floor, and taken by the project's file. If this fails,
    /// a pocket held to the fillet clears where the fillet is not, or to a
    /// depth it does not go to.
    #[test]
    fn the_fillet_round_a_pockets_floor_is_one_surface_a_ring() {
        let found = planar(crate::model::fixtures::pocket_with_fillet()).found(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0));
        assert_eq!(found.notes, [sloped_note(4, 0, 1, true)]);
        let surfaces = surfaces_of(&found.shapes);
        assert_eq!(surfaces.len(), 1, "{:?}", found.shapes);
        let s = surfaces[0];
        assert!(close(s.feature.top.unwrap(), 8.0) && close(s.feature.floor, 6.0), "{:?}", s.feature);
        assert_eq!(s.region.holes.len(), 1);
        assert!(close(area(&s.region.outer), 280.0) && close(area(&s.region.holes[0]), 160.0), "{:?}", s.region);
        assert!(s.region.contains([11.0, 15.0]) && !s.region.contains([20.0, 15.0]) && !s.region.contains([9.0, 15.0]));
        assert_eq!(s.feature.key, "surface@20.00,15.00,6.00");
        assert_eq!((s.feature.hole, s.feature.edge, s.feature.open), (None, None, None));
        s.feature.validate_on(&s.region.outer).unwrap();
        // The rest of the part's shapes are as without faces, but for the
        // plain edges the faces tell.
        let without = crate::features::features(&crate::model::fixtures::pocket_with_fillet(), &placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0)).unwrap();
        for shape in &without {
            assert!(found.shapes.iter().any(|f| f == shape), "{:?}", shape.feature.key);
        }
        assert!(found.shapes.iter().all(|f| matches!(f.feature.kind, FeatureKind::Surface | FeatureKind::Edge) || without.contains(f)));
    }

    /// A pocket whose walls are drafted by 2° down to its floor: its four
    /// walls, which hang together at its corners, are one shape, a ring from
    /// its rim to its floor. If this fails, each wall is held to alone, and
    /// a pocket held to one leaves the corners.
    #[test]
    fn a_drafted_pockets_four_walls_are_one_surface() {
        let found = pocket(false, 2.0).found(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0));
        let surfaces = surfaces_of(&found.shapes);
        assert_eq!(surfaces.len(), 1, "{:?}", found.shapes);
        let s = surfaces[0];
        assert!(close(s.feature.top.unwrap(), 10.0) && close(s.feature.floor, 6.0), "{:?}", s.feature);
        assert_eq!(s.region.holes.len(), 1);
        assert!(close(area(&s.region.holes[0]), 280.0), "{:?}", s.region);
        assert!(s.region.contains([10.0 - 0.05, 15.0]));
    }

    /// A sloped floor under a shelf, seen from above only past the shelf's
    /// edge: a shape there alone, from where it comes out from under the
    /// shelf down to its foot. One wholly under the shelf is no shape and is
    /// not counted. If this fails, a pocket is held to a face no tool can
    /// reach, and clears under the shelf through it.
    #[test]
    fn a_sloped_face_under_an_overhang_is_a_surface_only_where_it_is_seen() {
        // As `an_undercut_is_not_reached_from_above`, the floor of the slot
        // sloped: from 4 at x = 20 down to 2 at x = 40, the shelf over it up
        // to x = 30; or from 4 down to 3 at x = 30, under the shelf alone.
        let slot = |all_under: bool| {
            let mut m = Made::default();
            let plate = rect(0.0, 0.0, 40.0, 30.0);
            m.sides(&plate, 2.0, &plate, 0.0, |k| side_normal(k, 0.0, false));
            m.add(plane([0.0, 0.0, -1.0]), cap_down(&plate, 0.0));
            m.add(plane([0.0, 0.0, 1.0]), cap(&rect(0.0, 0.0, 30.0, 30.0), 10.0));
            let q = |x: f64, y: f64, z: f64| [x, y, z];
            let (far, low) = if all_under { (30.0, 3.0) } else { (40.0, 2.0) };
            let z = |x: f64| 4.0 - (x - 20.0) / (far - 20.0) * (4.0 - low);
            let n = unit([(4.0 - low) / (far - 20.0), 0.0, 1.0]);
            let mut slope = quad(q(20.0, 0.0, z(20.0)), q(30.0, 0.0, z(30.0)), q(30.0, 30.0, z(30.0)), q(20.0, 30.0, z(20.0)));
            if !all_under {
                slope.extend(quad(q(30.0, 0.0, z(30.0)), q(40.0, 0.0, z(40.0)), q(40.0, 30.0, z(40.0)), q(30.0, 30.0, z(30.0))));
            } else {
                m.add(plane([0.0, 0.0, 1.0]), cap(&rect(30.0, 0.0, 40.0, 30.0), 3.0));
            }
            m.add(plane(n), slope);
            m.add(plane([0.0, 0.0, -1.0]), cap_down(&rect(20.0, 0.0, 30.0, 30.0), 6.0));
            m
        };
        let found = slot(false).found(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0));
        let surfaces = surfaces_of(&found.shapes);
        assert_eq!(surfaces.len(), 1, "{:?} {:?}", found.notes, found.shapes);
        let s = surfaces[0];
        assert!(close(area(&s.region.outer), 300.0), "{:?}", s.region);
        assert!(s.region.contains([35.0, 15.0]) && !s.region.contains([25.0, 15.0]));
        assert!(close(s.feature.top.unwrap(), 3.0) && close(s.feature.floor, 2.0), "{:?}", s.feature);
        let found = slot(true).found(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0));
        assert!(surfaces_of(&found.shapes).is_empty(), "{:?}", found.shapes);
        assert!(found.notes.iter().all(|n| !n.starts_with("Sloped or curved:")), "{:?}", found.notes);
    }

    /// The slot's sloped floor, from under a shelf out past it, seen from
    /// above past the shelf's edge alone, whether its triangles end at the
    /// edge or run from under the shelf out past it: a shape of the strip
    /// seen, from the shelf's edge at 3 down to its foot at 2, and none of
    /// the strip under the shelf. If this fails, a triangle seen in part is
    /// taken whole or left out whole, and a pocket held to the floor is
    /// bounded to where the floor is hidden and not to where it is seen.
    #[test]
    fn a_slope_from_under_a_shelf_is_a_surface_where_it_is_seen_however_it_is_meshed() {
        for split in [true, false] {
            let found = planar(crate::model::fixtures::slot_under_a_shelf(split)).found(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0));
            let surfaces = surfaces_of(&found.shapes);
            assert_eq!(surfaces.len(), 1, "{split}: {:?}", found.shapes);
            let s = surfaces[0];
            assert!(close(s.region.area(), 300.0), "{split}: {} {:?}", s.region.area(), s.region);
            assert!(s.region.holes.is_empty(), "{split}");
            for (x, y, seen) in [(35.0, 15.0, true), (30.5, 1.0, true), (39.5, 29.0, true), (29.5, 15.0, false), (25.0, 15.0, false), (25.0, 2.0, false)] {
                assert_eq!(s.region.contains([x, y]), seen, "{split}: at {x}, {y}");
            }
            assert!(close(s.feature.top.unwrap(), 3.0) && close(s.feature.floor, 2.0), "{split}: {:?}", s.feature);
        }
    }

    /// What two faces touching at one corner alone are seen as: see
    /// [`faces_hang_together_by_their_corners_in_any_order`].
    const POINT_TOUCH_FACES: [usize; 2] = [1, 1];

    /// Faces held together by their corners: two whose shared corners are
    /// 1.8 µm apart across the edge of a cell of [`CORNER`] are one group,
    /// whichever comes first; 2.5 µm apart, two; two that touch at one
    /// corner alone, one group, but two shapes. If this fails, whether two faces of one fillet are
    /// one shape hangs on the order the file lists their triangles in.
    #[test]
    fn faces_hang_together_by_their_corners_in_any_order() {
        // Two sloped triangles side by side along x = 10, a cell's edge, at
        // `gap` mm apart; or touching at the corner (10, 0) alone.
        let slope = |x: f64| 10.0 - 0.1 * x;
        let p = |x: f64, y: f64| [x, y, slope(x)];
        let pair = |gap: f64, first: bool| -> Made {
            let (a, b) = (10.0 - gap / 2.0, 10.0 + gap / 2.0);
            let left = vec![[p(0.0, 0.0), p(a, 0.0), p(a, 10.0)]];
            let right = vec![[p(b, 0.0), p(20.0, 0.0), p(b, 10.0)]];
            let mut m = Made::default();
            let n = unit([0.1, 0.0, 1.0]);
            for ts in if first { [left, right] } else { [right, left] } {
                m.add(plane(n), ts);
            }
            m
        };
        let groups = |m: &Made| {
            let placed = placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0);
            let placing = crate::holes::Placing::of(&placed, &m.triangles).unwrap();
            let reading = Reading::new(&m.triangles, &m.faces, &placing, 0.0);
            hanging_together(&reading, &[0, 1]).len()
        };
        for first in [true, false] {
            assert_eq!(groups(&pair(0.0018, first)), 1, "{first}");
            assert_eq!(groups(&pair(0.0025, first)), 2, "{first}");
        }
        // Touching at (10, 0) alone: one group, but two shapes seen from
        // above, of one face each: no pocket is held through a point.
        let mut m = Made::default();
        let n = unit([0.1, 0.0, 1.0]);
        m.add(plane(n), vec![[p(0.0, 0.0), p(10.0, 0.0), p(5.0, 8.0)]]);
        m.add(plane(n), vec![[p(10.0, 0.0), p(20.0, 0.0), p(15.0, -8.0)]]);
        assert_eq!(groups(&m), 1);
        let placed = placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0);
        let placing = crate::holes::Placing::of(&placed, &m.triangles).unwrap();
        let reading = Reading::new(&m.triangles, &m.faces, &placing, 0.0);
        let up: Vec<Vec<Triangle>> = m.faces.iter().map(|f| m.triangles[f.first..f.first + f.count].to_vec()).collect();
        let (found, _) = super::surfaces_of(&reading, &[0, 1], &up, &[]);
        assert_eq!(found.iter().map(|s| s.faces).collect::<Vec<_>>(), POINT_TOUCH_FACES.to_vec(), "{found:?}");
    }

    /// A bevel along part of a rim is an edge, and a surface as well; a
    /// bevel all round is too (`slopes`). If this fails, a pocket down to
    /// the part cannot cut a bevel no V-bit of its angle is at hand for.
    #[test]
    fn a_bevel_is_an_edge_and_a_surface_too() {
        for made in [side_bevelled(&[(0.0, 40.0)], 1.5), side_bevelled(&[(10.0, 30.0)], 1.5), bevelled_block(1.5, 45.0), pocket(true, 0.0)] {
            let found = made.found(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0));
            assert_eq!(edges_of(&found.shapes).len(), 1);
            assert_eq!(surfaces_of(&found.shapes).len(), 1, "{:?}", found.shapes);
            assert!(found.notes.len() == 1 && (found.notes[0].contains("of bevels or roundings") || found.notes[0].contains("of a bevel or rounding")), "{:?}", found.notes);
        }
    }

    /// A surface keeps its key when the part is moved, turned and lifted,
    /// its heights lifted with it. If this fails, a step loses the face it
    /// is held to each time the part is dragged.
    #[test]
    fn a_surfaces_key_does_not_change_with_a_move_a_turn_or_a_lift() {
        let made = planar(crate::model::fixtures::pocket_with_fillet());
        let here = made.found(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0));
        let key = surfaces_of(&here.shapes)[0].feature.key.clone();
        for (turn, at, lift) in [(0.0, [12.5, 30.0], 0.0), (90.0, [5.0, 5.0], 0.0), (37.0, [100.0, 20.0], 0.0), (-123.0, [3.0, 4.0], 2.5)] {
            let placed = placing(Up::PlusZ, turn, at, lift);
            let there = made.found(&placed);
            let s = surfaces_of(&there.shapes);
            assert_eq!(s.len(), 1, "{turn}");
            assert_eq!(s[0].feature.key, key, "{turn}");
            assert!((s[0].feature.top.unwrap() - 8.0 - lift).abs() < 1e-6 && (s[0].feature.floor - 6.0 - lift).abs() < 1e-6, "{turn}");
            assert!((s[0].region.area() - 120.0).abs() < 1e-3, "{turn}: {}", s[0].region.area());
        }
    }

    /// After a new file is read in place of the old, a surface is the
    /// surface it was: moved a little, by its key; with other heights, by
    /// where it lies; gone, none. If this fails, a step held to a fillet
    /// loses it when the file is exported again, or is held to another.
    #[test]
    fn a_surface_is_matched_again_after_a_new_file() {
        use crate::geom::fixtures::rect as square;
        use crate::model::fixtures::{band, cap, plate_below};
        // As `pocket_with_fillet`, its walls ending at `foot` and its floor
        // at `floor`, the floor `inset` in from the walls.
        let filleted = |foot: f64, floor: f64, inset: f64| {
            let (plate, pocket) = (square(0.0, 0.0, 40.0, 30.0), square(10.0, 8.0, 30.0, 22.0));
            let bottom = square(10.0 + inset, 8.0 + inset, 30.0 - inset, 22.0 - inset);
            let mut part = plate_below(&plate);
            part.extend(band(&plate, 10.0, &pocket, 10.0));
            part.extend(band(&pocket, 10.0, &pocket, foot));
            part.extend(band(&pocket, foot, &bottom, floor));
            part.extend(cap(&bottom, floor));
            planar(part)
        };
        let placed = placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0);
        let old = |shapes: &[Found]| -> Vec<(Region, crate::project::Feature)> {
            shapes.iter().map(|f| (f.region.clone(), f.feature.clone())).collect()
        };
        let was = filleted(8.0, 6.0, 2.0).found(&placed).shapes;
        let at = |shapes: &[Found]| shapes.iter().position(|f| f.feature.kind == FeatureKind::Surface).unwrap();
        let (i, _) = (at(&was), ());
        // The same file again, and one a hair other: by its key.
        let again = filleted(8.0, 6.0, 2.0).found(&placed).shapes;
        assert_eq!(crate::matching::match_features(&old(&was), &again)[i], Some(at(&again)));
        let finer = filleted(8.0, 6.0, 2.001).found(&placed).shapes;
        assert_eq!(finer[at(&finer)].feature.key, was[i].feature.key);
        assert_eq!(crate::matching::match_features(&old(&was), &finer)[i], Some(at(&finer)));
        // Deeper, its foot and floor lower: another key, the same surface by
        // where it lies, with its new heights.
        let deeper = filleted(7.5, 5.0, 2.0).found(&placed).shapes;
        let j = at(&deeper);
        assert_ne!(deeper[j].feature.key, was[i].feature.key);
        assert!(close(deeper[j].feature.floor, 5.0) && close(deeper[j].feature.top.unwrap(), 7.5));
        assert_eq!(crate::matching::match_features(&old(&was), &deeper)[i], Some(j));
        // Made with no fillet: none, and never the floor or the outline.
        let sharp = planar(crate::model::fixtures::plate_with_pocket()).found(&placed).shapes;
        assert!(surfaces_of(&sharp).is_empty());
        assert_eq!(crate::matching::match_features(&old(&was), &sharp)[i], None);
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
        assert_eq!(found.notes, [sloped_note(1, 1, 1, true)]);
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
        assert!(found.notes.contains(&sloped_note(3, 0, 1, true)), "{:?}", found.notes);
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
        chamfered_turned(made, thickness, bit, 0.0)
    }

    /// [`chamfered`] with the part turned by `turn` degrees.
    fn chamfered_turned(made: &Made, thickness: f64, bit: crate::tools::Tool, turn: f64) -> Chamfered {
        chamfered_placed(made, thickness, bit, placing(Up::PlusZ, turn, [10.0, 10.0], 0.0))
    }

    /// [`chamfered`] with the part placed as `placed` says.
    fn chamfered_placed(made: &Made, thickness: f64, bit: crate::tools::Tool, placed: PlacedModel) -> Chamfered {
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
        step.region_ids = shapes.iter().filter(|(_, f)| shaped(f)).map(|(id, _)| *id).collect();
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
        carved_turned(made, built, bit, thickness, edges, 0.0)
    }

    /// [`carved`] with the part turned by `turn` degrees.
    fn carved_turned(made: &Made, built: &crate::build::Built, bit: &crate::tools::Tool, thickness: f64, edges: &[&Found], turn: f64) -> (f64, f64) {
        carved_placed(made, built, bit, thickness, edges, &placing(Up::PlusZ, turn, [10.0, 10.0], 0.0))
    }

    /// [`carved`] with the part placed as `placed` says.
    fn carved_placed(made: &Made, built: &crate::build::Built, bit: &crate::tools::Tool, thickness: f64, edges: &[&Found], placed: &PlacedModel) -> (f64, f64) {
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
                        let solid = (shape.side == Side::Inside) != e.region.contains([x, y]);
                        // Along part of the rim, its band alone, away from
                        // the ends of its stretch.
                        let stretch = Stretch::of(&e.region, &shape);
                        let ends = stretch.iter().flat_map(|st| [st.points[0], st.points[st.points.len() - 1]]);
                        let corner = e.region.outer.iter().copied().chain(ends).any(|c| distance(c, [x, y]) < shape.width + reach + 0.5);
                        let held = stretch.as_ref().is_none_or(|st| st.covers([x, y], shape.width));
                        if solid && held && d > 0.05 && d < shape.width - 0.05 && !corner {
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
    fn a_chamfer_is_held_against_what_stands_higher_on_its_material_side() {
        let (_, _, built) = chamfered(&stepped(3.0), 15.0, vee(90.0, 12.0));
        let said = built.unwrap_err();
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].contains("would cut into the wall of shape") && said[0].ends_with("choose a bit no more than 6.4 mm wide."), "{said:?}");
        for (inset, bit) in [(3.0, vee(90.0, 6.4)), (8.0, vee(90.0, 12.0))] {
            let part = stepped(inset);
            let (_, shapes, built) = chamfered(&part, 15.0, bit.clone());
            let built = built.unwrap_or_else(|e| panic!("{inset}: {e:?}"));
            let edges: Vec<&Found> = shapes.iter().map(|(_, f)| f).filter(|f| shaped(f)).collect();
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
            let edges: Vec<&Found> = shapes.iter().map(|(_, f)| f).filter(|f| shaped(f)).collect();
            let (gouge, off) = carved(&part, &built, &bit, 10.0, &edges);
            assert!(gouge < 0.03, "{tip:?}: {gouge}");
            assert!(off < 0.05, "{tip:?}: {off}");
        }
    }

    /// The block of [`side_bevelled`], 40 by 30, with towers rising to 15
    /// over x up to `x0` and from `x1` on, where `x1` is less than 40, and
    /// its top edge along y = 0 bevelled 1.5 wide at 45° between them.
    fn towered(x0: f64, x1: f64) -> Made {
        let w = 1.5;
        let q = |x: f64, y: f64, z: f64| [x, y, z];
        let fan = |pts: Vec<P3>| -> Vec<Triangle> { (1..pts.len() - 1).map(|i| [pts[0], pts[i], pts[i + 1]]).collect() };
        let mut m = Made::default();
        m.add(plane([0.0, 0.0, 1.0]), cap(&rect(x0, w, x1, 30.0), 10.0));
        let mut towers = cap(&rect(0.0, 0.0, x0, 30.0), 15.0);
        let mut front = quad(q(0.0, 0.0, 0.0), q(40.0, 0.0, 0.0), q(40.0, 0.0, 8.5), q(0.0, 0.0, 8.5));
        front.extend(quad(q(0.0, 0.0, 8.5), q(x0, 0.0, 8.5), q(x0, 0.0, 15.0), q(0.0, 0.0, 15.0)));
        let mut back = quad(q(0.0, 30.0, 0.0), q(0.0, 30.0, 10.0), q(40.0, 30.0, 10.0), q(40.0, 30.0, 0.0));
        back.extend(quad(q(0.0, 30.0, 10.0), q(0.0, 30.0, 15.0), q(x0, 30.0, 15.0), q(x0, 30.0, 10.0)));
        if x1 < 40.0 {
            towers.extend(cap(&rect(x1, 0.0, 40.0, 30.0), 15.0));
            front.extend(quad(q(x1, 0.0, 8.5), q(40.0, 0.0, 8.5), q(40.0, 0.0, 15.0), q(x1, 0.0, 15.0)));
            back.extend(quad(q(x1, 30.0, 10.0), q(x1, 30.0, 15.0), q(40.0, 30.0, 15.0), q(40.0, 30.0, 10.0)));
        }
        m.add(plane([0.0, 0.0, 1.0]), towers);
        m.add(plane([0.0, -1.0, 0.0]), front);
        m.add(plane([0.0, 1.0, 0.0]), back);
        let s = std::f64::consts::FRAC_1_SQRT_2;
        m.add(plane([0.0, -s, s]), quad(q(x0, 0.0, 8.5), q(x1, 0.0, 8.5), q(x1, w, 10.0), q(x0, w, 10.0)));
        m.add(plane([1.0, 0.0, 0.0]), fan(vec![q(x0, 0.0, 8.5), q(x0, w, 10.0), q(x0, 30.0, 10.0), q(x0, 30.0, 15.0), q(x0, 0.0, 15.0)]));
        m.add(plane([-1.0, 0.0, 0.0]), fan(vec![q(0.0, 0.0, 0.0), q(0.0, 0.0, 15.0), q(0.0, 30.0, 15.0), q(0.0, 30.0, 0.0)]));
        if x1 < 40.0 {
            m.add(plane([-1.0, 0.0, 0.0]), fan(vec![q(x1, 0.0, 8.5), q(x1, 0.0, 15.0), q(x1, 30.0, 15.0), q(x1, 30.0, 10.0), q(x1, w, 10.0)]));
            m.add(plane([1.0, 0.0, 0.0]), fan(vec![q(40.0, 0.0, 0.0), q(40.0, 30.0, 0.0), q(40.0, 30.0, 15.0), q(40.0, 0.0, 15.0)]));
        } else {
            m.add(plane([1.0, 0.0, 0.0]), fan(vec![q(40.0, 0.0, 0.0), q(40.0, 30.0, 0.0), q(40.0, 30.0, 10.0), q(40.0, w, 10.0), q(40.0, 0.0, 8.5)]));
        }
        m.add(plane([0.0, 0.0, -1.0]), cap_down(&rect(0.0, 0.0, 40.0, 30.0), 0.0));
        m
    }

    /// Where a built file's cutting moves run, x from and to, at their
    /// deepest, below the stock's top.
    fn fed(built: &crate::build::Built) -> (f64, f64, f64) {
        built
            .interpreted
            .segments
            .iter()
            .filter(|s| !s.rapid)
            .flat_map(|s| [s.from, s.to])
            .fold((f64::INFINITY, f64::NEG_INFINITY, 0.0f64), |(lo, hi, deep), p| (lo.min(p[0]), hi.max(p[0]), deep.min(p[2])))
    }

    /// A bevel along one side of a block, end to end, with air past both
    /// ends: a tied chamfer cuts it to the model from one end to the other,
    /// its bit running right to the ends, and nothing of the rest of the
    /// rim, which stays sharp. If this fails, the chamfer goes round the
    /// whole block, or leaves the bevel short at the block's corners.
    #[test]
    fn a_chamfer_cuts_a_bevel_along_part_of_a_rim_and_nothing_else() {
        let part = side_bevelled(&[(0.0, 40.0)], 1.5);
        let bit = vee(90.0, 6.0);
        let (_, shapes, built) = chamfered(&part, 10.0, bit.clone());
        let built = built.unwrap_or_else(|e| panic!("{e:?}"));
        let edges: Vec<&Found> = shapes.iter().map(|(_, f)| f).filter(|f| shaped(f)).collect();
        assert_eq!(edges.len(), 1);
        let (gouge, off) = carved(&part, &built, &bit, 10.0, &edges);
        assert!(gouge < 0.02, "{gouge}");
        assert!(off < 0.05, "{off}");
        // From end to end of the side, the part placed at (10, 10), and
        // nowhere past it: no move beside another side.
        let (lo, hi, _) = fed(&built);
        assert!((lo - 10.0).abs() < 0.02 && (hi - 50.0).abs() < 0.02, "{lo} {hi}");
        assert!(built.interpreted.segments.iter().filter(|s| !s.rapid).all(|s| s.from[1] < 10.0 && s.to[1] < 10.0));
        assert!(!built.warnings.iter().any(|w| w.contains("left at")), "{:?}", built.warnings);
        // Said as along part of the outline.
        assert!(built.before.iter().any(|b| b.contains(", along part of it,")), "{:?}", built.before);
    }

    /// The same bevel along the middle of a side with the part turned: the
    /// chamfer is built, cuts it to the model without a gouge and says what
    /// is left at its ends. If this fails, a turned part's bevel along part
    /// of its rim is not found, or is cut past its ends.
    #[test]
    fn a_chamfer_along_part_of_a_rim_of_a_turned_part_cuts_its_bevel() {
        let part = side_bevelled(&[(10.0, 30.0)], 1.5);
        let bit = vee(90.0, 6.0);
        for turn in [60.0, 311.0] {
            let (_, shapes, built) = chamfered_turned(&part, 10.0, bit.clone(), turn);
            let built = built.unwrap_or_else(|e| panic!("turned {turn}: {e:?}"));
            let edges: Vec<&Found> = shapes.iter().map(|(_, f)| f).filter(|f| shaped(f)).collect();
            assert_eq!(edges.len(), 1, "turned {turn}");
            let (gouge, off) = carved_turned(&part, &built, &bit, 10.0, &edges, turn);
            assert!(gouge < 0.02, "turned {turn}: {gouge}");
            assert!(off < 0.05, "turned {turn}: {off}");
            assert!(built.warnings.iter().any(|w| w.contains("is left at its ends")), "turned {turn}: {:?}", built.warnings);
        }
    }

    /// An edge whose stretch does not lie on its outline, as only a file
    /// changed by hand could hold: the chamfer is refused, saying so. If this
    /// fails, the chamfer cuts the edge all the way round, the rim the part
    /// has sharp with it.
    #[test]
    fn a_chamfer_on_an_edge_whose_stretch_is_off_its_outline_is_refused() {
        let bit = vee(90.0, 6.0);
        let (mut project, shapes, built) = chamfered(&side_bevelled(&[(10.0, 30.0)], 1.5), 10.0, bit);
        assert!(built.is_ok(), "{built:?}");
        let id = shapes.iter().find(|(_, f)| f.feature.edge.is_some_and(|e| e.along.is_some())).unwrap().0;
        let region = project.design.as_mut().unwrap().regions.iter_mut().find(|r| r.id == id).unwrap();
        let n = region.outer.len() as f64;
        region.feature.as_mut().unwrap().edge.as_mut().unwrap().along = Some(crate::project::Along { from: n + 1.0, to: 1.0 });
        let errors = crate::build::build(&project, "m-chamfer", crate::build::Part::Pocket).unwrap_err();
        assert_eq!(errors, vec![format!("The stretch of shape {id} does not lie on its outline, so it cannot be cut along it.")]);
    }

    /// Two bevels mitred at a corner, both in one chamfer: each is cut to
    /// the model, and neither past its end into the other. If this fails,
    /// the bit cuts a notch at the corner where the bevels meet.
    #[test]
    fn a_chamfer_of_two_bevels_mitred_at_a_corner_cuts_each_to_the_model() {
        let part = cornered(Rimmed::Bevel(1.5), Rimmed::Bevel(1.0));
        let bit = vee(90.0, 6.0);
        for turn in [0.0, 213.0] {
            let (_, shapes, built) = chamfered_turned(&part, 10.0, bit.clone(), turn);
            let built = built.unwrap_or_else(|e| panic!("turned {turn}: {e:?}"));
            let edges: Vec<&Found> = shapes.iter().map(|(_, f)| f).filter(|f| shaped(f)).collect();
            assert_eq!(edges.len(), 2, "turned {turn}");
            let (gouge, off) = carved_turned(&part, &built, &bit, 10.0, &edges, turn);
            assert!(gouge < 0.02, "turned {turn}: {gouge}");
            assert!(off < 0.05, "turned {turn}: {off}");
        }
    }

    /// A bevel with air past one end and the rim sharp past the other, its
    /// outline stored the other way round, as a hand-edited file or a
    /// mirrored drawing could have it, its stretch the same: the file is
    /// the same, the bit stopping short at the sharp end alone and the
    /// warning of what is left there the same. If this fails, how far the
    /// bit stops short at one end is taken for the other's.
    #[test]
    fn a_chamfer_along_part_of_a_rim_is_the_same_whichever_way_its_outline_goes() {
        let bit = vee(90.0, 6.0);
        let (mut project, shapes, built) = chamfered(&side_bevelled(&[(0.0, 25.0)], 1.5), 10.0, bit);
        let built = built.unwrap_or_else(|e| panic!("{e:?}"));
        assert!(built.warnings.iter().any(|w| w.contains("is left at its end,")), "{:?}", built.warnings);
        let id = shapes.iter().find(|(_, f)| shaped(f)).unwrap().0;
        let region = project.design.as_mut().unwrap().regions.iter_mut().find(|r| r.id == id).unwrap();
        let n = region.outer.len() as f64;
        region.outer.reverse();
        // A place p on the ring is n - 1 - p on the ring reversed, and the
        // stretch goes forward from what was its end.
        let edge = region.feature.as_mut().unwrap().edge.as_mut().unwrap();
        let along = edge.along.unwrap();
        let back = |p: f64| (n - 1.0 - p).rem_euclid(n);
        edge.along = Some(crate::project::Along { from: back(along.to), to: back(along.from) });
        let again = crate::build::build(&project, "m-chamfer", crate::build::Part::Pocket).unwrap_or_else(|e| panic!("{e:?}"));
        assert_eq!(again.warnings, built.warnings);
        let (lo, hi, deep) = fed(&built);
        let (lo2, hi2, deep2) = fed(&again);
        assert!((lo - lo2).abs() < 1e-6 && (hi - hi2).abs() < 1e-6 && (deep - deep2).abs() < 1e-6, "{lo} {hi} {deep} / {lo2} {hi2} {deep2}");
    }

    /// A bevel along the middle of one side, the rim sharp past both ends:
    /// the bit stops short of each end, as far as it must so as not to cut
    /// the sharp rim, and the file says how much of the bevel is left there.
    /// If this fails, the chamfer cuts a notch into the rim the model has
    /// sharp past the ends of its bevel.
    #[test]
    fn a_chamfer_stops_short_of_a_sharp_rim_past_the_ends_of_its_bevel() {
        let part = side_bevelled(&[(10.0, 30.0)], 1.5);
        let bit = vee(90.0, 6.0);
        let (_, shapes, built) = chamfered(&part, 10.0, bit.clone());
        let built = built.unwrap_or_else(|e| panic!("{e:?}"));
        let edges: Vec<&Found> = shapes.iter().map(|(_, f)| f).filter(|f| shaped(f)).collect();
        let (gouge, off) = carved(&part, &built, &bit, 10.0, &edges);
        assert!(gouge < 0.02, "{gouge}");
        assert!(off < 0.05, "{off}");
        let (lo, hi, _) = fed(&built);
        assert!(lo > 20.5 && hi < 39.5 && lo < 25.0 && hi > 35.0, "{lo} {hi}");
        let id = shapes.iter().find(|(_, f)| shaped(f)).unwrap().0;
        let said = built.warnings.iter().find(|w| w.contains("is left at its ends")).unwrap_or_else(|| panic!("{:?}", built.warnings));
        assert!(said.contains(&format!("of the bevel of shape {id} is left at its ends, up to ")), "{said}");
        assert!(said.ends_with("the bit stops short so as not to cut into the part past the end of the bevel."), "{said}");
    }

    /// A bevel between two towers that stand higher past its ends: a narrow
    /// bit stops short of each tower, cutting neither, and says what it
    /// leaves; one too wide to run anywhere along it without cutting a tower
    /// is refused. If this fails, the bit's cone cuts into the towers' walls.
    #[test]
    fn a_chamfer_stops_short_of_a_higher_wall_past_its_ends_or_is_refused() {
        let part = towered(15.0, 25.0);
        let bit = vee(90.0, 6.0);
        let (_, shapes, built) = chamfered(&part, 15.0, bit.clone());
        let built = built.unwrap_or_else(|e| panic!("{e:?}"));
        let edges: Vec<&Found> = shapes.iter().map(|(_, f)| f).filter(|f| shaped(f)).collect();
        assert_eq!(edges.len(), 1, "{:?}", shapes);
        assert!(edges[0].feature.edge.unwrap().along.is_some());
        let (gouge, _) = carved(&part, &built, &bit, 15.0, &edges);
        assert!(gouge < 0.02, "{gouge}");
        let (lo, hi, _) = fed(&built);
        assert!(lo > 25.5 && hi < 34.5, "{lo} {hi}");
        assert!(built.warnings.iter().any(|w| w.contains("is left at its ends")), "{:?}", built.warnings);
        // As wide as the towers are apart: refused.
        let (_, _, built) = chamfered(&part, 15.0, vee(90.0, 24.0));
        let said = built.unwrap_err();
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].starts_with("Along shape ") && said[0].contains("would cut into the part past the ends of its bevel, wherever it ran: choose a bit no more than "), "{said:?}");
    }

    /// A bevel along part of a rim with a width typed for it, wider and
    /// narrower: the bit cuts the band as typed, along the stretch alone.
    /// If this fails, a typed width is lost on an edge along part of a rim.
    #[test]
    fn a_width_typed_for_a_bevel_along_part_of_a_rim_is_cut() {
        let part = side_bevelled(&[(0.0, 40.0)], 1.5);
        let bit = vee(90.0, 6.0);
        let (mut project, shapes, built) = chamfered(&part, 10.0, bit.clone());
        let (_, _, deep) = fed(&built.unwrap());
        let id = shapes.iter().find(|(_, f)| shaped(f)).unwrap().0;
        for (typed, deeper) in [(2.0, true), (1.0, false)] {
            let step = &mut project.steps[0];
            step.from_model.as_mut().unwrap().widths = [(id, typed)].into_iter().collect();
            let built = crate::build::build(&project, "m-chamfer", crate::build::Part::Pocket).unwrap_or_else(|e| panic!("{typed}: {e:?}"));
            let (lo, hi, d) = fed(&built);
            assert!((lo - 10.0).abs() < 0.02 && (hi - 50.0).abs() < 0.02, "{typed}: {lo} {hi}");
            // A bevel 0.5 wider or narrower at 45° goes 0.5 deeper or less deep.
            assert!(((d - deep).abs() - 0.5).abs() < 0.02 && (d < deep) == deeper, "{typed}: {d} {deep}");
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
            let edges: Vec<&Found> = shapes.iter().map(|(_, f)| f).filter(|f| shaped(f)).collect();
            assert_eq!(edges.len(), 1);
            let (gouge, off) = carved(&boss, &built, &bit, 10.0, &edges);
            assert!(gouge < 0.03 && off < 0.05, "{tip:?}: {gouge} {off}");
            assert!(!built.warnings.iter().any(|w| w.contains("left in its corners")), "{:?}", built.warnings);
            let mouth = pocket_with_a_rounded_mouth(1.5, 8);
            let bit = rounder(1.5, tip);
            let (_, shapes, built) = chamfered(&mouth, 10.0, bit.clone());
            let built = built.unwrap_or_else(|e| panic!("{tip:?}: {e:?}"));
            let edges: Vec<&Found> = shapes.iter().map(|(_, f)| f).filter(|f| shaped(f)).collect();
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
    /// area and how much material, as a pocket says what it leaves; round the
    /// block's outside, nothing is left and nothing said. If this fails,
    /// material stands in the corners of a chamfered pocket without a word.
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
        let edges: Vec<&Found> = shapes.iter().map(|(_, f)| f).filter(|f| shaped(f)).collect();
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
        assert_eq!(found.notes, [sloped_note(1, 1, 1, true)]);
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
        assert_eq!(found.notes, [sloped_note(4, 0, 1, true)]);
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
            assert_eq!(found.notes, [sloped_note(1, 0, 1, true)], "{dome}");
            // One surface, a disc, from its foot on the boss to its top.
            let surfaces: Vec<&Found> = found.shapes.iter().filter(|f| f.feature.kind == FeatureKind::Surface).collect();
            assert_eq!(surfaces.len(), 1, "{dome}");
            let s = surfaces[0];
            // But for the pin-hole its rings leave at its top, a thousandth
            // round.
            assert!(s.region.holes.iter().all(|h| area(h) < 1e-4), "{dome}: {:?}", s.region.holes.len());
            // The plate's corner at -20, -20 is placed at the stock's corner.
            assert!(s.region.contains([20.5, 20.0]) && s.region.contains([27.5, 20.0]) && !s.region.contains([28.5, 20.0]), "{dome}");
            let top = if dome { 22.0 } else { 18.0 };
            assert!((s.feature.top.unwrap() - top).abs() < 1e-6 && (s.feature.floor - 14.0).abs() < 1e-6, "{dome}: {:?}", s.feature);
        }
    }

    /// A block with a bevel round its top and a pocket with a bevel round
    /// its mouth, their feet at one height, as `features_with` writes them:
    /// one key, the second with its number. The block's bevel taken off in
    /// the file: the pocket's bevel is the pocket's, and the block's is the
    /// block's top edge, now sharp, a plain edge on its rim, whatever the
    /// numbers of their keys. If this fails, the step that shaped the
    /// block's outside shapes the pocket's mouth.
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
                .filter(|(_, f)| shaped(f))
                .map(|(i, f)| (i, f.feature.edge.unwrap().side, f.feature.key.clone()))
                .collect()
        };
        let (old_edges, new_edges) = (edges(&was), edges(&now));
        assert_eq!(old_edges.len(), 2);
        assert!(old_edges.iter().any(|(_, _, k)| k.ends_with("#2")), "{old_edges:?}");
        assert_eq!(new_edges.len(), 1);
        // The block's top edge, sharp in the new file: a plain edge on the
        // rim the bevel was cut into.
        let sharp = now.iter().position(|f| f.feature.key.ends_with("/plain-out")).expect("the block's sharp top edge");
        let old: Vec<_> = was.iter().map(|f| (f.region.clone(), f.feature.clone())).collect();
        let found = crate::matching::match_features(&old, &now);
        for (i, side, _) in &old_edges {
            let expected = if *side == Side::Inside { new_edges[0].0 } else { sharp };
            assert_eq!(found[*i], Some(expected), "{side:?}");
        }
    }

    /// The triangles of a flat face given by its corners in order, fanned
    /// from the first: of a face whose corners all see the first.
    fn fan(corners: &[P3]) -> Vec<Triangle> {
        (1..corners.len() - 1).map(|i| [corners[0], corners[i], corners[i + 1]]).collect()
    }

    /// Where a plain edge's ring lies: its corners' least and most distance
    /// from a point.
    fn reach_of(e: &Found, from: Point) -> (f64, f64) {
        e.region.outer.iter().fold((f64::INFINITY, 0.0f64), |(l, h), p| (l.min(distance(*p, from)), h.max(distance(*p, from))))
    }

    /// A round plate of radius 20 and 10 thick, with a plain round hole of
    /// radius `hole` right through its middle.
    fn round_plate_with_hole(hole: f64) -> Made {
        let (plate, narrow) = (circle(0.0, 0.0, 20.0, 64), circle(0.0, 0.0, hole, 64));
        let mut m = Made::default();
        m.add(round(FaceKind::Cylinder, [0.0, 0.0, 1.0], [0.0, 0.0, 0.0], 20.0), band(&plate, 10.0, &plate, 0.0));
        m.add(plane([0.0, 0.0, 1.0]), band(&plate, 10.0, &narrow, 10.0));
        m.add(
            PartFace {
                reversed: true,
                ..round(FaceKind::Cylinder, [0.0, 0.0, 1.0], [0.0, 0.0, 0.0], hole)
            },
            band(&narrow, 10.0, &narrow, 0.0),
        );
        m.add(plane([0.0, 0.0, -1.0]), inside_out(&band(&plate, 0.0, &narrow, 0.0)));
        m
    }

    /// A plain plate with a round hole right through: two plain edges, one
    /// inside round the hole's rim and one outside round the plate's top,
    /// both at the plate's top, of no width, their rings the hole's and the
    /// plate's circles. If this fails, a sharp rim the owner would bevel is
    /// not offered, or offered on the wrong side of its line.
    #[test]
    fn a_plain_hole_and_a_plain_plate_have_plain_edges() {
        let found = round_plate_with_hole(3.0).found(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0));
        assert_eq!(found.notes, Vec::<String>::new());
        assert!(edges_of(&found.shapes).is_empty());
        let plain = plain_of(&found.shapes);
        assert_eq!(plain.len(), 2, "{plain:?}");
        let side = |s: Side| *plain.iter().find(|e| e.feature.edge.unwrap().side == s).unwrap();
        let (inside, outside) = (side(Side::Inside), side(Side::Outside));
        for (e, radius) in [(inside, 3.0), (outside, 20.0)] {
            let (near, far) = reach_of(e, [20.0, 20.0]);
            assert!((near - radius).abs() < 0.01 && (far - radius).abs() < 0.01, "{radius}: {near} {far}");
            assert_eq!((e.feature.top, e.feature.floor), (Some(10.0), 10.0));
            assert_eq!(
                e.feature.edge.unwrap(),
                EdgeShape {
                    side: e.feature.edge.unwrap().side,
                    width: 0.0,
                    angle: None,
                    radius: None,
                    along: None,
                }
            );
            e.feature.validate().unwrap();
        }
        assert_eq!(inside.feature.key, "edge@0.00,0.00,10.00/plain-in");
        assert_eq!(outside.feature.key, "edge@0.00,0.00,10.00/plain-out");
        // The hole is the hole still, and comes before its rim.
        let hole = found.shapes.iter().position(|f| f.feature.hole.is_some_and(|h| h.diameter == 6.0)).unwrap();
        let rim = found.shapes.iter().position(|f| f.feature.key == inside.feature.key).unwrap();
        assert!(hole < rim, "{hole} {rim}");
        // As the page gets it.
        assert_eq!(
            serde_json::to_value(&inside.feature).unwrap(),
            serde_json::json!({"model": 1, "key": "edge@0.00,0.00,10.00/plain-in", "kind": "edge", "top": 10.0, "floor": 10.0, "edge": {"side": "inside", "width": 0.0}})
        );
    }

    /// A plate 40 by 20 by 10 with a hole countersunk 90° from 12 across down
    /// to 6, and a plain hole 4 across, both blind to 4.
    fn countersunk_and_plain() -> Made {
        let n = 64;
        // The square round each hole, 20 a side, a point on it at each
        // angle a point of the hole's circle is at.
        let square = |cx: f64| -> Vec<Point> {
            (0..n)
                .map(|k| {
                    let a = k as f64 / n as f64 * std::f64::consts::TAU;
                    let (c, s) = (a.cos(), a.sin());
                    let m = c.abs().max(s.abs());
                    [cx + 10.0 * c / m, 10.0 + 10.0 * s / m]
                })
                .collect()
        };
        let (sink, narrow, plain) = (circle(10.0, 10.0, 6.0, n), circle(10.0, 10.0, 3.0, n), circle(30.0, 10.0, 2.0, n));
        let mut m = Made::default();
        let mut top = band(&square(10.0), 10.0, &sink, 10.0);
        top.extend(band(&square(30.0), 10.0, &plain, 10.0));
        m.add(plane([0.0, 0.0, 1.0]), top);
        m.add(
            PartFace {
                semi_angle: Some(45f64.to_radians()),
                reversed: true,
                ..round(FaceKind::Cone, [0.0, 0.0, 1.0], [10.0, 10.0, 7.0], 3.0)
            },
            band(&sink, 10.0, &narrow, 7.0),
        );
        for (ring, at, top) in [(&narrow, [10.0, 10.0], 7.0), (&plain, [30.0, 10.0], 10.0)] {
            let r = distance(ring[0], at);
            m.add(
                PartFace {
                    reversed: true,
                    ..round(FaceKind::Cylinder, [0.0, 0.0, 1.0], [at[0], at[1], 0.0], r)
                },
                band(ring, top, ring, 4.0),
            );
            m.add(plane([0.0, 0.0, 1.0]), cap(ring, 4.0));
        }
        let outer = rect(0.0, 0.0, 40.0, 20.0);
        m.sides(&outer, 10.0, &outer, 0.0, |k| side_normal(k, 0.0, false));
        m.add(plane([0.0, 0.0, -1.0]), cap_down(&outer, 0.0));
        m
    }

    /// A countersunk hole beside a plain one: the countersink keeps its one
    /// bevel and has no plain edge, at its top nor where its cone meets its
    /// hole's wall; the plain hole has one, round its rim; and the plate's
    /// top edge one. If this fails, a countersunk hole is offered twice, as
    /// a bevel and as a sharp rim, and a chamfer on the second cuts a
    /// countersink over the countersink.
    #[test]
    fn a_countersunk_hole_has_its_bevel_and_no_plain_edge() {
        let found = countersunk_and_plain().found(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0));
        assert_eq!(found.notes, [sloped_note(1, 1, 1, true)]);
        let edges = edges_of(&found.shapes);
        assert_eq!(edges.len(), 1);
        let sink = edges[0].feature.edge.unwrap();
        assert_eq!((sink.side, sink.width), (Side::Inside, 3.0));
        assert_eq!(reach_of(edges[0], [10.0, 10.0]).1.round(), 3.0);
        let plain = plain_of(&found.shapes);
        assert_eq!(plain.len(), 2, "{plain:?}");
        for e in &plain {
            assert_eq!((e.feature.top, e.feature.floor), (Some(10.0), 10.0));
            match e.feature.edge.unwrap().side {
                Side::Inside => {
                    let (near, far) = reach_of(e, [30.0, 10.0]);
                    assert!((near - 2.0).abs() < 0.01 && (far - 2.0).abs() < 0.01, "{near} {far}");
                }
                _ => assert!((area(&e.region.outer) - 800.0).abs() < 1e-6),
            }
        }
        // Nothing round the countersunk hole is plain.
        assert!(plain.iter().all(|e| !e.region.contains([10.0, 10.0]) || e.feature.edge.unwrap().side == Side::Outside));
    }

    /// A plate 40 by 30 by 10 with a pocket 20 by 14 down to 6, and in it an
    /// island 6 by 6 up to 8, all sharp.
    fn pocket_with_an_island() -> Made {
        let (plate, pocket, island) = (rect(0.0, 0.0, 40.0, 30.0), rect(10.0, 8.0, 30.0, 22.0), rect(17.0, 12.0, 23.0, 18.0));
        let mut m = Made::default();
        m.add(plane([0.0, 0.0, 1.0]), band(&plate, 10.0, &pocket, 10.0));
        m.sides(&pocket, 10.0, &pocket, 6.0, |k| side_normal(k, 0.0, true));
        m.add(plane([0.0, 0.0, 1.0]), band(&pocket, 6.0, &island, 6.0));
        m.sides(&island, 8.0, &island, 6.0, |k| side_normal(k, 0.0, false));
        m.add(plane([0.0, 0.0, 1.0]), cap(&island, 8.0));
        m.sides(&plate, 10.0, &plate, 0.0, |k| side_normal(k, 0.0, false));
        m.add(plane([0.0, 0.0, -1.0]), cap_down(&plate, 0.0));
        m
    }

    /// The plain edges of a part, each by its side, its height and the area
    /// of its ring, the largest first.
    fn plain_said(found: &[Found]) -> Vec<(Side, f64, f64)> {
        plain_of(found)
            .iter()
            .map(|e| (e.feature.edge.unwrap().side, e.feature.floor, (area(&e.region.outer) * 1e6).round() / 1e6))
            .collect()
    }

    /// A pocket with an island in it: the pocket's rim an inside plain edge
    /// at the plate's top, the island's top an outside one at its own
    /// height, the plate's top edge an outside one; and nothing at the foot
    /// of the walls, on the pocket's floor. If this fails, a chamfer is
    /// offered along a concave corner, into the floor, or round the island
    /// at the plate's height.
    #[test]
    fn a_pocket_with_an_island_has_plain_edges_round_its_rim_and_the_islands_top() {
        let found = pocket_with_an_island().found(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0));
        assert_eq!(found.notes, Vec::<String>::new());
        assert!(edges_of(&found.shapes).is_empty());
        assert_eq!(
            plain_said(&found.shapes),
            [(Side::Outside, 10.0, 1200.0), (Side::Inside, 10.0, 280.0), (Side::Outside, 8.0, 36.0)]
        );
        // Each a shape the file takes.
        for e in plain_of(&found.shapes) {
            e.feature.validate().unwrap();
        }
    }

    /// A square plate 30 by 30 whose top is at 10 left of its middle and at
    /// 6 right of it, a riser between them, and a round hole 6 across in its
    /// middle across the riser, blind to 2.
    fn hole_across_a_step() -> Made {
        let n = 64;
        let c = [15.0, 15.0];
        let square: Vec<Point> = (0..n)
            .map(|k| {
                let a = k as f64 / n as f64 * std::f64::consts::TAU;
                let (co, si) = (a.cos(), a.sin());
                let m = co.abs().max(si.abs());
                [c[0] + 15.0 * co / m, c[1] + 15.0 * si / m]
            })
            .collect();
        let hole = circle(c[0], c[1], 3.0, n);
        // A piece of the ring from 90° to 270° round is left of the riser.
        let height = |k: usize| if (n / 4..3 * n / 4).contains(&k) { 10.0 } else { 6.0 };
        let at = |p: Point, z: f64| [p[0], p[1], z];
        let mut m = Made::default();
        for high in [true, false] {
            let ts: Vec<Triangle> = (0..n)
                .filter(|&k| (height(k) == 10.0) == high)
                .flat_map(|k| {
                    let (j, z) = ((k + 1) % n, height(k));
                    [[at(square[k], z), at(square[j], z), at(hole[j], z)], [at(square[k], z), at(hole[j], z), at(hole[k], z)]]
                })
                .collect();
            m.add(plane([0.0, 0.0, 1.0]), ts);
        }
        let wall: Vec<Triangle> = (0..n)
            .flat_map(|k| {
                let (j, z) = ((k + 1) % n, height(k));
                [[at(hole[k], z), at(hole[j], z), at(hole[j], 2.0)], [at(hole[k], z), at(hole[j], 2.0), at(hole[k], 2.0)]]
            })
            .collect();
        m.add(
            PartFace {
                reversed: true,
                ..round(FaceKind::Cylinder, [0.0, 0.0, 1.0], [c[0], c[1], 0.0], 3.0)
            },
            wall,
        );
        m.add(plane([0.0, 0.0, 1.0]), cap(&hole, 2.0));
        let mut riser = fan(&[[15.0, 18.0, 6.0], [15.0, 30.0, 6.0], [15.0, 30.0, 10.0], [15.0, 18.0, 10.0]]);
        riser.extend(fan(&[[15.0, 0.0, 6.0], [15.0, 12.0, 6.0], [15.0, 12.0, 10.0], [15.0, 0.0, 10.0]]));
        m.add(plane([1.0, 0.0, 0.0]), riser);
        m.add(plane([-1.0, 0.0, 0.0]), fan(&[[0.0, 0.0, 0.0], [0.0, 30.0, 0.0], [0.0, 30.0, 10.0], [0.0, 0.0, 10.0]]));
        m.add(plane([1.0, 0.0, 0.0]), fan(&[[30.0, 0.0, 0.0], [30.0, 30.0, 0.0], [30.0, 30.0, 6.0], [30.0, 0.0, 6.0]]));
        for y in [0.0, 30.0] {
            let side = [[0.0, y, 0.0], [30.0, y, 0.0], [30.0, y, 6.0], [15.0, y, 6.0], [15.0, y, 10.0], [0.0, y, 10.0]];
            m.add(plane([0.0, if y == 0.0 { -1.0 } else { 1.0 }, 0.0]), fan(&side));
        }
        m.add(plane([0.0, 0.0, -1.0]), cap_down(&rect(0.0, 0.0, 30.0, 30.0), 0.0));
        m
    }

    /// A hole across a step between two levels: its rim is at 10 round one
    /// half and at 6 round the other, no ring, and no plain edge of its own,
    /// nor any at 6, where the lower level's edge runs out against the
    /// riser. The upper level's top edge, sharp all round, its half of the
    /// hole's rim among it, is one. If this fails, a chamfer is offered
    /// round a rim at one height that is at two.
    #[test]
    fn a_hole_across_a_step_has_no_plain_edge_of_its_own() {
        let found = hole_across_a_step().found(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0));
        let plain = plain_of(&found.shapes);
        assert!(plain.iter().all(|e| e.feature.edge.unwrap().side == Side::Outside), "{plain:?}");
        assert!(plain.iter().all(|e| e.feature.floor == 10.0), "{plain:?}");
        assert_eq!(plain.len(), 1, "{plain:?}");
        // The upper level, half of it, less half the hole.
        let upper = 15.0 * 30.0 - area(&circle(15.0, 15.0, 3.0, 64)) / 2.0;
        assert!((area(&plain[0].region.outer) - upper).abs() < 1e-6, "{}", area(&plain[0].region.outer));
    }

    /// A plate 40 by 30 by 10 with a rebate along one side, open to three:
    /// from x = 30 on, its top at 6.
    fn rebate_open_to_the_side() -> Made {
        let mut m = Made::default();
        m.add(plane([0.0, 0.0, 1.0]), cap(&rect(0.0, 0.0, 30.0, 30.0), 10.0));
        m.add(plane([0.0, 0.0, 1.0]), cap(&rect(30.0, 0.0, 40.0, 30.0), 6.0));
        m.add(plane([1.0, 0.0, 0.0]), fan(&[[30.0, 0.0, 6.0], [30.0, 30.0, 6.0], [30.0, 30.0, 10.0], [30.0, 0.0, 10.0]]));
        m.add(plane([-1.0, 0.0, 0.0]), fan(&[[0.0, 0.0, 0.0], [0.0, 30.0, 0.0], [0.0, 30.0, 10.0], [0.0, 0.0, 10.0]]));
        m.add(plane([1.0, 0.0, 0.0]), fan(&[[40.0, 0.0, 0.0], [40.0, 30.0, 0.0], [40.0, 30.0, 6.0], [40.0, 0.0, 6.0]]));
        for y in [0.0, 30.0] {
            let side = [[0.0, y, 0.0], [40.0, y, 0.0], [40.0, y, 6.0], [30.0, y, 6.0], [30.0, y, 10.0], [0.0, y, 10.0]];
            m.add(plane([0.0, if y == 0.0 { -1.0 } else { 1.0 }, 0.0]), fan(&side));
        }
        m.add(plane([0.0, 0.0, -1.0]), cap_down(&rect(0.0, 0.0, 40.0, 30.0), 0.0));
        m
    }

    /// A rebate open to the side: its floor's edge, sharp, runs out against
    /// the riser at both ends, closes no ring and is no plain edge, nor is
    /// any stretch of it; the upper level's top edge, the riser's top among
    /// it, is one, round the upper level. If this fails, a chamfer is offered
    /// along three sides of a rebate as if it went round.
    #[test]
    fn a_rebate_open_to_the_side_has_no_plain_edge_along_it() {
        let found = rebate_open_to_the_side().found(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0));
        assert_eq!(found.notes, Vec::<String>::new());
        assert_eq!(plain_said(&found.shapes), [(Side::Outside, 10.0, 900.0)]);
    }

    /// The pocket with its island stood on its side in its file, placed with
    /// that side up, turned by 37° and lifted: the same plain edges, at
    /// heights lifted with the part, and the same keys wherever it is moved,
    /// turned or lifted, none alike. If this fails, a chamfer loses its
    /// plain edge when its part is turned or moved.
    #[test]
    fn plain_edges_keep_their_keys_when_the_part_is_moved_turned_and_lifted() {
        let part = pocket_with_an_island();
        for up in [Up::PlusZ, Up::PlusY, Up::MinusX, Up::MinusZ] {
            let file = part.laid(up);
            let keys: Vec<Vec<String>> = [(0.0, [0.0, 0.0], 0.0), (37.0, [12.0, 5.0], 0.0), (37.0, [3.0, 40.0], 2.5), (123.0, [7.0, 7.0], 1.0)]
                .iter()
                .map(|(turn, at, lift)| {
                    let found = file.found(&placing(up, *turn, *at, *lift));
                    assert_eq!(found.notes, Vec::<String>::new(), "{up:?} {turn}");
                    let said = plain_said(&found.shapes);
                    let heights: Vec<f64> = said.iter().map(|(_, z, _)| z - lift).collect();
                    assert_eq!(said.len(), 3, "{up:?} {turn}");
                    assert!(heights.iter().zip([10.0, 10.0, 8.0]).all(|(a, b)| (a - b).abs() < 1e-6), "{up:?} {turn} {heights:?}");
                    let mut keys: Vec<String> = plain_of(&found.shapes).iter().map(|e| e.feature.key.clone()).collect();
                    keys.sort();
                    keys
                })
                .collect();
            assert!(keys.iter().all(|k| *k == keys[0]), "{up:?} {keys:?}");
            assert!(keys[0].iter().all(|k| !k.contains('#')), "{keys:?}");
            if up == Up::PlusZ {
                assert_eq!(keys[0], ["edge@20.00,15.00,10.00/plain-in", "edge@20.00,15.00,10.00/plain-out", "edge@20.00,15.00,8.00/plain-out"]);
            }
        }
    }

    /// A plain hole's rim and the plate's top edge, written anew from the
    /// same file: each its own again. The hole countersunk in the new file:
    /// its plain rim is the countersink's bevel, and the bevel, sharp again,
    /// the plain rim; the plate's edge, plain in both, its own. If this
    /// fails, a chamfer tied to a sharp rim loses it when the owner
    /// chamfers the hole in the model, or keeps cutting a rim the model has
    /// bevelled as if it were sharp, as another shape.
    #[test]
    fn a_plain_edge_is_matched_again_and_to_the_bevel_on_its_rim() {
        let placed = placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0);
        let sharp = round_plate_with_hole(3.0).found(&placed).shapes;
        let sunk = {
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
            m.found(&placed).shapes
        };
        let old = |s: &[Found]| -> Vec<(Region, crate::project::Feature)> { s.iter().map(|f| (f.region.clone(), f.feature.clone())).collect() };
        let at = |s: &[Found], key: &str| s.iter().position(|f| f.feature.key.ends_with(key)).unwrap();
        // The same file: each shape its own.
        let again = crate::matching::match_features(&old(&sharp), &sharp);
        assert!(again.iter().enumerate().all(|(i, j)| *j == Some(i)), "{again:?}");
        // Sharp to countersunk, and back.
        let rim = at(&sharp, "/plain-in");
        let bevel = at(&sunk, "/w3.00");
        let found = crate::matching::match_features(&old(&sharp), &sunk);
        assert_eq!(found[rim], Some(bevel));
        assert_eq!(found[at(&sharp, "/plain-out")], Some(at(&sunk, "/plain-out")));
        let back = crate::matching::match_features(&old(&sunk), &sharp);
        assert_eq!(back[bevel], Some(rim));
        assert_eq!(back[at(&sunk, "/plain-out")], Some(at(&sharp, "/plain-out")));
        // Nothing found twice, and nothing lost of either but the bevel's slope, which the sharp rim has not.
        for (from, to, m) in [(&sharp, &sunk, &found), (&sunk, &sharp, &back)] {
            assert!(m.iter().zip(from.iter()).all(|(j, f)| j.is_some() || f.feature.kind == FeatureKind::Surface), "{from:?} {m:?}");
            let mut taken: Vec<usize> = m.iter().flatten().copied().collect();
            taken.sort();
            taken.dedup();
            assert_eq!(taken.len(), to.len().min(from.len()));
        }
    }

    /// A round plate of radius 20, `thick` thick, with a counterbore of
    /// radius 6 down to `thick - 3` and a hole of radius 3 right through.
    fn round_plate_with_counterbore(thick: f64) -> Made {
        let (plate, wide, narrow) = (circle(0.0, 0.0, 20.0, 64), circle(0.0, 0.0, 6.0, 64), circle(0.0, 0.0, 3.0, 64));
        let shelf = thick - 3.0;
        let mut m = Made::default();
        m.add(round(FaceKind::Cylinder, [0.0, 0.0, 1.0], [0.0, 0.0, 0.0], 20.0), band(&plate, thick, &plate, 0.0));
        m.add(plane([0.0, 0.0, 1.0]), band(&plate, thick, &wide, thick));
        m.add(PartFace { reversed: true, ..round(FaceKind::Cylinder, [0.0, 0.0, 1.0], [0.0, 0.0, 0.0], 6.0) }, band(&wide, thick, &wide, shelf));
        m.add(plane([0.0, 0.0, 1.0]), band(&wide, shelf, &narrow, shelf));
        m.add(PartFace { reversed: true, ..round(FaceKind::Cylinder, [0.0, 0.0, 1.0], [0.0, 0.0, 0.0], 3.0) }, band(&narrow, shelf, &narrow, 0.0));
        m.add(plane([0.0, 0.0, -1.0]), inside_out(&band(&plate, 0.0, &narrow, 0.0)));
        m
    }

    /// The shapes as old shapes of a project, with keys none of `now` has,
    /// so that they are matched by their outlines and heights alone.
    fn unkeyed(shapes: &[Found]) -> Vec<(Region, crate::project::Feature)> {
        shapes
            .iter()
            .enumerate()
            .map(|(i, f)| (f.region.clone(), crate::project::Feature { key: format!("old{i}"), ..f.feature.clone() }))
            .collect()
    }

    /// A plain hole's rim at the plate's top, the hole counterbored in the
    /// new file: the rim at the top is now the counterbore's, wider, and the
    /// hole's own rim is 3 lower, on the counterbore's floor. The old rim
    /// never follows the hole down to it: by its key it is the top rim,
    /// and by its outline alone it is lost, as a hole made twice as wide is.
    /// A part made 1 thicker on top: each plain edge is found again 1
    /// higher, by its outline. If this fails, a chamfer that bevelled the
    /// plate's top rim of a hole bevels it at the counterbore's floor.
    #[test]
    fn a_plain_rim_stays_at_its_height() {
        let placed = placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0);
        let was = round_plate_with_hole(3.0).found(&placed).shapes;
        let now = round_plate_with_counterbore(10.0).found(&placed).shapes;
        let rim = was.iter().position(|f| f.feature.key.ends_with("/plain-in")).unwrap();
        let at = |s: &[Found], height: f64, radius: f64| {
            s.iter()
                .position(|f| f.feature.key.contains("/plain-in") && f.feature.floor == height && reach_of(f, [20.0, 20.0]).1.round() == radius)
                .unwrap()
        };
        let old = |s: &[Found]| -> Vec<(Region, crate::project::Feature)> { s.iter().map(|f| (f.region.clone(), f.feature.clone())).collect() };
        assert_eq!(crate::matching::match_features(&old(&was), &now)[rim], Some(at(&now, 10.0, 6.0)));
        let by_outline = crate::matching::match_features(&unkeyed(&was), &now);
        assert_eq!(by_outline[rim], None, "{:?}", now[by_outline[rim].unwrap()].feature);
        assert_ne!(by_outline[rim], Some(at(&now, 7.0, 3.0)));
        // A part made 1 thicker on top, with no counterbore: by outline
        // alone, each plain edge 1 higher.
        let was = round_plate_with_counterbore(10.0).found(&placed).shapes;
        let now = round_plate_with_counterbore(11.0).found(&placed).shapes;
        let found = crate::matching::match_features(&unkeyed(&was), &now);
        for (i, f) in was.iter().enumerate().filter(|(_, f)| f.feature.edge.is_some_and(|e| is_plain(&e))) {
            let j = found[i].unwrap_or_else(|| panic!("{}", f.feature.key));
            assert_eq!((now[j].feature.floor - f.feature.floor, now[j].feature.edge.unwrap().side), (1.0, f.feature.edge.unwrap().side), "{}", f.feature.key);
            assert!((now[j].region.area() - f.region.area()).abs() < 1e-6);
        }
    }

    /// A round plate of radius 20 and 10 thick with a hole of radius 3
    /// right through, its mouth and its top edge each bevelled 1 wide at
    /// `angle` degrees off upright.
    fn shallow_bevels(angle: f64) -> Made {
        let drop = 1.0 / angle.to_radians().tan();
        let foot = 10.0 - drop;
        let [plate, rim, mouth, narrow] = [20.0, 19.0, 4.0, 3.0].map(|r| circle(0.0, 0.0, r, 64));
        let mut m = Made::default();
        m.add(plane([0.0, 0.0, 1.0]), band(&rim, 10.0, &mouth, 10.0));
        let cone = |axis: [f64; 3], radius: f64, reversed: bool| PartFace {
            semi_angle: Some(angle.to_radians()),
            reversed,
            ..round(FaceKind::Cone, axis, [0.0, 0.0, 10.0], radius)
        };
        m.add(cone([0.0, 0.0, -1.0], 19.0, false), band(&rim, 10.0, &plate, foot));
        m.add(cone([0.0, 0.0, 1.0], 4.0, true), band(&mouth, 10.0, &narrow, foot));
        m.add(round(FaceKind::Cylinder, [0.0, 0.0, 1.0], [0.0, 0.0, 0.0], 20.0), band(&plate, foot, &plate, 0.0));
        m.add(PartFace { reversed: true, ..round(FaceKind::Cylinder, [0.0, 0.0, 1.0], [0.0, 0.0, 0.0], 3.0) }, band(&narrow, foot, &narrow, 0.0));
        m.add(plane([0.0, 0.0, -1.0]), inside_out(&band(&plate, 0.0, &narrow, 0.0)));
        m
    }

    /// The edges, bevelled, rounded or plain, of each side.
    fn edges_by_side(found: &[Found]) -> (Vec<&Found>, Vec<&Found>) {
        let all: Vec<&Found> = found.iter().filter(|f| f.feature.kind == FeatureKind::Edge).collect();
        let of = |s: Side| all.iter().copied().filter(|f| f.feature.edge.unwrap().side == s).collect();
        (of(Side::Inside), of(Side::Outside))
    }

    /// Bevels 1 wide round a hole's mouth and a plate's top, 80, 85, 88 and
    /// 89.5 degrees off upright, all but level. At 80 each rim a bevel, and
    /// no plain edge at the wall's top under it. At 85 and 88 no bevel, as
    /// before plain edges were (a sloped face), and no plain edge: the top
    /// beside the wall rises 2 to 5 degrees. At 89.5, level within half a
    /// degree, one plain edge for each rim at the wall's top. Never two for
    /// one rim. If this fails, one rim is offered twice, a bevel and a sharp
    /// corner under it, or a corner under a slope as sharp.
    #[test]
    fn a_shallow_bevel_is_never_a_plain_edge_too() {
        let placed = placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0);
        for angle in [80.0, 85.0, 88.0, 89.5] {
            let found = shallow_bevels(angle).found(&placed);
            let (inside, outside) = edges_by_side(&found.shapes);
            let expected = match angle {
                80.0 => (2, 0),
                89.5 => (0, 2),
                _ => (0, 0),
            };
            assert_eq!((edges_of(&found.shapes).len(), plain_of(&found.shapes).len()), expected, "{angle}: {inside:?} {outside:?} {:?}", found.notes);
            assert!(inside.len() <= 1 && outside.len() <= 1, "{angle}: {inside:?} {outside:?}");
        }
    }

    /// A round plate with a plain hole, its top tilted by 1 or 2 degrees:
    /// its rims are not level, so no plain edge, nor a bevel. If this
    /// fails, a chamfer is run at one height round a rim that falls away
    /// under it.
    #[test]
    fn a_tilted_top_has_no_plain_edge() {
        for tilt in [1.0f64, 2.0] {
            let slope = tilt.to_radians().tan();
            let top = |p: Point| 10.0 + p[0] * slope;
            let [plate, narrow] = [20.0, 3.0].map(|r| circle(0.0, 0.0, r, 64));
            let at = |p: Point, z: f64| [p[0], p[1], z];
            let strip = |a: &[Point], za: &dyn Fn(Point) -> f64, b: &[Point], zb: &dyn Fn(Point) -> f64| -> Vec<Triangle> {
                (0..a.len())
                    .flat_map(|i| {
                        let j = (i + 1) % a.len();
                        [[at(a[i], za(a[i])), at(a[j], za(a[j])), at(b[j], zb(b[j]))], [at(a[i], za(a[i])), at(b[j], zb(b[j])), at(b[i], zb(b[i]))]]
                    })
                    .collect()
            };
            let zero = |_: Point| 0.0;
            let mut m = Made::default();
            let (s, c) = tilt.to_radians().sin_cos();
            m.add(plane([-s, 0.0, c]), strip(&plate, &top, &narrow, &top));
            m.add(round(FaceKind::Cylinder, [0.0, 0.0, 1.0], [0.0, 0.0, 0.0], 20.0), strip(&plate, &top, &plate, &zero));
            m.add(PartFace { reversed: true, ..round(FaceKind::Cylinder, [0.0, 0.0, 1.0], [0.0, 0.0, 0.0], 3.0) }, strip(&narrow, &top, &narrow, &zero));
            m.add(plane([0.0, 0.0, -1.0]), inside_out(&band(&plate, 0.0, &narrow, 0.0)));
            let found = m.found(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0));
            assert!(found.shapes.iter().all(|f| f.feature.kind != FeatureKind::Edge), "{tilt}: {:?}", edges_by_side(&found.shapes));
        }
    }

    /// A round plate of radius 20 and 10 thick with a hole of radius 3 right
    /// through, its top edge rounded to 2 and the hole's mouth to 1: two
    /// roundings and no plain edge, at the top of either rounding nor at its
    /// foot on the walls. And a pocket's mouth rounded, and a block's top:
    /// none either. If this fails, a rounded rim is offered as sharp too.
    #[test]
    fn a_rounded_rim_is_no_plain_edge() {
        let placed = placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0);
        let arc = |centre: f64, r: f64, sign: f64, low: f64| -> Vec<(Vec<Point>, f64)> {
            (0..=8)
                .map(|s| {
                    let t = s as f64 / 8.0 * std::f64::consts::FRAC_PI_2;
                    (circle(0.0, 0.0, centre + sign * r * t.sin(), 64), low + r * t.cos())
                })
                .collect()
        };
        // The top's, from 18 at 10 out to 20 at 8; the mouth's, from 4 at 10
        // in to 3 at 9.
        let (top, mouth) = (arc(18.0, 2.0, 1.0, 8.0), arc(4.0, 1.0, -1.0, 9.0));
        let mut m = Made::default();
        m.add(plane([0.0, 0.0, 1.0]), band(&top[0].0, 10.0, &mouth[0].0, 10.0));
        for (rings, axis_at, major, minor) in [(&top, 8.0, 18.0, 2.0), (&mouth, 9.0, 4.0, 1.0)] {
            let ts: Vec<Triangle> = if major > 10.0 {
                (0..8).rev().flat_map(|s| band(&rings[s + 1].0, rings[s + 1].1, &rings[s].0, rings[s].1)).collect()
            } else {
                (0..8).flat_map(|s| band(&rings[s].0, rings[s].1, &rings[s + 1].0, rings[s + 1].1)).collect()
            };
            m.add(PartFace { minor: Some(minor), ..round(FaceKind::Torus, [0.0, 0.0, 1.0], [0.0, 0.0, axis_at], major) }, ts);
        }
        let (plate, narrow) = (&top[8].0, &mouth[8].0);
        m.add(round(FaceKind::Cylinder, [0.0, 0.0, 1.0], [0.0, 0.0, 0.0], 20.0), band(plate, 8.0, plate, 0.0));
        m.add(PartFace { reversed: true, ..round(FaceKind::Cylinder, [0.0, 0.0, 1.0], [0.0, 0.0, 0.0], 3.0) }, band(narrow, 9.0, narrow, 0.0));
        m.add(plane([0.0, 0.0, -1.0]), inside_out(&band(plate, 0.0, narrow, 0.0)));
        let found = m.found(&placed);
        assert!(plain_of(&found.shapes).is_empty(), "{:?}", plain_of(&found.shapes));
        let roundings: Vec<(Side, Option<f64>)> = edges_of(&found.shapes).iter().map(|e| (e.feature.edge.unwrap().side, e.feature.edge.unwrap().radius)).collect();
        assert_eq!(roundings, [(Side::Outside, Some(2.0)), (Side::Inside, Some(1.0))], "{:?}", found.notes);
        // A pocket's mouth rounded: only the plate's top edge, square, is
        // plain. A block rounded all round its top: none.
        let found = pocket_with_a_rounded_mouth(1.5, 8).found(&placed);
        assert_eq!(plain_said(&found.shapes), [(Side::Outside, 10.0, 2400.0)]);
        assert!(plain_of(&rounded_block(2.0, 6).found(&placed).shapes).is_empty());
    }

    /// A plate with a plain hole, a block hung over the hole a little above
    /// the plate's top, not touching it: the hole's rim, under the block, is
    /// no plain edge, as a bit cannot come down to it; the plate's top edge
    /// and the block's top edge are; the block's foot, looking down, is not.
    /// If this fails, a chamfer is run down into what overhangs a rim.
    #[test]
    fn a_sharp_rim_under_an_overhang_is_no_plain_edge() {
        let mut m = round_plate_with_hole(3.0);
        let block = rect(-5.0, -5.0, 5.0, 5.0);
        m.sides(&block, 14.0, &block, 12.0, |k| side_normal(k, 0.0, false));
        m.add(plane([0.0, 0.0, 1.0]), cap(&block, 14.0));
        m.add(plane([0.0, 0.0, -1.0]), cap_down(&block, 12.0));
        let found = m.found(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0));
        let said: Vec<(Side, f64)> = plain_said(&found.shapes).iter().map(|(s, z, _)| (*s, *z)).collect();
        assert_eq!(said, [(Side::Outside, 10.0), (Side::Outside, 14.0)]);
        assert_eq!(plain_said(&found.shapes)[1].2, 100.0);
    }

    /// The pocket with its island turned upside down: the pocket opens
    /// downward, its rim and the island's top look down and are no plain
    /// edges; the plate's bottom, now its top, is one. A pocket whose walls
    /// are drafted by 2°: its rim is no plain edge, the plate's top edge
    /// is. If this fails, a chamfer is offered on an edge a bit cannot reach
    /// from above, or down a drafted wall.
    #[test]
    fn an_edge_looking_down_and_a_drafted_wall_have_no_plain_edge() {
        let found = pocket_with_an_island().laid(Up::MinusZ).found(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0));
        assert_eq!(plain_said(&found.shapes), [(Side::Outside, 10.0, 1200.0)]);
        let found = pocket(false, 2.0).found(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0));
        assert_eq!(plain_said(&found.shapes), [(Side::Outside, 10.0, 1200.0)]);
    }

    /// A square of `half` a side either way round `c`, a point on it at each
    /// angle a point of a circle of `n` points round `c` is at.
    fn square_round(c: Point, half: f64, n: usize) -> Vec<Point> {
        (0..n)
            .map(|k| {
                let a = k as f64 / n as f64 * std::f64::consts::TAU;
                let (co, si) = (a.cos(), a.sin());
                let m = co.abs().max(si.abs());
                [c[0] + half * co / m, c[1] + half * si / m]
            })
            .collect()
    }

    /// A square plate 30 a side and 10 thick round (20, 15), a square pocket
    /// 14 a side down to 6 in its middle, and in the pocket a round island of
    /// radius 5 up to the plate's top, a hole of radius 2 right through it:
    /// four plain edges at 10 round one centre, two outside and two inside.
    /// Each its own key, the second of each side's numbered, the larger
    /// first, the same wherever the part is put. If this fails, two rims are
    /// taken for one, or a chamfer tied to one goes to the other when the
    /// part is moved.
    #[test]
    fn plain_edges_of_one_centre_side_and_height_have_keys_of_their_own() {
        let n = 64;
        let c = [20.0, 15.0];
        let (plate, pocket) = (rect(5.0, 0.0, 35.0, 30.0), rect(13.0, 8.0, 27.0, 22.0));
        let (island, hole) = (circle(c[0], c[1], 5.0, n), circle(c[0], c[1], 2.0, n));
        let mut m = Made::default();
        m.add(plane([0.0, 0.0, 1.0]), band(&plate, 10.0, &pocket, 10.0));
        m.sides(&pocket, 10.0, &pocket, 6.0, |k| side_normal(k, 0.0, true));
        m.add(plane([0.0, 0.0, 1.0]), band(&square_round(c, 7.0, n), 6.0, &island, 6.0));
        m.add(round(FaceKind::Cylinder, [0.0, 0.0, 1.0], [c[0], c[1], 0.0], 5.0), band(&island, 10.0, &island, 6.0));
        m.add(plane([0.0, 0.0, 1.0]), band(&island, 10.0, &hole, 10.0));
        m.add(PartFace { reversed: true, ..round(FaceKind::Cylinder, [0.0, 0.0, 1.0], [c[0], c[1], 0.0], 2.0) }, band(&hole, 10.0, &hole, 0.0));
        m.sides(&plate, 10.0, &plate, 0.0, |k| side_normal(k, 0.0, false));
        m.add(plane([0.0, 0.0, -1.0]), inside_out(&band(&square_round(c, 15.0, n), 0.0, &hole, 0.0)));
        let keys = |turn: f64, at: [f64; 2]| -> Vec<(String, f64)> {
            let found = m.found(&placing(Up::PlusZ, turn, at, 0.0));
            plain_of(&found.shapes).iter().map(|e| (e.feature.key.clone(), (area(&e.region.outer) * 100.0).round() / 100.0)).collect()
        };
        let here = keys(0.0, [0.0, 0.0]);
        let names: Vec<&str> = here.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(
            names,
            ["edge@20.00,15.00,10.00/plain-out", "edge@20.00,15.00,10.00/plain-in", "edge@20.00,15.00,10.00/plain-out#2", "edge@20.00,15.00,10.00/plain-in#2"],
            "{here:?}"
        );
        assert!(here.windows(2).all(|w| w[0].1 > w[1].1), "{here:?}");
        assert_eq!(keys(37.0, [12.0, 5.0]).iter().map(|(k, _)| k.clone()).collect::<Vec<_>>(), names);
    }

    fn piece(from: Point, to: Point, air: Point) -> Piece {
        Piece { from, to, z: 10.0, air }
    }

    /// The four sides of a square from `a` to `b`, round counter-clockwise,
    /// each with its air outside the square, or inside it as `inside` says.
    fn square_pieces(a: Point, b: Point, inside: [bool; 4]) -> Vec<Piece> {
        let corners = [[a[0], a[1]], [b[0], a[1]], [b[0], b[1]], [a[0], b[1]]];
        let out = [[0.0, -1.0], [1.0, 0.0], [0.0, 1.0], [-1.0, 0.0]];
        (0..4)
            .map(|k| {
                let o = out[k];
                piece(corners[k], corners[(k + 1) % 4], if inside[k] { [-o[0], -o[1]] } else { o })
            })
            .collect()
    }

    /// Pieces round a square, all with their air outside: one ring, outside;
    /// all inside: one, inside. Two of them with their air outside and two
    /// inside: none. If this fails, a ring that is a rim on one side and a
    /// wall's foot on another is offered as one edge, to be cut on one side.
    #[test]
    fn a_ring_whose_pieces_disagree_on_its_side_is_none() {
        let sides = |inside: [bool; 4]| -> Vec<Side> { rings_of(&square_pieces([0.0, 0.0], [10.0, 10.0], inside)).iter().map(|e| e.edge.side).collect() };
        assert_eq!(sides([false; 4]), [Side::Outside]);
        assert_eq!(sides([true; 4]), [Side::Inside]);
        assert_eq!(sides([false, true, false, true]), []);
        assert_eq!(sides([false, false, false, true]), []);
    }

    /// Two squares touching at one corner, all their pieces sharp: four
    /// pieces meet there, and neither square is a ring, without a panic. A
    /// square one of whose corners is a hundredth of a micron off where its
    /// next piece begins: its pieces meet, and it is one ring. If this
    /// fails, a figure eight is offered as two rings that share a point, or
    /// a ring is lost to how its file rounds its corners.
    #[test]
    fn pieces_meet_at_corners_of_two_and_within_a_hair() {
        let mut pieces = square_pieces([0.0, 0.0], [10.0, 10.0], [false; 4]);
        pieces.extend(square_pieces([10.0, 10.0], [20.0, 20.0], [false; 4]));
        assert!(rings_of(&pieces).is_empty());
        let mut pieces = square_pieces([0.0, 0.0], [10.0, 10.0], [false; 4]);
        pieces[1].from = [10.0 + 1e-5, -1e-5];
        let rings = rings_of(&pieces);
        assert_eq!(rings.len(), 1);
        assert!((rings[0].region.area() - 100.0).abs() < 1e-3);
        // Apart by more than they may be: no ring.
        pieces[1].from = [10.0 + 1e-3, 0.0];
        assert!(rings_of(&pieces).is_empty());
    }
}
