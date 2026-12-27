//! A step shown by itself out of a list that turns the bar in its cuts: its own file, on
//! the round stock as the list has it at the step's place, with what the list says of it.
//!
//! - **By itself it is simulated on a fresh flat board** (`build::preview_given`), which
//!   cannot hold what a cut takes off while the bar turns, and which knows nothing of what
//!   was turned away before a flat, nor that the bar's corners are not there. So every
//!   step that cuts of such a list is shown out of the list, those above the turning ones
//!   as well ([`by_the_list`]).
//! - **What is said is the list's**, no more and no less: its problems, and all it says of
//!   how the step went ([`super::StepRun::warnings`]) as checks. Nothing is simulated here:
//!   the list is taken through from what is kept of it, and what it comes to is kept.
//! - **The file is the step's own**, line for line what saving the step alone gives but for
//!   the title and the comment that names the step. The list
//!   ran the step inside a joined file, with other lines and tool numbers: each problem is
//!   told of the same move in the step's own file ([`SameMoves`]).
//! - **How far its bits stick out** is what the step asked of the holder in the list. A bit
//!   no seating works for that the list puts on another step, which asks more of it, is
//!   said among the file's warnings, as saving the step alone says it.
//! - **A suppressed step** has no place in the list's stock. It is shown as the list would
//!   have it with that step in it, beside what is kept: the list itself stays as it was.

use std::borrow::Cow;
use std::rc::Rc;

use super::{timeline_given, Against, Cache};
use crate::against::Maps;
use crate::around::Shown;
use crate::build::Preview;
use crate::gcode::Segment;
use crate::parts::Parts;
use crate::project::Project;
use crate::sim::{HeightMap, RapidAt, SimProblem};
use crate::stick_out::Held;

/// A step's own file as the list has it.
#[derive(Debug, Clone, PartialEq)]
pub struct FromTheList {
    /// The file, the list's problems by the file's own lines and tool numbers, what the list
    /// says of how the step went as its checks, and the stock after the step seen from the
    /// side up, thinned as the list's pictures are.
    pub preview: Preview,
    /// The cell the list was cut on, mm: the thinned one is `preview.map.cell`.
    pub simulated_cell: f64,
    /// What the stock holds over each part checked after the step, and what the step cut
    /// into it: [`super::StepRun::against`].
    pub against: Vec<Against>,
    /// The bar seen round after the step. None until a step has turned it in its cuts.
    pub round: Option<Rc<Shown>>,
}

/// The list that step `step_id` is shown out of: `project`, or for a suppressed step
/// `project` with that step in it. None for a step that is shown by itself: one that does
/// not cut, one of a list where no step turns the bar in its cuts, and none of the project's.
pub fn by_the_list<'p>(project: &'p Project, step_id: &str) -> Option<Cow<'p, Project>> {
    let at = project.steps.iter().position(|step| step.id == step_id && step.task.cuts())?;
    let list = if project.is_suppressed(&project.steps[at]) {
        let mut with = project.clone();
        with.steps[at].suppressed = false;
        Cow::Owned(with)
    } else {
        Cow::Borrowed(project)
    };
    let turns = list.base.held.on_axis() && list.steps.iter().any(|step| step.task.cuts_while_turning() && !list.is_suppressed(step));
    turns.then_some(list)
}

/// Step `step_id` out of the list, for one that [`by_the_list`] says is shown so; None for
/// any other. `cache`, `check` and `parts` as [`timeline_given`] takes them: with those the
/// list was last taken through with nothing is built or cut, and what is done here is not
/// done again by the list. Fails with why the list could not make the step.
pub fn from_the_list(project: &Project, step_id: &str, cache: &mut Cache, check: Option<&Maps>, parts: &Parts) -> Option<Result<FromTheList, Vec<String>>> {
    let list = by_the_list(project, step_id)?;
    Some(match list {
        Cow::Borrowed(list) => shown(list, step_id, cache, check, parts),
        // Kept, it would put out what is kept of the list as it is.
        Cow::Owned(list) => list.validate().map_err(|why| vec![why.to_string()]).and_then(|()| shown(&list, step_id, &mut cache.clone(), check, parts)),
    })
}

