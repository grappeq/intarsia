//! No part reaches out of the room it is said to be in at a slant, by its
//! triangles, however it is placed and at whatever angle.

use super::flat::{flat_of, flat_placed};
use super::kept_place::parts;
use super::*;
use crate::axis::{Angle, BarShape};
use crate::geom::Region;
use crate::project::{Design, DesignRegion, Feature, PlacedModel};
use crate::turn::direction::features_of_direction;
use crate::turn::room::{all, outlines, Page, Piece};
use crate::turn::Slant;

const SIZE: [f64; 3] = [120.0, 100.0, 100.0];

/// A drawing with one part and its shapes of `degrees`, and the page there.
pub(super) fn drawn(part: &super::kept_place::Part, placed: &PlacedModel, size: [f64; 3], shape: BarShape, degrees: f64) -> (Design, Page) {
    let angle = Angle::of(degrees).unwrap();
    let faces = (!part.1.is_empty()).then_some(&part.1[..]);
    let found = features_of_direction(&part.0, faces, placed, size, shape, angle).unwrap().shapes;
    let mut design = crate::build::tests::project().design.unwrap();
    design.models = vec![placed.clone()];
    design.regions = found
        .into_iter()
        .enumerate()
        .map(|(k, s)| DesignRegion { id: 100 + k as u32, color: None, layer: 1, outer: s.region.outer, holes: s.region.holes, open: false, feature: Some(Feature { model: placed.id, ..s.feature }) })
        .collect();
    let slant = Slant::of(angle).unwrap();
    (design, Page { slant, first: size, seen: Lying::Slant(slant).size(size, shape) })
}

fn pieces(design: &Design, placed: &PlacedModel, page: Page) -> Vec<Piece> {
    let mut out = Vec::new();
    assert!(all(design, placed, page, &mut |piece| {
        out.push(piece);
        true
    }));
    out
}

/// Whether `p` is in a convex ring that runs either way round, or nearer to it
/// than `off`.
fn inside(ring: &[[f64; 2]], p: [f64; 2], off: f64) -> bool {
    let region = Region::new(ring.to_vec());
    region.contains(p) || region.distance_to_boundary(p) <= off
}

/// Of every triangle its corners and its middle: over each piece it is seen on
/// it is in that piece's section, and it is on one.
#[test]
fn a_part_never_reaches_out_of_its_room() {
    let tall = flat_of([40.0, 18.0, 20.0], [13.0, 7.0, 2.5, 6.5], 60.0);
    let its = crate::parts::sized(&tall.0, &PlacedModel { at: [30.0, 30.0], lift: 30.0, ..flat_placed(&tall.0) });
    let mut every = parts();
    every.push((tall, its));
    let mut lower_than_the_box = 0;
    for (part, placed) in every {
        for turn in [placed.turn, 23.0, -109.0] {
            let placed = crate::parts::sized(&part.0, &PlacedModel { turn, ..placed.clone() });
            for degrees in [0.01, 22.5, 30.0, 60.0, 89.9, 120.0, 210.0, 300.0] {
                let (mut design, page) = drawn(&part, &placed, SIZE, BarShape::Rectangular, degrees);
                let what = format!("{} turned by {turn} at {degrees}", placed.name);
                assert!(outlines(&design, &placed, page).is_some(), "{what}");
                let points: Vec<[f64; 3]> = placed.place(&part.0).iter().flat_map(|t| [t[0], t[1], t[2], [0, 1, 2].map(|k| (t[0][k] + t[1][k] + t[2][k]) / 3.0)]).collect();
                let holds = |pieces: &[Piece]| {
                    for &[x, y, z] in &points {
                        let on = [x, page.of([y, z])[0]];
                        let near = |piece: &&Piece| piece.plan.iter().any(|r| r.contains(on) || r.distance_to_boundary(on) < 0.02);
                        assert!(pieces.iter().any(|piece| near(&piece)), "{what}: {x} {y} {z}");
                        // Well within the plan of a piece it is in its section.
                        let within = |piece: &&Piece| piece.plan.iter().any(|r| r.contains(on) && r.distance_to_boundary(on) > 0.02);
                        for piece in pieces.iter().filter(within) {
                            assert!(inside(&piece.section, [y, z], 1e-3), "{what}: {x} {y} {z} {:?}", piece.section);
                        }
                    }
                };
                let known = pieces(&design, &placed, page);
                holds(&known);
                let top = |pieces: &[Piece]| pieces.iter().map(|piece| piece.section.iter().map(|p| page.of(*p)[1]).fold(f64::NEG_INFINITY, f64::max)).fold(f64::INFINITY, f64::min);
                // With one of its outlines lost its box is all there is.
                for r in &mut design.regions {
                    r.feature.as_mut().unwrap().lost = true;
                }
                assert!(outlines(&design, &placed, page).is_none());
                let by_box = pieces(&design, &placed, page);
                assert_eq!(by_box.len(), 1);
                holds(&by_box);
                lower_than_the_box += usize::from(top(&known) < top(&by_box) - 1.0);
            }
        }
    }
    // Only a flat that the angle brings up is an area.
    assert!(lower_than_the_box >= 8, "{lower_than_the_box}");
}
