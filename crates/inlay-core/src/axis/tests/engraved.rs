//! A V-carve and an engraving on the axis. A V-carve is an inlay's step alone
//! and is refused at every angle, on any bar. What is engraved there is a
//! contour with a V-bit: on the line of a drawn shape at 0 and at 180, and
//! round a part's outline, the bit beside it, at every quarter angle. Its place and depth are worked out here by
//! hand, in the file's own numbers.

use super::as_written::{cuts_at, ends, travel};
use super::rapids_drawn::{drawn, of_kind, with_a_row_for_the_v_bit, NARROW, ROUND, WIDE, WIDE_ROUND};
use super::slant_tied::{held, held_from, shape, tied, with, Way, PLAIN, ROUND as ROUND_BAR};
use super::*;
use crate::build::{build, Part};
use crate::gcode::Segment;
use crate::project::FeatureKind;
use crate::toolpath::P3;
use crate::turn::tests::flat::{turn_to, BAR, BOX};
use crate::turn::{refusals, Face};

/// A V-carve of an inlay, both of its files, whatever the angle.
#[test]
fn a_v_carve_is_refused_at_every_angle() {
    for section in [NARROW, WIDE, ROUND, WIDE_ROUND] {
        for degrees in [0.0, 90.0, 180.0, 270.0, 30.0, 212.5] {
            let mut carve = crate::project::tests::sample().steps.into_iter().find(|s| matches!(s.task, Task::Vcarve { .. })).unwrap();
            carve.region_ids = vec![0];
            let id = carve.id.clone();
            let p = drawn(section, false, 60.0, vec![to("t", degrees), carve]);
            assert_eq!(refusals(&p, 1), [INLAY]);
            for part in [Part::Pocket, Part::Plug] {
                assert_eq!(build(&p, &id, part).map(|b| b.gcode).unwrap_err(), [INLAY], "{section:?} {degrees} {part:?}");
            }
        }
    }
    assert_eq!(INLAY, "The stock is a bar on the 4th axis: a glue-up, a sawing off and an inlay's steps are made with the stock on the bed.");
}

