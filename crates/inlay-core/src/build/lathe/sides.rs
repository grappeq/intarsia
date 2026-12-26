//! What of a part's surface the lathe profiles of the list come to, for what is said of the
//! faces that no side reaches (`turn::unreached`): the mill stands beside the bar at every
//! angle there, whichever face is up.
//!
//! **Which profiles count as cut is the caller's to say**: no stock is worked out here. The
//! page asks with the others left out (`asTurned` in `web/src/model/turnedParts.ts`), by what
//! the list says of each ([`crate::build::counts`]). What one leaves standing is the stock's to say.

use super::stretch;
use crate::build::turning_tasks::OnTheAxis;
use crate::lathe::Outline;
use crate::model::Triangle;
use crate::project::{Project, Task};
use crate::toolpath::P3;

/// How far inside the outline a place still counts as on it, mm: a round face is made of flat
/// triangles. As where a part is asked to be round.
const WITHIN: f64 = 0.05;
/// How near a shoulder is asked to each side of it, mm.
const BESIDE: f64 = 1e-3;

/// The surface of a part that is turned.
pub(crate) struct TurnedSides {
    outline: Outline,
    /// From where to where along the bar it is turned.
    stretches: Vec<[f64; 2]>,
    /// The bar's axis: Y, and Z from the bottom, as the bar first lies.
    axis: [f64; 2],
}

impl TurnedSides {
    /// Of `part`, the triangles of the part `model` as the bar first lies. None where no
    /// profile of the list that is not suppressed turns it.
    pub(crate) fn of(project: &Project, model: u32, part: &[Triangle]) -> Option<TurnedSides> {
        let profiles = || {
            project.steps.iter().filter(|step| !project.is_suppressed(step)).filter_map(|step| match &step.task {
                Task::Lathe(task) if task.model == model => Some(task),
                _ => None,
            })
        };
        if !project.base.held.on_axis() || profiles().next().is_none() {
            return None;
        }
        let OnTheAxis { outline, ends, .. } = OnTheAxis::of(project, part)?;
        let stretches: Vec<[f64; 2]> = profiles().filter_map(|task| stretch(task, ends).ok()).collect();
        let [_, deep, thick] = crate::views::size_of(project);
        (!stretches.is_empty()).then_some(TurnedSides { outline, stretches, axis: [deep / 2.0, thick / 2.0] })
    }

    /// Whether the place `p` of the part's surface is on what is turned: nothing of the part
    /// is further from the axis there. On a shoulder all of its face is, down to the thinner
    /// side.
    pub(crate) fn come_to(&self, [x, y, z]: P3) -> bool {
        let within = self.stretches.iter().any(|[from, to]| (from - BESIDE..=to + BESIDE).contains(&x));
        within && (y - self.axis[0]).hypot(z - self.axis[1]) >= self.outline.at(x - BESIDE).min(self.outline.at(x + BESIDE)) - WITHIN
    }
}
