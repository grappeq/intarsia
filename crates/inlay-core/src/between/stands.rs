//! What stands of the stock at the end of a list that turns the material,
//! cell by cell, every view counted: what is left between the sides, what
//! still joins a part and what is left of a tab read it.
//!
//! Every side is cut on the one sheet of cells ([`crate::sheet`]): a cell
//! seen from the other face is the very same cell. So each cell is read as
//! the views hold it, its top less its underside, open where every view has
//! it open, and nothing is taken from the cells beside it. A ledge or a lip
//! one cell wide reads as thick as it is.
//!
//! **A face has cut a cell** where the stock stands lower there than it did
//! fresh: than the face up at 0, or higher than the one underneath at the
//! material's thickness; of a round bar than its arch over that cell, from
//! above and from below ([`Stands::fresh`]).
//!
//! **Once a view at right angles has cut** a column can hold more than one
//! stretch of material: above and below a hole into an edge. Its stretches
//! are the runs of cubes those views leave of it ([`crate::views::runs`]),
//! cut down to what lies between its top and its underside as they are now;
//! a column they took no cube of is one stretch, top to underside. Each end
//! of a stretch is exact, or to a cell ([`EndAt`]).

use crate::sim::THROUGH;
use crate::timeline::Workpiece;
use crate::turn::Face;
use crate::views::runs::{Run, Runs};
use crate::views::Fresh;

/// A top or an underside within this of a run's end, mm, lies on it.
const SLIVER: f32 = 1e-4;

/// How an end of a stretch is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EndAt {
    /// The column's own top or underside: a cut from the face up or the one
    /// underneath, or that face uncut.
    Exact,
    /// To a cell: a view at right angles took the next cube, that of this
    /// face, as the material first lay. The material that view's cells hold ends
    /// here or up to a cell inside; its cells are cut where their middles
    /// are, so a hole's wall can lie half a cell past this too. So is a top
    /// or an underside that lies on such an end: where a turn lowered it to
    /// it and nothing has cut deeper since.
    Cell(Face),
}

/// A stretch of material in a column, as heights in the frame of the side up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Stretch {
    pub top: f32,
    pub bottom: f32,
    /// How its top is known, and its bottom.
    pub over: EndAt,
    pub beneath: EndAt,
}

impl Stretch {
    pub(crate) fn thick(&self) -> f32 {
        self.top - self.bottom
    }

    /// Whether an end of it is to a cell.
    #[cfg(test)]
    pub(crate) fn to_cell(&self) -> bool {
        self.over != EndAt::Exact || self.beneath != EndAt::Exact
    }

    /// How far its thickness is said to, mm, of cells of `cell`: a cell for
    /// each end of it that is to a cell; 0 where both are exact.
    pub(crate) fn said_to(&self, cell: f64) -> f64 {
        let ends = [self.over, self.beneath].into_iter().filter(|end| *end != EndAt::Exact).count();
        ends as f64 * cell
    }

    /// What of `run` lies between the top `z` and the underside `under` of
    /// its column; None where that is nothing.
    fn of(run: &Run, z: f32, under: f32) -> Option<Stretch> {
        let (top, over) = match run.over {
            Some(face) if z >= run.top - SLIVER => (z.min(run.top), EndAt::Cell(face)),
            _ => (z, EndAt::Exact),
        };
        let (bottom, beneath) = match run.beneath {
            Some(face) if under <= run.bottom + SLIVER => (under.max(run.bottom), EndAt::Cell(face)),
            _ => (under, EndAt::Exact),
        };
        Some(Stretch { top, bottom, over, beneath }).filter(|s| s.thick() > THROUGH as f32)
    }
}

/// The stock at the end, in the frame of the side up.
pub(crate) struct Stands<'a> {
    z: &'a [f32],
    under: &'a [f32],
    pub nx: usize,
    pub ny: usize,
    pub cell: f64,
    /// Where the grid's first cell begins, mm.
    start: [f64; 2],
    /// What the views at right angles leave of its columns; None where none
    /// has cut.
    runs: Option<&'a Runs>,
    /// The fresh stock where it is a round bar; None of a flat one.
    round: Option<Fresh>,
}

impl<'a> Stands<'a> {
    /// Of a stock after a turn; None before a turn.
    pub(crate) fn of(stock: &'a Workpiece) -> Option<Stands<'a>> {
        let (under, _) = stock.underside()?;
        let map = &stock.map;
        Some(Stands { z: &map.z, under, nx: map.nx, ny: map.ny, cell: map.cell, start: map.start, runs: stock.runs(), round: stock.fresh() })
    }

    /// Of a top and an underside given cell by cell, on the grid of `part`:
    /// for the tests of the rules that read the stock.
    #[cfg(test)]
    pub(crate) fn given(z: &'a [f32], under: &'a [f32], part: &crate::against::ModelMap) -> Stands<'a> {
        let grid = part.grid();
        assert_eq!((z.len(), under.len()), (grid.nx * grid.ny, grid.nx * grid.ny));
        Stands { z, under, nx: grid.nx, ny: grid.ny, cell: grid.cell, start: grid.start, runs: None, round: None }
    }

    /// The top and the underside at cell `c`: what lies between them is not
    /// all material where a view at right angles took some
    /// ([`Stands::stretches`]).
    pub(crate) fn faces(&self, c: usize) -> (f32, f32) {
        (self.z[c], self.under[c])
    }

    /// The top and the underside of the fresh stock at cell `c`, of a
    /// material `t` thick as it lies.
    pub(super) fn fresh(&self, c: usize, t: f32) -> (f32, f32) {
        self.round.as_ref().map_or((0.0, -t), |fresh| (fresh.top[c / self.nx], fresh.under[c / self.nx]))
    }

