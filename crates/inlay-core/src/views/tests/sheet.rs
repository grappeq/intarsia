//! The one sheet of cells ([`crate::sheet`]) through the timeline: at a size
//! that is not a whole number of cells, a side after a turn is cut on the
//! very cells of the first, and what is judged on the stock after a turn,
//! rapid moves, the holder and pieces cut free, reads each cell where it is.

use std::collections::HashMap;

use super::*;
use crate::gcode::Segment;
use crate::project::Task;
use crate::sim::{simulate_segments_held, Holder, ProblemKind};

/// A circle of `diameter` round `at`, drawn with 48 sides.
fn circle(at: [f64; 2], diameter: f64) -> Vec<[f64; 2]> {
    (0..48)
        .map(|k| {
            let a = k as f64 / 48.0 * std::f64::consts::TAU;
            [at[0] + diameter / 2.0 * a.cos(), at[1] + diameter / 2.0 * a.sin()]
        })
        .collect()
}

/// The plate at `w` by `h`, with shape 0 the rectangle near the corner or,
/// `round`, a circle 7 across round 9, 8.
fn sized(w: f64, h: f64, round: bool, steps: Vec<Step>) -> Project {
    let mut p = plate(steps);
    let design = p.design.as_mut().unwrap();
    (design.width, design.height) = (w, h);
    if round {
        design.regions[0].outer = circle([9.0, 8.0], 7.0);
    }
    p
}

/// A contour round shape 0, outside it, right through the stock.
fn through_round(id: &str) -> Step {
    let mut cut = contour(id, 0, Vec::new());
    if let Task::Contour { depth, .. } = &mut cut.task {
        *depth = None;
    }
    cut
}

/// The cells of `map` cut deeper than `depth`, as a list of indices.
fn cut(z: &[f32], depth: f32) -> Vec<usize> {
    z.iter().enumerate().filter(|(_, &v)| v < -depth).map(|(c, _)| c).collect()
}

/// Two sets of cut cells, sorted, on a grid `nx` across: the same for a
/// rectangle; for a circle, whose path each side writes to the thousandth
/// of a millimetre of its own frame, the same but for a few cells along its
/// edge, each beside a cell both hold, where the edge passes within that
/// thousandth of a cell's middle.
fn same_cells(a: &[usize], b: &[usize], nx: usize, round: bool, why: &str) {
    if !round {
        assert_eq!(a, b, "{why}");
        return;
    }
    let (sa, sb): (std::collections::HashSet<usize>, std::collections::HashSet<usize>) = (a.iter().copied().collect(), b.iter().copied().collect());
    let odd: Vec<usize> = sa.symmetric_difference(&sb).copied().collect();
    assert!(odd.len() <= 24, "{why}: {} cells cut on one side only: {odd:?}", odd.len());
    for &c in &odd {
        let beside = [c.wrapping_sub(1), c + 1, c.wrapping_sub(nx), c + nx];
        assert!(beside.iter().any(|n| sa.contains(n) && sb.contains(n)), "{why}: cell {c} is not on the edge");
    }
}

