//! A drilling and a pocket on a part's shapes with the bar at a slant: where
//! they cut and how deep, in the file's own numbers, against the part as the
//! bar then lies, worked out by hand from how it was placed; and what is
//! refused there. The part and the bar are `turn::tests::flat`'s: a box 40 by
//! 18 by 10 with a hole 5 across and 6.5 deep in its top, the top looking the
//! way that turning the bar to an angle brings up, in a bar 120 long, 44 deep
//! and 30 thick, or a round one 44 across.

use super::slant::facing;
use super::*;
use crate::build::{build, Built, Part};
use crate::gcode::{interpret_on_axis, Segment};
use crate::holes::PartFace;
use crate::model::Triangle;
use crate::project::{FeatureKind, FromModel, HoleEnd, PlacedModel, ToModel, Up};
use crate::tools::{Tool, ToolKind};
use crate::turn::tests::flat::{bar_with, flat_part, flat_placed, turn_to, BAR, BOX, HOLE};
use crate::turn::{as_it_lies, refusals, Face};

/// A round bar 44 across.
pub(super) const ROUND: [f64; 3] = [120.0, 44.0, 44.0];

/// How the part is placed: the flat brought up at `degrees`, its file standing
/// with `up` up and turned by `turn` in its place, so that it lies in the bar
/// as the part of `flat` does however its file has it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Way {
    pub degrees: f64,
    pub up: Up,
    pub turn: f64,
    pub at: [f64; 2],
    pub lift: f64,
}

/// As `flat` places it: 9 across, where the bar's middle is at 22, and 5 up.
pub(super) const PLAIN: Way = Way { degrees: 30.0, up: Up::PlusZ, turn: 0.0, at: [20.0, 9.0], lift: 5.0 };

type P3 = [f64; 3];

fn spun([x, y, z]: P3, degrees: f64) -> P3 {
    let (s, c) = degrees.to_radians().sin_cos();
    [x * c - y * s, x * s + y * c, z]
}

impl Way {
    /// The part's file and its placing.
    pub(super) fn part(self) -> ((Vec<Triangle>, Vec<PartFace>), PlacedModel) {
        let (part, faces) = flat_part(self.degrees);
        let way = |p: P3| self.up.unstand(spun(p, -self.turn));
        let part: Vec<Triangle> = part.iter().map(|t| t.map(way)).collect();
        let faces = faces.into_iter().map(|f| PartFace { normal: f.normal.map(way), axis: f.axis.map(way), at: f.at.map(way), ..f }).collect();
        let placing = PlacedModel { up: self.up, turn: self.turn, at: self.at, lift: self.lift, ..flat_placed(&part) };
        let placed = crate::parts::sized(&part, &placing);
        ((part, faces), placed)
    }

    /// By hand: where the point `p` of the box, before it was tilted, is in a
    /// file of the bar turned to the angle that brings its top up. X from X0,
    /// 34 mm nearer the chuck than the bar's end (its jaws' face is 44 from
    /// X0, and they hold 10); Y and Z from the axis.
    ///
    /// Tilted, the part stands in the box round it as its file has it, which
    /// turned back in its place has its nearest corner at `at` and its bottom
    /// `lift` up. The bar then turns all of it about its middle.
    pub(super) fn in_the_file(self, p: P3, [_, deep, thick]: P3) -> P3 {
        let (s, c) = self.degrees.to_radians().sin_cos();
        let tilted = |[x, y, z]: P3| [x, c * y + s * z, c * z - s * y];
        let stood = |p: P3| spun(tilted(p), -self.turn);
        let ends = |k: usize| [0.0, BOX[k]];
        let corners: Vec<P3> = ends(0).into_iter().flat_map(|x| ends(1).into_iter().flat_map(move |y| ends(2).map(|z| [x, y, z]))).map(stood).collect();
        let least = |ps: &[P3], k: usize| ps.iter().map(|p| p[k]).fold(f64::INFINITY, f64::min);
        let most = |ps: &[P3], k: usize| ps.iter().map(|p| p[k]).fold(f64::NEG_INFINITY, f64::max);
        let low = [0, 1, 2].map(|k| least(&corners, k));
        let (w, d) = (most(&corners, 0) - low[0], most(&corners, 1) - low[1]);
        let round = [[0.0, 0.0, 0.0], [w, 0.0, 0.0], [w, d, 0.0], [0.0, d, 0.0]].map(|p| spun(p, self.turn));
        let q = stood(p);
        let q = spun([q[0] - low[0], q[1] - low[1], q[2] - low[2]], self.turn);
        let (x, y, z) = (q[0] - least(&round, 0) + self.at[0], q[1] - least(&round, 1) + self.at[1], q[2] + self.lift);
        let (y, z) = (y - deep / 2.0, z - thick / 2.0);
        [x + 44.0, y * c - z * s, y * s + z * c]
    }
}

