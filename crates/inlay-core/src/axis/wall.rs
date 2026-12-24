//! What holds a bar at an end is a wall along the bar: on no move of a file,
//! cut or rapid, at any height and any angle, is any of what moves with the
//! spindle within one. The owner's rule: never pass over a chuck's jaws.
//!
//! The first chuck's wall stands where its jaws' tips lie and goes outward
//! without end; at the far end a second chuck's stands at its jaws' tips, a
//! tailstock's at the bar's end, and where the bar's end is free there is
//! none. The tool as wide as its widest, the holder and the spindle are each
//! an upright cylinder about the tool's middle, whose nearest side is kept as
//! far off a wall as the tool is off the chuck itself ([`super::Places`]). How
//! high they stand is not asked.
//!
//! A curve is asked by the chords it is read back as, whose ends lie on it:
//! it leaves them by no more than [`crate::gcode::ARC_TOLERANCE`].

use super::{said, widest};
use crate::gcode::Segment;
use crate::sim::{kept, over_a_bit, Holder};
use crate::toolpath::ProgramTool;
use crate::tools::Tool;

/// Which way along the bar a wall goes on without end.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Outward {
    /// Towards the headstock.
    Low,
    High,
}

/// One wall.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Wall {
    /// Where it stands along the bar, mm from the bar's end in the chuck.
    at: f64,
    outward: Outward,
    /// What it is, and what a distance from it is measured from, in words.
    what: &'static str,
    from: &'static str,
    /// Why nothing goes there, in words.
    rule: &'static str,
}

const TIPS: &str = "the jaws' tips";
const NOWHERE: &str = "no move goes there, at any height";

impl Wall {
    /// Of the first chuck, whose jaws' tips lie at `at`.
    pub(super) fn chuck(at: f64) -> Wall {
        Wall { at, outward: Outward::Low, what: super::JAWS, from: TIPS, rule: NOWHERE }
    }

    /// Of a second chuck, whose jaws' tips lie at `at`.
    pub(super) fn second_chuck(at: f64) -> Wall {
        Wall { at, outward: Outward::High, what: super::SECOND_JAWS, from: TIPS, rule: NOWHERE }
    }

    /// Of a tailstock, on which the bar's end lies at `at`.
    pub(super) fn tailstock(at: f64) -> Wall {
        Wall {
            at,
            outward: Outward::High,
            what: "the tailstock",
            from: "the bar's end",
            rule: "no move goes past the bar's end there, at any height",
        }
    }

    /// How far off the wall the tool's middle is where it comes the nearest on
    /// a move, mm: less than 0 where it is within it.
    fn off(&self, s: &Segment) -> f64 {
        match self.outward {
            Outward::Low => s.from[0].min(s.to[0]) - self.at,
            Outward::High => self.at - s.from[0].max(s.to[0]),
        }
    }

    /// What is wrong with a file that makes the moves `segments` with
    /// `tools`, held in `holder`, `keep` being kept off the wall: one line, of
    /// what reaches the furthest in, the tool before the holder and the
    /// holder before the spindle where they reach alike. None where all of it
    /// keeps off. A tool the file does not name is not this check's to say.
    pub(super) fn passed<'a>(
        &self,
        segments: impl IntoIterator<Item = &'a Segment>,
        tools: &[ProgramTool],
        holder: Holder,
        keep: f64,
    ) -> Option<String> {
        // How near the wall a side comes, of what of which tool, and how wide
        // that is.
        let mut worst: Option<(f64, &str, &Tool, f64)> = None;
        for s in segments {
            let Some(tool) = tools.iter().find(|t| t.number == s.tool).map(|t| &t.tool) else { continue };
            let [over, spindle] = over_a_bit(holder, tool.shank_diameter);
            let all = [
                Some(("", widest(tool) / 2.0)),
                over.map(|(radius, _)| ("The holder of ", radius)),
                spindle.map(|(radius, _)| ("The spindle over ", radius)),
            ];
            for (of, radius) in all.into_iter().flatten() {
                let side = self.off(s) - radius;
                if side < worst.map_or(kept(keep), |worst| worst.0) {
                    worst = Some((side, of, tool, radius));
                }
            }
        }
        worst.map(|(_, of, tool, radius)| {
            let whose = if of.is_empty() { "its" } else { "the tool's" };
            // Up, so that a middle as far off as is said keeps off the wall.
            let least = ((radius + keep) * 100.0 - 1e-6).ceil() / 100.0;
            format!("{of}\"{}\" would pass over {}: {}. Keep {whose} middle {} mm or more from {}.", tool.name, self.what, self.rule, said(least), self.from)
        })
    }
}
