//! The lock: every file given out, and a file that cuts while the bar turns
//! told from one at locked angles; and the angle of each step.

use super::*;
use crate::axis::{cuts_while_turning, not_given_out, step_angles, StepAngle, TURNING_CUTS_GIVEN_OUT, TURNING_CUT_NOT_GIVEN_OUT};

/// Lifted on the owner's word of 2026-12-27, and shut again on it alone.
#[test]
fn a_cut_while_the_bar_turns_is_given_out() {
    const { assert!(TURNING_CUTS_GIVEN_OUT) };
    let line = "Not given out: a cut while the bar turns has not been tried on this machine.";
    assert_eq!(TURNING_CUT_NOT_GIVEN_OUT, line);
    assert_eq!(not_given_out("G0 A90.000\nG1 X1.000 A95.000 F10\n"), None);
    assert_eq!(not_given_out("G0 A90.000\nG1 X1.000 F10\n"), None);
}

/// Alone, and between the lines of a file at a locked angle: the answer is
/// the same.
fn holds_a_turning_cut(line: &str) -> bool {
    let alone = cuts_while_turning(line);
    for end in ["\n", "\r\n"] {
        let file = ["(Bar)", "G21", "G0 A30.000", "G1 Z-1.000 F300", line, "G0 Z20.000", "M30", ""].join(end);
        assert_eq!(cuts_while_turning(&file), alone, "{line}");
    }
    alone
}

#[test]
fn a_plain_turn_a_comment_and_a_cut_with_no_a_are_no_turning_cut() {
    for line in [
        "",
        "G0 A90",
        "G0 A-90.5",
        "G0 A0.000",
        "G0 A322.500",
        "G1 X1 Y2 Z-3 F10",
        "G2 X1 Y2 I3 J4 F10",
        "G92 X0",
        "G90 G94",
        "G4 P93",
        "X93 Y92.4",
        "(A5 turned by G93 and G92.4)",
        "; G1 A5",
        "G1 X1 F10 (at A5)",
        "G1 X1 F10 ; at A5",
        "G0 A90 (to the back)",
        "G0 A90.000 ; to the back",
        "G0 A90 (one) (two)",
    ] {
        assert!(!holds_a_turning_cut(line), "{line}");
    }
}

#[test]
fn any_other_a_and_the_words_of_a_turning_cut_are_one() {
    for line in [
        "G1 X1 A5 F10",
        "G1 A5",
        "G1 A5 F10",
        "G0 X1 A5",
        "G0 A5 X1",
        "G2 X1 Y1 I1 J0 A5",
        "A5",
        "X1 A5",
        // A plain turn, spelled as the post does not.
        "G00 A5",
        "G0A5",
        "G0  A5",
        "G0 A 5",
        "G0 A+5",
        "G0 A5.",
        "G0 A.5",
        "G0 A5 F10",
        "G0 A",
        "G90 G0 A5",
        "N10 G0 A5",
        "g0 a5",
        "g1 x1 a5 f10",
        // The words of its own.
        "G93",
        "g93",
        "G93 G1 X1 F10",
        "G1 G93 X1",
        "G1X1G93",
        "G 93",
        "G093",
        "G93.1",
        "G92.4 A0 S0",
        "G92.4",
        "g92.4",
        "G92.40 S0",
        // Beside a comment, and a bracket that is never closed.
        "(back) G1 X1 A5",
        "G1 X1 (back) A5",
        "G0 A9(x)0",
        "G(x)93",
        "(a ; b) G1 A5",
        "(a (b) A5",
        "(never closed G1 A5",
        "(back\rG1 A5)",
        "G0 A90\rG1 X1 A5",
    ] {
        assert!(holds_a_turning_cut(line), "{line}");
    }
}

/// What the core writes: the bar cut at quarter angles and at a slant, with
/// the names of its steps full of what a turning cut would hold, and the same
/// list on the bed. None is taken for a file with a turning cut, and each is
/// once a cut in it turns.
#[test]
fn a_file_the_core_writes_at_locked_angles_holds_no_turning_cut() {
    use super::run::{by_hand, turned_bar, BACK, DRAWN};
    let mut top = pocket("top", DRAWN, 4.0);
    top.name = "G93 G1 A5".into();
    let quarter = turned_bar(vec![top.clone(), to("t90", 90.0), pocket("back", BACK, 9.0)]);
    let facing = super::slant::facing("faced", 1.0);
    let slant = turned_bar(vec![top, to("t", 37.5), facing]);
    for (p, turn) in [(&by_hand(&quarter), None), (&quarter, Some("\nG0 A90.000\n")), (&slant, Some("\nG0 A37.500\n"))] {
        let t = crate::timeline::timeline(p).unwrap();
        for file in &t.files {
            let text = &file.built.as_ref().unwrap_or_else(|| panic!("{:?}", file.errors)).gcode;
            assert!(!cuts_while_turning(text));
            let (before, after) = text.split_once("\nG1 ").unwrap();
            assert!(cuts_while_turning(&format!("{before}\nG1 A5.000 {after}")));
        }
        let all: String = t.files.iter().map(|file| file.built.as_ref().unwrap().gcode.as_str()).collect();
        assert!(turn.is_none_or(|turn| all.contains(turn)), "{turn:?}");
    }
}

#[test]
fn each_step_has_the_angle_it_is_cut_at() {
    let mut p = sized(bar(vec![
        pocket("a", 0, 1.0),
        to("t90", 90.0),
        pocket("b", 0, 1.0),
        to("again", 90.0),
        to("t180", 180.0),
        pocket("c", 1, 1.0),
        to("t-90", -90.0),
    ]));
    p.steps[4].suppressed = true;
    let said: Vec<_> = step_angles(&p)
        .unwrap()
        .into_iter()
        .map(|StepAngle { angle, turns_on_axis, turns_to }| (angle.degrees(), turns_on_axis, turns_to.map(Angle::degrees)))
        .collect();
    assert_eq!(
        said,
        [
            (0.0, false, None),
            (90.0, true, Some(90.0)),
            (90.0, false, None),
            (90.0, true, Some(90.0)),
            // Suppressed: it turns nothing, and says where it would.
            (90.0, true, Some(180.0)),
            (90.0, false, None),
            (270.0, true, Some(270.0)),
        ]
    );
    p.base.held = Held::Bed;
    assert_eq!(step_angles(&p), None);
}