/// The ways the part is placed in the tests: as `flat` has it; turned by 23 in
/// its place; with another side of its file up; both; and at other angles.
pub(super) fn ways() -> [Way; 6] {
    [
        PLAIN,
        Way { turn: 23.0, at: [18.0, -4.0], ..PLAIN },
        Way { up: Up::MinusX, lift: 3.0, ..PLAIN },
        Way { up: Up::PlusY, turn: -109.0, at: [22.0, -5.0], lift: 6.5, ..PLAIN },
        Way { degrees: 300.0, at: [21.0, 15.0], lift: 2.0, ..PLAIN },
        Way { degrees: 337.5, up: Up::MinusZ, turn: 180.0, at: [30.0, 12.0], lift: 7.0 },
    ]
}

/// The part brought up between 90 and 180, and between 180 and 270: turned in
/// its place and on another side of its file too.
fn further_ways() -> [Way; 4] {
    [
        Way { degrees: 120.0, at: [21.0, 12.0], lift: 4.0, ..PLAIN },
        Way { degrees: 120.0, up: Up::PlusY, turn: 180.0, at: [30.0, 15.0], lift: 6.0 },
        Way { degrees: 210.0, at: [20.0, 14.0], lift: 8.0, ..PLAIN },
        Way { degrees: 210.0, up: Up::PlusX, turn: 23.0, at: [18.0, 2.0], lift: 3.0 },
    ]
}

/// The bar with the part in it as `way` says and its shapes seen from its
/// angle, with an end mill 5 across, as wide as the hole, beside the others, and
/// edges long enough to get down to it.
pub(super) fn held(way: Way, size: P3) -> Project {
    held_from(way, size, &[], &[way.degrees])
}

/// As [`held`], the part's shapes seen from `faces` and from `angles`.
pub(super) fn held_from(way: Way, size: P3, faces: &[Face], angles: &[f64]) -> Project {
    let (part, placed) = way.part();
    let shape = if size == ROUND { BarShape::Round } else { BarShape::Rectangular };
    let mut p = bar_with(&part, placed, size, shape, faces, angles, Vec::new());
    let mill = p.tools.iter_mut().find(|t| t.id == "t-endmill").unwrap();
    (mill.flute_length, mill.length) = (Some(40.0), Some(70.0));
    let cutting = mill.cutting.clone();
    p.tools.push(Tool { id: "t-5".into(), cutting, flute_length: Some(40.0), length: Some(50.0), ..Tool::new("Ø5 End mill", ToolKind::FlatEnd, 5.0) });
    p
}

/// The one shape of `kind` of the bar's part.
pub(super) fn shape(p: &Project, kind: FeatureKind) -> u32 {
    let its: Vec<u32> = p.design.as_ref().unwrap().regions.iter().filter(|r| r.feature.as_ref().is_some_and(|f| f.kind == kind)).map(|r| r.id).collect();
    let [one] = its.as_slice() else { panic!("{kind:?}: {its:?}") };
    *one
}

