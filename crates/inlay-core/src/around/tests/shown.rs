//! The bar seen round as it is drawn: thinned, and against the part.

use super::part::{prism, round};
use super::*;
use crate::around::shown::{Shown, MOST_SHOWN};
use crate::model::Triangle;

const CELL: f64 = 0.1;
const SQUARE: Shape = Shape::Rectangular { deep: 15.0, thick: 11.0 };

fn bar(shape: Shape, stands: impl Fn(f64, f64) -> f64) -> Around {
    let like = Around::uncut(shape, 30.0, CELL);
    let map = like.map();
    let z = (0..map.z.len()).map(|k| (stands(map.centre(k % map.nx, 0)[0], like.direction(k / map.nx)) - like.sweeps()) as f32).collect();
    like.with(z, like.corners.clone())
}

fn against(part: &[Triangle], now: &Around, most: usize) -> Shown {
    let [least, all] = both_lines_of(part, now);
    Shown::within(now, Some(&[[&least, &all]]), 0.05, most)
}

/// The number shown for a place, and where the column and the row shown have it.
fn at(shown: &Shown, all: &[f32], along: f64, degrees: f64) -> f32 {
    let column = ((along - shown.start) / shown.cell) as usize;
    let row = (degrees * shown.rows as f64 / 360.0).round() as usize % shown.rows;
    all[row * shown.columns + column]
}

/// A section round of `r` with a flat `flat` from the axis, square to `middle` degrees.
fn flatted(middle: f64, r: f64, flat: f64) -> impl Fn(f64) -> f64 {
    move |degrees| {
        let c = (degrees - middle).to_radians().cos();
        if c > flat / r { flat / c } else { r }
    }
}

/// With few enough numbers nothing is thinned: each is the stock's own.
#[test]
fn a_small_bar_is_shown_line_by_line() {
    let now = bar(ROUND, |x, degrees| if x > 25.0 { 0.0 } else { 3.0 + x / 10.0 + degrees / 400.0 });
    let shown = Shown::of(&now, None, 0.05);
    assert_eq!((shown.columns, shown.rows, shown.cell, shown.start, shown.reaches), (now.map().nx, now.map().ny, CELL, 0.0, now.sweeps()));
    for (k, radius) in shown.radii.iter().enumerate() {
        assert_eq!(*radius, now.at(k % shown.columns, k / shown.columns) as f32);
    }
    assert!(shown.radii.contains(&0.0) && shown.against.is_empty());
}

/// However long and thick the bar, no more numbers than may be, with every quarter turn a
/// row of its own; and each as far out as anything in its block, no further than the
/// block's own furthest.
#[test]
fn a_thinned_bar_stands_as_far_out_as_its_lines_do() {
    let stands = |x: f64, degrees: f64| 4.0 + (x * 1.7).sin() + flatted(75.0, 3.0, 2.0)(degrees);
    for shape in [ROUND, SQUARE] {
        let now = bar(shape, stands);
        for most in [40, 1000, 7001, 60_000] {
            let shown = Shown::within(&now, None, 0.05, most);
            assert!(shown.columns * shown.rows <= most && shown.rows % 4 == 0 && shown.radii.len() == shown.columns * shown.rows, "{most}: {} {}", shown.columns, shown.rows);
            let mut furthest = vec![0.0f32; shown.radii.len()];
            for row in 0..now.rows() {
                for i in 0..now.map().nx {
                    let radius = if row < now.map().ny { now.at(i, row) } else { now.sweeps() } as f32;
                    let column = ((now.map().centre(i, 0)[0] - shown.start) / shown.cell) as usize;
                    let near = (now.direction(row) * shown.rows as f64 / 360.0).round() as usize % shown.rows;
                    furthest[near * shown.columns + column] = furthest[near * shown.columns + column].max(radius);
                }
            }
            assert_eq!(shown.radii, furthest, "{most}");
        }
    }
    let long = Around::uncut(ROUND, 3000.0, 0.05);
    let shown = Shown::of(&long, None, 0.05);
    assert!(shown.columns * shown.rows <= MOST_SHOWN && shown.columns * shown.rows > MOST_SHOWN / 4, "{} by {}", shown.columns, shown.rows);
}

