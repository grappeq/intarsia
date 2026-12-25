//! A part turned by any angle: how its placing says it, and turning one.
//!
//! **The angles** say the turn from the axes of the model's file to the
//! stock's: about the stock's X, then its Y, then its Z, right-handed, in
//! degrees. As matrices, `R = Rz(z) · Ry(y) · Rx(x)`.
//!
//! **A placing** ([`PlacedModel`]) stands a point of the file by `up`, turns
//! it about X by `tilt[0]` and about Y by `tilt[1]` ([`Stance`]), then about Z
//! by `turn`. `size` is the box of the part's own triangles once stood and
//! tilted, before `turn` ([`PlacedModel::own_box`]). The box of the file's
//! corners stood and tilted is larger than that: a tilted box is no box.
//!
//! **Each turn is written one way** ([`written`]). One that brings one of the
//! six sides squarely up has `up` and `turn` and no `tilt`, as every placing
//! had before there was a tilt, so that its keys and its files are the ones
//! they were. Any other has `up` +z, a `tilt` and `turn`. A placing written
//! otherwise is refused ([`refusal`]).
//!
//! **Turning a part** about a point is [`turned_about`]; the angles a part has
//! are [`angles_of`].

use serde::Serialize;

use crate::holes::Placing;
use crate::model::{extent, Triangle};
use crate::project::{PlacedModel, Up};
use crate::toolpath::P3;

type Matrix = [[f64; 3]; 3];

/// How near a side must be to squarely up to be so, degrees: 1000 mm across,
/// it is then off by under a fiftieth of a micron.
pub const SQUARE: f64 = 1e-6;

/// How a part stands before it is turned about the upright axis: the side of
/// its file that is up, and its tilt. A turn, never a mirror.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stance {
    up: Up,
    /// `Ry · Rx` of the tilt, row by row. None for no tilt: the numbers of a
    /// part that has none are the file's own, to the bit.
    tilt: Option<Matrix>,
}

impl Stance {
    /// A point or a direction of the file as it is once the part stands.
    pub fn stand(&self, p: P3) -> P3 {
        let p = self.up.stand(p);
        self.tilt.map_or(p, |m| m.map(|row| row[0] * p[0] + row[1] * p[1] + row[2] * p[2]))
    }

    /// A point or a direction of the part as it stands, put back in the axes
    /// of the file: [`Stance::stand`] undone.
    pub fn unstand(&self, p: P3) -> P3 {
        // The inverse of a turn is its transpose.
        let p = self.tilt.map_or(p, |m| [0, 1, 2].map(|j| m[0][j] * p[0] + m[1][j] * p[1] + m[2][j] * p[2]));
        self.up.unstand(p)
    }
}

/// The sine and the cosine of an angle, exact at each quarter turn.
fn sin_cos(degrees: f64) -> (f64, f64) {
    let quarters = degrees / 90.0;
    if quarters.fract() != 0.0 {
        return degrees.to_radians().sin_cos();
    }
    match quarters.rem_euclid(4.0) as u8 {
        0 => (0.0, 1.0),
        1 => (1.0, 0.0),
        2 => (0.0, -1.0),
        _ => (-1.0, 0.0),
    }
}

impl PlacedModel {
    /// How the part stands, before its `turn`.
    pub fn stance(&self) -> Stance {
        let tilt = self.tilt.map(|[x, y]| {
            let ((sx, cx), (sy, cy)) = (sin_cos(x), sin_cos(y));
            [[cy, sy * sx, sy * cx], [0.0, cx, -sx], [-sy, cy * sx, cy * cx]]
        });
        Stance { up: self.up, tilt }
    }

    /// The triangles of the model's file as the part stands, before its
    /// `turn` and where the file's origin is.
    pub fn stood(&self, triangles: &[Triangle]) -> Vec<Triangle> {
        let stance = self.stance();
        triangles.iter().map(|t| t.map(|p| stance.stand(p))).collect()
    }

    /// The part's own box: that round its triangles as it stands, before its
    /// `turn`. What a placing is measured by. None where there are no
    /// triangles, or a corner of one is not a number.
    pub fn own_box(&self, triangles: &[Triangle]) -> Option<(P3, P3)> {
        extent(&self.stood(triangles))
    }
}

