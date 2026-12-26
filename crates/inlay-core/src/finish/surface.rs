//! What of a part is to be gone over, told by what the ball touches.
//!
//! # How the ball keeps off the part
//!
//! The path is laid with a ball larger by a clearance, its middle in the same
//! place, so the real ball is that far off the part in every direction, and
//! not only from below. Rounding to the file's thousandths and the straight
//! stretches between points then use up some of it, and a ball beside an
//! upright wall is off the wall's side and not held by its top.

use crate::finish::fence::Fence;
use crate::finish::kernel::{Kernel, Touch};
use crate::finish::passes::Asked;
use crate::geom::offset::offset;
use crate::geom::{boolean::union, distance, point_segment_distance, Point, Region};
use crate::model::{upright, Triangle};
use crate::toolpath::P3;

/// Two directions closer than this are one, radians. A face that lies level
/// within it is a floor.
const SAME_WAY: f64 = 1e-3;

/// How far off a region to keep out of the ball's axis stays, mm: more than
/// the file's thousandths move a point.
const OFF: f64 = 0.002;

/// With everything asked for, how far inside the bound a place must lie for
/// the ball to roll round an edge there, mm.
const WELL_INSIDE: f64 = 0.01;

/// A level strip counts as part of the curve round it where this much of its
/// edge or more is one with a slope of less than [`GENTLE_FOOT`].
const MOSTLY: f64 = 0.6;
const GENTLE_FOOT: f64 = 20.0;

/// The ball at rest over one place, clear of the part.
#[derive(Debug, Clone, Copy)]
pub struct Place {
    pub at: Point,
    /// The height of the real ball's tip.
    pub z: f64,
    /// From what is touched to the ball's middle, one long: of what is to be
    /// gone over where any of it is touched, and there of the steepest.
    pub normal: P3,
    /// True where the ball may be here and touches what is to be gone over.
    pub counts: bool,
}

impl Place {
    /// How the height changes on a way seen from above, one long.
    pub fn slope(&self, way: Point) -> f64 {
        -(self.normal[0] * way[0] + self.normal[1] * way[1]) / self.normal[2].max(1e-9)
    }
}

pub struct Surface<'a> {
    pub asked: &'a Asked<'a>,
    /// The part, for the real ball.
    pub real: Kernel,
    /// The part, for the ball larger by the clearance.
    wide: Kernel,
    /// For each triangle that is to be gone over, the way it faces, up.
    pub faces: Vec<Option<P3>>,
    /// The height of the part's lowest point.
    pub least: f64,
    keep_out: Fence,
    bound: Option<Fence>,
}

impl<'a> Surface<'a> {
    pub fn new(asked: &'a Asked<'a>) -> Option<Self> {
        let faces = match asked.everything {
            Some(_) => asked.part.iter().map(|t| facing(t).filter(|_| !upright(t))).collect(),
            None => sloped(asked),
        };
        Some(Self {
            asked,
            real: Kernel::new(asked.part, asked.radius)?,
            wide: Kernel::new(asked.part, asked.radius + asked.tolerance)?,
            faces,
            least: asked.part.iter().flatten().map(|p| p[2]).fold(f64::INFINITY, f64::min),
            keep_out: Fence::new(asked.keep_out),
            bound: asked.everything.map(Fence::new),
        })
    }

    pub fn look(&self, at: Point) -> Option<Place> {
        let rest = self.wide.lowest(at[0], at[1])?;
        let steepest = |touches: &mut dyn Iterator<Item = &Touch>| {
            touches.map(|t| t.toward).min_by(|a, b| a[2].total_cmp(&b[2]))
        };
        let held = steepest(&mut rest.touches.iter().filter(|t| self.wanted(t, at)));
        let z = rest.tip + self.asked.tolerance;
        Some(Place {
            at,
            z,
            normal: held.or_else(|| steepest(&mut rest.touches.iter()))?,
            counts: held.is_some() && self.may_be(at, z),
        })
    }

    /// The height of [`Surface::look`] alone, far below everything where
    /// there is nothing.
    pub fn height(&self, at: Point) -> f64 {
        self.wide.tip(at[0], at[1]).map_or(f64::NEG_INFINITY, |tip| tip + self.asked.tolerance)
    }

    /// True where a ball that stands beside a wall at this height touches it.
    pub fn beside(&self, tip: P3) -> bool {
        self.real.beside(tip, 2.0 * self.asked.tolerance)
    }

    /// True where the tip may be at all, the part apart.
    pub fn may_be(&self, at: Point, z: f64) -> bool {
        z >= self.asked.lowest && !self.kept_out(at)
    }

    pub fn kept_out(&self, at: Point) -> bool {
        self.keep_out.inside(at) || self.keep_out.near(at, OFF)
    }

    /// True inside a region to keep out of and more than `by` from its edge.
    pub fn deep_in_what_is_kept_out(&self, at: Point, by: f64) -> bool {
        self.keep_out.inside(at) && !self.keep_out.near(at, by)
    }

    /// True where a place seen from above is inside what everything is asked
    /// for in, or is not asked by where it is.
    pub fn in_bound(&self, at: Point) -> bool {
        self.bound.as_ref().is_none_or(|bound| bound.inside(at) || bound.near(at, OFF))
    }

    /// True where a place is inside what everything is asked for in, and not at
    /// its edge.
    pub fn well_inside(&self, at: Point) -> bool {
        self.bound.as_ref().is_some_and(|bound| bound.inside(at) && !bound.near(at, WELL_INSIDE))
    }

