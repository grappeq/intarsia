//! The plan's test of slice 5 through a whole list (`docs/design/setups-plan.md`,
//! "Slice 5, as designed"): a plate stood on an edge, a hole drilled into the
//! edge from a part's shape of it, and the plate laid down again.
//!
//! The part: the block of `turn::tests::edges`, 30.5 by 20.25 by 12, with a
//! blind hole 5 across and 7.3 deep in its front face, 11.2 from its left
//! and 6.1 up; placed with its front face on the material's front edge, at
//! x 12.3, lifted 1.5. So the hole's axis runs along Y at x 23.5, 7.6 above
//! the face first underneath, from the front edge 7.3 in. Stood on the front
//! edge (about X by 270) the material is as thick as it was deep, and the
//! hole lies on the edge's page at 23.5, 7.6, its floor 7.3 below the edge
//! up. Worked out by hand from that place.
//!
//! Each case at a size of whole cells (60 by 44 by 16, cells of 0.05) and at
//! one that is not (60.04 by 44.03 by 16.02), a test a case.

use std::rc::Rc;

use super::super::tied_drill_chamfer::{tied_drilling, with_holes_and_edges};
use super::super::tied_pocket_contour::tied_pocket;
use crate::against::{Grid, Maps, ModelMap};
use crate::between::end::{NOT_CHECKED_ON_EDGE, NOT_SAID_AFTER_EDGE, NOT_SAID_ON_EDGE};
use crate::between::Unsaid;
use crate::parts::Parts;
use crate::project::{DesignRegion, FeatureKind, Layer, PlacedModel, Project, Step, Task, Up};
use crate::sim::ProblemKind;
use crate::timeline::tests::stock_after;
use crate::timeline::{timeline_given, Cache, Timeline};
use crate::turn::shapes::{face_of, features_of_face};
use crate::turn::tests::edges::{block, block_with_faces, HOLE};
use crate::turn::{Axis, Face, Turn};

/// A size of whole cells of 0.05, and one that is not.
pub(super) const WHOLE: [f64; 3] = [60.0, 44.0, 16.0];
pub(super) const OFF: [f64; 3] = [60.04, 44.03, 16.02];

/// Where the block lies: its left at 12.3, its front face on the front edge,
/// lifted 1.5.
pub(super) const AT: [f64; 2] = [12.3, 0.0];
pub(super) const LIFT: f64 = 1.5;

/// The hole's axis: across, and up from the face first underneath.
pub(super) const ACROSS: f64 = 12.3 + 11.2;
pub(super) const UP: f64 = 1.5 + 6.1;

/// The drawn rectangle over the hole's run: 6 either side of it, from the
/// front edge 12 in.
pub(super) const OVER: [f64; 4] = [ACROSS - 6.0, 0.0, ACROSS + 6.0, 12.0];

pub(super) fn placing(at: [f64; 2], lift: f64) -> PlacedModel {
    let placing = PlacedModel {
        id: 1,
        fingerprint: "5".repeat(64),
        name: "block.step".into(),
        body: None,
        up: Up::PlusZ,
        turn: 0.0,
        at,
        lift,
        size: [1.0; 3],
    };
    crate::parts::sized(&block(), &placing)
}

pub(super) fn turn(id: &str, about: Axis, angle: u16) -> Step {
    let template = crate::build::tests::project().steps[0].clone();
    Step { id: id.into(), name: id.into(), region_ids: Vec::new(), from_model: None, task: Task::Turn(Turn::by(about, angle)), ..template }
}

fn drawn_pocket(id: &str, depth: f64) -> Step {
    crate::turn::tests::pocket(id, 0, depth)
}

/// The material `size` large with the block placed as `placed` says, a
/// drawn rectangle, shape 0, and the block's shapes of the faces `faces`
/// (ids from 100), the tools of the tied steps' tests and a drill 5 mm
/// across; the steps `steps`.
pub(super) fn plate(size: [f64; 3], placed: &PlacedModel, faces: &[Face], rect: [f64; 4], steps: Vec<Step>) -> Project {
    let mut p = with_holes_and_edges(Vec::new());
    p.base.thickness = size[2];
    p.machine.travel = [200.0, 200.0];
    let drill = p.tools.iter().find(|t| t.id == "t-drill").unwrap().clone();
    p.tools.push(crate::tools::Tool { id: "t-drill5".into(), diameter: 5.0, name: "Ø5 Drill".into(), ..drill });
    let design = p.design.as_mut().unwrap();
    (design.width, design.height, design.scale, design.mirror) = (size[0], size[1], 1.0, false);
    design.layers = vec![
        Layer { id: 0, name: "Drawing".into(), hidden: false, locked: false, color: None, model: None },
        Layer { id: 1, name: "block".into(), hidden: false, locked: true, color: None, model: Some(1) },
    ];
    design.models = vec![placed.clone()];
    let [x0, y0, x1, y1] = rect;
    design.regions = vec![DesignRegion { id: 0, color: None, layer: 0, outer: vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]], holes: Vec::new(), open: false, feature: None }];
    for face in faces {
        let (part, found) = block_with_faces();
        for f in features_of_face(&part, Some(&found), placed, size, *face).unwrap_or_else(|e| panic!("{face:?}: {e}")).shapes {
            let id = 100 + design.regions.len() as u32 - 1;
            design.regions.push(DesignRegion { id, color: None, layer: 1, outer: f.region.outer, holes: f.region.holes, open: false, feature: Some(f.feature) });
        }
    }
    p.steps = steps;
    p.validate().unwrap();
    p
}

