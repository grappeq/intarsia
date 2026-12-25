//! A pocket down to the part at the size of the module: a bar 200 long and 92
//! across, rectangular or round, with a part in it that fills most of it. At
//! each quarter angle, on the part's outline and held to its curved face, the
//! file is held against the part as it is drawn here by hand, in the file's
//! own numbers; at a slant such a pocket is refused in words.
//!
//! The part is a lumpy log about the axis, 168 long: how far it reaches from
//! its axis hangs on where along it and which way round, and no two sides of
//! it are alike, so that a file cut from another side goes into it.

use std::rc::Rc;

use super::as_written::{cuts_at, ends, read_at, travel};
use super::slant_tied::{tied, with};
use super::no_walls::no_walls;
use super::*;
use crate::build::{build_given, Built, Part};
use crate::gcode::Segment;
use crate::holes::PartFace;
use crate::model::Triangle;
use crate::parts::Parts;
use crate::project::{FeatureKind, FromModel, PlacedModel, ToModel, Up};
use crate::toolpath::P3;
use crate::tools::{CuttingSettings, Material, Tool, ToolKind};
use crate::turn::tests::flat::{bar_with, flat_of, turn_to};
use crate::turn::Face;

const SIZE: [f64; 3] = [200.0, 92.0, 92.0];
/// How much of the bar is in the jaws, and where the part begins along it.
const HELD: f64 = 8.0;
const AT: f64 = 20.0;
const LONG: f64 = 168.0;
/// Down to the axis and no deeper: a bit reaches no further.
const DEEP: f64 = 46.0;
/// What is left on the part.
const LEFT: f64 = 0.3;
/// The mill's radius.
const R: f64 = 3.0;

const EVERY: [(f64, Face); 4] = [(0.0, Face::Top), (90.0, Face::Back), (180.0, Face::Bottom), (270.0, Face::Front)];

/// How far the log reaches from its axis `x` along it, `round` from its front
/// towards its top, as it first lies.
fn reach(x: f64, round: f64) -> f64 {
    35.0 + 4.0 * (x / 13.0).sin() + 3.0 * (round - 0.4).cos() + 2.0 * (3.0 * round + x / 20.0).sin()
}

fn log() -> (Vec<Triangle>, Vec<PartFace>) {
    let (along, about) = (60usize, 96usize);
    let at = |i: usize, j: usize| -> P3 {
        let x = LONG * i as f64 / along as f64;
        let round = std::f64::consts::TAU * (j % about) as f64 / about as f64;
        let r = reach(x, round);
        [x, r * round.cos(), r * round.sin()]
    };
    let mut part: Vec<Triangle> = Vec::new();
    for i in 0..along {
        for j in 0..about {
            part.push([at(i, j), at(i + 1, j), at(i + 1, j + 1)]);
            part.push([at(i, j), at(i + 1, j + 1), at(i, j + 1)]);
        }
    }
    let round = part.len();
    // Wound to look outwards.
    part.iter_mut().for_each(|[_, b, c]| std::mem::swap(b, c));
    for j in 0..about {
        part.push([[0.0; 3], at(0, j + 1), at(0, j)]);
        part.push([[LONG, 0.0, 0.0], at(along, j), at(along, j + 1)]);
    }
    let faces = serde_json::json!([
        { "kind": "bspline", "first": 0, "count": round },
        { "kind": "other", "first": round, "count": part.len() - round },
    ]);
    let faces = crate::holes::parse_faces(&faces.to_string()).unwrap().unwrap();
    (part, faces)
}

/// The least of the part's own file along each axis.
fn low(part: &[Triangle]) -> P3 {
    [0, 1, 2].map(|k| part.iter().flatten().map(|p| p[k]).fold(f64::INFINITY, f64::min))
}

/// An end mill 6 across that reaches down to the axis.
fn mill() -> Tool {
    Tool {
        id: "t-long".into(),
        shank_diameter: 6.0,
        flute_length: Some(50.0),
        length: Some(80.0),
        cutting: vec![CuttingSettings::new(Material::HARDWOOD, 12000, 1200.0, 300.0, 2.7, 2.0)],
        ..Tool::new("6 mm long end mill", ToolKind::FlatEnd, 6.0)
    }
}