/// Side 1 pockets shape 0 2 deep, the material turns over, and side 2
/// pockets it 2 deep again: seen from side 2 the cells side 1 cut are the
/// very cells side 2 cut, none cut from one face only, at sizes off whole
/// cells either way along each axis, for the rectangle and for a circle.
/// Each cell side 2 cut, its middle taken back through the turn, lies in
/// the cell side 1 cut there, at its middle.
#[test]
fn a_cut_from_the_other_face_is_on_the_very_cells_of_the_first() {
    for (w, h) in [(60.03, 40.02), (59.98, 39.97)] {
        for about in [Axis::Y, Axis::X] {
            for round in [false, true] {
                let why = format!("{w} by {h} about {about:?}{}", if round { ", round" } else { "" });
                let p = sized(w, h, round, vec![pocket("one", 0, 2.0), turn("t", about), pocket("two", 0, 2.0)]);
                let (t, cache) = through(&p);
                clean(&t);
                let first = after(&cache, &p, 0);
                let stock = after(&cache, &p, 2);
                let map = &stock.map;
                let (under, thickness) = stock.underside().unwrap();
                let (nx, ny, cell) = (map.nx, map.ny, map.cell);
                let e = [w - nx as f64 * cell, h - ny as f64 * cell];
                assert!(e[0].abs() > 1e-3 && e[1].abs() > 1e-3, "{why}: {e:?}");
                let reversed = [about == Axis::Y, about == Axis::X];
                for a in 0..2 {
                    let want = if reversed[a] { e[a] } else { 0.0 };
                    assert!((map.start[a] - want).abs() < 1e-12, "{why}: start {:?}", map.start);
                }
                // Side 2's own cut and side 1's seen from below: the same cells.
                let top = cut(&map.z, 1.0);
                let below: Vec<usize> = (0..under.len()).filter(|&c| under[c] > -thickness + 1.0).collect();
                assert!(top.len() > 4000, "{why}: {}", top.len());
                same_cells(&top, &below, nx, round, &why);
                // And side 1's cut, cell for cell through the turn.
                let mirror = |c: usize| {
                    let (i, j) = (c % nx, c / nx);
                    let i = if reversed[0] { nx - 1 - i } else { i };
                    let j = if reversed[1] { ny - 1 - j } else { j };
                    j * nx + i
                };
                let mut own: Vec<usize> = cut(&first.map.z, 1.0).into_iter().map(mirror).collect();
                own.sort_unstable();
                same_cells(&top, &own, nx, round, &why);
                // In millimetres: each cell's middle, taken back through the
                // turn, is the middle of the cell of side 1's grid it lies in.
                for &c in top.iter().step_by(97).filter(|c| own.binary_search(c).is_ok()) {
                    let [x, y] = map.centre(c % nx, c / nx);
                    let drawn = [if reversed[0] { w - x } else { x }, if reversed[1] { h - y } else { y }];
                    let (i, j) = (first.map.column_of(drawn[0]).floor() as usize, first.map.row_of(drawn[1]).floor() as usize);
                    assert_eq!(j * nx + i, mirror(c), "{why}: {drawn:?}");
                    let middle = first.map.centre(i, j);
                    assert!((middle[0] - drawn[0]).abs() < 1e-9 && (middle[1] - drawn[1]).abs() < 1e-9, "{why}: {middle:?} {drawn:?}");
                }
            }
        }
    }
}

/// About X then Y side 3 has side 1's face up again, both axes reversed: its
/// pocket 3 deep over shape 0 takes every cell side 1 cut 2 deep, and no
/// cell is left at side 1's depth (for the circle, as [`same_cells`] has it).
#[test]
fn after_turns_about_x_then_y_side_three_cuts_the_very_cells_side_one_cut() {
    for (w, h) in [(60.03, 40.02), (59.98, 39.97)] {
        for round in [false, true] {
            let why = format!("{w} by {h}{}", if round { ", round" } else { "" });
            let p = sized(w, h, round, vec![pocket("one", 0, 2.0), turn("t", Axis::X), turn("u", Axis::Y), pocket("three", 0, 3.0)]);
            let (t, cache) = through(&p);
            clean(&t);
            let first = after(&cache, &p, 0);
            let stock = after(&cache, &p, 3);
            let map = &stock.map;
            assert!(map.start[0] != 0.0 && map.start[1] != 0.0, "{why}: {:?}", map.start);
            let (nx, ny) = (map.nx, map.ny);
            let at_one = map.z.iter().filter(|&&z| (z + 2.0).abs() < 0.5).count();
            assert!(at_one == 0 || round && at_one <= 24, "{why}: {at_one} cells left at side 1's depth");
            let mut own: Vec<usize> = cut(&first.map.z, 1.0).into_iter().map(|c| (ny - 1 - c / nx) * nx + (nx - 1 - c % nx)).collect();
            own.sort_unstable();
            same_cells(&cut(&map.z, 2.5), &own, nx, round, &why);
        }
    }
}