/// The one round hole of the bar's part.
pub(super) fn hole(p: &Project) -> u32 {
    let its: Vec<u32> = p.design.as_ref().unwrap().regions.iter().filter(|r| r.feature.as_ref().is_some_and(|f| f.hole.is_some())).map(|r| r.id).collect();
    let [one] = its.as_slice() else { panic!("{its:?}") };
    *one
}

pub(super) fn tied(mut step: Step) -> Step {
    step.from_model = Some(FromModel::default());
    step
}

/// The part's hole drilled with the end mill as wide as it. Its own typed
/// numbers would drill 1 deep.
pub(super) fn drilling(p: &Project) -> Step {
    let task = serde_json::json!({ "type": "drill", "depth": 1.0, "toolId": "t-5" });
    tied(step("drill", vec![hole(p)], serde_json::from_value(task).unwrap()))
}

/// The material above the part's flat cleared: a pocket on its outline.
pub(super) fn clearing(p: &Project) -> Step {
    tied(pocket("clear", shape(p, FeatureKind::Outline), 1.0))
}

/// `p` with these steps.
pub(super) fn with(p: &Project, steps: Vec<Step>) -> Project {
    let p = Project { steps, ..p.clone() };
    p.validate().unwrap();
    p
}

/// The step `id` built.
pub(super) fn made(p: &Project, id: &str) -> Built {
    build(p, id, Part::Pocket).unwrap_or_else(|why| panic!("{id}: {why:?}"))
}

/// The cutting moves of a file in its own numbers, all of them made with the
/// bar at `degrees`, said by the file before the first of them.
pub(super) fn cut_at(gcode: &str, degrees: f64) -> Vec<Segment> {
    let read = interpret_on_axis(gcode, [0.0; 3], super::back_first::height_of(gcode)).unwrap();
    let cuts: Vec<Segment> = read.segments.iter().filter(|s| !s.rapid).cloned().collect();
    let first = cuts.first().unwrap().line;
    assert!(read.turns.first().unwrap().line < first && read.turns.iter().all(|t| (t.a - degrees).abs() < 1e-9), "{:?}", read.turns);
    cuts
}

pub(super) fn lowest(cuts: &[Segment]) -> f64 {
    cuts.iter().flat_map(|s| [s.from[2], s.to[2]]).fold(f64::INFINITY, f64::min)
}

/// Every cutting move is straight down over `at`, to its height and no lower.
pub(super) fn drills(cuts: &[Segment], at: P3, what: &str) {
    assert!(cuts.iter().flat_map(|s| [s.from, s.to]).all(|p| (p[0] - at[0]).abs() < 2e-3 && (p[1] - at[1]).abs() < 2e-3), "{what}: {at:?} {cuts:?}");
    assert!((lowest(cuts) - at[2]).abs() < 2e-3, "{what}: {} against {}", lowest(cuts), at[2]);
}

pub(super) const FLOOR: P3 = [HOLE[0], HOLE[1], BOX[2] - HOLE[3]];

/// By hand, at 30 on the rectangular bar, with c = cos 30: the box's corner
/// is 13 in front of the middle and 1 under it, at -13c + 0.5 across and
/// -6.5 - c up. The hole is 13, 7 on from there, its floor 3.5 up. X is 20 +
/// 13 and the 44 the jaws' tips are from X0.
#[test]
fn the_hand_worked_place_of_the_hole() {
    let c = 0.75f64.sqrt();
    let got = PLAIN.in_the_file(FLOOR, BAR);
    for (got, want) in got.into_iter().zip([77.0, -13.0 * c + 7.5, -3.0 - c]) {
        assert!((got - want).abs() < 1e-9, "{got} {want}");
    }
    assert!((got[1] + 3.758).abs() < 1e-3 && (got[2] + 3.866).abs() < 1e-3);
}

/// The one that guards a wrong cut: the hole is drilled where it is and to its
/// floor, however the part is placed, on a rectangular bar and on a round one.
#[test]
fn a_drilling_at_a_slant_is_at_the_holes_place_and_to_its_floor() {
    drilled(&ways());
}

