//! What a step says that spends its time where it takes nothing off the bar.

use super::BarShape;
use crate::project::Project;
use crate::turn::{lyings, Lying};

/// Where step `index` runs without cutting, as it is said of its minutes. Of a
/// flat block all its box is material at first, and what does not stand there
/// is gone already. The box round a bar at a slant, or round a round one, has
/// room beside the bar where there never was any.
pub(crate) fn runs_in_air(project: &Project, index: usize) -> &'static str {
    let round = project.base.held.bar().is_some_and(|bar| bar.shape == BarShape::Round);
    if round || matches!(lyings(project).get(index), Some(Lying::Slant(_))) {
        "where there is no material"
    } else {
        "where the material is gone already"
    }
}
