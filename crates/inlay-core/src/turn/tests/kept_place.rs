//! A shape of a slant tells by its key whether its part is still where it was
//! found, whatever kind of shape it is and however the part is placed.

use super::edges::{block_with_faces, placed as block_placed};
use super::flat::{flat_part, flat_placed, BAR};
use super::place::{placings, recessed};
use super::*;
use crate::axis::{Angle, BarShape};
use crate::features::Found;
use crate::holes::PartFace;
use crate::model::Triangle;
use crate::project::{FeatureKind, PlacedModel, Up};
use crate::turn::direction::features_of_direction;
use crate::turn::kept_place::is_there;
use crate::turn::Slant;

pub(super) type Part = (Vec<Triangle>, Vec<PartFace>);

/// The parts, each with a placing in a bar 100 deep and 100 thick or across.
pub(super) fn parts() -> Vec<(Part, PlacedModel)> {
    let flat = flat_part(30.0);
    let inside = |p: PlacedModel, up: f64| PlacedModel { at: [p.at[0], 25.0 + p.at[1]], lift: p.lift + up, ..p };
    let mut out: Vec<(Part, PlacedModel)> = placings().into_iter().map(|p| ((recessed(), Vec::new()), inside(p, 40.0))).collect();
    out.push(((flat.0.clone(), flat.1.clone()), inside(flat_placed(&flat.0), 35.0)));
    out.push((block_with_faces(), inside(block_placed(0.0), 40.0)));
    out.push((block_with_faces(), inside(PlacedModel { up: Up::MinusX, ..block_placed(37.0) }, 30.0)));
    out.into_iter().map(|(part, placed)| { let placed = crate::parts::sized(&part.0, &placed); (part, placed) }).collect()
}

const ACROSS: [f64; 3] = [120.0, 100.0, 100.0];

fn found(part: &Part, placed: &PlacedModel, shape: BarShape, degrees: f64) -> Vec<Found> {
    let faces = (!part.1.is_empty()).then_some(&part.1[..]);
    features_of_direction(&part.0, faces, placed, ACROSS, shape, Angle::of(degrees).unwrap()).unwrap().shapes
}

fn there(s: &Found, placed: &PlacedModel, first: [f64; 3], shape: BarShape, degrees: f64) -> bool {
    let slant = Slant::of(Angle::of(degrees).unwrap()).unwrap();
    is_there(&s.region.outer, &s.feature, placed, slant, first, Lying::Slant(slant).size(first, shape))
}

const ANGLES: [f64; 6] = [22.5, 30.0, 141.237, 200.0, 300.0, 359.999];

/// Every shape found is where the part has it, and is not once the part is
/// moved by 0.05 any way, turned in its place, or stood on another side with
/// nothing else changed.
#[test]
fn every_shape_of_a_slant_knows_its_place() {
    let mut kinds: Vec<FeatureKind> = Vec::new();
    for shape in [BarShape::Rectangular, BarShape::Round] {
        for (part, placed) in parts() {
            for degrees in ANGLES {
                let shapes = found(&part, &placed, shape, degrees);
                assert!(!shapes.is_empty());
                for s in &shapes {
                    let what = format!("{} {degrees} {}", placed.name, s.feature.key);
                    s.feature.validate().unwrap();
                    if !kinds.contains(&s.feature.kind) {
                        kinds.push(s.feature.kind);
                    }
                    let at = |placed: PlacedModel| there(s, &placed, ACROSS, shape, degrees);
                    assert!(at(placed.clone()), "{what}");
                    let moved = |x: f64, y: f64, z: f64| PlacedModel { at: [placed.at[0] + x, placed.at[1] + y], lift: placed.lift + z, ..placed.clone() };
                    for by in [-0.05, 0.05] {
                        for (x, y, z) in [(by, 0.0, 0.0), (0.0, by, 0.0), (0.0, 0.0, by), (by, by, by), (0.0, by, -by)] {
                            assert!(!at(moved(x, y, z)), "{what}: {x} {y} {z}");
                        }
                    }
                    // Turned about the very point the place is measured by.
                    for turn in [0.01, 1.0, 90.0, 180.0] {
                        let corner = |turn: f64| PlacedModel { turn, ..placed.clone() }.turning([0.0; 3], placed.size).2;
                        let (was, now) = (corner(placed.turn), corner(placed.turn + turn));
                        let about = PlacedModel { turn: placed.turn + turn, ..moved(now[0] - was[0], now[1] - was[1], 0.0) };
                        assert!(!at(about), "{what}: turned by {turn}");
                    }
                    for up in Up::ALL.into_iter().filter(|up| *up != placed.up) {
                        assert!(!at(PlacedModel { up, ..placed.clone() }), "{what}: {up:?}");
                    }
                    // A whole turn is none.
                    let round = if placed.turn > 0.0 { placed.turn - 360.0 } else { placed.turn + 360.0 };
                    assert!(at(PlacedModel { turn: round, ..placed.clone() }), "{what}");
                }
            }
        }
    }
    for kind in [FeatureKind::Outline, FeatureKind::Area, FeatureKind::Edge, FeatureKind::Surface] {
        assert!(kinds.contains(&kind), "{kind:?} not in {kinds:?}");
    }
}