#[test]
fn a_drilling_between_90_and_270_is_at_the_holes_place_and_to_its_floor() {
    drilled(&further_ways());
}

fn drilled(ways: &[Way]) {
    for size in [BAR, ROUND] {
        for &way in ways {
            // In the middle of the round bar's height as of the other's.
            let way = Way { lift: way.lift + (size[2] - BAR[2]) / 2.0 + 0.25, ..way };
            let p = held(way, size);
            let id = hole(&p);
            let found = p.design.as_ref().unwrap().regions.iter().find(|r| r.id == id).unwrap();
            let feature = found.feature.as_ref().unwrap();
            assert!(feature.key.starts_with(&format!("a{}:", way.degrees)) && feature.hole.unwrap().end == HoleEnd::Flat, "{}", feature.key);
            let p = with(&p, vec![turn_to("t", way.degrees), drilling(&p)]);
            assert_eq!(refusals(&p, 1), Vec::<String>::new(), "{way:?}");
            let built = made(&p, "drill");
            drills(&cut_at(&built.gcode, way.degrees), way.in_the_file(FLOOR, size), &format!("{way:?}"));
            assert_eq!(built.gcode, made(&p, "drill").gcode);
        }
    }
}

/// The hole pocketed, wider than its end mill: within its wall, 2.5 from its
/// middle, reaching it on every side, and to its floor.
#[test]
fn a_pocket_at_a_slant_clears_the_hole_to_its_wall_and_its_floor() {
    pocketed(&ways());
}

#[test]
fn a_pocket_between_90_and_270_clears_the_hole_to_its_wall_and_its_floor() {
    pocketed(&further_ways());
}

fn pocketed(ways: &[Way]) {
    for size in [BAR, ROUND] {
        for &way in ways {
            let p = held(way, size);
            let p = with(&p, vec![turn_to("t", way.degrees), tied(pocket("p", hole(&p), 1.0))]);
            let built = made(&p, "p");
            let cuts = cut_at(&built.gcode, way.degrees);
            let at = way.in_the_file(FLOOR, size);
            assert!((lowest(&cuts) - at[2]).abs() < 2e-3, "{way:?}: {} {at:?}", lowest(&cuts));
            let reach = 3.175 / 2.0;
            let off = |k: usize, sign: f64| cuts.iter().map(|s| sign * (s.to[k] - at[k])).fold(f64::NEG_INFINITY, f64::max) + reach;
            for side in [off(0, 1.0), off(0, -1.0), off(1, 1.0), off(1, -1.0)] {
                assert!(side <= 2.5 + 2e-3 && side > 2.4, "{way:?}: {side}");
            }
            assert_eq!(built.gcode, made(&p, "p").gcode);
        }
    }
}

/// A pocket on the part's outline takes the material above the flat down to
/// it: over all of the flat, as the box's corners say, and no lower.
#[test]
fn a_pocket_at_a_slant_clears_down_to_the_flat() {
    cleared(&ways());
}

#[test]
fn a_pocket_between_90_and_270_clears_down_to_the_flat() {
    cleared(&further_ways());
}

fn cleared(ways: &[Way]) {
    for size in [BAR, ROUND] {
        for &way in ways {
            let p = held(way, size);
            let mut clear = clearing(&p);
            clear.from_model.as_mut().unwrap().margin = 0.0;
            let p = with(&p, vec![turn_to("t", way.degrees), clear]);
            let cuts = cut_at(&made(&p, "clear").gcode, way.degrees);
            let corners = [way.in_the_file([0.0, 0.0, BOX[2]], size), way.in_the_file([BOX[0], BOX[1], BOX[2]], size)];
            // The hole's floor is a level of the outline too, or a shape of
            // its own: nothing is cut under the lower of the two.
            let hole = way.in_the_file(FLOOR, size);
            for s in &cuts {
                for p in [s.from, s.to] {
                    let in_the_hole = (p[0] - hole[0]).hypot(p[1] - hole[1]) <= 2.5 - 3.175 / 2.0 + 2e-3;
                    assert!(p[2] >= corners[0][2] - 2e-3 || (in_the_hole && p[2] >= hole[2] - 2e-3), "{way:?}: {p:?} {corners:?}");
                }
            }
            let level: Vec<P3> = cuts.iter().map(|s| s.to).filter(|p| (p[2] - corners[0][2]).abs() < 2e-3).collect();
            for k in 0..2 {
                let (low, high) = (corners[0][k].min(corners[1][k]), corners[0][k].max(corners[1][k]));
                let (least, most) = (level.iter().map(|p| p[k]).fold(f64::INFINITY, f64::min), level.iter().map(|p| p[k]).fold(f64::NEG_INFINITY, f64::max));
                assert!(least >= low - 2e-3 && most <= high + 2e-3, "{way:?}: {least} {most} in {low} {high}");
                assert!(least <= low + 1.6 && most >= high - 1.6, "{way:?}: {least} {most} in {low} {high}");
            }
        }
    }
}

