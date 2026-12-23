//! Where a cut from a face has broken into a cut from an edge beside what is
//! left between the two ([`super::web`]): the place is said on the part as any
//! place is, by its least, with the fact that it stands beside an opening
//! ([`super::WebPlace::broken_into_beside`]), and no step is told it stops
//! short of it ([`super::end`]).
//!
//! - **A break** is a column where the face's cut ends in the gap the edge's
//!   cut left of it, or past it: the material that stood between them there
//!   is gone.
//! - **Nothing that stands is left out.** Beside a break into a round hole
//!   stands the hole's own wall, falling away from it, and that is said too. A
//!   rule that told such a wall from a web, cell by cell, was tried three
//!   times, and each time it hid a web that stands: over the narrower section
//!   of a stepped hole, past the cone a drill leaves, and over the level end of
//!   a roof that slopes first. The cells do not say which it is, and material
//!   that stands and is not said is the greater harm.
//! - **The step is not told**, since its cut has met the edge's: how far it
//!   stops short, and a depth that meets, would be of what stands beside, and
//!   that is said on the part.
//! - **A column open to the face by the edge's cut alone** is no break: there
//!   was nothing there for the face's cut to break.

use super::stands::{EndAt, Stands, Stretch};
use super::web::around;
use crate::sim::THROUGH;
use crate::turn::Face;

/// What stands between a face's cut and an edge's in a column.
#[derive(Clone, Copy)]
struct Web {
    edge: Face,
    /// Whether the face is the one up, the stretch standing over the edge's
    /// cut; else the one underneath.
    up: bool,
    /// How deep the edge's cut begins from that face ([`Web::deep`]).
    end: f32,
    /// How thick the material is as it lies.
    thick: f32,
}

impl Web {
    fn of(s: &Stretch, thick: f32) -> Option<Web> {
        match (s.over, s.beneath) {
            (EndAt::Exact, EndAt::Cell(edge)) => Some(Web { edge, up: true, end: -s.bottom, thick }),
            (EndAt::Cell(edge), EndAt::Exact) => Some(Web { edge, up: false, end: s.top, thick }),
            _ => None,
        }
    }

    /// A height as how far it lies the way the face's cut goes in.
    fn deep(&self, height: f32) -> f32 {
        if self.up { -height } else { height }
    }

    /// Whether the face's cut has broken into the edge's in the column of
    /// cell `b`, beside the web's: into the first gap of that edge, from the
    /// face, that goes on past where the web ends, so the one next to the web
    /// where another lies past it.
    fn broken_at(&self, stands: &Stands, b: usize) -> bool {
        let near = stands
            .gaps(b)
            .filter_map(|(from, to, [above, below])| {
                let (taker, near, far) = if self.up { (above, from, to) } else { (below, to, from) };
                (taker == Some(self.edge) && self.deep(far) > self.end).then_some(self.deep(near))
            })
            .reduce(f32::min);
        let (z, under) = stands.faces(b);
        let face = self.deep(if self.up { z } else { under });
        // The arch of a round bar begins below the crown. Where it begins no
        // higher than the edge's cut, no material stood over that for the
        // face's cut to break, whatever the turn lowered the column to.
        let (top, bottom) = stands.fresh(b, self.thick);
        let arch = self.deep(if self.up { top } else { bottom });
        near.is_some_and(|near| face >= near - THROUGH as f32 && (!stands.round() || arch < near - THROUGH as f32))
    }
}

/// Whether the face's cut has broken into the edge's in a column beside that
/// of cell `c`, where `left` is what is left between the two, of a material
/// `thick` as it lies.
pub(super) fn beside(stands: &Stands, c: usize, left: &Stretch, thick: f32) -> bool {
    Web::of(left, thick).is_some_and(|web| around(c, stands.nx, stands.ny).any(|b| web.broken_at(stands, b)))
}
