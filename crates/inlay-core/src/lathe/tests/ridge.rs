use super::shapes::Chance;
use crate::lathe::FlatMill;

const R: f64 = 1.5875;

/// The ridge between the middles of several turns, by samples alone: the tip of
/// each as low as the samples of the cone let it, and the most left between
/// the first two's lowest places.
fn stands(mill: FlatMill, slope: f64, radius: f64, along: f64) -> f64 {
    let (steep, square) = slope.to_radians().sin_cos();
    let cone = |x: f64| (radius + steep / square * x).max(0.0);
    let n = 10000;
    // The tip of the mill, and where it touches.
    let touch = |c: f64| {
        (1..n)
            .map(|i| std::f64::consts::PI * (i as f64 / n as f64 - 0.5))
            .map(|turn| {
                let gap = (mill.off - mill.radius * turn.cos()).max(0.0);
                let x = c + mill.radius * turn.sin();
                ((cone(x).powi(2) - gap * gap).max(0.0).sqrt(), x)
            })
            .fold((0.0, c), |best, at| if at.0 > best.0 { at } else { best })
    };
    // The first turn touches the cone at 0.
    let (mut low, mut high) = (-mill.radius, mill.radius);
    for _ in 0..30 {
        let c = (low + high) / 2.0;
        if touch(c).1 <= 0.0 { low = c } else { high = c }
    }
    let turns = [low, low + along * square].map(|c| (c, touch(c)));
    let (from, to) = (turns[0].1 .1, turns[1].1 .1);
    let left = |x: f64| turns.iter().filter_map(|(c, (h, _))| mill.leaves(*h, x - c)).fold(f64::INFINITY, f64::min);
    (1..n).map(|i| from + (to - from) * i as f64 / n as f64).map(|x| (left(x) - cone(x)) * square).fold(0.0, f64::max)
}

#[test]
fn the_ridge_is_as_high_as_was_asked() {
    let mut chance = Chance(3);
    for _ in 0..40 {
        let radius = chance.between(0.5, 3.0);
        let mill = FlatMill { radius, off: if chance.next() < 0.5 { radius } else { chance.between(0.0, radius) } };
        let (slope, at, ridge) = (chance.between(1.0, 75.0), chance.between(0.5, 8.0), chance.between(0.005, 0.05));
        let Some(along) = mill.advance(slope, at, ridge, 1.27) else {
            let least = stands(mill, slope, at, 0.001);
            assert!(least > ridge, "{mill:?}, {slope} degrees at {at}: {least} stands, and no way was given");
            continue;
        };
        let stands = stands(mill, slope, at, along);
        assert!(stands <= ridge + 0.0005, "{mill:?}, {slope} degrees at {at}: {stands} over {ridge}");
        if along < 1.269 && along < 2.0 * radius / slope.to_radians().cos() - 1e-3 {
            assert!(stands >= ridge - 0.0005, "{mill:?}, {slope} degrees at {at}: {stands}, {ridge} was allowed");
        }
    }
}

/// With its middle over the axis the mill leaves a stair.
#[test]
fn over_the_axis_it_is_a_stair() {
    let mill = FlatMill { radius: R, off: 0.0 };
    for slope in [6.0f64, 20.0, 45.0, 70.0] {
        for radius in [1.5, 4.0, 10.0] {
            let (steep, square) = slope.to_radians().sin_cos();
            let along = mill.advance(slope, radius, 0.02, 1.27).unwrap();
            assert!((along - 0.02 / (steep * square)).abs() < 1e-4, "{slope} degrees: {along}");
        }
    }
}

#[test]
fn the_numbers_with_the_rim_over_the_axis() {
    let mill = FlatMill { radius: R, off: R };
    for (slope, along) in [(6.0, 0.644), (20.0, 0.315), (45.0, 0.193)] {
        let found = mill.advance(slope, 4.0, 0.02, 1.27).unwrap();
        println!("{slope}: {found}, by samples {}", stands(mill, slope, 4.0, found));
        assert!((found - along).abs() < 0.003, "{slope} degrees: {found}, not {along}");
    }
}

/// What is said of a slope between two radii: its ends have the shortest way.
#[test]
fn between_two_radii_the_way_is_no_shorter_than_at_both() {
    for (radius, off) in [(R, R), (R, 0.8), (0.5, 0.5), (3.0, 3.0)] {
        let mill = FlatMill { radius, off };
        for slope in [3.0, 12.0, 30.0, 45.0, 60.0, 80.0] {
            let ways: Vec<f64> = (1..60).map(|i| mill.advance(slope, i as f64 * 0.2, 0.02, 1.27).unwrap_or(0.0)).collect();
            let longest = ways.iter().enumerate().fold(0, |most, (i, way)| if *way > ways[most] { i } else { most });
            assert!(ways[..=longest].is_sorted_by(|a, b| *a <= b + 1e-4), "{mill:?} at {slope}: {ways:?}");
            assert!(ways[longest..].is_sorted_by(|a, b| *b <= a + 1e-4), "{mill:?} at {slope}: {ways:?}");
        }
    }
}

#[test]
fn the_ends_of_the_range() {
    let mill = FlatMill { radius: R, off: R };
    assert_eq!(mill.advance(0.0, 4.0, 0.02, 1.27), Some(1.27), "a cylinder goes by the stepover");
    assert_eq!(FlatMill { radius: R, off: 0.0 }.advance(0.0, 4.0, 0.02, 1.27), Some(1.27));
    assert_eq!(mill.advance(90.0, 4.0, 0.02, 1.27), Some(1.27), "a wall is cut by the side");
    assert_eq!(mill.advance(-20.0, 4.0, 0.02, 1.27), mill.advance(20.0, 4.0, 0.02, 1.27));
    assert!(mill.advance(0.0, 4.0, 0.02, 9.0).unwrap() <= 2.0 * R, "never further than the mill is wide");
    assert!(mill.advance(45.0, 4.0, 0.0, 1.27).unwrap() > 0.0);
    // The tip of a dome: only with the middle over the axis.
    assert_eq!(mill.advance(80.0, 0.5, 0.02, 1.27), None);
    assert!(FlatMill { radius: R, off: 0.0 }.advance(80.0, 0.0, 0.02, 1.27).unwrap() > 0.1);
}
