//! A placed part as the check against the model sees it: the height of its
//! top at the centre of each cell of the stock's own grid.
//!
//! A machine that cuts from above leaves the stock one height per cell, as
//! the simulation holds it (`sim/mod.rs`, `HeightMap`). The part is held in
//! the same form, on the same cells, so that the two can be compared cell for
//! cell after each step of the list. Where a wall falls between two cells the
//! stock is compared with the part moved a cell to every side: each cell also
//! holds the highest and the lowest of itself and its eight neighbours.
//!
//! The map is made triangle by triangle, over the cells whose centres each
//! covers, and is kept only over the box round the part.
//!
//! Its heights are in the stock's Z, as the simulation's are: 0 at the
//! stock's top and negative below it, in single precision. A placed part's
//! triangles are millimetres above the stock's bottom, so the stock's
//! thickness is taken off them once, here, and a height of the map and a
//! height of the stock are then the same kind of number: what is left at a
//! cell is the one less the other. The thickness is in the map's key, so
//! that a map made for another thickness is never found for this one.

use crate::model::{upright, Triangle, LEVEL};
use crate::geom::{length, Region};
use crate::project::{Feature, FeatureKind, HoleEnd, PlacedModel, Project};
use serde::Serialize;

use crate::sim::{cells_along, HeightMap};

mod crests;
mod lyings;

/// The most cells the stock is simulated on, about, and the finest cell, mm:
/// what the list of steps is taken through on, and what a file is simulated
/// on by itself. The one place they are used is [`Grid::of_stock`].
pub const MOST_CELLS: f64 = 2_000_000.0;
pub const FINEST_CELL: f64 = 0.05;

/// The grid the stock is simulated on: square cells of `cell` mm, `nx` along
/// x and `ny` along y. Cell (ix, iy) has its centre at (`start[0]` + (ix +
/// 0.5) * cell, `start[1]` + (iy + 0.5) * cell) from the stock's lower left
/// corner. The start is 0 as the material first lies, and where a side's lie
/// reverses an axis it is where the one sheet puts it ([`crate::sheet`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grid {
    pub cell: f64,
    pub nx: usize,
    pub ny: usize,
    pub start: [f64; 2],
}

impl Grid {
    /// The grid of a stock `width` by `height` mm, as the list of steps is
    /// simulated on it, and a file by itself on its board: the cell
    /// `HeightMap::cell_for` gives for about [`MOST_CELLS`], and as many cells
    /// along each side as `HeightMap::new` makes, a cell belonging to the
    /// stock when its centre does.
    pub fn of_stock(width: f64, height: f64) -> Grid {
        let cell = HeightMap::cell_for(width, height, MOST_CELLS, FINEST_CELL);
        Grid {
            cell,
            nx: cells_along(width, cell),
            ny: cells_along(height, cell),
            start: [0.0; 2],
        }
    }

    /// A fresh block on this grid, to be simulated on.
    pub fn block(&self) -> HeightMap {
        HeightMap { start: self.start, ..HeightMap::on(self.cell, self.nx, self.ny) }
    }

    /// This grid of the material as it first lay, as the material lies as
    /// `lie`, of a material `size` large as it first lay: its cells along X
    /// and Y, and its start, where the one sheet puts them
    /// ([`crate::sheet::Block`]). Spun a quarter round, `ny` by `nx`.
    pub fn as_lying(&self, lie: crate::turn::Lie, size: [f64; 3]) -> Grid {
        let lying = crate::sheet::Block::seen(size, self.cell, crate::turn::Lie::FIRST, [self.nx, self.ny]).lying(lie);
        Grid { cell: self.cell, nx: lying.n[0], ny: lying.n[1], start: lying.start }
    }

    /// The grid of a stock `size` large as it first lay, for a list whose
    /// lies are `lies`: the cell [`Grid::of_stock`] gives for the largest
    /// face the first lie or any of `lies` brings up, so that no view holds
    /// more cells than about [`MOST_CELLS`], and as many cells along the
    /// width and the depth as they round to. With the face first up or
    /// underneath up alone, the cell of [`Grid::of_stock`], to the bit.
    pub fn of_lies(size: [f64; 3], lies: impl IntoIterator<Item = crate::turn::Lie>) -> Grid {
        let cell_of = |[a, b, _]: [f64; 3]| HeightMap::cell_for(a, b, MOST_CELLS, FINEST_CELL);
        let cell = lies.into_iter().map(|lie| cell_of(lie.size(size))).fold(cell_of(size), f64::max);
        Grid { cell, nx: cells_along(size[0], cell), ny: cells_along(size[1], cell), start: [0.0; 2] }
    }

    /// The grid of a project's stock: that of its drawing's page as placed,
    /// on the cell of the largest face any lie of the list brings up, edges
    /// among them ([`Grid::of_lies`]), and of the widest a bar is seen at any
    /// slant ([`Grid::of_lyings`]). None for a project without a drawing.
    pub fn of(project: &Project) -> Option<Grid> {
        project.design.as_ref()?;
        let shape = project.base.held.bar().map_or(crate::axis::BarShape::Rectangular, |bar| bar.shape);
        Some(Grid::of_lyings(crate::views::size_of(project), shape, crate::turn::lyings(project)))
    }

    pub fn centre(&self, ix: usize, iy: usize) -> [f64; 2] {
        [crate::sheet::middle(self.start[0], self.cell, ix), crate::sheet::middle(self.start[1], self.cell, iy)]
    }

    /// Whether a simulated stock is on this grid, so that its cells are the
    /// map's.
    pub fn fits(&self, stock: &HeightMap) -> bool {
        stock.cell == self.cell && stock.nx == self.nx && stock.ny == self.ny && stock.start == self.start
    }
}

/// The key a part's map is kept by. It changes with the model's file, the
/// body, everything of how the part sits (side up, tilt, turn, where, lift), the
/// grid and the stock's thickness, and with nothing else: not the part's id,
/// name or `size`, which [`PlacedModel::place`] does not read. Each number
/// is written so that it reads back to the same bits, and -0 as 0.
pub fn map_key(placed: &PlacedModel, grid: Grid, thickness: f64) -> String {
    let n = |v: f64| v + 0.0;
    let up = crate::tilt::said(placed);
    let body = placed.body.map_or("all".to_string(), |b| b.to_string());
    format!(
        "{}|{body}|{up}|{:?}|{:?}|{:?}|{:?}|{:?}|{}|{}|{:?}",
        placed.fingerprint,
        n(placed.turn),
        n(placed.at[0]),
        n(placed.at[1]),
        n(placed.lift),
        n(grid.cell),
        grid.nx,
        grid.ny,
        n(thickness),
    ) + &begun_at(grid.start)
}

/// Where the first cell begins, in a key: nothing at the corner, where the
/// grid of every list but one with a slant begins (`crate::between::laying`).
fn begun_at(start: [f64; 2]) -> String {
    if start == [0.0; 2] { String::new() } else { format!("|from {start:?}") }
}

/// [`map_key`] of a part that is a valid one, as the project would have it,
/// or the sentence that says why it is not.
pub fn valid_key(placed: &PlacedModel, grid: Grid, thickness: f64) -> Result<String, String> {
    placed.validate()?;
    Ok(map_key(placed, grid, thickness))
}

/// The cells of the stock's grid a map is kept over: from cell (`x0`, `y0`),
/// `w` along x and `h` along y.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window {
    pub x0: usize,
    pub y0: usize,
    pub w: usize,
    pub h: usize,
}

/// What a map holds at one cell of the stock's grid. Heights are in the
/// stock's Z.
///
/// Outside the map's [`Window`] everything is nothing, the highest of nine
/// as well, even on a cell right beside the part: material is counted as left
/// over the part alone. Inside it, `top` is None where the cell is off the
/// part, and `lowest` is None where any of the nine cells is: off the part,
/// a way through, or past the stock's edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cell {
    /// The top of the part over the cell's centre: the highest of its
    /// triangles there. None off the part.
    pub top: Option<f32>,
    /// The highest top of this cell and its eight neighbours, those off the
    /// part passed over. None where none of the nine is on the part.
    pub highest: Option<f32>,
    /// The lowest top of this cell and its eight neighbours. None where any
    /// of the nine is off the part, is a way through or lies past the
    /// stock's edge: along the part's edges, beside its ways through, and
    /// along the stock's edge where the part goes on past it.
    pub lowest: Option<f32>,
    /// The top here is sloped: the triangle it lies on is not level. A
    /// triangle is level when its corners lie within [`LEVEL`] of one
    /// another in height, the rule `model.rs` tells a floor's faces by. So
    /// it is told per triangle: a face tilted by microns over a length is
    /// sloped where its triangles are long enough to rise by more than
    /// that, and level where they are cut finer. Where several triangles lie
    /// over the centre the highest says; where a level one and a sloped one
    /// are as high, level.
    pub sloped: bool,
    /// The cell lies inside the part's outer edge and holds nothing of it:
    /// a way through. See [`ModelMap::new`] for how they are found.
    pub through: bool,
}

impl Cell {
    /// A cell off the part.
    pub const OFF: Cell = Cell {
        top: None,
        highest: None,
        lowest: None,
        sloped: false,
        through: false,
    };
}

const SLOPED: u8 = 1;
const THROUGH: u8 = 2;
/// Of an empty cell reached from the window's edge while ways through are
/// looked for; cleared once they are found.
const OUTSIDE: u8 = 4;
/// The underside here is sloped, as [`SLOPED`] says of the top.
const UNDER_SLOPED: u8 = 8;

/// One placed part on the stock's grid. See the module's notes.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelMap {
    key: String,
    grid: Grid,
    window: Window,
    /// Per cell of the window, row by row from its lowest: the top, the
    /// highest and the lowest of nine, NaN for nothing; and the flags
    /// [`SLOPED`], [`THROUGH`] and [`UNDER_SLOPED`].
    top: Vec<f32>,
    highest: Vec<f32>,
    lowest: Vec<f32>,
    flags: Vec<u8>,
    /// Per cell, the part's underside: the lowest of its triangles over the
    /// cell's centre, NaN off the part. Empty where it is `bottom` on every
    /// cell of the part and level, as for a part that is flat underneath.
    under: Vec<f32>,
    /// The part's bottom in the stock's Z: its lowest point; and its peak,
    /// its highest.
    bottom: f32,
    peak: f32,
    /// How high and how low it really goes between the cells' centres: not
    /// among [`ModelMap::bytes`], a fiftieth of them or two.
    crests: crests::Crests,
}

impl ModelMap {
    /// The map of a part: `triangles` are those of the model's file, or of
    /// the body placed, as [`PlacedModel::place`] takes them; `grid` is the
    /// stock's and `thickness` its thickness, mm.
    ///
    /// A part that is not a valid one, as the project would refuse it, has
    /// no map, and the sentence says why; so has a part with triangles of
    /// which a corner is not a number, which `place` gives nothing for, as
    /// for every other use of the part in the app. A part that is merely off
    /// the stock, or has nothing that can be seen from above, has a true map
    /// of no cells.
    ///
    /// Triangles that stand upright by the limit `model.rs` has are left
    /// out: seen from above they cover nothing. So is a triangle so large
    /// that its plane gives a height that is not a number. A cell holds the
    /// part when its centre lies in a triangle or on its edge. What of the
    /// part lies past the stock's edge is cut off at the grid, and a part
    /// that covers no cell's centre has a map of no cells.
    ///
    /// The ways through are the cells of the window that hold nothing and
    /// cannot be reached from the window's edge across cells that hold
    /// nothing, going from a cell to the four beside it and not across a
    /// corner. A slot open to the side reaches the edge, and so does a
    /// window the stock's edge cuts through: neither is a way through. What
    /// follows from going side to side only: a slot open to the side that
    /// runs at a slant and is about a cell wide leaves cells that touch only
    /// at their corners, and is taken for a way through; and a hole whose
    /// wall is thinner than a cell, which may cover no centre, is not one.
    pub fn new(triangles: &[Triangle], placed: &PlacedModel, grid: Grid, thickness: f64) -> Result<ModelMap, String> {
        placed.validate()?;
        let part = placed.place(triangles);
        if part.is_empty() && !triangles.is_empty() {
            return Err(format!(
                "part \"{}\": a corner of its triangles is not a number, so it has no map",
                placed.name
            ));
        }
        Ok(ModelMap::of_placed(&part, grid, thickness, map_key(placed, grid, thickness)))
    }

    /// The map of triangles as they lie in the stock, mm above its bottom.
    /// `place` gives only finite corners, but a part so large that moving
    /// it overflows can still give one that is not: such a triangle is left
    /// out. Any triangles: those of a part turned by any rotation as well
    /// (`crate::between::edge_maps`), on the grid of the material as it then
    /// lies, `thickness` the material's as it lies.
    pub(crate) fn of_placed(part: &[Triangle], grid: Grid, thickness: f64, key: String) -> ModelMap {
        let kept: Vec<&Triangle> = part
            .iter()
            .filter(|t| t.iter().flatten().all(|v| v.is_finite()) && !upright(t))
            .collect();
        let (mut low, mut high) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for p in kept.iter().copied().flatten() {
            low = [low[0].min(p[0]), low[1].min(p[1])];
            high = [high[0].max(p[0]), high[1].max(p[1])];
        }
        let cell = grid.cell;
        let window = if kept.is_empty() {
            Window { x0: 0, y0: 0, w: 0, h: 0 }
        } else {
            let [sx, sy] = grid.start;
            let (x0, x1) = (from(low[0], sx, cell, grid.nx), past(high[0], sx, cell, grid.nx));
            let (y0, y1) = (from(low[1], sy, cell, grid.ny), past(high[1], sy, cell, grid.ny));
            let (w, h) = (x1.saturating_sub(x0), y1.saturating_sub(y0));
            if w == 0 || h == 0 {
                Window { x0: 0, y0: 0, w: 0, h: 0 }
            } else {
                Window { x0, y0, w, h }
            }
        };
        let (w, h) = (window.w, window.h);
        let mut top = vec![f32::NAN; w * h];
        let mut under = vec![f32::NAN; w * h];
        let mut flags = vec![0u8; w * h];
        if w > 0 {
            for triangle in kept {
                lay(triangle, grid, window, thickness, [&mut top, &mut under], &mut flags);
            }
        }
        let (highest, lowest) = nine(&top, w, h);
        through(&top, w, h, &mut flags);
        let corners = || part.iter().flatten().filter(|p| p.iter().all(|v| v.is_finite())).map(|p| p[2]);
        let (bottom, peak) = (corners().fold(f64::INFINITY, f64::min), corners().fold(f64::NEG_INFINITY, f64::max));
        let bottom = if bottom.is_finite() { (bottom - thickness) as f32 } else { -thickness as f32 };
        // Flat underneath: nothing kept of it but the bottom.
        if (0..w * h).all(|k| top[k].is_nan() || (under[k] == bottom && flags[k] & UNDER_SLOPED == 0)) {
            under = Vec::new();
        }
        let crests = crests::Crests::of(part, grid, window, thickness, under.is_empty());
        ModelMap {
            key,
            grid,
            window,
            top,
            highest,
            lowest,
            flags,
            under,
            bottom,
            peak: if peak.is_finite() { (peak - thickness) as f32 } else { 0.0 },
            crests,
        }
    }

    /// A part as the round stock of its bar sees it
    /// ([`crate::around::lines_of`]), kept by `key` among the maps: `lines`, a
    /// number for each place of `grid`, whose rows go round the bar. Seen from
    /// above it is a map of no cells.
    pub(crate) fn of_lines([least, most]: [Vec<f32>; 2], grid: Grid, key: String) -> ModelMap {
        let none = Window { x0: 0, y0: 0, w: 0, h: 0 };
        ModelMap { key, grid, window: none, top: Vec::new(), highest: most, lowest: Vec::new(), flags: Vec::new(), under: least, bottom: 0.0, peak: 0.0, crests: Default::default() }
    }

    /// The lines of a map made by [`ModelMap::of_lines`]: the least of each nine.
    pub(crate) fn lines(&self) -> &[f32] {
        &self.under
    }

    /// And the most of each nine.
    pub(crate) fn most_lines(&self) -> &[f32] {
        &self.highest
    }

    /// The part as it is seen with the material lying otherwise, on the
    /// same cells as that lie has them, `grid`, kept by `key`: each cell of
    /// `window` is read from the cell of this map `read` gives, off the part
    /// where that lies outside it.
    /// With `over` the face that was underneath is up: the part is seen
    /// upside down in a stock `thickness` thick, a height `z` coming to
    /// `-thickness - z`, so that its underside is its top. The ways through
    /// are those of this map.
    pub(crate) fn seen(&self, key: String, grid: Grid, window: Window, read: impl Fn(usize, usize) -> (usize, usize), over: bool, thickness: f32) -> ModelMap {
        let Window { w, h, .. } = window;
        let (mut top, mut under, mut flags) = (vec![f32::NAN; w * h], vec![f32::NAN; w * h], vec![0u8; w * h]);
        for j in 0..h {
            for i in 0..w {
                let (x, y) = read(window.x0 + i, window.y0 + j);
                let Window { x0, y0, w: sw, h: sh } = self.window;
                if x < x0 || y < y0 || x >= x0 + sw || y >= y0 + sh {
                    continue;
                }
                let (k, at) = ((y - y0) * sw + x - x0, j * w + i);
                let (t, u, f) = (self.top[k], self.under_at(k), self.flags[k]);
                (top[at], under[at], flags[at]) = if over {
                    let swapped = u8::from(f & UNDER_SLOPED != 0) * SLOPED | u8::from(f & SLOPED != 0) * UNDER_SLOPED;
                    (-thickness - u, -thickness - t, (f & THROUGH) | swapped)
                } else {
                    (t, u, f)
                };
            }
        }
        let (highest, lowest) = nine(&top, w, h);
        let (bottom, peak) = if over { (-thickness - self.peak, -thickness - self.bottom) } else { (self.bottom, self.peak) };
        let crests = self.crests.seen(self.window, window, read, over.then_some(thickness), self.bottom);
        ModelMap { key, grid, window, top, highest, lowest, flags, under, bottom, peak, crests }
    }

    /// The highest the part stands over the rectangle `[x0, y0, x1, y1]` of
    /// the stock, in its Z, never less than the part's triangles do: what lies
    /// between the centres of cells counts, and what stands a few cells beyond
    /// the rectangle may. None where the part has nothing there.
    pub(crate) fn highest_in(&self, rect: [f64; 4]) -> Option<f64> {
        self.crests.highest_in(self.grid, self.window, rect)
    }

    /// The underside at a cell of the window, by its place there: NaN off
    /// the part.
    fn under_at(&self, k: usize) -> f32 {
        match self.under.get(k) {
            Some(&under) => under,
            None if self.top[k].is_nan() => f32::NAN,
            None => self.bottom,
        }
    }

    /// The part's underside over cell (`ix`, `iy`) of the stock's grid, and
    /// whether it is sloped there: None off the part.
    pub fn underside(&self, ix: usize, iy: usize) -> Option<(f32, bool)> {
        let Window { x0, y0, w, h } = self.window;
        if ix < x0 || iy < y0 || ix >= x0 + w || iy >= y0 + h {
            return None;
        }
        let k = (iy - y0) * w + ix - x0;
        let under = self.under_at(k);
        (!under.is_nan()).then_some((under, self.flags[k] & UNDER_SLOPED != 0))
    }

    /// The part's bottom in the stock's Z, its lowest point: the stock's
    /// bottom for a part that stands on it, higher by its lift. Nothing is
    /// cut into the part below it.
    pub fn bottom(&self) -> f32 {
        self.bottom
    }

    /// The key it is kept by: see [`map_key`].
    pub fn key(&self) -> &str {
        &self.key
    }

    /// The stock's grid it was made on.
    pub fn grid(&self) -> Grid {
        self.grid
    }

    /// The cells it is kept over: those whose centres lie in the box round
    /// the part, on the stock. Every cell outside it is off the part.
    pub fn window(&self) -> Window {
        self.window
    }

    /// What the map holds at cell (`ix`, `iy`) of the stock's grid: [`Cell::OFF`]
    /// outside its window.
    pub fn at(&self, ix: usize, iy: usize) -> Cell {
        let Window { x0, y0, w, h } = self.window;
        if ix < x0 || iy < y0 || ix >= x0 + w || iy >= y0 + h {
            return Cell::OFF;
        }
        self.cell_at((iy - y0) * w + ix - x0)
    }

    /// Each cell of its window, row by row from the lowest: its column and
    /// row in the stock's grid, and what the map holds there. The cell's
    /// place in a `HeightMap` on the same grid is `iy * nx + ix`.
    pub fn cells(&self) -> impl Iterator<Item = (usize, usize, Cell)> + '_ {
        let Window { x0, y0, w, h } = self.window;
        (0..h).flat_map(move |j| (0..w).map(move |i| (x0 + i, y0 + j, self.cell_at(j * w + i))))
    }

    /// The cells of its window that lie in `region`, as [`ModelMap::cells`]
    /// gives them.
    pub fn cells_in(&self, region: Window) -> impl Iterator<Item = (usize, usize, Cell)> + '_ {
        let Window { x0, y0, w, h } = self.window;
        let (i0, i1) = (region.x0.max(x0), (region.x0 + region.w).min(x0 + w));
        let (j0, j1) = (region.y0.max(y0), (region.y0 + region.h).min(y0 + h));
        (j0..j1.max(j0)).flat_map(move |iy| (i0..i1.max(i0)).map(move |ix| (ix, iy, self.cell_at((iy - y0) * w + ix - x0))))
    }

    /// How many bytes its cells take.
    pub fn bytes(&self) -> usize {
        (self.top.len() + self.highest.len() + self.lowest.len() + self.under.len()) * std::mem::size_of::<f32>() + self.flags.len()
    }

    fn cell_at(&self, k: usize) -> Cell {
        let some = |v: f32| (!v.is_nan()).then_some(v);
        Cell {
            top: some(self.top[k]),
            highest: some(self.highest[k]),
            lowest: some(self.lowest[k]),
            sloped: self.flags[k] & SLOPED != 0,
            through: self.flags[k] & THROUGH != 0,
        }
    }
}

/// The first of `n` cells of `cell` mm from `start` whose centre lies at or
/// past `v`, or `n` for none. The centre is the very one the cells are read
/// at ([`crate::sheet::middle`]), so that a cell is taken in where its centre
/// is, to the bit.
fn from(v: f64, start: f64, cell: f64, n: usize) -> usize {
    let centre = |i: usize| crate::sheet::middle(start, cell, i);
    let guess = ((v - start) / cell - 0.5).ceil();
    let mut i = if guess <= 0.0 {
        0
    } else if guess >= n as f64 {
        n
    } else {
        guess as usize
    };
    while i > 0 && centre(i - 1) >= v {
        i -= 1;
    }
    while i < n && centre(i) < v {
        i += 1;
    }
    i
}

/// The first of `n` cells of `cell` mm from `start` whose centre lies past
/// `v`, or `n` for none: as [`from`].
fn past(v: f64, start: f64, cell: f64, n: usize) -> usize {
    let centre = |i: usize| crate::sheet::middle(start, cell, i);
    let guess = ((v - start) / cell - 0.5).floor() + 1.0;
    let mut i = if guess <= 0.0 {
        0
    } else if guess >= n as f64 {
        n
    } else {
        guess as usize
    };
    while i > 0 && centre(i - 1) > v {
        i -= 1;
    }
    while i < n && centre(i) <= v {
        i += 1;
    }
    i
}

