use super::*;
use crate::against::ModelMap;
use crate::geom::fixtures::rect;
use crate::model::fixtures::{band, cap, hill, moved};

const THICK: f64 = 10.0;

fn grid() -> Grid {
    Grid::of_stock(30.0, 20.0)
}

fn map(part: &[Triangle]) -> ModelMap {
    ModelMap::of_placed(part, grid(), THICK, String::new())
}

/// The highest a part's triangles stand over a rectangle, by a fine walk over
/// each: a little under the truth.
fn walked(part: &[Triangle], [x0, y0, x1, y1]: [f64; 4]) -> f64 {
    const N: usize = 60;
    let mut most = f64::NEG_INFINITY;
    for [a, b, c] in part {
        for i in 0..=N {
            for j in 0..=N - i {
                let (u, v) = (i as f64 / N as f64, j as f64 / N as f64);
                let [x, y, z] = [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * u + (c[k] - a[k]) * v);
                if x >= x0 && x <= x1 && y >= y0 && y <= y1 {
                    most = most.max(z - THICK);
                }
            }
        }
    }
    most
}

/// Over rectangles anywhere on a hill: never lower than it stands there, and no
/// higher than it stands within three tiles of them.
#[test]
fn what_is_read_is_never_lower_than_the_part_nor_of_far_beyond() {
    let part = moved(&hill(16.0, 9), [6.02, 1.97, 0.0]);
    let (map, wide) = (map(&part), 3.0 * TILE as f64 * grid().cell);
    for rect in [[6.0, 2.0, 9.3, 4.1], [12.01, 3.33, 12.02, 3.34], [15.0, 9.0, 21.0, 17.9], [0.0, 0.0, 30.0, 20.0], [21.5, 1.0, 29.0, 19.0]] {
        let got = map.highest_in(rect).unwrap();
        let [x0, y0, x1, y1] = rect;
        assert!(got >= walked(&part, rect) - 1e-5, "{rect:?}: {got}");
        // By a hair of the walk's own steps.
        assert!(got <= walked(&part, [x0 - wide, y0 - wide, x1 + wide, y1 + wide]) + 0.05, "{rect:?}: {got}");
    }
    assert_eq!(map.highest_in([0.0, 0.0, 5.0, 20.0]), None, "beside it there is nothing");
}

/// The part's edge past the last centre it covers, and a corner of a slope
/// between centres, count.
#[test]
fn what_lies_between_the_centres_counts() {
    // A slope that rises 1 a mm to an edge at x 12.02: the last centre is 11.975.
    let part: Vec<Triangle> = [[[5.0, 5.0, 1.0], [12.02, 5.0, 8.02], [12.02, 9.0, 8.02]], [[5.0, 5.0, 1.0], [12.02, 9.0, 8.02], [5.0, 9.0, 1.0]]].into();
    let map = map(&part);
    assert_eq!(grid().cell, 0.05);
    let by_centres = map.cells().filter_map(|(_, _, cell)| cell.top).fold(f32::NEG_INFINITY, f32::max);
    assert!(f64::from(by_centres) < 8.0 - THICK);
    assert!((map.highest_in([0.0, 0.0, 30.0, 20.0]).unwrap() - (8.02 - THICK)).abs() < 1e-5);
    // A long triangle askew is not counted where only its box reaches.
    let askew: Vec<Triangle> = vec![[[5.0, 5.0, 4.0], [20.0, 15.0, 4.0], [20.0, 15.3, 4.0]]];
    assert_eq!(self::map(&askew).highest_in([16.0, 5.0, 19.0, 9.0]), None);
}

/// Upside down, the highest is the underside's: with a foot narrower than a
/// cell under it, and with an underside that is flat.
#[test]
fn seen_from_underneath_it_is_the_underside_that_stands() {
    let plate = [cap(&rect(4.0, 4.0, 14.0, 12.0), 7.0), cap(&rect(4.0, 4.0, 14.0, 12.0), 3.0)].concat();
    let foot = band(&rect(8.985, 6.0, 9.015, 9.0), 1.5, &rect(8.985, 6.0, 9.015, 9.0), 3.0);
    let footed = [plate.clone(), foot, cap(&rect(8.985, 6.0, 9.015, 9.0), 1.5)].concat();
    for (part, low) in [(plate, 3.0), (footed, 1.5)] {
        let own = map(&part);
        let Window { x0, y0, w, h } = own.window();
        // Mirrored along X on the same grid, which is even.
        let to = Window { x0: grid().nx - x0 - w, y0, w, h };
        let seen = own.seen("over".into(), grid(), to, |x, y| (grid().nx - 1 - x, y), true, THICK as f32);
        assert!((seen.highest_in([0.0, 0.0, 30.0, 20.0]).unwrap() + low).abs() < 1e-5, "{low}");
        // Turned over again it is as it was.
        let back = seen.seen("back".into(), grid(), own.window(), |x, y| (grid().nx - 1 - x, y), true, THICK as f32);
        assert!((back.highest_in([0.0, 0.0, 30.0, 20.0]).unwrap() + 3.0).abs() < 1e-5);
        assert_eq!(seen.highest_in([4.0, 4.0, 14.0, 12.0]), None);
    }
}
