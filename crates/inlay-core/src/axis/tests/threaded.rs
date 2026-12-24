//! A thread on the axis: drawn, at 0 and at 180; on a part's hole, at every
//! quarter angle; and refused in words where it is not built, a drawn one with
//! an edge up and any at a slant. Where the helix goes and how deep is worked
//! out here by hand, in the file's own numbers.

use super::as_written::{cuts_at, ends, travel};
use super::no_walls::no_walls;
use super::rapids_drawn::{drawn, of_kind, Section, NARROW, ROUND, WIDE, WIDE_ROUND};
use super::slant_tied::{held, held_from, hole, tied, with, Way, FLOOR, PLAIN, ROUND as ROUND_BAR};
use super::*;
use crate::build::{build, Part};
use crate::gcode::Segment;
use crate::toolpath::P3;
use crate::turn::tests::flat::{turn_to, BAR};
use crate::turn::{refusals, Face};

/// How far off the hole's middle the M4 mill of the tests, 3.15 across, goes
/// round on its last pass: its teeth's points at the thread's 2 mm. An M6 with
/// a mill 3.15 across the same.
const M4_ROUND: f64 = 2.0 - 3.15 / 2.0;
const M6_ROUND: f64 = 3.0 - 3.15 / 2.0;

/// The cuts go round the hole's middle as wide as `round`, none wider, and end
/// at the height of `at`, no lower: over all the way they are `long` high or more.
fn threads(cuts: &[Segment], at: P3, round: f64, long: f64, what: &str) {
    let off = |p: P3| (p[0] - at[0]).hypot(p[1] - at[1]);
    let widest = cuts.iter().map(|s| off(s.to)).fold(0.0, f64::max);
    assert!((widest - round).abs() < 2e-3, "{what}: {widest} against {round}");
    let [low, high] = ends(cuts, 2);
    assert!((low - at[2]).abs() < 2e-3 && high - low >= long - 2e-3, "{what}: {low} to {high} against {at:?}");
    // On the last pass it goes all round, at as many heights as it has turns.
    for quarter in 0..4 {
        let there = |s: &&Segment| {
            let turn = (s.to[1] - at[1]).atan2(s.to[0] - at[0]).rem_euclid(std::f64::consts::TAU);
            (turn / std::f64::consts::FRAC_PI_2) as usize == quarter && (off(s.to) - round).abs() < 2e-3
        };
        assert!(cuts.iter().filter(there).count() >= 5, "{what}: quarter {quarter}");
    }
}

/// How far across a bar of `section` reaches as it turns.
fn swept((shape, deep, thick): Section) -> f64 {
    if shape == BarShape::Round { thick } else { deep.hypot(thick) }
}

/// The two drawn holes of `rapids_drawn`, threaded from 1 mm down over 6 mm. X
/// of the file is 44 to the jaws' face, less the 15 mm in them; the page's
/// middle is the axis, and turned over what was at the back is at the front.
#[test]
fn a_drawn_thread_is_cut_at_its_holes_at_0_and_180() {
    for section in [NARROW, WIDE, ROUND, WIDE_ROUND] {
        let (_, deep, thick) = section;
        for hand in ["thread right", "thread left"] {
            for degrees in [0.0, 180.0] {
                let what = format!("{section:?} {hand} {degrees}");
                let p = drawn(section, true, 60.0, vec![to("t", degrees), of_kind(hand)]);
                let built = build(&p, hand, Part::Pocket).unwrap();
                let cuts = cuts_at(&built, degrees, travel(swept(section), true, 5.0), &what);
                let holes = [[61.65, deep / 2.0 - 7.0], [73.0, deep / 2.0 + 5.0]].map(|[x, y]| {
                    let across = y - deep / 2.0;
                    [x + 29.0, if degrees == 0.0 { across } else { -across }, thick / 2.0 - 7.0]
                });
                let near = |at: P3| cuts.iter().filter(|s| (s.to[0] - at[0]).hypot(s.to[1] - at[1]) < 3.0).cloned().collect::<Vec<_>>();
                let each = holes.map(near);
                assert_eq!(each[0].len() + each[1].len(), cuts.len(), "{what}: cut elsewhere");
                for (cuts, at) in each.iter().zip(holes) {
                    threads(cuts, at, M4_ROUND, 6.0 - 0.7, &what);
                }
                assert_eq!(built.gcode, build(&p, hand, Part::Pocket).unwrap().gcode, "{what}");
            }
        }
    }
}

/// The thread mill is kept 2 mm off the jaws' face, no more and no less: the
/// hole's middle, how far the mill goes round it, and its half are all that is
/// between. So with the tailstock's, a bar no wider than it.
#[test]
fn a_thread_beside_the_chuck_and_the_tailstock_is_refused_to_a_hair() {
    let _open = no_walls();
    let reach = M4_ROUND + 3.175 / 2.0 + 2.0;
    for section in [NARROW, ROUND] {
        for degrees in [0.0, 180.0] {
            // The nearest hole is 1.65 and 13 on from where the shapes begin.
            let near = |over: f64| drawn(section, true, 15.0 + reach + over - 1.65, vec![to("t", degrees), of_kind("thread right")]);
            let far = |over: f64| drawn(section, true, 120.0 - reach - over - 13.0, vec![to("t", degrees), of_kind("thread right")]);
            for (p, place) in [(near(0.01), None), (near(-0.01), Some("the chuck's jaws")), (far(0.01), None), (far(-0.01), Some("the tailstock"))] {
                let made = build(&p, "thread right", Part::Pocket);
                match (made, place) {
                    (Ok(_), None) => {}
                    (Err(why), Some(place)) => assert_eq!(
                        why,
                        [format!("\"M4×0.7 Thread Mill 12 reach\" passes 1.9 mm from {place}, and 2 mm are kept off {}.", if place == "the tailstock" { "it" } else { "them" })]
                    ),
                    (made, _) => panic!("{section:?} {degrees} {place:?}: {:?}", made.map(|b| b.gcode)),
                }
            }
        }
    }
}

