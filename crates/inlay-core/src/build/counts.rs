//! What a step that turns the bar did to it, for the steps beside it in the list. Two
//! questions, and no reader takes one for the other:
//!
//! - **Is it in the simulated stock?** ([`in_the_stock`]) The list cuts the stock with every
//!   file it could make, one with a problem too. What is measured on that stock goes by this.
//! - **Does it count as cut?** ([`counts_as_cut`], [`Counted::is_cut`]) Only a step whose file
//!   is to be run: not suppressed, not refused at any stage (before its moves, for them, or
//!   for what still drives the bar, [`super::driven`]), stopped by no internal error, and with
//!   no problem of its own. What is said of necks, stems, slots and the bar's end goes by
//!   this. The lock ([`crate::axis::not_given_out`]) is no fault of a file: one it alone holds
//!   back counts.
//!
//! **Asked twice.** The simulation finds problems only once all files are made. So a step
//! is built by what is known without it ([`Counted`]), and those below it are told again once
//! the list knows the rest (`timeline/not_run.rs`), which hands on what it found as `not_cut`.
//! What refuses a step, and its moves, hang only on what is known without it.
//!
//! **What it costs**: whether a step gives a file takes as long as building it. A reader
//! asks only where the answer changes what it says, and what a build came to is kept, by all
//! that it hangs on: in a list that has just been built nothing is made to be asked.

use std::cell::RefCell;
use std::hash::{DefaultHasher, Hash, Hasher};

use super::turning_tasks::part_of;
use super::{turning, Part};
use crate::parts::Parts;
use crate::project::Project;
use crate::timeline::StepRun;

/// Whether the list cut its stock with the step as it `went`, whatever it found then.
pub(crate) fn in_the_stock(went: &StepRun) -> bool {
    matches!(went.part.as_deref(), Some(Ok(_))) && went.errors.is_empty()
}

/// Whether a step as it `went` in the list counts as having cut. A bit that no seating works
/// for in its own file is a problem of its own, also where the list finds it at another step.
pub fn counts_as_cut(went: &StepRun) -> bool {
    let Some(Ok(built)) = went.part.as_deref() else { return false };
    in_the_stock(went) && went.problems.is_empty() && !crate::stick_out::no_seating(built, &went.leasts)
}

/// The same of the steps above one that is built, as far as it is known then.
pub(super) struct Counted<'a> {
    pub(super) project: &'a Project,
    /// The parts of those steps, as the bar first lies.
    pub(super) parts: &'a Parts,
    /// The places in the list of those it found not to count.
    pub(super) not_cut: &'a [usize],
}

impl Counted<'_> {
    /// Whether the step at `at`, above the one that asks, counts as having cut. One whose part
    /// is not at hand gives no file, and does not.
    pub(super) fn is_cut(&self, at: usize) -> bool {
        self.may_be_cut(at) && gives_a_file(self.project, at, self.parts)
    }

    /// The same where what is asked says more of a step that did cut: one whose part is not
    /// at hand cannot be told, and counts.
    pub(super) fn may_have_cut(&self, at: usize) -> bool {
        let part = self.project.steps[at].task.turned_part().and_then(|id| part_of(self.project, id));
        self.may_be_cut(at) && (part.is_some_and(|placed| self.parts.of(placed).is_none()) || gives_a_file(self.project, at, self.parts))
    }

    fn may_be_cut(&self, at: usize) -> bool {
        may_be_cut(self.project, at, self.not_cut)
    }
}

/// All that is known of a step below the one that is built, whose file hangs on this one's
/// and cannot be asked for: whether it is suppressed, and what the list found, `not_cut`.
pub(super) fn may_be_cut(project: &Project, at: usize, not_cut: &[usize]) -> bool {
    let step = &project.steps[at];
    step.task.cuts_while_turning() && !project.is_suppressed(step) && !not_cut.contains(&at)
}

/// How many answers are kept: of so many turning steps in one list.
const KEPT: usize = 64;

thread_local! {
    static KNOWN: RefCell<Vec<(u64, bool)>> = const { RefCell::new(Vec::new()) };
    /// How often a step was built only to be asked.
    #[cfg(test)]
    pub(super) static MADE_TO_ASK: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// All that the file of the turning step `index` hangs on: the project without the steps
/// below it, its part and those of the steps above.
fn key(project: &Project, index: usize, parts: &Parts) -> u64 {
    let mut above = project.clone();
    above.steps.truncate(index + 1);
    let mut hasher = DefaultHasher::new();
    serde_json::to_string(&above).unwrap_or_default().hash(&mut hasher);
    for id in project.turned_above(index + 1) {
        let part = part_of(project, id).and_then(|placed| parts.of(placed));
        (id, part.is_some()).hash(&mut hasher);
        part.iter().flat_map(|part| part.triangles().iter().chain(part.standing())).flatten().flatten().for_each(|v| v.to_bits().hash(&mut hasher));
    }
    hasher.finish()
}

/// Keeps whether the turning step `index` came to a file as it was built.
pub(super) fn keep(project: &Project, index: usize, parts: &Parts, given: bool) {
    let key = key(project, index, parts);
    KNOWN.with_borrow_mut(|known| {
        known.retain(|(of, _)| *of != key);
        known.push((key, given));
        if known.len() > KEPT {
            known.remove(0);
        }
    });
}

/// Whether the turning step `index` gives a file, all that refuses one asked.
fn gives_a_file(project: &Project, index: usize, parts: &Parts) -> bool {
    if !crate::turn::refusals(project, index).is_empty() {
        return false;
    }
    let key = key(project, index, parts);
    if let Some(given) = KNOWN.with_borrow(|known| known.iter().find(|(of, _)| *of == key).map(|(_, given)| *given)) {
        return given;
    }
    #[cfg(test)]
    MADE_TO_ASK.set(MADE_TO_ASK.get() + 1);
    // It keeps the answer.
    turning(project, index, Part::Pocket, parts, &[]).is_ok()
}
