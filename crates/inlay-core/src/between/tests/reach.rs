//! How far a place left between the sides reaches to be a part's, and how
//! that stands beside what joins the part.
//!
//! - A place is a part's where it lies in a way through of it, touches it,
//!   or reaches it through one cell that stands: a ledge a cell wide, cut
//!   from one face only, between the web and the part. A cell of another
//!   part is no ledge: a web beside it is that part's alone. A web two
//!   standing cells away is not the part's. The reach of one cell is a
//!   choice, the owner's to change.
//! - What is left between and what joins read the cells round a place
//!   differently, by design: a place is a part's within a cell of it,
//!   corner to corner counted, so that no warning is lost; material joins a
//!   part only side to side with a cell of the part that stands, for a
//!   corner holds nothing and an open cell of the part holds nothing.

use std::collections::HashMap;

use super::*;
use crate::between::stands::Stands;
use crate::between::tabs::Tab;
use crate::between::web;
use crate::timeline::tests::stock_after;

/// The cell of every material here, mm.
const CELL: f64 = 0.05;

/// The part, 12 by 10, its edges on the cells' edges.
const PART: [f64; 4] = [14.0, 10.0, 26.0, 20.0];

/// The material across and along the case: 40 by 30, a whole number of
/// cells; 40.02 by 30.02, the grid ends short of its far edges (e > 0);
/// 40.03 by 30.03, it runs past them (e < 0).
const SIZES: [[f64; 2]; 3] = [[40.0, 30.0], [40.02, 30.02], [40.03, 30.03]];

/// A place given across and along the case in the drawing's frame: across
/// X, `u` is X; across Y, `u` is Y.
fn point(across: usize, [u, v]: [f64; 2]) -> [f64; 2] {
    if across == 0 {
        [u, v]
    } else {
        [v, u]
    }
}

fn xy(across: usize, [u0, v0, u1, v1]: [f64; 4]) -> [f64; 4] {
    let ([x0, y0], [x1, y1]) = (point(across, [u0, v0]), point(across, [u1, v1]));
    [x0, y0, x1, y1]
}

/// Side 1 pockets the strip beside the part's right edge 3 deep, up to the
/// edge; side 2 pockets the strip 2 deep, but for `gap` mm beside the part:
/// a web 1 thick, and between it and the part a ledge `gap` wide, 3 thick,
/// cut from side 1 only. Laid across the axis the turn reverses.
fn ledged(size: [f64; 2], about: Axis, gap: f64) -> Timeline {
    let across = if about == Axis::Y { 0 } else { 1 };
    let [x0, y0, x1, y1] = xy(across, PART);
    let part = (placed(1, [x0, y0], [x1 - x0, y1 - y0, T]), plate(x1 - x0, y1 - y0, T));
    let shapes = vec![shape(10, xy(across, [26.0, 8.0, 32.0, 22.0])), shape(11, xy(across, [26.0 + gap, 8.0, 32.0, 22.0]))];
    let [w, h] = point(across, size);
    let (p, maps) = sized(w, h, &[part], shapes, vec![pocket("one", vec![10], 3.0), turn("t", about), pocket("web", vec![11], 2.0)]);
    let grid = Grid::of(&p).unwrap();
    assert_eq!(grid.cell, CELL, "{grid:?}");
    run(&p, &maps)
}

/// The ledge one cell wide: the web is said with the part, as thick as it
/// is, and the step that cut it is told it stops short.
fn a_ledge_a_cell_wide(size: [f64; 2], about: Axis) {
    let why = format!("{size:?} about {about:?}");
    let across = if about == Axis::Y { 0 } else { 1 };
    let t = ledged(size, about, CELL);
    let model = &t.models[0];
    let left = model.turned.left_between.as_ref().unwrap_or_else(|| panic!("{why}: nothing left between"));
    assert_eq!((left.places, left.thickest, left.between), (1, 1.0, [1, 2]), "{why}: {left:#?}");
    assert!(inside(left.at, xy(across, [26.05, 8.0, 32.0, 22.0])), "{why}: {left:?}");
    // The strip past the ledge, 5.95 by 14, less the corners side 2's bit
    // leaves, which side 1 alone cut.
    assert!(left.area > 80.0 && left.area < 83.4, "{why}: {}", left.area);
    let last = left.last_cut.as_ref().expect("the later step");
    assert_eq!((last.step_id.as_str(), last.side, last.short_by, last.meets), ("web", 2, 1.0, 3.0), "{why}");
    let short = t.steps[2].short_of.as_ref().unwrap_or_else(|| panic!("{why}: the web's step is told nothing"));
    assert_eq!((short.from_side, short.places, short.short_by, short.meets), (1, 1, 1.0, 3.0), "{why}");
    assert!(t.steps[0].short_of.is_none(), "{why}");
}

