//! A part's shapes of a direction: what is seen of the part from above with
//! the bar on the 4th axis turned to an angle, any angle, on a rectangular bar
//! or a round one.
//!
//! - **They lie on the direction's page**, as they are found there: the bar
//!   seen from above once it is turned to the angle, X from 0 along the bar, Y
//!   from the edge of the bar as it is seen, as wide as it is seen
//!   ([`super::Lying::size`]). It is the page the project has as the bar lies
//!   there ([`super::Slant::lay`]) and that of the stock's maps. Their heights
//!   are above the lowest the bar reaches there, so that a step built from the
//!   project as it lies turns them into depths below the highest the uncut bar
//!   reaches, as it does any shape's.
//! - **At 0, 90, 180 and 270 degrees** they are found by the placing a face's
//!   are ([`super::place::lying`]): at 90 on the page of the back edge and at
//!   270 on the front's, the very shapes of the edge but for the mark of their
//!   keys, on a round bar as on a rectangular one. At 180 they lie on the page
//!   as the bar then lies, where those of the face first underneath are kept
//!   as the material first lay. A part turned in its place by an angle that is
//!   no quarter turn, or tilted, which an edge has no shapes of, has none at
//!   90 and 270 degrees either: no step could cut them.
//! - **At a slant** they are found on the part itself turned
//!   ([`super::stood`]).
//! - **Their keys** say the angle ([`super::seen_from`]). What follows it is
//!   the shape's place on the part as `features` keys it, so that a part moved
//!   in the bar keeps the keys of its shapes: at a quarter angle in the axes
//!   of the part's file; at a slant in those axes turned as the part stands
//!   and as the bar is, and after it how the part stands and where its own
//!   box begins in those axes ([`super::kept_place`]), so that a shape no
//!   longer where its part is is known.

use super::place::Unlaid;
use super::seen_from::keyed_at;
use super::shapes::face_of;
use super::stood::stood;
use super::{lyings, Lying};
use crate::axis::{Angle, BarShape};
use crate::features::{features_with, Features};
use crate::holes::PartFace;
use crate::model::Triangle;
use crate::project::{PlacedModel, Project};

/// The shapes of a part with the bar turned to `angle`, as [`features_with`]
/// finds them for the face first up: `triangles` and `faces` those of the
/// model's file, `placed` the part as it is placed in the material as it first
/// lies, the bar `size` large there and of the section `shape`. See the
/// module's notes for where they lie and how they are keyed.
///
/// Fails, in words, as [`features_with`] does, and for a part that does not
/// stand inside the bar.
pub fn features_of_direction(
    triangles: &[Triangle],
    faces: Option<&[PartFace]>,
    placed: &PlacedModel,
    size: [f64; 3],
    shape: BarShape,
    angle: Angle,
) -> Result<Features, String> {
    let found = match angle.lie().map(|lie| super::place::lying(placed, lie, size)) {
        Some(Ok(lying)) => features_with(triangles, faces, &lying)?,
        Some(Err(Unlaid::TooHigh | Unlaid::Outside)) => return Err(outside(placed, angle)),
        Some(Err(Unlaid::Turned(turn))) => return Err(askew(placed, turn, angle)),
        Some(Err(Unlaid::Tilted)) => return Err(tilted(placed, angle)),
        None => turned(triangles, faces, placed, size, shape, angle)?,
    };
    let keyed = |key: String| if key.is_empty() { key } else { keyed_at(angle, &key) };
    let shapes = found
        .shapes
        .into_iter()
        .map(|mut shape| {
            shape.feature.key = keyed(shape.feature.key);
            for area in &mut shape.feature.areas {
                area.key = keyed(std::mem::take(&mut area.key));
            }
            shape
        })
        .collect();
    Ok(Features { shapes, ..found })
}

/// What [`features_with`] finds of the part turned as the bar is
/// ([`super::stood`]), at any angle.
pub(super) fn turned(
    triangles: &[Triangle],
    faces: Option<&[PartFace]>,
    placed: &PlacedModel,
    size: [f64; 3],
    shape: BarShape,
    angle: Angle,
) -> Result<Features, String> {
    placed.validate()?;
    let stood = stood(triangles, faces, placed, size, shape, angle).ok_or_else(|| outside(placed, angle))?;
    let mut found = features_with(&stood.triangles, stood.faces.as_deref(), &stood.placed)?;
    let stands = super::kept_place::said(placed, stood.corner);
    for shape in &mut found.shapes {
        shape.feature.key = super::kept_place::with(&shape.feature.key, &stands);
    }
    Ok(found)
}

