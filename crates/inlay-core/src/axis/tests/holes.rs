//! Where a drilling's holes are said to go on a bar and how deep, held to the
//! files that drill them and to numbers worked out by hand. The bars, 160 long,
//! are `reach_scene`'s, and no shape is a rectangle.

use super::reach_scene::{ask, bar_of, list_says, low_over_the_bed, Far, Lies, HELD, HITS_THE_BED, LONG};
use super::run::{BACK, DRAWN};
use super::slant_tied::{drilling, held as part_held, hole as part_hole, with, PLAIN};
use super::*;
use crate::build::{build, Part};
use crate::project::{CutOverride, FromModel, HoleEnd, Setup};
use crate::tools::{Tool, ToolKind};
use crate::turn::tests::bored::{pointed_part, through_part};
use crate::turn::tests::flat::{bar_with, flat_placed, turn_to, BAR};

/// A triangle whose centre of area is at `x`, `y`: 4 along and 4 across from
/// its square corner, while the middle of the box round it is 6 from there. Its
/// short sides are `long` and 12, `long` below 0 for one that points back.
pub(super) fn triangle([x, y]: [f64; 2], long: f64) -> Vec<[f64; 2]> {
    let corner = [x - long / 3.0, y - 4.0];
    let mut ring = vec![corner, [corner[0] + long, corner[1]], [corner[0], corner[1] + 12.0]];
    if long < 0.0 {
        ring.reverse();
    }
    ring
}

/// A bit 3 across with a point of 118 degrees, 0.901 long, its shank as wide,
/// that sticks out `out` at the most and whose edges are 40 long.
pub(super) fn bit(out: f64) -> Tool {
    Tool { id: "bit".into(), tip_angle: Some(118.0), shank_diameter: 3.0, flute_length: Some(40.0), length: Some(10.0 + out), ..Tool::new("Bit", ToolKind::Drill, 3.0) }
}

/// How long the point of [`bit`] is.
const POINT: f64 = 0.9012909;

/// `p`, one of `bar_of`'s with the bar lying as `lies`, with a drilling of
/// `outer` in the place of its pocket, made by `tool`.
pub(super) fn drilled(p: &Project, lies: Lies, outer: Vec<[f64; 2]>, task: serde_json::Value, tool: Tool) -> Project {
    let mut p = p.clone();
    let id = if lies == Lies::OnEdge { BACK } else { DRAWN };
    p.design.as_mut().unwrap().regions.iter_mut().find(|region| region.id == id).unwrap().outer = outer;
    let cutting = p.tools[0].cutting.clone();
    p.tools[0] = Tool { cutting, ..tool };
    let mut said = task;
    (said["type"], said["toolId"]) = ("drill".into(), p.tools[0].id.clone().into());
    p.steps[1].task = serde_json::from_value(said).unwrap();
    p.validate().unwrap();
    p
}

pub(super) fn holes(p: &Project, id: &str) -> Vec<HoleOnBar> {
    let Task::Drill { tool_id, .. } = &p.steps.iter().find(|step| step.id == id).unwrap().task else { panic!() };
    let tool = p.tools.iter().find(|tool| Some(&tool.id) == tool_id.as_ref()).unwrap();
    drilled_on_bar(p, id, tool).unwrap().unwrap()
}

pub(super) fn the_hole(p: &Project) -> HoleOnBar {
    let all = holes(p, "cut");
    let [one] = all.as_slice() else { panic!("{all:?}") };
    one.clone()
}

/// The holes are where the file goes down, as deep as it does.
fn as_the_file(p: &Project, id: &str) -> Vec<HoleOnBar> {
    let all = holes(p, id);
    let built = build(p, id, Part::Pocket).unwrap();
    let mut drilled: Vec<[f64; 3]> = Vec::new();
    for s in built.interpreted.segments.iter().filter(|s| !s.rapid) {
        assert!((s.from[0] - s.to[0]).abs() + (s.from[1] - s.to[1]).abs() < 1e-6);
        match drilled.iter_mut().find(|at| (at[0] - s.to[0]).abs() + (at[1] - s.to[1]).abs() < 0.02) {
            Some(at) => at[2] = at[2].min(s.to[2]),
            None => drilled.push(s.to),
        }
    }
    let place = |hole: &HoleOnBar| [hole.spot.from, hole.spot.across.unwrap()[0], -hole.spot.depth];
    let near = |a: &[f64; 3], b: &[f64; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 1.1e-3);
    for hole in &all {
        assert!(hole.spot.from == hole.spot.to && hole.spot.across.is_some_and(|[a, b]| a == b));
        assert!(drilled.iter().any(|at| near(at, &place(hole))), "{hole:?} {drilled:?}");
    }
    assert!(drilled.iter().all(|at| all.iter().any(|hole| near(at, &place(hole)))), "{all:?} {drilled:?}");
    all
}