/// Lays one triangle on the cells of `window` whose centres it covers: each
/// keeps the highest top laid on it and the lowest underside, and whether
/// each is sloped.
fn lay(t: &Triangle, grid: Grid, window: Window, thickness: f64, [top, under]: [&mut [f32]; 2], flags: &mut [u8]) {
    let Window { x0, y0, w, h } = window;
    let (cell, [sx, sy]) = (grid.cell, grid.start);
    let [a, b, c] = *t;
    let (u, v) = ([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [c[0] - a[0], c[1] - a[1], c[2] - a[2]]);
    let normal = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let (low, high) = t
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| (lo.min(p[2]), hi.max(p[2])));
    // A triangle whose plane overflows gives no height anywhere.
    if !normal.iter().all(|v| v.is_finite()) || !low.is_finite() || !high.is_finite() {
        return;
    }
    let level = high - low <= LEVEL;
    // On the triangle's plane; a level one's height is its corners' to the bit.
    let height = |x: f64, y: f64| {
        if low == high {
            low
        } else {
            (a[2] - (normal[0] * (x - a[0]) + normal[1] * (y - a[1])) / normal[2]).clamp(low, high)
        }
    };
    let (ylo, yhi) = (a[1].min(b[1]).min(c[1]), a[1].max(b[1]).max(c[1]));
    let rows = from(ylo, sy, cell, y0 + h).max(y0)..past(yhi, sy, cell, y0 + h);
    // Each edge from its lower end, the lower in x where it is level, so
    // that two triangles that share an edge cross it at the same point.
    let edges = [(a, b), (b, c), (c, a)].map(|(p, q)| {
        if (p[1], p[0]) <= (q[1], q[0]) {
            (p, q)
        } else {
            (q, p)
        }
    });
    for iy in rows {
        let y = crate::sheet::middle(sy, cell, iy);
        let mut xs = (f64::INFINITY, f64::NEG_INFINITY);
        for (p, q) in edges {
            if y < p[1] || y > q[1] {
                continue;
            }
            if p[1] == q[1] {
                xs = (xs.0.min(p[0]).min(q[0]), xs.1.max(p[0]).max(q[0]));
            } else {
                let x = p[0] + (y - p[1]) / (q[1] - p[1]) * (q[0] - p[0]);
                xs = (xs.0.min(x), xs.1.max(x));
            }
        }
        if xs.0 > xs.1 {
            continue;
        }
        // Where a triangle's edge is split by a corner of its neighbour,
        // the two work out where a row crosses that edge each in its own
        // way, and may differ in the last bit: a centre that lies exactly on
        // the edge could then fall in neither, and read as off the part in
        // the middle of a face. So each span is a hair wider than it is,
        // many times the rounding of its numbers and far less than any
        // cell. A centre that it takes in besides lies within that hair of
        // the triangle, where the part's height is the triangle's own to
        // the hair, the height being held to the triangle's span.
        let hair = 1e-9 * (1.0 + xs.0.abs().max(xs.1.abs()));
        let xs = (xs.0 - hair, xs.1 + hair);
        let columns = from(xs.0, sx, cell, x0 + w).max(x0)..past(xs.1, sx, cell, x0 + w);
        let row = (iy - y0) * w;
        for ix in columns {
            let x = crate::sheet::middle(sx, cell, ix);
            let z = (height(x, y) - thickness) as f32;
            if !z.is_finite() {
                continue;
            }
            let k = row + ix - x0;
            if top[k].is_nan() || z > top[k] {
                top[k] = z;
                flags[k] = (flags[k] & !SLOPED) | if level { 0 } else { SLOPED };
            } else if z == top[k] && level {
                flags[k] &= !SLOPED;
            }
            if under[k].is_nan() || z < under[k] {
                under[k] = z;
                flags[k] = (flags[k] & !UNDER_SLOPED) | if level { 0 } else { UNDER_SLOPED };
            } else if z == under[k] && level {
                flags[k] &= !UNDER_SLOPED;
            }
        }
    }
}

/// The highest and the lowest of each cell and its eight neighbours, `top`
/// being `w` by `h`. A neighbour outside is off the part: the highest passes
/// it over, and the lowest is NaN beside it, as beside a cell of NaN.
fn nine(top: &[f32], w: usize, h: usize) -> (Vec<f32>, Vec<f32>) {
    let least = |a: f32, b: f32| if a.is_nan() || b.is_nan() { f32::NAN } else { a.min(b) };
    // Along each row, then along each column of what that gave.
    let mut row_high = vec![f32::NAN; w * h];
    let mut row_low = vec![f32::NAN; w * h];
    for j in 0..h {
        for i in 0..w {
            let k = j * w + i;
            let (mut most, mut fewest) = (top[k], top[k]);
            for side in [i.checked_sub(1), (i + 1 < w).then_some(i + 1)] {
                match side {
                    Some(n) => {
                        most = most.max(top[j * w + n]);
                        fewest = least(fewest, top[j * w + n]);
                    }
                    None => fewest = f32::NAN,
                }
            }
            row_high[k] = most;
            row_low[k] = fewest;
        }
    }
    let mut highest = vec![f32::NAN; w * h];
    let mut lowest = vec![f32::NAN; w * h];
    for j in 0..h {
        for i in 0..w {
            let k = j * w + i;
            let (mut most, mut fewest) = (row_high[k], row_low[k]);
            for side in [j.checked_sub(1), (j + 1 < h).then_some(j + 1)] {
                match side {
                    Some(n) => {
                        most = most.max(row_high[n * w + i]);
                        fewest = least(fewest, row_low[n * w + i]);
                    }
                    None => fewest = f32::NAN,
                }
            }
            highest[k] = most;
            lowest[k] = fewest;
        }
    }
    (highest, lowest)
}

/// Marks as ways through the cells of `top` that hold nothing and cannot be
/// reached from the window's edge across cells that hold nothing, side to
/// side: see [`ModelMap::new`].
fn through(top: &[f32], w: usize, h: usize, flags: &mut [u8]) {
    if w == 0 || h == 0 {
        return;
    }
    let mut reached: Vec<usize> = Vec::new();
    let reach = |k: usize, flags: &mut [u8], reached: &mut Vec<usize>| {
        if top[k].is_nan() && flags[k] & OUTSIDE == 0 {
            flags[k] |= OUTSIDE;
            reached.push(k);
        }
    };
    for i in 0..w {
        reach(i, flags, &mut reached);
        reach((h - 1) * w + i, flags, &mut reached);
    }
    for j in 0..h {
        reach(j * w, flags, &mut reached);
        reach(j * w + w - 1, flags, &mut reached);
    }
    while let Some(k) = reached.pop() {
        let (i, j) = (k % w, k / w);
        if i > 0 {
            reach(k - 1, flags, &mut reached);
        }
        if i + 1 < w {
            reach(k + 1, flags, &mut reached);
        }
        if j > 0 {
            reach(k - w, flags, &mut reached);
        }
        if j + 1 < h {
            reach(k + w, flags, &mut reached);
        }
    }
    for (k, flag) in flags.iter_mut().enumerate() {
        if top[k].is_nan() && *flag & OUTSIDE == 0 {
            *flag |= THROUGH;
        }
        *flag &= !OUTSIDE;
    }
}

/// Why a part of the drawing's models is not checked against.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Unchecked {
    /// Its map was never made here: its model's file is not at hand.
    NotHere,
    /// Its map could not be made, for the reason given: a corner of its
    /// triangles that is not a number, or a place the project refuses.
    NoMap(String),
    /// The maps of the project's parts would take more than [`Maps::MOST_BYTES`].
    NoRoom,
    /// It does not fit in the stock: higher than the stock is thick.
    TooHigh,
}

/// A map kept, with when it was last made or looked up.
#[derive(Debug, Clone)]
struct Kept {
    map: ModelMap,
    used: std::cell::Cell<u64>,
}

/// The maps kept for the parts of the projects worked on, by their keys, and
/// what is known of the parts that have none.
///
/// The maps the project in hand needs, those [`Maps::want`] names, are held:
/// none of them is let go to make room for another. Other maps are let go,
/// the one used longest ago first, while all of them together come to more
/// than [`Maps::MOST_BYTES`]. A map that is wanted and does not fit beside the
/// other wanted ones within that is not kept, and its part has no room.
/// Making a map, and looking one up, count as use.
///
/// The maps wanted beside them ([`Maps::want_beside`]: a part's maps for the
/// edges its list cuts on) come after: one is kept only where it fits beside
/// every map wanted, and gives way, as having no room, to a part's own map
/// that would not fit beside it. So a part checked without them is checked
/// with them.
#[derive(Debug, Clone)]
pub struct Maps {
    kept: Vec<Kept>,
    /// The keys of the maps the project in hand needs.
    wanted: Vec<String>,
    /// The keys of the maps it needs beside those, after them.
    beside: Vec<String>,
    /// Maps that cannot be made, by their keys, and why: the same for as long
    /// as the key is, since the key names the model's file and the place.
    refused: Vec<(String, String)>,
    /// Wanted maps that found no room, until other maps are wanted.
    no_room: Vec<String>,
    tick: std::cell::Cell<u64>,
    most_bytes: usize,
}

impl Default for Maps {
    fn default() -> Self {
        Maps::bounded(Maps::MOST_BYTES)
    }
}

impl Maps {
    /// The most bytes the maps kept take together: 256 MB, ten maps of a
    /// part over the whole of a board of 2 million cells, about 25 MB each.
    pub const MOST_BYTES: usize = 256 * 1024 * 1024;
    /// The most refusals remembered; the oldest goes first.
    const MOST_REFUSED: usize = 256;

    /// A store of no more than `most_bytes` together.
    pub(crate) fn bounded(most_bytes: usize) -> Maps {
        Maps {
            kept: Vec::new(),
            wanted: Vec::new(),
            beside: Vec::new(),
            refused: Vec::new(),
            no_room: Vec::new(),
            tick: std::cell::Cell::new(0),
            most_bytes,
        }
    }

    fn touch(&self, kept: &Kept) {
        self.tick.set(self.tick.get() + 1);
        kept.used.set(self.tick.get());
    }

    /// The map kept by `key`. Looking it up counts as use.
    pub fn get(&self, key: &str) -> Option<&ModelMap> {
        let kept = self.kept.iter().find(|kept| kept.map.key == key)?;
        self.touch(kept);
        Some(&kept.map)
    }

    /// The map kept for a part placed so, on `grid`, in a stock `thickness`
    /// thick. Looking it up counts as use.
    pub fn find(&self, placed: &PlacedModel, grid: Grid, thickness: f64) -> Option<&ModelMap> {
        self.get(&map_key(placed, grid, thickness))
    }

    /// Names the maps the project in hand needs, by their keys: they are
    /// held from now on, and the rest may go. What found no room before is
    /// tried again.
    pub fn want(&mut self, keys: impl IntoIterator<Item = String>) {
        self.want_beside(keys, Vec::new());
    }

    /// As [`Maps::want`], with the maps of `beside` wanted after those of
    /// `keys`: see [`Maps`].
    pub fn want_beside(&mut self, keys: impl IntoIterator<Item = String>, beside: impl IntoIterator<Item = String>) {
        self.wanted = keys.into_iter().collect();
        self.beside = beside.into_iter().filter(|key| !self.wanted.contains(key)).collect();
        self.no_room.clear();
        self.trim();
    }

    fn is_wanted(&self, key: &str) -> bool {
        self.is_first(key) || self.beside.iter().any(|wanted| wanted == key)
    }

    /// Whether `key` is of the maps wanted first, not of those beside.
    fn is_first(&self, key: &str) -> bool {
        self.wanted.iter().any(|wanted| wanted == key)
    }

    /// Keeps a map, in place of one with its key, as the one used last, and
    /// lets go of maps not wanted while there are more bytes than the bound
    /// allows. A wanted map that does not fit beside the other wanted ones
    /// is not kept, and the sentence says so; one wanted first counts only
    /// the others wanted first, and the maps wanted beside give way to it.
    pub fn keep(&mut self, map: ModelMap) -> Result<(), String> {
        self.kept.retain(|kept| kept.map.key != map.key);
        let wanted = self.is_wanted(&map.key);
        let first = self.is_first(&map.key);
        let held: usize = self
            .kept
            .iter()
            .filter(|kept| if first { self.is_first(&kept.map.key) } else { self.is_wanted(&kept.map.key) })
            .map(|kept| kept.map.bytes())
            .sum();
        if held + map.bytes() > self.most_bytes {
            let key = map.key.clone();
            if wanted && !self.no_room.contains(&key) {
                self.no_room.push(key);
            }
            self.trim();
            return Err(no_room());
        }
        let kept = Kept {
            map,
            used: std::cell::Cell::new(0),
        };
        self.touch(&kept);
        self.kept.push(kept);
        self.trim();
        Ok(())
    }

    /// Lets go of the maps not wanted, the one used longest ago first, while
    /// all together take more than the bound; then of the maps wanted
    /// beside, the same way, each remembered as having no room.
    fn trim(&mut self) {
        while self.kept.iter().map(|kept| kept.map.bytes()).sum::<usize>() > self.most_bytes {
            let oldest = |of: &dyn Fn(&str) -> bool| (0..self.kept.len()).filter(|&k| of(&self.kept[k].map.key)).min_by_key(|&k| self.kept[k].used.get());
            if let Some(k) = oldest(&|key| !self.is_wanted(key)) {
                self.kept.remove(k);
            } else if let Some(k) = oldest(&|key| !self.is_first(key)) {
                let gone = self.kept.remove(k);
                if !self.no_room.contains(&gone.map.key) {
                    self.no_room.push(gone.map.key);
                }
            } else {
                break;
            }
        }
    }

    /// Remembers that the map of `key` cannot be made, and why.
    pub fn refuse(&mut self, key: String, why: String) {
        self.refused.retain(|(k, _)| *k != key);
        self.refused.push((key, why));
        if self.refused.len() > Maps::MOST_REFUSED {
            self.refused.remove(0);
        }
    }

    /// Why the part of `key` has no map, as far as it is known here: it
    /// cannot be made, or it found no room. None where nothing is known: its
    /// map was never given.
    pub fn why_none(&self, key: &str) -> Option<Unchecked> {
        if let Some((_, why)) = self.refused.iter().find(|(k, _)| k == key) {
            return Some(Unchecked::NoMap(why.clone()));
        }
        self.no_room.iter().any(|k| k == key).then_some(Unchecked::NoRoom)
    }

    /// The keys among `keys` whose maps are neither kept nor known to be
    /// impossible to have: those the page has still to give.
    pub fn lacking<'k>(&self, keys: &'k [String]) -> Vec<&'k String> {
        keys.iter()
            .filter(|key| self.get(key).is_none() && self.why_none(key).is_none())
            .collect()
    }

    pub fn len(&self) -> usize {
        self.kept.len()
    }

    pub fn is_empty(&self) -> bool {
        self.kept.is_empty()
    }
}

/// The sentence of a part whose map found no room.
fn no_room() -> String {
    format!(
        "the maps of the project's parts would take more than {} MB together",
        Maps::MOST_BYTES / (1024 * 1024)
    )
}

/// What a part that is not checked says, by why.
pub fn unchecked_sentence(name: &str, why: &Unchecked, too_high: Option<&str>) -> String {
    match why {
        Unchecked::NotHere => format!("\"{name}\" is not checked against: its STEP file is not here."),
        Unchecked::NoMap(reason) => format!("\"{name}\" is not checked against: its map could not be made ({reason})."),
        Unchecked::NoRoom => format!("\"{name}\" is not checked against: {}.", no_room()),
        Unchecked::TooHigh => match too_high {
            Some(text) => format!("\"{name}\" is not checked against. {text}"),
            None => format!("\"{name}\" is not checked against: it does not fit in the stock."),
        },
    }
}

/// A difference between the stock and a part, found over some of the part's
/// cells: material left on it, or a cut into it. Lengths in mm, rounded to a
/// ten-thousandth; areas in mm² and places in the drawing's millimetres,
/// origin at the stock's lower left, rounded to a hundredth.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    /// The most: how high material stands over the part, or how deep a cut goes
    /// into it.
    pub most: f64,
    /// The centre of a cell where it is most: of the cells where it is
    /// within a hair of the most, the one nearest the middle of them.
    pub at: [f64; 2],
    /// The area of the cells where it is the smallest difference said or
    /// more, from a hair under it (see [`difference`]).
    pub area: f64,
    /// How many cells that is.
    pub cells: usize,
}

/// What the stock holds over a part at one point of the list: the most material
/// left over its level faces and over its sloped or curved ones, apart, and
/// the most it is cut into. Each is None where nothing comes to the smallest
/// difference said.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Compared {
    pub left: Option<Found>,
    pub left_sloped: Option<Found>,
    pub cut_into: Option<Found>,
}

/// A hair under the smallest difference said is still said: the heights are
/// single precision, and a cut a setting's depth below a face is not to be
/// lost to its last bit. "The setting or more" counts from this much under
/// the setting, mm.
pub const HAIR: f32 = 1e-5;

/// Cells within this of the most, mm, are where it is most.
const MOST_HAIR: f32 = 1e-4;

/// The difference at one cell of the stock's grid where the stock stands at
/// `z`: positive for material left, the stock less the highest of the part's nine
/// cells, where the cell holds the part; negative for a cut into the part, the
/// lowest of the nine less the stock, where that is something. None where
/// neither comes to `smallest`, counted from [`HAIR`] under it, and off the
/// part. Ways through hold nothing of the part and are not compared here. So
/// a wall that falls between two cells gives neither, and at the part's edge
/// nothing counts as cut into. A stock below the part's bottom is to be
/// given as the part's bottom (see [`ModelMap::bottom`]): nothing is cut into
/// a part below it.
pub fn difference(z: f32, cell: &Cell, smallest: f64) -> Option<f32> {
    let least = smallest as f32 - HAIR;
    if let Some(lowest) = cell.lowest {
        if lowest - z >= least {
            return Some(z - lowest);
        }
    }
    let highest = cell.highest?;
    (cell.top.is_some() && z - highest >= least).then_some(z - highest)
}

/// A cell as the check takes it where the stock may stand down to `asked`
/// there, by a step's asking (see `asked::floors`), NaN for none: its
/// lowest no higher than that. So the stock down to it is no cut into the
/// part, and below it is, as below the part; material left is told as before.
pub fn as_asked(cell: Cell, asked: f32) -> Cell {
    if asked.is_nan() {
        return cell;
    }
    Cell {
        lowest: cell.lowest.map(|lowest| lowest.min(asked)),
        ..cell
    }
}

/// The floor asked at a cell of the stock's map, by its place: NaN where
/// `asked` is empty or asks nothing there.
fn asked_at(asked: &[f32], at: usize) -> f32 {
    asked.get(at).copied().unwrap_or(f32::NAN)
}

/// The most of a difference over cells, gathered cell by cell, with the
/// cells where it is most.
#[derive(Debug, Clone, Default)]
struct Gather {
    most: f32,
    at: Vec<(u32, u32)>,
    cells: usize,
}

/// Rounds to a number of decimals.
fn rounded(v: f64, decimals: i32) -> f64 {
    let scale = 10f64.powi(decimals);
    (v * scale).round() / scale + 0.0
}

impl Gather {
    fn add(&mut self, v: f32, ix: usize, iy: usize) {
        if self.cells == 0 || v > self.most + MOST_HAIR {
            self.most = v;
            self.at.clear();
            self.at.push((ix as u32, iy as u32));
        } else if v >= self.most - MOST_HAIR {
            self.most = self.most.max(v);
            self.at.push((ix as u32, iy as u32));
        }
        self.cells += 1;
    }

    fn found(&self, grid: Grid) -> Option<Found> {
        if self.cells == 0 {
            return None;
        }
        // Of the cells where it is most, the one nearest their middle.
        let n = self.at.len() as f64;
        let (mx, my) = self
            .at
            .iter()
            .fold((0.0, 0.0), |(x, y), &(ix, iy)| (x + ix as f64 / n, y + iy as f64 / n));
        let &(ix, iy) = self
            .at
            .iter()
            .min_by(|a, b| {
                let d = |&(ix, iy): &(u32, u32)| (ix as f64 - mx).powi(2) + (iy as f64 - my).powi(2);
                d(a).total_cmp(&d(b))
            })
            .unwrap();
        let [x, y] = grid.centre(ix as usize, iy as usize);
        Some(Found {
            most: rounded(self.most as f64, 4),
            at: [rounded(x, 2), rounded(y, 2)],
            area: rounded(self.cells as f64 * grid.cell * grid.cell, 2),
            cells: self.cells,
        })
    }
}

/// What the stock holds over a part: see [`Compared`]. None where the stock
/// is not on the map's grid.
pub fn compare(stock: &HeightMap, map: &ModelMap, smallest: f64) -> Option<Compared> {
    map.grid().fits(stock).then(|| check_part(stock, map, smallest, &[], None, None, |_, _, _| {}).0)
}

/// The stock's heights over a part's window, row by row from its lowest, to
/// be given to [`cut_since`] after a step. Empty where the stock is not on
/// the map's grid.
pub fn heights_over(stock: &HeightMap, map: &ModelMap) -> Vec<f32> {
    if !map.grid().fits(stock) {
        return Vec::new();
    }
    let Window { x0, y0, w, h } = map.window();
    (0..h)
        .flat_map(|j| (0..w).map(move |i| (x0 + i, y0 + j)))
        .map(|(ix, iy)| stock.at(ix, iy))
        .collect()
}

/// What one step took of a part: at each cell, from where the stock stood
/// before the step, as [`heights_over`] gave it, or the part's lowest where
/// that is lower, down to where it stands now, held at the part's bottom;
/// counted where that comes to `smallest`, from [`HAIR`] under it. `mark` is
/// told each such cell, by its place in the stock's map, `iy * nx + ix`.
pub fn cut_since(before: &[f32], stock: &HeightMap, map: &ModelMap, smallest: f64, mut mark: impl FnMut(usize)) -> Option<Found> {
    if !map.grid().fits(stock) || before.len() != map.window().w * map.window().h {
        return None;
    }
    check_part(stock, map, smallest, &[], Some(before), None, |cell, _, taken| {
        if taken {
            mark(cell)
        }
    })
    .1
}

/// One pass over a part's window: what the stock holds over it, and, given
/// `before`, what the step since took of it (see [`cut_since`]). `thin`
/// gathers the cells into a thinned picture as [`thinned`] makes it. `each`
/// is told each cell, by its place in the stock's map, whether it is cut
/// into the part now, and whether the step took of it. `asked` is how low
/// the stock may stand at each cell of its map by a step's asking (see
/// [`as_asked`]), or empty for nowhere. The map is on the stock's grid, its
/// start counted: a cell of one is the same place as the cell of the other.
pub fn check_part(
    stock: &HeightMap,
    map: &ModelMap,
    smallest: f64,
    asked: &[f32],
    before: Option<&[f32]>,
    mut thin: Option<Thin<'_>>,
    mut each: impl FnMut(usize, bool, bool),
) -> (Compared, Option<Found>) {
    debug_assert!(map.grid().fits(stock), "a part on {:?} checked against a stock on another grid", map.grid());
    let (mut left, mut sloped, mut cut, mut took) = (Gather::default(), Gather::default(), Gather::default(), Gather::default());
    let least = smallest as f32 - HAIR;
    let bottom = map.bottom();
    for (k, (ix, iy, cell)) in map.cells().enumerate() {
        let at = iy * stock.nx + ix;
        let cell = as_asked(cell, asked_at(asked, at));
        let z = stock.z[at].max(bottom);
        let d = difference(z, &cell, smallest);
        match d {
            Some(d) if d < 0.0 => cut.add(-d, ix, iy),
            Some(d) if cell.sloped => sloped.add(d, ix, iy),
            Some(d) => left.add(d, ix, iy),
            None => {}
        }
        let mut taken = false;
        if let (Some(before), Some(lowest)) = (before, cell.lowest) {
            let from = before[k].max(bottom).min(lowest);
            if from - z >= least {
                took.add(from - z, ix, iy);
                taken = true;
            }
        }
        if let Some(thin) = thin.as_mut() {
            thin.add(ix, iy, &cell, d, thin.by(at));
        }
        each(at, d.is_some_and(|d| d < 0.0), taken);
    }
    let grid = map.grid();
    (
        Compared {
            left: left.found(grid),
            left_sloped: sloped.found(grid),
            cut_into: cut.found(grid),
        },
        before.and_then(|_| took.found(grid)),
    )
}