/// The id of the hole seen from the front edge.
pub(super) fn the_hole(p: &Project) -> u32 {
    let regions = &p.design.as_ref().unwrap().regions;
    regions.iter().find(|r| r.feature.as_ref().is_some_and(|f| f.hole.is_some() && face_of(&f.key) == Face::Front)).expect("the hole from the front edge").id
}

/// The id of the block's outline seen from the face first up.
fn the_outline(p: &Project) -> u32 {
    let regions = &p.design.as_ref().unwrap().regions;
    regions.iter().find(|r| r.feature.as_ref().is_some_and(|f| f.kind == FeatureKind::Outline && face_of(&f.key) == Face::Top)).expect("the outline from above").id
}

/// A drilling tied to the hole from the front edge.
pub(super) fn drilling(p: &Project, depth: Option<f64>) -> Step {
    let mut step = tied_drilling("drill", vec![the_hole(p)], "t-drill5");
    if let Some(depth) = depth {
        step.from_model.as_mut().unwrap().depths.insert(the_hole(p), depth);
    }
    step
}

/// The list taken through with the block at hand, checked against it where
/// `checked`, and the cache that keeps its stocks.
pub(super) fn taken(p: &Project, placed: &PlacedModel, checked: bool) -> (Timeline, Cache) {
    let parts = Parts::none().with(1, Rc::new(crate::parts::placed(&block(), placed)));
    let mut maps = Maps::default();
    if checked {
        maps.keep(ModelMap::new(&block(), placed, Grid::of(p).unwrap(), p.base.thickness).unwrap()).unwrap();
    }
    let mut cache = Cache::default();
    let t = timeline_given(p, &mut cache, Some(&maps), &parts).unwrap_or_else(|e| panic!("{e:?}"));
    (t, cache)
}

/// The list taken through checked against the block, with its maps for the
/// lies with an edge up the list cuts on given beside its own, as the page
/// gives them (`between::edge_maps::give`).
pub(super) fn taken_on_edges(p: &Project, placed: &PlacedModel) -> Timeline {
    let parts = Parts::none().with(1, Rc::new(crate::parts::placed(&block(), placed)));
    let mut maps = Maps::default();
    maps.keep(ModelMap::new(&block(), placed, Grid::of(p).unwrap(), p.base.thickness).unwrap()).unwrap();
    crate::between::edge_maps::give(&mut maps, p, &block(), placed);
    timeline_given(p, &mut Cache::default(), Some(&maps), &parts).unwrap_or_else(|e| panic!("{e:?}"))
}

/// The cell of a grid `nx` wide, starting at `start`, of `cell` mm, that
/// holds `x, y`.
fn cell_of(start: [f64; 2], cell: f64, nx: usize, [x, y]: [f64; 2]) -> usize {
    let i = ((x - start[0]) / cell).floor() as usize;
    let j = ((y - start[1]) / cell).floor() as usize;
    j * nx + i
}

/// The height handed out at `x, y` of the stock at point `at`, as it lies.
fn height(t: &Timeline, at: usize, point: [f64; 2]) -> f32 {
    let shot = &t.snapshots[at];
    shot.heights[cell_of(shot.start, t.cell, shot.nx, point)]
}

/// The height at `x, y` of the view of `face` handed out at point `at`, as
/// the material lies with that face up.
fn seen_from(t: &Timeline, at: usize, face: Face, point: [f64; 2]) -> f32 {
    let side = t.snapshots[at].sides.as_ref().and_then(|sides| sides.iter().find(|s| s.face == face).cloned()).unwrap_or_else(|| panic!("no view of {face:?} at {at}"));
    side.heights[cell_of(side.start, t.cell, side.nx, point)]
}

/// Every problem said of the list, of its steps and its files.
fn problems(t: &Timeline) -> Vec<(ProblemKind, String)> {
    let steps = t.steps.iter().flat_map(|s| &s.problems);
    let files = t.files.iter().flat_map(|f| &f.problems);
    steps.chain(files).map(|p| (p.kind, p.message.clone())).collect()
}

/// The moves of a step that cut: from, to.
pub(super) fn cuts(t: &Timeline, id: &str) -> Vec<([f64; 3], [f64; 3])> {
    let step = t.steps.iter().find(|s| s.step_id == id).unwrap();
    step.segments.iter().filter(|s| !s.rapid).map(|s| (s.from, s.to)).collect()
}

/// The material above the hole: the whole thickness, or cut down by a
/// drawn pocket 7 deep over the hole's run before the plate is stood up, so
/// that 16 less 7 is left above the face first underneath, below the top
/// of the hole at 7.6 + 2.5: the hole is wider than what is left to the
/// face.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Above {
    Whole,
    Pocketed,
}

