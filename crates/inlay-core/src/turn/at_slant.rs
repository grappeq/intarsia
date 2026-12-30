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
//!   underside is (`build::in_the_bar`), and what could go into another part
//!   ([`super::in_the_way`]).

use super::seen_from::SeenFrom;
use super::shapes::face_of;
use super::stood::on_page;
use super::{Lying, Slant};
use crate::axis::Angle;
use crate::project::{Design, DesignRegion, Feature, FeatureKind, PlacedModel, Project, Step, Task, Up};

/// How far a part may reach past the bar, by its box or its shapes, and still
/// be inside it, mm: more than the numbers are rounded by, and no cut.
pub(super) const PAST: f64 = 0.005;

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
            tilt: None,
            scale: 1.0,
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
pub(super) fn outline_of(regions: &[DesignRegion], model: u32, angle: Angle) -> Option<([f64; 2], [f64; 2], f64)> {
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
            face.words_held(true)
        ));
    }
    not_built(step, angle)
        .or_else(|| lost(design, &held))
        .or_else(|| elsewhere(project, step, design, &held, angle))
        .or_else(|| super::beside::refusal(project, step, &held, angle))
}

/// Why shapes of a direction that are marked lost are not cut. They come to be
/// so in two ways: the page cannot carry them along as their part is moved
/// across the bar, lifted or turned in its place, and a new file of the part
/// may not have them.
fn lost(design: &Design, held: &[(&DesignRegion, &Feature)]) -> Option<String> {
    // Of a part that is gone there is nothing to write anew: `elsewhere` says so.
    let ids: Vec<String> =
        held.iter().filter(|(_, f)| f.lost && design.models.iter().any(|m| m.id == f.model)).map(|(r, _)| r.id.to_string()).collect();
    let (shapes, them) = match ids.as_slice() {
        [] => return None,
        [one] => (format!("Shape {one} was"), "it"),
        [first @ .., last] => (format!("Shapes {} and {last} were", first.join(", ")), "them"),
    };
    Some(format!("{shapes} found before the bar was changed, the part moved or turned, or its file replaced. Write the part's shapes anew, or take {them} out of the step."))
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
        // On the axis it waits at any angle, and is told so before this.
        (Task::Finish(_), _) => "Finishing to the model",
        _ => "A step of this kind on a part's shapes",
    };
    Some(format!(
        "{what} is not built yet with the bar turned to {angle}: a drilling and a pocket of its flat areas are. Use one of those, or cut it with the bar at 0°, 90°, 180° or 270°."
    ))
}

/// Why the shapes a step holds are not cut where they are: their part does
/// not stand inside the bar, or they are not where the part now is
/// ([`super::kept_place`]), as after the part was moved, turned or stood on
/// another side, or the bar given another size.
///
/// The outline of a part whose shapes are held is asked too: the part is laid
/// by it, and a pocket's ring of waste. So is that of every other part for a
/// pocket that is kept off it ([`super::beside`]).
fn elsewhere(project: &Project, step: &Step, design: &Design, held: &[(&DesignRegion, &Feature)], angle: Angle) -> Option<String> {
    let first = crate::views::size_of(project);
    let slant = Slant::of(angle)?;
    let seen = Lying::Slant(slant).size_in(project);
    let outlines: Vec<(&DesignRegion, &Feature)> = design
        .regions
        .iter()
        .filter_map(|r| Some((r, r.feature.as_ref()?)))
        .filter(|(_, f)| f.kind == FeatureKind::Outline && is_of(f, angle))
        .collect();
    let kept_off = super::beside::kept_off(step, held);
    let known = |f: &Feature| design.models.iter().any(|m| m.id == f.model);
    if let Some((shape, _)) = held.iter().find(|(_, f)| !known(f)) {
        return Some(format!("The part of shape {} is no longer in the drawing, so where the shape is to be cut is not known. Choose shapes of a part that is there.", shape.id));
    }
    design.models.iter().find_map(|placed| {
        let of_it = |(_, f): &&(&DesignRegion, &Feature)| f.model == placed.id && !f.lost;
        let holds = held.iter().any(|shape| of_it(&shape));
        let its: Vec<_> = held.iter().filter(of_it).chain(outlines.iter().filter(of_it).filter(|_| holds || kept_off)).collect();
        if its.is_empty() {
            return None;
        }
        if box_outside(placed, first) {
            return Some(super::direction::outside(placed, angle));
        }
        if !its.iter().all(|(r, f)| super::kept_place::is_there(&r.outer, f, placed, slant, first, seen)) {
            return Some(format!(
                "The shapes of \"{}\" seen with the bar turned to {angle} are not where the part is now: the part or the bar has changed since. Write the part's shapes anew.",
                placed.name
            ));
        }
        // Where they are the part's they say where it is: past what is seen of
        // the bar it is out of it.
        let (low, high) = round(its.iter().flat_map(|(r, _)| &r.outer));
        let outline = outline_of(&design.regions, placed.id, angle);
        let out = past(low[1], high[1], seen[1])
            || outline.is_some_and(|(low, high, floor)| past_front_or_back(placed, slant, first, seen, [low[1], high[1]], floor))
            || (holds && super::wholly_out::is(design, placed, super::room::Page { slant, first, seen }, super::lying::shape_of(project)));
        out.then(|| super::direction::outside(placed, angle))
    })
}

