//! A pocket down to the part held to slopes comes down fast nowhere onto
//! material in the ring its wider bound added: past the faces grown by the
//! widest tool, out to the bound a quarter of it further. Every level's
//! areas are linked by moves up to a safe height and down to where the
//! levels above were cleared ([`start_held`]); the simulation, judging
//! every rapid move with no slack, is told of none through the stock.

use super::*;
use crate::model::fixtures::{block_bevelled_along_one_side, plate_with_pocket, slot_under_a_shelf};

/// The ring between the faces `ids` of `p` grown by `widest` and the bound
/// past them.
fn outer_ring(p: &Project, ids: &[u32], widest: f64) -> Vec<Region> {
    let faces = union(&p.design.as_ref().unwrap().placed_regions(ids));
    let bound = offset(&faces, crate::build::down_to_part::bound_past(widest));
    let within = offset(&faces, widest);
    bound.iter().flat_map(|r| difference(r, &within)).collect()
}

/// Whether the tool's tip at `x`, `y` lies in `ring`.
fn in_ring(ring: &[Region], x: f64, y: f64) -> bool {
    ring.iter().any(|r| r.contains([x, y]))
}

/// `p` built and simulated with every rapid move judged with no slack: no
/// problem; nothing cut into any of the parts `parts` (the part's
/// triangles and its model's place in the list); and some move of the
/// first tool, of radius `first`, that cuts with its side in `ring`, so
/// that the ring is gone into. Every rapid move that ends
/// below the stock's top ends where the tool feeds down from, over what the
/// levels above cleared. Built twice, one file.
fn clean_in_ring(what: &str, p: &Project, at: &Parts, parts: &[(&[Triangle], usize)], radius: f64, first: f64, ring: &[Region]) {
    crate::sim::with_no_rapid_slack(|| {
        let alone = preview_given(p, "p", Part::Pocket, at).unwrap_or_else(|e| panic!("{what}: {e:?}"));
        assert_eq!(alone.problems, [], "{what}");
        let grid = Grid::of(p).unwrap();
        for &(part, model) in parts {
            let map = ModelMap::new(part, &p.design.as_ref().unwrap().models[model], grid, p.base.thickness).unwrap();
            let found = held(&alone.map, &map, radius, 0.0);
            assert!(found.cut < 0.05, "{what}: cut {} into part {model}", found.cut);
        }
        let segments = &alone.built.interpreted.segments;
        let reached = offset(ring, first - 0.01);
        assert!(
            segments.iter().any(|s| !s.rapid && s.tool == 1 && s.to[2] < -1e-3 && in_ring(&reached, s.to[0], s.to[1])),
            "{what}: nothing cut in the ring"
        );
        // A rapid move down into the stock is followed by a feed straight
        // down from where it ends.
        for (i, s) in segments.iter().enumerate().filter(|(_, s)| s.rapid && s.to[2] < -1e-3) {
            let next = &segments[i + 1];
            assert!(
                !next.rapid && next.from == s.to && next.to[2] < s.to[2] && (next.to[0] - s.to[0]).abs() < 1e-6 && (next.to[1] - s.to[1]).abs() < 1e-6,
                "{what}: after the rapid move to {:?}, {:?}",
                s.to,
                next
            );
        }
        let again = preview_given(p, "p", Part::Pocket, at).unwrap();
        assert_eq!(again.built.gcode, alone.built.gcode, "{what}: built twice, two files");
    });
}

/// The slot under a shelf, its floor held to as found, split and not, with
/// a 6 mm end mill and with a 3.175 mm one beside it, in rings and in rows:
/// clean, and cut in the ring. The slot's floor in rows with the two tools
/// is where a rapid move first came down through the stock in the ring,
/// before the start there was held strictly. If this fails, a tool comes
/// down fast onto material standing past the faces grown by the tool.
///
/// One test for the slot whole and one for it split.
#[test]
fn a_pocket_held_to_the_slots_floor_comes_down_fast_onto_nothing_in_the_outer_ring() {
    slot_held(false);
}

/// As [`a_pocket_held_to_the_slots_floor_comes_down_fast_onto_nothing_in_the_outer_ring`],
/// the slot split.
#[test]
fn a_pocket_held_to_the_split_slots_floor_comes_down_fast_onto_nothing_in_the_outer_ring() {
    slot_held(true);
}

