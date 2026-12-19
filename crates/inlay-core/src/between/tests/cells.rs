//! One cell, read as it is. Every side is cut on the one sheet of cells
//! ([`crate::sheet`]), so the check reads each cell as the views hold it and
//! guesses nothing from the cells beside it: cuts that meet leave nothing
//! standing, a web is as thick as it is, a ledge or a lip one cell wide is
//! a ledge or a lip, and what is left between the sides, what joins a part
//! and a tab's edge agree cell for cell.
//!
//! Each case is taken on a material of a whole number of cells, on one whose
//! grid ends short of its far edges (e > 0) and on one whose grid runs past
//! them (e < 0); about X, about Y, about X then Y, and twice about Y. Along
//! each axis a turn of the list reverses, the case is laid across it.

use super::joins::contour;
use super::*;
use crate::between::stands::Stands;
use crate::between::JointKind;
use crate::project::TabAt;
use crate::timeline::tests::stock_after;
use crate::timeline::Workpiece;
use crate::turn::Turn;

/// The cell of every material here, mm.
const CELL: f64 = 0.05;

/// The material's size against the cells.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Size {
    /// 40 by 30: a whole number of cells.
    Whole,
    /// 40.02 by 30.02: the grid ends 0.02 short of the far edges, e > 0.
    Short,
    /// 40.03 by 30.03: the grid runs 0.02 past them, e < 0.
    Past,
}

impl Size {
    /// Across and along the case, mm.
    fn uv(self) -> [f64; 2] {
        match self {
            Size::Whole => [40.0, 30.0],
            Size::Short => [40.02, 30.02],
            Size::Past => [40.03, 30.03],
        }
    }
}

/// The axes the material lies reversed along in some stretch of a list
/// turned by `turns`, by number, X 0 and Y 1: a case is laid across each.
fn acrosses(turns: &[Axis]) -> Vec<usize> {
    let (mut lie, mut reversed) = (Lie::FIRST, [false; 2]);
    for &about in turns {
        lie = lie.turned(Turn::over(about));
        for (k, r) in reversed.iter_mut().enumerate() {
            *r |= lie.rotation()[k][k] < 0;
        }
    }
    (0..2).filter(|&k| reversed[k]).collect()
}

/// A place given across and along the case, `u` and `v`, in the drawing's
/// frame: across X, `u` is X; across Y, `u` is Y.
fn point(across: usize, [u, v]: [f64; 2]) -> [f64; 2] {
    if across == 0 {
        [u, v]
    } else {
        [v, u]
    }
}

/// A rectangle `u0, v0, u1, v1` in the drawing's frame.
fn xy(across: usize, [u0, v0, u1, v1]: [f64; 4]) -> [f64; 4] {
    let ([x0, y0], [x1, y1]) = (point(across, [u0, v0]), point(across, [u1, v1]));
    [x0, y0, x1, y1]
}

fn region(across: usize, id: u32, rect: [f64; 4]) -> DesignRegion {
    shape(id, xy(across, rect))
}

/// A plate part over a rectangle given across and along the case.
fn part(across: usize, rect: [f64; 4]) -> (PlacedModel, Vec<Triangle>) {
    let [x0, y0, x1, y1] = xy(across, rect);
    (placed(1, [x0, y0], [x1 - x0, y1 - y0, T]), plate(x1 - x0, y1 - y0, T))
}

/// The list: side 1's steps `one`, the first turn, side 2's steps `two`;
/// after a second turn, a pocket 1 deep of a square far off, on side 3.
/// The grid is checked to be of the size said.
fn project(size: Size, across: usize, parts: &[(PlacedModel, Vec<Triangle>)], mut shapes: Vec<DesignRegion>, one: Vec<Step>, two: Vec<Step>, turns: &[Axis]) -> (Project, Maps) {
    let mut steps = one;
    steps.push(turn("t", turns[0]));
    steps.extend(two);
    if let Some(&second) = turns.get(1) {
        steps.push(turn("u", second));
        shapes.push(region(across, 99, [34.0, 24.0, 39.0, 29.0]));
        steps.push(pocket("three", vec![99], 1.0));
    }
    let [w, h] = point(across, size.uv());
    let (p, maps) = sized(w, h, parts, shapes, steps);
    let grid = Grid::of(&p).unwrap();
    assert_eq!(grid.cell, CELL, "{grid:?}");
    let e = crate::sheet::offset(size.uv()[0], CELL, if across == 0 { grid.nx } else { grid.ny });
    let right = match size {
        Size::Whole => e == 0.0,
        Size::Short => e > 0.01,
        Size::Past => e < -0.01,
    };
    assert!(right, "{size:?}: e = {e}");
    (p, maps)
}

