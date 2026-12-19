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
use crate::geom::{distance, Point, Region};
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

/// Calls `row` for each row of a grid's cells whose middles lie in `area`,
/// in order from the lowest, with the row's number and the cells of it that
/// do: each span as its first cell and one past its last. The grid's first
/// cell begins at `start`.
fn rows_in(cell: f64, [sx, sy]: [f64; 2], [nx, ny]: [usize; 2], area: &[Region], mut row: impl FnMut(usize, &[(usize, usize)])) {
    let rings: Vec<&Vec<[f64; 2]>> = area.iter().flat_map(Region::rings).collect();
    let (low, high) = rings
        .iter()
        .flat_map(|r| r.iter())
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| (lo.min(p[1]), hi.max(p[1])));
    if !low.is_finite() {
        return;
    }
    let first = (((low - sy) / cell - 0.5).ceil().max(0.0) as usize).min(ny);
    let end = (((high - sy) / cell - 0.5).ceil().max(0.0) as usize).min(ny);
    // Where the rows of cell middles cross the area's rings: inside between
    // the first and the second of a row, the third and the fourth.
    let mut crossings: Vec<(usize, f64)> = Vec::new();
    for ring in &rings {
        for k in 0..ring.len() {
            let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
            let (low, high) = (a[1].min(b[1]), a[1].max(b[1]));
            // A row to spare on either side, and each looked at.
            let from = (((low - sy) / cell - 1.5).floor().max(0.0) as usize).max(first);
            let to = (((high - sy) / cell + 1.5).max(0.0) as usize).min(end);
            for iy in from..to {
                let y = crate::sheet::middle(sy, cell, iy);
                if (a[1] <= y && y < b[1]) || (b[1] <= y && y < a[1]) {
                    crossings.push((iy, a[0] + (y - a[1]) * (b[0] - a[0]) / (b[1] - a[1])));
                }
            }
        }
    }
    crossings.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut crossings = crossings.as_slice();
    let mut spans: Vec<(usize, usize)> = Vec::new();
    for iy in first..end.max(first) {
        let its = crossings.iter().take_while(|(row, _)| *row == iy).count();
        spans.clear();
        for pair in crossings[..its].as_chunks::<2>().0 {
            let from = (((pair[0].1 - sx) / cell - 0.5).ceil().max(0.0) as usize).min(nx);
            let to = (((pair[1].1 - sx) / cell - 0.5).ceil().max(0.0) as usize).min(nx);
            if to > from {
                spans.push((from, to));
            }
        }
        crossings = &crossings[its..];
        row(iy, &spans);
    }
}

/// The cells of a stock's grid whose middles lie in an area: worked out once,
/// to ask many things of them. All of one grid.
#[derive(Debug, Clone, PartialEq)]
pub struct Cells {
    /// The spans of every row one after another, from the lowest row, each as
    /// its first cell and one past its last; in order within a row, where no
    /// two meet or touch.
    spans: Vec<(usize, usize)>,
    /// Where those of each row end among them.
    ends: Vec<usize>,
}

impl Cells {
    /// None of the cells of `map`'s grid.
    pub fn none(map: &HeightMap) -> Cells {
        Cells { spans: Vec::new(), ends: vec![0; map.ny] }
    }

    /// Those of `area`, of regions that do not overlap, on `map`'s grid.
    pub fn of(map: &HeightMap, area: &[Region]) -> Cells {
        Cells::on(map.cell, map.start, [map.nx, map.ny], area)
    }

    /// Those of `area` on a grid of cells of `cell` mm from `start`, so many
    /// along x and along y.
    pub fn on(cell: f64, start: [f64; 2], along: [usize; 2], area: &[Region]) -> Cells {
        let mut cells = Cells { spans: Vec::new(), ends: Vec::with_capacity(along[1]) };
        rows_in(cell, start, along, area, |iy, spans| {
            cells.ends.resize(iy, cells.spans.len());
            for &span in spans {
                cells.add(iy, span);
            }
            cells.ends.push(cells.spans.len());
        });
        cells.ends.resize(along[1], cells.spans.len());
        cells
    }

