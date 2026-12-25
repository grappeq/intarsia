//! Cuts made while the 4th axis turns, as the file says them and as they are
//! read: a `G1` with an A, under `G93`, where F is one over the minutes the
//! line takes; and `G92.4 A0 S0`, which calls the angle the axis has wound up
//! to by its place within one turn.

use super::{is_plain_number, three_places, Interpreted, Stands, State, ONE_TURN};
use crate::axis::against_material;
use crate::toolpath::P3;

/// The line that calls the 4th axis's angle back within one turn: the one
/// `G92` a file may hold.
pub(crate) const CALL_BACK: &str = "G92.4 A0 S0";

/// Whether `line` is that line.
pub(crate) fn call_back_line(line: &str) -> bool {
    line == CALL_BACK
}

/// The angle the file has after it has called back `a`: as read of the
/// firmware, one further than a turn from 0 is brought within it by whole
/// turns, its sign kept, and any other stays. In thousandths, as it is said.
pub fn called_back(a: f64) -> f64 {
    if a.abs() <= ONE_TURN {
        return a;
    }
    ((a % ONE_TURN) * 1000.0).round() / 1000.0 + 0.0
}

/// The angle a line cuts to, where it is a cut that turns the 4th axis as the
/// post writes one: `G1`, then of X, Y and Z those that change, A, and F, in
/// that order, each but F of three places.
pub(crate) fn cut_line(line: &str) -> Option<f64> {
    let mut angle = None;
    let mut last = None;
    for word in line.strip_prefix("G1 ")?.split(' ') {
        let letter = word.chars().next()?;
        let place = "XYZAF".find(letter)?;
        if last.replace(place).is_some_and(|before| before >= place) {
            return None;
        }
        let number = &word[1..];
        match letter {
            'F' if is_plain_number(number) => {}
            'F' => return None,
            'A' => angle = Some(three_places(number)?),
            _ => drop(three_places(number)?),
        }
    }
    angle
}

/// What is said of a file that turns the bar, goes to the back or calls the
/// angle back while F still means a time.
pub(super) const STILL_BY_TIME: &str = "the file is still in G93: G94 comes after the last cut that needs it";

/// A cut that turns the 4th axis: what its segment does not say.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TurningCut {
    /// Which of the segments it is.
    pub segment: usize,
    /// Line of the file, starting at 1.
    pub line: u32,
    /// The tool in the spindle.
    pub tool: u32,
    /// The angle at its start and at its end, as the file has them.
    pub turns: [f64; 2],
    /// How far the middle of the tool's tip goes against the material, mm.
    pub length: f64,
    /// How long the file has it take. The machine takes longer where the axis
    /// turns no faster: [`Interpreted::turn_minutes`].
    pub minutes: f64,
}

impl TurningCut {
    /// How far the axis turns, degrees.
    pub fn turned(&self) -> f64 {
        (self.turns[1] - self.turns[0]).abs()
    }
}

impl Interpreted {
    /// The cuts that turn the 4th axis, with one tool or with any.
    pub(super) fn turning_with(&self, tool: Option<u32>) -> impl Iterator<Item = &TurningCut> {
        self.turning.iter().filter(move |c| tool.is_none_or(|t| t == c.tool))
    }

    /// The angle the file has as `line` begins, whatever said it last, a turn,
    /// a cut that turned or a calling back, and the line that did. None where
    /// it had said none.
    pub(crate) fn said_before(&self, line: u32) -> Option<(f64, u32)> {
        let last = |turns: &[super::Turned]| turns[..turns.partition_point(|t| t.line < line)].last().map(|t| (t.a, t.line));
        let cut = self.turning[..self.turning.partition_point(|c| c.line < line)].last().map(|c| (c.turns[1], c.line));
        [last(&self.turns), last(&self.called_back), cut].into_iter().flatten().max_by_key(|(_, line)| *line)
    }
}

/// Whether the file may cut here while the axis turns, by the line `raw`,
/// which has an A on a `G1`. An error in words where not.
pub(super) fn may_cut(s: &State, raw: &str) -> Result<(), String> {
    let said = raw.split(' ').find_map(|word| word.strip_prefix('A'));
    if said.and_then(three_places).is_none() {
        return Err("an A on a cut must have three places, and is never -0.000".into());
    }
    if s.angle.is_none() {
        return Err("an A on a cut before any turn since the tool was put in".into());
    }
    if !s.by_time {
        return Err("an A on a cut under G94: how fast it turns is said by G93".into());
    }
    if cut_line(raw).is_none() {
        return Err("an A on a cut stands after X, Y and Z and before F, each but F of three places, and nothing else on the line".into());
    }
    Ok(())
}

/// Takes `G93` or `G94` on the 4th axis. Neither speed nor time carries over
/// from one to the other.
pub(super) fn feed_mode(s: &mut State, raw: &str, by_time: bool) -> Result<(), String> {
    if (by_time || s.by_time) && raw != if by_time { "G93" } else { "G94" } {
        return Err("G93, and the G94 that ends it, stand alone on a line".into());
    }
    if by_time || s.by_time {
        s.feed = None;
    }
    s.by_time = by_time;
    Ok(())
}

/// Calls the angle back within one turn, at the height of `travel`: the angle
/// from there on, and the tool in the spindle.
pub(super) fn call_back(s: &mut State, travel: f64) -> Result<(f64, u32), String> {
    let (Some(tool), Some(angle)) = (s.tool, s.angle) else {
        return Err("G92.4 before any turn since the tool was put in".into());
    };
    if s.by_time {
        return Err(STILL_BY_TIME.into());
    }
    let up = s.stands == Stands::Out && s.said_z.is_some_and(|z| z >= travel);
    if !up {
        return Err(format!("G92.4 with the tool not at the height of travel, Z{travel:.3}"));
    }
    let a = called_back(angle);
    (s.angle, s.feed) = (Some(a), None);
    Ok((a, tool))
}

/// A cut under `G93` between `ends`, turning the axis between the two angles
/// of `turns` or with it standing still, with the `F` its line says: how far it
/// goes against the material and how long it takes. The ends are read with the
/// file's zero at `origin`, and the axis is where the file has its own Y0 and Z0.
pub(super) fn by_time(ends: [P3; 2], origin: P3, turns: Option<[f64; 2]>, f: Option<f64>) -> Result<TurningCut, String> {
    let f = f.ok_or("a G1 under G93 with no F")?;
    let [from, to] = ends.map(|p| [0, 1, 2].map(|k| ((p[k] - origin[k]) * 1000.0).round() / 1000.0));
    let turns = turns.unwrap_or_default();
    let (length, minutes) = (against_material(from, to, turns), 1.0 / f);
    if length == 0.0 {
        return Err("a cut under G93 that goes nowhere against the material".into());
    }
    Ok(TurningCut { segment: 0, line: 0, tool: 0, turns, length, minutes })
}

#[cfg(test)]
mod tests;
