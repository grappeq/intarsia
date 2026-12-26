//! Parting off ([`PartOff`]): what refuses it. No move of it is written yet.

use super::turning_tasks::{flat_mills, OnTheAxis, PartOff};
use crate::axis::{far_end_held, too_near_an_end};
use crate::project::{Project, Task};

/// How wide the slot is, in widths of the mill: it goes down at two places in
/// turn, so that it does not bind in a deep slot.
pub(super) const SLOT: f64 = 1.25;

/// What refuses a cut right through with nothing to hold the part.
pub const NOTHING_HOLDS: &str = "Nothing holds the part once it is cut free. Leave a neck.";

/// What refuses the step that can be said without the part's triangles: its
/// mill, a part that would come free, and where the part's `ends` along the
/// bar are known its slot, which lies in the waste at the low one.
pub(super) fn refusals(project: &Project, task: &PartOff, ends: Option<[f64; 2]>) -> Vec<String> {
    let mills = match flat_mills(project, &Task::PartOff(task.clone()), task.tool_id.as_slice()) {
        Ok(mills) => mills,
        Err(why) => return why,
    };
    let mut errors = Vec::new();
    if task.neck == 0.0 && !far_end_held(project) {
        errors.push(NOTHING_HOLDS.to_string());
    }
    if let (Some([low, _]), Some(mill)) = (ends, mills.first()) {
        errors.extend(too_near_an_end(project, &mills, [low - SLOT * mill.diameter, low], "The slot at the part's low end"));
    }
    errors
}

/// What refuses the step once the part is at hand, all of it; nothing is said
/// of one that is cut.
pub(super) fn checked(project: &Project, task: &PartOff, part: &OnTheAxis) -> Result<Vec<String>, Vec<String>> {
    let errors = refusals(project, task, Some(part.ends));
    if errors.is_empty() { Ok(Vec::new()) } else { Err(errors) }
}
