//! Where the holes of a drilling go on a bar on the 4th axis, before there is a
//! file: each a place that [`super::at_a_hole`] can be asked.
//!
//! The centre and the depth of a hole are the build's own, worked out by what
//! it drills by ([`drilled_holes`]) of the project as the bar lies at the step.

use super::reach::{ReachAsk, Spot};
use super::{refusal, refused, step_angles};
use crate::build::{build, drilled_holes, Part};
use crate::project::{Project, Setup, Task};
use crate::tools::Tool;
use crate::turn::{as_it_lies, step_refusals};

/// A hole of a drilling on a bar.
#[derive(Debug, Clone, PartialEq)]
pub struct HoleOnBar {
    /// The id of the shape it is drilled for.
    pub shape: u32,
    /// Where its middle is along the bar and across it, in the frame the bar is
    /// cut in at the step, and how deep the tool's tip goes. Where the build
    /// refuses it before it works that out, as deep as the step asks: the depth
    /// typed for it, else the part's own, else the stock and what a cut goes past
    /// it, with no drill's point.
    pub spot: Spot,
    /// The lines the step's build refuses this hole in, or the whole drilling for
    /// its depth or its tool, word for word: it says nothing more of the hole
    /// then. Empty where it is not refused so.
    pub refused: Vec<String>,
}

/// The place of the drilling `step_id` in the list; None where the step is none
/// or is no drilling.
fn drilling(project: &Project, step_id: &str) -> Option<usize> {
    project.steps.iter().position(|step| step.id == step_id && matches!(step.task, Task::Drill { .. }))
}

/// The hole of each shape of the drilling `step_id`, made with `tool` in the
/// place of its own, in the step's order. Two shapes on one centre, one hole in
/// the file, have that hole each. A shape the build leaves out has none, but
/// where it leaves out all of them, which refuses the step.
///
/// A hole that is refused for its shape, its depth, or a tool too short or too
/// wide for it or that drills none, has its place all the same, with the lines
/// ([`HoleOnBar::refused`]). In a drilling tied to a part each hole has its own,
/// and the others are said as if it were not there. What keeps every step from
/// being cut on the bar (what holds its far end is not said, say) is not among
/// them: that is what [`super::at_a_hole`] says of a hole first.
///
/// Err: the lines, where there is no place to say: the step has no shapes that
/// can be drilled, or it is refused as a whole where it stands (shapes of another
/// side, say, or of a part that is gone).
///
/// None for a step that is no drilling, on the bed, and with no drawing.
pub fn drilled_on_bar(project: &Project, step_id: &str, tool: &Tool) -> Option<Result<Vec<HoleOnBar>, Vec<String>>> {
    let index = drilling(project, step_id)?;
    if !project.base.held.on_axis() || project.design.is_none() {
        return None;
    }
    let of_the_bar = refused::of_the_bar(project);
    let refused = match refusal(project, index).filter(|why| Some(why) != of_the_bar.as_ref()) {
        Some(why) => vec![why],
        None => step_refusals(project, index),
    };
    if !refused.is_empty() {
        return Some(Err(refused));
    }
    let lying = as_it_lies(project, index);
    let holes = match drilled_holes(&lying, &lying.steps[index], tool) {
        // The build says that first of all.
        Ok(none) if none.is_empty() => return Some(build(project, step_id, Part::Pocket).map_or_else(|why| Err(why.into_iter().take(1).collect()), |_| Ok(Vec::new()))),
        holes => holes,
    };
    Some(holes.map(|holes| {
        let on_bar = holes.into_iter().map(|hole| {
            let [x, y] = hole.at;
            HoleOnBar { shape: hole.shape, spot: Spot { from: x, to: x, across: Some([y, y]), depth: hole.bottom, through: hole.through }, refused: hole.refused }
        });
        on_bar.collect()
    }))
}

/// `ask` as the drilling `step_id` has it: at the angle the bar is turned to
/// there, whatever `ask` says, and where that says neither, with the step's own
/// safe height and the pass it changes the tool's row to. None where the step
/// is no drilling, and on the bed.
pub fn as_the_step(project: &Project, step_id: &str, ask: &ReachAsk) -> Option<ReachAsk> {
    let index = drilling(project, step_id)?;
    let step = &project.steps[index];
    let pass = step.cut_overrides.get(&ask.tool.id).and_then(|change| change.stepdown);
    Some(ReachAsk {
        angle: step_angles(project)?.get(index)?.angle,
        safe_height: ask.safe_height.or(Some(Setup::of(project, step).safe_height)),
        pass: ask.pass.or(pass),
        ..ask.clone()
    })
}
