//! A bar turned to a slant: read and written, how it lies, its size and its
//! words, the side it begins, and what is refused there.

use serde_json::json;

use super::run::{turned_bar, BACK, DRAWN};
use super::*;
use crate::geom::fixtures::circle;
use crate::project::{project_from_file_json, project_to_file_json, FacingStop, PassDirection, Pattern};
use crate::timeline::{export, timeline, timeline_with, Cache};
use crate::turn::{as_it_lies, has_slant, lies, lyings, refusals, side_numbers, step_refusals, step_sides, stretches, Axis, Face, Lie, Lying, Rotation, Slant};
use crate::views::size_of;

fn at(degrees: f64) -> Lying {
    Lying::at(Angle::of(degrees).unwrap())
}

fn near(got: f64, want: f64) {
    assert!((got - want).abs() < 1e-9, "{got} is not {want}");
}

/// A facing of the whole stock: the one kind of step that holds no shape.
pub(crate) fn facing(id: &str, depth: f64) -> Step {
    let task = Task::Facing {
        above: 0.0,
        above_auto: false,
        depth,
        start_depth: 0.0,
        margin: 0.0,
        margin_auto: false,
        stop: FacingStop::Edge,
        stop_past: 0.0,
        pattern: Pattern::Raster,
        direction: PassDirection::Longer,
        tool_id: Some("t-endmill".into()),
    };
    step(id, Vec::new(), task)
}

#[test]
fn a_turn_to_a_slant_is_read_and_written_back() {
    let p = bar(vec![pocket("a", 0, 1.0), to("t", 90.0), pocket("b", 0, 1.0)]);
    let with = |to: serde_json::Value| {
        let mut file: serde_json::Value = serde_json::from_str(&project_to_file_json(&p)).unwrap();
        file["project"]["steps"][1]["task"] = json!({ "type": "turn", "to": to });
        file.to_string()
    };
    for (given, kept) in [
        (json!(30), json!(30)),
        (json!(390), json!(30)),
        (json!(-30), json!(330)),
        (json!(22.5), json!(22.5)),
        (json!(-22.5), json!(337.5)),
        (json!(90.001), json!(90.001)),
        (json!(30.0004), json!(30)),
    ] {
        let read = project_from_file_json(&with(given.clone())).unwrap();
        let text = project_to_file_json(&read);
        let written: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(written["project"]["steps"][1]["task"], json!({ "type": "turn", "to": kept }), "{given}");
        assert_eq!(written["formatVersion"], 25);
        assert_eq!(project_from_file_json(&text).unwrap(), read);
        assert!(has_slant(&read), "{given}");
    }
    // On the bed it is refused as any turn to an angle is.
    let mut bed = p.clone();
    bed.base.held = Held::Bed;
    bed.steps[1] = to("t", 30.0);
    assert_eq!(super::file::refused(&project_to_file_json(&bed)), format!("step \"t\": {TO_ON_BED}"));
    assert!(!has_slant(&bed));
}

/// The rotation of a slant is the one the four lies have at their angles, and
/// is right-handed about X between them.
#[test]
fn a_lying_turns_as_the_lies_do_and_right_handed_between_them() {
    for (degrees, up) in [(0.0, Face::Top), (90.0, Face::Back), (180.0, Face::Bottom), (270.0, Face::Front)] {
        let lie = at(degrees).lie().unwrap();
        assert_eq!(lie.up(), up);
        assert_eq!(at(degrees).rotation(), Rotation::Whole(lie.rotation()));
        assert_eq!(at(degrees).numbers(), lie.rotation().map(|row| row.map(f64::from)));
        assert!(Slant::of(Angle::of(degrees).unwrap()).is_none());
        // A thousandth of a degree beside it the slant is as good as there.
        for beside in [degrees - 0.001, degrees + 0.001] {
            let slant = at(beside);
            assert!(slant.lie().is_none());
            for (a, b) in slant.numbers().iter().flatten().zip(at(degrees).numbers().iter().flatten()) {
                assert!((a - b).abs() < 2e-5, "{beside}: {a} {b}");
            }
        }
    }
    let m = at(30.0).numbers();
    let (s, c) = (0.5, 3f64.sqrt() / 2.0);
    let turned = |v: [f64; 3]| m.map(|row| row[0] * v[0] + row[1] * v[1] + row[2] * v[2]);
    // The face first up leans to the front, the one at the back comes up,
    // and along the bar nothing moves.
    for (v, want) in [([0.0, 0.0, 1.0], [0.0, -s, c]), ([0.0, 1.0, 0.0], [0.0, c, s]), ([1.0, 0.0, 0.0], [1.0, 0.0, 0.0])] {
        turned(v).into_iter().zip(want).for_each(|(got, want)| near(got, want));
    }
}

