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
use crate::sim::HeightMap;

/// The most cells the stock is simulated on, about, and the finest cell, mm:
/// what the list of steps is taken through on.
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
    /// simulated on it: the cell `HeightMap::cell_for` gives for about
    /// [`MOST_CELLS`], and as many cells along each side as `HeightMap::new`
    /// makes, a cell belonging to the stock when its centre does.
    pub fn of_stock(width: f64, height: f64) -> Grid {
        let cell = HeightMap::cell_for(width, height, MOST_CELLS, FINEST_CELL);
        let count = |size: f64| (size / cell + 0.5).floor().max(1.0) as usize;
        Grid {
            cell,
            nx: count(width),
            ny: count(height),
        }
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
        ModelMap {
            key,
            grid,
            window,
            top,
            highest,
            lowest,
            flags,
        }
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

/// The maps kept for the parts of the projects worked on, by their keys: at
/// most [`Maps::MOST`] of them, and no more than [`Maps::MOST_BYTES`]
/// together unless the newest alone is more, which is then kept alone. The
/// oldest kept goes first; a map kept again under its key is the newest.
#[derive(Debug, Clone)]
pub struct Maps {
    kept: Vec<ModelMap>,
    most: usize,
    most_bytes: usize,
}

impl Default for Maps {
    fn default() -> Self {
        Maps::bounded(Maps::MOST, Maps::MOST_BYTES)
    }
}

impl Maps {
    pub const MOST: usize = 8;
    pub const MOST_BYTES: usize = 128 * 1024 * 1024;

    /// A store of at most `most` maps and `most_bytes` together.
    fn bounded(most: usize, most_bytes: usize) -> Maps {
        Maps {
            kept: Vec::new(),
            most,
            most_bytes,
        }
    }

    /// The map kept by `key`.
    pub fn get(&self, key: &str) -> Option<&ModelMap> {
        self.kept.iter().find(|map| map.key == key)
    }

    /// The map kept for a part placed so, on `grid`, in a stock `thickness`
    /// thick.
    pub fn find(&self, placed: &PlacedModel, grid: Grid, thickness: f64) -> Option<&ModelMap> {
        self.get(&map_key(placed, grid, thickness))
    }

    /// Keeps a map, in place of one with its key, as the newest; and lets
    /// the oldest go while there are more than the bounds allow.
    pub fn keep(&mut self, map: ModelMap) {
        self.kept.retain(|kept| kept.key != map.key);
        self.kept.push(map);
        while self.kept.len() > self.most
            || (self.kept.len() > 1 && self.kept.iter().map(ModelMap::bytes).sum::<usize>() > self.most_bytes)
        {
            self.kept.remove(0);
        }
    }

    pub fn len(&self) -> usize {
        self.kept.len()
    }

    pub fn is_empty(&self) -> bool {
        self.kept.is_empty()
    }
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
    fn the_maps_kept_are_found_by_key_and_the_oldest_go_first() {
        let grid = grid(0.5, 100.0, 100.0);
        let map = |x: f64| ModelMap::new(&plate_with_pocket(), &at([x, 1.0]), grid, THICK).unwrap();
        let mut maps = Maps::default();
        assert!(maps.is_empty() && maps.get("anything").is_none());
        maps.keep(map(1.0));
        maps.keep(map(1.0));
        assert_eq!(maps.len(), 1, "kept once for its key");
        assert!(maps.find(&at([1.0, 1.0]), grid, THICK).is_some());
        assert!(maps.find(&at([2.0, 1.0]), grid, THICK).is_none());
        assert!(maps.find(&at([1.0, 1.0]), grid, THICK + 1.0).is_none());
        for i in 0..Maps::MOST + 2 {
            maps.keep(map(2.0 + i as f64));
        }
        assert_eq!(maps.len(), Maps::MOST);
        assert!(maps.get(map_key(&at([1.0, 1.0]), grid, THICK).as_str()).is_none());
        assert!(maps.get(map_key(&at([2.0, 1.0]), grid, THICK).as_str()).is_none());
        assert!(maps.get(map_key(&at([4.0, 1.0]), grid, THICK).as_str()).is_some());
        // Kept again, a map is the newest.
        maps.keep(map(4.0));
        maps.keep(map(100.0));
        assert!(maps.find(&at([4.0, 1.0]), grid, THICK).is_some());
        assert!(maps.find(&at([5.0, 1.0]), grid, THICK).is_none());
    }

    #[test]
    fn the_maps_kept_are_held_to_their_bounds_exactly() {
        let grid = grid(1.0, 100.0, 100.0);
        // A square of `side` cells: 13 bytes to a cell.
        let square = |x: f64, side: f64| {
            let plate = rect(0.0, 0.0, side - 0.5, side - 0.5);
            let mut part = cap(&plate, 10.0);
            part.extend(cap_down(&plate, 0.0));
            ModelMap::new(&part, &at([x + 0.5, 0.5]), grid, THICK).unwrap()
        };
        let key = |x: f64| map_key(&at([x + 0.5, 0.5]), grid, THICK);
        assert_eq!(square(0.0, 10.0).bytes(), 1300);
        assert_eq!(square(0.0, 4.0).bytes(), 208);
        // At most 3 maps and 1000 bytes: the newest is kept alone however
        // large, and the oldest go first while the bounds are passed.
        let mut maps = Maps::bounded(3, 1000);
        maps.keep(square(0.0, 10.0));
        assert_eq!(maps.len(), 1);
        maps.keep(square(1.0, 4.0));
        assert!(maps.get(&key(0.0)).is_none() && maps.get(&key(1.0)).is_some());
        for x in [2.0, 3.0] {
            maps.keep(square(x, 4.0));
        }
        assert_eq!(maps.len(), 3);
        maps.keep(square(4.0, 4.0));
        let kept = |maps: &Maps| -> Vec<bool> { (1..=6).map(|x| maps.get(&key(x as f64)).is_some()).collect() };
        assert_eq!(kept(&maps), [false, true, true, true, false, false]);
        // Kept again under its key, a map replaces itself as the newest.
        maps.keep(square(2.0, 4.0));
        assert_eq!(maps.len(), 3);
        maps.keep(square(5.0, 4.0));
        assert_eq!(kept(&maps), [false, true, false, true, true, false]);
        // Up to 1000 bytes together is within the bound; past it is not.
        let mut maps = Maps::bounded(8, 1000);
        for x in 0..4 {
            maps.keep(square(x as f64, 4.0));
        }
        assert_eq!(maps.len(), 4, "832 bytes");
        maps.keep(square(4.0, 4.0));
        assert_eq!(maps.len(), 4, "1040 bytes are past it");
        assert!(maps.get(&key(0.0)).is_none());
        // The store the app keeps is bounded by the constants.
        let mut maps = Maps::default();
        for x in 0..=Maps::MOST {
            maps.keep(square(x as f64, 4.0));
        }
        assert_eq!(maps.len(), Maps::MOST);
        assert!(maps.get(&key(0.0)).is_none() && maps.get(&key(1.0)).is_some());
        assert_eq!((maps.most, maps.most_bytes), (8, 128 * 1024 * 1024));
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
