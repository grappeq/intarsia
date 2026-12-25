//! The holes of a drilling that its build refuses: each is still said where it
//! is, with the build's own line, and those that are not refused are said as if
//! it were not there. A drawn drilling is on `reach_scene`'s bar and a tied one
//! on `turn::tests::flat`'s, its part's hole laid more than once along the bar.

use super::holes::{bit, drilled, holes, triangle};
use super::reach_scene::{ask, bar_of, Far, Lies};
use super::run::DRAWN;
use super::slant_tied::{drilling, hole as part_hole, with};
use super::*;
use crate::build::{build, Part};
use crate::project::{DesignRegion, Feature, FeatureKind, FromModel, HoleEnd, Setup};
use crate::tools::{Tool, ToolKind};
use crate::turn::tests::bored::{pointed_part, through_part};
use crate::turn::tests::flat::{bar_with, flat_of, flat_placed, turn_to, BAR, BOX, HOLE};
use crate::turn::Face;

/// The hole of [`apart`] in the open and the one past the wall by the jaws,
/// which is 18 along the bar.
const OPEN: [f64; 2] = [64.0, 14.0];
const PAST: [f64; 2] = [16.5, 21.0];

/// A drilling of two triangles whose centres of area are [`OPEN`] and [`PAST`].
fn apart(task: serde_json::Value, tool: Tool) -> Project {
    let base = bar_of(Lies::Flat, Far::Chuck, Some(HeldOn::Tip), 62.0);
    let mut p = drilled(&base, Lies::Flat, triangle(OPEN, 12.0), task, tool);
    let design = p.design.as_mut().unwrap();
    let like = design.regions.iter().find(|region| region.id == DRAWN).unwrap().clone();
    design.regions.push(DesignRegion { id: 31, outer: triangle(PAST, -6.0), ..like });
    p.steps[1].region_ids = vec![DRAWN, 31];
    p.validate().unwrap();
    p
}

fn lines(p: &Project, id: &str) -> Vec<String> {
    build(p, id, Part::Pocket).err().unwrap_or_default()
}

/// What each hole of the step `id` is refused in, the bar turned to `degrees`.
fn each(p: &Project, id: &str) -> Vec<(HoleOnBar, AtSpot)> {
    let ask = |p: &Project| as_the_step(p, id, &ReachAsk { tool: tool_of(p, id), ..ask(p, 0.0) }).unwrap();
    holes(p, id).into_iter().map(|hole| (hole.clone(), at_a_hole(p, &ask(p), &hole).unwrap())).collect()
}

fn tool_of(p: &Project, id: &str) -> Tool {
    let Task::Drill { tool_id, .. } = &p.steps.iter().find(|step| step.id == id).unwrap().task else { panic!() };
    p.tools.iter().find(|tool| Some(&tool.id) == tool_id.as_ref()).unwrap().clone()
}

fn near(got: f64, want: f64) {
    assert!((got - want).abs() < 1e-3, "{got} {want}");
}

/// Both holes at their places, `deep`, in the lines the step gives instead of a
/// file, which begin as `begins`.
fn both_refused(p: &Project, deep: f64, begins: &[&str]) {
    let want = lines(p, "cut");
    assert_eq!(want.len(), begins.len(), "{want:?}");
    assert!(want.iter().zip(begins).all(|(line, begins)| line.starts_with(begins)), "{want:?}");
    let got = each(p, "cut");
    assert_eq!(got.iter().map(|(hole, _)| hole.shape).collect::<Vec<_>>(), [DRAWN, 31]);
    for ((hole, at), [x, y]) in got.iter().zip([OPEN, PAST]) {
        assert_eq!((&hole.refused, &at.refused, at.uncut_bar), (&want, &want, false));
        near(hole.spot.from, x);
        near(hole.spot.across.unwrap()[0], y);
        near(hole.spot.depth, deep);
    }
    // The one past the wall takes no tool, however long.
    assert!(got[0].1.stick_out.is_some() && got[1].1.stick_out.is_none(), "{got:?}");
}

