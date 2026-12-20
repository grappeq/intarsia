//! The faces of every bevel and rounding are a slope beside their edge: all
//! round a rim, along part of it, and named but no shape. The edge is as it
//! was; the slope is grouped with the sloped faces it hangs together with.

use super::*;

/// The part as placed at the origin, standing up.
fn here(made: &Made) -> crate::features::Features {
    made.found(&placing(Up::PlusZ, 0.0, [0.0, 0.0], 0.0))
}

/// A bevel of 45° all round a block's top, 1.5 wide: its edge as before,
/// and its four faces one slope, a ring from the block's outline in to
/// where its top begins, from 10 down to 8.5; the card counts the four
/// faces as a bevel's. If this fails, a pocket down to the part cannot be
/// held to a bevel, or is held to a ring where it is not.
#[test]
fn a_bevel_all_round_is_its_edge_and_a_slope() {
    let found = here(&bevelled_block(1.5, 45.0));
    let edges = edges_of(&found.shapes);
    assert_eq!(edges.len(), 1);
    let shape = edges[0].feature.edge.unwrap();
    assert_eq!((shape.side, shape.along), (Side::Outside, None));
    assert!((shape.width - 1.5).abs() < 1e-9 && (shape.angle.unwrap() - 45.0).abs() < 1e-6, "{shape:?}");
    let surfaces = surfaces_of(&found.shapes);
    assert_eq!(surfaces.len(), 1, "{:?}", found.shapes);
    let s = surfaces[0];
    assert!(close(s.feature.top.unwrap(), 10.0) && close(s.feature.floor, 8.5), "{:?}", s.feature);
    assert_eq!(s.region.holes.len(), 1);
    assert!(close(area(&s.region.outer), 1200.0) && close(area(&s.region.holes[0]), 37.0 * 27.0), "{:?}", s.region);
    assert!(s.region.contains([0.7, 15.0]) && !s.region.contains([20.0, 15.0]));
    assert!(s.feature.key.starts_with("surface@"), "{}", s.feature.key);
    s.feature.validate_on(&s.region.outer).unwrap();
    assert_eq!(found.notes, [sloped_note(4, 4, 1, true)]);
    assert_eq!(found.notes[0], "Sloped or curved: 4 faces, of bevels or roundings, as 1 shape a pocket down to the part can be held to.");
}

/// A bevel of 70° along the middle of one side, 1.5 down: its edge along
/// part of the rim as before, and its face a slope over the strip it
/// covers, from the top at 10 down to its foot at 8.5. If this fails, the
/// owner's bevel along part of a rim cannot be cut by a pocket.
#[test]
fn a_bevel_along_part_of_a_rim_is_its_edge_and_a_slope() {
    let part = crate::model::fixtures::block_bevelled_along(10.0, 30.0, 1.5, 70.0);
    let w = 1.5 * 70f64.to_radians().tan();
    let found = here(&planar(part));
    let edges = edges_of(&found.shapes);
    assert_eq!(edges.len(), 1, "{:?}", found.shapes);
    let shape = edges[0].feature.edge.unwrap();
    assert!(shape.along.is_some() && (shape.angle.unwrap() - 70.0).abs() < 1e-6, "{shape:?}");
    let surfaces = surfaces_of(&found.shapes);
    assert_eq!(surfaces.len(), 1, "{:?}", found.shapes);
    let s = surfaces[0];
    assert!(close(s.feature.top.unwrap(), 10.0) && close(s.feature.floor, 8.5), "{:?}", s.feature);
    assert!((s.region.area() - 20.0 * w).abs() < 1e-3, "{} {:?}", s.region.area(), s.region);
    for (x, y, on) in [(20.0, w / 2.0, true), (11.0, 0.2, true), (5.0, 1.0, false), (35.0, 1.0, false), (20.0, w + 0.5, false)] {
        assert_eq!(s.region.contains([x, y]), on, "at {x}, {y}");
    }
    assert_eq!(found.notes, [sloped_note(1, 1, 1, true)]);
    assert_eq!(found.notes[0], "Sloped or curved: 1 face, of a bevel or rounding, as 1 shape a pocket down to the part can be held to.");
}

/// A rounding of 2 all round a block's top, in facets: its edge as before,
/// and its eight faces, the quarter cylinders along its sides and the
/// eighths of a sphere at its corners, one slope round the top, from 10
/// down to the foot at 8. If this
/// fails, a rounding cannot be cut without a corner-rounding bit.
#[test]
fn a_rounding_all_round_is_its_edge_and_a_slope_with_its_corners() {
    let found = here(&rounded_block(2.0, 6));
    let edges = edges_of(&found.shapes);
    assert_eq!(edges.len(), 1);
    assert_eq!(edges[0].feature.edge.unwrap().radius, Some(2.0));
    let surfaces = surfaces_of(&found.shapes);
    assert_eq!(surfaces.len(), 1, "{:?}", found.shapes);
    let s = surfaces[0];
    assert!(close(s.feature.top.unwrap(), 10.0) && (s.feature.floor - 8.0).abs() < 1e-6, "{:?}", s.feature);
    assert_eq!(s.region.holes.len(), 1);
    assert!(s.region.contains([1.0, 15.0]) && s.region.contains([1.0, 1.0]) && !s.region.contains([20.0, 15.0]));
    assert_eq!(found.notes, [sloped_note(8, 8, 1, true)]);
}