/// The list taken through, every step clean, and the stock after it.
fn taken(p: &Project, maps: &Maps) -> (Timeline, Rc<Workpiece>) {
    let mut cache = Cache::default();
    let t = run_in(p, maps, &mut cache);
    let stock = stock_after(&cache, p, p.steps.len() - 1).expect("kept");
    (t, stock)
}

/// Each cell of the stock: its middle, across and along the case, in the
/// drawing's frame, and how thick it is, 0 where it is open.
fn cells(stock: &Workpiece, p: &Project, across: usize) -> Vec<([f64; 2], f32)> {
    let stands = Stands::of(stock).expect("after a turn");
    let [w, h, _] = crate::views::size_of(p);
    let lie = stock.lie();
    (0..stands.nx * stands.ny)
        .map(|c| {
            let at = point(across, lie.plan_point(stands.centre(c), w, h));
            (at, if stands.open(c) { 0.0 } else { stands.thick(c) })
        })
        .collect()
}

fn near(v: f32, to: f64) -> bool {
    (f64::from(v) - to).abs() < 1e-3
}

fn why(size: Size, turns: &[Axis], across: usize) -> String {
    format!("{size:?}, turned {turns:?}, across {}", ["X", "Y"][across])
}

/// A pentagon of no symmetry and a rectangle whose edges lie on no cell's
/// edge, each pocketed 3 deep from side 1 and 3 deep from side 2, meeting:
/// no cell stands cut from one face only, and as many are open as side 1
/// cut.
fn meet(size: Size, turns: &[Axis]) {
    for across in acrosses(turns) {
        let why = why(size, turns, across);
        let mut outer: Vec<[f64; 2]> = [[10.0, 6.0], [24.0, 5.0], [22.0, 13.0], [15.0, 15.0], [9.0, 11.0]].into_iter().map(|p| point(across, p)).collect();
        if across == 1 {
            outer.reverse();
        }
        let shapes = vec![DesignRegion { outer, ..shape(10, [0.0; 4]) }, region(across, 11, [26.02, 8.03, 33.01, 20.04])];
        let (p, maps) = project(size, across, &[], shapes, vec![pocket("one", vec![10, 11], 3.0)], vec![pocket("two", vec![10, 11], 3.0)], turns);
        let mut cache = Cache::default();
        run_in(&p, &maps, &mut cache);
        let cut = stock_after(&cache, &p, 0).unwrap().map.z.iter().filter(|&&z| z < -1e-3).count();
        assert!(cut > 50_000, "{why}: {cut}");
        let end = stock_after(&cache, &p, p.steps.len() - 1).unwrap();
        // Side 3's square, cut from one face, is left out.
        let mine = cells(&end, &p, across).into_iter().filter(|([u, v], _)| !(*u > 33.9 && *v > 23.9));
        let (mut open, mut one) = (0, Vec::new());
        for (at, thick) in mine {
            if thick == 0.0 {
                open += 1;
            } else if !near(thick, T) {
                one.push((at, thick));
            }
        }
        assert_eq!((one.len(), open), (0, cut), "{why}: {:?}", &one[..one.len().min(5)]);
    }
}

/// The part, 12 by 10, its edges on the cells' edges.
const PART: [f64; 4] = [14.0, 10.0, 26.0, 20.0];

/// The four strips of the frame round [`PART`], 6 wide: left and right the
/// frame's height, below and above its width.
fn frame(across: usize) -> Vec<DesignRegion> {
    vec![
        region(across, 10, [8.0, 4.0, 14.0, 26.0]),
        region(across, 11, [26.0, 4.0, 32.0, 26.0]),
        region(across, 12, [8.0, 4.0, 32.0, 10.0]),
        region(across, 13, [8.0, 20.0, 32.0, 26.0]),
    ]
}

