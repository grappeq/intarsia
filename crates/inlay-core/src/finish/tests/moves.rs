use super::parts::{drawn_out, irregular, seen, Chance, Put};
use crate::finish::kernel::{Deepest, Kernel, LARGER};
use crate::model::Triangle;
use crate::toolpath::P3;

fn kernel(part: &[Triangle], radius: f64) -> Kernel {
    Kernel::new(part, radius).unwrap()
}

fn on_the_way(from: P3, to: P3, along: f64) -> P3 {
    [0, 1, 2].map(|i| from[i] + along * (to[i] - from[i]))
}

/// The deepest of the places along a move, each asked as a ball at rest.
fn sampled(kernel: &Kernel, from: P3, to: P3, places: u32) -> f64 {
    (0..=places)
        .filter_map(|i| {
            let [x, y, z] = on_the_way(from, to, f64::from(i) / f64::from(places));
            kernel.tip(x, y).map(|tip| tip - z)
        })
        .fold(f64::NEG_INFINITY, f64::max)
}

/// Holds a move against places along it: none is deeper than what is told,
/// and a ball a hair larger is that deep at the place told.
fn holds(name: &str, part: &[Triangle], radius: f64, kernel: &Kernel, from: P3, to: P3) {
    let places = sampled(kernel, from, to, 700);
    let Some(Deepest { into, along }) = kernel.deepest(from, to) else {
        assert_eq!(places, f64::NEG_INFINITY, "{name}: {from:?} to {to:?} said to be free");
        return;
    };
    assert!(places <= into, "{name}: {from:?} to {to:?} is {places} deep, not {into}");
    assert!((0.0..=1.0).contains(&along));
    let [x, y, z] = on_the_way(from, to, along);
    let there = self::kernel(part, radius + LARGER).tip(x, y).unwrap() - z;
    assert!(there > into - 1e-8, "{name}: {from:?} to {to:?} is {there} deep at {along}, not {into}");
}

#[test]
fn no_place_along_a_move_is_deeper_than_told_and_one_is_as_deep() {
    let mut chance = Chance(21);
    for (name, part) in irregular() {
        let [x0, y0, x1, y1] = seen(&part, 3.0);
        for radius in [0.4, 1.5, 6.0] {
            let kernel = kernel(&part, radius);
            for i in 0..60 {
                let mut at = || [chance.between(x0, x1), chance.between(y0, y1), chance.between(-5.0, 15.0)];
                let (from, mut to) = (at(), at());
                // Every other move is as short as a finishing pass's.
                if i % 2 == 0 {
                    to = on_the_way(from, to, 0.02);
                }
                holds(name, &part, radius, &kernel, from, to);
            }
        }
    }
}

#[test]
fn a_move_between_two_places_at_rest_goes_in_only_between_them() {
    let mut chance = Chance(4);
    for (name, part) in irregular() {
        let [x0, y0, x1, y1] = seen(&part, 0.0);
        let kernel = kernel(&part, 1.0);
        for _ in 0..150 {
            let (x, y) = (chance.between(x0, x1), chance.between(y0, y1));
            let (u, v) = (x + chance.between(-0.5, 0.5), y + chance.between(-0.5, 0.5));
            let (Some(a), Some(b)) = (kernel.tip(x, y), kernel.tip(u, v)) else { continue };
            holds(name, &part, 1.0, &kernel, [x, y, a], [u, v, b]);
            // Standing where it rests, or going straight up from there.
            for to in [[x, y, a], [x, y, a + 4.0]] {
                let into = kernel.deepest([x, y, a], to).unwrap().into;
                assert!((0.0..1e-8).contains(&into), "{name}: {into}");
            }
        }
    }
}

