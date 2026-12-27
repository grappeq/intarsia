//! One of each kind of step on a part's shapes, the part reaching past the jaws' tips:
//! refused in one line that names the tool, whose jaws they are and how far its middle
//! is to stay from their tips. In the clear each is built, so that nothing else is
//! what keeps it from being cut. A pocket and a drilling of a hole are in `goes_on`.

use std::rc::Rc;

use super::past_the_tips::goes;
use super::rapids_drawn::with_a_row_for_the_v_bit;
use super::second_chuck::in_second;
use super::slant_tied::{clearing, held_from, hole, shape, tied, with, Way, PLAIN};
use super::wall::line;
use super::*;
use crate::build::{build_given, Built, Part};
use crate::geom::fixtures::rect;
use crate::model::fixtures::{cap, cap_down};
use crate::model::Triangle;
use crate::parts::Parts;
use crate::project::{FeatureKind, PlacedModel, ToModel};
use crate::turn::tests::contour;
use crate::turn::tests::flat::{bar_with, flat_placed, BAR, BOX, HOLE};
use crate::turn::Face;

pub(super) const LONG: f64 = BAR[0];

/// The box of `flat` from `at` along the bar, its top leaning by `leans`, with the bits
/// that reach down to it.
pub(super) fn boxed(at: f64, leans: f64) -> (Project, Vec<Triangle>) {
    let way = Way { degrees: leans, at: [at, 12.0], lift: 6.0, ..PLAIN };
    let mut p = held_from(way, BAR, &[Face::Top], &[]);
    let mut mill = crate::build::tests::thread_project(None, Default::default()).tools.pop().unwrap();
    mill.cutting = vec![crate::tools::CuttingSettings::new(crate::tools::Material::HARDWOOD, 12000, 96.0, 96.0, 0.315, 1.0)];
    (mill.thread_diameter, mill.pitch, mill.drill_diameter) = (Some(6.0), Some(1.0), Some(5.0));
    p.tools.push(mill);
    (reaching(p), way.part().0 .0)
}

fn reaching(mut p: Project) -> Project {
    p.tools.iter_mut().for_each(|tool| (tool.flute_length, tool.length) = (Some(49.0), Some(75.0)));
    with_a_row_for_the_v_bit(&mut p);
    p
}

/// `part` where `p` has it.
fn at_hand(p: &Project, part: &[Triangle]) -> Parts {
    let placed = &p.design.as_ref().unwrap().models[0];
    Parts::none().with(placed.id, Rc::new(crate::parts::placed(part, placed)))
}

/// The last step of `p` built with `part` at hand.
pub(super) fn made(p: &Project, part: &[Triangle]) -> Result<Built, Vec<String>> {
    build_given(p, &p.steps.last().unwrap().id, Part::Pocket, None, None, &at_hand(p, part))
}

fn task(task: serde_json::Value) -> Task {
    serde_json::from_value(task).unwrap()
}

/// The step `of` makes for a box from `first` along the bar, and for one that ends
/// `second` from its far end, is refused for each chuck, the middle of its `tool` to stay
/// `mm` off; and it is built with the box in the clear.
fn refused_past_the_tips(leans: f64, first: f64, second: f64, tool: &str, mm: &str, of: &dyn Fn(&Project) -> Step) {
    let at = |x: f64| {
        let (p, part) = boxed(x, leans);
        let p = in_second(p.clone(), 0.0);
        (with(&p, vec![of(&p)]), part)
    };
    let (p, part) = at(40.0);
    let built = made(&p, &part).unwrap();
    let name = p.tools.iter().find(|t| t.id == tool).unwrap().name.clone();
    assert_eq!(built.program.tools.iter().map(|t| &t.tool.name).collect::<Vec<_>>(), [&name]);
    for (x, whose) in [(first, "the chuck's jaws"), (LONG - BOX[0] - second, "the second chuck's jaws")] {
        let (p, part) = at(x);
        assert_eq!(made(&p, &part).map(|b| b.warnings).unwrap_err(), [line("", &name, whose, mm)], "{x}");
        let t = crate::timeline::timeline_given(&p, &mut Default::default(), None, &at_hand(&p, &part)).unwrap();
        assert!(t.steps[0].errors == [line("", &name, whose, mm)] && t.files.iter().all(|file| file.built.is_none()));
    }
}

/// How far past the tips the part reaches here.
const PAST: f64 = -3.0;

/// And where all of it lies in the jaws: a chamfer there would be left out, were the bar
/// taken to end at their tips.
const WHOLLY: f64 = -BOX[0] - 5.0;

#[test]
fn a_chamfer() {
    let edge = |p: &Project| p.design.as_ref().unwrap().regions.iter().find(|r| r.feature.as_ref().is_some_and(|f| f.kind == FeatureKind::Edge)).unwrap().id;
    let of = |p: &Project| tied(step("it", vec![edge(p)], task(serde_json::json!({ "type": "chamfer", "width": 0.5, "toolId": "t-vbit" }))));
    for past in [PAST, WHOLLY] {
        refused_past_the_tips(0.0, past, past, "t-vbit", "8", &of);
    }
}

/// The hole's middle outside of the tips and its edge past them, and its middle in the
/// jaws.
#[test]
fn a_thread() {
    let of = |p: &Project| tied(step("it", vec![hole(p)], task(serde_json::json!({ "type": "thread", "diameter": 6.0, "pitch": 1.0, "holesThere": true, "toolId": "t-m4" }))));
    for middle in [0.9, -1.5] {
        refused_past_the_tips(0.0, middle - HOLE[0], middle - (BOX[0] - HOLE[0]), "t-m4", "3.59", &of);
    }
}

