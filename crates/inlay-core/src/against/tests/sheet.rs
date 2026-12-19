//! A part's map, a shape's cells and the length of its outline on the stock
//! on a grid that does not start at the stock's corner, as a side after a
//! turn has it on the one sheet ([`crate::sheet`]): starting in from the
//! corner (e > 0) and short of it (e < 0). Each is held against the cells'
//! own centres, so that a start ignored, or taken off a number rather than
//! added to the centre, is seen.

use super::*;
use crate::geom::Region;

/// The starts the tests take: in from the corner, short of it, and at it.
const STARTS: [[f64; 2]; 3] = [[0.02, -0.02], [-0.0137, 0.0213], [0.0, 0.0]];

fn grid_from(start: [f64; 2]) -> Grid {
    Grid { cell: 0.05, nx: 400, ny: 300, start }
}

/// A rectangle as a part: a plate 4 thick, flat on both faces.
fn plate_at([x0, y0, x1, y1]: [f64; 4]) -> Vec<Triangle> {
    let ring = rect(x0, y0, x1, y1);
    let mut part = band(&ring, 4.0, &ring, 0.0);
    part.extend(cap(&ring, 4.0));
    part.extend(cap_down(&ring, 0.0));
    part
}

/// The first cell whose centre lies at or past `v` is the cell whose centre
/// `v` is, to the bit, and the first past it the next, whatever the start:
/// the centre is the one the cells are read at. Taking the start off `v`
/// instead, as was done, disagrees for some of them on some starts.
#[test]
fn the_first_cell_at_or_past_a_centre_is_that_cell() {
    let n = 4000;
    let mut disagree = Vec::new();
    for start in [0.02, -0.02, 0.0137, -0.0213, 0.0] {
        let mut taken_off = 0;
        for cell in [0.05, 0.06, 0.08] {
            for i in 0..n {
                let v = crate::sheet::middle(start, cell, i);
                assert_eq!(from(v, start, cell, n), i, "{start} {cell} {i}");
                assert_eq!(past(v, start, cell, n), i + 1, "{start} {cell} {i}");
                assert_eq!(from(v.next_up(), start, cell, n), i + 1, "{start} {cell} {i}");
                assert_eq!(past(v.next_down(), start, cell, n), i, "{start} {cell} {i}");
                taken_off += usize::from(from(v - start, 0.0, cell, n) != i || past(v - start, 0.0, cell, n) != i + 1);
            }
        }
        disagree.push((start, taken_off));
    }
    assert!(disagree.iter().all(|&(start, n)| start != 0.0 || n == 0), "{disagree:?}");
    assert!(disagree.iter().any(|&(_, n)| n > 0), "{disagree:?}");
}

/// The cells of a shape's mask are those whose centres lie in it.
#[test]
fn a_shapes_cells_are_those_whose_centres_lie_in_it() {
    let shapes = [Region::new(rect(1.01, 2.03, 6.99, 4.02)), Region::new(vec![[3.0, 3.01], [9.07, 5.0], [4.02, 11.03]])];
    for start in STARTS {
        let grid = grid_from(start);
        for shape in &shapes {
            let (window, mask) = region_mask(shape, grid).expect("cells");
            let mut found = 0;
            for iy in 0..grid.ny {
                for ix in 0..grid.nx {
                    let inside = shape.contains(grid.centre(ix, iy));
                    let (i, j) = (ix.wrapping_sub(window.x0), iy.wrapping_sub(window.y0));
                    let masked = i < window.w && j < window.h && mask[j * window.w + i];
                    assert_eq!(masked, inside, "{start:?} cell {ix}, {iy} at {:?}", grid.centre(ix, iy));
                    found += usize::from(inside);
                }
            }
            assert!(found > 100, "{start:?}");
        }
    }
}

/// A part's map holds the part at the cells whose centres lie on it, and
/// nothing at the others.
#[test]
fn a_part_lies_on_the_cells_whose_centres_lie_on_it() {
    let edges = [2.01, 3.03, 9.98, 7.02];
    let part = plate_at(edges);
    let on = |[x, y]: [f64; 2]| x > edges[0] && x < edges[2] && y > edges[1] && y < edges[3];
    for start in STARTS {
        let grid = grid_from(start);
        let map = ModelMap::of_placed(&part, grid, THICK, String::new());
        assert_eq!(map.grid(), grid);
        let mut found = 0;
        for iy in 0..grid.ny {
            for ix in 0..grid.nx {
                let top = map.at(ix, iy).top;
                assert_eq!(top.is_some(), on(grid.centre(ix, iy)), "{start:?} cell {ix}, {iy} at {:?}", grid.centre(ix, iy));
                found += usize::from(top.is_some());
                if let Some(top) = top {
                    assert_eq!(top, (4.0 - THICK) as f32);
                }
            }
        }
        assert!(found > 1000, "{start:?}");
    }
}

/// The length of an outline on the stock is that within the grid's cells,
/// from its start to its far edges.
#[test]
fn the_length_on_the_stock_is_within_the_grids_cells() {
    // Past the far edges: the grid ends at 20.04 by 15.0 - 0.03.
    let grid = Grid { cell: 0.05, nx: 400, ny: 300, start: [0.04, -0.03] };
    let past = Region::new(rect(19.5, 14.5, 21.0, 16.0));
    assert!((length_on(&past, grid) - (0.54 + 0.47)).abs() < 1e-9, "{}", length_on(&past, grid));
    // Before the start along X, short of it along Y.
    let before = Region::new(rect(-1.0, -1.0, 0.5, 0.5));
    assert!((length_on(&before, grid) - (0.46 + 0.53)).abs() < 1e-9, "{}", length_on(&before, grid));
    // At the corner it is as it was.
    let corner = Grid { start: [0.0; 2], ..grid };
    assert!((length_on(&past, corner) - 1.0).abs() < 1e-9);
}