/// The same list on the material of a whole number of cells, `whole`, and on
/// one off it along the axis `about` reverses: the stock after the turn,
/// each, and the offset `e` of the second's grid along that axis.
struct Pair {
    whole: Rc<Workpiece>,
    off: Rc<Workpiece>,
    /// Along X (0) or Y (1).
    axis: usize,
    e: f64,
}

/// The sizes off whole cells, each beside 60 by 40 on the same cells: over
/// and under, along X (turned about Y) and along Y (turned about X).
const OFF: [(f64, f64, Axis); 4] = [(60.02, 40.0, Axis::Y), (59.98, 40.0, Axis::Y), (60.0, 40.02, Axis::X), (60.0, 39.98, Axis::X)];

fn pairs(steps: impl Fn(Axis) -> Vec<Step>, at: usize) -> Vec<Pair> {
    OFF.iter()
        .map(|&(w, h, about)| {
            let whole = sized(60.0, 40.0, true, steps(about));
            let off = sized(w, h, true, steps(about));
            let (_, whole_cache) = through(&whole);
            let (_, off_cache) = through(&off);
            let (whole, off) = (after(&whole_cache, &whole, at), after(&off_cache, &off, at));
            assert_eq!((whole.map.nx, whole.map.ny, whole.map.cell), (off.map.nx, off.map.ny, off.map.cell), "{w} by {h}: the same cells");
            let axis = usize::from(about == Axis::X);
            let e = [w - 60.0, h - 40.0][axis];
            assert!((off.map.start[axis] - e).abs() < 1e-9 && whole.map.start == [0.0, 0.0], "{w} by {h}: {:?}", off.map.start);
            Pair { whole, off, axis, e }
        })
        .collect()
}

/// Side 1 pockets the circle right through, and the material turns over.
fn hole_then_turn(about: Axis) -> Vec<Step> {
    vec![pocket("one", 0, 6.0), turn("t", about)]
}

/// Places in the frame of the whole material after the turn, along the line
/// through the circle's middle on the axis the turn reverses, from `from` to
/// `to` mm past its middle, 0.005 apart; and the same place on the material
/// off whole cells, `e` further along.
fn sweep(pair: &Pair, from: f64, to: f64) -> Vec<([f64; 2], [f64; 2])> {
    // The circle's middle, 9, 8, as the whole material lies after the turn.
    let middle = if pair.axis == 0 { [60.0 - 9.0, 8.0] } else { [9.0, 40.0 - 8.0] };
    let steps = ((to - from) / 0.005).round() as usize;
    (0..=steps)
        .map(|k| {
            let mut at = middle;
            at[pair.axis] += from + k as f64 * 0.005;
            let mut there = at;
            there[pair.axis] += pair.e;
            (at, there)
        })
        .collect()
}

fn tools() -> HashMap<u32, crate::tools::Tool> {
    HashMap::from([(1, crate::tools::fixtures::end_mill())])
}

fn plunge(at: [f64; 2], to: f64, rapid: bool) -> Segment {
    Segment { from: [at[0], at[1], 2.0], to: [at[0], at[1], to], rapid, feed: if rapid { 0.0 } else { 300.0 }, tool: 1, rpm: 10000, line: 1, turns: None }
}

/// A rapid move straight down 1 mm into the hole, near its edge: it goes
/// into the material where the bit's edge comes over a cell side 1 did not
/// cut. On the material off whole cells it says the same at the same place
/// of the material as on the whole one, at every place across the edge,
/// some into the material and some not.
#[test]
fn a_rapid_move_after_a_turn_is_judged_on_the_cells_where_they_lie() {
    let radius = crate::tools::fixtures::end_mill().diameter / 2.0;
    for pair in pairs(hole_then_turn, 1) {
        let mut said = Vec::new();
        for (at, there) in sweep(&pair, 3.5 - radius - 0.15, 3.5 - radius + 0.1) {
            let into = |stock: &Workpiece, at: [f64; 2]| {
                crate::sim::with_no_rapid_slack(|| {
                    let mut map = stock.map.clone();
                    let (problems, _, _) = simulate_segments_held(&mut map, &[plunge(at, -1.0, true)], &tools(), 6.0, None);
                    problems.iter().any(|p| p.kind == ProblemKind::Rapid)
                })
            };
            let (whole, off) = (into(&pair.whole, at), into(&pair.off, there));
            assert_eq!(whole, off, "e {}: at {at:?} on the whole, {there:?} off it", pair.e);
            said.push(whole);
        }
        assert!(said.contains(&true) && said.contains(&false), "e {}: {said:?}", pair.e);
    }
}