#[test]
fn holes_deeper_than_the_bar_and_not_through_are_where_they_are() {
    both_refused(&apart(serde_json::json!({ "depth": 20.0 }), bit(62.0)), 20.0, &["The cut is 20 mm deep but the stock is only 16.02 mm thick. To cut right through, choose"]);
    both_refused(&apart(serde_json::json!({ "depth": 16.02 }), bit(62.0)), 16.02, &["The cut is 16.02 mm deep"]);
    // And the edges too short for them besides, in one build.
    let short = Tool { flute_length: Some(9.0), ..bit(62.0) };
    both_refused(&apart(serde_json::json!({ "depth": 20.0 }), short), 20.0, &["The cut is 20 mm deep", "The holes go 20 mm deep, but the cutting edges of"]);
}

/// The point is 0.901 long: 15.5 and it are past 16.02.
#[test]
fn holes_whose_point_is_past_the_bar_are_where_they_are() {
    let p = apart(serde_json::json!({ "depth": 15.5, "depthOf": "full_width" }), bit(62.0));
    both_refused(&p, 15.5 + 1.5 / 59f64.to_radians().tan(), &["The holes are full width down to 15.5 mm and the drill's point goes on to 16.4 mm, but the stock is only 16.02 mm thick."]);
}

/// With a tool that has no point the holes are as deep as the step asks.
#[test]
fn holes_of_a_tool_that_drills_none_are_where_they_are() {
    let ball = Tool { kind: ToolKind::BallEnd, tip_angle: None, ..bit(62.0) };
    let why = "\"Bit\" is a ball end mill, which leaves a round bottom: a drilling takes a drill or a flat end mill.";
    both_refused(&apart(serde_json::json!({ "depth": 7.0 }), ball.clone()), 7.0, &[why]);
    both_refused(&apart(serde_json::json!({ "depth": 7.0, "depthOf": "full_width" }), ball.clone()), 7.0, &[why]);
    both_refused(&apart(serde_json::json!({ "depth": 20.0 }), ball.clone()), 20.0, &["The cut is 20 mm deep", why]);
    let p = apart(serde_json::json!({}), ball);
    both_refused(&p, 16.02 + Setup::of(&p, &p.steps[1]).through_cut, &[why]);
    assert!(holes(&p, "cut").iter().all(|hole| hole.spot.through));
    let v = Tool { kind: ToolKind::VBit, tip_angle: Some(60.0), ..bit(62.0) };
    both_refused(&apart(serde_json::json!({ "depth": 7.0 }), v), 7.0, &["\"Bit\" is not a drill or an end mill."]);
}

/// Edges and a shank too short, from the surface and from where the step
/// starts, and a start below the holes' end.
#[test]
fn holes_a_tool_is_too_short_for_are_where_they_are() {
    let short = Tool { flute_length: Some(8.0), ..bit(62.0) };
    let neck = Tool { flute_length: None, shoulder_length: Some(8.0), shank_diameter: 6.0, ..bit(62.0) };
    both_refused(&apart(serde_json::json!({ "depth": 12.0 }), short.clone()), 12.0, &["The holes go 12 mm deep, but the cutting edges of \"Bit\" are only 8 mm long."]);
    both_refused(&apart(serde_json::json!({ "depth": 14.0, "startDepth": 4.0 }), short), 14.0, &["The holes go 14 mm deep, "]);
    both_refused(&apart(serde_json::json!({ "depth": 12.0 }), neck), 12.0, &["The holes go 12 mm deep, but \"Bit\" is as wide as its shank, 6 mm, from 8 mm up."]);
    both_refused(&apart(serde_json::json!({ "depth": 3.0, "startDepth": 4.0 }), bit(62.0)), 3.0, &["The holes start 4 mm deep, but they go only 3 mm deep."]);
}

/// The jaws not ticked, no step is cut whatever its depth: that is said first
/// and alone, as by the build.
#[test]
fn what_keeps_every_step_off_the_bar_is_before_the_depth() {
    let mut p = apart(serde_json::json!({ "depth": 20.0 }), bit(62.0));
    p.base.held.bar_mut().unwrap().jaws_checked = None;
    let want = lines(&p, "cut");
    assert!(want.len() == 1 && !want[0].contains("20 mm deep"), "{want:?}");
    for (hole, at) in each(&p, "cut") {
        assert_eq!((at.refused, hole.refused.len()), (want.clone(), 1));
    }
}

