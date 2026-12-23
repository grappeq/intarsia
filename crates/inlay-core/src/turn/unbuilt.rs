//! What the lies hold back, in words: a glue-up, a sawing off and an
//! inlay's steps with an edge up or after a cut on an edge, pin holes before
//! a turn that is not a turn over, and a step on drawn shapes with an edge
//! up.
//!
//! A turn of any moves about X, Y or Z by 90, 180 or 270 degrees is read and
//! its lie worked out ([`super::lyings`]). The stock is turned into any of the 24 lies
//! ([`crate::views`]), and a step is built from the project as it lies on
//! any of them ([`super::as_it_lies`]): nothing is refused for the lie
//! alone.
//!
//! What the stock takes as it is held, on the bed or as a bar on the 4th
//! axis, is refused first, in the axis's own words ([`crate::axis::refusal`]).
//!
//! A glue-up, a sawing off and an inlay's steps work on the view up and keep
//! the piece glued in with it: they are refused with an edge up, and once a
//! step has cut the material standing on an edge ([`edge_cut`]).
//!
//! Pin holes are mirrored about the line of a turn over: before any other
//! turn they are refused ([`pins`]).
//!
//! A step on drawn shapes with an edge up has no page to draw on yet, and
//! locating holes and a file measured from one are worked out for turns
//! over alone ([`step_refusal`]).
//!
//! On the 4th axis a bar is turned to any angle, a slant too. A step on drawn
//! shapes or on a part's shapes waits at a slant ([`at_a_slant`]): the bar
//! has no page to lay them on there yet. And the stock is not turned to a
//! slant yet: from the first on every step waits ([`stock_waits`]).

use super::{lies, lyings, turn_of, Face, Lie};
use crate::locate::With;
use crate::project::{Project, Task};

/// Whether the material lies with an edge up as `lie`: neither the face
/// first up nor the one underneath.
pub fn on_edge(lie: Lie) -> bool {
    !matches!(lie.up(), Face::Top | Face::Bottom)
}

/// Whether a step above step `index` cuts the material standing on an edge:
/// one that cuts ([`Task::cuts`]) and is not suppressed, on a lie with an edge up.
/// Every step of the list where `index` is past its end.
pub fn edge_cut(project: &Project, index: usize) -> bool {
    let lies = lies(project);
    project
        .steps
        .iter()
        .zip(&lies)
        .take(index)
        .any(|(step, lie)| on_edge(*lie) && step.task.cuts() && !project.is_suppressed(step))
}

/// What keeps step `index` from being built, of the stock as it lies, in
/// words: a glue-up, a sawing off or an inlay's step with an edge up, or
/// after a step that cut the material standing on an edge ([`edge_cut`]);
/// before those, what is refused of any step as the stock is held
/// ([`crate::axis::refusal`]). None for every other step: every other step
/// is built on any lie.
pub fn refusal(project: &Project, index: usize) -> Option<String> {
    let step = project.steps.get(index)?;
    if let Some(refused) = crate::axis::refusal(project, index) {
        return Some(refused);
    }
    if let Some(waits) = at_a_slant(project, index).or_else(|| stock_waits(project, index)) {
        return Some(waits);
    }
    let inlay = matches!(step.task, Task::Glue { .. } | Task::Saw { .. }) || step.task.is_inlay();
    if !inlay {
        return None;
    }
    if on_edge(lies(project)[index]) {
        return Some(ON_EDGE.to_string());
    }
    edge_cut(project, index).then(|| AFTER_EDGE.to_string())
}

/// **The one refusal of a stock at a slant**, until the stock of such a list
/// is built: for step `index`, where a turn to a slant that counts stands at
/// or above it, that the stock is not worked out from there on, so that no
/// step has a stock or a file. None in every list with no slant, and before
/// the first. Steps back at a quarter angle wait too: what a slant's steps
/// cut would be missing from their stock.
pub(crate) fn stock_waits(project: &Project, index: usize) -> Option<String> {
    let slant = lyings(project).into_iter().take(index + 1).find_map(|lying| lying.slant())?;
    Some(format!(
        "The bar is turned to {} at or above this step. The stock is not worked out yet from a turn to any angle but 0°, 90°, 180° and 270° on, so there is no file from there on.",
        slant.angle()
    ))
}

