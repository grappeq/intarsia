//! The part as each side sees it, cell for cell with the stock's views.

use super::*;

/// A stock 20 by 10, 4 thick, with a plate 10 by 6 at (2, 2), its
/// underside recessed 1 deep under its left half.
fn small() -> (ModelMap, Grid, [f64; 3]) {
    let (outer, inner) = (rect(0.0, 0.0, 10.0, 6.0), rect(1.0, 1.0, 5.0, 5.0));
    let mut part = band(&outer, 4.0, &outer, 0.0);
    part.extend(cap(&outer, 4.0));
    part.extend(band(&outer, 0.0, &inner, 0.0));
    part.extend(band(&inner, 0.0, &inner, 1.0));
    part.extend(cap_down(&inner, 1.0));
    let grid = Grid::of_stock(20.0, 10.0);
    let map = ModelMap::new(&part, &placed(1, [2.0, 2.0], [10.0, 6.0, 4.0]), grid, 4.0).unwrap();
    (map, grid, [20.0, 10.0, 4.0])
}

/// The one sheet a stock `size` large lies on, on `grid`.
fn sheet(grid: Grid, size: [f64; 3]) -> laying::Laying {
    laying::Laying::on_the_sheet(grid, size)
}

/// Turned over, each cell of the part seen is the cell of its own map the
/// stock's views read it from, upside down: its top the own underside, its
/// underside the own top.
#[test]
fn turned_over_the_part_is_seen_upside_down_cell_for_cell() {
    let (own, grid, size) = small();
    for about in [Axis::X, Axis::Y] {
        let lie = Lie::FIRST.turned(crate::turn::Turn::over(about));
        let (mut cache, mut used) = (Seen::default(), Vec::new());
        let seen = cache.map(&mut used, &own, lie, lie.up(), &sheet(grid, size));
        let flip = Flip::on(Lie::FIRST, lie, grid.nx, grid.ny);
        let (mut cells, mut recessed) = (0, 0);
        for j in 0..grid.ny {
            for i in 0..grid.nx {
                let (x, y) = flip.read(i, j);
                let (was, now) = (own.at(x, y), seen.at(i, j));
                assert_eq!(was.top.is_some(), now.top.is_some(), "{about:?} {i} {j}");
                let Some(top) = was.top else { continue };
                let (under, _) = own.underside(x, y).unwrap();
                assert_eq!(now.top, Some(-4.0 - under));
                assert_eq!(seen.underside(i, j).map(|u| u.0), Some(-4.0 - top));
                cells += 1;
                recessed += usize::from(-4.0 - under < -0.5);
            }
        }
        assert!(cells > 20_000 && recessed > 5_000, "{cells} {recessed}");
        assert_eq!(seen.bottom(), -4.0);
        // Asked again, the one made is given.
        let again = cache.map(&mut used, &own, lie, lie.up(), &sheet(grid, size));
        assert!(Rc::ptr_eq(&seen, &again), "kept");
    }
}

/// The part as the face underneath sees it is where the material's place
/// lies turned over: the plate's left end, 2 from the left edge, is 2 from
/// the right turned about Y.
#[test]
fn the_part_seen_turned_lies_where_the_material_does() {
    let (own, grid, size) = small();
    let lie = Lie::FIRST.turned(crate::turn::Turn::over(Axis::Y));
    let seen = Seen::default().map(&mut Vec::new(), &own, lie, lie.up(), &sheet(grid, size));
    let column = |x: f64| (x / grid.cell) as usize;
    let row = (5.0 / grid.cell) as usize;
    assert!(seen.at(column(17.9), row).top.is_some() && seen.at(column(18.1), row).top.is_none());
    assert!(seen.at(column(8.1), row).top.is_some() && seen.at(column(7.9), row).top.is_none());
    // The recess, under the plate's left half, is on the right turned over.
    assert!(seen.at(column(15.0), row).top.unwrap() < -0.9);
    assert_eq!(seen.at(column(10.0), row).top, Some(0.0));
}

/// A part flat underneath keeps no underside of its own: its bytes are those
/// of its top.
#[test]
fn a_part_flat_underneath_keeps_no_underside() {
    let grid = Grid::of_stock(20.0, 10.0);
    let map = ModelMap::new(&plate(10.0, 6.0, 4.0), &placed(1, [2.0, 2.0], [10.0, 6.0, 4.0]), grid, 4.0).unwrap();
    let cells = map.window().w * map.window().h;
    assert_eq!(map.bytes(), cells * 13);
    assert_eq!(map.underside(column_of(5.0, grid), column_of(5.0, grid)), Some((-4.0, false)));
    assert!(small().0.bytes() > cells * 13);
}

fn column_of(v: f64, grid: Grid) -> usize {
    (v / grid.cell) as usize
}

/// The part seen turned is kept by the material's size too, which the
/// mirror reads: a width edited by a hundredth, on the same grid, makes it
/// anew, as a cold taking through would.
#[test]
fn the_part_seen_is_made_anew_for_a_size_edited_on_the_same_grid() {
    let (own, grid, size) = small();
    let lie = Lie::FIRST.turned(crate::turn::Turn::over(Axis::Y));
    let (mut cache, mut used) = (Seen::default(), Vec::new());
    let first = cache.map(&mut used, &own, lie, lie.up(), &sheet(grid, size));
    cache.maps = used;
    let wider = [size[0] + 0.01, size[1], size[2]];
    assert_eq!(Grid::of_stock(wider[0], wider[1]), grid, "the same grid");
    let mut used = Vec::new();
    let again = cache.map(&mut used, &own, lie, lie.up(), &sheet(grid, wider));
    assert!(!Rc::ptr_eq(&first, &again), "made anew");
    let cold = Seen::default().map(&mut Vec::new(), &own, lie, lie.up(), &sheet(grid, wider));
    assert_eq!((again.key(), again.window()), (cold.key(), cold.window()));
    assert_ne!(again.key(), first.key());
}