const POCKETED: f64 = 7.0;

/// Stood on the front edge, the hole drilled from the block's shape of it,
/// laid down again: the drilling's file drills at the place and to the
/// depth worked out by hand, and the same twice; the stock seen from the
/// edge holds the hole, and still holds it in the edge's view once laid
/// down; seen from above, the stock shows the hole where it breaks out of
/// the face up and is unchanged everywhere else.
fn a_hole_into_the_front_edge(size: [f64; 3], above: Above) {
    let why = format!("{size:?} {above:?}");
    let placed = placing(AT, LIFT);
    let mut p = plate(size, &placed, &[Face::Front], OVER, Vec::new());
    let mut steps = vec![turn("up", Axis::X, 270), drilling(&p, None), turn("down", Axis::X, 90)];
    if above == Above::Pocketed {
        steps.insert(0, drawn_pocket("over", POCKETED));
    }
    let k = usize::from(above == Above::Pocketed);
    p.steps = steps;
    let (t, _) = taken(&p, &placed, false);
    for went in &t.steps {
        assert!(went.errors.is_empty(), "{why}: {}: {:?}", went.step_id, went.errors);
    }
    assert!(problems(&t).iter().all(|(kind, _)| *kind != ProblemKind::Bottom), "{why}: {:?}", problems(&t));
    // The drilling: straight down at 23.5, 7.6 on the edge's page, its
    // point to the floor 7.3 below the edge up.
    let cutting = cuts(&t, "drill");
    assert!(!cutting.is_empty(), "{why}");
    for (from, to) in &cutting {
        for q in [from, to] {
            assert!((q[0] - ACROSS).abs() < 1e-3 && (q[1] - UP).abs() < 1e-3, "{why}: {q:?}");
        }
    }
    let deepest = cutting.iter().map(|(_, to)| to[2]).fold(f64::INFINITY, f64::min);
    assert!((deepest + HOLE[3]).abs() < 1e-3, "{why}: {deepest}");
    let file = t.files.iter().find(|f| f.step_ids.iter().any(|id| id == "drill")).unwrap();
    let gcode = &file.built.as_ref().unwrap().gcode;
    assert!(gcode.contains("(Up: the front edge. At the front: the face first underneath.)\n(From side 1, turn it by hand:)\n(1. Tip it away: the front edge comes up.)\n"), "{why}: {gcode}");
    let name = &file.built.as_ref().unwrap().file_name;
    assert!(name.contains("side-2") && !name.contains("edge") && !name.contains("front"), "{why}: {name}");
    let (again, _) = taken(&p, &placed, false);
    let file_again = again.files.iter().find(|f| f.step_ids.iter().any(|id| id == "drill")).unwrap();
    assert_eq!(&file_again.built.as_ref().unwrap().gcode, gcode, "{why}: the same file twice");
    // Stood on the edge: as thick as the material was deep; the hole in the
    // stock up, the face beside it uncut.
    let (stood, laid) = (k + 2, k + 3);
    assert_eq!(t.snapshots[stood].thickness, size[1], "{why}");
    let floor = height(&t, stood, [ACROSS, UP]);
    assert!(floor < -7.0 && floor > -HOLE[3] as f32 - 1e-3, "{why}: {floor}");
    assert_eq!(height(&t, stood, [ACROSS + 10.0, 2.0]), 0.0, "{why}");
    // Laid down again: the edge's view still holds the hole.
    assert_eq!(t.snapshots[laid].thickness, size[2], "{why}");
    let kept = seen_from(&t, laid, Face::Front, [ACROSS, UP]);
    assert!(kept < -7.0 && kept > -HOLE[3] as f32 - 1e-3, "{why}: {kept}");
    // Seen from above, against the stock before the plate was stood up.
    let (before, after) = (&t.snapshots[k], &t.snapshots[laid]);
    assert_eq!((after.nx, after.ny, after.start), (before.nx, before.ny, before.start), "{why}");
    match above {
        // Inside the thickness: not seen from above, not a cell changed.
        Above::Whole => {
            let bits = |z: &[f32]| z.iter().map(|v| v.to_bits()).collect::<Vec<_>>();
            assert_eq!(bits(&after.heights), bits(&before.heights), "{why}");
        }
        // Wider than what is left to the face: the hole shows in the pocket's
        // floor, down to its bottom, 7.6 - 2.5 above the face first
        // underneath, up to a cell more material; nowhere else does a cell
        // change.
        Above::Pocketed => {
            let t_ = size[2];
            let bottom = (-(t_ - (UP - HOLE[2]))) as f32;
            let cell = Grid::of(&p).unwrap().cell as f32;
            let at = height(&t, laid, [ACROSS, 2.0]);
            assert!(at >= bottom - 1e-3 && at <= bottom + cell + 1e-3, "{why}: {at} against {bottom}");
            assert!((height(&t, k, [ACROSS, 2.0]) + POCKETED as f32).abs() < 1e-3, "{why}: the pocket's floor before");
            // Past the hole's floor, the pocket's floor as it was.
            assert_eq!(height(&t, laid, [ACROSS, 10.0]), height(&t, k, [ACROSS, 10.0]), "{why}");
            let margin = t.cell + 1e-9;
            for j in 0..after.ny {
                for i in 0..after.nx {
                    let at = j * after.nx + i;
                    if after.heights[at].to_bits() == before.heights[at].to_bits() {
                        continue;
                    }
                    let (x, y) = (after.start[0] + (i as f64 + 0.5) * t.cell, after.start[1] + (j as f64 + 0.5) * t.cell);
                    let inside = (x - ACROSS).abs() <= HOLE[2] + margin && y <= HOLE[3] + margin;
                    assert!(inside, "{why}: the cell at {x}, {y} changed, {} to {}", before.heights[at], after.heights[at]);
                    assert!(after.heights[at] < before.heights[at], "{why}: at {x}, {y}");
                }
            }
        }
    }
}

