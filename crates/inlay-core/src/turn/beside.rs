//! The other parts of a project beside a pocket cut at a slant.
//!
//! A pocket on a part's outline is kept off the other parts by their outlines
//! of the same angle (`build::tied`), and clears a ring of waste round its own
//! part. Of a part with no such outline nothing is known there: the page marks
//! a direction's shapes lost once their part is moved across the bar, and a
//! part may never have had any. The ring would go through it.
//!
//! So a pocket that cuts round its part is refused beside such a part
//! ([`refusal`]). The box round that part would say where it may be, but it is
//! larger than the part, and a ring kept off it would leave waste standing
//! with no word. A drilling, and a pocket that stays inside its own shapes, are
//! asked for no other part.

use super::seen_from::SeenFrom;
use super::shapes::face_of;
use crate::axis::Angle;
use crate::project::{Design, DesignRegion, Feature, FeatureKind, Step, Task};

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

/// Why `step`, on the shapes `held` of `angle`, is not cut for another part of
/// `design`: it cuts round its own, and the drawing has no outline of the other
/// at that angle, or a lost one alone. An outline that is there is taken to be
/// where its part is, which [`super::at_slant`] asks first.
pub(super) fn refusal(design: &Design, step: &Step, held: &[(&DesignRegion, &Feature)], angle: Angle) -> Option<String> {
    let known = |model: u32| {
        design.regions.iter().filter_map(|r| r.feature.as_ref()).any(|f| {
            f.model == model && f.kind == FeatureKind::Outline && !f.lost && face_of(&f.key) == SeenFrom::Angle(angle)
        })
    };
    held.iter().filter(|(r, f)| cuts_round(step, r, f)).find_map(|(_, own)| {
        let other = design.models.iter().find(|m| m.id != own.model && !known(m.id))?;
        Some(format!(
            "\"{}\" has no shapes seen with the bar turned to {angle} where it is now, and Clear round the part could cut into it. Write its shapes for that angle, or set Clear round the part to 0.",
            other.name
        ))
    })
}
