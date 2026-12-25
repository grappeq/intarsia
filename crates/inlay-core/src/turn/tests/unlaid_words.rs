//! Why a part cannot be seen with a side up, in words: of the material and
//! its edges on the bed, of the bar and its faces on the 4th axis.

use super::edges::{block, ids_of, placed, with_block, SIZE};
use super::flat::turn_to;
use super::*;
use crate::axis::{Bar, Held};
use crate::turn::place::Unlaid;
use crate::turn::shapes::{features_of_face, features_of_face_held, lie_of};
use crate::turn::Face;

const WHY: [Unlaid; 4] = [Unlaid::TooHigh, Unlaid::Turned(23.0), Unlaid::Tilted, Unlaid::Outside];

#[test]
fn a_step_on_the_bed_is_told_of_the_material_and_its_edges() {
    let said = WHY.map(|why| why.step_words(&placed(0.0), lie_of(Face::Back).unwrap(), false));
    assert_eq!(said, [
        "\"block.step\" stands higher than the material is thick, so it cannot be laid on its other face: a step on its shapes is not cut after the turn. Lower the part into the material, or move the step above the turn.",
        "\"block.step\" is turned by 23 degrees in its place: seen from an edge it is not built yet. Turn it by a whole number of quarter turns in its place, or move the step above the turn.",
        "\"block.step\" is tilted in its place: seen from an edge it is not built yet. Stand it with one of its sides squarely up, or move the step above the turn.",
        "\"block.step\" does not stand inside the material with the back edge up: a step on its shapes is not cut after the turn. Place the part inside the material, or move the step above the turn.",
    ]);
}

#[test]
fn a_step_on_the_axis_is_told_of_the_bar_and_its_faces() {
    let said = WHY.map(|why| why.step_words(&placed(0.0), lie_of(Face::Back).unwrap(), true));
    assert_eq!(said, [
        "\"block.step\" stands higher than the bar is thick, so it cannot be laid on its other face: a step on its shapes is not cut after the turn. Lower the part into the bar, or move the step above the turn.",
        "\"block.step\" is turned by 23 degrees in its place: seen from a side of the bar it is not built yet. Turn it by a whole number of quarter turns in its place, or move the step above the turn.",
        "\"block.step\" is tilted in its place: seen from a side of the bar it is not built yet. Stand it with one of its sides squarely up, or move the step above the turn.",
        "\"block.step\" does not stand inside the bar with the back face up: a step on its shapes is not cut after the turn. Place the part inside the bar, or move the step above the turn.",
    ]);
}

#[test]
fn the_shapes_of_a_side_are_refused_on_the_bed_as_of_an_edge() {
    let said = WHY.map(|why| why.shape_words(&placed(0.0), Face::Front, false));
    assert_eq!(said, [
        "\"block.step\" stands higher than the material is thick: it has no shapes seen from the front edge.",
        "\"block.step\" is turned by 23 degrees in its place: seen from an edge it is not built yet, so it has no shapes seen from the front edge. Turn it by a whole number of quarter turns in its place.",
        "\"block.step\" is tilted in its place: seen from an edge it is not built yet, so it has no shapes seen from the front edge. Stand it with one of its sides squarely up.",
        "\"block.step\" does not stand inside the material with the front edge up: it has no shapes seen from it.",
    ]);
}

#[test]
fn the_shapes_of_a_side_are_refused_on_the_axis_as_of_a_face() {
    let said = WHY.map(|why| why.shape_words(&placed(0.0), Face::Front, true));
    assert_eq!(said, [
        "\"block.step\" stands higher than the bar is thick: it has no shapes seen from the front face.",
        "\"block.step\" is turned by 23 degrees in its place: seen from a side of the bar it is not built yet, so it has no shapes seen from the front face. Turn it by a whole number of quarter turns in its place.",
        "\"block.step\" is tilted in its place: seen from a side of the bar it is not built yet, so it has no shapes seen from the front face. Stand it with one of its sides squarely up.",
        "\"block.step\" does not stand inside the bar with the front face up: it has no shapes seen from it.",
    ]);
}

/// How the material is held reaches the words of the shapes asked of a part,
/// and of a step on them: only the words.
#[test]
fn how_the_material_is_held_chooses_the_words() {
    let turned = placed(23.0);
    let bed = features_of_face(&block(), None, &turned, SIZE, Face::Back).unwrap_err();
    assert_eq!(bed, Unlaid::Turned(23.0).shape_words(&turned, Face::Back, false));
    let axis = features_of_face_held(&block(), None, &turned, SIZE, Face::Back, true).unwrap_err();
    assert_eq!(axis, Unlaid::Turned(23.0).shape_words(&turned, Face::Back, true));

    let mut p = with_block(&placed(0.0), &[Face::Back], vec![turn_to("t", 90.0), pocket("cut", 100, 1.0)]);
    p.steps[1].region_ids = ids_of(&p, Face::Back);
    p.base.held = Held::Axis(Bar::default());
    p.design.as_mut().unwrap().models[0] = turned.clone();
    assert_eq!(crate::turn::place::unlaid(&p, &p.steps[1], lie_of(Face::Back).unwrap()), [Unlaid::Turned(23.0).step_words(&turned, lie_of(Face::Back).unwrap(), true)]);
}
