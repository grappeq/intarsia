//! "Finish to the model" as the project file holds it: a step that goes over
//! the slopes and curves of a part with a ball end mill, down to the part
//! (stage 7 of `docs/design/3d-plan.md`).
//!
//! Its shapes are a part's, as a pocket down to the part takes them: the
//! part's outline for all its slopes, or single sloped or curved faces. It is
//! always tied to the model and always goes down to the part, so it takes no
//! depth, no start and no stepover: the stepover follows from the ridge and
//! the ball ([`crate::tools::Tool::stepover_for_scallop`]), and the ridge from
//! the stepover ([`crate::tools::Tool::scallop_height`]).
//!
//! The kernel and the passes are in [`crate::finish`], the step's file in
//! `build/finish.rs`.

use serde::{Deserialize, Serialize};

use crate::feeds::SCALLOP_HEIGHT;
use crate::heights::ShapeCut;
use crate::project::{FromModel, Project, Setup, Step, ToModel};

/// Which way the passes side by side run, as the material lies on the machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Along {
    #[default]
    X,
    Y,
}

/// A step that finishes a part's slopes and curves with a ball end mill.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Finish {
    /// Which way the passes side by side run, where a face is gentle.
    pub along: Along,
    /// How high a ridge may stand between two passes, mm. More than 0.
    pub ridge: f64,
    /// Goes over everything inside its shapes. Otherwise over slopes and
    /// curves alone, with flat floors and upright walls left as they are.
    pub everything: bool,
    /// The ball end mill.
    pub tool_id: Option<String>,
}

impl Default for Finish {
    fn default() -> Self {
        Finish { along: Along::X, ridge: SCALLOP_HEIGHT, everything: false, tool_id: None }
    }
}

impl Finish {
    pub(crate) fn validate(&self) -> Result<(), String> {
        if !(self.ridge.is_finite() && self.ridge > 0.0) {
            return Err("the ridge finishing leaves between passes must be greater than 0".into());
        }
        Ok(())
    }

    /// How such a step is tied to the model, whatever its file says of it:
    /// always, and always down to the part. So one written without
    /// `fromModel` or `toModel` is read as one with both.
    pub(crate) fn tie(from_model: Option<FromModel>) -> FromModel {
        let mut tie = from_model.unwrap_or_default();
        tie.to_model.get_or_insert_with(ToModel::default);
        tie
    }
}

/// The cut `step`, a finishing, makes on a shape of a part whose own bottom is
/// `bottom` mm above the stock's, from `cut`, a pocket's down to the part.
///
/// A pocket has nothing to clear where the lowest flat area it may go down to
/// is the stock's surface. The ball goes over slopes and needs no flat area:
/// what of the part it comes to is for its passes to say, and never this. Its
/// row then shows the lowest the tip may go.
pub(crate) fn cut_of(project: &Project, step: &Step, bottom: f64, cut: ShapeCut) -> ShapeCut {
    if cut.nothing_to_cut.is_none() {
        return cut;
    }
    let lowest = bottom.max(Setup::of(project, step).tab_thickness);
    ShapeCut { depth: Some((project.base.thickness - lowest).max(0.0)), nothing_to_cut: None, ..cut }
}

/// Version 29 to 30. A step may finish a part with a ball end mill
/// ([`Finish`]). Nothing in an older file changes: none of its steps does. The
/// version is raised so that an older app says the file is from a newer one.
pub(crate) fn migrate(mut file: serde_json::Value) -> Result<serde_json::Value, String> {
    file["formatVersion"] = 30.into();
    Ok(file)
}

#[cfg(test)]
mod tests;
