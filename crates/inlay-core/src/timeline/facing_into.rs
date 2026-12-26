//! A facing that cuts into a part of a 3D model warns of it, as a step tied to
//! the model does, though it is tied to nothing: no facing is meant to cut a
//! part. What any other step on drawn shapes takes of a part is taken as meant.
//!
//! - **What a cut into a part is** depends on the step that made it ([`By`]):
//!   the cells it cut are marked by that, and the worst of each kind is kept
//!   apart ([`worst`]).
//! - **A facing takes nothing below its own floor**. Where the stock stands lower
//!   after it, it opened what was hollow already: the gap beside a plug whose
//!   backer it takes off, or a cut from the other side. That is no cut of the
//!   facing's, but for what it took down to its floor ([`as_faced`]).
//! - **A facing also names a depth that stays clear of the part**
//!   ([`stays_clear`]): its own depth to be typed in place of the one it has.
//!   It is worked out from the highest of the part's triangles anywhere the
//!   facing's tool goes ([`ModelMap::highest_in`]), and not from how deep the
//!   cut is said to be, which on a slope, a dome or a narrow rib is less than
//!   the part stands. Where none can be typed, or none is sure, none is named.

use super::{num, Snapshot, StepRun, Worst};
use crate::against::{self, ModelMap};
use crate::project::{Project, Step, Task};
use crate::sim::{HeightMap, ToolProfile};

/// Which kind of step cut into a part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum By {
    /// One tied to the model.
    Tied,
    /// A facing.
    Faced,
    /// Any other on drawn shapes: its cut is taken as meant. What a step cuts as it
    /// turns the bar is not told by this but has its own way ([`super::turning`]).
    Drawn,
}

impl By {
    pub(crate) fn of(step: &Step) -> By {
        match step.task {
            _ if step.from_model.is_some() => By::Tied,
            Task::Facing { .. } => By::Faced,
            _ => By::Drawn,
        }
    }

    /// The byte beside the stock for its cuts.
    pub(super) fn mark(self) -> u8 {
        match self {
            By::Tied | By::Faced => against::CUT_BY_TIED,
            By::Drawn => against::CUT_BY_DRAWN,
        }
    }
}

/// The worst any step of the kind `by` took of the part `model`, of the steps
/// `went`, each with its place in the list: of two as deep, the first.
pub(crate) fn worst<'a>(project: &Project, went: impl Iterator<Item = (usize, &'a StepRun)>, model: u32, by: By) -> Option<Worst> {
    went.filter(|(index, went)| went.cuts() && By::of(&project.steps[*index]) == by)
        .filter_map(|(_, went)| {
            let found = went.against.iter().find(|a| a.model == model)?.cut_into?;
            Some(Worst { found, step_id: went.step_id.clone() })
        })
        .reduce(|most, one| if one.found.most > most.found.most { one } else { most })
}

/// How low a facing's tool goes, in the stock's Z. None where it cuts nothing.
pub(super) fn floor(went: &StepRun) -> Option<f32> {
    let ends = went.segments.iter().filter(|s| !s.rapid).map(|s| s.from[2].min(s.to[2]));
    ends.reduce(f64::min).map(|lowest| lowest as f32)
}

/// Whether the stock, at `z` after a facing down to `floor`, was hollow there
/// already: lower than the tool went, by more than a file's thousandth.
pub(super) fn opened(z: f32, floor: f32) -> bool {
    z < floor - 1e-3
}

/// Whether a facing down to `floor` opened the hollow at cell `at` of the stock,
/// `nx` cells to a row: it stands lower there than the tool went, and higher
/// `before`, by the smallest difference said. Where a saw had the hollow open
/// already it is as it was, not the facing's doing.
pub(super) fn opened_by_it(before: &[f32], map: &ModelMap, stock: &HeightMap, at: usize, floor: f32, smallest: f64) -> bool {
    let (window, z) = (map.window(), stock.z[at]);
    let (ix, iy) = (at % stock.nx, at / stock.nx);
    let stood = before[(iy - window.y0) * window.w + ix - window.x0];
    opened(z, floor) && stood - z >= smallest as f32 - 1e-3
}

