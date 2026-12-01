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
use crate::project::{PlacedModel, Project, Up};
use serde::Serialize;

use crate::sim::{cells_along, HeightMap};

/// The most cells the stock is simulated on, about, and the finest cell, mm:
/// what the list of steps is taken through on, and what a file is simulated
/// on by itself. The one place they are used is [`Grid::of_stock`].
pub const MOST_CELLS: f64 = 2_000_000.0;
pub const FINEST_CELL: f64 = 0.05;

/// The grid the stock is simulated on: square cells of `cell` mm, `nx` along
/// x and `ny` along y. Cell (ix, iy) has its centre at ((ix + 0.5) * cell,
/// (iy + 0.5) * cell) from the stock's lower left corner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grid {
    pub cell: f64,
    pub nx: usize,
    pub ny: usize,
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
        }
    }

    /// A fresh block on this grid, to be simulated on.
    pub fn block(&self) -> HeightMap {
        HeightMap::on(self.cell, self.nx, self.ny)
    }

    /// The grid of a project's stock: that of its drawing's page as placed.
    /// None for a project without a drawing.
    pub fn of(project: &Project) -> Option<Grid> {
        let (width, height) = project.design.as_ref()?.placed_size();
        Some(Grid::of_stock(width, height))
    }

    pub fn centre(&self, ix: usize, iy: usize) -> [f64; 2] {
        [(ix as f64 + 0.5) * self.cell, (iy as f64 + 0.5) * self.cell]
    }

    /// Whether a simulated stock is on this grid, so that its cells are the
    /// map's.
    pub fn fits(&self, stock: &HeightMap) -> bool {
        stock.cell == self.cell && stock.nx == self.nx && stock.ny == self.ny
    }
}

/// The key a part's map is kept by. It changes with the model's file, the
/// body, everything of how the part sits (side up, turn, where, lift), the
/// grid and the stock's thickness, and with nothing else: not the part's id,
/// name or `size`, which [`PlacedModel::place`] does not read. Each number
/// is written so that it reads back to the same bits, and -0 as 0.
pub fn map_key(placed: &PlacedModel, grid: Grid, thickness: f64) -> String {
    let n = |v: f64| v + 0.0;
    let up = match placed.up {
        Up::PlusZ => "+z",
        Up::MinusZ => "-z",
        Up::PlusY => "+y",
        Up::MinusY => "-y",
        Up::PlusX => "+x",
        Up::MinusX => "-x",
    };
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
    )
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
/// as well, even on a cell right beside the part: wood is counted as left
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

/// One placed part on the stock's grid. See the module's notes.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelMap {
    key: String,
    grid: Grid,
    window: Window,
    /// Per cell of the window, row by row from its lowest: the top, the
    /// highest and the lowest of nine, NaN for nothing; and the flags
    /// [`SLOPED`] and [`THROUGH`].
    top: Vec<f32>,
    highest: Vec<f32>,
    lowest: Vec<f32>,
    flags: Vec<u8>,
    /// The part's bottom in the stock's Z: its lowest point.
    bottom: f32,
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
                "model \"{}\": a corner of its triangles is not a number, so it has no map",
                placed.name
            ));
        }
        Ok(ModelMap::of_placed(&part, grid, thickness, map_key(placed, grid, thickness)))
    }

    /// The map of triangles as they lie in the stock, mm above its bottom.
    /// `place` gives only finite corners, but a part so large that moving
    /// it overflows can still give one that is not: such a triangle is left
    /// out.
    fn of_placed(part: &[Triangle], grid: Grid, thickness: f64, key: String) -> ModelMap {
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
            let (x0, x1) = (from(low[0], cell, grid.nx), past(high[0], cell, grid.nx));
            let (y0, y1) = (from(low[1], cell, grid.ny), past(high[1], cell, grid.ny));
            let (w, h) = (x1.saturating_sub(x0), y1.saturating_sub(y0));
            if w == 0 || h == 0 {
                Window { x0: 0, y0: 0, w: 0, h: 0 }
            } else {
                Window { x0, y0, w, h }
            }
        };
        let (w, h) = (window.w, window.h);
        let mut top = vec![f32::NAN; w * h];
        let mut flags = vec![0u8; w * h];
        if w > 0 {
            for triangle in kept {
                lay(triangle, grid, window, thickness, &mut top, &mut flags);
            }
        }
        let (highest, lowest) = nine(&top, w, h);
        through(&top, w, h, &mut flags);
        let bottom = part
            .iter()
            .flatten()
            .filter(|p| p.iter().all(|v| v.is_finite()))
            .map(|p| p[2])
            .fold(f64::INFINITY, f64::min);
        ModelMap {
            key,
            grid,
            window,
            top,
            highest,
            lowest,
            flags,
            bottom: if bottom.is_finite() { (bottom - thickness) as f32 } else { -thickness as f32 },
        }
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
        self.top.len() * (3 * std::mem::size_of::<f32>() + 1)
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

