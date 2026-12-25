//! A piece of a split area cut alone on a side after a turn runs out through
//! its mouth into a way right through the part that an earlier side cut
//! through (build/other_sides.rs), and keeps the mouth for a wall where that
//! side did not cut it through.
//!
//! The part: a plate 30 by 60, 3 thick, as thick as the material, with a
//! window right through it from (4, 20) to (26, 40) and a recess 1.35 deep
//! from (8, 6) to (22, 45) in one face, which the window splits into a piece
//! 14 long before it, one 5 long after it, narrower than the 6 mm end mill,
//! and one over the window. Side 1 cuts the window through from the top; the
//! side with the recess up clears the two pieces beside the window alone.
//! The window is wider than the recess, so that the corners side 1's tool
//! leaves in it stand clear of the mouths; the recess's far corners are
//! walls the tool rounds whatever is cut, 4 of 1.93 mm² each.

use std::rc::Rc;

use crate::against::{Grid, Maps, ModelMap};
use crate::build::{build, Part};
use crate::model::Triangle;
use crate::parts::Parts;
use crate::project::{DesignRegion, FeatureKind, FlatArea, Layer, PlacedModel, Project, Step, Task, Up};
use crate::timeline::{timeline_given, Cache, Timeline};
use crate::turn::shapes::{face_of, features_of_face};
use crate::turn::{Axis, Face, Turn};

/// The material's thickness, the part's.
const T: f64 = 3.0;
/// How deep the recess is.
const RECESS: f64 = 1.35;
/// The material's size.
const SIZE: [f64; 2] = [70.0, 80.0];
/// Where the part's corner is placed on the material as it first lies.
const AT: [f64; 2] = [20.0, 10.0];

/// The plate, its recess in its underside (`under`) or in its top. Caps
/// alone, as the parts of the other tests of pieces are made.
fn plate(under: bool) -> Vec<Triangle> {
    use crate::geom::fixtures::rect;
    use crate::model::fixtures::{cap, cap_down};
    let window = [4.0, 20.0, 26.0, 40.0];
    let recess = [8.0, 6.0, 22.0, 45.0];
    let (xs, ys) = ([0.0, 4.0, 8.0, 22.0, 26.0, 30.0], [0.0, 6.0, 20.0, 40.0, 45.0, 60.0]);
    let mut part = Vec::new();
    for x in xs.windows(2) {
        for y in ys.windows(2) {
            let (mx, my) = ((x[0] + x[1]) / 2.0, (y[0] + y[1]) / 2.0);
            let over = |b: &[f64; 4]| b[0] < mx && mx < b[2] && b[1] < my && my < b[3];
            if over(&window) {
                continue;
            }
            let recessed = over(&recess);
            let cell = rect(x[0], y[0], x[1], y[1]);
            part.extend(cap(&cell, if recessed && !under { T - RECESS } else { T }));
            part.extend(cap_down(&cell, if recessed && under { RECESS } else { 0.0 }));
        }
    }
    part
}

/// The part placed at [`AT`], standing on its own bottom, unturned.
fn placed(part: &[Triangle]) -> PlacedModel {
    let placing = PlacedModel {
        id: 1,
        fingerprint: "3".repeat(64),
        name: "part.step".into(),
        body: None,
        up: Up::PlusZ,
        tilt: None,
        scale: 1.0,
        turn: 0.0,
        at: AT,
        lift: 0.0,
        size: [1.0; 3],
    };
    crate::parts::sized(part, &placing)
}

