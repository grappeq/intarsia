//! Cuts that turn the 4th axis, from the move list to the text and back.

use super::*;
use crate::gcode::{interpret, interpret_on_axis, Interpreted, Segment};
use crate::post::carvera::{lint_on_axis, write, write_on_axis, MAX_LINE_LENGTH};
use crate::toolpath::{fit_arcs, fit_arcs_in_a_file, measured_from, thin, PathBuilder, Program, ProgramTool, ARC_FIT_TOLERANCE, THIN_TOLERANCE};
use crate::tools::fixtures::end_mill;

const TRAVEL: f64 = 38.5;
const BACK: f64 = -20.0;

fn program(moves: Vec<Move>) -> Program {
    let tools = [1, 2].map(|number| ProgramTool { number, tool: end_mill() }).to_vec();
    Program { name: "Bar".into(), origin: None, side: Vec::new(), tools, safe_z: TRAVEL, moves, as_laid: Vec::new() }
}

fn read(text: &str) -> Interpreted {
    interpret_on_axis(text, [0.0; 3], TRAVEL).unwrap_or_else(|e| panic!("{e}\n{text}"))
}

/// The lines of `moves` as they are written, from the first after the spindle
/// is started to the one before it stops for good, which pass the checks and
/// are written the same twice.
fn lines(moves: Vec<Move>) -> Vec<String> {
    let program = program(moves);
    let text = write_on_axis(&program, BACK, TRAVEL);
    assert_eq!(text, write_on_axis(&program, BACK, TRAVEL));
    assert_eq!(lint_on_axis(&text), Vec::<String>::new(), "{text}");
    read(&text);
    let from = text.find("S12000 M3\n").unwrap() + "S12000 M3\n".len();
    let to = text.rfind("M5\n").unwrap();
    text[from..to].lines().map(String::from).collect()
}

/// A path with its tool in and the bar at 0, standing at (`x`, 0) and `z`.
fn started(x: f64, z: f64) -> PathBuilder {
    let mut path = PathBuilder::new(TRAVEL);
    path.start_tool(1, 12000);
    path.turn_to(0.0);
    path.rapid_to([x, 0.0], z);
    path
}

/// A plunge beside the bar, a turn of A alone, X and A along 40 turns, Z and
/// A, all four with the tool off the axis, and a straight cut at the end.
fn every_kind() -> Vec<Move> {
    let mut path = started(10.0, 20.0);
    path.feed_to([10.0, 0.0, 8.0], 120.0);
    path.feed_turn_to([10.0, 0.0, 8.0], 360.0, 300.0);
    path.feed_turn_to([50.0, 0.0, 8.0], 14_760.0, 300.0);
    path.feed_turn_to([50.0, 0.0, 5.5], 14_600.5, 250.0);
    path.feed_turn_to([47.123, -3.25, 4.0], 14_987.654, 180.0);
    path.feed_to([40.0, -3.25, 4.0], 400.0);
    path.finish()
}

#[test]
fn cuts_that_turn_are_timed_and_the_angle_is_called_back_after_them() {
    let mut path = started(10.0, 20.0);
    path.feed_to([10.0, 0.0, 10.0], 100.0);
    // A circle of 62.832 mm at 628.32 is a tenth of a minute.
    path.feed_turn_to([10.0, 0.0, 10.0], 360.0, 200.0 * std::f64::consts::PI);
    // 3630 degrees at 10 mm, 633.555 mm, and 30 along: 634.265 mm, 10.095 minutes.
    path.feed_turn_to([40.0, 0.0, 10.0], 3_990.0, 62.832);
    path.feed_to([45.0, 0.0, 10.0], 500.0);
    let text = lines(path.finish());
    assert_eq!(
        text,
        [
            "G0 A0.000", "G0 X10.000", "G0 Z38.500", "G0 Y0.000", "G0 Z20.000", "G93", "G1 Z10.000 F10.000", "G1 A360.000 F10.000",
            "G1 X40.000 A3990.000 F0.09906", "G1 X45.000 F100.000", "G94", "G0 Z38.500", "G92.4 A0 S0",
        ]
    );
}

