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

/// Every lie quarter turns about X, Y and Z reach from the first.
fn all_lies() -> Vec<Lie> {
    let mut found = vec![Lie::FIRST];
    let mut k = 0;
    while k < found.len() {
        for about in [Axis::X, Axis::Y, Axis::Z] {
            for angle in [90, 180, 270] {
                let next = found[k].turned(Turn::by(about, angle));
                if !found.contains(&next) {
                    found.push(next);
                }
            }
        }
        k += 1;
    }
    assert_eq!(found.len(), 24);
    found
}

/// Sizes off whole cells along every axis, over and under, and of whole
/// cells, with the cell each is cut on.
const SIZES: [([f64; 3], f64); 5] =
    [([60.02, 40.03, 6.01], 0.05), ([59.98, 39.97, 6.03], 0.05), ([60.0, 40.0, 6.0], 0.05), ([10.09, 7.31, 3.33], 0.2), ([0.33, 0.47, 0.29], 0.1)];

/// Of the 24 lies, at every size: the middle of the cube a cell holds, `k`
/// cubes down, taken through the turn, is that cell's middle as the lie has
/// it, `k` cubes down from the face up, to a hair. So the cells along X
/// and Y, the start along each, the cubes' faces along the upright and the
/// cube of each cell are those of one block of cubes fixed in the material.
#[test]
fn every_lie_cuts_the_one_block_of_cubes() {
    for (size, cell) in SIZES {
        let block = Block::of(size, cell);
        for lie in all_lies() {
            let lying = block.lying(lie);
            let why = format!("{size:?} {:?}", lie.rotation());
            // As many cells along each axis as its length as the lie has it rounds to.
            let lengths = lie.size(size);
            assert_eq!(lying.n, [cells_along(lengths[0], cell), cells_along(lengths[1], cell)], "{why}");
            assert_eq!(lying.layers, cells_along(lengths[2], cell), "{why}");
            for s in [lying.start[0], lying.start[1], lying.down] {
                assert!(s.abs() <= cell / 2.0 + 1e-12, "{why}: {lying:?}");
            }
            assert_eq!(Block::seen(size, cell, lie, lying.n), block, "{why}");
            let picks = |n: usize| [0, 1, n / 2, n - 1];
            for i in picks(lying.n[0]) {
                for j in picks(lying.n[1]) {
                    for k in picks(lying.layers) {
                        let c = block.cube(lie, [i, j, k]);
                        let first = [(c[0] as f64 + 0.5) * cell, (c[1] as f64 + 0.5) * cell, -(c[2] as f64 + 0.5) * cell];
                        let got = lie.point(first, size);
                        let want = [middle(lying.start[0], cell, i), middle(lying.start[1], cell, j), lying.face(cell, k) - cell / 2.0];
                        for a in 0..3 {
                            assert!((got[a] - want[a]).abs() < 1e-9, "{why}: cell {i} {j} {k}: {got:?} against {want:?}");
                        }
                    }
                }
            }
        }
    }
}

/// Every cube of a small block is held by one cell of each lie, once.
#[test]
fn each_lie_holds_every_cube_once() {
    let block = Block::of([0.33, 0.47, 0.29], 0.1);
    assert_eq!(block.n, [3, 5, 3]);
    for lie in all_lies() {
        let lying = block.lying(lie);
        let mut seen = std::collections::HashSet::new();
        for i in 0..lying.n[0] {
            for j in 0..lying.n[1] {
                for k in 0..lying.layers {
                    assert!(seen.insert(block.cube(lie, [i, j, k])), "{:?}", lie.rotation());
                }
            }
        }
        assert_eq!(seen.len(), 45);
    }
}

/// The lies of before give the starts they gave, to the bit, and the face
/// first up has its cubes' faces from 0; underneath up, from the offset of
/// the thickness. Spun a quarter round, the start along X is the offset of
/// the depth and the grid is `ny` by `nx`.
#[test]
fn the_lies_of_before_start_where_they_did_and_a_spin_swaps_the_axes() {
    let (size, cell) = ([60.02, 40.03, 6.01], 0.05);
    let block = Block::of(size, cell);
    let [ex, ey, et] = [0, 1, 2].map(|k| offset(size[k], cell, block.n[k]));
    assert!(ex != 0.0 && ey != 0.0 && et != 0.0);
    let over = |axis| Lie::FIRST.turned(Turn::over(axis));
    for (lie, start, down) in [
        (Lie::FIRST, [0.0, 0.0], 0.0),
        (over(Axis::Y), [ex, 0.0], et),
        (over(Axis::X), [0.0, ey], et),
        (over(Axis::X).turned(Turn::over(Axis::Y)), [ex, ey], 0.0),
    ] {
        let lying = block.lying(lie);
        assert_eq!((lying.n, lying.start.map(f64::to_bits), lying.down.to_bits()), ([block.n[0], block.n[1]], start.map(f64::to_bits), down.to_bits()));
        assert_eq!(super::start(lie, size, cell, [block.n[0], block.n[1]]), start);
    }
    let spun = |angle| Lie::FIRST.turned(Turn::by(Axis::Z, angle));
    assert_eq!((block.lying(spun(90)).n, block.lying(spun(90)).start), ([block.n[1], block.n[0]], [ey, 0.0]));
    assert_eq!((block.lying(spun(270)).n, block.lying(spun(270)).start), ([block.n[1], block.n[0]], [0.0, ex]));
    // Spun after a turn over about Y: the face first underneath up.
    let under = over(Axis::Y).turned(Turn::by(Axis::Z, 90));
    assert_eq!((block.lying(under).start, block.lying(under).down), ([ey, ex], et));
}

/// The turn back undoes the turn, for each of the 24 lies.
#[test]
fn the_inverse_of_a_lie_takes_each_place_back() {
    let size = [60.02, 40.03, 6.01];
    for lie in all_lies() {
        for p in [[0.0, 0.0, 0.0], [12.3, 4.5, -1.2], [60.02, 40.03, -6.01], [59.0, 0.1, -3.0]] {
            let back = lie.inverse().point(lie.point(p, size), lie.size(size));
            assert!((0..3).all(|a| (back[a] - p[a]).abs() < 1e-9), "{:?}: {p:?} came back to {back:?}", lie.rotation());
        }
        assert_eq!(lie.inverse().inverse(), lie);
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