/// Side 1 pockets the frame round the part 3 deep; side 2 pockets the left,
/// lower and upper strips 3 deep, meeting it, then the right strip 2 deep:
/// a web 1 thick beside the part's right edge, all that holds it. It is said
/// with its thickness and its place, and what is left between the sides and
/// what joins the part agree: the 200 cells of the web along the part's
/// edge, 10 long, as thick as the web.
fn web(size: Size, turns: &[Axis]) {
    for across in acrosses(turns) {
        let why = why(size, turns, across);
        let (p, maps) = project(
            size,
            across,
            &[part(across, PART)],
            frame(across),
            vec![pocket("one", vec![10, 11, 12, 13], 3.0)],
            vec![pocket("meet", vec![10, 12, 13], 3.0), pocket("web", vec![11], 2.0)],
            turns,
        );
        let t = run(&p, &maps);
        let model = &t.models[0];
        assert!(model.cut_loose.is_none(), "{why}");
        let left = model.turned.left_between.as_ref().unwrap_or_else(|| panic!("{why}: nothing left between"));
        assert_eq!((left.places, left.thickest, left.between), (1, 1.0, [1, 2]), "{why}: {left:#?}");
        assert!(inside(left.at, xy(across, [26.0, 10.0, 32.0, 20.0])), "{why}: {left:?}");
        // The strip beside the part, 6 by 10, and the corners the meeting
        // pocket's bit leaves at its far end, which the web's pocket cuts.
        assert!(left.area > 59.9 && left.area < 61.5, "{why}: {}", left.area);
        let last = left.last_cut.as_ref().expect("the later step");
        assert_eq!((last.step_id.as_str(), last.side, last.short_by, last.meets), ("web", 2, 1.0, 3.0), "{why}");
        let went = t.steps.iter().find(|s| s.step_id == "web").unwrap();
        let short = went.short_of.as_ref().unwrap_or_else(|| panic!("{why}: the web's step is told nothing"));
        assert_eq!((short.from_side, short.places, short.short_by), (1, 1, 1.0), "{why}");
        let joined = model.turned.still_joined.as_ref().unwrap();
        assert_eq!((joined.places, joined.tabs, joined.others, joined.thinnest), (1, 0, 1, Some(1.0)), "{why}: {joined:#?}");
        let joint = &joined.list[0];
        assert_eq!((joint.kind, joint.thickest, joint.thinnest, joint.length), (JointKind::Other, left.thickest, left.thickest, 10.0), "{why}: {joint:?}");
        assert!(inside(joint.at, xy(across, [26.0, 10.0, 26.05, 20.0])), "{why}: {joint:?}");
    }
}

/// A pocket 3 deep from each side over the same 10 by 14, the one of side
/// `short` ending a cell short of the other's: a ledge one cell wide along
/// that edge, 3 thick, cut from the other side only; open where both cut,
/// and whole round them. Read over rows away from the pockets' corners.
fn ledge(size: Size, turns: &[Axis], short: usize) {
    for across in acrosses(turns) {
        let why = why(size, turns, across);
        let (full, cut_short) = ([10.0, 8.0, 20.0, 22.0], [10.0, 8.0, 20.0 - CELL, 22.0]);
        let (a, b) = if short == 2 { (full, cut_short) } else { (cut_short, full) };
        let (p, maps) = project(size, across, &[], vec![region(across, 10, a), region(across, 11, b)], vec![pocket("one", vec![10], 3.0)], vec![pocket("two", vec![11], 3.0)], turns);
        let (_, stock) = taken(&p, &maps);
        let mut ledge = 0;
        for ([u, v], thick) in cells(&stock, &p, across) {
            if !(12.0..18.0).contains(&v) {
                continue;
            }
            let want = if !(10.0..=20.0).contains(&u) {
                T
            } else if u < 20.0 - CELL {
                0.0
            } else {
                3.0
            };
            assert!(near(thick, want), "{why}: at {u:.3} {v:.3}, {thick} thick, not {want}");
            ledge += usize::from(want == 3.0);
        }
        assert_eq!(ledge, 120, "{why}");
    }
}

fn ledge_cut_from_side_1(size: Size, turns: &[Axis]) {
    ledge(size, turns, 2);
}

fn ledge_cut_from_side_2(size: Size, turns: &[Axis]) {
    ledge(size, turns, 1);
}

