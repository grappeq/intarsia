//! Round offsets of regions, and the opening/closing built from them.
//!
//! Opening by a tool radius gives the shape a round tool can cut from inside
//! (inside corners rounded); closing gives the shape it can cut from outside.

use i_overlay::mesh::float::outline::offset::OutlineOffset;
use i_overlay::mesh::float::stroke::offset::StrokeOffset;
use i_overlay::mesh::float::style::{LineCap, LineJoin, OutlineStyle, StrokeStyle};

use super::boolean::union;
use super::{length, ring_area, Point, Region, Ring};

/// Largest allowed gap between a true arc and the polyline that replaces it, in mm.
pub const ARC_TOLERANCE: f64 = 0.005;

/// A region smaller than this is rounding, not material. mm².
const SCRAP_AREA: f64 = 1e-6;

/// Offsets `regions` by `delta` mm with round joins: positive grows, negative
/// shrinks. Regions that vanish are dropped; regions that split or merge come
/// back as the resulting separate regions.
pub fn offset(regions: &[Region], delta: f64) -> Vec<Region> {
    if delta == 0.0 {
        return regions.to_vec();
    }
    let radius = delta.abs();
    // Growing, regions that overlap grow into one. Shrinking, they must be made
    // one shape first, or each shrinks, and is judged below, by itself.
    let merged = if delta < 0.0 {
        merge_touching(regions)
    } else {
        None
    };
    let regions = merged.as_deref().unwrap_or(regions);
    // A region narrower than twice the distance cannot survive shrinking.
    // Leaving it to the offset proper is correct but very slow: its outline
    // turns inside out and every side crosses every other.
    let survives = |region: &&Region| {
        if delta > 0.0 {
            return true;
        }
        let (low, high) = bounds(region);
        (high[0] - low[0]).min(high[1] - low[1]) > 2.0 * radius
    };
    let shapes: Vec<Vec<Ring>> = regions.iter().filter(survives).map(oriented).collect();
    if shapes.is_empty() {
        return Vec::new();
    }
    // The join parameter is segment length / radius; pick it from the chord error.
    let step = 2.0 * (1.0 - (ARC_TOLERANCE / radius).min(1.0)).acos();
    let style = OutlineStyle::new(delta).line_join(LineJoin::Round(step.max(0.01)));
    shapes
        .outline(&style)
        .into_iter()
        .filter(|shape| !shape.is_empty())
        .map(|mut shape| {
            let outer = without_spikes(shape.remove(0));
            // A hole closed by growing may leave a ring of no area behind,
            // two points or a line out and back: no hole, and a tool sent
            // round it would go into the shape.
            let holes = shape
                .into_iter()
                .map(without_spikes)
                .filter(|hole| hole.len() >= 3 && ring_area(hole).abs() > SCRAP_AREA)
                .collect();
            Region::with_holes(outer, holes)
        })
        // Rounding leaves the odd sliver of a few points and no area behind,
        // most often on outlines made of very many short pieces.
        .filter(|region| region.outer.len() >= 3 && region.area() > SCRAP_AREA)
        .collect()
}

/// Each region offset by `delta` mm on its own, as [`offset`] does one: the
/// pieces each gives, in the order given. Two regions that grow into each
/// other, or that touch, are not made one. Growing, the outline goes out and
/// the holes close in, and a hole that closes is gone; shrinking, the outline
/// comes in and the holes open out, a region that splits gives a piece for
/// each part, and one of which nothing is left gives none.
///
/// A distance past [`MOST_OFFSET`], or a number that is none, is refused in
/// words: the offset proper cannot hold such coordinates and would panic.
pub fn offset_each(regions: &[Region], delta: f64) -> Result<Vec<Vec<Region>>, String> {
    if !(delta.abs() <= MOST_OFFSET) {
        return Err(format!("An offset of {delta} mm is past the most there is, {MOST_OFFSET} mm."));
    }
    let far = regions
        .iter()
        .flat_map(Region::rings)
        .flatten()
        .any(|p| !(p[0].abs() <= MOST_COORDINATE && p[1].abs() <= MOST_COORDINATE));
    if far {
        return Err(format!("A shape to offset lies past {MOST_COORDINATE} mm from the origin, or has a point that is no number."));
    }
    Ok(regions
        .iter()
        .map(|region| offset(std::slice::from_ref(region), delta))
        .collect())
}

