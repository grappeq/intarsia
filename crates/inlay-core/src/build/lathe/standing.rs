//! What is said of the bar as a lathe profile leaves it: where material stands on
//! the part that no mill of the step reaches, and where the bar is so thin that it
//! may bend.

use serde::Serialize;

use super::hundredth;
use super::limits::{Limits, STEM};
use crate::lathe::{left_over, Outline};
use crate::project::Project;

/// The most places said one by one.
const SAID: usize = 4;
/// How near an end of a place a wall counts as at it, mm.
const AT: f64 = 0.005;
/// How many times its own thickness a bar with a free end may stick out.
const SLENDER: f64 = 5.0;
/// Of the part's end, how much may lie inside a neck or a stem and nothing is said, mm along
/// the bar: the tip of a dome or a point, which is freed as the bar is sawn there.
const TIP: f64 = 1.0;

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
    /// Whether the part lies inside the neck there, or inside a profile's stem.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub neck: bool,
}

/// The places left of the stretch, in order along the part whose `ends` are given.
/// What lies outside the stretch is no such place, nor what holds the bar at its ends:
/// what a neck or a stem covers of the part is [`covered`].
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
        neck: false,
    };
    places.into_iter().map(place).collect()
}

/// What stands on the part from `from` to `to` along the bar, where it lies inside a
/// neck or a stem: the part's `outline` against what is `left`, its low end at `low`. None of no
/// more than a [`TIP`].
pub(super) fn covered(outline: &Outline, left: &Outline, [from, to]: [f64; 2], low: f64) -> Option<LeftStanding> {
    if to - from <= TIP + AT {
        return None;
    }
    let rounded = |v: f64| (v * 1000.0).round() / 1000.0 + 0.0;
    let places = left_over(outline, &left.between(from, to, outline));
    let deep = places.iter().map(|place| place.deep).reduce(f64::max)?;
    Some(LeftStanding { from: rounded(places.first()?.from - low), to: rounded(places.last()?.to - low), deep: rounded(deep), groove: false, neck: true })
}

/// The same in words: what the `neck` of a parting off, so thick, covers, or None for the stem
/// of a profile; then the deepest of the others first and at most so many.
pub(in super::super) fn said(places: &[LeftStanding], mills: usize, neck: Option<f64>) -> Vec<String> {
    let (covered, mut places): (Vec<LeftStanding>, Vec<LeftStanding>) = places.iter().partition(|place| place.neck);
    places.sort_by(|a, b| b.deep.total_cmp(&a.deep).then(a.from.total_cmp(&b.from)));
    let whose = if mills == 1 { ["this mill", "this mill's"] } else { ["these mills", "these mills'"] };
    let (what, mend) = neck.map_or((format!("stem of {}", super::num(STEM)), "Part that end off below this step."), |neck| (format!("neck of {}", super::num(neck)), "Leave a thinner neck."));
    let mut lines: Vec<String> = covered.iter().map(|place| {
        format!("The {what} mm covers the part from {} to {} mm: up to {} mm stays on it. {mend}", hundredth(place.from), hundredth(place.to), hundredth(place.deep))
    }).collect();
    lines.extend(places.iter().take(SAID).map(|place| {
        let (at, wide, deep) = (hundredth(place.from), hundredth(place.to - place.from), hundredth(place.deep));
        if place.groove {
            format!("Groove at {at} mm, {wide} wide and {deep} deep: too narrow for {}.", whose[0])
        } else {
            format!("Corner at {at} mm, {wide} wide: up to {deep} mm stays on the part, out of {} reach.", whose[1])
        }
    }));
    if let Some(next) = places.get(SAID) {
        lines.push(match places.len() - SAID {
            1 => format!("One more place is not cut down to the part: up to {} mm stays there.", hundredth(next.deep)),
            more => format!("{more} more places are not cut down to the part: up to {} mm stays there.", hundredth(next.deep)),
        });
    }
    lines
}

/// Where the bar sticks out the furthest for its thickness, from the jaws to where it
/// ends at `ends`, with nothing holding its far end. It is no thicker anywhere than
/// each of `lefts`: what this step leaves and those above it. `name` is the part it
/// ends with, where this step turns away all that is past it. A held far end holds nothing
/// of a bar that the step called `freed_by` cut through before it. Nothing up to five times
/// the thickness.
pub(in super::super) fn sticks_out(project: &Project, name: Option<&str>, lefts: &[Outline], ends: f64, freed_by: Option<&str>) -> Option<String> {
    if !project.base.held.on_axis() || (crate::axis::far_end_held(project) && freed_by.is_none()) {
        return None;
    }
    let jaws = crate::axis::Tips::FREE_FROM;
    let places = lefts.iter().flat_map(|left| {
        let within = left.points().iter().copied().filter(|[x, _]| *x > jaws && *x < ends);
        std::iter::once([jaws, left.at(jaws)]).chain(within)
    });
    let slender = places.filter(|[_, radius]| *radius > 0.0).map(|[x, radius]| [ends - x, 2.0 * radius]);
    let [out, thick] = slender.reduce(|most, one| if one[0] * most[1] > most[0] * one[1] { one } else { most })?;
    let what = name.map_or("The bar".to_string(), |name| format!("\"{name}\""));
    let [free, mend] = freed_by.map_or_else(|| ["free".to_string(), "Hold the bar's far end.".to_string()], |by| [format!("cut free by \"{by}\" above"), "Move this step above that one.".to_string()]);
    (out > SLENDER * thick).then(|| format!("{what} sticks out {} mm past where it is {} mm thick, with its far end {free}: over {} times as far. It may bend away from the mill. {mend}", hundredth(out), hundredth(thick), super::num(SLENDER)))
}
