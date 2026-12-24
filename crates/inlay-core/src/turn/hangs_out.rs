//! How far a part may hang out of the front or the back of a bar turned to a
//! slant, as far as is known without its triangles.
//!
//! A part turned in its place by no whole number of quarter turns is smaller
//! than the box its placing gives, so that a box past the bar's front or back
//! does not say that the part is. What surely hangs out is refused
//! ([`super::at_slant`]); of the rest the step says how far it may
//! ([`warnings`]).
//!
//! **What bounds it.** Along the bar's section the part is inside three things
//! at once: its box as it first lay; the stretch across the page its outline
//! takes at the angle, two planes that lean over the bar as it first lay; and
//! what is over the outline's bottom, a third. The three cut one polygon out of
//! the section, and its corner furthest to the front or the back is as far as
//! the part may reach. The part may still be short of that corner: which of
//! its points is how high is not at hand.
//!
//! A round bar is asked at its widest alone. Of another diameter it moves the
//! page, so that the shapes of a part in it are no longer the part's.

use super::at_slant::{outline_of, PAST};
use super::{lyings, Lying, Slant};
use crate::project::{PlacedModel, Project};

/// A point of the bar's section as it first lay: from its front and from its
/// bottom, mm.
type Point = [f64; 2];

/// What the outline lets a part reach further by for what it is let out by
/// itself, mm: no more than that is not said.
pub(super) const LET_OUT: f64 = 2.0 * PAST;

/// Of a step at `index` cut on parts' shapes with the bar at a slant: each of
/// its parts that may hang out of the bar, and how far. None where it cannot,
/// and at every quarter angle.
pub(crate) fn warnings(project: &Project, index: usize) -> Vec<String> {
    let Some(Lying::Slant(slant)) = lyings(project).get(index).copied() else { return Vec::new() };
    let (Some(step), Some(design)) = (project.steps.get(index), project.design.as_ref()) else { return Vec::new() };
    let holds = |placed: &PlacedModel| {
        design.regions.iter().any(|r| step.region_ids.contains(&r.id) && r.feature.as_ref().is_some_and(|f| f.model == placed.id))
    };
    let first = crate::views::size_of(project);
    let seen = Lying::Slant(slant).size_in(project);
    let said = |placed: &PlacedModel| {
        let outline = outline_of(&design.regions, placed.id, slant.angle()).map(|(low, high, floor)| ([low[1], high[1]], floor));
        let out = reach(placed, slant, first, seen, outline);
        let sides: Vec<String> = ["front", "back"]
            .iter()
            .zip(out)
            .filter(|(_, by)| *by > LET_OUT)
            .map(|(side, by)| format!("{} mm out of the {side}", super::said((((by - LET_OUT) * 10.0).ceil() / 10.0).max(0.1))))
            .collect();
        (!sides.is_empty()).then(|| format!("\"{}\" may reach up to {} of the bar, where there is no material.", placed.name, sides.join(" and ")))
    };
    design.models.iter().filter(|placed| holds(placed)).filter_map(said).collect()
}

/// How far the part may reach past the front and the back of the bar, mm,
/// less than 0 where it stays inside: `outline` from where to where it is seen
/// across the page and how high its bottom is there.
pub(super) fn reach(placed: &PlacedModel, slant: Slant, first: [f64; 3], seen: [f64; 3], outline: Option<([f64; 2], f64)>) -> [f64; 2] {
    let left = section(placed, slant, first, seen, outline);
    let most = |by: &dyn Fn(&Point) -> f64| left.iter().map(by).fold(f64::NEG_INFINITY, f64::max);
    [most(&|p| -p[0]), most(&|p| p[0] - first[1])]
}

/// The convex ring of the bar's section, as it first lay, that the part is
/// inside: of its box what its outline leaves, `outline` as [`reach`] has it.
pub(super) fn section(placed: &PlacedModel, slant: Slant, first: [f64; 3], seen: [f64; 3], outline: Option<([f64; 2], f64)>) -> Vec<Point> {
    let [_, front, _, back] = placed.bounds();
    let (low, high) = (placed.lift, placed.lift + placed.size[2]);
    let whole = vec![[front, low], [back, low], [back, high], [front, high]];
    let page = super::stood::on_page(slant.rotation(), first, seen);
    let on_page = |[y, z]: Point| {
        let [_, y, z] = page([0.0, y, z]);
        [y, z]
    };
    let left = outline.map_or_else(Vec::new, |([from, to], floor)| {
        // Let out by what the outline's thinning and its numbers are off by.
        let of_it = kept(&whole, &|p| on_page(p)[0] - from + PAST);
        let of_it = kept(&of_it, &|p| to - on_page(p)[0] + PAST);
        kept(&of_it, &|p| on_page(p)[1] - floor + PAST)
    });
    if left.is_empty() { whole } else { left }
}

/// What of the convex `ring` lies where `inside`, a height over a line, is not
/// below 0.
pub(super) fn kept(ring: &[Point], inside: &dyn Fn(Point) -> f64) -> Vec<Point> {
    let mut out = Vec::new();
    for (k, &p) in ring.iter().enumerate() {
        let q = ring[(k + 1) % ring.len()];
        let (a, b) = (inside(p), inside(q));
        if a >= 0.0 {
            out.push(p);
        }
        if (a >= 0.0) != (b >= 0.0) {
            let t = a / (a - b);
            out.push([0, 1].map(|i| p[i] + t * (q[i] - p[i])));
        }
    }
    out
}