#[test]
fn a_bar_at_a_slant_is_as_large_as_it_is_seen() {
    let (s, c) = (0.5, 3f64.sqrt() / 2.0);
    let size = [200.0, 40.0, 20.0];
    for degrees in [30.0, 150.0, 210.0, 330.0] {
        let [long, wide, high] = at(degrees).size(size, BarShape::Rectangular);
        assert_eq!(long, 200.0);
        near(wide, 40.0 * c + 20.0 * s);
        near(high, 40.0 * s + 20.0 * c);
    }
    assert_eq!(at(90.0).size(size, BarShape::Rectangular), [200.0, 20.0, 40.0]);
    for degrees in [30.0, 45.0, 212.345] {
        let [long, wide, high] = at(degrees).size([150.0, 40.0, 40.0], BarShape::Round);
        assert_eq!((long, wide, high), (150.0, 40.0, 40.0));
    }
}

#[test]
fn a_slant_is_said_by_its_angle_and_the_two_faces_nearest() {
    let said = |degrees: f64| at(degrees).words(BarShape::Rectangular).unwrap();
    assert_eq!(said(30.0), "turned to 30°, between the face first up and the back face");
    assert_eq!(said(112.5), "turned to 112.5°, between the back face and the face first underneath");
    assert_eq!(said(200.0), "turned to 200°, between the face first underneath and the front face");
    assert_eq!(said(-0.001), "turned to 359.999°, between the front face and the face first up");
    assert_eq!(at(30.0).words(BarShape::Round).unwrap(), "turned to 30°");
    // At a quarter angle what is said of that lie.
    let edge = Lie::FIRST.turned(Turn::by(Axis::X, 90));
    for shape in [BarShape::Rectangular, BarShape::Round] {
        assert_eq!(at(90.0).words(shape), edge.words());
        assert_eq!(at(0.0).words(shape), None);
    }
}

/// What the page is given: no face up at a slant, its size, its words, and a
/// turn to it with no moves by hand.
#[test]
fn a_step_at_a_slant_says_how_the_bar_lies() {
    let mut p = bar(vec![to("t", 30.0), facing("f", 1.0), to("q", 90.0), to("s", 100.0), to("same", 100.0)]);
    let sides = step_sides(&p);
    let on = &sides[1];
    assert_eq!((on.side, on.face, on.up, on.front), (2, None, None, None));
    assert_eq!(on.lie.as_deref(), Some("turned to 30°, between the face first up and the back face"));
    let [long, wide, high] = on.size;
    assert_eq!(long, 60.0);
    near(wide, 40.0 * 3f64.sqrt() / 2.0 + 3.0);
    near(high, 20.0 + 3.0 * 3f64.sqrt());
    let turn = &sides[0];
    assert_eq!((turn.turn.as_deref(), turn.moves.as_deref()), (Some("turned to 30°"), Some(&[][..])));
    assert_eq!(turn.ends.as_deref(), Some("Up: between the face first up and the back face."));
    // From a slant to a quarter angle: where it ends up as of any lie.
    assert_eq!((sides[2].face, sides[2].moves.as_deref()), (Some(Face::Back), Some(&[][..])));
    assert_eq!(sides[2].ends.as_deref(), Some("Up: the back edge. At the front: the face first up."));
    assert_eq!(sides[4].ends.as_deref(), Some("The material lies as it lay. Up: between the back face and the face first underneath."));
    let json = serde_json::to_value(on).unwrap();
    assert!(json["face"].is_null() && json["rotation"][1][2].as_f64().unwrap() < -0.49, "{json}");
    // Whole numbers at a quarter angle, as they were.
    assert_eq!(serde_json::to_value(&sides[2]).unwrap()["rotation"].to_string(), "[[1,0,0],[0,0,-1],[0,1,0]]");
    p.base.held = Held::Axis(Bar { shape: BarShape::Round, ..Bar::default() });
    let round = step_sides(&p);
    assert_eq!((round[1].lie.as_deref(), round[0].ends.as_deref()), (Some("turned to 30°"), Some("Turned to 30°.")));
}

#[test]
fn a_turn_to_the_slant_the_bar_is_at_begins_no_side() {
    let p = bar(vec![to("a", 30.0), to("b", 30.0), to("c", 30.0004), to("d", 390.0), to("e", 30.001), to("f", 0.0)]);
    assert_eq!(side_numbers(&p), [2, 2, 2, 2, 3, 4]);
    assert_eq!(lyings(&p)[2], at(30.0));
    assert_ne!(lyings(&p)[4], at(30.0));
    // A turn that is suppressed makes none, and no slant.
    let mut off = bar(vec![to("a", 30.0), to("b", 90.0)]);
    off.steps[0].suppressed = true;
    assert_eq!((side_numbers(&off), has_slant(&off)), (vec![1, 2], false));
}

