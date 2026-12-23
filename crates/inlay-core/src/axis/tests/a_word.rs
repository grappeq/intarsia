//! The A word: a turn as a move, as the post writes it, as the reader gives
//! it back and refuses it, as the lint holds it, and how long it takes.

use crate::gcode::{interpret, interpret_at, interpret_on_axis, Interpreted, Turned};
use crate::post::carvera::{lint, lint_on_axis, write, MAX_LINE_LENGTH};
use crate::toolpath::{fit_arcs, measured_from, thin, Move, Program, ProgramTool, ARC_FIT_TOLERANCE, THIN_TOLERANCE};
use crate::tools::fixtures::end_mill;

/// The height of travel of the files here, counted from the axis.
const TRAVEL: f64 = 38.5;

fn program(moves: Vec<Move>) -> Program {
    Program {
        name: "Bar - A to B - pocket".into(),
        origin: Some("Y0 and Z0 on the axis, A0: as it first lay".into()),
        side: Vec::new(),
        tools: vec![ProgramTool { number: 1, tool: end_mill() }],
        safe_z: TRAVEL,
        moves,
    }
}

/// A tool put in, and taken to the height of travel by a line of its own.
fn tool(number: u32) -> Vec<Move> {
    vec![Move::ToolChange { number }, Move::SpindleOn { rpm: 12000 }, Move::RapidZ { z: TRAVEL }]
}

/// A cut from (`x`, 1) along a slanting line and an arc, between two stands
/// at the height of travel.
fn cut(x: f64) -> Vec<Move> {
    vec![
        Move::RapidXy { to: [x, 1.0] },
        Move::Rapid { to: [x, 1.0, TRAVEL] },
        Move::Feed { to: [x, 1.0, 8.0], feed: 300.0 },
        Move::Feed { to: [x + 7.0, 4.0, 8.0], feed: 300.0 },
        Move::Arc { to: [x + 9.0, 6.0, 7.5], center: [x + 7.0, 6.0], clockwise: false, feed: 300.0 },
        Move::Rapid { to: [x + 9.0, 6.0, TRAVEL] },
    ]
}

/// Two tools: the first cuts at 0 (said twice), 90 and -90, the second at -90.
fn two_tools() -> Program {
    let turn = |a: f64| vec![Move::Turn { a }];
    program(
        [
            tool(1),
            turn(0.0),
            cut(50.0),
            turn(-0.0),
            cut(60.0),
            turn(90.0),
            cut(50.0),
            turn(-90.0),
            cut(50.0),
            vec![Move::SpindleOff],
            tool(2),
            turn(-90.0),
            cut(55.0),
            vec![Move::SpindleOff],
        ]
        .concat(),
    )
}

fn read(text: &str) -> Interpreted {
    interpret_on_axis(text, [0.0; 3], TRAVEL).unwrap_or_else(|e| panic!("{e}\n{text}"))
}

#[test]
fn a_turn_is_a_line_of_its_own_and_said_once() {
    let text = write(&two_tools());
    assert_eq!(text, write(&two_tools()));
    let lines: Vec<&str> = text.lines().filter(|l| !l.starts_with('(')).collect();
    let turns: Vec<&str> = lines.iter().filter(|l| l.contains('A')).copied().collect();
    // The second 0 is left out, and the angle is said again after the change.
    assert_eq!(turns, ["G0 A0.000", "G0 A90.000", "G0 A-90.000", "G0 A-90.000"]);
    let start = lines.iter().position(|l| *l == "M6 T1").unwrap();
    assert_eq!(
        lines[start..start + 6],
        ["M6 T1", "S12000 M3", "G0 Z38.500", "G0 A0.000", "G0 X50.000 Y1.000", "G1 Z8.000 F300"]
    );
    let again = lines.iter().position(|l| *l == "M6 T2").unwrap();
    assert_eq!(lines[again + 2..again + 5], ["G0 Z38.500", "G0 A-90.000", "G0 X55.000 Y1.000"]);
}

