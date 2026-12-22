//! Where a cut from a face has broken into a cut from an edge: what stands
//! beside the break is the wall of the edge's cut falling away from it, not a
//! web between the two, and is not left between ([`super::web`]).
//!
//! - **A break** is a column where the face's cut ends in the gap the edge's
//!   cut left of it, or past it: the material that stood between them there
//!   is gone.
//! - **Beside it** is a cell next to one, over the same edge's cut, whose own
//!   floor broke in there: it would meet the edge's cut in that column too, or
//!   it goes on into the floor there, level or no steeper than [`FALLS`]. So a
//!   hole from above right through a hole from an edge does not hide the web
//!   that a pocket round it leaves over that hole.
//! - **And what goes on from it** over the same edge's cut, its floor no
//!   steeper than that from a cell to the next. A pocket of another depth
//!   beside the one that broke in is still said.
//! - **A column open to the face by the edge's cut alone** is no break: there
//!   was nothing there for the face's cut to break.

use super::stands::{EndAt, Stands, Stretch};
use super::web::{around, left_at};
use crate::sim::THROUGH;
use crate::turn::Face;

/// A floor goes on from a cell to the next where it rises by no more than
/// this many cells: a flat one, a ball end's near its tip and a V-bit's of
/// 60 degrees, corner to corner too.
const FALLS: f32 = 3.0;

/// Heights within this of one another, mm, are the same.
const SAME: f32 = 1e-4;

/// The end of a stretch a face cut, where the other is an edge's.
#[derive(Clone, Copy, PartialEq)]
struct Wall {
    edge: Face,
    /// Whether the face is the one up, the stretch standing over the edge's
    /// cut; else the one underneath.
    up: bool,
}

fn wall(s: &Stretch) -> Option<Wall> {
    match (s.over, s.beneath) {
        (EndAt::Exact, EndAt::Cell(edge)) => Some(Wall { edge, up: true }),
        (EndAt::Cell(edge), EndAt::Exact) => Some(Wall { edge, up: false }),
        _ => None,
    }
}

/// The height the face's cut of `wall` left of `s`.
fn floor(s: &Stretch, wall: Wall) -> f32 {
    if wall.up { s.top } else { s.bottom }
}

/// Whether the face's cut has broken into the edge's in the column of cell
/// `b`, beside a cell with `s` left, with the floor it left of `s`.
fn breaks(stands: &Stands, b: usize, s: &Stretch, wall: Wall) -> bool {
    let cell = stands.cell as f32;
    let (z, under) = stands.faces(b);
    let own = floor(s, wall);
    stands.gaps(b).any(|(from, to, [above, below])| {
        if wall.up {
            let same = above == Some(wall.edge) && to < s.bottom && from > s.bottom - cell;
            same && z - from <= THROUGH as f32 && ((own - z).abs() <= FALLS * cell || own <= from + SAME)
        } else {
            let same = below == Some(wall.edge) && from > s.top && to < s.top + cell;
            same && to - under <= THROUGH as f32 && ((own - under).abs() <= FALLS * cell || own >= to - SAME)
        }
    })
}

/// Takes from `counts`, the cells of the stock with material left between two
/// sides, those beside a break. On a material `t` thick as it lies.
pub(super) fn strike(stands: &Stands, t: f32, counts: &mut [bool]) {
    let (nx, ny) = (stands.nx, stands.ny);
    let at = |c: usize| left_at(stands, c, t).and_then(|s| Some((s, wall(&s)?)));
    let mut stack = Vec::new();
    for c in (0..counts.len()).filter(|&c| counts[c] && stands.taken(c)) {
        let Some((s, wall)) = at(c) else { continue };
        if around(c, nx, ny).any(|b| breaks(stands, b, &s, wall)) {
            stack.push((c, s, wall));
        }
    }
    for (c, ..) in &stack {
        counts[*c] = false;
    }
    let falls = FALLS * stands.cell as f32;
    while let Some((c, s, wall)) = stack.pop() {
        for n in around(c, nx, ny) {
            if !counts[n] {
                continue;
            }
            let Some((next, of)) = at(n) else { continue };
            if of == wall && (floor(&next, wall) - floor(&s, wall)).abs() <= falls {
                counts[n] = false;
                stack.push((n, next, wall));
            }
        }
    }
}
