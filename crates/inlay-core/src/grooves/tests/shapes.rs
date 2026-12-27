//! Made parts: a bar as a grid of radii over X and the angle, wound to look out.

use std::f64::consts::{PI, TAU};

use crate::model::Triangle;
use crate::toolpath::P3;

/// Places from one to another, in so many steps. Where one stretch ends and the next
/// begins the radius may jump: an upright wall.
pub type Stretch = (f64, f64, usize);

/// The bar's radius, but for the tests that say another.
pub const R: f64 = 5.0;
pub const LONG: &[Stretch] = &[(0.0, 20.0, 100)];
pub const ROUND: &[Stretch] = &[(-PI, PI, 360)];

/// Each place, and the same a hair inside its stretch, where the radius is asked.
fn places(stretches: &[Stretch]) -> Vec<[f64; 2]> {
    let all = stretches.iter().flat_map(|&(from, to, n)| {
        (0..=n).map(move |i| from + (to - from) * i as f64 / n as f64).map(move |x| [x, x.clamp(from + 1e-9, to - 1e-9)])
    });
    all.collect()
}

/// A bar of `radius(x, angle)`, each cross section then turned by `turn(x)`.
pub fn bar(along: &[Stretch], round: &[Stretch], turn: impl Fn(f64) -> f64, radius: impl Fn(f64, f64) -> f64) -> Vec<Triangle> {
    let (xs, angles) = (places(along), places(round));
    let at = |i: usize, k: usize| -> P3 {
        let ([x, inside], [angle, beside]) = (xs[i], angles[k % angles.len()]);
        let (r, w) = (radius(inside, beside), angle + turn(x));
        // As a file rounds them, so that the two sides of a place that has no wall are one.
        [x, r * w.cos(), r * w.sin()].map(|v| (v * 1e6).round() / 1e6)
    };
    let rows: Vec<Vec<P3>> = (0..xs.len()).map(|i| (0..=angles.len()).map(|k| at(i, k)).collect()).collect();
    let mut out = Vec::new();
    for k in 0..angles.len() {
        for w in rows.windows(2) {
            let (a, b, c, d) = (w[0][k], w[0][k + 1], w[1][k], w[1][k + 1]);
            out.extend([[a, d, c], [a, b, d]]);
        }
        let (low, high) = (&rows[0], &rows[xs.len() - 1]);
        out.push([[low[0][0], 0.0, 0.0], low[k + 1], low[k]]);
        out.push([[high[0][0], 0.0, 0.0], high[k], high[k + 1]]);
    }
    out
}

/// What a groove looks like cut across: a ball of this radius, a V of 90 degrees, or flat and this wide.
#[derive(Debug, Clone, Copy)]
pub enum Section {
    Ball(f64),
    V,
    Flat(f64),
}

/// The radius `off` mm beside the middle of a groove this deep under `land`.
pub fn cut(section: Section, depth: f64, land: f64, off: f64) -> f64 {
    let rise = match section {
        Section::Ball(r) if off.abs() < r => r - (r * r - off * off).sqrt(),
        Section::V => off.abs(),
        Section::Flat(wide) if off.abs() < wide / 2.0 => 0.0,
        _ => f64::MAX,
    };
    (land - depth + rise).min(land)
}

/// The angle from the nearest of `n` grooves that are spread evenly.
pub fn from_nearest(n: usize, angle: f64) -> f64 {
    let step = TAU / n as f64;
    angle - step * (angle / step).round()
}

/// Three ball grooves 0.4 deep along a bar 20 long, a turn of `lead` mm.
pub fn three(lead: f64) -> Vec<Triangle> {
    let square = (1.0 + (TAU * R / lead).powi(2)).sqrt();
    bar(LONG, ROUND, |x| x * TAU / lead, |_, a| cut(Section::Ball(1.0), 0.4, R, from_nearest(3, a) * R / square))
}

/// All of a part turned about the bar's axis, then moved off it along Y.
pub fn moved(part: &[Triangle], angle: f64, y: f64) -> Vec<Triangle> {
    let (sin, cos) = angle.sin_cos();
    part.iter().map(|t| t.map(|p| [p[0], p[1] * cos - p[2] * sin + y, p[1] * sin + p[2] * cos])).collect()
}
