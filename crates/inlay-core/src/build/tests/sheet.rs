//! What a step built from the stock reads of it, on a grid that does not
//! start at the stock's corner, as a side after a turn has it on the one
//! sheet ([`crate::sheet`]): starting in from the corner (e > 0) and short
//! of it (e < 0). Each is held against the cells' own centres, so that a
//! start ignored is seen: the heights a pocket down to the part takes from
//! the stock and lowers a board to, the areas a file by itself takes out of
//! its board, and the holes a thread looks for.

use crate::build::thread::{hole_in_stock, HoleInStock};
use crate::build::{Gone, Heights};
use crate::geom::fixtures::rect;
use crate::geom::Region;
use crate::sim::HeightMap;

/// The starts the tests take: in from the corner, short of it, and at it.
const STARTS: [[f64; 2]; 3] = [[0.04, -0.03], [-0.04, 0.03], [0.0, 0.0]];

/// A stock of cells of 0.1, 120 by 90 of them, from `start`, the surface
/// at 0, with the cells whose middles lie in each rectangle cut to its
/// depth.
fn stock(start: [f64; 2], cuts: &[([f64; 4], f32)]) -> HeightMap {
    let mut map = HeightMap { start, ..HeightMap::on(0.1, 120, 90) };
    for iy in 0..map.ny {
        for ix in 0..map.nx {
            let [x, y] = map.centre(ix, iy);
            for &([x0, y0, x1, y1], z) in cuts {
                if x > x0 && x < x1 && y > y0 && y < y1 {
                    map.z[iy * map.nx + ix] = z;
                }
            }
        }
    }
    map
}

/// The heights a piece of the stock holds: its first cell's lower left
/// corner where the stock's cell lies, and each of its cells the stock's
/// cell there.
#[test]
fn the_heights_taken_from_the_stock_lie_where_its_cells_do() {
    let area = [Region::new(rect(2.02, 3.01, 7.98, 6.04))];
    for start in STARTS {
        let map = stock(start, &[([1.0, 1.0, 5.0, 5.0], -2.0), ([4.0, 4.0, 9.0, 8.0], -1.0)]);
        let heights = Heights::of(&map, &area).expect("cut below the surface");
        let ny = heights.z.len() / heights.nx;
        let mut found = 0;
        for v in 0..ny {
            for u in 0..heights.nx {
                // The piece's cell's middle, and the stock's cell there.
                let [x, y] = [heights.origin[0] + (u as f64 + 0.5) * heights.cell, heights.origin[1] + (v as f64 + 0.5) * heights.cell];
                let (ix, iy) = (map.column_of(x).floor() as usize, map.row_of(y).floor() as usize);
                let [cx, cy] = map.centre(ix, iy);
                assert!((cx - x).abs() < 1e-9 && (cy - y).abs() < 1e-9, "{start:?}: {u}, {v} at {x}, {y}, the stock's cell at {cx}, {cy}");
                let z = heights.z[v * heights.nx + u];
                let inside = area[0].contains([cx, cy]);
                assert_eq!(z.is_finite(), inside, "{start:?}: {u}, {v}");
                if inside {
                    assert_eq!(z, map.at(ix, iy), "{start:?}: {u}, {v}");
                    found += 1;
                }
            }
        }
        assert!(found > 1000, "{start:?}: {found}");
    }
}

/// A board lowered to the heights, on cells that start elsewhere than the
/// piece's: each of its cells as low as the piece's cell its middle lies
/// in, and the rest as they were.
#[test]
fn a_board_lowered_to_the_heights_takes_the_cell_its_middle_lies_in() {
    let area = [Region::new(rect(2.02, 3.01, 7.98, 6.04))];
    for from in STARTS {
        let map = stock(from, &[([1.0, 1.0, 5.0, 5.0], -2.0), ([4.0, 4.0, 9.0, 8.0], -1.0), ([3.0, 3.0, 3.5, 7.0], -3.0)]);
        let heights = Heights::of(&map, &area).unwrap();
        for to in STARTS {
            let mut board = HeightMap { start: to, ..HeightMap::on(0.1, 120, 90) };
            heights.lower(&mut board);
            let ny = heights.z.len() / heights.nx;
            for iy in 0..board.ny {
                for ix in 0..board.nx {
                    let [x, y] = board.centre(ix, iy);
                    let (u, v) = (((x - heights.origin[0]) / heights.cell).floor(), ((y - heights.origin[1]) / heights.cell).floor());
                    let inside = u >= 0.0 && v >= 0.0 && u < heights.nx as f64 && v < ny as f64;
                    let want = if inside { heights.z[v as usize * heights.nx + u as usize].min(0.0) } else { 0.0 };
                    assert_eq!(board.at(ix, iy), want, "{from:?} onto {to:?}: {ix}, {iy} at {x}, {y}");
                }
            }
        }
    }
}

/// The areas a file by itself takes out of its board: the cells whose
/// middles lie in them, and no other.
#[test]
fn the_areas_taken_out_of_a_board_are_the_cells_whose_middles_lie_in_them() {
    let areas = vec![Region::new(rect(1.012, 2.033, 6.987, 4.017)),Region::new(vec![[3.0, 3.01], [9.07, 5.0], [4.02, 8.03]])];
    let gone = Gone::over(&areas, 2.0);
    for start in STARTS {
        let mut board = HeightMap { start, ..HeightMap::on(0.1, 120, 90) };
        gone.clear(&mut board);
        let mut found = 0;
        for iy in 0..board.ny {
            for ix in 0..board.nx {
                let inside = areas.iter().any(|a| a.contains(board.centre(ix, iy)));
                assert_eq!(board.at(ix, iy), if inside { -2.0 } else { 0.0 }, "{start:?}: {ix}, {iy} at {:?}", board.centre(ix, iy));
                found += usize::from(inside);
            }
        }
        assert!(found > 1000, "{start:?}: {found}");
    }
}

/// A hole a thread looks for is read over the cells whose middles lie in
/// its disc: cut there to the depth it needs, it is there; cut where the
/// cells would lie were the grid at the corner, it is not.
#[test]
fn a_hole_is_read_over_the_cells_whose_middles_lie_in_its_disc() {
    let (at, radius) = ([6.03, 4.52], 1.0);
    for start in STARTS {
        let mut map = HeightMap { start, ..HeightMap::on(0.1, 120, 90) };
        let mut beside = map.clone();
        for iy in 0..map.ny {
            for ix in 0..map.nx {
                let [x, y] = map.centre(ix, iy);
                if (x - at[0]).hypot(y - at[1]) <= radius {
                    map.z[iy * map.nx + ix] = -5.0;
                }
                let [x, y] = [(ix as f64 + 0.5) * map.cell, (iy as f64 + 0.5) * map.cell];
                if (x - at[0]).hypot(y - at[1]) <= radius {
                    beside.z[iy * map.nx + ix] = -5.0;
                }
            }
        }
        assert_eq!(hole_in_stock(&map, at, radius, 0.0, 5.0), HoleInStock::Ready, "{start:?}");
        if start != [0.0; 2] {
            assert_ne!(hole_in_stock(&beside, at, radius, 0.0, 5.0), HoleInStock::Ready, "{start:?}");
        }
    }
}
