//! Edges where cuts from both sides meet. Each side's file is written to a
//! thousandth of a mm in its own frame, so the same edge cut from both faces
//! lies where the two files put it, which may differ by under a thousandth:
//! a cell whose middle lies within that of the tool's edge can stand cut
//! from one face only, as deep as that face cut. These pin how many, how
//! thick, and that the check says nothing false of them.

use super::*;
use crate::between::stands::Stands;
use crate::timeline::tests::stock_after;
use crate::timeline::Workpiece;

/// Every cell that stands but not whole after the list: its middle in the
/// drawing's frame, its top and its underside.
fn thinned(stock: &Workpiece, p: &Project) -> Vec<([f64; 2], f32, f32)> {
    let stands = Stands::of(stock).expect("after a turn");
    let [w, h, _] = crate::views::size_of(p);
    (0..stands.nx * stands.ny)
        .filter(|&c| stands.stands(c) && (stands.thick(c) - T as f32).abs() > 1e-3)
        .map(|c| {
            let (z, u) = stands.faces(c);
            (stock.lie().plan_point(stands.centre(c), w, h), z, u)
        })
        .collect()
}

/// The pocket [1.08, 30.81, 8.99, 36.81] 3 deep from side 1, the material
/// turned by `turns`, and 3 deep from side 2: on a material 60.049 by
/// 40.0491, the list taken through, and the stock after it.
fn corner(turns: &[Axis]) -> (Project, Timeline, std::rc::Rc<Workpiece>) {
    let mut steps = vec![pocket("one", vec![10], 3.0), turn("t", turns[0]), pocket("two", vec![10], 3.0)];
    if let Some(&second) = turns.get(1) {
        steps.push(turn("u", second));
    }
    let (p, maps) = sized(60.049, 40.0491, &[], vec![shape(10, [1.08, 30.81, 8.99, 36.81])], steps);
    let mut cache = Cache::default();
    let t = run_in(&p, &maps, &mut cache);
    let grid = Grid::of(&p).unwrap();
    // 1201 by 801 cells of 0.05: the grid runs past the far edges by 0.001
    // and by 0.0009, a fiftieth of a cell, not half of one.
    assert_eq!((grid.cell, grid.nx, grid.ny), (0.05, 1201, 801));
    let lies = crate::turn::lies(&p);
    let size = crate::views::size_of(&p);
    for (k, lie) in lies.iter().enumerate() {
        let start = stock_after(&cache, &p, k).unwrap().map.start;
        assert_eq!(start, crate::sheet::start(*lie, size, grid.cell, [grid.nx, grid.ny]), "after step {k}");
    }
    let stock = stock_after(&cache, &p, p.steps.len() - 1).unwrap();
    (p, t, stock)
}

/// About X, the same pocket from both faces leaves one cell standing at its
/// lower left corner, (2.075, 30.925), 3 thick: side 2 cut it, side 1 did
/// not. The grid is not at fault: it starts where the sheet says on every
/// side, and the cell is the very same cell from both faces. The two files
/// put the corner's arc 0.0009 apart: side 1 writes the bit's centre at the
/// corner at Y 32.398 (32.3975 to a thousandth), side 2 at Y 7.652 in its own
/// frame (7.6516), which is 32.3971 in side 1's; the material's 40.0491
/// carries a ten-thousandth no file of a thousandths can mirror. The cell's
/// middle lies 1.5879 from side 1's centre, past the bit's 1.5875, and 1.5871
/// from side 2's, within it. Nothing is said of it: a cell cut from one face
/// only is not left between the sides. About Y, along the 60.049 a file of
/// thousandths mirrors to the bit, nothing stands.
fn one_cell_where_the_files_part(turns: &[Axis]) {
    let (p, t, stock) = corner(turns);
    let cells = thinned(&stock, &p);
    assert_eq!(cells.len(), 1, "{turns:?}: {cells:?}");
    let ([x, y], z, u) = cells[0];
    assert!((x - 2.075).abs() < 1e-9 && (y - 30.925).abs() < 1e-9, "{turns:?}: {cells:?}");
    // Cut 3 deep from side 2, uncut from side 1, whichever face is up.
    let from_two = if stock.lie().up() == crate::turn::Face::Bottom { (z, u) } else { (-T as f32 - u, -z - T as f32) };
    assert!((from_two.0 + 3.0).abs() < 1e-4 && (from_two.1 + T as f32).abs() < 1e-4, "{turns:?}: {cells:?}");
    // The bit's centre at the corner: the lowest Y of side 1's file at full
    // depth, the highest of side 2's, whose Y runs the other way.
    let ys = |k: usize| t.steps[k].segments.iter().filter(|s| s.from[2] < -2.9 && s.to[2] < -2.9).flat_map(|s| [s.from[1], s.to[1]]).collect::<Vec<f64>>();
    let (one, two) = (ys(0).into_iter().fold(f64::INFINITY, f64::min), ys(2).into_iter().fold(f64::NEG_INFINITY, f64::max));
    assert!((one - 32.398).abs() < 1e-9 && (two - 7.652).abs() < 1e-9, "{one} {two}");
    let r = |c: [f64; 2]| (c[0] - x).hypot(c[1] - y);
    assert!(r([2.668, 32.398]) > 3.175 / 2.0 + 3e-4 && r([2.668, 40.0491 - 7.652]) < 3.175 / 2.0 - 3e-4);
    assert!(t.steps.iter().all(|s| s.short_of.is_none()), "{turns:?}");
}