/// With no shape to drill there is no place, and the build's first line is all.
#[test]
fn a_step_with_no_shapes_has_the_builds_line() {
    let mut p = apart(serde_json::json!({ "depth": 20.0 }), bit(62.0));
    p.steps[1].region_ids.clear();
    let said = |p: &Project| drilled_on_bar(p, "cut", &p.tools[0]).unwrap().unwrap_err();
    assert_eq!(said(&p), lines(&p, "cut")[..1]);
    assert!(said(&p)[0].starts_with("The operation has no shapes."));
    // An open line alone, and beside a shape, whose hole it leaves as it is.
    let mut p = apart(serde_json::json!({ "depth": 7.0 }), bit(62.0));
    let region = p.design.as_mut().unwrap().regions.iter_mut().find(|region| region.id == 31).unwrap();
    region.open = true;
    assert_eq!(holes(&p, "cut").iter().map(|hole| hole.shape).collect::<Vec<_>>(), [DRAWN]);
    p.steps[1].region_ids = vec![31];
    assert_eq!(said(&p), lines(&p, "cut"));
    assert!(said(&p)[0].starts_with("What is chosen is an open line"));
}

/// The bar with the part whose hole is brought up at `degrees`, 0 or 180, on
/// the face, and a drilling of `more` shapes, each made of the part's hole: laid
/// `along` the bar from it and changed. The first is the hole itself.
fn tied_of(degrees: f64, more: &[(f64, &dyn Fn(&mut Feature))], depths: &[(usize, f64)], tool: Tool) -> (Project, Vec<u32>) {
    let part = flat_of(BOX, HOLE, degrees);
    tied_part(&part, degrees, more, depths, tool)
}

type Part3 = (Vec<crate::model::Triangle>, Vec<crate::holes::PartFace>);

fn tied_part(part: &Part3, degrees: f64, more: &[(f64, &dyn Fn(&mut Feature))], depths: &[(usize, f64)], tool: Tool) -> (Project, Vec<u32>) {
    let face = if degrees == 180.0 { Face::Bottom } else { Face::Top };
    let mut p = bar_with(part, flat_placed(&part.0), BAR, BarShape::Rectangular, &[face], &[], Vec::new());
    let cutting = p.tools[0].cutting.clone();
    p.tools = vec![Tool { id: "t-5".into(), cutting, ..tool }];
    let (own, mut step) = (part_hole(&p), drilling(&p));
    let design = p.design.as_mut().unwrap();
    let like = design.regions.iter().find(|region| region.id == own).unwrap().clone();
    let mut ids = vec![own];
    for (k, (along, changed)) in more.iter().enumerate() {
        let mut region = DesignRegion { id: 900 + k as u32, ..like.clone() };
        region.outer.iter_mut().for_each(|at| at[0] += along);
        let feature = region.feature.as_mut().unwrap();
        feature.key = format!("{}+{k}", feature.key);
        changed(feature);
        ids.push(region.id);
        design.regions.push(region);
    }
    step.region_ids = ids.clone();
    for (k, depth) in depths {
        step.from_model.as_mut().unwrap().depths.insert(ids[*k], FromModel::to_thousandths(*depth));
    }
    (with(&p, vec![turn_to("t", degrees), step]), ids)
}

/// A drill 5 across, as wide as the hole, that reaches all there is here.
fn five() -> Tool {
    Tool { tip_angle: Some(118.0), flute_length: Some(60.0), length: Some(75.0), ..Tool::new("Drill", ToolKind::Drill, 5.0) }
}

fn mill() -> Tool {
    Tool { kind: ToolKind::FlatEnd, tip_angle: None, name: "Mill".into(), ..five() }
}

/// Where the step's file ends its cuts, in the frame it is cut in.
fn ends(p: &Project) -> Vec<[f64; 3]> {
    let built = build(p, "drill", Part::Pocket).unwrap();
    built.interpreted.segments.iter().filter(|s| !s.rapid).map(|s| s.to).collect()
}

fn in_the_file(hole: &HoleOnBar, ends: &[[f64; 3]]) -> bool {
    let at = [hole.spot.from, hole.spot.across.unwrap()[0], -hole.spot.depth];
    ends.iter().any(|end| (0..3).all(|k| (end[k] - at[k]).abs() < 1.1e-3))
}

