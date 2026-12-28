//! Which way faces look: hexagons, a part turned to no quarter, hollows, ends and a part wound
//! inside out.

use super::shapes::{hollowed, tapered_hexagon};
use crate::axis::Angle;
use crate::holes::Solid;
use crate::lathe::faces::look::turned_by;
use crate::lathe::faces::{Face, Turned};
use crate::lathe::tests::shapes::turned;
use crate::turn::Lying;

fn near(a: f64, b: f64, by: f64) {
    assert!((a - b).abs() <= by, "{a} for {b}");
}

/// The bar turns here as it lies once a turn to that angle is made: at 90 its back is up.
#[test]
fn an_angle_is_that_of_a_turn_of_the_bar() {
    let p = [3.0, 4.0, 5.0];
    for degrees in [0.0, 90.0, 180.0, 270.0, 37.5, 211.0] {
        let rows = Lying::at(Angle::of(degrees).unwrap()).numbers();
        let want = rows.map(|row| (0..3).map(|k| row[k] * p[k]).sum::<f64>());
        let is = Turned::to(degrees).of(p);
        (0..3).for_each(|k| near(is[k], want[k], 1e-12));
    }
    let [_, _, up] = Turned::to(90.0).of([0.0, 1.0, 0.0]);
    near(up, 1.0, 1e-12);
}

#[test]
fn flats_are_up_at_one_angle_and_corners_over_sixty_degrees() {
    for by in [0.0, 17.3, 200.0] {
        let part = tapered_hexagon().turned(by);
        for band in &part.faces {
            for (side, run) in band.iter().enumerate() {
                let span = part.face(run).span.unwrap();
                assert!((0.0..360.0).contains(&span.from), "{span:?}");
                // Turned right-handed, a face is up so much earlier.
                near(turned_by(span.from - (30.0 * (side - side % 2) as f64 - by)), 0.0, 1e-3);
                near(span.turns, if side % 2 == 0 { 0.0 } else { 60.0 }, 1e-3);
            }
        }
        assert!(part.ends.iter().all(|end| part.face(end).span.is_none()));
    }
}

#[test]
fn a_range_may_go_past_a_whole_turn() {
    let part = tapered_hexagon().turned(90.0);
    let span = part.face(&part.faces[1][3]).span.unwrap();
    near(span.from, 330.0, 1e-3);
    near(span.to(), 390.0, 1e-3);
}

/// Wound the other way each face looks the same way: out of the part.
#[test]
fn a_part_wound_inside_out_looks_the_same() {
    for part in [tapered_hexagon().turned(11.0), hollowed(6.0, 5.0, 9.0, 40)] {
        let other: Vec<_> = part.triangles.iter().map(|[a, b, c]| [*a, *c, *b]).collect();
        let (one, two) = (Solid::new(&part.triangles), Solid::new(&other));
        for run in part.faces.iter().flatten().chain(&part.ends) {
            let (a, b) = (Face::of(&part.triangles[run.clone()], &one), Face::of(&other[run.clone()], &two));
            assert_eq!(a.span, b.span);
            for (a, b) in a.pieces.iter().zip(&b.pieces) {
                (0..3).for_each(|k| near(a.out[k], b.out[k], 1e-12));
            }
        }
    }
}

#[test]
fn a_face_all_round_is_up_at_every_angle() {
    let part = turned(&[[0.0, 5.0], [20.0, 7.0]], 37);
    let skin: Vec<_> = part.iter().filter(|t| t.iter().any(|p| p[0] < 1.0) && t.iter().any(|p| p[0] > 19.0)).copied().collect();
    let face = Face::of(&skin, &Solid::new(&part));
    near(face.span.unwrap().turns, 360.0, 0.0);
    assert!(face.bends.iter().all(|bend| !bend.hollow && (4.9..7.2).contains(&bend.radius)), "{:?}", face.bends);
}

/// The sides of a hollow look to its middle, over the axis: the first of them is up last.
#[test]
fn a_hollow_is_up_over_its_arc() {
    let part = hollowed(6.0, 5.0, 9.0, 40);
    let face = part.face(&part.faces[0][0]);
    let span = face.span.unwrap();
    // Half of the arc: where the two circles meet, 7.6667 less 5.6111 of 5.
    let half = ((9.0 - (36.0 - 25.0 + 81.0) / 18.0) / 5.0f64).acos().to_degrees();
    near(turned_by(span.from), -half, 0.01);
    near(span.turns, 2.0 * half, 0.01);
    assert!(face.bends.iter().all(|bend| bend.hollow && (bend.radius - 5.0).abs() < 0.05), "{:?}", face.bends);
}