/// For a step at `index` that holds drawn shapes or a part's shapes, where
/// the bar lies at a slant: the words that refuse it. None for a step that
/// holds neither, as a facing of the whole stock, and at a quarter angle.
pub(crate) fn at_a_slant(project: &Project, index: usize) -> Option<String> {
    let step = project.steps.get(index)?;
    let angle = lyings(project).get(index)?.slant()?.angle();
    let holds = |of_part: bool| project.design.iter().flat_map(|d| &d.regions).any(|r| r.feature.is_some() == of_part && step.region_ids.contains(&r.id));
    if holds(false) {
        return Some(format!(
            "Drawn shapes are not cut with the bar turned to {angle} yet: they are cut with it at 0° or at 180°. Move the step to such a side."
        ));
    }
    (holds(true) || step.from_model.is_some()).then(|| {
        format!("A part's shapes are not cut with the bar turned to {angle} yet: they are cut with it at 0°, 90°, 180° or 270°. Move the step to the side they are seen from.")
    })
}

/// What refuses a glue-up, a sawing off or an inlay's step with an edge up.
pub const ON_EDGE: &str = "The material stands on an edge here: a glue-up, a sawing off and an inlay's steps are made with the face first up or the one underneath up.";

/// What refuses them once a step has cut the material standing on an edge.
pub const AFTER_EDGE: &str = "Above this step the material has been cut standing on an edge: a glue-up, a sawing off and an inlay's steps are not made after that, since the faces do not see what a cut from an edge took.";

/// What keeps a step that cuts nothing at `index` (a turn, by hand or on
/// the 4th axis, a glue-up, a sawing)
/// from being done, in words: a refusal of the lies ([`refusal`]), or a turn
/// between an inlay's pocket and its glue-up or sawing
/// ([`super::over_a_turn`]). None where it can be done.
pub fn by_hand(project: &Project, index: usize) -> Option<String> {
    refusal(project, index).or_else(|| super::over_a_turn(project, index))
}

/// For pin holes at `index`, where the next turn that counts below them is
/// not a turn over about X or Y: the words that refuse them, as their holes
/// are mirrored about the line of a turn over. None for every other step.
pub fn pins(project: &Project, index: usize) -> Option<String> {
    let step = project.steps.get(index)?;
    if !matches!(&step.task, Task::Locate(l) if l.with == With::Pins) {
        return None;
    }
    let next = project.steps[index + 1..].iter().find_map(|s| turn_of(project, s))?;
    (!next.is_over()).then(|| PINS_BEFORE_NOT_OVER.to_string())
}

/// What refuses pin holes before a turn that is not one turn over: the
/// words of [`pins`], and of the pin holes' own build where it finds such a
/// turn, so that neither refuses with no words.
pub const PINS_BEFORE_NOT_OVER: &str = "Pin holes are cut beside their mirror about the line of a turn over, about X or Y by 180 degrees: the turn below this step is not one. Cut locator holes for the probe, or put a turn over below it.";

/// Whether a step can be built on the lie it stands on, the stock aside,
/// and if not, why, in words: on any of the 24 lies it can, but for a step
/// on drawn shapes with an edge up, which has no page to draw on yet
/// ([`super::page::drawn_on_edge`]). A part that cannot be placed as the
/// material lies refuses the steps on its shapes ([`super::place::unlaid`]).
/// Locating holes, and a file measured from a locator hole, are worked out
/// after turns over alone ([`locating`]).
pub fn step_refusal(project: &Project, index: usize) -> Option<String> {
    locating(project, index).or_else(|| super::page::drawn_on_edge(project, index))
}

/// For locating holes at `index`, or a step whose file is measured from a
/// locator hole, where a quarter turn (by 90 or 270 degrees, onto an edge
/// or spun on the bed) counts at or above it: the words that refuse it.
/// Where the holes lie and how the files are measured from them is worked
/// out for turns over, and a spin half round that lies as two of them,
/// alone. None for every other step.
pub(crate) fn locating(project: &Project, index: usize) -> Option<String> {
    let step = project.steps.get(index)?;
    let quarter = project.steps[..=index].iter().filter_map(|s| turn_of(project, s)).any(|turn| !turn.keeps_the_axes());
    if !quarter || !step.task.cuts() {
        return None;
    }
    if matches!(step.task, Task::Locate(_)) {
        return Some(LOCATING_AFTER.to_string());
    }
    let start = &project.steps[super::stretch_start(project, index)];
    let measured = turn_of(project, start).is_some_and(|turn| turn.origin.is_some());
    measured.then(|| MEASURED_AFTER.to_string())
}

/// What refuses locating holes after a quarter turn.
pub const LOCATING_AFTER: &str = "Locating holes are not cut after a quarter turn, which stands the material on an edge or spins it a quarter round: one stands above this step. Move the holes above it.";

/// What refuses a file measured from a locator hole after a quarter turn.
pub const MEASURED_AFTER: &str = "This side's files are measured from a locator hole, which is worked out after turns over and half turns alone: a quarter turn stands above. Take the origin off the turn, or the quarter turn out of the list.";
