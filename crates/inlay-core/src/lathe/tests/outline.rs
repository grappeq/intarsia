use std::f64::consts::TAU;

use super::shapes::{about_the_axis, any_profile, skin, test_part, turned, Chance, Ring};
use crate::lathe::Outline;
use crate::model::Triangle;

/// The furthest the triangles reach at `x`: every cut line walked along.
fn slow(triangles: &[Triangle], x: f64) -> f64 {
    let mut most = 0.0f64;
    for t in triangles {
        let mut cut = Vec::new();
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            if (a[0] - x) * (b[0] - x) <= 0.0 && a[0] != b[0] {
                let s = (x - a[0]) / (b[0] - a[0]);
                cut.push([a[1] + s * (b[1] - a[1]), a[2] + s * (b[2] - a[2])]);
            }
        }
        for p in &cut {
            for q in &cut {
                for i in 0..=20 {
                    let s = i as f64 / 20.0;
                    most = most.max((p[0] + s * (q[0] - p[0])).hypot(p[1] + s * (q[1] - p[1])));
                }
            }
        }
    }
    most
}

fn held_against_the_slow(triangles: &[Triangle], from: f64, to: f64, name: &str) {
    let outline = Outline::of(triangles);
    for i in 0..700 {
        // Never on a corner: there the two may take different sides.
        let x = from + (to - from) * (i as f64 + 0.4142) / 700.0;
        let (fast, slow) = (outline.at(x), slow(triangles, x));
        assert!(fast >= slow - 1e-6, "{name}: inside the part at {x}: {fast} under {slow}");
        assert!(fast <= slow + 0.001, "{name}: {fast} stands off {slow} at {x}");
    }
}

#[test]
fn a_turned_part_has_the_outline_it_was_turned_to() {
    for round in [7, 24, 61] {
        let part = about_the_axis(&turned(&test_part(), round), 17.3);
        held_against_the_slow(&part, -1.0, 59.0, &format!("{round} round"));
    }
}

#[test]
fn triangles_by_chance_never_reach_out_of_their_outline() {
    for seed in 0..12 {
        let mut chance = Chance(seed);
        let triangles: Vec<Triangle> =
            (0..40).map(|_| std::array::from_fn(|_| [chance.between(0.0, 30.0), chance.between(-6.0, 6.0), chance.between(-6.0, 6.0)])).collect();
        held_against_the_slow(&triangles, -1.0, 31.0, &format!("by chance {seed}"));
    }
}

/// An edge that passes the axis closely has the sharpest bend.
#[test]
fn an_edge_across_the_axis_is_not_cut_short() {
    for near in [0.0, 1e-9, 1e-4, 0.01, 0.5] {
        let sliver = [[[0.0, near, -5.0], [10.0, near, 5.0], [10.0, near, 5.0 + 1e-7]]];
        held_against_the_slow(&sliver, 0.0, 10.0, &format!("{near} from the axis"));
    }
}

#[test]
fn a_shoulder_is_one_place_with_two_radii() {
    let mut chance = Chance(5);
    // As the last digits come out of a reader and a turning.
    let part: Vec<Triangle> = turned(&test_part(), 40).iter().map(|t| t.map(|[x, y, z]| [x + chance.between(-2e-6, 2e-6), y, z])).collect();
    let outline = Outline::of(&part);
    for (place, low, high) in [(8.0, 4.0, 6.0), (18.0, 4.0, 6.0), (31.0, 4.5, 6.0), (38.0, 3.0, 6.0)] {
        let near: Vec<_> = outline.points().iter().filter(|p| (p[0] - place).abs() < 0.1).collect();
        assert_eq!(near.len(), 2, "{near:?}");
        assert_eq!(near[0][0], near[1][0]);
        let (a, b) = (near[0][1].min(near[1][1]), near[0][1].max(near[1][1]));
        assert!((a - low).abs() < 1e-5 && (b - high).abs() < 1e-5, "{near:?}");
        assert!((outline.at(near[0][0]) - high).abs() < 1e-5, "the greater one is given at the place");
    }
}

#[test]
fn a_plain_cylinder_is_four_points() {
    let outline = Outline::of(&about_the_axis(&turned(&[[2.0, 5.0], [12.0, 5.0]], 33), 11.0));
    assert_eq!(outline.points().len(), 4, "{:?}", outline.points());
    assert_eq!(outline.ends(), Some((2.0, 12.0)));
}

/// Rings close enough that what is cut into the skin shows.
fn cut_into(radius: f64, cut: impl Fn(f64, f64) -> f64 + Copy + 'static) -> Vec<Triangle> {
    let rings: Vec<Ring> = (0..=100).map(|i| i as f64 * 0.2).map(|x| (x, Box::new(move |turn: f64| cut(x, turn).min(radius)) as _)).collect();
    skin(&rings, 120)
}

