//! What a step that finishes to the model is refused for, and that until its
//! file is made nothing takes it as cut.

use super::down_to_part::down_to_the_part::{down, down_placed, on_faces, to, two_hollows};
use super::*;
use crate::build::finish::{NOT_MADE_YET, NO_PART, OF_ITS_OWN};
use crate::finish_step::Finish;
use crate::model::fixtures::{cap_down, counterbore, drafted_pocket, hill, plate_with_pocket, pocket_with_fillet};
use crate::model::Triangle;
use crate::parts::Parts;
use crate::project::{CutOverride, FromModel, ToModel};
use crate::timeline::{timeline_given, Cache, Timeline};

/// A step that finishes `shapes` with the ball of [`ball_end`].
fn finishing(id: &str, shapes: Vec<u32>) -> Step {
    let mut step = tied_step(id, shapes, Task::Finish(Finish { tool_id: Some("t-ball".into()), ..Finish::default() }));
    step.from_model = Some(Finish::tie(None));
    step
}

/// `p`, whose one step is a pocket on the part's shapes, with a finishing
/// "f" of the same shapes in place of it, or after it.
fn finished(p: &Project, alone: bool) -> Project {
    let mut p = p.clone();
    let shapes = p.steps[0].region_ids.clone();
    if alone {
        p.steps.clear();
    }
    p.steps.push(finishing("f", shapes));
    p.tools.push(ball_end());
    p.validate().unwrap();
    p
}

fn of(p: &mut Project) -> &mut Step {
    p.steps.iter_mut().find(|s| s.id == "f").unwrap()
}

fn refused(p: &Project, parts: &Parts) -> Vec<String> {
    build_given(p, "f", Part::Pocket, None, None, parts).unwrap_err()
}

/// The part of `down`, placed at `turn` degrees well inside the stock.
fn askew(part: &[Triangle], turn: f64) -> (Project, Parts) {
    let (p, parts) = down_placed(part, placing(turn, [30.0, 12.0]), 12.0, &["t-endmill"], to(0.0));
    (finished(&p, true), parts)
}

/// A step with nothing wrong with it is refused for its file alone, on the
/// outlines of parts that are not square to the stock and on single faces,
/// whichever way it runs, whatever its ridge, and twice the same.
#[test]
fn a_step_that_could_be_cut_is_refused_for_its_file_alone() {
    let mut all: Vec<(String, Project, Parts)> = Vec::new();
    for (name, part) in [("drafted pocket", drafted_pocket()), ("two hollows", two_hollows()), ("upright pocket", plate_with_pocket())] {
        for turn in [0.0, 30.0, 47.3] {
            let (p, parts) = askew(&part, turn);
            all.push((format!("{name} at {turn}"), p, parts));
        }
    }
    let (p, parts, faces, _) = on_faces(&pocket_with_fillet(), 12.0, &["t-endmill"], to(0.0));
    assert!(!faces.is_empty());
    all.push(("faces".into(), finished(&p, true), parts));
    for (what, p, parts) in &all {
        for how in [
            Finish::default(),
            Finish { along: crate::finish_step::Along::Y, ridge: 5.0, everything: true, ..Finish::default() },
        ] {
            let mut p = p.clone();
            of(&mut p).task = Task::Finish(Finish { tool_id: Some("t-ball".into()), ..how });
            assert_eq!(refused(&p, parts), [NOT_MADE_YET], "{what}");
            assert_eq!(refused(&p, parts), refused(&p, parts), "{what}");
            // The page's preview says the same.
            assert_eq!(preview_given(&p, "f", Part::Pocket, parts).err().unwrap(), [NOT_MADE_YET], "{what}");
        }
    }
}

/// How long the ball's cutting edges are is not judged against the stock's
/// thickness: it hangs on the path. This one's are 1 mm long in 12.
#[test]
fn short_cutting_edges_are_not_judged_by_the_stock() {
    let (mut p, parts) = askew(&drafted_pocket(), 30.0);
    p.tools.iter_mut().find(|t| t.id == "t-ball").unwrap().flute_length = Some(1.0);
    assert_eq!(refused(&p, &parts), [NOT_MADE_YET]);
}