/// Beside the stock, a byte a cell says which kind of step cut into a part
/// there: none, [`CUT_BY_DRAWN`] or [`CUT_BY_TIED`]. The second is a cut that
/// is a fault, by a step that warns of it: one tied to the model, or a facing,
/// which never is. The first is a cut taken as meant, by any other step on drawn
/// shapes. Once a step that warns has cut into a cell, it stays so while the
/// cell is cut into; where it is no longer, its byte is cleared. Entries done by
/// hand set neither: a cut with neither is one no cutting step is known for.
pub const CUT_BY_DRAWN: u8 = 1;
pub const CUT_BY_TIED: u8 = 2;

/// The byte of a thinned cell: the bits it may have. [`THIN_ON_PART`]: some
/// cell of the block holds a part. [`THIN_SLOPED`]: the cell whose
/// difference the block gives lies on a sloped or curved face of the part,
/// else on a level one. [`THIN_DRAWN`] or [`THIN_TIED`]: that difference is a
/// cut into the part, made by a step the cut is taken as meant of
/// ([`CUT_BY_DRAWN`]) or by one that warns of it ([`CUT_BY_TIED`]); a cut
/// with neither is one no cutting step is known for.
pub const THIN_ON_PART: u8 = 1;
pub const THIN_SLOPED: u8 = 2;
pub const THIN_DRAWN: u8 = 4;
pub const THIN_TIED: u8 = 8;

/// Whether difference `a` is worse than `b`, NaN being none: a cut into a
/// part is worse than any material left; of two cuts, one by a step that warns
/// of it ([`CUT_BY_TIED`]) or by no step known (`a_drawn` and `b_drawn` false) is worse than
/// one by a drawn step, whatever their depths, and then the deeper; of two
/// amounts of material left, the more.
fn worse(a: f32, a_drawn: bool, b: f32, b_drawn: bool) -> bool {
    if b.is_nan() {
        return !a.is_nan();
    }
    match (a < 0.0, b < 0.0) {
        (true, false) => true,
        (true, true) => (b_drawn && !a_drawn) || (a_drawn == b_drawn && a < b),
        (false, false) => a > b,
        (false, true) => false,
    }
}

/// A thinned picture being made: see [`thinned`].
pub struct Thin<'a> {
    pub worst: &'a mut [f32],
    pub kinds: &'a mut [u8],
    /// The byte beside the stock, or empty for none known.
    pub cut_by: &'a [u8],
    pub stride: usize,
    /// How many thinned cells a row has.
    pub dx: usize,
}

impl Thin<'_> {
    fn by(&self, at: usize) -> u8 {
        self.cut_by.get(at).copied().unwrap_or(0)
    }

    fn add(&mut self, ix: usize, iy: usize, cell: &Cell, d: Option<f32>, by: u8) {
        let block = (iy / self.stride) * self.dx + ix / self.stride;
        if cell.top.is_some() {
            self.kinds[block] |= THIN_ON_PART;
        }
        let Some(d) = d else {
            return;
        };
        let by = match (d < 0.0, by) {
            (true, CUT_BY_TIED) => THIN_TIED,
            (true, CUT_BY_DRAWN) => THIN_DRAWN,
            _ => 0,
        };
        let drawn = |bits: u8| bits & THIN_DRAWN != 0;
        if !worse(d, drawn(by), self.worst[block], drawn(self.kinds[block])) {
            return;
        }
        self.worst[block] = d;
        self.kinds[block] = (self.kinds[block] & THIN_ON_PART) | if cell.sloped { THIN_SLOPED } else { 0 } | by;
    }
}

/// [`thinned`] made again over `region` only, from what it was before,
/// `last`: the blocks `region` reaches are made anew from every part's cells
/// in them, the rest are as they were.
pub fn rethinned(
    stock: &HeightMap,
    parts: &[&ModelMap],
    cut_by: &[u8],
    asked: &[&[f32]],
    smallest: f64,
    stride: usize,
    last: (&[f32], &[u8]),
    region: Window,
) -> (Vec<f32>, Vec<u8>) {
    let stride = stride.max(1);
    let (dx, dy) = (stock.nx.div_ceil(stride), stock.ny.div_ceil(stride));
    if last.0.len() != dx * dy || last.1.len() != dx * dy {
        return thinned(stock, parts, cut_by, asked, smallest, stride);
    }
    let (mut worst, mut kinds) = (last.0.to_vec(), last.1.to_vec());
    // The blocks the region reaches, and their cells.
    let (bx0, by0) = (region.x0 / stride, region.y0 / stride);
    let (bx1, by1) = (((region.x0 + region.w).div_ceil(stride)).min(dx), ((region.y0 + region.h).div_ceil(stride)).min(dy));
    for by in by0..by1 {
        for bx in bx0..bx1 {
            worst[by * dx + bx] = f32::NAN;
            kinds[by * dx + bx] = 0;
        }
    }
    let blocks = Window {
        x0: bx0 * stride,
        y0: by0 * stride,
        w: (bx1.saturating_sub(bx0)) * stride,
        h: (by1.saturating_sub(by0)) * stride,
    };
    for (k, map) in parts.iter().enumerate().filter(|(_, map)| map.grid().fits(stock)) {
        let asked = asked.get(k).copied().unwrap_or(&[]);
        let bottom = map.bottom();
        let mut thin = Thin {
            worst: &mut worst,
            kinds: &mut kinds,
            cut_by,
            stride,
            dx,
        };
        for (ix, iy, cell) in map.cells_in(blocks) {
            let at = iy * stock.nx + ix;
            let cell = as_asked(cell, asked_at(asked, at));
            let d = difference(stock.z[at].max(bottom), &cell, smallest);
            let by = thin.by(at);
            thin.add(ix, iy, &cell, d, by);
        }
    }
    (worst, kinds)
}

/// The difference over the parts, thinned as a snapshot's heights are: for
/// each block of `stride` by `stride` cells, of the cells of every part in
/// it the worst [`difference`] (see [`worse`]: a cut by a step that warns or by no
/// step known before one by a drawn step, then the deeper), NaN off the parts and where
/// nothing comes to `smallest`; and the block's byte, of the bits
/// [`THIN_ON_PART`] and the rest. `cut_by` is the byte beside the stock, of
/// [`CUT_BY_DRAWN`] and [`CUT_BY_TIED`], or empty for none known; `asked`
/// the floors asked of each part, in the order of `parts`, as
/// [`check_part`] takes them, empty or short for none. Parts not on the
/// stock's grid are passed over.
pub fn thinned(stock: &HeightMap, parts: &[&ModelMap], cut_by: &[u8], asked: &[&[f32]], smallest: f64, stride: usize) -> (Vec<f32>, Vec<u8>) {
    let stride = stride.max(1);
    let (dx, dy) = (stock.nx.div_ceil(stride), stock.ny.div_ceil(stride));
    let mut worst = vec![f32::NAN; dx * dy];
    let mut kinds = vec![0u8; dx * dy];
    for (k, map) in parts.iter().enumerate().filter(|(_, map)| map.grid().fits(stock)) {
        let asked = asked.get(k).copied().unwrap_or(&[]);
        let thin = Thin {
            worst: &mut worst,
            kinds: &mut kinds,
            cut_by,
            stride,
            dx,
        };
        check_part(stock, map, smallest, asked, None, Some(thin), |_, _, _| {});
    }
    (worst, kinds)
}

// What is named of a part at the end of the list: the places where material is
// left on it, how far each of its shapes is cut, and where two parts overlap.

/// Of the places material is left on, at most this many are handed on, the
/// largest first; how many there are in all, and their area, beside.
pub const MOST_PLACES: usize = 12;

/// Material within this of a shape's outline, mm, is what a round bit leaves in
/// a corner: a corner's material reaches 0.29 of the bit's radius out from the
/// walls, under 2 mm for a bit up to some 13.8 mm. It does not keep a shape
/// from being cut; and beside a wall, standing material that reaches no farther
/// from the part than this, a corner's, a sliver along the wall or a speck,
/// holds nothing. Distances to a wall are straight ones, from a cell's
/// centre to the nearest cell of the part, less half a cell.
///
/// Where no material can reach past the rim, in a way through with no cell
/// farther than this from its wall, under 4 mm across, or in the part of one
/// that runs on narrower than that past the rim from its wide part, as a slot
/// from a window does, that part is judged by its own cells instead: the
/// share of them the stock is not down to the part's bottom on, cut at
/// [`SMALL_CUT_SHARE`] or less, not cut at [`NOT_CUT_SHARE`] or more.
pub const RIM: f64 = 2.0;

/// A shape is cut where material is left on no more than this share of its own
/// cells farther than [`RIM`] from its outline, or of all its own cells
/// where none is that far: what a skim the setting's depth over a few cells
/// leaves is not a shape not cut.
pub const CUT_SHARE: f64 = 0.02;

/// Of a shape with no cell farther than [`RIM`] from its outline, small or
/// narrow, the share of its own cells that may hold material for it to be cut:
/// what a round or a turning bit leaves in its corners. A square pocket as
/// wide as its bit keeps 21.5 % of its floor in its four corners, 1 - π/4,
/// less the cells along its walls, which are not measured.
pub const SMALL_CUT_SHARE: f64 = 0.25;

/// A shape is not cut where material stands, at about the whole height there was
/// to cut there ([`WHOLE`]), on this share of its own cells or more: never
/// touched, or nearly. Material on most of it but lower than that is cut in part.
/// Not more than this share: of a bevel or a cone never cut, the band along
/// its top lies within the setting of an uncut stock, an eighth of it on a
/// bevel 2 wide.
pub const NOT_CUT_SHARE: f64 = 0.75;

/// Material stands at about the whole height there was to cut at a cell where it
/// stands this share of the height from the shape's top, or the stock's
/// surface where it has none, down to the part there, or more.
pub const WHOLE: f64 = 0.9;

/// Of the places along a wall where a part is held, at most this many are
/// handed on.
pub const MOST_HELD: usize = 12;

/// A floor's own cells lie within this of its height, mm: a level face's
/// heights are its corners' to the bit, and a part's heights are written to
/// a thousandth.
const FLOOR_HAIR: f32 = 1e-3;

/// Material left on a part's level faces that hangs together, side to side.
/// Lengths mm to a ten-thousandth, places and areas to a hundredth.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Place {
    /// The most material left in it.
    pub most: f64,
    /// The centre of its cell nearest its middle.
    pub at: [f64; 2],
    /// Its area: short of the ring of cells along a floor's walls, which the
    /// nine-cell rule says nothing of, and so in no place.
    pub area: f64,
    pub cells: usize,
    /// The shape whose own floor its middle lies on, by its id among the
    /// drawing's regions; None where it lies on none.
    pub shape: Option<u32>,
}

/// The places material is left on a part's level faces: the largest, at most
/// [`MOST_PLACES`], the largest first; how many there are in all and the
/// area of all. Material on sloped faces is not among them.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Places {
    pub largest: Vec<Place>,
    pub count: usize,
    pub area: f64,
}

/// How far a shape of a part is cut, at the end of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Verdict {
    /// Its cells are cut, but for what a round bit leaves within [`RIM`] of
    /// its outline; of a wall, the material beside it is down to the part's
    /// bottom all along: it is free.
    Cut,
    /// Some of it is: of a wall, it is held in places.
    InPart,
    /// Material is left on [`NOT_CUT_SHARE`] of it or more; of a wall, nowhere
    /// is the material beside it down to the part's bottom.
    NotCut,
    /// It has no cell of its own on the stock's grid: too small, off the
    /// stock, or a plain edge, which has no band. It is none of the three.
    NoCells,
}

/// A wall of a part judged by the material beside it: the outline, a way through
/// or a hole right through.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Wall {
    /// In how many places the part is held: stretches where the material beside
    /// the wall is not down to the part's bottom and goes on, standing, to
    /// farther from the part than [`RIM`], across the cut to the material beyond
    /// it. Whether one is a tab is not judged.
    pub places: usize,
    /// The length of the wall, mm: its shape's outline, the part of it on the
    /// stock; and the length held, the share of it held. To a hundredth.
    pub held: f64,
    pub length: f64,
    /// How high the material beside it stands where it holds the part, mm above
    /// the part's bottom: of each place it is held, the height half of its
    /// cells reach, and the highest of those; 0 where it is free.
    pub standing: f64,
    /// The middle of each place it is held, at most [`MOST_HELD`], in the
    /// drawing's millimetres.
    pub at: Vec<[f64; 2]>,
}

/// One shape of a part in the drawing, as the stock at the end of the list
/// leaves it: "faces no step reaches", said of what can be chosen.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Judged {
    /// The id of the shape among the drawing's regions, and its kind.
    pub shape: u32,
    pub kind: FeatureKind,
    pub verdict: Verdict,
    /// The cells it is judged by: an area's own floor, a blind hole's
    /// bottom or cone, an edge's or a surface's own cells, or the material beside
    /// a wall, the second and third cell out from it on its open side; of a
    /// way through, also the cells of its narrow part, and of one that is
    /// narrow all of it, those alone (see [`RIM`]).
    pub cells: usize,
    /// The share of them material stands on, from 0 to 1: material left over the
    /// part, or beside a wall material not down to the part's bottom.
    pub share: f64,
    /// That share of the cells farther than [`RIM`] from the shape's
    /// outline, where there are any. Not of a wall.
    pub share_inside: Option<f64>,
    /// The share of its cells where the material stands at about the whole height
    /// there was to cut ([`WHOLE`]). Not of a wall.
    pub share_whole: Option<f64>,
    /// The most material left on its cells, mm, and on those farther than
    /// [`RIM`] from its outline, where there are any. Not of a wall.
    pub most: Option<f64>,
    pub most_inside: Option<f64>,
    /// Of a wall judged by the material beside it: where the part is held.
    pub wall: Option<Wall>,
}

/// Where two checked parts both hold cells: the parts, by their ids among
/// the drawing's models, the area, and the cell nearest the middle of them.
/// It is of the parts as seen from above, whatever their heights: one lying
/// over the other at another height overlaps it all the same.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overlap {
    pub models: [u32; 2],
    pub area: f64,
    pub at: [f64; 2],
    pub cells: usize,
}

/// Of cells, the centre of the one nearest their middle, to a hundredth.
fn middle_of(cells: &[(usize, usize)], grid: Grid) -> [f64; 2] {
    let n = cells.len().max(1) as f64;
    let (mx, my) = cells
        .iter()
        .fold((0.0, 0.0), |(x, y), &(ix, iy)| (x + ix as f64 / n, y + iy as f64 / n));
    let d = |&(ix, iy): &(usize, usize)| (ix as f64 - mx).powi(2) + (iy as f64 - my).powi(2);
    let &(ix, iy) = cells.iter().min_by(|a, b| d(a).total_cmp(&d(b))).unwrap_or(&(0, 0));
    let [x, y] = grid.centre(ix, iy);
    [rounded(x, 2), rounded(y, 2)]
}

/// The groups of `cells` of a window `w` cells wide that hang together: side
/// to side, or also corner to corner where `corners`. Each group's cells by
/// their places in the window.
fn groups(on: &[bool], w: usize, corners: bool) -> Vec<Vec<usize>> {
    let h = on.len() / w.max(1);
    let mut seen = vec![false; on.len()];
    let mut out = Vec::new();
    let mut stack = Vec::new();
    for first in 0..on.len() {
        if !on[first] || seen[first] {
            continue;
        }
        seen[first] = true;
        stack.push(first);
        let mut group = Vec::new();
        while let Some(k) = stack.pop() {
            group.push(k);
            let (i, j) = ((k % w) as isize, (k / w) as isize);
            for (di, dj) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)]
                .into_iter()
                .take(if corners { 8 } else { 4 })
            {
                let (ni, nj) = (i + di, j + dj);
                if ni < 0 || nj < 0 || ni as usize >= w || nj as usize >= h {
                    continue;
                }
                let n = nj as usize * w + ni as usize;
                if on[n] && !seen[n] {
                    seen[n] = true;
                    stack.push(n);
                }
            }
        }
        out.push(group);
    }
    out
}

/// The places material is left on a part's level faces: see [`Places`].
pub fn places(stock: &HeightMap, map: &ModelMap, smallest: f64) -> Places {
    let grid = map.grid();
    if !grid.fits(stock) {
        return Places::default();
    }
    let Window { x0, y0, w, .. } = map.window();
    let bottom = map.bottom();
    let mut left = Vec::with_capacity(map.top.len());
    let mut depth = Vec::with_capacity(map.top.len());
    for (ix, iy, cell) in map.cells() {
        let d = difference(stock.at(ix, iy).max(bottom), &cell, smallest).filter(|d| *d > 0.0 && !cell.sloped);
        left.push(d.is_some());
        depth.push(d.unwrap_or(0.0));
    }
    let mut all: Vec<Place> = groups(&left, w, false)
        .into_iter()
        .map(|group| {
            let cells: Vec<(usize, usize)> = group.iter().map(|&k| (x0 + k % w, y0 + k / w)).collect();
            Place {
                most: rounded(group.iter().map(|&k| depth[k]).fold(0.0, f32::max) as f64, 4),
                at: middle_of(&cells, grid),
                area: rounded(group.len() as f64 * grid.cell * grid.cell, 2),
                cells: group.len(),
                shape: None,
            }
        })
        .collect();
    all.sort_by(|a, b| b.cells.cmp(&a.cells).then(b.most.total_cmp(&a.most)));
    let area = rounded(all.iter().map(|p| p.cells).sum::<usize>() as f64 * grid.cell * grid.cell, 2);
    let count = all.len();
    all.truncate(MOST_PLACES);
    Places { largest: all, count, area }
}

/// The cells of the grid whose centres lie in a region, as a mask over the
/// window round it: even and odd crossings of each row by its rings. None
/// for a region that covers no cell.
fn region_mask(region: &Region, grid: Grid) -> Option<(Window, Vec<bool>)> {
    let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for p in region.rings().flatten() {
        lo = [lo[0].min(p[0]), lo[1].min(p[1])];
        hi = [hi[0].max(p[0]), hi[1].max(p[1])];
    }
    if !lo[0].is_finite() {
        return None;
    }
    let [sx, sy] = grid.start;
    let (x0, x1) = (from(lo[0], sx, grid.cell, grid.nx), past(hi[0], sx, grid.cell, grid.nx));
    let (y0, y1) = (from(lo[1], sy, grid.cell, grid.ny), past(hi[1], sy, grid.cell, grid.ny));
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let window = Window { x0, y0, w: x1 - x0, h: y1 - y0 };
    let mut mask = vec![false; window.w * window.h];
    let mut xs: Vec<f64> = Vec::new();
    for iy in y0..y1 {
        let y = crate::sheet::middle(sy, grid.cell, iy);
        xs.clear();
        for ring in region.rings() {
            for k in 0..ring.len() {
                let (p, q) = (ring[k], ring[(k + 1) % ring.len()]);
                if (p[1] <= y) != (q[1] <= y) {
                    xs.push(p[0] + (y - p[1]) / (q[1] - p[1]) * (q[0] - p[0]));
                }
            }
        }
        xs.sort_by(f64::total_cmp);
        for pair in xs.chunks(2) {
            let [a, b] = [pair[0], *pair.get(1).unwrap_or(&pair[0])];
            for ix in from(a, sx, grid.cell, x1).max(x0)..past(b, sx, grid.cell, x1) {
                mask[(iy - y0) * window.w + ix - x0] = true;
            }
        }
    }
    mask.iter().any(|&m| m).then_some((window, mask))
}

/// For each cell of a mask `w` wide, how far it is from the nearest cell off
/// the mask or past its edge, in cells, by steps of 3 side to side and 4
/// corner to corner, divided by 3.
fn inward(mask: &[bool], w: usize) -> Vec<f32> {
    let h = mask.len() / w.max(1);
    let big = u32::MAX / 4;
    let mut d: Vec<u32> = mask.iter().map(|&m| if m { big } else { 0 }).collect();
    let at = |d: &[u32], i: isize, j: isize| -> u32 {
        if i < 0 || j < 0 || i as usize >= w || j as usize >= h {
            0
        } else {
            d[j as usize * w + i as usize]
        }
    };
    for j in 0..h as isize {
        for i in 0..w as isize {
            let k = j as usize * w + i as usize;
            if d[k] == 0 {
                continue;
            }
            let m = (at(&d, i - 1, j) + 3).min(at(&d, i, j - 1) + 3).min(at(&d, i - 1, j - 1) + 4).min(at(&d, i + 1, j - 1) + 4);
            d[k] = d[k].min(m);
        }
    }
    for j in (0..h as isize).rev() {
        for i in (0..w as isize).rev() {
            let k = j as usize * w + i as usize;
            if d[k] == 0 {
                continue;
            }
            let m = (at(&d, i + 1, j) + 3).min(at(&d, i, j + 1) + 3).min(at(&d, i + 1, j + 1) + 4).min(at(&d, i - 1, j + 1) + 4);
            d[k] = d[k].min(m);
        }
    }
    d.into_iter().map(|v| v as f32 / 3.0).collect()
}

/// A shape of a part to be judged: its id among the drawing's regions, what
/// it is, and where it lies, in the drawing's millimetres.
pub struct Shape<'a> {
    pub id: u32,
    pub feature: &'a Feature,
    pub region: &'a Region,
    /// Of an edge along part of its rim: the stretch it runs along, placed
    /// as the region is ([`crate::project::Design::placed_along`]).
    pub stretch: Option<crate::edges::Stretch>,
}

/// The cells of the grid whose centres lie in any of `regions`: see
/// [`region_mask`].
fn regions_mask(regions: &[Region], grid: Grid) -> Option<(Window, Vec<bool>)> {
    let masks: Vec<(Window, Vec<bool>)> = regions.iter().filter_map(|r| region_mask(r, grid)).collect();
    let x0 = masks.iter().map(|(w, _)| w.x0).min()?;
    let y0 = masks.iter().map(|(w, _)| w.y0).min()?;
    let x1 = masks.iter().map(|(w, _)| w.x0 + w.w).max()?;
    let y1 = masks.iter().map(|(w, _)| w.y0 + w.h).max()?;
    let window = Window { x0, y0, w: x1 - x0, h: y1 - y0 };
    let mut mask = vec![false; window.w * window.h];
    for (win, m) in &masks {
        for j in 0..win.h {
            for i in 0..win.w {
                if m[j * win.w + i] {
                    mask[(win.y0 + j - y0) * window.w + win.x0 + i - x0] = true;
                }
            }
        }
    }
    mask.iter().any(|&m| m).then_some((window, mask))
}

