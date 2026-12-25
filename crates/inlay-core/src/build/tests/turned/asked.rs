//! What a step asks of a part beyond what the part has, after a turn: a
//! plain edge bevelled, a bevel typed wider than the part has it, the ring a
//! thread bores beyond a hole's wall. Taken as the side up sees the part,
//! held against the part with that face up, as before a turn.
//!
//! The known answer is the same list with no turn: the part placed so that,
//! once the material is turned (about Y, about X, or about X then Y), it
//! lies as it lies in the list with no turn, each step on its shapes seen
//! from the face then up. What the check against the part says of each
//! step, its warnings and the notes of its file, is what it says with no
//! turn: no cut into the part where a step cuts what it asks, the same cut
//! where a step cuts past it.
//!
//! The parts: a round plate 30 across and 10 thick, its top rim plain (a
//! sharp edge) with a hole 8 across right through its middle; and the same
//! plate with its top rim bevelled 1 wide at 45° and a hole 3.3 across. In
//! material 12 thick, lifted 1.5 as the side up sees it.

use std::rc::Rc;

use super::super::thread::{m4_thread_mill, tied_thread};
use super::super::tied_drill_chamfer::{tied_chamfer, with_holes_and_edges};
use super::super::tied_pocket_contour::tied_pocket;
use super::Size;
use crate::against::{Grid, Maps, ModelMap};
use crate::features::Found;
use crate::holes::PartFace;
use crate::model::Triangle;
use crate::parts::Parts;
use crate::project::{DesignRegion, FeatureKind, FromModel, Layer, PlacedModel, Project, Side, Step, Task, ToModel, Up};
use crate::timeline::{timeline_given, Cache, StepRun, Timeline};
use crate::turn::place::placed_as_lying;
use crate::turn::shapes::features_of_face;
use crate::turn::{Axis, Face, Lie, Turn};

/// The material's thickness.
pub(super) const T: f64 = 12.0;

pub(super) fn sized(size: Size) -> [f64; 2] {
    if size == Size::Whole { [70.0, 50.0] } else { [70.02, 50.03] }
}

/// The round plate, 30 across and 10 thick, with a hole `hole` across right
/// through its middle; its top rim bevelled 1 wide at 45° where `bevelled`,
/// else plain. Its faces as a reader gives them.
pub(super) fn plate(bevelled: bool, hole: f64) -> (Vec<Triangle>, Vec<PartFace>) {
    use crate::geom::fixtures::circle;
    use crate::model::fixtures::{band, inside_out};
    let n = 64;
    let r = hole / 2.0;
    let (rim, top, bore) = (circle(0.0, 0.0, 15.0, n), circle(0.0, 0.0, 14.0, n), circle(0.0, 0.0, r, n));
    let wall = |high: f64, meets: [usize; 2]| (band(&rim, high, &rim, 0.0), serde_json::json!({ "kind": "cylinder", "axis": [0, 0, 1], "at": [0, 0, 0], "radius": 15, "sweep": std::f64::consts::TAU, "meets": meets }));
    let mut runs = Vec::new();
    if bevelled {
        runs.push(wall(9.0, [1, 4]));
        runs.push((band(&top, 10.0, &rim, 9.0), serde_json::json!({ "kind": "cone", "axis": [0, 0, -1], "at": [0, 0, 10], "radius": 14, "semiAngle": std::f64::consts::FRAC_PI_4, "sweep": std::f64::consts::TAU, "meets": [0, 2] })));
        runs.push((band(&top, 10.0, &bore, 10.0), serde_json::json!({ "kind": "plane", "normal": [0, 0, 1], "meets": [1, 3] })));
        runs.push((band(&bore, 10.0, &bore, 0.0), serde_json::json!({ "kind": "cylinder", "axis": [0, 0, 1], "at": [0, 0, 0], "radius": r, "sweep": std::f64::consts::TAU, "reversed": true, "meets": [2, 4] })));
        runs.push((inside_out(&band(&rim, 0.0, &bore, 0.0)), serde_json::json!({ "kind": "plane", "normal": [0, 0, 1], "reversed": true, "meets": [0, 3] })));
    } else {
        runs.push(wall(10.0, [1, 3]));
        runs.push((band(&rim, 10.0, &bore, 10.0), serde_json::json!({ "kind": "plane", "normal": [0, 0, 1], "meets": [0, 2] })));
        runs.push((band(&bore, 10.0, &bore, 0.0), serde_json::json!({ "kind": "cylinder", "axis": [0, 0, 1], "at": [0, 0, 0], "radius": r, "sweep": std::f64::consts::TAU, "reversed": true, "meets": [1, 3] })));
        runs.push((inside_out(&band(&rim, 0.0, &bore, 0.0)), serde_json::json!({ "kind": "plane", "normal": [0, 0, 1], "reversed": true, "meets": [0, 2] })));
    }
    let (mut part, mut faces) = (Vec::new(), Vec::new());
    for (run, mut face) in runs {
        face["first"] = part.len().into();
        face["count"] = run.len().into();
        faces.push(face);
        part.extend(run);
    }
    (part, crate::holes::parse_faces(&serde_json::Value::from(faces).to_string()).unwrap().unwrap())
}