/// Every kind but a ball is refused in its own words, and no kind falls to
/// words of another step.
#[test]
fn only_a_ball_end_mill_finishes() {
    let (mut p, parts) = askew(&drafted_pocket(), 30.0);
    for (kind, why) in [
        (ToolKind::FlatEnd, "a flat end mill, which leaves steps on a slope"),
        (ToolKind::VBit, "a V-bit, which leaves grooves on a slope"),
        (ToolKind::CornerRound, "a corner-rounding bit, which shapes only edges"),
        (ToolKind::Drill, "a drill, which cuts only straight down"),
        (ToolKind::ThreadMill, "a thread mill, which cuts only threads"),
    ] {
        p.tools.iter_mut().find(|t| t.id == "t-ball").unwrap().kind = kind;
        assert_eq!(refused(&p, &parts), [format!("\"Ø3 Ball\" is {why}: finishing to the model takes a ball end mill.")]);
    }
    let with = |tool: Option<&str>| {
        let mut p = p.clone();
        of(&mut p).task = Task::Finish(Finish { tool_id: tool.map(String::from), ..Finish::default() });
        refused(&p, &parts)
    };
    assert!(with(None)[0].contains("a ball end mill"), "{:?}", with(None));
    assert_eq!(with(None).len(), 1);
    assert_eq!(with(Some("gone")).len(), 1);
    // A ball with no numbers for the material is refused as any tool is.
    let (mut p, parts) = askew(&drafted_pocket(), 30.0);
    p.tools.iter_mut().find(|t| t.id == "t-ball").unwrap().cutting.clear();
    let said = refused(&p, &parts);
    assert!(said.len() == 1 && said[0].contains("has no cutting settings for"), "{said:?}");
}

/// Shapes that are no part's, that are not the part's outline or a slope of
/// it, and a part not at hand: each in words, and none of them "not made yet".
#[test]
fn only_a_parts_outline_and_slopes_are_finished() {
    let (p, parts) = askew(&counterbore(true), 30.0);
    let outline = p.steps[0].region_ids.clone();
    let on = |shapes: Vec<u32>| {
        let mut p = p.clone();
        of(&mut p).region_ids = shapes;
        refused(&p, &parts)
    };
    assert_eq!(on(vec![]), ["The operation has no shapes. Click shapes in the drawing to add them."]);
    let drawn = p.design.as_ref().unwrap().regions.iter().find(|r| r.feature.is_none()).unwrap().id;
    let said = on(vec![drawn]);
    assert!(said.len() == 1 && said[0].contains("drawn"), "{said:?}");
    let said = on(vec![outline[0], drawn]);
    assert!(said.len() == 1 && said[0].contains("not in one operation"), "{said:?}");
    let other = p.design.as_ref().unwrap().regions.iter().find(|r| {
        r.feature.as_ref().is_some_and(|f| !matches!(f.kind, FeatureKind::Outline | FeatureKind::Surface))
    });
    let other = other.unwrap().id;
    let said = on(vec![other]);
    assert_eq!(
        said,
        [format!("Shape {other} is neither a part's outline nor a sloped or curved face of a part: finishing to the model goes over those alone.")]
    );
    assert_eq!(on(vec![outline[0], other]), said);
    // The part not at hand, or another by now.
    assert_eq!(refused(&p, &Parts::none()), ["The file of \"part.step\" is not read here: bring it, and generate again."]);
    let mut moved_since = p.clone();
    moved_since.design.as_mut().unwrap().models[0].size = [41.0, 40.0, 10.0];
    assert!(refused(&moved_since, &parts)[0].contains("does not match its place in the project"));
    // A step no file could hold: tied to nothing.
    let mut untied = p.clone();
    of(&mut untied).from_model = None;
    assert_eq!(refused(&untied, &parts), [NO_PART]);
}

