//! The angle the bar is turned to at each move of a file: one rule, for the round stock a
//! list is cut on (`crate::timeline`) and for the page, which draws the path wound round
//! the bar with it.
//!
//! A cut that turns the bar says its own two angles. Every other move is made with the bar
//! as the file had it last, by a turn, a cut that turned or a calling back of whole turns
//! ([`crate::gcode::Interpreted::called_back`]): from there on the angle is less by those
//! turns, and the bar stands as it did.

use super::Stroke;
use crate::axis::{module_of, turns_between};
use crate::gcode::{Interpreted, Segment};
use crate::project::Project;

/// A move of the file read as `file`, `a_sign` the machine's sign of A, with the angles the
/// bar is turned to at its ends; its places are as the segment has them. None where the
/// file said no angle before it.
pub(crate) fn stroke_of(segment: &Segment, file: &Interpreted, a_sign: i8) -> Option<Stroke> {
    let stands = segment.turns.map_or_else(|| file.said_before(segment.line).map(|(a, _)| a), |turns| Some(turns[0]))?;
    Some(Stroke::of(segment, stands, a_sign))
}

/// Whether a stretch turns the bar: in one of its cuts, or, `between`, between them
/// ([`turns_between`]).
pub(crate) fn turns_the_bar(segments: &[Segment], between: bool) -> bool {
    between || segments.iter().any(|s| s.turns.is_some())
}

/// What the angles in the files of a project on the 4th axis hang on beside the files.
#[derive(Debug, Clone, PartialEq)]
pub struct BarAngles {
    a_sign: i8,
    /// The ids of the steps that turn the bar between their cuts.
    between: Vec<String>,
}

impl BarAngles {
    /// Of the files of `project`. None on the bed.
    pub fn of(project: &Project) -> Option<BarAngles> {
        project.base.held.on_axis().then(|| BarAngles {
            a_sign: module_of(project).a_sign,
            between: (0..project.steps.len()).filter(|&index| turns_between(project, index)).map(|index| project.steps[index].id.clone()).collect(),
        })
    }

    /// For each of `segments`, the moves of step `step_id` in the file read as `file`, the
    /// angle the bar is turned to at its start and at its end, as [`Stroke::turned`] has
    /// them. Empty for a step that does not turn the bar, and where a move has no angle
    /// said before it.
    pub fn turned(&self, step_id: &str, segments: &[Segment], file: &Interpreted) -> Vec<[f64; 2]> {
        if !turns_the_bar(segments, self.between.iter().any(|id| id == step_id)) {
            return Vec::new();
        }
        segments.iter().map(|s| Some(stroke_of(s, file, self.a_sign)?.turned)).collect::<Option<_>>().unwrap_or_default()
    }
}

#[cfg(test)]
pub(crate) mod tests;
