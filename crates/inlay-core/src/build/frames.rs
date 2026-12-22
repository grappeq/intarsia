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

use super::*;

/// Where the file's zero lies, in the frame of each stretch of a program's
/// moves: the place in the moves the stretch begins at, and the zero.
pub(super) struct Frames(Vec<(usize, [f64; 3])>);

impl Frames {
    /// Of a program in one frame, its zero at `origin`.
    pub(super) fn one(origin: [f64; 3]) -> Frames {
        Frames(vec![(0, origin)])
    }

    /// Of `moves` joined from parts, each beginning with its comment
    /// (`markers`, in order) and measured from its own of `origins`.
    pub(super) fn of_parts(moves: &[Move], markers: &[String], origins: &[[f64; 3]]) -> Frames {
        let mut frames = Frames::one(origins.first().copied().unwrap_or([0.0; 3]));
        let mut at = 0;
        for (marker, origin) in markers.iter().zip(origins) {
            let Some(found) = moves[at..].iter().position(|m| matches!(m, Move::Comment { text } if text == marker)) else {
                continue;
            };
            at += found;
            if frames.0.last().is_some_and(|(_, last)| last != origin) {
                frames.0.push((at, *origin));
            }
        }
        frames
    }

    /// The zero in the frame of the first stretch.
    pub(super) fn first(&self) -> [f64; 3] {
        self.0[0].1
    }

    /// The moves as the file has them, measured from its zero. Curves are
    /// worked out as short straight cuts; they are written as arcs, and what
    /// is left without the points that add nothing to its shape.
    pub(super) fn as_written(&self, moves: &[Move]) -> Vec<Move> {
        let ends = self.0.iter().skip(1).map(|(at, _)| *at).chain([moves.len()]);
        self.0
            .iter()
            .zip(ends)
            .flat_map(|((from, origin), to)| {
                measured_from(&thin(&fit_arcs(&moves[*from..to], ARC_FIT_TOLERANCE), THIN_TOLERANCE), *origin)
            })
            .collect()
    }
}

/// What was `read` back of `gcode` with the first of `origins`, each part's
/// segments, from its line of `starts` to the next part's, read with its own
/// of `origins` instead: in the frame of the side the part is cut from.
pub(super) fn read_by_part(gcode: &str, mut read: Interpreted, starts: &[u32], origins: &[[f64; 3]]) -> Result<Interpreted, Vec<String>> {
    let Some(first) = origins.first() else { return Ok(read) };
    let mut others: Vec<[f64; 3]> = Vec::new();
    for origin in origins {
        if origin != first && !others.contains(origin) {
            others.push(*origin);
        }
    }
    let part_of = |line: u32| starts.iter().rposition(|start| *start <= line);
    for origin in others {
        let again = gcode::interpret_at(gcode, origin).map_err(|e| vec![format!("Internal error: the G-code does not read back ({e}).")])?;
        if again.segments.len() != read.segments.len() {
            return Err(vec!["Internal error: the G-code reads back otherwise from another side.".to_string()]);
        }
        for (segment, again) in read.segments.iter_mut().zip(again.segments) {
            if segment.line != again.line {
                return Err(vec!["Internal error: the G-code reads back otherwise from another side.".to_string()]);
            }
            if part_of(segment.line).is_some_and(|k| origins[k] == origin) {
                *segment = again;
            }
        }
    }
    Ok(read)
}

/// The highest any of `parts` goes over the file's zero at a rapid, each in
/// its own frame with the zero at its own of `origins`: the height the tool
/// is taken to before the material is turned under it.
pub(super) fn highest_travel(parts: &[(&str, &Built)], origins: &[[f64; 3]]) -> f64 {
    let rapids = parts.iter().zip(origins).flat_map(|((_, built), origin)| {
        built.program.moves.iter().filter_map(|m| match m {
            Move::Rapid { to } => Some(to[2] - origin[2]),
            Move::RapidZ { z } => Some(z - origin[2]),
            _ => None,
        })
    });
    rapids.fold(f64::NEG_INFINITY, f64::max)
}

/// Raises the tool, standing at `from` in its part's frame, to `z` there, at
/// the end of `moves`: before the spindle stops, where that is the last of
/// them, so that a part that keeps the tool in finds it so. Gives where the
/// tool then stands.
pub(super) fn raised(moves: &mut Vec<Move>, from: [f64; 3], z: f64) -> [f64; 3] {
    if z <= from[2] {
        return from;
    }
    let to = [from[0], from[1], z];
    let last = moves.iter().rposition(|m| !matches!(m, Move::Comment { .. }));
    let at = last.filter(|&at| matches!(moves[at], Move::SpindleOff)).unwrap_or(moves.len());
    moves.insert(at, Move::Rapid { to });
    to
}