/// A depth, a start or material to leave said in its tie is refused, not
/// passed over; so is a stepover typed for its tool.
#[test]
fn numbers_it_would_not_keep_to_are_refused() {
    let (p, parts) = askew(&drafted_pocket(), 30.0);
    for own in [
        ToModel { allowance: 0.2, ..ToModel::default() },
        ToModel { start: 1.0, ..ToModel::default() },
        ToModel { deepest: Some(3.0), ..ToModel::default() },
    ] {
        let mut p = p.clone();
        of(&mut p).from_model = Some(FromModel { to_model: Some(own.clone()), ..FromModel::default() });
        assert_eq!(refused(&p, &parts), [OF_ITS_OWN], "{own:?}");
    }
    let mut q = p.clone();
    of(&mut q).cut_overrides.insert("t-ball".into(), CutOverride { stepover: Some(0.3), ..Default::default() });
    let said = refused(&q, &parts);
    assert!(said.len() == 1 && said[0].starts_with("A stepover is typed for \"Ø3 Ball\""), "{said:?}");
    // Its feed may be the step's own.
    let mut q = p.clone();
    of(&mut q).cut_overrides.insert("t-ball".into(), CutOverride { feed: Some(500.0), ..Default::default() });
    assert_eq!(refused(&q, &parts), [NOT_MADE_YET]);
}

/// Turned over by hand and back, the part lies as it did: the step is not
/// refused for being after a turn.
#[test]
fn after_a_turn_by_hand_it_is_refused_for_its_file_alone() {
    let (mut p, parts) = askew(&drafted_pocket(), 30.0);
    let over = |id: &str| crate::turn::tests::turn(id, crate::turn::Axis::X);
    p.steps.insert(0, over("t"));
    p.steps.insert(1, over("back"));
    p.validate().unwrap();
    assert_eq!(refused(&p, &parts), [NOT_MADE_YET]);
}

fn ran(p: &Project, parts: &Parts) -> Timeline {
    let grid = crate::against::Grid::of(p).unwrap();
    let mut maps = crate::against::Maps::default();
    let placed = &p.design.as_ref().unwrap().models[0];
    // The part as `down` placed it, from its own triangles.
    maps.keep(crate::against::ModelMap::new(&drafted_pocket(), placed, grid, p.base.thickness).unwrap()).unwrap();
    timeline_given(p, &mut Cache::default(), Some(&maps), parts).unwrap()
}

/// In a list, a finishing between a pocket down to the part and one that
/// clears only what is left: it is refused, the stock after it is the stock
/// before it, and the steps after it, the check of the part at the end and
/// what is said to be done first are as in the list without it. The file it
/// belongs to is said to lack it. If this fails, material no file takes away
/// is counted as gone.
#[test]
fn in_a_list_nothing_takes_a_refused_finishing_as_cut() {
    use super::down_to_part::down_to_the_part::then_narrow;
    let (p, parts) = down(&drafted_pocket(), 12.0, &["t-six"], to(0.0));
    let without = then_narrow(&p, true, Pattern::Offset);
    let mut with = without.clone();
    with.tools.push(ball_end());
    with.steps.insert(1, finishing("f", without.steps[0].region_ids.clone()));
    with.validate().unwrap();
    let (a, b) = (ran(&without, &parts), ran(&with, &parts));
    assert_eq!(b.steps[1].errors, [NOT_MADE_YET]);
    assert_eq!(b.steps[1].part.as_deref().map(|part| part.is_err()), Some(true));
    assert_eq!(b.snapshots[2].heights, b.snapshots[1].heights);
    assert_eq!(b.snapshots.last().unwrap().heights, a.snapshots.last().unwrap().heights);
    assert!(a.steps[1].errors.is_empty() && b.steps[2].errors.is_empty());
    let file = |t: &Timeline, at: usize| t.steps[at].part.as_ref().unwrap().as_ref().clone().unwrap();
    assert_eq!(file(&a, 1).gcode, file(&b, 2).gcode);
    assert_eq!(file(&a, 1).before, file(&b, 2).before);
    assert_eq!(a.models[0].tied, b.models[0].tied);
    assert_eq!(a.models[0].end, b.models[0].end);
    assert!(a.files.iter().all(|f| f.complete));
    let its = b.files.iter().find(|f| f.step_ids.contains(&"f".to_string())).unwrap();
    assert!(!its.complete);
    // Twice, the same.
    let again = ran(&with, &parts);
    assert_eq!(file(&again, 2).gcode, file(&b, 2).gcode);
    // Built for itself it is built on the list's stock, and refused there.
    let listed = crate::timeline::listed_part_given(&with, "f", &mut Cache::default(), &parts);
    assert_eq!(listed.unwrap().unwrap_err(), [NOT_MADE_YET]);
}