fn shown(list: &Project, step_id: &str, cache: &mut Cache, check: Option<&Maps>, parts: &Parts) -> Result<FromTheList, Vec<String>> {
    let mut timeline = timeline_given(list, cache, check, parts)?;
    let at = timeline.steps.iter().position(|went| went.step_id == step_id);
    let Some((at, own)) = at.and_then(|at| Some((at, timeline.steps[at].part.clone()?))) else {
        return Err(vec!["Internal error: the list has no file for this step.".to_string()]);
    };
    let mut built = (*own).clone()?;
    super::not_in_the_file::warn(list, &timeline.steps, &[step_id.to_string()], false, &mut built);
    let went = timeline.steps.swap_remove(at);
    // Made, and not cut: the list found that it cannot be run.
    if !went.errors.is_empty() {
        return Err(went.errors);
    }
    let moves = SameMoves::of(&went.segments, &built.interpreted.segments);
    let held: Vec<Held> = went.leasts.iter().map(|least| Held { line: moves.line(least.line), ..least.clone() }).collect();
    let problems: Vec<SimProblem> = went.problems.iter().map(|problem| moves.problem(problem)).collect();
    let bits = crate::stick_out::settle(&mut built, &held);
    let elsewhere = bits.into_iter().filter(|bit| !problems.iter().any(|said| (said.kind, &said.message) == (bit.kind, &bit.message)));
    built.warnings.extend(elsewhere.map(|bit| bit.message));

    let shot = &timeline.snapshots[at + 1];
    let map = HeightMap { cell: timeline.cell, nx: shot.nx, ny: shot.ny, start: shot.start, z: shot.heights.clone() };
    Ok(FromTheList { preview: Preview { map, problems, checks: went.warnings, built }, simulated_cell: timeline.simulated_cell, against: went.against, round: shot.round.clone() })
}

/// The moves of a step in the list's file and in its own. Its cuts are the same, one by one.
/// So are the rapids between two of them; before the first and after the last the joined file
/// goes from and to the steps beside it, and has other rapids.
struct SameMoves<'a> {
    list: &'a [Segment],
    own: &'a [Segment],
    /// The places of the cuts in each.
    cuts: [Vec<usize>; 2],
}

impl<'a> SameMoves<'a> {
    fn of(list: &'a [Segment], own: &'a [Segment]) -> SameMoves<'a> {
        let cuts = [list, own].map(|moves| moves.iter().enumerate().filter(|(_, s)| !s.rapid).map(|(at, _)| at).collect());
        SameMoves { list, own, cuts }
    }

    /// The move of the step's own file that is the first on line `line` of the list's, or
    /// next to it where its own file has none. None where the two do not have the same cuts.
    fn same(&self, line: u32) -> Option<&'a Segment> {
        let [of_list, of_own] = &self.cuts;
        if of_list.len() != of_own.len() || self.list.is_empty() || self.own.is_empty() {
            return None;
        }
        let at = self.list.partition_point(|s| s.line < line).min(self.list.len() - 1);
        // How many cuts come before it.
        let past = of_list.partition_point(|cut| *cut < at);
        let last = self.own.len() - 1;
        let place = match (past.checked_sub(1), of_own.get(past)) {
            (_, Some(cut)) if of_list[past] == at => *cut,
            // On the way to the first cut: as far before it.
            (None, Some(cut)) => cut.saturating_sub(of_list[0] - at),
            (None, None) => at.min(last),
            (Some(before), next) => (of_own[before] + at - of_list[before]).min(next.map_or(last, |cut| cut - 1)),
        };
        self.own.get(place)
    }

    /// Line `line` of the list's file in the step's own; 0, which is no line, where it is
    /// not known.
    fn line(&self, line: u32) -> u32 {
        self.same(line).map_or(0, |s| s.line)
    }

    fn problem(&self, problem: &SimProblem) -> SimProblem {
        let same = self.same(problem.line);
        let tool = |at: &RapidAt| same.map_or(at.tool, |s| s.tool);
        SimProblem { line: self.line(problem.line), at: problem.at.as_ref().map(|at| RapidAt { tool: tool(at), ..*at }), ..problem.clone() }
    }
}

#[cfg(test)]
mod tests;
