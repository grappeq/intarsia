//! Picked faces of a part and the way over them with a flat end mill, the bar turned only as
//! far as they need (`docs/design/picked-faces-plan.md`). No step and no move is here.
//!
//! **One convention.** X counts along the bar, Y and Z from its axis, as the bar first lies,
//! all in millimetres. An angle is what the bar is turned by from there, in degrees,
//! right-handed about X, as [`crate::axis::Angle`] and [`crate::turn::Lying`] count it: at 90
//! the face first at the back (plus Y) is up. So a face that looks to `(y, z)` is up at
//! `atan2(y, z)`. A file says such an angle times the machine's `a_sign`
//! ([`crate::axis::Module::a_sign`]), and nothing here knows of that. With the bar turned, a
//! mill's middle is at a place *along* the bar and one *across* it, plus towards the back, and
//! the height of its tip counts from the axis: all three in the machine's own directions.
//!
//! - [`Faces`]: what a project's file holds of them, and the run of triangles a picked face is
//!   ([`Picked::run`]).
//! - [`Face`]: a picked face with its outward normals and the angles they are up at
//!   ([`Span`]); [`groups`]: the faces that are cut in one go.
//! - [`Tip`]: how low the tip of a flat mill may come over the **whole** part, at an angle or
//!   anywhere in a range of them. Never under the part, whichever faces are picked: all else
//!   here only chooses where lines go.
//! - [`Tip::height_of`] and [`Tip::heights_along`]: the same for a flat, a ball or a V mill with its
//!   shank ([`Cutter`]), its middle over the axis: at a place, and along a way that turns the bar.
//! - [`lines`]: at which angles and where across lines go along the bar.
//! - [`Over`]: the way of the tip along a line, over the faces and never under the part, and
//!   what it leaves of them ([`Cut::leaves`]).
//! - [`Rocked`]: the sweeps over curved faces round the bar, at one place along it after
//!   another, and what each leaves ([`Sweep::leaves`]).
//! - [`most_unreached`]: what of a face stays however the lines go.

mod cutter;
mod foot;
mod groups;
mod lines;
mod look;
mod picked;
mod reached;
mod straight;
mod sweep;
mod tip;
mod turning;
mod way;

pub use cutter::Cutter;
pub use groups::{groups, Group, Member};
pub use lines::{lines, Line, Mill};
pub use look::{Face, Span};
pub use picked::{Faces, Moves, Picked};
pub use reached::{most_unreached, reaches, Left, STAYS};
pub use sweep::{flat_and_curved, Rocked, Rocking, Spot, Stop, Sweep};
pub use tip::{Stand, Tip};
pub use turning::Turning;
pub use way::{height_at, Cut, Over, Place, Way};

use crate::toolpath::P3;

/// The bar turned by an angle.
#[derive(Debug, Clone, Copy)]
struct Turned {
    sin: f64,
    cos: f64,
}

impl Turned {
    fn to(degrees: f64) -> Turned {
        let (sin, cos) = degrees.to_radians().sin_cos();
        Turned { sin, cos }
    }

    /// A place, or a direction, of the bar as it first lies, as it is once turned.
    fn of(self, [x, y, z]: P3) -> P3 {
        [x, y * self.cos - z * self.sin, y * self.sin + z * self.cos]
    }
}

#[cfg(test)]
pub(crate) mod tests;
