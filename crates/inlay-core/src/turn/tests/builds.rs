//! A step on drawn shapes after a turn: cut where the material's place says,
//! the way round any shape is cut, and its file says the side.

use super::*;
use crate::build::{build, Built, Part};
use crate::gcode::Segment;
use crate::project::{OriginX, OriginY, OriginZ};

/// The board's drawing turned by hand into the frame of a material turned
/// end for end along X and along Y, each outline wound as it was: what a
/// step after such a turn is to be cut from.
pub(super) fn drawn_turned(p: &Project, (along_x, along_y): (bool, bool)) -> Project {
    let mut q = p.clone();
    let design = q.design.as_mut().unwrap();
    let (w, h) = (design.width, design.height);
    for region in &mut design.regions {
        for ring in std::iter::once(&mut region.outer).chain(region.holes.iter_mut()) {
            for point in ring.iter_mut() {
                *point = [if along_x { w - point[0] } else { point[0] }, if along_y { h - point[1] } else { point[1] }];
            }
            if along_x != along_y {
                ring.reverse();
            }
        }
    }
    q
}

/// The moves of a file, without the lines they stand on.
pub(super) fn moves(built: &Built) -> Vec<Segment> {
    built.interpreted.segments.iter().map(|s| Segment { line: 0, ..s.clone() }).collect()
}

/// The box round a file's cutting moves at their deepest: [x0, y0, x1, y1].
fn deepest_box(built: &Built) -> [f64; 4] {
    let cuts: Vec<&Segment> = built.interpreted.segments.iter().filter(|s| !s.rapid).collect();
    let deepest = cuts.iter().map(|s| s.to[2]).fold(f64::INFINITY, f64::min);
    let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for s in cuts.iter().filter(|s| (s.from[2] - deepest).abs() < 1e-6 && (s.to[2] - deepest).abs() < 1e-6) {
        for p in [s.from, s.to] {
            b = [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])];
        }
    }
    b
}

/// The area the deepest pass of a contour goes round, with its sign: which
/// way round it runs. A mirrored file would run the other way.
pub(super) fn way_round(built: &Built) -> f64 {
    let cuts: Vec<&Segment> = built.interpreted.segments.iter().filter(|s| !s.rapid).collect();
    let deepest = cuts.iter().map(|s| s.to[2]).fold(f64::INFINITY, f64::min);
    cuts.iter()
        .filter(|s| (s.from[2] - deepest).abs() < 1e-6 && (s.to[2] - deepest).abs() < 1e-6)
        .map(|s| s.from[0] * s.to[1] - s.to[0] * s.from[1])
        .sum::<f64>()
        / 2.0
}

/// Lists to try: one turn about Y, one about X, and about X then about Y,
/// each with what it turns end for end and where it brings X and Y.
pub(super) fn turnings() -> Vec<(Vec<crate::project::Step>, (bool, bool))> {
    vec![
        (vec![turn("t", Axis::Y)], (true, false)),
        (vec![turn("t", Axis::X)], (false, true)),
        (vec![turn("t", Axis::X), turn("u", Axis::Y)], (true, true)),
    ]
}

/// The pocket of the L near the right of the board and the contour of the
/// rectangle near the lower left, each after the turns: each cut where the
/// material's place says (`w - x`, `h - y`), as the same step on the drawing
/// turned by hand is cut, and the contour the same way round as before a
/// turn, so climbing as it did.
#[test]
fn after_a_turn_a_drawn_shape_is_cut_at_its_place_from_the_side_up() {
    let (w, h) = (60.0, 40.0);
    for (turns, flips) in turnings() {
        for (id, cut) in [("pocket", pocket("pocket", 1, 2.0)), ("contour", contour("contour", 0, Vec::new()))] {
            let before = board(vec![cut.clone()]);
            let mut steps = turns.clone();
            steps.push(cut.clone());
            let after = board(steps);
            let (a, b) = (build(&before, id, Part::Pocket).unwrap(), build(&after, id, Part::Pocket).unwrap());
            // The same as the drawing turned by hand.
            let by_hand = build(&drawn_turned(&before, flips), id, Part::Pocket).unwrap();
            assert_eq!(moves(&b), moves(&by_hand), "{id} {flips:?}");
            // At the place the lie gives.
            let [x0, y0, x1, y1] = deepest_box(&a);
            let (x0, x1) = if flips.0 { (w - x1, w - x0) } else { (x0, x1) };
            let (y0, y1) = if flips.1 { (h - y1, h - y0) } else { (y0, y1) };
            let got = deepest_box(&b);
            for (g, want) in got.iter().zip([x0, y0, x1, y1]) {
                assert!((g - want).abs() < 2e-3, "{id} {flips:?}: {got:?} against {:?}", [x0, y0, x1, y1]);
            }
            if id == "contour" {
                let (was, now) = (way_round(&a), way_round(&b));
                assert!(was.abs() > 100.0 && was.signum() == now.signum(), "{flips:?}: {was} {now}");
            }
            // And the same twice.
            assert_eq!(build(&after, id, Part::Pocket).unwrap().gcode, b.gcode);
        }
    }
}

