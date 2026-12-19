//! Slopes: a part with a sloped underside beside the webs and what joins
//! it; a V-bit and a ball end mill as the later cutter of a web, whose
//! flanks cut less than their tips.

use super::*;
use crate::project::Side;
use crate::tools::{Tool, ToolKind};

/// A plate `w` by `h`, its top flat at `t` and its underside sloping from
/// the stock's bottom at its left end to `rise` above it at its right.
fn wedge(w: f64, h: f64, t: f64, rise: f64) -> Vec<Triangle> {
    let mut part = cap(&rect(0.0, 0.0, w, h), t);
    part.push([[0.0, 0.0, 0.0], [w, h, rise], [w, 0.0, rise]]);
    part.push([[0.0, 0.0, 0.0], [0.0, h, 0.0], [w, h, rise]]);
    part
}

/// The brass case with a plate whose underside slopes up 2 to its right
/// end: the webs at both ends are said as at the flat plate's, and what
/// joins it is no thicker than they are.
fn webs_beside_a_sloped_underside(about: Axis) {
    let (p, maps) = material(
        &[(placed(1, [10.0, 10.0], [100.0, 40.0, T]), wedge(100.0, 40.0, T, 2.0))],
        vec![shape(10, LEFT), shape(11, RIGHT)],
        vec![pocket("one", vec![10, 11], 3.0), turn("t", about), pocket("two", vec![10, 11], 2.64)],
    );
    let t = run(&p, &maps);
    let part = &t.models[0];
    let left = part.turned.left_between.as_ref().expect("the webs");
    assert_eq!((left.places, left.thickest, left.between), (2, 0.36, [1, 2]), "{about:?}: {left:#?}");
    assert_eq!(t.steps[2].short_of.as_ref().map(|s| (s.places, s.short_by)), Some((2, 0.36)), "{about:?}");
    let joined = part.turned.still_joined.as_ref().unwrap();
    assert_eq!((joined.places, joined.thinnest), (1, Some(0.36)), "{about:?}: {joined:#?}");
    // Side 2 sees the material under the raised end: left on its slope, not cut.
    let end = part.turned.sides[1].end.unwrap();
    assert!(end.left_sloped.is_some_and(|l| (l.most - 2.0).abs() < 0.01) && end.cut_into.is_none(), "{:?}", part.turned.sides[1]);
    assert!(part.turned.sides.iter().all(|s| s.drawn.is_none()), "{:?}", part.turned.sides);
}

#[test]
fn webs_beside_a_part_with_a_sloped_underside_are_said_about_y() {
    webs_beside_a_sloped_underside(Axis::Y);
}

#[test]
fn webs_beside_a_part_with_a_sloped_underside_are_said_about_x() {
    webs_beside_a_sloped_underside(Axis::X);
}

/// The left strip pocketed 3 deep on side 1; turned about Y, a groove `depth`
/// deep with `tool` along the strip, its edge just short of the plate: the
/// web under the groove, from the least that stands at its tip, `6 − 3 −
/// depth`, to near the other side's floor, 3, at its edges.
fn grooved(tool: &str, line_x: f64, depth: f64) -> Timeline {
    let line = DesignRegion { open: true, outer: vec![[line_x, 12.0], [line_x, 48.0]], ..shape(19, [0.0, 0.0, 1.0, 1.0]) };
    let mut groove = super::joins::contour("groove", vec![19], Vec::new());
    if let Task::Contour { tabs, side, depth: d, tool_id, .. } = &mut groove.task {
        (*tabs, *side, *d, *tool_id) = (false, Side::On, Some(depth), Some(tool.into()));
    }
    let (mut p, maps) = material(
        &[(placed(1, [10.0, 10.0], [100.0, 40.0, T]), plate(100.0, 40.0, T))],
        vec![shape(10, LEFT), line],
        vec![pocket("one", vec![10], 3.0), turn("t", Axis::Y), groove],
    );
    let end_mill = p.tools.iter().find(|t| t.id == "t-endmill").unwrap().clone();
    let vbit = p.tools.iter_mut().find(|t| t.id == "t-vbit").unwrap();
    vbit.cutting = end_mill.cutting.clone();
    p.tools.push(Tool { id: "t-ball".into(), name: "Ø3.175 ball".into(), kind: ToolKind::BallEnd, ..end_mill });
    run(&p, &maps)
}