/// A project with `part` placed, its shapes seen from the top and from
/// underneath in the drawing, ids from 100, the 6 mm end mill among its
/// tools, and no steps.
fn with_both_faces(part: &[Triangle], placing: &PlacedModel) -> Project {
    let mut p = crate::build::tests::project();
    p.base.thickness = T;
    p.machine.travel = [SIZE[0] + 10.0, SIZE[1] + 10.0];
    p.tools.push(super::super::tied_pocket_contour::six());
    let design = p.design.as_mut().unwrap();
    (design.width, design.height) = (SIZE[0], SIZE[1]);
    design.layers = vec![
        Layer { id: 0, name: "Drawing".into(), hidden: false, locked: false, color: None, model: None },
        Layer { id: 1, name: "part".into(), hidden: false, locked: true, color: None, model: Some(1) },
    ];
    design.models = vec![placing.clone()];
    design.regions.clear();
    for face in [Face::Top, Face::Bottom] {
        for found in features_of_face(part, None, placing, [SIZE[0], SIZE[1], T], face).unwrap().shapes {
            let id = 100 + design.regions.len() as u32;
            design.regions.push(DesignRegion {
                id,
                color: None,
                layer: 1,
                outer: found.region.outer.clone(),
                holes: found.region.holes.clone(),
                open: false,
                feature: Some(found.feature.clone()),
            });
        }
    }
    p.steps.clear();
    p
}

/// The id of the part's shape of `face` of `kind`, the smallest of them
/// that holds the place `x, y` of the part.
fn shape_of(p: &Project, face: Face, kind: FeatureKind, [x, y]: [f64; 2]) -> u32 {
    let design = p.design.as_ref().unwrap();
    let at = [AT[0] + x, AT[1] + y];
    design
        .regions
        .iter()
        .filter(|r| r.feature.as_ref().is_some_and(|f| f.kind == kind && face_of(&f.key) == face))
        .filter(|r| crate::geom::Region::with_holes(r.outer.clone(), r.holes.clone()).contains(at))
        .min_by(|a, b| crate::geom::Region::new(a.outer.clone()).area().total_cmp(&crate::geom::Region::new(b.outer.clone()).area()))
        .unwrap_or_else(|| panic!("no {kind:?} of {face:?} at {x}, {y}"))
        .id
}

/// The key of the level of outline `outline` whose area holds the place
/// `x, y` of the part, the smallest of them.
fn level_at(p: &Project, outline: u32, [x, y]: [f64; 2]) -> String {
    let design = p.design.as_ref().unwrap();
    let at = [AT[0] + x, AT[1] + y];
    let areas: &[FlatArea] = &design.regions.iter().find(|r| r.id == outline).unwrap().feature.as_ref().unwrap().areas;
    areas
        .iter()
        .filter(|a| a.region().contains(at))
        .min_by(|a, b| a.region().area().total_cmp(&b.region().area()))
        .unwrap_or_else(|| panic!("no level at {x}, {y}: {:?}", areas.iter().map(|a| &a.key).collect::<Vec<_>>()))
        .key
        .clone()
}

/// Where in the part the pieces lie: before the window, after it, over it.
const BEFORE: [f64; 2] = [15.0, 13.0];
const AFTER: [f64; 2] = [15.0, 42.5];
const OVER: [f64; 2] = [15.0, 30.0];

/// A pocket tied to the part on `shapes` with the 6 mm end mill, the tool
/// kept within the outline.
fn tied(id: &str, shapes: Vec<u32>) -> Step {
    let mut step = super::super::tied_pocket_contour::tied_pocket(id, shapes, &["t-six"]);
    step.from_model.as_mut().unwrap().margin = 0.0;
    step
}

/// A turn over about `about`, id `id`.
fn turn(id: &str, about: Axis) -> Step {
    let template = crate::build::tests::project().steps[0].clone();
    Step { id: id.into(), name: id.into(), region_ids: Vec::new(), task: Task::Turn(Turn::over(about)), from_model: None, ..template }
}

