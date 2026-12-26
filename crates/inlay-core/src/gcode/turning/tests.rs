//! Cuts that turn the 4th axis, read from lines written by hand.

use super::*;
use crate::gcode::{interpret, interpret_on_axis};

const TRAVEL: f64 = 38.5;
const HEAD: &str = "G90 G94\nG17\nG21\nG53 G0 Z-3.000\nG53 G0 Y-20.000\nM6 T1\nS12000 M3\n";
/// The bar turned, and the way out to the height of travel.
const OUT: &str = "G0 A0.000\nG0 X50.000\nG0 Z38.500\nG0 Y0.000\n";
const TAIL: &str = "G0 Z38.500\nM5\nG53 G0 Y-20.000\nG53 G0 Z-3.000\nG28\nM30\n";

fn read(body: &str) -> Interpreted {
    let text = format!("{HEAD}{OUT}{body}{TAIL}");
    interpret_on_axis(&text, [0.0; 3], TRAVEL).unwrap_or_else(|e| panic!("{e}\n{text}"))
}

/// The line of `body`, counted from 1, that is refused, and why.
fn refused(body: &str) -> (u32, String) {
    let e = interpret_on_axis(&format!("{HEAD}{OUT}{body}{TAIL}"), [0.0; 3], TRAVEL).expect_err(body);
    (e.line - 11, e.message)
}

#[test]
fn a_cut_that_turns_is_a_segment_with_its_angles() {
    let out = read("G0 Z10.000\nG93\nG1 A360.000 F10.000\nG1 X60.000 Z5.000 A-30.500 F2.000\nG1 X50.000 F4\nG94\nG1 Z4.000 F300\n");
    let cuts: Vec<_> = out.segments.iter().filter(|s| !s.rapid).collect();
    assert_eq!(cuts.iter().map(|s| s.turns).collect::<Vec<_>>(), [Some([0.0, 360.0]), Some([360.0, -30.5]), None, None]);
    assert_eq!((cuts[0].from, cuts[0].to), ([50.0, 0.0, 10.0], [50.0, 0.0, 10.0]));
    assert_eq!((cuts[1].from, cuts[1].to), ([50.0, 0.0, 10.0], [60.0, 0.0, 5.0]));
    // A circle of 10 mm radius in a tenth of a minute.
    assert!((cuts[0].feed - 200.0 * std::f64::consts::PI).abs() < 1e-9);
    // A plain cut there is its way over its time too, and after G94 its F.
    assert_eq!((cuts[2].feed, cuts[3].feed), (40.0, 300.0));
    assert_eq!(out.turning.iter().map(|c| (c.segment, c.line, c.tool)).collect::<Vec<_>>(), [(1, 14, 1), (2, 15, 1)]);
    assert_eq!(out.segments[2].turns, out.turning[1].turns.into());
}