/// A sharp ridge that a move crosses between two samples, wherever it lies
/// and however slantwise it is crossed.
#[test]
fn a_crest_between_the_ends_is_found_wherever_it_lies() {
    for put in [Put(0.0, [0.0, 0.0]), Put(28.0, [4.0, 1.0]), Put(-71.0, [-9.0, 6.0])] {
        // From 2 up to 7 over a fifth of a millimetre and down again.
        let part = put.part(&drawn_out(&[[-20.0, 2.0], [-0.2, 2.0], [0.0, 7.0], [0.2, 2.0], [20.0, 2.0]], 30.0));
        let kernel = kernel(&part, 1.0);
        for (start, end) in [(-4.0, 3.0), (-1.7, 9.0), (-12.3, 1.4)] {
            for aslant in [0.0, 6.0] {
                let ([x, y], [u, v]) = (put.at(start, 0.0), put.at(end, aslant));
                let (from, to) = ([x, y, 2.5], [u, v, 2.5]);
                let deepest = kernel.deepest(from, to).unwrap();
                assert!((deepest.into - 4.5).abs() < 1e-6, "{deepest:?}");
                assert!((deepest.along + start / (end - start)).abs() < 1e-6, "{deepest:?}");
                // Its ends know nothing of it.
                assert!(kernel.tip(x, y).unwrap() < 2.1 && kernel.tip(u, v).unwrap() < 2.1);
            }
        }
    }
}

#[test]
fn a_rising_move_over_a_ridge_is_deepest_where_the_ridge_stands_highest_over_it() {
    // A ball of 2 over an edge at height 5, rising by 1 in 2: the circle its
    // middle keeps off the edge is highest over the way where it slopes so.
    let part = drawn_out(&[[-0.001, -10.0], [0.0, 5.0], [0.001, -10.0]], 30.0);
    let kernel = kernel(&part, 2.0);
    let deepest = kernel.deepest([-4.0, 3.0, 1.0], [4.0, 3.0, 5.0]).unwrap();
    // The way is at 3 over the ridge, and the circle over it by 2·√(1 + 1/4).
    assert!((deepest.into - (5.0 + 2.0 * 1.25_f64.sqrt() - 2.0 - 3.0)).abs() < 1e-5, "{deepest:?}");
    let x = -2.0 * 0.5 / 1.25_f64.sqrt();
    assert!((deepest.along - (x + 4.0) / 8.0).abs() < 1e-5, "{deepest:?}");
}

#[test]
fn a_thin_post_passed_close_by_is_found_and_one_out_of_reach_is_not() {
    // A post a hundredth wide, 8 high, passed by at a distance.
    let post = |x: f64| -> Vec<Triangle> {
        let (a, b, c) = ([x, 0.0, 8.0], [x + 0.01, 0.0, 8.0], [x, 0.01, 8.0]);
        let down = |p: P3| [p[0], p[1], 0.0];
        vec![[a, b, c], [a, b, down(a)], [b, c, down(b)], [c, a, down(c)]]
    };
    let turned = Put(17.0, [3.0, 2.0]);
    let passed = |off: f64| {
        let ([x, y], [u, v]) = (turned.at(-50.0, -off), turned.at(50.0, -off));
        kernel(&turned.part(&post(1.234)), 3.0).deepest([x, y, 1.0], [u, v, 1.0])
    };
    for off in [0.5, 2.0, 2.999] {
        let into = passed(off).unwrap().into;
        assert!((into - (8.0 + (9.0_f64 - off * off).sqrt() - 3.0 - 1.0)).abs() < 1e-4, "{off}: {into}");
    }
    assert_eq!(passed(3.001), None);
}

#[test]
fn a_move_above_the_part_tells_by_how_much_it_clears() {
    let part = drawn_out(&[[-20.0, 2.0], [0.0, 7.0], [20.0, 2.0]], 30.0);
    let deepest = kernel(&part, 3.0).deepest([-9.0, 4.0, 7.5], [9.0, 5.0, 7.5]).unwrap();
    assert!((deepest.into + 0.5).abs() < 1e-6, "{deepest:?}");
}