/// Side 1 pockets the frame round the part 3 deep; side 2 the same frame 3
/// deep but for the column of cells beside the part's right edge, the
/// frame's height: a lip one cell wide, 3 thick, that runs out to the whole
/// material beyond the frame and is all that holds the part. Read as it is,
/// and the part said joined by it, 3 thick: along the part's edge, its 10
/// and the corners of side 2's pocket beside it at either end, which side 1
/// alone cut too.
fn lip(size: Size, turns: &[Axis]) {
    for across in acrosses(turns) {
        let why = why(size, turns, across);
        let mut shapes = frame(across);
        shapes.extend([
            region(across, 20, [8.0, 4.0, 26.0, 10.0]),
            region(across, 21, [8.0, 20.0, 26.0, 26.0]),
            region(across, 22, [26.0 + CELL, 4.0, 32.0, 26.0]),
        ]);
        let (p, maps) = project(size, across, &[part(across, PART)], shapes, vec![pocket("one", vec![10, 11, 12, 13], 3.0)], vec![pocket("two", vec![10, 20, 21, 22], 3.0)], turns);
        let (t, stock) = taken(&p, &maps);
        let mut lip = 0;
        for ([u, v], thick) in cells(&stock, &p, across) {
            if (26.0..26.0 + CELL).contains(&u) && (4.5..25.5).contains(&v) {
                assert!(near(thick, 3.0), "{why}: the lip at {u:.3} {v:.3} is {thick} thick");
                lip += 1;
            }
        }
        assert_eq!(lip, 420, "{why}");
        let model = &t.models[0];
        assert!(model.cut_loose.is_none(), "{why}");
        assert_eq!(model.turned.left_between, None, "{why}");
        let joined = model.turned.still_joined.as_ref().unwrap();
        assert_eq!((joined.places, joined.tabs, joined.others, joined.thinnest), (1, 0, 1, Some(3.0)), "{why}: {joined:#?}");
        let joint = &joined.list[0];
        assert_eq!((joint.kind, joint.thickest, joint.thinnest), (JointKind::Other, 3.0, 3.0), "{why}: {joint:?}");
        assert!(joint.length >= 10.0 && joint.length < 13.5, "{why}: {joint:?}");
        assert!(inside(joint.at, xy(across, [25.9, 9.0, 26.2, 21.0])), "{why}: {joint:?}");
    }
}

/// The tabbed part, 11.9875 by 10: its right edge a quarter of a cell short
/// of a cell's edge, so that the kerf outside it, the bit's 3.175 and the
/// finishing allowance's 0.1, ends a quarter of a cell past one, at 29.2625.
const TABBED: [f64; 4] = [14.0, 10.0, 25.9875, 20.0];

/// The part contoured right through on side 1 with a tab 3 wide and 1 thick
/// in the middle of its right and left edges; on side 2, a pocket 0.6 deep
/// over the rectangle `rebate`, of the step `id`: the tabs held, what joins
/// the part, and each cell of the stock.
fn tabbed(size: Size, turns: &[Axis], across: usize, id: &str, rebate: [f64; 4]) -> (Timeline, Vec<([f64; 2], f32)>) {
    let ats = if across == 0 { [1.5, 3.5] } else { [2.5, 0.5] };
    let tabs = ats.into_iter().map(|at| TabAt { shape: 18, ring: 0, at }).collect();
    let (p, maps) = project(size, across, &[part(across, TABBED)], vec![region(across, 18, TABBED), region(across, 19, rebate)], vec![contour("round", vec![18], tabs)], vec![pocket(id, vec![19], 0.6)], turns);
    let (t, stock) = taken(&p, &maps);
    assert_eq!(t.models[0].turned.left_between, None, "{}", why(size, turns, across));
    let cells = cells(&stock, &p, across);
    (t, cells)
}

/// The thicknesses of the cells of the column whose middle is `u`, over the
/// middle of the right tab, along the case.
fn column(cells: &[([f64; 2], f32)], u: f64) -> Vec<f32> {
    cells.iter().filter(|([cu, cv], _)| (cu - u).abs() < CELL / 4.0 && (14.0..16.0).contains(cv)).map(|(_, t)| *t).collect()
}

/// A pocket on side 2 up to the outer edge of the kerf by the right tab, not
/// over it: the tab's edge reads whole, both tabs stand as cut, and the part
/// is joined by them, 1 thick.
fn tab_beside(size: Size, turns: &[Axis]) {
    for across in acrosses(turns) {
        let why = why(size, turns, across);
        let (t, cells) = tabbed(size, turns, across, "beside", [29.2625, 8.0, 34.0, 22.0]);
        let edge = column(&cells, 29.225);
        assert!(edge.len() == 40 && edge.iter().all(|&v| near(v, 1.0)), "{why}: the tab's outer edge {edge:?}");
        let beside = column(&cells, 29.275);
        assert!(beside.iter().all(|&v| near(v, 5.4)), "{why}: beside the tab {beside:?}");
        let held = t.steps[0].tabs_held.as_ref().expect("its tabs held");
        assert_eq!((held.tabs, held.whole, held.gone, held.cut_into.len()), (2, 2, 0, 0), "{why}: {held:#?}");
        let joined = t.models[0].turned.still_joined.as_ref().unwrap();
        assert_eq!((joined.places, joined.tabs, joined.others, joined.thinnest), (2, 2, 0, Some(1.0)), "{why}: {joined:#?}");
        for joint in &joined.list {
            let tab = joint.tab.as_ref().unwrap();
            assert_eq!((joint.thickest, joint.thinnest, tab.as_cut, tab.left, tab.cut_into_from), (1.0, 1.0, 1.0, 1.0, None), "{why}: {joint:?}");
        }
    }
}

