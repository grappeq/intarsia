//! The chuck and the tailstock: what comes too near them gives no file, in
//! words, and what keeps off them does. On `run`'s bar, 60.04 long, 44.03
//! deep and 16.02 thick, cut at 0 and 180 by a drawn step and at 90 and 270
//! by one on a part's shapes of that edge. No shape is a rectangle.

use super::no_walls::{no_walls, with_walls};
use super::run::{all_round, by_hand, turned_bar, BACK, DRAWN, FRONT, UNDER};
use super::*;
use crate::build::{build, join_at, Part};
use crate::gcode::Segment;
use crate::project::Setup;
use crate::timeline::timeline;
use crate::toolpath::{ProgramTool, P3};
use crate::turn::refusals;
use crate::turn::tests::edges::SIZE;

/// How much of the bar is in the chuck here.
pub(super) const HELD: f64 = 12.0;

/// A pocket 4 deep at each quarter, and its shape. Its floor is 4 to 18 mm
/// over the axis, under the round of the chuck, 25, and of the tailstock, 35.
pub(super) const SIDES: [(f64, u32); 4] = [(0.0, DRAWN), (90.0, BACK), (180.0, UNDER), (270.0, FRONT)];

/// The bar turned to `degrees` and the shape `region` pocketed there, the
/// shape with the outline `outer`.
pub(super) fn pocketed(degrees: f64, region: u32, outer: Vec<[f64; 2]>, tailstock: bool) -> Project {
    let mut p = turned_bar(vec![to("t", degrees), pocket("cut", region, 4.0)]);
    p.base.held = Held::Axis(Bar { in_chuck: Some(HELD), tailstock, ..Bar::default() });
    p.design.as_mut().unwrap().regions.iter_mut().find(|r| r.id == region).unwrap().outer = outer;
    p.validate().unwrap();
    p
}

/// A shape that begins straight across at `x` along the bar.
pub(super) fn from_x(x: f64) -> Vec<[f64; 2]> {
    vec![[x, 3.0], [x + 14.0, 4.5], [x + 11.0, 12.0], [x, 13.0]]
}

/// A shape that ends straight across at `x`.
pub(super) fn up_to_x(x: f64) -> Vec<[f64; 2]> {
    vec![[x - 14.0, 4.5], [x, 3.0], [x, 13.0], [x - 11.0, 12.0]]
}

/// What the step says instead of a file, built alone and in the list.
pub(super) fn refused(p: &Project) -> Vec<String> {
    // Nor does the wall let through what they refused.
    with_walls(|| assert!(build(p, "cut", Part::Pocket).is_err()));
    let why = build(p, "cut", Part::Pocket).unwrap_err();
    let t = timeline(p).unwrap();
    assert_eq!(t.steps[1].errors, why);
    assert!(t.steps[1].segments.is_empty() && t.files[0].built.is_none() && !t.files[0].complete);
    assert!(t.snapshots.iter().all(|shot| shot.heights.iter().all(|z| *z == 0.0)));
    why
}

/// The step and its list give a file, the same one made again.
pub(super) fn is_built(p: &Project) {
    let text = || {
        let t = timeline(p).unwrap();
        assert!(t.steps[1].errors.is_empty() && t.files[0].complete && t.files[0].errors.is_empty(), "{:?} {:?}", t.steps[1].errors, t.files[0].errors);
        (t.files[0].built.as_ref().unwrap().gcode.clone(), build(p, "cut", Part::Pocket).unwrap().gcode)
    };
    assert_eq!(text(), text());
}

pub(super) fn name(p: &Project) -> String {
    format!("\"{}\"", p.tools[0].name)
}

