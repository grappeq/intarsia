//! Which moves of the list's file are which of the step's own. The previews themselves are
//! tried where the page calls them, in `inlay-wasm`'s `from_the_list`.

use super::*;
use crate::sim::{Deepest, ProblemKind};

/// Moves as `kinds` has them, `c` a cut and `r` a rapid, one a line from line `first` on,
/// with tool `tool`.
fn moves(kinds: &str, first: u32, tool: u32) -> Vec<Segment> {
    let of = |(at, kind): (usize, char)| Segment { from: [0.0; 3], to: [0.0; 3], rapid: kind == 'r', feed: 0.0, tool, rpm: 0, line: first + at as u32, turns: None };
    kinds.chars().enumerate().map(of).collect()
}

/// Of each line of the list's stretch, the line of the step's own file.
fn lines(list: &str, own: &str) -> Vec<u32> {
    let (list, own) = (moves(list, 500, 3), moves(own, 20, 1));
    let same = SameMoves::of(&list, &own);
    list.iter().map(|s| same.line(s.line)).collect()
}

#[test]
fn a_cut_is_the_same_cut_whatever_rapids_stand_before_and_after() {
    assert_eq!(lines("rrccrrcr", "rrccrrcr"), (20..28).collect::<Vec<_>>());
    // Two rapids less on the way to the first cut, and one more after the last.
    assert_eq!(lines("rcrcrr", "rrrcrcr"), [22, 23, 24, 25, 26, 26]);
    // More on the way than its own file has.
    assert_eq!(lines("rrrrcc", "rrcc"), [20, 20, 20, 21, 22, 23]);
    assert_eq!(lines("cc", "cc"), [20, 21]);
    // No cut at all.
    assert_eq!(lines("rrr", "rr"), [20, 21, 21]);
}

/// What is not known is said with no line, and not with a wrong one.
#[test]
fn moves_that_are_not_the_same_have_no_line() {
    assert_eq!(lines("rccr", "rcr"), [0; 4]);
    assert_eq!(lines("rcr", ""), [0; 3]);
    assert_eq!(SameMoves::of(&[], &moves("rc", 1, 1)).line(7), 0);
}

/// A line between two moves is that of the move after it, one past the last the last's; and
/// a rapid through material has the tool's number in the step's own file.
#[test]
fn a_problem_is_told_of_the_steps_own_file() {
    let (mut list, own) = (moves("rcrcr", 500, 3), moves("rrcrcr", 20, 1));
    list.iter_mut().for_each(|s| s.line += s.line - 500);
    let same = SameMoves::of(&list, &own);
    assert_eq!([501, 502, 503, 508, 900].map(|line| same.line(line)), [22, 22, 23, 25, 25]);
    let deepest = Deepest { x: 1.0, y: 2.0, stood: 0.0, bit: -1.0 };
    let rapid = SimProblem::rapid(504, RapidAt { from: [1.0; 3], to: [2.0; 3], tool: 3, deepest });
    let said = same.problem(&rapid);
    assert_eq!((said.line, said.kind, &said.message), (23, ProblemKind::Rapid, &rapid.message));
    assert_eq!(said.at, Some(RapidAt { tool: 1, ..rapid.at.unwrap() }));
}