/// Turned to a part with shoulders that fall between two lines and inside a cell, and a
/// flat at no quarter turn cut to size: neither colour anywhere, thinned or not. Past its
/// ends nothing is said.
#[test]
fn a_part_cut_to_size_shows_neither_colour() {
    for (low, middle, step) in [(6.0, 75.0, 12.0), (6.04, 311.25, 12.03), (6.09, 28.6, 12.05)] {
        let flat: Vec<[f64; 2]> = (0..=720).map(|k| f64::from(k) / 2.0).map(|d| (d.to_radians(), flatted(middle, 5.0, 3.5)(d))).map(|(a, r)| [r * a.sin(), r * a.cos()]).collect();
        let mut part = prism(&flat, [low, step]);
        part.extend(prism(&round(4.0), [step, 21.57]));
        let now = bar(ROUND, |x, degrees| if x + CELL / 2.0 < low { 8.0 } else if x - CELL / 2.0 < step { flatted(middle, 5.0, 3.5)(degrees) } else if x - CELL / 2.0 < 21.57 { 4.0 } else { 1.0 });
        for most in [900, MOST_SHOWN] {
            let shown = against(&part, &now, most);
            assert!(shown.against.iter().all(|d| d.is_nan() || *d == 0.0), "{low} {most}: {:?}", shown.against.iter().filter(|d| !d.is_nan()).fold([0.0f32; 2], |[a, b], d| [a.min(*d), b.max(*d)]));
            assert!(at(&shown, &shown.against, 15.0, 200.0) == 0.0 && at(&shown, &shown.against, 2.0, 200.0).is_nan() && at(&shown, &shown.against, 25.0, 10.0).is_nan());
        }
    }
}

/// What is left on a part and a cut into it, each where it is round the bar and as deep as
/// it is, and as the check says them. One line cut thin beside a thick rest is not lost.
#[test]
fn a_thin_cut_is_shown_beside_a_thick_rest() {
    let part = prism(&round(5.0), [6.04, 21.57]);
    let near = |a: f64, b: f64, by: f64| (a - b).abs() < by;
    let now = bar(ROUND, |x, degrees| if near(x, 10.05, 0.01) && near(degrees, 75.0, 0.5) { 4.9 } else if x > 9.0 && x < 14.0 && near(degrees, 75.0, 60.0) { 7.0 } else { 5.0 });
    for most in [900, 20_000, MOST_SHOWN] {
        let shown = against(&part, &now, most);
        let cut = at(&shown, &shown.against, 10.05, 75.0);
        assert!((cut + 0.1).abs() < 2e-3, "{most}: {cut}");
        assert_eq!(shown.against.iter().filter(|d| **d < 0.0).count(), if most == MOST_SHOWN { shown.against.iter().filter(|d| **d < -0.09).count() } else { 1 });
        assert!((at(&shown, &shown.against, 12.0, 100.0) - 2.0).abs() < 2e-3);
        assert_eq!(at(&shown, &shown.against, 12.0, 285.0), 0.0);
    }
    let [least, all] = both_lines_of(&part, &now);
    assert!(left_on([&least, &all], &now, 0.05).is_some() && cut_into(&least, &vec![0.0; least.len()], &now, 0.05).is_some());
    // Under the smallest said, neither.
    let fine = bar(ROUND, |x, _| if x < 12.0 { 5.04 } else { 4.96 });
    assert!(left_on([&least, &all], &fine, 0.05).is_none() && against(&part, &fine, 900).against.iter().all(|d| d.is_nan() || *d == 0.0));
}

/// Of two parts in one bar each is held against its own lines; with the lines of none at
/// hand no number is said, and with no part checked there are none.
#[test]
fn each_part_is_shown_where_it_is() {
    let parts = [prism(&round(5.0), [3.0, 10.0]), prism(&round(3.0), [15.0, 25.0])];
    let now = bar(ROUND, |_, _| 4.0);
    let lines = parts.map(|part| both_lines_of(&part, &now));
    let lines: Vec<[&[f32]; 2]> = lines.iter().map(|[least, most]| [&least[..], &most[..]]).collect();
    let shown = Shown::of(&now, Some(&lines), 0.05);
    let at = |along: f64| at(&shown, &shown.against, along, 200.0);
    assert!((at(6.0) + 1.0).abs() < 1e-3 && (at(20.0) - 1.0).abs() < 1e-3 && at(12.5).is_nan());
    let none = Shown::of(&now, Some(&[]), 0.05);
    assert!(none.against.len() == none.radii.len() && none.against.iter().all(|d| d.is_nan()));
    assert_eq!(none, none.clone());
    assert_ne!(none, shown);
}
