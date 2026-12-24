//! A tilted part ([`crate::tilt`]) as the material is turned: over on the bed,
//! and to an angle on the 4th axis.

use super::flat::{bar_with, flat_part, flat_placed, ids_at, turn_to, BAR, BOX};
use super::*;
use crate::axis::{Angle, BarShape, Held};
use crate::build::{build, Part};
use crate::features::Found;
use crate::project::PlacedModel;
use crate::turn::direction::features_of_direction;
use crate::turn::kept_place::is_there;
use crate::turn::shapes::face_of;
use crate::turn::Slant;

/// On the 4th axis a tilted part has its shapes at 0, 180 and every slant, each
/// where the part is and known to be until its tilt changes; at 90 and 270 it
/// has none, and that is said.
#[test]
fn a_tilted_part_on_the_axis_has_shapes_or_words() {
    let (part, faces) = flat_part(30.0);
    let size = [120.0, 100.0, 100.0];
    let placed = crate::parts::sized(&part, &PlacedModel { name: "bracket".into(), tilt: Some([10.0, 0.0]), at: [20.0, 40.0], lift: 40.0, ..flat_placed(&part) });
    let of = |placed: &PlacedModel, degrees: f64| features_of_direction(&part, Some(&faces), placed, size, BarShape::Rectangular, Angle::of(degrees).unwrap());
    for degrees in [90.0, 270.0] {
        let said = of(&placed, degrees).unwrap_err();
        assert!(said.starts_with("\"bracket\" is tilted in its place: its shapes are not cut with the bar turned to"), "{said}");
    }
    assert!(!of(&placed, 0.0).unwrap().shapes.is_empty() && !of(&placed, 180.0).unwrap().shapes.is_empty());
    // The flat was 30 off level and is tilted by 10: the bar brings it up by 20.
    let shapes = of(&placed, 20.0).unwrap().shapes;
    assert_eq!(shapes.iter().filter(|f| f.feature.hole.is_some()).count(), 1, "{shapes:#?}");
    let slant = Slant::of(Angle::of(20.0).unwrap()).unwrap();
    let seen = Lying::Slant(slant).size(size, BarShape::Rectangular);
    let there = |f: &Found, placed: &PlacedModel| is_there(&f.region.outer, &f.feature, placed, slant, size, seen);
    for f in &shapes {
        assert!(f.feature.key.contains("/up+z~10~0,0,"), "{}", f.feature.key);
        f.feature.validate().unwrap();
        assert!(there(f, &placed), "{}", f.feature.key);
        for other in [Some([10.01, 0.0]), Some([10.0, 0.01]), Some([-10.0, 0.0]), None] {
            assert!(!there(f, &PlacedModel { tilt: other, ..placed.clone() }), "{} at {other:?}", f.feature.key);
        }
        // An untilted part's key is not of a tilted one either.
        let mut plain = f.clone();
        plain.feature.key = plain.feature.key.replace("+z~10~0", "+z");
        assert!(!there(&plain, &placed));
    }
}

/// The file of a pocket in the hole of the part of `flat`, its
/// flat drawn at `drawn` degrees and the part tilted by `tilt` about X, after
/// `turn`: on the shapes of `of`.
fn hole_cut(drawn: f64, tilt: Option<f64>, held: bool, turn: crate::project::Step, of: SeenFrom) -> String {
    let part = flat_part(drawn);
    let placed = crate::parts::sized(&part.0, &PlacedModel { tilt: tilt.map(|x| [x, 0.0]), ..flat_placed(&part.0) });
    let (faces, angles): (&[Face], &[f64]) = if held { (&[], &[20.0]) } else { (&[Face::Top, Face::Bottom], &[]) };
    let mut p = bar_with(&part, placed, BAR, BarShape::Rectangular, faces, angles, Vec::new());
    if !held {
        p.base.held = Held::Bed;
    }
    let regions = &p.design.as_ref().unwrap().regions;
    let hole = regions.iter().find(|r| r.feature.as_ref().is_some_and(|f| f.hole.is_some() && face_of(&f.key) == of)).expect("the hole").id;
    if held {
        assert!(ids_at(&p, 20.0).contains(&hole));
    }
    let mut cut = pocket("cut", hole, 1.0);
    cut.from_model = Some(Default::default());
    p.steps = vec![turn, cut];
    // Turned to an angle, the hole is deep below the highest of the bar.
    p.tools.iter_mut().for_each(|t| t.flute_length = Some(30.0));
    p.validate().unwrap();
    let built = build(&p, "cut", Part::Pocket).unwrap();
    assert_eq!(built.gcode, build(&p, "cut", Part::Pocket).unwrap().gcode, "not the same file twice");
    built.gcode
}

/// A part tilted is cut as the same solid drawn lying so and not tilted: to the
/// byte, with the bar turned to an angle and with the material turned over on
/// the bed. If this fails, a tilted part is cut where it is not after a turn.
#[test]
fn a_tilted_part_is_cut_after_a_turn_as_one_drawn_so() {
    let at_20 = || turn_to("t", 20.0);
    let of = SeenFrom::Angle(Angle::of(20.0).unwrap());
    // Drawn at 30 and tilted by 10 it is the one drawn at 20.
    let tilted = hole_cut(30.0, Some(10.0), true, at_20(), of);
    assert_eq!(tilted, hole_cut(20.0, None, true, at_20(), of));
    assert!(tilted.contains("G1") && tilted.len() > 400);
    for about in [Axis::X, Axis::Y] {
        let over = || step("t", Vec::new(), Task::Turn(Turn::over(about)));
        let of = SeenFrom::Face(Face::Bottom);
        // The flat looks down, drawn at 180, or at 156 and tilted by the rest.
        let tilted = hole_cut(156.0, Some(-24.0), false, over(), of);
        assert_eq!(tilted, hole_cut(180.0, None, false, over(), of), "{about:?}");
    }
    assert!(BOX[2] < BAR[2]);
}

/// Stood on an edge on the bed, a step on a tilted part's shapes is refused in
/// words, alone.
#[test]
fn a_step_on_a_tilted_part_stood_on_an_edge_is_refused_in_words() {
    let part = flat_part(30.0);
    let mut p = bar_with(&part, flat_placed(&part.0), BAR, BarShape::Rectangular, &[Face::Top], &[], Vec::new());
    p.base.held = Held::Bed;
    let design = p.design.as_mut().unwrap();
    design.models[0] = crate::parts::sized(&part.0, &PlacedModel { tilt: Some([10.0, 0.0]), ..flat_placed(&part.0) });
    let shape = design.regions[0].id;
    let mut cut = pocket("cut", shape, 1.0);
    cut.from_model = Some(Default::default());
    p.steps = vec![step("t", Vec::new(), Task::Turn(Turn::by(Axis::X, 90))), cut];
    let said = refusals(&p, 1);
    assert!(said.iter().any(|s| s.starts_with("\"flat.step\" is tilted in its place: seen from an edge it is not built yet.")), "{said:?}");
    assert_eq!(build(&p, "cut", Part::Pocket).unwrap_err(), said);
}