/// The ledge two cells wide: the web is no part's, and nothing is said of
/// it. One cell is the reach chosen; whether two should reach is open to
/// the owner.
fn a_ledge_two_cells_wide(size: [f64; 2], about: Axis) {
    let why = format!("{size:?} about {about:?}");
    let t = ledged(size, about, 2.0 * CELL);
    assert_eq!(t.models[0].turned.left_between, None, "{why}");
    assert!(t.steps.iter().all(|s| s.short_of.is_none()), "{why}");
}

#[test]
fn a_web_a_ledge_of_one_cell_from_a_part_is_said_whole_about_x() {
    a_ledge_a_cell_wide(SIZES[0], Axis::X);
}

#[test]
fn a_web_a_ledge_of_one_cell_from_a_part_is_said_whole_about_y() {
    a_ledge_a_cell_wide(SIZES[0], Axis::Y);
}

#[test]
fn a_web_a_ledge_of_one_cell_from_a_part_is_said_short_about_x() {
    a_ledge_a_cell_wide(SIZES[1], Axis::X);
}

#[test]
fn a_web_a_ledge_of_one_cell_from_a_part_is_said_short_about_y() {
    a_ledge_a_cell_wide(SIZES[1], Axis::Y);
}

#[test]
fn a_web_a_ledge_of_one_cell_from_a_part_is_said_past_about_x() {
    a_ledge_a_cell_wide(SIZES[2], Axis::X);
}

#[test]
fn a_web_a_ledge_of_one_cell_from_a_part_is_said_past_about_y() {
    a_ledge_a_cell_wide(SIZES[2], Axis::Y);
}

#[test]
fn a_web_two_standing_cells_from_a_part_is_not_said() {
    for size in SIZES {
        for about in [Axis::X, Axis::Y] {
            a_ledge_two_cells_wide(size, about);
        }
    }
}

/// The stock given cell by cell beside a part: the rules read alone.
struct Given {
    p: Project,
    maps: Maps,
    map: ModelMap,
    /// Whole stock: the top at 0, the underside at the stock's bottom.
    z: Vec<f32>,
    under: Vec<f32>,
}

impl Given {
    /// The part [`PART`] on a material 40 by 30, turned about Y.
    fn new() -> Given {
        let part = (placed(1, [PART[0], PART[1]], [12.0, 10.0, T]), plate(12.0, 10.0, T));
        let shapes = vec![shape(10, [34.0, 24.0, 39.0, 29.0])];
        let steps = vec![pocket("one", vec![10], 1.0), turn("t", Axis::Y), pocket("two", vec![10], 1.0)];
        let (p, maps) = sized(40.0, 30.0, std::slice::from_ref(&part), shapes, steps);
        let grid = Grid::of(&p).unwrap();
        let map = ModelMap::new(&part.1, &part.0, grid, T).unwrap();
        let n = grid.nx * grid.ny;
        Given { p, maps, map, z: vec![0.0; n], under: vec![-T as f32; n] }
    }

    fn nx(&self) -> usize {
        self.map.grid().nx
    }

    /// Sets cells `i0..i1` by `j0..j1` to a top and an underside.
    fn set(&mut self, [i0, j0, i1, j1]: [usize; 4], z: f32, under: f32) {
        let nx = self.nx();
        for j in j0..j1 {
            for i in i0..i1 {
                (self.z[j * nx + i], self.under[j * nx + i]) = (z, under);
            }
        }
    }

    /// The part's cells: i0, j0, i1, j1, the first past the last.
    fn part(&self) -> [usize; 4] {
        cells_of(&self.map)
    }

    /// A second part, a plate `size` mm with its corner at `at`, on the
    /// same grid: its cells only, not in the list.
    fn other(&self, at: [f64; 2], size: [f64; 2]) -> ModelMap {
        let placed = placed(2, at, [size[0], size[1], T]);
        ModelMap::new(&plate(size[0], size[1], T), &placed, self.map.grid(), T).unwrap()
    }

    /// The places left between of the part and of `other`, as `web::places`
    /// finds them: each by its size and the parts it is of, 0 the part, 1
    /// the other.
    fn read_beside(&self, other: &ModelMap) -> Vec<(usize, Vec<usize>)> {
        let mut cache = Cache::default();
        run_in(&self.p, &self.maps, &mut cache);
        let stock = stock_after(&cache, &self.p, self.p.steps.len() - 1).unwrap();
        let stands = Stands::given(&self.z, &self.under, &self.map);
        web::places(&stock, &stands, &[&self.map, other], &[]).into_iter().map(|p| (p.cells.len(), p.parts)).collect()
    }

