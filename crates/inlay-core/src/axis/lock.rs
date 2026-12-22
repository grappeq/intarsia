//! The lock: whether the files of a project on the 4th axis are given out.
//!
//! Every such file turns A, and nothing with an A has been tried on the
//! machine. While [`GIVEN_OUT`] is false no text of a file of a project on
//! the axis leaves the core for the page: every call of `inlay-wasm` that
//! hands one out asks [`not_given_out`] first (`inlay-wasm/src/gate.rs`). The
//! list, the simulation, the checks and the times are given as on the bed.
//! It is turned by slice 6k alone, after the tries on the machine, together
//! with its test.

use crate::project::Project;

/// Whether files for the 4th axis are given out.
pub const GIVEN_OUT: bool = false;

/// What is said in the place of a file's text while they are not.
pub const NOT_GIVEN_OUT: &str = "Not given out: the 4th axis has not been tried on this machine.";

/// Why no text of a file of the project is given out, in words; None where
/// it is, as for every project on the bed.
pub fn not_given_out(project: &Project) -> Option<&'static str> {
    (project.base.held.on_axis() && !GIVEN_OUT).then_some(NOT_GIVEN_OUT)
}
