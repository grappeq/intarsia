//! The clearances of a bar on the 4th axis, for the page to draw: the stretches
//! of the bar a bit never cuts, the stretch in which a part whose ends are cut
//! round fits, and how deep the bit cuts there ([`clearances`]).
//!
//! Nothing is worked out here a second time. Where the middle of a tool may be is
//! [`super::near_an_end::off_the_ends`]'s to say, by the walls every file is held
//! to, and how deep it cuts is [`super::reach`]'s. This only adds the tool's own
//! radius: its edge cuts that much nearer an end than its middle goes, and a part
//! it is to cut round the end of begins that much further off, and further by what
//! the steps ask beside it ([`beside`]): the allowance the first passes of a
//! contour leave for the finishing one, or the wider slot of a parting off.
//!
//! It shows, and refuses nothing.

use serde::Serialize;

use super::near_an_end::{any_off_the_ends, off_the_ends};
use super::{reach, refused, said, BoundBy, FarEnd, ReachAsk, Tips};
use crate::build::SLOT;
use crate::project::{Project, Task};
use crate::tools::{Tool, ToolKind};

/// The least a part is long, mm: a bar with less room for one is too short.
const LEAST: f64 = 0.001;

/// From where to where along the bar, mm from the first chuck's jaws' tips.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Along {
    pub from: f64,
    pub to: f64,
}

/// How deep the bit cuts wherever it may go along the bar: the least there is.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Depth {
    /// Below the top of the bar as it lies, mm; 0 where it cuts none of the bar
    /// somewhere, as where the housing cannot pass over the jaws.
    pub cuts: f64,
    /// What it ends at.
    pub bound_by: BoundBy,
}

/// See [`clearances`].
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Clearances {
    /// Why no step is cut on the bar as it is, or why the bit cannot sit so, in
    /// words. In the first case nothing below is known.
    pub refused: Option<String>,
    /// How long the bar is, mm, X 0 being the first chuck's jaws' tips; None where
    /// no step is cut on it.
    pub length: Option<f64>,
    /// What holds the far end.
    pub far_end: FarEnd,
    /// Where the middle of the bit may be within the bar; with no bit, where that
    /// of any may at the most: the ring that holds for every bit. A bit wider than
    /// the collet stays further off. A free far end has nothing in the way, and
    /// this ends there with the bar, which no ring is to be drawn for. None where
    /// it may be nowhere.
    pub middle: Option<Along>,
    /// The stretches the bit's edge never reaches, one at each end that is held,
    /// or all of the bar where the bit has no place on it. None at a free far end.
    /// Empty with no bit: how far it is hangs on how wide the bit is.
    pub never_cut: Vec<Along>,
    /// Where a part fits whose ends the bit cuts round, what the steps ask beside
    /// each ([`beside`]) left free. At a free far end it goes to the bar's own end: the bit goes past
    /// that as far as it is to, and its edge may be anywhere up to there. None
    /// with no bit, and where `no_part` says why.
    pub part: Option<Along>,
    pub no_part: Option<String>,
    /// None with no bit, and where it is not known or the bit has no place.
    pub depth: Option<Depth>,
}

/// Whether a tool of `kind` cuts round the end of a part: what a contour or a
/// lathe profile takes.
fn cuts_round(kind: ToolKind) -> bool {
    matches!(kind, ToolKind::FlatEnd | ToolKind::BallEnd | ToolKind::VBit)
}

impl Along {
    /// To the thousandth inward, so that a part as large as is said fits. None
    /// where it is shorter than `least`.
    fn of(from: f64, to: f64, least: f64) -> Option<Along> {
        (to - from >= least - 1e-9).then(|| Along { from: (from * 1000.0 - 1e-6).ceil() / 1000.0, to: (to * 1000.0 + 1e-6).floor() / 1000.0 })
    }
}