fn near(got: f64, want: f64) {
    assert!((got - want).abs() < 1e-3, "{got} {want}");
}

/// The middle of a hole is the shape's centre of area, not the middle of the
/// box round it, 2 away both ways, however the bar lies.
#[test]
fn a_hole_is_at_the_centre_of_area() {
    for lies in [Lies::Flat, Lies::OnEdge, Lies::Round] {
        let y = if lies == Lies::OnEdge { 7.0 } else { 14.0 };
        for (x, long) in [(64.0, 12.0), (91.5, -12.0)] {
            let p = drilled(&bar_of(lies, Far::Chuck, Some(HeldOn::Tip), 62.0), lies, triangle([x, y], long), serde_json::json!({ "depth": 5.5 }), bit(62.0));
            let all = as_the_file(&p, "cut");
            let spot = all[0].spot;
            near(spot.from, x);
            near(spot.across.unwrap()[0], y);
            assert_eq!((all.len(), all[0].shape), (1, if lies == Lies::OnEdge { BACK } else { DRAWN }));
        }
    }
}

/// Turned to 180 the bar's front is its back: the hole 14 from the one is 30.03
/// from the other, at the same place along it.
#[test]
fn turned_over_a_hole_is_as_far_from_the_other_side() {
    let base = bar_of(Lies::Flat, Far::Chuck, Some(HeldOn::Tip), 62.0);
    let mut p = drilled(&base, Lies::Flat, triangle([64.0, 14.0], 12.0), serde_json::json!({ "depth": 5.5 }), bit(62.0));
    near(as_the_file(&p, "cut")[0].spot.across.unwrap()[0], 14.0);
    p.steps[0] = to("t", 180.0);
    let spot = as_the_file(&p, "cut")[0].spot;
    near(spot.from, 64.0);
    near(spot.across.unwrap()[0], 44.03 - 14.0);
    let asked = as_the_step(&p, "cut", &ask(&p, 0.0)).unwrap();
    assert_eq!(asked.angle, Angle::of(180.0).unwrap());
}

/// By hand, on a bar 16.02 thick: to its tip as typed; to its full width the
/// point further; right through, the bar, what the step goes past it and the
/// point; and an end mill, which has none, without it.
#[test]
fn a_hole_is_as_deep_as_the_tip_goes() {
    let base = bar_of(Lies::Flat, Far::Chuck, Some(HeldOn::Tip), 62.0);
    let mill = Tool { kind: ToolKind::FlatEnd, tip_angle: None, ..bit(62.0) };
    let past = Setup::of(&base, &base.steps[1]).through_cut;
    assert!(past > 0.0);
    for (task, tool, deep, through) in [
        (serde_json::json!({ "depth": 5.5 }), bit(62.0), 5.5, false),
        (serde_json::json!({ "depth": 5.5, "depthOf": "full_width" }), bit(62.0), 5.5 + POINT, false),
        (serde_json::json!({}), bit(62.0), 16.02 + past + POINT, true),
        (serde_json::json!({ "startDepth": 2.0 }), bit(62.0), 16.02 + past + POINT, true),
        (serde_json::json!({ "depth": 5.5, "depthOf": "full_width" }), mill.clone(), 5.5, false),
        (serde_json::json!({}), mill, 16.02 + past, true),
    ] {
        let p = drilled(&base, Lies::Flat, triangle([64.0, 14.0], 12.0), task.clone(), tool);
        let spot = as_the_file(&p, "cut")[0].spot;
        near(spot.depth, deep);
        assert_eq!(spot.through, through, "{task}");
    }
}

/// The tool asked with takes the place of the step's own.
#[test]
fn another_tool_has_its_own_point() {
    let base = bar_of(Lies::Flat, Far::Chuck, Some(HeldOn::Tip), 62.0);
    let p = drilled(&base, Lies::Flat, triangle([64.0, 14.0], 12.0), serde_json::json!({}), bit(62.0));
    let past = Setup::of(&p, &p.steps[1]).through_cut;
    let blunt = Tool { id: "other".into(), diameter: 6.0, tip_angle: Some(90.0), ..bit(62.0) };
    near(drilled_on_bar(&p, "cut", &blunt).unwrap().unwrap()[0].spot.depth, 16.02 + past + 3.0);
    let ball = Tool { kind: ToolKind::BallEnd, name: "Ball".into(), ..bit(62.0) };
    let mut own = p.clone();
    own.tools[0] = Tool { cutting: p.tools[0].cutting.clone(), ..ball.clone() };
    assert_eq!(drilled_on_bar(&p, "cut", &ball).unwrap().unwrap()[0].refused, build(&own, "cut", Part::Pocket).unwrap_err());
}

