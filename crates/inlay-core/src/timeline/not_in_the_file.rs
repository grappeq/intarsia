//! A step that turns the bar, above a step whose file does not have it: the bar was cut with
//! the first when the second was checked, and a user who runs the second's file alone cuts
//! another bar. A rapid down to where a step starts then goes through what the first would
//! have turned away.
//!
//! - **A file says so** of each of its steps below such a one ([`warn`]). It is a warning and
//!   no problem, and changes no move.
//! - **A step above is named once.** One whose file is not to be run for a problem of its own
//!   is named by that ([`super::not_run`]) and not here. One that is refused, suppressed or
//!   stopped by an internal error cut nothing and is not named.
//! - **A file that is none to run says nothing of it** ([`axis::not_to_run`]).
//! - **The three ways to a file ask it**: the list's files, one saved for some of its steps
//!   ([`super::export_given`]) and a step shown by itself ([`super::from_the_list`]). Each asks
//!   it of the list as it went, and nothing is cut or built again. What is kept of a step's
//!   own file does not have it.

use super::not_run::quoted;
use super::{StepRun, StockFile};
use crate::axis;
use crate::build::counts::{counts_as_cut, in_the_stock};
use crate::build::Built;
use crate::project::Project;

/// What a step says below those named that turn the bar and are not in its file.
fn as_if_cut_first(names: &[&str]) -> String {
    let named = quoted(names);
    if names.len() > 1 {
        format!("{named} above are not in this file, and this step was checked as if they had been cut. Run their files first.")
    } else {
        format!("{named} above is not in this file, and this step was checked as if it had been cut. Run its file first.")
    }
}

/// Puts first among the warnings of `built`, a file of the steps called `ids`, what each of
/// them was checked on that is not in it; after the step's name where the file is `joined`.
/// `steps` are those of the list from its first.
pub(super) fn warn(project: &Project, steps: &[StepRun], ids: &[String], joined: bool, built: &mut Built) {
    if axis::not_to_run(project.base.held, built).is_some() {
        return;
    }
    let mut above: Vec<&str> = Vec::new();
    let mut said = Vec::new();
    for (went, step) in steps.iter().zip(&project.steps) {
        if ids.contains(&went.step_id) {
            if in_the_stock(went) && !above.is_empty() {
                let line = as_if_cut_first(&above);
                said.push(if joined { format!("{}: {line}", step.name) } else { line });
            }
        } else if step.task.cuts_while_turning() && counts_as_cut(went) {
            above.push(&step.name);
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

// Tried in `build/tests/not_in_the_file.rs`, and as the page has it in
// `inlay-wasm/src/gate/tests/not_in_the_file.rs`.