/// What each cut of `moves` is to be read back as: its ends, its angles where
/// it turns, and its feed, to the file's thousandths.
fn cuts(moves: &[Move]) -> Vec<(P3, P3, Option<[f64; 2]>, f64)> {
    let (mut at, mut angle) = ([f64::NAN; 3], f64::NAN);
    let mut found = Vec::new();
    for m in moves {
        match *m {
            Move::RapidXy { to } => (at[0], at[1]) = (to[0], to[1]),
            Move::Turn { a } => angle = a,
            Move::Unwind => angle = called_back(angle),
            Move::Rapid { to } => at = to,
            Move::Feed { to, feed } => {
                found.push((at, to, None, feed));
                at = to;
            }
            Move::FeedTurn { to, a, feed } => {
                found.push((at, to, Some([angle, a]), feed));
                (at, angle) = (to, a);
            }
            _ => {}
        }
    }
    found
}

fn same(read: &[&Segment], cuts: &[(P3, P3, Option<[f64; 2]>, f64)]) {
    assert_eq!(read.len(), cuts.len());
    for (s, (from, to, turns, feed)) in read.iter().zip(cuts) {
        for k in 0..3 {
            assert!((s.from[k] - from[k]).abs() < 6e-4 && (s.to[k] - to[k]).abs() < 6e-4, "{s:?} {from:?} {to:?}");
        }
        assert_eq!(s.turns.is_some(), turns.is_some(), "{s:?}");
        let (is, asked) = (s.turns.unwrap_or_default(), turns.unwrap_or_default());
        assert!((is[0] - asked[0]).abs() < 6e-4 && (is[1] - asked[1]).abs() < 6e-4, "{s:?} {turns:?}");
        // F is to four digits that count.
        assert!((s.feed / feed - 1.0).abs() < 6e-4, "{} for {feed}: {s:?}", s.feed);
    }
}

#[test]
fn a_list_with_every_kind_of_cut_reads_back_to_the_same_moves() {
    let moves = every_kind();
    let text = write_on_axis(&program(moves.clone()), BACK, TRAVEL);
    assert_eq!(lint_on_axis(&text), Vec::<String>::new());
    assert!(text.lines().all(|line| line.len() <= MAX_LINE_LENGTH));
    let out = read(&text);
    let made: Vec<&Segment> = out.segments.iter().filter(|s| !s.rapid).collect();
    same(&made, &cuts(&moves));
    assert_eq!(out.turning.len(), 4);
    assert_eq!(out.called_back.len(), 1);
    assert_eq!(out.called_back[0].a, 227.654);
    // What passes a list through before it is written changes none of it.
    assert_eq!(thin(&fit_arcs(&moves, ARC_FIT_TOLERANCE), THIN_TOLERANCE), moves);
}

/// Short straight cuts round a curve are one arc in a file that does not turn
/// the bar as it cuts. In a stretch that does they stay straight, before the
/// cut that turns and after it: the file passes its checks and reads back. In
/// the next stretch, at a locked angle, they are an arc again.
#[test]
fn no_arc_is_fitted_in_a_stretch_that_turns() {
    let curve = |path: &mut PathBuilder| {
        for k in 0..=24 {
            let a = f64::from(k) * 3.75_f64.to_radians();
            path.feed_to([30.0 + 6.0 * a.sin(), 6.0 - 6.0 * a.cos(), 8.0], 300.0);
        }
    };
    let arcs = |moves: &[Move]| moves.iter().filter(|m| matches!(m, Move::Arc { .. })).count();
    let made = |turned: bool| {
        let mut path = started(30.0, 20.0);
        curve(&mut path);
        if turned {
            path.feed_turn_to([36.0, 6.0, 8.0], 77.0, 300.0);
        }
        path.feed_to([30.0, 0.0, 8.0], 300.0);
        curve(&mut path);
        path.turn_to(77.0);
        path.rapid_to([30.0, 0.0], 20.0);
        curve(&mut path);
        thin(&fit_arcs_in_a_file(&path.finish(), ARC_FIT_TOLERANCE), THIN_TOLERANCE)
    };
    assert_eq!(arcs(&made(false)), 3);
    let moves = made(true);
    let next = moves.iter().rposition(|m| matches!(m, Move::Turn { .. })).unwrap();
    assert_eq!((arcs(&moves[..next]), arcs(&moves[next..])), (0, 1));
    let text = lines(moves).join("\n");
    assert_eq!(text.matches("G93").count(), 1);
}

