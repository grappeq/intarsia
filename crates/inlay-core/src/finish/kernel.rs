//! How low a ball can go over a part before it touches it, and what it
//! touches there; and whether a straight move keeps off the part.
//!
//! The part is triangles in mm, Z up, as [`Model`] keeps them: placed in the
//! stock, with heights above the stock's bottom. The answers are in the same
//! place, and a height here is that of the ball's lowest point, its tip.
//! Nothing here knows of the stock, of a step or of how the material is
//! held, so a part turned to an angle is asked about in the same way.
//!
//! # What is on the way
//!
//! The tool comes from above and is as wide above the ball's middle as the
//! ball is. So whatever of the part lies under the tool's circle holds it
//! up, and where the part lies over itself the highest touch counts: under
//! a shelf there is no room. Which way round a triangle is wound does not
//! matter, nor whether the triangles make a closed solid.
//!
//! # How it is worked out
//!
//! A point `q` of the part holds the ball's middle, over (x, y), at
//! `q.z + sqrt(r² - d²)` or higher, `d` being how far `q` is from (x, y) seen
//! from above. Over a triangle that is a hill with one top, so the highest is
//! either inside the triangle, where the ball lies on its face, or on one of
//! its edges, or at an end of one: each is worked out outright, and the
//! highest of all triangles is the answer. Every height is worked out at a
//! point of the triangle itself, so a sliver, whose direction is mostly
//! rounding, never gives a height that no point of it asks for.
//!
//! # Why no crest is missed under a move
//!
//! A move is not looked at in places along it. A ball moving from A to B past
//! a triangle is the same as a ball standing still while the triangle moves
//! from B to A, and all that the triangle passes through is one solid: the
//! triangle at A, the triangle at B, and between them the strip each edge
//! sweeps and the line each corner draws. The highest the ball is held by
//! that solid is on its surface, and that surface is these faces and lines
//! and nothing else. They are asked as a standing ball asks the part's own.
//! So the answer is the deepest of the whole move, wherever along it that is.
//!
//! # How true the answers are
//!
//! The ball asked about is [`LARGER`] larger in radius than the one given,
//! with its tip in the same place, so the ball given lies inside it. What
//! the rounding of the numbers loses sideways, where a steep wall would make
//! much of it, is far smaller. So no answer is too low by more than the
//! rounding of a height itself, some 1e-12 mm, and a move is told that much
//! and more on top. An answer is too high by no more than the larger ball
//! asks for: nothing on a level face, less than 0.0001 mm at 89 degrees.
//! Only beside an upright wall is it more: a ball that just touches a wall
//! with its side is held by the wall's top, as if it stood on it.

use crate::model::{Model, Triangle};
use crate::toolpath::P3;

/// How much larger than the ball given the one asked about is, in radius, mm.
pub const LARGER: f64 = 1e-6;

/// What a move is said to go in by is this much more than was worked out,
/// mm, for the rounding of a height itself.
const ROUNDING: f64 = 1e-9;

/// Two places that would hold the ball within this of the same height, mm,
/// both touch it.
const SAME: f64 = 1e-9;

/// Triangles in one leaf of the tree.
const LEAF: usize = 4;

/// Where on a triangle the ball touches it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum On {
    Face,
    /// An edge of a triangle, which may well lie inside a flat face or a
    /// smooth one: what the surface does there is told by
    /// [`Touch::toward`].
    Edge,
    Corner,
}

/// One place where the ball touches the part.
#[derive(Debug, Clone, PartialEq)]
pub struct Touch {
    pub at: P3,
    /// The direction from there to the ball's middle, one long. Never down:
    /// its Z is the cosine of the slope the ball rests on, 1 on a level
    /// face and 0 against a wall. On a face it is square to the face.
    pub toward: P3,
    pub on: On,
    /// The triangles that meet there and hold the ball, in rising order, as
    /// places in the list the kernel was made from. More than one on an edge
    /// or a corner they share.
    pub triangles: Vec<usize>,
}

/// The ball at rest on the part.
#[derive(Debug, Clone, PartialEq)]
pub struct Rest {
    /// The height of the ball's lowest point.
    pub tip: f64,
    /// Where it touches, never empty: more than one in a groove that it does
    /// not fit into, in the order of their first triangle.
    pub touches: Vec<Touch>,
}