#[test]
fn shapes_wait_at_a_slant_with_their_reason_and_not_after_it() {
    let p = turned_bar(vec![to("t", 30.0), pocket("drawn", DRAWN, 2.0), pocket("part", BACK, 2.0), facing("f", 1.0), to("0", 0.0), pocket("back at 0", DRAWN, 2.0), to("90", 90.0), pocket("at 90", BACK, 2.0)]);
    let drawn = "Drawn shapes are not cut with the bar turned to 30° yet: they are cut with it at 0° or at 180°. Move the step to such a side.";
    let part = "A part's shapes are not cut with the bar turned to 30° yet: they are cut with it at 0°, 90°, 180° or 270°. Move the step to the side they are seen from.";
    for (index, why) in [(1, drawn), (2, part)] {
        assert_eq!(refusals(&p, index), [why]);
        assert_eq!(step_refusals(&p, index), [why]);
    }
    // The lie refuses none of the others: only the stock does, which is not
    // built from a slant on.
    for index in [0, 3, 4, 5, 6, 7] {
        assert!(step_refusals(&p, index).is_empty(), "{index}: {:?}", step_refusals(&p, index));
        let said = refusals(&p, index);
        assert!(said.len() == 1 && said[0].starts_with("The bar is turned to 30° at or above this step. The stock is not worked out yet"), "{said:?}");
    }
    // Back at 90 drawn shapes are refused as on any edge.
    let mut wrong = p.clone();
    wrong.steps[7] = pocket("at 90", DRAWN, 2.0);
    assert!(step_refusals(&wrong, 7)[0].starts_with("An edge has no page to draw on yet"));
}

/// From the first slant on no step has a file or changes the stock, back at a
/// quarter angle either; what stands above it is what it is without the
/// slant's steps. The same twice, and taken up from a cache.
#[test]
fn a_list_has_no_stock_and_no_file_from_its_first_slant_on() {
    let above = vec![pocket("top", DRAWN, 4.0), to("t90", 90.0), pocket("back", BACK, 3.0)];
    let mut steps = above.clone();
    steps.extend([to("t30", 30.0), facing("f", 1.0), pocket("drawn", DRAWN, 2.0), to("again", 30.0), to("t180", 180.0), facing("under", 1.0), pocket("deep", DRAWN, 2.0)]);
    let p = turned_bar(steps);
    p.validate().unwrap();
    let first = above.len();
    let mut cache = Cache::default();
    let t = timeline_with(&p, &mut cache, None).unwrap();
    for (index, went) in t.steps.iter().enumerate() {
        assert_eq!(went.errors.len(), usize::from(index >= first), "{}: {:?}", went.step_id, went.errors);
        assert_eq!(went.segments.is_empty(), index >= first || index == 1);
    }
    assert!(t.snapshots[first + 1..].iter().all(|shot| *shot == t.snapshots[first]));
    assert_ne!(t.snapshots[first], t.snapshots[first - 1]);
    assert_eq!(t.files.len(), 1);
    assert!(!t.files[0].complete);
    assert!(!t.files[0].built.as_ref().unwrap().gcode.contains("G0 A30"));
    let ids = |of: &[&str]| of.iter().map(|id| id.to_string()).collect::<Vec<_>>();
    assert!(export(&p, &ids(&["f"]), &mut Cache::default()).is_err());
    assert!(crate::build::build(&p, "f", crate::build::Part::Pocket).is_err());
    assert!(crate::build::build(&p, "deep", crate::build::Part::Pocket).is_err());
    // Twice, and from what was kept.
    let same = |other: &crate::timeline::Timeline| {
        assert_eq!(t.snapshots, other.snapshots);
        assert_eq!(t.files[0].built.as_ref().unwrap().gcode, other.files[0].built.as_ref().unwrap().gcode);
        assert!(t.steps.iter().zip(&other.steps).all(|(a, b)| a.errors == b.errors && a.warnings == b.warnings));
    };
    same(&timeline(&p).unwrap());
    same(&timeline_with(&p, &mut cache, None).unwrap());
    // One step more, gone on with from the stock kept after the slant.
    let mut longer = p.clone();
    longer.steps.push(facing("last", 2.0));
    let more = timeline_with(&longer, &mut cache, None).unwrap();
    assert_eq!(more.snapshots, timeline(&longer).unwrap().snapshots);
}