#[test]
fn a_hole_into_the_front_edge_inside_the_thickness_whole_cells() {
    a_hole_into_the_front_edge(WHOLE, Above::Whole);
}

#[test]
fn a_hole_into_the_front_edge_inside_the_thickness_off_whole_cells() {
    a_hole_into_the_front_edge(OFF, Above::Whole);
}

#[test]
fn a_hole_into_the_front_edge_breaking_out_of_the_face_whole_cells() {
    a_hole_into_the_front_edge(WHOLE, Above::Pocketed);
}

#[test]
fn a_hole_into_the_front_edge_breaking_out_of_the_face_off_whole_cells() {
    a_hole_into_the_front_edge(OFF, Above::Pocketed);
}

/// What an edge refuses or leaves unsaid, through the same list: a step on
/// drawn shapes with the edge up is refused in the plan's words and cuts
/// nothing; the part is not checked with the edge up, said in words; ending
/// laid down after the drilling, what is left between the sides is not
/// said, in words; ending stood on the edge, the same, for that.
fn what_an_edge_leaves_unsaid(size: [f64; 3]) {
    let why = format!("{size:?}");
    let placed = placing(AT, LIFT);
    let mut p = plate(size, &placed, &[Face::Front], OVER, Vec::new());
    p.steps = vec![turn("up", Axis::X, 270), drawn_pocket("drawn", 1.0), turn("down", Axis::X, 90)];
    let (t, _) = taken(&p, &placed, false);
    assert_eq!(
        t.steps[1].errors,
        ["An edge has no page to draw on yet: drawn shapes are not cut with the front edge up. Choose the part's shapes seen from the front edge, which can be cut, or move the step."],
        "{why}"
    );
    assert_eq!(t.snapshots[2], t.snapshots[1], "{why}");
    // Checked against the part, laid down again after the drilling.
    p.steps = vec![turn("up", Axis::X, 270), drilling(&p, None), turn("down", Axis::X, 90)];
    let (t, _) = taken(&p, &placed, true);
    let check = &t.models[0];
    assert!(check.unchecked.is_none(), "{why}: {:?}", check.unchecked);
    assert_eq!(check.turned.not_said, [format!("{NOT_CHECKED_ON_EDGE}: side 2."), NOT_SAID_AFTER_EDGE.to_string()], "{why}");
    assert!(check.turned.left_between.is_none() && check.turned.still_joined.is_none(), "{why}");
    assert!(t.steps[1].against.is_empty(), "{why}: the drilling on the edge is not checked");
    // The same as facts beside the lines: not checked on side 2, whose
    // check finds nothing because nothing was looked for; what is left
    // between not said, as the material was cut on an edge. None of it a
    // problem of a file.
    assert_eq!(check.turned.not_checked_on, [2], "{why}");
    assert_eq!(check.turned.between_unsaid, Some(Unsaid::CutOnEdge), "{why}");
    let checked: Vec<(usize, bool)> = check.turned.sides.iter().map(|s| (s.side, s.not_checked)).collect();
    assert_eq!(checked, [(1, false), (2, true), (3, false)], "{why}");
    assert!(check.turned.sides[1].tied.is_none() && check.turned.sides[1].end.is_none(), "{why}");
    let json = serde_json::to_value(check).unwrap();
    assert_eq!(json["notCheckedOn"], serde_json::json!([2]), "{why}");
    assert_eq!(json["betweenUnsaid"], "cutOnEdge", "{why}");
    assert_eq!((json["sides"][1]["notChecked"].as_bool(), json["sides"][0].get("notChecked")), (Some(true), None), "{why}");
    assert!(t.files.iter().all(|f| f.problems.is_empty()), "{why}");
    // Ending stood on the edge.
    p.steps.pop();
    let (t, _) = taken(&p, &placed, true);
    assert_eq!(t.models[0].turned.not_said, [format!("{NOT_CHECKED_ON_EDGE}: side 2."), NOT_SAID_ON_EDGE.to_string()], "{why}");
    assert_eq!((t.models[0].turned.not_checked_on.clone(), t.models[0].turned.between_unsaid), (vec![2], Some(Unsaid::EndsOnEdge)), "{why}");
    // Laid down with nothing cut on the edge: every fact is said, and none
    // of the new ones is given: the side on the edge took nothing, and is
    // not named.
    p.steps = vec![turn("up", Axis::X, 270), turn("down", Axis::X, 90)];
    let (t, _) = taken(&p, &placed, true);
    let turned = &t.models[0].turned;
    assert_eq!((turned.not_checked_on.clone(), turned.between_unsaid), (vec![], None), "{why}");
    assert!(turned.not_said.is_empty() && turned.sides.iter().all(|s| !s.not_checked), "{why}: {:?}", turned.not_said);
    let json = serde_json::to_value(&t.models[0]).unwrap();
    assert!(json.get("betweenUnsaid").is_none() && json.get("notCheckedOn").is_none(), "{why}");
}