/// A bar at the module's limits, on the tailstock, with `part` so that its own
/// `corner` is at its file's 0, its shapes seen from `faces` and `angles`.
fn bar_of(part: &(Vec<Triangle>, Vec<PartFace>), at: P3, shape: BarShape, faces: &[Face], angles: &[f64]) -> (Project, Parts) {
    let from = low(&part.0);
    let placing = PlacedModel {
        id: 1,
        fingerprint: "5".repeat(64),
        name: "large.step".into(),
        body: None,
        up: Up::PlusZ,
        tilt: None,
        scale: 1.0,
        turn: 0.0,
        at: [at[0] + from[0], at[1] + from[1]],
        lift: at[2] + from[2],
        size: [1.0; 3],
    };
    let placed = crate::parts::sized(&part.0, &placing);
    let at_hand = Parts::none().with(1, Rc::new(crate::parts::placed(&part.0, &placed)));
    let mut p = bar_with(part, placed, SIZE, shape, faces, angles, Vec::new());
    p.base.held = Held::Axis(Bar { shape, in_chuck: Some(HELD), tailstock: true, ..Bar::default() });
    p.machine.axis = Some(MachineAxis { chuck_diameter: Some(50.0), axis_below_top: Some(140.0), back_y: Some(-20.0), ..MachineAxis::default() });
    p.tools.push(mill());
    p.validate().unwrap();
    (p, at_hand)
}

/// The log in its bar, its axis the bar's.
fn logged(shape: BarShape, faces: &[Face], angles: &[f64]) -> (Project, Parts) {
    bar_of(&log(), [AT, SIZE[1] / 2.0, SIZE[2] / 2.0], shape, faces, angles)
}

/// The shapes of `kind` in the drawing.
fn shapes(p: &Project, kind: FeatureKind) -> Vec<u32> {
    let its: Vec<u32> = p.design.as_ref().unwrap().regions.iter().filter(|r| r.feature.as_ref().is_some_and(|f| f.kind == kind)).map(|r| r.id).collect();
    assert!(!its.is_empty(), "{kind:?}");
    its
}

/// A pocket down to the part on `shapes`, 8 mm of waste round an outline.
fn down(id: &str, shapes: Vec<u32>) -> Step {
    let mut step = tied(pocket(id, 0, 1.0));
    step.region_ids = shapes;
    let Task::Pocket { clearing_tool_ids, .. } = &mut step.task else { panic!() };
    *clearing_tool_ids = vec!["t-long".into()];
    step.from_model = Some(FromModel { margin: 8.0, to_model: Some(ToModel { allowance: LEFT, start: 0.0, deepest: Some(DEEP) }), ..FromModel::default() });
    step
}

fn made(p: &Project, id: &str, parts: &Parts) -> Result<Built, Vec<String>> {
    build_given(p, id, Part::Pocket, None, None, parts)
}

/// A place of a file with the bar at `degrees`, in the bar as it first lay:
/// from its end in the chuck, and from the axis.
fn first_lay([x, y, z]: P3, degrees: f64) -> P3 {
    let (s, c) = degrees.to_radians().sin_cos();
    [x - 44.0 + HELD, y * c + z * s, z * c - y * s]
}

/// The mill, standing where the cuts take it, is nowhere in the part: how deep
/// a place of the bar as it first lay is in it is `inside`, below 0 out of it.
/// Over the ways of the file the nearest it comes, as it is left on the part.
fn kept_off(cuts: &[Segment], degrees: f64, inside: &dyn Fn(P3) -> f64, what: &str) -> f64 {
    let mut nearest = f64::NEG_INFINITY;
    // Every fifth move, both its ends and its middle, the mill's end and 1
    // and 4 up it.
    for s in cuts.iter().step_by(5) {
        for t in [0.0, 0.5, 1.0] {
            let at = [0, 1, 2].map(|k| s.from[k] + t * (s.to[k] - s.from[k]));
            for (r, n) in [(0.0, 1), (R / 2.0, 8), (R, 24)] {
                for k in 0..n {
                    let (sin, cos) = (std::f64::consts::TAU * f64::from(k) / f64::from(n)).sin_cos();
                    for up in [0.0, 1.0, 4.0] {
                        let deep = inside(first_lay([at[0] + r * cos, at[1] + r * sin, at[2] + up], degrees));
                        assert!(deep < 0.0, "{what}: {deep} into the part at {at:?}, line {}", s.line);
                        nearest = nearest.max(deep);
                    }
                }
            }
        }
    }
    nearest
}

/// How deep in the log a place of the bar is.
fn in_the_log([x, y, z]: P3) -> f64 {
    let x = x - AT;
    if !(0.0..=LONG).contains(&x) {
        return f64::NEG_INFINITY;
    }
    reach(x, z.atan2(y)) - y.hypot(z)
}

