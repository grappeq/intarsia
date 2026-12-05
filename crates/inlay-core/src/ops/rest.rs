//! What of an area the stock still holds: for a pocket that clears only what
//! is left when the list gets to it.
//!
//! The stock is a grid of heights, one per cell, at the cell's middle. The
//! cells over the area whose material stands above the floor are what is left;
//! their outline, traced along the cells' edges, is what the tools are sent
//! to. A cell's edge lies up to half a cell from where the material really ends,
//! and the outline is stair-stepped, so what is left is opened by a cell:
//! material thinner than about two cells is not seen. A strip of that width
//! along a wall an earlier tool reached is the grid's doing, not material that
//! stands, and the tools are not sent round every wall for it.

use crate::geom::boolean::{difference, intersection, union};
use crate::geom::offset::open;
use crate::geom::simplify::simplify;
use crate::geom::Region;
use crate::sim::HeightMap;

/// A cell whose material stands no more than this above the floor is cut down
/// to it, mm: what the simulation's arithmetic leaves of a cut to the floor.
pub const ON_THE_FLOOR: f64 = 0.02;

/// What the stock holds over an area, down to a floor.
#[derive(Debug, Clone, PartialEq)]
pub struct LeftOver {
    /// The material that stands above the floor, within the area: thinner than
    /// about two cells, it is not here.
    pub left: Vec<Region>,
    /// The rest of the area, which is cut down to the floor already. Empty
    /// where no cell of the area is.
    pub gone: Vec<Region>,
    /// The highest the stock stands over the area, mm. None where no cell's
    /// middle lies in it.
    pub top: Option<f64>,
}

/// Calls `row` for each row of `map`'s cells whose middles lie in `area`,
/// in order from the lowest, with the row's number and the cells of it that
/// do: each span as its first cell and one past its last.
fn rows_in(map: &HeightMap, area: &[Region], mut row: impl FnMut(usize, &[(usize, usize)])) {
    let cell = map.cell;
    let rings: Vec<&Vec<[f64; 2]>> = area.iter().flat_map(Region::rings).collect();
    let (low, high) = rings
        .iter()
        .flat_map(|r| r.iter())
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| (lo.min(p[1]), hi.max(p[1])));
    if !low.is_finite() {
        return;
    }
    let first = ((low / cell - 0.5).ceil().max(0.0) as usize).min(map.ny);
    let end = ((high / cell - 0.5).ceil().max(0.0) as usize).min(map.ny);
    let mut crossings: Vec<f64> = Vec::new();
    let mut spans: Vec<(usize, usize)> = Vec::new();
    for iy in first..end.max(first) {
        let y = (iy as f64 + 0.5) * cell;
        // Where the row of cell middles crosses the area's rings: inside
        // between the first and the second, the third and the fourth.
        crossings.clear();
        for ring in &rings {
            for k in 0..ring.len() {
                let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
                if (a[1] <= y && y < b[1]) || (b[1] <= y && y < a[1]) {
                    crossings.push(a[0] + (y - a[1]) * (b[0] - a[0]) / (b[1] - a[1]));
                }
            }
        }
        crossings.sort_by(f64::total_cmp);
        spans.clear();
        for pair in crossings.as_chunks::<2>().0 {
            let from = ((pair[0] / cell - 0.5).ceil().max(0.0) as usize).min(map.nx);
            let to = ((pair[1] / cell - 0.5).ceil().max(0.0) as usize).min(map.nx);
            if to > from {
                spans.push((from, to));
            }
        }
        row(iy, &spans);
    }
}

/// The highest `map` stands over `area`, mm: over the cells whose middles
/// lie in it. None where none does.
pub fn highest(map: &HeightMap, area: &[Region]) -> Option<f64> {
    let mut top = f32::NEG_INFINITY;
    rows_in(map, area, |iy, spans| {
        for &(from, to) in spans {
            for z in &map.z[iy * map.nx + from..iy * map.nx + to] {
                top = top.max(*z);
            }
        }
    });
    top.is_finite().then_some(top as f64)
}

