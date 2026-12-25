//! What refuses a cut for how deep it goes, against the stock and against how
//! long the cutting edges of its tool are: the lines the builders give, and the
//! same asked of one cut before there is a step ([`of_a_cut`], [`of_a_hole`]).
//!
//! What a build does with a cut deeper than the edges are long: it refuses it.
//! A pocket and a contour count from where the material beside the cut really
//! stands, where the list of steps knows that; a drilling from its surface; and
//! a V-bit's groove by how high its cone is, or its edges where those are
//! shorter. Where no length is typed a pocket, a contour with an end mill and a
//! drilling are cut with a warning, and nothing holds them.

use super::context::edge_bit;
use super::output::num;
use super::contour::groove_kind;
use super::reach::{lacks, reaches_only, BESIDE_A_BAND};
use crate::sim::Shank;
use crate::tools::{Tool, ToolKind};

/// To the hundredth, as a drilling's depths are said.
fn cents(v: f64) -> String {
    num((v * 100.0).round() / 100.0)
}

/// What refuses a cut `depth` deep of a stock `thickness` thick that is not to
/// go through it: `groove` the tool of one that cannot, and `may` whether the
/// step has a choice of cutting right through.
pub(super) fn past_the_stock(depth: f64, thickness: f64, groove: Option<&Tool>, may: bool) -> String {
    let more = match groove.and_then(|tool| Some((tool, groove_kind(tool.kind)?.1))) {
        Some((tool, kind)) => format!(" \"{}\" is {kind}, which does not cut through the stock: make the cut shallower.", tool.name),
        None if may => " To cut right through, choose \"through the stock\".".into(),
        None => String::new(),
    };
    format!("The cut is {} mm deep but the stock is only {} mm thick.{more}", num(depth), num(thickness))
}

/// How high over the tip of a V-bit or a corner-rounding bit its edges cut.
fn shaped_edges(tool: &Tool) -> f64 {
    edge_bit(tool).map_or(f64::INFINITY, |bit| bit.cut_height())
}

/// What refuses a groove `deep` below where it starts by a V-bit whose edges do
/// not reach so high over its tip.
pub(super) fn past_the_cone(tool: &Tool, deep: f64) -> Option<String> {
    let reach = shaped_edges(tool);
    (deep > reach + 1e-9).then(|| {
        format!(
            "The cut goes {} mm deep, but the cutting edges of \"{}\" only reach {} mm up from its tip.",
            num(deep),
            tool.name,
            num((reach * 100.0).floor() / 100.0)
        )
    })
}

/// What refuses drawn holes `bottom` deep whose last `reach` the edges of `tool`
/// have to cut.
pub(super) fn holes_past_the_edges(tool: &Tool, bottom: f64, reach: f64) -> Option<String> {
    let flutes = tool.flute_length.filter(|flutes| reach > *flutes)?;
    let below = if reach < bottom { format!(", {} mm of it below where the drill starts to feed", cents(reach)) } else { String::new() };
    Some(format!("The holes go {} mm deep{below}, but the cutting edges of \"{}\" are only {} mm long.", cents(bottom), tool.name, num(flutes)))
}

/// And those a drill's shank, wider than it drills from `neck` up, would go into.
pub(super) fn holes_past_the_neck(tool: &Tool, bottom: f64, neck: f64) -> String {
    format!(
        "The holes go {} mm deep, but \"{}\" is as wide as its shank, {} mm, from {} mm up.",
        cents(bottom),
        tool.name,
        num(tool.shank_diameter),
        num(neck)
    )
}

/// How deep the cutting edges of `tool` let it cut material that stands from
/// its surface, mm: their length, or as high as the cone of a V-bit or the
/// rounding of a corner-rounding bit is, where that is less. None where no
/// length is typed that says it: then nothing is known of it, and no cut is
/// refused for it.
pub(crate) fn cutting_length(tool: &Tool) -> Option<f64> {
    match tool.kind {
        ToolKind::VBit | ToolKind::CornerRound => edge_bit(tool).map(|bit| bit.cut_height()),
        _ => tool.flute_length,
    }
}

/// What refuses a cut `depth` deep by `tool`, by itself, before there is a file
/// to look at: an end mill's as a pocket, which may go through the stock, a ball
/// end mill's and a V-bit's as a contour to a depth, and a drill's as a drawn
/// drilling, all from the surface down on a stock `thickness` thick no step has
/// cut. `through`: it goes right through the stock on purpose, which a drill may
/// and a ball end mill and a V-bit do not. `stands`: how deep below the surface
/// the highest material is within so far of the tool's middle, mm. Nothing is
/// said of a chamfer or a thread.
pub(crate) fn of_a_cut(tool: &Tool, depth: f64, thickness: f64, through: bool, stands: impl Fn(f64) -> f64) -> Vec<String> {
    let past = (depth >= thickness && groove_kind(tool.kind).is_some()).then(|| past_the_stock(depth, thickness, Some(tool), true));
    match tool.kind {
        ToolKind::FlatEnd => past_the_edges(tool, depth, stands).into_iter().collect(),
        // Nothing more is asked of a contour the stock refuses.
        ToolKind::BallEnd => past.or_else(|| past_the_edges(tool, depth, stands)).into_iter().collect(),
        ToolKind::VBit => past.or_else(|| past_the_cone(tool, depth)).into_iter().collect(),
        ToolKind::Drill => of_a_hole(tool, depth, thickness, through),
        ToolKind::CornerRound | ToolKind::ThreadMill => Vec::new(),
    }
}

/// What refuses a drawn hole whose tip goes `depth` deep, by itself, made by a
/// drill or by an end mill standing in for one, from the surface down: as
/// [`of_a_cut`] has it of a drill. How far an end mill's shank comes down is
/// the simulation's to find.
pub(crate) fn of_a_hole(tool: &Tool, depth: f64, thickness: f64, through: bool) -> Vec<String> {
    let past = (depth >= thickness && !through).then(|| past_the_stock(depth, thickness, Some(tool), true));
    let mut why: Vec<String> = past.into_iter().chain(holes_past_the_edges(tool, depth, depth)).collect();
    let neck = Shank::of(tool).map(|shank| shank.from).filter(|neck| tool.kind == ToolKind::Drill && depth > *neck);
    if let (true, Some(neck)) = (why.is_empty(), neck) {
        why.push(holes_past_the_neck(tool, depth, neck));
    }
    why
}

/// What refuses a cut for the edges and the shank of a straight tool, against
/// the material beside it.
fn past_the_edges(tool: &Tool, depth: f64, stands: impl Fn(f64) -> f64) -> Option<String> {
    let flutes = tool.flute_length?;
    let mut lengths = vec![(flutes, tool.diameter / 2.0 + BESIDE_A_BAND)];
    lengths.extend(Shank::of(tool).map(|shank| (shank.from, shank.diameter / 2.0)));
    let short = |&(length, within): &(f64, f64)| {
        let from = stands(within).max(0.0);
        (depth - from - length, from, length)
    };
    let lacking = lengths.iter().map(short).filter(|(short, from, _)| lacks(*short, *from));
    let worst = lacking.reduce(|most, one| if one.0 > most.0 { one } else { most });
    worst.map(|(_, from, length)| reaches_only(tool, depth, from + length, from))
}
