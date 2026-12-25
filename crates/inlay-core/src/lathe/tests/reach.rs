use super::shapes::{any_profile, test_part, turned, Chance};
use crate::lathe::{FlatMill, Outline};

const R: f64 = 1.5875;
/// A millionth along the bar on the steepest slope tried.
const EDGE: f64 = 1e-4;

/// The mills asked: over the axis, with the rim over it, between, and beside the bar.
fn mills() -> [FlatMill; 6] {
    [(R, 0.0), (R, R), (R, 0.7), (R, 2.5), (0.5, 0.5), (3.0, 3.0)].map(|(radius, off)| FlatMill { radius, off })
}

/// The lowest tip by many places under the mill, close together at its edge.
fn slow(mill: FlatMill, outline: &Outline, x: f64) -> f64 {
    let n = 4000;
    // A thin fin would fall between the samples: the outline's own points too.
    let points = outline.points().iter().map(|p| (((p[0] - x) / mill.radius).clamp(-1.0, 1.0).asin(), p[1]));
    (1..2 * n)
        .map(|i| std::f64::consts::PI * (i as f64 / (2 * n) as f64 - 0.5))
        .map(|turn| (turn, outline.at(x + mill.radius * turn.sin())))
        .chain(points.filter(|(turn, _)| turn.abs() < 1.5699))
        .map(|(turn, r)| {
            let gap = (mill.off - mill.radius * turn.cos()).max(0.0);
            (r * r - gap * gap).max(0.0).sqrt()
        })
        .fold(0.0, f64::max)
}

fn outlines() -> Vec<Outline> {
    let mut all = vec![Outline::of(&turned(&test_part(), 48))];
    all.extend((0..8).map(|seed| Outline::of(&turned(&any_profile(&mut Chance(seed)), 16))));
    all
}

/// The formula against the mill itself: a disc that takes everything over its tip.
#[test]
fn what_is_left_is_what_the_mill_does_not_come_to() {
    for mill in mills() {
        for h in [-1.0, 0.0, 0.8, 3.0] {
            for d in [0.0, 0.3, 0.45] {
                let cut = |radius: f64| {
                    (0..20000).any(|i| {
                        let (z, y) = (std::f64::consts::TAU * i as f64 / 20000.0).sin_cos();
                        z * radius >= h && d * d + (y * radius - mill.off).powi(2) <= mill.radius * mill.radius
                    })
                };
                let left = mill.leaves(h, d).unwrap();
                assert!(cut(left + 0.01), "{mill:?} at {h}, {d}: nothing cut at {left}");
                assert!(left < 0.01 || !cut(left - 0.01), "{mill:?} at {h}, {d}: cut under {left}");
            }
        }
        assert_eq!(mill.leaves(1.0, mill.radius + 0.01), None);
    }
}

/// The table of "Where the mill stands across the bar" in the plan.
#[test]
fn the_table_of_the_plan() {
    let rim = FlatMill { radius: R, off: R };
    let over = FlatMill { radius: R, off: 0.0 };
    let near = |a: f64, b: f64, by: f64| assert!((a - b).abs() <= by, "{a} is not {b}");
    // A square corner: what rises at the wall.
    near(rim.leaves(4.0, R).unwrap() - 4.0, 0.30, 0.005);
    near(rim.leaves(1.5, R).unwrap() - 1.5, 0.68, 0.005);
    assert_eq!(over.leaves(4.0, R), Some(4.0));
    // A cylinder, half of 1.27 from the middle.
    near(rim.leaves(4.0, 0.635).unwrap() - 4.0, 0.002, 0.0005);
    near(rim.leaves(1.5, 0.635).unwrap() - 1.5, 0.006, 0.0005);
    assert_eq!(over.leaves(4.0, 0.635), Some(4.0));
    let beside = FlatMill { radius: R, off: 4.0 + R };
    near(beside.leaves(-1.0, 0.0).unwrap(), 4.0, 1e-9);
    near(beside.leaves(-1.0, 0.635).unwrap() - 4.0, 0.13, 0.005);
    // Y out by 0.1 with the rim over the axis.
    near(FlatMill { radius: R, off: R + 0.1 }.leaves(4.0, 0.0).unwrap() - 4.0, 0.001, 0.0005);
}

#[test]
fn the_lowest_tip_cuts_nowhere_into_the_outline_and_a_hundredth_lower_does() {
    for (n, outline) in outlines().iter().enumerate() {
        let (from, to) = outline.ends().unwrap();
        for mill in mills() {
            let mut chance = Chance(n as u64);
            for _ in 0..60 {
                let x = chance.between(from - 2.0, to + 2.0);
                let (fast, slow) = (mill.lowest_at(outline, x), slow(mill, outline, x));
                assert!(fast >= slow - EDGE, "{n} {mill:?} at {x}: {fast} cuts, {slow} would not");
                assert!(fast <= slow + 0.004, "{n} {mill:?} at {x}: {fast} is over {slow}");
                if fast > 0.02 {
                    assert!(slow > fast - 0.01, "{n} {mill:?} at {x}: a hundredth lower does not cut");
                }
            }
        }
    }
}

