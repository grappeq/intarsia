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
    let unders = [one, Under { across: [-4.5, -0.5], low: 3.0, furthest: 6.0 }, Under { across: [1.0, 6.0], low: -0.5, furthest: 4.0 }, Under { across: [-3.0, 3.0], low: 2.0, furthest: 2.5 }];
    for under in &unders {
        for way in [[0.0, 1.0, 0.2], [0.3, -0.4, 0.1], [0.0, 0.2, -0.7], [0.0, 0.0, -1.0], [0.1, -0.6, -0.6]] {
            for turned in [0.0, 0.03, 0.2, -0.2, -1.1] {
                let (is, asked) = (under.longest(way, turned), asked(under, way, turned));
                assert!(is >= asked - 1e-9 && is <= asked + 0.02, "{is} {asked} {way:?} {turned}");
            }
        }
    }
}
