use crate::against::Grid;
use crate::axis::{Bar, BarShape, Held};
use crate::project::{Project, Task};
use crate::turn::tests::{board, step};
use crate::turn::{lies, lyings, Axis, Turn};
use crate::views::size_of;

fn turn(turn: Turn) -> crate::project::Step {
    step("t", Vec::new(), Task::Turn(turn))
}

fn sized(size: [f64; 3], turns: Vec<Turn>, held: Held) -> Project {
    let mut p = board(turns.into_iter().map(turn).collect());
    let design = p.design.as_mut().unwrap();
    (design.width, design.height) = (size[0], size[1]);
    p.base.thickness = size[2];
    p.base.held = held;
    p
}

fn on_axis(size: [f64; 3], degrees: &[f64]) -> Project {
    sized(size, degrees.iter().map(|d| Turn::to(*d).unwrap()).collect(), Held::Axis(Bar::default()))
}

/// 200 by 60 by 45: at 30 degrees it is seen 60·cos 30 + 45·sin 30 = 74.46
/// wide, which is wider than at any quarter angle.
#[test]
fn a_slants_cell_is_sized_by_the_widest_the_bar_is_seen() {
    let size = [200.0, 60.0, 45.0];
    let cells = |wide: f64| Grid::of_stock(200.0, wide).cell;
    let seen = 60.0 * 30f64.to_radians().cos() + 45.0 * 0.5;
    let grid = Grid::of(&on_axis(size, &[0.0, 30.0])).unwrap();
    assert_eq!((grid.cell, cells(60.0), cells(seen)), (0.09, 0.08, 0.09));
    // As many cells as the first lie has on that cell, from its corner.
    assert_eq!((grid.nx, grid.ny, grid.start), (2222, 667, [0.0; 2]));
    // Wherever in the list, and not of a turn that is suppressed.
    assert_eq!(Grid::of(&on_axis(size, &[30.0, 0.0, 90.0])).unwrap(), grid);
    let mut without = on_axis(size, &[30.0]);
    without.steps[0].suppressed = true;
    assert_eq!(Grid::of(&without).unwrap(), Grid::of(&on_axis(size, &[])).unwrap());
    // No view has more cells than a stock has.
    for degrees in [10.0, 30.0, 37.0, 45.0, 60.0, 143.1, 200.0, 359.0] {
        let p = on_axis(size, &[30.0, degrees]);
        let cell = Grid::of(&p).unwrap().cell;
        for lying in lyings(&p) {
            let [long, wide, _] = lying.size_in(&p);
            assert!(long / cell * (wide / cell) <= super::MOST_CELLS, "{degrees}");
        }
    }
    // A round bar is seen as wide from everywhere.
    let round = |degrees: &[f64]| {
        let mut p = on_axis([200.0, 60.0, 60.0], degrees);
        p.base.held = Held::Axis(Bar { shape: BarShape::Round, ..Bar::default() });
        Grid::of(&p).unwrap()
    };
    assert_eq!(round(&[30.0, 77.0]), round(&[]));
}

/// Of a list with no slant the grid is what [`Grid::of_lies`] gives, to the
/// bit: on the axis, on the bed, and with an edge turned up by hand.
#[test]
fn a_list_of_quarter_angles_has_the_grid_it_had() {
    let mut cells = Vec::new();
    for size in [[200.0, 60.0, 45.0], [60.04, 44.03, 16.02], [180.3, 21.7, 88.9]] {
        let lists = [vec![], vec![180.0], vec![90.0], vec![0.0, 270.0, 180.0, 90.0]];
        let by_hand = [
            vec![Turn::over(Axis::Y)],
            vec![Turn::by(Axis::X, 90)],
            vec![Turn::over(Axis::X), Turn::by(Axis::Y, 270)],
            vec![Turn::by(Axis::Z, 90)],
        ];
        let lists = lists.iter().map(|degrees| on_axis(size, degrees)).chain(by_hand.map(|turns| sized(size, turns, Held::Bed)));
        for p in lists {
            let (now, was) = (Grid::of(&p).unwrap(), Grid::of_lies(size_of(&p), lies(&p)));
            assert_eq!(now, was, "{size:?}");
            assert_eq!(now.cell.to_bits(), was.cell.to_bits());
            cells.push(now.cell.to_bits());
        }
    }
    cells.sort();
    cells.dedup();
    assert!(cells.len() > 2, "the lists tell nothing apart");
    // An edge wider than the page makes the cell coarser.
    let cell = |degrees: &[f64]| Grid::of(&on_axis([180.3, 21.7, 88.9], degrees)).unwrap().cell;
    assert!(cell(&[90.0]) > cell(&[180.0]));
}