/// How far `p` is from the ring's nearest side, across.
fn off(ring: &[[f64; 2]], p: P3) -> f64 {
    let sides = (0..ring.len()).map(|k| (ring[k], ring[(k + 1) % ring.len()]));
    let to = |(a, b): ([f64; 2], [f64; 2])| {
        let d = [b[0] - a[0], b[1] - a[1]];
        let t = ((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / (d[0] * d[0] + d[1] * d[1]);
        let t = t.clamp(0.0, 1.0);
        (p[0] - a[0] - t * d[0]).hypot(p[1] - a[1] - t * d[1])
    };
    sides.map(to).fold(f64::INFINITY, f64::min)
}

/// The cuts run along `ring`, all of it, at the height `deep` and no lower.
fn engraves(cuts: &[Segment], ring: &[[f64; 2]], deep: f64, what: &str) {
    for s in cuts {
        for p in [s.from, s.to] {
            assert!(off(ring, p) < 2e-3 && p[2] >= deep - 1.5e-3, "{what}: {p:?} {ring:?}");
        }
    }
    assert!((ends(cuts, 2)[0] - deep).abs() < 1.5e-3, "{what}");
    for corner in ring {
        assert!(cuts.iter().any(|s| (s.to[0] - corner[0]).hypot(s.to[1] - corner[1]) < 2e-3 && (s.to[2] - deep).abs() < 1.5e-3), "{what}: {corner:?}");
    }
}

/// The drawn shape of `rapids_drawn`, four corners and no rectangle, engraved
/// 0.8 below the face up, or below the crown of a round bar.
#[test]
fn a_drawn_engraving_is_cut_on_its_line_at_0_and_180() {
    for section in [NARROW, WIDE, ROUND, WIDE_ROUND] {
        let (shape, deep, thick) = section;
        let across = if shape == BarShape::Round { thick } else { deep.hypot(thick) };
        for degrees in [0.0, 180.0] {
            let what = format!("{section:?} {degrees}");
            let p = drawn(section, true, 60.0, vec![to("t", degrees), of_kind("engraving")]);
            let built = build(&p, "engraving", Part::Pocket).unwrap();
            let cuts = cuts_at(&built, degrees, travel(across, true, 5.0), &what);
            let side = if degrees == 0.0 { 1.0 } else { -1.0 };
            let ring = [[60.0, -9.0], [76.0, -7.5], [73.0, 2.0], [60.5, -1.0]].map(|[x, y]: [f64; 2]| [x + 29.0, side * y]);
            engraves(&cuts, &ring, thick / 2.0 - 0.8, &what);
            assert_eq!(built.gcode, build(&p, "engraving", Part::Pocket).unwrap().gcode, "{what}");
        }
        for degrees in [90.0, 270.0, 30.0, 200.0] {
            let p = drawn(section, true, 60.0, vec![to("t", degrees), of_kind("engraving")]);
            let why = build(&p, "engraving", Part::Pocket).map(|b| b.gcode).unwrap_err();
            let [why] = why.as_slice() else { panic!("{why:?}") };
            assert!(why.contains(if degrees % 90.0 == 0.0 { "drawn shapes are not cut with the" } else { "Drawn shapes are not cut with the bar turned to" }), "{why}");
        }
    }
}

/// Round a part's outline, the box's top 40 by 18, to a depth typed. A
/// contour that takes its heights from the part goes outside its outline,
/// whatever side it had: as far off it as the bit is wide where it goes in.
#[test]
fn a_v_bit_goes_round_a_parts_outline_at_every_quarter_angle() {
    let round_it = |p: &Project| {
        let task = serde_json::json!({ "type": "contour", "side": "on", "depth": 0.8, "toolId": "t-vbit" });
        let mut step = tied(step("line", vec![shape(p, FeatureKind::Outline)], serde_json::from_value(task).unwrap()));
        step.from_model.as_mut().unwrap().depths = [(shape(p, FeatureKind::Outline), 6.5)].into();
        step
    };
    for size in [BAR, ROUND_BAR] {
        for (degrees, face) in [(0.0, Face::Top), (90.0, Face::Back), (180.0, Face::Bottom), (270.0, Face::Front)] {
            // Its top at the bar's middle and a few mm off it.
            let way = Way { degrees, at: [26.0, 15.0], lift: 9.0, ..PLAIN };
            let mut p = held_from(way, size, &[face], &[]);
            with_a_row_for_the_v_bit(&mut p);
            let p = with(&p, vec![turn_to("t", degrees), round_it(&p)]);
            let what = format!("{size:?} {degrees}");
            let built = build(&p, "line", Part::Pocket).unwrap_or_else(|why| panic!("{what}: {why:?}"));
            let across = if size == ROUND_BAR { 44.0 } else { 44f64.hypot(30.0) };
            let cuts = cuts_at(&built, degrees, travel(across, false, 5.0), &what);
            let ring = [[0.0, 0.0], [BOX[0], 0.0], [BOX[0], BOX[1]], [0.0, BOX[1]]].map(|[x, y]| {
                let at = way.in_the_file([x, y, BOX[2]], size);
                [at[0], at[1]]
            });
            let high = if degrees % 180.0 == 0.0 { size[2] } else { size[1] };
            // Its tip 0.1 across, its cone 60 degrees.
            let beside = 0.05 + 6.5 * 30f64.to_radians().tan();
            let middle = way.in_the_file([BOX[0] / 2.0, BOX[1] / 2.0, BOX[2]], size);
            for p in cuts.iter().flat_map(|s| [s.from, s.to]) {
                assert!((off(&ring, p) - beside).abs() < 7e-3, "{what}: {p:?}");
                let out = [0, 1].map(|k| (p[k] - middle[k]).abs() - BOX[k] / 2.0);
                assert!(out[0].max(out[1]) > 2.0, "{what}: {p:?} inside");
            }
            for k in 0..2 {
                let [low, high] = ends(&cuts, k);
                assert!((middle[k] - low - BOX[k] / 2.0 - beside).abs() < 2e-3 && (high - middle[k] - BOX[k] / 2.0 - beside).abs() < 2e-3, "{what}: {low} {high}");
            }
            let deep = ends(&cuts, 2)[0];
            assert!((deep - (high / 2.0 - 6.5)).abs() < 1.5e-3, "{what}: {deep}");
            assert_eq!(built.gcode, build(&p, "line", Part::Pocket).unwrap().gcode, "{what}");
        }
        let way = Way { degrees: 30.0, at: [20.0, 12.0], lift: 8.0, ..PLAIN };
        let mut p = held(way, size);
        with_a_row_for_the_v_bit(&mut p);
        let p = with(&p, vec![turn_to("t", 30.0), round_it(&p)]);
        assert_eq!(
            build(&p, "line", Part::Pocket).map(|b| b.gcode).unwrap_err(),
            ["A contour on a part's shapes is not built yet with the bar turned to 30°: a drilling and a pocket of its flat areas are. Use one of those, or cut it with the bar at 0°, 90°, 180° or 270°."]
        );
    }
}
