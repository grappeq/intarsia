//! What is left between two sides: the cells that count, the places they
//! make, and the step of each face that last cut each cell.
//!
//! What counts of a cell is a stretch of its column ([`super::stands`]) cut at
//! both ends: from a face, or by a view at right angles, a cut from an edge.
//! A round hole from an edge leaves such a stretch over its whole width, thin
//! over its axis and as much thicker beside it as the hole's wall falls away:
//! what is said of it is the least. Where a face's cut has broken into the
//! hole, what stands beside the break counts as anywhere, and the place says
//! that it stands beside an opening ([`super::broken`]).

use std::collections::HashMap;

use super::stands::{EndAt, Stands, Stretch};
use crate::against::{ModelMap, Window};
use crate::gcode::Segment;
use crate::sheet::{cells_from, middle};
use crate::sim::ToolProfile;
use crate::timeline::{StepRun, StockFile, Workpiece};
use crate::tools::Tool;
use crate::turn::{Face, Lie};
use crate::views::Flip;

/// A face has cut a cell where the stock stands more than this below it,
/// mm; a step lowered a cell where it went more than this below what stood.
const HAIR: f32 = 1e-4;

/// Material left between two sides that hangs together, side to side or
/// corner to corner, on the stock after a turn.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Place {
    /// Its cells, by their places in the stock's map as the side up sees
    /// it, in the order of the map.
    pub cells: Vec<usize>,
    /// Of each of them, what is left between the sides there ([`left_at`]).
    pub left: Vec<Stretch>,
    /// The parts it is of, by their places in the list of parts given: it
    /// lies in a way through of each, touches it, or reaches it through one
    /// cell that stands.
    pub parts: Vec<usize>,
    /// The face's cut has broken into the edge's cut beside it
    /// ([`super::broken`]).
    pub broken_into_beside: bool,
}

/// What is left between two sides in the column of cell `c`, on a material
/// `t` thick as it lies: the thinnest of its stretches cut at both ends, an
/// end being a cut where a view at right angles took what lies past it, or
/// where the column's own top stands below the fresh stock's, or its underside
/// above the fresh one's ([`Stands::fresh`]). Of a round bar those two alone
/// say it: a view at right angles that took only air beside the bar cut
/// nothing. None where no stretch is.
pub(super) fn left_at(stands: &Stands, c: usize, t: f32) -> Option<Stretch> {
    let (top, under) = stands.fresh(c, t);
    let taken = |end: EndAt| end != EndAt::Exact && !stands.round();
    let cut = |s: &Stretch| (taken(s.over) || s.top < top - HAIR) && (taken(s.beneath) || s.bottom > under + HAIR);
    stands.stretches(c).filter(cut).reduce(|thinnest, s| if s.thick() < thinnest.thick() { s } else { thinnest })
}

/// The places left between two sides on the stock, each of a part of
/// `parts`, seen as the side up sees them: those of no part are left out.
/// A cell counts where a stretch of its column is cut at both ends
/// ([`left_at`]): both faces have cut over one another, or an edge's cut
/// passes under or over a face's or another edge's, and material still
/// stands; and no part holds material: it is off every part or in a way
/// through of one. The stock is read cell by cell ([`Stands`]). A cell
/// of `not`, a mask over the map (empty for none), does not count: a tab's.
/// Nothing before a turn.
pub(crate) fn places(stock: &Workpiece, stands: &Stands, parts: &[&ModelMap], not: &[bool]) -> Vec<Place> {
    let Some((_, t)) = stock.underside() else {
        return Vec::new();
    };
    debug_assert!(parts.iter().all(|part| stands.fits(part)), "a part not on the grid of the side up");
    let (nx, ny) = (stands.nx, stands.ny);
    let held = |at: usize| parts.iter().any(|part| part.at(at % nx, at / nx).top.is_some());
    let counts: Vec<bool> = (0..nx * ny).map(|at| left_at(stands, at, t).is_some() && !held(at) && !not.get(at).copied().unwrap_or(false)).collect();
    let mut seen = vec![false; counts.len()];
    let mut out = Vec::new();
    let mut stack = Vec::new();
    for first in 0..counts.len() {
        if !counts[first] || seen[first] {
            continue;
        }
        seen[first] = true;
        stack.push(first);
        let mut cells = Vec::new();
        while let Some(k) = stack.pop() {
            cells.push(k);
            for n in around(k, nx, ny) {
                if counts[n] && !seen[n] {
                    seen[n] = true;
                    stack.push(n);
                }
            }
        }
        cells.sort_unstable();
        // A cell that stands between a place and a part: not open, not a
        // tab's, and no part's, for a part's cell is no ledge of the stock.
        let standing = |at: usize| stands.stands(at) && !not.get(at).copied().unwrap_or(false) && !held(at);
        let of: Vec<usize> = (0..parts.len()).filter(|&k| of_part(&cells, parts[k], nx, ny, &standing)).collect();
        if !of.is_empty() {
            let left: Vec<Stretch> = cells.iter().map(|&c| left_at(stands, c, t).expect("a cell that counts")).collect();
            let broken_into_beside = cells.iter().zip(&left).any(|(&c, left)| super::broken::beside(stands, c, left, t));
            out.push(Place { cells, left, parts: of, broken_into_beside });
        }
    }
    out
}

