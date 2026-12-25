//! The one way a built file is handed to the page. A file is handed over with
//! its text empty and why beside it where `inlay_core::axis::not_given_out`
//! says of its text that it is not given out, as one that cuts while the bar
//! on the 4th axis turns, or where it is none to run
//! (`inlay_core::axis::not_to_run`). A call that makes a file only to be saved
//! is refused with that line ([`Gate::passed`]). No call of this crate puts a
//! file's text, or a `Built`, in its answer but through [`Gate`]. The tests
//! hold every call to it, and a call added later is refused by them until it
//! is said to carry a file's text or not.

use inlay_core::axis::Held;
use inlay_core::build::Built;
use inlay_core::project::Project;
use serde_json::Value;

/// Whether the text of a project's files is given out. What hands files to
/// the page is made with the gate of the project they are of.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Gate {
    /// How the project's material is held: on the 4th axis a file with no A
    /// is none to run.
    held: Held,
}

impl Gate {
    pub(crate) fn of(project: &Project) -> Gate {
        Gate { held: project.base.held }
    }

    /// Why the text of `built` is not given out, in one line; None where it is.
    fn shut(self, built: &Built) -> Option<&'static str> {
        inlay_core::axis::not_given_out(&built.gcode).or_else(|| inlay_core::axis::not_to_run(self.held, built))
    }

    /// Refuses, with why in one line, where the text of `built` is not given
    /// out: asked by a call whose file is made to be saved.
    pub(crate) fn passed(self, built: &Built) -> Result<(), String> {
        self.shut(built).map_or(Ok(()), |why| Err(why.to_string()))
    }

    /// `Built` as JSON. Where its text is not given out `gcode` is empty and
    /// `notGivenOut`, which is left out otherwise, says why in one line; all
    /// else of it is as it was built.
    pub(crate) fn built(self, built: &Built) -> Value {
        let mut said = serde_json::to_value(built).expect("core values always serialize");
        if let Some(why) = self.shut(built) {
            said["gcode"] = "".into();
            said["notGivenOut"] = why.into();
        }
        said
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
pub(crate) mod scene;