/// The place of a move where the ball is deepest in the part, or, where it
/// keeps off, nearest above it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Deepest {
    /// How far the tip would have to be raised there to be off the part, mm.
    /// Below 0 it is that much above it. Against a wall it is the way up to
    /// the wall's top, however little the ball is in the wall sideways.
    pub into: f64,
    /// How far along the move, from 0 at its start to 1 at its end.
    pub along: f64,
}

/// A part, and the ball that goes over it.
pub struct Kernel {
    /// Of the ball asked about: the one given and [`LARGER`].
    radius: f64,
    /// In the order of the leaves.
    triangles: Vec<Triangle>,
    /// For each of `triangles`, its place in the list given.
    places: Vec<u32>,
    /// The first is the root; empty for a part of no triangles.
    nodes: Vec<Node>,
}

/// A box round triangles, seen from above, and the height of its highest.
struct Node {
    low: [f64; 2],
    high: [f64; 2],
    top: f64,
    /// In a leaf the first triangle, else the second of the two nodes under
    /// this one. The first of them is the next in the list.
    first: u32,
    /// How many triangles in a leaf, else 0.
    count: u32,
}

/// A point of a triangle that holds the ball, in the place of the ball's tip
/// at the start of the move.
#[derive(Clone, Copy)]
struct Hold {
    /// How far the tip would have to be raised.
    raise: f64,
    /// Measured from the ball's tip, wherever along the move that is.
    point: P3,
    on: On,
    along: f64,
}

impl Kernel {
    /// For the triangles of a part and a ball of `radius` mm. `None` where a
    /// corner or the radius is not a number, or the radius not above 0: a
    /// part with a triangle left out would be cut into there.
    pub fn new(triangles: &[Triangle], radius: f64) -> Option<Self> {
        let numbers = triangles.iter().flatten().flatten().all(|v| v.is_finite());
        if !numbers || !radius.is_finite() || radius <= 0.0 || triangles.len() > u32::MAX as usize / 2 {
            return None;
        }
        let mut places: Vec<u32> = (0..triangles.len() as u32).collect();
        let mut nodes = Vec::with_capacity(triangles.len());
        if !triangles.is_empty() {
            grow(&mut nodes, triangles, &mut places, 0);
        }
        nodes.shrink_to_fit();
        Some(Self {
            radius: radius + LARGER,
            triangles: places.iter().map(|&place| triangles[place as usize]).collect(),
            places,
            nodes,
        })
    }

    /// For a placed part. The triangles are those of [`Model::triangles`]
    /// and, counted on from them, those of [`Model::standing`]: the model
    /// sets aside what leans by a hair as well, and the crest of a fin may
    /// be on such triangles alone.
    pub fn of_model(model: &Model, radius: f64) -> Option<Self> {
        Self::new(&[model.triangles(), model.standing()].concat(), radius)
    }

    /// How low the tip may go with the ball's axis at (x, y), and what the
    /// ball touches there. `None` where nothing of the part is under it.
    ///
    /// # Panics
    ///
    /// Where `x` or `y` is not a number: "nothing there" would be a cut.
    pub fn lowest(&self, x: f64, y: f64) -> Option<Rest> {
        let axis = [x, y, 0.0];
        let mut holds: Vec<(Hold, usize)> = Vec::new();
        let mut floor = f64::NEG_INFINITY;
        self.search(axis, [0.0; 3], &mut floor, |triangle, place, floor| {
            self.standing(triangle, axis, 0.0, &mut |hold| {
                if hold.raise >= *floor {
                    holds.push((hold, place));
                    *floor = floor.max(hold.raise - SAME);
                }
            });
        });
        let tip = holds.iter().map(|(hold, _)| hold.raise).reduce(f64::max)?;
        holds.retain(|(hold, _)| hold.raise >= tip - SAME);
        Some(Rest { tip, touches: self.touches(axis, holds) })
    }

    /// The tip's height of [`Kernel::lowest`] alone, in less time.
    ///
    /// # Panics
    ///
    /// Where `x` or `y` is not a number.
    pub fn tip(&self, x: f64, y: f64) -> Option<f64> {
        let axis = [x, y, 0.0];
        self.highest(axis, axis).map(|hold| hold.raise)
    }

