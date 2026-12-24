//! The rule of `rapids` over every kind of step that is built on drawn shapes
//! of a bar on the axis, at 0 and at 180: a facing, a pocket, a contour, a
//! chamfer, a drilling and a thread, each in the ways it goes down and comes
//! up. On bars narrower than the chuck and wider, rectangular and round, with
//! the tailstock and without, the shapes from in the jaws to in the tailstock:
//! each file is refused for a place or keeps the rule. A shape there is no
//! rectangle and off the bar's middle.
//!
//! A V-carve is an inlay's alone and refused on the axis (`steps.rs`): what
//! is engraved there is a contour on the line, with a V-bit.

use super::no_walls::no_walls;
use super::rapids::{keeps, of_a_place};
use super::round::round_bar;
use super::*;
use crate::build::{build, preview, Part};
use crate::geom::fixtures::circle;
use crate::project::Setup;
use crate::tools::{CuttingSettings, Material, Tool};

/// How long the bars are.
const LONG: f64 = 120.0;

/// Of the bars, how much is in the jaws.
const HELD: f64 = 15.0;

/// A bar's section: its shape, how deep and how thick.
pub(super) type Section = (BarShape, f64, f64);

/// Narrower than the chuck, 50 across, and wider.
pub(super) const NARROW: Section = (BarShape::Rectangular, 44.03, 16.02);
pub(super) const WIDE: Section = (BarShape::Rectangular, 80.0, 60.0);
pub(super) const ROUND: Section = (BarShape::Round, 40.0, 40.0);
pub(super) const WIDE_ROUND: Section = (BarShape::Round, 90.0, 90.0);

/// The shapes, as they are held by the steps below.
const AREA: u32 = 0;
const HOLES: [u32; 2] = [1, 2];

/// The kinds of step, by a name each.
pub(super) const KINDS: [&str; 16] = [
    "facing", "facing past", "facing rings", "pocket", "pocket rows", "pocket helix", "pocket two", "pocket lower", "contour tabs", "contour inside", "engraving", "chamfer",
    "chamfer lower", "drill", "thread right", "thread left",
];

/// A step of the kind `kind`, called so.
pub(super) fn of_kind(kind: &str) -> Step {
    let task = |task: serde_json::Value| -> Task { serde_json::from_value(task).unwrap() };
    let pocket = |more: serde_json::Value| {
        let mut all = serde_json::json!({ "type": "pocket", "depth": 5.0, "clearingToolIds": ["t-endmill"] });
        all.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        task(all)
    };
    let (shapes, task) = match kind {
        "facing" => (vec![AREA], task(serde_json::json!({ "type": "facing", "depth": 2.0, "toolId": "t-endmill" }))),
        "facing past" => (vec![AREA], task(serde_json::json!({ "type": "facing", "depth": 2.0, "startDepth": 0.5, "stop": "past", "stopPast": 1.0, "toolId": "t-endmill" }))),
        "facing rings" => (vec![AREA], task(serde_json::json!({ "type": "facing", "depth": 2.0, "pattern": "offset", "stop": "inside", "toolId": "t-endmill" }))),
        "pocket" | "pocket helix" => (vec![AREA], pocket(serde_json::json!({}))),
        "pocket rows" => (vec![AREA], pocket(serde_json::json!({ "pattern": "raster" }))),
        "pocket two" => (vec![AREA], pocket(serde_json::json!({ "clearingToolIds": ["t-endmill", "t-small"] }))),
        "pocket lower" => (vec![AREA], pocket(serde_json::json!({ "startDepth": 3.0 }))),
        "contour tabs" => (vec![AREA], task(serde_json::json!({ "type": "contour", "side": "outside", "depth": 9.0, "tabs": true, "toolId": "t-endmill" }))),
        "contour through" => (vec![AREA], task(serde_json::json!({ "type": "contour", "side": "outside", "tabs": true, "toolId": "t-endmill" }))),
        "contour inside" => (vec![AREA], task(serde_json::json!({ "type": "contour", "side": "inside", "depth": 5.0, "startDepth": 1.0, "toolId": "t-endmill" }))),
        "engraving" => (vec![AREA], task(serde_json::json!({ "type": "contour", "side": "on", "depth": 0.8, "toolId": "t-vbit" }))),
        "chamfer" => (vec![AREA], task(serde_json::json!({ "type": "chamfer", "side": "outside", "width": 1.0, "toolId": "t-vbit" }))),
        "chamfer lower" => (vec![AREA], task(serde_json::json!({ "type": "chamfer", "side": "inside", "width": 1.0, "startDepth": 2.0, "toolId": "t-vbit" }))),
        "drill" => (HOLES.to_vec(), task(serde_json::json!({ "type": "drill", "depth": 9.0, "startDepth": 1.0, "pause": 2, "toolId": "t-drill" }))),
        "thread right" | "thread left" => {
            let hand = kind.trim_start_matches("thread ");
            let thread = serde_json::json!({ "type": "thread", "diameter": 4.0, "pitch": 0.7, "hand": hand, "depth": 6.0, "startDepth": 1.0, "passes": 3, "holesThere": true, "toolId": "t-m4" });
            (HOLES.to_vec(), task(thread))
        }
        _ => panic!("{kind}"),
    };
    let mut step = step(kind, shapes, task);
    if kind == "pocket helix" {
        step.setup = Some(Setup { helix: true, ramp_angle: 3.0, plunge_clearance: 2.5, safe_height: 7.5, ..Setup::default() });
    }
    step
}

