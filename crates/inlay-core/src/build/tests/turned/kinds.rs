//! Every kind of step tied to a part, cut from the face first underneath
//! after a turn over, is the same step cut from the face first up of the
//! part as that side sees it.
//!
//! The part: a round plate 30 across and 10 thick, its rim bevelled 1 wide
//! at 45° round one face, with a hole 3.3 across right through its middle,
//! in material 70 by 50 by 12 (and 70.02 by 50.03, not a whole number of
//! cells). The list turned over: the part placed upside down, so that once
//! the material is turned over (about Y, or about X) it lies as it lies in
//! the list with no turn, the bevel up; each step holds its shapes seen from
//! the face first underneath and comes after the turn. The list with no
//! turn: the part as that side sees it, each step on its shapes seen from
//! the face first up. Each step's file of the one is the file of the other,
//! move for move to the thousandth the files are written to, and says the
//! same before it runs, in its warnings and its notes.
//!
//! The same after two turns over, about X then Y, with the face first up
//! again: the part placed spun half round, each step on its shapes seen from
//! the face first up, after both turns.
//!
//! The kinds: a pocket of the outline's levels, the same with its start
//! typed, a pocket down to the part, a contour round the outline, a drilling
//! and a thread in the hole, a chamfer of the bevel.

use std::rc::Rc;

use super::super::thread::{m4_thread_mill, tied_thread};
use super::super::tied_drill_chamfer::{tied_chamfer, tied_drilling, with_holes_and_edges};
use super::super::tied_pocket_contour::{tied_contour, tied_pocket};
use super::Size;
use crate::build::{build_given, Built, Part};
use crate::features::Found;
use crate::holes::PartFace;
use crate::model::Triangle;
use crate::parts::Parts;
use crate::project::{DesignRegion, FeatureKind, Layer, LevelEnds, PlacedModel, Project, Step, ToModel, Up};
use crate::turn::place::placed_as_lying;
use crate::turn::shapes::features_of_face;
use crate::turn::{Axis, Face, Lie, Turn};

/// The material's thickness.
pub(super) const T: f64 = 12.0;

fn sized(size: Size) -> [f64; 2] {
    if size == Size::Whole { [70.0, 50.0] } else { [70.02, 50.03] }
}

