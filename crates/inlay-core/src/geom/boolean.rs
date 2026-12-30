//! Boolean operations on regions.

use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::simplify::SimplifyShape;
use i_overlay::float::single::SingleFloatOverlay;

use super::{length, ring_area, Region, Ring};

/// Merges regions into separate, non-overlapping regions. Regions that touch
/// or overlap become one.
pub fn union(regions: &[Region]) -> Vec<Region> {
    // Outer boundaries counter-clockwise and holes clockwise, so that the
    // non-zero rule adds outers and subtracts holes.
    let rings: Vec<Ring> = regions
        .iter()
        .flat_map(|region| {
            std::iter::once(oriented(&region.outer, true))
                .chain(region.holes.iter().map(|h| oriented(h, false)))
        })
        .collect();
    if rings.is_empty() {
        return Vec::new();
    }
    rings
        .simplify_shape(FillRule::NonZero)
        .into_iter()
        .filter_map(region_of)
        .collect()
}

/// [`union`] of many lists of regions that lie nearly on one another, as what
/// a tool sweeps at each of its levels does: neighbours in the order given
/// are merged in twos, then the results in twos, until one is left.
///
/// All at once, every edge that runs a hair beside another is cut where they
/// cross, and with a hundred levels down the walls of a part that is on the
/// square nowhere, 18,000 edges take minutes and over a gigabyte. Two at a
/// time, what lies inside is gone before the next is met. The area is the
/// same to the rounding a union makes.
pub fn union_by_twos(mut lists: Vec<Vec<Region>>) -> Vec<Region> {
    if lists.len() < 2 {
        return union(&lists.concat());
    }
    while lists.len() > 1 {
        lists = lists.chunks(2).map(|two| if two.len() > 1 { union(&two.concat()) } else { two[0].clone() }).collect();
    }
    lists.concat()
}

/// What is left of `subject` after cutting `clips` out of it: none, one or
/// several regions.
pub fn difference(subject: &Region, clips: &[Region]) -> Vec<Region> {
    let shape = |region: &Region| -> Vec<Ring> {
        std::iter::once(oriented(&region.outer, true))
            .chain(region.holes.iter().map(|h| oriented(h, false)))
            .collect()
    };
    let clips: Vec<Vec<Ring>> = clips.iter().map(shape).collect();
    shape(subject)
        .overlay(&clips, OverlayRule::Difference, FillRule::NonZero)
        .into_iter()
        .filter_map(region_of)
        .collect()
}

/// The part of `subject` that lies inside `clips`: none, one or several regions.
pub fn intersection(subject: &Region, clips: &[Region]) -> Vec<Region> {
    let shape = |region: &Region| -> Vec<Ring> {
        std::iter::once(oriented(&region.outer, true))
            .chain(region.holes.iter().map(|h| oriented(h, false)))
            .collect()
    };
    let clips: Vec<Vec<Ring>> = clips.iter().map(shape).collect();
    if clips.is_empty() {
        return Vec::new();
    }
    shape(subject)
        .overlay(&clips, OverlayRule::Intersect, FillRule::NonZero)
        .into_iter()
        .filter_map(region_of)
        .collect()
}

/// A ring enclosing less than this is rounding, not material. mm².
const SCRAP_AREA: f64 = 1e-6;

/// A ring thinner than this on average is rounding too, however long. mm.
const SCRAP_WIDTH: f64 = 1e-5;

/// True for a ring that encloses nothing to speak of: next to no area, or a
/// hair-thin strip along an edge two shapes share.
fn is_scrap(ring: &Ring) -> bool {
    let area = ring_area(ring).abs();
    let around: f64 = (0..ring.len())
        .map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            length(a[0] - b[0], a[1] - b[1])
        })
        .sum();
    area <= SCRAP_AREA || area < SCRAP_WIDTH * around
}

/// One shape of a result as a region. Shapes and holes of no area are
/// dropped: shapes that share an edge leave such slivers along it when
/// they are merged or cut from each other.
fn region_of(mut shape: Vec<Ring>) -> Option<Region> {
    if shape.is_empty() {
        return None;
    }
    let outer = shape.remove(0);
    if is_scrap(&outer) {
        return None;
    }
    shape.retain(|hole| !is_scrap(hole));
    Some(Region::with_holes(outer, shape))
}