/// What `map` holds over `area` down to `floor` mm below the surface. Where
/// no cell's middle lies in the area, all of it is taken as left.
pub fn left_over(map: &HeightMap, area: &[Region], floor: f64) -> LeftOver {
    let cell = map.cell;
    let on_floor = (-floor + ON_THE_FLOOR) as f32;
    let (mut cells, mut gone_cells) = (0usize, 0usize);
    let mut top = f32::NEG_INFINITY;
    // Runs of cells that hold material, by row: first cell and one past the
    // last. A run the row before had as well is carried on upwards.
    let mut open_runs: Vec<(usize, usize, usize)> = Vec::new();
    let mut rects: Vec<Region> = Vec::new();
    let close = |run: (usize, usize, usize), to: usize, rects: &mut Vec<Region>| {
        let (x0, x1, y0) = run;
        rects.push(Region::new(vec![
            [x0 as f64 * cell, y0 as f64 * cell],
            [x1 as f64 * cell, y0 as f64 * cell],
            [x1 as f64 * cell, to as f64 * cell],
            [x0 as f64 * cell, to as f64 * cell],
        ]));
    };
    let mut last_row = 0;
    rows_in(map, area, |iy, spans| {
        last_row = iy + 1;
        let mut runs: Vec<(usize, usize)> = Vec::new();
        for &(from, to) in spans {
            let mut run: Option<usize> = None;
            for ix in from..to {
                let z = map.z[iy * map.nx + ix];
                cells += 1;
                top = top.max(z);
                let stands = z > on_floor;
                gone_cells += !stands as usize;
                match (stands, run) {
                    (true, None) => run = Some(ix),
                    (false, Some(start)) => {
                        runs.push((start, ix));
                        run = None;
                    }
                    _ => {}
                }
            }
            if let Some(start) = run {
                runs.push((start, to));
            }
        }
        // Carried on where the row before had the same run; closed where not.
        let mut carried: Vec<(usize, usize, usize)> = Vec::with_capacity(runs.len());
        for run in open_runs.drain(..) {
            if runs.contains(&(run.0, run.1)) {
                carried.push(run);
            } else {
                close(run, iy, &mut rects);
            }
        }
        for (x0, x1) in runs {
            if !carried.iter().any(|c| c.0 == x0 && c.1 == x1) {
                carried.push((x0, x1, iy));
            }
        }
        open_runs = carried;
    });
    for run in open_runs.drain(..) {
        close(run, last_row, &mut rects);
    }
    if cells == 0 {
        return LeftOver {
            left: area.to_vec(),
            gone: Vec::new(),
            top: None,
        };
    }
    let top = Some(top as f64);
    if gone_cells == 0 {
        return LeftOver {
            left: area.to_vec(),
            gone: Vec::new(),
            top,
        };
    }
    // The cells' outline, its stairs smoothed within half a cell, and held
    // to the area: the cells along a wall reach half a cell past it.
    let traced: Vec<Region> = union(&rects).iter().map(|r| simplify(r, cell / 2.0)).collect();
    let within: Vec<Region> = union(&traced)
        .iter()
        .flat_map(|r| intersection(r, area))
        .collect();
    let left = open(&within, cell);
    let gone = if left.is_empty() {
        area.to_vec()
    } else {
        area.iter().flat_map(|r| difference(r, &left)).collect()
    };
    LeftOver { left, gone, top }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::offset::total_area;
    use crate::geom::fixtures::{rect, rect_cw};

    fn block() -> HeightMap {
        HeightMap::new(40.0, 30.0, 0.1)
    }

    /// Cuts the cells whose middles lie in the rectangle down to `z`.
    fn cut(map: &mut HeightMap, [x0, y0, x1, y1]: [f64; 4], z: f32) {
        for iy in 0..map.ny {
            for ix in 0..map.nx {
                let [x, y] = map.centre(ix, iy);
                if x > x0 && x < x1 && y > y0 && y < y1 {
                    map.z[iy * map.nx + ix] = z;
                }
            }
        }
    }

    #[test]
    fn fresh_stock_has_everything_left_and_nothing_gone() {
        let area = vec![Region::new(rect(5.0, 5.0, 25.0, 15.0))];
        let found = left_over(&block(), &area, 2.0);
        assert_eq!(found.left, area);
        assert!(found.gone.is_empty());
        assert_eq!(found.top, Some(0.0));
    }

    #[test]
    fn a_square_left_in_a_cleared_area_is_found_within_a_cell() {
        let mut map = block();
        cut(&mut map, [5.0, 5.0, 25.0, 15.0], -2.0);
        // Material left standing: a 3 mm square in the middle, half way down.
        cut(&mut map, [12.0, 8.0, 15.0, 11.0], -1.0);
        let area = vec![Region::new(rect(5.0, 5.0, 25.0, 15.0))];
        let found = left_over(&map, &area, 2.0);
        let left = total_area(&found.left);
        assert!((left - 9.0).abs() < 4.0 * 3.0 * 0.1, "{left}");
        assert!((total_area(&found.gone) + left - 200.0).abs() < 0.01);
        assert_eq!(found.top, Some(-1.0));
    }

    #[test]
    fn the_highest_is_of_the_cells_in_the_area_alone() {
        let mut map = block();
        cut(&mut map, [5.0, 5.0, 25.0, 15.0], -2.0);
        cut(&mut map, [10.0, 8.0, 12.0, 10.0], -0.5);
        assert_eq!(highest(&map, &[Region::new(rect(5.0, 5.0, 25.0, 15.0))]), Some(-0.5));
        assert_eq!(highest(&map, &[Region::new(rect(15.0, 5.0, 25.0, 15.0))]), Some(-2.0));
        // Narrower than a cell between middles: no cell.
        assert_eq!(highest(&map, &[Region::new(rect(15.01, 5.0, 15.04, 15.0))]), None);
    }

    #[test]
    fn a_strip_a_cell_wide_along_a_wall_is_not_seen_and_one_of_three_is() {
        let mut map = block();
        cut(&mut map, [5.0, 5.0, 25.0, 15.0], -2.0);
        let area = vec![Region::new(rect(5.0, 5.0, 25.0, 15.0))];
        // One row of cells left along the bottom wall: the grid's doing.
        cut(&mut map, [5.0, 5.0, 25.0, 5.1], 0.0);
        assert!(left_over(&map, &area, 2.0).left.is_empty());
        // Three rows: material that stands.
        cut(&mut map, [5.0, 5.0, 25.0, 5.3], 0.0);
        assert!(total_area(&left_over(&map, &area, 2.0).left) > 20.0 * 0.2);
    }

    #[test]
    fn a_cell_within_a_hair_of_the_floor_is_gone_and_one_a_little_above_is_not() {
        let mut map = block();
        let area = vec![Region::new(rect(5.0, 5.0, 25.0, 15.0))];
        cut(&mut map, [5.0, 5.0, 25.0, 15.0], -1.99);
        assert!(left_over(&map, &area, 2.0).left.is_empty());
        cut(&mut map, [5.0, 5.0, 25.0, 15.0], -1.9);
        assert_eq!(left_over(&map, &area, 2.0).left, area);
    }

    #[test]
    fn an_area_with_a_hole_has_nothing_of_the_hole() {
        let mut map = block();
        let area = vec![Region::with_holes(
            rect(5.0, 5.0, 25.0, 15.0),
            vec![rect_cw(10.0, 8.0, 20.0, 12.0)],
        )];
        cut(&mut map, [5.0, 5.0, 25.0, 15.0], -2.0);
        // Material over the hole, which is not the area's.
        cut(&mut map, [10.0, 8.0, 20.0, 12.0], 0.0);
        let found = left_over(&map, &area, 2.0);
        assert!(found.left.is_empty(), "{:?}", found.left);
        // The hole's cells are not counted for the highest either.
        assert_eq!(found.top, Some(-2.0));
    }
}
