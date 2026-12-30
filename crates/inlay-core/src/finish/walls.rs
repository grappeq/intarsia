//! The upright walls a step goes over where everything is asked for: which they
//! are, and from which side the tool comes to a place of one.
//!
//! A wall is cut by the ball's widest and by the tool above it, which is as
//! wide, so what is left on one is how far the tool stays off it
//! ([`Swept::left_beside`](super::measure::Swept::left_beside)). Asked of the
//! places alone that the tool comes to: over a floor's corner by the ball's
//! radius, and with room beside the wall.

use crate::finish::surface::{facing, Surface};
use crate::geom::length;
use crate::model::{upright, Triangle};
use crate::toolpath::P3;

/// How far off a wall the tool is taken to stand to be asked what holds it there,
/// over what its path keeps, mm: right at the wall it is the wall's top.
const BESIDE: f64 = 1e-4;

/// The walls of the part, each with one of the two ways it looks. None where
/// not everything is asked for.
pub fn walls<'a>(surface: &Surface<'a>) -> Vec<(&'a Triangle, P3)> {
    if surface.asked.everything.is_none() {
        return Vec::new();
    }
    let level = |n: P3| {
        let long = length(n[0], n[1]);
        (long > 0.0).then(|| [n[0] / long, n[1] / long, 0.0])
    };
    surface.asked.part.iter().filter(|t| upright(t)).filter_map(|t| Some((t, level(facing(t)?)?))).collect()
}

/// How high a wall's triangle is, mm.
pub fn height(t: &Triangle) -> f64 {
    let z = || t.iter().map(|p| p[2]);
    z().fold(f64::NEG_INFINITY, f64::max) - z().fold(f64::INFINITY, f64::min)
}

/// The way out of the part from a place `p` of a wall that looks along `n` or
/// against it, where the tool comes to it from there: with the ball's middle no
/// higher than the place, and the place and the tool's axis well inside what
/// everything is asked for in. None from inside the part, where all of it
/// above is in the way.
pub fn way_out(surface: &Surface, p: P3, n: P3) -> Option<P3> {
    let asked = surface.asked;
    let off = asked.radius + asked.tolerance + BESIDE;
    [1.0, -1.0].map(|side| [side * n[0], side * n[1], 0.0]).into_iter().find(|out| {
        let axis = [p[0] + off * out[0], p[1] + off * out[1]];
        surface.well_inside([p[0], p[1]])
            && surface.well_inside(axis)
            && !surface.kept_out(axis)
            && surface.height(axis).max(asked.lowest) + asked.radius <= p[2] + BESIDE
    })
}
