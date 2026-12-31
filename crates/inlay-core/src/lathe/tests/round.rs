use std::f64::consts::TAU;

use super::shapes::{about_the_axis, ring, skin, test_part, turned, Ring};
use crate::lathe::{least_round, round_along, round_for, Outline, RoundStretch};
use crate::model::Triangle;

fn along(part: &[Triangle]) -> Vec<RoundStretch> {
    round_along(part, &Outline::of(part))
}

/// The share of the turn by a ray in each of many directions.
fn slow(part: &[Triangle], x: f64) -> bool {
    let ring = Outline::of(part).at(x) - 0.05;
    let n = 7200;
    let mut near = vec![false; n];
    for t in part {
        let mut cut = Vec::new();
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            if (a[0] < x) != (b[0] < x) {
                let s = (x - a[0]) / (b[0] - a[0]);
                cut.push([a[1] + s * (b[1] - a[1]), a[2] + s * (b[2] - a[2])]);
            }
        }
        if let [p, q] = cut[..] {
            for i in 0..=2000 {
                let s = i as f64 / 2000.0;
                let at = [p[0] + s * (q[0] - p[0]), p[1] + s * (q[1] - p[1])];
                if at[0].hypot(at[1]) >= ring {
                    near[(at[1].atan2(at[0]).rem_euclid(TAU) / TAU * n as f64) as usize % n] = true;
                }
            }
        }
    }
    near.iter().filter(|n| **n).count() as f64 >= 0.1 * n as f64
}

/// A ring of a bar with `sides` flat sides, its corners at `corner` from the axis.
fn sided(x: f64, corner: f64, sides: usize) -> Ring {
    let side = TAU / sides as f64;
    (x, Box::new(move |turn| corner * (side / 2.0).cos() / (turn.rem_euclid(side) - side / 2.0).cos()))
}

#[test]
fn a_turned_part_is_round_from_end_to_end() {
    let part = about_the_axis(&turned(&test_part(), 60), 33.3);
    assert_eq!(along(&part), [RoundStretch { from: 0.0, to: 58.0, round: true }]);
}

#[test]
fn a_square_and_a_hexagonal_stretch_are_not_round_and_end_at_their_corners() {
    for sides in [4, 6] {
        let rings = [ring(0.0, 6.0), ring(12.0, 6.0), sided(12.0, 5.0, sides), sided(20.0, 5.0, sides), ring(20.0, 4.0), ring(31.0, 4.0)];
        let part = about_the_axis(&skin(&rings, 120), 33.3);
        let expected = [(0.0, 12.0, true), (12.0, 20.0, false), (20.0, 31.0, true)];
        assert_eq!(along(&part), expected.map(|(from, to, round)| RoundStretch { from, to, round }), "{sides} sides");
    }
}

/// A stretch with a hollow over some share of the turn, by the share it must be round for.
#[test]
fn round_over_the_share_that_is_asked_for() {
    for hollow in [0.4, 0.6, 0.95] {
        let hollowed = |x: f64| -> Ring { (x, Box::new(move |turn: f64| if turn.rem_euclid(TAU) < TAU * hollow { 5.0 } else { 6.0 })) };
        let part = about_the_axis(&skin(&[ring(0.0, 6.0), ring(12.0, 6.0), hollowed(12.0), hollowed(20.0), ring(20.0, 6.0), ring(31.0, 6.0)], 360), 33.3);
        for share in [0.1, 0.5, 0.7] {
            let round = round_for(&part, &Outline::of(&part), share);
            assert_eq!(round.iter().all(|one| one.round), 1.0 - hollow > share, "{hollow} {share}: {round:?}");
            assert_eq!(round.iter().map(|one| one.to - one.from).sum::<f64>(), 31.0);
        }
        assert_eq!(round_for(&part, &Outline::of(&part), 0.1), along(&part));
    }
}

