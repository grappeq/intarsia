//! The pegs of a placed part that a thread by its numbers may go on, as the page has them picked
//! ([`pegs`]). Read-only: the step finds nothing here, it holds from where to where it goes.
//!
//! **A peg that is listed the step takes** for its stretch: the last word on each has what the step
//! itself asks ([`super::peg`]), of the places as they are handed out.

use std::rc::Rc;

use serde::Serialize;

use super::super::lathe::{gaps_said, stretch_of};
use super::super::turning_tasks::{part_of, OnTheAxis, NEEDS_THE_AXIS, NO_PART, SAME_PLACE};
use super::numbers::Numbers;
use super::{peg, said, BarThread, ONE_THICKNESS, ROUND};
use crate::geom::{length, point_segment_distance};
use crate::lathe::{round_for, Outline};
use crate::model::Triangle;
use crate::parts::Parts;
use crate::project::Project;
use crate::surface::gaps;
use crate::threads::{table, Line, Standard};

/// The shortest peg that is listed, mm.
const LEAST: f64 = 1.0;
/// A peg does not begin or end with what goes in or out more steeply than this: with a rounding, or
/// with a chamfer, whose first hundredth of a millimetre would else be of it.
const STEEP: f64 = ONE_THICKNESS / 2.0 / LEAST;
/// A triangle is of a peg's skin where its corners are no further in or out than this, mm, as the peg
/// is round no further in.
const SKIN: f64 = 0.05;
/// And where no place of it is further in than this. A peg of flats that lie deeper all round is
/// round over less than half the turn, and is none.
const FLAT: f64 = 0.08;

/// The pegs of a part.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Pegs {
    pub pegs: Vec<Peg>,
    /// Of each triangle handed in, its peg counted from 1, or 0 for none.
    pub of: Vec<u16>,
}

/// A stretch of a part that is round and of one thickness. Lengths are mm.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Peg {
    /// From the part's low end, what [`BarThread::from`] and [`BarThread::to`] hold of it.
    pub from: f64,
    pub to: f64,
    /// How thick it is.
    pub across: f64,
    /// Of each table that has one, in the order of [`Standard::ALL`], the thread it may be for.
    pub threads: Vec<Nearest>,
}

/// A line of a table.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Nearest {
    pub standard: Standard,
    pub name: &'static str,
    pub diameter: f64,
    pub pitch: f64,
}

/// The pegs of the part `id`, whose file has `triangles`, or why a step would not have the part.
pub fn pegs(project: &Project, id: u32, triangles: &[Triangle]) -> Result<Pegs, String> {
    if !project.base.held.on_axis() {
        return Err(NEEDS_THE_AXIS.to_string());
    }
    let placed = part_of(project, id).ok_or(NO_PART)?;
    let parts = Parts::none().with(id, Rc::new(crate::parts::placed(triangles, placed)));
    let model = parts.of(placed).ok_or_else(|| parts.why_not(placed))?;
    let part = OnTheAxis::of(project, model.triangles()).ok_or_else(|| parts.why_not(placed))?;
    let whole = OnTheAxis::about(project, &model.as_given());
    if let Some((from, to)) = gaps(&whole) {
        return Err(gaps_said(&placed.name, part.ends[0], [from, to]));
    }
    // To a ten-thousandth, as they are held then.
    let from_low = |x: f64| ((x - part.ends[0]) * 1e4).round() / 1e4 + 0.0;
    let of = |[from, to]: [f64; 2]| {
        let [from, to] = [from, to].map(from_low);
        let stretch = stretch_of(Some(from), Some(to), part.ends).ok()?;
        let across = peg(placed, &part, stretch).ok()?;
        Some((Peg { from, to, across, threads: nearest(across) }, stretch))
    };
    let round = round_for(&part.triangles, &part.outline, ROUND).into_iter().filter(|one| one.round);
    let found: Vec<(Peg, [f64; 2])> = round.flat_map(|one| level(&within(&part.outline, [one.from, one.to]))).filter_map(of).collect();
    let of = whole.iter().map(|t| {
        let along = |peg: &(Peg, [f64; 2])| on_the_skin(t, peg.0.across / 2.0, peg.1);
        let of_it = found.iter().enumerate().filter_map(|(i, peg)| Some((i as u16 + 1, along(peg)?)));
        of_it.reduce(|a, b| if b.1 > a.1 { b } else { a }).map_or(0, |(i, _)| i)
    });
    Ok(Pegs { of: of.collect(), pegs: found.into_iter().map(|(peg, _)| peg).collect() })
}

