//! Two cuts from opposite sides at a slant, over a bar its cells do not divide:
//! where they meet nothing is left between them, and a wall that is there
//! stands.

use super::*;

/// The directions, half a turn apart.
const ONE: f64 = 37.0;
const OTHER: f64 = 217.0;

/// How far from the axis the slot reaches to each side, seen from `ONE`.
const SIDE: f64 = 6.0 * CELL;

/// A bar one cell long, neither side a whole number of cells.
fn uneven() -> Bar<Rectangle> {
    bar([CELL, 20.3 * CELL, 17.7 * CELL], CELL)
}

/// Floors to meet at, over `u` as seen from `ONE`: stepped, by whole cells and
/// parts of one, and sloped, gently and steeply.
fn floors() -> [(&'static str, fn(f64) -> f64); 4] {
    [
        ("stepped", |u| if u < -1.0 { 0.63 } else if u < 1.4 { -0.71 } else { 0.2 }),
        ("stepped within a box", |u| if u < 0.3 { 0.13 } else { 0.31 }),
        ("sloped", |u| 0.21 + 0.3 * u),
        ("steep", |u| 0.21 - 1.3 * u),
    ]
}

/// The slot cut from `ONE` down to its floor, and from `other` to `apart` past
/// it: short of it where that is less than nothing, a wall as thick.
fn slot(bar: &Bar<Rectangle>, other: f64, floor: fn(f64) -> f64, apart: f64) -> [View; 2] {
    [(ONE, 1.0), (other, -1.0)].map(|(angle, way)| {
        let mut view = bar.fresh(angle);
        let high = bar.section.half(angle)[1];
        for (j, z) in view.map.z.iter_mut().enumerate() {
            let u = way * (view.map.start[1] + (j as f64 + 0.5) * CELL);
            if u.abs() < SIDE {
                *z = z.min((way * floor(u) - apart / 2.0 - high) as f32);
            }
        }
        view
    })
}

/// The middles of the rows of the slot, seen from `ONE`.
fn rows(bar: &Bar<Rectangle>) -> Vec<f64> {
    let map = bar.fresh(ONE).map;
    (0..map.ny).map(|j| map.start[1] + (j as f64 + 0.5) * CELL).filter(|u| u.abs() < SIDE).collect()
}

/// They meet, or stop short of it by less than is taken as cut through: read
/// from any side, no skin is left where they do.
#[test]
fn a_skin_between_two_opposite_cuts_at_a_slant_is_gone() {
    let bar = uneven();
    for (name, floor) in floors() {
        for short in [0.0, 0.9e-4] {
            let views = slot(&bar, OTHER, floor, -short);
            // From both sides the slot is open.
            for up in [ONE, OTHER] {
                let (_, said) = walked(&bar, &views, up);
                let through = (-2.0 * bar.section.half(up)[1]) as f32;
                let open = said.map.z.iter().filter(|&&z| z == through).count();
                assert!(open >= rows(&bar).len(), "{name}, {short} short, read at {up}: {:?}", said.map.z);
            }
            no_skin(&bar, &views);
        }
    }
}

/// A wall between them stands from every side, in every row, however thin.
#[test]
fn a_wall_between_two_opposite_cuts_at_a_slant_stands() {
    let bar = uneven();
    for (name, floor) in floors() {
        for thick in [0.001, 0.01, CELL / 2.0] {
            let views = slot(&bar, OTHER, floor, -thick);
            let points: Vec<_> = rows(&bar).into_iter().map(|u| (seen(-ONE, [u, floor(u)]), 0)).collect();
            assert!(points.len() >= 11, "{name}");
            for up in round().chain([ONE]) {
                covers(&bar, &views, up, &points);
            }
        }
    }
}

/// A tenth of a degree from opposite the rows no longer meet: still never less
/// than stands, whether the cuts cross, meet or leave a wall.
#[test]
fn nearly_opposite_cuts_are_never_said_less_than_stands() {
    let bar = uneven();
    for (name, floor) in floors() {
        for apart in [0.3, 0.0, -0.9e-4, -0.01, -CELL / 2.0] {
            let views = slot(&bar, 216.9, floor, apart);
            let material = Material::of(&bar, &views);
            let near = rows(&bar).into_iter().flat_map(|u| [-0.4, -0.1, 0.0, 0.3].map(|a| (seen(-ONE, [u + a * CELL, floor(u)]), 0)));
            let points: Vec<_> = near.filter(|&(at, x)| material.stands(at, x)).collect();
            assert!(apart > -0.01 || !points.is_empty(), "{name}, {apart}");
            for up in round().chain([ONE, 216.9]) {
                let (before, said) = walked(&bar, &views, up);
                let held = hold(&bar, &views, &before, &said, 16, false);
                assert!(held.points > 10_000, "{} points", held.points);
                assert_eq!(held.less, 0, "{name}, {apart} apart, read at {up}");
                covers(&bar, &views, up, &points);
            }
        }
    }
}
