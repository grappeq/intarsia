//! The end of a list with an edge up on two sides, spun on the bed between
//! them, the part's map at hand for one of the two lies and not the other
//! (`between::end`): the end is read against the map at hand, of the cuts of
//! both sides, and the side without its map stays named. And a spin on the
//! bed with the left or the back edge up. The plate and the block of
//! [`super::through_a_list`], stood as [`super::edge_lists`] stands them.

use std::rc::Rc;

use super::super::tied_drill_chamfer::tied_drilling;
use super::edge_lists::{hole_of, standing, turned_block};
use super::through_a_list::{drilling, placing, plate, taken_on_edges, turn, ACROSS, AT, LIFT, OVER, UP, WHOLE};
use crate::against::{Grid, Maps, ModelMap};
use crate::between::edge_maps::edge_map;
use crate::between::end::NOT_CHECKED_ON_EDGE;
use crate::parts::Parts;
use crate::project::{PlacedModel, Project, Step};
use crate::timeline::{timeline_given, Cache, Timeline};
use crate::turn::tests::edges::{block, HOLE};
use crate::turn::{Axis, Face};

/// Which of the two sides on the front edge has the part's map for its lie
/// given: the other's is missing.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Given {
    First,
    Second,
}

/// The front edge up and the hole drilled, spun 90 on the bed and drilled
/// again, laid down: the drilling of the side `past_on` of the two, 1 or 2,
/// goes 0.3 past the hole's floor, the other to it; with 0 neither does.
fn twice(past_on: usize) -> (Project, PlacedModel) {
    let placed = placing(AT, LIFT);
    let mut p = plate(WHOLE, &placed, &[Face::Front], OVER, Vec::new());
    let depth = |of: usize| HOLE[3] + if of == past_on { 0.3 } else { 0.0 };
    let first = drilling(&p, Some(depth(1)));
    let second = Step { id: "drill2".into(), name: "drill2".into(), ..drilling(&p, Some(depth(2))) };
    p.steps = vec![turn("up", Axis::X, 270), first, turn("spin", Axis::Z, 90), second, turn("down", Axis::Y, 90)];
    p.validate().unwrap();
    let lies = crate::turn::lies(&p);
    assert!(lies[1].up() == Face::Front && lies[3].up() == Face::Front && lies[1] != lies[3], "{lies:?}");
    assert!(matches!(lies[4].up(), Face::Top | Face::Bottom), "laid down: {lies:?}");
    (p, placed)
}

/// The list taken through with the part's own map and its map for the lie
/// of the drilling `given` says alone.
fn taken_with(p: &Project, placed: &PlacedModel, given: Given) -> Timeline {
    let grid = Grid::of(p).unwrap();
    let lie = crate::turn::lies(p)[if given == Given::First { 1 } else { 3 }];
    let mut maps = Maps::default();
    maps.keep(ModelMap::new(&block(), placed, grid, p.base.thickness).unwrap()).unwrap();
    maps.keep(edge_map(&block(), placed, grid, crate::views::size_of(p), lie).unwrap()).unwrap();
    let parts = Parts::none().with(1, Rc::new(crate::parts::placed(&block(), placed)));
    timeline_given(p, &mut Cache::default(), Some(&maps), &parts).unwrap_or_else(|e| panic!("{e:?}"))
}

/// The front edge up on two sides, spun 90 on the bed between them, one
/// side's map for its lie given and the other's missing, the hole drilled
/// 0.3 too deep on the side `past_on` says. The side without its map is
/// named as not checked, in words, and holds nothing; the end of the front
/// edge is read on the side with its map, against that map, the view as the
/// edge last stood spun into its frame: it holds the cut, about 0.3 deep at
/// the hole on the front edge's page, whichever side made it. Drilled to its
/// depth on both, it holds no cut. If this fails with the first side's map
/// given, the end of the front edge goes unread though a map for it is at
/// hand, and only the later side is named.
fn an_edge_up_twice(given: Given, past_on: usize) {
    let why = format!("{given:?}, past on drilling {past_on}");
    let (p, placed) = twice(past_on);
    let t = taken_with(&p, &placed, given);
    for went in &t.steps {
        assert!(went.errors.is_empty(), "{why}: {}: {:?}", went.step_id, went.errors);
    }
    let numbers = crate::turn::side_numbers(&p);
    let (first, second) = (numbers[1], numbers[3]);
    assert_ne!(first, second, "{why}");
    let (read_on, named) = if given == Given::First { (first, second) } else { (second, first) };
    let turned = &t.models[0].turned;
    assert_eq!(turned.not_checked_on, [named], "{why}");
    assert_eq!(turned.not_said.first(), Some(&format!("{NOT_CHECKED_ON_EDGE}: side {named}.")), "{why}");
    let side = |n: usize| turned.sides.iter().find(|s| s.side == n).unwrap_or_else(|| panic!("{why}: no side {n}"));
    let not = side(named);
    assert!(not.not_checked && not.tied.is_none() && not.end.is_none() && not.places.is_none(), "{why}: {not:?}");
    let named_step = if given == Given::First { &t.steps[3] } else { &t.steps[1] };
    assert!(named_step.against.is_empty(), "{why}: {:?}", named_step.against);
    let read = side(read_on);
    assert!(!read.not_checked, "{why}: {read:?}");
    let end = read.end.unwrap_or_else(|| panic!("{why}: the end of the front edge is not read on side {read_on}"));
    assert!(read.places.is_some(), "{why}: no places on side {read_on}");
    if past_on == 0 {
        assert!(end.cut_into.is_none(), "{why}: {end:?}");
        return;
    }
    let held = end.cut_into.unwrap_or_else(|| panic!("{why}: the end does not hold the cut"));
    assert!(held.most > 0.2 && held.most < 0.31, "{why}: {held:?}");
    assert!((held.at[0] - ACROSS).abs() < 1.0 && (held.at[1] - UP).abs() < 1.0, "{why}: {held:?} is not at {ACROSS}, {UP} on the front edge's page");
}

