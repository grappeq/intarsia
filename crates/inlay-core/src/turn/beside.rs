//! The other parts of a project beside a pocket cut at a slant.
//!
//! A pocket on a part's outline is kept off the other parts by their outlines
//! of the same angle (`build::tied`), and clears a ring of waste round its own
//! part. Of a part with no such outline nothing is known there: the page marks
//! a direction's shapes lost once their part is moved across the bar, and a
//! part may never have had any. The ring would go through it.
//!
//! So a pocket that cuts round its part is refused beside such a part
//! ([`refusal`]), and told what mends it: no ring; its shapes of that
//! angle written, only where it has some ([`stands`]). The box round that part
//! would say where it may be, but it is larger than the part, and a ring kept
//! off it would leave waste standing with no word. A drilling, and a pocket
//! that stays inside its own shapes, are not asked for here: once their file is
//! made it is held against every other part ([`super::in_the_way`]).

use super::seen_from::SeenFrom;
use super::shapes::face_of;
use crate::axis::{Angle, BarShape};
use crate::geom::length;
use crate::project::{DesignRegion, Feature, FeatureKind, PlacedModel, Project, Step, Task};

/// Whether what `step` cuts of the shapes it holds is kept off the other
/// parts by their outlines: a pocket on an outline, or on an area an older app
/// wrote open.
pub(super) fn kept_off(step: &Step, held: &[(&DesignRegion, &Feature)]) -> bool {
    matches!(step.task, Task::Pocket { .. }) && held.iter().any(|(_, f)| f.kind == FeatureKind::Outline || f.open.is_some())
}

/// Whether `step` cuts past the shape `region`, into the waste round its part:
/// a pocket with a ring to clear, where an area it clears is open to it.
fn cuts_round(step: &Step, region: &DesignRegion, feature: &Feature) -> bool {
    let Some(tie) = step.from_model.as_ref().filter(|tie| matches!(step.task, Task::Pocket { .. }) && tie.margin > 0.0) else {
        return false;
    };
    let picked = tie.levels_of(region.id);
    feature.open.is_some()
        || (feature.kind == FeatureKind::Outline
            && feature.areas.iter().any(|area| area.open && picked.is_none_or(|keys| keys.contains(&area.key))))
}

/// Whether a part stands inside the bar as it first lay, `first` large and of
/// the section `shape`, and so has shapes at every slant: by the box round it.
/// None where that box does not tell, as of a part turned in its place or a
/// round one in a round bar.
pub(super) fn stands(placed: &PlacedModel, first: [f64; 3], shape: BarShape) -> Option<bool> {
    if super::at_slant::box_outside(placed, first) {
        return Some(false);
    }
    let [_, front, _, back] = placed.bounds();
    let (low, high) = (placed.lift, placed.lift + placed.size[2]);
    let inside = match shape {
        BarShape::Rectangular => front >= 0.0 && back <= first[1] && low >= 0.0 && high <= first[2],
        BarShape::Round => [front, back].iter().all(|y| [low, high].iter().all(|z| length(y - first[1] / 2.0, z - first[2] / 2.0) <= first[2] / 2.0)),
    };
    inside.then_some(true)
}

/// Why `step`, on the shapes `held` of `angle`, is not cut for another part of
/// `project`: it cuts round its own, and the drawing has no outline of the other
/// at that angle, or a lost one alone. An outline that is there is taken to be
/// where its part is, which [`super::at_slant`] asks first.
pub(super) fn refusal(project: &Project, step: &Step, held: &[(&DesignRegion, &Feature)], angle: Angle) -> Option<String> {
    let design = project.design.as_ref()?;
    let known = |model: u32| {
        design.regions.iter().filter_map(|r| r.feature.as_ref()).any(|f| {
            f.model == model && f.kind == FeatureKind::Outline && !f.lost && face_of(&f.key) == SeenFrom::Angle(angle)
        })
    };
    held.iter().filter(|(r, f)| cuts_round(step, r, f)).find_map(|(_, own)| {
        let other = design.models.iter().find(|m| m.id != own.model && !known(m.id))?;
        let mend = match stands(other, crate::views::size_of(project), super::lying::shape_of(project)) {
            Some(true) => "Write its shapes for that angle, or set Clear round the part to 0.",
            Some(false) => "Set Clear round the part to 0.",
            None => "Set Clear round the part to 0, or, if it stands inside the bar, write its shapes for that angle.",
        };
        Some(format!(
            "\"{}\" has no shapes seen with the bar turned to {angle} where it is now, and Clear round the part could cut into it. {mend}",
            other.name
        ))
    })
}
