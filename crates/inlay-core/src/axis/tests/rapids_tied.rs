//! The rule of `rapids` over every kind of step that is built on a part's
//! shapes: at each quarter angle a pocket, a contour, a chamfer, a drilling, a
//! thread and a pocket down to the part, and at a slant what is built there, a
//! drilling, a pocket and a facing of all of the bar. The part is the box of
//! `turn::tests::flat`, 40 long, its hole 13 along it.

use std::rc::Rc;
use super::no_walls::no_walls;

use super::rapids::{keeps, of_a_place};
use super::rapids_drawn::with_a_row_for_the_v_bit;
use super::slant::facing;
use super::slant_tied::{clearing, drilling, held, held_from, hole, shape, tied, with, ways, Way, PLAIN, ROUND};
use super::*;
use crate::build::{build_given, preview_given, Part};
use crate::parts::Parts;
use crate::project::{FeatureKind, ToModel, Up};
use crate::turn::tests::flat::{turn_to, BAR};
use crate::turn::Face;

/// Bars wider than the chuck, 50 across.
const WIDE: [f64; 3] = [120.0, 80.0, 60.0];
const WIDE_ROUND: [f64; 3] = [120.0, 70.0, 70.0];

/// The part 20 along the bar, its top brought up at `degrees`, near the middle
/// of the section and 3 off it.
fn way(degrees: f64, [_, deep, thick]: [f64; 3]) -> Way {
    let (s, c) = f64::to_radians(degrees).sin_cos();
    let (wide, high) = (18.0 * c.abs() + 10.0 * s.abs(), 18.0 * s.abs() + 10.0 * c.abs());
    Way { degrees, at: [20.0, (deep - wide) / 2.0 + 3.0], lift: (thick - high) / 2.0, ..PLAIN }
}

/// `p` with `in_chuck` of its bar in the jaws, on the tailstock or not.
fn held_by(p: &Project, in_chuck: f64, tailstock: bool) -> Project {
    let mut p = p.clone();
    let bar = p.base.held.bar_mut().unwrap();
    (bar.in_chuck, bar.tailstock) = (Some(in_chuck), tailstock);
    p.machine.holder_diameter = Some(20.0);
    p.validate().unwrap();
    p
}

/// The part placed in `p`, at hand.
fn at_hand(p: &Project, way: Way) -> Parts {
    let ((part, _), _) = way.part();
    let placed = &p.design.as_ref().unwrap().models[0];
    Parts::none().with(placed.id, Rc::new(crate::parts::placed(&part, placed)))
}

/// `step` turned to `degrees` is refused for the chuck or keeps the rule, with
/// the jaws further and further along the bar up to the part and into it, and
/// the tailstock on and off; once at least the one and the other.
fn near_and_far(p: &Project, parts: &Parts, degrees: f64, step: &Step, what: &str) {
    let (mut built, mut refused) = (0, 0);
    for (in_chuck, tailstock) in [(0.0, false), (10.0, true), (14.0, false), (16.0, true), (17.9, false), (27.0, true), (32.0, false), (50.0, true)] {
        let p = with(&held_by(p, in_chuck, tailstock), vec![turn_to("t", degrees), step.clone()]);
        let what = format!("{what} {} {degrees} {in_chuck} {tailstock}", step.id);
        match build_given(&p, &step.id, Part::Pocket, None, None, parts) {
            Ok(file) => {
                keeps(&p, &file, false, &what);
                built += 1;
                if in_chuck == 10.0 {
                    let seen = preview_given(&p, &step.id, Part::Pocket, parts).unwrap().built;
                    // Its header says how far the bit is out over the material.
                    assert_eq!(seen.program, file.program, "{what}");
                    assert_eq!(build_given(&p, &step.id, Part::Pocket, None, None, parts).unwrap().gcode, file.gcode, "{what}");
                    keeps(&p, &seen, true, &what);
                }
            }
            Err(why) => {
                assert!(of_a_place(&why), "{what}: {why:?}");
                refused += 1;
            }
        }
    }
    assert!(built >= 2 && refused >= 1, "{what} {} {degrees}: {built} {refused}", step.id);
}

/// The quarter angles and the face each brings up.
const UP: [(f64, Face); 2] = [(0.0, Face::Top), (90.0, Face::Back)];
const OVER: [(f64, Face); 2] = [(180.0, Face::Bottom), (270.0, Face::Front)];