/// The part's hole is 33 along the bar, from the part's top 15 down in the bar
/// to 6.5 further. Turned over about the bar its place across is
/// counted from the other side.
#[test]
fn a_parts_holes_are_where_the_file_has_them_turned_over_too() {
    let same = |_: &mut Feature| {};
    for degrees in [0.0, 180.0] {
        for tool in [five(), mill()] {
            let (p, ids) = tied_of(degrees, &[(31.0, &same), (52.5, &same)], &[(2, 23.25)], tool);
            let (all, ends) = (holes(&p, "drill"), ends(&p));
            assert_eq!(all.iter().map(|hole| hole.shape).collect::<Vec<_>>(), ids);
            let lowest: Vec<_> = ends.iter().filter(|end| all.iter().any(|hole| (end[0] - hole.spot.from).abs() < 1e-3 && end[2] < -hole.spot.depth - 1.1e-3)).collect();
            assert!(all.iter().all(|hole| hole.refused.is_empty() && in_the_file(hole, &ends)) && lowest.is_empty(), "{degrees}: {all:?} {ends:?}");
            for (hole, x) in all.iter().zip([33.0, 64.0, 85.5]) {
                near(hole.spot.from, x);
                // The box is from 9 across as it first lies, 18 wide; with its
                // top down it stands turned about its own X.
                near(hole.spot.across.unwrap()[0], if degrees == 0.0 { 16.0 } else { 44.0 - 9.0 - 18.0 + 7.0 });
            }
            near(all[2].spot.depth, 23.25);
        }
    }
}

/// Every way one shape of a part is refused, in one drilling, a hole in the
/// open and one beside the jaws among them: each is answered as a drilling of it
/// alone is refused, and none hides another.
#[test]
fn a_refused_shape_hides_no_other() {
    let _open = super::no_walls::no_walls();
    let same = |_: &mut Feature| {};
    let on_the_bottom = |f: &mut Feature| f.floor = 0.0;
    let no_hole = |f: &mut Feature| f.hole = None;
    let narrow = |f: &mut Feature| f.hole.as_mut().unwrap().diameter = 4.0;
    let outline = |f: &mut Feature| (f.kind, f.hole) = (FeatureKind::Outline, None);
    let from_the_surface = |f: &mut Feature| f.top = Some(BAR[2]);
    let past_the_surface = |f: &mut Feature| f.top = Some(BAR[2] + 3.0);
    let more: [(f64, &dyn Fn(&mut Feature)); 9] = [
        // 33 less 20.5: 0 from the jaws' tips, which end at 10.
        (-20.5, &same),
        (-20.0, &on_the_bottom),
        (12.0, &on_the_bottom),
        (20.0, &no_hole),
        (28.0, &narrow),
        (36.0, &outline),
        (44.0, &same),
        (52.0, &past_the_surface),
        (60.0, &from_the_surface),
    ];
    for degrees in [0.0, 180.0] {
        for tool in [five(), mill(), Tool { flute_length: Some(22.0), ..five() }, Tool { kind: ToolKind::BallEnd, tip_angle: None, ..five() }] {
            let what = format!("{degrees} {} {:?}", tool.name, tool.kind);
            let short = tool.flute_length == Some(22.0);
            let drills = tool.kind != ToolKind::BallEnd;
            // The one past what a depth may be, the other deep but no more.
            let (p, ids) = tied_of(degrees, &more, &[(7, 400.0), (9, 25.0)], tool);
            let got = each(&p, "drill");
            assert_eq!(got.iter().map(|(hole, _)| hole.shape).collect::<Vec<_>>(), ids, "{what}");
            let mut said = Vec::new();
            for (k, (hole, at)) in got.iter().enumerate() {
                let mut alone = p.clone();
                alone.steps[1].region_ids = vec![hole.shape];
                assert_eq!(at.refused, lines(&alone, "drill"), "{what}: {k}");
                let along = if k == 0 { 0.0 } else { more[k - 1].0 };
                near(hole.spot.from, 33.0 + along);
                near(hole.spot.across.unwrap()[0], got[0].0.spot.across.unwrap()[0]);
                assert!(!at.uncut_bar);
                said.push(at.refused.join(" "));
            }
            // The step's own lines are those of the shapes it stops at.
            assert!(lines(&p, "drill").iter().all(|line| said.contains(line)), "{what}: {:?} {said:?}", lines(&p, "drill"));
            let begins = |k: usize, with: &str| assert!(said[k].contains(with), "{what} {k}: {said:?}");
            begins(4, "is an area with no round hole, which a drilling");
            begins(6, "is the part's outline, which a drilling");
            begins(7, "The depth typed for shape");
            begins(8, "above the surface of the stock");
            near(got[7].0.spot.depth, 400.0);
            if !drills {
                assert!([0, 1, 2, 3, 5, 9].iter().all(|k| said[*k].starts_with("\"Drill\" is a ball end mill")), "{said:?}");
                continue;
            }
            assert!(said[0].is_empty(), "{what}: {said:?}");
            begins(1, "would hit the chuck's jaws");
            begins(2, "has its flat floor on the stock's bottom");
            begins(3, "has its flat floor on the stock's bottom");
            begins(5, "it would cut into the part round it");
            assert_eq!((said[9].contains("drilled 25 mm deep, but the cutting edges of"), said[9].is_empty()), (short, !short), "{said:?}");
        }
    }
}