#[test]
fn a_corner_s_arc_where_the_files_part_leaves_one_cell_about_x() {
    one_cell_where_the_files_part(&[Axis::X]);
}

#[test]
fn a_corner_s_arc_where_the_files_part_leaves_one_cell_about_x_twice() {
    one_cell_where_the_files_part(&[Axis::X, Axis::X]);
}

#[test]
fn a_corner_s_arc_mirrored_to_the_bit_leaves_nothing_about_y() {
    let (p, t, stock) = corner(&[Axis::Y]);
    assert_eq!(thinned(&stock, &p), Vec::new());
    assert!(t.steps.iter().all(|s| s.short_of.is_none()));
}

/// A circle of radius `r` round `at`, drawn with 48 sides.
fn circle(at: [f64; 2], r: f64) -> Vec<[f64; 2]> {
    (0..48)
        .map(|k| {
            let a = k as f64 / 48.0 * std::f64::consts::TAU;
            [at[0] + r * a.cos(), at[1] + r * a.sin()]
        })
        .collect()
}

/// A rectangle `w` by `h` round `at`, turned 30° counter-clockwise.
fn slanted(at: [f64; 2], w: f64, h: f64) -> Vec<[f64; 2]> {
    let (s, c) = 30f64.to_radians().sin_cos();
    [[-w, -h], [w, -h], [w, h], [-w, h]].iter().map(|p| [at[0] + (p[0] * c - p[1] * s) / 2.0, at[1] + (p[0] * s + p[1] * c) / 2.0]).collect()
}

/// A plate over a convex ring in the drawing's frame, the whole stock thick.
fn part_over(ring: &[[f64; 2]]) -> (PlacedModel, Vec<Triangle>) {
    let low = |k: usize| ring.iter().map(|p| p[k]).fold(f64::INFINITY, f64::min);
    let high = |k: usize| ring.iter().map(|p| p[k]).fold(f64::NEG_INFINITY, f64::max);
    let own: Vec<[f64; 2]> = ring.iter().map(|p| [p[0] - low(0), p[1] - low(1)]).collect();
    let mut part = band(&own, T, &own, 0.0);
    part.extend(cap(&own, T));
    part.extend(cap_down(&own, 0.0));
    (placed(1, [low(0), low(1)], [high(0) - low(0), high(1) - low(1), T]), part)
}

/// The shapes round the middle of a material 40 by 30: a disc of 5 in a
/// ring out to 10, and a slanted plate 12 by 7 in a slanted frame 22 by 17.
fn round_or_slanted(slant: bool) -> (Vec<[f64; 2]>, Vec<[f64; 2]>) {
    let at = [20.0, 15.0];
    if slant {
        (slanted(at, 22.0, 17.0), slanted(at, 12.0, 7.0))
    } else {
        (circle(at, 10.0), circle(at, 5.0))
    }
}