#[test]
fn an_angle_is_written_to_three_places_and_never_as_minus_zero() {
    for (a, line) in [(-0.0004, "G0 A0.000"), (30.0, "G0 A30.000"), (33.33349, "G0 A33.333"), (-7.5, "G0 A-7.500"), (359.9996, "G0 A360.000")] {
        let text = write(&program([tool(1), vec![Move::Turn { a }], cut(50.0), vec![Move::SpindleOff]].concat()));
        assert!(text.lines().any(|l| l == line), "{a}: {text}");
        assert_eq!(lint_on_axis(&text), Vec::<String>::new());
        assert_eq!(read(&text).turns.len(), 1);
    }
}

/// A turn is a rapid to the firmware: the cut after it says its feed, with
/// no other rapid between.
#[test]
fn the_feed_is_said_again_after_a_turn() {
    let moves = [
        tool(1),
        vec![Move::Turn { a: 0.0 }],
        cut(50.0),
        vec![
            Move::Feed { to: [70.0, 2.0, TRAVEL], feed: 300.0 },
            Move::Turn { a: 45.0 },
            Move::Feed { to: [80.0, 5.0, TRAVEL], feed: 300.0 },
            Move::SpindleOff,
        ],
    ]
    .concat();
    let text = write(&program(moves));
    assert!(text.contains("G0 A45.000\nG1 X80.000 Y5.000 F300\n"), "{text}");
    read(&text);
}

#[test]
fn a_file_on_the_axis_has_no_g54_and_one_on_the_bed_keeps_it() {
    let on_axis = two_tools();
    assert!(on_axis.on_axis());
    let text = write(&on_axis);
    assert!(!text.contains("G54") && !text.contains("G92"));
    assert!(text.lines().all(|l| l.len() <= MAX_LINE_LENGTH));
    assert_eq!(lint_on_axis(&text), Vec::<String>::new());

    let mut bed = on_axis;
    bed.moves.retain(|m| !matches!(m, Move::Turn { .. } | Move::RapidZ { .. }));
    assert!(!bed.on_axis());
    let text = write(&bed);
    assert_eq!(text.matches("G54").count(), 1);
    interpret(&text).unwrap();
}

#[test]
fn a_turn_moves_nothing_and_no_curve_or_cut_is_joined_across_it() {
    // A quarter circle in short cuts, and a straight cut, each broken by a turn.
    let round: Vec<[f64; 3]> = (0..=40).map(|i| f64::from(i) * 2.25_f64.to_radians()).map(|a| [10.0 * a.cos(), 10.0 * a.sin(), -1.0]).collect();
    let straight: Vec<[f64; 3]> = (1..=20).map(|i| [-f64::from(i), 10.0 - 0.5 * f64::from(i), -1.0]).collect();
    for (points, half) in [(&round, 20), (&straight, 10)] {
        let feeds = |points: &[[f64; 3]]| points.iter().map(|&to| Move::Feed { to, feed: 500.0 }).collect::<Vec<_>>();
        let start = vec![Move::Rapid { to: points[0] }];
        let turn = vec![Move::Turn { a: 30.0 }];
        let moves = [start, feeds(&points[1..=half]), turn, feeds(&points[half + 1..])].concat();
        let made = thin(&fit_arcs(&moves, ARC_FIT_TOLERANCE), THIN_TOLERANCE);
        let at = made.iter().position(|m| matches!(m, Move::Turn { a } if *a == 30.0)).expect("the turn is dropped");
        assert_eq!((made.len(), at), (4, 2), "{made:?}");
        // The cut before it ends where the tool stood at the turn.
        assert!(matches!(made[1], Move::Arc { to, .. } | Move::Feed { to, .. } if to == points[half]), "{made:?}");

        let moved = measured_from(&made, [3.0, 4.0, 5.0]);
        assert_eq!(moved[2], Move::Turn { a: 30.0 });
        assert!(matches!(moved[1], Move::Arc { to, .. } | Move::Feed { to, .. } if to[2] == -6.0));
    }
    assert_eq!(measured_from(&[Move::RapidZ { z: 9.0 }], [3.0, 4.0, 5.0]), [Move::RapidZ { z: 4.0 }]);
}

