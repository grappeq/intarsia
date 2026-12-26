//! Where a file of the stock is measured from, side by side.
//!
//! Each step's moves are in the frame of the material as it lies for the
//! step: from its lower left corner and its face up. A file is measured from
//! the work origin, which lies elsewhere in the frame of each side the
//! material is cut from: stood on an edge it is as wide as it was thick. A
//! file held on the bed is cut from one side, and one place serves it all.
//! One on the 4th axis holds steps of several, and each part of it, from its
//! comment to the next part's, is measured from the place of its own side.
//!
//! What is written of a part, and what is read back of it, is then what the
//! file of its side alone would hold, to the bit: the curves are fitted in
//! the part's own frame, and the text is read back with its own origin.
//!
//! A file on the 4th axis is measured from the axis ([`crate::axis::InFile`]),
//! says its angles, and is linted and read back as such a file ([`Turning`]).

use super::*;

/// Where the file's zero lies, in the frame of each stretch of a program's
/// moves: the place in the moves the stretch begins at, and the zero.
pub(super) struct Frames {
    zeros: Vec<(usize, [f64; 3])>,
    /// Of a file on the 4th axis.
    turning: Option<Turning>,
}

/// How a file on the 4th axis is read back and timed.
#[derive(Debug, Clone, Copy)]
pub(super) struct Turning {
    /// The height of travel, a Z of the file: no turn is made below it, and the
    /// tool crosses over the bar at it alone, to the back and out from there.
    pub(super) travel: f64,
    /// Degrees a minute.
    pub(super) rate: f64,
    /// The machine's Y behind the module.
    pub(super) back: f64,
}

/// A step on the 4th axis as its file is built.
pub(super) struct OnAxis {
    file: crate::axis::InFile,
    angle: crate::axis::Angle,
    /// Where the file's zero lies in the frame of the step.
    zero: [f64; 3],
    /// The height the tool travels at, in the frame of the step: over the top
    /// of the bar as it lies there.
    pub(super) travel: f64,
    /// The machine's Y behind the module.
    back: f64,
}

impl OnAxis {
    /// Of `step` of `project` as the material lies at it, cut from `side`;
    /// None on the bed.
    pub(super) fn of(project: &Project, step: &Step, side: &crate::turn::FileSide) -> Result<Option<OnAxis>, Vec<String>> {
        let Some(file) = crate::axis::InFile::of(project).map_err(|why| vec![why])? else {
            return Ok(None);
        };
        let angle = side.angle().ok_or_else(|| vec!["Internal error: the angle the step is cut at is not known.".to_string()])?;
        let zero = file.zero(crate::views::size_of(project));
        let travel = file.travel(Setup::of(project, step).safe_height) + zero[2];
        let back = file.back();
        Ok(Some(OnAxis { file, angle, zero, travel, back }))
    }

    /// The step's moves with its own turn in them.
    pub(super) fn turned(&self, moves: Vec<Move>) -> Vec<Move> {
        self.file.turned(moves, self.angle)
    }

    /// Where the step's own file, of `moves`, is measured from.
    pub(super) fn frames(&self, moves: &[Move]) -> Frames {
        let travel = crate::axis::highest_rapid(moves).max(self.travel) - self.zero[2];
        Frames { turning: Some(Turning { travel, rate: self.file.turn_rate(), back: self.back }), ..Frames::one(self.zero) }
    }
}

impl Frames {
    /// Of a program in one frame, its zero at `origin`.
    pub(super) fn one(origin: [f64; 3]) -> Frames {
        Frames { zeros: vec![(0, origin)], turning: None }
    }

    /// Of `moves` joined from parts, each beginning with its comment
    /// (`markers`, in order) and measured from its own of `origins`.
    pub(super) fn of_parts(moves: &[Move], markers: &[String], origins: &[[f64; 3]], turning: Option<Turning>) -> Frames {
        let mut frames = Frames { turning, ..Frames::one(origins.first().copied().unwrap_or([0.0; 3])) };
        let mut at = 0;
        for (marker, origin) in markers.iter().zip(origins) {
            let Some(found) = moves[at..].iter().position(|m| matches!(m, Move::Comment { text } if text == marker)) else {
                continue;
            };
            at += found;
            if frames.zeros.last().is_some_and(|(_, last)| last != origin) {
                frames.zeros.push((at, *origin));
            }
        }
        frames
    }

    /// The zero in the frame of the first stretch.
    pub(super) fn first(&self) -> [f64; 3] {
        self.zeros[0].1
    }

    /// Whether they are of a file on the 4th axis.
    pub(super) fn on_axis(&self) -> bool {
        self.turning.is_some()
    }

    /// The moves as the file has them, measured from its zero. Curves are
    /// worked out as short straight cuts; they are written as arcs, and what
    /// is left without the points that add nothing to its shape. What lies in
    /// `as_laid` ([`Program::as_laid`]) is written as it is.
    pub(super) fn as_written(&self, moves: &[Move], as_laid: &[[usize; 2]]) -> Vec<Move> {
        let fitted = |moves: &[Move]| thin(&fit_arcs_in_a_file(moves, ARC_FIT_TOLERANCE), THIN_TOLERANCE);
        let ends = self.zeros.iter().skip(1).map(|(at, _)| *at).chain([moves.len()]);
        let mut written: Vec<Move> = Vec::new();
        for ((from, origin), to) in self.zeros.iter().zip(ends) {
            // No more than two copies of the moves at once.
            let mut stretch: Vec<Move> = Vec::new();
            let mut at = *from;
            for [first, end] in as_laid.iter().map(|its| its.map(|i| i.clamp(*from, to))).filter(|[a, b]| a < b) {
                stretch.append(&mut fitted(&moves[at..first]));
                stretch.extend_from_slice(&moves[first..end]);
                at = end;
            }
            stretch.append(&mut fitted(&moves[at..to]));
            measure_from(&mut stretch, *origin);
            if written.is_empty() {
                written = stretch;
            } else {
                written.append(&mut stretch);
            }
        }
        written
    }