/// The largest distance [`offset_each`] takes, either way, mm: far more than
/// a stock is wide, and far less than the offset proper fails at.
pub const MOST_OFFSET: f64 = 100_000.0;

/// How far from the origin a point of a shape to offset may lie, mm.
const MOST_COORDINATE: f64 = 1_000_000.0;

/// How wide a reversal of a ring may be and still be a spike of no width:
/// at the shorter of its two legs, the one lies within this of the other,
/// far below the file's thousandth. mm.
const SPIKE: f64 = 1e-4;

/// How long both legs of a reversal must be for it to be taken out, mm. A
/// shorter one moves the tool less than the file's own arcs may
/// ([`crate::toolpath::ARC_FIT_TOLERANCE`]), and is left as it is, so that
/// no ring is changed for what cannot matter.
const SPIKE_LEG: f64 = 0.01;

/// Points of a ring nearer each other than this are one point, as rounding
/// to single precision leaves them in pairs, mm.
const SAME_POINT: f64 = 1e-6;

/// A ring without the spikes of no width that an offset leaves at a corner
/// of its outline that is all but straight: there a grown or shrunk outline
/// may run out to a point and come straight back the way it went, along a
/// leg as long as the offset. A tool that follows the ring would go out
/// along the spike and bite into the shape. The tip of a spike may be two
/// points a hair apart.
///
/// Only a true reversal is taken out: the ring comes to the tip and goes
/// back along the line it came by, the two legs no further apart than
/// [`SPIKE`] where the shorter ends, and both legs at least [`SPIKE_LEG`]
/// long. A point the ring goes on through, or turns at by any angle that
/// leaves room between its legs, stays, and so does every other ring.
pub(crate) fn without_spikes(mut ring: Ring) -> Ring {
    let far = |p: Point, q: Point| length(p[0] - q[0], p[1] - q[1]) > SAME_POINT;
    loop {
        let n = ring.len();
        if n < 3 {
            return ring;
        }
        let spike = (0..n).find_map(|i| {
            let (a, v) = (ring[(i + n - 1) % n], ring[i]);
            // From the first point of the tip, and on past those a hair
            // after it.
            if !far(a, v) {
                return None;
            }
            let mut tip = 1;
            while tip < n && !far(ring[(i + tip) % n], v) {
                tip += 1;
            }
            if tip + 2 > n {
                return None;
            }
            let b = ring[(i + tip) % n];
            let (to_a, to_b) = ([a[0] - v[0], a[1] - v[1]], [b[0] - v[0], b[1] - v[1]]);
            let (la, lb) = (length(to_a[0], to_a[1]), length(to_b[0], to_b[1]));
            if la < SPIKE_LEG || lb < SPIKE_LEG {
                return None;
            }
            // Both legs on one side of the tip, at no width apart.
            let same_way = to_a[0] * to_b[0] + to_a[1] * to_b[1] > 0.0;
            let sine = (to_a[0] * to_b[1] - to_a[1] * to_b[0]).abs() / (la * lb);
            (same_way && la.min(lb) * sine < SPIKE).then_some((i, tip))
        });
        match spike {
            Some((i, tip)) => {
                let gone: Vec<usize> = (0..tip).map(|k| (i + k) % n).collect();
                ring = ring
                    .iter()
                    .enumerate()
                    .filter(|(k, _)| !gone.contains(k))
                    .map(|(_, p)| *p)
                    .collect();
            }
            None => return ring,
        }
    }
}

/// Shrinks then grows by `radius`: removes everything a round tool of that
/// radius cannot reach from inside, rounding convex-to-the-tool corners.
pub fn open(regions: &[Region], radius: f64) -> Vec<Region> {
    offset(&offset(regions, -radius), radius)
}