#[test]
fn a_cylinder_is_round_between_its_flats() {
    let flats = |n: usize, off: f64| {
        let side = TAU / n as f64;
        move |turn: f64| (off / (turn.rem_euclid(side) - side / 2.0).cos()).min(5.0)
    };
    // Six flats that leave 1/6 of the turn round, and six that leave 1/20.
    for (left, round) in [(1.0 / 6.0, true), (1.0 / 20.0, false)] {
        let off = 5.0 * (TAU / 12.0 * (1.0 - left)).cos();
        let rings = [ring(0.0, 5.0), ring(3.0, 5.0), (3.0, Box::new(flats(6, off)) as _), (9.0, Box::new(flats(6, off))), ring(9.0, 5.0), ring(12.0, 5.0)];
        let part = skin(&rings, 720);
        let found = along(&part);
        assert_eq!(found.iter().all(|s| s.round), round, "{found:?}");
        assert_eq!(slow(&part, 6.0), round);
    }
}

/// A cone cut off by a flat side: where it stops being round no triangle has a
/// corner.
#[test]
fn a_change_between_two_corners_is_found() {
    let rings: Vec<Ring> = (0..=40).map(|i| (i as f64 * 0.5, Box::new(sidedness(i as f64 / 40.0)) as _)).collect();
    fn sidedness(square: f64) -> impl Fn(f64) -> f64 {
        move |turn| {
            let side = 5.0 * (TAU / 8.0).cos() / (turn.rem_euclid(TAU / 4.0) - TAU / 8.0).cos();
            5.0 + (side - 5.0) * square
        }
    }
    let part = skin(&rings, 240);
    let found = along(&part);
    assert_eq!(found.iter().map(|s| s.round).collect::<Vec<_>>(), [true, false], "{found:?}");
    let at = found[0].to;
    assert!(slow(&part, at - 0.1) && !slow(&part, at + 0.1), "not at {at}");
}

#[test]
fn a_gap_is_in_no_stretch() {
    let mut part = turned(&[[0.0, 5.0], [4.0, 5.0]], 24);
    part.extend(turned(&[[7.0, 3.0], [9.0, 3.0]], 24));
    assert_eq!(along(&part), [(0.0, 4.0), (7.0, 9.0)].map(|(from, to)| RoundStretch { from, to, round: true }));
    assert!(along(&[]).is_empty());
}

/// A cylinder that lies along the bar beside its axis is not round about it.
#[test]
fn a_cylinder_beside_the_axis_is_not_round() {
    let part: Vec<Triangle> = turned(&[[0.0, 3.0], [9.0, 3.0]], 60).iter().map(|t| t.map(|[x, y, z]| [x, y + 1.0, z])).collect();
    assert_eq!(along(&part), [RoundStretch { from: 0.0, to: 9.0, round: false }]);
}

/// A third of the turn is flat from 10 to 20 along the bar, turned to no quarter of it: the least is
/// asked for there alone, and a ring so far in is as round as one there.
#[test]
fn the_least_of_the_turn_that_is_round() {
    let flat = |x: f64| (x, Box::new(|turn: f64| 3.0f64.min(3.0 * (TAU / 6.0).cos() / (turn - TAU / 2.0).cos().abs().max(1e-9) + if turn.cos() > 0.0 { 9.0 } else { 0.0 })) as Box<dyn Fn(f64) -> f64>);
    let part = about_the_axis(&skin(&[ring(0.0, 3.0), ring(10.0, 3.0), flat(10.0), flat(20.0), ring(20.0, 3.0), ring(30.0, 3.0)], 360), 23.0);
    let of = |from: f64, to: f64| least_round(&part, &Outline::of(&part), from, to).unwrap();
    assert!(of(1.0, 9.0) > 0.999 && of(21.0, 29.0) > 0.999);
    // The flat is within 0.05 of the ring for a degree or so at each of its sides.
    for [from, to] in [[11.0, 19.0], [1.0, 12.0], [0.0, 30.0]] {
        assert!((2.0 / 3.0 - 0.001..0.69).contains(&of(from, to)), "{}", of(from, to));
    }
}