fn oriented(ring: &Ring, counter_clockwise: bool) -> Ring {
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

    fn total(regions: &[Region]) -> f64 {
        regions.iter().map(Region::area).sum()
    }

    #[test]
    fn intersection_keeps_the_shared_part() {
        let a = Region::new(rect(0.0, 0.0, 10.0, 10.0));
        let b = Region::new(rect(6.0, 2.0, 20.0, 8.0));
        let out = intersection(&a, std::slice::from_ref(&b));
        assert_eq!(out.len(), 1);
        assert!((total(&out) - 24.0).abs() < 1e-6);
        assert!(intersection(&a, &[]).is_empty());
        assert!(intersection(&a, &[Region::new(rect(20.0, 0.0, 30.0, 10.0))]).is_empty());
    }

    #[test]
    fn shapes_sharing_an_edge_merge_without_leaving_slivers() {
        // A plate with a hole, and the shape that fills the hole exactly.
        let plate = Region::with_holes(
            rect(0.0, 0.0, 20.0, 20.0),
            vec![vec![[5.0, 5.0], [5.0, 14.0], [12.0, 5.0]]],
        );
        let filling = Region::new(vec![[5.0, 5.0], [12.0, 5.0], [5.0, 14.0]]);
        // The same, with the rounding a drawing's numbers pick up on the way.
        let nearly = Region::new(vec![[5.0, 5.0 - 1.2e-7], [12.0, 5.0 - 1.2e-7], [5.0, 14.0]]);
        let rounded = union(&[plate.clone(), nearly]);
        assert_eq!(rounded.len(), 1);
        assert!(rounded[0].holes.is_empty(), "{:?}", rounded[0].holes);

        let out = union(&[plate, filling]);
        assert_eq!(out.len(), 1);
        assert!(out[0].holes.is_empty(), "{:?}", out[0].holes);
        assert!((total(&out) - 400.0).abs() < 1e-6);
    }

    #[test]
    fn overlapping_regions_merge() {
        let out = union(&[
            Region::new(rect(0.0, 0.0, 10.0, 10.0)),
            Region::new(rect(5.0, 0.0, 15.0, 10.0)),
        ]);
        assert_eq!(out.len(), 1);
        assert!((total(&out) - 150.0).abs() < 1e-6);
    }

    /// Lists merged in twos cover what they cover merged at once: turned
    /// boxes that shrink as levels do, with a hole and one apart. If this
    /// fails, the marks of what a pocket cuts are not what it cuts.
    #[test]
    fn lists_merged_by_twos_cover_what_they_do_at_once() {
        let level = |k: usize| {
            let (s, c) = 0.61f64.sin_cos();
            let turned = |ring: Ring| -> Ring { ring.iter().map(|p| [p[0] * c - p[1] * s, p[0] * s + p[1] * c]).collect() };
            let (k, off) = (k as f64, 40.0 + k as f64);
            let mut level = vec![Region::with_holes(
                turned(rect(0.0, 0.7 * k, 30.0 - 0.3 * k, 20.0)),
                vec![turned(rect_cw(12.0, 15.0, 14.0, 17.0))],
            )];
            level.push(Region::new(turned(rect(off, 0.0, off + 3.0, 5.0 + 0.1 * k))));
            level
        };
        for count in [0, 1, 2, 3, 7, 16] {
            let lists: Vec<Vec<Region>> = (0..count).map(level).collect();
            let (at_once, by_twos) = (union(&lists.concat()), union_by_twos(lists));
            assert_eq!(at_once.len(), by_twos.len(), "{count}");
            assert_eq!(at_once.iter().map(|r| r.holes.len()).sum::<usize>(), by_twos.iter().map(|r| r.holes.len()).sum::<usize>());
            let beyond = |a: &[Region], b: &[Region]| a.iter().map(|r| total(&difference(r, b))).sum::<f64>();
            assert!(beyond(&at_once, &by_twos) < 1e-3 && beyond(&by_twos, &at_once) < 1e-3, "{count}");
        }
        // One list alone is made one shape too.
        assert_eq!(union_by_twos(vec![vec![Region::new(rect(0.0, 0.0, 2.0, 2.0)), Region::new(rect(1.0, 0.0, 3.0, 2.0))]]).len(), 1);
    }

    #[test]
    fn separate_regions_stay_separate() {
        let out = union(&[
            Region::new(rect(0.0, 0.0, 10.0, 10.0)),
            Region::new(rect(20.0, 0.0, 30.0, 10.0)),
        ]);
        assert_eq!(out.len(), 2);
        assert!((total(&out) - 200.0).abs() < 1e-6);
    }

    #[test]
    fn holes_survive_and_are_filled_by_a_region_placed_in_them() {
        let frame = Region::with_holes(
            rect(0.0, 0.0, 30.0, 30.0),
            vec![rect_cw(10.0, 10.0, 20.0, 20.0)],
        );
        let alone = union(std::slice::from_ref(&frame));
        assert_eq!(alone[0].holes.len(), 1);
        assert!((total(&alone) - 800.0).abs() < 1e-6);

        let plugged = union(&[frame, Region::new(rect(10.0, 10.0, 20.0, 20.0))]);
        assert_eq!(plugged.len(), 1);
        assert!(plugged[0].holes.is_empty());
        assert!((total(&plugged) - 900.0).abs() < 1e-6);
    }

    #[test]
    fn difference_cuts_holes_notches_and_splits() {
        let board = Region::new(rect(0.0, 0.0, 30.0, 10.0));
        // Inside: a hole.
        let holed = difference(&board, &[Region::new(rect(5.0, 2.0, 10.0, 8.0))]);
        assert_eq!(holed.len(), 1);
        assert_eq!(holed[0].holes.len(), 1);
        assert!(ring_area(&holed[0].outer) > 0.0 && ring_area(&holed[0].holes[0]) < 0.0);
        assert!((total(&holed) - 270.0).abs() < 1e-6);
        // Across: two pieces.
        let split = difference(&board, &[Region::new(rect(10.0, -1.0, 20.0, 11.0))]);
        assert_eq!(split.len(), 2);
        assert!((total(&split) - 200.0).abs() < 1e-6);
        // Covering: nothing left. Apart: unchanged.
        assert!(difference(&board, &[Region::new(rect(-1.0, -1.0, 31.0, 11.0))]).is_empty());
        let apart = difference(&board, &[Region::new(rect(40.0, 0.0, 50.0, 10.0))]);
        assert!((total(&apart) - 300.0).abs() < 1e-6);
    }

    #[test]
    fn orientation_of_the_input_does_not_matter() {
        let out = union(&[Region::new(rect_cw(0.0, 0.0, 10.0, 10.0))]);
        assert!((total(&out) - 100.0).abs() < 1e-6);
        assert!(ring_area(&out[0].outer) > 0.0);
    }
}
