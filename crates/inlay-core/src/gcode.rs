//! A strict interpreter for the G-code this app writes.
//!
//! The simulator works from the text of the file, not from the move list it
//! was written from, so the preview shows what the machine will be told. The
//! interpreter therefore accepts exactly the dialect of [`crate::post::carvera`]
//! and refuses anything else instead of guessing what it means.

use crate::geom::length;
use crate::toolpath::P3;

mod back;
mod segments;
mod turning;

pub(crate) use back::{machine_line, machine_lines, MachineLine};
pub use back::{Crossing, LIFT_Z};
use back::Stands;
pub use segments::Segments;
pub(crate) use turning::{call_back_line, cut_line, CALL_BACK};
pub use turning::{called_back, TurningCut};

/// Whether `text` is a number as the post writes one: an optional minus,
/// digits, and a fraction of digits after a point if any. Rust's parser also
/// takes `NaN`, `inf`, exponents, a plus sign and a bare point, which a
/// firmware's parser does not read the same way.
pub fn is_plain_number(text: &str) -> bool {
    let digits = text.strip_prefix('-').unwrap_or(text);
    let (whole, fraction) = digits
        .split_once('.')
        .map_or((digits, None), |(w, f)| (w, Some(f)));
    let all = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit());
    all(whole) && fraction.is_none_or(all)
}

/// The furthest from 0 the A of a turn alone may be, degrees. Only a cut
/// winds further.
pub(crate) const ONE_TURN: f64 = 360.0;

/// The angle a line of the file turns the 4th axis to, where it is one as
/// the post writes it: `G0 A` and a number of three places, nothing else,
/// and never `-0.000`.
pub(crate) fn turn_line(line: &str) -> Option<f64> {
    line.strip_prefix("G0 A").and_then(three_places)
}

/// The number `text` says where it is written to three places as the post
/// writes one, and not `-0.000`.
fn three_places(text: &str) -> Option<f64> {
    let number = Some(text).filter(|n| is_plain_number(n) && *n != "-0.000")?;
    let value: f64 = number.parse().ok()?;
    (format!("{value:.3}") == number).then_some(value)
}

/// Height the tool is taken to be at after a tool change: well above any work.
pub const TOOL_CHANGE_Z: f64 = 100.0;

/// Largest gap between a true arc and the straight pieces that stand in for it, mm.
pub(crate) const ARC_TOLERANCE: f64 = 0.005;

#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    pub from: P3,
    pub to: P3,
    /// True for a rapid (`G0`), false for a cutting move.
    pub rapid: bool,
    /// mm/min; 0 for a rapid. Of a cut that turns the 4th axis, of the
    /// middle of the tool's tip against the material.
    pub feed: f64,
    pub tool: u32,
    pub rpm: u32,
    /// Line of the file this came from, starting at 1.
    pub line: u32,
    /// Of a cut that turns the 4th axis, the angle the file has at its start
    /// and at its end, in degrees; the tool goes evenly along while it turns.
    /// None of every other move, a cut with the bar standing still too.
    pub turns: Option<[f64; 2]>,
}

impl Segment {
    /// How far the tool goes in the machine's frame, mm. Of a cut that turns
    /// the 4th axis that is not how far it goes against the material: see
    /// [`TurningCut::length`].
    pub fn length(&self) -> f64 {
        let d = [
            self.to[0] - self.from[0],
            self.to[1] - self.from[1],
            self.to[2] - self.from[2],
        ];
        (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
    }
}

/// A turn of the 4th axis, as the file says it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Turned {
    /// The angle turned to, as the file has it: degrees, the machine's sign in it.
    pub a: f64,
    /// Where it falls among the segments: the number of them made before
    /// it. The segments from this one to the next turn's are at `a`.
    pub before: usize,
    /// The tool in the spindle.
    pub tool: u32,
    /// Line of the file, starting at 1.
    pub line: u32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Interpreted {
    pub segments: Segments,
    /// Tool numbers in the order they are loaded.
    pub tool_changes: Vec<u32>,
    /// Every wait in the file (`G4`): the tool in the spindle and how long,
    /// in seconds.
    pub dwells: Vec<(u32, f64)>,
    /// Every turn of the 4th axis, in order. None in a file on the bed.
    pub turns: Vec<Turned>,
    /// Every cut that turns the 4th axis, in order: how far it goes against
    /// the material and how long the file has it take. None in a file on the bed.
    pub turning: Vec<TurningCut>,
    /// Every place where the file calls the 4th axis's angle back within one
    /// turn, in order, with the angle it has from there. Nothing moves.
    pub called_back: Vec<Turned>,
    /// Every move of Y alone over the bar, to the back and out from it, in
    /// order: none is among the segments. None in a file on the bed.
    pub crossings: Vec<Crossing>,
    pub lines: u32,
}

impl Interpreted {
    /// Total length of cutting moves, mm: of those that turn the 4th axis
    /// how far they go against the material.
    pub fn cutting_length(&self) -> f64 {
        self.cutting_length_with(None)
    }

