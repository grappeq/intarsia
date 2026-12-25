//! A corner of a rectangular bar between two of its lines: how high it stands
//! under the holder, and what clips it.

use super::run::{every_tool, flat, kinds, ran, Path};
use super::*;
use crate::sim::{Holder, ProblemKind, CLEARANCE};

const SQUARE: Shape = Shape::Rectangular { deep: 20.0, thick: 20.0 };
const BARS: [Shape; 3] = [SQUARE, FLAT_BAR, Shape::Rectangular { deep: 13.0, thick: 21.7 }];
const CELLS: [f64; 4] = [0.05, 0.1, 0.25, 0.4];

fn up_at(shape: Shape) -> f64 {
    shape.corners().first().copied().unwrap()
}

/// Each corner has a line of its own out to the circle swept, a round bar none.
#[test]
fn a_rectangular_bar_has_a_line_at_each_corner() {
    for shape in BARS {
        let stock = Around::uncut(shape, 5.0, 0.25);
        let Shape::Rectangular { deep, thick } = shape else { unreachable!() };
        assert_eq!(stock.rows() - stock.map().ny, 4);
        for (row, [y, z]) in (stock.map().ny..).zip([[1.0, 1.0], [1.0, -1.0], [-1.0, -1.0], [-1.0, 1.0]]) {
            let (s, c) = stock.direction(row).to_radians().sin_cos();
            let out = stock.at(3, row);
            assert!((out * s - y * deep / 2.0).abs() < 1e-6 && (out * c - z * thick / 2.0).abs() < 1e-6, "{shape:?} {row}");
        }
    }
    assert_eq!(Around::uncut(ROUND, 5.0, 0.25).rows(), Around::uncut(ROUND, 5.0, 0.25).map().ny);
}

/// The corner up under a wide holder, and the tool a little under it: the least
/// it must stick out is the corner's, on every size of cell.
#[test]
fn a_corner_under_the_holder_asks_all_it_stands() {
    let holder = Some(Holder { radius: 15.0, spindle: None });
    for shape in BARS {
        for cell in CELLS {
            for corner in shape.corners() {
                let path = Path::from(15.0, 0.0, corner).feed([15.0, 0.0, shape.swept() / 2.0 - 0.3]);
                let least = ran(shape, cell, &flat(), path, holder).1.leasts[0].least;
                assert!((least - (0.3 + CLEARANCE)).abs() < 0.006, "{shape:?} on {cell}, {corner} up: {least}");
            }
        }
    }
}

/// The same as it comes round under the tool.
#[test]
fn a_corner_that_comes_round_asks_all_it_stands() {
    let holder = Some(Holder { radius: 15.0, spindle: None });
    for shape in BARS {
        for cell in CELLS {
            let z = shape.swept() / 2.0 - 0.3;
            let path = Path::from(15.0, 0.0, up_at(shape) - 25.0).turn([15.0, 0.0, z], 0.0).turn([15.0, 0.0, z], 41.0);
            let least = ran(shape, cell, &flat(), path, holder).1.leasts[0].least;
            assert!((least - (0.3 + CLEARANCE)).abs() < 0.007, "{shape:?} on {cell}: {least}");
        }
    }
}

/// A rapid that clips the corner by 0.06 is said, whichever corner and whatever
/// the tool with a flat end; one over it is not.
#[test]
fn a_rapid_that_clips_a_corner_is_said() {
    for shape in BARS {
        for cell in CELLS {
            for corner in shape.corners() {
                let across = |over: f64| {
                    let z = shape.swept() / 2.0 + over;
                    kinds(shape, cell, &flat(), Path::from(8.0, 0.0, corner).rapid([8.0, 0.0, z]).rapid([20.0, 0.0, z]))
                };
                assert_eq!(across(-0.06), [(ProblemKind::Rapid, 1), (ProblemKind::Rapid, 2)], "{shape:?} on {cell}, {corner} up");
                assert_eq!(across(0.001), []);
            }
        }
    }
}

/// A rapid back over a corner that was just cut, and down beside where it was,
/// says nothing, with every tool.
#[test]
fn a_rapid_over_a_corner_cut_away_says_nothing() {
    for shape in BARS {
        for cell in [0.1, 0.25, 0.4] {
            for tool in every_tool() {
                for y in [0.0, 1.7] {
                    for under in [0.1, 0.4, 1.5] {
                        let z = shape.swept() / 2.0 - under;
                        let path = Path::from(8.0, y, up_at(shape)).feed([8.0, y, z]).feed([20.0, y, z]).rapid([8.0, y, z]).up();
                        let path = path.rapid([12.3, y, 25.0]).rapid([12.3, y, z]).rapid([19.1, y, z]).up();
                        assert_eq!(kinds(shape, cell, &tool, path), [], "{shape:?} on {cell}, {:?} at {y}, {under} under", tool.kind);
                    }
                }
            }
        }
    }
}

/// In a slot cut at a locked angle the walls stand as the cells of that view
/// have them, to half a cell of where they are. The tool going its own way
/// again finds nothing there that no cut has come near.
#[test]
fn a_slot_of_a_flat_view_is_no_material_no_cut_has_come_near() {
    let tool = ToolProfile::flat(3.0);
    let (small, up) = super::super::smaller(&tool, crate::sim::RAPID_SLACK, 0.25);
    let small = Body::whole(&small);
    for shape in [SQUARE, FLAT_BAR, ROUND, Shape::Rectangular { deep: 40.0, thick: 5.0 }] {
        for cell in [0.13, 0.25, 0.4] {
            for angle in [0.0, 33.0, 77.0] {
                let high = shape.seen(angle)[1] / 2.0;
                for y in [0.0, 1.13, -2.31, 3.37] {
                    for down in [0.3, 1.9] {
                        let ends = [[6.0, y, high - down], [16.1, y, high - down]];
                        let mut view = crate::views::walk::Bar { len: 24.0, cell, section: shape }.fresh(angle);
                        let [from, to] = ends.map(|[x, y, z]| [x, y, z - high]);
                        view.map.cut(&tool, from, to);
                        let mut stock = Around::uncut(shape, 24.0, cell);
                        stock.lower_by(shape, &[&view]);
                        let [from, to] = ends.map(|[x, y, z]| [x, y, z + up]);
                        let found = stock.cutting().untouched_along(&small, &Stroke { from, to, turned: [angle; 2] });
                        assert_eq!(found, None, "{shape:?} at {angle} on {cell}, {y} beside, {down} down");
                    }
                }
            }
        }
    }
}

/// A cut that takes the corner takes its line, and one beside it leaves it.
#[test]
fn a_corner_is_cut_as_every_line_is() {
    for shape in BARS {
        let (y, high) = (up_at(shape), shape.swept() / 2.0);
        let along = |z: f64, at: f64| Stroke { from: [4.0, 0.0, z], to: [9.0, 0.0, z], turned: [at; 2] };
        let (_, stock) = cut(shape, 24.0, 0.25, &ToolProfile::flat(6.0), &[along(high - 0.8, y), along(high - 0.8, y + 30.0)]);
        let rows = stock.map().ny;
        let mid = stock.map().column_of(6.5) as usize;
        assert!((stock.at(mid, rows) - (high - 0.8)).abs() < 1e-5);
        assert!((1..4).all(|k| stock.at(mid, rows + k) == stock.sweeps()));
        assert_eq!(stock.at(stock.map().column_of(20.0) as usize, rows), stock.sweeps());
    }
}