/// Of a part turned in its place by `turn` degrees, not a whole number of
/// quarter turns, with the bar at 90 or 270 degrees: why nothing of it is cut.
fn askew(placed: &PlacedModel, turn: f64, angle: Angle) -> String {
    format!(
        "\"{}\" is turned by {} degrees in its place: its shapes are not cut with the bar turned to {angle}. Turn it by a whole number of quarter turns in its place, or cut it with the bar at another angle.",
        placed.name,
        super::said(turn)
    )
}

/// Of a tilted part, with the bar at 90 or 270 degrees: why nothing of it is
/// cut.
fn tilted(placed: &PlacedModel, angle: Angle) -> String {
    format!(
        "\"{}\" is tilted in its place: its shapes are not cut with the bar turned to {angle}. Stand it with one of its sides squarely up, or cut it with the bar at another angle.",
        placed.name
    )
}

pub(super) fn outside(placed: &PlacedModel, angle: Angle) -> String {
    format!("\"{}\" does not stand inside the bar: it has no shapes seen with the bar turned to {angle}. Place it inside the bar.", placed.name)
}

/// For a step at `index` that cuts and holds a part's shape of a direction:
/// the words that refuse it, naming the angle the shape is seen from and how
/// the material lies at the step. With the bar at that very angle: at 0, 90,
/// 180 or 270 the words that point to the shapes of the face up, which are the
/// same ones; None at a slant, where a step is built on them
/// ([`super::at_slant`]). None for a step that holds none.
///
/// Where the part itself cannot be placed as the material lies there are no
/// shapes of the face up to point to: that is said instead, alone.
pub(crate) fn refusal(project: &Project, index: usize) -> Option<String> {
    let step = project.steps.get(index).filter(|step| step.task.cuts())?;
    let lying = lyings(project).get(index).copied()?;
    let mut held = project
        .design
        .iter()
        .flat_map(|d| &d.regions)
        .filter(|r| step.region_ids.contains(&r.id))
        .filter_map(|r| r.feature.as_ref())
        .filter_map(|f| face_of(&f.key).angle())
        .peekable();
    let first = *held.peek()?;
    if let Some(unlaid) = unlaid(project, step, lying) {
        return Some(unlaid);
    }
    let on_axis = project.base.held.on_axis();
    let up = match lying {
        Lying::Lie(lie) => format!("seen from {}", lie.up().words_held(on_axis)),
        Lying::Slant(slant) => format!("seen with the bar turned to {}", slant.angle()),
    };
    let here = lying.angle().filter(|_| on_axis);
    let Some(here) = here else {
        return Some(format!(
            "Its shapes are the part's seen with a bar turned to {first} on the 4th axis, and the material is held on the bed: choose the part's shapes {up}."
        ));
    };
    if let Some(other) = held.find(|angle| *angle != here) {
        return Some(format!(
            "Its shapes are the part's seen with the bar turned to {other}, and here the bar is turned to {here}: choose the part's shapes {up}, or move the step."
        ));
    }
    lying.lie().map(|_| format!("Its shapes are the part's seen with the bar turned to {here}: no step cuts such shapes yet. Choose the part's shapes {up}."))
}

/// Of a step on shapes of a direction: why the first part it holds shapes of
/// that cannot be placed as the material lies there is not cut, in words. None
/// where each can be, and at a slant.
fn unlaid(project: &Project, step: &crate::project::Step, lying: Lying) -> Option<String> {
    let lie = lying.lie()?;
    let design = project.design.as_ref()?;
    let size = crate::views::size_of(project);
    let held = design.regions.iter().filter(|r| step.region_ids.contains(&r.id)).filter_map(|r| r.feature.as_ref());
    held.filter_map(|f| design.models.iter().find(|m| m.id == f.model)).find_map(|placed| {
        let why = super::place::lying(placed, lie, size).err()?;
        Some(match (why, lying.angle().filter(|_| project.base.held.on_axis())) {
            (Unlaid::Turned(turn), Some(angle)) => askew(placed, turn, angle),
            (Unlaid::Tilted, Some(angle)) => tilted(placed, angle),
            _ => why.step_words(placed, lie, project.base.held.on_axis()),
        })
    })
}
