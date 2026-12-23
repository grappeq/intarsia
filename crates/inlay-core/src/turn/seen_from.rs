//! What a part's shape is seen from, as its key says: a face of the material
//! as it first lay, or on the 4th axis the direction that is up once the bar
//! is turned to an angle.
//!
//! - **A shape of a face** has the face's word before its key, and one of the
//!   face first up none ([`super::shapes::keyed`]).
//! - **A shape of a direction** has the angle there, `a30:`, `a22.5:`
//!   ([`keyed_at`]): the letter `a` and the angle as [`Angle`] says it, to a
//!   thousandth of a degree, without zeros that say nothing. The same for the
//!   levels an outline keeps.
//!
//! The two are never one, at 90 degrees either: a shape of `a90:` lies on the
//! page of its direction and is found where a part seen from an edge is not,
//! as one turned in its place by 23 degrees. So what asks for the shapes of a
//! face, and compares, is never given one of a direction.

use super::Face;
use crate::axis::Angle;

/// What a part's shape is seen from. It can be held against a [`Face`]
/// alone: a direction is none of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SeenFrom {
    Face(Face),
    /// From above, with the bar on the 4th axis turned to this angle.
    Angle(Angle),
}

impl SeenFrom {
    /// The angle, of a shape of a direction.
    pub fn angle(self) -> Option<Angle> {
        match self {
            SeenFrom::Face(_) => None,
            SeenFrom::Angle(angle) => Some(angle),
        }
    }
}

impl PartialEq<Face> for SeenFrom {
    fn eq(&self, face: &Face) -> bool {
        matches!(self, SeenFrom::Face(mine) if mine == face)
    }
}

/// What a mark of a direction begins with, the angle after it.
const TURNED: char = 'a';

/// The key of a shape or a level seen with the bar turned to `angle`: `key`
/// as `features` gives it, the angle before it, `a30:area@1.00,2.00,3.00`.
pub fn keyed_at(angle: Angle, key: &str) -> String {
    format!("{TURNED}{}{}{key}", super::said(angle.degrees()), super::shapes::BETWEEN)
}

/// The angle a key's mark says, `before` being what stands before the first
/// `:`; None where it says none. Any number after the letter is one, so that
/// `a030` or `a390` is 30 degrees and no shape of a face.
pub(super) fn angle_in(before: &str) -> Option<Angle> {
    let number = before.strip_prefix(TURNED)?;
    let plain = number.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | '-'));
    number.parse::<f64>().ok().filter(|_| plain).and_then(Angle::of)
}