/// The first of `n` cells of `cell` mm whose centre lies at or past `v`, or
/// `n` for none.
fn from(v: f64, cell: f64, n: usize) -> usize {
    let centre = |i: usize| (i as f64 + 0.5) * cell;
    let guess = (v / cell - 0.5).ceil();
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

/// The first of `n` cells of `cell` mm whose centre lies past `v`, or `n`
/// for none.
fn past(v: f64, cell: f64, n: usize) -> usize {
    let centre = |i: usize| (i as f64 + 0.5) * cell;
    let guess = (v / cell - 0.5).floor() + 1.0;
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
/// keeps the highest top laid on it, and whether that is sloped.
fn lay(t: &Triangle, grid: Grid, window: Window, thickness: f64, top: &mut [f32], flags: &mut [u8]) {
    let Window { x0, y0, w, h } = window;
    let cell = grid.cell;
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
    let rows = from(ylo, cell, y0 + h).max(y0)..past(yhi, cell, y0 + h);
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
        let y = (iy as f64 + 0.5) * cell;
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
        let columns = from(xs.0, cell, x0 + w).max(x0)..past(xs.1, cell, x0 + w);
        let row = (iy - y0) * w;
        for ix in columns {
            let x = (ix as f64 + 0.5) * cell;
            let z = (height(x, y) - thickness) as f32;
            if !z.is_finite() {
                continue;
            }
            let k = row + ix - x0;
            if top[k].is_nan() || z > top[k] {
                top[k] = z;
                flags[k] = if level { 0 } else { SLOPED };
            } else if z == top[k] && level {
                flags[k] = 0;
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
#[derive(Debug, Clone)]
pub struct Maps {
    kept: Vec<Kept>,
    /// The keys of the maps the project in hand needs.
    wanted: Vec<String>,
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
        self.wanted = keys.into_iter().collect();
        self.no_room.clear();
        self.trim();
    }

    fn is_wanted(&self, key: &str) -> bool {
        self.wanted.iter().any(|wanted| wanted == key)
    }

    /// Keeps a map, in place of one with its key, as the one used last, and
    /// lets go of maps not wanted while there are more bytes than the bound
    /// allows. A wanted map that does not fit beside the other wanted ones
    /// is not kept, and the sentence says so.
    pub fn keep(&mut self, map: ModelMap) -> Result<(), String> {
        self.kept.retain(|kept| kept.map.key != map.key);
        let wanted = self.is_wanted(&map.key);
        let held: usize = self
            .kept
            .iter()
            .filter(|kept| self.is_wanted(&kept.map.key))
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
    /// all together take more than the bound.
    fn trim(&mut self) {
        while self.kept.iter().map(|kept| kept.map.bytes()).sum::<usize>() > self.most_bytes {
            let Some(oldest) = (0..self.kept.len())
                .filter(|&k| !self.is_wanted(&self.kept[k].map.key))
                .min_by_key(|&k| self.kept[k].used.get())
            else {
                break;
            };
            self.kept.remove(oldest);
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
        Unchecked::NotHere => format!("\"{name}\" is not checked against: its model's file is not at hand."),
        Unchecked::NoMap(reason) => format!("\"{name}\" is not checked against: its map could not be made ({reason})."),
        Unchecked::NoRoom => format!("\"{name}\" is not checked against: {}.", no_room()),
        Unchecked::TooHigh => match too_high {
            Some(text) => format!("\"{name}\" is not checked against. {text}"),
            None => format!("\"{name}\" is not checked against: it does not fit in the stock."),
        },
    }
}

/// A difference between the stock and a part, found over some of the part's
/// cells: wood left on it, or a cut into it. Lengths in mm, rounded to a
/// ten-thousandth; areas in mm² and places in the drawing's millimetres,
/// origin at the stock's lower left, rounded to a hundredth.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    /// The most: how high wood stands over the part, or how deep a cut goes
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

/// What the stock holds over a part at one point of the list: the most wood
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
/// `z`: positive for wood left, the stock less the highest of the part's nine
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
    map.grid().fits(stock).then(|| check_part(stock, map, smallest, None, None, |_, _, _| {}).0)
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
    check_part(stock, map, smallest, Some(before), None, |cell, _, taken| {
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
/// into the part now, and whether the step took of it.
pub fn check_part(
    stock: &HeightMap,
    map: &ModelMap,
    smallest: f64,
    before: Option<&[f32]>,
    mut thin: Option<Thin<'_>>,
    mut each: impl FnMut(usize, bool, bool),
) -> (Compared, Option<Found>) {
    let (mut left, mut sloped, mut cut, mut took) = (Gather::default(), Gather::default(), Gather::default(), Gather::default());
    let least = smallest as f32 - HAIR;
    let bottom = map.bottom();
    for (k, (ix, iy, cell)) in map.cells().enumerate() {
        let at = iy * stock.nx + ix;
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
/// there: none, [`CUT_BY_DRAWN`] or [`CUT_BY_TIED`]. Once a step tied to the
/// model has cut into a cell, it stays tied while the cell is cut into; where
/// it is no longer, its byte is cleared. Entries done by hand set neither: a
/// cut with neither is one no cutting step is known for.
pub const CUT_BY_DRAWN: u8 = 1;
pub const CUT_BY_TIED: u8 = 2;

/// The byte of a thinned cell: the bits it may have. [`THIN_ON_PART`]: some
/// cell of the block holds a part. [`THIN_SLOPED`]: the cell whose
/// difference the block gives lies on a sloped or curved face of the part,
/// else on a level one. [`THIN_DRAWN`] or [`THIN_TIED`]: that difference is a
/// cut into the part, made by a drawn step or by one tied to the model; a cut
/// with neither is one no cutting step is known for.
pub const THIN_ON_PART: u8 = 1;
pub const THIN_SLOPED: u8 = 2;
pub const THIN_DRAWN: u8 = 4;
pub const THIN_TIED: u8 = 8;

/// Whether difference `a` is worse than `b`, NaN being none: a cut into a
/// part is worse than any wood left, and of two of a kind the larger.
fn worse(a: f32, b: f32) -> bool {
    if b.is_nan() {
        return !a.is_nan();
    }
    match (a < 0.0, b < 0.0) {
        (true, false) => true,
        (true, true) => a < b,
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
        if !worse(d, self.worst[block]) {
            return;
        }
        self.worst[block] = d;
        let by = match (d < 0.0, by) {
            (true, CUT_BY_TIED) => THIN_TIED,
            (true, CUT_BY_DRAWN) => THIN_DRAWN,
            _ => 0,
        };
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
    smallest: f64,
    stride: usize,
    last: (&[f32], &[u8]),
    region: Window,
) -> (Vec<f32>, Vec<u8>) {
    let stride = stride.max(1);
    let (dx, dy) = (stock.nx.div_ceil(stride), stock.ny.div_ceil(stride));
    if last.0.len() != dx * dy || last.1.len() != dx * dy {
        return thinned(stock, parts, cut_by, smallest, stride);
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
    for map in parts.iter().filter(|map| map.grid().fits(stock)) {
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
            let d = difference(stock.z[at].max(bottom), &cell, smallest);
            let by = thin.by(at);
            thin.add(ix, iy, &cell, d, by);
        }
    }
    (worst, kinds)
}

/// The difference over the parts, thinned as a snapshot's heights are: for
/// each block of `stride` by `stride` cells, of the cells of every part in
/// it the worst [`difference`] (see [`worse`]), NaN off the parts and where
/// nothing comes to `smallest`; and the block's byte, of the bits
/// [`THIN_ON_PART`] and the rest. `cut_by` is the byte beside the stock, of
/// [`CUT_BY_DRAWN`] and [`CUT_BY_TIED`], or empty for none known. Parts not
/// on the stock's grid are passed over.
pub fn thinned(stock: &HeightMap, parts: &[&ModelMap], cut_by: &[u8], smallest: f64, stride: usize) -> (Vec<f32>, Vec<u8>) {
    let stride = stride.max(1);
    let (dx, dy) = (stock.nx.div_ceil(stride), stock.ny.div_ceil(stride));
    let mut worst = vec![f32::NAN; dx * dy];
    let mut kinds = vec![0u8; dx * dy];
    for map in parts.iter().filter(|map| map.grid().fits(stock)) {
        let thin = Thin {
            worst: &mut worst,
            kinds: &mut kinds,
            cut_by,
            stride,
            dx,
        };
        check_part(stock, map, smallest, None, Some(thin), |_, _, _| {});
    }
    (worst, kinds)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::fixtures::rect;
    use crate::holes::Solid;
    use crate::model::fixtures::*;

    /// The stock's thickness in the tests, mm.
    const THICK: f64 = 18.0;

    fn placed(up: Up, turn: f64, at: [f64; 2], lift: f64) -> PlacedModel {
        PlacedModel {
            id: 1,
            fingerprint: "0123456789abcdef".repeat(4),
            name: "part.step".into(),
            body: None,
            up,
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

    #[test]
    fn a_wall_that_falls_between_two_cells_gives_nothing() {
        // The part's riser at 31, between the centres at 30.75 and 31.25:
        // the stock's anywhere between them, or a cell to either side.
        for wall in [30.6, 30.8, 31.0, 31.2, 31.4] {
            let (map, stock) = rebate_and_stock(wall);
            assert_eq!(compare(&stock, &map, 0.05), Some(Compared::default()), "{wall}");
        }
        // Two cells off, wood is left on the lower step and cut into the higher.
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
        // In the block of cells 8 to 11 each way: wood left 1 and 0.5 high,
        // and a cut 1 deep by a tied step; in the next, wood left alone.
        stock.z[10 * nx + 10] = -7.0;
        stock.z[10 * nx + 9] = -7.5;
        stock.z[11 * nx + 11] = -9.0;
        stock.z[10 * nx + 13] = -7.5;
        stock.z[10 * nx + 14] = -6.0;
        let mut cut_by = vec![0u8; stock.z.len()];
        cut_by[11 * nx + 11] = CUT_BY_TIED;
        let (worst, kinds) = thinned(&stock, &[&map], &cut_by, 0.05, 4);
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
        let (_, kinds) = thinned(&stock, &[&map], &[], 0.05, 4);
        assert_eq!(kinds[2 * dx + 2], THIN_ON_PART);
        cut_by[11 * nx + 11] = CUT_BY_DRAWN;
        let (_, kinds) = thinned(&stock, &[&map], &cut_by, 0.05, 4);
        assert_eq!(kinds[2 * dx + 2], THIN_ON_PART | THIN_DRAWN);
        // Under the smallest difference said, nothing.
        let (worst, _) = thinned(&stock, &[&map], &cut_by, 2.5, 4);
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
        // And wood left the same.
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
        let last = thinned(&stock, &parts, &cut_by, 0.05, 3);
        // Cuts and wood within a region that does not fall on whole blocks.
        let region = Window { x0: 7, y0: 11, w: 23, h: 9 };
        for iy in region.y0..region.y0 + region.h {
            for ix in region.x0..region.x0 + region.w {
                stock.z[iy * nx + ix] += if (ix + iy) % 3 == 0 { -1.5 } else { 0.7 };
                cut_by[iy * nx + ix] = if ix % 2 == 0 { CUT_BY_TIED } else { CUT_BY_DRAWN };
            }
        }
        let whole = thinned(&stock, &parts, &cut_by, 0.05, 3);
        let again = rethinned(&stock, &parts, &cut_by, 0.05, 3, (&last.0, &last.1), region);
        let same = |a: &[f32], b: &[f32]| a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits());
        assert!(same(&again.0, &whole.0));
        assert_eq!(again.1, whole.1);
    }

    #[test]
    fn two_parts_over_one_cell_give_the_worse_of_the_two() {
        // The rebate as cut, and the same lifted 2: the stock is 2 into the second.
        let (map, stock) = rebate_and_stock(31.0);
        let lifted = ModelMap::new(&rebate(), &placed(Up::PlusZ, 0.0, [1.0, 1.0], 2.0), map.grid(), THICK).unwrap();
        let (alone, _) = thinned(&stock, &[&map], &[], 0.05, 4);
        let (both, kinds) = thinned(&stock, &[&map, &lifted], &[], 0.05, 4);
        let dx = stock.nx.div_ceil(4);
        assert!(alone[5 * dx + 5].is_nan());
        assert_eq!((both[5 * dx + 5], kinds[5 * dx + 5]), (-2.0, THIN_ON_PART));
        let (other_way, _) = thinned(&stock, &[&lifted, &map], &[], 0.05, 4);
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
        maps.refuse("k".into(), "model \"x.step\": a corner of its triangles is not a number, so it has no map".into());
        assert_eq!(
            maps.why_none("k"),
            Some(Unchecked::NoMap("model \"x.step\": a corner of its triangles is not a number, so it has no map".into()))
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
            assert_eq!(said, "model \"part.step\": a corner of its triangles is not a number, so it has no map");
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
            assert!(said.starts_with("model \"part.step\": it"), "{said}");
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
        let grid = Grid { cell: 0.5, nx: 4000, ny: 4000 };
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
        let grid = Grid { cell: 0.5, nx: 20, ny: 200 };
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