/// The project as the bar lies holds the angle's shapes alone, where they were
/// found, and the part as large as its outline there: the flat's 40 by 18, its
/// top corner 14.5 + 14c up and its bottom 4.5 + 14c.
#[test]
fn the_part_is_laid_as_it_stands_at_the_slant() {
    let p = held(PLAIN, BAR);
    let (part, placed) = PLAIN.part();
    let every = bar_with(&part, placed, BAR, BarShape::Rectangular, &[Face::Top, Face::Back], &[30.0, 45.0], Vec::new());
    let every = with(&every, vec![turn_to("t", 30.0), facing("f", 1.0)]);
    let lying = as_it_lies(&every, 1);
    let design = lying.design.as_ref().unwrap();
    let shapes = |p: &crate::project::Design| p.regions.iter().map(|r| (r.outer.clone(), r.feature.clone())).collect::<Vec<_>>();
    assert_eq!(shapes(design), shapes(p.design.as_ref().unwrap()));
    let c = 0.75f64.sqrt();
    let placed = &design.models[0];
    let near = |got: f64, want: f64| assert!((got - want).abs() < 1e-3, "{got} {want}");
    near(placed.at[0], 20.0);
    near(placed.at[1], 9.0 * c + 8.0);
    near(placed.lift, 4.5 + 14.0 * c);
    near(placed.size[0], 40.0);
    near(placed.size[1], 18.0);
    assert!(placed.lift + placed.size[2] >= 14.5 + 14.0 * c && placed.lift + placed.size[2] <= lying.base.thickness);
}

/// The bar anywhere but at the shape's own angle: refused, naming where its
/// shapes are seen from, and no file.
#[test]
fn a_drilling_of_30_degrees_is_refused_wherever_else_the_bar_is() {
    let p = held(PLAIN, BAR);
    let said = |at: &str, instead: &str| format!("Its shapes are the part's seen with the bar turned to 30°, and here the bar is turned to {at}: choose the part's shapes seen {instead}, or move the step.");
    let alone = with(&p, vec![drilling(&p)]);
    assert_eq!(build(&alone, "drill", Part::Pocket).unwrap_err(), [said("0°", "from the face first up")]);
    for (degrees, at, instead) in [
        (0.0, "0°", "from the face first up"),
        (90.0, "90°", "from the back face"),
        (210.0, "210°", "with the bar turned to 210°"),
        (45.0, "45°", "with the bar turned to 45°"),
        (30.001, "30.001°", "with the bar turned to 30.001°"),
    ] {
        let p = with(&p, vec![turn_to("t", degrees), drilling(&p)]);
        assert_eq!(build(&p, "drill", Part::Pocket).unwrap_err(), [said(at, instead)], "{degrees}");
        let t = crate::timeline::timeline(&p).unwrap();
        assert!(t.steps[1].errors == [said(at, instead)] && t.files.iter().all(|f| f.built.is_none()));
    }
}