/// The file of the pocket `id`, held against what it is to be, and its cuts.
fn held(p: &Project, parts: &Parts, shape: BarShape, degrees: f64, inside: &dyn Fn(P3) -> f64, what: &str) -> Vec<Segment> {
    let built = made(p, "down", parts).unwrap_or_else(|why| panic!("{what}: {why:?}"));
    let across = if shape == BarShape::Round { 92.0 } else { 92f64.hypot(92.0) };
    let cuts = cuts_at(&built, degrees, travel(across, 5.0), what);
    let near = kept_off(&cuts, degrees, inside, what);
    // It is left on the part, and no more somewhere.
    assert!(near > -LEFT - 0.05 && near < -LEFT + 0.05, "{what}: {near}");
    // From 2 mm in under the bar's top, down to the axis and no lower.
    let [lowest, _] = ends(&cuts, 2);
    assert!(lowest >= -1e-9, "{what}: {lowest}");
    // The jaws' face is at 44 and the tailstock at 236: 2 mm are kept off both.
    let [first, last] = ends(&cuts, 0);
    assert!(first - R >= 46.0 - 1e-6 && last + R <= 234.0 + 1e-6, "{what}: {first} {last}");
    assert!(built.gcode.lines().count() > 1500, "{what}");
    assert_eq!(built.gcode, made(p, "down", parts).unwrap().gcode, "{what}");
    cuts
}

/// On the log's outline, all of the way round it down to the axis.
fn on_the_outline(shape: BarShape, (degrees, face): (f64, Face)) {
    let (p, parts) = logged(shape, &[face], &[]);
    let p = with(&p, vec![turn_to("t", degrees), down("down", shapes(&p, FeatureKind::Outline))]);
    let cuts = held(&p, &parts, shape, degrees, &in_the_log, &format!("{shape:?} {degrees}"));
    assert!(ends(&cuts, 2)[0].abs() < 1e-6);
    // Over all of the log, both ways along and across.
    let ([x0, x1], [y0, y1]) = (ends(&cuts, 0), ends(&cuts, 1));
    assert!(x0 < 51.1 && x1 > 228.9 && y0 < -38.0 && y1 > 38.0, "{x0} {x1} {y0} {y1}");
}

#[test]
fn a_large_part_is_cleared_down_to_in_a_rectangular_bar_at_0() {
    on_the_outline(BarShape::Rectangular, EVERY[0]);
}

#[test]
fn a_large_part_is_cleared_down_to_in_a_rectangular_bar_at_90() {
    on_the_outline(BarShape::Rectangular, EVERY[1]);
}

#[test]
fn a_large_part_is_cleared_down_to_in_a_rectangular_bar_at_180() {
    on_the_outline(BarShape::Rectangular, EVERY[2]);
}

#[test]
fn a_large_part_is_cleared_down_to_in_a_rectangular_bar_at_270() {
    on_the_outline(BarShape::Rectangular, EVERY[3]);
}

#[test]
fn a_large_part_is_cleared_down_to_in_a_round_bar_at_0() {
    on_the_outline(BarShape::Round, EVERY[0]);
}

#[test]
fn a_large_part_is_cleared_down_to_in_a_round_bar_at_90() {
    on_the_outline(BarShape::Round, EVERY[1]);
}

#[test]
fn a_large_part_is_cleared_down_to_in_a_round_bar_at_180() {
    on_the_outline(BarShape::Round, EVERY[2]);
}

#[test]
fn a_large_part_is_cleared_down_to_in_a_round_bar_at_270() {
    on_the_outline(BarShape::Round, EVERY[3]);
}

/// A box with a hole in its top, the top leaning by 25 degrees, and how deep
/// in it a place of the bar is. Held to its sloped faces the pocket stays
/// beside and over them.
const LEANING: [f64; 3] = [140.0, 44.0, 30.0];
const LEANS: f64 = 25.0;

