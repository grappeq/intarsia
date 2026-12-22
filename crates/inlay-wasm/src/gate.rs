//! The one way a built file is handed to the page. A file of a project on
//! the 4th axis is handed over with its text empty and why beside it, while
//! `inlay_core::axis::not_given_out` says it is not given out: no call of
//! this crate puts a file's text, or a `Built`, in its answer but through
//! [`Gate`]. The tests hold every call to it, and a call added later is
//! refused by them until it is said to carry a file's text or not.

use inlay_core::build::Built;
use inlay_core::project::Project;
use serde_json::Value;

/// Whether the text of a project's files is given out. What hands files to
/// the page is made with the gate of the project they are of.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Gate {
    /// Why it is not, in words.
    shut: Option<&'static str>,
}

impl Gate {
    pub(crate) fn of(project: &Project) -> Gate {
        Gate { shut: inlay_core::axis::not_given_out(project) }
    }

    /// `Built` as JSON. Where the text is not given out `gcode` is empty and
    /// `notGivenOut`, which is left out otherwise, says why in one line; all
    /// else of it is as it was built.
    pub(crate) fn built(self, built: &Built) -> Value {
        let mut said = serde_json::to_value(built).expect("core values always serialize");
        if let Some(why) = self.shut {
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
