//! A list that cuts from many directions: said once, and built all the same.
//!
//! A view of the bar is kept for each direction cut (`crate::views::by_angle`),
//! and every turn reads all of them, so a list holds and takes more with each.
//! The number was set from what lists were measured to hold in the built wasm
//! (`docs/design/setups-plan.md`, "A list with a slant in the built wasm"): at 36,
//! 0.95 GB, and 1.9 while one is edited, just under half of what a wasm can.

use super::Angle;
use crate::project::Project;
use crate::timeline::StepRun;

/// The most directions a list cuts from with nothing said of it.
pub const MANY_DIRECTIONS: usize = 36;

/// Warns the step that cuts from one direction more than [`MANY_DIRECTIONS`],
/// once for the list. A direction is one a step's file cuts from: a turn
/// passed through is none, nor is a step that is suppressed or could not be
/// built, and one come back to counts once.
pub(crate) fn warn_of_many(project: &Project, steps: &mut [StepRun]) {
    let mut cut: Vec<Angle> = Vec::new();
    let mut past = None;
    for (index, (went, lying)) in steps.iter().zip(crate::turn::lyings(project)).enumerate() {
        let built = went.cuts() && !went.suppressed && went.part.as_deref().is_some_and(|part| part.is_ok());
        let Some(angle) = lying.angle().filter(|angle| built && !cut.contains(angle)) else { continue };
        cut.push(angle);
        if cut.len() == MANY_DIRECTIONS + 1 {
            past = Some(index);
        }
    }
    if let Some(index) = past {
        steps[index].warnings.push(said(cut.len()));
    }
}

/// What it is told, of a list that cuts from `directions`.
fn said(directions: usize) -> String {
    format!("The list cuts from {directions} directions: past {MANY_DIRECTIONS} it is slow and takes much memory.")
}