fn held_to_the_slopes(shape: BarShape, (degrees, face): (f64, Face)) {
    // Seen from `face` its top leans, on every side the same way.
    let part = flat_of(LEANING, [40.0, 20.0, 7.0, 12.0], degrees + LEANS);
    let from = low(&part.0);
    let most = [1, 2].map(|k| part.0.iter().flatten().map(|p| p[k]).fold(f64::NEG_INFINITY, f64::max));
    // Its box in the middle of the bar, 2 off it across.
    let at = [30.0, 48.0 - (from[1] + most[0]) / 2.0, 46.0 - (from[2] + most[1]) / 2.0];
    let (p, parts) = bar_of(&part, at, shape, &[face], &[]);
    let p = with(&p, vec![turn_to("t", degrees), down("down", shapes(&p, FeatureKind::Surface))]);
    let (s, c) = (degrees + LEANS).to_radians().sin_cos();
    let inside = |[x, y, z]: P3| {
        let (x, y, z) = (x - at[0], y + SIZE[1] / 2.0 - at[1], z + SIZE[2] / 2.0 - at[2]);
        let (y, z) = (y * c - z * s, y * s + z * c);
        let of_the_box = x.min(LEANING[0] - x).min(y).min(LEANING[1] - y).min(z).min(LEANING[2] - z);
        // Out of the box by the hole too, where it is over its floor.
        if z > LEANING[2] - 12.0 { of_the_box.min((x - 40.0).hypot(y - 20.0) - 7.0) } else { of_the_box }
    };
    held(&p, &parts, shape, degrees, &inside, &format!("leaning {shape:?} {degrees}"));
}

#[test]
fn a_pocket_held_to_a_large_parts_slopes_keeps_off_them() {
    held_to_the_slopes(BarShape::Rectangular, EVERY[0]);
    held_to_the_slopes(BarShape::Rectangular, EVERY[3]);
}

#[test]
fn a_pocket_held_to_a_large_parts_slopes_keeps_off_them_in_a_round_bar() {
    held_to_the_slopes(BarShape::Round, EVERY[1]);
    held_to_the_slopes(BarShape::Round, EVERY[2]);
}

/// The part's outline cut from 0 and from 180 in one file.
#[test]
fn a_large_part_cut_from_two_sides_is_one_file_that_turns_between() {
    let (p, parts) = logged(BarShape::Rectangular, &[Face::Top, Face::Bottom], &[]);
    let [top, under] = shapes(&p, FeatureKind::Outline)[..] else { panic!() };
    let p = with(&p, vec![down("top", vec![top]), turn_to("t", 180.0), down("under", vec![under])]);
    let ids = ["top", "under"].map(String::from);
    let file = |p: &Project| crate::timeline::export_given(p, &ids, &mut crate::timeline::Cache::default(), &parts).unwrap();
    let built = file(&p);
    let cuts = read_at(&built.gcode, &[0.0, 180.0], travel(92f64.hypot(92.0), 5.0), "both");
    let turned = built.gcode.lines().position(|line| line == "G0 A180.000").unwrap() as u32 + 1;
    let (over, under): (Vec<Segment>, Vec<Segment>) = cuts.into_iter().partition(|s| s.line < turned);
    for (cuts, degrees) in [(over, 0.0), (under, 180.0)] {
        assert!(ends(&cuts, 2)[0].abs() < 1e-6);
        kept_off(&cuts, degrees, &in_the_log, "both");
    }
    assert_eq!(built.gcode, file(&p).gcode);
}

/// The one line that `p` with `change` made to it is refused for.
fn refused(p: &Project, parts: &Parts, change: &dyn Fn(&mut Project)) -> String {
    let mut p = p.clone();
    change(&mut p);
    p.validate().unwrap();
    let why = made(&p, "down", parts).map(|b| b.gcode.len()).unwrap_err();
    let [why] = why.as_slice() else { panic!("{why:?}") };
    why.clone()
}

