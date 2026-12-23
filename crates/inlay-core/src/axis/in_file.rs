//! A file of a bar on the 4th axis: where its zero lies, how high the tool
//! travels, and the angles it says.
//!
//! Y0 and Z0 are on the axis, whichever side is up, and X0 is the
//! Controller's own point by the headstock: the stock's origin says nothing
//! here. The builders count as on the bed, from the lower left corner of the
//! face up, so the file's zero lies half the bar's width seen across and half
//! its height from there, and along the bar where the face of the chuck's
//! jaws puts it ([`InFile::zero`]). The tool travels at one height, the same
//! at every angle ([`InFile::travel`]), and is taken to it by the file itself
//! before every turn ([`InFile::turned`]).

use super::{module_of, swept::swept, Angle, Module, Widest, IN_CHUCK};
use crate::gcode::{Interpreted, Segment};
use crate::project::Project;
use crate::toolpath::Move;

/// How far an angle read back may be from the one it was written as,
/// degrees: it is written to three places.
const SAME_ANGLE: f64 = 0.0006;

/// What the files of a bar on the axis hang on, of its project.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InFile {
    /// Where the file's X0 lies along the bar, from its low end, mm. Below 0
    /// where the jaws' face stands further from X0 than the bar is held.
    x0: f64,
    /// Half of the widest that turns or stands about the axis, mm: the
    /// circle the bar sweeps, the chuck, and the tailstock where it is on.
    widest: f64,
    /// Which of them that is.
    what: Widest,
    module: Module,
}

impl InFile {
    /// Of the files of `project`, as it is or as its material lies at a
    /// step; None on the bed. An error, in words, where how much of the bar
    /// is in the chuck is not said: where X0 lies is then not known.
    pub fn of(project: &Project) -> Result<Option<InFile>, String> {
        let Some(bar) = project.base.held.bar() else {
            return Ok(None);
        };
        let in_chuck = bar.in_chuck.ok_or(IN_CHUCK)?;
        let module = module_of(project);
        let [_, deep, thick] = crate::views::size_of(project);
        // At a slant the page and the thickness are those of the box round the
        // bar, which sweeps more than the bar does.
        let sweeps = bar.slanted.map_or_else(|| swept(bar.shape, deep, thick), |bar| bar.sweeps());
        let (what, widest) = Widest::of(sweeps, &module, bar.tailstock);
        Ok(Some(InFile {
            x0: in_chuck - module.jaws_face,
            widest,
            what,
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
    /// from the axis, a Z of the file: that much over the widest of the
    /// circle the bar sweeps, the chuck and the tailstock, the same at every
    /// angle. To the micrometre, upwards.
    pub fn travel(&self, safe: f64) -> f64 {
        ((self.widest + safe) * 1000.0 - 1e-6).ceil() / 1000.0
    }

    /// What reaches the furthest from the axis, and how far, mm.
    pub(crate) fn widest(&self) -> (Widest, f64) {
        (self.what, self.widest)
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
    /// in them: after each change of tool the tool is taken to the height of
    /// travel, `z` in the step's frame, or to the highest its rapids go
    /// where that is more, and the bar is turned, before the tool goes across
    /// and down.
    pub(crate) fn turned(&self, moves: Vec<Move>, z: f64, angle: Angle) -> Vec<Move> {
        let z = highest_rapid(&moves).max(z);
        let mut out = Vec::with_capacity(moves.len() + 2);
        let mut moves = moves.into_iter().peekable();
        while let Some(m) = moves.next() {
            let changed = matches!(m, Move::ToolChange { .. });
            out.push(m);
            if changed {
                out.extend(moves.next_if(|m| matches!(m, Move::SpindleOn { .. })));
                out.extend([Move::RapidZ { z }, Move::Turn { a: self.said(angle) }]);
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
/// number the file is to say) a move at another. None where they are right.
pub(crate) fn misturned<'a>(
    gcode: &str,
    read: &Interpreted,
    segments: impl IntoIterator<Item = &'a Segment>,
    angle: Option<f64>,
) -> Option<String> {
    let changes: Vec<u32> = (1u32..).zip(gcode.lines()).filter(|(_, line)| line.starts_with("M6 ")).map(|(at, _)| at).collect();
    segments.into_iter().find_map(|s| {
        let changed = changes[..changes.partition_point(|at| *at < s.line)].last().copied().unwrap_or(0);
        let turned = read.turns[..read.turns.partition_point(|t| t.line < s.line)].last().filter(|t| t.line > changed);
        match (turned, angle) {
            (None, _) => Some(format!("Internal error: line {} moves with no angle of the 4th axis said since the tool was put in.", s.line)),
            (Some(turned), Some(angle)) if (turned.a - angle).abs() > SAME_ANGLE => Some(format!(
                "Internal error: line {} is cut with the 4th axis at A{:.3}, and the step lies at A{angle:.3}.",
                s.line, turned.a
            )),
            _ => None,
        }
    })
}

/// As [`misturned`], of the moves of step `index` of the list, held against
/// the angle the step lies at. None for every step on the bed.
pub(crate) fn misturned_at<'a>(
    project: &Project,
    index: usize,
    gcode: &str,
    read: &Interpreted,
    segments: impl IntoIterator<Item = &'a Segment>,
) -> Option<String> {
    let angle = super::step_angles(project)?.get(index)?.angle;
    let to = f64::from(module_of(project).a_sign) * angle.degrees();
    misturned(gcode, read, segments, Some(to))
}
