//! A pocket down to the part held to the slopes of roundings and bevels
//! that are not a plain bevel along an outside rim: a rounding all round, a
//! bevel round a pocket's mouth, a bevel grouped with the drafted walls
//! below it; and the owner's narrow bevel along part of a pad's rim, held
//! against the bevel's own height.

use super::*;
use crate::edges::tests::{plane, rounded_block, side_normal, Made};
use crate::geom::fixtures::rect;
use crate::model::fixtures::{band, cap, cap_down};

/// Builds the pocket held to the slopes of `made`, placed at 15, 15 in a
/// stock 12 thick, with each tool set alone: simulated with no problem,
/// nothing cut into the part, every move that cuts within the slopes grown
/// by the bound and no deeper than the lowest of them, the
/// material over the part's top at `untouched` as it was.
fn held_to_slopes(what: &str, made: &Made, lowest: f64, untouched: [f64; 2]) {
    for tools in [&["t-six"][..], &["t-six", "t-endmill"][..]] {
        let what = format!("{what}, {tools:?}");
        let (p, at, faces, _) = on_faces_read(&made.triangles, &made.faces, 12.0, tools, to(0.0));
        let alone = preview_given(&p, "p", Part::Pocket, &at).unwrap_or_else(|e| panic!("{what}: {e:?}"));
        assert_eq!(alone.problems, [], "{what}");
        let smallest = if tools.len() == 2 { 3.175 } else { 6.0 };
        let found = held(&alone.map, &map_of(&p, &made.triangles), smallest / 2.0, 0.0);
        assert!(found.cut < 0.05, "{what}: cut {} into the part", found.cut);
        let design = p.design.as_ref().unwrap();
        let bound = offset(&union(&design.placed_regions(&faces)), crate::build::down_to_part::bound_past(6.0) + 0.01);
        let moves = cutting(&alone.built);
        assert!(!moves.is_empty(), "{what}");
        for m in &moves {
            assert!(bound.iter().any(|r| r.contains([m[0], m[1]])), "{what}: the tool at {m:?}");
            assert!(m[2] > -(12.0 - lowest) - 1e-6, "{what}: the tool at {m:?}");
        }
        let cell = alone.map.cell;
        let [x, y] = untouched;
        assert_eq!(alone.map.at((x / cell) as usize, (y / cell) as usize), 0.0, "{what}: at {x}, {y}");
        assert!(alone.built.notes.iter().any(|n| n.starts_with("Cleared down to the part in")), "{what}: {:?}", alone.built.notes);
    }
}

/// The depth of the stock's surface at `x`, `y` after `preview`, mm below
/// its top.
fn depth_at(preview: &Preview, x: f64, y: f64) -> f64 {
    let cell = preview.map.cell;
    -(preview.map.at((x / cell) as usize, (y / cell) as usize) as f64)
}

/// A pocket held to the slope of a rounding of 2 all round a block's top,
/// its quarter cylinders and the eighths of a sphere at its corners one
/// slope: nothing cut into the part, the material over its top's middle
/// untouched. If this fails, a rounding cut by a pocket in place of a
/// corner-rounding bit gouges the part.
#[test]
fn a_pocket_held_to_a_roundings_slope_cuts_nothing_into_the_part() {
    held_to_slopes("a rounding", &rounded_block(2.0, 6), 8.0, [35.0, 30.0]);
}

/// A plate 40 by 30 by 10 with a pocket in its top, its mouth from 9 to
/// 31 by 7 to 23 bevelled at 45° down to the walls at 10 to 30 by 8 to
/// 22, 1 down; the walls upright below that, down to the floor at 6;
/// `drafted` leans them in by 2° below the bevel's foot instead, so that
/// they hang with the bevel as one slope.
pub(super) fn bevelled_mouth(drafted: bool) -> Made {
    let plate = rect(0.0, 0.0, 40.0, 30.0);
    let (rim, foot) = (rect(9.0, 7.0, 31.0, 23.0), rect(10.0, 8.0, 30.0, 22.0));
    let lean = if drafted { 3.0 * 2f64.to_radians().tan() } else { 0.0 };
    let floor = rect(10.0 + lean, 8.0 + lean, 30.0 - lean, 22.0 - lean);
    let mut m = Made::default();
    m.add(plane([0.0, 0.0, -1.0]), cap_down(&plate, 0.0));
    m.sides(&plate, 10.0, &plate, 0.0, |k| side_normal(k, 0.0, false));
    m.add(plane([0.0, 0.0, 1.0]), band(&plate, 10.0, &rim, 10.0));
    m.sides(&rim, 10.0, &foot, 9.0, |k| side_normal(k, std::f64::consts::FRAC_1_SQRT_2, true));
    let up = if drafted { 2f64.to_radians().sin() } else { 0.0 };
    m.sides(&foot, 9.0, &floor, 6.0, |k| side_normal(k, up, true));
    m.add(plane([0.0, 0.0, 1.0]), cap(&floor, 6.0));
    m
}

