//! The one sheet's arithmetic: where each lie's grid starts, and that a cell
//! seen from the other face is the very cell.

use super::*;
use crate::sim::cells_along;
use crate::turn::{Axis, Turn};

/// The cells along each axis of a material `w` by `h` on cells of `cell`.
fn along(w: f64, h: f64, cell: f64) -> [usize; 2] {
    [cells_along(w, cell), cells_along(h, cell)]
}

fn over(lie: Lie, axis: Axis) -> Lie {
    lie.turned(Turn::over(axis))
}

/// A whole number of cells: every lie's grid starts at 0, to the bit, though
/// `n · cell` is not the size to the bit.
#[test]
fn a_size_of_whole_cells_starts_every_grid_at_zero() {
    for (w, h, cell) in [(60.0, 40.0, 0.05), (120.0, 60.0, 0.05), (300.0, 200.0, 0.2), (0.3, 0.7, 0.1)] {
        let n = along(w, h, cell);
        for lie in [over(Lie::FIRST, Axis::X), over(Lie::FIRST, Axis::Y), over(over(Lie::FIRST, Axis::X), Axis::Y)] {
            let s = start(lie, [w, h, 6.0], cell, n);
            assert_eq!(s.map(f64::to_bits), [0.0f64.to_bits(); 2], "{w} by {h} on {cell}: {s:?}");
        }
    }
}

/// Off whole cells, a lie starts at the offset along each axis it reverses,
/// and at 0 along the others; the offset is under half a cell either way.
#[test]
fn a_lie_starts_at_the_offset_along_each_axis_it_reverses() {
    // 60.02 is 1200.4 cells, rounded down: 0.02 short. 40.03 is 800.6,
    // rounded up: 0.02 over.
    let (w, h, cell) = (60.02, 40.03, 0.05);
    let n = along(w, h, cell);
    let (ex, ey) = (offset(w, cell, n[0]), offset(h, cell, n[1]));
    assert!((ex - 0.02).abs() < 1e-9 && (ey + 0.02).abs() < 1e-9, "{ex} {ey}");
    let size = [w, h, 6.0];
    assert_eq!(start(Lie::FIRST, size, cell, n), [0.0, 0.0]);
    assert_eq!(start(over(Lie::FIRST, Axis::Y), size, cell, n), [ex, 0.0]);
    assert_eq!(start(over(Lie::FIRST, Axis::X), size, cell, n), [0.0, ey]);
    assert_eq!(start(over(over(Lie::FIRST, Axis::X), Axis::Y), size, cell, n), [ex, ey]);
    // Two turns about one axis: the first lie again, its start 0 to the bit.
    for axis in [Axis::X, Axis::Y] {
        let back = over(over(Lie::FIRST, axis), axis);
        assert_eq!(start(back, size, cell, n).map(f64::to_bits), [0.0f64.to_bits(); 2]);
    }
    // About X then Y then Y: as about X alone.
    let three = over(over(over(Lie::FIRST, Axis::X), Axis::Y), Axis::Y);
    assert_eq!(start(three, size, cell, n), [0.0, ey]);
}

/// Cell `i` of a reversed grid is cell `n - 1 - i` of the first: its two
/// edges, taken through the turn, are that cell's edges, to a hair, for an
/// offset either way on each axis.
#[test]
fn a_cell_of_a_reversed_grid_is_the_cell_as_far_from_the_other_end() {
    for (length, cell) in [(60.02, 0.05), (40.03, 0.05), (25.03, 0.05), (77.7, 0.18), (10.09, 0.2), (10.11, 0.2)] {
        let n = cells_along(length, cell);
        let e = offset(length, cell, n);
        assert!(e.abs() <= cell / 2.0 + 1e-12 && e != 0.0, "{length} on {cell}: {e}");
        for i in [0, 1, n / 3, n / 2, n - 2, n - 1] {
            // Cell i as the reversed lie has it, from `e`; its edges as the
            // first lie has them, `length - x`.
            let (lo, hi) = (length - (e + (i + 1) as f64 * cell), length - (e + i as f64 * cell));
            let j = n - 1 - i;
            assert!((lo - j as f64 * cell).abs() < 1e-9 && (hi - (j + 1) as f64 * cell).abs() < 1e-9, "{length}: cell {i}");
            // And its middle, found again on the first grid by the same
            // arithmetic, is that cell's.
            let m = length - middle(e, cell, i);
            assert_eq!(cells_from(0.0, cell, m).floor() as usize, j);
        }
    }
}

/// With the start at 0 the arithmetic gives the very bits it gave without.
#[test]
fn a_start_of_zero_changes_no_bit() {
    for cell in [0.05, 0.07, 0.18, 1.0 / 3.0] {
        for i in [0usize, 1, 7, 1199, 123_456] {
            assert_eq!(middle(0.0, cell, i).to_bits(), ((i as f64 + 0.5) * cell).to_bits());
        }
        for v in [0.0, -0.0, 0.025, 12.345, 59.99, -3.2, f64::NAN] {
            assert_eq!(cells_from(0.0, cell, v).to_bits(), (v / cell).to_bits());
        }
    }
}