/// Between its points too: a move goes straight from one to the next.
#[test]
fn a_way_along_the_lowest_heights_cuts_nowhere() {
    for (n, outline) in outlines().iter().enumerate() {
        let (from, to) = outline.ends().unwrap();
        for mill in mills() {
            let way = mill.lowest_along(outline, from - 1.0, to + 1.0);
            assert_eq!([way.points()[0][0], way.points()[way.points().len() - 1][0]], [from - 1.0, to + 1.0]);
            assert_eq!(way.at(from - 1.01), None);
            let mut chance = Chance(100 + n as u64);
            for _ in 0..150 {
                let x = chance.between(from - 1.0, to + 1.0);
                let (fast, slow) = (way.at(x).unwrap(), slow(mill, outline, x));
                assert!(fast >= slow - EDGE, "{n} {mill:?} at {x}: {fast} cuts, {slow} would not");
                // Where it is steep a place a little along is as good.
                let near = [-1e-5, 1e-5].map(|by| mill.lowest_at(outline, x + by)).into_iter().fold(slow, f64::max);
                assert!(fast <= near + 0.005, "{n} {mill:?} at {x}: {fast} is over {near}");
            }
        }
    }
}

/// A shoulder a hair inside the mill's edge, where no sample would fall.
#[test]
fn a_shoulder_just_under_the_edge_is_seen() {
    let outline = Outline::of(&turned(&[[0.0, 6.0], [8.0, 6.0], [8.0, 4.0], [18.0, 4.0]], 32));
    for (off, high) in [(0.0, 6.0), (R, (36.0 - R * R).sqrt())] {
        let mill = FlatMill { radius: R, off };
        assert!((mill.lowest_at(&outline, 8.0 + R) - 4.0).abs() < 1e-9, "a wall that is only touched holds the mill up");
        let inside = mill.lowest_at(&outline, 8.0 + R - 1e-5);
        assert!((inside - high).abs() < 0.01, "{off}: {inside} with the shoulder under the edge, not {high}");
        let way = mill.lowest_along(&outline, 2.0, 16.0);
        assert!((way.at(8.0 + R).unwrap() - 4.0).abs() < 1e-9);
        assert!(way.at(8.0 + R - 1e-5).unwrap() >= high - 1e-6);
        assert!((way.at(14.0).unwrap() - 4.0).abs() < 1e-9, "a cylinder keeps its radius");
    }
}

/// A peak much narrower than the mill, wherever it stands under it.
#[test]
fn a_thin_fin_is_seen_everywhere_under_the_mill() {
    let outline = Outline::of(&turned(&[[0.0, 2.0], [10.0, 2.0], [10.0, 5.0], [10.0001, 5.0], [10.0001, 2.0], [20.0, 2.0]], 32));
    for mill in mills() {
        let way = mill.lowest_along(&outline, 1.0, 19.0);
        for i in 1..200 {
            let d = mill.radius * (i as f64 / 100.0 - 1.0);
            let gap = (mill.off - (mill.radius * mill.radius - d * d).sqrt()).max(0.0);
            let asked = (25.0 - gap * gap).max(0.0).sqrt();
            assert!(way.at(10.00005 + d).unwrap() >= asked - 0.002, "{mill:?} at {d}");
        }
    }
}

#[test]
fn a_groove_as_wide_as_the_mill_is_gone_down_into_and_a_narrower_one_is_not() {
    // Narrower than the mill by this much, and whether it counts as wide enough.
    for (less, down) in [(0.0, true), (1e-9, true), (-1e-9, true), (0.009, true), (0.011, false), (0.1, false), (-0.1, true), (-1.5e-6, true)] {
        let wide = 2.0 * R - less;
        let outline = Outline::of(&turned(&[[0.0, 6.0], [9.3, 6.0], [9.3, 4.0], [9.3 + wide, 4.0], [9.3 + wide, 5.0], [20.0, 5.0]], 32));
        for off in [0.0, R] {
            let mill = FlatMill { radius: R, off };
            let middle = 9.3 + wide / 2.0;
            for low in [mill.lowest_at(&outline, middle), mill.lowest_along(&outline, 5.0, 18.0).at(middle).unwrap()] {
                if down {
                    assert!((low - 4.0).abs() < 1e-6, "{less} narrower, {off} off: {low}");
                } else {
                    assert!(low > 4.6, "{less} narrower, {off} off: {low}");
                }
            }
            // Beside it the walls hold the mill up.
            assert!(down && less < 0.0 || mill.lowest_at(&outline, middle + 0.001) > 4.6);
            assert!(mill.lowest_at(&outline, middle + 0.06) > 4.6);
        }
    }
}

#[test]
fn a_way_is_the_same_twice_and_may_be_one_place() {
    let outline = Outline::of(&turned(&test_part(), 48));
    let mill = FlatMill { radius: R, off: R };
    assert_eq!(mill.lowest_along(&outline, 0.0, 58.0), mill.lowest_along(&outline, 0.0, 58.0));
    let one = mill.lowest_along(&outline, 24.5875, 24.5875);
    assert_eq!(one.points().len(), 1);
    assert!((one.at(24.5875).unwrap() - 4.0).abs() < 1e-6);
}
