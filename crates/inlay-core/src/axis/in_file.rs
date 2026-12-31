//! A file of a bar on the 4th axis: where its zero lies, how high the tool
//! travels, and the angles it says.
//!
//! Y0 and Z0 are on the axis, whichever side is up, and X0 is the
//! Controller's own point by the headstock: the stock's origin says nothing
//! here. The builders count as on the bed, from the lower left corner of the
//! face up, so the file's zero lies half the bar's width seen across and half
//! its height from there, and along the bar where the face of the chuck's
//! jaws puts it ([`InFile::zero`]). The tool travels at one height, the same
//! at every angle ([`InFile::travel`]). The bar is turned with the tool at the
//! back, where it has just been put in ([`InFile::turned`]), or between two
//! steps of one tool with it up at that height.

use super::{module_of, swept, Angle, Module, Tips, LENGTH_NOT_SAID};
use crate::gcode::{Interpreted, Segment};
use crate::project::{Project, Task};
use crate::toolpath::Move;

/// How far an angle read back may be from the one it was written as,
/// degrees: it is written to three places.
pub(super) const SAME_ANGLE: f64 = 0.0006;

/// What the files of a bar on the axis hang on, of its project.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InFile {
    /// Where the file's X0 lies along the bar, from the jaws' tips, mm: below 0,
    /// as those stand further from the headstock.
    x0: f64,
    /// How far from the axis the bar reaches as it turns, mm.
    sweeps: f64,
    module: Module,
}

impl InFile {
    /// Of the files of `project`, as it is or as its material lies at a
    /// step; None on the bed. An error, in words, where how long the bar is
    /// between the jaws is not said: nothing is built on it then.
    pub fn of(project: &Project) -> Result<Option<InFile>, String> {
        let Some(tips) = Tips::of(project) else {
            return Ok(None);
        };
        let tips = tips.first().ok_or(LENGTH_NOT_SAID)?;
        let module = module_of(project);
        let Some(sweeps) = swept::of(project) else {
            return Ok(None);
        };
        Ok(Some(InFile {
            x0: tips - module.jaws_face,
            sweeps,
            module,
        }))
    }

    /// Where the file's zero lies in the frame the builders count in, of the
    /// bar `size` large as it lies with a side up: width along X, depth seen
    /// across, height. To the micrometre, as the file is written. The one
    /// place that says it, for a step's own file, the joined one and what is
    /// read back of either.
    pub fn zero(&self, [_, across, high]: [f64; 3]) -> [f64; 3] {
        let micro = |v: f64| (v * 1000.0).round() / 1000.0 + 0.0;
        [micro(self.x0), micro(across / 2.0), -micro(high / 2.0)]
    }

    /// The height of travel of a step whose safe height is `safe`, counted
    /// from the axis, a Z of the file: that much over the circle the bar
    /// sweeps, the same at every angle. What holds the bar does not raise it:
    /// no move of a file is over a chuck or a tailstock (`super::wall`). To the
    /// micrometre, upwards.
    pub fn travel(&self, safe: f64) -> f64 {
        ((self.sweeps + safe) * 1000.0 - 1e-6).ceil() / 1000.0
    }

    /// How far from the axis the bar reaches as it turns, mm.
    pub(crate) fn sweeps(&self) -> f64 {
        self.sweeps
    }

    /// The machine's Y behind the module, where the file takes the tool
    /// before each change of it and at its end.
    pub(crate) fn back(&self) -> f64 {
        self.module.back_y
    }

    /// The number the file says for the bar's `angle`: the machine's sign in
    /// it, within one turn of 0.
    pub fn said(&self, angle: Angle) -> f64 {
        angle.degrees() * f64::from(self.module.a_sign) + 0.0
    }

    /// How fast the machine turns the bar, degrees a minute.
    pub fn turn_rate(&self) -> f64 {
        self.module.turn_rate
    }

