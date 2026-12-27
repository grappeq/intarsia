//! What holds the bar's far end, away from the headstock: the module's
//! tailstock, a second chuck like the first, or nothing.
//!
//! Which of them the machine has is the machine's to say
//! (`machine.axis.farEnd`, [`FarEnd`]), and what this bar's far end was set up on
//! is the bar's (`base.farEnd`, [`SetUpOn`]). Where the two do not agree each step
//! that cuts is refused ([`unsaid`]), never the project as it is read: how long
//! the bar is free, and what is to be kept off, would be another setup's.

use serde::Serialize;
use serde_json::Value;

use super::{module_of, Bar, Module, SetUpOn, Tips};
use crate::project::Project;

/// What the module has at the far end, as `machine.axis.farEnd` says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FarEnd {
    #[default]
    Tailstock,
    Chuck,
    #[serde(rename = "none")]
    Nothing,
}

/// What refuses any other word of what is at the far end.
const FAR_END: &str = "the 4th axis: what is at the far end of its module is \"tailstock\", \"chuck\" or \"none\"";

impl FarEnd {
    /// As a file or the page says it.
    pub(super) fn read(value: &Value) -> Result<FarEnd, String> {
        match value.as_str() {
            Some("tailstock") => Ok(FarEnd::Tailstock),
            Some("chuck") => Ok(FarEnd::Chuck),
            Some("none") => Ok(FarEnd::Nothing),
            _ => Err(FAR_END.into()),
        }
    }
}

/// What refuses a step that cuts where the bar's far end is said to be held
/// and the machine has nothing there: what stands there is then not known.
pub const NO_FAR_END: &str = "The bar's far end is said to be held, and the machine's settings say nothing is at the far end of the 4th axis: put one of the two right. No step is cut on the axis until then.";

/// What refuses a step that cuts where the bar was set up on a tailstock and the
/// machine has a second chuck there: how long it is between the jaws, and whether
/// it is in that chuck, was never said.
pub const ON_A_TAILSTOCK: &str = "The bar was set up on a tailstock, and the machine's settings have a second chuck at the far end of the 4th axis: pick again what holds the bar's far end, or put the machine's settings right. No step is cut on the axis until then.";

/// What refuses a step that cuts where the machine has a second chuck and the
/// bar's far end is not said to be held: it stands somewhere along the axis, and could not be kept off.
pub const NOT_IN_SECOND_CHUCK: &str = "The machine's settings have a second chuck at the far end of the 4th axis, and the bar is not said to be held in it: where that chuck stands is then not known. Hold the bar in it and say so, or set the far end to nothing if the chuck is taken off. No step is cut on the axis until then.";

/// What stands at the far end of `bar` on `module`, and how wide it sweeps or
/// is, mm. None where the bar's far end is free, which beside a second chuck
/// [`unsaid`] refuses, or the machine has nothing there.
pub(super) fn standing(bar: &Bar, module: &Module) -> Option<(FarEnd, f64)> {
    match Tips::on(bar, module.far_end).far_end() {
        FarEnd::Tailstock => Some((FarEnd::Tailstock, module.tailstock_diameter)),
        FarEnd::Chuck => Some((FarEnd::Chuck, module.far_chuck_diameter)),
        FarEnd::Nothing => None,
    }
}

/// Whether the bar of `project` is held by a second chuck. Not on the bed.
pub(super) fn in_two_chucks(project: &Project) -> bool {
    Tips::of(project).is_some_and(|tips| tips.far_end() == FarEnd::Chuck)
}

/// Why no step is cut on the bar of `project` for what holds its far end, in
/// words. None on the bed, and where what the bar was set up on is what the
/// machine has.
pub(super) fn unsaid(project: &Project) -> Option<String> {
    let tips = Tips::of(project)?;
    let why = match (tips.set_up_on(), module_of(project).far_end) {
        (None, FarEnd::Chuck) => NOT_IN_SECOND_CHUCK.to_string(),
        (Some(SetUpOn::Tailstock), FarEnd::Chuck) => ON_A_TAILSTOCK.to_string(),
        (Some(SetUpOn::Tailstock), FarEnd::Nothing) => NO_FAR_END.to_string(),
        (Some(SetUpOn::Chuck), FarEnd::Tailstock) => in_a_chuck_not_there("a tailstock"),
        (Some(SetUpOn::Chuck), FarEnd::Nothing) => in_a_chuck_not_there("nothing"),
        (None, FarEnd::Tailstock | FarEnd::Nothing) | (Some(SetUpOn::Tailstock), FarEnd::Tailstock) | (Some(SetUpOn::Chuck), FarEnd::Chuck) => return None,
    };
    Some(why)
}

/// What refuses a step that cuts where the bar was set up in a second chuck and
/// the machine has `there` at its far end: the jaws may be there all the same, and
/// nothing would be kept off them.
fn in_a_chuck_not_there(there: &str) -> String {
    format!("The bar was set up in a second chuck, and the machine's settings have {there} at the far end of the 4th axis: pick again what holds the bar's far end, or put the machine's settings right. No step is cut on the axis until then.")
}
