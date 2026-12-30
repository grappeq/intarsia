//! What of a part's surface the lathe profiles of the list come to, for what is said of the
//! faces that no side reaches (`turn::unreached`): the mill stands beside the bar at every
//! angle there, whichever face is up. One on picked faces comes to those alone, wherever they
//! are, and to nothing beside them.
//!
//! **Which profiles count as cut is the caller's to say**: no stock is worked out here. The
//! page asks with the others left out (`asTurned` in `web/src/model/turnedParts.ts`), by what
//! the list says of each ([`crate::build::counts`]). What one leaves standing is the stock's to say.

use super::stretch;
use crate::build::turning_tasks::OnTheAxis;
use crate::geom::length;
use crate::lathe::faces::Faces;
use crate::lathe::Outline;
use crate::model::Triangle;
use crate::project::{PlacedModel, Project};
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
    /// By triangle, whether it is of a face that is picked.
    picked: Vec<bool>,
}

impl TurnedSides {
    /// Of `part`, the triangles of `placed` as the bar first lies, in the order of its file,
    /// where it has the own box `own` ([`PlacedModel::own_box`]). None where no profile of the
    /// list that is not suppressed turns it.
    pub(crate) fn of(project: &Project, placed: &PlacedModel, part: &[Triangle], own: Option<(P3, P3)>) -> Option<TurnedSides> {
        let steps = || project.steps.iter().filter(|step| !project.is_suppressed(step) && step.task.turned_part() == Some(placed.id));
        let profiles = || steps().filter_map(|step| step.task.all_round());
        let picked = picked_of(steps().filter_map(|step| step.task.picked_faces()), placed, part, own);
        if !project.base.held.on_axis() || (profiles().next().is_none() && !picked.contains(&true)) {
            return None;
        }
        let OnTheAxis { outline, ends, .. } = OnTheAxis::of(project, part)?;
        let stretches: Vec<[f64; 2]> = profiles().filter_map(|task| stretch(task, ends).ok()).collect();
        let [_, deep, thick] = crate::views::size_of(project);
        (!stretches.is_empty() || picked.contains(&true)).then_some(TurnedSides { outline, stretches, axis: [deep / 2.0, thick / 2.0], picked })
    }

    /// Whether triangle `at` of the part is of a face that a profile on picked faces cuts.
    pub(crate) fn picked(&self, at: usize) -> bool {
        self.picked.get(at).is_some_and(|picked| *picked)
    }

    /// Whether the place `p` of the part's surface is on what is turned: nothing of the part
    /// is further from the axis there. On a shoulder all of its face is, down to the thinner
    /// side.
    pub(crate) fn come_to(&self, [x, y, z]: P3) -> bool {
        let within = self.stretches.iter().any(|[from, to]| (from - BESIDE..=to + BESIDE).contains(&x));
        within && length(y - self.axis[0], z - self.axis[1]) >= self.outline.at(x - BESIDE).min(self.outline.at(x + BESIDE)) - WITHIN
    }
}

/// By triangle of `part`, whether it is of one of `faces`. A face that is not as it was read is
/// none: its step is refused.
fn picked_of<'a>(faces: impl Iterator<Item = &'a Faces>, placed: &PlacedModel, part: &[Triangle], own: Option<(P3, P3)>) -> Vec<bool> {
    let mut picked = Vec::new();
    let Some(own) = own else { return picked };
    for run in faces.flat_map(|faces| &faces.picked).filter_map(|face| face.run(part, &|p| placed.unplace(p, own))) {
        picked.resize(part.len(), false);
        picked[run].fill(true);
    }
    picked
}