/// The key does not change as the part is moved or the bar is given another
/// size, and the number that tells two of one key apart stays its end.
#[test]
fn a_key_says_how_the_part_stands_and_not_where() {
    let part = flat_part(30.0);
    let of = |placed: &PlacedModel, size: [f64; 3]| -> Vec<String> {
        let shapes = features_of_direction(&part.0, Some(&part.1), placed, size, BarShape::Rectangular, Angle::of(30.0).unwrap()).unwrap().shapes;
        shapes.into_iter().map(|s| s.feature.key).collect()
    };
    let placed = flat_placed(&part.0);
    let keys = of(&placed, BAR);
    // The box begins 9 below the file's own corner, 18 · sin 30, which turned
    // by 30 is at 9 · sin 30 across and -9 · cos 30 up.
    assert!(keys.iter().any(|k| k == "a30:area@13.00,7.00,3.50/up+z,0,0,4.5,-7.794"), "{keys:?}");
    let moved = PlacedModel { at: [21.7, 3.3], lift: 6.1, ..placed.clone() };
    assert_eq!(of(&moved, [140.0, 60.0, 50.0]), keys);
    use crate::turn::kept_place::with;
    assert_eq!(with("area@1.00,2.00,3.00/d6.00#2", "/up+z,0,1,2,3"), "area@1.00,2.00,3.00/d6.00/up+z,0,1,2,3#2");
}

/// A key that does not say how the part stood, or says it in no numbers, is of
/// no shape known to be in its place.
#[test]
fn a_key_that_does_not_say_it_is_not_in_its_place() {
    let part = flat_part(30.0);
    let placed = flat_placed(&part.0);
    let shapes = features_of_direction(&part.0, Some(&part.1), &placed, BAR, BarShape::Rectangular, Angle::of(30.0).unwrap()).unwrap().shapes;
    let hole = shapes.iter().find(|s| s.feature.hole.is_some()).unwrap();
    let with = |key: &str| {
        let mut s = hole.clone();
        s.feature.key = key.to_string();
        there(&s, &placed, BAR, BarShape::Rectangular, 30.0)
    };
    assert!(with(&hole.feature.key) && with(&format!("{}#2", hole.feature.key)));
    let point = "a30:area@13.00,7.00,3.50";
    for key in [point.to_string(), format!("{point}/up"), format!("{point}/up+z,0,0,4.5"), format!("{point}/up+z,0,0,4.5,nan"), "a30:/up+z,0,0,4.5,-7.794".into(), "a30:area@13.00,7.00/up+z,0,0,4.5,-7.794".into()] {
        assert!(!with(&key), "{key}");
    }
}
