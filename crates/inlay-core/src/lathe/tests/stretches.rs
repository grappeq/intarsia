//! Ways of a mill put together and taken apart, held against many places along
//! them asked one by one.

use super::shapes::{any_profile, test_part, turned, Chance};
use crate::lathe::{FlatMill, Heights, Outline};

const R: f64 = 1.5875;

/// Ways over the test part and over any others, with the mill of each.
fn ways() -> Vec<(FlatMill, Outline, Heights)> {
    let mut profiles = vec![test_part()];
    profiles.extend((40..46).map(|seed| any_profile(&mut Chance(seed))));
    let of = |profile: &Vec<[f64; 2]>| {
        let outline = Outline::of(&turned(profile, 24));
        let (start, end) = outline.ends().unwrap();
        [R, 0.6].map(|radius| {
            let mill = FlatMill { radius, off: radius };
            (mill, outline.clone(), mill.lowest_along(&outline, start - radius, end + 2.0))
        })
    };
    profiles.iter().flat_map(of).collect()
}

fn ends(way: &Heights) -> [f64; 2] {
    [way.points()[0][0], way.points().last().unwrap()[0]]
}

fn on(stretches: &[[f64; 2]], x: f64) -> bool {
    stretches.iter().any(|[a, b]| (*a..=*b).contains(&x))
}

#[test]
fn low_and_over_say_where_a_way_is_low_and_stands_over_another() {
    for (n, (mill, outline, way)) in ways().iter().enumerate() {
        let [from, to] = ends(way);
        let mut chance = Chance(n as u64);
        let rest = mill.lowest_along(&outline.grown(0.3), from, to);
        let over = rest.over(way, 0.25);
        for height in [0.0, 2.35, 3.99, 4.0, 5.5] {
            let low = way.low(height);
            assert!(low.windows(2).all(|w| w[0][1] < w[1][0]), "{low:?}");
            for _ in 0..300 {
                let x = chance.between(from, to);
                let at = way.at(x).unwrap();
                if (at - height).abs() > 1e-6 {
                    assert_eq!(on(&low, x), at < height, "{n} at {x}: {at} for {height}");
                }
                let by = rest.at(x).unwrap() - at - 0.25;
                if by.abs() > 1e-6 {
                    assert_eq!(on(&over, x), by > 0.0, "{n} at {x}: {by}");
                }
            }
        }
    }
}

/// A groove as wide as the mill is one place, and it is found.
#[test]
fn a_groove_as_wide_as_the_mill_is_one_place() {
    let outline = Outline::of(&turned(&[[0.0, 5.0], [6.0, 5.0], [6.0, 3.0], [8.0, 3.0], [8.0, 5.0], [14.0, 5.0]], 48));
    let mill = FlatMill { radius: 1.0, off: 1.0 };
    let way = mill.lowest_along(&outline, 2.0, 12.0);
    let near = |found: Vec<[f64; 2]>| found.len() == 1 && found[0].iter().all(|x| (x - 7.0).abs() < 1e-4);
    assert!(near(way.low(4.0)), "{:?}", way.low(4.0));
    let bar = Heights::level(2.0, 12.0, 6.0);
    assert!(near(bar.over(&way, 1.5)), "{:?}", bar.over(&way, 1.5));
    assert_eq!(Heights::level(7.0, 7.0, 2.0).points(), [[7.0, 2.0]]);
    assert_eq!(Heights::level(7.0, 7.0, 2.0).low(2.0), [[7.0, 7.0]]);
}

#[test]
fn a_part_of_a_way_goes_where_the_way_goes() {
    for (n, (_, _, way)) in ways().iter().enumerate() {
        let [from, to] = ends(way);
        let mut chance = Chance(90 + n as u64);
        for _ in 0..40 {
            let [a, b] = [chance.between(from, to), chance.between(from, to)];
            let (a, b) = (a.min(b), a.max(b));
            let part = way.between(a, b);
            assert_eq!(ends(&part), [a, b]);
            let mut most = 0.0f64;
            for i in 0..=400 {
                let x = (a + (b - a) * f64::from(i) / 400.0).min(b);
                let [whole, cut] = [way.at(x).unwrap(), part.at(x).unwrap()];
                assert!((whole - cut).abs() < 1e-9, "{n} at {x}: {whole}, {cut}");
                most = most.max(whole);
            }
            assert!(way.highest(a, b) >= most - 1e-9 && way.lowest() <= most);
        }
        assert_eq!(way.highest(from, to), way.points().iter().map(|p| p[1]).fold(0.0, f64::max));
    }
}

/// Where a tip would rest once a mill went over some stretches at a height: never
/// said lower than it is, or a mill would go straight down into material.
#[test]
fn a_way_lowered_is_no_lower_than_the_tip_would_rest() {
    let bar = Outline::bar(-10.0, 90.0, 7.0);
    for (n, (mill, _, way)) in ways().iter().enumerate() {
        let [from, to] = ends(way);
        let (mut left, mut said) = (bar.clone(), mill.lowest_along(&bar, from, to));
        let mut chance = Chance(n as u64);
        for depth in 1..=8 {
            let height = 7.0 - 0.62 * f64::from(depth);
            let low = way.low(height);
            for &[a, b] in &low {
                left = mill.left_along(&Heights::level(a, b, height), &left);
            }
            said = said.lowered(&low, height);
            for x in (0..200).map(|_| chance.between(from, to)).chain(low.iter().flatten().copied()) {
                let said = said.at(x).unwrap();
                // Of what stands in it with the tip so low none is wider than a
                // thousandth: the last of a cut's edge, rounded the other way.
                for i in -500..=500 {
                    let along = (mill.radius - 0.001) * f64::from(i) / 500.0;
                    let [stands, leaves] = [left.at(x + along), mill.leaves(said, along).unwrap()];
                    assert!(stands <= leaves + 0.006, "{n} at {x}, {height}: {stands} stands {along} beside it, and {leaves} would be left");
                }
                if on(&low, x) {
                    assert!(said <= height + 1e-9, "{n} at {x}: {said} over {height}");
                }
            }
            assert_eq!(ends(&said), [from, to]);
        }
    }
}
