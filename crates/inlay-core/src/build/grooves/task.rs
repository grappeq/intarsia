//! What the project file holds of a step that cuts grooves ([`Grooves`]).

use serde::{Deserialize, Serialize};

use crate::toolpath::P3;

/// Picked grooves of a part, cut while the bar turns.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Grooves {
    /// The placed part's id among the drawing's models.
    pub model: u32,
    /// A point of the middle of each groove, in the axes of the model's file, the part at the
    /// size it is placed at. So it goes with the part when that is moved or turned.
    #[serde(default)]
    pub picked: Vec<P3>,
    /// Flat end mills, ball end mills and V-bits, in the order they are used. Each goes only
    /// where those before it left something.
    #[serde(default)]
    pub clearing_tool_ids: Vec<String>,
    /// The most that may stand between ways side by side, mm.
    #[serde(default = "default_ridge")]
    pub ridge: f64,
    /// Whether the last pass of each way is run twice.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub twice: bool,
}

fn default_ridge() -> f64 {
    0.02
}

impl Grooves {
    /// Of the part `model`, with no groove picked and no mill chosen.
    pub fn new(model: u32) -> Grooves {
        Grooves { model, picked: Vec::new(), clearing_tool_ids: Vec::new(), ridge: default_ridge(), twice: false }
    }

    /// Its numbers alone, as [`crate::build::Lathe`]'s are.
    pub(crate) fn validate(&self) -> Result<(), String> {
        if !self.picked.iter().flatten().all(|v| v.is_finite()) {
            return Err("the place of a picked groove must be three numbers".into());
        }
        if !(self.ridge.is_finite() && (0.005..=0.5).contains(&self.ridge)) {
            return Err("the ridge left between passes along a groove must be from 0.005 to 0.5 mm".into());
        }
        Ok(())
    }
}