/// What was refused under a slant is not kept for the same steps under a
/// quarter angle, nor the other way round.
#[test]
fn no_answer_of_a_slant_is_kept_for_a_quarter_angle() {
    let list = |degrees: f64| turned_bar(vec![to("t", degrees), to("0", 0.0), pocket("a", DRAWN, 2.0)]);
    // On the same cell, so that nothing else tells the two apart.
    assert_eq!(crate::against::Grid::of(&list(90.0)), crate::against::Grid::of(&list(90.001)));
    let mut cache = Cache::default();
    for _ in 0..2 {
        let slant = timeline_with(&list(90.001), &mut cache, None).unwrap();
        assert_eq!(slant.steps[2].errors.len(), 1);
        let quarter = timeline_with(&list(90.0), &mut cache, None).unwrap();
        assert!(quarter.steps[2].errors.is_empty() && !quarter.steps[2].segments.is_empty());
        assert_ne!(quarter.snapshots[3], quarter.snapshots[2]);
    }
}

/// The project at a slant: the page and the thickness of the box round the
/// bar, no shape and no part on it, and the bar's own section kept.
#[test]
fn the_project_as_it_lies_at_a_slant_is_the_box_round_the_bar() {
    let p = turned_bar(vec![pocket("a", DRAWN, 2.0), to("t", 30.0), facing("f", 1.0), to("q", 90.0), pocket("b", BACK, 2.0)]);
    let lying = as_it_lies(&p, 2);
    assert_eq!(size_of(&lying), at(30.0).size_in(&p));
    let design = lying.design.as_ref().unwrap();
    assert!(design.regions.is_empty() && design.models.is_empty() && !design.mirror);
    let cut: Vec<&str> = lying.steps.iter().filter(|s| !s.suppressed).map(|s| s.id.as_str()).collect();
    assert_eq!(cut, ["f"]);
    // It is neither read from a file nor written to one.
    assert!(lying.base.held.bar().unwrap().slanted.is_some());
    assert!(!serde_json::to_string(&*lying).unwrap().contains("slanted"));
    // After it a quarter angle is laid as without it.
    let mut without = p.clone();
    without.steps[1].task = Task::Turn(Turn::to(180.0).unwrap());
    assert_eq!(*as_it_lies(&p, 4), { let mut q = as_it_lies(&without, 4).into_owned(); q.steps[1] = as_it_lies(&p, 4).steps[1].clone(); q });
    assert_eq!((stretches(&p)[4], lyings(&p)[4]), (2, at(90.0)));
}

/// How the stock lies stops at the first slant; before it, and in a list
/// with none, it is how the list has it.
#[test]
fn the_stock_is_left_as_it_lay_before_the_first_slant() {
    let up = |degrees: &[f64]| lies(&bar(degrees.iter().map(|d| to("t", *d)).collect())).iter().map(|l| l.up()).collect::<Vec<_>>();
    assert_eq!(up(&[90.0, 30.0, 180.0]), [Face::Back; 3]);
    assert_eq!(up(&[30.0, 180.0]), [Face::Top; 2]);
    assert_eq!(up(&[90.0, 180.0]), [Face::Back, Face::Bottom]);
    let p = bar(vec![to("a", 30.0), to("b", 90.0)]);
    assert_eq!(crate::turn::first_turn(&p), None);
    let p = bar(vec![to("a", 90.0), to("b", 30.0)]);
    assert_eq!(crate::turn::first_turn(&p), Some(0));
    assert_eq!(crate::turn::stretches_of_the_stock(&p), [1, 1]);
}

/// Nothing a page asks of a list with a slant breaks on it.
#[test]
fn what_is_asked_of_a_list_with_a_slant_is_answered() {
    let mut p = turned_bar(vec![to("t", 30.0), pocket("drawn", DRAWN, 2.0), pocket("part", BACK, 2.0), facing("f", 1.0), to("u", 180.0), pocket("under", DRAWN, 1.0)]);
    p.design.as_mut().unwrap().regions[0].outer = circle(30.0, 20.0, 5.0, 24);
    for index in 0..p.steps.len() {
        let _ = (refusals(&p, index), as_it_lies(&p, index), crate::turn::key(&p, index), crate::turn::part_key(&p, index));
        let id = &p.steps[index].id;
        let _ = crate::build::facing_start(&p, id);
        assert!(crate::timeline::wood_before(&p, id, None, &mut Cache::default(), &crate::parts::Parts::none()).is_none());
    }
    assert_eq!(crate::locate::found_again(&p).len(), p.steps.len());
    // What no side reaches is asked from the sides at quarter angles alone,
    // those after the slant too.
    let model = p.design.as_ref().unwrap().models[0].id;
    let found = crate::turn::unreached::unreached(&p, model, &crate::turn::tests::edges::block(), None).unwrap();
    assert_eq!(found.from, [Face::Top, Face::Bottom]);
    let _ = crate::between::edge_maps::edge_lies(&p);
}