/// The squared distance along a line to the nearest of the places where `f`
/// is 0, as a parabola's lower envelope (Felzenszwalb and Huttenlocher): `f`
/// is 0 at a seed and very large elsewhere, or a column's squared distances.
fn squared_along(f: &[f64]) -> Vec<f64> {
    let n = f.len();
    let mut d = vec![0.0; n];
    if n == 0 {
        return d;
    }
    let (mut v, mut z) = (vec![0usize; n], vec![0.0f64; n + 1]);
    let mut k = 0;
    z[0] = f64::NEG_INFINITY;
    z[1] = f64::INFINITY;
    let sq = |q: usize| (q * q) as f64;
    for q in 1..n {
        let mut s = ((f[q] + sq(q)) - (f[v[k]] + sq(v[k]))) / (2.0 * q as f64 - 2.0 * v[k] as f64);
        while s <= z[k] {
            k -= 1;
            s = ((f[q] + sq(q)) - (f[v[k]] + sq(v[k]))) / (2.0 * q as f64 - 2.0 * v[k] as f64);
        }
        k += 1;
        v[k] = q;
        z[k] = s;
        z[k + 1] = f64::INFINITY;
    }
    k = 0;
    for (q, out) in d.iter_mut().enumerate() {
        while z[k + 1] < q as f64 {
            k += 1;
        }
        let dq = q as f64 - v[k] as f64;
        *out = dq * dq + f[v[k]];
    }
    d
}

/// For each cell of a window `w` cells wide, the straight distance from its
/// centre to the centre of the nearest cell of `seed`, in cells: very large
/// where there is none.
fn straight_from(seed: &[bool], w: usize) -> Vec<f32> {
    let h = seed.len() / w.max(1);
    let far = 1e12;
    let mut f: Vec<f64> = seed.iter().map(|&s| if s { 0.0 } else { far }).collect();
    let mut line = Vec::with_capacity(w.max(h));
    for i in 0..w {
        line.clear();
        line.extend((0..h).map(|j| f[j * w + i]));
        for (j, d) in squared_along(&line).into_iter().enumerate() {
            f[j * w + i] = d;
        }
    }
    for j in 0..h {
        let row = &mut f[j * w..(j + 1) * w];
        let done = squared_along(row);
        row.copy_from_slice(&done);
    }
    f.into_iter().map(|d| d.sqrt() as f32).collect()
}

/// What lies round a part on the grid, for its walls: over its window and
/// `reach` cells more each way, how far each cell off the part is from it,
/// side to side or corner to corner, up to `reach` + 1.
struct Beside {
    window: Window,
    reach: u16,
    near: Vec<u16>,
    /// The straight distance from each cell's centre to the centre of the
    /// part's nearest cell, in cells.
    straight: Vec<f32>,
    through: Vec<bool>,
}

impl Beside {
    fn of(map: &ModelMap) -> Beside {
        let grid = map.grid();
        // Far enough to tell material that reaches past the rim from material that does not.
        let reach = ((RIM / grid.cell).ceil() as u16).max(3) + 1;
        let r = reach as usize;
        let Window { x0, y0, w, h } = map.window();
        let (ex0, ey0) = (x0.saturating_sub(r), y0.saturating_sub(r));
        let (ex1, ey1) = ((x0 + w + r).min(grid.nx), (y0 + h + r).min(grid.ny));
        let window = Window { x0: ex0, y0: ey0, w: ex1 - ex0, h: ey1 - ey0 };
        let (ew, eh) = (window.w, window.h);
        let far = reach + 1;
        let mut near = vec![far; ew * eh];
        let mut through = vec![false; ew * eh];
        for (ix, iy, cell) in map.cells() {
            let k = (iy - ey0) * ew + ix - ex0;
            if cell.top.is_some() {
                near[k] = 0;
            }
            through[k] = cell.through;
        }
        // How far from the part, side to side or corner to corner: a pass
        // forward and one back.
        let step = |near: &mut [u16], k: usize, from: usize| near[k] = near[k].min(near[from].saturating_add(1)).min(far);
        for j in 0..eh {
            for i in 0..ew {
                let k = j * ew + i;
                if i > 0 {
                    step(&mut near, k, k - 1);
                }
                if j > 0 {
                    step(&mut near, k, k - ew);
                    if i > 0 {
                        step(&mut near, k, k - ew - 1);
                    }
                    if i + 1 < ew {
                        step(&mut near, k, k - ew + 1);
                    }
                }
            }
        }
        for j in (0..eh).rev() {
            for i in (0..ew).rev() {
                let k = j * ew + i;
                if i + 1 < ew {
                    step(&mut near, k, k + 1);
                }
                if j + 1 < eh {
                    step(&mut near, k, k + ew);
                    if i + 1 < ew {
                        step(&mut near, k, k + ew + 1);
                    }
                    if i > 0 {
                        step(&mut near, k, k + ew - 1);
                    }
                }
            }
        }
        let on_part: Vec<bool> = near.iter().map(|&n| n == 0).collect();
        let straight = straight_from(&on_part, ew);
        Beside {
            window,
            reach,
            near,
            straight,
            through,
        }
    }
}

/// How far each shape of a part is cut, from the stock at the end of the
/// list: see [`Judged`]. `thickness` is the stock's, for the shapes'
/// heights, which are mm above its bottom.
///
/// Walls are judged only where the stock is: past its edge there is no material
/// to hold a part, and none is counted. Another part's material beside a wall
/// holds it as any other material does. An area whose floor is the part's bottom
/// and that is open to the side has no cells: the app writes no such shape,
/// a way through being closed all round. A plain edge, sharp, has no cells
/// of its own: what its ring holds is another shape's. An edge along part
/// of its rim has the cells of its band alone, beside its stretch.
pub fn judge(stock: &HeightMap, map: &ModelMap, smallest: f64, thickness: f64, shapes: &[Shape]) -> Vec<Judged> {
    let grid = map.grid();
    if !grid.fits(stock) {
        return Vec::new();
    }
    let bottom = map.bottom();
    let down = |z: f32| z <= bottom + smallest as f32;
    let mut beside: Option<Beside> = None;
    shapes
        .iter()
        .map(|shape| {
            let f = shape.feature;
            let floor = (f.floor - thickness) as f32;
            let through = matches!(f.kind, FeatureKind::Area)
                && (f.hole.is_some_and(|h| h.end == HoleEnd::Through) || (floor - bottom).abs() <= FLOOR_HAIR);
            // A plain edge, sharp, has no band of its own: no cell of its
            // own, and none of what its ring holds, which is another
            // shape's to be judged by.
            let plain = f.kind == FeatureKind::Edge && f.edge.as_ref().is_some_and(crate::edges::is_plain);
            // An edge along part of its rim has its band's cells, and none
            // where it has no band: never those of its whole ring.
            let mask = match f.edge {
                _ if plain => None,
                Some(edge) if edge.along.is_some() => {
                    shape.stretch.as_ref().and_then(|stretch| regions_mask(&stretch.band(shape.region, edge.side, edge.width), grid))
                }
                _ => region_mask(shape.region, grid),
            };
            if f.kind == FeatureKind::Outline || through {
                let beside = beside.get_or_insert_with(|| Beside::of(map));
                judge_wall(shape, stock, beside, mask.as_ref(), f.kind == FeatureKind::Outline, &down, bottom, grid)
            } else {
                // Where its material begins: a sloped or curved face's top
                // is its own highest point, with the wood over it from the
                // stock's surface, as for a shape with no top.
                let top = match f.top {
                    Some(t) if f.kind != FeatureKind::Surface => (t - thickness) as f32,
                    _ => 0.0,
                };
                judge_cells(shape, stock, map, smallest, mask.as_ref(), floor, top, grid)
            }
        })
        .collect()
}

/// A shape judged by its own cells: see [`judge`]. `top` is where its material
/// begins, in the stock's Z: its shape's top, or the stock's surface.
#[allow(clippy::too_many_arguments)]
fn judge_cells(
    shape: &Shape,
    stock: &HeightMap,
    map: &ModelMap,
    smallest: f64,
    mask: Option<&(Window, Vec<bool>)>,
    floor: f32,
    top: f32,
    grid: Grid,
) -> Judged {
    let bottom = map.bottom();
    let is_floor = matches!(shape.feature.kind, FeatureKind::Area);
    let (mut cells, mut left, mut inside, mut left_inside, mut whole) = (0usize, 0usize, 0usize, 0usize, 0usize);
    let (mut most, mut most_inside) = (0f32, 0f32);
    if let Some((window, mask)) = mask {
        let far = inward(mask, window.w);
        let rim = (RIM / grid.cell) as f32;
        for j in 0..window.h {
            for i in 0..window.w {
                let k = j * window.w + i;
                if !mask[k] {
                    continue;
                }
                let (ix, iy) = (window.x0 + i, window.y0 + j);
                let cell = map.at(ix, iy);
                let (Some(part), Some(highest)) = (cell.top, cell.highest) else {
                    continue;
                };
                // An area's own floor: level at its height, and nothing
                // higher among its nine, so that its material is measured to it.
                if is_floor && (cell.sloped || (part - floor).abs() > FLOOR_HAIR || highest > part + FLOOR_HAIR) {
                    continue;
                }
                cells += 1;
                let deep = far[k] > rim;
                inside += deep as usize;
                if let Some(d) = difference(stock.at(ix, iy).max(bottom), &cell, smallest).filter(|d| *d > 0.0) {
                    left += 1;
                    most = most.max(d);
                    if deep {
                        left_inside += 1;
                        most_inside = most_inside.max(d);
                    }
                    // At about the whole height there was to cut here, as
                    // the material left is measured: to the highest of nine.
                    whole += (d as f64 >= WHOLE * (top - highest) as f64) as usize;
                }
            }
        }
    }
    let share = if cells > 0 { left as f64 / cells as f64 } else { 0.0 };
    let share_inside = (inside > 0).then(|| left_inside as f64 / inside as f64);
    let share_whole = if cells > 0 { whole as f64 / cells as f64 } else { 0.0 };
    let verdict = if cells == 0 {
        Verdict::NoCells
    } else if share_whole >= NOT_CUT_SHARE {
        Verdict::NotCut
    } else if match share_inside {
        Some(s) => s <= CUT_SHARE,
        None => share <= SMALL_CUT_SHARE,
    } {
        Verdict::Cut
    } else {
        Verdict::InPart
    };
    let some = cells > 0;
    Judged {
        shape: shape.id,
        kind: shape.feature.kind,
        verdict,
        cells,
        share: rounded(share, 4),
        share_inside: share_inside.map(|s| rounded(s, 4)),
        share_whole: some.then(|| rounded(share_whole, 4)),
        most: some.then(|| rounded(most as f64, 4)),
        most_inside: (some && inside > 0).then(|| rounded(most_inside as f64, 4)),
        wall: None,
    }
}

/// The length of a region's outer outline that lies on the stock, mm: on
/// the grid's cells.
fn length_on(region: &Region, grid: Grid) -> f64 {
    let [sx, sy] = grid.start;
    let (w, h) = (sx + grid.nx as f64 * grid.cell, sy + grid.ny as f64 * grid.cell);
    let ring = &region.outer;
    (0..ring.len())
        .map(|k| {
            let (p, q) = (ring[k], ring[(k + 1) % ring.len()]);
            // The piece of p to q within the stock's rectangle.
            let (mut t0, mut t1) = (0.0f64, 1.0f64);
            let d = [q[0] - p[0], q[1] - p[1]];
            for (from, delta, lo, hi) in [(p[0], d[0], sx, w), (p[1], d[1], sy, h)] {
                if delta == 0.0 {
                    if from < lo || from > hi {
                        return 0.0;
                    }
                    continue;
                }
                let (a, b) = ((lo - from) / delta, (hi - from) / delta);
                t0 = t0.max(a.min(b));
                t1 = t1.min(a.max(b));
            }
            (t1 - t0).max(0.0) * length(d[0], d[1])
        })
        .sum()
}

/// A wall judged by the material beside it, or a way through too narrow for that
/// by its own cells: see [`judge`].
#[allow(clippy::too_many_arguments)]
fn judge_wall(
    shape: &Shape,
    stock: &HeightMap,
    beside: &Beside,
    mask: Option<&(Window, Vec<bool>)>,
    outline: bool,
    down: &dyn Fn(f32) -> bool,
    bottom: f32,
    grid: Grid,
) -> Judged {
    let Window { x0, y0, w, h } = beside.window;
    let in_shape = |ix: usize, iy: usize| {
        mask.is_some_and(|(m, mask)| {
            ix >= m.x0 && iy >= m.y0 && ix < m.x0 + m.w && iy < m.y0 + m.h && mask[(iy - m.y0) * m.w + ix - m.x0]
        })
    };
    // A way through's cells lie in its shape: only those are gone over.
    let (rows, columns) = match (outline, mask) {
        (false, Some((m, _))) => (
            m.y0.max(y0) - y0..(m.y0 + m.h).min(y0 + h).max(m.y0.max(y0)) - y0,
            m.x0.max(x0) - x0..(m.x0 + m.w).min(x0 + w).max(m.x0.max(x0)) - x0,
        ),
        (false, None) => (0..0, 0..0),
        (true, _) => (0..h, 0..w),
    };
    let (lw, lh) = (columns.len(), rows.len());
    let (lx0, ly0) = (x0 + columns.start, y0 + rows.start);
    let local = |i: usize, j: usize| (j - rows.start) * lw + i - columns.start;
    // Farther from the part than the rim, by the straight distance from its
    // wall: half a cell less than from the centre of its nearest cell.
    let beyond_rim = |i: usize, j: usize| (beside.straight[j * w + i] as f64 - 0.5) * grid.cell > RIM;
    // A way through's own cells, and of them those in its wide part: within
    // the rim of a cell farther than the rim from its wall. The rest is
    // narrow, where no material can reach past the rim: judged by its own cells.
    let mut own = vec![false; lw * lh];
    let mut wide = vec![!outline; lw * lh];
    if !outline {
        let mut core = vec![false; lw * lh];
        for j in rows.clone() {
            for i in columns.clone() {
                let k = j * w + i;
                if beside.through[k] && in_shape(x0 + i, y0 + j) {
                    own[local(i, j)] = true;
                    core[local(i, j)] = beyond_rim(i, j);
                }
            }
        }
        let from_core = straight_from(&core, lw.max(1));
        for (l, wide) in wide.iter_mut().enumerate() {
            *wide = own[l] && (from_core[l] as f64 * grid.cell) <= RIM + grid.cell / 2.0;
        }
        // What is left of a wide way through is narrow only where it goes on
        // past the rim from its wide part, as a slot does from a window: the
        // corners a circle of the rim's radius does not reach are the wide
        // part's own.
        if wide.iter().any(|&w| w) {
            let rest: Vec<bool> = own.iter().zip(&wide).map(|(&o, &w)| o && !w).collect();
            let from_wide = straight_from(&wide, lw.max(1));
            for group in groups(&rest, lw.max(1), false) {
                if !group.iter().any(|&l| from_wide[l] as f64 * grid.cell > RIM) {
                    for l in group {
                        wide[l] = true;
                    }
                }
            }
        }
    }
    // On its open side, off the part: outside it for the outline, in the
    // wide part of the way through for a way through; within the reach
    // looked at.
    let open_at = |i: usize, j: usize| {
        let k = j * w + i;
        let near = beside.near[k];
        near >= 1 && near <= beside.reach && if outline { !beside.through[k] } else { wide[local(i, j)] }
    };
    // The standing material on the open side, and which of it goes on, side to
    // side, to farther from the part than the rim: what can hold the part.
    let mut standing = vec![false; lw * lh];
    for j in rows.clone() {
        for i in columns.clone() {
            if open_at(i, j) && !down(stock.at(x0 + i, y0 + j)) {
                standing[(j - rows.start) * lw + i - columns.start] = true;
            }
        }
    }
    let mut holds = vec![false; lw * lh];
    for group in groups(&standing, lw, false) {
        let far = group.iter().any(|&k| beyond_rim(columns.start + k % lw, rows.start + k / lw));
        if far {
            for k in group {
                holds[k] = true;
            }
        }
    }
    // The material beside the wall: the second and third cell out.
    let (mut cells, mut held_cells, mut ring, mut ring_held, mut high) = (0usize, 0usize, 0usize, 0usize, 0f32);
    let mut held = vec![false; lw * lh];
    for j in rows.clone() {
        for i in columns.clone() {
            let near = beside.near[j * w + i];
            if !(2..=3).contains(&near) || !open_at(i, j) {
                continue;
            }
            let l = (j - rows.start) * lw + i - columns.start;
            cells += 1;
            ring += (near == 2) as usize;
            if holds[l] {
                held[l] = true;
                held_cells += 1;
                ring_held += (near == 2) as usize;
            }
        }
    }
    let verdict_of = |cells: usize, held: usize| {
        if cells == 0 {
            Verdict::NoCells
        } else if held == 0 {
            Verdict::Cut
        } else if held == cells {
            Verdict::NotCut
        } else {
            Verdict::InPart
        }
    };
    // The narrow part of a way through, by its own cells: the share of
    // them the stock is not down to the part's bottom on, with the limits of
    // a small shape.
    let (mut narrow, mut narrow_standing) = (0usize, 0usize);
    for j in rows.clone() {
        for i in columns.clone() {
            let l = local(i, j);
            if own[l] && !wide[l] {
                narrow += 1;
                narrow_standing += !down(stock.at(x0 + i, y0 + j)) as usize;
            }
        }
    }
    let narrow_verdict = (narrow > 0).then(|| {
        let share = narrow_standing as f64 / narrow as f64;
        if share >= NOT_CUT_SHARE {
            Verdict::NotCut
        } else if share <= SMALL_CUT_SHARE {
            Verdict::Cut
        } else {
            Verdict::InPart
        }
    });
    if cells == 0 && !outline {
        // All of it narrow: its own cells alone.
        return Judged {
            shape: shape.id,
            kind: shape.feature.kind,
            verdict: narrow_verdict.unwrap_or(Verdict::NoCells),
            cells: narrow,
            share: if narrow > 0 { rounded(narrow_standing as f64 / narrow as f64, 4) } else { 0.0 },
            share_inside: None,
            share_whole: None,
            most: None,
            most_inside: None,
            wall: None,
        };
    }
    let places = groups(&held, lw, true);
    // How high it stands where it holds: of each place, the height most of
    // its cells reach, so that a corner's material beside a tab is not taken for
    // the tab; the highest of the places.
    for group in &places {
        let mut heights: Vec<f32> = group.iter().map(|&k| stock.at(lx0 + k % lw, ly0 + k / lw) - bottom).collect();
        heights.sort_by(f32::total_cmp);
        high = high.max(heights[heights.len() / 2]);
    }
    let length = length_on(shape.region, grid);
    let at: Vec<[f64; 2]> = places
        .iter()
        .take(MOST_HELD)
        .map(|group| {
            let cells: Vec<(usize, usize)> = group.iter().map(|&k| (lx0 + k % lw, ly0 + k / lw)).collect();
            middle_of(&cells, grid)
        })
        .collect();
    // A way through with a wide part and a narrow one: the two together.
    let verdict = match (verdict_of(cells, held_cells), narrow_verdict) {
        (wall, None) => wall,
        (wall, Some(narrow)) if wall == narrow => wall,
        _ => Verdict::InPart,
    };
    let (judged, standing) = (cells + narrow, held_cells + narrow_standing);
    Judged {
        shape: shape.id,
        kind: shape.feature.kind,
        verdict,
        cells: judged,
        share: if judged > 0 { rounded(standing as f64 / judged as f64, 4) } else { 0.0 },
        share_inside: None,
        share_whole: None,
        most: None,
        most_inside: None,
        wall: (cells > 0).then(|| Wall {
            places: places.len(),
            held: rounded(if ring > 0 { length * ring_held as f64 / ring as f64 } else { 0.0 }, 2),
            length: rounded(length, 2),
            standing: rounded(high as f64, 4),
            at,
        }),
    }
}

/// Gives each place the shape whose own floor its middle lies on: an area
/// of the part, inside it, where the part is level at its floor's height;
/// else the outline that keeps such an area, which a pocket on the outline
/// clears.
pub fn place_shapes(places: &mut Places, map: &ModelMap, thickness: f64, shapes: &[Shape]) {
    let grid = map.grid();
    for place in &mut places.largest {
        let (ix, iy) = (((place.at[0] - grid.start[0]) / grid.cell) as usize, ((place.at[1] - grid.start[1]) / grid.cell) as usize);
        let cell = map.at(ix, iy);
        let centre = grid.centre(ix, iy);
        let on = |floor: f64| {
            let floor = (floor - thickness) as f32;
            cell.top.is_some_and(|top| !cell.sloped && (top - floor).abs() <= FLOOR_HAIR)
        };
        place.shape = shapes
            .iter()
            .filter(|s| s.feature.kind == FeatureKind::Area)
            .find(|s| on(s.feature.floor) && s.region.contains(centre))
            .or_else(|| {
                shapes.iter().filter(|s| s.feature.kind == FeatureKind::Outline).find(|s| {
                    s.feature
                        .areas
                        .iter()
                        .any(|a| on(a.floor) && a.region().contains(centre))
                })
            })
            .map(|s| s.id);
    }
}

