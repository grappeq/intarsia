//! "Finish to the model": a part's slopes and curves gone over with a ball end
//! mill ([`crate::finish_step`]).

use super::*;
use crate::finish_step::Finish;

/// What refuses a step that holds none of a part's shapes.
pub(super) const NO_PART: &str =
    "Finishing to the model goes over a part's shapes: choose the part's outline, or its sloped or curved faces.";

/// What refuses a step whose tie to the model says a depth, a start or
/// material to leave: it has none, and none is passed over in silence.
pub(super) const OF_ITS_OWN: &str =
    "Finishing goes down to the part itself: it takes no start, no greatest depth and no material left on the part. Take them out.";

/// What refuses every step that could otherwise be cut, until its file is made.
pub(super) const NOT_MADE_YET: &str =
    "The file of a step that finishes to the model is not made yet: the step can be set up, and nothing is cut by it.";

/// Why `tool` cannot finish a part, in words. None for a ball end mill.
pub(super) fn not_a_ball(tool: &Tool) -> Option<String> {
    let why = match tool.kind {
        ToolKind::BallEnd => return None,
        ToolKind::FlatEnd => "a flat end mill, which leaves steps on a slope",
        ToolKind::VBit => "a V-bit, which leaves grooves on a slope",
        ToolKind::CornerRound => "a corner-rounding bit, which shapes only edges",
        ToolKind::Drill => "a drill, which cuts only straight down",
        ToolKind::ThreadMill => "a thread mill, which cuts only threads",
    };
    Some(format!("\"{}\" is {why}: finishing to the model takes a ball end mill.", tool.name))
}

/// Finishes the shapes `cuts` are of, as `how` says: the tool and the shapes
/// are checked, and the step is then refused, as no file is made of it yet.
///
/// The part of each of the shapes is at hand here, lying where the project
/// places it: a step is refused before this where one is not. How deep the
/// ball cuts, against how long its cutting edges are, is not asked here: it
/// hangs on the path and on the material left over it.
pub(super) fn finish(ctx: &mut Context, cuts: &[crate::heights::ShapeCut], how: &Finish) -> Option<Cut> {
    let (tool, _cutting) = ctx.tool(how.tool_id.as_deref(), ToolKind::BallEnd, "a ball end mill")?;
    // A stepover typed for the step would say another than the ridge does.
    if ctx.step.cut_overrides.get(&tool.id).is_some_and(|change| change.stepover.is_some()) {
        ctx.errors.push(format!(
            "A stepover is typed for \"{}\" in this step, and finishing works its own out from the ridge: take it out, and set the ridge.",
            tool.name
        ));
    }
    let own = ctx.step.from_model.as_ref().and_then(|tie| tie.to_model.as_ref());
    if own.is_some_and(|own| *own != crate::project::ToModel::default()) {
        ctx.errors.push(OF_ITS_OWN.into());
    }
    if cuts.is_empty() {
        if ctx.errors.is_empty() {
            ctx.errors.push(NO_PART.into());
        }
        return None;
    }
    let (able, left_out): (Vec<_>, Vec<_>) = cuts.iter().partition(|cut| cut.nothing_to_cut.is_none());
    let nothing = left_out.iter().filter_map(|cut| cut.nothing_to_cut.clone());
    if able.is_empty() {
        ctx.errors.extend(nothing);
    } else {
        ctx.warnings.extend(nothing.map(|why| format!("{why} It is left out.")));
    }
    if !ctx.errors.is_empty() {
        return None;
    }
    // The path and its file go here, in place of this refusal.
    ctx.errors.push(NOT_MADE_YET.into());
    None
}