/// The least the tool must stick out of a holder 4 across, plunged 4 deep
/// into the hole near its edge: as much as the material under the holder
/// stands above the tip, and the clearance, where the holder, and the margin
/// it is looked for with, comes over a cell side 1 did not cut; nothing
/// where it does not. The same on both materials at every place.
#[test]
fn the_holder_after_a_turn_is_judged_on_the_cells_where_they_lie() {
    let holder = Holder { radius: 2.0, spindle: None };
    for pair in pairs(hole_then_turn, 1) {
        let mut leasts = Vec::new();
        for (at, there) in sweep(&pair, 3.5 - 2.0 - 0.25, 3.5 - 2.0 + 0.05) {
            let least = |stock: &Workpiece, at: [f64; 2]| {
                let mut map = stock.map.clone();
                let (_, _, leasts) = simulate_segments_held(&mut map, &[plunge(at, -4.0, false)], &tools(), 6.0, Some(holder));
                leasts.first().map_or(0.0, |l| l.least)
            };
            let (whole, off) = (least(&pair.whole, at), least(&pair.off, there));
            assert!((whole - off).abs() < 1e-9, "e {}: at {at:?} {whole} on the whole, {off} off it", pair.e);
            leasts.push(whole);
        }
        let (low, high) = leasts.iter().fold((f64::INFINITY, 0.0f64), |(l, h), &v| (l.min(v), h.max(v)));
        assert!(high - low > 1.0, "e {}: {leasts:?}", pair.e);
    }
}

/// Side 1 cuts round the circle right through, and the material turns over:
/// the disc it leaves loose, found on the stock as side 2 sees it, lies on
/// the material off whole cells `e` further along than on the whole one, its
/// size the same, and its middle is the circle's, taken through the turn, to
/// within half a cell.
#[test]
fn a_piece_cut_free_after_a_turn_is_found_where_it_lies() {
    for pair in pairs(|about| vec![through_round("one"), turn("t", about)], 1) {
        let found = |stock: &Workpiece| {
            let map = &stock.map;
            let (freed, _) = crate::sim::cut_free_found(&vec![true; map.z.len()], &map.material(6.0), map.nx, map.cell, map.start);
            assert_eq!(freed.len(), 1, "e {}: {freed:?}", pair.e);
            (freed[0].size(), freed[0].middle())
        };
        let ((whole_size, whole_middle), (off_size, off_middle)) = (found(&pair.whole), found(&pair.off));
        for a in 0..2 {
            let shift = if a == pair.axis { pair.e } else { 0.0 };
            assert!((whole_size[a] - off_size[a]).abs() < 1e-9, "e {}: {whole_size:?} {off_size:?}", pair.e);
            assert!((whole_middle[a] + shift - off_middle[a]).abs() < 1e-9, "e {}: {whole_middle:?} {off_middle:?}", pair.e);
        }
        let w = 60.0 + if pair.axis == 0 { pair.e } else { 0.0 };
        let h = 40.0 + if pair.axis == 1 { pair.e } else { 0.0 };
        let circle = if pair.axis == 0 { [w - 9.0, 8.0] } else { [9.0, h - 8.0] };
        let cell = pair.off.map.cell;
        assert!((off_middle[0] - circle[0]).abs() <= cell / 2.0 + 1e-9 && (off_middle[1] - circle[1]).abs() <= cell / 2.0 + 1e-9, "e {}: {off_middle:?} {circle:?}", pair.e);
    }
}