fn at_the_quarters(size: [f64; 3], quarters: [(f64, Face); 2]) {
    for (degrees, face) in quarters {
        let way = way(degrees, size);
        let mut p = held_from(way, size, &[face], &[]);
        for tool in &mut p.tools {
            tool.flute_length = tool.flute_length.map(|long| long.max(49.0));
            tool.length = Some(75.0);
        }
        let mut mill = crate::build::tests::thread_project(None, Default::default()).tools.pop().unwrap();
        mill.cutting = vec![crate::tools::CuttingSettings::new(crate::tools::Material::HARDWOOD, 12000, 96.0, 96.0, 0.315, 1.0)];
        (mill.thread_diameter, mill.pitch, mill.drill_diameter, mill.flute_length) = (Some(6.0), Some(1.0), Some(5.0), Some(49.0));
        p.tools.push(mill);
        with_a_row_for_the_v_bit(&mut p);
        let (outline, hole) = (shape(&p, FeatureKind::Outline), hole(&p));
        let edge = p.design.as_ref().unwrap().regions.iter().find(|r| r.feature.as_ref().is_some_and(|f| f.kind == FeatureKind::Edge)).unwrap().id;
        let task = |task: serde_json::Value| -> Task { serde_json::from_value(task).unwrap() };
        let mut down = tied(pocket("down to the part", outline, 1.0));
        down.from_model.as_mut().unwrap().to_model = Some(ToModel { allowance: 0.0, start: 0.0, deepest: None });
        let thread = |id: &str, hand: &str| {
            tied(step(id, vec![hole], task(serde_json::json!({ "type": "thread", "diameter": 6.0, "pitch": 1.0, "hand": hand, "holesThere": true, "toolId": "t-m4" }))))
        };
        let parts = at_hand(&p, way);
        for step in [
            clearing(&p),
            tied(pocket("pocket", hole, 1.0)),
            tied(crate::turn::tests::contour("contour", outline, Vec::new())),
            tied(step("chamfer", vec![edge], task(serde_json::json!({ "type": "chamfer", "width": 0.5, "toolId": "t-vbit" })))),
            drilling(&p),
            thread("right", "right"),
            thread("left", "left"),
            down,
        ] {
            near_and_far(&p, &parts, degrees, &step, &format!("{size:?}"));
        }
    }
}

#[test]
fn every_kind_of_step_on_a_part_keeps_its_rapids_up() {
    let _open = no_walls();
    at_the_quarters(BAR, UP);
}

#[test]
fn every_kind_of_step_on_a_part_keeps_its_rapids_up_turned_over() {
    let _open = no_walls();
    at_the_quarters(BAR, OVER);
}

#[test]
fn every_kind_of_step_on_a_part_keeps_its_rapids_up_in_a_bar_wider_than_the_chuck() {
    let _open = no_walls();
    at_the_quarters(WIDE, UP);
}

#[test]
fn every_kind_of_step_on_a_part_keeps_its_rapids_up_in_a_bar_wider_than_the_chuck_turned_over() {
    let _open = no_walls();
    at_the_quarters(WIDE, OVER);
}

#[test]
fn every_kind_of_step_on_a_part_keeps_its_rapids_up_in_a_round_bar() {
    let _open = no_walls();
    at_the_quarters(ROUND, UP);
}

#[test]
fn every_kind_of_step_on_a_part_keeps_its_rapids_up_in_a_round_bar_turned_over() {
    let _open = no_walls();
    at_the_quarters(ROUND, OVER);
}

/// Long edges on the bits of `p`, for a part well inside a wide bar.
fn reaching(mut p: Project) -> Project {
    p.tools.iter_mut().for_each(|tool| (tool.flute_length, tool.length) = (Some(50.0), Some(80.0)));
    p
}

/// A pocket down to a part whose top leans by `leans`: cut in many levels, each
/// come down to on its own.
fn down_to_a_leaning_part(leans: f64, size: [f64; 3]) {
    let way = Way { turn: 11.0, ..way(leans, size) };
    let p = reaching(held_from(way, size, &[Face::Top], &[]));
    let mut down = tied(pocket("down to the part", shape(&p, FeatureKind::Outline), 1.0));
    down.from_model.as_mut().unwrap().to_model = Some(ToModel { allowance: 0.0, start: 0.0, deepest: None });
    near_and_far(&p, &at_hand(&p, way), 0.0, &down, &format!("{leans} {size:?}"));
}