/// Nearer the chuck or the tailstock, with a bit too short, and with the axis
/// too near the top of Z, the same pocket says which it is. The collet over a
/// bit too short is found by the simulation, as on the bed.
fn refused_for_what_is_in_its_way(shape: BarShape) {
    let (p, parts) = logged(shape, &[Face::Top], &[]);
    let p = with(&p, vec![down("down", shapes(&p, FeatureKind::Outline))]);
    assert!(made(&p, "down", &parts).is_ok());
    near_what_holds_it(shape, &p, &parts);
    let bit = |flutes: f64, long: f64| {
        move |p: &mut Project| {
            let mill = p.tools.last_mut().unwrap();
            (mill.flute_length, mill.length) = (Some(flutes), Some(long));
        }
    };
    assert_eq!(refused(&p, &parts, &bit(40.0, 80.0)), "The cut goes 46 mm deep, but the cutting edges of \"6 mm long end mill\" are only 40 mm long.");
    let mut short = p.clone();
    bit(46.0, 46.5)(&mut short);
    let seen = crate::build::preview_given(&short, "down", Part::Pocket, &parts).unwrap();
    let said: Vec<&str> = seen.problems.iter().map(|p| p.message.as_str()).collect();
    assert_eq!(said, ["\"6 mm long end mill\" must stick out 47 mm to keep the collet off the bar, but it is 46.5 mm long."], "{shape:?}");
    assert!(!seen.built.stick_out[0].fits);
    // The tip is lifted 5 mm over the furthest of the bar as it turns, and its
    // 50 mm of cutting edges stay out of the collet.
    let furthest = if shape == BarShape::Round { 46.0 } else { 46f64.hypot(46.0) };
    let low = |mm: f64| move |p: &mut Project| p.machine.axis.as_mut().unwrap().axis_below_top = Some(mm);
    let mut enough = p.clone();
    low(furthest + 5.0 + 50.1)(&mut enough);
    assert!(made(&enough, "down", &parts).is_ok(), "{shape:?}");
    let why = refused(&p, &parts, &low(furthest + 5.0 + 49.5));
    assert!(why.starts_with("\"6 mm long end mill\" must stick out at least 50 mm to keep its cutting edges out of the collet, and at most 49."), "{why}");
    assert!(why.ends_with("over the 4th axis, clear of the bar as it turns, with Z fully up."), "{why}");
    let why = refused(&p, &parts, &low(furthest + 4.0));
    assert!(why.starts_with("With Z fully up the flat bottom of the collet is ") && why.ends_with(" mm over it, clear of the bar as it turns."), "{why}");
    let why = refused(&p, &parts, &low(furthest - 0.5));
    assert!(why.starts_with("The bar is too tall for the Carvera Air: as it turns it reaches "), "{why}");
}

/// The pocket brought to what holds the bar, by the checks that stand behind
/// the walls.
fn near_what_holds_it(shape: BarShape, p: &Project, parts: &Parts) {
    let _open = no_walls();
    let held = |mm: f64, chuck: Option<f64>| {
        move |p: &mut Project| {
            p.base.held.bar_mut().unwrap().in_chuck = Some(mm);
            p.machine.axis.as_mut().unwrap().chuck_diameter = chuck;
        }
    };
    // It comes to 4 mm from the jaws with 8 mm held, and to 1 mm with 11, but
    // only further from the axis than jaws 50 across are: those of 90 it nears.
    assert!(made(p, "down", parts).is_ok());
    for (change, why) in [
        (held(13.0, Some(50.0)), "\"6 mm long end mill\" would cut the 13 mm of the bar that the chuck's jaws hold, and no step may cut there."),
        (held(11.0, Some(90.0)), "\"6 mm long end mill\" passes 0.9 mm from the chuck's jaws, and 2 mm are kept off them."),
        (held(13.0, Some(90.0)), "\"6 mm long end mill\" would hit the chuck's jaws: 2 mm are kept off them."),
    ] {
        assert_eq!(refused(p, parts, &change), why, "{shape:?}");
    }
    for (by, why) in [(3.0, "passes 0.9 mm from the tailstock, and 2 mm are kept off it."), (8.0, "would hit the tailstock: 2 mm are kept off it.")] {
        let (p, parts) = bar_of(&log(), [AT + by, SIZE[1] / 2.0, SIZE[2] / 2.0], shape, &[Face::Top], &[]);
        let p = with(&p, vec![down("down", shapes(&p, FeatureKind::Outline))]);
        assert_eq!(refused(&p, &parts, &|_| {}), format!("\"6 mm long end mill\" {why}"), "{shape:?}");
    }
}

#[test]
fn a_pocket_down_to_a_large_part_is_refused_for_what_is_in_its_way_in_a_rectangular_bar() {
    refused_for_what_is_in_its_way(BarShape::Rectangular);
}

#[test]
fn a_pocket_down_to_a_large_part_is_refused_for_what_is_in_its_way_in_a_round_bar() {
    refused_for_what_is_in_its_way(BarShape::Round);
}

/// At a slant the step says it is not built there and what is.
#[test]
fn a_pocket_down_to_a_large_part_is_refused_in_words_at_a_slant() {
    for shape in [BarShape::Rectangular, BarShape::Round] {
        for degrees in [30.0, 112.5, 200.0] {
            let (p, parts) = logged(shape, &[], &[degrees]);
            for kind in [FeatureKind::Outline, FeatureKind::Surface] {
                let p = with(&p, vec![turn_to("t", degrees), down("down", shapes(&p, kind))]);
                assert_eq!(
                    made(&p, "down", &parts).map(|b| b.gcode.len()).unwrap_err(),
                    [format!("A pocket down to the part is not built yet with the bar turned to {degrees}°: a drilling and a pocket of its flat areas are. Use one of those, or cut it with the bar at 0°, 90°, 180° or 270°.")]
                );
            }
        }
    }
}
