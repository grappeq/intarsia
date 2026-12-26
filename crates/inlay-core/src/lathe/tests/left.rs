use super::shapes::{any_profile, test_part, turned, Chance};
use crate::lathe::{left_over, what_is_left, FlatMill, Outline, Pass};

const R: f64 = 1.5875;

fn part() -> Outline {
    Outline::of(&turned(&test_part(), 60))
}

fn pass(radius: f64, off: f64, from: f64, to: f64) -> Pass {
    Pass { mill: FlatMill { radius, off }, from, to }
}

/// What a way leaves at `x`, by many middles along it and every point of it.
#[test]
fn what_is_left_is_the_least_that_any_middle_leaves() {
    let mut outlines = vec![part()];
    outlines.extend((20..26).map(|seed| Outline::of(&turned(&any_profile(&mut Chance(seed)), 16))));
    for (n, outline) in outlines.iter().enumerate() {
        let (start, end) = outline.ends().unwrap();
        let bar = Outline::bar(start - 3.0, end + 3.0, 7.0);
        for (radius, off) in [(R, 0.0), (R, R), (R, 0.7), (0.5, 0.5), (1.0, 1.8)] {
            let mill = FlatMill { radius, off };
            let (from, to) = (start + 2.0, end - 1.0);
            let way = mill.lowest_along(outline, from, to);
            let left = mill.left_along(&way, &bar);
            let points: Vec<f64> = way.points().iter().map(|p| p[0]).collect();
            let mut chance = Chance(n as u64);
            for _ in 0..150 {
                let x = chance.between(start - 3.0, end + 3.0);
                let middles = (0..=8000).map(|i| x - radius + radius * i as f64 / 4000.0).chain(points.iter().copied());
                let slow = middles.filter_map(|c| mill.leaves(way.at(c)?, x - c)).fold(7.0, f64::min);
                let fast = left.at(x);
                assert!(fast <= slow + 0.004, "{n} {mill:?} at {x}: {fast} left, {slow} by hand");
                // The samples may miss a little of the least.
                assert!(fast >= slow - 0.003, "{n} {mill:?} at {x}: {fast} said, but {slow} is left");
                assert!(fast >= outline.at(x) - 0.006, "{n} {mill:?} at {x}: cut into the part");
            }
        }
    }
}

#[test]
fn the_middle_over_the_axis_leaves_the_narrow_groove_and_the_foot_of_the_cone() {
    let part = part();
    let bar = Outline::bar(-3.0, 58.0, 7.0);
    let wide = pass(R, 0.0, -3.0, 60.0);
    let left = left_over(&part, &what_is_left(&part, &bar, &[wide]));
    let [groove, foot] = left[..] else { panic!("{left:?}") };
    assert!((groove.from - 31.0).abs() < 1e-5 && (groove.wide() - 2.0).abs() < 1e-5, "{groove:?}");
    assert!((groove.deep - 1.5).abs() < 0.005, "{groove:?}");
    // The cone rises away from its wall by 0.25 a mm: a flat tip rests on it a mill's
    // width from the wall.
    assert!((foot.from - 38.0).abs() < 1e-5 && (foot.deep - 0.25 * 2.0 * R).abs() < 0.005, "{foot:?}");
    // A second mill of 2 across takes the groove, and some of the foot.
    let left = left_over(&part, &what_is_left(&part, &bar, &[wide, pass(1.0, 0.0, 30.0, 40.0)]));
    let [foot] = left[..] else { panic!("{left:?}") };
    assert!((foot.from - 38.0).abs() < 1e-5 && (foot.deep - 0.5).abs() < 0.005, "{foot:?}");
}

/// The rim over the axis leaves every inner corner to rise, until the slide.
#[test]
fn the_rim_over_the_axis_leaves_the_corners_until_the_slide() {
    let part = Outline::of(&turned(&[[0.0, 6.0], [8.0, 6.0], [8.0, 4.0], [18.0, 4.0]], 60));
    let bar = Outline::bar(0.0, 18.0, 7.0);
    let rim = pass(R, R, -3.0, 20.0);
    let left = left_over(&part, &what_is_left(&part, &bar, &[rim]));
    let [corner] = left[..] else { panic!("{left:?}") };
    assert!((corner.from - 8.0).abs() < 1e-6 && (corner.deep - 0.30).abs() < 0.01, "{corner:?}");
    let slide = pass(R, 0.0, 8.0 + R, 8.0 + R);
    let left = left_over(&part, &what_is_left(&part, &bar, &[rim, slide]));
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn a_bar_the_mill_does_not_come_to_stays() {
    let part = Outline::of(&turned(&[[0.0, 5.0], [30.0, 5.0]], 60));
    let bar = Outline::bar(-2.0, 30.0, 7.0);
    let left = what_is_left(&part, &bar, &[pass(R, 0.0, 10.0, 12.0)]);
    assert_eq!([-1.0, 8.4, 13.6, 29.0].map(|x| left.at(x)), [7.0; 4]);
    assert_eq!([8.5, 11.0, 13.5].map(|x| left.at(x)), [5.0; 3]);
    let over = left_over(&part, &left);
    assert_eq!(over.len(), 2, "{over:?}");
    assert!((over[0].from + 2.0).abs() < 1e-9 && (over[0].to - (10.0 - R)).abs() < 1e-5 && over[0].deep == 7.0, "{over:?}");
    assert_eq!(what_is_left(&part, &bar, &[]), bar);
    assert_eq!(what_is_left(&part, &Outline::default(), &[pass(R, 0.0, 10.0, 12.0)]), Outline::default());
}

/// Past the free end the mill goes down to the axis and takes all of the bar.
#[test]
fn past_a_free_end_nothing_is_left() {
    let part = part();
    let left = what_is_left(&part, &Outline::bar(0.0, 70.0, 7.0), &[pass(R, R, 40.0, 72.0)]);
    assert!(left.at(65.0) < 1e-3, "{}", left.at(65.0));
}

/// A cut ends at a wall but for the last digit: what lies between them is not left.
#[test]
fn a_wall_the_last_digit_beside_a_cut_leaves_nothing() {
    let part = Outline::bar(0.0, 10.0, 6.0).with(&Outline::bar(10.0, 20.0, 4.0));
    let left = Outline::bar(0.0, 10.0 + 4e-15, 6.0).with(&Outline::bar(10.0, 12.0, 4.06)).with(&Outline::bar(12.0, 20.0, 4.0));
    let over = left_over(&part, &left);
    assert!(over.len() == 1 && (over[0].deep - 0.06).abs() < 1e-9 && (over[0].wide() - 2.0).abs() < 1e-6, "{over:?}");
}