#[test]
fn a_contour() {
    for past in [PAST, WHOLLY] {
        refused_past_the_tips(0.0, past, past, "t-endmill", "3.59", &|p| tied(contour("it", shape(p, FeatureKind::Outline), Vec::new())));
    }
}

/// Its top is open to the waste on every side.
#[test]
fn the_open_areas_of_an_outline() {
    refused_past_the_tips(0.0, PAST, PAST, "t-endmill", "3.59", &clearing);
}

pub(super) fn down(shapes: Vec<u32>) -> Step {
    let mut down = tied(pocket("it", shapes[0], 1.0));
    down.region_ids = shapes;
    down.from_model.as_mut().unwrap().to_model = Some(ToModel { allowance: 0.0, start: 0.0, deepest: None });
    down
}

#[test]
fn an_outline_cleared_down_to_the_part() {
    for leans in [0.0, 25.0] {
        refused_past_the_tips(leans, PAST, PAST, "t-endmill", "3.59", &|p| down(vec![shape(p, FeatureKind::Outline)]));
    }
}

#[test]
fn sloped_faces() {
    let of = |p: &Project| {
        let regions = &p.design.as_ref().unwrap().regions;
        down(regions.iter().filter(|r| r.feature.as_ref().is_some_and(|f| f.kind == FeatureKind::Surface)).map(|r| r.id).collect())
    };
    refused_past_the_tips(25.0, PAST, PAST, "t-endmill", "3.59", &of);
}

/// A plate 50 by 30 and 10 high with a pocket in it whose floor is at 3, and a notch in
/// the wall at its low end, 6 wide, from 2 to 10 along it, whose floor is at 6. A second
/// notch in its front wall makes each of them a piece to be picked alone.
fn notched() -> Vec<Triangle> {
    let height = |x: f64, y: f64| match () {
        _ if x > 10.0 && x < 42.0 && y > 8.0 && y < 22.0 => 3.0,
        _ if x > 2.0 && x < 10.0 && y > 11.0 && y < 17.0 => 6.0,
        _ if x > 26.0 && x < 31.0 && y > 3.0 && y < 8.0 => 6.0,
        _ => 10.0,
    };
    let mut part = cap_down(&rect(0.0, 0.0, 50.0, 30.0), 0.0);
    for x in [0.0, 2.0, 10.0, 26.0, 31.0, 42.0, 50.0].windows(2) {
        for y in [0.0, 3.0, 8.0, 11.0, 17.0, 22.0, 30.0].windows(2) {
            part.extend(cap(&rect(x[0], y[0], x[1], y[1]), height((x[0] + x[1]) / 2.0, (y[0] + y[1]) / 2.0)));
        }
    }
    part
}

/// The notch cut alone runs out through its mouth into the floor cleared before it. The
/// notch's end past the tips, it is refused; the floor's own cut is not.
#[test]
fn a_notch_cut_out_through_its_mouth() {
    let part = notched();
    let faces = serde_json::json!([{ "kind": "other", "first": 0, "count": part.len() }]);
    let whole = (part.clone(), crate::holes::parse_faces(&faces.to_string()).unwrap().unwrap());
    // Turned half round in its place its notch looks to the second chuck.
    let at = |x: f64, turn: f64| {
        let placing = PlacedModel { at: [x, 6.0], turn, lift: 15.0, ..flat_placed(&part) };
        let p = bar_with(&whole, crate::parts::sized(&part, &placing), BAR, BarShape::Rectangular, &[Face::Top], &[], Vec::new());
        let p = in_second(reaching(p), 0.0);
        let outline = shape(&p, FeatureKind::Outline);
        let areas = &p.design.as_ref().unwrap().regions.iter().find(|r| r.id == outline).unwrap().feature.as_ref().unwrap().areas;
        let key = |suffix: &str| areas.iter().find(|a| a.key.ends_with(suffix)).unwrap_or_else(|| panic!("{:?}", areas.iter().map(|a| &a.key).collect::<Vec<_>>())).key.clone();
        let of = |id: &str, suffix: &str| {
            let mut step = tied(pocket(id, outline, 1.0));
            step.from_model.as_mut().unwrap().levels = [(outline, vec![key(suffix)])].into();
            step
        };
        let steps = vec![of("floor", "/p@26.00,15.00"), of("notch", "/p@6.00,14.00")];
        with(&p, steps)
    };
    let floor = |p: &Project| Project { steps: p.steps[..1].to_vec(), ..p.clone() };
    // In the clear its cut goes on past the mouth, 10 from the plate's low end.
    let [_, most] = goes(&made(&at(30.0, 0.0), &part).unwrap().gcode);
    assert!(most > 40.0 + 1.0, "{most}");
    for (x, turn, whose) in [(PAST, 0.0, "the chuck's jaws"), (LONG - 50.0 - PAST, 180.0, "the second chuck's jaws")] {
        let p = at(x, turn);
        let name = &p.tools[0].name;
        assert_eq!(made(&p, &part).map(|b| b.warnings).unwrap_err(), [line("", name, whose, "3.59")], "{x}");
        assert!(made(&floor(&p), &part).is_ok());
    }
}
