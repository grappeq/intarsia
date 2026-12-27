//! What holds a bar at an end is a wall along the bar: on no move of a file,
//! cut or rapid, at any height and any angle, is the tool or the collet it
//! comes out of within one. The owner's rule: never pass over a chuck's jaws.
//!
//! The first chuck's wall stands where its jaws' tips lie and goes outward
//! without end; at the far end a second chuck's stands at its jaws' tips, a
//! tailstock's at the bar's end, and where the bar's end is free there is
//! none. The tool as wide as its widest and the collet, which is the machine's
//! holder, are each an upright cylinder about the tool's middle, whose nearest
//! side is kept as far off a wall as the tool is off the chuck itself
//! ([`super::Places`]). How high they stand is not asked. The spindle's housing
//! over the collet does not count here: it may stand over what holds the bar,
//! where it is high enough ([`crate::stick_out::OnAxis::keep_off`]). How far off a wall the tool's middle is to
//! stay for that is worked out here alone ([`Reach`]): what is refused is told
//! it, and a facing of all of the bar is laid by it ([`super::free_stretch`]).
//!
//! A curve is asked by the chords it is read back as, whose ends lie on it:
//! it leaves them by no more than [`crate::gcode::ARC_TOLERANCE`].

use super::{said, said_kept, widest};
use crate::gcode::Segment;
use crate::sim::{kept, Holder, SAME};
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
    /// Where it stands along the bar, mm from the first chuck's jaws' tips.
    at: f64,
    outward: Outward,
    /// What it is, and what a distance from it is measured from, in words.
    what: &'static str,
    from: &'static str,
    /// Why nothing goes there, in words.
    rule: &'static str,
}

/// The widest of what is kept off a wall, and how far its nearest side is
/// kept off a wall.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Reach {
    /// What it is, as the words before the tool's name: none of the tool.
    pub(super) of: &'static str,
    radius: f64,
    keep: f64,
}

impl Reach {
    /// Of `tool` held in `holder`, `keep` being kept off: the tool before the
    /// collet where they are as wide.
    pub(super) fn of(tool: &Tool, holder: Holder, keep: f64) -> Reach {
        let [tool, collet] = kept_off(tool, holder);
        let (of, radius) = if collet.1 > tool.1 { collet } else { tool };
        Reach { of, radius, keep }
    }

    /// Of any bit held in `holder` that is no wider than the collet: no tool's
    /// middle comes nearer, and a wider one stays further off.
    pub(super) fn of_any(holder: Holder, keep: f64) -> Reach {
        Reach { of: "", radius: holder.radius, keep }
    }

    /// The least the tool's middle stays off a wall, mm: to a hundredth, up,
    /// so that a middle as far off as is said keeps off it in a file too,
    /// which is written to a thousandth.
    pub(super) fn least(&self) -> f64 {
        ((self.radius + self.keep) * 100.0 - 1e-6).ceil() / 100.0
    }
}

/// What is kept off a wall, as upright cylinders about the tool's middle: what
/// each is, as the words before the tool's name, and how wide it is from
/// there. The tool at its widest, and the collet, no narrower than the shank.
fn kept_off(tool: &Tool, holder: Holder) -> [(&'static str, f64); 2] {
    [("", widest(tool) / 2.0), ("The collet of ", holder.radius.max(tool.shank_diameter / 2.0))]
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

    /// What it is, in words.
    pub(super) fn what(&self) -> &'static str {
        self.what
    }

    /// `span` along the bar, less what of it is within `off` of the wall.
    pub(super) fn off_from(&self, [low, high]: [f64; 2], off: f64) -> [f64; 2] {
        match self.outward {
            Outward::Low => [low.max(self.at + off), high],
            Outward::High => [low, high.min(self.at - off)],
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
    /// what reaches the furthest in, the tool before the collet where they
    /// reach alike. None where both keep off. A tool the file does not name is not this check's to say.
    pub(super) fn passed<'a>(
        &self,
        segments: impl IntoIterator<Item = &'a Segment>,
        tools: &[ProgramTool],
        holder: Holder,
        keep: f64,
    ) -> Option<String> {
        // How near the wall a side comes, of what of which tool, and how wide
        // that is.
        let mut worst: Option<(f64, &'static str, &Tool, f64)> = None;
        for s in segments {
            let Some(tool) = tools.iter().find(|t| t.number == s.tool).map(|t| &t.tool) else { continue };
            for (of, radius) in kept_off(tool, holder) {
                let side = self.off(s) - radius;
                if side < worst.map_or(kept(keep), |worst| worst.0) {
                    worst = Some((side, of, tool, radius));
                }
            }
        }
        worst.map(|(side, of, tool, radius)| {
            let whose = if of.is_empty() { "its" } else { "the tool's" };
            // Beside the wall it passes over nothing yet.
            let would = if side < -SAME {
                format!("pass over {}: {}", self.what, self.rule)
            } else {
                format!("come within {} mm of {}: no move goes that near, at any height", said_kept(keep), self.what)
            };
            let least = Reach { of, radius, keep }.least();
            format!("{of}\"{}\" would {would}. Keep {whose} middle {} mm or more from {}.", tool.name, said(least), self.from)
        })
    }
}
