//! The bar as the lathe profiles above a step leave it, for how far it sticks out: a
//! step's own path counts from the bar as it was, and does not see them.

use super::super::turning_tasks::{part_of, Lathe, OnTheAxis};
use super::limits::Limits;
use super::{at_the_end, stretch};
use crate::axis::far_end_held;
use crate::lathe::{what_is_left, FlatMill, Outline, Pass};
use crate::parts::Parts;
use crate::project::{PlacedModel, Project, Task};
use crate::tools::Tool;

/// The lathe profiles above step `index` that are not suppressed, with their parts.
fn profiles(project: &Project, index: usize) -> impl Iterator<Item = (&Lathe, &PlacedModel)> {
    let above = project.steps[..index].iter().filter(|above| !project.is_suppressed(above));
    above.filter_map(|above| match &above.task {
        Task::Lathe(task) => Some((task, part_of(project, task.model)?)),
        _ => None,
    })
}

/// Where along the bar it ends before step `index`: where a profile above turned away
/// all that was past its part's free end, or as long as it is. `own` is the part of
/// the step and where it ends.
pub(in super::super) fn bar_ends(project: &Project, index: usize, (own, ends): (u32, [f64; 2])) -> f64 {
    let [long, ..] = crate::views::size_of(project);
    if far_end_held(project) {
        return long;
    }
    let ends_of = |placed: &PlacedModel| if placed.id == own { ends } else { [placed.bounds()[0], placed.bounds()[2]] };
    let turned_away = profiles(project, index).filter_map(|(task, placed)| {
        let ends = ends_of(placed);
        stretch(task, ends).ok().filter(|[_, to]| at_the_end(*to, ends[1])).map(|_| ends[1])
    });
    turned_away.fold(long, f64::min)
}

/// What each of those profiles leaves of the bar, which sweeps `sweeps` from its axis:
/// of each whose part is at hand, and that is not refused.
pub(super) fn left_by(project: &Project, index: usize, parts: &Parts, sweeps: f64) -> Vec<Outline> {
    let left = |(task, placed): (&Lathe, &PlacedModel)| {
        let part = OnTheAxis::of(project, parts.of(placed)?.triangles())?;
        let mills: Vec<&Tool> = task.clearing_tool_ids.iter().filter_map(|id| project.tools.iter().find(|tool| tool.id == *id)).collect();
        let limits = Limits::of(project, task, placed, &part, stretch(task, part.ends).ok()?, &mills, sweeps).ok()?;
        // Beside the axis, and onto it at the corners.
        let of_each = |(mill, [from, to]): (&&Tool, &[f64; 2])| {
            let radius = mill.diameter / 2.0;
            [radius, 0.0].map(|off| Pass { mill: FlatMill { radius, off }, from: *from, to: *to })
        };
        let passes: Vec<Pass> = mills.iter().zip(&limits.middles).flat_map(of_each).collect();
        Some(what_is_left(&limits.fine, &limits.bar, &passes))
    };
    profiles(project, index).filter_map(left).collect()
}
