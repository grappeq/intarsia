//! The face of the material nearest a direction, and the turn by hand that
//! brings it up: for "Bring this face up" on a part's face. By hand the
//! material is turned by quarter turns only, so a face of the part at a
//! slope to the material is brought as near as one can: the page refuses it
//! with the nearest face and how far off it is.

use serde::Serialize;

use super::moves::{bringing_up, TurnSaid};
use super::{Face, Lie, Turn};

/// The face of the material nearest a direction, as [`nearest`] finds it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Nearest {
    /// The face of the material, as it first lay, whose outward direction
    /// is nearest.
    pub face: Face,
    /// How far the direction is off that face's, degrees, to a thousandth:
    /// 0 for a direction square to the material.
    pub degrees_off: f64,
    /// The turn by hand that brings the face up from how the material lies,
    /// its fewest moves as the file writes them and in words, and where the
    /// material ends up; None where it is up already.
    pub turn: Option<TurnSaid>,
}

/// Directions within this of one another, along two axes, are as near.
const TIE: f64 = 1e-9;

/// For the material lying as `lie`, and a direction `d` in the material as
/// it first lay (a part's face's normal, pointing out of the part): the
/// face of the material nearest it, how far off, and the turn that brings
/// that face up. The fewest moves bring a face up in one: the tip or roll
/// that brings it, or for the face underneath the turn over left to right
/// ([`super::moves::bringing_up`]).
///
/// A direction midway between faces goes to the first of them in the order
/// [`Face::ALL`]: the face first up, the one underneath, then the front,
/// right, back and left edges. Refused in words for a direction of no
/// length, or one not a number.
pub fn nearest(lie: Lie, d: [f64; 3]) -> Result<Nearest, String> {
    let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    if !length.is_finite() || length == 0.0 {
        return Err("A direction has a length, and is three numbers: none is given.".into());
    }
    let unit = d.map(|v| v / length);
    let along = |face: Face| {
        let out = face.out();
        (0..3).map(|k| f64::from(out[k]) * unit[k]).sum::<f64>()
    };
    let most = Face::ALL.iter().map(|f| along(*f)).fold(f64::NEG_INFINITY, f64::max);
    let face = Face::ALL.into_iter().find(|f| along(*f) >= most - TIE).expect("one face is nearest");
    let cos = along(face).clamp(-1.0, 1.0);
    let degrees = (cos.acos().to_degrees() * 1000.0).round() / 1000.0;
    // Where that face looks now, as the material lies.
    let m = lie.rotation();
    let out = face.out();
    let now = [0, 1, 2].map(|i| (0..3).map(|k| m[i][k] * out[k]).sum::<i8>());
    let turn = bringing_up(now).map(|m| TurnSaid::of(lie, Turn::of_moves(&[m])));
    Ok(Nearest { face, degrees_off: if degrees == 0.0 { 0.0 } else { degrees }, turn })
}
