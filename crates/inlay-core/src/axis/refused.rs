//! What is refused of the 4th axis, in words: of a project as it is read
//! ([`validate`]), and of a step where it stands ([`refusal`]).

use super::{far_end, jaws_words, module_of, over_bed, said, unsaid_over_the_bit, BarShape};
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
/// What refuses a file measured from a locator hole on the axis.
pub const MEASURED: &str = "This side's files are measured from a locator hole, and the stock is a bar on the 4th axis: files there are measured from the axis alone.";

/// What refuses a step that cuts on the axis where how far the axis lies
/// below the holder is not typed.
pub const AXIS_BELOW_TOP: &str = "How far the 4th axis lies below the flat bottom of the collet, where the tool comes out, with Z fully up, is not known: measure it and type it in the machine's settings. No step is cut on the axis without it.";

/// What refuses a step that cuts on the axis where the machine's Y behind
/// the module is not typed: a file could not take the tool there before a
/// change of tool, nor before its end.
pub const BACK_Y: &str = "Where the back is, the machine's own Y behind the 4th axis module, is not known: read it off the Controller and type it in the machine's settings. No step is cut on the axis without it.";

/// What refuses a step that cuts on the axis where the machine's holder has
/// no diameter: it could not be kept off the chuck and the tailstock.
pub const HOLDER: &str = "The collet's diameter is not known: type it in the machine's settings. No step is cut on the axis without it, as the collet is to be kept off the chuck and the tailstock.";

/// What refuses a step that cuts on the axis where how much of the bar is in
/// the chuck is not said: where a cut lies along the machine hangs on it.
pub const IN_CHUCK: &str = "How much of the bar is in the chuck is not said, and it has no default: say how far the bar sticks out of the jaws. No step is cut on the axis without it.";

/// What keeps step `index` from being done as the stock is held, in words:
/// a turn of the kind the stock does not take, a step under one, and on the
/// axis a glue-up, a sawing off, an inlay's step, locating holes, and any
/// step that cuts while a size of the module is missing, one of what stands
/// over the bit ([`super::over_the_bit`]), or how much of the bar is in the chuck, or where what holds its
/// far end is not said, contradicts itself or is a second chuck the bar is not
/// in ([`far_end::unsaid`]), where how its chucks' jaws reach is not said or
/// not checked ([`jaws_words::unsaid`]), or where
/// the bar or a chuck would hit the bed as it turns ([`over_bed`]): the first
/// of these alone, in this order. None
/// for every step of a project on the bed with no turn to an angle.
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
        (true, None) if step.task.cuts() => return of_the_bar(project),
        (_, None) => return None,
    };
    Some(why.to_string())
}

/// What keeps every step that cuts from being cut on the bar of `project`, on
/// the axis, in words, whatever it cuts: the first alone of what [`refusal`]
/// says of the module, the machine and how the bar is held.
pub(super) fn of_the_bar(project: &Project) -> Option<String> {
    let module = module_of(project);
    let missing = {
        let in_chuck = project.base.held.bar().is_some_and(|bar| bar.in_chuck.is_none());
        let height = module.axis_below_top.is_none().then_some(AXIS_BELOW_TOP);
        let back = module.back_y.is_none().then_some(BACK_Y);
        height.or(back).or_else(|| unsaid_over_the_bit(&project.machine)).or(in_chuck.then_some(IN_CHUCK))
    };
    let why = missing.map(str::to_string);
    why.or_else(|| far_end::unsaid(project)).or_else(|| jaws_words::unsaid(project)).or_else(|| over_bed::hits_the_bed(project))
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
    if bar.in_chuck.is_some_and(|length| !(length.is_finite() && length >= 0.0)) {
        return Err("how much of the bar is in the chuck must be 0 mm or more".into());
    }
    if let Some((long, deep)) = project.design.as_ref().map(|d| d.placed_size()) {
        if let Some(held) = bar.in_chuck.filter(|held| *held >= long) {
            return Err(format!(
                "{} mm of the bar are in the chuck and the bar is {} mm long: nothing of it sticks out to be cut",
                said(held),
                said(long)
            ));
        }
        let longest = module_of(project).longest_bar;
        if long > longest + SAME {
            return Err(format!("the bar is {} mm long, and the 4th axis takes one of {} mm at most", said(long), said(longest)));
        }
        let across = project.base.thickness;
        if bar.shape == BarShape::Round && (deep - across).abs() > SAME {
            return Err(format!(
                "a round bar's page is as deep as its diameter: the page is {} mm deep and the bar {} mm across",
                said(deep),
                said(across)
            ));
        }
    }
    far_end::validate(bar, module_of(project).far_end, project.design.as_ref().map(|d| d.placed_size().0))
}
