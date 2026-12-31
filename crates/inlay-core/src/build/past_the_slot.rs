//! What then holds the bar past the slot of a parting off that cuts it right through at a
//! part's far end, as far as the list tells before the stock is cut: what its line and the
//! refusal of a step past it say. What stands there is what the simulation finds
//! (`timeline::loose_on_a_bar`).
//!
//! - **A tailstock** holds nothing by itself: the piece is loose.
//! - **A second chuck** holds it alone, and nothing drives it, unless it was cut off further
//!   out too: the piece between is loose. A parting off further out is known to have done
//!   that. Of any other step that cuts past the slot it is not known, and only that is said
//!   which is true either way.

use super::counts::Counted;
use super::part_off::cut_off;
use super::turning_tasks::OnTheAxis;
use crate::axis::{FarEnd, Tips};
use crate::project::{Project, Step};

/// How the line of a parting off ends that says itself that it frees the bar past it: the
/// simulation then says of that only which part is in it.
pub(crate) const BAR_PAST_IT_LOOSE: &str = "only the chuck holds it then, and the bar past it is loose.";

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum PastIt {
    Loose,
    InTheSecondChuck,
    /// In the second chuck but for what a step above may have cut off.
    PerhapsInTheSecondChuck,
}

impl PastIt {
    /// Of the bar past `to`, where the slot ends, by the steps above step `index`.
    pub(super) fn of<'p>(counted: &Counted, index: usize, to: f64, at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>) -> PastIt {
        let project = counted.project;
        if Tips::of(project).is_none_or(|tips| tips.far_end() != FarEnd::Chuck) || cut_off(counted, index, at_hand).iter().any(|(end, _)| *end > to) {
            return PastIt::Loose;
        }
        let others = project.steps[..index].iter().filter(|step| step.task.cuts() && !step.task.cuts_while_turning() && !project.is_suppressed(step));
        if others.into_iter().any(|step| furthest(project, step) > to) { PastIt::PerhapsInTheSecondChuck } else { PastIt::InTheSecondChuck }
    }

    /// Of a part cut free at its far end: what holds it then, and the bar past it.
    pub(super) fn said(self) -> &'static str {
        match self {
            PastIt::Loose => BAR_PAST_IT_LOOSE,
            PastIt::InTheSecondChuck => "only the chuck holds it then. The second chuck alone holds the bar past it, and nothing drives that.",
            PastIt::PerhapsInTheSecondChuck => "only the chuck holds it then. Nothing drives the bar past it, and what of that does not reach the second chuck is loose.",
        }
    }

    /// Why a step that cuts there is refused.
    pub(super) fn why(self) -> &'static str {
        match self {
            PastIt::Loose => "that piece is loose",
            PastIt::InTheSecondChuck => "the second chuck alone holds that piece, and nothing drives it",
            PastIt::PerhapsInTheSecondChuck => "nothing drives that piece",
        }
    }
}

/// No less far along the bar than an edge of `step`, one that cuts at a fixed angle, comes:
/// its shapes and all of its widest tool past them. Without end where it holds no shape.
fn furthest(project: &Project, step: &Step) -> f64 {
    let Some(design) = project.design.as_ref().filter(|_| !step.region_ids.is_empty()) else { return f64::INFINITY };
    let rings = design.placed_regions(&step.region_ids).into_iter().map(|region| region.outer).chain(design.placed_lines(&step.region_ids));
    let far = rings.flatten().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max);
    let wide = project.tools.iter().filter(|tool| step.tool_ids().iter().any(|id| **id == tool.id)).map(|tool| tool.diameter).fold(0.0, f64::max);
    if far.is_finite() { far + wide } else { f64::INFINITY }
}
