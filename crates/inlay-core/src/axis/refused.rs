//! What is refused of the 4th axis, in words: of a project as it is read
//! ([`validate`]), and of a step where it stands ([`refusal`]).

use super::{far_end, jaws_words, module_of, said, BarShape, FarEnd, JawsGrip, Tips};
use crate::project::{Project, Task};
use crate::turn::Turn;

/// How far apart two lengths of the bar may be and still be one, mm: they
/// are said to a thousandth.
pub(super) const SAME: f64 = 0.001;

/// Whether a turn is of the kind the project's stock takes as it is held:
/// one by hand on the bed, one to an angle on the axis. Any other turns
/// nothing: it is refused, and the material lies as it lay.
pub fn takes(project: &Project, turn: Turn) -> bool {
    project.base.held.on_axis() == turn.on_axis().is_some()
}

/// What refuses a turn to an angle where the stock is held on the bed.
pub const TO_ON_BED: &str = "A turn to an angle is of a bar on the 4th axis, and the stock is held on the bed: turn it by hand, or hold it on the axis.";
/// What refuses a turn by hand where the stock is a bar on the 4th axis.
pub const BY_HAND_ON_AXIS: &str = "The stock is a bar on the 4th axis: it is turned to an angle, never by hand. Say the angle it is turned to, or hold the stock on the bed.";
/// What refuses a step under a turn that is refused by [`TO_ON_BED`].
pub const UNDER_TO: &str = "A turn to an angle stands above this step, and the stock is held on the bed: the turn is not made, so this step has no side to cut from.";
/// What refuses a step under a turn that is refused by [`BY_HAND_ON_AXIS`].
pub const UNDER_BY_HAND: &str = "A turn by hand stands above this step, and the stock is a bar on the 4th axis: the turn is not made, so this step has no side to cut from.";
/// What refuses a glue-up, a sawing off or an inlay's step on the axis.
pub const INLAY: &str = "The stock is a bar on the 4th axis: a glue-up, a sawing off and an inlay's steps are made with the stock on the bed.";
/// What refuses locating holes and pin holes on the axis.
pub const LOCATING: &str = "The stock is a bar on the 4th axis: locating holes and pin holes are cut with the stock on the bed.";
/// What a step that finishes to the model says on the axis: it waits.
pub const FINISH: &str = "Waits: a bar on the 4th axis is not finished with a ball yet.";
/// What refuses a file measured from a locator hole on the axis.
pub const MEASURED: &str = "This side's files are measured from a locator hole, and the stock is a bar on the 4th axis: files there are measured from the axis alone.";

/// What refuses a step that cuts on the axis where how long the bar is between
/// the jaws is not said: where its far end is, and what is kept off there, hangs
/// on it.
pub const LENGTH_NOT_SAID: &str = "How long the bar is between the jaws is not said, and it has no default: type the length between the jaws, or out of them where nothing holds the far end. No step is cut on the axis without it.";

/// What keeps step `index` from being done as the stock is held, in words:
/// a turn of the kind the stock does not take, a step under one, and on the
/// axis a glue-up, a sawing off, an inlay's step, locating holes, finishing to
/// the model, and any step that cuts while how long the bar is between the jaws
/// is not said, or where what its far end was set up on is not what the machine
/// has there ([`far_end::unsaid`]), or where how
/// its chucks' jaws reach is not said ([`jaws_words::unsaid`]): the first of
/// these alone, in this order. After them, what refuses a step that turns the
/// bar in its cuts, on the bed that alone, and one that cuts a part after its
/// parting off (`build::turning_tasks`). None for every step of a project on
/// the bed with no turn to an angle.
pub fn refusal(project: &Project, index: usize) -> Option<String> {
    let step = project.steps.get(index)?;
    let on_axis = project.base.held.on_axis();
    if let Task::Turn(turn) = step.task {
        if !takes(project, turn) {
            return Some(if on_axis { BY_HAND_ON_AXIS } else { TO_ON_BED }.to_string());
        }
    }
    if on_axis {
        if step.task.is_inlay() || matches!(step.task, Task::Glue { .. } | Task::Saw { .. }) {
            return Some(INLAY.to_string());
        }
        if matches!(step.task, Task::Locate(_)) {
            return Some(LOCATING.to_string());
        }
        if matches!(step.task, Task::Finish(_)) {
            return Some(FINISH.to_string());
        }
    }
    if !on_axis && step.task.cuts_while_turning() {
        return Some(crate::build::NEEDS_THE_AXIS.to_string());
    }
    // The last turn above it that is not made.
    let above = project.steps[..index].iter().rev().find_map(|s| match s.task {
        Task::Turn(turn) if !takes(project, turn) && !project.is_suppressed(s) => Some(turn),
        _ => None,
    });
    let why = match (on_axis, above) {
        (true, Some(above)) if above.origin.is_some() => MEASURED,
        (true, Some(_)) => UNDER_BY_HAND,
        (false, Some(_)) => UNDER_TO,
        (true, None) if step.task.cuts() => return of_the_bar(project).or_else(|| crate::build::turning_refusal(project, index)),
        (_, None) => return None,
    };
    Some(why.to_string())
}

