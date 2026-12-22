//! The angle each step of a list on the 4th axis is cut at, for the page
//! and agents: beside [`crate::turn::StepSide`], which says the side.

use serde::Serialize;

use super::{takes, Angle};
use crate::project::{Project, Task};

/// How one step of a list on the axis stands to its turns.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StepAngle {
    /// The angle the bar is at as the step is cut; of a turn, once it is
    /// done. A suppressed turn leaves the bar where it was.
    pub angle: Angle,
    /// The step is a turn on the axis: made by the machine inside a file,
    /// neither done by hand nor a step that cuts.
    pub turns_on_axis: bool,
    /// Of a turn on the axis: the angle it turns to, suppressed or not.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub turns_to: Option<Angle>,
}

/// Each step of the list with its angle, in the order of the list; None for
/// a project on the bed.
pub fn step_angles(project: &Project) -> Option<Vec<StepAngle>> {
    if !project.base.held.on_axis() {
        return None;
    }
    let mut at = Angle::of(0.0)?;
    let steps = project.steps.iter().map(|step| {
        let turns_to = match step.task {
            Task::Turn(turn) if takes(project, turn) => turn.on_axis(),
            _ => None,
        };
        if let Some(to) = turns_to.filter(|_| !project.is_suppressed(step)) {
            at = to;
        }
        StepAngle { angle: at, turns_on_axis: turns_to.is_some(), turns_to }
    });
    Some(steps.collect())
}
