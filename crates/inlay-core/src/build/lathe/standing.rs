//! What is said of the bar as a lathe profile leaves it: where material stands on
//! the part that no mill of the step reaches, and where the bar is so thin that it
//! may bend.

use serde::Serialize;

use super::hundredth;
use super::limits::Limits;
use crate::lathe::{left_over, Outline};
use crate::project::Project;

/// The most places said one by one.
const SAID: usize = 4;
/// How near an end of a place a wall counts as at it, mm.
const AT: f64 = 0.005;
/// How many times its own thickness a bar with a free end may stick out.
const SLENDER: f64 = 5.0;

/// A place of the part's outline where more than 0.05 mm is left on it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeftStanding {
    /// From where to where, mm from the part's low end.
    pub from: f64,
    pub to: f64,
    /// The most that is left there, out from the axis, mm.
    pub deep: f64,
    /// Whether it lies between two walls: a groove too narrow for the mills.
    pub groove: bool,
}

/// The places left of the stretch, in order along the part whose `ends` are given.
/// What holds the bar at its ends is no such place, nor what lies outside the
/// stretch.
pub(super) fn left_standing(limits: &Limits, left: &Outline, [from, to]: [f64; 2], ends: [f64; 2]) -> Vec<LeftStanding> {
    // A button before a free end's face stands on the part too.
    let to = if limits.free.is_some() { limits.finished[1] } else { to };
    let fine = &limits.fine;
    let wall = |x: f64, way: f64| fine.at(x - way * 2.0 * AT) > fine.at(x + way * 2.0 * AT) + 2.0 * AT;
    let rounded = |v: f64| (v * 1000.0).round() / 1000.0 + 0.0;
    let places = left_over(fine, &left.between(from.max(ends[0]), to, fine));
    let place = |place: crate::lathe::LeftOver| LeftStanding {
        from: rounded(place.from - ends[0]),
        to: rounded(place.to - ends[0]),
        deep: rounded(place.deep),
        groove: wall(place.from, 1.0) && wall(place.to, -1.0),
    };
    places.into_iter().map(place).collect()
}

/// The same in words, the deepest first and at most so many.
pub(in super::super) fn said(places: &[LeftStanding], mills: usize) -> Vec<String> {
    let mut places = places.to_vec();
    places.sort_by(|a, b| b.deep.total_cmp(&a.deep).then(a.from.total_cmp(&b.from)));
    let whose = if mills == 1 { ["this mill", "this mill's"] } else { ["these mills", "these mills'"] };
    let mut lines: Vec<String> = places.iter().take(SAID).map(|place| {
        let (at, wide, deep) = (hundredth(place.from), hundredth(place.to - place.from), hundredth(place.deep));
        if place.groove {
            format!("Groove at {at} mm, {wide} wide and {deep} deep: too narrow for {}.", whose[0])
        } else {
            format!("Corner at {at} mm, {wide} wide: up to {deep} mm stays on the part, out of {} reach.", whose[1])
        }
    }).collect();
    if let Some(next) = places.get(SAID) {
        lines.push(match places.len() - SAID {
            1 => format!("One more place is not cut down to the part: up to {} mm stays there.", hundredth(next.deep)),
            more => format!("{more} more places are not cut down to the part: up to {} mm stays there.", hundredth(next.deep)),
        });
    }
    lines
}

/// Where the bar as it is `left` sticks out the furthest for its thickness, from
/// the jaws to where the stretch ends at `to`, with nothing holding its far end.
/// Nothing up to five times the thickness.
pub(super) fn sticks_out(project: &Project, name: &str, left: &Outline, to: f64) -> Option<String> {
    let bar = project.base.held.bar().filter(|_| !crate::axis::far_end_held(project))?;
    let jaws = bar.in_chuck.unwrap_or(0.0);
    let within = left.points().iter().copied().filter(|[x, _]| *x > jaws && *x < to);
    let places = std::iter::once([jaws, left.at(jaws)]).chain(within);
    let slender = places.filter(|[_, radius]| *radius > 0.0).map(|[x, radius]| [to - x, 2.0 * radius]);
    let [out, thick] = slender.reduce(|most, one| if one[0] * most[1] > most[0] * one[1] { one } else { most })?;
    (out > SLENDER * thick).then(|| format!("\"{name}\" sticks out {} mm past where it is {} mm thick, with its far end free: over {} times as far. It may bend away from the mill. Hold the bar's far end.", hundredth(out), hundredth(thick), super::num(SLENDER)))
}