/// A rebate on side 2 over the right tab but for its column of cells next
/// to the part: that column reads whole, the rest 0.4, and the tab is said
/// cut into by the rebate, from side 2, 0.4 left.
fn tab_cut(size: Size, turns: &[Axis]) {
    for across in acrosses(turns) {
        let why = why(size, turns, across);
        let (t, cells) = tabbed(size, turns, across, "rebate", [26.0375, 8.0, 34.0, 22.0]);
        let edge = column(&cells, 26.025);
        assert!(edge.len() == 40 && edge.iter().all(|&v| near(v, 1.0)), "{why}: the tab's inner edge {edge:?}");
        assert!(column(&cells, 26.075).iter().all(|&v| near(v, 0.4)), "{why}");
        let held = t.steps[0].tabs_held.as_ref().expect("its tabs held");
        assert_eq!((held.tabs, held.whole, held.gone, held.cut_into.len()), (2, 1, 0, 1), "{why}: {held:#?}");
        let cut = &held.cut_into[0];
        assert_eq!((cut.as_cut, cut.left, cut.side, cut.step_id.as_deref()), (1.0, Some(0.4), Some(2), Some("rebate")), "{why}: {cut:?}");
        assert!(inside(cut.at, xy(across, [27.4, 14.9, 27.7, 15.1])), "{why}: {cut:?}");
        let joined = t.models[0].turned.still_joined.as_ref().unwrap();
        assert_eq!((joined.places, joined.tabs, joined.thinnest), (2, 2, Some(0.4)), "{why}: {joined:#?}");
        let thinned: Vec<_> = joined.list.iter().filter(|j| j.tab.as_ref().is_some_and(|tab| tab.cut_into_by.is_some())).collect();
        assert_eq!(thinned.len(), 1, "{why}: {joined:#?}");
        let tab = thinned[0].tab.as_ref().unwrap();
        assert_eq!((thinned[0].thickest, tab.left, tab.cut_into_from, tab.cut_into_by.as_deref()), (0.4, 0.4, Some(2), Some("rebate")), "{why}");
    }
}

/// Writes the tests of each case: one a size and turns.
macro_rules! every_case {
    ($($case:ident),* $(,)?) => {$(
        mod $case {
            use super::{Axis, Size};

            fn case(size: Size, turns: &[Axis]) {
                super::$case(size, turns);
            }

            #[test]
            fn whole_about_x() {
                case(Size::Whole, &[Axis::X]);
            }

            #[test]
            fn whole_about_y() {
                case(Size::Whole, &[Axis::Y]);
            }

            #[test]
            fn whole_about_x_then_y() {
                case(Size::Whole, &[Axis::X, Axis::Y]);
            }

            #[test]
            fn whole_twice_about_y() {
                case(Size::Whole, &[Axis::Y, Axis::Y]);
            }

            #[test]
            fn short_about_x() {
                case(Size::Short, &[Axis::X]);
            }

            #[test]
            fn short_about_y() {
                case(Size::Short, &[Axis::Y]);
            }

            #[test]
            fn short_about_x_then_y() {
                case(Size::Short, &[Axis::X, Axis::Y]);
            }

            #[test]
            fn short_twice_about_y() {
                case(Size::Short, &[Axis::Y, Axis::Y]);
            }

            #[test]
            fn past_about_x() {
                case(Size::Past, &[Axis::X]);
            }

            #[test]
            fn past_about_y() {
                case(Size::Past, &[Axis::Y]);
            }

            #[test]
            fn past_about_x_then_y() {
                case(Size::Past, &[Axis::X, Axis::Y]);
            }

            #[test]
            fn past_twice_about_y() {
                case(Size::Past, &[Axis::Y, Axis::Y]);
            }
        }
    )*};
}

every_case!(meet, web, ledge_cut_from_side_1, ledge_cut_from_side_2, lip, tab_beside, tab_cut);
