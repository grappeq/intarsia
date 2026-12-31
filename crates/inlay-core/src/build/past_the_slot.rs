//! What then holds the bar past the slot of a parting off that cuts it right through at a
//! part's far end, as far as the list tells before the stock is cut: what its line and the
//! refusal of a step past it say. What stands there is what the simulation finds
//! (`timeline::loose_on_a_bar`).
//!
//! - **A tailstock** holds nothing by itself: the piece is loose.
//! - **A second chuck** holds it, and nothing drives it, unless it was cut off further out
//!   too: the piece between is loose. A parting off further out is known to have done that.
//!   Any other step above may have, and only that is said which is true either way. Such a
//!   step is not read here: the file of one that turns the bar is kept by the steps above
//!   that turn it too (`turning_tasks::key`), and would keep a line that is no longer true.

use super::counts::Counted;
use super::part_off::cut_off;
use super::turning_tasks::OnTheAxis;
use crate::axis::{FarEnd, Tips};

/// How the line of a parting off ends that says itself that it frees the bar past it: the
/// simulation then says of that only which part is in it.
pub(crate) const BAR_PAST_IT_LOOSE: &str = "only the chuck holds it then, and the bar past it is loose.";

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum PastIt {
    Loose,
    /// In a second chuck, but for what a step above may have cut off.
    NotDriven,
}

impl PastIt {
    /// Of the bar past `to`, where the slot ends, by the steps above step `index`.
    pub(super) fn of<'p>(counted: &Counted, index: usize, to: f64, at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>) -> PastIt {
        let second_chuck = Tips::of(counted.project).is_some_and(|tips| tips.far_end() == FarEnd::Chuck);
        if !second_chuck || cut_off(counted, index, at_hand).iter().any(|(end, _)| *end > to) { PastIt::Loose } else { PastIt::NotDriven }
    }

    /// Of a part cut free at its far end: what holds it then, and the bar past it.
    pub(super) fn said(self) -> &'static str {
        match self {
            PastIt::Loose => BAR_PAST_IT_LOOSE,
            PastIt::NotDriven => "only the chuck holds it then. Nothing drives the bar past it, and what of that does not reach the second chuck is loose.",
        }
    }

    /// Why a step that cuts there is refused.
    pub(super) fn why(self) -> &'static str {
        match self {
            PastIt::Loose => "that piece is loose",
            PastIt::NotDriven => "nothing drives that piece",
        }
    }
}