/// Whether the part surely stands out of the front or the back of the bar, a
/// rectangular one: its outline is seen from `across[0]` to `across[1]` across the page
/// and its bottom is `floor` up there.
///
/// The part has a point at each end of what is seen of it, no lower than its
/// bottom and no higher than its box. Wherever between the two that point is,
/// it is then past the front or the back. A part that may hang out, by up to
/// how far apart those heights are times the sine of the angle, is built with
/// a word of it ([`super::hangs_out`]): whether it does hangs on its triangles,
/// which are not at hand here.
fn past_front_or_back(placed: &PlacedModel, slant: Slant, first: [f64; 3], seen: [f64; 3], across: [f64; 2], floor: f64) -> bool {
    // Back from the page to how the bar first lay.
    let [_, [_, c, _], [_, s, _]] = slant.rotation();
    let [_, high] = turned_box(placed, slant, first, seen);
    across.into_iter().any(|y| {
        let deep = [floor, high[2]].map(|z| (y - seen[1] / 2.0) * c + (z - seen[2] / 2.0) * s + first[1] / 2.0);
        deep.iter().all(|&y| y < -PAST) || deep.iter().all(|&y| y > first[1] + PAST)
    })
}

/// Whether a stretch from `low` to `high` reaches past one from 0 to `most`.
fn past(low: f64, high: f64, most: f64) -> bool {
    low < -PAST || high > most + PAST
}

/// Whether the part stands out of the bar by its box: over the face first up,
/// and past the front or the back where the box is as large as the part, turned
/// by whole quarter turns.
pub(super) fn box_outside(placed: &PlacedModel, first: [f64; 3]) -> bool {
    let [_, front, _, back] = placed.bounds();
    let square = (placed.turn / 90.0 - (placed.turn / 90.0).round()).abs() < 1e-9;
    placed.lift + placed.size[2] > first[2] + PAST || (square && past(front, back, first[1]))
}

/// What a step tied to a part cuts from where to where as the material lies
/// at step `index`, for keeping its file by: the timeline has it of the whole
/// list and as the material first lay. Empty where the two are the same, and
/// for a step that is not tied.
///
/// They differ where the material is not as thick as it first lay, and where a
/// step of another side leaves more on the same floor, which the whole list
/// counts and this side does not. After a turn it is said of this side's steps
/// as the material first lay too, where that is another: a contour's tabs are
/// laid so ([`super::tabs`]).
pub(super) fn key(project: &Project, index: usize) -> String {
    let Some(step) = project.steps.get(index).filter(|step| step.from_model.is_some()) else {
        return String::new();
    };
    let of = |laid: &Project| laid.steps.get(index).map_or_else(String::new, |own| crate::heights::hangs_on(laid, own));
    let whole = crate::heights::hangs_on(project, step);
    let own = of(&super::as_it_lies(project, index));
    let mut key = if own == whole { String::new() } else { format!("|{own}") };
    if super::stretches(project)[index] > 0 {
        let first = of(&super::as_first_lay(project, index));
        if first != whole && first != own {
            key += &format!("|first {first}");
        }
    }
    key
}