/// An M6 thread in the part's hole.
fn on_the_hole(p: &Project) -> Step {
    let task = serde_json::json!({ "type": "thread", "diameter": 6.0, "pitch": 1.0, "holesThere": true, "passes": 2, "toolId": "t-m6" });
    tied(step("thread", vec![hole(p)], serde_json::from_value(task).unwrap()))
}

/// `p` with an M6 thread mill long enough to get down to the hole.
fn with_a_mill(mut p: Project) -> Project {
    let mut mill = crate::build::tests::thread_project(None, Default::default()).tools.pop().unwrap();
    mill.cutting = vec![crate::tools::CuttingSettings::new(crate::tools::Material::HARDWOOD, 12000, 96.0, 96.0, 0.315, 1.0)];
    (mill.id, mill.thread_diameter, mill.pitch, mill.drill_diameter, mill.flute_length, mill.length) = ("t-m6".into(), Some(6.0), Some(1.0), Some(5.0), Some(40.0), Some(65.0));
    p.tools.push(mill);
    p
}

/// The hole of the part of `turn::tests::flat`, 6.5 deep in the face the angle
/// brings up: the mill stops 0.2 short of its floor and starts at its mouth.
#[test]
fn a_thread_on_a_parts_hole_is_cut_there_at_every_quarter_angle() {
    for size in [BAR, ROUND_BAR] {
        for (degrees, face) in [(0.0, Face::Top), (90.0, Face::Back), (180.0, Face::Bottom), (270.0, Face::Front)] {
            // Off the middle both ways, so that no side is another's mirror.
            let way = Way { degrees, at: [20.0, 15.0], lift: 8.0, ..PLAIN };
            let what = format!("{size:?} {degrees}");
            let p = with_a_mill(held_from(way, size, &[face], &[]));
            let p = with(&p, vec![turn_to("t", degrees), on_the_hole(&p)]);
            let built = build(&p, "thread", Part::Pocket).unwrap();
            let across = if size == ROUND_BAR { 44.0 } else { 44f64.hypot(30.0) };
            let cuts = cuts_at(&built, degrees, travel(across, false, 5.0), &what);
            let mut at = way.in_the_file(FLOOR, size);
            at[2] += 0.2;
            threads(&cuts, at, M6_ROUND, 6.3 - 1.0, &what);
            assert_eq!(built.gcode, build(&p, "thread", Part::Pocket).unwrap().gcode, "{what}");
        }
    }
}

/// Where no thread is cut the step says what keeps it and what to do, and the
/// steps it names in its place are built.
#[test]
fn a_thread_is_refused_in_words_with_an_edge_up_and_at_a_slant() {
    for section in [NARROW, ROUND] {
        for degrees in [90.0, 270.0, 30.0, 112.5, 200.0, 359.999] {
            let p = drawn(section, false, 60.0, vec![to("t", degrees), of_kind("thread right")]);
            let why = build(&p, "thread right", Part::Pocket).unwrap_err();
            let [why] = why.as_slice() else { panic!("{why:?}") };
            let want = match degrees {
                90.0 => "An edge has no page to draw on yet: drawn shapes are not cut with the back edge up. Choose the part's shapes seen from the back edge, which can be cut, or move the step.".to_string(),
                270.0 => "An edge has no page to draw on yet: drawn shapes are not cut with the front edge up. Choose the part's shapes seen from the front edge, which can be cut, or move the step.".to_string(),
                _ => format!("Drawn shapes are not cut with the bar turned to {degrees}° yet: they are cut with it at 0° or at 180°. Move the step to such a side."),
            };
            assert_eq!(*why, want, "{section:?} {degrees}");
        }
    }
    for size in [BAR, ROUND_BAR] {
        for degrees in [30.0, 112.5, 200.0] {
            let way = Way { degrees, at: [20.0, 12.0], lift: 8.0, ..PLAIN };
            let p = with_a_mill(held(way, size));
            let p = with(&p, vec![turn_to("t", degrees), on_the_hole(&p), super::slant_tied::drilling(&p)]);
            assert_eq!(
                build(&p, "thread", Part::Pocket).unwrap_err(),
                [format!("A thread on a part's shapes is not built yet with the bar turned to {degrees}°: a drilling and a pocket of its flat areas are. Use one of those, or cut it with the bar at 0°, 90°, 180° or 270°.")]
            );
            assert_eq!(refusals(&p, 2), Vec::<String>::new());
            assert!(build(&p, "drill", Part::Pocket).is_ok(), "{size:?} {degrees}");
        }
    }
}