#[test]
fn what_an_edge_leaves_unsaid_whole_cells() {
    what_an_edge_leaves_unsaid(WHOLE);
}

#[test]
fn what_an_edge_leaves_unsaid_off_whole_cells() {
    what_an_edge_leaves_unsaid(OFF);
}

/// How the list ends after the drilling on the front edge: laid down again,
/// or laid down and turned over.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Ends {
    Laid,
    Over,
}

/// Whether the part's map for the front edge up is given beside its own.
#[derive(Debug, Clone, Copy, PartialEq)]
enum EdgeMap {
    Given,
    NotAtHand,
}

/// Stood on the front edge, the hole drilled `past` mm deeper than its floor,
/// into the part, inside the thickness where neither face sees it; then laid
/// down, and turned over where `ends` says.
///
/// With the part's map for the front edge given, the drilling is checked
/// from the edge it was cut on: 3 mm past the floor is said as a cut into the
/// part, on the drilling, at its place on the front edge's page, and at the
/// end on side 2 and the part; 0.03 mm, less than the smallest difference
/// said (0.05), is not. Either way side 2 is checked, and is not named as
/// not checked; what is left between the sides stays unsaid.
///
/// With that map not at hand, as before slice 5b: the part's check names
/// side 2 as not checked, as a fact and in a line saying what was cut there
/// is not checked against the part, and side 2's check is marked as never
/// made: nothing says the part was checked whole.
fn a_cut_into_the_part_from_an_edge(past: f64, ends: Ends, map: EdgeMap) {
    let why = format!("{past} {ends:?} {map:?}");
    let placed = placing(AT, LIFT);
    let mut p = plate(WHOLE, &placed, &[Face::Front], OVER, Vec::new());
    p.steps = vec![turn("up", Axis::X, 270), drilling(&p, Some(HOLE[3] + past)), turn("down", Axis::X, 90)];
    if ends == Ends::Over {
        p.steps.push(turn("over", Axis::Y, 180));
    }
    let t = match map {
        EdgeMap::Given => taken_on_edges(&p, &placed),
        EdgeMap::NotAtHand => taken(&p, &placed, true).0,
    };
    for went in &t.steps {
        assert!(went.errors.is_empty(), "{why}: {}: {:?}", went.step_id, went.errors);
    }
    // The drilling goes into the part: past the hole's floor by `past`.
    let deepest = cuts(&t, "drill").iter().map(|(_, to)| to[2]).fold(f64::INFINITY, f64::min);
    assert!((deepest + HOLE[3] + past).abs() < 1e-3, "{why}: {deepest}");
    let check = &t.models[0];
    let turned = &check.turned;
    assert_eq!(turned.between_unsaid, Some(Unsaid::CutOnEdge), "{why}");
    let side_2 = turned.sides.iter().find(|s| s.side == 2).unwrap_or_else(|| panic!("{why}: no side 2"));
    let json = serde_json::to_value(check).unwrap();
    if map == EdgeMap::NotAtHand {
        assert_eq!(turned.not_checked_on, [2], "{why}");
        assert_eq!(turned.not_said.first().map(String::as_str), Some(format!("{NOT_CHECKED_ON_EDGE}: side 2.").as_str()), "{why}: {:?}", turned.not_said);
        assert!(NOT_CHECKED_ON_EDGE.contains("cut") && NOT_CHECKED_ON_EDGE.contains("not checked against the part"), "{NOT_CHECKED_ON_EDGE}");
        assert!(side_2.not_checked && side_2.tied.is_none() && side_2.end.is_none(), "{why}: {side_2:?}");
        assert_eq!(json["notCheckedOn"], serde_json::json!([2]), "{why}");
        assert!(t.steps[1].against.is_empty(), "{why}: the drilling on the edge is not checked");
        return;
    }
    // Checked on side 2: named as not checked nowhere.
    assert!(turned.not_checked_on.is_empty() && !side_2.not_checked, "{why}: {side_2:?}");
    assert_eq!(turned.not_said, [NOT_SAID_AFTER_EDGE.to_string()], "{why}");
    assert!(json.get("notCheckedOn").is_none() && json["sides"][1].get("notChecked").is_none(), "{why}");
    let drilled = &t.steps[1];
    assert_eq!(drilled.against.len(), 1, "{why}: the drilling on the edge is checked");
    let said = drilled.against[0].cut_into;
    let end = side_2.end.unwrap_or_else(|| panic!("{why}: side 2 says nothing of the end"));
    if past < 0.05 {
        assert!(said.is_none() && side_2.tied.is_none() && check.tied.is_none() && end.cut_into.is_none(), "{why}: {said:?} {side_2:?}");
        assert!(drilled.warnings.iter().all(|w| !w.contains("into")), "{why}: {:?}", drilled.warnings);
        return;
    }
    // Said on the drilling: as deep as it went past the floor, within a
    // cell; on the front edge's page, at the hole.
    let cut = said.unwrap_or_else(|| panic!("{why}: the cut into the part is not said"));
    assert!(cut.most > past - 0.1 && cut.most < past + 0.01, "{why}: {cut:?}");
    assert!((cut.at[0] - ACROSS).abs() < HOLE[2] && (cut.at[1] - UP).abs() < HOLE[2], "{why}: {cut:?}");
    assert!(drilled.warnings.iter().any(|w| w.contains("block.step")), "{why}: {:?}", drilled.warnings);
    // At the end: on side 2, the part, and what the stock holds over it seen
    // from the front edge.
    let tied = side_2.tied.clone().unwrap_or_else(|| panic!("{why}: side 2 names no cut"));
    assert_eq!((tied.step_id.as_str(), tied.found), ("drill", cut), "{why}");
    assert_eq!(check.tied.as_ref().map(|w| w.step_id.as_str()), Some("drill"), "{why}");
    let held = end.cut_into.unwrap_or_else(|| panic!("{why}: the end does not hold the cut"));
    assert!((held.most - cut.most).abs() < 0.06, "{why}: {held:?} against {cut:?}");
    assert!((held.at[0] - ACROSS).abs() < HOLE[2] && (held.at[1] - UP).abs() < HOLE[2], "{why}: {held:?}");
}

