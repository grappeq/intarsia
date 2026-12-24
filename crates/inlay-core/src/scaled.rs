//! A part of another size than in its file.
//!
//! **A scaled part is an ordinary part of that size.** It is made so once,
//! where the file is read, on the page (`web/src/model/scaledPart.ts`): its
//! triangles and every length its faces say are of the scaled part before the
//! core is handed them. So nothing here multiplies what it is given, and no
//! shape, height, hole, edge, map or file knows of a scale. What a placing's
//! [`PlacedModel::scale`] is for is:
//!
//! - **to say which size it is**, in the project's file and, through
//!   [`crate::tilt::said`], in every key a part's triangles or maps are kept
//!   under. A part handed over at another size than the project says is
//!   refused by its box ([`crate::parts::Parts::of`]);
//! - **to change it** ([`scaled_about`]), and to know the part's shapes again
//!   at the new size, so that the steps keep them ([`carried`]).

use crate::holes::Placing;
use crate::model::Triangle;
use crate::project::PlacedModel;
use crate::tilt::{tidy, Turned};
use crate::toolpath::P3;

pub mod carried;

/// The least and the most a part may be of its size in the file.
pub const LEAST: f64 = 0.1;
pub const MOST: f64 = 10.0;

/// Why `scale` is none a part may have, in words: None for one it may.
pub(crate) fn refusal(scale: f64) -> Option<&'static str> {
    // Not a number is in no range.
    (!(LEAST..=MOST).contains(&scale)).then_some("its scale must be a number from 0.1 to 10, 1 being the size in its file")
}

/// Whether a scale is that of the file, which the project's file leaves out.
pub(crate) fn is_as_in_its_file(scale: &f64) -> bool {
    *scale == 1.0
}

/// The part placed as `placed` says, made `scale` times the size in its file
/// with the point `about` of it kept where it is, in the stock's axes, mm from
/// its lower left corner and above its bottom: `before` the triangles of the
/// part as it is, of its present scale, `after` those of the part `scale`
/// times its file's size.
///
/// The side up, the tilt, the turn and the body stay. The point stays in X and
/// Y. A part that `stands` on the stock's bottom stands on it after, whatever
/// the point; one that does not keeps the point as high as it was, but for one
/// that would then reach below the bottom, which is put down on it: as
/// [`crate::tilt::turned_about`] has it.
///
/// Fails, in words, for a scale a part may not have, for a point that is no
/// place, for a part of no triangles, and for a placing the project would
/// refuse.
pub fn scaled_about(before: &[Triangle], after: &[Triangle], placed: &PlacedModel, scale: f64, about: P3, stands: bool) -> Result<Turned, String> {
    let fail = |what: &str| format!("part \"{}\": {what}", placed.name);
    if let Some(why) = refusal(scale) {
        return Err(fail(why));
    }
    if !about.iter().all(|v| v.is_finite() && v.abs() <= PlacedModel::MOST_LENGTH) {
        return Err(fail(&format!("the point it is scaled about must be within {} mm of the stock's corner", PlacedModel::MOST_LENGTH)));
    }
    let none = || format!("part \"{}\" has no triangles", placed.name);
    let by = scale / placed.scale;
    let kept = placed.unplace(about, placed.own_box(before).ok_or_else(none)?).map(|v| v * by);
    // Put at the stock's corner first, to see where the point then is.
    let mut next = PlacedModel { scale, at: [0.0; 2], lift: 0.0, ..placed.clone() };
    let (low, high) = next.own_box(after).ok_or_else(none)?;
    next.size = [0, 1, 2].map(|k| high[k] - low[k]);
    let there = Placing::of(&next, after).ok_or_else(none)?.point(kept);
    next.at = [0, 1].map(|k| tidy(about[k] - there[k]));
    next.lift = if stands { 0.0 } else { tidy(about[2] - there[2]).max(0.0) };
    next.validate()?;
    let about = [about[0], about[1], tidy(there[2] + next.lift)];
    Ok(Turned { placed: next, about })
}

#[cfg(test)]
mod tests;