/// What keeps every step that cuts from being cut on the bar of `project`, on
/// the axis, in words, whatever it cuts: the first alone of what [`refusal`]
/// says of the module, the machine and how the bar is held.
pub(super) fn of_the_bar(project: &Project) -> Option<String> {
    let unsaid = Tips::of(project).is_some_and(|tips| tips.length_not_said());
    let why = unsaid.then(|| LENGTH_NOT_SAID.to_string());
    why.or_else(|| far_end::unsaid(project)).or_else(|| jaws_words::unsaid(project))
}

/// What a project cannot hold of the 4th axis, refused as it is read: the
/// module's sizes and the housing's two sides out of range, a turn of the
/// kind the stock does not take, and a bar that cannot be held so. How wide it is refuses nothing: past the
/// module's `widest_bar` its steps warn ([`super::swing_warning`]).
pub fn validate(project: &Project) -> Result<(), String> {
    if let Some(axis) = &project.machine.axis {
        axis.validate()?;
    }
    crate::stick_out::validate_housing(&project.machine)?;
    for step in &project.steps {
        if let Task::Turn(turn) = step.task {
            if !takes(project, turn) {
                let why = if project.base.held.on_axis() { BY_HAND_ON_AXIS } else { TO_ON_BED };
                return Err(format!("step \"{}\": {why}", step.name));
            }
        }
    }
    let Some(bar) = project.base.held.bar() else {
        return Ok(());
    };
    if let Some((long, deep)) = project.design.as_ref().map(|d| d.placed_size()) {
        too_long(project, long)?;
        let across = project.base.thickness;
        if bar.shape == BarShape::Round && (deep - across).abs() > SAME {
            return Err(format!(
                "a round bar's page is as deep as its diameter: the page is {} mm deep and the bar {} mm across",
                said(deep),
                said(across)
            ));
        }
    }
    Ok(())
}

/// Refuses a bar `long` between the jaws of `project` that is longer than the
/// module takes, what the jaws take in counted with it where that is known.
fn too_long(project: &Project, long: f64) -> Result<(), String> {
    let longest = module_of(project).longest_bar;
    // A length still to be said is that of the page alone.
    let not_said = Tips::of(project).is_some_and(|tips| tips.length_not_said());
    let jaws = if not_said { 0.0 } else { JawsGrip::of(project).both() };
    if long + jaws <= longest + SAME {
        return Ok(());
    }
    let bar = format!("the bar is {} mm {}", said(long), free(project));
    let most = format!("the 4th axis takes one of {} mm at most", said(longest));
    Err(if jaws > 0.0 { format!("{bar} and {} mm with what the jaws take in, and {most}", said(long + jaws)) } else { format!("{bar}, and {most}") })
}

/// Between what a bar's length is counted, in words, as the bar of `project` is
/// held.
pub(super) fn free(project: &Project) -> &'static str {
    match Tips::of(project).map_or(FarEnd::Nothing, |tips| tips.far_end()) {
        FarEnd::Chuck => "between the jaws",
        FarEnd::Tailstock => "from the jaws to the tailstock",
        FarEnd::Nothing => "out of the jaws",
    }
}
