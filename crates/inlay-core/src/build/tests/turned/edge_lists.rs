//! The check from the edge a cut was made on through lists beside those of
//! [`super::edge_check`]: the left and the back edge, the material turned
//! over before it is stood up, two parts of which one has its map for the
//! edge, and one cache through which an edge's map comes and goes.

use std::rc::Rc;

use super::super::tied_drill_chamfer::tied_drilling;
use super::through_a_list::{drilling, placing, plate, taken, taken_on_edges, turn, ACROSS, AT, LIFT, OVER, UP, WHOLE};
use crate::against::{Grid, Maps, ModelMap};
use crate::between::edge_maps::give;
use crate::between::end::NOT_CHECKED_ON_EDGE;
use crate::parts::Parts;
use crate::project::{Layer, PlacedModel, Project, Up};
use crate::timeline::{timeline_given, Cache, Timeline};
use crate::turn::shapes::face_of;
use crate::turn::tests::edges::{block, HOLE};
use crate::turn::{Axis, Face};

/// The block turned in its place by `turn` degrees, its box's lower left
/// corner at `at`, lifted as in [`super::through_a_list`].
pub(super) fn turned_block(turn: f64, at: [f64; 2]) -> PlacedModel {
    let placing = PlacedModel { id: 1, fingerprint: "5".repeat(64), name: "block.step".into(), body: None, up: Up::PlusZ, tilt: None, scale: 1.0, turn, at, lift: LIFT, size: [1.0; 3] };
    crate::parts::sized(&block(), &placing)
}

/// The hole seen from `face`: its id and the middle of its shape on that
/// face's page.
pub(super) fn hole_of(p: &Project, face: Face) -> (u32, [f64; 2]) {
    let regions = &p.design.as_ref().unwrap().regions;
    let hole = regions.iter().find(|r| r.feature.as_ref().is_some_and(|f| f.hole.is_some() && face_of(&f.key) == face)).unwrap_or_else(|| panic!("no hole seen from {face:?}"));
    let (xs, ys): (Vec<f64>, Vec<f64>) = hole.outer.iter().map(|p| (p[0], p[1])).unzip();
    let mid = |v: &[f64]| (v.iter().copied().fold(f64::INFINITY, f64::min) + v.iter().copied().fold(f64::NEG_INFINITY, f64::max)) / 2.0;
    (hole.id, [mid(&xs), mid(&ys)])
}

/// How the block stands so that its hole is in the edge `face` of the
/// material 60 by 44: turned in its place by so many degrees, its box's
/// lower left corner there; and the one quarter turn that brings that edge
/// up, and the one that lays the material down again.
pub(super) fn standing(face: Face) -> (f64, [f64; 2], (Axis, u16), (Axis, u16)) {
    match face {
        Face::Left => (270.0, [0.0, 6.0], (Axis::Y, 90), (Axis::Y, 270)),
        Face::Right => (90.0, [WHOLE[0] - 20.25, 6.0], (Axis::Y, 270), (Axis::Y, 90)),
        Face::Back => (180.0, [12.3, WHOLE[1] - 20.25], (Axis::X, 90), (Axis::X, 270)),
        _ => unreachable!(),
    }
}

/// The block turned so that its hole is in the left, the right or the back
/// edge, the material stood on that edge by the one quarter turn that
/// brings it up, the hole drilled 0.3 past its floor, laid down again: the
/// cut is said on the drilling and at the end of side 2, about 0.3 deep, at
/// the hole's place on that edge's page. Left and right swap the grid's X
/// and Y. If this fails, a cut into the part from that edge is said in the
/// wrong place, or not at all.
fn into_an_edge(face: Face) {
    let (turn_in_place, at, up, down) = standing(face);
    let placed = turned_block(turn_in_place, at);
    let mut p = plate(WHOLE, &placed, &[face], OVER, Vec::new());
    let (hole, middle) = hole_of(&p, face);
    let mut drill = tied_drilling("drill", vec![hole], "t-drill5");
    drill.from_model.as_mut().unwrap().depths.insert(hole, HOLE[3] + 0.3);
    p.steps = vec![turn("up", up.0, up.1), drill, turn("down", down.0, down.1)];
    p.validate().unwrap();
    assert_eq!(crate::turn::lies(&p)[1].up(), face);
    assert_eq!(crate::turn::lies(&p)[1], crate::turn::shapes::lie_of(face).unwrap());
    let t = taken_on_edges(&p, &placed);
    for went in &t.steps {
        assert!(went.errors.is_empty(), "{face:?}: {}: {:?}", went.step_id, went.errors);
    }
    let near = |at: [f64; 2]| (at[0] - middle[0]).abs() < HOLE[2] && (at[1] - middle[1]).abs() < HOLE[2];
    let cut = t.steps[1].against[0].cut_into.unwrap_or_else(|| panic!("{face:?}: the cut is not said on the drilling"));
    assert!(cut.most > 0.2 && cut.most < 0.31 && near(cut.at), "{face:?}: {cut:?} against the hole at {middle:?}");
    let turned = &t.models[0].turned;
    assert!(turned.not_checked_on.is_empty(), "{face:?}: {:?}", turned.not_checked_on);
    let side = turned.sides.iter().find(|s| s.side == 2).unwrap();
    assert_eq!(side.face, Some(face));
    let held = side.end.and_then(|end| end.cut_into).unwrap_or_else(|| panic!("{face:?}: the end does not hold the cut"));
    assert!(held.most > 0.2 && held.most < 0.31 && near(held.at), "{face:?}: {held:?} against the hole at {middle:?}");
    // Drilled to its depth: nothing.
    p.steps[1].from_model.as_mut().unwrap().depths.insert(hole, HOLE[3]);
    let t = taken_on_edges(&p, &placed);
    assert!(t.steps[1].against[0].cut_into.is_none(), "{face:?}: {:?}", t.steps[1].against[0]);
    assert!(t.models[0].turned.sides[1].end.is_some_and(|end| end.cut_into.is_none()), "{face:?}: {:?}", t.models[0].turned.sides[1]);
}