/// The clearances of the bar of `project` for the bit of `ask`, or with none of the
/// bar alone. None on the bed, and with no drawing.
///
/// The ends hold at every angle the bar is turned to; the depth is for the side
/// that is up at that of `ask`.
pub fn clearances(project: &Project, ask: Option<&ReachAsk>) -> Option<Clearances> {
    let tips = Tips::of(project).filter(|_| project.design.is_some())?;
    let mut answer = Clearances { refused: refused::of_the_bar(project), length: None, far_end: tips.far_end(), middle: None, never_cut: Vec::new(), part: None, no_part: None, depth: None };
    if answer.refused.is_some() {
        return Some(answer);
    }
    let [long, ..] = crate::views::size_of(project);
    let middle = match ask.map_or_else(|| any_off_the_ends(project), |ask| off_the_ends(project, &ask.tool)) {
        Ok(middle) => middle,
        Err(why) => {
            answer.refused = Some(why);
            return Some(answer);
        }
    };
    answer.length = Some(long);
    answer.middle = Along::of(middle[0], middle[1].min(long), 0.0);
    let Some(ask) = ask else { return Some(answer) };

    answer.never_cut = never_cut(middle, ask.tool.diameter / 2.0, long);
    let reached = reach(project, ask)?;
    answer.refused = reached.refused;
    // The stretches in which a tool goes at all lie where its middle may be.
    let cut = reached.stretches.iter().filter_map(|one| Some(Depth { cuts: one.cuts?, bound_by: one.bound_by? }));
    answer.depth = cut.reduce(|least, one| if one.cuts < least.cuts { one } else { least });
    match part(project, &ask.tool, middle, long, answer.depth) {
        Ok(part) => answer.part = Some(part),
        Err(why) => answer.no_part = Some(why),
    }
    Some(answer)
}

/// What of a bar `long` long the edge of a bit, `radius` from its middle, never
/// reaches, the middle staying within `low` and `high`.
fn never_cut([low, high]: [f64; 2], radius: f64, long: f64) -> Vec<Along> {
    if high < low {
        return Along::of(0.0, long, LEAST).into_iter().collect();
    }
    let ends = [Along::of(0.0, (low - radius).min(long), LEAST), Along::of((high + radius).max(0.0), long, LEAST)];
    ends.into_iter().flatten().collect()
}

/// How much of the bar a step cuts beside the low end of a part and beside its high
/// one with `tool`, mm: the width of the bit and the finishing allowance of the
/// project, which the first passes of a contour stay off the part by; and at the
/// low end the slot of a parting off, where a step of the project parts off with it.
fn beside(project: &Project, tool: &Tool) -> [f64; 2] {
    let round = tool.diameter + project.setup.finish_allowance;
    let parts_off = project.steps.iter().any(|step| matches!(&step.task, Task::PartOff(off) if off.tool_id.as_deref() == Some(tool.id.as_str())));
    [if parts_off { round.max(SLOT * tool.diameter) } else { round }, round]
}

/// Where a part fits in a bar `long` long whose ends `tool` cuts round, its middle
/// staying within `low` and `high` and `depth` being how deep it cuts; or why none does.
fn part(project: &Project, tool: &Tool, [low, high]: [f64; 2], long: f64, depth: Option<Depth>) -> Result<Along, String> {
    let name = &tool.name;
    if !cuts_round(tool.kind) {
        return Err(format!("\"{name}\" does not cut round the end of a part."));
    }
    let ([near, far], radius) = (beside(project, tool), tool.diameter / 2.0);
    let (from, to) = (low - radius + near, (high + radius - far).min(long));
    let fits = Along::of(from, to, LEAST).ok_or_else(|| format!("The bar is too short: \"{name}\" needs more than {} mm of it to cut round both ends of a part.", said(from + long - to)))?;
    match depth {
        Some(depth) if depth.cuts > 0.0 => Ok(fits),
        Some(_) => Err(format!("What stands over \"{name}\" keeps it off the bar: it does not reach the material everywhere along it.")),
        None => Err(format!("\"{name}\" has no way to sit in the collet on this bar.")),
    }
}
