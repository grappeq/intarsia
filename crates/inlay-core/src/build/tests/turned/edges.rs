//! A step tied to a part, cut with the material stood on an edge.
//!
//! - **Known answers**: the block with a blind hole in its front face and a
//!   pocket in its right face (`turn::tests::edges`), placed in material
//!   60.04 by 44.03 by 16.02: a drilling tied to the hole with the front
//!   edge up drills where the block's place, worked out by hand, puts the
//!   hole, to its floor; a pocket tied to the right edge's shapes goes down
//!   to the pocket's floor and no further.
//! - **Every kind**: each kind of step slice 3 built after a turn over, on
//!   the bevelled plate (`kinds`), cut with an edge up, by the one quarter
//!   turn that brings it up or spun on the bed after it, is the same step
//!   cut from the face first up of the part as that edge sees it, with no
//!   turn: move for move to the thousandth, and saying the same before it
//!   runs, in its warnings and its notes.

use std::rc::Rc;

use super::kinds::{bevelled_plate, moves, same_word, steps_on, T};
use super::super::tied_drill_chamfer::{tied_drilling, with_holes_and_edges};
use super::super::tied_pocket_contour::tied_pocket;
use crate::build::{build_given, Built, Part};
use crate::parts::Parts;
use crate::project::{DesignRegion, Layer, PlacedModel, Project, Step, Task, Up};
use crate::turn::place::placed_as_lying;
use crate::turn::shapes::features_of_face;
use crate::turn::tests::edges::{block, ids_of, placed, with_block, SIZE};
use crate::turn::tests::spun::built;
use crate::turn::{Axis, Face, Lie, Turn};

fn turn_step(id: &str, turn: Turn) -> Step {
    let template = crate::build::tests::project().steps[0].clone();
    Step { id: id.into(), name: id.into(), region_ids: Vec::new(), from_model: None, task: Task::Turn(turn), ..template }
}

/// The block's project with the tools of the tied steps' tests and a drill
/// 5 mm across.
fn with_tools(mut p: Project) -> Project {
    let tools = with_holes_and_edges(Vec::new()).tools;
    p.tools = tools.clone();
    let drill = tools.iter().find(|t| t.id == "t-drill").unwrap().clone();
    p.tools.push(crate::tools::Tool { id: "t-drill5".into(), diameter: 5.0, name: "Ø5 Drill".into(), ..drill });
    p
}

/// The block's moves that cut: from, to.
fn cuts(built: &Built) -> Vec<([f64; 3], [f64; 3])> {
    built.interpreted.segments.iter().filter(|s| !s.rapid).map(|s| (s.from, s.to)).collect()
}

/// A drilling tied to the blind hole, the material stood on its front edge
/// (about X by 270): the hole's centre lies 12.3 + 11.2 = 23.5 from the
/// material's left and 1.5 + 6.1 = 7.6 up from its face first underneath,
/// now at the front; its floor 9.7 + 7.3 = 17 behind the front edge, now
/// up. The drill goes down there at X23.5 Y7.6, its point to the floor, 17
/// below the edge up (`Lie::point`); built twice, the same file.
#[test]
fn a_drilling_into_the_front_edge_drills_where_the_hole_is() {
    let mut p = with_tools(with_block(&placed(0.0), &[Face::Front], vec![turn_step("t", Turn::by(Axis::X, 270)), tied_drilling("drill", Vec::new(), "t-drill5")]));
    let hole = p.design.as_ref().unwrap().regions.iter().find(|r| r.feature.as_ref().is_some_and(|f| f.hole.is_some())).unwrap().id;
    p.steps[1].region_ids = vec![hole];
    let parts = Parts::none().with(1, Rc::new(crate::parts::placed(&block(), &placed(0.0))));
    let b = built(&p, "drill", Part::Pocket, &parts).unwrap_or_else(|e| panic!("{e:?}"));
    // Where the hole lies, by the lie: its floor's centre as it first lay,
    // x 23.5, y 17, 7.6 above the bottom.
    let lie = crate::turn::lies(&p)[1];
    let there = lie.point([23.5, 17.0, 7.6 - SIZE[2]], SIZE);
    assert!((there[0] - 23.5).abs() < 1e-9 && (there[1] - 7.6).abs() < 1e-9 && (there[2] + 17.0).abs() < 1e-9, "{there:?}");
    let cutting = cuts(&b);
    assert!(!cutting.is_empty());
    for (from, to) in &cutting {
        for q in [from, to] {
            assert!((q[0] - 23.5).abs() < 1e-3 && (q[1] - 7.6).abs() < 1e-3, "{q:?}");
        }
    }
    let deepest = cutting.iter().map(|(_, to)| to[2]).fold(f64::INFINITY, f64::min);
    assert!((deepest - there[2]).abs() < 1e-3, "{deepest}");
    let header = "(Side 2 up)\n(Up: the front edge. At the front: the face first underneath.)\n(From side 1, turn it by hand:)\n(1. Tip it away: the front edge comes up.)\n";
    assert!(b.gcode.contains(header), "{}", b.gcode);
    assert!(b.file_name.contains("side-2") && !b.file_name.contains("edge") && !b.file_name.contains("front"), "{}", b.file_name);
    assert!(b.gcode.contains("Its depths count on the stock being 44.03 mm thick as it stands, its depth as the project says"));
    assert_eq!(built(&p, "drill", Part::Pocket, &parts).unwrap().gcode, b.gcode);
}

