//! What is left on a part seen round: how thick, where, and how much, against
//! what the shapes come to by hand.

use super::part::{prism, round};
use super::*;
use crate::model::Triangle;

const CELL: f64 = 0.1;

/// The bar 30 long and what is left on `part` where it stands to `stands(x, degrees)`.
fn left(part: &[Triangle], stands: impl Fn(f64, f64) -> f64) -> Option<RoundLeft> {
    let like = Around::uncut(ROUND, 30.0, CELL);
    let map = like.map();
    let z = (0..map.z.len()).map(|k| (stands(map.centre(k % map.nx, 0)[0], like.direction(k / map.nx)) - like.sweeps()) as f32).collect();
    let [least, most] = both_lines_of(part, &like);
    left_on([&least, &most], &like.with(z, like.corners.clone()), 0.05)
}

/// A section round of 5 with a flat `flat` from the axis, square to `middle` degrees.
fn flatted(middle: f64, flat: f64) -> Vec<[f64; 2]> {
    let half = (flat / 5.0).acos();
    (0..=400).map(|k| middle.to_radians() + half + (std::f64::consts::TAU - 2.0 * half) * f64::from(k) / 400.0).map(|a| [5.0 * a.sin(), 5.0 * a.cos()]).collect()
}

/// A round part with half a millimetre on it from 10 to 12: that and no more, though the
/// bar stands whole to both sides of the part, but for a neck of 1 beside one end.
#[test]
fn the_rest_of_the_bar_and_a_neck_are_not_left_on_a_part() {
    let part = prism(&round(5.0), [6.04, 21.57]);
    let at = |x: f64| if (10.0..12.0).contains(&x) { 5.5 } else if (6.0..21.6).contains(&x) { 5.0 } else if x > 21.6 { 1.0 } else { ROUND.swept() / 2.0 };
    let RoundLeft { over_outline: Some(over), for_other_steps: None } = left(&part, |x, _| at(x)).unwrap() else { panic!("in one") };
    assert!((over.most - 0.5).abs() < 1e-3 && (over.along - 11.0).abs() < 0.1, "{over:?}");
    let volume = std::f64::consts::PI * (5.5 * 5.5 - 25.0) * 2.0;
    assert!((over.volume - volume).abs() < 0.01 * volume && (over.area - std::f64::consts::TAU * 5.0 * 2.0).abs() < 0.7, "{over:?} {volume}");
    // Turned to size nothing is, nor with less than the smallest said on it.
    assert_eq!(left(&part, |x, _| at(x).min(5.0)), None);
    assert_eq!(left(&part, |x, _| if x > 5.0 { at(x).min(5.04) } else { 8.0 }), None);
}

/// A part with a flat at no quarter turn, turned round: what stands over the flat is for
/// other steps, and none of it is said of the turning. With some left on all of it, each is
/// said apart.
#[test]
fn what_stands_over_a_flat_is_for_other_steps() {
    for middle in [75.0, 311.25] {
        let part = prism(&flatted(middle, 3.5), [4.0, 20.0]);
        let RoundLeft { over_outline: None, for_other_steps: Some(under) } = left(&part, |_, _| 5.0).unwrap() else { panic!("{middle}") };
        assert!((under.most - 1.5).abs() < 0.02 && ((under.round - middle + 180.0).rem_euclid(360.0) - 180.0).abs() < 1.0, "{middle}: {under:?}");
        // The segment of a circle, less the two ends' cells and what is too thin to say.
        let half = (3.5f64 / 5.0).acos();
        let volume = 25.0 * (half - half.sin() * half.cos()) * 15.8;
        assert!(under.volume < volume && under.volume > 0.95 * volume, "{middle}: {under:?} {volume}");

        let both = left(&part, |_, _| 5.3).unwrap();
        let (over, still) = (both.over_outline.unwrap(), both.for_other_steps.unwrap());
        assert_eq!(still, under);
        let ring = std::f64::consts::PI * (5.3 * 5.3 - 25.0) * 15.8;
        assert!((over.most - 0.3).abs() < 1e-3 && (over.volume - ring).abs() < 0.01 * ring, "{over:?} {ring}");
    }
}

/// Where the flat is cut nothing is left of it, though each line beside its edge falls
/// between two places.
#[test]
fn a_part_cut_to_its_shape_has_nothing_left() {
    let (middle, flat) = (75.0f64, 3.5);
    let part = prism(&flatted(middle, flat), [4.0, 20.0]);
    let is = |_: f64, degrees: f64| {
        let away = (degrees - middle).to_radians().cos();
        if away > 0.0 { (flat / away).min(5.0) } else { 5.0 }
    };
    assert_eq!(left(&part, is), None);
}