/// Cuts of many sizes, straight ones among them, at no round number.
#[test]
fn many_cuts_read_back_to_the_same_ends_angles_and_feeds() {
    let mut seed = 7_u64;
    let mut any = |low: f64, high: f64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        low + (high - low) * ((seed >> 33) as f64 / (1_u64 << 31) as f64)
    };
    for _ in 0..40 {
        let mut path = started(any(5.0, 60.0), 20.0);
        for _ in 0..30 {
            let [x, y, z] = path.position().unwrap();
            let to = [if any(0.0, 1.0) < 0.5 { x } else { any(5.0, 60.0) }, if any(0.0, 1.0) < 0.7 { y } else { any(-9.0, 9.0) }, if any(0.0, 1.0) < 0.5 { z } else { any(2.0, 30.0) }];
            let feed = any(20.0, 1500.0);
            if any(0.0, 1.0) < 0.2 {
                path.feed_to(to, feed);
            } else {
                let far = if any(0.0, 1.0) < 0.3 { 9_000.0 } else { 200.0 };
                let a = path.angle().unwrap() + any(-far, far);
                path.feed_turn_to(to, a, feed);
            }
        }
        let moves = path.finish();
        let text = write_on_axis(&program(moves.clone()), BACK, TRAVEL);
        assert_eq!(lint_on_axis(&text), Vec::<String>::new());
        let out = read(&text);
        let made: Vec<&Segment> = out.segments.iter().filter(|s| !s.rapid).collect();
        same(&made, &cuts(&moves));
    }
}

/// X along the bar is measured from where the file has it. The axis is the
/// file's own Y0 and Z0 whatever frame it is read in, so the feed is the same.
#[test]
fn a_file_measured_from_another_place_reads_back_in_its_own_frame() {
    let moves = every_kind();
    let text = write_on_axis(&program(measured_from(&moves, [-42.0, 0.0, 0.0])), BACK, TRAVEL);
    assert!(text.contains("G0 X52.000\n"));
    let back = interpret_on_axis(&text, [-42.0, 0.0, 0.0], TRAVEL).unwrap();
    let made: Vec<&Segment> = back.segments.iter().filter(|s| !s.rapid).collect();
    same(&made, &cuts(&moves));
    let elsewhere = interpret_on_axis(&text, [3.0, 22.015, -9.5], TRAVEL).unwrap();
    assert_eq!(elsewhere.turning, back.turning);
    let feeds = |read: &Interpreted| read.segments.iter().map(|s| (s.feed, s.turns)).collect::<Vec<_>>();
    // Of a straight cut the way is the same too.
    assert_eq!(feeds(&elsewhere), feeds(&back));
}

/// Before and after a stretch that turns, each at a locked angle, the file is
/// what it is without it.
#[test]
fn a_stretch_at_a_locked_angle_is_written_as_it_was() {
    let flat = |path: &mut PathBuilder, a: f64| {
        path.turn_to(a);
        path.rapid_to([20.0, 1.0], 15.0);
        path.feed_to([20.0, 1.0, 9.0], 100.0);
        path.feed_to([30.0, 2.0, 9.0], 600.0);
    };
    let own = |a: f64| {
        let mut path = PathBuilder::new(TRAVEL);
        path.start_tool(1, 12000);
        flat(&mut path, a);
        lines(path.finish())
    };
    let mut path = PathBuilder::new(TRAVEL);
    path.start_tool(1, 12000);
    flat(&mut path, 90.0);
    path.turn_to(0.0);
    path.feed_turn_to([30.0, 2.0, TRAVEL], 800.0, 100.0);
    flat(&mut path, 80.0);
    let all = lines(path.finish());
    assert_eq!(all[..own(90.0).len()], own(90.0));
    let turned = all.iter().position(|l| l == "G93").unwrap();
    assert_eq!(all[turned - 1], "G0 A0.000");
    assert!(all[turned + 1].starts_with("G1 A800.000 F"), "{all:?}");
    // Called back to 80 it is at 80, and that is said again all the same.
    assert_eq!(all[turned + 2..turned + 5], ["G94", "G92.4 A0 S0", "G0 A80.000"]);
    assert_eq!(all[turned + 6..], ["G0 Z15.000", "G1 Z9.000 F100", "G1 X30.000 Y2.000 F600", "G0 Z38.500"]);
}