/// A pocket tied to the block's shapes seen from the right edge, the
/// material stood on it (about Y by 270): it clears down to the pocket's
/// floor, 42.8 - 4.6 = 38.2 above the left edge, so 60.04 - 38.2 = 21.84
/// below the right edge, now up, inside the pocket: 5.02 to 12.02 across
/// the page and 13.7 to 25.7 along it; and nowhere deeper than the block's
/// right face, 60.04 - 42.8 = 17.24, outside it.
#[test]
fn a_pocket_into_the_right_edge_goes_down_to_the_pockets_floor() {
    let mut p = with_tools(with_block(&placed(0.0), &[Face::Right], vec![turn_step("t", Turn::by(Axis::Y, 270)), tied_pocket("pocket", Vec::new(), &["t-endmill"])]));
    let outline = ids_of(&p, Face::Right).into_iter().find(|id| {
        p.design.as_ref().unwrap().regions.iter().any(|r| r.id == *id && r.feature.as_ref().unwrap().kind == crate::project::FeatureKind::Outline)
    });
    p.steps[1].region_ids = vec![outline.unwrap()];
    p.steps[1].from_model.as_mut().unwrap().margin = 0.0;
    let parts = Parts::none().with(1, Rc::new(crate::parts::placed(&block(), &placed(0.0))));
    let b = built(&p, "pocket", Part::Pocket, &parts).unwrap_or_else(|e| panic!("{e:?}"));
    let cutting = cuts(&b);
    let deepest = cutting.iter().map(|(_, to)| to[2]).fold(f64::INFINITY, f64::min);
    assert!((deepest + 21.84).abs() < 1e-3, "{deepest}");
    for (from, to) in &cutting {
        for q in [from, to] {
            let inside = q[0] > 5.02 - 1e-3 && q[0] < 12.02 + 1e-3 && q[1] > 13.7 - 1e-3 && q[1] < 25.7 + 1e-3;
            assert!(inside || q[2] > -17.24 - 1e-3, "{q:?}");
        }
    }
    assert!(b.warnings.iter().all(|w| !w.contains("into the part")), "{:?}", b.warnings);
    assert_eq!(built(&p, "pocket", Part::Pocket, &parts).unwrap().gcode, b.gcode);
}

/// The lie whose turn undoes `lie`'s.
fn undone(lie: Lie) -> Lie {
    let m = lie.rotation();
    crate::turn::tests::quarter::all_lies().into_iter().find(|l| (0..3).all(|i| (0..3).all(|j| l.rotation()[i][j] == m[j][i]))).unwrap()
}

/// The material as it first lies, so that stood as `lie` it is `lying`
/// large: each of its axes as long as the axis it comes to.
fn first_size(lie: Lie, lying: [f64; 3]) -> [f64; 3] {
    let m = lie.rotation();
    let mut size = [0.0; 3];
    for (i, row) in m.iter().enumerate() {
        let j = (0..3).find(|&j| row[j] != 0).unwrap();
        size[j] = lying[i];
    }
    size
}

/// The bevelled plate as the edge sees it: standing on its own bottom,
/// turned by `turn`, its box's corner at 18, 9, in material 70.02 by 50.03
/// by 12 as it stands.
fn seen(turn: f64) -> PlacedModel {
    let placing = PlacedModel {
        id: 1,
        fingerprint: "4".repeat(64),
        name: "plate.step".into(),
        body: None,
        up: Up::PlusZ,
        tilt: None,
        scale: 1.0,
        turn,
        at: [18.0, 9.0],
        lift: 0.0,
        size: [1.0; 3],
    };
    crate::parts::sized(&bevelled_plate().0, &placing)
}

