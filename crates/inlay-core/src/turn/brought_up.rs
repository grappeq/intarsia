//! The angle a bar on the 4th axis is turned to so that a direction comes
//! straight up: "Bring this face up" on a part's face, on the axis. On the
//! bed: [`super::nearest`].
//!
//! The axis turns the bar about X alone, so a direction that leans along the
//! bar is brought straight up by no turn. It is refused, with the angle that
//! brings it nearest and how far off level the face then stays.

use serde::Serialize;

use crate::axis::Angle;
use crate::geom::length;

/// What brings a direction up, as [`brought_up`] finds it. The angle of one
/// that no turn brings straight up has a name of its own, so that it is not
/// taken for an answer.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged, rename_all_fields = "camelCase")]
pub enum BroughtUp {
    /// Turned to `angle`, the direction is straight up.
    Up {
        angle: Angle,
        /// Whether the bar lies there already.
        there: bool,
    },
    /// The direction leans along the bar.
    Leans {
        /// Why it is refused, in words.
        refused: String,
        /// The angle that brings it nearest to straight up.
        nearest: Angle,
        /// How far off level a face looking that way then stays, degrees, to a
        /// thousandth: never 0.
        degrees_off: f64,
    },
}

/// Refused of a direction along the bar, which every turn leaves level.
pub const ALONG_THE_BAR: &str = "The face looks along the bar, out of one of its ends: no turn on the 4th axis brings it up.";

/// For a bar turned to `at`, and a direction `d` in the material as it first
/// lay (a part's face's normal, pointing out of the part): the angle that
/// brings it straight up, counted as [`Angle`] counts, right-handed about X
/// from how the bar first lay, so 90 for the face first at the back.
///
/// The angle is given to the thousandth of a degree a turn is kept to, which
/// leaves a face half a thousandth off level at most. A direction that leans
/// along X by more than that, so by a lean said as 0.001 degrees or more, is
/// not brought up ([`BroughtUp::Leans`]).
///
/// Refused in words for a direction along X, to the thousandth of a degree,
/// which has no nearest angle, for one of no length and one not a number.
pub fn brought_up(at: Angle, d: [f64; 3]) -> Result<BroughtUp, String> {
    let most = d.iter().fold(0.0f64, |most, v| most.max(v.abs()));
    if !d.iter().all(|v| v.is_finite()) || most == 0.0 {
        return Err("A direction has a length, and is three numbers: none is given.".into());
    }
    let [x, y, z] = d.map(|v| v / most);
    let degrees_off = (x.abs().atan2(length(y, z)).to_degrees() * 1000.0).round() / 1000.0;
    if degrees_off >= 90.0 {
        return Err(ALONG_THE_BAR.into());
    }
    let angle = Angle::of(y.atan2(z).to_degrees()).ok_or(ALONG_THE_BAR)?;
    if degrees_off > 0.0 {
        let refused = format!(
            "The face leans along the bar: no turn on the 4th axis brings it straight up. Turned to {angle} it comes nearest, and stays {}° off level.",
            super::said(degrees_off)
        );
        return Ok(BroughtUp::Leans { refused, nearest: angle, degrees_off });
    }
    Ok(BroughtUp::Up { angle, there: angle == at })
}
