//! The lathe profiles above a step that give a file, and the bar as they leave it: how
//! far it sticks out, its necks at held far ends. A step's own path counts from the bar
//! as it was, and does not see them.
//!
//! Whether one above gives a file is asked in one place, [`standing`], without making its
//! moves: a refused one leaves nothing. What it cannot tell without a part's triangles,
//! where those are not at hand, is taken as in order.

use super::super::driven::slot;
use super::super::turning_file::Turned;
use super::super::turning_tasks::{part_of, square, Lathe, OnTheAxis, SAME_PLACE};
use super::super::Neck;
use super::limits::{in_the_way, Limits, Reaches};
use super::{at_the_end, checked, stretch};
use crate::axis::far_end_held;
use crate::lathe::{what_is_left, FlatMill, Outline, Pass};
use crate::project::{PlacedModel, Project, Task};
use crate::tools::Tool;

/// A lathe profile above a step.
pub(in super::super) struct Profile<'a> {
    /// The name of its step.
    pub(in super::super) name: &'a str,
    pub(in super::super) task: &'a Lathe,
    placed: &'a PlacedModel,
    mills: Vec<&'a Tool>,
    /// Where its part begins and ends along the bar, and its stretch: of a part turned
    /// off the square whose triangles are not at hand, by the box round it.
    ends: [f64; 2],
    stretch: [f64; 2],
    reaches: Reaches,
}

/// Those above step `index` that are not suppressed and are not refused. `at_hand` gives
/// a part by its id, where its triangles are at hand.
pub(in super::super) fn standing<'a, 'p>(project: &'a Project, index: usize, at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>) -> Vec<Profile<'a>> {
    (0..index).filter_map(|at| of(project, at, at_hand)).collect()
}

fn of<'a, 'p>(project: &'a Project, at: usize, at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>) -> Option<Profile<'a>> {
    let step = &project.steps[at];
    let Task::Lathe(task) = &step.task else { return None };
    if project.is_suppressed(step) || !crate::turn::refusals(project, at).is_empty() {
        return None;
    }
    let placed = part_of(project, task.model)?;
    let part = at_hand(placed.id);
    if let Some(part) = part {
        checked(project, task, placed, part).ok()?;
    }
    let [x0, _, x1, _] = placed.bounds();
    let ends = part.map_or([x0, x1], |part| part.ends);
    let stretch = stretch(task, ends).ok()?;
    let (mills, ..) = Turned::of(project, at).ok()?.mills(&task.clearing_tool_ids).ok()?;
    let mills: Vec<&Tool> = mills.into_iter().map(|(tool, _)| tool).collect();
    let reaches = Reaches::of(project, task, ends, stretch, &mills).ok()?;
    // The box round a box is wider than the part: what is in its way is not known.
    let known = part.is_some() || square(placed);
    let refused = !reaches.errors.is_empty() || (known && !in_the_way(project, placed, &reaches.middles, &mills, reaches.free).is_empty());
    let profile = Profile { name: &step.name, task, placed, mills, ends, stretch, reaches };
    (!refused && !profile.past_a_parting_off(project, at)).then_some(profile)
}

impl Profile<'_> {
    /// How wide its widest mill is.
    pub(super) fn widest(&self) -> f64 {
        self.mills.iter().map(|mill| mill.diameter).fold(0.0, f64::max)
    }

    /// How far along the bar an edge of a mill comes.
    fn furthest(&self) -> f64 {
        if self.reaches.free {
            return f64::INFINITY;
        }
        self.mills.iter().zip(&self.reaches.middles).map(|(mill, [_, to])| to + mill.diameter / 2.0).fold(f64::NEG_INFINITY, f64::max)
    }

    /// Whether its step `at` is refused for what a parting off above it left to drive
    /// the bar, as [`super::super::driven`] reads it off the moves.
    fn past_a_parting_off(&self, project: &Project, at: usize) -> bool {
        let furthest = self.furthest();
        project.steps[..at].iter().filter(|above| !project.is_suppressed(above)).any(|above| {
            let Task::PartOff(off) = &above.task else { return false };
            slot(project, off).is_some_and(|[from, low]| furthest > low + SAME_PLACE || (furthest > from + SAME_PLACE && self.task.neck < off.neck - 2.0 * SAME_PLACE))
        })
    }

    /// The neck it leaves at a held far end, up to where the slot it is cut in ends;
    /// None where it cuts none there.
    fn neck(&self, project: &Project) -> Option<Neck> {
        let high = self.ends[1];
        let sweeps = crate::axis::InFile::of(project).ok()??.sweeps();
        let cut = far_end_held(project) && at_the_end(self.stretch[1], high) && self.reaches.beside && self.task.neck < 2.0 * sweeps;
        cut.then_some(Neck { from: high, to: self.reaches.slot, across: self.task.neck })
    }
}

/// A neck at a held far end, of the part `model`, and the name of the step that leaves
/// it.
pub(in super::super) struct FarNeck<'a> {
    pub(in super::super) name: &'a str,
    pub(in super::super) model: u32,
    pub(in super::super) neck: Neck,
}

/// The necks that the profiles above step `index` leave at held far ends, in the order
/// of the list. Said without the parts' triangles.
pub(in super::super) fn far_necks(project: &Project, index: usize) -> Vec<FarNeck<'_>> {
    let profiles = standing(project, index, &|_| None).into_iter();
    profiles.filter_map(|profile| Some(FarNeck { name: profile.name, model: profile.task.model, neck: profile.neck(project)? })).collect()
}

/// Where along the bar it ends below the `profiles`: where one turned away all that was
/// past its part's free end, or as long as it is.
pub(in super::super) fn bar_ends(project: &Project, profiles: &[Profile]) -> f64 {
    let [long, ..] = crate::views::size_of(project);
    profiles.iter().filter(|profile| profile.reaches.free).map(|profile| profile.ends[1]).fold(long, f64::min)
}

/// What each of the `profiles` whose part is at hand leaves of the bar, which sweeps
/// `sweeps` from its axis.
pub(super) fn left_by<'p>(project: &Project, profiles: &[Profile], at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>, sweeps: f64) -> Vec<Outline> {
    let left = |profile: &Profile| {
        let part = at_hand(profile.placed.id)?;
        let limits = Limits::of(project, profile.task, profile.placed, part, profile.stretch, &profile.mills, sweeps).ok()?;
        // Beside the axis, and onto it at the corners.
        let of_each = |(mill, [from, to]): (&&Tool, &[f64; 2])| {
            let radius = mill.diameter / 2.0;
            [radius, 0.0].map(|off| Pass { mill: FlatMill { radius, off }, from: *from, to: *to })
        };
        let passes: Vec<Pass> = profile.mills.iter().zip(&limits.middles).flat_map(of_each).collect();
        Some(what_is_left(&limits.fine, &limits.bar, &passes))
    };
    profiles.iter().filter_map(left).collect()
}