    /// How far a straight move of the tip from `from` to `to` goes into the
    /// part at worst, and where. It is the deepest of the whole move and not
    /// of places along it, and never less than the ball truly goes in: see
    /// the head of this file. `None` where the ball meets nothing of the
    /// part at any height.
    ///
    /// A move between two places [`Kernel::lowest`] gave goes in by nothing
    /// at its ends, which is told as up to a millionth of a millimetre: ask
    /// for less than a tolerance, not for less than 0.
    ///
    /// # Panics
    ///
    /// Where a coordinate is not a number.
    pub fn deepest(&self, from: P3, to: P3) -> Option<Deepest> {
        self.highest(from, to).map(|hold| Deepest { into: hold.raise + ROUNDING, along: hold.along })
    }

    /// True where any of the part is no further than `by` from the side of a
    /// ball whose tip is at `tip`, or inside it. The part above and below it
    /// is not asked, so this says whether a ball beside a wall touches it.
    ///
    /// # Panics
    ///
    /// Where a coordinate is not a number.
    pub fn beside(&self, tip: P3, by: f64) -> bool {
        assert!(tip.iter().all(|v| v.is_finite()), "a ball at no place");
        let (middle, reach) = ([tip[0], tip[1], tip[2] + self.radius], self.radius + by);
        let out = |low: [f64; 2], high: [f64; 2], top: f64| {
            let apart = [0, 1].map(|i| (low[i] - middle[i]).max(middle[i] - high[i]).max(0.0));
            apart[0] * apart[0] + apart[1] * apart[1] > reach * reach || top < middle[2] - reach
        };
        let mut waiting = if self.nodes.is_empty() { Vec::new() } else { vec![0] };
        while let Some(index) = waiting.pop() {
            let node = &self.nodes[index as usize];
            if out(node.low, node.high, node.top) {
                continue;
            }
            if node.count == 0 {
                waiting.extend([index + 1, node.first]);
                continue;
            }
            let of = &self.triangles[node.first as usize..(node.first + node.count) as usize];
            if of.iter().any(|t| apart(middle, t) <= reach) {
                return true;
            }
        }
        false
    }

    /// Gives each triangle that may lie within `by` of the side of a ball at
    /// `tip` or of the tool above it: that comes so near its axis seen from
    /// above, and reaches as high as the ball's underside less `by`.
    pub fn round(&self, tip: P3, by: f64, mut each: impl FnMut(&Triangle)) {
        let reach = self.radius + by;
        let out = |low: [f64; 2], high: [f64; 2], top: f64| {
            let apart = [0, 1].map(|i| (low[i] - tip[i]).max(tip[i] - high[i]).max(0.0));
            apart[0] * apart[0] + apart[1] * apart[1] > reach * reach || top < tip[2] - by
        };
        let mut waiting = if self.nodes.is_empty() { Vec::new() } else { vec![0] };
        while let Some(index) = waiting.pop() {
            let node = &self.nodes[index as usize];
            if out(node.low, node.high, node.top) {
                continue;
            }
            if node.count == 0 {
                waiting.extend([index + 1, node.first]);
                continue;
            }
            self.triangles[node.first as usize..(node.first + node.count) as usize].iter().for_each(&mut each);
        }
    }

    /// The point of the part that would raise the tip the most on its way.
    fn highest(&self, from: P3, to: P3) -> Option<Hold> {
        assert!(from.iter().chain(&to).all(|v| v.is_finite()), "a ball at no place");
        let way = minus(to, from);
        let mut best: Option<Hold> = None;
        let mut floor = f64::NEG_INFINITY;
        self.search(from, way, &mut floor, |triangle, _, floor| {
            let mut keep = |hold: Hold| {
                if hold.raise > *floor {
                    *floor = hold.raise;
                    best = Some(hold);
                }
            };
            self.standing(triangle, from, 0.0, &mut keep);
            if way != [0.0; 3] {
                self.standing(triangle, to, 1.0, &mut keep);
                self.swept(triangle, from, to, &mut keep);
            }
        });
        best
    }