/// The header of a file after a turn says the side, how the material lies,
/// that the origin is taken on it as it lies, and with Z0 on the top what its
/// depths count on; its name says the side. Nothing of it with Z0 on the bed
/// but the side and the lie, which says the thickness already.
#[test]
fn a_file_after_a_turn_says_the_side_in_its_header_and_its_name() {
    let p = board(vec![pocket("a", 0, 1.0), turn("t", Axis::Y), pocket("b", 1, 1.0)]);
    let b = build(&p, "b", Part::Pocket).unwrap();
    let header: Vec<&str> = b.gcode.lines().take_while(|l| l.starts_with('(')).collect();
    for line in [
        "(Side 2 up, turned over about Y: the left edge is now on the right)",
        "(X0 Y0 and Z0 are taken on the stock as it lies now)",
        "(Its depths count on the stock being 6 mm thick, as the project says)",
    ] {
        assert!(header.contains(&line), "{line} not in {header:?}");
    }
    assert_eq!(b.file_name, "Test-board-03-side-2-b.cnc");
    assert!(crate::post::carvera::lint(&b.gcode).is_empty());
    // Before the turn, the file is the one it is without the turn but for
    // the side, in its name and in one line of its header.
    let a = build(&p, "a", Part::Pocket).unwrap();
    let alone = build(&board(vec![pocket("a", 0, 1.0), pocket("b", 1, 1.0)]), "a", Part::Pocket).unwrap();
    assert_eq!(without_side_one(&a.gcode), alone.gcode);
    assert_eq!((a.file_name.as_str(), alone.file_name.as_str()), ("Test-board-01-side-1-a.cnc", "Test-board-01-a.cnc"));
    assert!(!a.gcode.contains("ide 2") && !a.gcode.contains("as it lies") && !a.gcode.contains("Its depths count"));
    // Spun half round, the face first up is up again: the third side.
    let spun = board(vec![turn("t", Axis::X), turn("u", Axis::Y), pocket("b", 1, 1.0)]);
    let b = build(&spun, "b", Part::Pocket).unwrap();
    assert!(b.gcode.contains("(Side 3 up, spun half round: the left edge is now on the right, the front edge at the back)"));
    assert_eq!(b.file_name, "Test-board-03-side-3-b.cnc");
    // With Z0 on the bed, every file says to check the thickness already.
    let mut bed = p.clone();
    bed.base.origin.z = OriginZ::Bed;
    let b = build(&bed, "b", Part::Pocket).unwrap();
    assert!(b.gcode.contains("(Side 2 up,") && !b.gcode.contains("Its depths count"));
}

/// "Left" is the left of the material as it lies now: the file after a turn
/// is measured from the corner of the material as it lies, as it would be
/// with the drawing turned by hand.
#[test]
fn the_origin_is_taken_on_the_material_as_it_lies() {
    for (x, y) in [(OriginX::Right, OriginY::Bottom), (OriginX::Left, OriginY::Top), (OriginX::Middle, OriginY::Middle)] {
        for (turns, flips) in turnings() {
            let mut before = board(vec![pocket("b", 1, 2.0)]);
            before.base.origin.x = x;
            before.base.origin.y = y;
            let mut after = before.clone();
            after.steps = turns;
            after.steps.push(pocket("b", 1, 2.0));
            let b = build(&after, "b", Part::Pocket).unwrap();
            let by_hand = build(&drawn_turned(&before, flips), "b", Part::Pocket).unwrap();
            let body = |g: &str| g.lines().filter(|l| !l.starts_with('(')).map(String::from).collect::<Vec<_>>();
            assert_eq!(body(&b.gcode), body(&by_hand.gcode), "{x:?} {y:?} {flips:?}");
        }
    }
    // Measured from the right as it lies: the L, 40 to 55 from the left as
    // drawn, turned over about Y lies 5 to 20 from the left, -55 to -40 from
    // the right.
    let mut p = board(vec![turn("t", Axis::Y), pocket("b", 1, 2.0)]);
    p.base.origin.x = OriginX::Right;
    let b = build(&p, "b", Part::Pocket).unwrap();
    let xs: Vec<f64> = b.gcode.lines().filter(|l| l.starts_with("G1")).filter_map(|l| {
        l.split_whitespace().find_map(|w| w.strip_prefix('X')).and_then(|v| v.parse().ok())
    }).collect();
    let (lo, hi) = xs.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), x| (lo.min(*x), hi.max(*x)));
    assert!(lo > -55.0 && hi < -40.0 && lo < -50.0 && hi > -45.0, "{lo} {hi}");
}

/// A plug is cut from its own board: its file says no side, though its
/// inlay stands after a turn.
#[test]
fn a_plug_after_a_turn_says_no_side() {
    let mut p = crate::build::tests::vcarve_project(true);
    p.steps.insert(0, turn("t", Axis::Y));
    let plug = build(&p, "j", Part::Plug).unwrap();
    assert!(!plug.gcode.contains("Side 2") && !plug.file_name.contains("side"), "{}", plug.file_name);
    let pocket = build(&p, "j", Part::Pocket).unwrap();
    assert!(pocket.gcode.contains("(Side 2 up,") && pocket.file_name.contains("side-2"));
}