    /// Those of `map`'s grid whose middles lie within `reach` of open `lines`:
    /// what a round tool of that radius covers with its centre taken along
    /// them, as the simulation cuts it.
    pub fn along(map: &HeightMap, lines: &[Vec<Point>], reach: f64) -> Cells {
        let (cell, [sx, sy]) = (map.cell, map.start);
        let mut found: Vec<(usize, usize, usize)> = Vec::new();
        for pair in lines.iter().flat_map(|line| line.windows(2)) {
            let (a, b) = (pair[0], pair[1]);
            let (low, high) = (a[1].min(b[1]) - reach, a[1].max(b[1]) + reach);
            let first = (((low - sy) / cell - 0.5).ceil().max(0.0) as usize).min(map.ny);
            let end = (((high - sy) / cell + 0.5).floor().max(0.0) as usize).min(map.ny);
            let length = distance(a, b);
            // The corners of the straight strip between the two ends, one
            // side's and back along the other's.
            let aside = if length > 0.0 { reach / length } else { 0.0 };
            let (nx, ny) = ((a[1] - b[1]) * aside, (b[0] - a[0]) * aside);
            let corners =
                [[a[0] + nx, a[1] + ny], [b[0] + nx, b[1] + ny], [b[0] - nx, b[1] - ny], [a[0] - nx, a[1] - ny]];
            for iy in first..end {
                let y = crate::sheet::middle(sy, cell, iy);
                // A row crosses the round ends and the strip in one piece.
                let (mut from, mut to) = (f64::INFINITY, f64::NEG_INFINITY);
                for q in [a, b] {
                    let room = reach * reach - (y - q[1]) * (y - q[1]);
                    if room >= 0.0 {
                        (from, to) = (from.min(q[0] - room.sqrt()), to.max(q[0] + room.sqrt()));
                    }
                }
                for k in 0..4 {
                    let (p, q) = (corners[k], corners[(k + 1) % 4]);
                    if (p[1] <= y) != (q[1] <= y) {
                        let x = p[0] + (y - p[1]) * (q[0] - p[0]) / (q[1] - p[1]);
                        (from, to) = (from.min(x), to.max(x));
                    }
                }
                let from = (((from - sx) / cell - 0.5).ceil().max(0.0) as usize).min(map.nx);
                let to = (((to - sx) / cell + 0.5).floor().max(0.0) as usize).min(map.nx);
                if to > from {
                    found.push((iy, from, to));
                }
            }
        }
        found.sort_unstable();
        let mut cells = Cells { spans: Vec::new(), ends: Vec::with_capacity(map.ny) };
        for (iy, from, to) in found {
            cells.ends.resize(iy, cells.spans.len());
            // The row's last span, which none of it begins before.
            let its = cells.ends.last().copied().unwrap_or(0);
            match cells.spans[its..].last_mut() {
                Some(last) if from <= last.1 => last.1 = last.1.max(to),
                _ => cells.spans.push((from, to)),
            }
        }
        cells.ends.resize(map.ny, cells.spans.len());
        cells
    }

    /// Adds a span to row `iy`, the last there is as yet, where none of the
    /// row begins after it.
    fn add(&mut self, iy: usize, (from, to): (usize, usize)) {
        let first = if iy == 0 { 0 } else { self.ends[iy - 1] };
        match self.spans[first..].last_mut() {
            Some(last) if from <= last.1 => last.1 = last.1.max(to),
            _ => self.spans.push((from, to)),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.spans.is_empty()
    }

    fn row(&self, iy: usize) -> &[(usize, usize)] {
        &self.spans[if iy == 0 { 0 } else { self.ends[iy - 1] }..self.ends[iy]]
    }

    /// Those that are among the `others` too.
    pub fn both(&self, others: &Cells) -> Cells {
        self.by_row(others, |a, b, _, out| {
            let (mut i, mut j) = (0, 0);
            while i < a.len() && j < b.len() {
                let (from, to) = (a[i].0.max(b[j].0), a[i].1.min(b[j].1));
                if to > from {
                    out.spans.push((from, to));
                }
                if a[i].1 < b[j].1 {
                    i += 1;
                } else {
                    j += 1;
                }
            }
        })
    }

    /// Those that are not among the `others`.
    pub fn without(&self, others: &Cells) -> Cells {
        self.by_row(others, |a, b, _, out| {
            let mut j = 0;
            for &(mut from, to) in a {
                while j < b.len() && b[j].1 <= from {
                    j += 1;
                }
                for &(gone, until) in b[j..].iter().take_while(|gone| gone.0 < to) {
                    if gone > from {
                        out.spans.push((from, gone));
                    }
                    from = until;
                }
                if to > from {
                    out.spans.push((from, to));
                }
            }
        })
    }

    /// These and the `others`.
    pub fn either(&self, others: &Cells) -> Cells {
        self.by_row(others, |mut a, mut b, iy, out| {
            while let Some(span) = match (a.first(), b.first()) {
                (Some(one), Some(other)) if other.0 < one.0 => b.split_off_first(),
                (Some(_), _) => a.split_off_first(),
                (None, _) => b.split_off_first(),
            } {
                out.add(iy, *span);
            }
        })
    }

    /// What `row` adds of each row of these and of the `others`.
    fn by_row(&self, others: &Cells, row: impl Fn(&[(usize, usize)], &[(usize, usize)], usize, &mut Cells)) -> Cells {
        let mut out = Cells {
            spans: Vec::with_capacity(self.spans.len().max(others.spans.len())),
            ends: Vec::with_capacity(self.ends.len()),
        };
        for iy in 0..self.ends.len() {
            row(self.row(iy), others.row(iy), iy, &mut out);
            out.ends.push(out.spans.len());
        }
        out
    }

    /// Each span, with the row it is of.
    pub fn spans(&self) -> impl Iterator<Item = (usize, usize, usize)> + '_ {
        (0..self.ends.len()).flat_map(|iy| self.row(iy).iter().map(move |&(from, to)| (iy, from, to)))
    }
}