    /// As [`Interpreted::cutting_length`], with one tool or with any.
    pub fn cutting_length_with(&self, tool: Option<u32>) -> f64 {
        let straight = self.segments.iter().filter(|s| !s.rapid && s.turns.is_none() && tool.is_none_or(|t| t == s.tool));
        straight.map(Segment::length).sum::<f64>() + self.turning_with(tool).map(|c| c.length).sum::<f64>()
    }

    /// Running time in minutes, waits included, not counting tool changes,
    /// spindle start or acceleration (so a real run takes somewhat longer).
    /// Cuts that turn the 4th axis are in it as long as the file has them
    /// take; what they take longer than that, and the turns between cuts, are
    /// in [`Interpreted::turn_minutes`].
    pub fn minutes(&self, rapid_rate: f64) -> f64 {
        self.moving_minutes(rapid_rate, None) + self.dwell_minutes(None)
    }

    /// As [`Interpreted::minutes`] with no waits, with one tool or with any.
    pub fn moving_minutes(&self, rapid_rate: f64, tool: Option<u32>) -> f64 {
        self.segments
            .iter()
            .filter(|s| s.turns.is_none() && tool.is_none_or(|t| t == s.tool))
            .map(|s| s.length() / if s.rapid { rapid_rate } else { s.feed })
            .sum::<f64>()
            + self.turning_with(tool).map(|c| c.minutes).sum::<f64>()
    }

    /// How long the file waits, in minutes: with one tool, or with any.
    pub fn dwell_minutes(&self, tool: Option<u32>) -> f64 {
        self.dwells
            .iter()
            .filter(|(with, _)| tool.is_none_or(|t| t == *with))
            .map(|(_, seconds)| seconds / 60.0)
            .sum()
    }

    /// The angle the 4th axis stands at, as the file says it, where segment
    /// `index` begins, or None where the file had said none.
    pub fn angle_at(&self, index: usize) -> Option<f64> {
        self.said_before(self.segments.get(index).map_or(u32::MAX, |s| s.line)).map(|(a, _)| a)
    }

