use super::shapes::{about_the_axis, test_part, turned};
use crate::lathe::Outline;

#[test]
fn the_corners_are_the_shoulders_the_bends_and_where_a_dome_begins_and_ends() {
    let corners = Outline::of(&about_the_axis(&turned(&test_part(), 60), 17.3)).corners();
    let expected = [
        (0.0, 0.0, 6.0),
        (8.0, 6.0, 4.0),
        (18.0, 4.0, 6.0),
        (23.0, 6.0, 4.0),
        (26.175, 4.0, 6.0),
        (31.0, 6.0, 4.5),
        (33.0, 4.5, 6.0),
        (38.0, 6.0, 3.0),
        (48.0, 5.5, 5.5),
        (52.5, 5.5, 5.5),
        (58.0, 0.0, 0.0),
    ];
    let near = |a: f64, b: f64, by: f64| (a - b).abs() < by;
    assert_eq!(corners.len(), expected.len(), "{corners:?}");
    for (corner, (x, before, after)) in corners.iter().zip(expected) {
        assert!(near(corner.x, x, 0.6) && near(corner.before, before, 0.05) && near(corner.after, after, 0.05), "{corner:?} is not at {x}");
        if x != 52.5 {
            assert!(near(corner.x, x, 1e-9), "{corner:?} is not at {x}");
        }
    }
}

#[test]
fn a_rounding_between_two_cylinders_has_two_corners() {
    let mut profile = vec![[0.0, 6.0], [10.0, 6.0]];
    profile.extend((1..=12).map(|i| (i as f64 * 7.5).to_radians()).map(|t| [10.0 + 2.0 * t.sin(), 4.0 + 2.0 * t.cos()]));
    profile.push([20.0, 4.0]);
    let places: Vec<f64> = Outline::of(&turned(&profile, 60)).corners().iter().map(|c| c.x).collect();
    assert_eq!(places.len(), 4, "{places:?}");
    assert!((places[1] - 10.0).abs() < 0.5 && (places[2] - 12.0).abs() < 1e-9, "{places:?}");
}

#[test]
fn a_slight_cone_has_its_corners() {
    let corners = Outline::of(&turned(&[[0.0, 4.0], [10.0, 4.0], [20.0, 5.0], [30.0, 7.0], [40.0, 7.0]], 60)).corners();
    assert_eq!(corners.iter().map(|c| c.x).collect::<Vec<_>>(), [0.0, 10.0, 20.0, 30.0, 40.0]);
}