/// The part as the list with no turn places it: standing on its own
/// bottom, lifted 1.5, turned by 17°, its box's corner at 18, 9.
pub(super) fn upright(part: &[Triangle]) -> PlacedModel {
    let placing = PlacedModel {
        id: 1,
        fingerprint: "6".repeat(64),
        name: "plate.step".into(),
        body: None,
        up: Up::PlusZ,
        tilt: None,
        scale: 1.0,
        turn: 17.0,
        at: [18.0, 9.0],
        lift: 1.5,
        size: [1.0; 3],
    };
    crate::parts::sized(part, &placing)
}

/// Of the shapes found, ids from 100: the id of the first one `what` holds.
pub(super) fn id_of(found: &[Found], what: &dyn Fn(&Found) -> bool) -> u32 {
    let at = found.iter().position(what);
    100 + at.unwrap_or_else(|| panic!("not among {:?}", found.iter().map(|f| f.feature.key.clone()).collect::<Vec<_>>())) as u32
}

/// The outline.
pub(super) fn outline(found: &[Found]) -> u32 {
    id_of(found, &|f| f.feature.kind == FeatureKind::Outline)
}

/// A plain edge, its material on `side`: the part's rim (outside) or the
/// hole's (inside).
pub(super) fn plain(found: &[Found], side: Side) -> u32 {
    id_of(found, &|f| f.feature.edge.is_some_and(|e| crate::edges::is_plain(&e) && e.side == side))
}

/// The bevel round the part.
pub(super) fn bevel(found: &[Found]) -> u32 {
    id_of(found, &|f| f.feature.edge.is_some_and(|e| !crate::edges::is_plain(&e)))
}

/// The hole.
pub(super) fn hole(found: &[Found]) -> u32 {
    id_of(found, &|f| f.feature.hole.is_some())
}

/// A pocket tied to the part down to it on the outline, 3 beyond it: what
/// clears the material round the part to the plate's rim.
pub(super) fn cleared(found: &[Found]) -> Step {
    let mut down = tied_pocket("clear", vec![outline(found)], &["t-endmill"]);
    let tie = down.from_model.as_mut().unwrap();
    tie.margin = 3.0;
    tie.to_model = Some(ToModel::default());
    down
}

/// A chamfer tied to the part on edge `shape`, `width` wide as typed, with
/// the V-bit of 90°.
pub(super) fn chamfered(id: &str, shape: u32, width: f64) -> Step {
    let mut step = tied_chamfer(id, vec![shape], "t-v90");
    step.from_model.as_mut().unwrap().widths = [(shape, width)].into();
    step
}

/// A project of material `size` with `part` placed as `placing` says, its
/// shapes seen from `face` in the drawing, ids from 100, the turns about
/// each of `over` first and then the steps `steps` makes of the shapes; and
/// the part at hand and its map on the project's grid.
pub(super) fn listed(size: Size, part: &(Vec<Triangle>, Vec<PartFace>), placing: &PlacedModel, face: Face, over: &[Axis], steps: &dyn Fn(&[Found]) -> Vec<Step>) -> (Project, Maps, Parts) {
    let mut p = with_holes_and_edges(Vec::new());
    p.base.thickness = T;
    let mut m4 = m4_thread_mill();
    m4.cutting[0].material = crate::tools::Material::HARDWOOD;
    p.tools.push(m4);
    let [w, h] = sized(size);
    p.machine.travel = [w + 10.0, h + 10.0];
    let found = features_of_face(&part.0, Some(&part.1), placing, [w, h, T], face).unwrap().shapes;
    let design = p.design.as_mut().unwrap();
    (design.width, design.height) = (w, h);
    design.layers = vec![
        Layer { id: 0, name: "Drawing".into(), hidden: false, locked: false, color: None, model: None },
        Layer { id: 1, name: "plate".into(), hidden: false, locked: true, color: None, model: Some(1) },
    ];
    design.models = vec![placing.clone()];
    design.regions = found
        .iter()
        .enumerate()
        .map(|(i, f)| DesignRegion { id: 100 + i as u32, color: None, layer: 1, outer: f.region.outer.clone(), holes: f.region.holes.clone(), open: false, feature: Some(f.feature.clone()) })
        .collect();
    let template = crate::build::tests::project().steps[0].clone();
    let mut list: Vec<Step> = over
        .iter()
        .enumerate()
        .map(|(k, &about)| Step { id: format!("t{k}"), name: format!("t{k}"), region_ids: Vec::new(), from_model: None, task: Task::Turn(Turn::over(about)), ..template.clone() })
        .collect();
    list.extend(steps(&found));
    p.steps = list;
    p.validate().unwrap();
    let mut maps = Maps::default();
    maps.keep(ModelMap::new(&part.0, placing, Grid::of(&p).unwrap(), T).unwrap()).unwrap();
    let parts = Parts::none().with(placing.id, Rc::new(crate::parts::placed(&part.0, placing)));
    (p, maps, parts)
}

