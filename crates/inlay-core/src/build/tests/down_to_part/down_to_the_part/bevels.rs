//! A pocket down to the part held to a bevel's slope: the faces of every
//! bevel are a slope beside its edge, so that a pocket may cut a bevel no
//! V-bit of its angle is at hand for.

use super::*;

/// A pocket held to the slope of a bevel along a block's rim, end to end at
/// 45° and along the middle of the side at 70°, with one tool and two:
/// simulated, no problem, nothing cut into the part; the material over the
/// bevel taken down to the part's top or below; every move that cuts within
/// the slope grown by the bound; the material over the part's top far
/// from the bevel as it was. If this fails, a bevel cut by a pocket in
/// place of a chamfer gouges the part, or the pocket clears the whole part.
#[test]
fn a_pocket_held_to_a_bevels_slope_cuts_over_it_and_not_into_the_part() {
    use crate::model::fixtures::block_bevelled_along;
    for (x0, x1, angle) in [(0.0, 40.0, 45.0), (10.0, 30.0, 70.0)] {
        for tools in [&["t-six"][..], &["t-six", "t-endmill"][..]] {
            let what = format!("{angle}° from {x0} to {x1}, {tools:?}");
            let part = block_bevelled_along(x0, x1, 1.5, angle);
            let w = 1.5 * angle.to_radians().tan();
            let (p, at, faces, _) = on_faces(&part, 12.0, tools, to(0.0));
            assert_eq!(faces.len(), 1, "{what}");
            let alone = preview_given(&p, "p", Part::Pocket, &at).unwrap_or_else(|e| panic!("{what}: {e:?}"));
            assert_eq!(alone.problems, [], "{what}");
            let smallest = if tools.len() == 2 { 3.175 } else { 6.0 };
            let found = held(&alone.map, &map_of(&p, &part), smallest / 2.0, 0.0);
            assert!(found.cut < 0.05, "{what}: cut {} into the part", found.cut);
            let design = p.design.as_ref().unwrap();
            let bound = offset(&union(&design.placed_regions(&faces)), crate::build::down_to_part::bound_past(6.0) + 0.01);
            let moves = cutting(&alone.built);
            assert!(!moves.is_empty(), "{what}");
            for m in &moves {
                assert!(bound.iter().any(|r| r.contains([m[0], m[1]])), "{what}: the tool at {m:?}");
                assert!(m[2] > -(12.0 - 8.5) - 1e-6, "{what}: the tool at {m:?}");
            }
            // The part stands at 15, 15; its top at 10 is 2 below the
            // stock's. Over the bevel's middle the material is taken down to
            // the top or lower; over the top at the far side, untouched.
            let cell = alone.map.cell;
            let at_xy = |x: f64, y: f64| alone.map.at((x / cell) as usize, (y / cell) as usize);
            let middle = at_xy(15.0 + (x0 + x1) / 2.0, 15.0 + w / 2.0);
            assert!(middle < -2.0 + 0.05, "{what}: over the bevel {middle}");
            assert_eq!(at_xy(35.0, 40.0), 0.0, "{what}");
            assert!(alone.built.notes.iter().any(|n| n.starts_with("Cleared down to the part in")), "{what}: {:?}", alone.built.notes);
        }
    }
}

/// A pocket held to a bevel all round a block, its four faces one slope: the
/// same, the material over the bevel taken down all round and over the top's
/// middle untouched. If this fails, a bevel all round cannot be cut but by
/// a chamfer.
#[test]
fn a_pocket_held_to_a_bevel_all_round_cuts_nothing_into_the_part() {
    use crate::geom::fixtures::rect;
    use crate::model::fixtures::{band, cap, cap_down};
    // A block 40 by 30 by 10 bevelled 1.5 wide at 45° all round its top.
    let (outer, top) = (rect(0.0, 0.0, 40.0, 30.0), rect(1.5, 1.5, 38.5, 28.5));
    let mut part = cap(&top, 10.0);
    part.extend(band(&top, 10.0, &outer, 8.5));
    part.extend(band(&outer, 8.5, &outer, 0.0));
    part.extend(cap_down(&outer, 0.0));
    let (p, at, faces, _) = on_faces(&part, 12.0, &["t-six", "t-endmill"], to(0.0));
    assert_eq!(faces.len(), 1);
    let alone = preview_given(&p, "p", Part::Pocket, &at).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(alone.problems, []);
    let found = held(&alone.map, &map_of(&p, &part), 3.175 / 2.0, 0.0);
    assert!(found.cut < 0.05, "cut {} into the part", found.cut);
    let cell = alone.map.cell;
    let at_xy = |x: f64, y: f64| alone.map.at((x / cell) as usize, (y / cell) as usize);
    for (x, y) in [(15.75, 30.0), (54.25, 30.0), (35.0, 15.75), (35.0, 44.25)] {
        assert!(at_xy(x, y) < -2.0 + 0.05, "over the bevel at {x}, {y}: {}", at_xy(x, y));
    }
    assert_eq!(at_xy(35.0, 30.0), 0.0);
}
