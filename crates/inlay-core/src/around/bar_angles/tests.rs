//! The angles of a step's moves, held against the text of the file it is cut by and against
//! what the round stock is cut with. The lists that wind are in
//! `build::tests::grooves::bar_angles`; here is what has no angles.

use super::*;
use crate::axis::tests::run::{turned_bar, DRAWN};
use crate::axis::tests::slant::facing;
use crate::build::{build, Built, Part};
use crate::gcode::interpret;
use crate::timeline::{timeline, Timeline};
use crate::turn::tests::{board, pocket};
use crate::views::tests::round::to;

/// The angle the text of a file has as each of its lines begins and as it ends, line 1 at 0.
/// Before the first is said it is NaN.
fn said(gcode: &str) -> Vec<[f64; 2]> {
    let mut a = f64::NAN;
    let line = |line: &str| {
        let from = a;
        if line == "G92.4 A0 S0" {
            a = if a.abs() > 360.0 { a % 360.0 } else { a };
        } else if let Some(word) = line.split(' ').find(|word| word.starts_with('A') && !line.starts_with('(')) {
            a = word[1..].parse().unwrap();
        }
        [from, a]
    };
    gcode.lines().map(line).collect()
}

/// The angles of `segments`, held against the lines of `file` they are on and against each
/// other: one goes on where the last left off, but for a turn between the two and for
/// whole turns called back.
fn held(turned: &[[f64; 2]], segments: &[Segment], file: &Built, a_sign: f64) {
    assert_eq!(turned.len(), segments.len());
    let said = said(&file.gcode);
    for (s, turned) in segments.iter().zip(turned) {
        let of_line = said[s.line as usize - 1].map(|a| a * a_sign);
        assert!((0..2).all(|k| (turned[k] - of_line[k]).abs() < 1e-6), "line {}: {turned:?} {of_line:?}", s.line);
    }
    for (pair, at) in turned.windows(2).zip(segments.windows(2)) {
        let between = |lines: &[crate::gcode::Turned]| lines.iter().any(|t| at[0].line < t.line && t.line < at[1].line);
        let gone = pair[1][0] - pair[0][1];
        if between(&file.interpreted.turns) {
            continue;
        }
        let whole = (gone / 360.0).round() * 360.0;
        assert!((gone - whole).abs() < 1e-3 && (whole == 0.0 || between(&file.interpreted.called_back)), "line {}: {pair:?}", at[1].line);
    }
}

/// The angles of step `index` of a list, held as [`held`] does and equal to what the round
/// stock is cut with.
pub(crate) fn of_the_list(project: &Project, t: &Timeline, index: usize) -> Vec<[f64; 2]> {
    let went = &t.steps[index];
    let file = t.files[went.file.unwrap()].built.as_ref().unwrap();
    let turned = t.turned(&BarAngles::of(project).unwrap(), index);
    held(&turned, &went.segments, file, f64::from(module_of(project).a_sign));
    assert!(turned == t.cut_at(project, index), "{}", went.step_id);
    turned
}

/// The same of a step's own file.
pub(crate) fn of_its_file(project: &Project, step_id: &str, file: &Built) -> Vec<[f64; 2]> {
    let segments = &file.interpreted.segments;
    let turned = BarAngles::of(project).unwrap().turned(step_id, segments, &file.interpreted);
    held(&turned, segments, file, f64::from(module_of(project).a_sign));
    turned
}

#[test]
fn a_step_that_does_not_turn_the_bar_has_none() {
    // On the bed.
    let bed = board(vec![pocket("a", DRAWN, 1.0)]);
    assert_eq!(BarAngles::of(&bed), None);
    // On the axis, the bar turned before each step and in none.
    let p = turned_bar(vec![to("t30", 30.0), facing("f", 1.0), to("t0", 0.0), pocket("a", DRAWN, 1.0)]);
    let bar = BarAngles::of(&p).unwrap();
    let t = timeline(&p).unwrap();
    for index in 0..p.steps.len() {
        assert!(t.turned(&bar, index).is_empty(), "{index}");
    }
    assert!(!t.steps[1].segments.is_empty() && !t.steps[3].segments.is_empty());
    let own = build(&p, "a", Part::Pocket).unwrap();
    assert!(bar.turned("a", &own.interpreted.segments, &own.interpreted).is_empty());
    // No such step.
    assert!(t.turned(&bar, 9).is_empty());
}

/// A file that says no angle has none to give, though its step turns the bar.
#[test]
fn a_move_with_no_angle_said_before_it_gives_none_at_all() {
    let file = interpret("G90 G94\nG21\nM6 T1\nS12000 M3\nG54\nG0 X10.000 Y10.000\nG0 Z5.000\nG1 Z-1.000 F300\nG0 Z5.000\nM5\nG28\nM30\n").unwrap();
    let bar = BarAngles { a_sign: 1, between: vec!["x".into()] };
    assert!(file.segments.len() > 1);
    assert!(bar.turned("x", &file.segments, &file).is_empty());
    assert!(bar.turned("y", &file.segments, &file).is_empty());
}