/// The stock over a part before a facing whose tool goes down to `floor`, as
/// `against::check_part` takes it, `stock` the stock after it: where that
/// stands below the floor, lowered by as much, so that what the facing is
/// found to have taken ends at its floor. `asked` is as `check_part` has it.
pub(super) fn as_faced(before: &[f32], stock: &HeightMap, map: &ModelMap, asked: &[f32], floor: f32) -> Vec<f32> {
    let (bottom, mut own) = (map.bottom(), before.to_vec());
    let floor = floor.max(bottom);
    for ((ix, iy, cell), before) in map.cells().zip(&mut own) {
        let at = iy * stock.nx + ix;
        let z = stock.z[at].max(bottom);
        if !opened(z, floor) {
            continue;
        }
        if let Some(lowest) = against::as_asked(cell, asked.get(at).copied().unwrap_or(f32::NAN)).lowest {
            *before = before.min(lowest) - (floor - z);
        }
    }
    own
}

/// A part's curved faces are read as flat triangles that lie off them by up to
/// this, mm (`DEFLECTION` in the page): the part itself may stand so much
/// higher than they do.
const OFF_THE_TRUE: f64 = 0.01;

/// Within this, mm, a height is the one it is held against: the rounding of
/// single precision.
const HAIR: f64 = 1e-4;

/// What a facing that cut into a part says after how deep: the depth to type
/// that stays clear of it. `map` is the part as the side up sees it, `before`
/// the stock before the step, its cells `cell` mm. Nothing where there is no
/// such depth ([`clear_depth`]).
pub(super) fn stays_clear(step: &Step, went: &StepRun, map: &ModelMap, before: &Snapshot, cell: f64) -> String {
    clear_depth(step, went, map, before, cell).map_or(String::new(), |depth| format!(" A depth of {} mm stays clear of it.", num(depth)))
}

/// The depth below the surface, to the shallower hundredth, that this facing
/// can be given to take nothing of the part. None where that is above the
/// surface, no deeper than where the facing starts, no less deep than it goes
/// now, or where nothing stood above it that the facing could take.
fn clear_depth(step: &Step, went: &StepRun, map: &ModelMap, before: &Snapshot, cell: f64) -> Option<f64> {
    let Task::Facing { above, above_auto, depth, start_depth, .. } = &step.task else {
        return None;
    };
    let area = faced(went, map.grid().cell)?;
    let highest = map.highest_in(area)?;
    // A curved face stands a little over its triangles; a level one does not,
    // nor what runs up to it.
    let level = map.cells().filter(|(ix, iy, cell)| !cell.sloped && within(area, map.grid().centre(*ix, *iy))).filter_map(|(_, _, cell)| cell.top);
    let level = level.reduce(f32::max).map_or(f64::NEG_INFINITY, f64::from);
    let highest = if highest > level + HAIR { highest + OFF_THE_TRUE } else { highest };
    let clear = ((HAIR - highest) * 100.0).floor() / 100.0 + 0.0;
    let starts = match (*start_depth, *above_auto) {
        (start, _) if start > 0.0 => start,
        (_, true) => -went.starts_above.unwrap_or(0.0),
        (_, false) => -above,
    };
    (clear >= 0.0 && clear > starts && clear < *depth && stands_over(before, cell, area, -clear)).then_some(clear)
}

/// The rectangle the tool of a facing cuts in, `[x0, y0, x1, y1]` on the stock
/// as it lies, a cell over: the same at any depth.
fn faced(went: &StepRun, cell: f64) -> Option<[f64; 4]> {
    let built = went.part.as_deref()?.as_ref().ok()?;
    let radius = built.program.tools.iter().map(|tool| ToolProfile::of(&tool.tool).radius).fold(0.0, f64::max) + cell;
    let ends = went.segments.iter().filter(|s| !s.rapid).flat_map(|s| [s.from, s.to]);
    ends.map(|[x, y, _]| [x - radius, y - radius, x + radius, y + radius])
        .reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])
}

fn within([x0, y0, x1, y1]: [f64; 4], [x, y]: [f64; 2]) -> bool {
    x >= x0 && x <= x1 && y >= y0 && y <= y1
}

/// Whether the stock stands higher than `z` anywhere in `area`: by the lowest
/// of each block of cells of its snapshot, so that where it says so it does.
fn stands_over(stock: &Snapshot, cell: f64, area: [f64; 4], z: f64) -> bool {
    let middle = |k: usize| [0, 1].map(|axis| crate::sheet::middle(stock.start[axis], cell, [k % stock.nx, k / stock.nx][axis]));
    stock.heights.iter().enumerate().any(|(k, &height)| f64::from(height) > z + HAIR && within(area, middle(k)))
}

#[cfg(test)]
pub(crate) mod tests;