#[test]
fn the_reader_gives_each_angle_with_its_place_and_its_line() {
    let text = write(&two_tools());
    let out = read(&text);
    let said: Vec<(f64, u32)> = out.turns.iter().map(|t| (t.a, t.tool)).collect();
    assert_eq!(said, [(0.0, 1), (90.0, 1), (-90.0, 1), (-90.0, 2)]);
    for t in &out.turns {
        assert!(text.lines().nth(t.line as usize - 1).unwrap().starts_with("G0 A"));
        // Every segment before it is of an earlier line, every one after of a later.
        assert!(out.segments[..t.before].iter().all(|s| s.line < t.line));
        assert!(out.segments[t.before..].iter().all(|s| s.line > t.line));
    }
    for (i, s) in out.segments.iter().enumerate() {
        let last = out.turns.iter().rev().find(|t| t.line < s.line).unwrap();
        assert_eq!(out.angle_at(i), Some(last.a));
    }
    // The rise after a change is no segment: the tool comes down from the
    // height the file said, over the place it was taken to.
    assert_eq!((out.segments[0].from, out.segments[0].to), ([50.0, 1.0, TRAVEL], [50.0, 1.0, 8.0]));
    assert!(out.segments.iter().all(|s| s.from[2] <= TRAVEL && s.to[2] <= TRAVEL));
    // The arc is in pieces, and the angle holds for each.
    assert!(out.segments.len() > 20);
}

/// The height of travel is a Z of the file, whatever origin it is read with.
#[test]
fn a_file_reads_the_same_from_another_origin() {
    let text = write(&two_tools());
    let (here, there) = (read(&text), interpret_on_axis(&text, [-44.0, 20.0, -10.0], TRAVEL).unwrap());
    assert_eq!(here.turns, there.turns);
    assert_eq!(here.segments.len(), there.segments.len());
    assert_eq!(there.segments[0].from, [6.0, 21.0, TRAVEL - 10.0]);
    // A height with more places than the file writes is the height it writes.
    assert_eq!(interpret_on_axis(&text, [0.0; 3], TRAVEL + 0.0004).unwrap(), here);
}

const HEAD: &str = "G90 G94\nG17\nG21\nM6 T1\nS12000 M3\n";
const TAIL: &str = "G0 Z38.500\nM5\nG28\nM30\n";

fn refused(body: &str) -> (u32, String) {
    let text = format!("{HEAD}{body}{TAIL}");
    let e = interpret_on_axis(&text, [0.0; 3], TRAVEL).expect_err(body);
    (e.line, e.message)
}

#[test]
fn the_reader_refuses_an_a_that_is_not_alone_on_a_rapid() {
    let up = "G0 Z38.500\nG0 X50.000 Y1.000\n";
    for (line, words) in [
        ("G0 X5.000 A30.000", "beside X, Y or Z"),
        ("G0 A30.000 Z40.000", "beside X, Y or Z"),
        ("G1 A30.000 F600", "an A on a cut"),
        ("G1 X5.000 A30.000 F600", "an A on a cut"),
        ("G2 X55.000 Y6.000 I0.000 J5.000 A30.000 F600", "an A on an arc"),
        ("G3 X55.000 Y6.000 I0.000 J5.000 A30.000 F600", "an A on an arc"),
        ("G0 A360.001", "further than one turn"),
        ("G0 A-400.000", "further than one turn"),
        ("G0 A30", "three places"),
        ("G0 A30.00", "three places"),
        ("G0 A-0.000", "three places"),
        ("G0 A030.000", "three places"),
        ("G0 A30.000 F600", "three places"),
        ("G0 A30.000 M5", "three places"),
        ("A30.000", "three places"),
        ("G92 A0.000", "G92 is not supported"),
        ("G54", "G54"),
    ] {
        let (at, message) = refused(&format!("{up}{line}\n"));
        assert!(at == 8 && message.contains(words), "{line}: line {at}: {message}");
    }
    for a in ["360.000", "-360.000", "0.000", "12.345"] {
        read(&format!("{HEAD}{up}G0 A{a}\n{TAIL}"));
    }
}