/// How a part stands before its `turn`, as every key says it: the side up,
/// after it the size where it is not the file's (`+z*1.2`), and after that the
/// tilt where there is one, each to the bit. What tells two tilts, and two
/// sizes, of a part apart in each key and cache.
pub(crate) fn said(placed: &PlacedModel) -> String {
    let up = match placed.up {
        Up::PlusZ => "+z",
        Up::MinusZ => "-z",
        Up::PlusY => "+y",
        Up::MinusY => "-y",
        Up::PlusX => "+x",
        Up::MinusX => "-x",
    };
    let up = if placed.scale == 1.0 { up.to_string() } else { format!("{up}*{}", placed.scale) };
    match placed.tilt {
        None => up,
        // Never "-0".
        Some([x, y]) => format!("{up}~{}~{}", x + 0.0, y + 0.0),
    }
}

/// Whether `text`, how a part stood as [`said`] says it, is how `placed`
/// stands and as large as it is, each angle of the tilt within `near` degrees.
pub(crate) fn stands_as(placed: &PlacedModel, text: &str, near: f64) -> bool {
    let bare = said(&PlacedModel { tilt: None, ..placed.clone() });
    let mut parts = text.split('~');
    let angles: Option<Vec<f64>> = (parts.next() == Some(bare.as_str())).then(|| parts.map(|n| n.parse().ok()).collect()).flatten();
    match (angles.as_deref(), placed.tilt) {
        (Some([]), None) => true,
        (Some([x, y]), Some(tilt)) => wrapped(x - tilt[0]).abs() <= near && wrapped(y - tilt[1]).abs() <= near,
        _ => false,
    }
}

/// An angle within a half turn of 0: more than -180, up to 180. One that is
/// there already is as it was, to the bit.
fn wrapped(degrees: f64) -> f64 {
    if degrees > -180.0 && degrees <= 180.0 {
        return degrees;
    }
    let turn = degrees.rem_euclid(360.0);
    if turn > 180.0 { turn - 360.0 } else { turn }
}

/// A number a sum has left a hair from one of six places is that one: turns
/// there and back end on the numbers they began with, and an angle typed stays
/// as typed. Any other is as it is, and none is -0.
pub(crate) fn tidy(value: f64) -> f64 {
    let near = (value * 1e6).round() / 1e6;
    (if (value - near).abs() < 1e-9 { near } else { value }) + 0.0
}

fn tidy_angle(degrees: f64) -> f64 {
    wrapped(tidy(wrapped(degrees)))
}

/// The angles that say the turn `angles` do, with X and Z more than -180 and
/// up to 180 and Y from -90 to 90.
fn canonical([x, y, z]: P3) -> P3 {
    let y = wrapped(y);
    // Past a quarter turn about Y the turn is another about each.
    let (x, y, z) = if y.abs() > 90.0 { (x + 180.0, 180f64.copysign(y) - y, z + 180.0) } else { (x, y, z) };
    [tidy_angle(x), tidy_angle(y), tidy_angle(z)]
}

/// How a placing says the turn `angles` do: its `up`, `tilt` and `turn`. The
/// one way of writing it: see the module's notes.
pub fn written(angles: P3) -> (Up, Option<[f64; 2]>, f64) {
    let [x, y, z] = canonical(angles);
    let quarter = (x / 90.0).round();
    if 90.0 - y.abs() <= SQUARE {
        // About the X that then points straight up or down, a turn is one
        // about Z: Ry(90) · Rx(x) is Rz(-x) · Ry(90).
        let (up, turn) = if y > 0.0 { (Up::MinusX, z - x) } else { (Up::PlusX, z + x) };
        return (up, None, tidy_angle(turn));
    }
    if y.abs() <= SQUARE && (x - 90.0 * quarter).abs() <= SQUARE {
        let up = match quarter as i8 {
            0 => Up::PlusZ,
            1 => Up::PlusY,
            -1 => Up::MinusY,
            _ => Up::MinusZ,
        };
        return (up, None, z);
    }
    (Up::PlusZ, Some([x, y]), z)
}

