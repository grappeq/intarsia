//! What is not built yet of the turns by hand, and is held back in words:
//! a step on the material stood on an edge or spun a quarter round on the
//! bed, and what a cut standing on an edge leaves unsaid.
//!
//! A turn about X, Y or Z by 90, 180 or 270 degrees is read and its lie
//! worked out ([`super::lies`]). The stock can be turned into any of the 24
//! lies ([`crate::views`]). What is asked of a lie is whether a step can be
//! built on it ([`is_built`]): the drawing and the parts are turned only
//! into a lie that keeps the edges along X and Y, as a turn over and a spin
//! half round do. A step on any other lie is refused, alone ([`refusal`]);
//! a turn there is done.
//!
//! A glue-up, a sawing off and an inlay's steps work on the view up and keep
//! the piece glued in with it: they are refused with an edge up, and once a
//! step has cut the material standing on an edge ([`edge_cut`]).
//!
//! Pin holes are mirrored about the line of a turn over: before any other
//! turn they are refused ([`pins`]).
//!
//! A step itself, the stock aside, can be built on any lie: the drawing and
//! the parts are turned into every one ([`step_refusal`]).

use super::{lies, turn_of, Face, Lie};
use crate::locate::With;
use crate::project::{Project, Task};

/// Whether a step can be built with the material lying as `lie`: the
/// drawing and the parts are turned into it, a lie that keeps the edges
/// along X and Y where they were or turns them end for end.
pub fn is_built(lie: Lie) -> bool {
    lie.plan_flips().is_some()
}

/// Whether the material lies with an edge up as `lie`: neither the face
/// first up nor the one underneath.
pub fn on_edge(lie: Lie) -> bool {
    !matches!(lie.up(), Face::Top | Face::Bottom)
}

/// Whether a step above step `index` cuts the material standing on an edge:
/// one that is not done by hand nor suppressed, on a lie with an edge up.
/// Every step of the list where `index` is past its end.
pub fn edge_cut(project: &Project, index: usize) -> bool {
    let lies = lies(project);
    project
        .steps
        .iter()
        .zip(&lies)
        .take(index)
        .any(|(step, lie)| on_edge(*lie) && !step.task.is_by_hand() && !project.is_suppressed(step))
}

/// What keeps step `index` from being built, of the lies, in words: a step
/// other than a turn on a lie no step is built on ([`is_built`]); a glue-up,
/// a sawing off or an inlay's step with an edge up, or after a step that cut
/// the material standing on an edge ([`edge_cut`]). None for every other
/// step.
pub fn refusal(project: &Project, index: usize) -> Option<String> {
    let step = project.steps.get(index)?;
    let lie = lies(project)[index];
    let inlay = matches!(step.task, Task::Glue { .. } | Task::Saw { .. }) || step.task.is_inlay();
    if inlay && on_edge(lie) {
        return Some(ON_EDGE.to_string());
    }
    if inlay && edge_cut(project, index) {
        return Some(AFTER_EDGE.to_string());
    }
    if matches!(step.task, Task::Turn(_)) || is_built(lie) {
        return None;
    }
    Some(if on_edge(lie) {
        "The material stands on an edge here: a step on an edge is not built yet.".to_string()
    } else {
        "The material lies spun a quarter round here: a step on it is not built yet.".to_string()
    })
}

/// What refuses a glue-up, a sawing off or an inlay's step with an edge up.
pub const ON_EDGE: &str = "The material stands on an edge here: a glue-up, a sawing off and an inlay's steps are made with the face first up or the one underneath up.";

/// What refuses them once a step has cut the material standing on an edge.
pub const AFTER_EDGE: &str = "Above this step the material has been cut standing on an edge: a glue-up, a sawing off and an inlay's steps are not made after that, since the faces do not see what a cut from an edge took.";

/// What keeps a step done by hand at `index` (a turn, a glue-up, a sawing)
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
    (!next.is_over()).then(|| {
        "Pin holes are cut beside their mirror about the line of a turn over, about X or Y by 180 degrees: the turn below this step is not one. Cut locator holes for the probe, or put a turn over below it.".to_string()
    })
}

/// Whether a step can be built on the lie it stands on, the stock aside,
/// and if not, why, in words: on any of the 24 lies it can, but for a step
/// on drawn shapes with an edge up, which has no page to draw on yet
/// ([`super::page::drawn_on_edge`]). A part that cannot be placed as the
/// material lies refuses the steps on its shapes ([`super::place::unlaid`]).
/// Whether the stock can be turned to the lie is [`is_built`]'s, and holds
/// back the steps after a turn it cannot make ([`refusal`]).
pub fn step_refusal(project: &Project, index: usize) -> Option<String> {
    super::page::drawn_on_edge(project, index)
}