#[test]
fn a_turn_below_the_height_of_travel_is_refused() {
    for low in ["G0 Z38.499\n", "G1 Z8.000 F300\n", "G1 Z38.000 F300\nG1 X60.000\n"] {
        let (_, message) = refused(&format!("G0 Z38.500\nG0 A0.000\nG0 X50.000 Y1.000\n{low}G0 A90.000\n"));
        assert!(message.contains("below the height of travel, Z38.500"), "{message}");
    }
    read(&format!("{HEAD}G0 Z38.500\nG0 A0.000\nG0 X50.000 Y1.000\nG1 Z8.000 F300\nG0 Z40.000\nG0 A90.000\n{TAIL}"));
    // A height that is no number is one no tool is above.
    assert!(interpret_on_axis(&format!("{HEAD}G0 Z38.500\nG0 A0.000\n{TAIL}"), [0.0; 3], f64::NAN).is_err());
}

#[test]
fn a_turn_waits_until_the_file_has_said_the_height_after_a_change_of_tool() {
    let not_said = "before the file has said the height of travel";
    // The first tool: straight away, and after going across at the height the change left.
    for body in ["G0 A0.000\n", "G0 X50.000 Y1.000\nG0 A0.000\n"] {
        let (_, message) = refused(body);
        assert!(message.contains(not_said), "{message}");
    }
    read(&format!("{HEAD}G0 Z38.500\nG0 A0.000\n{TAIL}").replace(TAIL, "M5\nG28\nM30\n"));
    read(&format!("{HEAD}G0 X50.000 Y1.000\nG0 Z38.500\nG0 A0.000\n{TAIL}"));

    // The second: what was said with the first tool in does not hold.
    let first = "G0 Z38.500\nG0 A0.000\nG0 X50.000 Y1.000\nM5\nM6 T2\nS9000 M3\n";
    let (at, message) = refused(&format!("{first}G0 A90.000\nG0 X50.000 Y1.000\n"));
    assert!(at == 12 && message.contains(not_said), "{at}: {message}");
    let out = read(&format!("{HEAD}{first}G0 Z38.500\nG0 A90.000\nG0 X50.000 Y1.000\n{TAIL}"));
    assert_eq!(out.turns[1], Turned { a: 90.0, before: 0, tool: 2, line: 13 });
    // Nor what was said before the spindle went to its clearance place.
    let text = format!("{HEAD}G0 Z38.500\nM5\nG28\nG0 A90.000\nM30\n");
    assert!(interpret_on_axis(&text, [0.0; 3], TRAVEL).unwrap_err().message.contains(not_said));
}

#[test]
fn the_rise_after_a_change_is_to_the_height_of_travel_and_makes_no_segment() {
    let (at, message) = refused("G0 Z38.499\n");
    assert!(at == 6 && message.contains("over a place not known"), "{message}");
    // Only as a rapid in Z alone.
    assert!(refused("G1 Z38.500 F300\n").1.contains("both X and Y"));
    assert!(refused("G0 X5.000 Z38.500\n").1.contains("both X and Y"));
    let out = read(&format!("{HEAD}G0 Z40.000\nG0 A0.000\nG0 X50.000 Y1.000\nG0 Z38.500\nM5\nG28\nM30\n"));
    assert_eq!(out.segments.len(), 1);
    assert_eq!(out.segments[0].from, [50.0, 1.0, 40.0]);
}

#[test]
fn a_turn_needs_a_tool_and_the_units() {
    let no_tool = interpret_on_axis("G90 G94\nG21\nG0 A0.000\n", [0.0; 3], TRAVEL).unwrap_err();
    assert!(no_tool.message.contains("before a tool"));
    let no_units = interpret_on_axis("M6 T1\nS1000 M3\nG0 A0.000\n", [0.0; 3], TRAVEL).unwrap_err();
    assert!(no_units.message.contains("G21"));
}