#[test]
fn a_pocket_down_to_a_leaning_part_keeps_its_rapids_up() {
    let _open = no_walls();
    down_to_a_leaning_part(30.0, BAR);
}

#[test]
fn a_pocket_down_to_a_leaning_part_keeps_its_rapids_up_in_a_bar_wider_than_the_chuck() {
    let _open = no_walls();
    down_to_a_leaning_part(30.0, WIDE);
}

#[test]
fn a_pocket_down_to_a_steep_part_keeps_its_rapids_up_in_a_wide_round_bar() {
    let _open = no_walls();
    down_to_a_leaning_part(57.0, WIDE_ROUND);
}

/// What is built on a part's shapes at a slant.
fn at_a_slant(way: Way, size: [f64; 3]) {
    let p = reaching(held(way, size));
    for step in [clearing(&p), tied(pocket("pocket", hole(&p), 1.0)), drilling(&p)] {
        near_and_far(&p, &Parts::none(), way.degrees, &step, &format!("{way:?} {size:?}"));
    }
}

/// However the part is placed, on a bar narrower than the chuck.
fn ways_at_a_slant(ways: &[Way], size: [f64; 3]) {
    for way in ways {
        at_a_slant(Way { lift: way.lift + if size == ROUND { 7.25 } else { 0.0 }, ..*way }, size);
    }
}

/// Between 90 and 270.
const FURTHER: [Way; 2] = [Way { degrees: 120.0, up: Up::PlusY, turn: 180.0, at: [30.0, 15.0], lift: 6.0 }, Way { degrees: 210.0, at: [20.0, 14.0], lift: 8.0, ..PLAIN }];

#[test]
fn a_drilling_and_a_pocket_at_a_slant_keep_their_rapids_up() {
    let _open = no_walls();
    ways_at_a_slant(&ways()[..3], BAR);
}

#[test]
fn a_drilling_and_a_pocket_at_further_slants_keep_their_rapids_up() {
    let _open = no_walls();
    ways_at_a_slant(&ways()[3..], BAR);
    ways_at_a_slant(&FURTHER, BAR);
}

#[test]
fn a_drilling_and_a_pocket_at_a_slant_keep_their_rapids_up_in_a_round_bar() {
    let _open = no_walls();
    ways_at_a_slant(&ways()[..3], ROUND);
}

#[test]
fn a_drilling_and_a_pocket_at_further_slants_keep_their_rapids_up_in_a_round_bar() {
    let _open = no_walls();
    ways_at_a_slant(&ways()[3..], ROUND);
    ways_at_a_slant(&FURTHER, ROUND);
}

#[test]
fn a_drilling_and_a_pocket_at_a_slant_keep_their_rapids_up_in_a_bar_wider_than_the_chuck() {
    let _open = no_walls();
    [30.0, 112.5].map(|degrees| at_a_slant(way(degrees, WIDE), WIDE));
}

#[test]
fn a_drilling_and_a_pocket_at_a_slant_keep_their_rapids_up_in_a_wide_round_bar() {
    let _open = no_walls();
    [201.0, 337.5].map(|degrees| at_a_slant(way(degrees, WIDE_ROUND), WIDE_ROUND));
}

/// A facing at a slant reaches over all of the bar: it is built with none of
/// it in the jaws alone.
#[test]
fn a_facing_at_a_slant_keeps_its_rapids_up() {
    let _open = no_walls();
    for size in [WIDE, WIDE_ROUND] {
        for degrees in [30.0, 101.5, 210.0, 337.5] {
            let p = held(way(degrees, size), size);
            let p = |in_chuck: f64| with(&held_by(&p, in_chuck, false), vec![turn_to("t", degrees), facing("f", 2.0)]);
            let of = |p: &Project| preview_given(p, "f", Part::Pocket, &Parts::none()).map(|seen| seen.built);
            keeps(&p(0.0), &of(&p(0.0)).unwrap(), true, &format!("{size:?} {degrees}"));
            assert!(of_a_place(&of(&p(9.0)).unwrap_err()));
        }
    }
}