/// A shape the build leaves out has no hole, unless there is no other: then it
/// refuses the step, and is where it is.
#[test]
fn a_shape_left_out_has_a_hole_only_where_it_is_all_there_is() {
    let same = |_: &mut Feature| {};
    // 33 and 95: past the bar's end, 120.
    let (mut p, ids) = tied_of(0.0, &[(95.0, &same)], &[], five());
    assert_eq!(holes(&p, "drill").iter().map(|hole| hole.shape).collect::<Vec<_>>(), ids[..1]);
    p.steps[1].region_ids = vec![ids[1]];
    let all = holes(&p, "drill");
    assert_eq!((all.len(), all[0].shape, &all[0].refused), (1, ids[1], &lines(&p, "drill")));
    assert!(all[0].refused[0].ends_with("lies outside the stock, so it is not drilled."), "{all:?}");
    near(all[0].spot.from, 128.0);
}

/// Refused as a whole where it stands: a shape no longer on the part.
#[test]
fn a_step_whose_shapes_are_lost_has_no_places() {
    let same = |_: &mut Feature| {};
    let (mut p, ids) = tied_of(0.0, &[(31.0, &same)], &[], five());
    let region = p.design.as_mut().unwrap().regions.iter_mut().find(|region| region.id == ids[1]).unwrap();
    region.feature.as_mut().unwrap().lost = true;
    let got = drilled_on_bar(&p, "drill", &p.tools[0]).unwrap().unwrap_err();
    assert_eq!(got, lines(&p, "drill"));
    assert!(got.len() == 1 && got[0].contains("not on the part as it now is"), "{got:?}");
}

/// A point on the stock's bottom, and one whose bit's tip stops above where it
/// starts.
#[test]
fn a_point_that_cannot_be_drilled_to_is_said_of_its_own_hole() {
    let same = |_: &mut Feature| {};
    let down = |f: &mut Feature| {
        let hole = f.hole.as_mut().unwrap();
        assert_eq!(hole.end, HoleEnd::Point);
        f.floor -= hole.tip.unwrap();
        hole.tip = Some(0.0);
    };
    let (p, ids) = tied_part(&pointed_part(0.0, 118.0), 0.0, &[(31.0, &down), (50.0, &same)], &[], five());
    let got = each(&p, "drill");
    assert_eq!((got.len(), lines(&p, "drill")), (3, got[1].1.refused.clone()));
    assert!(got[1].1.refused[0].starts_with(&format!("Shape {} ends in a point on the stock's bottom", ids[1])), "{got:?}");
    near(got[1].0.spot.depth, BAR[2]);
    assert!(got[0].1.refused.is_empty() && got[2].1.refused.is_empty(), "{got:?}");
}

