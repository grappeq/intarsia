//! What a file of a step tied to the model notes at its end: what it cuts otherwise than when
//! the step was last generated, what it leaves nothing on, what it is typed to cut short.
//!
//! The first of these hangs on when that was, which changes nothing that is cut: a file kept
//! from before is told again by it ([`noted_now`]), and not built again for it.

use super::Built;
use crate::heights::{self, ShapeCut};
use crate::project::{Project, Step, Task};

/// Of a step tied to the model, of a kind that takes its heights from there, from where to
/// where it cuts each shape, or why it cannot. None for any other step.
pub(super) fn tied_cuts(project: &Project, step: &Step) -> Result<Option<Vec<ShapeCut>>, Vec<String>> {
    match (&step.from_model, &step.task) {
        (
            Some(_),
            Task::Pocket { .. }
            | Task::Contour { .. }
            | Task::Chamfer { .. }
            | Task::Drill { .. }
            | Task::Thread { .. }
            | Task::Finish(_),
        ) => heights::shape_cuts(project, step).map(Some),
        _ => Ok(None),
    }
}

/// The notes a file ends with of a step that cuts `cuts`: that of what changed since it was
/// last generated, and the others.
pub(super) fn tied_notes(project: &Project, step: &Step, cuts: Option<&[ShapeCut]>) -> (Option<String>, Vec<String>) {
    let Some(cuts) = cuts else { return (None, Vec::new()) };
    let others = heights::leave_not_applied(project, step, cuts).into_iter().chain(heights::cut_short(step, cuts));
    (heights::since_built(project, step, cuts), others.collect())
}

/// The notes of `built`, the file of step `index` as it was made for a list that cuts the
/// same there, as a build now would give them. None where they do not end as such a file's
/// do: it is then to be built.
pub(crate) fn noted_now(project: &Project, index: usize, built: &Built) -> Option<Vec<String>> {
    if project.steps[index].from_model.is_none() {
        return Some(built.notes.clone());
    }
    let lying = crate::turn::as_it_lies(project, index);
    let step = &lying.steps[index];
    let Some(cuts) = tied_cuts(&lying, step).ok()? else { return Some(built.notes.clone()) };
    let (changed, others) = tied_notes(&lying, step, Some(&cuts));
    let own = built.notes.strip_suffix(others.as_slice())?;
    let own = own.split_last().filter(|(last, _)| last.starts_with(heights::SINCE_BUILT)).map_or(own, |(_, before)| before);
    Some(own.iter().cloned().chain(changed).chain(others).collect())
}