    /// True for a straight move of the real ball that keeps off the part and
    /// off what it is to keep out of.
    pub fn clear(&self, from: P3, to: P3) -> bool {
        from[2].min(to[2]) >= self.asked.lowest
            && self.real.deepest(from, to).is_none_or(|deepest| deepest.into <= 0.0)
            && !self.keep_out.met_by([from[0], from[1]], [to[0], to[1]])
    }

    fn wanted(&self, touch: &Touch, axis: Point) -> bool {
        let faces = touch.triangles.iter().filter_map(|&i| self.faces[i]);
        let on_a_face = between(touch.toward, faces);
        let Some(bound) = &self.bound else { return on_a_face };
        let at = [touch.at[0], touch.at[1]];
        if on_a_face {
            return self.in_bound(at);
        }
        // Round an edge down to an upright wall: inside the bound the wall
        // is gone over too, and at its rim it is the way out.
        [at, axis].into_iter().all(|p| bound.inside(p) && !bound.near(p, WELL_INSIDE))
    }
}

/// The way a triangle faces, up, or `None` for one of no size.
pub fn facing(triangle: &Triangle) -> Option<P3> {
    let [a, b, c] = triangle;
    let (u, v) = ([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [c[0] - a[0], c[1] - a[1], c[2] - a[2]]);
    let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    let long = dot(n, n).sqrt().copysign(n[2]);
    (long != 0.0).then(|| n.map(|v| v / long))
}

fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// True where a direction is one of the faces', or lies among them, as the
/// ball does that rolls over an edge or a corner where they meet. A ball
/// that rolls off the edge of the only one is not.
fn between(way: P3, faces: impl Iterator<Item = P3>) -> bool {
    // Two directions across `way`, square to one another.
    let least = (0..3).min_by(|&i, &j| way[i].abs().total_cmp(&way[j].abs())).unwrap_or(0);
    let mut e = [0.0; 3];
    e[least] = 1.0;
    let cross = |a: P3, b: P3| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let p = cross(way, e);
    let q = cross(way, p);
    let mut round = Vec::new();
    for face in faces {
        let (x, y) = (dot(face, p), dot(face, q));
        let across = cross(way, face);
        if dot(across, across) < SAME_WAY * SAME_WAY && dot(way, face) > 0.0 {
            return true;
        }
        round.push(y.atan2(x));
    }
    round.sort_by(f64::total_cmp);
    let Some((&first, &last)) = round.first().zip(round.last()) else { return false };
    let turn = std::f64::consts::PI;
    let widest = round.windows(2).map(|w| w[1] - w[0]).fold(first + 2.0 * turn - last, f64::max);
    widest <= turn + 0.01
}

/// For each triangle, the way it faces where it is asked for and slopes. A
/// level strip that is a facet of a curve, as at the top of a dome or along
/// the crest of a wave, slopes too.
fn sloped(asked: &Asked) -> Vec<Option<P3>> {
    let mut faces = vec![None; asked.part.len()];
    let mut level = Vec::new();
    let mut feet: Vec<(f64, Point, Point)> = Vec::new();
    for &i in asked.shapes {
        let Some((triangle, face)) = asked.part.get(i).and_then(|t| Some((t, facing(t)?))) else { continue };
        if face[2] >= SAME_WAY.cos() {
            level.push((triangle[0][2], i));
            continue;
        }
        if upright(triangle) {
            continue;
        }
        faces[i] = Some(face);
        if face[2] > GENTLE_FOOT.to_radians().cos() {
            for (a, b) in [(0, 1), (1, 2), (2, 0)].map(|(a, b)| (triangle[a], triangle[b])) {
                if (a[2] - b[2]).abs() < OFF / 2.0 {
                    feet.push((a[2], [a[0], a[1]], [b[0], b[1]]));
                }
            }
        }
    }
    level.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    level.dedup();
    feet.sort_by(|a, b| a.0.total_cmp(&b.0));
    for same in level.chunk_by(|a, b| b.0 - a.0 < OFF / 2.0) {
        let height = same[0].0;
        let start = feet.partition_point(|f| f.0 < height - OFF);
        let end = feet.partition_point(|f| f.0 <= height + OFF);
        if start == end {
            continue;
        }
        let seen = |i: usize| asked.part[i].map(|p| [p[0], p[1]]);
        let floors = union(&same.iter().map(|&(_, i)| Region::new(seen(i).to_vec())).collect::<Vec<_>>());
        let facets: Vec<Region> = floors.into_iter().filter(|f| is_facet(f, asked.radius, &feet[start..end])).collect();
        if facets.is_empty() {
            continue;
        }
        let fence = Fence::new(&facets);
        for &(_, i) in same {
            let [a, b, c] = seen(i);
            if fence.inside([(a[0] + b[0] + c[0]) / 3.0, (a[1] + b[1] + c[1]) / 3.0]) {
                faces[i] = Some([0.0, 0.0, 1.0]);
            }
        }
    }
    faces
}

/// True for a floor narrower than the ball's radius whose edge is mostly the
/// edge of gentle slopes.
fn is_facet(floor: &Region, radius: f64, feet: &[(f64, Point, Point)]) -> bool {
    if !offset(std::slice::from_ref(floor), -radius / 2.0).is_empty() {
        return false;
    }
    let (mut all, mut gentle) = (0.0, 0.0);
    for ring in floor.rings() {
        for (k, &a) in ring.iter().enumerate() {
            let b = ring[(k + 1) % ring.len()];
            let middle = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
            all += distance(a, b);
            if feet.iter().any(|&(_, p, q)| point_segment_distance(middle, p, q) < OFF) {
                gentle += distance(a, b);
            }
        }
    }
    gentle >= MOSTLY * all && all > 0.0
}