#[test]
fn a_pocket_into_the_chuck_gives_no_file_and_one_clear_of_it_does() {
    let _open = no_walls();
    for (degrees, region) in SIDES {
        let p = |x: f64| pocketed(degrees, region, from_x(x), false);
        let tool = name(&p(HELD));
        assert_eq!(refused(&p(HELD - 3.0)), [format!("{tool} would hit the chuck's jaws: 2 mm are kept off them.")], "{degrees}");
        assert_eq!(refused(&p(HELD + 0.8)), [format!("{tool} passes 0.8 mm from the chuck's jaws, and 2 mm are kept off them.")], "{degrees}");
        // As near as is kept, and 1 mm outside it.
        is_built(&p(HELD + 2.0));
        is_built(&p(HELD + 3.0));
    }
}

#[test]
fn a_cut_beside_the_tailstock_gives_no_file_and_one_clear_of_it_does() {
    let _open = no_walls();
    for (degrees, region) in SIDES {
        let p = |x: f64| pocketed(degrees, region, up_to_x(x), true);
        let tool = name(&p(40.0));
        assert_eq!(refused(&p(SIZE[0])), [format!("{tool} would hit the tailstock: 2 mm are kept off it.")], "{degrees}");
        assert_eq!(refused(&p(SIZE[0] - 0.8)), [format!("{tool} passes 0.8 mm from the tailstock, and 2 mm are kept off it.")], "{degrees}");
        is_built(&p(SIZE[0] - 2.0));
        is_built(&p(SIZE[0] - 3.0));
    }
}

#[test]
fn with_no_tailstock_a_cut_to_the_bars_free_end_is_built() {
    for (degrees, region) in SIDES {
        is_built(&pocketed(degrees, region, up_to_x(SIZE[0]), false));
    }
}

/// The chuck reaches outward from the bar's low end with no end of its own:
/// a cut wholly before X 0, near it or far off, is in it, with none of the
/// bar said to be in the jaws too.
#[test]
fn a_cut_before_the_bars_low_end_is_in_the_chuck() {
    let _open = no_walls();
    for (degrees, region) in SIDES {
        for (end, held) in [(-1.0, HELD), (-25.0, HELD), (-1.0, 0.0)] {
            let mut p = pocketed(degrees, region, up_to_x(end), false);
            p.base.held = Held::Axis(Bar { in_chuck: Some(held), ..Bar::default() });
            assert_eq!(refused(&p), [format!("{} would hit the chuck's jaws: 2 mm are kept off them.", name(&p))], "{degrees} {end} {held}");
        }
    }
}

/// One error of the chuck and one of the tailstock, not one a move.
#[test]
fn a_cut_from_one_place_to_the_other_says_each_once() {
    let across = vec![[HELD - 3.0, 3.0], [SIZE[0], 4.5], [SIZE[0], 12.0], [HELD - 3.0, 13.0]];
    let p = pocketed(0.0, DRAWN, across, true);
    let why = refused(&p);
    assert!(why.len() == 2 && why[0].contains("the chuck's jaws") && why[1].contains("the tailstock"), "{why:?}");
}

/// What is kept, and how wide the two are, are the machine's.
#[test]
fn the_machines_own_sizes_are_kept_off() {
    let _open = no_walls();
    let mut p = pocketed(0.0, DRAWN, from_x(HELD + 3.0), false);
    p.machine.axis.as_mut().unwrap().clearance = Some(3.25);
    assert_eq!(refused(&p), [format!("{} passes 3 mm from the chuck's jaws, and 3.25 mm are kept off them.", name(&p))]);
    // A chuck that ends under the pocket's floor, 4.01 over the axis.
    let mut p = pocketed(0.0, UNDER, from_x(HELD + 1.0), false);
    p.steps.remove(0);
    p.machine.axis.as_mut().unwrap().chuck_diameter = Some(4.0);
    build(&p, "cut", Part::Pocket).unwrap();
}

