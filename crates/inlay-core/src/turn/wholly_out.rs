//! A part that stands wholly outside a bar turned to a slant: no step is cut
//! on its shapes ([`super::at_slant`]).
//!
//! What is known of where it is, its box and its outline of the angle with the
//! areas that keeps ([`super::room`]), holds the part whatever it is shaped
//! like. Where none of that is in the bar, nothing of the part is. A part that
//! may only reach out is built with a word of it ([`super::hangs_out`]).
//!
//! A rectangular bar is asked by its four sides as it first lay, and a round
//! one by its circle, so that a part in the corner between a round bar and the
//! box round it is outside too. Along the bar it is not asked: a shape past
//! the bar's end is off the page, and is not cut as any off the stock.

use super::hangs_out::{kept, LET_OUT};
use super::room::{all, Page};
use crate::axis::BarShape;
use crate::geom::{point_segment_distance, Point, Region};
use crate::project::{Design, PlacedModel};

/// Whether nothing of the part placed as `placed` says is in the bar, of the
/// section `shape`, for certain. One that is in it by a hundredth at most is
/// taken as outside, that being what its numbers are let out by.
pub(super) fn is(design: &Design, placed: &PlacedModel, page: Page, shape: BarShape) -> bool {
    all(design, placed, page, &mut |piece| outside(&piece.section, page.first, shape))
}

/// Whether a convex ring of the section is outside a bar `first` large as it
/// first lay.
fn outside(ring: &[Point], [_, deep, thick]: [f64; 3], shape: BarShape) -> bool {
    match shape {
        BarShape::Rectangular => {
            let ring = kept(ring, &|p| p[0] - LET_OUT);
            let ring = kept(&ring, &|p| deep - LET_OUT - p[0]);
            let ring = kept(&ring, &|p| p[1] - LET_OUT);
            kept(&ring, &|p| thick - LET_OUT - p[1]).is_empty()
        }
        BarShape::Round => {
            let middle = [deep / 2.0, thick / 2.0];
            let near = (0..ring.len()).map(|k| point_segment_distance(middle, ring[k], ring[(k + 1) % ring.len()])).fold(f64::INFINITY, f64::min);
            !Region::new(ring.to_vec()).contains(middle) && near > thick / 2.0 - LET_OUT
        }
    }
}
