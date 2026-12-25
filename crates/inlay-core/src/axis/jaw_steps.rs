//! A jaw's steps as they stand on the bar, for a picture of it.
//!
//! **For drawing only.** Nothing that keeps a tool off may read this: what the
//! jaws sweep as they turn, to their corners, is [`super::Set`]'s, and it alone
//! is what a cut is held to.

use super::jaws::{gripped, stands};
use super::{HeldOn, Jaws};
use crate::project::Project;

/// One step of a jaw as it stands on a bar, seen from the side: a block from
/// where the step begins back to the chuck's face, mm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JawBlock {
    /// Along the bar, from the jaws' tips back; `to` is the chuck's face.
    pub from: f64,
    pub to: f64,
    /// From the axis, flat: without how thick the jaw is across. Neither is
    /// under 0, so that a step that would come wholly past the axis has none of
    /// its width left.
    pub inner: f64,
    pub outer: f64,
}

/// The jaws as a picture has them on a bar.
#[derive(Debug, Clone, PartialEq)]
pub struct JawsDrawn {
    /// How far from the axis the face that holds the bar stands, mm.
    pub grips_at: f64,
    /// How far from the axis the side of the bar is that it grips, mm: less than
    /// `grips_at` where the jaws do not close as far as the bar.
    pub gripped: f64,
    /// A block a step, from the jaw's long end.
    pub steps: Vec<JawBlock>,
}

/// The steps of `jaws` whose face `on` stands `at` from the axis. None where the
/// jaw has no such face.
///
/// The usual way in the long end is the nearest to the axis, and each step
/// stands behind the one before it. Reversed, the steps on the long end's side
/// of the riser that grips stand outside of it, and the others inside the
/// gripped radius, behind the bar's end.
pub(super) fn blocks(jaws: &Jaws, on: HeldOn, at: f64) -> Option<Vec<JawBlock>> {
    let before = jaws.before(on)?;
    let long = jaws.steps()[0].out;
    let of = |(k, step): (usize, &super::JawStep)| {
        // How far the step's two sides are from the long end.
        let (near, far) = (jaws.reach(k), jaws.reach(k + 1));
        let (inner, outer) = if before == 0 {
            (at + near, at + far)
        } else {
            let grips = jaws.reach(before);
            (at + grips - far, at + grips - near)
        };
        JawBlock { from: long - step.out, to: long, inner: inner.max(0.0), outer: outer.max(0.0) }
    };
    Some(jaws.steps().iter().enumerate().map(of).collect())
}

/// The machine's jaws as they are drawn on the bar of `project`, at both chucks
/// alike. None with no jaw, on the bed, with no drawing and where the jaw has no
/// such face.
pub fn jaws_drawn(project: &Project) -> Option<JawsDrawn> {
    let (jaws, on, grips_at) = stands(project)?;
    Some(JawsDrawn { grips_at, gripped: gripped(project)?, steps: blocks(&jaws, on, grips_at)? })
}
