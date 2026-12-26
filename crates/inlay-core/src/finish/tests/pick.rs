use crate::finish::pick::{inside, seen_in};
use crate::geom::fixtures::rect;
use crate::geom::Region;
use crate::model::fixtures::cap_down;
use crate::model::Triangle;

/// A strip 20 mm long that rises from 2 to 6 mm, turned by `degrees`, and an
/// upright wall at its high end.
fn ramp(degrees: f64) -> (Vec<Triangle>, Region) {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let at = |x: f64, y: f64, z: f64| [30.0 + cos * x - sin * y, 30.0 + sin * x + cos * y, z];
    let (a, b, c, d) = (at(0.0, 0.0, 2.0), at(20.0, 0.0, 6.0), at(20.0, 5.0, 6.0), at(0.0, 5.0, 2.0));
    let (low, far) = (at(20.0, 0.0, 0.0), at(20.0, 5.0, 0.0));
    let area = Region::new([a, b, c, d].iter().map(|p| [p[0], p[1]]).collect());
    (vec![[a, b, c], [a, c, d], [low, far, c], [low, c, b]], area)
}

/// The slope's own triangles, not the upright wall that shares its edge.
#[test]
fn a_face_is_picked_and_not_the_wall_beside_it() {
    for degrees in [0.0, 27.0, 90.0, 141.0] {
        let (part, area) = ramp(degrees);
        assert_eq!(seen_in(&part, std::slice::from_ref(&area), 2.0, 6.0), [0, 1], "{degrees}");
        // At other heights than its own nothing is.
        assert_eq!(seen_in(&part, &[area], 6.5, 9.0), Vec::<usize>::new(), "{degrees}");
    }
}

/// An area that takes in a corner of a triangle alone, its middle not, takes
/// the triangle.
#[test]
fn a_triangle_seen_in_part_is_taken_whole() {
    let (part, _) = ramp(27.0);
    let [x, y] = [part[0][1][0], part[0][1][1]];
    let corner = Region::new(rect(x - 1.0, y - 1.0, x + 1.0, y + 1.0));
    assert!(seen_in(&part, &[corner], 2.0, 6.0).contains(&0));
}

/// What lies under something else at the same place is not the face's: a floor
/// under a slope is not taken for it, at whatever heights.
#[test]
fn what_lies_under_the_face_is_not_picked() {
    let (mut part, area) = ramp(27.0);
    part.extend(cap_down(&area.outer, 1.0).into_iter().map(|[a, b, c]| [a, c, b]));
    assert_eq!(seen_in(&part, &[area], 0.0, 6.0), [0, 1]);
    // Nor is anything where nothing is asked, or of no part.
    assert!(seen_in(&part, &[], 0.0, 6.0).is_empty() && seen_in(&[], &[], 0.0, 6.0).is_empty());
}

/// Of a file of two bodies, one within the other's ring, each gets its own.
#[test]
fn a_body_gets_the_triangles_inside_its_outline() {
    let (ring, body) = (Region::new(rect(0.0, 0.0, 40.0, 40.0)), Region::new(rect(15.0, 15.0, 25.0, 25.0)));
    let floor = |x: f64, y: f64| cap_down(&rect(x, y, x + 6.0, y + 6.0), 0.0);
    let part = [floor(2.0, 2.0), floor(17.0, 17.0), floor(60.0, 2.0)].concat();
    assert_eq!(inside(&part, std::slice::from_ref(&ring), std::slice::from_ref(&body)), [0, 1]);
    assert_eq!(inside(&part, &[body], &[]), [2, 3]);
}
