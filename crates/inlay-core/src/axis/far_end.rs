//! What holds the bar's far end, away from the headstock: the module's
//! tailstock, a second chuck like the first, or nothing.
//!
//! Which of them the machine has is the machine's to say
//! (`machine.axis.farEnd`, [`FarEnd`]), and whether this bar's far end is on
//! it is the bar's (`base.tailstock`, [`super::Bar::tailstock`]). A second
//! chuck holds a stretch of the bar as the first does, and how much is the
//! bar's to say too (`base.inFarChuck`). What the two do not agree on, or leave
//! unsaid, refuses each step that cuts ([`unsaid`]), never the project as it
//! is read.

use serde::Serialize;
use serde_json::Value;

use super::{module_of, said, Bar, Module, Widest};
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

/// What refuses a step that cuts where a second chuck holds the bar and how
/// much of it is not said: how near a cut may come to its jaws hangs on it.
pub const IN_FAR_CHUCK: &str = "How much of the bar is in the second chuck is not said, and it has no default: say how much of it the second chuck's jaws hold. No step is cut on the axis without it.";

/// What refuses a step that cuts where the machine has a second chuck and the
/// bar's far end is not said to be held, however much of it is said to be in
/// that chuck: it stands somewhere along the axis, and could not be kept off.
pub const NOT_IN_SECOND_CHUCK: &str = "The machine's settings have a second chuck at the far end of the 4th axis, and the bar is not said to be held in it: where that chuck stands is then not known. Hold the bar in it and say so, or set the far end to nothing if the chuck is taken off. No step is cut on the axis until then.";

/// What stands at the far end of `bar` on `module`, and how wide it sweeps or
/// is, mm. None where the bar's far end is free, which beside a second chuck
/// [`unsaid`] refuses, or the machine has nothing there.
pub(super) fn standing(bar: &Bar, module: &Module) -> Option<(Widest, f64)> {
    match module.far_end {
        _ if !bar.tailstock => None,
        FarEnd::Tailstock => Some((Widest::Tailstock, module.tailstock_diameter)),
        FarEnd::Chuck => Some((Widest::SecondChuck, module.far_chuck_diameter)),
        FarEnd::Nothing => None,
    }
}

/// Whether the bar of `project` is held by a second chuck. Not on the bed.
pub(super) fn in_two_chucks(project: &Project) -> bool {
    let at = project.base.held.bar().and_then(|bar| standing(bar, &module_of(project)));
    matches!(at, Some((Widest::SecondChuck, _)))
}

/// Why no step is cut on the bar of `project` for what holds its far end, in
/// words. None on the bed, and where all of it is said and agrees. That a
/// second chuck stands there and the bar is not in it is said first, then that
/// the bar contradicts itself or the machine on one ([`contradicted`]), and
/// then what is missing.
pub(super) fn unsaid(project: &Project) -> Option<String> {
    let bar = project.base.held.bar()?;
    let has = module_of(project).far_end;
    if has == FarEnd::Chuck && !bar.tailstock {
        return Some(NOT_IN_SECOND_CHUCK.to_string());
    }
    if let Some(why) = bar.in_far_chuck.and_then(|holds| contradicted(bar, has, holds)) {
        return Some(why);
    }
    if bar.tailstock && has == FarEnd::Nothing {
        return Some(NO_FAR_END.to_string());
    }
    (in_two_chucks(project) && bar.in_far_chuck.is_none()).then(|| IN_FAR_CHUCK.to_string())
}

/// What refuses a step that cuts where the bar says `holds` mm of it are in a
/// second chuck, 0 too, and the machine `has` none there, whether or not its
/// far end is said to be held: the jaws may be there all the same,
/// and nothing would be kept off them.
fn contradicted(bar: &Bar, has: FarEnd, holds: f64) -> Option<String> {
    let holds = said(holds);
    if !bar.tailstock {
        return Some(format!(
            "The bar says {holds} mm of it are in a second chuck, and its far end is not said to be held: say it is held, or clear the {holds} mm said of the second chuck. No step is cut on the axis until then."
        ));
    }
    let there = match has {
        FarEnd::Chuck => return None,
        FarEnd::Tailstock => "a tailstock",
        FarEnd::Nothing => "nothing",
    };
    Some(format!(
        "The bar says {holds} mm of it are in a second chuck, and the machine's settings have {there} at the far end of the 4th axis: put one of the two right. No step is cut on the axis until then."
    ))
}

/// What a bar `long` long (None with no drawing) cannot hold of its far end,
/// refused as the project is read. Only a bar in a second chuck of the
/// machine is held to its length: with the far end free, or where the machine
/// `has` no second chuck, the project is read, and its steps are refused
/// ([`unsaid`]).
pub(super) fn validate(bar: &Bar, has: FarEnd, long: Option<f64>) -> Result<(), String> {
    let Some(far) = bar.in_far_chuck else { return Ok(()) };
    if !(far.is_finite() && far >= 0.0) {
        return Err("how much of the bar is in the second chuck must be 0 mm or more".into());
    }
    let near = bar.in_chuck.unwrap_or(0.0);
    match long {
        Some(long) if bar.tailstock && has == FarEnd::Chuck && near + far > long - super::refused::SAME => Err(format!(
            "{} mm of the bar are in the chuck and {} mm in the second chuck, and the bar is {} mm long: nothing of it is left between them to be cut",
            said(near),
            said(far),
            said(long)
        )),
        _ => Ok(()),
    }
}