/// A bit is as wide as its shank all the way down, which errs to the safe
/// side: 3 mm off with its edges, 1.6 with its shank.
#[test]
fn a_shank_wider_than_the_cutting_edges_is_what_passes() {
    let _open = no_walls();
    let mut p = pocketed(90.0, BACK, from_x(HELD + 3.0), false);
    p.tools[0].shank_diameter = 6.0;
    assert_eq!(refused(&p), [format!("{} passes 1.5 mm from the chuck's jaws, and 2 mm are kept off them.", name(&p))]);
}

/// A bar wider than the chuck, 80 deep and 60 thick: a pocket 2 deep passes
/// 3 mm over the jaws, and what of the bar they hold is not cut all the same.
#[test]
fn the_stretch_in_the_jaws_is_not_cut_where_the_tool_passes_over_them() {
    let _open = no_walls();
    let at = |x: f64| {
        let mut p = sized(bar(vec![to("t", 180.0), pocket("cut", 0, 2.0)]));
        p.base.thickness = 60.0;
        let design = p.design.as_mut().unwrap();
        design.height = 80.0;
        design.regions.truncate(1);
        design.regions[0].outer = from_x(x).into_iter().map(|[x, y]| [x, y + 30.0]).collect();
        p.validate().unwrap();
        p
    };
    let p = at(14.0);
    assert_eq!(refused(&p), [format!("{} would cut the 15 mm of the bar that the chuck's jaws hold, and no step may cut there.", name(&p))]);
    is_built(&at(15.0));
}

/// The places of the bar as it lies at `degrees`, and its bit in the holder.
pub(super) fn places_at(degrees: f64) -> (Places, Vec<ProgramTool>, f64) {
    let p = pocketed(degrees, DRAWN, from_x(30.0), true);
    let size = crate::turn::lies(&p)[1].size(SIZE);
    let tools = vec![ProgramTool { number: 1, tool: p.tools[0].clone() }];
    (Places::of(&p, size).unwrap().unwrap(), tools, size[2])
}

pub(super) fn moves(through: &[P3], rapid: bool) -> Vec<Segment> {
    let line = |k: usize| k as u32 + 1;
    through.windows(2).enumerate().map(|(k, w)| Segment { from: w[0], to: w[1], rapid, feed: 600.0, tool: 1, rpm: 12000, line: line(k) }).collect()
}

/// No built step makes such a rapid, which goes at the height of travel: the
/// moves are given to the check. The chuck's top is 25 over the axis, the
/// tailstock's 35, and the axis half the bar's height under its top.
#[test]
fn a_rapid_low_over_the_chuck_or_the_tailstock_is_too_near() {
    let _open = no_walls();
    for degrees in [0.0, 90.0, 180.0, 270.0] {
        let (places, tools, high) = places_at(degrees);
        let y = crate::turn::lies(&pocketed(degrees, DRAWN, from_x(30.0), true))[1].size(SIZE)[1] / 2.0;
        let said = |over: f64, x: f64| {
            let z = over - high / 2.0;
            let up = 60.0 - high / 2.0;
            places.too_near(&moves(&[[35.0, y, up], [35.0, y, z], [x, y + 1.0, z], [35.0, y, z]], true), &tools)
        };
        let tool = &tools[0].tool.name;
        assert_eq!(said(26.5, 5.0), [format!("\"{tool}\" passes 1.5 mm from the chuck's jaws, and 2 mm are kept off them.")], "{degrees}");
        assert_eq!(said(24.0, 5.0), [format!("\"{tool}\" would hit the chuck's jaws: 2 mm are kept off them.")], "{degrees}");
        assert_eq!(said(25.04, 5.0), [format!("\"{tool}\" passes less than 0.1 mm from the chuck's jaws, and 2 mm are kept off them.")], "{degrees}");
        assert!(said(27.0, 5.0).is_empty(), "{degrees}");
        assert_eq!(said(36.0, 62.0), [format!("\"{tool}\" passes 1 mm from the tailstock, and 2 mm are kept off it.")], "{degrees}");
        assert!(said(37.0, 62.0).is_empty(), "{degrees}");
        // Over the bar between them it may go lower than either.
        assert!(said(23.0, 40.0).is_empty(), "{degrees}");
    }
}

