//! What bounds how deep a bit cuts at a place along a bar on the 4th axis, and
//! by how much each does: the collet and the housing over the bar's own
//! material, the housing over what holds it, how low Z goes, and the bit's own
//! cutting edges. Asked for [`super::reach`], which says how.
//!
//! Over the bar's own material the simulation is what finds a bit too short,
//! pass by pass. A flat end mill wider than what stands over it lets that into
//! its own cut: at each pass it meets nothing higher than the pass before left,
//! so that one pass and [`CLEARANCE`] are asked, however deep the cut. It is so
//! only where a cell of the simulation, and the allowance the walls keep until
//! the last pass, are still outside of it; and of a pass as deep as the step
//! makes it, or else as the deepest row of the tool for the bar's material.
//! With no such row, and with any other tool, whose tip is narrow or which may
//! go down in one, all of the cut is asked. So it is never less than a step
//! asks, and more for a wide ball or V-bit, or where a pocket has room for a ramp.

use serde::Serialize;

use super::Places;
use crate::against::Grid;
use crate::build::cutting_length;
use crate::project::Project;
use crate::sim::{holder_margin, over_a_bit, Shank, CLEARANCE};
use crate::tools::{Tool, ToolKind};
use crate::turn::{lyings, Lying};

/// How far a file's path may lie off the way it was made from, and more, mm.
const OFF_ITS_WAY: f64 = 0.05;

/// What a cut on a stretch of the bar ends at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum BoundBy {
    /// The axis itself, the deepest asked.
    Axis,
    /// The collet, over the bar.
    Collet,
    /// The spindle's housing, over the bar or over what holds it.
    Housing,
    /// How low the collet gets with Z fully down.
    ZTravel,
    /// How long the tool's cutting edges are, or how high its cone is.
    CuttingLength,
    /// Where its shank begins, which is wider than it cuts, with no length of
    /// its cutting edges typed.
    Shank,
}

/// What one of them asks of a bit that cuts down to the axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Bound {
    pub(super) by: BoundBy,
    /// How far it must stick out, mm.
    pub(super) needs: f64,
    /// And were it to ask as much more as the cut is deeper: how deep a bit
    /// that sticks out less gets is counted from it.
    pub(super) by_depth: f64,
}

impl Bound {
    /// How deep a bit `out` out gets, `deep` at the most, to the hundredth down.
    pub(super) fn deepest(&self, deep: f64, out: f64) -> f64 {
        if self.needs <= out + 1e-9 { deep } else { ((deep - (self.by_depth - out)) * 100.0 + 1e-6).floor().max(0.0) / 100.0 }
    }
}

/// How the simulation sees the collet and the housing over a bar as nothing has
/// cut it yet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct OverTheBar {
    /// Its cell, mm: the larger of the list's and of a file's by itself.
    cell: f64,
    /// How deep a pass goes at the most, mm; infinite where that is not known.
    pass: f64,
    /// The most any step of the project leaves on a wall for its last pass, mm.
    allowance: f64,
}

impl OverTheBar {
    /// Of the bar of `project` lying as `lying`, cut by `tool` with passes of
    /// `pass` where the step says so.
    pub(super) fn of(project: &Project, lying: Lying, tool: &Tool, pass: Option<f64>) -> OverTheBar {
        let size = lying.size_in(project);
        let shape = project.base.held.bar().map_or(super::BarShape::Rectangular, |bar| bar.shape);
        let in_the_list = lyings(project).into_iter().chain([lying]);
        let cell = Grid::of_lyings(crate::views::size_of(project), shape, in_the_list).cell.max(Grid::of_stock(size[0], size[1]).cell);
        let rows = tool.cutting.iter().filter(|row| row.material == project.base.material).map(|row| row.stepdown);
        let setups = project.steps.iter().filter_map(|step| step.setup).chain([project.setup]);
        OverTheBar {
            cell,
            pass: pass.or_else(|| rows.reduce(f64::max)).unwrap_or(f64::INFINITY),
            allowance: setups.map(|setup| setup.finish_allowance).fold(0.0, f64::max),
        }
    }

    /// What the collet and the housing over `tool` ask of a cut `depth` deep from
    /// `low` to `high` across, counted from the axis, or over the highest of the
    /// bar where no such is said. `top`: how high over the axis the bar is.
    pub(super) fn bounds(&self, places: &Places, tool: &Tool, depth: f64, across: Option<[f64; 2]>, top: f64) -> impl Iterator<Item = Bound> {
        let margin = holder_margin(self.cell);
        let over = over_a_bit(places.holder, tool.shank_diameter).into_iter().zip([BoundBy::Collet, BoundBy::Housing]);
        let into_its_cut = |radius: f64| tool.kind == ToolKind::FlatEnd && radius + margin + self.allowance + OFF_ITS_WAY < tool.diameter / 2.0;
        let bounds = over.filter_map(|(one, by)| {
            let (radius, up) = one?;
            let roof = across.map_or(top, |[low, high]| places.roof(low - radius - margin, high + radius + margin));
            let whole = roof - top + depth + CLEARANCE - up;
            let needs = if into_its_cut(radius) { whole.min(self.pass + CLEARANCE - up) } else { whole };
            Some(Bound { by, needs, by_depth: whole })
        });
        bounds.collect::<Vec<_>>().into_iter()
    }
}

/// How deep `tool` cuts where the collet and the housing let it go `deepest`,
/// which `by` bounds: no deeper than its cutting edges are long, nor than its
/// shank begins where only that is known.
pub(super) fn cuts(tool: &Tool, deepest: f64, by: BoundBy) -> (f64, BoundBy) {
    let edges = cutting_length(tool).map(|long| (long, BoundBy::CuttingLength));
    let own = edges.or_else(|| Shank::of(tool).map(|shank| (shank.from, BoundBy::Shank)));
    let own = own.map(|(long, by)| ((long * 100.0 + 1e-6).floor() / 100.0, by));
    own.filter(|(long, _)| *long < deepest).unwrap_or((deepest, by))
}