/// 6 are kept from the jaws' tips to the tool's middle: 4 of the collet and 2.
/// The hole decides by its own middle, on either side of each wall, where the
/// middle of its shape's box is on the other.
#[test]
fn a_hole_by_the_jaws_is_free_on_its_own_side_of_the_wall() {
    let base = bar_of(Lies::Flat, Far::Chuck, Some(HeldOn::Tip), 62.0);
    let (first, second) = (HELD[0] + 6.0, LONG - HELD[1] - 6.0);
    for (x, long, free, whose) in [
        (first + 0.05, -12.0, true, ""),
        (first - 0.05, 12.0, false, "the chuck's jaws"),
        (second - 0.05, 12.0, true, ""),
        (second + 0.05, -12.0, false, "the second chuck's jaws"),
    ] {
        for task in [serde_json::json!({ "depth": 7.0 }), serde_json::json!({})] {
            let p = drilled(&base, Lies::Flat, triangle([x, 14.0], long), task, bit(62.0));
            let got = at_a_hole(&p, &as_the_step(&p, "cut", &ask(&p, 0.0)).unwrap(), &the_hole(&p)).unwrap();
            assert_eq!(got.refused, list_says(&p).0, "{x}");
            assert_eq!((got.refused.is_empty(), got.stick_out.is_some()), (free, free), "{x}: {got:?}");
            assert!(free || got.refused[0].contains(whose), "{got:?}");
        }
    }
}

/// Two shapes on one centre are drilled as one hole, and each is said; the
/// shapes are in the order the step names them, each once.
#[test]
fn each_shape_has_its_hole() {
    let base = bar_of(Lies::Flat, Far::Chuck, Some(HeldOn::Tip), 62.0);
    let mut p = drilled(&base, Lies::Flat, triangle([64.0, 14.0], 12.0), serde_json::json!({ "depth": 5.5 }), bit(62.0));
    let design = p.design.as_mut().unwrap();
    let like = design.regions.iter().find(|region| region.id == DRAWN).unwrap().clone();
    design.regions.retain(|region| region.id == DRAWN);
    design.regions.push(crate::project::DesignRegion { id: 31, outer: triangle([64.004, 14.0], -6.0), ..like.clone() });
    design.regions.push(crate::project::DesignRegion { id: 30, outer: triangle([90.0, 30.0], -12.0), ..like });
    p.steps[1].region_ids = vec![30, DRAWN, 31, 30];
    let all = as_the_file(&p, "cut");
    assert_eq!(all.iter().map(|hole| hole.shape).collect::<Vec<_>>(), [30, DRAWN, 31]);
    assert_eq!(all[1].spot, all[2].spot);
    near(all[0].spot.from, 90.0);
}

/// Depths the material does not take: the build's own lines, of the hole at its
/// place. A step that holds no shape of its side has no place to say.
#[test]
fn holes_that_are_refused_have_the_steps_lines() {
    let base = bar_of(Lies::Flat, Far::Chuck, Some(HeldOn::Tip), 62.0);
    for task in [
        serde_json::json!({ "depth": 16.02 }),
        serde_json::json!({ "depth": 15.5, "depthOf": "full_width" }),
        serde_json::json!({ "depth": 3.0, "startDepth": 4.0 }),
        serde_json::json!({ "startDepth": 17.0 }),
    ] {
        let p = drilled(&base, Lies::Flat, triangle([64.0, 14.0], 12.0), task, bit(62.0));
        let hole = the_hole(&p);
        assert_eq!((hole.refused.len(), &hole.refused), (1, &build(&p, "cut", Part::Pocket).unwrap_err()));
        near(hole.spot.from, 64.0);
    }
    // Drawn shapes at a slant.
    let mut p = drilled(&base, Lies::Flat, triangle([64.0, 14.0], 12.0), serde_json::json!({}), bit(62.0));
    p.steps[0] = to("t", 30.0);
    assert_eq!(drilled_on_bar(&p, "cut", &p.tools[0]).unwrap().unwrap_err(), build(&p, "cut", Part::Pocket).unwrap_err());
}

/// What keeps every step off the bar, and a tool too short, are said of the
/// holes and do not hide where they are.
#[test]
fn a_bar_no_step_is_cut_on_has_its_holes() {
    let base = bar_of(Lies::Flat, Far::Chuck, Some(HeldOn::Tip), 62.0);
    let p = drilled(&base, Lies::Flat, triangle([64.0, 14.0], 12.0), serde_json::json!({}), Tool { flute_length: Some(9.0), ..bit(62.0) });
    let place = the_hole(&p);
    let said = |p: &Project| at_a_hole(p, &ask(p, 0.0), &the_hole(p)).unwrap().refused;
    assert_eq!(said(&p), build(&p, "cut", Part::Pocket).unwrap_err());
    let p = low_over_the_bed(&p);
    assert_eq!(the_hole(&p), place);
    let why = build(&p, "cut", Part::Pocket).unwrap_err();
    assert!(why.len() == 1 && why[0].contains(HITS_THE_BED), "{why:?}");
    assert_eq!(said(&p), why);
}

