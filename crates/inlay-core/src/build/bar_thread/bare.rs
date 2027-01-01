//! Whether what of the V does not cut keeps out of the bar: its shank, and its side over where its
//! cutting edges end.
//!
//! - **The part** holds both up ([`super::along`]), and of the bar nothing is thicker than the peg where the thread
//!   is. Beside it the bar may stand thicker than the part: a stem, or the bar as it was put in,
//!   past an end that is free in the drawing, or beside a stretch in the middle. The V's middle goes
//!   half the groove's width past such an end, and its rim and its shank further by all of theirs.
//! - **There the V's own edges may cut the bar**, its depths counted from what stands
//!   ([`Bar::under`]). What does not cut may not go in: that refuses the step.
//! - **What is known to cut** is as long as the tool's cutting edges are said to be, or where that is
//!   not said its slanted side.
//! - **A shank wider than the V** begins where the tool's lengths say. With none of them typed it is taken
//!   to begin as low as it can, where the V reaches its full width, as the jaws' check takes it
//!   ([`crate::axis`]): the thread alone is laid by that ([`cutter_of`]). What is refused for that says so.
//! - **A square bar's corners** are asked where they come up, between the places of a way too: on a fine
//!   thread it turns by 50° and more from one to the next ([`Bar::corners_up`]).
//! - **The bar counts as the lathe profiles left it**, whatever the passes before took of it.

use super::super::grooves::bar::Bar;
use super::super::grooves::bare::{lowest_shank, Bare, Hit};
pub(super) use super::super::grooves::bare::{edges_of, edges_taken};
use super::super::grooves::passes::Place;
use super::super::lathe::hundredth;
use super::super::num;
use super::super::turning_tasks::SAME_PLACE;
use super::said::thickness;
use super::THICKER;
use crate::lathe::faces::Cutter;
use crate::tools::Tool;

/// What reaches no further in than this does not count, mm: the bar may stand so much over the peg.
const NONE: f64 = THICKER / 2.0 + 1e-6;

/// The V as all of this step has it, its shank with it wherever that is taken to begin.
pub(super) fn cutter_of(tool: &Tool) -> Cutter {
    let cutter = Cutter::of(tool);
    Cutter { shank: cutter.shank.or_else(|| lowest_shank(tool, &cutter)), ..cutter }
}

/// Where the shank is taken to begin, and what settles it, with no full stop. None where that is known.
pub(super) fn shank_taken(tool: &Tool, cutter: &Cutter) -> Option<String> {
    let shank = cutter.shank.and_then(|_| lowest_shank(tool, cutter))?;
    Some(format!("Where the shank of \"{}\" begins is not known: it is {} mm wide, and taken to begin {} mm over the tip, where the V reaches its full width. Type the cutter's flute length or its shoulder length", tool.name, num(shank.diameter), num(shank.from)))
}

/// The shank before the side: where both would go in, it is the one that is told of.
fn bare(tool: &Tool, cutter: &Cutter) -> Vec<Bare> {
    let mut shank = cutter.shank.map(|shank| Bare::shank(tool, &shank, NONE));
    shank.iter_mut().for_each(|shank| shank.taken = shank_taken(tool, cutter));
    shank.into_iter().chain([Bare::side(tool, cutter, NONE)]).collect()
}

/// What refuses the step where the shank or the side of its V would go into the bar on its `ways`. The
/// thread goes over a `stretch` of the bar and the part from one of its `ends` to the other.
pub(super) fn refused(tool: &Tool, cutter: &Cutter, bar: &Bar, ways: &[Vec<Place>], stretch: [f64; 2], ends: [f64; 2]) -> Option<String> {
    let corners = ways.iter().flat_map(|way| way.windows(2)).flat_map(|w| bar.corners_up(&w[0], &w[1]));
    let places: Vec<Place> = ways.iter().flatten().copied().chain(corners).collect();
    let (Bare { name, known, taken, .. }, hit) = bare(tool, cutter).into_iter().find_map(|bare| bare.goes_in(bar, &places, stretch, |_, _| true).map(|hit| (bare, hit)))?;
    let Hit { past, x, out } = hit;
    let end = if x < stretch[0] { "low" } else { "far" };
    // Past the part a profile goes as far as its mills are wide.
    let wider = if x < ends[0] + SAME_PLACE || x > ends[1] - SAME_PLACE { " with a wider mill" } else { "" };
    let stands = format!("The bar still stands {} mm thick {} mm past the thread's {end} end, and {name}", thickness(2.0 * out), hundredth(past));
    Some(match taken {
        Some(taken) => format!("{stands} may run into it. {taken}, or turn the bar down further there by a lathe profile{wider} above this step."),
        None => format!("{stands}, {known}, would run into it. Turn the bar down further there by a lathe profile{wider} above this step, or take a cutter with more room over its tip."),
    })
}