#[test]
fn g94_and_the_calling_back_come_before_a_change_of_tool_and_the_end() {
    let mut path = started(10.0, 8.0);
    path.feed_turn_to([10.0, 0.0, 8.0], 400.0, 100.0);
    // A rapid among the cuts, which are timed on either side of it.
    path.rapid_to([20.0, 0.0], 8.0);
    path.feed_turn_to([10.0, 0.0, 8.0], -400.0, 100.0);
    path.start_tool(2, 9000);
    path.turn_to(-40.0);
    path.rapid_to([10.0, 0.0], 8.0);
    path.feed_turn_to([10.0, 0.0, 8.0], -360.0, 100.0);
    let moves = path.finish();
    let text = lines(moves.clone()).join("\n");
    let back = "G94\nG0 Z38.500\nG92.4 A0 S0\nM5\nG53 G0 Y-20.000\nG53 G0 Z-3.000\nM6 T2\nS9000 M3\nG0 A-40.000\n";
    assert!(text.contains(back), "{text}");
    assert_eq!((text.matches("G93").count(), text.matches("G94").count()), (2, 2), "{text}");
    // At one turn exactly there is nothing to call back.
    assert!(text.ends_with("G94\nG0 Z38.500"), "{text}");
    let out = read(&write_on_axis(&program(moves), BACK, TRAVEL));
    assert_eq!(out.called_back.iter().map(|t| (t.a, t.tool)).collect::<Vec<_>>(), [(-40.0, 1)]);
}

/// A list may say it itself, between two passes, and it is said once.
#[test]
fn a_calling_back_the_list_says_is_written_once() {
    let mut moves = started(10.0, 8.0).finish();
    moves.truncate(moves.len() - 2);
    let pass = |x: f64, a: f64| [Move::Rapid { to: [x, 0.0, TRAVEL] }, Move::FeedTurn { to: [x, 0.0, TRAVEL], a, feed: 200.0 }];
    moves.extend(pass(12.0, 750.0));
    moves.push(Move::Unwind);
    moves.extend(pass(14.0, 390.0));
    moves.push(Move::SpindleOff);
    let text = lines(moves.clone());
    let [first, second] = [0, 1].map(|k| text.iter().enumerate().filter(|(_, l)| l.starts_with("G92")).nth(k).unwrap().0);
    assert_eq!(text[first - 1], "G94");
    assert_eq!((second, text.len()), (text.len() - 1, second + 1));
    let out = read(&write_on_axis(&program(moves), BACK, TRAVEL));
    assert_eq!(out.turning.iter().map(|c| c.turns).collect::<Vec<_>>(), [[0.0, 750.0], [30.0, 390.0]]);
}

#[test]
fn an_f_has_four_digits_that_count_and_three_places_at_least() {
    for (minutes, f) in [(0.001, "1000.000"), (1.0, "1.000"), (1.5, "0.6667"), (10.0, "0.1000"), (123.4, "0.008104"), (0.003, "333.333")] {
        assert_eq!(one_over(minutes).as_deref(), Some(f));
    }
    for none in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(one_over(none), None);
    }
}

/// What the post is given and cannot write is refused by both that check the
/// file: a cut that turns before any angle is said, one whose tip stands on
/// the axis, where no feed says how fast it turns, and an arc among them.
#[test]
fn what_cannot_be_timed_is_refused() {
    let base = |more: &[Move]| {
        let mut moves = started(10.0, 8.0).finish();
        moves.truncate(moves.len() - 2);
        moves.extend_from_slice(more);
        moves.extend([Move::Rapid { to: [10.0, 0.0, TRAVEL] }, Move::SpindleOff]);
        moves
    };
    let cut = Move::FeedTurn { to: [10.0, 0.0, 8.0], a: 90.0, feed: 100.0 };
    let mut unsaid = base(&[cut.clone()]);
    unsaid.retain(|m| !matches!(m, Move::Turn { .. }));
    let on_the_axis = base(&[Move::Feed { to: [10.0, 0.0, 0.0], feed: 50.0 }, Move::FeedTurn { to: [10.0, 0.0, 0.0], a: 90.0, feed: 100.0 }]);
    let arc = base(&[cut.clone(), Move::Arc { to: [15.0, 5.0, 8.0], center: [10.0, 5.0], clockwise: false, feed: 100.0 }]);
    let no_feed = base(&[Move::FeedTurn { to: [10.0, 0.0, 8.0], a: 90.0, feed: 0.0 }]);
    for (moves, words) in [(unsaid, "before any turn"), (on_the_axis, "no F"), (arc, "arc"), (no_feed, "no F")] {
        let program = program(moves);
        assert!(program.on_axis());
        let text = write_on_axis(&program, BACK, TRAVEL);
        let said = lint_on_axis(&text);
        assert!(said.iter().any(|p| p.contains(words)), "{words}: {said:?}");
        let e = interpret_on_axis(&text, [0.0; 3], TRAVEL).unwrap_err();
        assert!(e.message.contains(words), "{words}: {e}");
    }
    // For the bed it is none to read.
    assert!(interpret(&write(&program(base(&[cut])))).is_err());
}

