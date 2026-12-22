//! What a view was cut from its own face, apart from what a turn lowered it
//! by.
//!
//! At a turn after a cut at right angles the view that comes up is lowered
//! by what the other views took ([`super::cubes`]), and it goes aside so. Its
//! heights then hold cuts that are another face's: a pocket from above that
//! runs out over the front edge is in the front edge's view once the material
//! has stood on that edge, cut there or not. Read as the edge's, that pocket's
//! floor would be to a cell where it is exact, and a side would be named that
//! cut nothing there. So the cells a turn lowered are kept, each with its own
//! height before, until a cut goes deeper there: [`super::runs`] reads the
//! views by their own heights. Nothing is missed by it: what lowered a view is
//! in the view that was cut.

use std::borrow::Cow;

/// The cells of the view up a turn lowered: each cell, its own height
/// before, and the height the turn left it at.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Lowered(Vec<(u32, f32, f32)>);

impl Lowered {
    /// From the view's own heights as the turn found them and the heights it
    /// left.
    pub(super) fn of(own: &[f32], left: &[f32]) -> Lowered {
        Lowered(own.iter().zip(left).enumerate().filter(|(_, (own, left))| own != left).map(|(at, (&own, &left))| (at as u32, own, left)).collect())
    }

    /// The cells no cut has lowered since, by the heights `z` as they are
    /// now, each with its own height.
    pub(super) fn still(&self, z: &[f32]) -> Vec<(u32, f32)> {
        self.0.iter().filter(|&&(at, _, left)| z[at as usize] == left).map(|&(at, own, _)| (at, own)).collect()
    }
}

/// The heights `z` of a view with the cells of `own` at their own heights.
pub(super) fn heights<'a>(z: &'a [f32], own: &[(u32, f32)]) -> Cow<'a, [f32]> {
    if own.is_empty() {
        return Cow::Borrowed(z);
    }
    let mut z = z.to_vec();
    for &(at, height) in own {
        z[at as usize] = height;
    }
    Cow::Owned(z)
}