/// A tool the file names nowhere is an internal error, and not kept quiet.
#[test]
fn a_move_with_a_tool_not_known_is_an_internal_error() {
    let (places, _, _) = places_at(0.0);
    let why = places.too_near(&moves(&[[35.0, 20.0, 40.0], [36.0, 20.0, 40.0]], true), &[]);
    assert!(why.len() == 1 && why[0].starts_with("Internal error: "), "{why:?}");
}

/// After a change of tool the tool goes across from a place not known, which
/// may be behind the chuck: at a safe height under what is kept it is
/// refused, in words that say what to change.
#[test]
fn a_safe_height_under_what_is_kept_is_refused_for_the_way_across() {
    let at = |safe_height: f64, tailstock: bool| {
        let mut p = pocketed(90.0, BACK, from_x(30.0), tailstock);
        p.steps[1].setup = Some(Setup { safe_height, ..Setup::default() });
        p
    };
    for (tailstock, what, it) in [(false, "the chuck's jaws", "them"), (true, "the tailstock", "it")] {
        let p = at(1.0, tailstock);
        let want = format!("{} goes across 1 mm over {what} after it is put in, and 2 mm are kept off {it}: raise the safe height.", name(&p));
        assert_eq!(refused(&p), [want]);
        is_built(&at(2.0, tailstock));
    }
}

/// The joined file is held against both of its own, each part as the bar lies
/// for it, and says which step it is.
#[test]
fn a_joined_file_is_checked_part_by_part() {
    let _open = no_walls();
    let p = turned_bar(all_round());
    let built: Vec<_> = ["top", "back", "under", "front"].map(|id| build(&p, id, Part::Pocket).unwrap()).into();
    let parts: Vec<_> = ["top", "back", "under", "front"].into_iter().zip(&built).collect();
    let places = [0, 2, 4, 6];
    join_at(&p, &parts, &places, 0, "stock").unwrap();
    // The front's shape begins at 6 along the bar, the next nearest at 8.
    let mut deeper = p.clone();
    deeper.base.held = Held::Axis(Bar { in_chuck: Some(5.0), ..Bar::default() });
    let why = join_at(&deeper, &parts, &places, 0, "stock").unwrap_err();
    assert!(why.len() == 1 && why[0].starts_with("front: \"") && why[0].ends_with("mm from the chuck's jaws, and 2 mm are kept off them."), "{why:?}");
}

/// Without the holder's diameter every step that cuts on the axis is refused
/// in a line that names it, and a turn is not; on the bed nothing is asked.
#[test]
fn a_step_on_the_axis_is_refused_while_the_holders_diameter_is_not_typed() {
    let mut p = turned_bar(all_round());
    p.machine.holder_diameter = None;
    assert!(HOLDER.starts_with("The holder's diameter is not known") && !HOLDER.contains('\n'));
    for (at, step) in p.steps.iter().enumerate() {
        let want: Vec<String> = if step.task.cuts() { vec![HOLDER.to_string()] } else { Vec::new() };
        assert_eq!(refusals(&p, at), want, "{}", step.id);
    }
    assert_eq!(build(&p, "back", Part::Pocket).unwrap_err(), [HOLDER]);
    let t = timeline(&p).unwrap();
    assert!(t.steps[0].errors == [HOLDER] && t.files[0].built.is_none());
    let hand = by_hand(&p);
    assert!((0..hand.steps.len()).all(|at| refusal(&hand, at).is_none()));
    build(&hand, "back", Part::Pocket).unwrap();
}

/// On the bed there are none.
#[test]
fn a_project_on_the_bed_has_no_such_places() {
    let p = turned_bar(all_round());
    assert_eq!(Places::of(&by_hand(&p), SIZE), Ok(None));
    assert!(Places::of(&p, SIZE).unwrap().unwrap().tailstock.is_none());
}
