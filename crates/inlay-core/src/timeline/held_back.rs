//! A step that turns the bar and whose file the lock holds back
//! ([`crate::axis::not_given_out`]), above one whose file is given out: the bar was cut with
//! the first when the second was checked, and no one can cut it so.
//!
//! - **A file that is given out says so** of each of its steps below such a one ([`warn`]).
//!   It is a warning and no problem, and changes no move.
//! - **It hangs on the lock alone**: the lock is asked of the turning step's own file, so
//!   while it gives such files out, as it does, nothing is said here.
//! - **A step above is named once.** One whose file is not to be run for a problem of its own
//!   is named by that ([`super::not_run`]) and not here. One that is refused, suppressed or
//!   stopped by an internal error cut nothing and is not named.
//! - **A file that is itself held back says nothing of it**: no one can run it.
//! - **Said here and not where the page is handed a file**, as the three ways to a given-out
//!   file end in the core: the list's files, one saved for some of its steps
//!   ([`super::export_given`]) and a step shown by itself ([`super::from_the_list`]). Each asks
//!   it of the list as it went, and nothing is cut or built again. What is kept of a step's
//!   own file does not have it.

use super::not_run::quoted;
use super::{StepRun, StockFile};
use crate::axis;
use crate::build::counts::{counts_as_cut, in_the_stock};
use crate::build::Built;
use crate::project::Project;

/// What a step says below those named that turn the bar and whose files are not given out.
fn not_to_be_had(names: &[&str]) -> String {
    let (are, their) = if names.len() > 1 { ("are", "their files") } else { ("is", "its file") };
    format!("{} above {are} not given out, and this step was checked as if {their} had been cut.", quoted(names))
}

/// Whether the lock holds back the file of a step as it `went`, with which the stock was cut
/// and which has no problem of its own.
fn held_back(went: &StepRun) -> bool {
    let Some(Ok(built)) = went.part.as_deref() else { return false };
    axis::not_given_out(&built.gcode).is_some() && counts_as_cut(went)
}

/// Puts first among the warnings of `built`, a file of the steps called `ids` as it is given
/// out, what each of them was checked on that is held back; after the step's name where the
/// file is `joined`. `steps` are those of the list from its first.
pub(super) fn warn(project: &Project, steps: &[StepRun], ids: &[String], joined: bool, built: &mut Built) {
    if axis::not_given_out(&built.gcode).is_some() || axis::not_to_run(project.base.held, built).is_some() {
        return;
    }
    let turning = steps.iter().zip(&project.steps).enumerate().filter(|(_, (went, step))| step.task.cuts_while_turning() && held_back(went));
    let above: Vec<(usize, &str)> = turning.map(|(at, (_, step))| (at, step.name.as_str())).collect();
    let mut said = Vec::new();
    for (index, (went, step)) in steps.iter().zip(&project.steps).enumerate() {
        let made = in_the_stock(went);
        let names: Vec<&str> = above.iter().filter(|(at, _)| *at < index).map(|(_, name)| *name).collect();
        if made && !names.is_empty() && ids.contains(&went.step_id) {
            let line = not_to_be_had(&names);
            said.push(if joined { format!("{}: {line}", step.name) } else { line });
        }
    }
    built.warnings.splice(0..0, said);
}

/// [`warn`] of each of the list's files.
pub(super) fn warn_each(project: &Project, steps: &[StepRun], files: &mut [StockFile]) {
    for StockFile { step_ids, built, .. } in files {
        if let Some(built) = built {
            warn(project, steps, step_ids, true, built);
        }
    }
}

// Tried in `build/tests/held_back.rs`, and as the page has it in `inlay-wasm/src/gate/tests/held_back.rs`.