/// A finishing holds no floor for the steps after it: a level picked without
/// the one above it is cut from the stock's surface where no step before
/// clears down to where it begins, and a finishing is no such step. A pocket
/// down to the part is, and shows that the test would see it. If this fails,
/// a tool goes down through material a finishing never took.
#[test]
fn a_finishing_clears_no_floor_for_the_steps_after_it() {
    // The part's top lies 2 mm below the stock's.
    let (p, _) = down(&counterbore(false), 12.0, &["t-endmill"], to(0.0));
    let outline = p.steps[0].region_ids[0];
    let regions = &p.design.as_ref().unwrap().regions;
    let areas = &regions.iter().find(|r| r.id == outline).unwrap().feature.as_ref().unwrap().areas;
    let level = areas.iter().find(|a| (a.floor - 7.0).abs() < 1e-6 && a.top.is_some_and(|top| (top - 10.0).abs() < 1e-6)).unwrap();
    let start = |before: Vec<Step>| {
        let mut p = p.clone();
        p.tools.push(ball_end());
        p.steps = before;
        let mut q = tied_pocket("q", vec![outline], &["t-endmill"]);
        q.from_model.as_mut().unwrap().levels.insert(outline, vec![level.key.clone()]);
        p.steps.push(q);
        p.validate().unwrap();
        let cuts = crate::heights::shape_cuts(&p, p.steps.last().unwrap()).unwrap();
        assert_eq!(cuts[0].levels.len(), 1);
        cuts[0].levels[0].start
    };
    assert_eq!(start(vec![]), 0.0);
    assert_eq!(start(vec![finishing("f", vec![outline])]), 0.0);
    let mut pocket = tied_pocket("p", vec![outline], &["t-endmill"]);
    pocket.from_model.as_mut().unwrap().to_model = Some(ToModel::default());
    assert_eq!(start(vec![pocket]), 2.0);
}

/// What the ridge is, is what the ball says of its stepover, there and back:
/// the page reads both from here.
#[test]
fn the_ridge_and_the_stepover_of_a_ball_are_one_number() {
    let ball = ball_end();
    let ridge = Finish::default().ridge;
    let stepover = ball.stepover_for_scallop(ridge).unwrap();
    assert!((stepover - 2.0 * (1.5f64.powi(2) - (1.5 - ridge).powi(2)).sqrt()).abs() < 1e-9, "{stepover}");
    assert!((ball.scallop_height(stepover).unwrap() - ridge).abs() < 1e-12);
}

/// A part all of slopes, with no flat floor to take a depth from.
#[test]
fn a_curved_part_is_finished_by_its_outline() {
    let mut solid = hill(24.0, 8);
    solid.extend(cap_down(&crate::geom::fixtures::rect(0.0, 0.0, 24.0, 24.0), 0.0));
    let (p, parts) = askew(&solid, 21.0);
    assert_eq!(refused(&p, &parts), [NOT_MADE_YET]);
}