/// The later step is the groove, and what it stops short by lies between
/// the least that stands under its tip and the other side's floor: the
/// thickest that stands where it cut, its flank's cut at the groove's edge
/// counted. The depth that meets is the other side's floor from its face.
fn the_groove_is_the_later_step(t: &Timeline, least: f64) {
    let left = t.models[0].turned.left_between.as_ref().expect("the web under the groove");
    assert_eq!((left.places, left.between), (1, [1, 2]), "{left:#?}");
    assert!(left.thickest >= least && left.thickest <= 3.0, "{left:?}");
    let last = left.last_cut.as_ref().unwrap();
    assert_eq!((last.step_id.as_str(), last.side, last.meets), ("groove", 2, 3.0), "{last:?}");
    assert!(last.short_by >= least && last.short_by <= 3.0, "{last:?}");
    let short = t.steps[2].short_of.as_ref().expect("the groove is told");
    assert_eq!((short.from_side, short.places, short.meets), (1, 1, 3.0));
    assert!(t.steps[0].short_of.is_none());
}

#[test]
fn a_v_bit_groove_over_a_web_is_its_later_step() {
    // 60°, 2 deep: 2.31 wide at the face, its edge 0.05 short of the plate.
    let t = grooved("t-vbit", 10.0 - 0.05 - 2.0 * 30f64.to_radians().tan(), 2.0);
    the_groove_is_the_later_step(&t, 1.0);
}

#[test]
fn a_ball_end_groove_over_a_web_is_its_later_step() {
    // 3.175, 1 deep: 2.95 wide at the face, its edge 0.005 short of the
    // plate, over the cell beside it (cells of 0.06, the plate's first at
    // 10.05). A ball's flank ends where it is drawn: 0.05 short, it reaches
    // no further than the cell before that one, and what stands under it
    // touches no cell of the plate.
    let r: f64 = 3.175 / 2.0;
    let half = (r * r - (r - 1.0) * (r - 1.0)).sqrt();
    let t = grooved("t-ball", 10.0 - 0.005 - half, 1.0);
    the_groove_is_the_later_step(&t, 2.0);
}

/// Open for the owner: the ball end groove drawn 0.05 short of the plate, as
/// it was before the one sheet. Its flank reaches no further than the cell
/// before the one beside the plate, so what stands under it, 2 to 3 thick,
/// touches no cell of the plate, and nothing is said of it: no web left
/// between the sides, no step told it stops short. What joins the part is
/// said, but as the cell beside the plate has it, only cut from side 1: 3
/// thick, not the 2 under the groove's tip one cell farther out. This pins
/// what the check says now; whether a web a cell away from a part is to be
/// said with the part is the owner's to choose.
#[test]
fn a_ball_end_groove_a_cell_short_of_the_plate_says_no_web() {
    let r: f64 = 3.175 / 2.0;
    let half = (r * r - (r - 1.0) * (r - 1.0)).sqrt();
    let t = grooved("t-ball", 10.0 - 0.05 - half, 1.0);
    let part = &t.models[0].turned;
    assert_eq!(part.left_between, None, "{:#?}", part.left_between);
    assert!(t.steps.iter().all(|s| s.short_of.is_none()), "{:?}", t.steps.iter().map(|s| &s.short_of).collect::<Vec<_>>());
    let joined = part.still_joined.as_ref().expect("what joins the part");
    assert_eq!((joined.places, joined.tabs, joined.others, joined.thinnest), (1, 0, 1, Some(3.0)), "{joined:#?}");
    assert!(part.sides.iter().all(|s| s.drawn.is_none() && s.end.is_some_and(|e| e.cut_into.is_none())), "{:#?}", part.sides);
}
