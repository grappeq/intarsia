//! Where a part may be with the bar on the 4th axis at a slant, as far as it
//! is known without its triangles: a room it surely does not reach out of,
//! made up of pieces ([`Piece`]).
//!
//! - **With its outline of that angle in the drawing**, live and where the
//!   part now is ([`super::kept_place`]): in no place but under the outline;
//!   over an area the outline keeps no higher than the area's floor, since
//!   nothing of the part is above it there and a pocket clears down to it; and
//!   everywhere else as high as the part's box and its outline let it reach
//!   ([`super::hangs_out::section`]). A way through the part counts as the
//!   part: the outline is its outer edge alone.
//! - **With none**, in the box round it as it is placed, turned with the bar.

use super::at_slant::{outline_of, PAST};
use super::hangs_out::{kept, section, LET_OUT};
use super::seen_from::SeenFrom;
use super::shapes::face_of;
use super::stood::on_page;
use super::Slant;
use crate::geom::boolean::difference;
use crate::geom::offset::offset;
use crate::geom::{Point, Region};
use crate::project::{Design, DesignRegion, FeatureKind, PlacedModel};

/// Less than this left of an outline beside its areas is none, mm²: what the
/// thinning of their rings leaves between them.
const SPECK: f64 = 1e-3;

/// How the bar lies: the slant, how large it is as it first lay, and how large
/// it is seen.
#[derive(Debug, Clone, Copy)]
pub(super) struct Page {
    pub slant: Slant,
    pub first: [f64; 3],
    pub seen: [f64; 3],
}

impl Page {
    /// A point of the bar's section as it first lay, from its front and its
    /// bottom, on the page: across it and how high.
    pub(super) fn of(&self, [y, z]: Point) -> Point {
        let [_, y, z] = on_page(self.slant.rotation(), self.first, self.seen)([0.0, y, z]);
        [y, z]
    }
}

/// A piece of the room: what of the part is over `plan` on the page is inside
/// `section`, a convex ring of the bar's section as it first lay.
#[derive(Debug, Clone)]
pub(super) struct Piece {
    pub plan: Vec<Region>,
    pub section: Vec<Point>,
}

/// The outlines of the part at the angle; None where there is none, or one of
/// them is lost or is not where the part now is.
pub(super) fn outlines<'a>(design: &'a Design, placed: &PlacedModel, page: Page) -> Option<Vec<&'a DesignRegion>> {
    let angle = SeenFrom::Angle(page.slant.angle());
    let its: Vec<&DesignRegion> = design
        .regions
        .iter()
        .filter(|r| r.feature.as_ref().is_some_and(|f| f.model == placed.id && f.kind == FeatureKind::Outline && face_of(&f.key) == angle))
        .collect();
    let there = |r: &&DesignRegion| {
        r.feature.as_ref().is_some_and(|f| !f.lost && super::kept_place::is_there(&r.outer, f, placed, page.slant, page.first, page.seen))
    };
    (!its.is_empty() && its.iter().all(there)).then_some(its)
}

/// Whether every piece of the room of the part is as `is` says. The pieces
/// over the areas are asked first: where one is not, the rest of the outline
/// is not worked out.
pub(super) fn all(design: &Design, placed: &PlacedModel, page: Page, is: &mut dyn FnMut(Piece) -> bool) -> bool {
    let its = outlines(design, placed, page);
    let across = its.as_ref().and_then(|_| outline_of(&design.regions, placed.id, page.slant.angle()));
    let whole = section(placed, page.slant, page.first, page.seen, across.map(|(low, high, floor)| ([low[1], high[1]], floor)));
    let Some(its) = its else {
        let [x0, _, x1, _] = placed.bounds();
        let (y0, y1) = stretch(whole.iter().map(|p| page.of(*p)[0]));
        let plan = vec![Region::new(vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]])];
        return is(Piece { plan, section: whole });
    };
    // What of the section is seen where the plan is.
    let over = |plan: Vec<Region>, ring: &[Point]| {
        let (from, to) = stretch(plan.iter().flat_map(|r| &r.outer).map(|p| p[1]));
        let ring = kept(ring, &|p| page.of(p)[0] - from + PAST);
        let section = kept(&ring, &|p| to - page.of(p)[0] + PAST);
        // Only numbers that are off can leave none of it.
        Piece { plan, section: if section.is_empty() { whole.clone() } else { section } }
    };
    let areas = || its.iter().filter_map(|r| r.feature.as_ref()).flat_map(|f| &f.areas);
    for area in areas() {
        let under = kept(&whole, &|p| area.floor + PAST - page.of(p)[1]);
        if !is(over(vec![area.region()], &under)) {
            return false;
        }
    }
    // Grown over what the thinning of their rings leaves between them.
    let areas = offset(&areas().map(|a| a.region()).collect::<Vec<_>>(), LET_OUT);
    its.iter()
        .flat_map(|r| difference(&Region::new(r.outer.clone()), &areas))
        .filter(|left| left.area() > SPECK)
        .all(|left| is(over(vec![left], &whole)))
}

/// The least and the most of some numbers.
pub(super) fn stretch(of: impl Iterator<Item = f64>) -> (f64, f64) {
    of.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), v| (low.min(v), high.max(v)))
}