/// Where checked parts overlap, pair by pair: see [`Overlap`].
pub fn overlaps(parts: &[(u32, &ModelMap)]) -> Vec<Overlap> {
    let mut out = Vec::new();
    for (a, (ida, ma)) in parts.iter().enumerate() {
        for (idb, mb) in &parts[a + 1..] {
            let (wa, wb) = (ma.window(), mb.window());
            let (x0, y0) = (wa.x0.max(wb.x0), wa.y0.max(wb.y0));
            let (x1, y1) = ((wa.x0 + wa.w).min(wb.x0 + wb.w), (wa.y0 + wa.h).min(wb.y0 + wb.h));
            if x1 <= x0 || y1 <= y0 || ma.grid() != mb.grid() {
                continue;
            }
            let both: Vec<(usize, usize)> = (y0..y1)
                .flat_map(|iy| (x0..x1).map(move |ix| (ix, iy)))
                .filter(|&(ix, iy)| ma.at(ix, iy).top.is_some() && mb.at(ix, iy).top.is_some())
                .collect();
            if both.is_empty() {
                continue;
            }
            let grid = ma.grid();
            out.push(Overlap {
                models: [*ida, *idb],
                area: rounded(both.len() as f64 * grid.cell * grid.cell, 2),
                at: middle_of(&both, grid),
                cells: both.len(),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Up;
    use crate::geom::fixtures::rect;
    use crate::holes::Solid;
    use crate::model::fixtures::*;

    mod sheet;

    /// The stock's thickness in the tests, mm.
    const THICK: f64 = 18.0;

    fn placed(up: Up, turn: f64, at: [f64; 2], lift: f64) -> PlacedModel {
        PlacedModel {
            id: 1,
            fingerprint: "0123456789abcdef".repeat(4),
            name: "part.step".into(),
            body: None,
            up,
            tilt: None,
            scale: 1.0,
            turn,
            at,
            lift,
            size: [1.0; 3],
        }
    }

    fn at(at: [f64; 2]) -> PlacedModel {
        placed(Up::PlusZ, 0.0, at, 0.0)
    }

    /// A grid of `cell` mm over a stock `width` by `height`.
    fn grid(cell: f64, width: f64, height: f64) -> Grid {
        Grid {
            cell,
            nx: (width / cell) as usize,
            ny: (height / cell) as usize,
            start: [0.0; 2],
        }
    }

    /// What the map holds at the cell whose square holds (`x`, `y`).
    fn cell_at(map: &ModelMap, x: f64, y: f64) -> Cell {
        let cell = map.grid().cell;
        map.at((x / cell) as usize, (y / cell) as usize)
    }

    fn top(map: &ModelMap, x: f64, y: f64) -> f64 {
        cell_at(map, x, y).top.expect("the part is there") as f64
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-4
    }

    /// A part 120 by 70 and 10 high of five pieces side by side: a plate
    /// with a pocket down to 6; a round plate with a counterbore down to 7
    /// and a blind hole in it down to 2; a frame round a window right
    /// through; a plate with a pocket whose walls lean in by 1 as they fall
    /// 4, down to a floor at 6; and a plate whose edge at y = 40 is
    /// bevelled from 10 down to 8.
    fn sampler() -> Vec<Triangle> {
        let mut part = plate_with_pocket();
        part.extend(moved(&counterbore(false), [60.0, 20.0, 0.0]));
        part.extend(window());
        let (plate, rim, floor) = (
            rect(0.0, 40.0, 40.0, 70.0),
            rect(10.0, 48.0, 30.0, 62.0),
            rect(11.0, 49.0, 29.0, 61.0),
        );
        part.extend(plate_below(&plate));
        part.extend(band(&plate, 10.0, &rim, 10.0));
        part.extend(band(&rim, 10.0, &floor, 6.0));
        part.extend(cap(&floor, 6.0));
        part.extend(cap(&rect(80.0, 42.0, 120.0, 70.0), 10.0));
        part.extend(band(&[[80.0, 42.0], [120.0, 42.0]], 10.0, &[[80.0, 40.0], [120.0, 40.0]], 8.0));
        part.extend(cap_down(&rect(80.0, 40.0, 120.0, 70.0), 0.0));
        part
    }

    /// The top of a frame from x = 80 to 120 and y = 0 to 30, at 10, round
    /// a window from (92, 8) to (108, 22), its bottom at 0.
    fn window() -> Vec<Triangle> {
        let mut part = stepped(
            &[
                [80.0, 0.0, 120.0, 8.0],
                [80.0, 22.0, 120.0, 30.0],
                [80.0, 8.0, 92.0, 22.0],
                [108.0, 8.0, 120.0, 22.0],
            ],
            &[],
        );
        part.extend(cap_down(&rect(80.0, 0.0, 120.0, 8.0), 0.0));
        part
    }

    /// Holds the map of `part` placed by `placed` against the solid's
    /// highest point over the centre of each cell of its window and of two
    /// cells round it. Where the two differ, the centre lies within a hair
    /// of where the part's top jumps, at a wall or at the part's edge, and
    /// the solid, which looks a hair off the centre, sees one side of it.
    /// The map takes a centre on an edge as on every triangle that has it,
    /// and holds the highest of the part a hair to each side. Gives the map
    /// and how many cells were such.
    fn held_against_solid(part: &[Triangle], placed: &PlacedModel, grid: Grid) -> (ModelMap, usize) {
        let map = ModelMap::new(part, placed, grid, THICK).unwrap();
        let laid = placed.place(part);
        let solid = Solid::new(&laid);
        let top = |x: f64, y: f64| solid.top_at(x, y).map(|z| z - THICK);
        let same = |a: Option<f64>, b: Option<f64>| match (a, b) {
            (None, None) => true,
            (Some(a), Some(b)) => (a - b).abs() < 1e-3,
            _ => false,
        };
        let Window { x0, y0, w, h } = map.window();
        assert!(w > 0 && h > 0, "the part is on the stock");
        let mut jumps = 0;
        for iy in y0.saturating_sub(2)..(y0 + h + 2).min(grid.ny) {
            for ix in x0.saturating_sub(2)..(x0 + w + 2).min(grid.nx) {
                let [x, y] = grid.centre(ix, iy);
                let got = map.at(ix, iy).top.map(f64::from);
                let want = top(x, y);
                if same(got, want) {
                    continue;
                }
                let d = 2e-5;
                let round = [[d, d], [-d, d], [d, -d], [-d, -d], [d, 0.0], [-d, 0.0], [0.0, d], [0.0, -d]];
                let near = round
                    .iter()
                    .filter_map(|o| top(x + o[0], y + o[1]))
                    .fold(None, |most: Option<f64>, z| Some(most.map_or(z, |m| m.max(z))));
                assert!(
                    same(got, near),
                    "cell ({ix}, {iy}) at ({x}, {y}): the map has {got:?}, the solid {want:?}, and round it {near:?}"
                );
                jumps += 1;
            }
        }
        assert!(jumps * 100 < w * h, "{jumps} of {} cells", w * h);
        (map, jumps)
    }

    #[test]
    fn the_map_is_the_parts_top_at_every_cell_of_a_pocket_a_counterbore_a_window_a_drafted_wall_and_a_bevel() {
        let (map, _) = held_against_solid(&sampler(), &at([3.0, 4.0]), grid(0.13, 130.0, 80.0));
        // In the stock's Z: the plate's top 8 below the stock's, and so on.
        let (x, y) = (3.0, 4.0);
        assert!(close(top(&map, x + 2.0, y + 2.0), -8.0));
        assert!(close(top(&map, x + 20.0, y + 15.0), -12.0), "the pocket's floor");
        assert!(close(top(&map, x + 64.5, y + 20.0), -11.0), "the counterbore's floor");
        assert!(close(top(&map, x + 60.0, y + 20.0), -16.0), "the blind hole's floor");
        assert_eq!(cell_at(&map, x + 100.0, y + 15.0), Cell { through: true, ..Cell::OFF }, "the window");
        assert!((top(&map, x + 100.0, y + 41.0) - (9.0 - THICK)).abs() < 0.13, "on the bevel");
        assert!(close(top(&map, x + 100.0, y + 50.0), -8.0));
        assert_eq!(cell_at(&map, x + 50.0, y + 60.0), Cell::OFF, "between the pieces");
    }

    #[test]
    fn a_part_turned_another_side_up_or_lifted_is_its_top_where_it_lies() {
        let grid = grid(0.17, 160.0, 160.0);
        for placed in [
            placed(Up::PlusZ, 30.0, [5.0, 5.0], 0.0),
            placed(Up::PlusZ, -117.0, [5.0, 5.0], 0.0),
            placed(Up::MinusZ, 0.0, [5.0, 5.0], 0.0),
            placed(Up::PlusY, 0.0, [5.0, 5.0], 0.0),
            placed(Up::MinusX, 45.0, [5.0, 5.0], 0.0),
            placed(Up::PlusZ, 0.0, [5.0, 5.0], 2.5),
        ] {
            held_against_solid(&sampler(), &placed, grid);
        }
        let grid = self::grid(0.13, 60.0, 60.0);
        // Turned over, a plate with a pocket shows its underside: level all
        // over, 10 above the stock's bottom.
        let over = ModelMap::new(&plate_with_pocket(), &placed(Up::MinusZ, 0.0, [1.0, 1.0], 0.0), grid, THICK).unwrap();
        let tops: Vec<Cell> = over.cells().map(|(_, _, c)| c).filter(|c| c.top.is_some()).collect();
        assert!(tops.len() > 70_000);
        assert!(tops.iter().all(|c| close(c.top.unwrap() as f64, -8.0) && !c.sloped));
        // Lifted, every height is as much higher.
        let lifted = ModelMap::new(&plate_with_pocket(), &placed(Up::PlusZ, 0.0, [1.0, 1.0], 2.5), grid, THICK).unwrap();
        assert!(close(top(&lifted, 3.0, 3.0), -5.5));
        assert!(close(top(&lifted, 21.0, 16.0), -9.5));
        // Turned a quarter, the plate is 30 wide and 40 deep, and the
        // pocket's middle at (20, 15) of the part lies at (15, 20).
        let turned = ModelMap::new(&plate_with_pocket(), &placed(Up::PlusZ, 90.0, [0.0, 0.0], 0.0), grid, THICK).unwrap();
        assert!(close(top(&turned, 15.0, 20.0), -12.0));
        assert!(close(top(&turned, 15.0, 5.0), -8.0));
        assert!(close(top(&turned, 29.9, 39.9), -8.0));
        assert_eq!(cell_at(&turned, 30.2, 20.0), Cell::OFF);
    }

    #[test]
    fn a_cell_whose_centre_lies_on_a_wall_holds_the_walls_top() {
        // The rebate's riser at x = 30.25, on the centres of the cells of
        // column 60; the part's edge at 0.25, on those of column 0.
        let map = ModelMap::new(&rebate(), &at([0.25, 0.25]), grid(0.5, 50.0, 40.0), THICK).unwrap();
        for (ix, want) in [(0, -8.0), (59, -8.0), (60, -8.0), (61, -12.0)] {
            let cell = map.at(ix, 10);
            assert_eq!(cell.top, Some(want), "column {ix}");
            assert!(!cell.sloped);
        }
        assert_eq!(map.window(), Window { x0: 0, y0: 0, w: 81, h: 61 });
    }

    #[test]
    fn a_part_past_the_stocks_edge_is_cut_off_at_the_grid() {
        let grid = grid(0.5, 30.0, 30.0);
        let part = plate_with_pocket();
        let (map, _) = held_against_solid(&part, &at([-10.0, 10.0]), grid);
        assert_eq!(map.window(), Window { x0: 0, y0: 20, w: 60, h: 40 });
        assert!(close(top(&map, 5.0, 25.0), -12.0), "the pocket");
        assert!(close(top(&map, 25.0, 12.0), -8.0));
        // At the stock's edge the part goes on past the grid, where nothing
        // is known of it: nothing counts as its lowest there.
        assert_eq!(map.at(0, 30).lowest, None);
        assert_eq!(map.at(1, 30).lowest, Some(-8.0));
        assert!(map.cells().all(|(_, _, c)| !c.through));
        // Wholly off the stock, it has no cells.
        for far in [[100.0, 100.0], [-100.0, 5.0], [5.0, -100.0]] {
            let map = ModelMap::new(&part, &at(far), grid, THICK).unwrap();
            assert_eq!((map.window().w, map.window().h), (0, 0), "{far:?}");
            assert_eq!(map.cells().count(), 0);
            assert_eq!(map.at(0, 0), Cell::OFF);
            assert_eq!(map.bytes(), 0);
        }
        // Nor has a part of no triangles, or of none that can be seen.
        let wall = band(&[[0.0, 0.0], [5.0, 0.0]], 5.0, &[[0.0, 0.0], [5.0, 0.0]], 0.0);
        for none in [Vec::new(), wall] {
            assert_eq!(ModelMap::new(&none, &at([1.0, 1.0]), grid, THICK).unwrap().cells().count(), 0);
        }
    }

    #[test]
    fn a_part_smaller_than_a_cell_is_in_one_cell_or_in_none() {
        let grid = grid(0.5, 10.0, 10.0);
        let speck = |x: f64, y: f64| {
            let square = rect(0.0, 0.0, 0.1, 0.1);
            let mut part = cap(&square, 5.0);
            part.extend(cap_down(&square, 0.0));
            ModelMap::new(&part, &at([x, y]), grid, THICK).unwrap()
        };
        // Between the centres at 0.25 and 0.75.
        assert_eq!(speck(0.3, 0.3).cells().count(), 0);
        // Over the centre at 0.25.
        let one: Vec<(usize, usize, Cell)> = speck(0.2, 0.2).cells().collect();
        assert_eq!(
            one,
            [(0, 0, Cell { top: Some(-13.0), highest: Some(-13.0), lowest: None, sloped: false, through: false })]
        );
    }

    #[test]
    fn the_highest_and_lowest_of_nine_span_a_step_between_two_floors() {
        // The rebate at (1, 1): its riser at x = 31, between the centres
        // at 30.75 and 31.25, columns 61 and 62; its top 10 to the left and
        // 6 to the right.
        let map = ModelMap::new(&rebate(), &at([1.0, 1.0]), grid(0.5, 50.0, 40.0), THICK).unwrap();
        let nine = |ix: usize, iy: usize| {
            let c = map.at(ix, iy);
            (c.top, c.highest, c.lowest)
        };
        assert_eq!(nine(60, 30), (Some(-8.0), Some(-8.0), Some(-8.0)));
        assert_eq!(nine(61, 30), (Some(-8.0), Some(-8.0), Some(-12.0)));
        assert_eq!(nine(62, 30), (Some(-12.0), Some(-8.0), Some(-12.0)));
        assert_eq!(nine(63, 30), (Some(-12.0), Some(-12.0), Some(-12.0)));
        // At the part's edge, at 1.25 the first centre on it: nothing is its
        // lowest, there or in a corner. Off the part, past the window the map
        // is kept over, it holds nothing.
        assert_eq!(nine(2, 30), (Some(-8.0), Some(-8.0), None));
        assert_eq!(nine(3, 30), (Some(-8.0), Some(-8.0), Some(-8.0)));
        assert_eq!(nine(2, 2), (Some(-8.0), Some(-8.0), None));
        assert_eq!(nine(81, 30), (Some(-12.0), Some(-12.0), None));
        assert_eq!(map.at(1, 30), Cell::OFF);
    }

    /// The rebate at (1, 1) on cells of 0.5, and a stock cut as a step would
    /// cut it, with its riser at `wall`: 10 high to its left, 6 to its right.
    fn rebate_and_stock(wall: f64) -> (ModelMap, HeightMap) {
        let grid = grid(0.5, 50.0, 40.0);
        let map = ModelMap::new(&rebate(), &at([1.0, 1.0]), grid, THICK).unwrap();
        let mut stock = grid.block();
        for iy in 0..grid.ny {
            for ix in 0..grid.nx {
                let [x, _] = grid.centre(ix, iy);
                stock.z[iy * grid.nx + ix] = if x < wall { -8.0 } else { -12.0 };
            }
        }
        (map, stock)
    }

    /// A feature of the part, model 1, of `kind`, its floor `floor` above the
    /// stock's bottom.
    fn feature(kind: FeatureKind, floor: f64) -> Feature {
        Feature {
            model: 1,
            key: "k".into(),
            kind,
            top: None,
            floor,
            open: None,
            hole: None,
            edge: None,
            lost: false,
            areas: Vec::new(),
        }
    }

    /// A stock on `map`'s grid that stands at the part's top over it, and at
    /// `off` elsewhere.
    fn cut_to_the_part(map: &ModelMap, off: f32) -> HeightMap {
        let mut stock = map.grid().block();
        stock.z.fill(off);
        for (ix, iy, cell) in map.cells() {
            if let Some(top) = cell.top {
                stock.z[iy * stock.nx + ix] = top;
            }
        }
        stock
    }

    fn judged(stock: &HeightMap, map: &ModelMap, feature: &Feature, region: &Region) -> Judged {
        judge(stock, map, 0.05, THICK, &[Shape { id: 7, feature, region, stretch: None }]).remove(0)
    }

    /// Where a step asks for the stock to stand lower than the part, the
    /// stock down to that floor is no cut into the part, in the check and
    /// the picture alike, and nothing taken; deeper than the floor, or
    /// beside the cells asked, it is. If this fails, what the user typed
    /// away is told as a fault, or a cut past it is not.
    #[test]
    fn a_cut_to_the_floor_asked_is_none_into_the_part_and_one_past_it_is() {
        let (map, mut stock) = rebate_and_stock(31.0);
        let (nx, cell) = (stock.nx, stock.cell);
        let before = heights_over(&stock, &map);
        // A groove 1 mm into the higher step, from X 20 to 22.
        let groove: Vec<usize> = (0..stock.ny)
            .flat_map(|iy| (0..nx).map(move |ix| (ix, iy)))
            .filter(|&(ix, iy)| {
                let [x, y] = [(ix as f64 + 0.5) * cell, (iy as f64 + 0.5) * cell];
                (20.0..22.0).contains(&x) && (10.0..20.0).contains(&y)
            })
            .map(|(ix, iy)| iy * nx + ix)
            .collect();
        for &at in &groove {
            stock.z[at] = -9.0;
        }
        let checked = |stock: &HeightMap, asked: &[f32]| {
            let mut marked = 0;
            let (held, took) = check_part(stock, &map, 0.05, asked, Some(&before), None, |_, cut, _| marked += cut as usize);
            (held.cut_into, took, marked)
        };
        let (cut, took, marked) = checked(&stock, &[]);
        assert_eq!((cut.unwrap().most, took.unwrap().most), (1.0, 1.0));
        assert_eq!(marked, groove.len());
        // Asked down to 9.5 below the top over the groove: nothing.
        let mut asked = vec![f32::NAN; stock.z.len()];
        for &at in &groove {
            asked[at] = -9.5;
        }
        assert_eq!(checked(&stock, &asked), (None, None, 0));
        let (worst, kinds) = thinned(&stock, &[&map], &[], &[&asked], 0.05, 1);
        assert!(groove.iter().all(|&at| worst[at].is_nan() && kinds[at] == THIN_ON_PART));
        // Deeper than the floor asked: the half mm past it is a cut.
        for &at in &groove {
            stock.z[at] = -10.0;
        }
        let (cut, took, marked) = checked(&stock, &asked);
        assert_eq!((cut.unwrap().most, took.unwrap().most), (0.5, 0.5));
        assert_eq!(marked, groove.len());
        // Asked over half the groove only: the rest is a cut.
        for &at in &groove {
            stock.z[at] = -9.0;
            if (at % nx) as f64 * cell >= 21.0 {
                asked[at] = f32::NAN;
            }
        }
        let (cut, _, marked) = checked(&stock, &asked);
        assert_eq!(cut.unwrap().most, 1.0);
        assert!(marked > 0 && marked < groove.len(), "{marked}");
        // A cell asked for keeps the material left on it as it was.
        assert_eq!(as_asked(map.at(40, 30), -20.0).highest, map.at(40, 30).highest);
    }

    #[test]
    fn places_are_the_material_that_hangs_together_the_largest_first_with_the_count_of_all() {
        let (map, mut stock) = rebate_and_stock(31.0);
        let nx = stock.nx;
        // 15 squares of material 1 mm high on the higher step, k cells a side.
        for k in 1..=15usize {
            let (x0, y0) = (4 + (k % 5) * 11, 4 + (k / 5) * 15);
            for j in 0..k.min(9) {
                for i in 0..(k + 1) / 2 {
                    stock.z[(y0 + j) * nx + x0 + i] = -7.0;
                }
            }
        }
        let found = places(&stock, &map, 0.05);
        assert_eq!(found.count, 15);
        assert_eq!(found.largest.len(), MOST_PLACES);
        let cells: Vec<usize> = found.largest.iter().map(|p| p.cells).collect();
        assert!(cells.windows(2).all(|w| w[0] >= w[1]), "{cells:?}");
        assert_eq!(found.largest[0].most, 1.0);
        let all: usize = (1..=15usize).map(|k| k.min(9) * ((k + 1) / 2)).sum();
        assert_eq!(found.area, all as f64 * 0.25);
        // Nothing left, no place.
        assert_eq!(places(&rebate_and_stock(31.0).1, &map, 0.05), Places::default());
    }

    #[test]
    fn a_blind_hole_with_a_flat_bottom_and_one_with_a_point_are_judged_by_their_bottoms() {
        // The counterbore, its plate's top 8 below the surface: its hole's
        // floor at 2 above the bottom, round, 6 wide.
        let grid = grid(0.25, 60.0, 50.0);
        let map = ModelMap::new(&counterbore(false), &at([5.0, 5.0]), grid, THICK).unwrap();
        let hole = Region::new(crate::geom::fixtures::circle(25.0, 25.0, 3.0, 64));
        let flat = Feature {
            hole: Some(crate::project::HoleShape {
                diameter: 6.0,
                end: HoleEnd::Flat,
                angle: None,
                tip: None,
            }),
            // Its material begins at the counterbore's floor.
            top: Some(7.0),
            ..feature(FeatureKind::Area, 2.0)
        };
        let cut = cut_to_the_part(&map, -8.0);
        assert_eq!(judged(&cut, &map, &flat, &hole).verdict, Verdict::Cut);
        // The counterbore cut, its hole not: 5 mm of material stands in the hole.
        let mut stock = cut.clone();
        for z in stock.z.iter_mut() {
            *z = z.max(-11.0);
        }
        let h = judged(&stock, &map, &flat, &hole);
        assert_eq!((h.verdict, h.most), (Verdict::NotCut, Some(5.0)));
        // A hole ending in a point: its cone's cells.
        let cone = {
            let rim = crate::geom::fixtures::circle(0.0, 0.0, 3.0, 32);
            let plate = rect(-10.0, -10.0, 10.0, 10.0);
            let mut part = band(&plate, 10.0, &plate, 0.0);
            part.extend(cap_down(&plate, 0.0));
            // The top round the hole, and the cone down to a point at 7.
            part.extend((0..rim.len()).flat_map(|k| {
                let (p, q) = (rim[k], rim[(k + 1) % rim.len()]);
                [[[p[0], p[1], 10.0], [q[0], q[1], 10.0], [0.0, 0.0, 7.0]]]
            }));
            for side in [rect(-10.0, -10.0, 10.0, -3.0), rect(-10.0, 3.0, 10.0, 10.0), rect(-10.0, -3.0, -3.0, 3.0), rect(3.0, -3.0, 10.0, 3.0)] {
                part.extend(cap(&side, 10.0));
            }
            part
        };
        let map = ModelMap::new(&cone, &at([5.0, 5.0]), grid, THICK).unwrap();
        let point = Region::new(crate::geom::fixtures::circle(15.0, 15.0, 3.0, 64));
        let drilled = Feature {
            top: Some(10.0),
            ..feature(FeatureKind::Hole, 7.0)
        };
        let cut = judged(&cut_to_the_part(&map, -8.0), &map, &drilled, &point);
        assert_eq!(cut.verdict, Verdict::Cut, "{cut:?}");
        let mut flat_top = cut_to_the_part(&map, -8.0);
        flat_top.z.iter_mut().for_each(|z| *z = z.max(-8.0));
        let not = judged(&flat_top, &map, &drilled, &point);
        assert_eq!(not.verdict, Verdict::NotCut, "{not:?}");
        assert!(not.cells > 100);
    }

    #[test]
    fn a_bevel_cut_and_one_not_cut() {
        let grid = grid(0.25, 130.0, 80.0);
        let map = ModelMap::new(&sampler(), &at([0.0, 0.0]), grid, THICK).unwrap();
        // The bevel along y = 40, from 42 down to 40, from x = 80 to 120.
        let bevel = Region::new(rect(80.5, 40.0, 119.5, 42.0));
        let edge = Feature {
            top: Some(10.0),
            ..feature(FeatureKind::Edge, 8.0)
        };
        assert_eq!(judged(&cut_to_the_part(&map, 0.0), &map, &edge, &bevel).verdict, Verdict::Cut);
        // The plate's top left as it was over the bevel: up to 2 mm of material.
        let mut stock = cut_to_the_part(&map, 0.0);
        stock.z.iter_mut().for_each(|z| *z = z.max(-8.0));
        let not = judged(&stock, &map, &edge, &bevel);
        assert_eq!(not.verdict, Verdict::NotCut, "{not:?}");
        assert!(not.most.unwrap() > 1.5);
    }

    /// A plate 40 by 30 and 10 high with a square way through it, `side` mm
    /// a side, from (18, 13).
    fn plate_with_way(side: f64) -> Vec<Triangle> {
        let (x0, y0, x1, y1) = (18.0, 13.0, 18.0 + side, 13.0 + side);
        let mut part = Vec::new();
        for piece in [rect(0.0, 0.0, 40.0, y0), rect(0.0, y1, 40.0, 30.0), rect(0.0, y0, x0, y1), rect(x1, y0, 40.0, y1)] {
            part.extend(cap(&piece, 10.0));
            part.extend(cap_down(&piece, 0.0));
        }
        part
    }

    #[test]
    fn a_way_through_is_judged_by_the_material_beside_its_wall_and_a_narrow_one_by_its_own_cells() {
        let grid = grid(0.25, 50.0, 40.0);
        let map = ModelMap::new(&plate_with_way(6.0), &at([1.0, 1.0]), grid, THICK).unwrap();
        let way = Region::new(rect(19.0, 14.0, 25.0, 20.0));
        let through = feature(FeatureKind::Area, 0.0);
        // A groove round inside its wall, down to the bottom: free, though its slug stands.
        let mut stock = cut_to_the_part(&map, -8.0);
        for (ix, iy, cell) in map.cells() {
            let [x, y] = grid.centre(ix, iy);
            if cell.through && (x < 20.5 || x > 23.5 || y < 15.5 || y > 18.5) {
                stock.z[iy * stock.nx + ix] = -18.2;
            }
        }
        let free = judged(&stock, &map, &through, &way);
        assert_eq!(free.verdict, Verdict::Cut, "{free:?}");
        assert_eq!(free.wall.as_ref().unwrap().places, 0);
        // Not cut at all.
        let not = judged(&cut_to_the_part(&map, -8.0), &map, &through, &way);
        assert_eq!(not.verdict, Verdict::NotCut);
        // A way through 0.5 mm wide, two cells: by its own cells.
        let map = ModelMap::new(&plate_with_way(0.5), &at([1.0, 1.0]), grid, THICK).unwrap();
        let narrow = Region::new(rect(19.0, 14.0, 19.5, 14.5));
        let uncut = judged(&cut_to_the_part(&map, -8.0), &map, &through, &narrow);
        assert_eq!((uncut.verdict, uncut.wall), (Verdict::NotCut, None));
        assert_eq!(uncut.cells, 4);
        let mut drilled = cut_to_the_part(&map, -8.0);
        for (ix, iy, cell) in map.cells() {
            if cell.through {
                drilled.z[iy * drilled.nx + ix] = -18.0;
            }
        }
        assert_eq!(judged(&drilled, &map, &through, &narrow).verdict, Verdict::Cut);
    }

    #[test]
    fn a_small_window_held_by_a_tab_across_its_groove_to_its_slug_is_held() {
        // A window 9 by 9: a groove 3 wide round inside its wall, down to the
        // bottom, but for a tab 4 wide mid-side, 1 high; the slug stands.
        let grid = grid(0.25, 50.0, 40.0);
        let map = ModelMap::new(&plate_with_way(9.0), &at([1.0, 1.0]), grid, THICK).unwrap();
        let way = Region::new(rect(19.0, 14.0, 28.0, 23.0));
        let through = feature(FeatureKind::Area, 0.0);
        let mut stock = cut_to_the_part(&map, -8.0);
        let tab = |x: f64, y: f64| x < 22.0 && y > 16.5 && y < 20.5;
        for (ix, iy, cell) in map.cells() {
            let [x, y] = grid.centre(ix, iy);
            let groove = x < 22.0 || x > 25.0 || y < 17.0 || y > 20.0;
            if cell.through && groove {
                stock.z[iy * stock.nx + ix] = if tab(x, y) { -17.0 } else { -18.2 };
            }
        }
        let held = judged(&stock, &map, &through, &way);
        assert_eq!(held.verdict, Verdict::InPart, "{held:?}");
        let wall = held.wall.unwrap();
        assert_eq!(wall.places, 1, "{wall:?}");
        assert_eq!(wall.at.len(), 1);
        assert!((wall.standing - 1.0).abs() < 1e-4, "{wall:?}");
        assert_eq!(wall.length, 36.0);
    }

    /// A round plate of radius 20, 10 high, with a hole of radius `r` right
    /// through it, or, with `bore`, through the floor of a blind counterbore
    /// of radius 5 whose floor is 4 below the top.
    fn round_plate_with_hole(r: f64, bore: bool) -> Vec<Triangle> {
        use crate::geom::fixtures::circle;
        let (plate, wide, narrow) = (circle(0.0, 0.0, 20.0, 64), circle(0.0, 0.0, 5.0, 64), circle(0.0, 0.0, r, 64));
        let mut part = band(&plate, 10.0, &plate, 0.0);
        if bore {
            part.extend(band(&plate, 10.0, &wide, 10.0));
            part.extend(band(&wide, 10.0, &wide, 6.0));
            part.extend(band(&wide, 6.0, &narrow, 6.0));
            part.extend(band(&narrow, 6.0, &narrow, 0.0));
        } else {
            part.extend(band(&plate, 10.0, &narrow, 10.0));
            part.extend(band(&narrow, 10.0, &narrow, 0.0));
        }
        part.extend(inside_out(&band(&plate, 0.0, &narrow, 0.0)));
        part
    }

    /// A way through as it is judged: the hole of `part` placed at (5, 5) on
    /// cells of 0.1, its centre at (25, 25), with the stock untouched over it
    /// (at the part's top, 8 below the surface), and down to the bottom where
    /// `cut` says, by a point's distance from the centre.
    fn hole_judged(part: &[Triangle], shape: &Region, cut: impl Fn(f64) -> bool) -> Judged {
        let grid = grid(0.1, 50.0, 50.0);
        let map = ModelMap::new(part, &at([5.0, 5.0]), grid, THICK).unwrap();
        let mut stock = cut_to_the_part(&map, -8.0);
        for (ix, iy, cell) in map.cells() {
            let [x, y] = grid.centre(ix, iy);
            if cell.top.is_none() && cut((x - 25.0).hypot(y - 25.0)) {
                stock.z[iy * stock.nx + ix] = -18.2;
            }
        }
        judged(&stock, &map, &feature(FeatureKind::Area, 0.0), shape)
    }

    #[test]
    fn a_hole_right_through_a_counterbores_floor_untouched_is_not_cut_and_drilled_is_cut() {
        use crate::geom::fixtures::circle;
        let part = round_plate_with_hole(2.5, true);
        let hole = Region::new(circle(25.0, 25.0, 2.5, 64));
        let untouched = hole_judged(&part, &hole, |_| false);
        assert_eq!(untouched.verdict, Verdict::NotCut, "{untouched:?}");
        let drilled = hole_judged(&part, &hole, |_| true);
        assert_eq!(drilled.verdict, Verdict::Cut, "{drilled:?}");
        // Bored round inside by a bit of 1.5: a pin of material 2 wide stands
        // free in it. Its wall is free all round: the pin is a piece cut free,
        // which the list says on the step, and holds nothing.
        let pin = hole_judged(&part, &hole, |d| d > 1.0);
        assert_eq!(pin.verdict, Verdict::Cut, "{pin:?}");
    }

    #[test]
    fn round_holes_right_through_a_plate_untouched_are_not_cut_and_drilled_are_cut() {
        use crate::geom::fixtures::circle;
        for diameter in [2.0, 3.0, 4.0, 6.0, 8.0] {
            let r = diameter / 2.0;
            let part = round_plate_with_hole(r, false);
            let hole = Region::new(circle(25.0, 25.0, r, 64));
            let untouched = hole_judged(&part, &hole, |_| false);
            assert_eq!(untouched.verdict, Verdict::NotCut, "Ø{diameter}: {untouched:?}");
            let drilled = hole_judged(&part, &hole, |_| true);
            assert_eq!(drilled.verdict, Verdict::Cut, "Ø{diameter}: {drilled:?}");
        }
    }

    #[test]
    fn a_slot_3_wide_and_30_long_is_not_cut_in_part_or_cut_by_its_own_cells() {
        // A plate 40 by 30 at (1, 1) with a slot from (5, 13) to (35, 16).
        let grid = grid(0.1, 50.0, 40.0);
        let mut part = Vec::new();
        for piece in [rect(0.0, 0.0, 40.0, 13.0), rect(0.0, 16.0, 40.0, 30.0), rect(0.0, 13.0, 5.0, 16.0), rect(35.0, 13.0, 40.0, 16.0)] {
            part.extend(cap(&piece, 10.0));
            part.extend(cap_down(&piece, 0.0));
        }
        let map = ModelMap::new(&part, &at([1.0, 1.0]), grid, THICK).unwrap();
        let slot = Region::new(rect(6.0, 14.0, 36.0, 17.0));
        let way = feature(FeatureKind::Area, 0.0);
        let cut_to = |upto: f64| {
            let mut stock = cut_to_the_part(&map, -8.0);
            for (ix, iy, cell) in map.cells() {
                if cell.top.is_none() && grid.centre(ix, iy)[0] < upto {
                    stock.z[iy * stock.nx + ix] = -18.2;
                }
            }
            judged(&stock, &map, &way, &slot)
        };
        assert_eq!(cut_to(0.0).verdict, Verdict::NotCut, "{:?}", cut_to(0.0));
        assert_eq!(cut_to(21.0).verdict, Verdict::InPart, "{:?}", cut_to(21.0));
        assert_eq!(cut_to(50.0).verdict, Verdict::Cut, "{:?}", cut_to(50.0));
    }

    #[test]
    fn a_way_through_with_a_wide_part_and_a_narrow_slot_judges_the_slot_by_its_own_cells() {
        // A plate 50 by 30 at (1, 1) with a window 10 by 10 and a slot 2 wide
        // running 15 on from it.
        let grid = grid(0.1, 60.0, 40.0);
        let mut part = Vec::new();
        for piece in [
            rect(0.0, 0.0, 50.0, 8.0),
            rect(0.0, 18.0, 50.0, 30.0),
            rect(0.0, 8.0, 10.0, 18.0),
            rect(20.0, 8.0, 50.0, 12.0),
            rect(20.0, 14.0, 50.0, 18.0),
            rect(35.0, 12.0, 50.0, 14.0),
        ] {
            part.extend(cap(&piece, 10.0));
            part.extend(cap_down(&piece, 0.0));
        }
        let map = ModelMap::new(&part, &at([1.0, 1.0]), grid, THICK).unwrap();
        let ring: Vec<crate::geom::Point> = [[10.0, 8.0], [20.0, 8.0], [20.0, 12.0], [35.0, 12.0], [35.0, 14.0], [20.0, 14.0], [20.0, 18.0], [10.0, 18.0]]
            .iter()
            .map(|q| [q[0] + 1.0, q[1] + 1.0])
            .collect();
        let way = Region::new(ring);
        let through = feature(FeatureKind::Area, 0.0);
        let cut_to = |upto: f64| {
            let mut stock = cut_to_the_part(&map, -8.0);
            for (ix, iy, cell) in map.cells() {
                if cell.top.is_none() && grid.centre(ix, iy)[0] < upto {
                    stock.z[iy * stock.nx + ix] = -18.2;
                }
            }
            judged(&stock, &map, &through, &way)
        };
        // The window cleared and the slot not: in part; both: cut; neither: not cut.
        assert_eq!(cut_to(21.0).verdict, Verdict::InPart, "{:?}", cut_to(21.0));
        assert_eq!(cut_to(60.0).verdict, Verdict::Cut, "{:?}", cut_to(60.0));
        assert_eq!(cut_to(0.0).verdict, Verdict::NotCut, "{:?}", cut_to(0.0));
    }

    #[test]
    fn a_speck_or_a_sliver_beside_a_wall_holds_nothing() {
        let grid = grid(0.25, 60.0, 50.0);
        let map = ModelMap::new(&plain_plate(), &at([5.0, 5.0]), grid, THICK).unwrap();
        let outline = feature(FeatureKind::Outline, 0.0);
        let region = Region::new(rect(5.0, 5.0, 45.0, 35.0));
        let mut stock = cut_to_the_part(&map, -18.0);
        let nx = stock.nx;
        // A speck of 2 by 2 cells beside the right wall, and a sliver a cell
        // wide along the bottom wall, full height.
        for (ix, iy) in [(181, 60), (182, 60), (181, 61), (182, 61)] {
            stock.z[iy * nx + ix] = 0.0;
        }
        for ix in 20..180 {
            stock.z[18 * nx + ix] = 0.0;
        }
        let free = judged(&stock, &map, &outline, &region);
        assert_eq!((free.verdict, free.wall.as_ref().unwrap().places), (Verdict::Cut, 0), "{free:?}");
        // A strip as wide as the rim and more, joined to the material beyond: held.
        for iy in 0..18 {
            for ix in 60..80 {
                stock.z[iy * nx + ix] = 0.0;
            }
        }
        let held = judged(&stock, &map, &outline, &region);
        assert_eq!((held.verdict, held.wall.as_ref().unwrap().places), (Verdict::InPart, 1), "{held:?}");
    }

    #[test]
    fn a_small_pocket_or_a_bevel_cut_by_a_turning_bit_reads_as_cut_and_half_cut_as_in_part() {
        // A plate with a pocket 4 by 4 from (18, 13), cut with a bit of 3.175:
        // all but its four round corners. Its floor is 4 below the part's top.
        let grid = grid(0.05, 50.0, 40.0);
        let map = ModelMap::new(&plate_with([18.0, 13.0, 22.0, 17.0]), &at([1.0, 1.0]), grid, THICK).unwrap();
        // Its material begins at the part's top.
        let floor = Feature {
            top: Some(10.0),
            ..feature(FeatureKind::Area, 6.0)
        };
        let pocket = Region::new(rect(19.0, 14.0, 23.0, 18.0));
        let mut stock = cut_to_the_part(&map, -8.0);
        let r = 3.175 / 2.0;
        for (ix, iy, cell) in map.cells() {
            let [x, y] = grid.centre(ix, iy);
            // Where the bit's centre, kept r in from the walls, cannot reach: a corner.
            let (cx, cy) = (x.clamp(19.0 + r, 23.0 - r), y.clamp(14.0 + r, 18.0 - r));
            if cell.top == Some(-12.0) && (x - cx).hypot(y - cy) > r {
                stock.z[iy * stock.nx + ix] = -8.0;
            }
        }
        let cut = judged(&stock, &map, &floor, &pocket);
        assert_eq!((cut.verdict, cut.share_inside), (Verdict::Cut, None), "{cut:?}");
        assert!(cut.share > 0.02, "{cut:?}");
        // Untouched, not cut; cut over half its floor, in part.
        let mut untouched = cut_to_the_part(&map, -8.0);
        untouched.z.iter_mut().for_each(|z| *z = z.max(-8.0));
        assert_eq!(judged(&untouched, &map, &floor, &pocket).verdict, Verdict::NotCut);
        let mut half = cut_to_the_part(&map, -8.0);
        for (ix, iy, cell) in map.cells() {
            if cell.top == Some(-12.0) && grid.centre(ix, iy)[0] > 21.0 {
                half.z[iy * half.nx + ix] = -8.0;
            }
        }
        assert_eq!(judged(&half, &map, &floor, &pocket).verdict, Verdict::InPart);
        // A bevel 2 wide at 45 degrees round a pocket 16 by 14, its top at the
        // part's top and its foot 2 below, cut by a V-bit of 90 degrees whose
        // tip runs along the pocket's wall: the bit's turn leaves material at the
        // bevel's outer corners.
        let (px0, py0, px1, py1) = (12.0, 8.0, 28.0, 22.0);
        let mut part = plate_below(&rect(0.0, 0.0, 40.0, 30.0));
        part.extend(band(&rect(0.0, 0.0, 40.0, 30.0), 10.0, &rect(px0 - 2.0, py0 - 2.0, px1 + 2.0, py1 + 2.0), 10.0));
        part.extend(band(&rect(px0 - 2.0, py0 - 2.0, px1 + 2.0, py1 + 2.0), 10.0, &rect(px0, py0, px1, py1), 8.0));
        part.extend(band(&rect(px0, py0, px1, py1), 8.0, &rect(px0, py0, px1, py1), 4.0));
        part.extend(cap(&rect(px0, py0, px1, py1), 4.0));
        let map = ModelMap::new(&part, &at([1.0, 1.0]), grid, THICK).unwrap();
        let mut stock = cut_to_the_part(&map, -8.0);
        for (ix, iy, cell) in map.cells() {
            // The bevel's material stands until the V-bit takes it.
            if cell.sloped {
                stock.z[iy * stock.nx + ix] = -8.0;
            }
        }
        let bit = crate::sim::ToolProfile::v_bit(8.0, 0.0, 90.0);
        let corners = [[px0 + 1.0, py0 + 1.0], [px1 + 1.0, py0 + 1.0], [px1 + 1.0, py1 + 1.0], [px0 + 1.0, py1 + 1.0], [px0 + 1.0, py0 + 1.0]];
        for pair in corners.windows(2) {
            stock.cut(&bit, [pair[0][0], pair[0][1], -10.0], [pair[1][0], pair[1][1], -10.0]);
        }
        let bevel = Region::with_holes(
            rect(px0 - 1.0, py0 - 1.0, px1 + 3.0, py1 + 3.0),
            vec![crate::geom::fixtures::rect_cw(px0 + 1.0, py0 + 1.0, px1 + 1.0, py1 + 1.0)],
        );
        let edge = Feature {
            top: Some(10.0),
            ..feature(FeatureKind::Edge, 8.0)
        };
        let chamfered = judged(&stock, &map, &edge, &bevel);
        assert_eq!(chamfered.verdict, Verdict::Cut, "{chamfered:?}");
        assert!(chamfered.share > 0.0, "the corners: {chamfered:?}");
        // Not touched, not cut.
        let mut flat = cut_to_the_part(&map, -8.0);
        flat.z.iter_mut().for_each(|z| *z = z.max(-8.0));
        assert_eq!(judged(&flat, &map, &edge, &bevel).verdict, Verdict::NotCut);
        // A rounding of radius 3 round the same pocket, from the part's top
        // down to 3 below it, cut by a corner-rounding bit run along the
        // pocket's wall: its turn leaves material at the outer corners too.
        let grow = |d: f64| rect(px0 - d, py0 - d, px1 + d, py1 + d);
        let mut part = plate_below(&rect(0.0, 0.0, 40.0, 30.0));
        part.extend(band(&rect(0.0, 0.0, 40.0, 30.0), 10.0, &grow(3.0), 10.0));
        let steps = 12;
        for k in 0..steps {
            let (a, b) = ((k as f64 / steps as f64) * 90f64.to_radians(), ((k + 1) as f64 / steps as f64) * 90f64.to_radians());
            part.extend(band(&grow(3.0 - 3.0 * a.sin()), 7.0 + 3.0 * a.cos(), &grow(3.0 - 3.0 * b.sin()), 7.0 + 3.0 * b.cos()));
        }
        part.extend(band(&rect(px0, py0, px1, py1), 7.0, &rect(px0, py0, px1, py1), 4.0));
        part.extend(cap(&rect(px0, py0, px1, py1), 4.0));
        let map = ModelMap::new(&part, &at([1.0, 1.0]), grid, THICK).unwrap();
        let mut stock = cut_to_the_part(&map, -8.0);
        for (ix, iy, cell) in map.cells() {
            if cell.sloped {
                stock.z[iy * stock.nx + ix] = -8.0;
            }
        }
        let bit = crate::sim::ToolProfile::corner_round(7.0, 1.0, 3.0);
        let path = [[px0 + 1.5, py0 + 1.5], [px1 + 0.5, py0 + 1.5], [px1 + 0.5, py1 + 0.5], [px0 + 1.5, py1 + 0.5], [px0 + 1.5, py0 + 1.5]];
        for pair in path.windows(2) {
            stock.cut(&bit, [pair[0][0], pair[0][1], -11.0], [pair[1][0], pair[1][1], -11.0]);
        }
        let rounding = Region::with_holes(
            rect(px0 - 2.0, py0 - 2.0, px1 + 4.0, py1 + 4.0),
            vec![crate::geom::fixtures::rect_cw(px0 + 1.0, py0 + 1.0, px1 + 1.0, py1 + 1.0)],
        );
        let edge = Feature {
            top: Some(10.0),
            ..feature(FeatureKind::Edge, 7.0)
        };
        let rounded_off = judged(&stock, &map, &edge, &rounding);
        assert_eq!(rounded_off.verdict, Verdict::Cut, "{rounded_off:?}");
        assert!(rounded_off.share > 0.0, "the corners: {rounded_off:?}");
        let mut flat = cut_to_the_part(&map, -8.0);
        flat.z.iter_mut().for_each(|z| *z = z.max(-8.0));
        assert_eq!(judged(&flat, &map, &edge, &rounding).verdict, Verdict::NotCut);
    }

    #[test]
    fn an_outline_is_free_held_or_not_cut_by_the_material_beside_it_and_a_lifted_parts_bottom_is_its_lift() {
        let grid = grid(0.25, 60.0, 50.0);
        let outline = feature(FeatureKind::Outline, 2.0);
        let region = Region::new(rect(5.0, 5.0, 45.0, 35.0));
        for lift in [0.0, 2.0] {
            let map = ModelMap::new(&plain_plate(), &placed(Up::PlusZ, 0.0, [5.0, 5.0], lift), grid, THICK).unwrap();
            let bottom = map.bottom();
            // Round the part, down to its bottom, but for two strips across the groove.
            let mut stock = cut_to_the_part(&map, bottom);
            let nx = stock.nx;
            for iy in 0..stock.ny {
                let [_, y] = grid.centre(0, iy);
                for ix in 0..nx {
                    let [x, _] = grid.centre(ix, iy);
                    let strip = (x > 45.0 && x < 50.0 && y > 15.0 && y < 19.0) || (x < 5.0 && x > 1.0 && y > 20.0 && y < 22.0);
                    if strip {
                        stock.z[iy * nx + ix] = bottom + 1.0;
                    }
                }
            }
            let held = judged(&stock, &map, &outline, &region);
            assert_eq!(held.verdict, Verdict::InPart, "{lift}: {held:?}");
            let wall = held.wall.clone().unwrap();
            assert_eq!(wall.places, 2, "{lift}");
            // Two strips 4 and 2 wide, of the wall's 140 mm.
            assert!((wall.held - 6.0).abs() < 0.6, "{lift}: {wall:?}");
            assert_eq!(wall.length, 140.0, "{lift}");
            // All round, free; nowhere, not cut.
            assert_eq!(judged(&cut_to_the_part(&map, bottom), &map, &outline, &region).verdict, Verdict::Cut);
            assert_eq!(judged(&cut_to_the_part(&map, bottom + 1.0), &map, &outline, &region).verdict, Verdict::NotCut);
            // Below the bottom of a lifted part is as down as at it.
            assert_eq!(judged(&cut_to_the_part(&map, bottom - 1.0), &map, &outline, &region).verdict, Verdict::Cut);
        }
    }

    /// A plain plate 40 by 30 and 10 high, from its corner.
    fn plain_plate() -> Vec<Triangle> {
        let plate = rect(0.0, 0.0, 40.0, 30.0);
        let mut part = plate_below(&plate);
        part.extend(cap(&plate, 10.0));
        part
    }

    #[test]
    fn a_parts_outline_past_the_stocks_edge_is_judged_where_the_stock_is() {
        // The plate from x = 30 on a stock 50 wide: 20 mm of it past the edge.
        let grid = grid(0.25, 50.0, 40.0);
        let map = ModelMap::new(&plain_plate(), &at([30.0, 5.0]), grid, THICK).unwrap();
        let outline = feature(FeatureKind::Outline, 0.0);
        let region = Region::new(rect(30.0, 5.0, 70.0, 35.0));
        let free = judged(&cut_to_the_part(&map, -18.0), &map, &outline, &region);
        assert_eq!(free.verdict, Verdict::Cut);
        let length = free.wall.as_ref().unwrap().length;
        // Two sides of 20 and one of 30: what of its outline lies on the stock.
        assert_eq!(length, 70.0);
    }

    /// A plain edge, sharp, round a pocket's mouth and round the part's
    /// top: no cells of its own, none of the three, whether the pocket is
    /// cut or not, and never not cut; the pocket is judged by its own floor.
    /// A bevel on the same ring is judged by its cells, as before. If this
    /// fails, every sharp rim of a part reads as not cut until a chamfer no
    /// one asked for is run round it, or the check panics on an edge of no
    /// width.
    #[test]
    fn a_plain_edge_has_no_cells_and_is_never_not_cut() {
        use crate::project::{EdgeShape, Side};
        let grid = grid(0.25, 50.0, 40.0);
        let map = ModelMap::new(&plate_with([10.0, 8.0, 30.0, 22.0]), &at([1.0, 1.0]), grid, THICK).unwrap();
        let (pocket, outline) = (Region::new(rect(11.0, 9.0, 31.0, 23.0)), Region::new(rect(1.0, 1.0, 41.0, 31.0)));
        let edge = |side: Side, width: f64| Feature {
            top: Some(10.0),
            edge: Some(EdgeShape {
                side,
                width,
                angle: (width > 0.0).then_some(45.0),
                radius: None,
                along: None,
            }),
            ..feature(FeatureKind::Edge, 10.0 - width)
        };
        let mut untouched = cut_to_the_part(&map, -8.0);
        untouched.z.iter_mut().for_each(|z| *z = z.max(-8.0));
        let cut = cut_to_the_part(&map, -8.0);
        let mut uncut_stock = grid.block();
        uncut_stock.z.fill(0.0);
        for stock in [&untouched, &cut, &uncut_stock] {
            for (side, region) in [(Side::Inside, &pocket), (Side::Outside, &outline)] {
                let j = judged(stock, &map, &edge(side, 0.0), region);
                assert_eq!((j.verdict, j.cells, j.share, j.most, j.share_whole), (Verdict::NoCells, 0, 0.0, None, None), "{side:?}");
            }
        }
        let floor = Feature {
            top: Some(10.0),
            ..feature(FeatureKind::Area, 6.0)
        };
        assert_eq!(judged(&untouched, &map, &floor, &pocket).verdict, Verdict::NotCut);
        assert!(judged(&untouched, &map, &edge(Side::Inside, 1.0), &pocket).cells > 0);
    }

    /// An edge along part of its rim with no stretch to place, or none
    /// with a band, has no cells: never those of its whole ring. If this
    /// fails, the check judges a bevel along one side by every side of the
    /// part, and calls the sides no chamfer was asked for not cut.
    #[test]
    fn an_edge_along_part_of_a_rim_with_no_band_has_no_cells() {
        use crate::project::{Along, EdgeShape, Side};
        let grid = grid(0.25, 50.0, 40.0);
        let map = ModelMap::new(&plate_with([10.0, 8.0, 30.0, 22.0]), &at([1.0, 1.0]), grid, THICK).unwrap();
        let outline = Region::new(rect(1.0, 1.0, 41.0, 31.0));
        let edge = Feature {
            top: Some(10.0),
            edge: Some(EdgeShape { side: Side::Outside, width: 1.0, angle: Some(45.0), radius: None, along: Some(Along { from: 0.0, to: 1.0 }) }),
            ..feature(FeatureKind::Edge, 9.0)
        };
        let mut uncut = grid.block();
        uncut.z.fill(0.0);
        let j = judged(&uncut, &map, &edge, &outline);
        assert_eq!((j.verdict, j.cells), (Verdict::NoCells, 0));
        // With its stretch, along the lower side alone: its band's cells.
        let stretch = crate::edges::Stretch { points: vec![[1.0, 1.0], [41.0, 1.0]] };
        let with = judge(&uncut, &map, 0.05, THICK, &[Shape { id: 7, feature: &edge, region: &outline, stretch: Some(stretch) }]).remove(0);
        assert!(with.cells > 0 && with.cells < 40 * 4 * 4 + 8, "{}", with.cells);
    }

    #[test]
    fn a_shape_with_no_cell_of_its_own_is_none_of_the_three() {
        let (map, stock) = rebate_and_stock(31.0);
        let speck = Region::new(rect(10.1, 10.1, 10.2, 10.2));
        let none = judged(&stock, &map, &feature(FeatureKind::Area, 10.0), &speck);
        assert_eq!((none.verdict, none.cells, none.most), (Verdict::NoCells, 0, None));
        // Off the stock.
        let off = Region::new(rect(60.0, 10.0, 70.0, 20.0));
        assert_eq!(judged(&stock, &map, &feature(FeatureKind::Area, 10.0), &off).verdict, Verdict::NoCells);
        // A floor at a height the part does not have there.
        let wrong = Region::new(rect(10.0, 10.0, 20.0, 20.0));
        assert_eq!(judged(&stock, &map, &feature(FeatureKind::Area, 3.0), &wrong).verdict, Verdict::NoCells);
    }

    #[test]
    fn two_parts_laid_over_one_another_overlap_and_two_side_by_side_do_not() {
        let grid = grid(0.5, 100.0, 60.0);
        let a = ModelMap::new(&plain_plate(), &at([5.0, 5.0]), grid, THICK).unwrap();
        let b = ModelMap::new(&plain_plate(), &at([25.0, 20.0]), grid, THICK).unwrap();
        let c = ModelMap::new(&plain_plate(), &at([50.0, 5.0]), grid, THICK).unwrap();
        let found = overlaps(&[(1, &a), (2, &b), (3, &c)]);
        assert_eq!(found.len(), 2, "{found:?}");
        assert_eq!(found[0].models, [1, 2]);
        // 20 by 15 where the first two lie over one another.
        assert!((found[0].area - 300.0).abs() < 25.0, "{:?}", found[0]);
        assert!((found[0].at[0] - 35.0).abs() < 0.6 && (found[0].at[1] - 27.5).abs() < 0.6, "{:?}", found[0]);
        assert_eq!(found[1].models, [2, 3]);
        assert!(overlaps(&[(1, &a), (3, &c)]).is_empty());
    }

    #[test]
    fn of_cuts_in_a_block_one_by_a_tied_step_or_by_none_known_wins_over_a_deeper_drawn_one() {
        let (map, mut stock) = rebate_and_stock(31.0);
        let nx = stock.nx;
        let mut cut_by = vec![0u8; stock.z.len()];
        // In the block of cells 8 to 11: a drawn cut 3 deep beside a tied one 0.5 deep.
        stock.z[10 * nx + 9] = -11.0;
        cut_by[10 * nx + 9] = CUT_BY_DRAWN;
        stock.z[10 * nx + 10] = -8.5;
        cut_by[10 * nx + 10] = CUT_BY_TIED;
        let dx = nx.div_ceil(4);
        let (worst, kinds) = thinned(&stock, &[&map], &cut_by, &[], 0.05, 4);
        assert_eq!((worst[2 * dx + 2], kinds[2 * dx + 2]), (-0.5, THIN_ON_PART | THIN_TIED));
        // And one by no step known, the same.
        cut_by[10 * nx + 10] = 0;
        let (worst, kinds) = thinned(&stock, &[&map], &cut_by, &[], 0.05, 4);
        assert_eq!((worst[2 * dx + 2], kinds[2 * dx + 2]), (-0.5, THIN_ON_PART));
        // Made again over a region, the same.
        let last = thinned(&rebate_and_stock(31.0).1, &[&map], &[], &[], 0.05, 4);
        let again = rethinned(&stock, &[&map], &cut_by, &[], 0.05, 4, (&last.0, &last.1), Window { x0: 9, y0: 10, w: 2, h: 1 });
        assert_eq!((again.0[2 * dx + 2], again.1[2 * dx + 2]), (-0.5, THIN_ON_PART));
        // Two drawn cuts: the deeper.
        cut_by[10 * nx + 10] = CUT_BY_DRAWN;
        let (worst, _) = thinned(&stock, &[&map], &cut_by, &[], 0.05, 4);
        assert_eq!(worst[2 * dx + 2], -3.0);
    }

    /// How long the shapes of a part of 400 ways through take to judge: `cargo
    /// test --release -p inlay-core a_part_of_four_hundred_holes -- --ignored
    /// --nocapture`.
    #[test]
    #[ignore]
    fn a_part_of_four_hundred_holes_is_judged_in_a_time_that_is_printed() {
        let grid = Grid::of_stock(300.0, 200.0);
        let mut part = Vec::new();
        let mut shapes: Vec<(Feature, Region)> = vec![(feature(FeatureKind::Outline, 0.0), Region::new(rect(10.0, 10.0, 210.0, 110.0)))];
        for k in 0..400 {
            let (x, y) = (10.0 + 10.0 * (k % 20) as f64, 10.0 + 5.0 * (k / 20) as f64);
            let (hx, hy) = (x + 4.0, y + 1.5);
            for piece in [rect(x, y, x + 10.0, hy), rect(x, hy + 2.0, x + 10.0, y + 5.0), rect(x, hy, hx, hy + 2.0), rect(hx + 2.0, hy, x + 10.0, hy + 2.0)] {
                part.extend(cap(&piece, 10.0));
            }
            shapes.push((feature(FeatureKind::Area, 0.0), Region::new(rect(hx, hy, hx + 2.0, hy + 2.0))));
        }
        let map = ModelMap::new(&part, &at([10.0, 10.0]), grid, THICK).unwrap();
        let stock = cut_to_the_part(&map, -18.0);
        let shapes: Vec<Shape> = shapes.iter().enumerate().map(|(k, (feature, region))| Shape { id: k as u32, feature, region, stretch: None }).collect();
        let start = std::time::Instant::now();
        let judged = judge(&stock, &map, 0.05, THICK, &shapes);
        println!("{} shapes judged on {} by {} cells: {:?}", judged.len(), grid.nx, grid.ny, start.elapsed());
        let start = std::time::Instant::now();
        let found = places(&stock, &map, 0.05);
        println!("places: {:?}, {} of them", start.elapsed(), found.count);
        assert!(judged[1..].iter().all(|j| j.verdict == Verdict::Cut), "{:?}", judged.iter().find(|j| j.verdict != Verdict::Cut));
    }

    /// How long the shapes of a round part of 5,000 points with 50 round
    /// pockets take to judge on a full board, the mask of its outline alone,
    /// and the search beside its wall: `cargo test --release -p inlay-core
    /// a_part_of_five_thousand_points -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn a_part_of_five_thousand_points_and_fifty_shapes_is_judged_in_a_time_that_is_printed() {
        use crate::geom::fixtures::circle;
        let grid = Grid::of_stock(300.0, 200.0);
        let rim = circle(95.0, 95.0, 90.0, 5000);
        let mut part = band(&rim, 10.0, &rim, 0.0);
        part.extend(cap(&rim, 10.0));
        part.extend(cap_down(&rim, 0.0));
        let map = ModelMap::new(&part, &at([5.0, 5.0]), grid, THICK).unwrap();
        let mut stock = cut_to_the_part(&map, -18.0);
        // Four tabs, where two strips across the board meet its wall.
        for iy in 0..grid.ny {
            for ix in 0..grid.nx {
                let [x, y] = grid.centre(ix, iy);
                if map.at(ix, iy).top.is_none() && ((y - 95.0).abs() < 2.0 || (x - 95.0).abs() < 2.0) {
                    stock.z[iy * stock.nx + ix] = -17.0;
                }
            }
        }
        let outline = (feature(FeatureKind::Outline, 0.0), Region::new(circle(95.0, 95.0, 90.0, 5000)));
        let mut shapes = vec![outline];
        for k in 0..50 {
            let (x, y) = (40.0 + 12.0 * (k % 10) as f64, 60.0 + 16.0 * (k / 10) as f64);
            shapes.push((feature(FeatureKind::Area, 6.0), Region::new(circle(x, y, 4.0, 100))));
        }
        let shapes: Vec<Shape> = shapes.iter().enumerate().map(|(k, (feature, region))| Shape { id: k as u32, feature, region, stretch: None }).collect();
        let start = std::time::Instant::now();
        let mask = region_mask(shapes[0].region, grid);
        println!("the outline's mask, {} cells: {:?}", mask.map_or(0, |m| m.1.len()), start.elapsed());
        let start = std::time::Instant::now();
        let beside = Beside::of(&map);
        println!("what lies beside the part, {} cells: {:?}", beside.near.len(), start.elapsed());
        let start = std::time::Instant::now();
        let judged = judge(&stock, &map, 0.05, THICK, &shapes);
        println!("{} shapes judged on {} by {} cells: {:?}", judged.len(), grid.nx, grid.ny, start.elapsed());
        assert_eq!(judged[0].wall.as_ref().unwrap().places, 4, "{:?}", judged[0]);
    }

    #[test]
    fn a_wall_that_falls_between_two_cells_gives_nothing() {
        // The part's riser at 31, between the centres at 30.75 and 31.25:
        // the stock's anywhere between them, or a cell to either side.
        for wall in [30.6, 30.8, 31.0, 31.2, 31.4] {
            let (map, stock) = rebate_and_stock(wall);
            assert_eq!(compare(&stock, &map, 0.05), Some(Compared::default()), "{wall}");
        }
        // Two cells off, material is left on the lower step and cut into the higher.
        let (map, stock) = rebate_and_stock(31.8);
        let left = compare(&stock, &map, 0.05).unwrap().left.unwrap();
        assert_eq!((left.most, left.at[0]), (4.0, 31.75));
        let (map, stock) = rebate_and_stock(30.2);
        let cut = compare(&stock, &map, 0.05).unwrap().cut_into.unwrap();
        assert_eq!((cut.most, cut.at[0]), (4.0, 30.25));
        // A stock on another grid is not compared.
        assert_eq!(compare(&HeightMap::on(0.25, 200, 160), &map, 0.05), None);
    }

    #[test]
    fn the_thinned_difference_takes_the_worst_of_a_block_and_a_cut_into_wins() {
        let (map, mut stock) = rebate_and_stock(31.0);
        let nx = stock.nx;
        // In the block of cells 8 to 11 each way: material left 1 and 0.5 high,
        // and a cut 1 deep by a tied step; in the next, material left alone.
        stock.z[10 * nx + 10] = -7.0;
        stock.z[10 * nx + 9] = -7.5;
        stock.z[11 * nx + 11] = -9.0;
        stock.z[10 * nx + 13] = -7.5;
        stock.z[10 * nx + 14] = -6.0;
        let mut cut_by = vec![0u8; stock.z.len()];
        cut_by[11 * nx + 11] = CUT_BY_TIED;
        let (worst, kinds) = thinned(&stock, &[&map], &cut_by, &[], 0.05, 4);
        let dx = nx.div_ceil(4);
        assert_eq!(worst.len(), dx * stock.ny.div_ceil(4));
        assert_eq!((worst[2 * dx + 2], kinds[2 * dx + 2]), (-1.0, THIN_ON_PART | THIN_TIED));
        assert_eq!((worst[2 * dx + 3], kinds[2 * dx + 3]), (2.0, THIN_ON_PART));
        // On the part with nothing said; and off it.
        assert!(worst[4 * dx + 4].is_nan());
        assert_eq!(kinds[4 * dx + 4], THIN_ON_PART);
        assert!(worst[dx - 1].is_nan());
        assert_eq!(kinds[dx - 1], 0);
        // A cut whose step is not known; and a drawn step's.
        let (_, kinds) = thinned(&stock, &[&map], &[], &[], 0.05, 4);
        assert_eq!(kinds[2 * dx + 2], THIN_ON_PART);
        cut_by[11 * nx + 11] = CUT_BY_DRAWN;
        let (_, kinds) = thinned(&stock, &[&map], &cut_by, &[], 0.05, 4);
        assert_eq!(kinds[2 * dx + 2], THIN_ON_PART | THIN_DRAWN);
        // Under the smallest difference said, nothing.
        let (worst, _) = thinned(&stock, &[&map], &cut_by, &[], 2.5, 4);
        assert!(worst.iter().all(|d| d.is_nan()));
    }

    #[test]
    fn a_difference_of_the_setting_is_said_and_one_just_under_it_is_not() {
        let (map, mut stock) = rebate_and_stock(31.0);
        let nx = stock.nx;
        let before = heights_over(&stock, &map);
        // A level cell of the higher step, its nine at -8.
        stock.z[30 * nx + 40] = -8.05;
        stock.z[30 * nx + 41] = -8.0499;
        let cut = compare(&stock, &map, 0.05).unwrap().cut_into.unwrap();
        assert_eq!((cut.cells, cut.most, cut.at), (1, 0.05, [20.25, 15.25]));
        let took = cut_since(&before, &stock, &map, 0.05, |_| {}).unwrap();
        assert_eq!((took.cells, took.most), (1, 0.05));
        // And material left the same.
        let (map, mut stock) = rebate_and_stock(31.0);
        stock.z[30 * nx + 40] = -7.95;
        stock.z[30 * nx + 41] = -7.9501;
        let left = compare(&stock, &map, 0.05).unwrap().left.unwrap();
        assert_eq!((left.cells, left.most), (1, 0.05));
    }

    #[test]
    fn nothing_is_cut_into_a_part_below_its_bottom() {
        // The rebate stands on the stock's bottom, 18 below its top, and
        // lifted 2 its bottom is 16 below.
        let grid = grid(0.5, 50.0, 40.0);
        for (lift, bottom) in [(0.0, -18.0), (2.0, -16.0)] {
            let map = ModelMap::new(&rebate(), &placed(Up::PlusZ, 0.0, [1.0, 1.0], lift), grid, THICK).unwrap();
            assert_eq!(map.bottom(), bottom);
            let mut stock = grid.block();
            let top = -8.0 + lift as f32;
            stock.z.fill(top);
            let before = heights_over(&stock, &map);
            stock.z[30 * stock.nx + 40] = -18.2;
            let cut = cut_since(&before, &stock, &map, 0.05, |_| {}).unwrap();
            assert!((cut.most - (top - bottom) as f64).abs() < 1e-4, "{lift}: {cut:?}");
        }
    }

    #[test]
    fn the_thinned_difference_made_again_over_a_region_is_the_one_made_whole() {
        let (map, mut stock) = rebate_and_stock(31.0);
        let lifted = ModelMap::new(&rebate(), &placed(Up::PlusZ, 0.0, [5.0, 3.0], 1.0), map.grid(), THICK).unwrap();
        let parts = [&map, &lifted];
        let nx = stock.nx;
        let mut cut_by = vec![0u8; stock.z.len()];
        let last = thinned(&stock, &parts, &cut_by, &[], 0.05, 3);
        // Cuts and material within a region that does not fall on whole blocks.
        let region = Window { x0: 7, y0: 11, w: 23, h: 9 };
        for iy in region.y0..region.y0 + region.h {
            for ix in region.x0..region.x0 + region.w {
                stock.z[iy * nx + ix] += if (ix + iy) % 3 == 0 { -1.5 } else { 0.7 };
                cut_by[iy * nx + ix] = if ix % 2 == 0 { CUT_BY_TIED } else { CUT_BY_DRAWN };
            }
        }
        let whole = thinned(&stock, &parts, &cut_by, &[], 0.05, 3);
        let again = rethinned(&stock, &parts, &cut_by, &[], 0.05, 3, (&last.0, &last.1), region);
        let same = |a: &[f32], b: &[f32]| a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits());
        assert!(same(&again.0, &whole.0));
        assert_eq!(again.1, whole.1);
    }

    #[test]
    fn two_parts_over_one_cell_give_the_worse_of_the_two() {
        // The rebate as cut, and the same lifted 2: the stock is 2 into the second.
        let (map, stock) = rebate_and_stock(31.0);
        let lifted = ModelMap::new(&rebate(), &placed(Up::PlusZ, 0.0, [1.0, 1.0], 2.0), map.grid(), THICK).unwrap();
        let (alone, _) = thinned(&stock, &[&map], &[], &[], 0.05, 4);
        let (both, kinds) = thinned(&stock, &[&map, &lifted], &[], &[], 0.05, 4);
        let dx = stock.nx.div_ceil(4);
        assert!(alone[5 * dx + 5].is_nan());
        assert_eq!((both[5 * dx + 5], kinds[5 * dx + 5]), (-2.0, THIN_ON_PART));
        let (other_way, _) = thinned(&stock, &[&lifted, &map], &[], &[], 0.05, 4);
        assert_eq!(other_way[5 * dx + 5], -2.0);
    }

    #[test]
    fn what_a_step_cut_into_a_part_is_only_what_it_lowered_itself() {
        let (map, mut stock) = rebate_and_stock(30.2);
        let before = heights_over(&stock, &map);
        // Cut into before the step: not this step's.
        assert_eq!(cut_since(&before, &stock, &map, 0.05, |_| panic!("nothing is marked")), None);
        let nx = stock.nx;
        stock.z[20 * nx + 20] = -9.5;
        let mut marked = Vec::new();
        let cut = cut_since(&before, &stock, &map, 0.05, |cell| marked.push(cell)).unwrap();
        assert_eq!((cut.most, cut.at, cut.cells), (1.5, [10.25, 10.25], 1));
        assert_eq!(marked, [20 * nx + 20]);
    }

    #[test]
    fn level_and_sloped_are_told_on_a_floor_a_drafted_wall_and_a_bevel() {
        let map = ModelMap::new(&sampler(), &at([0.0, 0.0]), grid(0.13, 130.0, 80.0), THICK).unwrap();
        for (x, y, what) in [(20.0, 15.0, "the pocket's floor"), (2.0, 2.0, "the plate's top"), (64.5, 20.0, "the counterbore's floor"), (100.0, 50.0, "the top beside the bevel"), (20.0, 55.0, "the drafted pocket's floor")] {
            assert!(!cell_at(&map, x, y).sloped, "{what}");
        }
        // The drafted wall falls 4 as it comes in 1, from 10 at x = 10;
        // the bevel rises 1 as it goes in 1, from 8 at y = 40.
        let cell = map.grid().cell;
        let centre = |v: f64| ((v / cell).floor() + 0.5) * cell;
        let wall = cell_at(&map, 10.5, 55.0);
        assert!(wall.sloped);
        assert!((wall.top.unwrap() as f64 - (10.0 - 4.0 * (centre(10.5) - 10.0) - THICK)).abs() < 1e-4);
        let bevel = cell_at(&map, 100.0, 41.0);
        assert!(bevel.sloped);
        assert!((bevel.top.unwrap() as f64 - (8.0 + (centre(41.0) - 40.0) - THICK)).abs() < 1e-4);
        // A fillet's facet is sloped too, and nothing is either off the part.
        let fillet = ModelMap::new(&pocket_with_fillet(), &at([0.0, 0.0]), grid(0.13, 50.0, 40.0), THICK).unwrap();
        assert!(cell_at(&fillet, 11.0, 15.0).sloped);
        assert!(!cell_at(&fillet, 20.0, 15.0).sloped);
        assert!(!cell_at(&map, 100.0, 15.0).sloped);
    }

    #[test]
    fn the_ways_through_are_a_window_and_a_round_hole_and_not_a_blind_pocket() {
        let grid = grid(0.13, 130.0, 80.0);
        let area = |part: &[Triangle], at: [f64; 2]| {
            let map = ModelMap::new(part, &self::at(at), grid, THICK).unwrap();
            let cells = map.cells().filter(|(_, _, c)| c.through).count();
            assert!(map.cells().all(|(_, _, c)| !c.through || c.top.is_none()));
            (map, cells as f64 * grid.cell * grid.cell)
        };
        let near = |got: f64, want: f64| (got - want).abs() <= 0.03 * want;
        // A hole of radius 3 right through a counterbore, in 64 straight sides.
        let sided = 32.0 * 9.0 * (std::f64::consts::TAU / 64.0).sin();
        let (map, through) = area(&counterbore(true), [0.0, 0.0]);
        assert!(near(through, sided), "{through} of {sided}");
        assert!(cell_at(&map, 20.0, 20.0).through);
        // Beside a way through nothing is the lowest.
        assert_eq!(cell_at(&map, 23.05, 20.0).lowest, None);
        assert_eq!(
            cell_at(&map, 22.95, 20.0),
            Cell { highest: Some(-11.0), through: true, ..Cell::OFF },
            "in the hole, beside its wall"
        );
        assert!(cell_at(&map, 23.5, 20.0).lowest.is_some());
        // A window of 16 by 14 through a frame; and the sampler, whose only
        // way through is its window.
        assert!(near(area(&window(), [0.0, 0.0]).1, 16.0 * 14.0));
        assert!(near(area(&sampler(), [2.0, 2.0]).1, 16.0 * 14.0));
        // A blind pocket, a blind hole and a step open to the side are none.
        for part in [plate_with_pocket(), counterbore(false), rebate()] {
            assert_eq!(area(&part, [1.0, 1.0]).1, 0.0);
        }
        // A slot through the part is one where it is closed and none where
        // it is open to the side.
        let around = [[0.0, 0.0, 30.0, 30.0], [30.0, 0.0, 40.0, 12.0], [30.0, 18.0, 40.0, 30.0]];
        assert_eq!(area(&stepped(&around, &[]), [1.0, 1.0]).1, 0.0);
        let mut closed = around.to_vec();
        closed.push([38.0, 12.0, 40.0, 18.0]);
        assert!(near(area(&stepped(&closed, &[]), [1.0, 1.0]).1, 8.0 * 6.0));
    }

    #[test]
    fn the_key_changes_with_each_thing_it_hangs_on_and_with_nothing_else() {
        let (part, grid) = (at([3.0, 4.0]), grid(0.13, 130.0, 80.0));
        let key = map_key(&part, grid, THICK);
        assert_eq!(ModelMap::new(&plate_with_pocket(), &part, grid, THICK).unwrap().key(), key);
        let same = [
            PlacedModel { id: 9, ..part.clone() },
            PlacedModel { name: "other.step".into(), ..part.clone() },
            PlacedModel { size: [1.0, 2.0, 3.0], ..part.clone() },
            PlacedModel { turn: -0.0, ..part.clone() },
        ];
        for other in same {
            assert_eq!(map_key(&other, grid, THICK), key, "{other:?}");
        }
        let mut keys = vec![key];
        for other in [
            PlacedModel { fingerprint: "f".repeat(64), ..part.clone() },
            PlacedModel { body: Some(0), ..part.clone() },
            PlacedModel { body: Some(1), ..part.clone() },
            PlacedModel { up: Up::MinusY, ..part.clone() },
            PlacedModel { turn: 1e-9, ..part.clone() },
            PlacedModel { at: [3.0 + 1e-9, 4.0], ..part.clone() },
            PlacedModel { at: [3.0, 4.0 + 1e-9], ..part.clone() },
            PlacedModel { lift: 0.5, ..part.clone() },
        ] {
            keys.push(map_key(&other, grid, THICK));
        }
        keys.push(map_key(&part, Grid { cell: 0.14, ..grid }, THICK));
        keys.push(map_key(&part, Grid { nx: grid.nx + 1, ..grid }, THICK));
        keys.push(map_key(&part, Grid { ny: grid.ny + 1, ..grid }, THICK));
        keys.push(map_key(&part, grid, THICK + 1e-9));
        let mut unique = keys.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), keys.len(), "{keys:#?}");
        for side in Up::ALL {
            assert!(map_key(&PlacedModel { up: side, ..part.clone() }, grid, THICK).contains(match side {
                Up::PlusZ => "|+z|",
                Up::MinusZ => "|-z|",
                Up::PlusY => "|+y|",
                Up::MinusY => "|-y|",
                Up::PlusX => "|+x|",
                Up::MinusX => "|-x|",
            }));
        }
    }

    #[test]
    fn the_maps_kept_are_found_by_key_and_held_while_wanted() {
        let grid = grid(0.5, 100.0, 100.0);
        let map = |x: f64| ModelMap::new(&plate_with_pocket(), &at([x, 1.0]), grid, THICK).unwrap();
        let key = |x: f64| map_key(&at([x, 1.0]), grid, THICK);
        let mut maps = Maps::default();
        assert!(maps.is_empty() && maps.get("anything").is_none());
        maps.keep(map(1.0)).unwrap();
        maps.keep(map(1.0)).unwrap();
        assert_eq!(maps.len(), 1, "kept once for its key");
        assert!(maps.find(&at([1.0, 1.0]), grid, THICK).is_some());
        assert!(maps.find(&at([2.0, 1.0]), grid, THICK).is_none());
        assert!(maps.find(&at([1.0, 1.0]), grid, THICK + 1.0).is_none());
        // There is no bound on how many, only on the bytes.
        for i in 0..20 {
            maps.keep(map(2.0 + i as f64)).unwrap();
        }
        assert_eq!(maps.len(), 21);
        assert_eq!(Maps::MOST_BYTES, 256 * 1024 * 1024);
        // What is not kept: those of keys among them that have no map yet.
        let keys = [key(1.0), key(50.0)];
        assert_eq!(maps.lacking(&keys), [&key(50.0)]);
    }

    /// A square of `side` cells of 1 mm at (x, 0): 13 bytes to a cell.
    fn square_map(x: f64, side: f64) -> ModelMap {
        let grid = grid(1.0, 100.0, 100.0);
        let plate = rect(0.0, 0.0, side - 0.5, side - 0.5);
        let mut part = cap(&plate, 10.0);
        part.extend(cap_down(&plate, 0.0));
        ModelMap::new(&part, &at([x + 0.5, 0.5]), grid, THICK).unwrap()
    }

    fn square_key(x: f64) -> String {
        map_key(&at([x + 0.5, 0.5]), grid(1.0, 100.0, 100.0), THICK)
    }

    #[test]
    fn the_maps_not_wanted_go_the_one_used_longest_ago_first() {
        assert_eq!(square_map(0.0, 4.0).bytes(), 208);
        // Up to 1000 bytes: four squares of 208 fit, a fifth does not.
        let mut maps = Maps::bounded(1000);
        for x in 0..4 {
            maps.keep(square_map(x as f64, 4.0)).unwrap();
        }
        assert_eq!(maps.len(), 4, "832 bytes");
        // Looked up, the first is used last: the second goes.
        assert!(maps.get(&square_key(0.0)).is_some());
        maps.keep(square_map(4.0, 4.0)).unwrap();
        let kept = |maps: &Maps| -> Vec<bool> { (0..=5).map(|x| maps.get(&square_key(x as f64)).is_some()).collect() };
        assert_eq!(kept(&maps), [true, false, true, true, true, false]);
        // A map larger than the bound alone is not kept.
        assert!(maps.keep(square_map(10.0, 10.0)).is_err());
    }

    #[test]
    fn the_maps_a_project_needs_are_never_let_go_for_one_another() {
        // The reviewer's case: the store holds X, oldest, and others of
        // another project; the project needs X and a new Y.
        let mut maps = Maps::bounded(1000);
        for x in 0..4 {
            maps.keep(square_map(x as f64, 4.0)).unwrap();
        }
        maps.want([square_key(0.0), square_key(9.0)]);
        assert_eq!(maps.lacking(&[square_key(0.0), square_key(9.0)]), [&square_key(9.0)]);
        maps.keep(square_map(9.0, 4.0)).unwrap();
        assert!(maps.get(&square_key(0.0)).is_some(), "X is held");
        assert!(maps.get(&square_key(9.0)).is_some());
        assert_eq!(maps.len(), 4, "one of the others went");
        // Wanted maps that come to more than the bound together: the one
        // that does not fit has no room, and says so.
        let wanted: Vec<String> = (10..15).map(|x| square_key(x as f64)).collect();
        maps.want(wanted.clone());
        for x in 10..14 {
            maps.keep(square_map(x as f64, 4.0)).unwrap();
        }
        let refused = maps.keep(square_map(14.0, 4.0)).unwrap_err();
        assert_eq!(refused, "the maps of the project's parts would take more than 256 MB together");
        assert_eq!(maps.why_none(&square_key(14.0)), Some(Unchecked::NoRoom));
        assert!(maps.lacking(&wanted).is_empty(), "it is not asked for again while it has no room");
        assert!((10..14).all(|x| maps.get(&square_key(x as f64)).is_some()));
        // Others wanted, it may be tried again.
        maps.want([square_key(14.0)]);
        assert_eq!(maps.why_none(&square_key(14.0)), None);
        maps.keep(square_map(14.0, 4.0)).unwrap();
    }

    #[test]
    fn a_map_that_cannot_be_made_is_remembered_with_why() {
        let mut maps = Maps::default();
        assert_eq!(maps.why_none("k"), None);
        maps.refuse("k".into(), "part \"x.step\": a corner of its triangles is not a number, so it has no map".into());
        assert_eq!(
            maps.why_none("k"),
            Some(Unchecked::NoMap("part \"x.step\": a corner of its triangles is not a number, so it has no map".into()))
        );
        maps.want(["k".to_string()]);
        assert!(maps.lacking(&["k".to_string()]).is_empty());
    }

    #[test]
    fn the_grid_is_the_one_the_list_of_steps_is_simulated_on() {
        for (width, height) in [(0.3, 0.3), (40.0, 30.0), (123.456, 78.9), (250.0, 180.0), (600.0, 400.0), (1_000.0, 1_000.0), (2_000.0, 30.0)] {
            let grid = Grid::of_stock(width, height);
            let stock = HeightMap::new(width, height, grid.cell);
            assert!(grid.fits(&stock), "{width} by {height}: {grid:?}");
            assert!(!Grid { nx: grid.nx + 1, ..grid }.fits(&stock));
        }
        let project: Project = serde_json::from_str(
            r#"{"id": "p", "name": "p", "base": {"thickness": 18},
                "design": {"sourceName": "d.svg", "width": 125, "height": 90, "scale": 2, "regions": []}}"#,
        )
        .unwrap();
        let grid = Grid::of(&project).unwrap();
        assert_eq!(grid, Grid::of_stock(250.0, 180.0));
        let timeline = crate::timeline::timeline(&project).unwrap();
        assert_eq!(timeline.simulated_cell, grid.cell);
        assert!(Grid::of(&Project { design: None, ..project }).is_none());
        assert_eq!(Grid::of_stock(250.0, 180.0).centre(0, 2), [0.075, 0.375]);
    }

    /// A square from (`x0`, `y0`) to (`x1`, `y1`) at height `z`, facing up.
    fn square(x0: f64, y0: f64, x1: f64, y1: f64, z: f64) -> Vec<Triangle> {
        cap(&rect(x0, y0, x1, y1), z)
    }

    #[test]
    fn a_part_with_a_corner_that_is_not_a_number_has_no_map() {
        let grid = grid(1.0, 10.0, 10.0);
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let mut part = square(0.3, 0.3, 6.3, 6.3, 2.0);
            part.push([[bad, 1.0, 5.0], [2.0, 2.0, 5.0], [3.0, 1.0, 5.0]]);
            let said = ModelMap::new(&part, &at([0.0, 0.0]), grid, 10.0).unwrap_err();
            assert_eq!(said, "part \"part.step\": a corner of its triangles is not a number, so it has no map");
        }
        // Without it, the square is there.
        let map = ModelMap::new(&square(0.3, 0.3, 6.3, 6.3, 2.0), &at([0.0, 0.0]), grid, 10.0).unwrap();
        assert_eq!(map.cells().filter(|(_, _, c)| c.top.is_some()).count(), 36);
    }

    #[test]
    fn a_part_placed_as_the_project_would_refuse_has_no_map_nor_key() {
        let (grid, part) = (grid(1.0, 10.0, 10.0), square(0.0, 0.0, 6.0, 6.0, 2.0));
        let good = at([1.0, 1.0]);
        for bad in [
            PlacedModel { turn: f64::NAN, ..good.clone() },
            PlacedModel { turn: 400.0, ..good.clone() },
            PlacedModel { at: [f64::NAN, 1.0], ..good.clone() },
            PlacedModel { at: [1.0, f64::INFINITY], ..good.clone() },
            PlacedModel { lift: f64::NAN, ..good.clone() },
            PlacedModel { lift: -1.0, ..good.clone() },
            PlacedModel { fingerprint: "no".into(), ..good.clone() },
        ] {
            let said = ModelMap::new(&part, &bad, grid, THICK).unwrap_err();
            assert!(said.starts_with("part \"part.step\": it"), "{said}");
            assert_eq!(valid_key(&bad, grid, THICK).unwrap_err(), said);
        }
        assert_eq!(valid_key(&good, grid, THICK).unwrap(), map_key(&good, grid, THICK));
    }

    #[test]
    fn a_height_that_is_not_a_number_is_never_held() {
        // Beside a good square at 2, from x = 6: a triangle over the stock
        // whose plane's numbers overflow, so that its height is not a
        // number, and one so high that its heights are past what single
        // precision holds.
        let grid = grid(1.0, 10.0, 10.0);
        let overflows: Triangle = [[0.0, 0.0, 0.0], [1e200, 1e200, 1e200], [-1e200, 1e200, 1e200]];
        let too_high: Triangle = [[0.0, 0.0, 1e40], [1e40, 0.0, 2e40], [0.0, 1e40, 1e40]];
        for absurd in [vec![overflows], vec![too_high], vec![overflows, too_high]] {
            let mut part = absurd.clone();
            part.extend(square(6.0, 0.0, 10.0, 4.0, 2.0));
            let map = ModelMap::of_placed(&part, grid, 10.0, String::new());
            assert_eq!(map.window(), Window { x0: 0, y0: 0, w: 10, h: 10 });
            for (ix, iy, c) in map.cells() {
                let on = ix >= 6 && iy < 4;
                assert_eq!(c.top, on.then_some(-8.0), "({ix}, {iy}) of {absurd:?}");
                assert!(!c.sloped, "({ix}, {iy}) of {absurd:?}");
            }
            assert!(map.top.iter().chain(&map.highest).chain(&map.lowest).all(|z| z.is_nan() || z.is_finite()));
        }
    }

    #[test]
    fn a_centre_on_an_edge_split_by_a_neighbours_corner_is_on_the_part() {
        // A square face of two halves on its diagonal from (0, 0) to (10,
        // 10): the lower one triangle, the upper two, which meet at (5, 5)
        // on the first's long edge. With cells of 0.5 and the corners on
        // the half millimetre the diagonal runs through cell centres. Level,
        // and tilted, at many places on the stock.
        let face = |z: &dyn Fn(f64, f64) -> f64| -> Vec<Triangle> {
            let p = |x: f64, y: f64| [x, y, z(x, y)];
            vec![
                [p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0)],
                [p(0.0, 0.0), p(5.0, 5.0), p(0.0, 10.0)],
                [p(5.0, 5.0), p(10.0, 10.0), p(0.0, 10.0)],
            ]
        };
        let level = face(&|_, _| 5.0);
        let tilted = face(&|x, y| 5.0 + 0.3 * x + 0.1 * y);
        let grid = Grid { cell: 0.5, nx: 4000, ny: 4000, start: [0.0; 2] };
        for part in [&level, &tilted] {
            for (i, j) in (0..40).map(|k| (k * 37 % 113, k * 53 % 97)) {
                let at = [i as f64 * 15.5 + 0.5, j as f64 * 19.0 + 0.5];
                let map = ModelMap::of_placed(&moved(part, [at[0], at[1], 0.0]), grid, THICK, String::new());
                for (ix, iy, c) in map.cells() {
                    let [x, y] = grid.centre(ix, iy);
                    let inside = (at[0]..=at[0] + 10.0).contains(&x) && (at[1]..=at[1] + 10.0).contains(&y);
                    assert_eq!(c.top.is_some(), inside, "at {at:?}, ({x}, {y})");
                    assert!(!c.through, "at {at:?}, ({x}, {y})");
                }
                assert_eq!(map.cells().count(), 20 * 20);
            }
        }
    }

    #[test]
    fn a_centre_between_two_roundings_of_a_split_edge_is_on_the_part() {
        // A rectangle of two halves on its diagonal from (1.5, 67) to (4.6,
        // 70.1), the upper half split at (3.67, 69.17). Where the row at
        // 67.25 crosses the diagonal, the lower triangle has it a hair right
        // of the centre at 1.75 and the upper one a hair left of it, and
        // without the hair each span is widened by the centre lay in
        // neither.
        let (a, b, m) = ([1.5, 67.0], [4.6, 70.1], [3.67, 69.17]);
        let p = |q: [f64; 2]| [q[0], q[1], 5.0];
        let (c, d) = ([b[0], a[1]], [a[0], b[1]]);
        let part = vec![[p(a), p(c), p(b)], [p(a), p(m), p(d)], [p(m), p(b), p(d)]];
        let grid = Grid { cell: 0.5, nx: 20, ny: 200, start: [0.0; 2] };
        let map = ModelMap::of_placed(&part, grid, THICK, String::new());
        assert_eq!(map.at(3, 134).top, Some(-13.0));
        for (ix, iy, cell) in map.cells() {
            assert_eq!(cell.top, Some(-13.0), "({ix}, {iy})");
        }
        assert_eq!(map.cells().count(), 6 * 6);
    }

    #[test]
    fn a_slanted_slot_about_a_cell_wide_open_to_the_side_is_taken_for_a_way_through_a_limit() {
        // A plate 20 square cut corner to corner by a slot 0.57 wide, open
        // at both ends. On cells of 0.5 its empty cells are those on the
        // diagonal alone, which touch only at their corners: going from a
        // cell to those beside it, the flood does not get in, and all but
        // the ends are taken for ways through.
        let mut part = cap(&[[0.4, 0.0], [20.0, 0.0], [20.0, 19.6]], 10.0);
        part.extend(cap(&[[0.0, 0.4], [19.6, 20.0], [0.0, 20.0]], 10.0));
        let map = ModelMap::new(&part, &at([1.0, 1.0]), grid(0.5, 30.0, 30.0), THICK).unwrap();
        let empty: Vec<(usize, usize, Cell)> = map.cells().filter(|(_, _, c)| c.top.is_none()).collect();
        assert_eq!(empty.len(), 40);
        assert!(empty.iter().all(|(ix, iy, _)| ix == iy));
        let through = empty.iter().filter(|(_, _, c)| c.through).count();
        assert_eq!(through, 38, "all but the two at the window's corners");
    }

    #[test]
    fn where_triangles_lie_over_one_another_the_highest_says_and_level_wins_a_tie() {
        let grid = grid(1.0, 10.0, 10.0);
        let map = |part: &[Triangle]| ModelMap::of_placed(part, grid, 10.0, String::new());
        let level = |z: f64| -> Triangle { [[0.0, 0.0, z], [5.0, 0.0, z], [0.0, 5.0, z]] };
        // Rising from 2.5 at x = 0 by 1 to the millimetre: 5 at the centre
        // (2.5, 2.5), to the bit.
        let sloped = |from: f64| -> Triangle { [[0.0, 0.0, from], [5.0, 0.0, from + 5.0], [0.0, 5.0, from]] };
        for part in [[level(5.0), sloped(2.5)], [sloped(2.5), level(5.0)]] {
            let m = map(&part);
            let (tie, over, under) = (m.at(2, 2), m.at(3, 1), m.at(1, 2));
            assert_eq!((tie.top, tie.sloped), (Some(-5.0), false), "as high: level");
            assert_eq!((over.top, over.sloped), (Some(-4.0), true), "the sloped one higher");
            assert_eq!((under.top, under.sloped), (Some(-5.0), false), "the level one higher");
        }
        // A sloped one wholly over a level one, and wholly under it.
        let m = map(&[level(5.0), sloped(6.0)]);
        assert!(m.cells().filter(|(_, _, c)| c.top.is_some()).all(|(_, _, c)| c.sloped && c.top.unwrap() > -5.0));
        let m = map(&[sloped(-2.0), level(5.0)]);
        assert!(m.cells().filter(|(_, _, c)| c.top.is_some()).all(|(_, _, c)| !c.sloped && c.top == Some(-5.0)));
        // A triangle that rises by less than LEVEL is level; by more, sloped.
        let tilted = |rise: f64| -> Triangle { [[0.0, 0.0, 5.0], [5.0, 0.0, 5.0 + rise], [0.0, 5.0, 5.0]] };
        assert!(!map(&[tilted(0.5 * LEVEL)]).at(1, 1).sloped);
        assert!(!map(&[tilted(LEVEL)]).at(1, 1).sloped);
        assert!(map(&[tilted(2.0 * LEVEL)]).at(1, 1).sloped);
    }

    #[test]
    fn a_needle_just_short_of_upright_is_on_the_map_and_an_upright_one_is_not() {
        // Leaning by 0.2 as it rises 1000, twice the limit model.rs has for
        // upright; and by 0.05, half of it.
        let grid = grid(0.1, 20.0, 20.0);
        let needle = |lean: f64| vec![[[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, lean, 1000.0]]];
        let map = ModelMap::of_placed(&needle(0.2), grid, THICK, String::new());
        let c = map.at(0, 1);
        assert!(c.sloped);
        assert!((c.top.unwrap() as f64 - (1000.0 * 0.15 / 0.2 - THICK)).abs() < 1e-3, "{c:?}");
        assert_eq!(map.cells().filter(|(_, _, c)| c.top.is_some()).count(), 75 + 25);
        assert_eq!(ModelMap::of_placed(&needle(0.05), grid, THICK, String::new()).cells().count(), 0);
    }

    #[test]
    fn a_closed_hole_of_a_part_the_stocks_edge_cuts_is_a_way_through() {
        // The counterbore's plate runs 5 past the stock's low edges; its
        // hole right through, of radius 3 at (15, 15), lies on the stock.
        let grid = grid(0.13, 50.0, 50.0);
        let map = ModelMap::new(&counterbore(true), &at([-5.0, -5.0]), grid, THICK).unwrap();
        assert_eq!((map.window().x0, map.window().y0), (0, 0));
        let through = map.cells().filter(|(_, _, c)| c.through).count() as f64 * grid.cell * grid.cell;
        let sided = 32.0 * 9.0 * (std::f64::consts::TAU / 64.0).sin();
        assert!((through - sided).abs() <= 0.03 * sided, "{through} of {sided}");
        assert!(cell_at(&map, 15.0, 15.0).through);
    }

    /// How long the map of a fine part takes on a full board, and what it
    /// holds. Not run with the rest:
    /// `cargo test -p inlay-core --release --lib against::tests::timing -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn timing() {
        let part = hill(250.0, 500);
        let grid = Grid::of_stock(250.0, 250.0);
        let start = std::time::Instant::now();
        let map = ModelMap::new(&part, &at([0.0, 0.0]), grid, THICK).unwrap();
        let made = start.elapsed();
        let on = map.cells().filter(|(_, _, c)| c.top.is_some()).count();
        println!(
            "{} triangles on {} by {} cells of {} mm: made in {made:?}, {on} cells on the part, {} bytes ({:.1} MB)",
            part.len(),
            grid.nx,
            grid.ny,
            grid.cell,
            map.bytes(),
            map.bytes() as f64 / 1_048_576.0,
        );
    }
}