/// The lists with no turn and turned over `over`, each taken through: the
/// part `part` as [`upright`] places it, seen from the face first up, and
/// placed so that once turned it lies so, seen from the face then up.
fn both(size: Size, part: &(Vec<Triangle>, Vec<PartFace>), over: &[Axis], steps: &dyn Fn(&[Found]) -> Vec<Step>) -> (Timeline, Timeline) {
    let [w, h] = sized(size);
    let lie = over.iter().fold(Lie::FIRST, |lie, &about| lie.turned(Turn::over(about)));
    let seen = upright(&part.0);
    let under = placed_as_lying(&seen, lie, [w, h, T]).unwrap();
    let take = |placing: &PlacedModel, face: Face, over: &[Axis]| {
        let (p, maps, parts) = listed(size, part, placing, face, over, steps);
        timeline_given(&p, &mut Cache::default(), Some(&maps), &parts).unwrap_or_else(|e| panic!("{e:?}"))
    };
    (take(&seen, Face::Top, &[]), take(&under, lie.up(), over))
}

/// Of a list taken through, step `id`.
pub(super) fn went<'t>(t: &'t Timeline, id: &str) -> &'t StepRun {
    t.steps.iter().find(|s| s.step_id == id).unwrap_or_else(|| panic!("no step {id}"))
}

/// The notes of a step's file.
pub(super) fn notes(went: &StepRun) -> Vec<String> {
    match went.part.as_deref() {
        Some(Ok(built)) => built.notes.clone(),
        other => panic!("{}: {other:?}", went.step_id),
    }
}

/// The warnings that say a cut into the part.
pub(super) fn cut_into_said(went: &StepRun) -> Vec<String> {
    went.warnings.iter().filter(|w| w.starts_with("Cuts into the part")).cloned().collect()
}

/// How deep and over how much a step cut into the part, as the check says.
pub(super) fn cut(went: &StepRun) -> Option<(f64, f64)> {
    went.against.first().and_then(|a| a.cut_into).map(|c| (c.most, c.area))
}

/// Steps `ids` of the list turned over `over` are checked as in the list
/// with no turn: the same cut into the part or none, to 0.02 mm deep and a
/// tenth of its area; no cut into it said where none is; the same notes.
/// With what the list with no turn said of each, for the case's own checks.
fn the_same_check(size: Size, bevelled: bool, hole: f64, over: &[Axis], steps: &dyn Fn(&[Found]) -> Vec<Step>, ids: &[&str]) -> Vec<Option<(f64, f64)>> {
    let part = plate(bevelled, hole);
    let (flat, turned) = both(size, &part, over, steps);
    let case = format!("{size:?} about {over:?}");
    ids.iter()
        .map(|id| {
            let (a, b) = (went(&flat, id), went(&turned, id));
            for w in [a, b] {
                assert!(w.errors.is_empty(), "{case} {id}: {:?}", w.errors);
            }
            assert_eq!(notes(b), notes(a), "{case} {id}");
            match (cut(a), cut(b)) {
                (None, None) => assert!(cut_into_said(b).is_empty(), "{case} {id}: {:?}", b.warnings),
                (Some((da, aa)), Some((db, ab))) => {
                    assert!((da - db).abs() <= 0.02 && (aa - ab).abs() <= 0.1 * aa.max(0.1), "{case} {id}: {:?} against {:?}", (db, ab), (da, aa));
                    assert_eq!(cut_into_said(a).len(), cut_into_said(b).len(), "{case} {id}");
                }
                (x, y) => panic!("{case} {id}: with no turn {x:?}, turned {y:?}: {:?}", b.warnings),
            }
            cut(a)
        })
        .collect()
}