/// Grows then shrinks by `radius`: fills everything a round tool of that
/// radius cannot reach from outside.
pub fn close(regions: &[Region], radius: f64) -> Vec<Region> {
    offset(&offset(regions, radius), -radius)
}

/// What a round tool of `radius` covers with its centre taken along
/// `paths`: open lines, or rings with `closed`. Where a path crosses itself
/// or another, what they close round is left out.
pub fn stroke(paths: &[Vec<Point>], closed: bool, radius: f64) -> Vec<Region> {
    if paths.is_empty() || radius <= 0.0 {
        return Vec::new();
    }
    let step = (2.0 * (1.0 - (ARC_TOLERANCE / radius).min(1.0)).acos()).max(0.01);
    let style = StrokeStyle::new(2.0 * radius)
        .line_join(LineJoin::Round(step))
        .start_cap(LineCap::Round(step))
        .end_cap(LineCap::Round(step));
    paths
        .to_vec()
        .stroke(style, closed)
        .into_iter()
        .filter(|shape| !shape.is_empty())
        .map(|mut shape| {
            let outer = shape.remove(0);
            Region::with_holes(outer, shape)
        })
        .filter(|region| region.area() > SCRAP_AREA)
        .collect()
}

pub fn total_area(regions: &[Region]) -> f64 {
    regions.iter().map(Region::area).sum()
}

/// Lowest and highest corner of a region's outer ring.
fn bounds(region: &Region) -> ([f64; 2], [f64; 2]) {
    let (mut low, mut high) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for p in &region.outer {
        for k in 0..2 {
            low[k] = low[k].min(p[k]);
            high[k] = high[k].max(p[k]);
        }
    }
    (low, high)
}

/// `regions` with those that touch or overlap merged into the shapes they make,
/// or `None` when none do. Regions that touch no other keep their place.
fn merge_touching(regions: &[Region]) -> Option<Vec<Region>> {
    // Boxes this close may hold outlines that meet, give or take rounding. mm.
    const NEAR: f64 = 1e-6;
    let boxes: Vec<_> = regions.iter().map(bounds).collect();
    let mut group: Vec<usize> = (0..regions.len()).collect();
    fn root(group: &mut [usize], mut i: usize) -> usize {
        while group[i] != i {
            group[i] = group[group[i]];
            i = group[i];
        }
        i
    }
    // Sweep along x: a box is checked only against those that start before it ends.
    let mut by_x: Vec<usize> = (0..regions.len()).collect();
    by_x.sort_by(|&a, &b| boxes[a].0[0].total_cmp(&boxes[b].0[0]));
    for (n, &i) in by_x.iter().enumerate() {
        let (low, high) = boxes[i];
        for &j in &by_x[n + 1..] {
            let (other_low, other_high) = boxes[j];
            if other_low[0] > high[0] + NEAR {
                break;
            }
            if other_low[1] <= high[1] + NEAR && low[1] <= other_high[1] + NEAR {
                let (a, b) = (root(&mut group, i), root(&mut group, j));
                group[a.max(b)] = a.min(b);
            }
        }
    }
    let roots: Vec<usize> = (0..regions.len()).map(|i| root(&mut group, i)).collect();
    let mut size = vec![0usize; regions.len()];
    for &r in &roots {
        size[r] += 1;
    }
    if size.iter().all(|&n| n < 2) {
        return None;
    }
    let mut members: Vec<Vec<Region>> = vec![Vec::new(); regions.len()];
    for (i, region) in regions.iter().enumerate() {
        if size[roots[i]] > 1 {
            members[roots[i]].push(region.clone());
        }
    }
    // A group whose boxes meet becomes the shapes it makes, if any of it merged
    // (two regions that meet make one); they take the place of its first region.
    let mut merged: Vec<Option<Vec<Region>>> = vec![None; regions.len()];
    for (r, members) in members.iter().enumerate() {
        if members.len() > 1 {
            let shapes = union(members);
            if shapes.len() < members.len() {
                merged[r] = Some(shapes);
            }
        }
    }
    if merged.iter().all(Option::is_none) {
        return None;
    }
    let mut out = Vec::with_capacity(regions.len());
    for (i, region) in regions.iter().enumerate() {
        match &merged[roots[i]] {
            None => out.push(region.clone()),
            Some(shapes) if roots[i] == i => out.extend(shapes.iter().cloned()),
            Some(_) => {}
        }
    }
    Some(out)
}

