//! Two grids a cell apart: where the material's size is not a whole number
//! of cells, a side after a turn is cut on a grid off the first by a part of
//! a cell, and an edge cut from one face, or a part's edge, can lie a cell
//! from the same edge cut from the other. What is left between the sides
//! and what joins a part are read the same at every size, about X and about
//! Y, and after a second turn.

use super::*;
use crate::between::stands::Stands;
use crate::timeline::tests::stock_after;

/// A part 40 in from each edge of a material `w` by `h`: inset 20.
fn part(w: f64, h: f64) -> (PlacedModel, Vec<Triangle>) {
    let (pw, ph) = (w - 40.0, h - 40.0);
    (placed(1, [20.0, 20.0], [pw, ph, T]), plate(pw, ph, T))
}

/// The four strips beside the part's four edges, 16 wide, from its edge to
/// 4 from the material's; and the corner square below left, off them.
fn strips(w: f64, h: f64) -> Vec<DesignRegion> {
    vec![
        shape(10, [4.0, 20.0, 20.0, h - 20.0]),
        shape(11, [w - 20.0, 20.0, w - 4.0, h - 20.0]),
        shape(12, [20.0, 4.0, w - 20.0, 20.0]),
        shape(13, [20.0, h - 20.0, w - 20.0, h - 4.0]),
        shape(14, [4.0, 4.0, 18.0, 18.0]),
    ]
}

const ALL: [u32; 4] = [10, 11, 12, 13];

/// The sizes swept: whole numbers of cells and not, along one side, the
/// other or both, and cells of 0.06 to 0.09.
const SIZES: [(f64, f64); 8] = [(120.0, 80.0), (120.03, 80.0), (120.07, 80.0), (120.1, 80.13), (123.3, 80.0), (121.0, 81.0), (100.0, 70.0), (150.0, 100.0)];

/// The webs the four strips leave, 1 thick, as the list `steps` leaves
/// them between the sides `between`, the step `later` stopping 1 short of
/// side `from`: four places, each a part's, their area that of the strips,
/// and what joins the part, all round, as thin as the webs (it holds by the
/// corners of whole material beyond them too).
fn four_webs(w: f64, h: f64, steps: Vec<Step>, between: [usize; 2], later: &str, from: usize) {
    let (p, maps) = sized(w, h, &[part(w, h)], strips(w, h), steps);
    let t = run(&p, &maps);
    let why = format!("{w} by {h}");
    let left = t.models[0].turned.left_between.as_ref().unwrap_or_else(|| panic!("{why}: nothing left between"));
    assert_eq!((left.places, left.thickest, left.between), (4, 1.0, between), "{why}: {left:#?}");
    let area = 2.0 * 16.0 * (h - 40.0) + 2.0 * 16.0 * (w - 40.0);
    assert!((left.area - area).abs() < area * 0.01, "{why}: {} against {area}", left.area);
    let last = left.last_cut.as_ref().expect("the later step");
    assert_eq!((last.step_id.as_str(), last.short_by), (later, 1.0), "{why}");
    let went = t.steps.iter().find(|s| s.step_id == later).unwrap();
    let short = went.short_of.as_ref().unwrap_or_else(|| panic!("{why}: {later} is told nothing"));
    assert_eq!((short.from_side, short.places, short.short_by), (from, 4, 1.0), "{why}");
    let joined = t.models[0].turned.still_joined.as_ref().unwrap();
    assert_eq!((joined.places, joined.thinnest), (1, Some(1.0)), "{why}: {joined:#?}");
}

/// Side 1 cuts the strips 3 deep, side 2 2 deep.
fn one_turn(about: Axis) -> Vec<Step> {
    vec![pocket("one", ALL.to_vec(), 3.0), turn("t", about), pocket("two", ALL.to_vec(), 2.0)]
}

#[test]
fn the_webs_on_four_sides_are_all_said_at_every_size_about_y() {
    for (w, h) in SIZES {
        four_webs(w, h, one_turn(Axis::Y), [1, 2], "two", 1);
    }
}

#[test]
fn the_webs_on_four_sides_are_all_said_at_every_size_about_x() {
    for (w, h) in SIZES {
        four_webs(w, h, one_turn(Axis::X), [1, 2], "two", 1);
    }
}

/// The tester's case: one strip, on the left of the part, of a material
/// 120 by 80, which is 119.98 in cells across: the web is said, its step
/// stops 1 short, and what joins the part there is no thicker than it. The
/// same on the right.
#[test]
fn a_web_left_of_the_part_on_120_by_80_is_said_as_on_the_right() {
    for strip in [[4.0, 20.0, 20.0, 60.0], [100.0, 20.0, 116.0, 60.0]] {
        let (p, maps) = sized(120.0, 80.0, &[part(120.0, 80.0)], vec![shape(10, strip)], vec![pocket("one", vec![10], 3.0), turn("t", Axis::Y), pocket("two", vec![10], 2.0)]);
        let t = run(&p, &maps);
        let left = t.models[0].turned.left_between.as_ref().unwrap_or_else(|| panic!("{strip:?}: nothing said"));
        assert_eq!((left.places, left.thickest), (1, 1.0), "{strip:?}");
        assert!(inside(left.at, strip), "{left:?}");
        assert_eq!(t.steps[2].warnings.iter().filter(|w| w.starts_with("Stops 1 mm short")).count(), 1, "{strip:?}: {:?}", t.steps[2].warnings);
        let joined = t.models[0].turned.still_joined.as_ref().unwrap();
        assert_eq!((joined.places, joined.thinnest), (1, Some(1.0)), "{strip:?}: {joined:#?}");
    }
}