/// The eight cells round cell `k` of a grid `nx` by `ny`, those on it.
pub(super) fn around(k: usize, nx: usize, ny: usize) -> impl Iterator<Item = usize> {
    let (i, j) = ((k % nx) as isize, (k / nx) as isize);
    (-1..=1isize)
        .flat_map(move |dj| (-1..=1isize).map(move |di| (i + di, j + dj)))
        .filter(move |&(x, y)| (x, y) != (i, j) && x >= 0 && y >= 0 && (x as usize) < nx && (y as usize) < ny)
        .map(move |(x, y)| y as usize * nx + x as usize)
}

/// Whether a place of `cells`, on a grid `nx` by `ny`, is a part's: one of
/// them lies in a way through of it, or within a cell of a cell it holds;
/// or within a cell of a cell that is `standing` (no part's) and not in a
/// way through of it, and that within a cell of a cell the part holds,
/// corner to corner counted: the place reaches the part through one cell
/// that stands, a ledge a cell wide cut from one face only. The place's own
/// cells are as they are: no cell is read as another. That the reach is one
/// cell, not two, is a choice, the owner's to change.
///
/// A cell of a way through is left out as a bridge though it could not
/// decide: a cell beside it, side to side, that the part does not hold is
/// in the way through too, and one beside it only at a corner is side to
/// side with a cell the part holds, so a place there is the part's anyway.
fn of_part(cells: &[usize], part: &ModelMap, nx: usize, ny: usize, standing: &dyn Fn(usize) -> bool) -> bool {
    let Window { x0, y0, w, h } = part.window();
    let near = |k: usize| {
        let (i, j) = (k % nx, k / nx);
        i + 2 >= x0 && j + 2 >= y0 && i <= x0 + w + 1 && j <= y0 + h + 1
    };
    let holds = |n: usize| part.at(n % nx, n / nx).top.is_some();
    let bridge = |n: usize| !holds(n) && !part.at(n % nx, n / nx).through && standing(n) && around(n, nx, ny).any(holds);
    cells
        .iter()
        .filter(|&&k| near(k))
        .any(|&k| part.at(k % nx, k / nx).through || around(k, nx, ny).any(|n| holds(n) || bridge(n)))
}

/// What [`last_lowered`] reads of the list.
pub(crate) struct List<'a> {
    /// How the material lies at each step, and the steps as they went, with
    /// the files they are cut by.
    pub lies: &'a [Lie],
    pub steps: &'a [StepRun],
    pub files: &'a [StockFile],
    /// The material's size as it first lay.
    pub size: [f64; 3],
}

/// Of each of `cells`, by their places in the stock's map as the material
/// lies as `end`, the last step of the list cut with `face` up that lowered
/// it, by its index in the list: from each step's own moves, cut over the
/// cell as the simulation cuts them, tool by tool. None where no step did.
pub(crate) fn last_lowered(list: &List, cells: &[usize], end: Lie, face: Face, grid: (f64, usize, usize)) -> Vec<Option<usize>> {
    lowered(list, cells, end, face, grid, |_| false).1
}

/// The same, and beside it, of each cell, the last step that lowered it of those
/// that are not `apart`, by their indices: the same one where that is none.
pub(super) fn last_lowered_but(list: &List, cells: &[usize], end: Lie, face: Face, grid: (f64, usize, usize), apart: impl Fn(usize) -> bool) -> [Vec<Option<usize>>; 2] {
    let (_, last, but) = lowered(list, cells, end, face, grid, apart);
    [last, but]
}

/// Of each of `cells`, as [`last_lowered`] has them, how low the steps cut
/// with `face` up took it by their own moves, from that face: 0 where none
/// did.
pub(super) fn lowest(list: &List, cells: &[usize], end: Lie, face: Face, grid: (f64, usize, usize)) -> Vec<f32> {
    lowered(list, cells, end, face, grid, |_| false).0
}