/// Outer ring counter-clockwise, holes clockwise, as the offset library requires.
fn oriented(region: &Region) -> Vec<Ring> {
    let mut rings = Vec::with_capacity(1 + region.holes.len());
    rings.push(with_orientation(&region.outer, true));
    rings.extend(region.holes.iter().map(|h| with_orientation(h, false)));
    rings
}

fn with_orientation(ring: &Ring, counter_clockwise: bool) -> Ring {
    let mut ring = ring.clone();
    if (ring_area(&ring) > 0.0) != counter_clockwise {
        ring.reverse();
    }
    ring
}

#[cfg(test)]
mod tests {
    use super::super::fixtures::*;
    use super::*;
    use std::f64::consts::PI;

    /// A rectangle turned 37 degrees, as a part turned off the square
    /// gives, with a vertex on its first side 4 mm from the corner: grown,
    /// it keeps no point nearer the rectangle than it is grown by. If this
    /// fails, the grown outline runs out to the vertex and back, and a
    /// contour along it bites into the shape by the tool's radius.
    #[test]
    fn a_grown_outline_has_no_spike_back_to_a_vertex_on_a_side() {
        let (c, s) = (37f64.to_radians().cos(), 37f64.to_radians().sin());
        let at = |x: f64, y: f64| [60.0 + x * c - y * s, 50.0 + x * s + y * c];
        let corners = [at(-25.0, -15.0), at(25.0, -15.0), at(25.0, 15.0), at(-25.0, 15.0)];
        let (a, b) = (corners[0], corners[1]);
        let t = 4.0 / (b[0] - a[0]).hypot(b[1] - a[1]);
        let mut ring = corners.to_vec();
        ring.insert(1, [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
        let shape = Region::new(ring);
        for by in [1.5875, 1.6875, 3.0] {
            let grown = offset(std::slice::from_ref(&shape), by);
            let nearest = grown[0]
                .outer
                .iter()
                .map(|q| shape.distance_to_boundary(*q))
                .fold(f64::INFINITY, f64::min);
            assert!(nearest > by - 0.01, "{by}: {nearest}");
        }
    }

    /// A spike of no width goes; a point a hair from the last, and a sharp
    /// corner that is no spike, stay.
    #[test]
    fn a_spike_of_no_width_is_taken_out_and_nothing_else() {
        let spiked = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 3.0], [10.00001, 0.0], [10.0, 10.0], [0.0, 10.0]];
        assert_eq!(
            without_spikes(spiked),
            vec![[0.0, 0.0], [10.0, 0.0], [10.00001, 0.0], [10.0, 10.0], [0.0, 10.0]]
        );
        let hair = vec![[0.0, 0.0], [10.0, 0.0], [9.999999, 0.0000001], [10.0, 10.0]];
        assert_eq!(without_spikes(hair.clone()), hair);
        let sharp = vec![[0.0, 0.0], [10.0, 0.0], [0.0, 0.5]];
        assert_eq!(without_spikes(sharp.clone()), sharp);
        // A spike whose tip is two points a hair apart goes whole.
        let doubled = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 3.0], [10.0000001, 3.0], [10.00001, 0.0], [10.0, 10.0]];
        assert_eq!(
            without_spikes(doubled),
            vec![[0.0, 0.0], [10.0, 0.0], [10.00001, 0.0], [10.0, 10.0]]
        );
        // A reversal shorter than the file's arcs could matter stays: no
        // ring is changed for it.
        let short = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 0.005], [10.0, 0.0000001], [10.0, 10.0]];
        assert_eq!(without_spikes(short.clone()), short);
        // A turn of any width at the tip is no spike.
        let narrow = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 3.0], [10.001, 0.0], [10.0, 10.0]];
        assert_eq!(without_spikes(narrow.clone()), narrow);
    }

    /// A hole that growing closes leaves no ring of no area behind. If this
    /// fails, a contour runs round a hole that is not there, inside the
    /// shape.
    #[test]
    fn a_hole_closed_by_growing_leaves_nothing_behind() {
        let shape = Region::with_holes(rect(0.0, 0.0, 40.0, 30.0), vec![rect_cw(10.0, 10.0, 13.0, 20.0)]);
        for by in [1.4, 1.5, 1.5875, 2.0] {
            let grown = offset(std::slice::from_ref(&shape), by);
            assert_eq!(grown.len(), 1);
            assert!(
                grown[0].holes.iter().all(|h| h.len() >= 3 && ring_area(h).abs() > SCRAP_AREA),
                "{by}: {:?}",
                grown[0].holes
            );
        }
    }

    /// Arcs are replaced by inscribed polylines, so areas come out slightly small.
    fn assert_area(regions: &[Region], expected: f64) {
        let area = total_area(regions);
        assert!(
            (area - expected).abs() < 0.05,
            "area {area}, expected {expected}"
        );
    }

    #[test]
    fn closing_a_many_sided_outline_leaves_no_slivers() {
        // A circle of 1200 short sides, as a flattened spline gives.
        let ring: Ring = (0..1200)
            .map(|i| {
                let a = i as f64 / 1200.0 * std::f64::consts::TAU;
                [20.0 + 15.0 * a.cos(), 20.0 + 15.0 * a.sin()]
            })
            .collect();
        let shrunk = offset(&[Region::new(ring)], -0.05);
        let closed = close(&shrunk, 1.5875);
        assert_eq!(closed.len(), 1);
        assert!(closed[0].area() > 700.0);
    }

    #[test]
    fn inset_square_stays_square() {
        let out = offset(&[Region::new(rect(0.0, 0.0, 10.0, 10.0))], -2.0);
        assert_eq!(out.len(), 1);
        assert_area(&out, 36.0);
    }

    #[test]
    fn outset_square_gets_round_corners() {
        let out = offset(&[Region::new(rect(0.0, 0.0, 10.0, 10.0))], 2.0);
        assert_area(&out, 100.0 + 4.0 * 10.0 * 2.0 + PI * 4.0);
    }

    #[test]
    fn inset_past_half_width_removes_the_region() {
        let out = offset(&[Region::new(rect(0.0, 0.0, 10.0, 10.0))], -6.0);
        assert_area(&out, 0.0);
    }

    #[test]
    fn ring_orientation_does_not_matter() {
        let clockwise = Region::new(rect_cw(0.0, 0.0, 10.0, 10.0));
        assert_area(&offset(&[clockwise], -2.0), 36.0);
    }

    #[test]
    fn inset_frame_shrinks_outer_and_grows_hole() {
        let frame = Region::with_holes(
            rect(0.0, 0.0, 30.0, 30.0),
            vec![rect_cw(10.0, 10.0, 20.0, 20.0)],
        );
        let out = offset(&[frame], -1.0);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].holes.len(), 1);
        // The hole grows with round corners: 12x12 minus the four corner cut-offs.
        assert_area(&out, 28.0 * 28.0 - (144.0 - (4.0 - PI)));
    }

    #[test]
    fn opening_rounds_the_corners_a_tool_cannot_reach() {
        let r = 2.0;
        let out = open(&[Region::new(rect(0.0, 0.0, 10.0, 10.0))], r);
        assert_area(&out, 100.0 - (4.0 - PI) * r * r);
    }

    #[test]
    fn opening_removes_a_neck_narrower_than_the_tool() {
        // Two 10 mm squares joined by a 2 mm wide neck.
        let dumbbell = Region::new(vec![
            [0.0, 0.0],
            [10.0, 0.0],
            [10.0, 4.0],
            [14.0, 4.0],
            [14.0, 0.0],
            [24.0, 0.0],
            [24.0, 10.0],
            [14.0, 10.0],
            [14.0, 6.0],
            [10.0, 6.0],
            [10.0, 10.0],
            [0.0, 10.0],
        ]);
        let out = open(&[dumbbell], 1.5);
        assert_eq!(
            out.len(),
            2,
            "the neck should vanish and leave two separate squares"
        );
    }

    #[test]
    fn closing_fills_the_inside_corner_of_an_l() {
        let r = 2.0;
        let l = Region::new(l_shape());
        let before = l.area();
        let out = close(&[l], r);
        assert_area(&out, before + (1.0 - PI / 4.0) * r * r);
    }

    #[test]
    fn a_stroke_leaves_out_what_a_path_closes_round() {
        // Round a 20 x 20 square and on across its first side.
        let crossing = vec![
            [0.0, 0.0],
            [20.0, 0.0],
            [20.0, 20.0],
            [5.0, 20.0],
            [5.0, -10.0],
        ];
        let band = stroke(&[crossing.clone()], false, 1.0);
        assert_eq!(band.len(), 1);
        assert_eq!(band[0].holes.len(), 1);
        assert!(!band[0].contains([12.0, 10.0]) && band[0].contains([12.0, 0.5]));
        // Left open it closes round nothing; as a ring it does.
        let open_path = &crossing[..4];
        assert!(stroke(&[open_path.to_vec()], false, 1.0)
            .iter()
            .all(|r| r.holes.is_empty()));
        assert_eq!(
            stroke(&[rect(0.0, 0.0, 20.0, 20.0)], true, 1.0)[0]
                .holes
                .len(),
            1
        );
        // As wide as the tool, round at the ends.
        assert_area(
            &stroke(&[vec![[0.0, 0.0], [10.0, 0.0]]], false, 1.0),
            20.0 + PI,
        );
    }

    #[test]
    fn a_shape_opened_then_closed_can_be_cut_from_both_sides() {
        // The "cuttable shape" for flat inlays: opening it again changes nothing.
        let r = 1.5;
        let cuttable = close(&open(&[Region::new(star(0.0, 0.0, 20.0, 8.0))], r), r);
        let reopened = open(&cuttable, r);
        // Each offset replaces arcs with polylines, so compare boundaries by
        // distance, with a few arc tolerances of slack for the four extra offsets.
        let limit = 4.0 * ARC_TOLERANCE;
        let moved =
            boundary_deviation(&cuttable, &reopened).max(boundary_deviation(&reopened, &cuttable));
        assert!(moved < limit, "re-opening moved the boundary by {moved} mm");
    }

    /// Largest distance from any vertex of `from` to the boundary of `to`.
    fn boundary_deviation(from: &[Region], to: &[Region]) -> f64 {
        from.iter()
            .flat_map(|region| region.rings())
            .flatten()
            .map(|p| {
                to.iter()
                    .map(|region| region.distance_to_boundary(*p))
                    .fold(f64::INFINITY, f64::min)
            })
            .fold(0.0, f64::max)
    }

    #[test]
    fn regions_sharing_an_edge_shrink_as_the_shape_they_make() {
        // Two 10 x 1 bars make a 10 x 2 bar: each alone is too thin to survive
        // an inset of 0.6, the bar they make leaves 8.8 x 0.8.
        let parts = [
            Region::new(rect(0.0, 0.0, 10.0, 1.0)),
            Region::new(rect(0.0, 1.0, 10.0, 2.0)),
        ];
        let out = offset(&parts, -0.6);
        assert_eq!(out.len(), 1);
        assert_area(&out, 8.8 * 0.8);
    }

    #[test]
    fn overlapping_regions_shrink_as_the_shape_they_make() {
        // Bars at y 0..1 and 0.5..1.5 make a 10 x 1.5 bar; inset 0.5 leaves 9 x 0.5.
        let parts = [
            Region::new(rect(0.0, 0.0, 10.0, 1.0)),
            Region::new(rect(0.0, 0.5, 10.0, 1.5)),
        ];
        assert_area(&offset(&parts, -0.5), 4.5);
        // A bar across a square, too thin to keep anything of its own where it
        // sticks out: the square they make shrinks as the square alone.
        let crossed = [
            Region::new(rect(0.0, 0.0, 10.0, 10.0)),
            Region::new(rect(-5.0, 4.5, 15.0, 5.5)),
        ];
        let out = offset(&crossed, -2.0);
        assert_eq!(out.len(), 1);
        assert_area(&out, 36.0);
    }

    #[test]
    fn a_group_that_merges_to_fewer_shapes_but_not_one_shrinks_as_those_shapes() {
        // A frame, an island in its hole and a thin bar across the frame's
        // edge and onto the island make one shape; a second island in the
        // hole, which the bar does not reach, stays a shape of its own. The
        // bar is too thin to survive the inset alone.
        let frame = Region::with_holes(
            rect(0.0, 0.0, 30.0, 30.0),
            vec![rect_cw(5.0, 5.0, 25.0, 25.0)],
        );
        let island = Region::new(rect(10.0, 10.0, 20.0, 20.0));
        let bar = Region::new(rect(3.0, 14.5, 12.0, 15.5));
        let other = Region::new(rect(21.0, 21.0, 24.0, 24.0));
        let all = [frame.clone(), island.clone(), bar.clone(), other.clone()];
        assert_eq!(union(&all).len(), 2);
        let delta = -0.6;
        let mut expected = offset(&union(&[frame, island, bar]), delta);
        expected.extend(offset(&[other], delta));
        let out = offset(&all, delta);
        assert_eq!(out.len(), expected.len());
        assert_area(&out, total_area(&expected));
    }

    #[test]
    fn regions_apart_shrink_as_they_do_alone() {
        // An island in a frame's hole, a thin bar and a circle beside it: none
        // touches another, so each shrinks, or goes, as it does alone.
        let regions = [
            Region::with_holes(
                rect(0.0, 0.0, 30.0, 30.0),
                vec![rect_cw(5.0, 5.0, 25.0, 25.0)],
            ),
            Region::new(star(15.0, 15.0, 8.0, 4.0)),
            Region::new(rect(32.0, 0.0, 33.0, 30.0)),
            Region::new(circle(29.0, 34.0, 3.0, 64)),
        ];
        for delta in [-0.4, -0.6, -1.0] {
            let areas = |out: Vec<Region>| {
                let mut areas: Vec<f64> = out.iter().map(Region::area).collect();
                areas.sort_by(f64::total_cmp);
                areas
            };
            let together = areas(offset(&regions, delta));
            let alone = areas(
                regions
                    .iter()
                    .flat_map(|r| offset(std::slice::from_ref(r), delta))
                    .collect(),
            );
            assert_eq!(together.len(), alone.len(), "inset {delta}");
            for (a, b) in together.iter().zip(&alone) {
                assert!((a - b).abs() < 1e-4, "inset {delta}: {a} against {b}");
            }
        }
    }

    /// Each region by itself: two that grow into each other stay two, and
    /// two that touch shrink each as it is, not as the shape they make.
    #[test]
    fn offset_each_keeps_regions_apart() {
        let apart = [
            Region::new(rect(0.0, 0.0, 10.0, 20.0)),
            Region::new(rect(11.0, 0.0, 25.0, 20.0)),
        ];
        let grown = offset_each(&apart, 2.0).unwrap();
        assert_eq!(grown.len(), 2);
        assert_eq!(grown[0].len(), 1);
        assert_eq!(grown[1].len(), 1);
        assert_area(&grown[0], 200.0 + 2.0 * 2.0 * 30.0 + PI * 4.0);
        let bars = [
            Region::new(rect(0.0, 0.0, 10.0, 1.0)),
            Region::new(rect(0.0, 1.0, 10.0, 2.0)),
        ];
        let shrunk = offset_each(&bars, -0.6).unwrap();
        assert!(shrunk.iter().all(Vec::is_empty), "{shrunk:?}");
    }

    /// Growing, the outline goes out and its hole closes in, a hole that
    /// closes is gone; shrinking, the outline comes in and its hole opens.
    #[test]
    fn offset_each_grows_and_shrinks_a_shape_with_a_hole() {
        let frame = Region::with_holes(rect(0.0, 0.0, 30.0, 30.0), vec![rect_cw(10.0, 10.0, 20.0, 20.0)]);
        let grown = offset_each(std::slice::from_ref(&frame), 1.0).unwrap();
        assert_eq!(grown[0].len(), 1);
        assert_eq!(grown[0][0].holes.len(), 1);
        assert_area(&grown[0], 30.0 * 30.0 + 4.0 * 30.0 + PI - 64.0);
        let closed = offset_each(std::slice::from_ref(&frame), 5.0).unwrap();
        assert_eq!(closed[0].len(), 1);
        assert!(closed[0][0].holes.is_empty());
        let shrunk = offset_each(std::slice::from_ref(&frame), -1.0).unwrap();
        assert_eq!(shrunk[0][0].holes.len(), 1);
        assert!(shrunk[0][0].area() < frame.area());
    }

    /// Shrinking, a shape that splits gives one piece for each part, and one
    /// of which nothing is left gives none.
    #[test]
    fn offset_each_splits_a_shape_and_drops_one_that_vanishes() {
        // Two 10 mm squares joined by a 2 mm wide neck.
        let dumbbell = Region::new(vec![
            [0.0, 0.0],
            [10.0, 0.0],
            [10.0, 4.0],
            [14.0, 4.0],
            [14.0, 0.0],
            [24.0, 0.0],
            [24.0, 10.0],
            [14.0, 10.0],
            [14.0, 6.0],
            [10.0, 6.0],
            [10.0, 10.0],
            [0.0, 10.0],
        ]);
        let small = Region::new(rect(40.0, 0.0, 42.0, 2.0));
        let out = offset_each(&[dumbbell, small], -1.5).unwrap();
        // Each square 7 by 7, and a little more where the neck left it.
        assert_eq!(out[0].len(), 2);
        assert!(out[0].iter().all(|piece| piece.area() > 49.0 && piece.area() < 50.0), "{:?}", out[0].iter().map(Region::area).collect::<Vec<_>>());
        assert!(out[1].is_empty());
    }

    /// A distance or a point past what the offset proper holds is refused
    /// in words, not left to panic; the most there is goes through.
    #[test]
    fn offset_each_refuses_numbers_past_what_it_holds() {
        let square = [Region::new(rect(0.0, 0.0, 10.0, 10.0))];
        for delta in [1e200, -1e200, f64::NAN, f64::INFINITY, MOST_OFFSET * 1.01] {
            assert!(offset_each(&square, delta).is_err(), "{delta}");
        }
        assert_eq!(offset_each(&square, MOST_OFFSET).unwrap()[0].len(), 1);
        assert!(offset_each(&square, -MOST_OFFSET).unwrap()[0].is_empty());
        let far = [Region::new(rect(0.0, 0.0, 1e200, 10.0))];
        assert!(offset_each(&far, 1.0).is_err());
    }

    #[test]
    fn regions_that_grow_into_each_other_merge() {
        let grown = offset(
            &[
                Region::new(rect(0.0, 0.0, 10.0, 20.0)),
                Region::new(rect(11.5, 0.0, 25.0, 20.0)),
            ],
            0.916,
        );
        assert_eq!(grown.len(), 1);
        // The merged outline stays 0.916 from both: nothing of it lies in the gap.
        for p in &grown[0].outer {
            assert!(
                !(p[0] > 10.1 && p[0] < 11.4 && p[1] > 0.5 && p[1] < 19.5),
                "{p:?}"
            );
        }
    }
}