#[test]
fn only_a_drilling_on_a_bar_has_holes() {
    let base = bar_of(Lies::Flat, Far::Chuck, Some(HeldOn::Tip), 62.0);
    let mut p = drilled(&base, Lies::Flat, triangle([64.0, 14.0], 12.0), serde_json::json!({}), bit(62.0));
    let tool = p.tools[0].clone();
    assert!(drilled_on_bar(&base, "cut", &tool).is_none() && as_the_step(&base, "cut", &ask(&base, 0.0)).is_none());
    assert!(drilled_on_bar(&p, "t", &tool).is_none() && drilled_on_bar(&p, "none", &tool).is_none());
    p.steps.remove(0);
    p.base.held = Held::Bed;
    assert!(drilled_on_bar(&p, "cut", &tool).is_none() && as_the_step(&p, "cut", &ask(&base, 0.0)).is_none());
}

/// The step's own safe height and pass are taken where the asking says none.
#[test]
fn a_hole_is_asked_as_its_step_is_cut() {
    let base = bar_of(Lies::Flat, Far::Chuck, Some(HeldOn::Tip), 62.0);
    let mut p = drilled(&base, Lies::Flat, triangle([64.0, 14.0], 12.0), serde_json::json!({}), bit(62.0));
    p.steps[1].setup = Some(Setup { safe_height: 23.0, ..p.setup });
    p.steps[1].cut_overrides.insert("bit".into(), CutOverride { stepdown: Some(0.75), ..CutOverride::default() });
    let asked = as_the_step(&p, "cut", &ask(&p, 90.0)).unwrap();
    assert_eq!((asked.angle, asked.safe_height, asked.pass), (Angle::of(0.0).unwrap(), Some(23.0), Some(0.75)));
    let asked = as_the_step(&p, "cut", &ReachAsk { safe_height: Some(9.0), pass: Some(2.0), ..ask(&p, 90.0) }).unwrap();
    assert_eq!((asked.safe_height, asked.pass), (Some(9.0), Some(2.0)));
}

/// A drilling tied to a part, the bar at 30: a flat hole to its floor, one that
/// ends in a point with a sharper and a blunter bit, one through the part, and
/// one typed deeper: each as its file has it.
#[test]
fn a_parts_holes_are_each_as_deep_as_the_part_has_them() {
    let p = part_held(PLAIN, BAR);
    let p = with(&p, vec![turn_to("t", 30.0), drilling(&p)]);
    let flat = as_the_file(&p, "drill");
    assert_eq!((flat.len(), flat[0].shape, flat[0].spot.through), (1, part_hole(&p), false));
    let mut depths = vec![flat[0].spot.depth];
    let pointed = pointed_part(30.0, 118.0);
    let through = through_part(30.0);
    for (part, end, angle, typed) in [
        (&pointed, HoleEnd::Point, 118.0, None),
        (&pointed, HoleEnd::Point, 150.0, None),
        (&through, HoleEnd::Through, 118.0, None),
        (&through, HoleEnd::Through, 118.0, Some(26.5)),
    ] {
        let mut q = bar_with(part, flat_placed(&part.0), BAR, BarShape::Rectangular, &[], &[30.0], Vec::new());
        let cutting = p.tools[0].cutting.clone();
        q.tools = vec![Tool { id: "t-5".into(), tip_angle: Some(angle), cutting, flute_length: Some(60.0), length: Some(75.0), ..Tool::new("Drill", ToolKind::Drill, 5.0) }];
        assert_eq!(q.design.as_ref().unwrap().regions.iter().find_map(|r| r.feature.as_ref()?.hole).unwrap().end, end);
        let mut step = drilling(&q);
        if let Some(depth) = typed {
            step.from_model.as_mut().unwrap().depths.insert(part_hole(&q), FromModel::to_thousandths(depth));
        }
        let q = with(&q, vec![turn_to("t", 30.0), step]);
        depths.push(as_the_file(&q, "drill")[0].spot.depth);
    }
    // The blunter bit stops short by 2.5 (1 / tan 59 - 1 / tan 75), and the
    // point of the other goes 2.5 / tan 59 past the part and the depth typed.
    let tan = |degrees: f64| f64::to_radians(degrees).tan();
    near(depths[1] - depths[0], 2.5 / tan(59.0));
    near(depths[1] - depths[2], 2.5 / tan(59.0) - 2.5 / tan(75.0));
    near(depths[3] - depths[0], 3.5 + 2.5 / tan(59.0));
    near(depths[4], 26.5 + 2.5 / tan(59.0));
}
