//! How far a part may reach out of the front and the back of a bar at a slant,
//! by its box and its outline there, is never less than it reaches by its
//! triangles, however it is placed and at whatever angle.

use super::flat::{flat_of, flat_placed};
use super::kept_place::parts;
use super::*;
use crate::axis::{Angle, BarShape};
use crate::holes::PartFace;
use crate::model::Triangle;
use crate::project::{FeatureKind, PlacedModel};
use crate::turn::direction::features_of_direction;
use crate::turn::hangs_out::reach;
use crate::turn::Slant;

/// Angles in each quarter, near its ends too.
const ANGLES: [f64; 14] = [0.01, 22.5, 60.0, 89.9, 90.1, 120.0, 141.237, 179.0, 181.0, 210.0, 269.9, 270.1, 300.0, 359.0];

/// The outline and the bottom of a part seen at `degrees`, as the drawing has
/// them.
fn outline(part: &(Vec<Triangle>, Vec<PartFace>), placed: &PlacedModel, size: [f64; 3], degrees: f64) -> ([f64; 2], f64) {
    let faces = (!part.1.is_empty()).then_some(&part.1[..]);
    let found = features_of_direction(&part.0, faces, placed, size, BarShape::Rectangular, Angle::of(degrees).unwrap()).unwrap();
    let its: Vec<_> = found.shapes.iter().filter(|s| s.feature.kind == FeatureKind::Outline).collect();
    let across = || its.iter().flat_map(|s| s.region.outer.iter().map(|p| p[1]));
    let floor = its.iter().map(|s| s.feature.floor).fold(f64::INFINITY, f64::min);
    ([across().fold(f64::INFINITY, f64::min), across().fold(f64::NEG_INFINITY, f64::max)], floor)
}

#[test]
fn a_part_never_reaches_further_than_is_said() {
    const SIZE: [f64; 3] = [120.0, 100.0, 100.0];
    let tall = flat_of([40.0, 18.0, 20.0], [13.0, 7.0, 2.5, 6.5], 60.0);
    let its = crate::parts::sized(&tall.0, &PlacedModel { at: [30.0, 30.0], lift: 30.0, ..flat_placed(&tall.0) });
    let mut all = parts();
    all.push((tall, its));
    let mut less_than_the_box = 0;
    for (part, placed) in all {
        for turn in [placed.turn, 23.0, -109.0, 161.5] {
            let placed = crate::parts::sized(&part.0, &PlacedModel { turn, ..placed.clone() });
            let ys: Vec<f64> = placed.place(&part.0).iter().flatten().map(|p| p[1]).collect();
            let (front, back) = (ys.iter().copied().fold(f64::INFINITY, f64::min), ys.iter().copied().fold(f64::NEG_INFINITY, f64::max));
            let [_, box_front, _, box_back] = placed.bounds();
            for degrees in ANGLES {
                let slant = Slant::of(Angle::of(degrees).unwrap()).unwrap();
                let seen = Lying::Slant(slant).size(SIZE, BarShape::Rectangular);
                let outline = outline(&part, &placed, SIZE, degrees);
                let [of_front, of_back] = reach(&placed, slant, SIZE, seen, Some(outline));
                let what = format!("{} turned by {turn} at {degrees}", placed.name);
                assert!(of_front >= -front - 1e-4 && of_back >= back - SIZE[1] - 1e-4, "{what}: {of_front} {of_back} against {front} {back}");
                // And never further than the box.
                assert!(of_front <= -box_front + 1e-9 && of_back <= box_back - SIZE[1] + 1e-9, "{what}");
                less_than_the_box += usize::from(of_front < -box_front - 1.0) + usize::from(of_back < box_back - SIZE[1] - 1.0);
                // With no outline in the drawing the box is all there is.
                let alone = reach(&placed, slant, SIZE, seen, None);
                assert!((alone[0] + box_front).abs() < 1e-9 && (alone[1] - box_back + SIZE[1]).abs() < 1e-9, "{what}");
            }
        }
    }
    assert!(less_than_the_box > 50, "{less_than_the_box}");
}
