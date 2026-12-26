//! Parts to drop a ball on, and a way to measure from them that shares
//! nothing with the kernel.

use crate::model::fixtures::{counterbore, drafted_pocket, hill, slot_under_a_shelf};
use crate::model::Triangle;
use crate::toolpath::P3;

/// Numbers that look like chance and are the same every time.
pub struct Chance(pub u64);

impl Chance {
    /// From 0 to 1.
    pub fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1_u64 << 53) as f64
    }

    pub fn between(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.next()
    }
}

/// A place seen from above, turned about the origin by `degrees` and moved.
#[derive(Clone, Copy)]
pub struct Put(pub f64, pub [f64; 2]);

impl Put {
    pub fn at(self, x: f64, y: f64) -> [f64; 2] {
        let (sin, cos) = self.0.to_radians().sin_cos();
        [x * cos - y * sin + self.1[0], x * sin + y * cos + self.1[1]]
    }

    /// The part so placed.
    pub fn part(self, part: &[Triangle]) -> Vec<Triangle> {
        part.iter()
            .map(|t| {
                t.map(|p| {
                    let [x, y] = self.at(p[0], p[1]);
                    [x, y, p[2]]
                })
            })
            .collect()
    }
}

/// A line of (x, z) drawn out along y from -`half` to `half`: each stretch
/// of it is a face of two triangles.
pub fn drawn_out(side: &[[f64; 2]], half: f64) -> Vec<Triangle> {
    side.windows(2)
        .flat_map(|w| {
            let at = |q: [f64; 2], y: f64| [q[0], y, q[1]];
            let [a, b, c, d] = [at(w[0], -half), at(w[1], -half), at(w[1], half), at(w[0], half)];
            [[a, b, c], [a, c, d]]
        })
        .collect()
}

/// A part tumbled in space: turned about X, then Y, then Z, by degrees.
pub fn tumbled(part: &[Triangle], by: [f64; 3]) -> Vec<Triangle> {
    let mut part = part.to_vec();
    for (axis, degrees) in by.into_iter().enumerate() {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let (i, j) = ((axis + 1) % 3, (axis + 2) % 3);
        for p in part.iter_mut().flatten() {
            (p[i], p[j]) = (p[i] * cos - p[j] * sin, p[i] * sin + p[j] * cos);
        }
    }
    part
}

/// Triangles thrown about with no order, a third of them slivers.
fn thrown(seed: u64) -> Vec<Triangle> {
    let mut chance = Chance(seed);
    (0..120)
        .map(|i| {
            let mut near = |p: P3, by: f64| p.map(|v| v + chance.between(-by, by));
            let a = near([15.0, 15.0, 8.0], 15.0);
            let b = near(a, 9.0);
            let c = if i % 3 == 0 { near(b, 1e-5) } else { near(a, 9.0) };
            [a, b, c]
        })
        .collect()
}

/// Parts that are not rectangles, lie at no quarter turn, and have walls,
/// undersides, slivers and holes.
pub fn irregular() -> Vec<(&'static str, Vec<Triangle>)> {
    let mixed = |part: Vec<Triangle>| -> Vec<Triangle> {
        part.into_iter().enumerate().map(|(i, [a, b, c])| if i % 3 == 1 { [a, c, b] } else { [a, b, c] }).collect()
    };
    vec![
        ("a drafted pocket, turned", Put(23.0, [5.0, -3.0]).part(&drafted_pocket())),
        ("a counterbore, turned, wound both ways", mixed(Put(-37.0, [2.0, 9.0]).part(&counterbore(true)))),
        ("a counterbore, tumbled", tumbled(&counterbore(true), [31.0, -17.0, 12.0])),
        ("a slot under a shelf, turned", Put(68.0, [0.0, 0.0]).part(&slot_under_a_shelf(false))),
        ("a slot under a shelf, tumbled", tumbled(&slot_under_a_shelf(true), [-140.0, 22.0, 51.0])),
        ("a hill, turned", Put(11.0, [0.0, 0.0]).part(&hill(30.0, 14))),
        ("triangles thrown about", thrown(5)),
        ("others thrown about", thrown(77)),
    ]
}

/// The box round a part seen from above, wider by `by`.
pub fn seen(part: &[Triangle], by: f64) -> [f64; 4] {
    let (low, high) = crate::model::extent(part).unwrap();
    [low[0] - by, low[1] - by, high[0] + by, high[1] + by]
}

fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn less(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn size(a: P3) -> f64 {
    dot(a, a).sqrt()
}

/// How far a point in space is from a triangle: from its edges, or from its
/// plane where it stands over the inside.
pub fn apart(p: P3, triangle: &Triangle) -> f64 {
    let [a, b, c] = *triangle;
    let to_line = |a: P3, b: P3| {
        let (e, w) = (less(b, a), less(p, a));
        let t = if dot(e, e) > 0.0 { (dot(e, w) / dot(e, e)).clamp(0.0, 1.0) } else { 0.0 };
        size([w[0] - t * e[0], w[1] - t * e[1], w[2] - t * e[2]])
    };
    let edges = to_line(a, b).min(to_line(b, c)).min(to_line(c, a));
    let (u, v, w) = (less(b, a), less(c, a), less(p, a));
    let (uu, uv, vv, wu, wv) = (dot(u, u), dot(u, v), dot(v, v), dot(w, u), dot(w, v));
    let whole = uu * vv - uv * uv;
    // A sliver's edges are as near as its inside.
    if whole <= 1e-9 * uu * vv {
        return edges;
    }
    let (s, t) = ((wu * vv - wv * uv) / whole, (wv * uu - wu * uv) / whole);
    if s < 0.0 || t < 0.0 || s + t > 1.0 {
        return edges;
    }
    edges.min(size([0, 1, 2].map(|i| w[i] - s * u[i] - t * v[i])))
}

/// How far a point in space is from the nearest of a part.
pub fn nearest(p: P3, part: &[Triangle]) -> f64 {
    part.iter().map(|t| apart(p, t)).fold(f64::INFINITY, f64::min)
}