/// Each thing that is no cut the post writes, with its line.
#[test]
fn what_no_cut_says_is_refused_with_its_line() {
    for (body, line, words) in [
        ("G0 X5.000 A30.000\n", 1, "beside X, Y or Z"),
        ("G0 Y5.000 A30.000\n", 1, "beside X, Y or Z"),
        ("G0 A30.000 Z5.000\n", 1, "beside X, Y or Z"),
        ("G93\nG0 X5.000 A30.000\n", 2, "beside X, Y or Z"),
        ("G93\nG2 X55.000 Y5.000 I0.000 J5.000 A30.000 F6.000\n", 2, "an A on an arc"),
        ("G93\nG3 X55.000 Y5.000 I0.000 J5.000 A30.000 F6.000\n", 2, "an A on an arc"),
        ("G93\nG3 X55.000 Y5.000 I0.000 J5.000 F6.000\n", 2, "an arc under G93"),
        ("G93\nG1 A30 F6.000\n", 2, "three places"),
        ("G93\nG1 A30.00 F6.000\n", 2, "three places"),
        ("G93\nG1 A30.0000 F6.000\n", 2, "three places"),
        ("G93\nG1 A-0.000 F6.000\n", 2, "-0.000"),
        ("G93\nG1 X5.000 A30.000\n", 2, "with no F"),
        ("G93\nG1 X5.000 F6.000\nG1 X6.000\n", 3, "with no F"),
        ("G1 A30.000 F600\n", 1, "under G94"),
        ("G93\nG1 A30.000 F6.000\nG94\nG1 X5.000 A60.000 F600\n", 4, "under G94"),
        ("G93\nG1 A30.000 X5.000 F6.000\n", 2, "stands after X, Y and Z"),
        ("G93\nG1 X5.0 A30.000 F6.000\n", 2, "stands after X, Y and Z"),
        ("G93\nG1 X5.000 A30.000 S9000 F6.000\n", 2, "stands after X, Y and Z"),
        ("G93\nG1 A30.000 F0\n", 2, "greater than 0"),
        // The tip on the axis: turned under it, it goes nowhere.
        ("G93\nG1 Z0.000 F6.000\nG1 A30.000 F6.000\n", 3, "goes nowhere"),
        ("G93\nG1 X50.000 F6.000\n", 2, "goes nowhere"),
        ("M5\nG93\nG1 A30.000 F6.000\n", 3, "spindle off"),
        // Neither carries over to the other.
        ("G1 X5.000 F600\nG93\nG1 X6.000 F6.000\nG94\nG1 X7.000\n", 5, "without a feed"),
        ("G93 X5.000\n", 1, "alone on a line"),
        ("G93\nG90 G94\n", 2, "alone on a line"),
        ("G93\nG1 A30.000 F6.000\nG0 A0.000\n", 3, "still in G93"),
        ("G93\nM5\nG53 G0 Z-3.000\n", 3, "still in G93"),
        ("G93\nG1 A400.000 F6.000\nG92.4 A0 S0\n", 3, "still in G93"),
        ("G0 A400.000\n", 1, "further than one turn"),
        ("G1 Z8.000 F60\nG92.4 A0 S0\n", 2, "height of travel"),
        ("G0 Z38.499\nG92.4 A0 S0\n", 2, "height of travel"),
        ("G92.4 A0 R0\n", 1, "G92.4 is not supported"),
        ("G92.4 A0.000 S0\n", 1, "G92.4 is not supported"),
        ("G92 A0 S0\n", 1, "G92 is not supported"),
        ("G92.4\n", 1, "G92.4 is not supported"),
    ] {
        let (at, message) = refused(body);
        assert!(at == line && message.contains(words), "{body}: line {at}: {message}");
    }
}

/// A tool put in anew has had no angle said, whatever the one before it had.
#[test]
fn a_cut_or_a_calling_back_before_any_turn_is_refused() {
    let change = "M5\nG53 G0 Y-20.000\nG53 G0 Z-3.000\nM6 T2\nS9000 M3\n";
    let out = "G0 X50.000\nG0 Z38.500\nG0 Y0.000\n";
    for then in ["G93\nG1 A30.000 F6.000\nG94\n", "G92.4 A0 S0\n"] {
        let (_, message) = refused(&format!("{change}{out}{then}"));
        assert!(message.contains("before any turn since the tool was put in"), "{message}");
        read(&format!("{change}G0 A0.000\n{out}{then}"));
        // Nor on the way out from the back.
        assert!(interpret_on_axis(&format!("{HEAD}G0 A0.000\n{then}{out}{TAIL}"), [0.0; 3], TRAVEL).is_err());
    }
}

#[test]
fn a_file_on_the_bed_takes_none_of_it() {
    let head = "G90 G94\nG17\nG21\nM6 T1\nS12000 M3\nG54\nG0 X50.000 Y1.000\nG0 Z38.500\n";
    let tail = "G0 Z38.500\nM5\nG28\nM30\n";
    for (line, words) in [("G93", "G93 is not supported"), ("G1 A30.000 F6.000", "A30.000 is not supported"), ("G92.4 A0 S0", "G92.4 is not supported")] {
        let e = interpret(&format!("{head}{line}\n{tail}")).unwrap_err();
        assert_eq!((e.line, e.message.as_str()), (9, words));
    }
    // A G94 among its lines is taken as it was, the feed in force with it.
    interpret(&format!("{head}G1 Z5.000 F600\nG94\nG1 X60.000\n{tail}")).unwrap();
}

