//! The 4th axis, held at an angle: a bar of material on a module that turns
//! it about X, and what the project file holds of it (slice 6 of
//! `docs/design/setups-plan.md`).
//!
//! The material is held on the bed or on the axis ([`Held`], `base.held`).
//! On the axis it is a bar along X, its low end in the chuck
//! ([`Bar`]), and a turn says the angle it is turned to
//! ([`Angle`], [`crate::turn::Turn::to`]), not a turn by hand. What the
//! machine's module measures is kept with the machine ([`MachineAxis`]) and
//! answered with its defaults by [`module_of`].
//!
//! What a project may not hold is refused as it is read ([`validate`]); what
//! a step may not do on the axis, or on the bed, is refused of the step
//! ([`refusal`]). Which goes where follows the lies of slice 5
//! ([`crate::turn::unbuilt`]): a kind of step the axis does not take is
//! read, and refused where it stands.

mod angle;
mod held;
mod module;
mod refused;

pub use angle::Angle;
pub use held::{Bar, BarShape, Held};
pub use module::{module_of, MachineAxis, Module};
pub use refused::{refusal, takes, validate};
pub use refused::{BY_HAND_ON_AXIS, INLAY, LOCATING, MEASURED, TO_ON_BED, UNDER_BY_HAND, UNDER_TO};

/// How a length or an angle is said: to a thousandth, without zeros that
/// say nothing.
fn said(value: f64) -> String {
    let text = format!("{value:.3}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

impl crate::project::Task {
    /// Whether the step is a turn on the 4th axis, to an angle. It is a turn
    /// as one by hand is: [`crate::project::Task::is_by_hand`] is true of
    /// both, since the list does not make it inside a file yet.
    pub fn turns_on_axis(&self) -> bool {
        matches!(self, crate::project::Task::Turn(turn) if turn.on_axis().is_some())
    }
}

#[cfg(test)]
pub(crate) mod tests;