#[test]
fn a_cut_less_than_a_cell_into_the_part_from_an_edge_is_not_said_laid_down() {
    a_cut_into_the_part_from_an_edge(0.03, Ends::Laid, EdgeMap::Given);
}

#[test]
fn a_cut_less_than_a_cell_into_the_part_from_an_edge_is_not_said_turned_over() {
    a_cut_into_the_part_from_an_edge(0.03, Ends::Over, EdgeMap::Given);
}

#[test]
fn a_cut_mm_into_the_part_from_an_edge_is_said_laid_down() {
    a_cut_into_the_part_from_an_edge(3.0, Ends::Laid, EdgeMap::Given);
}

#[test]
fn a_cut_mm_into_the_part_from_an_edge_is_said_turned_over() {
    a_cut_into_the_part_from_an_edge(3.0, Ends::Over, EdgeMap::Given);
}

#[test]
fn a_cut_less_than_a_cell_into_the_part_from_an_edge_without_its_map_stays_unchecked_laid_down() {
    a_cut_into_the_part_from_an_edge(0.03, Ends::Laid, EdgeMap::NotAtHand);
}

#[test]
fn a_cut_less_than_a_cell_into_the_part_from_an_edge_without_its_map_stays_unchecked_turned_over() {
    a_cut_into_the_part_from_an_edge(0.03, Ends::Over, EdgeMap::NotAtHand);
}

#[test]
fn a_cut_mm_into_the_part_from_an_edge_without_its_map_stays_unchecked_laid_down() {
    a_cut_into_the_part_from_an_edge(3.0, Ends::Laid, EdgeMap::NotAtHand);
}

#[test]
fn a_cut_mm_into_the_part_from_an_edge_without_its_map_stays_unchecked_turned_over() {
    a_cut_into_the_part_from_an_edge(3.0, Ends::Over, EdgeMap::NotAtHand);
}

/// A plate 60 by 40 by 12 stood on its front edge is 40 thick: a drilling
/// tied to the hole typed 20 deep is not said to cut below the bottom,
/// though 20 is deeper than the plate is thick lying flat, and its file
/// asks for no spoilboard; one typed 41 deep goes right through, and its
/// file says the point goes past the bottom, on a spoilboard. Neither is
/// said to cut below the bottom by mistake: one deep enough is right
/// through as typed.
#[test]
fn below_the_bottom_is_read_against_the_thickness_as_it_lies() {
    let size = [60.0, 40.0, 12.0];
    let placed = placing(AT, 0.0);
    let mut p = plate(size, &placed, &[Face::Front], OVER, Vec::new());
    // A drill long enough for either.
    let drill = p.tools.iter_mut().find(|t| t.id == "t-drill5").unwrap();
    (drill.flute_length, drill.length) = (Some(60.0), Some(80.0));
    for (depth, below) in [(20.0, false), (41.0, true)] {
        p.steps = vec![turn("up", Axis::X, 270), drilling(&p, Some(depth))];
        let (t, _) = taken(&p, &placed, false);
        assert!(t.steps.iter().all(|s| s.errors.is_empty()), "{depth}: {:?}", t.steps.iter().map(|s| &s.errors).collect::<Vec<_>>());
        assert_eq!(t.snapshots[2].thickness, 40.0);
        let bottom: Vec<String> = problems(&t).into_iter().filter(|(kind, _)| *kind == ProblemKind::Bottom).map(|(_, m)| m).collect();
        assert!(bottom.is_empty(), "{depth}: {bottom:?}");
        let file = t.files.iter().find(|f| f.step_ids.iter().any(|id| id == "drill")).unwrap().built.as_ref().unwrap();
        assert_eq!(file.stock.thickness, 40.0, "{depth}");
        let past: Vec<&String> = file.before.iter().filter(|b| b.contains("past its bottom")).collect();
        assert_eq!(!past.is_empty(), below, "{depth}: {:?}", file.before);
        let deepest = cuts(&t, "drill").iter().map(|(_, to)| to[2]).fold(f64::INFINITY, f64::min);
        if below {
            assert!(deepest < -41.0 && past.iter().all(|b| b.contains("spoilboard")), "{depth}: {deepest} {past:?}");
            assert!(file.stock.through > 1.0, "{depth}: {:?}", file.stock);
        } else {
            assert!((deepest + 20.0).abs() < 1e-3 && file.stock.through == 0.0, "{depth}: {deepest} {:?}", file.stock);
        }
    }
}