#[test]
fn an_edge_up_twice_the_first_given_cut_on_the_first() {
    an_edge_up_twice(Given::First, 1);
}

#[test]
fn an_edge_up_twice_the_first_given_cut_on_the_second() {
    an_edge_up_twice(Given::First, 2);
}

#[test]
fn an_edge_up_twice_the_first_given_cut_on_neither() {
    an_edge_up_twice(Given::First, 0);
}

#[test]
fn an_edge_up_twice_the_second_given_cut_on_the_first() {
    an_edge_up_twice(Given::Second, 1);
}

#[test]
fn an_edge_up_twice_the_second_given_cut_on_the_second() {
    an_edge_up_twice(Given::Second, 2);
}

#[test]
fn an_edge_up_twice_the_second_given_cut_on_neither() {
    an_edge_up_twice(Given::Second, 0);
}

/// Where the material is spun on the bed with the edge up: before the
/// drilling and back after it, or after it with nothing cut after.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Spin {
    BeforeAndBack,
    After,
}

/// The block's hole in the left or the back edge, the material stood on it,
/// spun 90 on the bed as `spin` says, the hole drilled 0.3 past its floor,
/// laid down: the drilling and the end of the edge's last side say the cut,
/// about 0.3 deep, at the hole on that edge's page. If this fails, a spin
/// with an edge other than the front up says the cut in the wrong place, or
/// not at all.
fn spun_on_an_edge(face: Face, spin: Spin) {
    let why = format!("{face:?} {spin:?}");
    let (turn_in_place, at, up, down) = standing(face);
    let placed = turned_block(turn_in_place, at);
    let mut p = plate(WHOLE, &placed, &[face], OVER, Vec::new());
    let (hole, middle) = hole_of(&p, face);
    let mut drill = tied_drilling("drill", vec![hole], "t-drill5");
    drill.from_model.as_mut().unwrap().depths.insert(hole, HOLE[3] + 0.3);
    let laid = |p: &Project| matches!(crate::turn::lies(p).last().unwrap().up(), Face::Top | Face::Bottom);
    match spin {
        Spin::BeforeAndBack => {
            p.steps = vec![turn("up", up.0, up.1), turn("spin", Axis::Z, 90), drill, turn("back", Axis::Z, 270), turn("down", down.0, down.1)];
        }
        Spin::After => {
            // Of the two quarter turns about a level axis, the one that lays it down.
            for (about, angle) in [(Axis::X, 90), (Axis::Y, 90)] {
                p.steps = vec![turn("up", up.0, up.1), drill.clone(), turn("spin", Axis::Z, 90), turn("down", about, angle)];
                if laid(&p) {
                    break;
                }
            }
        }
    }
    p.validate().unwrap();
    assert!(laid(&p), "{why}: laid down");
    let drilled_at = p.steps.iter().position(|s| s.id == "drill").unwrap();
    assert_eq!(crate::turn::lies(&p)[drilled_at].up(), face, "{why}");
    let t = taken_on_edges(&p, &placed);
    for went in &t.steps {
        assert!(went.errors.is_empty(), "{why}: {}: {:?}", went.step_id, went.errors);
    }
    let near = |at: [f64; 2]| (at[0] - middle[0]).abs() < HOLE[2] && (at[1] - middle[1]).abs() < HOLE[2];
    let cut = t.steps[drilled_at].against.first().and_then(|a| a.cut_into).unwrap_or_else(|| panic!("{why}: the cut is not said on the drilling"));
    assert!(cut.most > 0.2 && cut.most < 0.31 && near(cut.at), "{why}: {cut:?} against the hole at {middle:?}");
    let turned = &t.models[0].turned;
    assert!(turned.not_checked_on.is_empty(), "{why}: {:?}", turned.not_checked_on);
    let last = turned.sides.iter().filter(|s| s.face == Some(face)).last().unwrap_or_else(|| panic!("{why}: no side of {face:?}"));
    let held = last.end.and_then(|end| end.cut_into).unwrap_or_else(|| panic!("{why}: the end of side {} does not hold the cut", last.side));
    assert!(held.most > 0.2 && held.most < 0.31 && near(held.at), "{why}: {held:?} against the hole at {middle:?}");
}

#[test]
fn spun_with_the_left_edge_up_before_the_cut() {
    spun_on_an_edge(Face::Left, Spin::BeforeAndBack);
}

#[test]
fn spun_with_the_left_edge_up_after_the_cut() {
    spun_on_an_edge(Face::Left, Spin::After);
}

#[test]
fn spun_with_the_back_edge_up_before_the_cut() {
    spun_on_an_edge(Face::Back, Spin::BeforeAndBack);
}

#[test]
fn spun_with_the_back_edge_up_after_the_cut() {
    spun_on_an_edge(Face::Back, Spin::After);
}
