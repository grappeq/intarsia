//! What is said of the chucks' jaws on a bar, in words: what refuses each
//! step that cuts ([`unsaid`]), and what is warned of ([`range_warning`]).

use super::jaws::{gripped, Range, MOST_UNDER};
use super::jaws_tick::Stale;
use super::{far_end, module_of, said, set_on, HeldOn, Readings, TickedFor};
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

/// Readings as they are said: to a hundredth, as a caliper shows.
fn listed(readings: &Readings) -> String {
    let said: Vec<String> = readings.list().iter().map(|r| said((r * 100.0).round() / 100.0)).collect();
    match said.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => said.concat(),
    }
}

/// Why no step is cut on the bar of `project` for how its chucks' jaws reach,
/// in words: how far is not typed, the jaw has no such face, more of the bar is
/// said to be in them than they let in, or the caliper's readings of them are
/// not ticked for this very jaw, face and bar. The first of these alone. None on
/// the bed.
pub(super) fn unsaid(project: &Project) -> Option<String> {
    not_known(project).or_else(|| not_checked(project))
}

/// The first of [`unsaid`] that leaves where the jaws reach not known: all of
/// it but the caliper's tick.
pub(super) fn not_known(project: &Project) -> Option<String> {
    let bar = project.base.held.bar()?;
    let module = module_of(project);
    let two = far_end::in_two_chucks(project);
    if module.jaws.is_none() {
        let typed = project.machine.axis.unwrap_or_default();
        return if typed.chuck_diameter.is_none() {
            Some(NO_SWEEP.to_string())
        } else {
            (two && typed.far_chuck_diameter.is_none()).then(|| NO_FAR_SWEEP.to_string())
        };
    }
    // With no drawing there is no step to refuse.
    gripped(project)?;
    let Some(set) = set_on(project).filter(|_| TickedFor::now(project).is_some()) else {
        return Some(NO_SUCH_FACE.to_string());
    };
    if let Some(most) = set.most_in {
        for (holds, whose) in [(bar.in_chuck, super::JAWS), (bar.in_far_chuck.filter(|_| two), super::SECOND_JAWS)] {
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

/// That the caliper's readings are not ticked for this very jaw, face and bar.
/// None where no jaw stands on the bar.
fn not_checked(project: &Project) -> Option<String> {
    let bar = project.base.held.bar()?;
    let (set, stands) = set_on(project).zip(TickedFor::now(project))?;
    let now = listed(&set.readings);
    let Some(ticked) = bar.jaws_checked else {
        return Some(format!(
            "The chuck's jaws are not checked on this bar: by the machine's settings a caliper reads no more than {now} mm across them, from their tips back, and not more than {MOST_UNDER} mm under that. Measure them there and tick it. No step is cut on the axis until then."
        ));
    };
    Some(match ticked.stale(&set.readings, &stands)? {
        Stale::Reads(was) => format!(
            "The chuck's jaws were checked at {} mm across, and by the machine's settings they are {now} mm across on this bar, from their tips back: measure them there again and tick those. No step is cut on the axis until then.",
            listed(&was)
        ),
        Stale::Another(how) => format!(
            "The chuck's jaws were checked {how}: check them again. By the machine's settings a caliper reads no more than {now} mm across them on this bar, from their tips back, and not more than {MOST_UNDER} mm under that. It does not show how far a step stands out or how thick a jaw is: measure those with care. No step is cut on the axis until it is ticked again."
        ),
        Stale::TooSmall(was) => format!(
            "The chuck's jaws were checked at {} mm across, and by the machine's settings they are {now} mm across on this bar, from their tips back: more than {MOST_UNDER} mm under is too small for this face of the jaws. Check which face holds the bar, and the jaw's sizes in the machine's settings, then measure there again and tick those. No step is cut on the axis until then.",
            listed(&was)
        ),
    })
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
