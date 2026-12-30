//! How deep a ball end mill cuts into the part on a straight move, however
//! the move came to be.
//!
//! [`Kernel::deepest`] says how far the tip would have to be raised to be off
//! the part. Beside an upright wall that is the way up to the wall's top,
//! though the tool may be in the wall by a hundredth. So where it says a move
//! goes in, the depth is measured the way out that is nearest: the tool is the
//! ball and as wide above its middle, and it is in the part by its radius less
//! how far the part is from its axis there.

use crate::finish::kernel::Kernel;
use crate::finish::path::less;
use crate::geom::length;
use crate::model::Triangle;
use crate::toolpath::P3;

/// A move is looked at in stretches no longer than this, mm, and each at so
/// many places evenly along it.
const STRETCH: f64 = 0.5;
const PLACES: usize = 4;

/// Where a stretch of a move goes into the part the deepest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Into {
    /// The place of the part the tool is deepest in, or its axis there where
    /// that itself is in the part.
    pub at: P3,
    /// How deep, mm: the nearest way out.
    pub depth: f64,
    /// About how much of the part the stretch cuts, seen from above, mm².
    pub area: f64,
}

/// Each stretch of the tip's move from `from` to `to` that goes `least` or
/// deeper into the part, `radius` being the ball's that `kernel` was made for.
pub fn into(kernel: &Kernel, radius: f64, from: P3, to: P3, least: f64, mut each: impl FnMut(Into)) {
    let deep = |a: P3, b: P3| kernel.deepest(a, b).filter(|deepest| deepest.into >= least);
    // No way out is longer than up.
    if deep(from, to).is_none() {
        return;
    }
    let across = length(to[0] - from[0], to[1] - from[1]);
    let on = |t: f64| [0, 1, 2].map(|i| from[i] + t * (to[i] - from[i]));
    let count = ((across + (to[2] - from[2]).abs()) / STRETCH).ceil().max(1.0) as usize;
    for k in 0..count {
        let (a, b) = (on(k as f64 / count as f64), on((k + 1) as f64 / count as f64));
        let Some(deepest) = deep(a, b) else { continue };
        let evenly = (0..=PLACES).map(|i| i as f64 / PLACES as f64).chain([deepest.along]);
        let found = evenly.filter_map(|t| at_rest(kernel, radius, [0, 1, 2].map(|i| a[i] + t * (b[i] - a[i])), least));
        let Some((at, depth)) = found.max_by(|a, b| a.1.total_cmp(&b.1)) else { continue };
        // As wide as the ball is at that depth.
        let wide = 2.0 * (2.0 * radius * depth.min(radius) - depth.min(radius).powi(2)).sqrt();
        let long = across / count as f64;
        each(Into { at, depth, area: wide * if long > 0.0 { long } else { wide } });
    }
}

/// How deep the tool is in the part with its tip at `tip`, and where, where
/// that is `least` or more.
fn at_rest(kernel: &Kernel, radius: f64, tip: P3, least: f64) -> Option<(P3, f64)> {
    let up = kernel.tip(tip[0], tip[1])? - tip[2];
    if up < least {
        return None;
    }
    let middle = [tip[0], tip[1], tip[2] + radius];
    let mut nearest = (f64::INFINITY, middle);
    kernel.round(tip, 0.0, |triangle| {
        for (part, over) in halves(triangle, middle[2]) {
            // What lies higher than the middle is as near as it is seen from
            // above.
            let flat = part.map(|p| if over { [p[0], p[1], middle[2]] } else { p });
            let on = closest(middle, &flat);
            let far = size(less(on, middle));
            if far < nearest.0 {
                nearest = (far, on);
            }
        }
    });
    let (far, at) = nearest;
    // With the axis itself in the part there is no nearer way than up.
    let depth = if far < 1e-9 { up } else { up.min(radius - far) };
    (depth >= least).then_some((at, depth))
}

/// A triangle cut at the height `z`: what of it lies under that, and over it.
fn halves(t: &Triangle, z: f64) -> Vec<(Triangle, bool)> {
    let (low, high) = t.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), p| (l.min(p[2]), h.max(p[2])));
    if high <= z || low >= z {
        return vec![(*t, high > z)];
    }
    let mut out = Vec::with_capacity(3);
    for over in [false, true] {
        let within = |p: P3| if over { p[2] >= z } else { p[2] <= z };
        let mut ring: Vec<P3> = Vec::with_capacity(4);
        for i in 0..3 {
            let (a, b) = (t[i], t[(i + 1) % 3]);
            if within(a) {
                ring.push(a);
            }
            if (a[2] - z) * (b[2] - z) < 0.0 {
                let s = (z - a[2]) / (b[2] - a[2]);
                ring.push([a[0] + s * (b[0] - a[0]), a[1] + s * (b[1] - a[1]), z]);
            }
        }
        out.extend((1..ring.len().saturating_sub(1)).map(|i| ([ring[0], ring[i], ring[i + 1]], over)));
    }
    out
}

fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn size(a: P3) -> f64 {
    dot(a, a).sqrt()
}

/// The place of a triangle nearest to `p`.
fn closest(p: P3, triangle: &Triangle) -> P3 {
    let [a, b, c] = *triangle;
    let (u, v, w) = (less(b, a), less(c, a), less(p, a));
    let (uu, uv, vv, uw, vw) = (dot(u, u), dot(u, v), dot(v, v), dot(u, w), dot(v, w));
    let whole = uu * vv - uv * uv;
    // Over the inside of the face, and not a sliver, whose edges are as near.
    if whole > 1e-12 * uu * vv {
        let (s, t) = ((uw * vv - vw * uv) / whole, (vw * uu - uw * uv) / whole);
        if s >= 0.0 && t >= 0.0 && s + t <= 1.0 {
            return [0, 1, 2].map(|i| a[i] + s * u[i] + t * v[i]);
        }
    }
    let edge = |a: P3, b: P3| {
        let e = less(b, a);
        let long = dot(e, e);
        let t = if long > 0.0 { (dot(e, less(p, a)) / long).clamp(0.0, 1.0) } else { 0.0 };
        [0, 1, 2].map(|i| a[i] + t * e[i])
    };
    let mut best = edge(a, b);
    for on in [edge(b, c), edge(c, a)] {
        if size(less(on, p)) < size(less(best, p)) {
            best = on;
        }
    }
    best
}
