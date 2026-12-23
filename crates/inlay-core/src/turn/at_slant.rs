//! A step on a part's shapes with the bar on the 4th axis at a slant: what of
//! the part the project holds as the bar lies there ([`lay`]), which steps are
//! cut on it and the words for the others ([`refusal`]).
//!
//! - **The shapes** of the very angle are on the page as they were found
//!   ([`super::direction`]): their heights are above the lowest the bar reaches
//!   there, and the project's thickness is how high the bar is seen, so a
//!   depth is counted below the highest the uncut bar reaches at that angle,
//!   never as the bar first lay.
//! - **The part** is the box round it as it stands there: along and across the
//!   outline the drawing has of it at the angle, its bottom that outline's.
//!   How high it reaches is by its box as it first lay, turned: at least as
//!   high as the part. No triangles are at hand here, so a step that works
//!   from them is not cut.
//! - **A drilling and a pocket** of the part's shapes are cut, their depths
//!   the part's. A contour, a chamfer, a thread and a pocket down to the part
//!   are refused, and once a file is made what would leave the bar through its
//!   underside is (`build::in_the_bar`).

use super::seen_from::SeenFrom;
use super::shapes::face_of;
use super::stood::on_page;
use super::{Lying, Slant};
use crate::axis::Angle;
use crate::project::{Design, DesignRegion, Feature, FeatureKind, PlacedModel, Project, Step, Task, Up};

/// How far a shape may lie past the part it is of before it is taken for one
/// of the part as it lay elsewhere, mm.
const ELSEWHERE: f64 = 0.05;

/// Lays the parts of `design` and their shapes as the bar lies at `slant`:
/// `first` the bar's size as it first lay, `seen` as it is seen there. What
/// is not a shape of that angle goes.
pub(super) fn lay(design: &mut Design, slant: Slant, first: [f64; 3], seen: [f64; 3]) {
    design.regions.retain(|r| r.feature.as_ref().is_some_and(|f| is_of(f, slant.angle())));
    for placed in &mut design.models {
        let [mut low, mut high] = turned_box(placed, slant, first, seen);
        for k in 0..3 {
            low[k] = low[k].max(0.0);
            high[k] = high[k].min(seen[k]);
        }
        if let Some((a, b, floor)) = outline_of(&design.regions, placed.id, slant.angle()) {
            for k in 0..2 {
                (low[k], high[k]) = (a[k], b[k]);
            }
            low[2] = floor.max(0.0);
        }
        *placed = PlacedModel {
            up: Up::PlusZ,
            turn: 0.0,
            at: [low[0], low[1]],
            lift: low[2],
            size: [0, 1, 2].map(|k| (high[k] - low[k]).max(PlacedModel::LEAST_SIZE)),
            ..placed.clone()
        };
    }
}

/// Whether `feature` is a shape seen with the bar turned to `angle`.
fn is_of(feature: &Feature, angle: Angle) -> bool {
    face_of(&feature.key) == SeenFrom::Angle(angle)
}

/// The box round the part's own box, turned with the bar: its lowest and its
/// highest corner on the page. The part is inside it.
fn turned_box(placed: &PlacedModel, slant: Slant, first: [f64; 3], seen: [f64; 3]) -> [[f64; 3]; 2] {
    let page = on_page(slant.rotation(), first, seen);
    let [x0, y0, x1, y1] = placed.bounds();
    let corners = [y0, y1].into_iter().flat_map(|y| [placed.lift, placed.lift + placed.size[2]].map(|z| [y, z]));
    let (mut low, mut high) = ([x0, f64::INFINITY, f64::INFINITY], [x1, f64::NEG_INFINITY, f64::NEG_INFINITY]);
    for [y, z] in corners {
        let p = page([x0, y, z]);
        for k in 1..3 {
            low[k] = low[k].min(p[k]);
            high[k] = high[k].max(p[k]);
        }
    }
    [low, high]
}

/// The box round points on the page.
fn round<'a>(points: impl Iterator<Item = &'a [f64; 2]>) -> ([f64; 2], [f64; 2]) {
    points.fold(([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]), |(low, high), p| {
        ([low[0].min(p[0]), low[1].min(p[1])], [high[0].max(p[0]), high[1].max(p[1])])
    })
}

/// The box round the outline of part `model` at `angle` among `regions`, and
/// how high the part's bottom is there. None where the drawing has none.
fn outline_of(regions: &[DesignRegion], model: u32, angle: Angle) -> Option<([f64; 2], [f64; 2], f64)> {
    let its: Vec<(&DesignRegion, f64)> = regions
        .iter()
        .filter_map(|r| Some((r, r.feature.as_ref()?)))
        .filter(|(_, f)| f.model == model && f.kind == FeatureKind::Outline && !f.lost && is_of(f, angle))
        .map(|(r, f)| (r, f.floor))
        .collect();
    let floor = its.iter().map(|(_, floor)| *floor).reduce(f64::min)?;
    let (low, high) = round(its.iter().flat_map(|(r, _)| &r.outer));
    Some((low, high, floor))
}