#[test]
fn into_the_left_edge() {
    into_an_edge(Face::Left);
}

#[test]
fn into_the_right_edge() {
    into_an_edge(Face::Right);
}

#[test]
fn into_the_back_edge() {
    into_an_edge(Face::Back);
}

/// Turned over first and then stood on the front edge, so that the edge is
/// up spun half round from its page: the hole drilled 0.3 past its floor is
/// said on the drilling and at the end of its side, at the hole on the front
/// edge's page.
#[test]
fn turned_over_then_stood_on_an_edge() {
    let placed = placing(AT, LIFT);
    let mut p = plate(WHOLE, &placed, &[Face::Front], OVER, Vec::new());
    p.steps = vec![turn("over", Axis::Y, 180), turn("up", Axis::X, 270), drilling(&p, Some(HOLE[3] + 0.3)), turn("down", Axis::X, 90)];
    let lies = crate::turn::lies(&p);
    assert_eq!(lies[2].up(), Face::Front);
    assert_ne!(lies[2], crate::turn::shapes::lie_of(Face::Front).unwrap());
    let t = taken_on_edges(&p, &placed);
    for went in &t.steps {
        assert!(went.errors.is_empty(), "{}: {:?}", went.step_id, went.errors);
    }
    let near = |at: [f64; 2]| (at[0] - ACROSS).abs() < 1.0 && (at[1] - UP).abs() < 1.0;
    let cut = t.steps[2].against[0].cut_into.expect("the cut on the drilling");
    assert!(cut.most > 0.2 && cut.most < 0.31 && near(cut.at), "{cut:?}");
    let turned = &t.models[0].turned;
    assert!(turned.not_checked_on.is_empty(), "{:?}", turned.not_checked_on);
    let side = turned.sides.iter().find(|s| s.face == Some(Face::Front)).unwrap();
    let held = side.end.and_then(|end| end.cut_into).expect("the end holds the cut");
    assert!(held.most > 0.2 && held.most < 0.31 && near(held.at), "{held:?}");
}

/// Which of the two blocks has its map for the front edge given.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Given {
    First,
    Second,
}

