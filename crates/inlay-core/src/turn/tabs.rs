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
//!
//! Where the step cannot be built as the material first lay, it lays its
//! own tabs by spacing as the material lies, at other places of the
//! material, and says so ([`FirstLaid::said`]).

use super::{as_first_lay, lies, stretches};
use crate::build::{laid_tabs, Built, Part};
use crate::ops::profile::LaidRing;
use crate::project::{Project, TabsBy, Task};

/// What a step's part has of its tabs as the material first lay.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum FirstLaid {
    /// Nothing to give: before the first turn, or for a step or a part with
    /// no tabs laid by spacing.
    Not,
    /// The tabs as the material first lay, ring by ring, as they sit on the
    /// stock as it lies at the step.
    Laid(Vec<LaidRing>),
    /// The step could not be built as the material first lay: it lays its
    /// own, as the material lies.
    Failed,
}

/// Said of a step whose tabs could not be worked out as the material first
/// lay.
pub(crate) const SPACED_ANEW: &str =
    "Its tabs are spaced anew as the material lies now, at other places of the material than as it first lay: the step could not be built that way.";

impl FirstLaid {
    /// The tabs to give the build, where there are any.
    pub(crate) fn tabs(&self) -> Option<&[LaidRing]> {
        match self {
            FirstLaid::Laid(laid) => Some(laid),
            _ => None,
        }
    }

    /// The step's file, with a warning where its tabs could not be laid as
    /// the material first lay.
    pub(crate) fn said(&self, mut built: Built) -> Built {
        if *self == FirstLaid::Failed {
            built.warnings.push(SPACED_ANEW.to_string());
        }
        built
    }
}

/// Of step `index`, cut after a turn, the tabs its part lays by spacing as
/// the material first lay, ring by ring, as they sit on the stock as it
/// lies at the step: see [`FirstLaid`].
pub(crate) fn as_first_laid(project: &Project, index: usize, part: Part) -> FirstLaid {
    if stretches(project).get(index).is_none_or(|stretch| *stretch == 0) {
        return FirstLaid::Not;
    }
    let Some(step) = project.steps.get(index) else {
        return FirstLaid::Not;
    };
    if step.task.tabs_by() != Some(TabsBy::Spacing) {
        return FirstLaid::Not;
    }
    match (part, &step.task) {
        (Part::Pocket, Task::Contour { .. }) | (Part::Plug, Task::Flat { .. }) => {}
        _ => return FirstLaid::Not,
    }
    let lie = lies(project)[index];
    let Some((w, h)) = project.design.as_ref().map(|design| design.placed_size()) else {
        return FirstLaid::Failed;
    };
    let mut first = as_first_lay(project, index).into_owned();
    // A contour's way round does not hang on how long its tool's cutting
    // edges are, which the stock as it stands may let it go past: they are
    // not held against the depth here.
    if let Task::Contour { tool_id: Some(id), .. } = &step.task {
        for tool in first.tools.iter_mut().filter(|t| &t.id == id) {
            tool.flute_length = None;
        }
    }
    match laid_tabs(&first, &step.id, part) {
        Ok(laid) => FirstLaid::Laid(laid.iter().map(|ring| ring.mapped(|q| lie.plan_point(q, w, h))).collect()),
        Err(_) => FirstLaid::Failed,
    }
}