/// For a step at `index` that cuts, the bar turned to `angle`, a slant: why
/// it is not cut on the part's shapes it holds, in words. None for one that
/// holds none and takes nothing from a part, as a facing of the whole stock,
/// and for a drilling and a pocket that take their depths from the part, on
/// its shapes of that angle.
pub(super) fn refusal(project: &Project, index: usize, angle: Angle) -> Option<String> {
    let step = project.steps.get(index)?;
    let design = project.design.as_ref()?;
    let held: Vec<(&DesignRegion, &Feature)> =
        design.regions.iter().filter(|r| step.region_ids.contains(&r.id)).filter_map(|r| Some((r, r.feature.as_ref()?))).collect();
    if held.is_empty() && step.from_model.is_none() {
        return None;
    }
    if let Some(of_a_direction) = super::direction::refusal(project, index) {
        return Some(of_a_direction);
    }
    let of_a_face = held.iter().find_map(|(_, f)| match face_of(&f.key) {
        SeenFrom::Face(face) => Some(face),
        SeenFrom::Angle(_) => None,
    });
    if let Some(face) = of_a_face {
        return Some(format!(
            "Its shapes are the part's seen from {}, and here the bar is turned to {angle}: choose the part's shapes seen with the bar turned to {angle}, or move the step.",
            face.words()
        ));
    }
    not_built(step, angle).or_else(|| elsewhere(project, design, &held, angle))
}

/// Why a step of this kind is not cut on a part's shapes at a slant.
fn not_built(step: &Step, angle: Angle) -> Option<String> {
    let what = match (&step.task, &step.from_model) {
        (Task::Pocket { .. }, Some(tie)) if tie.to_model.is_some() => "A pocket down to the part",
        (Task::Pocket { .. } | Task::Drill { .. }, Some(_)) => return None,
        (Task::Pocket { .. } | Task::Drill { .. }, None) => {
            return Some(format!("With the bar turned to {angle} a step on a part's shapes is cut only to the part's own depths. Take its depths from the part."));
        }
        (Task::Contour { .. }, _) => "A contour on a part's shapes",
        (Task::Chamfer { .. }, _) => "A chamfer on a part's shapes",
        (Task::Thread { .. }, _) => "A thread on a part's shapes",
        _ => "A step of this kind on a part's shapes",
    };
    Some(format!(
        "{what} is not built yet with the bar turned to {angle}: a drilling and a pocket of its flat areas are. Use one of those, or cut it with the bar at 0°, 90°, 180° or 270°."
    ))
}

/// Why the shapes a step holds are not cut where they are: their part does
/// not stand inside the bar, or they are not where the part now is, as after
/// the part was moved or the bar given another size.
///
/// This finds much of that and not all of it: without the part's triangles its
/// place across the bar is known by the box round it alone.
fn elsewhere(project: &Project, design: &Design, held: &[(&DesignRegion, &Feature)], angle: Angle) -> Option<String> {
    let first = crate::views::size_of(project);
    let slant = Slant::of(angle)?;
    let seen = Lying::Slant(slant).size_in(project);
    design.models.iter().find_map(|placed| {
        let its: Vec<_> = held.iter().filter(|(_, f)| f.model == placed.id && !f.lost).collect();
        if its.is_empty() {
            return None;
        }
        if placed.lift + placed.size[2] > first[2] + ELSEWHERE {
            return Some(super::direction::outside(placed, angle));
        }
        let [low, high] = turned_box(placed, slant, first, seen);
        let past = |v: f64, k: usize| v < low[k] - ELSEWHERE || v > high[k] + ELSEWHERE;
        let square = (placed.turn / 90.0 - (placed.turn / 90.0).round()).abs() < 1e-9;
        let outline = outline_of(&design.regions, placed.id, angle).is_some_and(|(a, b, floor)| {
            let along = square && ((a[0] - low[0]).abs() > ELSEWHERE || (b[0] - high[0]).abs() > ELSEWHERE);
            along || past(floor, 2) || (0..2).any(|k| past(a[k], k) || past(b[k], k))
        });
        let shape = its.iter().any(|(r, f)| {
            let (a, b) = round(r.outer.iter());
            past(f.floor, 2) || f.top.is_some_and(|top| past(top, 2)) || (0..2).any(|k| past((a[k] + b[k]) / 2.0, k))
        });
        (outline || shape).then(|| {
            format!(
                "The shapes of \"{}\" seen with the bar turned to {angle} are not where the part is now: the part or the bar has changed since. Write the part's shapes anew.",
                placed.name
            )
        })
    })
}

/// What a step tied to a part cuts from where to where as the material lies
/// at step `index`, for keeping its file by: the timeline has it as the
/// material first lay, which is another where the material is not as thick as
/// it lies. Empty where it is, and for a step that is not tied.
pub(super) fn key(project: &Project, index: usize) -> String {
    if project.steps.get(index).is_none_or(|step| step.from_model.is_none()) {
        return String::new();
    }
    let lying = super::lyings(project).get(index).copied().unwrap_or(Lying::FIRST);
    if lying == Lying::FIRST || lying.size_in(project)[2] == project.base.thickness {
        return String::new();
    }
    let laid = super::as_it_lies(project, index);
    laid.steps.get(index).map_or_else(String::new, |own| format!("|{}", crate::heights::hangs_on(&laid, own)))
}