    /// How long the 4th axis adds to [`Interpreted::minutes`], at the
    /// `turn_rate` degrees a minute the machine turns it: with one tool in, or
    /// with any. Each turn goes straight from the angle before it, the first
    /// from 0. A cut that asks the axis for more than `turn_rate` is run at
    /// that, and is counted here with what it takes longer than the file says.
    pub fn turn_minutes(&self, turn_rate: f64, tool: Option<u32>) -> f64 {
        let turns: f64 = self
            .turns
            .iter()
            .filter(|turn| tool.is_none_or(|t| t == turn.tool))
            .map(|turn| (turn.a - self.said_before(turn.line).map_or(0.0, |(a, _)| a)).abs() / turn_rate)
            .sum();
        turns + self.turning_with(tool).map(|c| (c.turned() / turn_rate - c.minutes).max(0.0)).sum::<f64>()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GcodeError {
    pub line: u32,
    pub message: String,
}

impl std::fmt::Display for GcodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for GcodeError {}

#[derive(Default)]
struct State {
    // Position; `None` until a move has set that axis after a tool change.
    x: Option<f64>,
    y: Option<f64>,
    z: Option<f64>,
    /// The Z the file last said since the last change of tool, as it is
    /// written there; None where it has said none.
    said_z: Option<f64>,
    tool: Option<u32>,
    rpm: u32,
    spindle_on: bool,
    /// Feed in force. Cleared by a rapid, because a rapid's speed does not
    /// carry over to the next cut on this firmware.
    feed: Option<f64>,
    absolute: bool,
    millimetres: bool,
    work_offset: bool,
    /// How far a file on the axis is on the way to the back or out from it.
    stands: Stands,
    /// The angle of the 4th axis, as the file has it, since the tool was put in.
    angle: Option<f64>,
    /// Whether an F is one over the minutes its line takes (`G93`), and not a
    /// speed (`G94`).
    by_time: bool,
    ended: bool,
}

pub fn interpret(text: &str) -> Result<Interpreted, GcodeError> {
    interpret_at(text, [0.0; 3])
}

/// As [`interpret`], for a file whose work origin lies at `origin` on its
/// board: every X, Y and Z of the file is read as that much further, so that
/// the moves come back measured from the board's bottom-left corner and its
/// top face, whatever point the file was measured from. I and J are from
/// the arc's start and stay as they are; the height a tool change parks the
/// tool at is high above the work either way.
///
/// `origin` is to the micrometre, as the post writes every number, and so
/// is each X, Y and Z read with it: what is read is then the very number a
/// file measured from the corner would have given.
pub fn interpret_at(text: &str, origin: P3) -> Result<Interpreted, GcodeError> {
    read(text, origin, None)
}

/// As [`interpret_at`], for a file on the 4th axis, where the tool travels
/// at `travel`, a Z of the file as it is written, whatever `origin` is.
///
/// A turn is taken as the post writes it, and given back in
/// [`Interpreted::turns`]. It is refused where the tool is below `travel`,
/// but not at the back, where a change of tool has just been made with Z up.
///
/// A cut may turn the axis as it goes: an A on a `G1`, under `G93`, where
/// every `G1` says its F. It is a segment with [`Segment::turns`], and is in
/// [`Interpreted::turning`]. It may wind past one turn, and `G92.4 A0 S0`
/// calls the angle back ([`called_back`]). Y0 and Z0 of the file are on the
/// axis, whatever `origin` is.
///
/// A tool is changed, and the file ends, only once the file has gone straight
/// back at `travel` and up there, and after a change it goes along the back in
/// X alone, to `travel` in Z alone and only then out in Y alone ([`Stands`]).
/// Of all that no segment is made: the moves in Y are given in
/// [`Interpreted::crossings`]. From there on the file is at `travel`.
///
/// The work coordinates are those in use, so no `G54` is asked for, and one
/// is refused.
pub fn interpret_on_axis(text: &str, origin: P3, travel: f64) -> Result<Interpreted, GcodeError> {
    // To the micrometre, as the file says it.
    read(text, origin, Some((travel * 1000.0).round() / 1000.0))
}

/// Reads a file, on the 4th axis where it has a height of `travel`.
fn read(text: &str, origin: P3, travel: Option<f64>) -> Result<Interpreted, GcodeError> {
    let mut out = Interpreted::default();
    let mut s = State::default();
    // A line says one at the most, but for an arc's, which are few where a
    // file is long.
    let mut segments: Vec<Segment> = Vec::with_capacity(text.lines().count());

    for (index, raw) in text.lines().enumerate() {
        let line = index as u32 + 1;
        out.lines = line;
        let fail = |message: String| GcodeError { line, message };

        if raw.is_empty() || (raw.starts_with('(') && raw.ends_with(')')) {
            continue;
        }
        if s.ended {
            return Err(fail(
                "there is code after the end of the program (M30)".into(),
            ));
        }

        if let Some(travel) = travel.filter(|_| raw.starts_with("G53")) {
            let Some(read) = machine_line(raw) else {
                return Err(fail(format!(
                    "a line in the machine's coordinates must be G53 G0 and Z{LIFT_Z:.3}, or G53 G0 and a Y of three places, alone"
                )));
            };
            if !(s.millimetres && s.absolute) {
                return Err(fail("motion before G21 (millimetres) and G90 (absolute) were set".into()));
            }
            if s.spindle_on {
                return Err(fail("the tool goes to the back while the spindle is running".into()));
            }
            if s.by_time {
                return Err(fail(turning::STILL_BY_TIME.into()));
            }
            s.stands = match (read, s.stands) {
                // Before the first tool, and with one that has not moved: it
                // is at the back already, or where it stands is not known.
                (MachineLine::Up, Stands::Out) if s.tool.is_none() => Stands::Lifted,
                (MachineLine::Up, Stands::Changed) => Stands::Lifted,
                (MachineLine::Back(_), Stands::Lifted) => Stands::Behind,
                (MachineLine::Back(_), Stands::Out) => {
                    let (Some(tool), Some(x), Some(z)) = (s.tool, s.x, s.z) else {
                        return Err(fail("the tool is lifted before it is taken back, where the file has not moved it".into()));
                    };
                    if s.said_z != Some(travel) {
                        return Err(fail(format!("the tool goes to the back over the bar at another height than that of travel, Z{travel:.3}")));
                    }
                    out.crossings.push(Crossing { x, z, tool, line });
                    Stands::Back
                }
                (MachineLine::Up, Stands::Back) => Stands::Behind,
                _ => return Err(fail("the tool is taken straight back at the height of travel and then lifted, once and in that order".into())),
            };
            (s.x, s.y, s.z, s.said_z, s.feed) = (None, None, None, None, None);
            continue;
        }

        if let Some(travel) = travel.filter(|_| call_back_line(raw)) {
            let said = turning::call_back(&mut s, travel).map_err(fail)?;
            out.called_back.push(Turned { a: said.0, before: segments.len(), tool: said.1, line });
            continue;
        }

        let mut g: Vec<u32> = Vec::new();
        let mut m: Vec<u32> = Vec::new();
        let mut words: [Option<f64>; 26] = [None; 26];
        for word in raw.split(' ') {
            let mut chars = word.chars();
            let letter = chars.next().filter(char::is_ascii_uppercase);
            let number = chars.as_str();
            let value = is_plain_number(number)
                .then(|| number.parse::<f64>().ok())
                .flatten()
                .filter(|v| v.is_finite());
            let (Some(letter), Some(value)) = (letter, value) else {
                return Err(fail(format!(
                    "\"{word}\" is not a letter followed by a number"
                )));
            };
            match letter {
                'G' | 'M' => {
                    if value.fract() != 0.0 || value < 0.0 {
                        return Err(fail(format!("{word} is not supported")));
                    }
                    if letter == 'G' { &mut g } else { &mut m }.push(value as u32);
                }
                'A' if travel.is_none() => return Err(fail(format!("{word} is not supported"))),
                'X' | 'Y' | 'Z' | 'I' | 'J' | 'F' | 'S' | 'T' | 'A' => {
                    let slot = &mut words[(letter as u8 - b'A') as usize];
                    if slot.replace(value).is_some() {
                        return Err(fail(format!("{letter} appears twice")));
                    }
                }
                _ => return Err(fail(format!("{word} is not supported"))),
            }
        }
        let written_z = words[(b'Z' - b'A') as usize];
        for (letter, by) in ['X', 'Y', 'Z'].into_iter().zip(origin) {
            if let Some(v) = words[(letter as u8 - b'A') as usize].as_mut().filter(|_| by != 0.0) {
                let r = ((*v + by) * 1000.0).round() / 1000.0;
                *v = if r == 0.0 { 0.0 } else { r };
            }
        }
        let word = |letter: char| words[(letter as u8 - b'A') as usize];

        let mut motion: Option<u32> = None;
        let mut dwell = false;
        for code in g {
            match code {
                0..=3 if motion.is_none() => motion = Some(code),
                0..=3 => return Err(fail("two motion commands on one line".into())),
                4 => dwell = true,
                93 | 94 if travel.is_some() => turning::feed_mode(&mut s, raw, code == 93).map_err(fail)?,
                17 | 94 => {}
                21 => s.millimetres = true,
                90 => s.absolute = true,
                54 if travel.is_some() => {
                    return Err(fail("G54 in a file on the 4th axis, which is cut by the work coordinates in use".into()));
                }
                54 => s.work_offset = true,
                28 => {
                    if s.spindle_on {
                        return Err(fail("G28 while the spindle is running".into()));
                    }
                    if travel.is_some() && s.tool.is_some() && s.stands != Stands::Behind {
                        return Err(fail("G28 with the tool not at the back and lifted".into()));
                    }
                    // The machine goes to its clearance position: off the work.
                    (s.x, s.y, s.z, s.said_z) = (None, None, None, None);
                }
                other => return Err(fail(format!("G{other} is not supported"))),
            }
        }

        // A cut that turns the 4th axis goes on below as any cut does.
        if word('A').is_some() && motion == Some(1) {
            turning::may_cut(&s, raw).map_err(fail)?;
        }
        // A turn of the 4th axis: `G0 A` and three places, alone on its line,
        // with the tool where the file has taken it above all that turns.
        if let (Some(_), Some(travel)) = (word('A').filter(|_| motion != Some(1)), travel) {
            if matches!(motion, Some(2 | 3)) {
                return Err(fail("an A on an arc".into()));
            }
            if "XYZ".chars().any(|c| word(c).is_some()) {
                return Err(fail("an A beside X, Y or Z: a turn is alone on its line".into()));
            }
            let Some(a) = turn_line(raw) else {
                return Err(fail("a turn must be G0 A and a number of three places, alone on its line".into()));
            };
            if a.abs() > ONE_TURN {
                return Err(fail(format!("A{a:.3} is further than one turn from 0")));
            }
            if !(s.millimetres && s.absolute) {
                return Err(fail("a turn before G21 (millimetres) and G90 (absolute) were set".into()));
            }
            let Some(tool) = s.tool else {
                return Err(fail("a turn before a tool was loaded".into()));
            };
            if s.by_time {
                return Err(fail(turning::STILL_BY_TIME.into()));
            }
            if s.stands != Stands::Changed {
                let Some(z) = s.said_z.filter(|_| s.stands == Stands::Out) else {
                    return Err(fail("a turn on the way to the back or out from it".into()));
                };
                if z.is_nan() || travel.is_nan() || z < travel {
                    return Err(fail(format!("a turn with the tool at Z{z:.3}, below the height of travel, Z{travel:.3}")));
                }
            }
            // A rapid, whose speed does not carry over to the next cut.
            s.feed = None;
            s.angle = Some(a);
            out.turns.push(Turned { a, before: segments.len(), tool, line });
            continue;
        }

        // A wait: `G4 S` and whole seconds, alone on its line. Its S is the
        // time, not a spindle speed.
        if dwell {
            // Exactly as the post writes it, and no longer than a drilling may ask for.
            let limit = crate::project::MAX_PECK_PAUSE as f64;
            let Some(seconds) = word('S')
                .filter(|v| *v >= 1.0 && *v <= limit && v.fract() == 0.0)
                .filter(|v| raw == format!("G4 S{v}"))
            else {
                return Err(fail(format!(
                    "a wait must be G4 and S with whole seconds, 1 to {limit}, alone on its line"
                )));
            };
            let Some(tool) = s.tool else {
                return Err(fail("a wait before a tool was loaded".into()));
            };
            if !s.spindle_on {
                return Err(fail("a wait with the spindle off".into()));
            }
            out.dwells.push((tool, seconds));
            continue;
        }

        if let Some(rpm) = word('S') {
            if rpm <= 0.0 || rpm.fract() != 0.0 {
                return Err(fail(
                    "spindle speed must be a whole number greater than 0".into(),
                ));
            }
            s.rpm = rpm as u32;
        }
        if let Some(f) = word('F') {
            if f <= 0.0 {
                return Err(fail(
                    "feed must be greater than 0 (F0 halts the machine)".into(),
                ));
            }
            if motion.is_none_or(|code| code == 0) {
                return Err(fail("F is only expected on a cutting move".into()));
            }
            s.feed = Some(f);
        }

        let has_tool_word = word('T').is_some();
        let mut tool_changed = false;
        for code in m {
            match code {
                6 => {
                    let Some(t) = word('T').filter(|t| *t >= 1.0 && t.fract() == 0.0) else {
                        return Err(fail("M6 needs a tool number on the same line".into()));
                    };
                    if s.spindle_on {
                        return Err(fail("tool change while the spindle is running".into()));
                    }
                    if travel.is_some() && s.stands != Stands::Behind {
                        return Err(fail("a change of tool with the tool not at the back and lifted".into()));
                    }
                    s.tool = Some(t as u32);
                    out.tool_changes.push(t as u32);
                    // The machine measures the tool and parks it high above the work.
                    (s.x, s.y, s.z, s.feed) = (None, None, Some(TOOL_CHANGE_Z), None);
                    (s.said_z, s.angle) = (None, None);
                    if travel.is_some() {
                        // It comes back to where it was at the back, at the top of Z.
                        (s.z, s.stands) = (None, Stands::Changed);
                    }
                    tool_changed = true;
                }
                3 => {
                    if s.tool.is_none() {
                        return Err(fail("spindle started before a tool was loaded".into()));
                    }
                    if s.rpm == 0 {
                        return Err(fail("spindle started without a speed".into()));
                    }
                    s.spindle_on = true;
                }
                5 => s.spindle_on = false,
                30 => {
                    if s.spindle_on {
                        return Err(fail("program ends with the spindle running".into()));
                    }
                    s.ended = true;
                }
                other => return Err(fail(format!("M{other} is not supported"))),
            }
        }
        if has_tool_word && !tool_changed {
            return Err(fail("T without M6 on the same line does nothing".into()));
        }

        let has_axis = "XYZIJ".chars().any(|c| word(c).is_some());
        let Some(code) = motion else {
            if has_axis {
                return Err(fail(
                    "coordinates without a motion command (G0 to G3)".into(),
                ));
            }
            continue;
        };

        if !(s.millimetres && s.absolute) {
            return Err(fail(
                "motion before G21 (millimetres) and G90 (absolute) were set".into(),
            ));
        }
        let Some(tool) = s.tool else {
            return Err(fail("motion before a tool was loaded".into()));
        };
        if !s.work_offset && travel.is_none() {
            return Err(fail(
                "motion before the work offset (G54) was selected".into(),
            ));
        }
        if !"XYZA".chars().any(|c| word(c).is_some()) {
            return Err(fail("a motion command with nowhere to go".into()));
        }
        let rapid = code == 0;
        if rapid && (word('I').is_some() || word('J').is_some()) {
            return Err(fail("I and J only belong on an arc".into()));
        }

        if let Some(travel) = travel.filter(|_| s.stands != Stands::Out) {
            let alone = |letter: char| "XYZ".chars().all(|c| (c == letter) == word(c).is_some()).then(|| word(letter)).flatten().filter(|_| rapid);
            s.stands = match s.stands {
                Stands::Changed if alone('X').is_some() => {
                    s.x = alone('X');
                    Stands::Along
                }
                Stands::Along if alone('Z').is_some() => {
                    if written_z != Some(travel) {
                        return Err(fail(format!("after a change of tool the file goes to the height of travel behind the module, Z{travel:.3}, and to no other")));
                    }
                    (s.z, s.said_z) = (alone('Z'), written_z);
                    Stands::Down
                }
                Stands::Down if alone('Y').is_some() => {
                    s.y = alone('Y');
                    out.crossings.extend(s.x.zip(s.z).map(|(x, z)| Crossing { x, z, tool, line }));
                    Stands::Out
                }
                Stands::Back | Stands::Lifted | Stands::Behind => return Err(fail("a move of the file's own on the way to the back".into())),
                _ => return Err(fail("after a change of tool the file goes along the back in X alone, then to the height of travel in Z alone, then out in Y alone".into())),
            };
            continue;
        }

        // Sideways travel right after a tool change happens at an unknown
        // height far above the work: it sets the position and cuts nothing.
        let Some(z0) = s.z else {
            return Err(fail("the tool's height is unknown here".into()));
        };
        let (Some(x0), Some(y0)) = (s.x, s.y) else {
            let (Some(x), Some(y)) = (word('X'), word('Y')) else {
                return Err(fail(
                    "the first move after a tool change must give both X and Y".into(),
                ));
            };
            if !rapid || word('Z').is_some() {
                return Err(fail(
                    "the first move after a tool change must be a rapid in X and Y only".into(),
                ));
            }
            (s.x, s.y) = (Some(x), Some(y));
            continue;
        };

        let from = [x0, y0, z0];
        let to = [
            word('X').unwrap_or(x0),
            word('Y').unwrap_or(y0),
            word('Z').unwrap_or(z0),
        ];
        let turns = s.angle.zip(word('A')).map(|(from, to)| [from, to]);
        let feed = if rapid {
            s.feed = None;
            0.0
        } else {
            if !s.spindle_on {
                return Err(fail("cutting move with the spindle off".into()));
            }
            if s.by_time {
                if code != 1 {
                    return Err(fail("an arc under G93".into()));
                }
                let cut = turning::by_time([from, to], origin, turns, word('F')).map_err(fail)?;
                if let Some([_, to]) = turns {
                    out.turning.push(TurningCut { segment: segments.len(), line, tool, ..cut });
                    s.angle = Some(to);
                }
                s.feed = Some(cut.length / cut.minutes);
            }
            s.feed
                .ok_or_else(|| fail("cutting move without a feed since the last rapid".into()))?
        };
        let mut push = |from: P3, to: P3| {
            segments.push(Segment {
                from,
                to,
                rapid,
                feed,
                tool,
                rpm: s.rpm,
                line,
                turns,
            })
        };

        if code <= 1 {
            if word('I').is_some() || word('J').is_some() {
                return Err(fail("I and J only belong on an arc".into()));
            }
            push(from, to);
        } else {
            let (Some(i), Some(j)) = (word('I'), word('J')) else {
                return Err(fail("an arc needs both I and J".into()));
            };
            let clockwise = code == 2;
            let centre = [x0 + i, y0 + j];
            let r0 = length(i, j);
            let r1 = length(to[0] - centre[0], to[1] - centre[1]);
            if r0 < 1e-6 {
                return Err(fail("arc with zero radius".into()));
            }
            // Written to 3 decimals, so start and end radius may differ by a few micrometres.
            if (r0 - r1).abs() > 0.005 {
                return Err(fail(format!("arc end point is not on the circle (radius {r0:.3} at the start, {r1:.3} at the end)")));
            }
            let a0 = (y0 - centre[1]).atan2(x0 - centre[0]);
            let a1 = (to[1] - centre[1]).atan2(to[0] - centre[0]);
            let tau = std::f64::consts::TAU;
            let mut sweep = if clockwise { a0 - a1 } else { a1 - a0 };
            // Same start and end point means a full circle.
            if sweep <= 1e-9 {
                sweep += tau;
            }
            let step = 2.0 * (1.0 - (ARC_TOLERANCE / r0).min(1.0)).acos();
            let n = (sweep / step).ceil().max(1.0) as usize;
            let mut previous = from;
            for k in 1..=n {
                let t = k as f64 / n as f64;
                let next = if k == n {
                    to
                } else {
                    let a = if clockwise {
                        a0 - sweep * t
                    } else {
                        a0 + sweep * t
                    };
                    [
                        centre[0] + r0 * a.cos(),
                        centre[1] + r0 * a.sin(),
                        z0 + (to[2] - z0) * t,
                    ]
                };
                push(previous, next);
                previous = next;
            }
        }
        (s.x, s.y, s.z) = (Some(to[0]), Some(to[1]), Some(to[2]));
        s.said_z = written_z.or(s.said_z);
    }

    if !s.ended {
        return Err(GcodeError {
            line: out.lines,
            message: "the program does not end with M30".into(),
        });
    }
    out.segments = segments.into();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADER: &str =
        "(test)\nG90 G94\nG17\nG21\nM6 T7\nS12000 M3\nG54\nG0 X10.000 Y5.000\nG0 Z5.000\n";
    const FOOTER: &str = "G0 Z5.000\nM5\nG28\nM30\n";

    fn run(body: &str) -> Result<Interpreted, GcodeError> {
        interpret(&format!("{HEADER}{body}{FOOTER}"))
    }

    fn error(body: &str) -> String {
        run(body).unwrap_err().to_string()
    }

    #[test]
    fn reads_straight_moves_with_modal_position() {
        let out = run("G1 Z-1.000 F90\nG1 X30.000 F600\nG1 Y30.000\n").unwrap();
        let s = &out.segments;
        // Descent from the tool-change height, plunge, two cuts, retract.
        assert_eq!(s.len(), 5);
        assert_eq!(
            (s[0].from, s[0].to, s[0].rapid),
            ([10.0, 5.0, TOOL_CHANGE_Z], [10.0, 5.0, 5.0], true)
        );
        assert_eq!(
            (s[1].to, s[1].feed, s[1].rapid),
            ([10.0, 5.0, -1.0], 90.0, false)
        );
        assert_eq!((s[2].to, s[2].feed), ([30.0, 5.0, -1.0], 600.0));
        assert_eq!(
            (s[3].to, s[3].feed, s[3].line),
            ([30.0, 30.0, -1.0], 600.0, 12)
        );
        assert_eq!((s[4].to, s[4].rapid), ([30.0, 30.0, 5.0], true));
        assert_eq!(out.tool_changes, [7]);
        assert_eq!(s[1].tool, 7);
        assert_eq!(s[1].rpm, 12000);
    }

    #[test]
    fn measures_length_and_time() {
        let out = run("G1 Z-1.000 F100\nG1 X110.000 F600\n").unwrap();
        // 6 mm plunge at 100 and 100 mm at 600; rapids 95 mm down and 6 mm up at 2000.
        assert!((out.cutting_length() - 106.0).abs() < 1e-9);
        let minutes = 6.0 / 100.0 + 100.0 / 600.0 + 101.0 / 2000.0;
        assert!((out.minutes(2000.0) - minutes).abs() < 1e-9);
    }

    #[test]
    fn quarter_arcs_follow_the_circle() {
        // Counter-clockwise quarter from (10,5) around (10,10): ends at (15,10).
        let out = run("G1 Z-1.000 F90\nG3 X15.000 Y10.000 I0.000 J5.000 F600\n").unwrap();
        let arc: Vec<&Segment> = out.segments.iter().filter(|s| s.line == 11).collect();
        assert!(arc.len() > 4);
        assert_eq!(arc.last().unwrap().to, [15.0, 10.0, -1.0]);
        for s in &arc {
            let r = (s.to[0] - 10.0).hypot(s.to[1] - 10.0);
            assert!((r - 5.0).abs() < 1e-6);
            // Counter-clockwise from the bottom: X never decreases.
            assert!(s.to[0] >= s.from[0] - 1e-9);
        }
        let length: f64 = arc.iter().map(|s| s.length()).sum();
        assert!((length - std::f64::consts::FRAC_PI_2 * 5.0).abs() < 0.01);
    }

    #[test]
    fn clockwise_arcs_go_the_other_way() {
        // Clockwise from (10,5) around (10,10) to (15,10) is three quarters of the circle.
        let out = run("G1 Z-1.000 F90\nG2 X15.000 Y10.000 I0.000 J5.000 F600\n").unwrap();
        let length: f64 = out
            .segments
            .iter()
            .filter(|s| s.line == 11)
            .map(|s| s.length())
            .sum();
        assert!((length - 1.5 * std::f64::consts::PI * 5.0).abs() < 0.02);
    }

    #[test]
    fn an_arc_back_to_its_start_is_a_full_circle() {
        let out = run("G1 Z-1.000 F90\nG2 X10.000 Y5.000 I0.000 J5.000 F600\n").unwrap();
        let length: f64 = out
            .segments
            .iter()
            .filter(|s| s.line == 11)
            .map(|s| s.length())
            .sum();
        assert!((length - std::f64::consts::TAU * 5.0).abs() < 0.03);
    }

    #[test]
    fn helical_arcs_change_height_evenly() {
        let out = run("G1 Z0.000 F90\nG3 X15.000 Y10.000 Z-2.000 I0.000 J5.000 F600\n").unwrap();
        let arc: Vec<&Segment> = out.segments.iter().filter(|s| s.line == 11).collect();
        let mid = arc[arc.len() / 2 - 1].to[2];
        assert!((mid + 1.0).abs() < 0.2);
        assert_eq!(arc.last().unwrap().to[2], -2.0);
    }

    #[test]
    fn refuses_what_it_does_not_know() {
        assert!(error("G43 H1\n").contains("H1 is not supported"));
        assert!(error("G20\n").contains("G20 is not supported"));
        assert!(error("G81 X1.000\n").contains("G81 is not supported"));
        assert!(error("M8\n").contains("M8 is not supported"));
        assert!(error("G1 x1\n").contains("not a letter followed by a number"));
        assert!(error("G0 Y0X50\n").contains("not a letter followed by a number"));
        assert!(error("X5.000\n").contains("without a motion command"));
        assert!(error("G1 X1.000 ; note\n").contains("not a letter followed by a number"));
        assert!(error("G2 X15.000 Y10.000 R5.000\n").contains("R5.000 is not supported"));
    }

    #[test]
    fn refuses_unsafe_sequences() {
        assert!(error("G1 X20.000\n").contains("without a feed since the last rapid"));
        assert!(error("G1 X20.000 F600\nG0 Z5.000\nG1 Z-1.000\n")
            .contains("without a feed since the last rapid"));
        assert!(error("G1 X20.000 F0\n").contains("greater than 0"));
        assert!(error("M5\nG1 X20.000 F600\n").contains("spindle off"));
        assert!(error("M6 T8\n").contains("spindle is running"));
        assert!(error("T8\n").contains("without M6"));
        assert!(error("G3 X15.000 Y10.000 I0.000 J4.000 F600\n").contains("not on the circle"));
        assert!(error("G3 X15.000 Y10.000 I0.000 F600\n").contains("both I and J"));

        let no_end = interpret(&format!("{HEADER}G0 Z5.000\nM5\n")).unwrap_err();
        assert!(no_end.message.contains("M30"));
        let after_end = interpret(&format!("{HEADER}{FOOTER}G0 X1.000\n")).unwrap_err();
        assert!(after_end.message.contains("after the end"));
        let no_units = interpret("M6 T7\nS1000 M3\nG54\nG0 X1.000 Y1.000\n").unwrap_err();
        assert!(no_units.message.contains("G21"));
        let no_tool = interpret("G90 G94\nG21\nG54\nG0 X1.000 Y1.000\n").unwrap_err();
        assert!(no_tool.message.contains("before a tool was loaded"));
        let z_first = interpret("G90 G94\nG21\nM6 T7\nS1000 M3\nG54\nG0 Z5.000\n").unwrap_err();
        assert!(z_first.message.contains("both X and Y"));
    }

    #[test]
    fn reports_the_line_number() {
        assert_eq!(run("G1 Z-1.000 F90\nG99\n").unwrap_err().line, 11);
    }

    #[test]
    fn a_second_tool_starts_from_an_unknown_position_again() {
        let out = run("G1 Z-1.000 F90\nG0 Z5.000\nM5\nM6 T8\nS9000 M3\nG0 X50.000 Y50.000\nG0 Z5.000\nG1 Z-2.000 F80\n").unwrap();
        assert_eq!(out.tool_changes, [7, 8]);
        let second: Vec<&Segment> = out.segments.iter().filter(|s| s.tool == 8).collect();
        assert_eq!(second[0].from, [50.0, 50.0, TOOL_CHANGE_Z]);
        assert_eq!((second[1].to, second[1].rpm), ([50.0, 50.0, -2.0], 9000));
    }

    #[test]
    fn a_wait_is_read_as_time_and_not_as_a_spindle_speed() {
        let text = "G90 G94\nG17\nG21\nM6 T1\nS9000 M3\nG54\nG0 X5.000 Y5.000\nG0 Z1.000\nG1 Z-1.000 F60\nG0 Z1.000\nG4 S3\nG1 Z-2.000 F60\nG0 Z5.000\nM5\nG28\nM30\n";
        let read = interpret(text).unwrap();
        assert_eq!(read.dwells, [(1, 3.0)]);
        assert!(read.segments.iter().all(|s| s.rpm == 9000));
        // Three seconds on top of the moves.
        let moving: f64 = read
            .segments
            .iter()
            .map(|s| s.length() / if s.rapid { 1000.0 } else { s.feed })
            .sum();
        assert!((read.minutes(1000.0) - moving - 0.05).abs() < 1e-12);
        assert_eq!(read.dwell_minutes(Some(1)), 0.05);
        assert_eq!(read.dwell_minutes(Some(2)), 0.0);

        // Whole seconds, alone on the line, with a tool loaded.
        for bad in [
            "G4 S0.5", "G4 S0", "G4", "G4 P500", "G4 S2 M5", "G1 Z-3.000 G4 S1", "G4 S1 X2.000",
            // Not as the post writes it, or longer than any drilling waits.
            "G4 S1e1", "G4 S+2", "G04 S2", "G4 S2.0", "G4 S31", "G4 S99999999999",
        ] {
            let broken = text.replace("G4 S3", bad);
            assert!(interpret(&broken).is_err(), "{bad}");
        }
        assert!(interpret("G90 G94\nG21\nG4 S1\n")
            .unwrap_err()
            .message
            .contains("before a tool"));
        // Only with the spindle running: the wait is for a tool that turns.
        let stopped = text.replace("G4 S3\n", "").replace("M5\n", "M5\nG4 S3\n");
        assert!(interpret(&stopped).unwrap_err().message.contains("spindle off"));
        assert_eq!(interpret(&text.replace("G4 S3", "G4 S30")).unwrap().dwells, [(1, 30.0)]);
    }

    #[test]
    fn numbers_the_post_never_writes_are_refused() {
        for word in [
            "X1E1", "X1e1", "X+5.000", "X.5", "X5.", "XNAN", "XINF", "X-INF", "X--1", "X1.2.3",
        ] {
            let text = format!(
                "{HEADER}G1 Z-1.000 F90
G1 {word} F600
{FOOTER}"
            );
            assert!(interpret(&text).is_err(), "{word} is accepted");
        }
        for word in ["X-5.000", "X5", "X0.250", "X-0.000"] {
            let text = format!(
                "{HEADER}G1 Z-1.000 F90
G1 {word} F600
{FOOTER}"
            );
            assert!(interpret(&text).is_ok(), "{word} is refused");
        }
    }
}
