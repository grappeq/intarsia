//! How thick a bar is across its thinnest, held against a slow reckoning: every way
//! two jaws can be turned, a hundredth of a degree apart.

use crate::around::Around;
use crate::views::Shape;

const ROUND: Shape = Shape::Round { diameter: 14.0 };

/// A bar whose lines reach as far as `reaches` says of a direction, degrees.
fn of(shape: Shape, cell: f64, reaches: &dyn Fn(f64) -> f64) -> Around {
    let bar = Around::uncut(shape, 1.0, cell);
    let (nx, ny) = (bar.map().nx, bar.map().ny);
    let number = |row: usize| (reaches(bar.direction(row)).min(bar.sweeps()) - bar.sweeps()) as f32;
    let z = (0..nx * ny).map(|at| number(at / nx)).collect();
    let corners = (0..bar.corners().len()).map(|at| number(ny + at / nx)).collect();
    bar.with(z, corners)
}

fn slow(reaches: &dyn Fn(f64) -> f64, ends: usize) -> f64 {
    let points: Vec<[f64; 2]> = (0..ends).map(|k| k as f64 * 360.0 / ends as f64).map(|d| [reaches(d) * d.to_radians().sin(), reaches(d) * d.to_radians().cos()]).collect();
    let wide = |d: f64| {
        let (s, c) = d.to_radians().sin_cos();
        let all = points.iter().map(|[y, z]| y * s + z * c);
        all.clone().fold(f64::NEG_INFINITY, f64::max) - all.fold(f64::INFINITY, f64::min)
    };
    (0..18_000).map(|k| wide(f64::from(k) / 100.0)).fold(f64::INFINITY, f64::min)
}

/// What stands within `sides`, each so far from the axis square to a direction, in a
/// round of 7.
fn within(sides: &'static [[f64; 2]]) -> impl Fn(f64) -> f64 {
    move |degrees| {
        let far = |[at, off]: &[f64; 2]| {
            let away = (degrees - at).to_radians().cos();
            if away > 1e-9 { off / away } else { f64::INFINITY }
        };
        sides.iter().map(far).fold(7.0, f64::min)
    }
}

#[test]
fn a_bar_is_as_thick_as_two_jaws_find_it() {
    // A slab about the axis and one on one side of it, half a round, a triangle, a
    // square and two flats that lean to one another, none square to the first line.
    let sections: [(&'static [[f64; 2]], f64); 6] = [
        (&[[37.3, 0.03], [217.3, 0.05]], 0.08),
        (&[[37.3, 0.4], [217.3, 0.0]], 0.4),
        (&[[101.7, 0.0]], 7.0),
        (&[[11.0, 0.4], [131.0, 0.4], [251.0, 0.4]], 1.2),
        (&[[28.6, 0.5], [118.6, 0.5], [208.6, 0.5], [298.6, 0.5]], 1.0),
        (&[[20.0, 0.3], [170.0, 0.2]], f64::NAN),
    ];
    for (sides, known) in sections {
        let reaches = within(sides);
        let is = slow(&reaches, 3600);
        assert!(known.is_nan() || (is - known).abs() < 0.01, "{sides:?}: {is}");
        for cell in [0.05, 0.1, 0.37] {
            let bar = of(ROUND, cell, &reaches);
            let found = bar.thinner(ROUND, &[], &[(0, is + 0.02), (0, is * (1.0 - 0.3 * cell) - 0.02)]);
            assert!((found[0].unwrap() - is).abs() < 0.01 + 0.3 * cell * is && found[1].is_none(), "{sides:?} on {cell}: {found:?}, {is}");
        }
    }
}

#[test]
fn a_neck_is_as_thick_as_it_is_turned() {
    for cell in [0.05, 0.1, 0.4] {
        for radius in [0.0, 0.04, 1.0, 3.3] {
            let found = of(ROUND, cell, &|_| radius).thinner(ROUND, &[], &[(0, 2.0 * radius + 0.01), (0, 2.0 * radius - 0.005)]);
            assert!((found[0].unwrap() - 2.0 * radius).abs() < 0.003 && found[1].is_none(), "{radius} on {cell}: {found:?}");
        }
    }
    // A bar uncut, with its corners.
    let square = Shape::Rectangular { deep: 12.0, thick: 9.0 };
    let bar = Around::uncut(square, 1.0, 0.1);
    let found = bar.thinner(square, &[], &[(3, 9.05), (3, 8.99)]);
    assert!((found[0].unwrap() - 9.0).abs() < 0.001 && found[1].is_none(), "{found:?}");
}