    /// Goes through the triangles that may raise the tip by `floor` or more
    /// on a move from `from` by `way`, those that may the most first. The
    /// floor may be raised on the way.
    fn search(&self, from: P3, way: P3, floor: &mut f64, mut each: impl FnMut(&Triangle, usize, &mut f64)) {
        let Some(root) = self.nodes.first() else { return };
        // The tree halves the triangles at every node, so it is no deeper
        // than a number of 32 bits is long.
        let mut waiting = [(0_u32, 0.0_f64); 40];
        let mut left = 0;
        if let Some(most) = self.most(root.low, root.high, root.top, from, way) {
            waiting[0] = (0, most);
            left = 1;
        }
        while left > 0 {
            left -= 1;
            let (index, most) = waiting[left];
            if most < *floor {
                continue;
            }
            let node = &self.nodes[index as usize];
            if node.count > 0 {
                for i in node.first as usize..(node.first + node.count) as usize {
                    let triangle = &self.triangles[i];
                    let (low, high, top) = around(triangle);
                    if self.most(low, high, top, from, way).is_some_and(|most| most >= *floor) {
                        each(triangle, self.places[i] as usize, floor);
                    }
                }
                continue;
            }
            let [mut a, mut b] = [index + 1, node.first].map(|child| {
                let node = &self.nodes[child as usize];
                (child, self.most(node.low, node.high, node.top, from, way))
            });
            // The one taken off first is the last put on.
            if a.1 > b.1 {
                std::mem::swap(&mut a, &mut b);
            }
            for (child, most) in [a, b] {
                if let Some(most) = most.filter(|most| *most >= *floor) {
                    waiting[left] = (child, most);
                    left += 1;
                }
            }
        }
    }

    /// The most that anything in a box could raise the tip on a move, or
    /// `None` where the ball passes it by. Taken with a ball a little larger
    /// again, so that the rounding here never hides what the triangle itself
    /// would answer.
    fn most(&self, low: [f64; 2], high: [f64; 2], top: f64, from: P3, way: P3) -> Option<f64> {
        let reach = self.radius + LARGER;
        // The stretch of the move that comes within reach of the box.
        let (mut start, mut end) = (0.0_f64, 1.0_f64);
        for axis in 0..2 {
            let (near, far) = (low[axis] - reach - from[axis], high[axis] + reach - from[axis]);
            if way[axis] == 0.0 {
                if near > 0.0 || far < 0.0 {
                    return None;
                }
            } else {
                let (a, b) = (near / way[axis], far / way[axis]);
                start = start.max(a.min(b));
                end = end.min(a.max(b));
            }
        }
        if start > end {
            return None;
        }
        let mut apart = 0.0;
        for axis in 0..2 {
            let (a, b) = (from[axis] + start * way[axis], from[axis] + end * way[axis]);
            let gap = (low[axis] - a.max(b)).max(a.min(b) - high[axis]).max(0.0);
            apart += gap * gap;
        }
        let room = reach * reach - apart;
        let tip = (from[2] + start * way[2]).min(from[2] + end * way[2]);
        (room >= 0.0).then(|| top + room.sqrt() - self.radius - tip)
    }

    /// What of a triangle holds the ball where its tip is at `tip`.
    fn standing(&self, triangle: &Triangle, tip: P3, along: f64, give: &mut impl FnMut(Hold)) {
        let [a, b, c] = triangle.map(|corner| minus(corner, tip));
        for (p, q) in [(a, b), (b, c), (c, a)] {
            if let Some((raise, point, t)) = self.on_line(p, q) {
                let on = if t > 0.0 && t < 1.0 { On::Edge } else { On::Corner };
                give(Hold { raise, point, on, along });
            }
        }
        let (u, v) = (minus(b, a), minus(c, a));
        if let Some((raise, point, _)) = self.on_face(a, u, v, |s, t| s + t <= 1.0) {
            give(Hold { raise, point, on: On::Face, along });
        }
    }

    /// What of the corners and edges of a triangle holds the ball between
    /// the ends of a move: a corner is a line, and an edge a strip, once the
    /// triangle is moved and not the ball.
    fn swept(&self, triangle: &Triangle, from: P3, to: P3, give: &mut impl FnMut(Hold)) {
        let back = minus(from, to);
        for i in 0..3 {
            let (corner, next) = (triangle[i], triangle[(i + 1) % 3]);
            let start = minus(corner, from);
            if let Some((raise, point, along)) = self.on_line(start, minus(corner, to)) {
                give(Hold { raise, point, on: On::Corner, along });
            }
            if let Some((raise, point, along)) = self.on_face(start, minus(next, corner), back, |s, t| s <= 1.0 && t <= 1.0) {
                give(Hold { raise, point, on: On::Edge, along });
            }
        }
    }