    /// `program` as text: on the 4th axis as such a file is written, but for
    /// one that turns nothing, which is none to run.
    pub(super) fn text(&self, program: &Program) -> String {
        match self.turning.filter(|_| program.on_axis()) {
            Some(turning) => carvera::write_on_axis(program, turning.back, turning.travel),
            None => carvera::write(program),
        }
    }

    /// What of the firmware's rules `gcode` breaks, as the file it is. A file
    /// that puts no tool in, as of a pocket that finds nothing left to clear,
    /// has nothing to turn the bar for.
    pub(super) fn lint(&self, gcode: &str) -> Vec<String> {
        if self.turning.is_some() && gcode.lines().any(|line| line.starts_with("M6 ")) { carvera::lint_on_axis(gcode) } else { carvera::lint(gcode) }
    }

    /// `gcode` read back with its zero at `origin`. On the 4th axis every
    /// move must have an angle said before it, since the tool was put in.
    pub(super) fn read(&self, gcode: &str, origin: [f64; 3]) -> Result<Interpreted, Vec<String>> {
        let read = match self.turning {
            Some(turning) => gcode::interpret_on_axis(gcode, origin, turning.travel),
            None => gcode::interpret_at(gcode, origin),
        }
        .map_err(|e| vec![format!("Internal error: the G-code does not read back ({e}).")])?;
        let wrong = self.turning.and_then(|_| crate::axis::misturned(gcode, &read, &read.segments, None));
        wrong.map_or(Ok(read), |why| Err(vec![why]))
    }

    /// How long the file turns the 4th axis, with one tool in or with any.
    pub(super) fn turn_minutes(&self, read: &Interpreted, tool: Option<u32>) -> f64 {
        self.turning.map_or(0.0, |turning| read.turn_minutes(turning.rate, tool))
    }
}

/// What was `read` back of `gcode` with the first of `origins`, each part's
/// segments and crossings, from its line of `starts` to the next part's, read with its own
/// of `origins` instead: in the frame of the side the part is cut from.
pub(super) fn read_by_part(frames: &Frames, gcode: &str, mut read: Interpreted, starts: &[u32], origins: &[[f64; 3]]) -> Result<Interpreted, Vec<String>> {
    let Some(first) = origins.first() else { return Ok(read) };
    let mut others: Vec<[f64; 3]> = Vec::new();
    for origin in origins {
        if origin != first && !others.contains(origin) {
            others.push(*origin);
        }
    }
    let part_of = |line: u32| starts.iter().rposition(|start| *start <= line);
    for origin in others {
        let again = frames.read(gcode, origin)?;
        if again.segments.len() != read.segments.len() || again.crossings.len() != read.crossings.len() {
            return Err(vec!["Internal error: the G-code reads back otherwise from another side.".to_string()]);
        }
        if read.segments.iter().zip(&again.segments).any(|(segment, again)| segment.line != again.line) {
            return Err(vec!["Internal error: the G-code reads back otherwise from another side.".to_string()]);
        }
        let own = |line: u32| part_of(line).is_some_and(|k| origins[k] == origin);
        read.segments = read.segments.iter().zip(&again.segments).map(|(segment, again)| if own(segment.line) { again } else { segment }.clone()).collect();
        for (crossing, again) in read.crossings.iter_mut().zip(again.crossings) {
            if own(crossing.line) {
                *crossing = again;
            }
        }
    }
    Ok(read)
}

/// The highest any of `parts` goes over the file's zero at a rapid, each in
/// its own frame with the zero at its own of `origins`: the height the tool
/// is taken to before the material is turned under it.
pub(super) fn highest_travel(parts: &[(&str, &Built)], origins: &[[f64; 3]]) -> f64 {
    let highest = parts.iter().zip(origins).map(|((_, built), origin)| crate::axis::highest_rapid(&built.program.moves) - origin[2]);
    highest.fold(f64::NEG_INFINITY, f64::max)
}

/// Raises the tool, standing at `from` in its part's frame, to `z` there, at
/// the end of `moves`: before the spindle stops, where that is the last of
/// them, so that a part that keeps the tool in finds it so. Gives where the
/// tool then stands.
pub(super) fn raised(moves: &mut Vec<Move>, from: [f64; 3], z: f64) -> [f64; 3] {
    // Up already, give or take what taking a place from one side's frame to
    // another's rounds. What stands last in `moves` may then be of a side
    // before `from`'s, after a part with no moves.
    if z <= from[2] + 1e-6 {
        return from;
    }
    let to = [from[0], from[1], z];
    let last = moves.iter().rposition(|m| !matches!(m, Move::Comment { .. }));
    let at = last.filter(|&at| matches!(moves[at], Move::SpindleOff)).unwrap_or(moves.len());
    moves.insert(at, Move::Rapid { to });
    to
}