/// The part over the inner shape, the frame round it pocketed 3 deep from
/// side 1 and from side 2, meeting, on a material `w` by `h` turned about
/// `about`: the part is cut loose. Of the cells left standing but not
/// whole, those cut from one face only, 3 thick, and the rest.
fn framed(w: f64, h: f64, about: Axis, slant: bool) -> (usize, Vec<f32>) {
    let why = format!("{w} by {h} about {about:?}, {}", if slant { "slanted" } else { "round" });
    let (outer, inner) = round_or_slanted(slant);
    let mut hole = inner.clone();
    hole.reverse();
    let frame = DesignRegion { outer, holes: vec![hole], ..shape(10, [0.0; 4]) };
    let steps = vec![pocket("one", vec![10], 3.0), turn("t", about), pocket("two", vec![10], 3.0)];
    let (p, maps) = sized(w, h, &[part_over(&inner)], vec![frame], steps);
    let mut cache = Cache::default();
    let t = run_in(&p, &maps, &mut cache);
    let stock = stock_after(&cache, &p, p.steps.len() - 1).unwrap();
    let cells = thinned(&stock, &p);
    let one_face = cells.iter().filter(|(_, z, u)| (z - u - 3.0).abs() < 1e-4).count();
    let rest: Vec<f32> = cells.iter().map(|(_, z, u)| z - u).filter(|v| (v - 3.0).abs() >= 1e-4).collect();
    // The check says nothing false of them: the part is cut loose, nothing
    // is left between the sides, nothing joins it, no step stops short.
    let model = &t.models[0];
    assert_eq!(model.cut_loose.as_ref().map(|l| l.step_id.as_str()), Some("two"), "{why}");
    assert_eq!(model.turned.left_between, None, "{why}");
    assert_eq!(model.turned.still_joined.as_ref().map(|j| j.places), Some(0), "{why}");
    assert!(t.steps.iter().all(|s| s.short_of.is_none()), "{why}");
    (one_face, rest)
}

/// On a material of a whole number of cells, and on 40.03 by 30.03, whose
/// size a file of thousandths mirrors to the bit, no cell stands cut from
/// one face only, round or slanted. The round frame leaves a graze 0.018
/// deep in one cell from each face beside the part, at every size: no edge
/// where the cuts meet.
fn mirrored_to_the_bit(w: f64, h: f64) {
    for about in [Axis::X, Axis::Y] {
        for slant in [false, true] {
            let (one_face, rest) = framed(w, h, about, slant);
            assert_eq!(one_face, 0, "{w} {h} {about:?} {slant}");
            let grazes = if slant { 0 } else { 2 };
            assert!(rest.len() == grazes && rest.iter().all(|&v| (v - 5.982).abs() < 1e-3), "{w} {h} {about:?} {slant}: {rest:?}");
        }
    }
}

/// On 40.0491 by 30.0273 and 40.0187 by 30.0409, sizes with a
/// ten-thousandth a file of thousandths cannot mirror, a few cells of the
/// round and the slanted edges stand cut from one face only, each 3 thick,
/// 2 to 14 of them as measured (on the first size and the second: round
/// about X 10 and 2, about Y 2 and 10; slanted about X 14 and 3, about Y 4
/// and 10), held here to at most 16, of some 1,900 cells along the round
/// edges and 2,300 along the slanted.
fn not_mirrored_to_the_bit(w: f64, h: f64) {
    for about in [Axis::X, Axis::Y] {
        for slant in [false, true] {
            let (one_face, rest) = framed(w, h, about, slant);
            assert!(one_face <= 16, "{w} {h} {about:?} {slant}: {one_face}");
            assert!(rest.iter().all(|&v| v > 5.98), "{w} {h} {about:?} {slant}: {rest:?}");
        }
    }
}

#[test]
fn edges_meeting_from_both_sides_on_a_whole_size_stand_on_no_face_alone() {
    mirrored_to_the_bit(40.0, 30.0);
}

#[test]
fn edges_meeting_from_both_sides_on_a_size_of_thousandths_stand_on_no_face_alone() {
    mirrored_to_the_bit(40.03, 30.03);
}

#[test]
fn edges_meeting_from_both_sides_on_a_size_of_ten_thousandths_leave_a_few_cells() {
    not_mirrored_to_the_bit(40.0491, 30.0273);
}

#[test]
fn edges_meeting_from_both_sides_on_another_size_of_ten_thousandths_leave_a_few_cells() {
    not_mirrored_to_the_bit(40.0187, 30.0409);
}