#[test]
fn a_flat_a_cross_hole_and_a_groove_along_a_helix_do_not_show() {
    let r = 5.0;
    // A flat 4 from the axis over the turn's first part, from 6 to 13 along.
    let flat = cut_into(r, move |x, turn| if (6.0..13.0).contains(&x) && turn.cos() > 0.0 { 4.0 / turn.cos() } else { r });
    // A hole of 2 across, right through.
    let hole = cut_into(r, move |x, turn| if (x - 10.0).hypot(r * turn.sin()) < 1.0 { 0.2 } else { r });
    let helix = cut_into(r, move |x, turn| if (turn / TAU - x / 7.0).rem_euclid(1.0) < 0.2 { 3.5 } else { r });
    for (name, part) in [("a flat", flat), ("a hole", hole), ("a helix", helix)] {
        let outline = Outline::of(&about_the_axis(&part, 23.0));
        for i in 0..=1000 {
            let at = outline.at(i as f64 * 0.02);
            assert!((at - r).abs() < 0.001, "{name} shows at {}: {at}", i as f64 * 0.02);
        }
        held_against_the_slow(&part, 0.0, 20.0, name);
    }
}

#[test]
fn a_gap_in_the_part_lies_at_the_axis() {
    let mut part = turned(&[[0.0, 5.0], [4.0, 5.0]], 24);
    part.extend(turned(&[[7.0, 3.0], [9.0, 3.0]], 24));
    let outline = Outline::of(&part);
    assert_eq!([-1.0, 5.0, 6.9, 9.5].map(|x| outline.at(x)), [0.0; 4]);
    let grown = outline.grown(0.2);
    assert_eq!([-0.3, 5.0, 6.7, 9.3].map(|x| grown.at(x)), [0.0; 4]);
    assert!((grown.at(6.9) - 3.2).abs() < 1e-9 && (grown.at(4.1) - 5.2).abs() < 1e-9);
}

#[test]
fn an_open_upright_face_is_not_left_out() {
    let outline = Outline::of(&[[[3.0, 0.0, 0.0], [3.0, 5.0, 0.0], [3.0, 0.0, 5.0]]]);
    assert_eq!(outline.at(3.0), 5.0);
    assert_eq!(outline.at(3.1), 0.0);
}

#[test]
fn nothing_and_no_number_have_no_outline() {
    assert_eq!(Outline::of(&[]).ends(), None);
    assert_eq!(Outline::of(&[[[f64::NAN, 0.0, 0.0], [1.0, 5.0, 0.0], [2.0, 0.0, 5.0]]]).ends(), None);
    assert_eq!(Outline::default().at(1.0), 0.0);
    assert!(Outline::default().corners().is_empty());
}

#[test]
fn the_same_part_has_the_same_outline_twice() {
    let part = about_the_axis(&turned(&test_part(), 61), 17.3);
    assert_eq!(Outline::of(&part), Outline::of(&part));
}

/// Grown by a square of twice the allowance set on every place.
#[test]
fn grown_it_stands_off_outwards_and_along_the_bar() {
    for seed in 0..20 {
        let outline = Outline::of(&turned(&any_profile(&mut Chance(seed)), 16));
        let by = 0.2;
        let grown = outline.grown(by);
        let (from, to) = outline.ends().unwrap();
        for i in 0..400 {
            let x = from - 0.5 + (to - from + 1.0) * (i as f64 + 0.31) / 400.0;
            let peaks = outline.points().iter().filter(|p| (p[0] - x).abs() <= by).map(|p| p[1]);
            let most = (0..=800).map(|j| outline.at(x - by + 2.0 * by * j as f64 / 800.0)).chain(peaks).fold(0.0, f64::max);
            let slow = if most > 0.0 { most + by } else { 0.0 };
            assert!((grown.at(x) - slow).abs() < 1e-6, "{seed} at {x}: {}, not {slow}", grown.at(x));
        }
    }
}

#[test]
fn a_shoulder_grown_is_a_shoulder_further_out() {
    let outline = Outline::of(&turned(&[[0.0, 6.0], [8.0, 6.0], [8.0, 4.0], [18.0, 4.0]], 32)).grown(0.25);
    let expected = [[-0.25, 0.0], [-0.25, 6.25], [8.25, 6.25], [8.25, 4.25], [18.25, 4.25], [18.25, 0.0]];
    assert_eq!(outline.points().len(), expected.len(), "{:?}", outline.points());
    for (p, q) in outline.points().iter().zip(expected) {
        assert!((p[0] - q[0]).abs() < 1e-9 && (p[1] - q[1]).abs() < 1e-9, "{p:?} is not {q:?}");
    }
}

#[test]
fn an_outline_between_two_places_is_another_outside_them() {
    let [part, other] = [[[0.0, 2.0], [20.0, 6.0]], [[-3.0, 1.0], [30.0, 1.0]]].map(|profile| Outline::of(&turned(&profile, 32)));
    let mixed = part.between(5.0, 12.5, &other);
    for (x, radius) in [(-2.0, 1.0), (4.9, 1.0), (5.0, 3.0), (10.0, 4.0), (12.5, 4.5), (12.6, 1.0), (29.0, 1.0), (31.0, 0.0)] {
        assert!((mixed.at(x) - radius).abs() < 1e-6, "{x}: {}", mixed.at(x));
    }
}
