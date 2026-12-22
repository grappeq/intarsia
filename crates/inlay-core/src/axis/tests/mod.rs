//! The bar on the 4th axis: what the project file holds of it, read and
//! refused, and what is refused of a step.

use super::*;
use crate::project::{Project, Step, Task};
use crate::turn::tests::{board, pocket, step};
use crate::turn::Turn;

pub(crate) mod file;
mod module;
mod steps;

/// A turn to an angle, as a step.
fn to(id: &str, degrees: f64) -> Step {
    step(id, Vec::new(), Task::Turn(Turn::to(degrees).unwrap()))
}

/// The test board, 60 long, 40 deep and 6 thick, as a bar on the axis with
/// 15 mm of it in the chuck.
fn bar(steps: Vec<Step>) -> Project {
    let mut p = board(steps);
    p.base.held = Held::Axis(Bar { in_chuck: Some(15.0), ..Bar::default() });
    p
}