/// A pocket held to the slope of a bevel round a pocket's mouth, an inside
/// bevel, the tool within the pocket: nothing cut into the part's walls or
/// its rim, the material over the plate's top far from the mouth
/// untouched. If this fails, a bevel round a hollow gouges the hollow's
/// walls when a pocket cuts it.
#[test]
fn a_pocket_held_to_an_inside_bevel_cuts_nothing_into_the_part() {
    held_to_slopes("a bevel round a pocket's mouth", &bevelled_mouth(false), 9.0, [16.0, 16.0]);
}

/// A pocket held to a bevel round a pocket's mouth grouped with the drafted
/// walls below it into one slope, from the plate's top down to the floor:
/// nothing cut into the walls, the bevel or the floor. If this fails, a
/// bevel cut with the walls it hangs with gouges them.
#[test]
fn a_pocket_held_to_a_bevel_grouped_with_drafted_walls_cuts_nothing_into_the_part() {
    let made = bevelled_mouth(true);
    let found = crate::features::features_with(&made.triangles, Some(&made.faces), &placing(0.0, [15.0, 15.0])).unwrap();
    let slopes: Vec<_> = found.shapes.iter().filter(|f| f.feature.kind == FeatureKind::Surface).collect();
    assert_eq!(slopes.len(), 1, "the bevel and the walls are one slope");
    assert!((slopes[0].feature.floor - 6.0).abs() < 1e-6, "{:?}", slopes[0].feature);
    held_to_slopes("a bevel with drafted walls", &made, 6.0, [3.0, 3.0]);
}

/// The owner's bevel: on a pad 3 high standing on a plate 1.65 thick, its
/// edge along part of its rim bevelled at 70.3° 1 down, 2.79 wide; beyond
/// its foot the plate lies 1.35 below the pad's face. In material 3 thick,
/// the pad's face at the stock's top, with a 6 mm end mill and a 3.175 mm
/// one, each at a stepdown of 0.4: nothing cut into the part, and at three
/// places along the bevel and three across it the material stands no lower
/// than the bevel's face and no more than a level above it. If this fails,
/// the owner's bevel is gouged, or left whole where the levels reach it.
#[test]
fn the_owners_narrow_bevel_is_cut_in_levels_down_its_face() {
    use crate::model::fixtures::pad_bevelled_along;
    let (drop, angle, low) = (1.0, 70.3, 1.65);
    let part = pad_bevelled_along(low, drop, angle);
    let w = drop * f64::to_radians(angle).tan();
    for tool in ["t-six", "t-endmill"] {
        let (p, at, faces, _) = on_faces(&part, 3.0, &[tool], to(0.0));
        assert_eq!(faces.len(), 1, "{tool}");
        let p = super::super::super::with_stepdown(&p, tool, 0.4);
        let alone = preview_given(&p, "p", Part::Pocket, &at).unwrap_or_else(|e| panic!("{tool}: {e:?}"));
        assert_eq!(alone.problems, [], "{tool}");
        let radius = if tool == "t-six" { 3.0 } else { 3.175 / 2.0 };
        let found = held(&alone.map, &map_of(&p, &part), radius, 0.0);
        assert!(found.cut < 0.05, "{tool}: cut {} into the part", found.cut);
        // Three levels of a third down the bevel's 1 mm.
        let level = drop / 3.0;
        // The part stands at 15, 15; the bevel's foot along y = 8 of it,
        // from x = 15 to 35, at height 2; its top edge w further in, at 3.
        for x in [20.0, 25.0, 30.0] {
            for t in [0.2, 0.5, 0.8] {
                let (px, py) = (15.0 + x, 15.0 + 8.0 + t * w);
                let face = 3.0 - (2.0 + t * drop);
                let left = face - depth_at(&alone, px, py);
                assert!(left > -0.06, "{tool}: at {x}, {t} of the way up, cut {} into the bevel", -left);
                assert!(left < level + 0.06, "{tool}: at {x}, {t} of the way up, {left} left on the bevel");
            }
        }
    }
}