/// The V-bit of the tests has no numbers for the material of the bar.
pub(super) fn with_a_row_for_the_v_bit(p: &mut Project) {
    let bit = p.tools.iter_mut().find(|tool| tool.id == "t-vbit").unwrap();
    bit.cutting = vec![CuttingSettings::new(Material::HARDWOOD, 12000, 600.0, 90.0, 0.3, 1.5)];
}

/// The bar of `section` with `steps`, its shapes beginning at `x` along it.
pub(super) fn drawn(section: Section, tailstock: bool, x: f64, steps: Vec<Step>) -> Project {
    let (shape, deep, thick) = section;
    let y = deep / 2.0 - 9.0;
    let area = vec![[x, y], [x + 16.0, y + 1.5], [x + 13.0, y + 11.0], [x + 0.5, y + 8.0]];
    let holes = [[x + 1.65, y + 2.0], [x + 13.0, y + 14.0]].map(|[x, y]| circle(x, y, 1.65, 48));
    let mut p = round_bar(deep, std::iter::once(area).chain(holes).collect(), Vec::new());
    p.steps = steps;
    p.design.as_mut().unwrap().width = LONG;
    p.base.thickness = thick;
    p.machine.holder_diameter = Some(20.0);
    p.base.held = Held::Axis(Bar { shape, in_chuck: Some(HELD), tailstock, in_far_chuck: None, slanted: None });
    let small = Tool { id: "t-small".into(), name: "2 mm end mill".into(), diameter: 2.0, ..p.tools[0].clone() };
    let drill = crate::build::tests::drill_project(None, 0.0).tools.pop().unwrap();
    let mut mill = crate::build::tests::thread_project(None, Default::default()).tools.pop().unwrap();
    mill.cutting = vec![CuttingSettings::new(Material::HARDWOOD, 12000, 96.0, 96.0, 0.315, 0.7)];
    with_a_row_for_the_v_bit(&mut p);
    p.tools.extend([small, drill, mill]);
    p.validate().unwrap();
    p
}

/// The `kinds` on the bar of `section`, turned to 0 and to 180, their shapes
/// from in the jaws on to the far end. Each kind is refused for the chuck at the
/// near end, built over the middle, and at the far end refused for the
/// tailstock where that is on and in the way.
fn on_a_bar(section: Section, kinds: &[&str]) {
    for tailstock in [false, true] {
        for &kind in kinds {
            for degrees in [0.0, 180.0] {
                let (mut built, mut refused) = (0, [false; 2]);
                for x in [HELD - 14.0, HELD - 1.0, HELD + 0.6, HELD + 2.1, HELD + 4.0, HELD + 5.4, HELD + 9.0, 70.0, LONG - 24.0, LONG - 18.1, LONG - 13.0] {
                    let p = drawn(section, tailstock, x, vec![to("t", degrees), of_kind(kind)]);
                    let what = format!("{section:?} {kind} {degrees} {x} {tailstock}");
                    match build(&p, kind, Part::Pocket) {
                        Ok(file) => {
                            keeps(&p, &file, false, &what);
                            built += 1;
                            if x == 70.0 {
                                assert_eq!(file.gcode, build(&p, kind, Part::Pocket).unwrap().gcode, "{what}");
                                keeps(&p, &preview(&p, kind, Part::Pocket).unwrap().built, true, &what);
                            }
                        }
                        Err(why) => {
                            assert!(of_a_place(&why) && x != 70.0, "{what}: {why:?}");
                            refused[usize::from(x > 70.0)] = true;
                        }
                    }
                }
                // On the widest a shallow cut passes over the tailstock too.
                let far = refused[1] == tailstock || section == WIDE_ROUND && !refused[1];
                assert!(built >= 2 && refused[0] && far, "{section:?} {kind} {degrees} {tailstock}: {built} {refused:?}");
            }
        }
    }
}

#[test]
fn every_kind_of_step_keeps_its_rapids_up_on_a_narrow_bar() {
    let _open = no_walls();
    on_a_bar(NARROW, &KINDS);
    // Right through, on tabs: no tool here goes through the others.
    on_a_bar(NARROW, &["contour through"]);
}

#[test]
fn every_kind_of_step_keeps_its_rapids_up_on_a_bar_wider_than_the_chuck() {
    let _open = no_walls();
    on_a_bar(WIDE, &KINDS);
}

#[test]
fn every_kind_of_step_keeps_its_rapids_up_on_a_round_bar() {
    let _open = no_walls();
    on_a_bar(ROUND, &KINDS);
}

#[test]
fn every_kind_of_step_keeps_its_rapids_up_on_a_round_bar_wider_than_the_chuck() {
    let _open = no_walls();
    on_a_bar(WIDE_ROUND, &KINDS);
}

/// With none of the bar in the jaws a facing of all of it passes over the
/// chuck, and goes up at its ends.
#[test]
fn a_facing_of_all_of_the_bar_keeps_its_rapids_up() {
    let _open = no_walls();
    for section in [WIDE, WIDE_ROUND] {
        for degrees in [0.0, 90.0, 180.0, 270.0] {
            let mut p = drawn(section, false, 40.0, vec![to("t", degrees), super::slant::facing("f", 2.0)]);
            p.base.held = Held::Axis(Bar { shape: section.0, in_chuck: Some(0.0), ..Bar::default() });
            keeps(&p, &preview(&p, "f", Part::Pocket).unwrap().built, true, &format!("{section:?} {degrees}"));
        }
    }
}