    /// An open moat `wide` cells round the part.
    fn moat(&mut self, wide: usize) {
        let [i0, j0, i1, j1] = self.part();
        self.set([i0 - wide, j0 - wide, i1 + wide, j1 + wide], -3.0, -3.0);
        // The part itself stands whole again.
        self.set([i0, j0, i1, j1], 0.0, -T as f32);
    }

    /// The places left between of the part, as `web::places` finds them,
    /// by their sizes; and how many places join it, as `still_joined` says.
    fn read(&self) -> (Vec<usize>, usize) {
        self.read_but(&[])
    }

    /// As [`Given::read`], the cells of `not`, a mask over the map, a tab's.
    fn read_but(&self, not: &[bool]) -> (Vec<usize>, usize) {
        let mut cache = Cache::default();
        run_in(&self.p, &self.maps, &mut cache);
        let stock = stock_after(&cache, &self.p, self.p.steps.len() - 1).unwrap();
        let stands = Stands::given(&self.z, &self.under, &self.map);
        let places = web::places(&stock, &stands, &[&self.map], not);
        let sizes = places.iter().filter(|p| p.parts == [0]).map(|p| p.cells.len()).collect();
        let checked = [(1, "part 1", &self.map)];
        let kept = crate::between::seen(&mut Seen::default(), &self.p, &checked, &crate::between::edge_maps::EdgeMaps::none());
        let sides = kept.sides(&checked);
        let ids: Vec<String> = self.p.steps.iter().map(|s| s.id.clone()).collect();
        let numbers = crate::turn::side_numbers(&self.p);
        let (tabs, tab_of): (Vec<Tab>, HashMap<usize, usize>) = (Vec::new(), HashMap::new());
        let joins = crate::between::joins::Joins { stock: &stands, sides: &sides, now: 1, tabs: &tabs, tab_of: &tab_of, ids: &ids, numbers: &numbers };
        let joined = crate::between::joins::still_joined(&self.map, false, &joins);
        (sizes, joined.places)
    }
}

/// A part's cells, a box: i0, j0, i1, j1, the first past the last.
fn cells_of(map: &ModelMap) -> [usize; 4] {
    let g = map.grid();
    let holds: Vec<(usize, usize)> = (0..g.nx * g.ny).map(|c| (c % g.nx, c / g.nx)).filter(|&(i, j)| map.at(i, j).top.is_some()).collect();
    let (i0, j0) = (holds.iter().map(|h| h.0).min().unwrap(), holds.iter().map(|h| h.1).min().unwrap());
    let (i1, j1) = (holds.iter().map(|h| h.0).max().unwrap() + 1, holds.iter().map(|h| h.1).max().unwrap() + 1);
    assert_eq!(holds.len(), (i1 - i0) * (j1 - j0));
    [i0, j0, i1, j1]
}

/// A second part B beside the part A, touching it at a corner or along an
/// edge, with an open moat 10 cells wide round A and B standing whole; a
/// web 1 thick 80 cells wide beside B where B touches A, a cell from A's
/// edge, the open moat between. The web is B's and not A's: B's cell
/// beside it and beside A is a part's, no ledge of the stock.
#[test]
fn a_web_beside_another_part_is_not_a_part_s_through_the_other_s_cell() {
    // At A's upper right corner: B in the quarter past it, the web below B
    // and right of A, against B's lower edge.
    let mut given = Given::new();
    given.moat(10);
    let [_, _, i1, j1] = given.part();
    let b = given.other([PART[2], PART[3]], [4.0, 4.0]);
    let [b0, c0, b1, c1] = cells_of(&b);
    assert_eq!((b0, c0), (i1, j1), "B starts where A ends, at the corner");
    given.set([b0, c0, b1, c1], 0.0, -T as f32);
    given.set([i1 + 1, j1 - 60, i1 + 81, j1], -3.0, -4.0);
    assert_eq!(given.read_beside(&b), vec![(80 * 60, vec![1])]);
    // Along A's right edge: B a strip beside it, the web below B and right
    // of A, against B's lower edge.
    let mut given = Given::new();
    given.moat(10);
    let [_, j0, i1, _] = given.part();
    let b = given.other([PART[2], PART[1] + 4.0], [4.0, 2.0]);
    let [b0, c0, b1, c1] = cells_of(&b);
    assert_eq!((b0, c0), (i1, j0 + 80), "B starts where A ends, along its edge");
    given.set([b0, c0, b1, c1], 0.0, -T as f32);
    given.set([i1 + 1, c0 - 50, i1 + 81, c0], -3.0, -4.0);
    assert_eq!(given.read_beside(&b), vec![(80 * 50, vec![1])]);
}

