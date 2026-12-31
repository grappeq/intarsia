//! What a step that cuts while the bar turns asks of its part beyond what that has: the groove of
//! a thread by its numbers, on a peg that the part has plain, or how much thinner than it is drawn
//! a thread of the part is cut.
//!
//! - **It is of the step's numbers** ([`crate::build::groove_asked`]) and never of its moves, so that
//!   the check finds what the moves cut that was not asked for: deeper than the root, wider than
//!   the groove, beside the stretch, of the other hand.
//! - **Each line of the round stock is asked by itself**, at its own place along the bar and round it
//!   and none beside it. So a cut is let off by no cell: it is found from the smallest difference
//!   said on, as on a plain peg.
//! - **Of the step's own check** all of that is let off, and nothing of any other step's.
//! - **Kept for what comes after it** ([`Asked::keep_round`]), the picture of the bar and the check
//!   of what the views hold, is no more than the step really cut, and only of lines where nothing
//!   had cut into the part before it. Where it cut deeper than asked by less than is said, it is as
//!   it cut: a view says its heights in steps of a cell, and would make a cell of a hair.

use std::borrow::Cow;

use super::Asked;
use crate::around::Around;
use crate::build::GrooveAsked;

/// For each line of `like`, in the order of its map, how far down `groove` asks it of the `part`, whose
/// lines are in the same order: a number as the map's are. NaN where it asks nothing.
pub(crate) fn lines_asked(groove: &GrooveAsked, part: &[f32], like: &Around) -> Vec<f32> {
    let map = like.map();
    let places: Vec<f64> = (0..map.nx).map(|column| map.centre(column, 0)[0]).collect();
    let line = |row: usize, x: f64| groove.floor(x, like.direction(row)).map_or(f32::NAN, |out| (out - like.sweeps()) as f32);
    let all = (0..map.ny).flat_map(|row| places.iter().map(move |x| (row, *x))).map(|(row, x)| line(row, x));
    let under = groove.under() as f32;
    if under.is_infinite() {
        return all.collect();
    }
    if part.len() != map.z.len() {
        // Nothing is let off that cannot be held against the part.
        return vec![f32::NAN; map.z.len()];
    }
    // Where the part is shallower than the root nothing deeper than it is asked but what is taken off.
    all.zip(part).map(|(asked, part)| if asked.is_nan() || part.is_nan() { f32::NAN } else { asked.max(*part - under) }).collect()
}

/// The lines of a part ([`crate::around::lines_of`]) as low as `asked` where that is lower: what a
/// cut is held against. A line the part is not on stays so.
pub(crate) fn as_asked<'a>(part: &'a [f32], asked: &[f32]) -> Cow<'a, [f32]> {
    if asked.len() != part.len() {
        return Cow::Borrowed(part);
    }
    // `f32::min` passes over a NaN.
    Cow::Owned(part.iter().zip(asked).map(|(part, asked)| if part.is_nan() { *part } else { part.min(*asked) }).collect())
}

impl Asked {
    /// How low the steps so far asked each line round the bar of part `model`; empty where none did.
    pub(crate) fn of_round(&self, model: u32) -> &[f32] {
        self.rounds.iter().find(|(m, _)| *m == model).map_or(&[], |(_, lines)| &lines[..])
    }

    /// Keeps what a step asked of the lines of part `model`, `lines` as [`lines_asked`] gave them:
    /// see the module. `part` is the part's own lines, `before` and `now` the bar's before and after
    /// the step, and `smallest` the smallest difference said.
    pub(crate) fn keep_round(&mut self, model: u32, lines: &[f32], part: &[f32], [before, now]: [&[f32]; 2], smallest: f64) {
        if [part.len(), before.len(), now.len()] != [lines.len(); 3] {
            return;
        }
        let at = self.rounds.iter().position(|(m, _)| *m == model).unwrap_or_else(|| {
            self.rounds.push((model, vec![f32::NAN; lines.len()]));
            self.rounds.len() - 1
        });
        let smallest = smallest as f32;
        for (i, kept) in self.rounds[at].1.iter_mut().enumerate() {
            let stood = part[i].min(*kept);
            if !lines[i].is_nan() && before[i] >= stood - smallest {
                *kept = kept.min(if now[i] > lines[i] - smallest { now[i] } else { lines[i] });
            }
        }
    }
}
