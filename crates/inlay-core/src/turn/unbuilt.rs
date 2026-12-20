//! What is not built yet of the turns by hand, and is held back in words:
//! the material stood on an edge, or spun a quarter round on the bed.
//!
//! A turn about X, Y or Z by 90, 180 or 270 degrees is read and its lie
//! worked out ([`super::lies`]), but the stock, the drawing and the parts are
//! turned only into a lie that keeps the edges along X and Y, as a turn over
//! and a spin half round do ([`Lie::plan_flips`]). From the first turn that
//! brings any other lie, nothing is built: the turn says so and leaves the
//! stock as it was ([`by_hand`]), every step after it is refused
//! ([`refusal`]), and what reads the stretches of the list beside the stock
//! sees the list as the stock went through it ([`held_back`]). So no cell of
//! the stock, no file and no check is made from a lie that is not read
//! rightly.
//!
//! Pin holes are mirrored about the line of a turn over: before any other
//! turn they are refused ([`pins`]).
//!
//! A step itself, the stock aside, can be built on any lie: the drawing and
//! the parts are turned into every one ([`step_refusal`]).

use std::borrow::Cow;

use super::{lies, turn_of, Lie};
use crate::locate::With;
use crate::project::{Project, Task};

/// Whether the stock, the drawing and the parts are turned into `lie`: one
/// that keeps the edges along X and Y where they were or turns them end for
/// end.
pub fn is_built(lie: Lie) -> bool {
    lie.plan_flips().is_some()
}

/// The place of the first turn that counts and brings the material into a
/// lie that is not built ([`is_built`]). None where every turn is built.
pub fn first(project: &Project) -> Option<usize> {
    let lies = lies(project);
    project
        .steps
        .iter()
        .zip(&lies)
        .position(|(step, lie)| turn_of(project, step).is_some() && !is_built(*lie))
}

/// What keeps step `index` from being built, where it stands at or after the
/// first turn that is not built ([`first`]): the turn itself, a turn after it,
/// a step on a lie that is not built, and any other step after it. None for
/// every other step, and in a list whose turns are all built.
pub fn refusal(project: &Project, index: usize) -> Option<String> {
    let from = first(project)?;
    let step = project.steps.get(index).filter(|_| index >= from)?;
    let lie = lies(project)[index];
    let edge = !matches!(lie.up(), super::Face::Top | super::Face::Bottom);
    Some(match (&step.task, index == from) {
        (Task::Turn(_), true) if edge => {
            "Standing the material on an edge is not built yet: the stock is left as it was, and no step after this turn is built.".to_string()
        }
        (Task::Turn(_), true) => {
            "Spinning the material a quarter round is not built yet: the stock is left as it was, and no step after this turn is built.".to_string()
        }
        (Task::Turn(_), false) => "A turn above this one is not built yet: the stock is left as it was.".to_string(),
        _ if is_built(lie) => "A turn above this step is not built yet: no step after it is built.".to_string(),
        _ if edge => "The material stands on an edge here: a step on an edge is not built yet.".to_string(),
        _ => "The material lies spun a quarter round here: a step on it is not built yet.".to_string(),
    })
}

/// What keeps a step done by hand at `index` (a turn, a glue-up, a sawing)
/// from being done, in words: a turn not built at or above it
/// ([`refusal`]), or a turn between an inlay's pocket and its glue-up or
/// sawing ([`super::over_a_turn`]). None where it can be done.
pub fn by_hand(project: &Project, index: usize) -> Option<String> {
    refusal(project, index).or_else(|| super::over_a_turn(project, index))
}

/// The project as the stock is taken through it: every turn from the first
/// that is not built on taken as not done (suppressed), so that the sides
/// and lies read beside the stock are those the stock went through. The
/// project itself where every turn is built.
pub(crate) fn held_back(project: &Project) -> Cow<'_, Project> {
    let Some(from) = first(project) else {
        return Cow::Borrowed(project);
    };
    let mut out = project.clone();
    for step in out.steps.iter_mut().skip(from).filter(|step| matches!(step.task, Task::Turn(_))) {
        step.suppressed = true;
    }
    Cow::Owned(out)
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