/// How many cells of a row [`Tops`] holds the highest of, as one.
const TOGETHER: usize = 64;

/// A stock to be asked again and again how high it stands: with the highest
/// of every [`TOGETHER`] cells of a row at hand, so that a wide area costs no
/// look at each of its cells.
pub struct Tops<'a> {
    pub map: &'a HeightMap,
    tops: Vec<f32>,
    /// How many of them a row has.
    along: usize,
}

impl<'a> Tops<'a> {
    pub fn of(map: &'a HeightMap) -> Tops<'a> {
        let highest = |cells: &[f32]| cells.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let tops = map.z.chunks(map.nx.max(1)).flat_map(|row| row.chunks(TOGETHER).map(highest)).collect();
        Tops { map, tops, along: map.nx.div_ceil(TOGETHER) }
    }

    /// The highest the stock stands over `cells`, mm: None over none.
    pub fn highest(&self, cells: &Cells) -> Option<f64> {
        let mut top = f32::NEG_INFINITY;
        for (iy, from, to) in cells.spans() {
            let row = &self.map.z[iy * self.map.nx..(iy + 1) * self.map.nx];
            // The whole blocks within it, and the cells on either side.
            let (first, last) = (from.div_ceil(TOGETHER), to / TOGETHER);
            if first < last {
                let sides = row[from..first * TOGETHER].iter().chain(&row[last * TOGETHER..to]);
                let whole = &self.tops[iy * self.along + first..iy * self.along + last];
                top = sides.chain(whole).copied().fold(top, f32::max);
            } else {
                top = row[from..to].iter().copied().fold(top, f32::max);
            }
        }
        top.is_finite().then_some(top as f64)
    }
}

/// The highest `map` stands over `area`, mm: over the cells whose middles
/// lie in it. None where none does.
pub fn highest(map: &HeightMap, area: &[Region]) -> Option<f64> {
    let mut top = f32::NEG_INFINITY;
    rows_in(map.cell, map.start, [map.nx, map.ny], area, |iy, spans| {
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
    let (cell, [sx, sy]) = (map.cell, map.start);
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
            [sx + x0 as f64 * cell, sy + y0 as f64 * cell],
            [sx + x1 as f64 * cell, sy + y0 as f64 * cell],
            [sx + x1 as f64 * cell, sy + to as f64 * cell],
            [sx + x0 as f64 * cell, sy + to as f64 * cell],
        ]));
    };
    let mut last_row = 0;
    rows_in(map.cell, map.start, [map.nx, map.ny], area, |iy, spans| {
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

    /// The cells a round tool covers along lines, against how far each cell's
    /// middle is from them. If this fails, the wood a contour has cut away is
    /// looked for where it still stands, or beside where it does.
    #[test]
    fn cells_along_lines_are_those_within_reach_of_them() {
        let map = HeightMap::new(40.0, 30.0, 0.1);
        let lines = vec![
            vec![[5.03, 4.0], [20.0, 4.0], [22.0, 17.5], [22.0, 17.5], [8.0, 9.0], [5.03, 4.0]],
            vec![[30.0, -3.0], [44.0, 20.0]],
            vec![[33.01, 24.0], [33.01, 24.0]],
            vec![[1.0, 28.0], [12.0, 28.0]],
        ];
        for reach in [0.04, 1.5, 3.07] {
            let cells = Cells::along(&map, &lines, reach);
            let mut held = vec![false; map.nx * map.ny];
            for (iy, from, to) in cells.spans() {
                held[iy * map.nx + from..iy * map.nx + to].fill(true);
            }
            let mut wrong = 0;
            for iy in 0..map.ny {
                for ix in 0..map.nx {
                    let q = map.centre(ix, iy);
                    let off = lines
                        .iter()
                        .flat_map(|l| l.windows(2))
                        .map(|w| crate::geom::point_segment_distance(q, w[0], w[1]))
                        .fold(f64::INFINITY, f64::min);
                    // A cell right at the reach may be either.
                    wrong += usize::from((off - reach).abs() > 1e-6 && held[iy * map.nx + ix] != (off < reach));
                }
            }
            assert_eq!(wrong, 0, "{reach}");
            assert!(!cells.is_empty());
        }
        assert!(Cells::along(&map, &[], 3.0).is_empty());
        assert!(Cells::along(&map, &[vec![[60.0, 50.0], [70.0, 50.0]]], 3.0).is_empty());
    }

    /// The cells of areas and what is worked out of them, against a look at
    /// every cell of the grid. If this fails, how deep the wood stands over a
    /// pocket is read beside it.
    #[test]
    fn cells_of_areas_taken_together_and_apart_are_those_a_look_at_each_finds() {
        let map = HeightMap::new(40.0, 30.0, 0.1);
        let holed = Region::with_holes(rect(5.03, 5.0, 25.0, 15.0), vec![rect_cw(8.0, 7.0, 12.0, 11.05)]);
        let slanted = Region::new(vec![[-3.0, 2.0], [31.0, 9.0], [44.0, 33.0], [9.0, 14.03]]);
        let areas = [vec![holed], vec![slanted], vec![Region::new(rect(1.0, 1.0, 9.0, 8.0)), Region::new(rect(20.0, 12.0, 26.0, 29.0))], Vec::new()];
        let has = |cells: &Cells, ix: usize, iy: usize| cells.row(iy).iter().any(|&(from, to)| from <= ix && ix < to);
        for a in &areas {
            for b in &areas {
                let [first, other] = [a, b].map(|area| Cells::of(&map, area));
                let (both, without, either) = (first.both(&other), first.without(&other), first.either(&other));
                for iy in 0..map.ny {
                    for ix in 0..map.nx {
                        let [in_a, in_b] = [a, b].map(|area| area.iter().any(|r| r.contains(map.centre(ix, iy))));
                        let said = [&first, &both, &without, &either].map(|cells| has(cells, ix, iy));
                        assert_eq!(said, [in_a, in_a && in_b, in_a && !in_b, in_a || in_b], "{ix} {iy}");
                    }
                }
            }
        }
        assert!(Cells::of(&map, &[]).is_empty() && !Cells::of(&map, &areas[0]).is_empty());
    }

    /// On a grid that starts short of the stock's corner, or in from it, as a
    /// side after a turn has it, the cells of an area are still those whose
    /// middles lie in it. If this fails, what is left is looked for a part
    /// of a cell off where it stands.
    #[test]
    fn cells_of_areas_on_a_grid_that_starts_off_the_corner_are_those_whose_middles_lie_in_them() {
        let holed = Region::with_holes(rect(5.03, 5.0, 25.0, 15.0), vec![rect_cw(8.0, 7.0, 12.0, 11.05)]);
        let slanted = Region::new(vec![[-3.0, 2.0], [31.0, 9.0], [44.0, 33.0], [9.0, 14.03]]);
        let near = Region::new(rect(0.013, 0.027, 3.991, 2.983));
        for start in [[-0.043, -0.031], [-0.017, 0.044], [0.036, -0.012]] {
            let map = HeightMap { start, ..HeightMap::new(40.0, 30.0, 0.1) };
            for area in [vec![holed.clone()], vec![slanted.clone()], vec![near.clone()]] {
                let cells = Cells::of(&map, &area);
                let mut found = 0;
                for iy in 0..map.ny {
                    for ix in 0..map.nx {
                        let inside = area.iter().any(|r| r.contains(map.centre(ix, iy)));
                        let said = cells.row(iy).iter().any(|&(from, to)| from <= ix && ix < to);
                        assert_eq!(said, inside, "{start:?}: {ix} {iy} at {:?}", map.centre(ix, iy));
                        found += usize::from(inside);
                    }
                }
                assert!(found > 1000, "{start:?}: {found}");
            }
        }
    }

    #[test]
    fn the_highest_over_cells_is_the_highest_of_any_of_them() {
        let mut map = block();
        for (k, z) in map.z.iter_mut().enumerate() {
            *z = -((k * 7919 % 4001) as f32) / 1000.0;
        }
        let tops = Tops::of(&map);
        for k in 0..60 {
            let (x, y) = (0.3 * k as f64, 0.2 * k as f64);
            let area = [Region::new(rect(x, y, x + 0.05 + 0.37 * k as f64, y + 0.15 + 0.1 * k as f64))];
            let cells = Cells::of(&map, &area);
            let by_hand = cells.spans().flat_map(|(iy, from, to)| map.z[iy * map.nx + from..iy * map.nx + to].iter().copied()).reduce(f32::max);
            assert_eq!(tops.highest(&cells), by_hand.map(f64::from), "{k}");
            assert_eq!(tops.highest(&cells), highest(&map, &area), "{k}");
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
