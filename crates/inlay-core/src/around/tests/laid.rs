//! The bar uncut.

use super::*;

#[test]
fn a_round_bar_stands_at_its_radius_everywhere() {
    let stock = Around::uncut(ROUND, 100.0, 0.1);
    assert_eq!((stock.map().nx, stock.map().start), (1000, [0.0; 2]));
    assert!(stock.map().z.iter().all(|z| *z == 0.0));
    assert_eq!(stock.distance(50.0, 123.4), Some(10.0));
}

/// Half its width up at 0, half its depth at the back, half its diagonal at a
/// corner, and along each line where the line leaves the section.
#[test]
fn a_rectangular_bar_stands_where_each_line_leaves_its_section() {
    let stock = Around::uncut(FLAT_BAR, 12.0, 0.1);
    for (degrees, out) in [(0.0, 4.5), (90.0, 10.0), (180.0, 4.5), (270.0, 10.0)] {
        assert!((stock.distance(3.0, degrees).unwrap() - out).abs() < 1e-5, "{degrees}");
    }
    for row in 0..stock.map().ny {
        let (s, c) = stock.direction(row).to_radians().sin_cos();
        let out = (10.0 / s.abs()).min(4.5 / c.abs());
        assert!((stock.at(7, row) - out).abs() < 1e-5, "{}", stock.direction(row));
    }
    let most = (0..stock.map().ny).map(|row| stock.at(0, row)).fold(0.0, f64::max);
    assert!(most <= stock.sweeps() + 1e-6 && most > stock.sweeps() - 0.1);
}

/// No longer than a cell at the circle swept, and no more of them than that
/// takes; the quarter directions are rows of their own.
#[test]
fn the_steps_round_are_a_multiple_of_four_and_no_longer_than_a_cell() {
    for (diameter, cell) in [(20.0, 0.1), (92.0, 0.1), (13.7, 0.23), (0.4, 0.5), (6.0, 0.05)] {
        let stock = Around::uncut(Shape::Round { diameter }, 5.0, cell);
        let rows = stock.map().ny;
        let step = |rows: usize| std::f64::consts::PI * diameter / rows as f64;
        assert_eq!(rows % 4, 0);
        assert!(step(rows) <= cell + 1e-9 && (rows == 4 || step(rows - 4) > cell), "{diameter} {cell}: {rows}");
        for quarter in 0..4 {
            assert_eq!(stock.direction(quarter * rows / 4), 90.0 * quarter as f64);
        }
    }
    assert_eq!(Around::uncut(Shape::Round { diameter: 92.0 }, 5.0, 0.1).map().ny, 2892);
}

#[test]
fn a_place_is_read_at_the_line_nearest_to_it() {
    let mut stock = Around::uncut(ROUND, 10.0, 0.5);
    let rows = stock.map().ny;
    let step = 360.0 / rows as f64;
    stock.map.z[3 * stock.map.nx + 7] = -4.0;
    for (along, degrees, out) in [(3.75, 3.0, 6.0), (3.51, 3.4, 6.0), (3.99, 2.6, 6.0), (3.75, 3.6, 10.0), (3.49, 3.0, 10.0), (4.01, 3.0, 10.0)] {
        for turns in [-720.0, 0.0, 360.0] {
            assert_eq!(stock.distance(along, degrees * step + turns), Some(out), "{along} {degrees}");
        }
    }
    assert_eq!(stock.row(-0.4 * step), 0);
    assert_eq!(stock.row(-0.6 * step), rows - 1);
    assert_eq!((stock.distance(-0.01, 0.0), stock.distance(10.01, 0.0)), (None, None));
}

/// Along X the cells are those of a view of the same bar.
#[test]
fn along_the_bar_it_has_the_cells_every_view_has() {
    for (len, cell) in [(60.04, 0.13), (12.0, 0.1), (7.77, 0.5)] {
        let bar = crate::views::walk::Bar { len, cell, section: FLAT_BAR };
        let (view, stock) = (bar.fresh(37.0).map, Around::uncut(FLAT_BAR, len, cell));
        assert_eq!((view.nx, view.cell, view.start[0]), (stock.map().nx, stock.map().cell, stock.map().start[0]));
    }
}
