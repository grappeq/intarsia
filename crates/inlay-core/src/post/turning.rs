//! Cuts made while the 4th axis turns, as the Carvera's post writes them.
//!
//! Under `G94` the firmware is read to time such a line by the turning alone,
//! at a radius of its own reckoning. So a stretch of moves that holds one is
//! timed: `G93` before its first cut, on every `G1` of it an F of one over the
//! minutes it takes, and `G94` after its last cut. A stretch ends where the bar
//! is turned alone, where its angle is called back, and where the tool stops or
//! is changed. A stretch with no such cut is written as it always was.
//!
//! A cut may wind the axis past one turn. At the end of the stretch the file
//! then says [`crate::gcode::CALL_BACK`], so that no turn after it unwinds.
//! No such cut has been run on the machine yet.

use std::fmt::Write;

use super::carvera::{fixed3, round3, Writer};
use crate::axis::against_material;
use crate::gcode::{call_back_line, called_back, cut_line, turn_line, CALL_BACK, ONE_TURN};
use crate::toolpath::{Move, P3};

/// What is said of an A that is neither a turn nor on a cut as it is written.
pub(super) const AN_A: &str =
    "an A must be G0 A and a number of three places, alone on its line, or stand on a cut that G93 times, G1 and X, Y, Z, A and F in that order";

/// Whether a move ends a stretch.
fn ends_a_stretch(m: &Move) -> bool {
    matches!(m, Move::Turn { .. } | Move::Unwind | Move::SpindleOff | Move::ToolChange { .. })
}

/// The places among `moves` of the first cut and the last of each stretch that
/// turns the axis in a cut.
pub(crate) fn stretches(moves: &[Move]) -> Vec<[usize; 2]> {
    let mut found = Vec::new();
    let mut start = 0;
    for stretch in moves.split_inclusive(ends_a_stretch) {
        let cuts = |m: &Move| matches!(m, Move::Feed { .. } | Move::FeedTurn { .. } | Move::Arc { .. });
        if stretch.iter().any(|m| matches!(m, Move::FeedTurn { .. })) {
            let ends = [stretch.iter().position(cuts), stretch.iter().rposition(cuts)];
            found.extend(ends[0].zip(ends[1]).map(|(first, last)| [start + first, start + last]));
        }
        start += stretch.len();
    }
    found
}

/// The F of a line that takes `minutes`: one over them, to four digits that
/// count and to three places at least. None where that is no number to write.
fn one_over(minutes: f64) -> Option<String> {
    let f = 1.0 / minutes;
    if !f.is_finite() || f <= 0.0 {
        return None;
    }
    let places = (3 - f.log10().floor() as i32).max(3) as usize;
    Some(format!("{f:.places$}"))
}

impl Writer {
    /// What the file says before the move `m`, `at` its place in the list.
    pub(super) fn before(&mut self, at: usize, m: &Move, stretches: &[[usize; 2]]) {
        if ends_a_stretch(m) && !matches!(m, Move::Unwind) {
            self.call_back_if_wound();
        }
        if stretches.iter().any(|[first, _]| *first == at) {
            self.time(true);
        }
    }

    /// What it says after the move at `at`.
    pub(super) fn after(&mut self, at: usize, stretches: &[[usize; 2]]) {
        if stretches.iter().any(|[_, last]| *last == at) {
            self.time(false);
        }
    }

    /// Has F be a time from here on, or a speed again.
    fn time(&mut self, by_time: bool) {
        self.line(if by_time { "G93" } else { "G94" });
        (self.by_time, self.feed) = (by_time, None);
    }

    /// Calls the angle back within one turn.
    pub(super) fn call_back(&mut self) {
        self.line(CALL_BACK);
        (self.a, self.called_back, self.feed) = (self.a.map(called_back), true, None);
    }

    /// The same where the axis stands further than one turn from 0.
    pub(super) fn call_back_if_wound(&mut self) {
        if self.back.is_some() && self.a.is_some_and(|a| a.abs() > ONE_TURN) {
            self.call_back();
        }
    }

    /// Writes a cut under `G93`, at `feed` against the material: of X, Y and Z
    /// those that change, the angle where it turns to one, and the F of its
    /// time. With no F, which the file's checks refuse, where its time is not
    /// known: from a place or an angle the file has not said, or where it goes
    /// nowhere against the material.
    pub(super) fn cut_by_time(&mut self, to: P3, a: Option<f64>, feed: f64) {
        let to = to.map(round3);
        let a = a.map(round3);
        let was = [self.x, self.y, self.z];
        let changed = |k: usize| was[k] != Some(to[k]);
        if !(0..3).any(changed) && (a.is_none() || a == self.a) {
            return; // nothing moves
        }
        let mut line = String::from("G1");
        for (k, letter) in ['X', 'Y', 'Z'].into_iter().enumerate().filter(|(k, _)| changed(*k)) {
            write!(line, " {letter}{}", fixed3(to[k])).unwrap();
        }
        if let Some(a) = a {
            write!(line, " A{}", fixed3(a)).unwrap();
        }
        let turns = match a {
            Some(a) => self.a.map(|from| [from, a]),
            None => Some([0.0; 2]),
        };
        let minutes = match (was, turns) {
            ([Some(x), Some(y), Some(z)], Some(turns)) => Some(against_material([x, y, z], to, turns) / feed),
            _ => None,
        };
        if let Some(f) = minutes.and_then(one_over) {
            write!(line, " F{f}").unwrap();
        }
        [self.x, self.y, self.z] = to.map(Some);
        self.a = a.or(self.a);
        self.line(&line);
    }
}

/// What is wrong with the cuts of a file that turn the 4th axis, and with what
/// goes with them, by the order of its lines: `G93` and `G94` in turn, each
/// alone on its line but for the header's, and nothing but cuts and rapids
/// between them; an F on every `G1` there and no arc; an A on a cut only there,
/// and like the calling back of an angle only after a turn since the tool was
/// put in.
pub(super) fn problems(gcode: &str) -> Vec<String> {
    let mut found = Vec::new();
    let (mut by_time, mut turned) = (false, false);
    for (index, line) in gcode.lines().enumerate().filter(|(_, line)| !line.starts_with('(')) {
        let mut fail = |what: &str| found.push(format!("line {}: {what}", index + 1));
        let has = |word: &str| line.split(' ').any(|w| w == word);
        if has("G93") || has("G94") {
            match line {
                "G93" if !by_time => {}
                "G94" if by_time => {}
                "G90 G94" if !by_time => {}
                _ => fail("G93 and the G94 that ends it stand in turn, each alone on its line"),
            }
            by_time = has("G93");
            continue;
        }
        let turn = turn_line(line).is_some();
        if by_time && (turn || call_back_line(line) || ["G53", "G28", "M5", "M6", "M30"].into_iter().any(has)) {
            fail("the file is still in G93: G94 comes after the last cut that needs it");
        }
        if by_time && (has("G2") || has("G3")) {
            fail("an arc is not timed by G93");
        }
        if by_time && has("G1") && !line.contains(" F") {
            fail("a G1 under G93 has no F");
        }
        if has("M6") {
            turned = false;
        }
        turned |= turn;
        let cuts = cut_line(line).is_some();
        if cuts && !by_time {
            fail(AN_A);
        }
        if (cuts || call_back_line(line)) && !turned {
            fail("an A on a cut, or G92.4, before any turn since the tool was put in");
        }
    }
    found
}

#[cfg(test)]
mod tests;
