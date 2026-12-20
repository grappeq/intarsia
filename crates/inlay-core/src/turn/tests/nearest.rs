//! The face of the material nearest a direction, and the turn that brings
//! it up, for "Bring this face up".

use super::quarter::all_lies;
use super::*;
use crate::turn::nearest::nearest;

fn out(face: Face) -> [f64; 3] {
    face.out().map(f64::from)
}

/// From every lie, a direction square to the material finds its face, 0
/// degrees off, and the turn of one move that brings it up: made from that
/// lie, the face is up. None where it is up already.
#[test]
fn a_square_direction_finds_its_face_and_the_one_move_that_brings_it_up() {
    for lie in all_lies() {
        for face in Face::ALL {
            let found = nearest(lie, out(face).map(|v| v * 3.5)).unwrap();
            assert_eq!(found.face, face);
            assert_eq!(found.degrees_off, 0.0);
            match &found.turn {
                None => assert_eq!(lie.up(), face, "{lie:?}"),
                Some(turn) => {
                    assert_eq!(turn.moves.len(), 1, "{turn:?}");
                    let m = Move { about: turn.moves[0].about, angle: turn.moves[0].angle };
                    let after = lie.moved(m);
                    assert_eq!(after.up(), face, "{lie:?} {m:?}");
                    assert_eq!(turn.ends, crate::turn::moves::ends(after));
                    assert_eq!(turn.moves[0].words, m.words(lie));
                    // The face underneath comes up by the turn over left to right.
                    if lie.face_at([0, 0, -1]) == face {
                        assert_eq!(m, Move { about: Axis::Y, angle: 180 });
                    }
                }
            }
        }
    }
}

/// A direction at a slope finds the nearest face and how far off it is, to
/// a thousandth of a degree: the page refuses it with these.
#[test]
fn a_sloped_direction_finds_the_nearest_face_and_how_far_off() {
    let at = |deg: f64| [deg.to_radians().cos(), 0.0, deg.to_radians().sin()];
    // 30 degrees up from the right edge: the right edge, 30 off.
    let found = nearest(Lie::FIRST, at(30.0)).unwrap();
    assert_eq!((found.face, found.degrees_off), (Face::Right, 30.0));
    let turn = found.turn.unwrap();
    assert_eq!(turn.moves[0].words, "Roll it left: the right edge comes up.");
    assert_eq!(turn.ends, "Up: the right edge. At the front: the front edge.");
    // 60 up: the face first up, 30 off, up already.
    let found = nearest(Lie::FIRST, at(60.0)).unwrap();
    assert_eq!((found.face, found.degrees_off), (Face::Top, 30.0));
    assert!(found.turn.is_none());
    // Off two axes: 1, 1, 1 is 54.736 degrees off each face it leans to.
    let found = nearest(Lie::FIRST, [1.0, -1.0, 1.0]).unwrap();
    assert_eq!((found.face, found.degrees_off), (Face::Top, 54.736));
    // A part's face that leans a hair is a hair off, not 0.
    let found = nearest(Lie::FIRST, [0.001, 0.0, -1.0]).unwrap();
    assert_eq!(found.face, Face::Bottom);
    assert!(found.degrees_off > 0.05 && found.degrees_off < 0.06, "{}", found.degrees_off);
}

/// A direction midway between faces goes to the first of them in the order
/// the face first up, the one underneath, the front, right, back and left
/// edges, whatever the lie.
#[test]
fn a_direction_midway_goes_to_the_first_face_in_a_fixed_order() {
    for lie in all_lies() {
        for (d, face) in [
            ([1.0, 0.0, 1.0], Face::Top),
            ([0.0, -1.0, -1.0], Face::Bottom),
            ([1.0, -1.0, 0.0], Face::Front),
            ([1.0, 1.0, 0.0], Face::Right),
            ([-1.0, 1.0, 0.0], Face::Back),
            ([-1.0, -1.0, 0.0], Face::Front),
            ([-1.0, 0.0, -1.0], Face::Bottom),
        ] {
            let found = nearest(lie, d).unwrap();
            assert_eq!(found.face, face, "{d:?}");
            assert_eq!(found.degrees_off, 45.0, "{d:?}");
        }
    }
}

/// A direction of no length, or not a number, is refused in words.
#[test]
fn a_direction_of_no_length_is_refused() {
    for d in [[0.0; 3], [f64::NAN, 0.0, 1.0], [f64::INFINITY, 0.0, 0.0]] {
        assert!(nearest(Lie::FIRST, d).unwrap_err().contains("has a length"), "{d:?}");
    }
}

/// A lie is read from its rotation only where it is one of the 24.
#[test]
fn a_lie_is_read_from_its_rotation_only_where_it_is_one_of_the_24() {
    for lie in all_lies() {
        assert_eq!(Lie::of_rotation(lie.rotation()), Some(lie));
    }
    assert_eq!(Lie::of_rotation([[1, 0, 0], [0, 1, 0], [0, 0, -1]]), None);
    assert_eq!(Lie::of_rotation([[1, 1, 0], [0, 1, 0], [0, 0, 1]]), None);
    assert_eq!(Lie::of_rotation([[2, 0, 0], [0, 1, 0], [0, 0, 1]]), None);
    assert_eq!(Lie::of_rotation([[0, 0, 0], [0, 1, 0], [0, 0, 1]]), None);
}
