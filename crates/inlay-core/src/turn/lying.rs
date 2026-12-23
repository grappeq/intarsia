//! How the material lies at a step: one of the 24 lies, or on the 4th axis a
//! slant ([`Lying`]). What takes either asks it here for the rotation, the
//! size as it lies and the words.

use serde::Serialize;

use super::lie::Way;
use super::{moves, Lie, Slant, Turn};
use crate::axis::{Angle, BarShape};
use crate::project::Project;

/// One of the 24 lies, or a slant: a bar turned about X to any other angle.
/// A bar at 0, 90, 180 or 270 degrees is always the lie, never a slant, so
/// that two are the same where the bar lies the same, to the thousandth of a
/// degree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Lying {
    Lie(Lie),
    Slant(Slant),
}

/// The rotation of the first lie into how the material lies, row by row: of
/// whole numbers for one of the 24, as [`Lie::rotation`] has it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Rotation {
    Whole([[i8; 3]; 3]),
    Slant([[f64; 3]; 3]),
}

impl Lying {
    /// The material as it first lies.
    pub const FIRST: Lying = Lying::Lie(Lie::FIRST);

    /// A bar turned to `angle`, counted from how it first lay.
    pub fn at(angle: Angle) -> Lying {
        match (angle.lie(), Slant::of(angle)) {
            (Some(lie), _) => Lying::Lie(lie),
            (None, Some(slant)) => Lying::Slant(slant),
            // An angle is one or the other.
            (None, None) => Lying::FIRST,
        }
    }

    /// The lie, where it is one of the 24; None at a slant.
    pub fn lie(self) -> Option<Lie> {
        match self {
            Lying::Lie(lie) => Some(lie),
            Lying::Slant(_) => None,
        }
    }

    /// The slant, where it is one.
    pub fn slant(self) -> Option<Slant> {
        match self {
            Lying::Lie(_) => None,
            Lying::Slant(slant) => Some(slant),
        }
    }

    /// The angle a bar is turned to that lies so; None for a lie no turn about
    /// X alone comes to.
    pub fn angle(self) -> Option<Angle> {
        match self {
            Lying::Lie(lie) => [0.0, 90.0, 180.0, 270.0].into_iter().filter_map(Angle::of).find(|angle| angle.lie() == Some(lie)),
            Lying::Slant(slant) => Some(slant.angle()),
        }
    }

    /// The material as it lies once `turn` is done to it as it lies now. No
    /// hand turns a bar that lies at a slant: a turn by hand, which the axis
    /// refuses, leaves it.
    pub fn turned(self, turn: Turn) -> Lying {
        match (turn.way, self) {
            (Way::To(angle), _) => Lying::at(angle),
            (Way::ByHand(_), Lying::Lie(lie)) => Lying::Lie(lie.turned(turn)),
            (Way::ByHand(_), Lying::Slant(_)) => self,
        }
    }

    /// The rotation, as the page is given it: whole numbers for a lie.
    pub fn rotation(self) -> Rotation {
        match self {
            Lying::Lie(lie) => Rotation::Whole(lie.rotation()),
            Lying::Slant(slant) => Rotation::Slant(slant.rotation()),
        }
    }

    /// The rotation as nine numbers, as [`super::place::triangles_turned`]
    /// takes it: a direction `v` of the material as it first lay is
    /// `rotation · v` now.
    pub fn numbers(self) -> [[f64; 3]; 3] {
        match self {
            Lying::Lie(lie) => lie.rotation().map(|row| row.map(f64::from)),
            Lying::Slant(slant) => slant.rotation(),
        }
    }

    /// How large the material is as it lies, of a material `size` large as it
    /// first lay whose section is `shape`: as long, as wide and as thick as it
    /// is seen from there. For a lie what [`Lie::size`] says, to the bit.
    pub fn size(self, size: [f64; 3], shape: BarShape) -> [f64; 3] {
        match self {
            Lying::Lie(lie) => lie.size(size),
            Lying::Slant(slant) => slant.size(size, shape),
        }
    }

    /// [`Lying::size`] of the stock of `project`, as it first lies there.
    pub fn size_in(self, project: &Project) -> [f64; 3] {
        self.size(crate::views::size_of(project), shape_of(project))
    }

    /// How the material lies, in words, against how it first lay: for a lie
    /// what [`Lie::words`] says, None for the first; at a slant
    /// [`Slant::words`].
    pub fn words(self, shape: BarShape) -> Option<String> {
        match self {
            Lying::Lie(lie) => lie.words(),
            Lying::Slant(slant) => Some(slant.words(shape)),
        }
    }

    /// Where the material ends up, as [`moves::ends`] says it of a lie.
    pub(crate) fn ends(self, shape: BarShape) -> String {
        match self {
            Lying::Lie(lie) => moves::ends(lie),
            Lying::Slant(slant) => slant.ends(shape),
        }
    }

    /// What tells it from every other, for keeping what hangs on it.
    pub(crate) fn key(self) -> String {
        match self {
            Lying::Lie(lie) => format!("{:?}", lie.rotation()),
            Lying::Slant(slant) => format!("to {}", slant.angle()),
        }
    }
}

impl From<Lie> for Lying {
    fn from(lie: Lie) -> Lying {
        Lying::Lie(lie)
    }
}

/// The section of the stock of `project`: a bar's on the axis, and of a board
/// on the bed, which lies at no slant, a rectangle.
pub(crate) fn shape_of(project: &Project) -> BarShape {
    project.base.held.bar().map_or(BarShape::Rectangular, |bar| bar.shape)
}