#[test]
fn the_check_of_a_file_holds_what_goes_with_a_cut_that_turns() {
    let text = write_on_axis(&program(every_kind()), BACK, TRAVEL);
    let found = |from: &str, to: &str, words: &str| {
        assert!(text.contains(from), "{from}\n{text}");
        let problems = lint_on_axis(&text.replacen(from, to, 1));
        assert!(problems.iter().any(|p| p.contains(words)), "{from:?} {to:?}: {problems:?}");
    };
    let line = text.lines().find(|l| l.starts_with("G1 A360.000")).unwrap();
    for bad in [
        "G1 A360 F6.000", "G1 A-0.000 F6.000", "G1 A360.000 X12.000 F6.000", "G1 F6.000 A360.000", "G1 X12.00 A360.000 F6.000", "G0 X12.000 A360.000",
        "G1 A360.000 S9000 F6.000", "G2 X12.000 Y0.000 I1.000 J0.000 A360.000 F6.000", "G1 A360.000 A0.000 F6.000", "A360.000 F6.000",
    ] {
        found(line, bad, "an A must be");
    }
    found(line, "G1 A360.000", "no F");
    found("G93\n", "", "an A must be");
    found("G93\n", "G93\nG93\n", "stand in turn");
    found("G93\n", "G93 G1 X1.000 F1.000\n", "stand in turn");
    found("G94\nG0", "G0", "still in G93");
    found("G94\nG0", "G94\nG94\nG0", "stand in turn");
    found("G94\nG0", "G90 G94\nG0", "stand in turn");
    found("G0 A0.000\n", "", "before any turn");
    for other in ["G92.4 A0 R0", "G92.4 A0 S0 R0", "G92.4 A0.000 S0", "G92.4 A0", "G92 A0", "G92.4 S0 A0"] {
        found("G92.4 A0 S0", other, "G92 is not supported");
    }
    found("G92.4 A0 S0", "G92.4 A0 S0 (A)", "comment");
    // One wound past a turn by a turn alone is refused as it was.
    found("G92.4 A0 S0", "G0 A400.000", "within one turn");
}

#[test]
fn a_stretch_is_from_its_first_cut_to_its_last() {
    let (turn, cut) = (Move::Turn { a: 0.0 }, Move::Feed { to: [0.0; 3], feed: 1.0 });
    let (turned, up) = (Move::FeedTurn { to: [0.0; 3], a: 1.0, feed: 1.0 }, Move::Rapid { to: [0.0; 3] });
    let moves = [&turn, &cut, &up, &turn, &up, &cut, &turned, &up, &cut, &up, &Move::Unwind, &cut, &Move::SpindleOff, &turned].map(Clone::clone);
    assert_eq!(stretches(&moves), [[5, 8], [13, 13]]);
    assert_eq!(stretches(&moves[..4]), Vec::<[usize; 2]>::new());
}

/// The lock holds back every file with a cut that turns the bar, as the post
/// writes it: with one such cut among plain ones, with a cut wound past a
/// turn, and with a single cut through a part of a turn. A file that only
/// turns the bar between its cuts is given out.
#[test]
fn a_file_that_cuts_while_the_bar_turns_is_not_given_out() {
    let mut part_turn = started(10.0, 20.0);
    part_turn.feed_to([10.0, 0.0, 8.0], 120.0);
    part_turn.feed_turn_to([10.0, 0.0, 8.0], 45.0, 300.0);
    for (what, moves) in [("every kind", every_kind()), ("a part of a turn", part_turn.finish())] {
        let text = write_on_axis(&program(moves), BACK, TRAVEL);
        assert_eq!(crate::axis::not_given_out(&text), Some(crate::axis::TURNING_CUT_NOT_GIVEN_OUT), "{what}\n{text}");
    }
    let mut still = started(10.0, 20.0);
    still.feed_to([10.0, 0.0, 8.0], 120.0);
    still.turn_to(90.0);
    still.rapid_to([10.0, 0.0], 20.0);
    still.feed_to([10.0, 0.0, 8.0], 120.0);
    let text = write_on_axis(&program(still.finish()), BACK, TRAVEL);
    assert_eq!(crate::axis::not_given_out(&text), None, "{text}");
}