/// A project of material `size` with the plate placed as `placing` says,
/// its shapes seen from `face` in the drawing (ids from 100), the steps of
/// every kind on them after `turns`.
fn listed(size: [f64; 3], placing: &PlacedModel, face: Face, turns: &[Turn]) -> (Project, Parts) {
    let mut p = with_holes_and_edges(Vec::new());
    p.base.thickness = size[2];
    let mut m4 = super::super::thread::m4_thread_mill();
    m4.cutting[0].material = crate::tools::Material::HARDWOOD;
    p.tools.push(m4);
    p.tools.push(crate::tools::Tool { id: "t-drill33".into(), diameter: 3.3, name: "Ø3.3 Drill".into(), ..p.tools.iter().find(|t| t.id == "t-drill").unwrap().clone() });
    p.machine.travel = [80.02, 60.03];
    let (part, faces) = bevelled_plate();
    let found = features_of_face(&part, Some(&faces), placing, size, face).unwrap_or_else(|e| panic!("{face:?}: {e}")).shapes;
    let design = p.design.as_mut().unwrap();
    (design.width, design.height) = (size[0], size[1]);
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
    let mut steps = steps_on(&found);
    for (k, turn) in turns.iter().enumerate().rev() {
        steps.insert(0, turn_step(&format!("t{k}"), *turn));
    }
    p.steps = steps;
    p.validate().unwrap();
    let parts = Parts::none().with(placing.id, Rc::new(crate::parts::placed(&part, placing)));
    (p, parts)
}

/// Step `id` cut after `turns`, which stand the material on an edge, from
/// the part's shapes of that edge, is the step cut from the face first up
/// of the part as that edge sees it.
fn the_same_step(id: &str, turns: &[Turn], turn: f64) {
    let lie = turns.iter().fold(Lie::FIRST, |lie, t| lie.turned(*t));
    let face = lie.up();
    let lying = [70.02, 50.03, T];
    let size = first_size(lie, lying);
    let seen = seen(turn);
    // Placed as it first lies so that, the material stood so, it lies as
    // `seen`.
    let first = placed_as_lying(&seen, undone(lie), lying).unwrap();
    let back = placed_as_lying(&first, lie, size).unwrap();
    let case = format!("{id} {turns:?} turned {turn}");
    assert_eq!((back.up, back.turn), (seen.up, seen.turn), "{case}");
    for k in 0..3 {
        assert!((back.size[k] - seen.size[k]).abs() < 1e-9, "{case}: {back:?} {seen:?}");
    }
    assert!((back.at[0] - seen.at[0]).abs() < 1e-9 && (back.at[1] - seen.at[1]).abs() < 1e-9 && (back.lift - seen.lift).abs() < 1e-9, "{case}: {back:?}");
    let (p, parts) = listed(lying, &seen, Face::Top, &[]);
    let (q, stood_parts) = listed(size, &first, face, turns);
    assert!(q.design.as_ref().unwrap().regions.iter().all(|r| r.feature.as_ref().unwrap().key.split_once(':').is_some_and(|(mark, _)| mark == format!("{face:?}").to_lowercase())), "{case}");
    let a = build_given(&p, id, Part::Pocket, None, None, &parts).unwrap_or_else(|e| panic!("{case}: as it first lies: {e:?}"));
    let b = built(&q, id, Part::Pocket, &stood_parts).unwrap_or_else(|e| panic!("{case}: on the edge: {e:?}"));
    assert_eq!((&b.before, &b.warnings, &b.notes), (&a.before, &a.warnings, &a.notes), "{case}");
    let (ma, mb) = (moves(&a), moves(&b));
    assert!(ma.len() > 3, "{case}: {} moves", ma.len());
    assert_eq!(ma.len(), mb.len(), "{case}");
    for (k, (x, y)) in mb.iter().zip(&ma).enumerate() {
        assert!(x.len() == y.len() && x.iter().zip(y).all(|(u, v)| same_word(u, v)), "{case}: move {}: {x:?} against {y:?}", k + 1);
    }
    assert_eq!(built(&q, id, Part::Pocket, &stood_parts).unwrap().gcode, b.gcode, "{case}");
}

macro_rules! each_kind_on_edges {
    ($($kind:ident),* $(,)?) => {$(
        mod $kind {
            use crate::turn::{Axis, Turn};

            #[test]
            fn front_edge() {
                super::the_same_step(stringify!($kind), &[Turn::by(Axis::X, 270)], 0.0);
            }

            #[test]
            fn right_edge_part_turned_a_quarter() {
                super::the_same_step(stringify!($kind), &[Turn::by(Axis::Y, 270)], 90.0);
            }

            #[test]
            fn back_edge_spun_a_quarter() {
                super::the_same_step(stringify!($kind), &[Turn::by(Axis::X, 90), Turn::by(Axis::Z, 90)], 0.0);
            }

            #[test]
            fn left_edge_after_a_turn_over_spun_three_quarters() {
                super::the_same_step(stringify!($kind), &[Turn::over(Axis::X), Turn::by(Axis::Y, 90), Turn::by(Axis::Z, 270)], 180.0);
            }
        }
    )*};
}

each_kind_on_edges!(levels, start, down, ring, drill, thread, bevel);