/// The angles about the stock's X, Y and Z that a part is turned by, degrees:
/// X and Z more than -180 and up to 180, Y from -90 to 90.
pub fn angles_of(placed: &PlacedModel) -> P3 {
    let [x, y] = match (placed.tilt, placed.up) {
        (Some(tilt), _) => tilt,
        (None, Up::PlusZ) => [0.0, 0.0],
        (None, Up::MinusZ) => [180.0, 0.0],
        (None, Up::PlusY) => [90.0, 0.0],
        (None, Up::MinusY) => [-90.0, 0.0],
        (None, Up::PlusX) => [0.0, -90.0],
        (None, Up::MinusX) => [0.0, 90.0],
    };
    canonical([x, y, placed.turn])
}

/// Why a placing's `tilt` is not one the project takes, in words: None for
/// none, and for one that is.
pub(crate) fn refusal(placed: &PlacedModel) -> Option<&'static str> {
    let [x, y] = placed.tilt?;
    if ![x, y].iter().all(|v| v.is_finite() && v.abs() <= PlacedModel::MOST_TURN) {
        return Some("its tilt must be from -360 to 360 degrees each way");
    }
    if placed.up != Up::PlusZ {
        return Some("a tilted part is kept with +z up, and its tilt says the rest");
    }
    if y.abs() > 90.0 {
        return Some("its tilt about Y must be from -90 to 90 degrees: past that, the same turn is written with other angles");
    }
    written([x, y, 0.0]).1.is_none().then_some("its tilt brings one of its sides squarely up, which is kept as the side up and no tilt")
}

/// The tilt of a part turned over with the material about X, which its turn
/// about Z then follows: `Rx(180) · Ry(y) · Rx(x)` is `Ry(-y) · Rx(x + 180)`.
/// Its own box stays as large.
pub(crate) fn turned_over([x, y]: [f64; 2]) -> [f64; 2] {
    [tidy_angle(x + 180.0), tidy(-y)]
}

/// A part once it is turned ([`turned_about`]).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Turned {
    pub placed: PlacedModel,
    /// Where the point it was turned about now is, in the stock's axes: X and Y
    /// as they were, and Z another where the part was put on the bottom. What
    /// the next turn about the same point of the part is given, so that turns
    /// there and back end where they began.
    pub about: P3,
}

/// The part placed as `placed` says, turned to `angles` with the point `about`
/// of it kept where it is: `triangles` those of its file, or of the body
/// placed, `about` in the stock's axes, mm from its lower left corner and
/// above its bottom.
///
/// The point stays in X and Y. A part that `stands` on the stock's bottom
/// stands on it after, whatever the point; one that does not keeps the point
/// as high as it was, but for one that would then reach below the bottom,
/// which is put down on it.
///
/// Fails, in words, for a part of no triangles, for what is not a number, for
/// a point further off than a place may be, and
/// for a placing the project would refuse.
pub fn turned_about(triangles: &[Triangle], placed: &PlacedModel, angles: P3, about: P3, stands: bool) -> Result<Turned, String> {
    if !angles.iter().chain(&about).all(|v| v.is_finite()) {
        return Err(format!("part \"{}\": the angles and the point it is turned about must be numbers", placed.name));
    }
    if about.iter().any(|v| v.abs() > PlacedModel::MOST_LENGTH) {
        return Err(format!(
            "part \"{}\": the point it is turned about must be within {} mm of the stock's corner",
            placed.name,
            PlacedModel::MOST_LENGTH
        ));
    }
    let none = || format!("part \"{}\" has no triangles", placed.name);
    let kept = placed.unplace(about, placed.own_box(triangles).ok_or_else(none)?);
    let (up, tilt, turn) = written(angles);
    // Put at the stock's corner first, to see where the point then is.
    let mut next = PlacedModel { up, tilt, turn, at: [0.0; 2], lift: 0.0, ..placed.clone() };
    let (low, high) = next.own_box(triangles).ok_or_else(none)?;
    next.size = [0, 1, 2].map(|k| high[k] - low[k]);
    let there = Placing::of(&next, triangles).ok_or_else(none)?.point(kept);
    next.at = [0, 1].map(|k| tidy(about[k] - there[k]));
    next.lift = if stands { 0.0 } else { tidy(about[2] - there[2]).max(0.0) };
    next.validate()?;
    let about = [about[0], about[1], tidy(there[2] + next.lift)];
    Ok(Turned { placed: next, about })
}

#[cfg(test)]
mod tests;