    /// How much of the column of cell `c` between the heights `low` and
    /// `high` lies beside the bar, of a material `t` thick as it lies: 0 of
    /// a flat stock.
    pub(super) fn beside_the_bar(&self, c: usize, t: f32, [low, high]: [f32; 2]) -> f32 {
        if !self.round() {
            return 0.0;
        }
        let (top, under) = self.fresh(c, t);
        (high - low) - (high.min(top) - low.max(under)).max(0.0)
    }

    /// Whether the stock is a round bar, which stands lower than its crown
    /// where no cut was made.
    pub(super) fn round(&self) -> bool {
        self.round.is_some()
    }

    /// What the views at right angles leave of the column of cell `c`; None
    /// where they took nothing of it.
    fn runs(&self, c: usize) -> Option<&'a [Run]> {
        self.runs?.at(c)
    }

    /// The stretches of material in the column of cell `c`, from the top
    /// down: none where it is open.
    pub(crate) fn stretches(&self, c: usize) -> impl Iterator<Item = Stretch> + 'a {
        let (z, under) = self.faces(c);
        let runs = self.runs(c);
        let whole = Stretch { top: z, bottom: under, over: EndAt::Exact, beneath: EndAt::Exact };
        let whole = (runs.is_none() && whole.thick() > THROUGH as f32).then_some(whole);
        whole.into_iter().chain(runs.unwrap_or_default().iter().filter_map(move |run| Stretch::of(run, z, under)))
    }

    /// How thick the material is at cell `c`: its stretches added up.
    pub(crate) fn thick(&self, c: usize) -> f32 {
        match self.runs(c) {
            None => self.z[c] - self.under[c],
            Some(_) => self.stretches(c).fold(0.0, |sum, s| sum + s.thick()),
        }
    }

    /// Whether that thickness is to a cell, an end of any of its stretches
    /// being so: then the cell's size, mm.
    #[cfg(test)]
    pub(crate) fn to_cell(&self, c: usize) -> Option<f64> {
        self.stretches(c).any(|s| s.to_cell()).then_some(self.cell)
    }

    /// How far that thickness is said to, mm: a cell for each end to a cell
    /// of any of its stretches; 0 where every end is exact.
    pub(crate) fn said_to(&self, c: usize) -> f64 {
        self.stretches(c).fold(0.0, |sum, s| sum + s.said_to(self.cell))
    }

    /// Whether a view at right angles took any cube of the column of cell `c`.
    pub(crate) fn taken(&self, c: usize) -> bool {
        self.runs(c).is_some()
    }

    /// The gaps between the runs of the column of cell `c`, before the first
    /// and after the last: from, to, and the face that took the cube at
    /// either end. Infinite, and of no face, where a gap goes on to the
    /// material's own face. None of a column the views at right angles took
    /// nothing of, nor of one they left no cube of ([`Stands::taken_whole`]).
    pub(crate) fn gaps(&self, c: usize) -> impl Iterator<Item = (f32, f32, [Option<Face>; 2])> + 'a {
        let runs = self.runs(c).unwrap_or_default();
        (0..if runs.is_empty() { 0 } else { runs.len() + 1 }).map(move |k| {
            let (above, below) = (k.checked_sub(1).map(|k| &runs[k]), runs.get(k));
            let (from, to) = (above.map_or(f32::INFINITY, |r| r.bottom), below.map_or(f32::NEG_INFINITY, |r| r.top));
            (from, to, [above.and_then(|r| r.beneath), below.and_then(|r| r.over)])
        })
    }

    /// The faces from which the views at right angles took what is gone of
    /// the column of cell `c` between the heights `low` and `high`: of each
    /// gap between its runs that reaches in there, the face at each end of
    /// it. None of a column they took nothing of there, nor of one they left
    /// no cube of ([`Stands::taken_whole`]).
    pub(crate) fn takers(&self, c: usize, [low, high]: [f32; 2]) -> impl Iterator<Item = Face> + 'a {
        self.gaps(c).filter(move |&(from, to, _)| from > low + SLIVER && to < high - SLIVER).flat_map(|(_, _, faces)| faces.into_iter().flatten())
    }

    /// Whether the views at right angles left no cube of the column of cell
    /// `c`: which of them took it is then not known.
    pub(crate) fn taken_whole(&self, c: usize) -> bool {
        self.runs(c).is_some_and(<[Run]>::is_empty)
    }

    /// Whether cell `c` is open by every view: no stretch of material.
    pub(crate) fn open(&self, c: usize) -> bool {
        self.thick(c) <= THROUGH as f32
    }

    /// Whether material stands at cell `c`.
    pub(crate) fn stands(&self, c: usize) -> bool {
        !self.open(c)
    }

    /// Whether `part`'s map is on this grid, its start counted: its cells
    /// are these.
    pub(crate) fn fits(&self, part: &crate::against::ModelMap) -> bool {
        let grid = part.grid();
        (grid.cell, grid.nx, grid.ny, grid.start) == (self.cell, self.nx, self.ny, self.start)
    }

    /// The middle of cell `c`, mm, in the frame of the side up.
    pub(crate) fn centre(&self, c: usize) -> [f64; 2] {
        [crate::sheet::middle(self.start[0], self.cell, c % self.nx), crate::sheet::middle(self.start[1], self.cell, c / self.nx)]
    }
}

/// The four cells beside cell `c` of a grid `nx` by `ny`, those on it.
pub(crate) fn beside(c: usize, nx: usize, ny: usize) -> impl Iterator<Item = usize> {
    let (i, j) = (c % nx, c / nx);
    [(i > 0).then(|| c - 1), (i + 1 < nx).then(|| c + 1), (j > 0).then(|| c - nx), (j + 1 < ny).then(|| c + nx)].into_iter().flatten()
}