/// The kinds of step not built at a slant say so and what to do, each with no
/// file, on the part's shapes of the very angle.
#[test]
fn what_is_not_built_on_a_parts_shapes_at_a_slant_says_so() {
    let p = held(PLAIN, BAR);
    let (hole, outline) = (hole(&p), shape(&p, FeatureKind::Outline));
    let task = |task: serde_json::Value| -> Task { serde_json::from_value(task).unwrap() };
    let contour = tied(crate::turn::tests::contour("s", outline, Vec::new()));
    let chamfer = tied(step("s", vec![outline], task(serde_json::json!({ "type": "chamfer", "width": 0.5, "toolId": "t-vbit" }))));
    let thread = tied(step("s", vec![hole], task(serde_json::json!({ "type": "thread", "diameter": 6.0, "pitch": 1.0, "depth": 5.0, "toolId": "t-5" }))));
    let mut down = tied(pocket("s", outline, 1.0));
    down.from_model.as_mut().unwrap().to_model = Some(ToModel { allowance: 0.0, start: 0.0, deepest: None });
    let mut other = facing("s", 1.0);
    other.region_ids = vec![outline];
    for (cut, what) in [
        (contour, "A contour on a part's shapes"),
        (chamfer, "A chamfer on a part's shapes"),
        (thread, "A thread on a part's shapes"),
        (down, "A pocket down to the part"),
        (other, "A step of this kind on a part's shapes"),
    ] {
        let p = Project { steps: vec![turn_to("t", 30.0), cut], ..p.clone() };
        let why = format!("{what} is not built yet with the bar turned to 30°: a drilling and a pocket of its flat areas are. Use one of those, or cut it with the bar at 0°, 90°, 180° or 270°.");
        assert_eq!(build(&p, "s", Part::Pocket).unwrap_err(), [why]);
    }
    // One that would go to typed depths, and one with no shapes yet.
    let typed = with(&p, vec![turn_to("t", 30.0), pocket("s", hole, 1.0)]);
    assert_eq!(build(&typed, "s", Part::Pocket).unwrap_err(), ["With the bar turned to 30° a step on a part's shapes is cut only to the part's own depths. Take its depths from the part."]);
    let mut empty = drilling(&p);
    empty.region_ids.clear();
    let empty = with(&p, vec![turn_to("t", 30.0), empty]);
    assert!(refusals(&empty, 1).is_empty() && build(&empty, "drill", Part::Pocket).is_err());
    // A face's shapes are another's.
    let (part, placed) = PLAIN.part();
    let faces = bar_with(&part, placed, BAR, BarShape::Rectangular, &[Face::Back], &[], Vec::new());
    let back = faces.design.as_ref().unwrap().regions[0].id;
    let faces = with(&faces, vec![turn_to("t", 30.0), tied(pocket("s", back, 1.0))]);
    assert_eq!(
        build(&faces, "s", Part::Pocket).unwrap_err(),
        ["Its shapes are the part's seen from the back face, and here the bar is turned to 30°: choose the part's shapes seen with the bar turned to 30°, or move the step."]
    );
}

/// How the bar came to the angle, and what was cut there before, change no
/// move: turned there through 210, and with 5 mm faced off first, which leaves
/// the hole's floor where it is.
#[test]
fn how_the_bar_came_to_the_slant_does_not_move_the_hole() {
    let p = held(PLAIN, BAR);
    let cuts = |steps: Vec<Step>| {
        let p = with(&p, steps);
        cut_at(&made(&p, "drill").gcode, 30.0).iter().map(|s| (s.from, s.to)).collect::<Vec<_>>()
    };
    let straight = cuts(vec![turn_to("t", 30.0), drilling(&p)]);
    assert_eq!(straight, cuts(vec![turn_to("a", 0.0), turn_to("b", 210.0), turn_to("t", 30.0), drilling(&p)]));
    assert_eq!(straight, cuts(vec![turn_to("t", 30.0), facing("f", 5.0), drilling(&p)]));
    assert_eq!(straight, cuts(vec![facing("f", 3.0), turn_to("u", 90.0), facing("g", 2.0), turn_to("t", 30.0), drilling(&p)]));
}