/// The list: `w`, a pocket on the window from the top, typed to start at
/// the top so that it is cut right through; the turns `turns`; then `r`, a
/// pocket on the outline of the face with the recess, clearing the pieces
/// before and after the window and not the one over it.
fn list(under: bool, turns: &[Axis]) -> (Project, Vec<Triangle>) {
    let part = plate(under);
    let placing = placed(&part);
    let mut p = with_both_faces(&part, &placing);
    let window = shape_of(&p, Face::Top, FeatureKind::Area, OVER);
    let face = if under { Face::Bottom } else { Face::Top };
    let outline = shape_of(&p, face, FeatureKind::Outline, [1.0, 1.0]);
    let pieces = [level_at(&p, outline, BEFORE), level_at(&p, outline, AFTER)];
    let over = level_at(&p, outline, OVER);
    assert!(over != pieces[0] && over != pieces[1] && pieces[0] != pieces[1], "the window splits the recess in three: {pieces:?} {over}");
    let mut w = tied("w", vec![window]);
    w.from_model.as_mut().unwrap().starts = [(window, 0.0)].into();
    let mut r = tied("r", vec![outline]);
    r.from_model.as_mut().unwrap().levels = [(outline, pieces.to_vec())].into();
    let mut steps = vec![w];
    steps.extend(turns.iter().zip(["t", "u"]).map(|(&about, id)| turn(id, about)));
    steps.push(r);
    p.steps = steps;
    p.validate().unwrap();
    (p, part)
}

/// What `r` is built to: its file and its warnings.
fn built_r(p: &Project) -> (String, Vec<String>) {
    let built = build(p, "r", Part::Pocket).unwrap_or_else(|e| panic!("{e:?}"));
    (built.gcode, built.warnings)
}

/// How much of the shapes a warning says is not cut, mm²: 0 where none
/// says it.
fn not_cut(warnings: &[String]) -> f64 {
    warnings
        .iter()
        .find_map(|w| w.split_once(" mm² of the shapes is not cut").map(|(n, _)| n.parse::<f64>().unwrap()))
        .unwrap_or(0.0)
}

/// What the recess's four far corners leave, mm², and a little over for the
/// rounding of the arcs: all that is not cut where the pieces run out.
const FAR_CORNERS: f64 = 8.5;

/// The list taken through, checked against the part.
fn taken(p: &Project, part: &[Triangle]) -> Timeline {
    let placing = &p.design.as_ref().unwrap().models[0];
    let mut maps = Maps::default();
    maps.keep(ModelMap::new(part, placing, Grid::of(p).unwrap(), p.base.thickness).unwrap()).unwrap();
    let parts = Parts::none().with(placing.id, Rc::new(crate::parts::placed(part, placing)));
    timeline_given(p, &mut Cache::default(), Some(&maps), &parts).unwrap_or_else(|e| panic!("{e:?}"))
}

/// The pieces beside the window, cut alone after the turns, run out into the
/// window side 1 cut through: `r` says nothing is left uncut but the
/// recess's far corners, its file is not the one it has with `w` suppressed, the list cuts nowhere into the part
/// and has no problem, and the recess is cut to its depth in the corners at
/// the mouth before the window and over the whole of the piece after it,
/// which is narrower than the tool. If this fails, a piece cut alone after a
/// turn keeps its mouth onto a window cut through before the turn a wall.
fn runs_out(under: bool, turns: &[Axis]) {
    let case = format!("recess under {under}, turned {turns:?}");
    let (p, part) = list(under, turns);
    let (gcode, warnings) = built_r(&p);
    assert!(not_cut(&warnings) < FAR_CORNERS, "{case}: {warnings:?}");
    assert!(built_r(&p).0 == gcode, "{case}: built twice, two files");
    let mut without = p.clone();
    without.steps[0].suppressed = true;
    let (walled, said) = built_r(&without);
    assert!(not_cut(&said) > 40.0, "{case}: with the window not cut, {said:?}");
    assert!(gcode != walled, "{case}");
    let t = taken(&p, &part);
    for went in &t.steps {
        assert!(went.errors.is_empty(), "{case} {}: {:?}", went.step_id, went.errors);
        assert!(went.problems.is_empty(), "{case} {}: {:?}", went.step_id, went.problems);
    }
    let check = t.models.iter().find(|m| m.model == 1).unwrap();
    for side in &check.turned.sides {
        let worst = |w: &Option<crate::timeline::Worst>| w.as_ref().map(|w| (w.found.most, w.step_id.clone()));
        assert_eq!((worst(&side.tied), worst(&side.drawn)), (None, None), "{case}: side {} cuts into the part", side.side);
        if let Some(end) = &side.end {
            assert_eq!(end.cut_into, None, "{case}: side {}", side.side);
        }
    }
    // Measured as the material lies at the end, at places of the part.
    let last = p.steps.len();
    let lie = crate::turn::lies(&p)[last - 1];
    for ([x, y], thick, what) in [
        ([8.4, 19.6], T - RECESS, "in a corner at the mouth before the window"),
        ([21.6, 19.6], T - RECESS, "in the other corner at the mouth before the window"),
        ([8.4, 40.4], T - RECESS, "in a corner of the piece after the window"),
        ([15.0, 42.5], T - RECESS, "in the middle of the piece after the window"),
        ([15.0, 30.0], 0.0, "in the window"),
        ([2.0, 30.0], T, "beside the window"),
        ([15.0, 3.0], T, "before the recess"),
        ([15.0, 50.0], T, "after the recess"),
    ] {
        let [a, b] = lie.plan_point([AT[0] + x, AT[1] + y], SIZE[0], SIZE[1]);
        let was = t.thickness_at(last, a, b).unwrap();
        assert!((was - thick).abs() < 0.02, "{case}: {what}, at {x}, {y}, the material is {was} thick, not {thick}");
    }
}