/// Two shapes on one centre: of one width one hole, as deep as the deeper, of
/// two widths each its own, both with the drill as wide as the narrower.
#[test]
fn shapes_on_one_centre_are_one_hole_or_two() {
    let wider = |f: &mut Feature| f.hole.as_mut().unwrap().diameter = 8.0;
    let from_the_surface = |f: &mut Feature| f.top = Some(BAR[2]);
    let (p, _) = tied_of(180.0, &[(0.0, &from_the_surface)], &[(1, 25.0)], five());
    let all = holes(&p, "drill");
    assert_eq!((all.len(), all[0].spot), (2, all[1].spot));
    near(all[0].spot.depth, 25.0);
    assert!(in_the_file(&all[0], &ends(&p)));
    // Too deep for the edges, it is said of both, in the one line of both.
    let mut short = p.clone();
    short.tools[0].flute_length = Some(22.0);
    let got = each(&short, "drill");
    assert_eq!((&got[0].1.refused, &got[1].1.refused), (&lines(&short, "drill"), &lines(&short, "drill")));
    assert!(got[0].1.refused[0].starts_with("Shapes "), "{got:?}");

    let (p, _) = tied_of(180.0, &[(0.0, &wider)], &[(1, 25.0)], five());
    let (all, ends) = (holes(&p, "drill"), ends(&p));
    assert_eq!((all.len(), all[0].spot.across), (2, all[1].spot.across));
    near(all[1].spot.depth, 25.0);
    assert!(all[0].spot.depth < 24.0 && all.iter().all(|hole| hole.refused.is_empty() && in_the_file(hole, &ends)), "{all:?} {ends:?}");
}

/// A drawing scaled, mirrored and both: the holes are where its file has them,
/// worked out by hand of the bar's own length and depth as they then are.
#[test]
fn a_scaled_and_a_mirrored_drawings_holes_are_where_the_file_has_them() {
    let base = bar_of(Lies::Flat, Far::Free, Some(HeldOn::Tip), 62.0);
    let like = base.design.as_ref().unwrap().regions.iter().find(|region| region.id == DRAWN).unwrap().clone();
    for (scale, mirror) in [(1.25, false), (1.0, true), (0.8, true)] {
        let mut p = drilled(&base, Lies::Flat, triangle([64.0, 14.0], 12.0), serde_json::json!({ "depth": 5.5 }), bit(62.0));
        let design = p.design.as_mut().unwrap();
        design.models.clear();
        design.regions = vec![DesignRegion { outer: triangle([64.0, 14.0], 12.0), ..like.clone() }, DesignRegion { id: 31, outer: triangle([90.0, 30.0], -9.0), ..like.clone() }];
        // The bar itself is as wide as it was, for the jaws ticked on it.
        (design.scale, design.mirror) = (scale, mirror);
        (design.width, design.height) = (design.width / scale, design.height / scale);
        p.steps[1].region_ids = vec![DRAWN, 31];
        p.validate().unwrap();
        let ends: Vec<_> = build(&p, "cut", Part::Pocket).unwrap().interpreted.segments.iter().filter(|s| !s.rapid).map(|s| s.to).collect();
        let all = holes(&p, "cut");
        assert_eq!(all.len(), 2);
        for (hole, [x, y]) in all.iter().zip([[64.0, 14.0], [90.0, 30.0]]) {
            assert!(hole.refused.is_empty() && in_the_file(hole, &ends), "{scale} {mirror}: {hole:?} {ends:?}");
            near(hole.spot.from, if mirror { super::reach_scene::LONG - scale * x } else { scale * x });
            near(hole.spot.across.unwrap()[0], scale * y);
        }
    }
}

/// A hole of a part typed right through a bar at a slant: its place says the
/// build's line that the cut goes right through the bar.
#[test]
fn a_hole_through_a_slanted_bar_says_so() {
    let part = through_part(30.0);
    let mut p = bar_with(&part, flat_placed(&part.0), BAR, BarShape::Rectangular, &[], &[30.0], Vec::new());
    let cutting = p.tools[0].cutting.clone();
    p.tools = vec![Tool { id: "t-5".into(), cutting, ..five() }];
    // The bar is 44 sin 30 + 30 cos 30 high there, 47.98.
    let mut step = drilling(&p);
    step.from_model.as_mut().unwrap().depths.insert(part_hole(&p), 48.2);
    let p = with(&p, vec![turn_to("t", 30.0), step]);
    let want = lines(&p, "drill");
    let got = each(&p, "drill");
    assert_eq!(got.len(), 1);
    assert!(got[0].0.spot.through && got[0].0.refused.is_empty(), "{got:?}");
    assert_eq!((&got[0].1.refused, got[0].1.uncut_bar), (&want, false));
    assert!(want.len() == 1 && want[0].contains("right through the bar"), "{want:?}");
}
