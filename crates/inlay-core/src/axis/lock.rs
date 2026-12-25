//! The lock: which files of the 4th axis are given out.
//!
//! A file that cuts with the bar held still, at a quarter angle or at a
//! slant, is given out as the bed's are. A file that cuts while the bar
//! turns is not: no such cut has been tried on the machine. While
//! [`TURNING_CUTS_GIVEN_OUT`] is false no text of such a file leaves the core
//! for the page: whatever `inlay-wasm` hands out asks [`not_given_out`] of the
//! text itself first (`inlay-wasm/src/gate.rs`). Nothing refuses to make, read
//! or simulate one. The constant is turned after the tries of such a cut on
//! the machine alone, together with its test.

use crate::gcode::is_plain_number;

/// Whether files that cut while the bar turns are given out.
pub const TURNING_CUTS_GIVEN_OUT: bool = false;

/// What is said in the place of such a file's text while they are not.
pub const TURNING_CUT_NOT_GIVEN_OUT: &str = "Not given out: a cut while the bar turns has not been tried on this machine.";

/// Why the text `gcode` of a file is not given out, in words; None where it
/// is, as for every file that turns the bar only between its cuts.
pub fn not_given_out(gcode: &str) -> Option<&'static str> {
    (!TURNING_CUTS_GIVEN_OUT && cuts_while_turning(gcode)).then_some(TURNING_CUT_NOT_GIVEN_OUT)
}

/// Whether a file's text holds a cut while the bar turns: an A anywhere but
/// in a plain turn, `G0 A` and a number alone on its line, or a `G93` or
/// `G92.4`, which only a file with such a cut has. Comments are left out. It
/// is strict: an A spelled in any way not known here is taken for a cut.
pub fn cuts_while_turning(gcode: &str) -> bool {
    gcode.split(['\n', '\r']).any(|line| {
        let code = less_comments(line);
        let code = code.trim();
        let plain_turn = code.strip_prefix("G0 A").is_some_and(is_plain_number);
        (code.contains(['A', 'a']) && !plain_turn) || is_of_a_turning_cut(code)
    })
}

/// A line without its comments, a space in the place of each. A bracket that
/// is never closed is no comment: what stands after it is read.
fn less_comments(line: &str) -> String {
    let (mut code, mut rest) = (String::new(), line);
    while let Some(at) = rest.find(['(', ';']) {
        code.push_str(&rest[..at]);
        code.push(' ');
        if rest[at..].starts_with(';') {
            return code;
        }
        rest = &rest[at + 1..];
        if let Some(end) = rest.find(')') {
            rest = &rest[end + 1..];
        }
    }
    code + rest
}

/// Whether a line has a `G93` (any of its kind) or a `G92.4`, however spaced
/// and with whatever zeros.
fn is_of_a_turning_cut(code: &str) -> bool {
    let code: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    code.split(['G', 'g']).skip(1).any(|after| {
        let end = after.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(after.len());
        after[..end].parse::<f64>().is_ok_and(|g| g.trunc() == 93.0 || g == 92.4)
    })
}
