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
//!   ([`crate::axis`]): for the thread alone ([`cutter_of`]). What is refused for that says so.
//! - **A square bar's corners** are asked where they come up, between the places of a way too: on a fine
//!   thread it turns by 50° and more from one to the next ([`Bar::corners_up`]).
//! - **The bar counts as the lathe profiles left it**, whatever the passes before took of it.

use super::super::grooves::bar::Bar;
use super::super::grooves::passes::Place;
use super::super::lathe::hundredth;
use super::super::num;
use super::super::turning_tasks::SAME_PLACE;
use super::said::thickness;
use super::THICKER;
use crate::lathe::faces::Cutter;
use crate::sim::{Shank, ToolProfile};
use crate::tools::Tool;

/// How far apart the places are at which the bar is asked under what does not cut, besides its corners, mm.
const APART: f64 = 0.05;
/// What reaches no further in than this does not count, mm: the bar may stand so much over the peg.
const NONE: f64 = THICKER / 2.0 + 1e-6;

/// How far over its tip the edges of a V end.
pub(super) fn edges_of(tool: &Tool, cutter: &Cutter) -> f64 {
    tool.flute_length.unwrap_or_else(|| cutter.profile.height(cutter.profile.radius).unwrap_or(0.0))
}

/// Whether a tool has a shank wider than it cuts and no length that says where that begins.
fn begins_unknown(tool: &Tool) -> bool {
    tool.shank_diameter > tool.diameter + 1e-9 && tool.shoulder_length.or(tool.flute_length).is_none()
}

/// The V as all of this step has it, its shank with it wherever that is taken to begin.
pub(super) fn cutter_of(tool: &Tool) -> Cutter {
    let cutter = Cutter::of(tool);
    let shank = cutter.shank.or_else(|| begins_unknown(tool).then(|| Shank { from: edges_of(tool, &cutter), diameter: tool.shank_diameter }));
    Cutter { shank, ..cutter }
}

/// Where the shank is taken to begin, and what settles it, with no full stop. None where that is known.
pub(super) fn shank_taken(tool: &Tool, cutter: &Cutter) -> Option<String> {
    let shank = cutter.shank.filter(|_| begins_unknown(tool))?;
    Some(format!("Where the shank of \"{}\" begins is not known: it is {} mm wide, and taken to begin {} mm over the tip, where the V reaches its full width. Type the cutter's flute length or its shoulder length", tool.name, num(shank.diameter), num(shank.from)))
}

/// The same of how high the V cuts.
pub(super) fn edges_taken(tool: &Tool, cutter: &Cutter) -> Option<String> {
    tool.flute_length.is_none().then(|| format!("The flute length of \"{}\" is not typed, and it is taken to cut no higher than its slanted side, {} mm over its tip. Type that length", tool.name, num(edges_of(tool, cutter))))
}

/// What of a cutter does not cut: its underside and how far over the tip that is, its name, and in words
/// where it is known to be or what it is taken for.
struct Bare {
    body: ToolProfile,
    from: f64,
    name: String,
    known: String,
    taken: Option<String>,
}

/// The shank before the side: where both would go in, it is the one that is told of.
fn bare(tool: &Tool, cutter: &Cutter) -> Vec<Bare> {
    let edges = edges_of(tool, cutter);
    let side = Bare {
        body: ToolProfile { tip_radius: cutter.profile.radius_at(edges), ..cutter.profile.clone() },
        from: edges,
        name: format!("the side of \"{}\"", tool.name),
        known: format!("which cuts no higher than {} mm over its tip", num(edges)),
        taken: edges_taken(tool, cutter),
    };
    let shank = cutter.shank.map(|shank| Bare {
        body: ToolProfile::flat(shank.diameter),
        from: shank.from,
        name: format!("the shank of \"{}\"", tool.name),
        known: format!("{} mm wide from {} mm over its tip on", num(shank.diameter), num(shank.from)),
        taken: shank_taken(tool, cutter),
    });
    shank.into_iter().chain([side]).collect()
}

impl Bare {
    /// Where it goes into the bar on the `ways`, the nearest to the thread's `stretch`: how far past it,
    /// at which place along the bar, and how far out the bar stands there.
    fn goes_in(&self, bar: &Bar, ways: &[Vec<Place>], [from, to]: [f64; 2]) -> Option<(f64, f64, f64)> {
        let r = self.body.radius;
        let past = |x: f64| (from - x).max(x - to).max(0.0);
        let mut nearest: Option<(f64, f64, f64)> = None;
        let corners = ways.iter().flat_map(|way| way.windows(2)).flat_map(|w| bar.corners_up(&w[0], &w[1]));
        for place in &ways.iter().flatten().copied().chain(corners).collect::<Vec<Place>>() {
            let (over, sides) = (place.low + self.from + NONE, [place.x - r, place.x + r]);
            if bar.stands(place, sides, r) <= over {
                continue;
            }
            let count = (2.0 * r / APART).ceil() as usize;
            let tried = (0..=count).map(|i| sides[0] + 2.0 * r * i as f64 / count as f64);
            for x in tried.chain(bar.corners(sides)) {
                let out = bar.stands(place, [x, x], r);
                let rises = self.body.height((x - place.x).abs()).unwrap_or(f64::INFINITY);
                if out > over + rises && nearest.is_none_or(|(least, _, thick)| past(x) < least || (past(x) == least && out > thick)) {
                    nearest = Some((past(x), x, out));
                }
            }
        }
        nearest
    }
}

/// What refuses the step where the shank or the side of its V would go into the bar on its `ways`. The
/// thread goes over a `stretch` of the bar and the part from one of its `ends` to the other.
pub(super) fn refused(tool: &Tool, cutter: &Cutter, bar: &Bar, ways: &[Vec<Place>], stretch: [f64; 2], ends: [f64; 2]) -> Option<String> {
    let (Bare { name, known, taken, .. }, (past, x, out)) = bare(tool, cutter).into_iter().find_map(|bare| bare.goes_in(bar, ways, stretch).map(|at| (bare, at)))?;
    let end = if x < stretch[0] { "low" } else { "far" };
    // Past the part a profile goes as far as its mills are wide.
    let wider = if x < ends[0] + SAME_PLACE || x > ends[1] - SAME_PLACE { " with a wider mill" } else { "" };
    let stands = format!("The bar still stands {} mm thick {} mm past the thread's {end} end, and {name}", thickness(2.0 * out), hundredth(past));
    Some(match taken {
        Some(taken) => format!("{stands} may run into it. {taken}, or turn the bar down further there by a lathe profile{wider} above this step."),
        None => format!("{stands}, {known}, would run into it. Turn the bar down further there by a lathe profile{wider} above this step, or take a cutter with more room over its tip."),
    })
}
