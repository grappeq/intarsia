//! A profile turned with a flat end mill: the geometry of it (8b of
//! `docs/design/turning-plan.md`). No step and no move is here: `build::lathe` asks
//! what of a part is round, and `build::roughing` for a mill's way along it.
//!
//! X counts along the bar, Y and Z from the bar's axis, all in millimetres.
//!
//! - [`Outline`]: how far a part reaches from the axis at each place along it,
//!   worked out from its triangles, with its corners and grown by what is left
//!   for the finish.
//! - [`round_along`]: over which stretches the part is round.
//! - [`faces`]: picked faces of a part, cut with the bar turned only as far as they need.
//! - [`turned_outline`]: a placed part's outline on its bar, for the panel's picture.
//! - [`beside_the_axis`]: how far off the axis a cylinder of the part lies.
//! - [`FlatMill`]: a flat mill standing over the turning bar. How low its tip may
//!   go ([`Heights`]), what it leaves, and how far it may go on a turn; and where
//!   a way is low or stands over another ([`Heights::low`], [`Heights::over`]).
//! - [`what_is_left`]: what several mills in turn leave ([`Pass`]), and
//!   [`left_over`], where that stands over the part.
//!
//! **Which way each is rounded.** An outline, the heights of a tip and what a mill
//! leaves are chains of straight pieces that stand in for curves. Each is never
//! under the curve and at most a few thousandths over it: a cut that follows them
//! leaves that much, and never takes it.

mod beside;
mod chain;
pub mod faces;
mod groove;
mod left;
mod on_the_bar;
mod outline;
mod reach;
mod ridge;
mod round;
mod search;
mod staircase;
mod stretches;

pub use beside::beside_the_axis;
pub use left::{left_over, what_is_left, LeftOver, Pass};
pub use on_the_bar::{turned_outline, TurnedOutline};
pub use outline::{Corner, Outline};
pub use reach::{FlatMill, Heights};
pub use round::{least_round, round_along, round_for, RoundStretch};

#[cfg(test)]
pub(crate) mod tests;
