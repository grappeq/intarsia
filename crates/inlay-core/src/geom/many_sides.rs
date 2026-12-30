//! Offsets and unions of outlines of 2,000 to 32,000 sides, which the library
//! behind them splits another way than the published one does: the change is
//! in `vendor/README.md`. The areas below are what the published 9.1.0 gives
//! of the same outlines.

use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::solver::Solver;
use i_overlay::float::overlay::OverlayOptions;
use i_overlay::float::simplify::SimplifyShape;

use super::boolean::union;
use super::offset::{offset, total_area, ARC_TOLERANCE};
use super::{Point, Region, Ring};

/// `n` points round `at`, `r` from it and `wave` nearer and farther `waves`
/// times round, every other one out by `jag`.
fn wavy(at: Point, r: f64, n: usize, [wave, waves]: [f64; 2], jag: f64) -> Ring {
    (0..n)
        .map(|k| {
            let a = k as f64 / n as f64 * std::f64::consts::TAU;
            let r = r + wave * (waves * a).sin() + if k % 2 == 0 { jag } else { 0.0 };
            [at[0] + r * a.cos(), at[1] + r * a.sin()]
        })
        .collect()
}

/// A disc 100 round with 13 waves of 8 on it and a hole off its middle, of
/// `n` sides in all.
fn disc(n: usize, jag: f64) -> Region {
    let hole = wavy([10.0, 5.0], 30.0, n / 4, [3.0, 7.0], jag);
    Region::with_holes(wavy([0.0, 0.0], 100.0, n - n / 4, [8.0, 13.0], jag), vec![hole])
}

/// Offsets `region` by `delta` and holds what comes to three things: every
/// point of it is `delta` from the outline, to what an arc is off its curve,
/// and on the side it should be; the area is the published library's, to a
/// millionth of it; and a second time gives the very same.
fn offsets(region: &Region, delta: f64, area: f64) {
    let made = offset(std::slice::from_ref(region), delta);
    assert_eq!(made.len(), 1);
    assert_eq!(made[0].holes.len(), 1);
    let points: Vec<Point> = made[0].rings().flatten().copied().collect();
    assert!(points.len() > 1000, "{}", points.len());
    for p in points.iter().step_by(1 + points.len() / 1500) {
        let off = region.distance_to_boundary(*p);
        assert!((off - delta.abs()).abs() < ARC_TOLERANCE + 1e-4, "{p:?} is {off} from the outline, not {delta}");
        assert_eq!(region.contains(*p), delta < 0.0, "{p:?}");
    }
    assert!((total_area(&made) - area).abs() < 1e-6 * area, "{delta}: {} and not {area}", total_area(&made));
    assert_eq!(made, offset(std::slice::from_ref(region), delta));
}

/// Offset by more than its waves turn at, an outline crosses itself all
/// over before the loops are cut away: what the published way was slowest
/// at, by more the more sides there are.
#[test]
fn a_deep_offset_of_an_outline_of_many_sides() {
    offsets(&disc(4000, 0.0), -12.0, 16_887.309_827);
    offsets(&disc(4000, 0.0), 12.0, 40_424.371_220);
}

#[test]
fn a_small_offset_of_an_outline_of_very_many_sides() {
    offsets(&disc(12_000, 0.0), 1.0, 29_658.614_140);
    offsets(&disc(12_000, 0.0), -1.0, 27_691.153_580);
}

#[test]
fn an_offset_of_a_rough_outline_of_many_sides() {
    offsets(&disc(4000, 0.03), 3.175, 31_811.478_477);
    offsets(&disc(4000, 0.03), -3.175, 25_551.339_974);
}

/// Held to the library's plainest way, which asks every side of every other
/// that stands over it: the list, which the change leaves alone. The same
/// rings, point for point.
#[test]
fn a_union_of_outlines_of_many_sides_is_what_the_list_gives() {
    // On both sides of 2,000 and up to near 32,000 in all.
    for n in [900, 1100, 3000, 9000, 15_000] {
        for (jag, by) in [(0.0, [0.013, 0.017]), (0.03, [60.0, 20.0]), (0.3, [0.4, -0.2])] {
            let one = disc(n, jag);
            let ways = |ring: &Ring, back: bool, by: Point| -> Ring {
                let moved = ring.iter().map(|p| [p[0] + by[0], p[1] + by[1]]);
                if back { moved.rev().collect() } else { moved.collect() }
            };
            let rings: Vec<Ring> = [[0.0, 0.0], by].iter().flat_map(|by| [ways(&one.outer, false, *by), ways(&one.holes[0], true, *by)]).collect();
            let split = |solver| rings.simplify_shape_custom(FillRule::NonZero, OverlayOptions::default(), solver);
            let list: Vec<Vec<Ring>> = split(Solver::LIST);
            assert!(!list.is_empty());
            assert_eq!(split(Solver::AUTO), list, "{n} sides, {jag}");

            let regions = [Region::with_holes(rings[0].clone(), vec![rings[1].clone()]), Region::with_holes(rings[2].clone(), vec![rings[3].clone()])];
            let both = union(&regions);
            assert_eq!(both, union(&regions));
            let area: f64 = list.iter().flatten().map(|ring| super::ring_area(ring)).sum();
            assert!((total_area(&both) - area).abs() < 1e-5, "{n} sides, {jag}: {} and {area}", total_area(&both));
        }
    }
}
