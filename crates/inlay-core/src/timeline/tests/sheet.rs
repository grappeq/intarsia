//! The wood along a line read on a grid that does not start at the stock's
//! corner: as a side after a turn has it on the one sheet ([`crate::sheet`]).
//! `wood_before` refuses a step after a turn, so nothing reaches this with
//! such a grid yet; it is read in the grid's own cells all the same.

use super::super::wood_along;
use crate::sim::HeightMap;

/// Ten by ten cells of 0.1 mm, starting at `start`: the first column 1
/// deep, the last 2 deep, the first row 3 deep, the last 4 deep, the rest
/// 0.5 deep.
fn map(start: [f64; 2]) -> HeightMap {
    let mut map = HeightMap { start, ..HeightMap::on(0.1, 10, 10) };
    for iy in 0..10 {
        for ix in 0..10 {
            map.z[iy * 10 + ix] = match (ix, iy) {
                (_, 0) => -3.0,
                (_, 9) => -4.0,
                (0, _) => -1.0,
                (9, _) => -2.0,
                _ => -0.5,
            };
        }
    }
    map
}

const THICK: f64 = 6.0;

/// A grid that starts 0.04 in along X, as after a turn about Y on a stock
/// 1.04 wide: from the stock's left edge, before the grid's first cell, to
/// its right edge, where the grid ends, the first and the last cells.
#[test]
fn a_grid_that_starts_in_from_the_edge_reads_its_first_and_last_cells_at_the_edges() {
    let map = map([0.04, 0.0]);
    let line = wood_along(&map, [[0.0, 0.55], [1.04, 0.55]], THICK);
    assert_eq!((line.wood.first(), line.wood.last()), (Some(&1.0), Some(&2.0)), "{:?}", line.wood);
    // Past the edge there is no material.
    let past = wood_along(&map, [[1.05, 0.55], [1.2, 0.55]], THICK);
    assert!(past.wood.iter().all(|&w| w == THICK), "{:?}", past.wood);
}

/// A grid that starts 0.04 short of the stock's front edge, as after a turn
/// about X on a stock 0.96 deep: the grid ends at the back edge, and past
/// it, though within ten cells of the front, there is no material.
#[test]
fn a_grid_that_starts_short_of_the_edge_reads_nothing_past_its_far_edge() {
    let map = map([0.0, -0.04]);
    let line = wood_along(&map, [[0.55, 0.0], [0.55, 0.96]], THICK);
    assert_eq!((line.wood.first(), line.wood.last()), (Some(&3.0), Some(&4.0)), "{:?}", line.wood);
    let past = wood_along(&map, [[0.55, 0.97], [0.55, 0.99]], THICK);
    assert!(past.wood.iter().all(|&w| w == THICK), "{:?}", past.wood);
}

/// With the grid at the corner, as before any turn, the far edges read the
/// last cells and past them nothing, as they always did.
#[test]
fn a_grid_at_the_corner_reads_as_it_did() {
    let map = map([0.0; 2]);
    let line = wood_along(&map, [[0.0, 0.55], [1.0, 0.55]], THICK);
    assert_eq!((line.wood.first(), line.wood.last()), (Some(&1.0), Some(&2.0)), "{:?}", line.wood);
    let past = wood_along(&map, [[1.01, 0.55], [1.2, 0.55]], THICK);
    assert!(past.wood.iter().all(|&w| w == THICK), "{:?}", past.wood);
}