#[test]
fn pieces_underneath_run_out_into_a_window_cut_through_before_a_turn_about_x() {
    runs_out(true, &[Axis::X]);
}

#[test]
fn pieces_underneath_run_out_into_a_window_cut_through_before_a_turn_about_y() {
    runs_out(true, &[Axis::Y]);
}

/// Side 3, the face first up again after two turns about X: the window is
/// cut from the same face, through.
#[test]
fn pieces_on_top_run_out_into_a_window_cut_through_two_turns_before() {
    runs_out(false, &[Axis::X, Axis::X]);
}

/// The window not cut through on side 1: `w` suppressed, typed to end 2 down
/// or 2.9 down from the top, which leaves 1 or 0.1 of material over it seen
/// from underneath, where the pieces are cut from the face, or with an end
/// mill whose stepdown is 0, so that its files cannot be made. `r` cuts as
/// it does with no `w` in the list, its mouths walls, and says what it
/// leaves.
/// If this fails, a piece runs out into material an earlier side left
/// standing.
#[test]
fn the_mouths_stay_walls_where_the_window_is_not_cut_through_before_the_turn() {
    for about in [Axis::X, Axis::Y] {
        let (p, _) = list(true, &[about]);
        let mut alone = p.clone();
        alone.steps.remove(0);
        let (walled, said) = built_r(&alone);
        assert!(not_cut(&said) > 40.0, "{about:?}: {said:?}");
        let window = p.steps[0].region_ids[0];
        let mut suppressed = p.clone();
        suppressed.steps[0].suppressed = true;
        let typed = |depth: f64| {
            let mut q = p.clone();
            q.steps[0].from_model.as_mut().unwrap().depths = [(window, depth)].into();
            q
        };
        let mut unmade = p.clone();
        let mut flat = super::super::tied_pocket_contour::six();
        flat.id = "t-flat".into();
        flat.cutting[0].stepdown = 0.0;
        unmade.tools.push(flat);
        if let Task::Pocket { clearing_tool_ids, .. } = &mut unmade.steps[0].task {
            *clearing_tool_ids = vec!["t-flat".into()];
        }
        assert!(build(&unmade, "w", Part::Pocket).is_err());
        for (what, q) in [("suppressed", suppressed), ("2 down", typed(2.0)), ("2.9 down", typed(2.9)), ("not made", unmade)] {
            let (gcode, warnings) = built_r(&q);
            assert!(gcode == walled, "{about:?}: the window {what} counts as cut through");
            assert!(not_cut(&warnings) > 40.0, "{about:?} {what}: {warnings:?}");
        }
    }
}