/// As the web of a ledge below, the web up to B, which touches A at its
/// upper right corner: the web reaches A through the column of the stock
/// that stands, so it is A's as well as B's; with the column open, B's
/// only.
#[test]
fn a_web_reaches_a_part_through_one_cell_that_stands_with_another_part_near() {
    let mut given = Given::new();
    given.moat(10);
    let [_, j0, i1, j1] = given.part();
    let b = given.other([PART[2], PART[3]], [4.0, 4.0]);
    let [b0, c0, b1, c1] = cells_of(&b);
    assert_eq!((b0, c0), (i1, j1), "B starts where A ends, at the corner");
    given.set([b0, c0, b1, c1], 0.0, -T as f32);
    let (ledge, web) = ([i1, j0 + 50, i1 + 1, j1], [i1 + 1, j0 + 50, i1 + 81, j1]);
    given.set(web, -3.0, -4.0);
    given.set(ledge, 0.0, -3.0);
    assert_eq!(given.read_beside(&b), vec![(80 * 150, vec![0, 1])]);
    given.set(ledge, -3.0, -3.0);
    assert_eq!(given.read_beside(&b), vec![(80 * 150, vec![1])]);
}

/// Beside the part's right edge, over 100 rows, a column one cell wide and
/// past it a web 1 thick, 80 cells out to the whole stock; an open moat 10
/// cells wide everywhere else. The web reaches the part through the column
/// where the column stands, 3 thick, cut from one face only; not where it
/// is open, nor where it is a tab's. The web's cells are its own either way.
#[test]
fn a_web_reaches_a_part_through_one_cell_that_stands_not_open_nor_a_tab_s() {
    let mut given = Given::new();
    given.moat(10);
    let [_, j0, i1, _] = given.part();
    let (ledge, web) = ([i1, j0 + 50, i1 + 1, j0 + 150], [i1 + 1, j0 + 50, i1 + 81, j0 + 150]);
    given.set(web, -3.0, -4.0);
    given.set(ledge, 0.0, -3.0);
    assert_eq!(given.read().0, vec![80 * 100]);
    let nx = given.nx();
    let mut not = vec![false; given.z.len()];
    for j in ledge[1]..ledge[3] {
        not[j * nx + i1] = true;
    }
    assert_eq!(given.read_but(&not).0, Vec::<usize>::new());
    given.set(ledge, -3.0, -3.0);
    assert_eq!(given.read().0, Vec::<usize>::new());
}

/// A web 1 thick in the quarter past the part's upper right corner, 100
/// cells square, running out to the whole stock; an open moat 10 cells
/// wide everywhere else round the part. The web touches the part only at
/// a corner: it is said left between the sides with the part, but it joins
/// nothing, and the part reads joined nowhere. They differ by design: a
/// corner is within a cell, so the web is the part's and its warning is
/// given; material held at a corner, the width of nothing, holds nothing.
#[test]
fn a_web_at_a_part_s_corner_is_left_between_but_joins_nothing() {
    let mut given = Given::new();
    given.moat(10);
    let [_, _, i1, j1] = given.part();
    given.set([i1, j1, i1 + 100, j1 + 100], -3.0, -4.0);
    assert_eq!(given.read(), (vec![100 * 100], 0));
    // One cell moved in along the part's top edge, it touches side to side
    // and joins, as thick as it is: the rule of the corner alone differs.
    given.set([i1 - 1, j1, i1, j1 + 1], -3.0, -4.0);
    assert_eq!(given.read(), (vec![100 * 100 + 1], 1));
}

/// The part's right column cut open over 100 rows, the stock open there by
/// every view, and a web 1 thick beside that stretch only, 80 cells out to
/// the whole stock; an open moat 10 cells wide everywhere else. The web is
/// beside cells the part holds, so it is said with the part; it is beside
/// no cell of the part that stands, so it joins nothing. They differ by
/// design: a cell of the part that is open holds nothing to join, and
/// what is left there is still to be told of.
#[test]
fn a_web_beside_an_open_cell_of_a_part_is_left_between_but_joins_nothing() {
    let mut given = Given::new();
    given.moat(10);
    let [_, j0, i1, _] = given.part();
    given.set([i1 - 1, j0 + 50, i1, j0 + 150], -3.0, -3.0);
    given.set([i1, j0 + 50, i1 + 80, j0 + 150], -3.0, -4.0);
    assert_eq!(given.read(), (vec![80 * 100], 0));
}