/// The cases of the slot, `split` or not.
fn slot_held(split: bool) {
    let part = slot_under_a_shelf(split);
    for tools in [&["t-six"][..], &["t-six", "t-endmill"][..]] {
        let (p, at, ids, _) = on_faces(&part, 12.0, tools, to(0.0));
        let ring = outer_ring(&p, &ids, 6.0);
        let radius = if tools.len() == 2 { 3.175 / 2.0 } else { 3.0 };
        for pattern in [Pattern::Offset, Pattern::Raster] {
            let what = format!("slot {split}, {tools:?}, {pattern:?}");
            clean_in_ring(&what, &patterned(&p, pattern), &at, &[(&part, 0)], radius, 3.0, &ring);
        }
    }
}

/// The block bevelled along one side at 15, 45, held to its bevel, with a
/// plate standing `gap` mm off the bevel's foot: the bound past the bevel
/// reaches over the plate's edge. The project, the two parts at hand, and
/// the bevel's ids.
fn beside_a_plate(gap: f64, tools: &[&str]) -> (Project, Parts, Vec<u32>) {
    let block = block_bevelled_along_one_side();
    let faces = crate::edges::plane_faces(&block);
    let (mut p, _, ids, _) = on_faces_placed(&block, &faces, placing(0.0, [15.0, 45.0]), (70.0, 90.0), 12.0, tools, to(0.0));
    let second = crate::project::PlacedModel { id: 2, ..placing(0.0, [15.0, 45.0 - gap - 30.0]) };
    let plate = plate_with_pocket();
    let found = crate::features::features(&plate, &second).unwrap();
    let (low, high) = crate::model::extent(&plate).unwrap();
    let second = crate::project::PlacedModel { size: [high[0] - low[0], high[1] - low[1], high[2] - low[2]], ..second };
    let design = p.design.as_mut().unwrap();
    design.models.push(second.clone());
    for (i, shape) in found.iter().enumerate() {
        design.regions.push(crate::project::DesignRegion {
            id: 300 + i as u32,
            color: None,
            layer: 1,
            outer: shape.region.outer.clone(),
            holes: shape.region.holes.clone(),
            open: false,
            feature: Some(shape.feature.clone()),
        });
    }
    p.validate().unwrap();
    let both = at_hand(&p, &block).with(2, Rc::new(crate::parts::placed(&plate, &second)));
    (p, both, ids)
}

/// The bevel held to with a plate 7 mm and 4 mm off its foot, closer than
/// the bound's 7.55, with a 6 mm end mill and with a 3.175 mm one beside
/// it, in rings and in rows: clean, neither part cut into, and cut in the
/// ring past the plate's ends. If this fails, the bound reaches into a
/// part beside the one held to, or a tool comes down fast onto material in
/// the ring between them.
///
/// One test for each gap.
#[test]
fn a_pocket_held_to_a_bevel_beside_a_closer_part_cuts_neither_and_comes_down_fast_onto_nothing() {
    beside_held(7.0);
}

/// As [`a_pocket_held_to_a_bevel_beside_a_closer_part_cuts_neither_and_comes_down_fast_onto_nothing`],
/// the plate narrower off the bevel than the tool is wide.
#[test]
fn a_pocket_held_to_a_bevel_beside_a_part_closer_than_the_tool_cuts_neither_and_comes_down_fast_onto_nothing() {
    beside_held(4.0);
}

/// The cases of the plate `gap` mm off the bevel's foot.
fn beside_held(gap: f64) {
    let (block, plate) = (block_bevelled_along_one_side(), plate_with_pocket());
    for tools in [&["t-six"][..], &["t-six", "t-endmill"][..]] {
        let (p, at, ids) = beside_a_plate(gap, tools);
        let ring = outer_ring(&p, &ids, 6.0);
        let radius = if tools.len() == 2 { 3.175 / 2.0 } else { 3.0 };
        for pattern in [Pattern::Offset, Pattern::Raster] {
            let what = format!("{gap} off, {tools:?}, {pattern:?}");
            clean_in_ring(&what, &patterned(&p, pattern), &at, &[(&block, 0), (&plate, 1)], radius, 3.0, &ring);
        }
    }
}
