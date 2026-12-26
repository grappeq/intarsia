//! How far off the axis a part's cylinder lies, of parts by chance set beside it.

use super::super::beside_the_axis;
use super::shapes::{about_the_axis, turned, Chance};
use crate::model::Triangle;

fn moved(triangles: &[Triangle], [y, z]: [f64; 2]) -> Vec<Triangle> {
    triangles.iter().map(|t| t.map(|p| [p[0], p[1] + y, p[2] + z])).collect()
}

fn is(got: Option<f64>, want: f64) {
    assert!(got.is_some_and(|got| (got - want).abs() < 0.01), "{got:?} for {want}");
}

#[test]
fn a_cylinder_is_found_as_far_off_as_it_was_set() {
    let mut chance = Chance(7);
    for round in [12, 17, 36, 90, 200] {
        for _ in 0..6 {
            let (r, off) = (chance.between(2.0, 9.0), [chance.between(-6.0, 6.0), chance.between(-6.0, 6.0)]);
            let part = turned(&[[3.0, r], [9.0, r], [9.0, r * 0.6], [20.0, r * 0.4]], round);
            let part = about_the_axis(&moved(&part, off), chance.between(0.0, 360.0));
            is(beside_the_axis(&part, 0.0, 30.0), off[0].hypot(off[1]));
            // Its triangles the wrong way round make no difference.
            let inside_out: Vec<Triangle> = part.iter().map(|[a, b, c]| [*a, *c, *b]).collect();
            is(beside_the_axis(&inside_out, 0.0, 30.0), off[0].hypot(off[1]));
            // The cylinder ends at 9, and past it is a cone.
            assert_eq!(beside_the_axis(&part, 9.5, 30.0), None);
        }
    }
}

/// Of two the larger, and a box and a cone have none.
#[test]
fn the_largest_is_said_and_a_part_without_one_has_none() {
    let mut two = moved(&turned(&[[0.0, 2.0], [10.0, 2.0]], 40), [0.0, 9.0]);
    two.extend(moved(&turned(&[[0.0, 5.0], [10.0, 5.0]], 40), [3.0, -4.0]));
    is(beside_the_axis(&two, 0.0, 10.0), 5.0);
    let square = about_the_axis(&turned(&[[0.0, 5.0], [10.0, 5.0]], 4), 21.0);
    assert_eq!(beside_the_axis(&square, 0.0, 10.0), None);
    assert_eq!(beside_the_axis(&turned(&[[0.0, 5.0], [10.0, 2.0]], 40), 0.0, 10.0), None);
}
