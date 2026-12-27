//! The angles a file says for a step that turns the bar to angles of its own, held against the
//! step's own moves: a lathe profile on picked faces of a part, which lies at no one angle that
//! [`super::misturned`] could ask for.

use super::in_file::SAME_ANGLE;
use crate::build::Built;
use crate::gcode::{Interpreted, Segment};
use crate::project::Project;
use crate::toolpath::Move;

/// What is wrong with the angles that a file, read back as `read`, has the bar at in the cuts
/// `segments` of step `index`, in words, against those of the step's `own` file as they were
/// laid: one after another the same, those a cut turns it to among them. None where they are
/// right, and of any step that does not turn the bar between its cuts.
pub(crate) fn turned_otherwise<'a>(project: &Project, index: usize, own: &Built, read: &Interpreted, segments: impl IntoIterator<Item = &'a Segment>) -> Option<String> {
    if !super::turns_between(project, index) {
        return None;
    }
    otherwise_turned(&own.program.moves, read, segments)
}

pub(crate) fn otherwise_turned<'a>(moves: &[Move], read: &Interpreted, segments: impl IntoIterator<Item = &'a Segment>) -> Option<String> {
    let mut is: Option<f64> = None;
    let laid = moves.iter().filter_map(|m| match m {
        Move::Turn { a } => {
            is = Some(*a);
            None
        }
        Move::FeedTurn { a, .. } => {
            is = Some(*a);
            is
        }
        Move::Feed { .. } => is,
        _ => None,
    });
    let mut laid = once_each(laid.map(|a| (a, 0))).into_iter();
    let cuts = segments.into_iter().filter(|s| !s.rapid);
    // A cut with no angle said before it is `misturned`'s.
    let said = cuts.filter_map(|s| Some((s.turns.map_or_else(|| read.said_before(s.line).map(|(a, _)| a), |turns| Some(turns[1]))?, s.line)));
    let mut last = 0;
    for (a, line) in once_each(said) {
        last = line;
        match laid.next() {
            Some((own, _)) if (own - a).abs() <= SAME_ANGLE => {}
            Some((own, _)) => return Some(format!("Internal error: line {line} is cut with the 4th axis at A{a:.3}, and the step has it at A{own:.3} there.")),
            None => return Some(format!("Internal error: line {line} is cut with the 4th axis at A{a:.3}, and the step has no such cut.")),
        }
    }
    laid.next().map(|(own, _)| format!("Internal error: the step has a cut with the 4th axis at A{own:.3}, and the file has none after line {last}."))
}

/// Each angle once where it stays, with the line it is first at.
fn once_each(all: impl Iterator<Item = (f64, u32)>) -> Vec<(f64, u32)> {
    let mut out: Vec<(f64, u32)> = Vec::new();
    for (a, line) in all {
        if out.last().is_none_or(|(last, _)| (last - a).abs() > SAME_ANGLE) {
            out.push((a, line));
        }
    }
    out
}
