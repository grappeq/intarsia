//! An angle a bar on the 4th axis is turned to.

use serde::{Serialize, Serializer};

use super::said;
use crate::turn::{Axis, Lie, Move};

/// The angle a bar is turned to, counted from how it first lay,
/// right-handed about X: at 90 the face first at the back is up, at 180 the
/// face first underneath, at 270 the face first at the front. Kept in
/// thousandths of a degree, from 0 up to 360: 360 is 0, and -90 is 270.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Angle {
    thousandths: u32,
}

impl Angle {
    /// The angle of `degrees`, None where it is not a finite number.
    pub fn of(degrees: f64) -> Option<Angle> {
        if !degrees.is_finite() {
            return None;
        }
        // Within one turn before it is rounded, and again after: 359.9999
        // is rounded up to 360, which is 0.
        let thousandths = (degrees.rem_euclid(360.0) * 1000.0).round() as u32 % 360_000;
        Some(Angle { thousandths })
    }

    /// In degrees, from 0 up to 360.
    pub fn degrees(self) -> f64 {
        f64::from(self.thousandths) / 1000.0
    }

    /// How a bar turned to the angle lies, where that is one of the 24
    /// lies: at 0, 90, 180 and 270. None at any other, a slant.
    pub fn lie(self) -> Option<Lie> {
        match self.thousandths {
            0 => Some(Lie::FIRST),
            90_000 | 180_000 | 270_000 => Some(Lie::FIRST.moved(Move { about: Axis::X, angle: (self.thousandths / 1000) as u16 })),
            _ => None,
        }
    }
}

/// The angle in words: "90°", "22.5°".
impl std::fmt::Display for Angle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}°", said(self.degrees()))
    }
}

/// A number of degrees, a whole one written as one.
impl Serialize for Angle {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if self.thousandths % 1000 == 0 {
            serializer.serialize_u32(self.thousandths / 1000)
        } else {
            serializer.serialize_f64(self.degrees())
        }
    }
}