    /// How far the tip, at the origin, is raised by a point.
    fn at(&self, point: P3) -> Option<f64> {
        let room = self.radius * self.radius - point[0] * point[0] - point[1] * point[1];
        (room >= 0.0).then(|| point[2] + room.sqrt() - self.radius)
    }

    /// The point of the line from `a` to `b` that raises the tip, at the
    /// origin, the most: by how much, the point, and how far along it is.
    fn on_line(&self, a: P3, b: P3) -> Option<(f64, P3, f64)> {
        // Two triangles have the edge they share either way round, and are
        // to give the very same numbers for it.
        if a > b {
            return self.on_line(b, a).map(|(raise, point, t)| (raise, point, 1.0 - t));
        }
        let e = minus(b, a);
        let flat = e[0] * e[0] + e[1] * e[1];
        let t = if flat > 0.0 {
            let long = flat.sqrt();
            // How far the line passes from the axis, seen from above, and
            // what is left of the ball there: a circle to lay on the line.
            let aside = (a[0] * e[1] - a[1] * e[0]) / long;
            let room = self.radius * self.radius - aside * aside;
            if room < 0.0 {
                return None;
            }
            let foot = -(a[0] * e[0] + a[1] * e[1]) / long;
            ((foot + room.sqrt() * e[2] / (flat + e[2] * e[2]).sqrt()) / long).clamp(0.0, 1.0)
        } else if e[2] > 0.0 {
            1.0
        } else {
            0.0
        };
        // Past an end the height only falls the farther from there, so the
        // end is the best of the line.
        let point = if t < 1.0 { [a[0] + t * e[0], a[1] + t * e[1], a[2] + t * e[2]] } else { b };
        self.at(point).map(|raise| (raise, point, t))
    }

    /// The point inside a flat face that the ball, its tip at the origin,
    /// lies on: by how much it raises the tip, the point, and how far along
    /// `v` it is. The face is what `a + s·u + t·v` reaches with neither
    /// number below 0 and `within`. `None` where the ball would touch the
    /// face's plane outside it, and an edge holds it instead, and for a face
    /// that stands upright, whose highest is an edge too.
    fn on_face(&self, a: P3, u: P3, v: P3, within: impl Fn(f64, f64) -> bool) -> Option<(f64, P3, f64)> {
        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        if n[2] == 0.0 {
            return None;
        }
        // Facing up, whichever way round it is wound.
        let long = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().copysign(n[2]);
        let x = -self.radius * n[0] / long - a[0];
        let y = -self.radius * n[1] / long - a[1];
        let s = (x * v[1] - y * v[0]) / n[2];
        let t = (u[0] * y - u[1] * x) / n[2];
        if !(s >= 0.0 && t >= 0.0 && within(s, t)) {
            return None;
        }
        let point = [0, 1, 2].map(|axis| a[axis] + s * u[axis] + t * v[axis]);
        self.at(point).map(|raise| (raise, point, t))
    }

    /// The places the ball touches, from every point that holds it: those of
    /// one place, given by each triangle that meets there, are one touch.
    fn touches(&self, axis: P3, mut holds: Vec<(Hold, usize)>) -> Vec<Touch> {
        // On one face or edge, two points that hold the ball within SAME of
        // one another in height are no farther apart than this.
        let near = 2.0 * (2.0 * self.radius * SAME).sqrt();
        holds.sort_by(|(a, i), (b, j)| b.raise.total_cmp(&a.raise).then(b.on.cmp(&a.on)).then(i.cmp(j)));
        let mut touches: Vec<(P3, Touch)> = Vec::new();
        for (hold, place) in holds {
            let p = hold.point;
            let same = touches.iter_mut().find(|(q, _)| {
                let apart = minus(p, *q);
                apart.iter().map(|v| v * v).sum::<f64>() <= near * near
            });
            if let Some((_, touch)) = same {
                touch.on = touch.on.max(hold.on);
                touch.triangles.push(place);
                continue;
            }
            let up = (self.radius * self.radius - p[0] * p[0] - p[1] * p[1]).max(0.0).sqrt();
            touches.push((p, Touch {
                at: [p[0] + axis[0], p[1] + axis[1], p[2] + axis[2]],
                toward: [-p[0] / self.radius, -p[1] / self.radius, up / self.radius],
                on: hold.on,
                triangles: vec![place],
            }));
        }
        let mut touches: Vec<Touch> = touches.into_iter().map(|(_, touch)| touch).collect();
        for touch in &mut touches {
            touch.triangles.sort_unstable();
            touch.triangles.dedup();
        }
        touches.sort_by(|a, b| a.triangles.cmp(&b.triangles));
        touches
    }
}