/// Two blocks on the front edge of a material 100 wide, the first's hole
/// drilled 0.3 past its floor, the material stood on the front edge and
/// laid down again, one block's map for the edge given. The one given is
/// checked there; the other is named as not checked on side 2, and neither
/// is said as the other: the first's cut is said on the first or named as
/// not checked, never on the second.
fn two_parts(given: Given) {
    let size = [100.0, WHOLE[1], WHOLE[2]];
    let first = placing(AT, LIFT);
    let second = PlacedModel { id: 2, name: "block 2".into(), ..placing([60.0, 0.0], LIFT) };
    let mut p = plate(size, &first, &[Face::Front], [ACROSS - 6.0, 0.0, ACROSS + 6.0, 12.0], Vec::new());
    let design = p.design.as_mut().unwrap();
    design.layers.push(Layer { id: 2, name: "block 2".into(), hidden: false, locked: true, color: None, model: Some(2) });
    design.models.push(second.clone());
    p.steps = vec![turn("up", Axis::X, 270), drilling(&p, Some(HOLE[3] + 0.3)), turn("down", Axis::X, 90)];
    p.validate().unwrap();
    let grid = Grid::of(&p).unwrap();
    let mut maps = Maps::default();
    for placed in [&first, &second] {
        maps.keep(ModelMap::new(&block(), placed, grid, p.base.thickness).unwrap()).unwrap();
    }
    give(&mut maps, &p, &block(), if given == Given::First { &first } else { &second });
    let parts = Parts::none().with(1, Rc::new(crate::parts::placed(&block(), &first))).with(2, Rc::new(crate::parts::placed(&block(), &second)));
    let t = timeline_given(&p, &mut Cache::default(), Some(&maps), &parts).unwrap();
    for went in &t.steps {
        assert!(went.errors.is_empty(), "{given:?}: {}: {:?}", went.step_id, went.errors);
    }
    let (checked, named) = if given == Given::First { (1, 2) } else { (2, 1) };
    let of = |id: u32| t.models.iter().find(|m| m.model == id).unwrap();
    let drilled = &t.steps[1];
    assert!(drilled.against.iter().all(|a| a.model == checked), "{given:?}: {:?}", drilled.against);
    let not = &of(named).turned;
    assert_eq!(not.not_checked_on, [2], "{given:?}");
    assert_eq!(not.not_said.first(), Some(&format!("{NOT_CHECKED_ON_EDGE}: side 2.")), "{given:?}");
    assert!(not.sides[1].not_checked && not.sides[1].tied.is_none() && not.sides[1].end.is_none(), "{given:?}: {:?}", not.sides[1]);
    let yes = &of(checked).turned;
    assert!(yes.not_checked_on.is_empty() && !yes.sides[1].not_checked, "{given:?}: {:?}", yes.not_checked_on);
    let end = yes.sides[1].end.unwrap_or_else(|| panic!("{given:?}: no end of side 2"));
    match given {
        Given::First => {
            let cut = drilled.against[0].cut_into.expect("the first block's cut");
            assert!(cut.most > 0.2 && cut.most < 0.31, "{cut:?}");
            assert!(end.cut_into.is_some_and(|held| held.most > 0.2 && held.most < 0.31), "{end:?}");
        }
        Given::Second => {
            assert!(drilled.against[0].cut_into.is_none(), "{:?}", drilled.against[0]);
            assert!(end.cut_into.is_none() && yes.sides[1].tied.is_none(), "{end:?}");
        }
    }
}

#[test]
fn two_parts_the_first_given() {
    two_parts(Given::First);
}

#[test]
fn two_parts_the_second_given() {
    two_parts(Given::Second);
}

/// What a timeline says that a cache could carry: the parts' checks, each
/// step's against and words, and the pictures of the stock.
fn said(t: &Timeline) -> serde_json::Value {
    let shots: Vec<(Vec<u32>, Vec<u8>)> = t.snapshots.iter().map(|s| (s.against.iter().map(|v| v.to_bits()).collect(), s.against_kinds.clone())).collect();
    serde_json::json!({ "models": t.models, "steps": t.steps.iter().map(|s| (&s.step_id, &s.against, &s.warnings)).collect::<Vec<_>>(), "shots": shots })
}

/// One cache through which the part's map for the front edge comes, goes
/// and comes again between timelines: each says what a fresh cache says. If
/// this fails, a cache keeps what was said without the edge's map once it
/// is given, or the other way round.
#[test]
fn one_cache_as_an_edges_map_comes_and_goes() {
    let placed = placing(AT, LIFT);
    let mut p = plate(WHOLE, &placed, &[Face::Front], OVER, Vec::new());
    p.steps = vec![turn("up", Axis::X, 270), drilling(&p, Some(HOLE[3] + 0.3)), turn("down", Axis::X, 90)];
    let grid = Grid::of(&p).unwrap();
    let mut own = Maps::default();
    own.keep(ModelMap::new(&block(), &placed, grid, p.base.thickness).unwrap()).unwrap();
    let mut both = own.clone();
    give(&mut both, &p, &block(), &placed);
    let parts = Parts::none().with(1, Rc::new(crate::parts::placed(&block(), &placed)));
    let mut cache = Cache::default();
    for (k, maps) in [&own, &both, &own, &both].into_iter().enumerate() {
        let shared = timeline_given(&p, &mut cache, Some(maps), &parts).unwrap();
        let fresh = timeline_given(&p, &mut Cache::default(), Some(maps), &parts).unwrap();
        assert_eq!(said(&shared), said(&fresh), "timeline {k}");
        assert_eq!(shared.models[0].turned.not_checked_on.is_empty(), k % 2 == 1, "timeline {k}");
    }
    // As the helpers of the other tests take it.
    assert_eq!(said(&taken(&p, &placed, true).0), said(&timeline_given(&p, &mut Cache::default(), Some(&own), &parts).unwrap()));
}