/// The bed's reader has no A and no rise in Z alone after a change, with the
/// words it always had.
#[test]
fn a_file_on_the_bed_with_an_a_is_refused_as_it_was() {
    let head = format!("{HEAD}G54\n");
    for (line, word) in [("G0 A30.000", "A30.000"), ("G0 X1.000 A5", "A5"), ("G1 A30.000 F600", "A30.000")] {
        let text = format!("{head}G0 X50.000 Y1.000\nG0 Z38.500\n{line}\n{TAIL}");
        for e in [interpret(&text).unwrap_err(), interpret_at(&text, [1.0, 2.0, 3.0]).unwrap_err()] {
            assert_eq!((e.line, e.message), (9, format!("{word} is not supported")));
        }
    }
    let rise = interpret(&format!("{head}G0 Z38.500\n{TAIL}")).unwrap_err();
    assert_eq!(rise.message, "the first move after a tool change must give both X and Y");
    let no_offset = interpret(&format!("{HEAD}G0 X50.000 Y1.000\n{TAIL}")).unwrap_err();
    assert_eq!(no_offset.message, "motion before the work offset (G54) was selected");
}

#[test]
fn the_lint_holds_what_a_file_on_the_axis_may_say() {
    let text = write(&two_tools());
    assert_eq!(lint_on_axis(&text), Vec::<String>::new());
    let found = |text: &str, words: &str| {
        let problems = lint_on_axis(text);
        assert!(problems.iter().any(|p| p.contains(words)), "{words}: {problems:?}");
    };

    let none: String = text.lines().filter(|l| !l.starts_with("G0 A")).map(|l| format!("{l}\n")).collect();
    // Its comments still hold an A, which is none of the file's.
    assert!(none.contains(" A "));
    found(&none, "no A word");
    for line in ["G54", "S12000 M3 G54", "G55", "G59.1"] {
        found(&text.replace("S12000 M3", &format!("S12000 M3\n{line}")), "no G54");
    }
    found(&text.replace("G0 A90.000", "G92.4 A0.000 R0"), "G92");
    for line in ["G0 A90.00", "G0 A90", "G0 A90.0000", "G0 A-0.000", "G0 X5.000 A90.000", "G0 A90.000 Z40.000", "G1 A90.000 F600", "A90.000", "G0  A90.000"] {
        found(&text.replace("G0 A90.000", line), "three places");
    }
    found(&text.replace("G0 A90.000", "G0 A720.000"), "within one turn");
    // A comment that ends early for some reader of it.
    for line in ["(turned; A90)", "(side) A90.000", "(A90", "(a (b) A90)"] {
        found(&format!("{line}\n{text}"), "comment");
    }
    found(&format!("{}\n{text}", format_args!("({})", "x".repeat(127))), "128");
}

/// The lint as the bed's files are held to it says of an A and of a G54
/// what it said.
#[test]
fn the_lint_of_the_bed_is_as_it_was() {
    for line in ["G54", "G0 A90.000", "G0 A90", "(turned; A90)", "G0 X1.000 A2"] {
        assert_eq!(lint(line), Vec::<String>::new(), "{line}");
    }
}

#[test]
fn the_time_of_the_turns_is_how_far_each_goes_at_the_speed_of_a() {
    let turns = |angles: &[&str]| {
        let body: String = angles.iter().map(|a| format!("G0 A{a}\n")).collect();
        read(&format!("{HEAD}G0 Z38.500\nG0 X50.000 Y1.000\n{body}{TAIL}"))
    };
    // 90, 260 and back 340: 690 degrees at 1800 a minute, 23 seconds.
    let out = turns(&["0.000", "90.000", "350.000", "10.000"]);
    assert!((out.turn_minutes(1800.0, None) * 60.0 - 23.0).abs() < 1e-9);
    // The first is from 0, and one the other way takes as long.
    assert!((turns(&["-90.000"]).turn_minutes(1800.0, None) * 60.0 - 3.0).abs() < 1e-9);
    assert!((turns(&["33.300"]).turn_minutes(1000.0, None) - 0.0333).abs() < 1e-12);

    // By the tool in, and beside the time of the moves, which holds no turn.
    let out = read(&write(&two_tools()));
    assert!((out.turn_minutes(1800.0, Some(1)) - 270.0 / 1800.0).abs() < 1e-12);
    assert_eq!(out.turn_minutes(1800.0, Some(2)), 0.0);
    let still = Interpreted { turns: Vec::new(), ..out.clone() };
    assert_eq!((still.minutes(3000.0), still.turn_minutes(1800.0, None)), (out.minutes(3000.0), 0.0));
}
