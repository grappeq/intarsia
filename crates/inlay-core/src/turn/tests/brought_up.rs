//! The angle that brings a direction straight up on the 4th axis, for "Bring
//! this face up".

use super::flat::flat_part;
use super::*;
use crate::axis::Angle;
use crate::turn::brought_up::{brought_up, BroughtUp, ALONG_THE_BAR};

fn angle(degrees: f64) -> Angle {
    Angle::of(degrees).unwrap()
}

/// The part's flat asks for 30 degrees, and says so of a bar there already.
/// The face opposite asks for 210, the two beside for 120 and 300.
#[test]
fn a_flat_at_30_degrees_asks_for_30_degrees() {
    let (_, faces) = flat_part(30.0);
    let of = |k: usize, at: f64| brought_up(angle(at), faces[k].normal.unwrap()).unwrap();
    assert_eq!(of(0, 0.0), BroughtUp::Up { angle: angle(30.0), there: false });
    assert_eq!(of(0, 30.0), BroughtUp::Up { angle: angle(30.0), there: true });
    // The faces of the box in the file's order: the flat, its hole's wall and
    // floor, the bottom, the front and the back.
    for (k, want) in [(2, 30.0), (3, 210.0), (4, 300.0), (5, 120.0)] {
        assert_eq!(of(k, 0.0), BroughtUp::Up { angle: angle(want), there: false }, "{k}");
    }
}

/// Every angle brings up the direction it brings up: the rotation of the bar
/// there takes it to straight up. A face of the bar asks for its lie.
#[test]
fn the_angle_given_turns_the_direction_straight_up() {
    for (face, degrees) in [(Face::Top, 0.0), (Face::Back, 90.0), (Face::Bottom, 180.0), (Face::Front, 270.0)] {
        let found = brought_up(angle(degrees), face.out().map(f64::from)).unwrap();
        assert_eq!(found, BroughtUp::Up { angle: angle(degrees), there: true });
    }
    for d in [[0.0, 0.3, 0.1], [0.0, -7.0, 2.0], [0.0, -1e-9, -3e-9], [0.0, 1e200, 3e200]] {
        let BroughtUp::Up { angle, .. } = brought_up(Angle::of(0.0).unwrap(), d).unwrap() else { panic!("{d:?}") };
        let [_, y, z] = d;
        let [_, row, up] = Lying::at(angle).numbers();
        let most = z.abs().max(y.abs());
        let (y, z) = (y / most, z / most);
        assert!((row[1] * y + row[2] * z).abs() < 1e-5 && up[1] * y + up[2] * z > 0.9, "{d:?}");
    }
}

/// A direction that leans along the bar is brought up by no turn: refused, with
/// the angle that brings it nearest and how far off level it then stays. A
/// lean of a thousandth of a degree is refused, one that shows in no
/// thousandth is not.
#[test]
fn a_face_that_leans_along_the_bar_is_refused_with_the_nearest_angle() {
    let leaning = |off: f64| {
        let (s, c) = off.to_radians().sin_cos();
        let (t, d) = 30f64.to_radians().sin_cos();
        brought_up(angle(0.0), [s, c * t, c * d]).unwrap()
    };
    for (off, said) in [(12.5, "12.5"), (-12.5, "12.5"), (0.001, "0.001"), (89.9, "89.9")] {
        let refused = format!("The face leans along the bar: no turn on the 4th axis brings it straight up. Turned to 30° it comes nearest, and stays {said}° off level.");
        assert_eq!(leaning(off), BroughtUp::Leans { refused, nearest: angle(30.0), degrees_off: off.abs() });
    }
    assert_eq!(leaning(0.0004), BroughtUp::Up { angle: angle(30.0), there: false });
    // As the page is given them: the angle of a refused one has another name.
    let json = |b: &BroughtUp| serde_json::to_value(b).unwrap();
    assert_eq!(json(&leaning(0.0)), serde_json::json!({ "angle": 30, "there": false }));
    let leans = json(&leaning(12.5));
    assert_eq!((&leans["nearest"], &leans["degreesOff"]), (&30.into(), &12.5.into()));
    assert!(leans.get("angle").is_none() && leans["refused"].is_string());
}

/// Along the bar there is no nearest angle; no direction at all is refused as
/// on the bed.
#[test]
fn a_direction_along_the_bar_and_none_at_all_are_refused() {
    for d in [[1.0, 0.0, 0.0], [-3.0, 0.0, 0.0], [1.0, 1e-9, 0.0]] {
        assert_eq!(brought_up(angle(0.0), d).unwrap_err(), ALONG_THE_BAR);
    }
    let none = crate::turn::nearest::nearest(Lie::FIRST, [0.0; 3]).unwrap_err();
    for d in [[0.0; 3], [f64::NAN, 0.0, 1.0], [0.0, f64::INFINITY, 1.0]] {
        assert_eq!(brought_up(angle(0.0), d).unwrap_err(), none);
    }
}
