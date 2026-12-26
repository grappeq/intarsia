//! What is said of the chucks' jaws on a bar, in words: what refuses each
//! step that cuts ([`unsaid`]), and what is warned of ([`range_warning`]).

use super::jaws::{gripped, Range};
use super::{module_of, said, set_on, FarEnd, HeldOn, Tips};
use crate::project::Project;

/// What refuses a step that cuts where the chuck is said to have no jaws
/// ([`super::SaidJaws::None`]) and how wide it sweeps is not typed: the module's default is the chuck's body alone,
/// and jaws stand out past it.
pub const NO_SWEEP: &str = "How far the chuck's jaws reach as they turn is not known: type the jaws' steps, or how wide the chuck sweeps with its jaws set on the bar, in the machine's settings. No step is cut on the axis without one of them.";
/// As [`NO_SWEEP`], of a second chuck.
pub const NO_FAR_SWEEP: &str = "How far the second chuck's jaws reach as they turn is not known: type the jaws' steps, or how wide the second chuck sweeps with its jaws set on the bar, in the machine's settings. No step is cut on the axis without one of them.";
/// What refuses a step that cuts where the bar is said to be on a riser the
/// machine's jaw does not have.
pub const NO_SUCH_FACE: &str = "The bar is said to be held on a step the chuck's jaws do not have: say which of them holds it. No step is cut on the axis until then.";

/// How the jaws are set, in words.
fn way(on: HeldOn) -> &'static str {
    match on {
        HeldOn::Tip => "the usual way in",
        HeldOn::Inner => "reversed on their inner step",
        HeldOn::Outer => "reversed on their outer step",
        HeldOn::Outermost => "reversed on their outermost step",
    }
}

/// Why no step is cut on the bar of `project` for how its chucks' jaws reach,
/// in words: how far is not typed, the jaw has no such face, or more of the bar
/// is said to be in them than they let in. The first of these alone. None on
/// the bed.
pub(super) fn unsaid(project: &Project) -> Option<String> {
    let bar = project.base.held.bar()?;
    let module = module_of(project);
    let tips = Tips::on(bar, module.far_end);
    if module.jaws.is_none() {
        let typed = project.machine.axis.unwrap_or_default();
        return if typed.chuck_diameter.is_none() {
            Some(NO_SWEEP.to_string())
        } else {
            (tips.far_end() == FarEnd::Chuck && typed.far_chuck_diameter.is_none()).then(|| NO_FAR_SWEEP.to_string())
        };
    }
    // With no drawing there is no step to refuse.
    gripped(project)?;
    let Some(set) = set_on(project) else {
        return Some(NO_SUCH_FACE.to_string());
    };
    if let Some(most) = set.most_in {
        for (holds, whose) in [(tips.in_first(), super::JAWS), (tips.in_second(), super::SECOND_JAWS)] {
            if let Some(holds) = holds.filter(|holds| *holds > most + super::refused::SAME) {
                return Some(format!(
                    "{} mm of the bar are said to be in {whose}, and {} those let in {} mm at most, where its end is on a step: put the one or the other right. No step is cut on the axis until then.",
                    said(holds),
                    way(bar.held_on),
                    said(most)
                ));
            }
        }
    }
    None
}

/// What is warned of a bar the jaws' face cannot close to, or not open to, by
/// how far they are typed to travel. None where it can, and where neither end
/// of that is typed. It refuses nothing.
pub fn range_warning(project: &Project) -> Option<String> {
    let module = module_of(project);
    let (jaws, on) = (module.jaws?, project.base.held.bar()?.held_on);
    let (gripped, range) = (gripped(project)?, Range::of(&module, &jaws, on));
    let across = |gripped: f64| said(2.0 * gripped);
    let (bar, way) = (across(gripped), way(on));
    match (range.from, range.to) {
        (Some(from), _) if range.too_thin(gripped) => Some(format!(
            "The bar is {bar} mm across where the chuck's jaws grip, and {way} they close to {} mm at the least. They are counted there.",
            across(from)
        )),
        (_, Some(to)) if range.too_wide(gripped) => Some(format!(
            "The bar is {bar} mm across where the chuck's jaws grip, and {way} they open to {} mm at the most. They are counted as on the bar.",
            across(to)
        )),
        _ => None,
    }
}