/// The tester's case: the material cleared round the part down to it, then
/// the plate's plain rim bevelled 1 wide, outside, and the hole's plain rim
/// 1 wide, inside. Asked for, from either face: no cut into the part, and
/// the chamfer's notes say each is taken as asked for. If this fails, a
/// chamfer on a plain edge after a turn is said to cut into the part, as it
/// was (up to 0.95 mm deep over about 81 mm²).
fn plain_rims(size: Size, over: &[Axis]) {
    let steps = |found: &[Found]| vec![cleared(found), chamfered("rim", plain(found, Side::Outside), 1.0), chamfered("bore", plain(found, Side::Inside), 1.0)];
    let said = the_same_check(size, false, 8.0, over, &steps, &["clear", "rim", "bore"]);
    assert_eq!(said, vec![None, None, None], "{size:?} {over:?}");
}

/// A bevel typed 1.5 wide where the part has it 1 wide, after the material
/// is cleared, and a thread M4 in the hole 3.3 across, which bores its wall
/// out to 4: both asked for, no cut into the part, as with no turn.
fn wider_and_threaded(size: Size, over: &[Axis]) {
    let steps = |found: &[Found]| vec![cleared(found), chamfered("bevel", bevel(found), 1.5), tied_thread("thread", vec![hole(found)], true)];
    let said = the_same_check(size, true, 3.3, over, &steps, &["clear", "bevel", "thread"]);
    assert_eq!(said, vec![None, None, None], "{size:?} {over:?}");
}

/// A real cut into the part after a turn is still found: a chamfer drawn on
/// the plain rim after the one tied to the part, from the part's top, 1.5
/// wide where 1 was asked, cuts 0.5 below the bevel asked; a pocket tied to the part on its outline
/// cut 1 deeper than the part's top, typed, cuts 1 into it and says so. As
/// with no turn, the same depths.
fn past_what_is_asked(size: Size, over: &[Axis]) {
    let steps = |found: &[Found]| {
        let rim = plain(found, Side::Outside);
        let mut drawn = chamfered("wider", rim, 1.5);
        drawn.from_model = None;
        // From the part's top, 0.5 below the face up, as the one tied to
        // the part starts.
        if let Task::Chamfer { width, side, start_depth, .. } = &mut drawn.task {
            (*width, *side, *start_depth) = (1.5, Side::Outside, 0.5);
        }
        let mut deeper = tied_pocket("deeper", vec![outline(found)], &["t-endmill"]);
        let top = found[(outline(found) - 100) as usize].feature.areas.iter().find(|a| a.top.is_none()).unwrap().key.clone();
        let tie: &mut FromModel = deeper.from_model.as_mut().unwrap();
        tie.margin = 0.0;
        // The top of the part is 1.5 + 10 above the bottom as the side sees
        // it: 0.5 below the face up. Typed down to 1.5 below it.
        tie.level_cuts = [(outline(found), [(top, crate::project::LevelEnds { start: None, depth: Some(1.5) })].into())].into();
        vec![cleared(found), chamfered("rim", rim, 1.0), drawn, deeper]
    };
    let said = the_same_check(size, false, 8.0, over, &steps, &["clear", "rim", "wider", "deeper"]);
    assert_eq!(&said[..2], &[None, None], "{size:?} {over:?}");
    let (wider, deeper) = (said[2].expect("the wider chamfer cuts into the part"), said[3].expect("the deeper pocket cuts into the part"));
    assert!(wider.0 > 0.3 && wider.0 < 0.65, "{wider:?}");
    assert!((deeper.0 - 1.0).abs() < 0.05, "{deeper:?}");
}

macro_rules! each_turn {
    ($($case:ident),* $(,)?) => {$(
        mod $case {
            use super::super::Size;
            use crate::turn::Axis;

            #[test]
            fn whole_about_y() {
                super::$case(Size::Whole, &[Axis::Y]);
            }

            #[test]
            fn off_about_y() {
                super::$case(Size::Off, &[Axis::Y]);
            }

            #[test]
            fn whole_about_x() {
                super::$case(Size::Whole, &[Axis::X]);
            }

            #[test]
            fn off_about_x() {
                super::$case(Size::Off, &[Axis::X]);
            }

            #[test]
            fn off_about_x_then_y() {
                super::$case(Size::Off, &[Axis::X, Axis::Y]);
            }
        }
    )*};
}

each_turn!(plain_rims, wider_and_threaded, past_what_is_asked);
