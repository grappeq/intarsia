//! A file of a project on the axis that holds no A, as of a step that finds
//! nothing left to cut. The Controller takes a file for the 4th axis by its
//! A word: one with none it would run as a flat job, and probe Z on the bar.
//! The list builds and simulates such a step, which cuts nothing, and its
//! file is never one to run.

use super::{Held, NOTHING_TO_RUN};
use crate::build::Built;

/// Why the file `built`, of a project whose material is held as `held`, is
/// none to run, in words: it is on the axis and turns no A, as it is read
/// back. None for every other, and for all of the bed's. What hands a file's
/// text out of the core asks it, and gives no text where it answers.
pub fn not_to_run(held: Held, built: &Built) -> Option<&'static str> {
    (held.on_axis() && built.interpreted.turns.is_empty()).then_some(NOTHING_TO_RUN)
}