/// After a second turn, the webs between sides 1 and 2, side 3 cutting
/// only the corner square: the same as after one.
fn webs_of_sides_1_and_2(turns: [Axis; 2]) {
    for (w, h) in [SIZES[0], SIZES[3], SIZES[4]] {
        let steps = vec![pocket("one", ALL.to_vec(), 3.0), turn("t", turns[0]), pocket("two", ALL.to_vec(), 2.0), turn("u", turns[1]), pocket("three", vec![14], 1.0)];
        four_webs(w, h, steps, [1, 2], "two", 1);
    }
}

/// After a second turn, the webs between sides 2 and 3, side 1 cutting
/// only the corner square: the part, made as the material first lay, lies
/// on the grid of neither along an axis both turns reverse.
fn webs_of_sides_2_and_3(turns: [Axis; 2]) {
    for (w, h) in [SIZES[0], SIZES[3], SIZES[4]] {
        let steps = vec![pocket("one", vec![14], 1.0), turn("t", turns[0]), pocket("two", ALL.to_vec(), 3.0), turn("u", turns[1]), pocket("three", ALL.to_vec(), 2.0)];
        four_webs(w, h, steps, [2, 3], "three", 2);
    }
}

#[test]
fn after_turns_about_x_then_y_the_webs_of_sides_1_and_2_are_said() {
    webs_of_sides_1_and_2([Axis::X, Axis::Y]);
}

#[test]
fn after_turns_about_x_then_y_the_webs_of_sides_2_and_3_are_said() {
    webs_of_sides_2_and_3([Axis::X, Axis::Y]);
}

#[test]
fn after_two_turns_about_y_the_webs_of_sides_1_and_2_are_said() {
    webs_of_sides_1_and_2([Axis::Y, Axis::Y]);
}

#[test]
fn after_two_turns_about_y_the_webs_of_sides_2_and_3_are_said() {
    webs_of_sides_2_and_3([Axis::Y, Axis::Y]);
}

/// A material `w` by 15, 6 thick, a pocket 3 deep from each side over the
/// same rectangle, whose edges are not on the cells' edges, meeting: the
/// cells of the stock as the views hold them along a row across it, by
/// kind: open, cut from one face only, whole; and those read as cut from
/// one face only.
fn across(w: f64) -> (usize, usize, usize, usize) {
    let rect = [5.02, 4.0, 12.03, 11.0];
    let (p, _) = sized(w, 15.0, &[], vec![shape(10, rect)], vec![pocket("one", vec![10], 3.0), turn("t", Axis::Y), pocket("two", vec![10], 3.0)]);
    let mut cache = Cache::default();
    let t = timeline_with(&p, &mut cache, None).unwrap();
    assert!(t.steps.iter().all(|s| s.errors.is_empty() && s.problems.is_empty()));
    let stock = stock_after(&cache, &p, 2).expect("kept");
    let (under, _) = stock.underside().unwrap();
    let stands = Stands::of(&stock, [true, false]).unwrap();
    let map = &stock.map;
    let j = (7.5 / map.cell) as usize;
    let (mut open, mut one, mut whole, mut read_one) = (0, 0, 0, 0);
    for i in 0..map.nx {
        let c = j * map.nx + i;
        let thick = map.z[c] - under[c];
        if thick <= crate::sim::THROUGH as f32 {
            open += 1;
        } else if thick < T as f32 - 0.01 {
            one += 1;
        } else {
            whole += 1;
        }
        read_one += usize::from(!stands.open(c) && stands.thick(c) < T as f32 - 0.01);
    }
    (open, one, whole, read_one)
}

/// The same cause in the stock of slice 1: at a width that is not a whole
/// number of cells, the views leave a cell along an edge of the cut that
/// meets, cut from one face only and standing half the material, which the
/// material does not have; at a whole number of cells, none. What is left
/// between the sides reads it as open.
#[test]
fn the_views_leave_a_cell_cut_from_one_face_where_the_size_is_not_whole_cells() {
    let (open, one, whole, read_one) = across(25.0);
    assert!(open > 100 && whole > 300, "{open} {whole}");
    assert_eq!((one, read_one), (0, 0), "a whole number of cells");
    let (open, one, _, read_one) = across(25.03);
    assert!(open > 100, "{open}");
    assert_eq!(one, 1, "25.03: the views leave one cell cut from one face only");
    assert_eq!(read_one, 0, "read as open");
}