fn minus(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// How far a point is from a triangle.
fn apart(p: P3, triangle: &Triangle) -> f64 {
    let dot = |a: P3, b: P3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let [a, b, c] = *triangle;
    let edge = |a: P3, b: P3| {
        let (e, w) = (minus(b, a), minus(p, a));
        let long = dot(e, e);
        let t = if long > 0.0 { (dot(e, w) / long).clamp(0.0, 1.0) } else { 0.0 };
        let off = [0, 1, 2].map(|i| w[i] - t * e[i]);
        dot(off, off).sqrt()
    };
    let nearest = edge(a, b).min(edge(b, c)).min(edge(c, a));
    let (u, v, w) = (minus(b, a), minus(c, a), minus(p, a));
    let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    let (uu, uv, vv, uw, vw) = (dot(u, u), dot(u, v), dot(v, v), dot(u, w), dot(v, w));
    let whole = uu * vv - uv * uv;
    // Over the inside of a face, and not a sliver, whose edges are as near.
    let (s, t) = ((uw * vv - vw * uv) / whole, (vw * uu - uw * uv) / whole);
    if whole > 1e-12 * uu * vv && s >= 0.0 && t >= 0.0 && s + t <= 1.0 {
        return nearest.min(dot(w, n).abs() / dot(n, n).sqrt());
    }
    nearest
}

/// The box round a triangle seen from above, and its highest corner.
fn around(triangle: &Triangle) -> ([f64; 2], [f64; 2], f64) {
    let [a, b, c] = triangle;
    (
        [a[0].min(b[0]).min(c[0]), a[1].min(b[1]).min(c[1])],
        [a[0].max(b[0]).max(c[0]), a[1].max(b[1]).max(c[1])],
        a[2].max(b[2]).max(c[2]),
    )
}

/// Adds the node over the triangles at `places`, and those under it. `first`
/// is where `places` starts in the whole list. The triangles are halved
/// across the longer side of their middles, whichever way they lie in space,
/// with one order among those at the same place, so that a part gives the
/// same tree every time.
fn grow(nodes: &mut Vec<Node>, triangles: &[Triangle], places: &mut [u32], first: usize) {
    let mut node = Node {
        low: [f64::INFINITY; 2],
        high: [f64::NEG_INFINITY; 2],
        top: f64::NEG_INFINITY,
        first: first as u32,
        count: places.len() as u32,
    };
    let (mut least, mut greatest) = (node.low, node.high);
    // Twice the middle of the box round a triangle.
    let middle = |place: u32, axis: usize| {
        let (low, high, _) = around(&triangles[place as usize]);
        low[axis] + high[axis]
    };
    for &place in places.iter() {
        let (low, high, top) = around(&triangles[place as usize]);
        node.top = node.top.max(top);
        for axis in 0..2 {
            node.low[axis] = node.low[axis].min(low[axis]);
            node.high[axis] = node.high[axis].max(high[axis]);
            least[axis] = least[axis].min(low[axis] + high[axis]);
            greatest[axis] = greatest[axis].max(low[axis] + high[axis]);
        }
    }
    let index = nodes.len();
    nodes.push(node);
    if places.len() <= LEAF {
        return;
    }
    let axis = usize::from(greatest[1] - least[1] > greatest[0] - least[0]);
    let half = places.len() / 2;
    places.select_nth_unstable_by(half, |&a, &b| middle(a, axis).total_cmp(&middle(b, axis)).then(a.cmp(&b)));
    let (lower, upper) = places.split_at_mut(half);
    grow(nodes, triangles, lower, first);
    let second = nodes.len() as u32;
    grow(nodes, triangles, upper, first + half);
    nodes[index].first = second;
    nodes[index].count = 0;
}
