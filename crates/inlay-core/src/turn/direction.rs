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
//!   no quarter turn, which an edge has no shapes of, is stood as at a slant.
//! - **At a slant** they are found on the part itself turned
//!   ([`super::stood`]).
//! - **Their keys** say the angle ([`super::seen_from`]). What follows it is
//!   the shape's place on the part as `features` keys it, so that a part moved
//!   in the bar keeps the keys of its shapes: at a quarter angle in the axes
//!   of the part's file; at a slant in those axes turned as the part stands
//!   and as the bar is.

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
        Some(Err(Unlaid::Turned(_))) | None => turned(triangles, faces, placed, size, shape, angle)?,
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
    features_with(&stood.triangles, stood.faces.as_deref(), &stood.placed)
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
    let up = match lying {
        Lying::Lie(lie) => format!("seen from {}", lie.up().words()),
        Lying::Slant(slant) => format!("seen with the bar turned to {}", slant.angle()),
    };
    let here = lying.angle().filter(|_| project.base.held.on_axis());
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