/// What [`lowest`], [`last_lowered`] and [`last_lowered_but`] give.
fn lowered(list: &List, cells: &[usize], end: Lie, face: Face, grid: (f64, usize, usize), apart: impl Fn(usize) -> bool) -> (Vec<f32>, Vec<Option<usize>>, Vec<Option<usize>>) {
    let (cell, nx, ny) = grid;
    let mut low = vec![0.0f32; cells.len()];
    let mut last = vec![None; cells.len()];
    let mut but = last.clone();
    for (index, went) in list.steps.iter().enumerate() {
        let lie = list.lies.get(index).copied().unwrap_or(Lie::FIRST);
        if !went.cuts() || went.suppressed || went.segments.is_empty() || lie.up() != face {
            continue;
        }
        let tools = tools_of(went, list.files);
        // Each cell as the step's own frame has it, on its grid.
        let crate::sheet::Lying { n: [sx, sy], start, .. } = crate::sheet::Block::seen(list.size, cell, end, [nx, ny]).lying(lie);
        let flip = Flip::on(lie, end, sx, sy);
        let mine: Vec<(usize, usize)> = cells.iter().map(|&k| flip.read(k % nx, k / nx)).collect();
        let (Some(x0), Some(y0)) = (mine.iter().map(|m| m.0).min(), mine.iter().map(|m| m.1).min()) else {
            continue;
        };
        let (x1, y1) = (mine.iter().map(|m| m.0).max().unwrap_or(x0), mine.iter().map(|m| m.1).max().unwrap_or(y0));
        let window = Window { x0, y0, w: x1 + 1 - x0, h: y1 + 1 - y0 };
        let depths = depths(&went.segments, &tools, window, cell, start);
        for (k, &(i, j)) in mine.iter().enumerate() {
            let depth = depths[(j - y0) * window.w + i - x0];
            if depth < low[k] - HAIR {
                (low[k], last[k]) = (depth, Some(index));
                if !apart(index) {
                    but[k] = Some(index);
                }
            }
        }
    }
    (low, last, but)
}

/// The tools of a step's moves, by the numbers its moves call them by: its
/// file's, or its own where it could not be joined into one.
pub(super) fn tools_of(went: &StepRun, files: &[StockFile]) -> HashMap<u32, Tool> {
    let file = went.file.and_then(|at| files.get(at)).and_then(|file| file.built.as_ref());
    let built = file.or_else(|| went.part.as_deref().and_then(|part| part.as_ref().ok()));
    built.map_or_else(HashMap::new, |built| built.program.tools.iter().map(|t| (t.number, t.tool.clone())).collect())
}

/// The lowest any of `segments` takes the tool's underside over each cell
/// of `window`, cells of `cell` mm from `start`, row by row: infinite where
/// none goes. Worked out per cell as the simulation lowers a cell.
pub(super) fn depths(segments: &[Segment], tools: &HashMap<u32, Tool>, window: Window, cell: f64, start: [f64; 2]) -> Vec<f32> {
    let Window { x0, y0, w, h } = window;
    let mut out = vec![f32::INFINITY; w * h];
    let mut profiles: HashMap<u32, Option<ToolProfile>> = HashMap::new();
    for s in segments {
        let Some(tool) = profiles.entry(s.tool).or_insert_with(|| tools.get(&s.tool).map(ToolProfile::of)) else {
            continue;
        };
        let (from, to, r) = (s.from, s.to, tool.radius);
        let first = |v: f64, s: f64, n: usize| ((cells_from(s, cell, v)).floor().max(0.0) as usize).max(n);
        let end = |v: f64, s: f64, n: usize| ((cells_from(s, cell, v)).ceil().max(0.0) as usize).min(n);
        let (i0, i1) = (first(from[0].min(to[0]) - r, start[0], x0), end(from[0].max(to[0]) + r, start[0], x0 + w));
        let (j0, j1) = (first(from[1].min(to[1]) - r, start[1], y0), end(from[1].max(to[1]) + r, start[1], y0 + h));
        let (dx, dy, dz) = (to[0] - from[0], to[1] - from[1], to[2] - from[2]);
        let a = dx * dx + dy * dy;
        // What the move takes no cell below: the lower end of the tip's way,
        // for the underside is nowhere under the tip (but of a point that
        // slopes down, which no tool has). Lower by more than the sums along
        // the move round off, and only then to single precision, as a depth
        // is, so that a cell no higher than this stays as it is.
        let low = if tool.slope >= 0.0 { from[2].min(to[2]) - 1e-12 * (from[2].abs() + to[2].abs()) } else { f64::NEG_INFINITY };
        let low = low as f32;
        for j in j0..j1 {
            for i in i0..i1 {
                let (cx, cy) = (middle(start[0], cell, i), middle(start[1], cell, j));
                let (ex, ey) = (from[0] - cx, from[1] - cy);
                let at = &mut out[(j - y0) * w + i - x0];
                if *at <= low || passes_by([ex, ey], [dx, dy], r) {
                    continue;
                }
                if let Some(z) = tool.lowest_over(a, 2.0 * (ex * dx + ey * dy), ex * ex + ey * ey, from[2], dz) {
                    *at = at.min(z as f32);
                }
            }
        }
    }
    out
}

/// Whether a tool of radius `r` that goes `way` from `off`, both from a
/// cell's middle, never comes over it: `ToolProfile::lowest_over` finds
/// nothing there then. It counts what is a billionth of a mm beside the tool as
/// under it, and its distances are off by what squares of `off` and `way` round
/// to: both are left room for, and a cell within that is worked out in full.
fn passes_by([ex, ey]: [f64; 2], [dx, dy]: [f64; 2], r: f64) -> bool {
    let (a, c) = (dx * dx + dy * dy, ex * ex + ey * ey);
    let t = if a > 0.0 { (-(ex * dx + ey * dy) / a).clamp(0.0, 1.0) } else { 0.0 };
    let (x, y) = (ex + t * dx, ey + t * dy);
    let reach = r + 1e-6;
    x * x + y * y > reach * reach + 1e-12 * (a + c)
}
