//! What a thread asks to be cut of its peg and what it leaves of the bar, for those that ask
//! after it once it is cut: the check of the cut bar against the part, whose peg is plain
//! ([`groove_asked`]), and how far the bar sticks out past where it is thin ([`above`]).
//!
//! **By the step's numbers and never by its moves**: a check that were fed by the moves would take
//! any mistake in them as asked for. So nothing here knows of a pass, a place of a way or an angle
//! of the bar. Where the groove lies is worked out anew from the lead and the hand, and not by what
//! gives the moves their angles ([`super::along::Turns`]).

use super::super::lathe::stretch_of;
use super::super::turning_tasks::{part_of, OnTheAxis};
use super::across::Across;
use super::along::Along;
use super::{peg, said, BarThread};
use crate::lathe::faces::Cutter;
use crate::lathe::Outline;
use crate::parts::Parts;
use crate::project::{Hand, Project, Task};
use crate::screws::Screw;

/// The groove a thread asks for on a peg, all its starts.
pub(crate) struct GrooveAsked {
    /// The part whose peg it is on, by its id.
    pub(crate) model: u32,
    screw: Screw,
    /// 1 for a right hand, -1 for a left one.
    hand: f64,
    /// Where along the bar the part begins: there the first groove's middle is at the back of the
    /// bar as that first lies.
    begins: f64,
    /// From where to where along the bar it is asked for: the step's stretch, and on through a
    /// chamfer or into a relief groove as far as the part stands over the root.
    span: [f64; 2],
    /// The same with how far the V's middle goes past an end where it runs on.
    goes: [f64; 2],
    /// How far from the axis its root is.
    root: f64,
    /// Half its width along the bar at the peg's skin.
    half: f64,
}

impl GrooveAsked {
    /// Of a step on its part, at hand as `part`. None of one that is refused.
    pub(super) fn of(project: &Project, task: &BarThread, part: &OnTheAxis) -> Option<GrooveAsked> {
        let placed = part_of(project, task.model)?;
        let cutter = Cutter::of(said::checked(project, task).ok()?);
        let stretch = stretch_of(task.from, task.to, part.ends).ok()?;
        let (screw, skin) = (task.screw(), peg(placed, part, stretch).ok()? / 2.0);
        let across = Across { screw: &screw, skin, mill: &cutter.profile };
        // Of a tip wider than the root, as low as it may come between the flanks.
        let (root, half) = (across.lowest().max(screw.root() / 2.0), across.half(skin));
        let on = Along::of(&part.outline, &cutter, stretch, [root, skin], task.pitch, half).on;
        let span = [on[0].unwrap_or(stretch[0]), on[1].unwrap_or(stretch[1])];
        let goes = [on[0].map_or(stretch[0], |x| x - half), on[1].map_or(stretch[1], |x| x + half)];
        let hand = if task.hand == Hand::Right { 1.0 } else { -1.0 };
        Some(GrooveAsked { model: task.model, screw, hand, begins: part.ends[0], span, goes, root, half })
    }

    /// How far from the axis the bar may stand at the least by it, `x` along the bar and in the
    /// direction `round` it, degrees as [`crate::axis::Angle`] counts: 0 up as the bar first lay,
    /// 90 to the back. None beside the stretch and between two of its grooves.
    pub(crate) fn floor(&self, x: f64, round: f64) -> Option<f64> {
        if !(self.span[0]..=self.span[1]).contains(&x) {
            return None;
        }
        // From the back up towards the top, a right hand goes on towards the far end.
        let turns = (90.0 - round) / 360.0;
        let pitch = self.screw.thread.pitch;
        // The grooves of all starts are a pitch apart on every line.
        let off = (x - self.begins - self.hand * self.screw.lead() * turns) / pitch;
        let off = (off - off.round()).abs() * pitch;
        (off < self.half).then(|| (self.screw.across_where(2.0 * off) / 2.0).max(self.root))
    }

    /// The bar as it is to be bent: no thicker than the root all along where the thread goes. A
    /// crest that winds round it holds nothing of what is past it.
    pub(super) fn leaves(&self) -> Outline {
        Outline::bar(self.goes[0], self.goes[1], self.root)
    }
}

/// What the threads above step `index` leave of the bar, each with its step's place in the list,
/// whether they count as cut or not. `at_hand` gives a part by its id.
pub(in super::super) fn above<'p>(project: &Project, index: usize, at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>) -> Vec<(usize, Outline)> {
    let of = |at: usize| {
        let step = &project.steps[at];
        let Task::BarThread(task) = &step.task else { return None };
        let asked = GrooveAsked::of(project, task, at_hand(task.model)?)?;
        (!project.is_suppressed(step)).then(|| (at, asked.leaves()))
    };
    (0..index).filter_map(of).collect()
}

/// The groove that step `index` asks to be cut of a peg. None of any other step, and of one that is
/// refused.
pub(crate) fn groove_asked(project: &Project, index: usize, parts: &Parts) -> Option<GrooveAsked> {
    let Task::BarThread(task) = &project.steps.get(index)?.task else { return None };
    let part = OnTheAxis::of(project, parts.of(part_of(project, task.model)?)?.triangles())?;
    GrooveAsked::of(project, task, &part)
}