/// The points of an outline from one place along the bar to another.
fn within(outline: &Outline, [from, to]: [f64; 2]) -> Vec<[f64; 2]> {
    let mut points: Vec<[f64; 2]> = outline.points().iter().filter(|p| (from..=to).contains(&p[0])).copied().collect();
    if points.first().is_none_or(|p| p[0] > from) {
        points.insert(0, [from, outline.at(from)]);
    }
    if points.last().is_none_or(|p| p[0] < to) {
        points.push([to, outline.at(to)]);
    }
    points
}

/// The stretches of an outline that are of one thickness and [`LEAST`] long: the longest, and those
/// of what is left before and after it.
fn level(points: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let is_steep = |i: usize| (points[i + 1][1] - points[i][1]).abs() > STEEP * (points[i + 1][0] - points[i][0]);
    let Some(last) = points.len().checked_sub(1) else { return Vec::new() };
    let long = |[i, j]: [usize; 2]| points[j][0] - points[i][0];
    let mut longest = [0, 0];
    for i in (0..last).filter(|i| !is_steep(*i)) {
        if long([i, last]) <= long(longest) {
            break;
        }
        let [mut least, mut most] = [points[i][1]; 2];
        for j in i + 1..=last {
            (least, most) = (least.min(points[j][1]), most.max(points[j][1]));
            if 2.0 * (most - least) > ONE_THICKNESS {
                break;
            }
            if !is_steep(j - 1) && long([i, j]) > long(longest) {
                longest = [i, j];
            }
        }
    }
    let [i, j] = longest;
    if long(longest) < LEAST - 1e-6 {
        return Vec::new();
    }
    let mut out = level(&points[..=i]);
    out.push([points[i][0], points[j][0]]);
    out.extend(level(&points[j..]));
    out
}

/// How far along the bar a triangle lies on the skin of a peg so far `out` from the axis: none of one
/// that is not on it, as a chamfer's or an end face's.
fn on_the_skin(t: &Triangle, out: f64, [from, to]: [f64; 2]) -> Option<f64> {
    let [low, high] = t.iter().fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], p| [low.min(p[0]), high.max(p[0])]);
    let along = high.min(to) - low.max(from);
    let corner = |k: usize| [t[k][1], t[k][2]];
    let on = along > SAME_PLACE && (0..3).all(|k| {
        let [a, b] = [corner(k), corner((k + 1) % 3)];
        (length(a[0], a[1]) - out).abs() <= SKIN && point_segment_distance([0.0; 2], a, b) >= out - FLAT
    });
    on.then_some(along)
}

/// The thread of each table that a peg so thick `across` may be for: the first that is no thinner by its
/// name, by more than a peg's thickness may differ, and the coarsest of that size. So a peg drawn as thick
/// as a bought screw is, a little under the name, and one drawn by the name both have that one. One that
/// the step would refuse on it for its thickness is passed over.
fn nearest(across: f64) -> Vec<Nearest> {
    let of = |standard: &Standard| {
        let mut lines: Vec<&Line> = table(*standard).iter().filter(|line| line.diameter + ONE_THICKNESS >= across).collect();
        lines.sort_by(|a, b| a.diameter.total_cmp(&b.diameter).then(b.pitch.total_cmp(&a.pitch)));
        let line = lines.into_iter().find(|line| {
            let task = BarThread { diameter: line.diameter, pitch: line.pitch, ..BarThread::new(0) };
            said::peg_refused(&Numbers::typed(&task, 0.0), across).is_none()
        })?;
        Some(Nearest { standard: *standard, name: line.name, diameter: line.diameter, pitch: line.pitch })
    };
    Standard::ALL.iter().filter_map(of).collect()
}