/// The heights of a grid `nx` by `ny`, spun a quarter round on the bed
/// (about Z by 90): row by row of the spun grid, `ny` by `nx`, each the
/// cell before it holds. The edge on the right goes to the back: a column
/// of the spun grid is a row before, counted from the back.
fn spun_by_90(z: &[f32], nx: usize, ny: usize) -> Vec<f32> {
    let mut out = Vec::with_capacity(nx * ny);
    for j in 0..nx {
        for i in 0..ny {
            out.push(z[(ny - 1 - i) * nx + j]);
        }
    }
    out
}

/// A spin about Z by 90, then a drawn pocket and a pocket tied to the
/// block's outline from above: the stock after them is the stock of the
/// same steps with no spin, rows and columns swapped, cell for cell within
/// a hair; and the check against the part says what it says without the
/// spin.
fn a_spin_then_pockets(size: [f64; 3]) {
    let why = format!("{size:?}");
    let placed = placing([20.3, 9.7], LIFT);
    let mut plain = plate(size, &placed, &[Face::Top], [3.0, 26.0, 15.0, 41.0], Vec::new());
    let mut tied = tied_pocket("tied", vec![the_outline(&plain)], &["t-endmill"]);
    tied.from_model.as_mut().unwrap().margin = 0.0;
    plain.steps = vec![drawn_pocket("drawn", 1.5), tied];
    let mut spun = plain.clone();
    spun.steps.insert(0, turn("spin", Axis::Z, 90));
    let (without, kept_plain) = taken(&plain, &placed, true);
    let (with, kept_spun) = taken(&spun, &placed, true);
    for t in [&without, &with] {
        for went in &t.steps {
            assert!(went.errors.is_empty() && went.problems.is_empty(), "{why}: {}: {:?} {:?}", went.step_id, went.errors, went.problems);
        }
    }
    let (a, b) = (stock_after(&kept_plain, &plain, 1).unwrap(), stock_after(&kept_spun, &spun, 2).unwrap());
    let (nx, ny) = (a.map.nx, a.map.ny);
    assert_eq!((b.map.nx, b.map.ny), (ny, nx), "{why}");
    let want = spun_by_90(&a.map.z, nx, ny);
    let off: Vec<usize> = (0..want.len()).filter(|&c| (want[c] - b.map.z[c]).abs() > 1e-4).collect();
    assert!(off.is_empty(), "{why}: {} cells differ, the first at {:?}", off.len(), off.first());
    assert!(a.map.z.iter().any(|&z| (z + 1.5).abs() < 1e-3) && a.map.z.iter().any(|&z| (z + (size[2] - 13.5) as f32).abs() < 1e-3), "{why}: both pockets cut");
    // The check against the part: what it holds at the end, where, and how
    // far each shape is cut, as without the spin.
    let said = |t: &Timeline| {
        let m = &t.models[0];
        super::rounded(serde_json::json!({ "end": m.end, "places": m.places, "shapes": m.shapes, "tied": m.tied, "drawn": m.drawn, "loose": m.cut_loose }))
    };
    assert!(with.models[0].unchecked.is_none(), "{why}");
    assert_eq!(said(&with), said(&without), "{why}");
}

#[test]
fn a_spin_then_pockets_whole_cells() {
    a_spin_then_pockets(WHOLE);
}

#[test]
fn a_spin_then_pockets_off_whole_cells() {
    a_spin_then_pockets(OFF);
}

