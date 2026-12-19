//! Tabs laid by spacing keep their place in the material after a turn.
//!
//! The tabs of a ring are spaced from where the tool comes in, and that is
//! picked in the frame the step is cut in: after a turn that mirrors the
//! drawing the cut goes round the other way, so that it still climbs, and
//! comes in elsewhere. So the tabs are worked out by building the same step
//! as the material first lay ([`super::as_first_lay`]), and taken ring by
//! ring to where the material lies at the step, as tabs worked out there
//! and not put by hand: same count, width and thickness, each whole on its
//! ring, and where the tool comes in kept off them as it is of any.

use super::{as_first_lay, lies, stretches};
use crate::build::{laid_tabs, Part};
use crate::ops::profile::LaidRing;
use crate::project::{Project, TabsBy, Task};

/// Of step `index`, cut after a turn, the tabs its part lays by spacing as
/// the material first lay, ring by ring, as they sit on the stock as it
/// lies at the step. None before the first turn, for a step or a part with
/// no tabs laid by spacing, and where the step cannot be built as the
/// material first lay: it then lays its own, as the material lies.
pub(crate) fn as_first_laid(project: &Project, index: usize, part: Part) -> Option<Vec<LaidRing>> {
    if stretches(project).get(index).is_none_or(|stretch| *stretch == 0) {
        return None;
    }
    let step = project.steps.get(index)?;
    if step.task.tabs_by() != Some(TabsBy::Spacing) {
        return None;
    }
    match (part, &step.task) {
        (Part::Pocket, Task::Contour { .. }) | (Part::Plug, Task::Flat { .. }) => {}
        _ => return None,
    }
    let lie = lies(project)[index];
    let (w, h) = project.design.as_ref()?.placed_size();
    let mut first = as_first_lay(project, index).into_owned();
    // A contour's way round does not hang on how long its tool's cutting
    // edges are, which the stock as it stands may let it go past: they are
    // not held against the depth here.
    if let Task::Contour { tool_id: Some(id), .. } = &step.task {
        for tool in first.tools.iter_mut().filter(|t| &t.id == id) {
            tool.flute_length = None;
        }
    }
    let laid = laid_tabs(&first, &step.id, part).ok()?;
    Some(laid.iter().map(|ring| ring.mapped(|q| lie.plan_point(q, w, h))).collect())
}