/// The round plate with a bevelled rim and a hole through it, and its
/// faces as a reader gives them: the rim's wall, the bevel, the top, the
/// hole's wall, the bottom.
pub(super) fn bevelled_plate() -> (Vec<Triangle>, Vec<PartFace>) {
    use crate::geom::fixtures::circle;
    use crate::model::fixtures::{band, inside_out};
    let n = 64;
    let (rim, top, hole) = (circle(0.0, 0.0, 15.0, n), circle(0.0, 0.0, 14.0, n), circle(0.0, 0.0, 1.65, n));
    let runs = [
        (band(&rim, 9.0, &rim, 0.0), serde_json::json!({ "kind": "cylinder", "axis": [0, 0, 1], "at": [0, 0, 0], "radius": 15, "sweep": std::f64::consts::TAU, "meets": [1, 4] })),
        (band(&top, 10.0, &rim, 9.0), serde_json::json!({ "kind": "cone", "axis": [0, 0, -1], "at": [0, 0, 10], "radius": 14, "semiAngle": std::f64::consts::FRAC_PI_4, "sweep": std::f64::consts::TAU, "meets": [0, 2] })),
        (band(&top, 10.0, &hole, 10.0), serde_json::json!({ "kind": "plane", "normal": [0, 0, 1], "meets": [1, 3] })),
        (band(&hole, 10.0, &hole, 0.0), serde_json::json!({ "kind": "cylinder", "axis": [0, 0, 1], "at": [0, 0, 0], "radius": 1.65, "sweep": std::f64::consts::TAU, "reversed": true, "meets": [2, 4] })),
        (inside_out(&band(&rim, 0.0, &hole, 0.0)), serde_json::json!({ "kind": "plane", "normal": [0, 0, 1], "reversed": true, "meets": [0, 3] })),
    ];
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
/// bottom, the bevel up, turned by 17°, its box's corner at 18, 9.
fn upright() -> PlacedModel {
    let placing = PlacedModel {
        id: 1,
        fingerprint: "4".repeat(64),
        name: "plate.step".into(),
        body: None,
        up: Up::PlusZ,
        tilt: None,
        scale: 1.0,
        turn: 17.0,
        at: [18.0, 9.0],
        lift: 0.0,
        size: [1.0; 3],
    };
    crate::parts::sized(&bevelled_plate().0, &placing)
}

/// The steps of every kind, on the shapes `found` with ids from 100: the
/// outline's, the hole's and the bevel's.
pub(super) fn steps_on(found: &[Found]) -> Vec<Step> {
    let id_of = |what: &dyn Fn(&Found) -> bool| 100 + found.iter().position(|f| what(f)).unwrap_or_else(|| panic!("not found among {:?}", found.iter().map(|f| (f.feature.kind, f.feature.hole.is_some(), f.feature.edge.is_some(), f.feature.key.clone())).collect::<Vec<_>>())) as u32;
    let outline = id_of(&|f| f.feature.kind == FeatureKind::Outline);
    let hole = id_of(&|f| f.feature.hole.is_some());
    let bevel = id_of(&|f| f.feature.edge.is_some());
    let mut levels = tied_pocket("levels", vec![outline], &["t-endmill"]);
    levels.from_model.as_mut().unwrap().margin = 0.0;
    let mut start = levels.clone();
    start.id = "start".into();
    let top = &found[(outline - 100) as usize].feature.areas[0].key;
    let ends = LevelEnds { start: Some(0.5), depth: None };
    start.from_model.as_mut().unwrap().level_cuts = [(outline, [(top.clone(), ends)].into())].into();
    let mut down = levels.clone();
    down.id = "down".into();
    down.from_model.as_mut().unwrap().to_model = Some(ToModel::default());
    vec![
        levels,
        start,
        down,
        tied_contour("ring", vec![outline], false),
        tied_drilling("drill", vec![hole], "t-drill33"),
        tied_thread("thread", vec![hole], true),
        tied_chamfer("bevel", vec![bevel], "t-v90"),
    ]
}

/// A project of material `size` with the part placed as `placing` says,
/// its shapes seen from `face` in the drawing, ids from 100, with the
/// steps on them, after turns about each of `over`.
fn listed(size: Size, placing: &PlacedModel, face: Face, over: &[Axis]) -> (Project, Parts) {
    let mut p = with_holes_and_edges(Vec::new());
    p.base.thickness = T;
    let mut m4 = m4_thread_mill();
    m4.cutting[0].material = crate::tools::Material::HARDWOOD;
    p.tools.push(m4);
    p.tools.push(crate::tools::Tool { id: "t-drill33".into(), diameter: 3.3, name: "Ø3.3 Drill".into(), ..p.tools.iter().find(|t| t.id == "t-drill").unwrap().clone() });
    let [w, h] = sized(size);
    p.machine.travel = [w + 10.0, h + 10.0];
    let (part, faces) = bevelled_plate();
    let found = features_of_face(&part, Some(&faces), placing, [w, h, T], face).unwrap().shapes;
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
        .map(|(i, f)| DesignRegion {
            id: 100 + i as u32,
            color: None,
            layer: 1,
            outer: f.region.outer.clone(),
            holes: f.region.holes.clone(),
            open: false,
            feature: Some(f.feature.clone()),
        })
        .collect();
    let mut steps = steps_on(&found);
    let template = crate::build::tests::project().steps[0].clone();
    for (k, &about) in over.iter().enumerate().rev() {
        let id = format!("t{k}");
        let turn = Step { id: id.clone(), name: id, region_ids: Vec::new(), from_model: None, task: crate::project::Task::Turn(Turn::over(about)), ..template.clone() };
        steps.insert(0, turn);
    }
    p.steps = steps;
    p.validate().unwrap();
    let parts = Parts::none().with(placing.id, Rc::new(crate::parts::placed(&part, placing)));
    (p, parts)
}

/// The moves of a file: each line that moves the tool, its words.
pub(super) fn moves(built: &Built) -> Vec<Vec<String>> {
    built.gcode.lines().filter(|l| l.starts_with('G')).map(|l| l.split_whitespace().map(str::to_string).collect()).collect()
}

/// Whether two words of a move are one, a number to the thousandth.
pub(super) fn same_word(a: &str, b: &str) -> bool {
    match (a.get(1..).map(str::parse::<f64>), b.get(1..).map(str::parse::<f64>)) {
        (Some(Ok(u)), Some(Ok(v))) if a.chars().next() == b.chars().next() => (u - v).abs() <= 0.001 + 1e-9,
        _ => a == b,
    }
}

/// Step `id` cut after the turns over `over`, from the face first underneath
/// after one, from the face first up after two,
/// is the step cut from the face first up of the part as that side sees it.
fn the_same_step(id: &str, size: Size, over: &[Axis]) {
    let [w, h] = sized(size);
    let lie = over.iter().fold(Lie::FIRST, |lie, &about| lie.turned(Turn::over(about)));
    let face = lie.up();
    let seen = upright();
    // Placed so that, the material turned, it lies as `seen`: a turn over,
    // and the half spin two make, each undoes itself.
    let under = placed_as_lying(&seen, lie, [w, h, T]).unwrap();
    let (p, parts) = listed(size, &seen, Face::Top, &[]);
    let (q, turned_parts) = listed(size, &under, face, over);
    let case = format!("{id} {size:?} about {over:?}");
    let a = build_given(&p, id, Part::Pocket, None, None, &parts).unwrap_or_else(|e| panic!("{case}: as it first lies: {e:?}"));
    let b = build_given(&q, id, Part::Pocket, None, None, &turned_parts).unwrap_or_else(|e| panic!("{case}: after the turn: {e:?}"));
    assert_eq!((&b.before, &b.warnings, &b.notes), (&a.before, &a.warnings, &a.notes), "{case}");
    let (ma, mb) = (moves(&a), moves(&b));
    assert!(ma.len() > 3, "{case}: {} moves", ma.len());
    assert_eq!(ma.len(), mb.len(), "{case}");
    for (k, (x, y)) in mb.iter().zip(&ma).enumerate() {
        assert!(x.len() == y.len() && x.iter().zip(y).all(|(u, v)| same_word(u, v)), "{case}: move {}: {x:?} against {y:?}", k + 1);
    }
}

macro_rules! each_kind {
    ($($kind:ident),* $(,)?) => {$(
        mod $kind {
            use super::super::Size;
            use crate::turn::Axis;

            #[test]
            fn whole_about_y() {
                super::the_same_step(stringify!($kind), Size::Whole, &[Axis::Y]);
            }

            #[test]
            fn off_about_x() {
                super::the_same_step(stringify!($kind), Size::Off, &[Axis::X]);
            }

            #[test]
            fn off_about_x_then_y() {
                super::the_same_step(stringify!($kind), Size::Off, &[Axis::X, Axis::Y]);
            }
        }
    )*};
}

each_kind!(levels, start, down, ring, drill, thread, bevel);
