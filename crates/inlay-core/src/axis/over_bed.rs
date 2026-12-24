//! A bar that would hit the bed as it turns.
//!
//! No setting says how far the axis stands over the bed, but two say it
//! between them: how far the holder's underside is over the bed with Z fully
//! up (`machine.holderAboveBed`), and how far over the axis (`axisBelowTop`).
//! Both are measured to the same spot, so that the one less the other is it.
//! Neither has a default: with either missing nothing is known, and nothing
//! is asked.

use super::{module_of, said, swept};
use crate::project::Project;

/// Why no step is cut on the bar of `project`, in words, where it reaches as
/// far from the axis as the bed is. None on the bed, where it turns clear,
/// and where either height is not typed.
pub(super) fn hits_the_bed(project: &Project) -> Option<String> {
    let reaches = swept::of(project)?;
    let (over_bed, over_axis) = (project.machine.holder_above_bed?, module_of(project).axis_below_top?);
    let stands = over_bed - over_axis;
    if reaches < stands - super::refused::SAME {
        return None;
    }
    let heights = format!("with Z fully up the flat bottom of the nut that grips the tool is {} mm over the bed and {} mm over the axis", said(over_bed), said(over_axis));
    Some(if stands <= 0.0 {
        format!("The machine's settings put the 4th axis no higher than the bed: {heights}. Measure both again.")
    } else {
        format!(
            "The bar would hit the bed as it turns: it reaches {} mm from the 4th axis, which stands {} mm over the bed by the machine's settings: {heights}.",
            said((reaches * 100.0 - 1e-6).ceil() / 100.0),
            said(stands)
        )
    })
}