#[test]
fn an_angle_is_called_back_by_whole_turns_and_keeps_its_sign() {
    for (a, left) in [
        (0.0, 0.0), (359.999, 359.999), (360.0, 360.0), (-360.0, -360.0), (360.001, 0.001), (720.0, 0.0), (-720.0, 0.0), (14_400.0, 0.0), (14_430.005, 30.005),
        (-400.25, -40.25), (-3_990.0, -30.0),
    ] {
        assert_eq!(called_back(a), left, "{a}");
        assert!(called_back(a).is_sign_positive() || left < 0.0, "{a}: a zero with a minus");
    }
}

#[test]
fn the_angle_is_what_said_it_last() {
    // Segments: down, 2 cuts, up, after the calling back over, after the turn over.
    let out = read("G0 Z10.000\nG93\nG1 A300.000 F9.000\nG1 A750.000 F9.000\nG94\nG0 Z38.500\nG92.4 A0 S0\nG0 X60.000\nG0 A-90.000\nG0 X70.000\n");
    let at: Vec<Option<f64>> = (0..out.segments.len()).map(|i| out.angle_at(i)).collect();
    assert_eq!(at, [0.0, 0.0, 300.0, 750.0, 30.0, -90.0, -90.0].map(Some));
    assert_eq!(out.angle_at(99), Some(-90.0));
    assert_eq!((out.called_back[0].a, out.called_back[0].before, out.called_back[0].line), (30.0, 4, 18));
}

#[test]
fn a_cut_takes_as_long_as_its_f_says_and_no_less_than_the_axis_needs() {
    let still = read("G0 Z10.000\n");
    let more = |out: &Interpreted, rate: f64| out.minutes(3000.0) + out.turn_minutes(rate, None) - still.minutes(3000.0) - still.turn_minutes(rate, None);
    // A turn in a quarter of a minute, where the axis takes a fifth, and a half.
    let out = read("G0 Z10.000\nG93\nG1 A360.000 F4.000\nG94\n");
    assert!((more(&out, 1800.0) - 0.25).abs() < 1e-12);
    assert!((more(&out, 720.0) - 0.5).abs() < 1e-12);
    // The feed read is the one asked for either way.
    assert_eq!(out.turning[0].minutes, 0.25);
    assert!((out.cutting_length() - still.cutting_length() - 20.0 * std::f64::consts::PI).abs() < 1e-9);

    // Turned on from where the cut ended, and from what is left of it.
    let out = read("G0 Z10.000\nG93\nG1 A360.000 F4.000\nG94\nG0 Z38.500\nG0 A180.000\n");
    assert!((more(&out, 1800.0) - 0.25 - 0.1).abs() < 1e-12);
    let out = read("G0 Z10.000\nG93\nG1 A3780.000 F0.4000\nG94\nG0 Z38.500\nG92.4 A0 S0\nG0 A0.000\n");
    assert!((more(&out, 1800.0) - 2.5 - 0.1).abs() < 1e-12, "{}", more(&out, 1800.0));
    // With each tool its own.
    assert_eq!((out.turn_minutes(1800.0, Some(1)), out.turn_minutes(1800.0, Some(2))), (out.turn_minutes(1800.0, None), 0.0));
    assert_eq!((out.moving_minutes(3000.0, Some(2)), out.cutting_length_with(Some(2))), (0.0, 0.0));
    assert_eq!(out.moving_minutes(3000.0, Some(1)), out.minutes(3000.0));
}

#[test]
fn only_a_line_as_the_post_writes_it_is_a_cut_that_turns() {
    for (line, a) in [("G1 A30.000 F6.000", 30.0), ("G1 X1.000 Y-2.000 Z3.000 A14400.000 F0.01234", 14_400.0), ("G1 Z3.000 A-1.500", -1.5)] {
        assert_eq!(cut_line(line), Some(a), "{line}");
    }
    for line in ["G1 X1.000 F600", "G0 A30.000", "G1 A30", "G1 A30.000 ", "G1  A30.000", "G1 A30.000 F", "G1 A30.000 Fx", "G1 B1.000 A30.000", "G1", "G1 A30.000 F6 F6"] {
        assert_eq!(cut_line(line), None, "{line}");
    }
}