/// The stock's file of a stretch is joined on the material as it lies
/// there, as each step's own file is built: stood on the front edge with
/// Z0 on the bed, the material is 44 thick, so the drill's point, 7.3 below
/// the edge up, is at Z 36.7 in the file, and the file asks for 44 mm;
/// spun a quarter round with the origin in the middle, the material is 44
/// wide and 60 deep, and the file's moves are the step's own file's. If
/// this fails, the file is measured from a material of the wrong size: with
/// Z0 on the bed, a plunge 32 mm too deep.
#[test]
fn the_stocks_file_is_joined_on_the_material_as_it_lies() {
    use crate::project::{OriginX, OriginY, OriginZ};
    let placed = placing(AT, LIFT);
    let mut p = plate(WHOLE, &placed, &[Face::Front], OVER, Vec::new());
    p.base.origin.z = OriginZ::Bed;
    p.steps = vec![turn("up", Axis::X, 270), drilling(&p, None)];
    let (t, _) = taken(&p, &placed, false);
    let file = t.files.iter().find(|f| f.step_ids.iter().any(|id| id == "drill")).unwrap().built.as_ref().unwrap();
    assert_eq!([file.stock.width, file.stock.height, file.stock.thickness], [60.0, 16.0, 44.0]);
    // The file's own numbers: the lowest Z it feeds to.
    let deepest = file
        .gcode
        .lines()
        .filter(|l| l.starts_with("G1"))
        .filter_map(|l| l.split_whitespace().find_map(|w| w.strip_prefix('Z')).and_then(|z| z.parse::<f64>().ok()))
        .fold(f64::INFINITY, f64::min);
    assert!((deepest - (44.0 - HOLE[3])).abs() < 1e-3, "{deepest}");
    assert!(file.before.iter().any(|b| b.contains("is 44 mm thick")), "{:?}", file.before);
    assert!(file.before.iter().all(|b| !b.contains("16 mm thick")), "{:?}", file.before);
    assert!(problems(&t).iter().all(|(kind, _)| *kind != ProblemKind::Bottom), "{:?}", problems(&t));
    // Spun a quarter round, the origin in the middle.
    let mut q = plate(WHOLE, &placed, &[], [3.0, 26.0, 15.0, 41.0], Vec::new());
    (q.base.origin.x, q.base.origin.y) = (OriginX::Middle, OriginY::Middle);
    q.steps = vec![turn("spin", Axis::Z, 90), drawn_pocket("drawn", 1.0)];
    let (t, _) = taken(&q, &placed, false);
    let file = t.files.iter().find(|f| f.step_ids.iter().any(|id| id == "drawn")).unwrap().built.as_ref().unwrap();
    assert_eq!([file.stock.width, file.stock.height], [44.0, 60.0]);
    let own = crate::build::build(&q, "drawn", crate::build::Part::Pocket).unwrap();
    let moves = |b: &crate::build::Built| b.interpreted.segments.iter().filter(|s| !s.rapid).map(|s| (s.from, s.to)).collect::<Vec<_>>();
    assert_eq!(moves(file), moves(&own));
}


/// A facing deeper than the plate is thick, with no cut right through to
/// ask for, is refused for cutting below the bottom: on the plate 60 by 40
/// by 12 lying flat at 13 deep, and stood on its front edge, 40 thick, at 41
/// deep, against the thickness as it lies; 20 deep on the edge, deeper than
/// the plate is thick lying flat, it is built and cuts to 20.
#[test]
fn a_facing_deeper_than_the_material_stands_is_said_to_cut_below_the_bottom() {
    use crate::project::{FacingStop, PassDirection, Pattern};
    let placed = placing(AT, 0.0);
    let mut p = plate([60.0, 40.0, 12.0], &placed, &[Face::Front], OVER, Vec::new());
    for tool in p.tools.iter_mut().filter(|t| t.flute_length.is_some()) {
        (tool.flute_length, tool.length) = (Some(60.0), Some(80.0));
    }
    let facing = |depth: f64| {
        let mut step = drawn_pocket("face", 1.0);
        step.region_ids.clear();
        step.task = Task::Facing {
            above: 0.0,
            above_auto: false,
            depth,
            start_depth: 0.0,
            margin: 0.0,
            margin_auto: false,
            stop: FacingStop::Edge,
            stop_past: 0.0,
            pattern: Pattern::Offset,
            direction: PassDirection::Longer,
            tool_id: Some("t-endmill".into()),
        };
        step
    };
    for (stood, depth, refused) in [
        (false, 13.0, Some("The cut is 13 mm deep but the stock is only 12 mm thick.")),
        (true, 41.0, Some("The cut is 41 mm deep but the stock is only 40 mm thick.")),
        (true, 20.0, None),
    ] {
        p.steps = if stood { vec![turn("up", Axis::X, 270), facing(depth)] } else { vec![facing(depth)] };
        let (t, _) = taken(&p, &placed, false);
        let went = t.steps.last().unwrap();
        match refused {
            Some(words) => {
                assert_eq!(went.errors, [words], "{stood} {depth}");
                assert!(cuts(&t, "face").is_empty(), "{stood} {depth}");
            }
            None => {
                assert!(went.errors.is_empty(), "{stood} {depth}: {:?}", went.errors);
                let deepest = cuts(&t, "face").iter().map(|(_, to)| to[2]).fold(f64::INFINITY, f64::min);
                assert!((deepest + depth).abs() < 1e-3, "{stood} {depth}: {deepest}");
                assert!(problems(&t).iter().all(|(kind, _)| *kind != ProblemKind::Bottom), "{:?}", problems(&t));
            }
        }
    }
}