    /// The moves of a step cut with the bar at `angle`, the step's own turn
    /// in them: after each change of tool the bar is turned, the tool at the
    /// back with Z up yet, before it comes out and down.
    pub(crate) fn turned(&self, moves: Vec<Move>, angle: Angle) -> Vec<Move> {
        let mut out = Vec::with_capacity(moves.len() + 1);
        let mut moves = moves.into_iter().peekable();
        while let Some(m) = moves.next() {
            let changed = matches!(m, Move::ToolChange { .. });
            out.push(m);
            if changed {
                out.extend(moves.next_if(|m| matches!(m, Move::SpindleOn { .. })));
                out.push(Move::Turn { a: self.said(angle) });
            }
        }
        out
    }
}

/// The highest any rapid of `moves` goes, in their frame.
pub(crate) fn highest_rapid(moves: &[Move]) -> f64 {
    let rapids = moves.iter().filter_map(|m| match m {
        Move::Rapid { to } => Some(to[2]),
        Move::RapidZ { z } => Some(*z),
        _ => None,
    });
    rapids.fold(f64::NEG_INFINITY, f64::max)
}

/// What is wrong with the angles that the file `gcode`, read back as `read`,
/// says for its moves `segments`, in words: a move with no angle said before
/// it, or none since the last change of tool, and where `angle` is given (the
/// number the file is to say) a move at another. Where the bar stands after a
/// cut that turned it is where that cut ended, and after its whole turns are
/// called off what is left. Of a cut that turns the bar itself only that an
/// angle was said is asked. None where they are right.
pub(crate) fn misturned<'a>(
    gcode: &str,
    read: &Interpreted,
    segments: impl IntoIterator<Item = &'a Segment>,
    angle: Option<f64>,
) -> Option<String> {
    let changes: Vec<u32> = (1u32..).zip(gcode.lines()).filter(|(_, line)| line.starts_with("M6 ")).map(|(at, _)| at).collect();
    segments.into_iter().find_map(|s| {
        let changed = changes[..changes.partition_point(|at| *at < s.line)].last().copied().unwrap_or(0);
        let turned = read.said_before(s.line).filter(|(_, line)| *line > changed);
        match (turned, angle) {
            (None, _) => Some(format!("Internal error: line {} moves with no angle of the 4th axis said since the tool was put in.", s.line)),
            (Some((a, _)), Some(angle)) if s.turns.is_none() && (a - angle).abs() > SAME_ANGLE => Some(format!(
                "Internal error: line {} is cut with the 4th axis at A{:.3}, and the step lies at A{angle:.3}.",
                s.line, a
            )),
            _ => None,
        }
    })
}

/// Whether step `index` turns the bar between its cuts, to angles of its own.
pub(crate) fn turns_between(project: &Project, index: usize) -> bool {
    project.steps.get(index).is_some_and(|step| step.task.picked_faces().is_some() || matches!(step.task, Task::Grooves(_) | Task::BarThread(_)))
}

/// As [`misturned`], of the moves of step `index` of the list, held against
/// the angle the step lies at. A step that turns the bar in a cut is at no one
/// angle, and is held only to have one said; nor is one that turns it between its cuts, on
/// picked faces or along picked grooves of a part or a thread, which [`super::turned_otherwise`] holds against its own moves. None
/// for every step on the bed.
pub(crate) fn misturned_at<'a>(
    project: &Project,
    index: usize,
    gcode: &str,
    read: &Interpreted,
    segments: impl IntoIterator<Item = &'a Segment>,
) -> Option<String> {
    let angle = super::step_angles(project)?.get(index)?.angle;
    let to = f64::from(module_of(project).a_sign) * angle.degrees();
    let segments: Vec<&Segment> = segments.into_iter().collect();
    let locked = segments.iter().all(|s| s.turns.is_none()) && !turns_between(project, index);
    misturned(gcode, read, segments, locked.then_some(to))
}