/// A bevel along part of a side that is not one even strip, named and no
/// shape of kind edge: its face a slope all the same, with the patch in it
/// that ends as no edge does, the two one shape. If this fails, a bevel a
/// chamfer cannot cut cannot be cut by a pocket either.
#[test]
fn a_bevel_named_but_no_edge_is_a_slope() {
    let w = 1.5;
    let q = |x: f64, y: f64| [x, y, 8.5 + y];
    let s = std::f64::consts::FRAC_1_SQRT_2;
    let mut m = Made::default();
    let mut base = side_bevelled(&[(10.0, 30.0)], w);
    let k = base.faces.iter().position(|f| f.normal == Some([0.0, -s, s])).unwrap();
    base.faces.remove(k);
    for f in &base.faces {
        m.add(f.clone(), base.triangles[f.first..f.first + f.count].to_vec());
    }
    let cell = |x0: f64, y0: f64, x1: f64, y1: f64| quad(q(x0, y0), q(x1, y0), q(x1, y1), q(x0, y1));
    let mut strip = cell(10.0, 0.0, 19.0, w);
    strip.extend(cell(21.0, 0.0, 30.0, w));
    strip.extend(cell(19.0, 0.0, 21.0, 0.5));
    strip.extend(cell(19.0, 1.0, 21.0, w));
    m.add(plane([0.0, -s, s]), strip);
    m.add(plane([0.0, -s, s]), cell(19.0, 0.5, 21.0, 1.0));
    let found = here(&m);
    assert!(edges_of(&found.shapes).is_empty());
    let surfaces = surfaces_of(&found.shapes);
    assert_eq!(surfaces.len(), 1, "{:?}", found.shapes);
    assert!((surfaces[0].region.area() - 20.0 * w).abs() < 1e-3, "{:?}", surfaces[0].region);
    assert_eq!(found.notes, [edge_in_part(1), sloped_note(2, 1, 1, true)]);
    assert_eq!(found.notes[1], "Sloped or curved: 2 faces, 1 of them of bevels or roundings, as 1 shape a pocket down to the part can be held to.");
}

/// A bevel round a pocket's mouth and the drafted walls below it, which
/// hang together along the bevel's foot: one slope, from the plate's top
/// down to the pocket's floor, as a pocket held to it clears the two. The
/// card counts the bevel's four faces among the eight. If this fails, a
/// pocket held to the walls leaves the bevel, or the other way.
#[test]
fn a_bevel_and_the_sloped_faces_it_hangs_with_are_one_slope() {
    // As `pocket`, its walls drafted by 2° from the bevel's foot at 9 down
    // to the floor at 6.
    let (plate, floor) = (rect(0.0, 0.0, 40.0, 30.0), rect(10.0, 8.0, 30.0, 22.0));
    let draft = 3.0 * 2f64.to_radians().tan();
    let grow = |by: f64| rect(10.0 - by, 8.0 - by, 30.0 + by, 22.0 + by);
    let (foot, rim) = (grow(draft), grow(draft + 1.0));
    let mut m = Made::default();
    m.add(plane([0.0, 0.0, -1.0]), cap_down(&plate, 0.0));
    m.sides(&plate, 10.0, &plate, 0.0, |k| side_normal(k, 0.0, false));
    m.add(plane([0.0, 0.0, 1.0]), band(&plate, 10.0, &rim, 10.0));
    let s45 = std::f64::consts::FRAC_1_SQRT_2;
    m.sides(&rim, 10.0, &foot, 9.0, |k| side_normal(k, s45, true));
    m.sides(&foot, 9.0, &floor, 6.0, |k| side_normal(k, 2f64.to_radians().sin(), true));
    m.add(plane([0.0, 0.0, 1.0]), cap(&floor, 6.0));
    let found = here(&m);
    let edges = edges_of(&found.shapes);
    assert_eq!(edges.len(), 1, "{:?}", found.shapes);
    assert_eq!(edges[0].feature.edge.unwrap().side, Side::Inside);
    let surfaces = surfaces_of(&found.shapes);
    assert_eq!(surfaces.len(), 1, "{:?}", found.shapes);
    let s = surfaces[0];
    assert!(close(s.feature.top.unwrap(), 10.0) && close(s.feature.floor, 6.0), "{:?}", s.feature);
    assert!(s.region.contains([10.0 - draft - 0.5, 15.0]) && s.region.contains([10.0 - draft / 2.0, 15.0]) && !s.region.contains([20.0, 15.0]));
    assert_eq!(found.notes, [sloped_note(8, 4, 1, true)]);
}

/// The card's sentence of slopes some of whose faces are a bevel's or a
/// rounding's, in each case, and as the page reads it: the count of faces
/// first, then the shapes. If this fails, the card miscounts the slopes.
#[test]
fn the_card_counts_a_bevels_faces_among_the_slopes() {
    assert_eq!(sloped_note(6, 4, 2, true), "Sloped or curved: 6 faces, 4 of them of bevels or roundings, as 2 shapes a pocket down to the part can be held to.");
    assert_eq!(sloped_note(4, 4, 0, false), "Sloped or curved: 4 faces, of bevels or roundings, none of them seen from above.");
    assert_eq!(sloped_note(1, 1, 0, false), "Sloped or curved: 1 face, of a bevel or rounding, not seen from above.");
    assert_eq!(sloped_note(3, 1, 0, true), "Sloped or curved: 3 faces, 1 of them of bevels or roundings, seen from above only in pieces too small to be shapes.");
}
