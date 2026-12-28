use super::*;

/// The same asked of places all over what is under the mill.
fn asked(under: &Under, way: P3, turned: f64) -> f64 {
    let ([front, back], count) = (under.across, 400);
    let mut most = 0.0f64;
    for i in 0..=count {
        let y = front + (back - front) * f64::from(i) / f64::from(count);
        for k in 0..=count {
            let z = under.low + (under.furthest - under.low) * f64::from(k) / f64::from(count);
            if y.hypot(z) <= under.furthest {
                most = most.max(way[0].hypot(way[1] + turned * z).hypot(way[2] - turned * y));
            }
        }
    }
    most
}

/// The bar under a mill that goes across it: against the way what is up goes, the two add up, and
/// with it they do not.
#[test]
fn how_far_the_material_goes_against_the_mill() {
    let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-9, "{a} {b}");
    let one = Under { across: [-2.0, 2.0], low: 5.0, furthest: 7.0 };
    near(one.longest([0.0; 3], 0.1), 0.7);
    near(one.longest([0.0, 1.0, 0.0], 0.1), 1.7);
    near(one.longest([0.0, -1.0, 0.0], -0.1), 1.7);
    assert!(one.longest([0.0, -1.0, 0.0], 0.1) < 0.6);
    near(one.longest([3.0, 0.0, 4.0], 0.0), 5.0);
    // Nothing is so far out as the tip.
    near(Under { low: 7.5, ..one }.longest([0.0, 1.0, 0.0], 0.1), 0.0);
    let unders = [one, Under { across: [-4.5, -0.5], low: 3.0, furthest: 6.0 }, Under { across: [1.0, 6.0], low: -0.5, furthest: 4.0 }, Under { across: [-3.0, 3.0], low: 2.0, furthest: 2.5 }, Under { across: [1.0, 6.0], low: -5.0, furthest: 4.0 }, Under { across: [-3.0, 2.0], low: -3.8, furthest: 4.0 }];
    for under in &unders {
        for way in [[0.0, 1.0, 0.2], [0.3, -0.4, 0.1], [0.0, 0.2, -0.7], [0.0, 0.0, -1.0], [0.1, -0.6, -0.6]] {
            for turned in [0.0, 0.03, 0.2, -0.2, -1.1] {
                let (is, asked) = (under.longest(way, turned), asked(under, way, turned));
                assert!(is >= asked - 1e-9 && is <= asked + 0.02, "{is} {asked} {way:?} {turned}");
            }
        }
    }
}

/// A cut that takes longer for the mill's own way against the material goes at the row's feed, and
/// is not told as a slower one.
#[test]
fn the_feed_of_a_sweep_that_goes_across_too_is_told_whole() {
    let mill = Mill { name: "m".into(), off: 0.0, radius: 1.0, feed: 100.0, plunge: 50.0 };
    let mut path = TurnedPath {
        path: PathBuilder::new(20.0),
        zero: [0.0; 3],
        start: 0.0,
        turn: 360.0,
        rate: 1e6,
        clear: 8.0,
        mill: Some(mill),
        beside: 0.0,
        at: [0.0, 20.0],
        slowest: [None, None],
        past: (0.0, 0.0),
    };
    path.path.start_tool(1, 10000);
    path.path.turn_to(0.0);
    path.over(0.0);
    path.cut(0.0, 5.0);
    // One way or the other the two go against one another.
    path.sweep(0.0, 5.0, 2.0, 20.0, 7.0, true);
    path.sweep(0.0, 5.0, 4.0, 0.0, 7.0, true);
    path.sweep(0.0, 5.0, 2.0, 0.0, 7.0, false);
    let (_, slowest) = path.finish();
    let slowest = slowest.unwrap();
    assert!((slowest.share - 1.0).abs() < 1e-9 && (slowest.speed - 100.0).abs() < 1e-6, "{slowest:?}");
}
