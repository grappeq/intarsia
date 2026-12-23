//! What a step cut into a round bar says of its depth.

use super::BarShape;
use crate::project::{Project, Step};

/// What is said of the depth of a step on drawn shapes, or on none, where the
/// stock is a round bar: the drawing lies level on the bar's highest line, so
/// a cut off the middle meets the bar only deeper down.
pub const FROM_THE_CROWN: &str = "The depth is counted from the crown, the round bar's highest line: off the middle the cut starts in air.";

/// [`FROM_THE_CROWN`] of such a step; None on any other stock, and of a step
/// tied to a part, which has its depths from the part.
pub(crate) fn crown_said(project: &Project, step: &Step) -> Option<String> {
    let round = project.base.held.bar().is_some_and(|bar| bar.shape == BarShape::Round);
    (round && step.from_model.is_none()).then(|| FROM_THE_CROWN.to_string())
}
