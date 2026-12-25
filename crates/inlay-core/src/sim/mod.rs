//! Material-removal simulation on a height map.
//!
//! A 3-axis machine cutting from above cannot make an overhang, so the stock
//! is fully described by one height per grid cell. Each move lowers the cells
//! it passes over to the height of the tool's underside, worked out exactly
//! per cell rather than by stamping the tool at steps along the move.

use std::collections::HashMap;

mod holder;
pub use holder::{Holder, Least, CLEARANCE};
pub(crate) use holder::margin as holder_margin;
mod places;
pub(crate) use places::{kept, least, over_a_bit};
pub use places::{Place, SAME};
mod problem;
pub use problem::{Deepest, ProblemKind, RapidAt, SimProblem, RAPID, TURNS_ON_FLAT};

use crate::gcode::{Interpreted, Segment};
use crate::progress::{self, Stage};
use crate::toolpath::P3;
use crate::tools::{Tool, ToolKind};

/// How many cells of `cell` mm a block `size` mm long has: a cell belongs to
/// the block when its centre does, and there is at least one. Rounding up
/// instead would add a row of cells past the edge that no cut along the edge
/// reaches, and it would show as a fin of uncut stock.
pub fn cells_along(size: f64, cell: f64) -> usize {
    (size / cell + 0.5).floor().max(1.0) as usize
}

/// The stock's top surface as a grid of heights. Z0 is the uncut top face.
#[derive(Debug, Clone, PartialEq)]
pub struct HeightMap {
    /// Size of one square cell, mm.
    pub cell: f64,
    pub nx: usize,
    pub ny: usize,
    /// Where the first cell begins along X and Y, mm: 0 but on the stock of
    /// a side whose lie reverses an axis ([`crate::sheet`]).
    pub start: [f64; 2],
    /// Row by row from the first row upwards; within a row from the first
    /// column. The value is the height at the centre of the cell.
    pub z: Vec<f32>,
}

impl HeightMap {
    /// A fresh block `width` by `height` mm, sampled every `cell` mm.
    pub fn new(width: f64, height: f64, cell: f64) -> Self {
        let (nx, ny) = (cells_along(width, cell), cells_along(height, cell));
        Self::on(cell, nx, ny)
    }

    /// A fresh block on cells of `cell` mm, `nx` along x and `ny` along y,
    /// starting at 0.
    pub fn on(cell: f64, nx: usize, ny: usize) -> Self {
        Self {
            cell,
            nx,
            ny,
            start: [0.0; 2],
            z: vec![0.0; nx * ny],
        }
    }

    /// Where `x` lies along the columns, in cells from the first: column
    /// `i` holds from `i` up to `i + 1`.
    pub fn column_of(&self, x: f64) -> f64 {
        crate::sheet::cells_from(self.start[0], self.cell, x)
    }

    /// Where `y` lies along the rows, as [`Self::column_of`].
    pub fn row_of(&self, y: f64) -> f64 {
        crate::sheet::cells_from(self.start[1], self.cell, y)
    }

    /// A cell size that keeps the map near `target_cells`, no finer than `finest`.
    pub fn cell_for(width: f64, height: f64, target_cells: f64, finest: f64) -> f64 {
        let cell = (width * height / target_cells).sqrt().max(finest);
        (cell * 100.0).ceil() / 100.0
    }

    pub fn centre(&self, ix: usize, iy: usize) -> [f64; 2] {
        [crate::sheet::middle(self.start[0], self.cell, ix), crate::sheet::middle(self.start[1], self.cell, iy)]
    }

    pub fn at(&self, ix: usize, iy: usize) -> f32 {
        self.z[iy * self.nx + ix]
    }

    /// Height at the cell containing (`x`, `y`), or `None` outside the stock.
    pub fn sample(&self, x: f64, y: f64) -> Option<f32> {
        let (x, y) = (x - self.start[0], y - self.start[1]);
        if x < 0.0 || y < 0.0 {
            return None;
        }
        let (ix, iy) = ((x / self.cell) as usize, (y / self.cell) as usize);
        (ix < self.nx && iy < self.ny).then(|| self.at(ix, iy))
    }

    /// Height at any point of the block, blended between the four nearest
    /// cell centres, or `None` outside the block.
    pub fn interpolate(&self, x: f64, y: f64) -> Option<f64> {
        let (width, height) = (self.nx as f64 * self.cell, self.ny as f64 * self.cell);
        let (x, y) = (x - self.start[0], y - self.start[1]);
        if x < 0.0 || y < 0.0 || x > width || y > height {
            return None;
        }
        // In units of cells, measured from the first cell's centre.
        let fx = (x / self.cell - 0.5).clamp(0.0, (self.nx - 1) as f64);
        let fy = (y / self.cell - 0.5).clamp(0.0, (self.ny - 1) as f64);
        let (x0, y0) = (fx.floor() as usize, fy.floor() as usize);
        let (x1, y1) = ((x0 + 1).min(self.nx - 1), (y0 + 1).min(self.ny - 1));
        let (tx, ty) = (fx - x0 as f64, fy - y0 as f64);
        let at = |ix: usize, iy: usize| self.at(ix, iy) as f64;
        let low = at(x0, y0) * (1.0 - tx) + at(x1, y0) * tx;
        let high = at(x0, y1) * (1.0 - tx) + at(x1, y1) * tx;
        Some(low * (1.0 - ty) + high * ty)
    }

    /// Sweeps `tool` along the straight move `from` -> `to` (tool tip
    /// positions) and lowers every cell it cuts. Returns true if any
    /// material was removed.
    pub fn cut(&mut self, tool: &ToolProfile, from: P3, to: P3) -> bool {
        let mut removed = false;
        self.lower(tool, from, to, |_, _, _, _, _| removed = true);
        removed
    }

    /// As [`Self::cut`], for a rapid move. Says whether material was
    /// removed that lies further than [`RAPID_SLACK`] inside the tool's
    /// side: what `tool`, that much narrower all round, would cut too. A
    /// tool so thin that the narrower one could stand between the middles of
    /// the cells and meet none is judged at its whole width, so that no
    /// rapid into solid material goes unsaid for it. Where it was, the cell
    /// of those where the judging tool went deepest into material, or `None`.
    fn cut_at_rapid(&mut self, tool: &ToolProfile, from: P3, to: P3) -> Option<Deepest> {
        let between = self.cell * std::f64::consts::FRAC_1_SQRT_2;
        let slack = rapid_slack();
        let slack = if tool.radius - slack >= between { slack } else { 0.0 };
        let inner = tool.narrower(slack);
        let mut deepest: Option<Deepest> = None;
        self.lower(tool, from, to, |stood, a, b, c, [x, y]| {
            let Some(z) = inner.lowest_over(a, b, c, from[2], to[2] - from[2]) else {
                return;
            };
            // Where two go as deep, the first in the grid's order.
            if (z as f32) < stood && deepest.is_none_or(|d| stood as f64 - z > d.stood - d.bit) {
                deepest = Some(Deepest { x, y, stood: stood as f64, bit: z });
            }
        });
        deepest
    }

    /// Lowers every cell `tool` cuts on the move `from` -> `to`. Each is
    /// told to `lowered` with the height it stood at, its squared distance
    /// to the tool's axis along the move, `a t² + b t + c`, as `a`, `b`, `c`,
    /// and its middle.
    fn lower(&mut self, tool: &ToolProfile, from: P3, to: P3, mut lowered: impl FnMut(f32, f64, f64, f64, [f64; 2])) {
        let r = tool.radius;
        let ix0 = (((from[0].min(to[0]) - r - self.start[0]) / self.cell).floor().max(0.0)) as usize;
        let iy0 = (((from[1].min(to[1]) - r - self.start[1]) / self.cell).floor().max(0.0)) as usize;
        let ix1 = (((from[0].max(to[0]) + r - self.start[0]) / self.cell)
            .ceil()
            .min(self.nx as f64)) as usize;
        let iy1 = (((from[1].max(to[1]) + r - self.start[1]) / self.cell)
            .ceil()
            .min(self.ny as f64)) as usize;
        if from[0].max(to[0]) + r < self.start[0] || from[1].max(to[1]) + r < self.start[1] {
            return;
        }

        let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
        let a = dx * dx + dy * dy;
        let dz = to[2] - from[2];

        for iy in iy0..iy1 {
            for ix in ix0..ix1 {
                let [cx, cy] = self.centre(ix, iy);
                // Squared horizontal distance from the cell to the tool axis at
                // parameter t along the move: a t^2 + b t + c.
                let (ex, ey) = (from[0] - cx, from[1] - cy);
                let b = 2.0 * (ex * dx + ey * dy);
                let c = ex * ex + ey * ey;
                if let Some(z) = tool.lowest_over(a, b, c, from[2], dz) {
                    let slot = &mut self.z[iy * self.nx + ix];
                    if (z as f32) < *slot {
                        lowered(*slot, a, b, c, [cx, cy]);
                        *slot = z as f32;
                    }
                }
            }
        }
    }
}

impl HeightMap {
    /// How far into material the part of the tool above `flutes` would go on a
    /// move, before the move cuts: material within its radius that stands both
    /// above its underside there and more than `flutes` above its tip. Such
    /// material the tool would rub away, not cut. 0 where there is none.
    pub fn rubbed(&self, tool: &ToolProfile, from: P3, to: P3, flutes: f64) -> f64 {
        let r = tool.radius;
        if from[0].max(to[0]) + r < self.start[0] || from[1].max(to[1]) + r < self.start[1] {
            return 0.0;
        }
        let ix0 = (((from[0].min(to[0]) - r - self.start[0]) / self.cell).floor().max(0.0)) as usize;
        let iy0 = (((from[1].min(to[1]) - r - self.start[1]) / self.cell).floor().max(0.0)) as usize;
        let ix1 = (((from[0].max(to[0]) + r - self.start[0]) / self.cell)
            .ceil()
            .min(self.nx as f64)) as usize;
        let iy1 = (((from[1].max(to[1]) + r - self.start[1]) / self.cell)
            .ceil()
            .min(self.ny as f64)) as usize;
        let lowest = from[2].min(to[2]);
        let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
        let a = dx * dx + dy * dy;
        let mut most: f64 = 0.0;
        for iy in iy0..iy1 {
            for ix in ix0..ix1 {
                let [cx, cy] = self.centre(ix, iy);
                // The nearest the axis comes to the cell along the move.
                let (ex, ey) = (from[0] - cx, from[1] - cy);
                let t = if a > 0.0 {
                    (-(ex * dx + ey * dy) / a).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let (nx, ny) = (ex + t * dx, ey + t * dy);
                let Some(under) = tool.height((nx * nx + ny * ny).sqrt()) else {
                    continue;
                };
                let above = self.z[iy * self.nx + ix] as f64 - lowest;
                most = most.max(above - under.max(flutes));
            }
        }
        most
    }

    /// How far material beside or under a straight tool of `radius` stands
    /// above its cutting edges on a move, before the move cuts: more than
    /// `flutes` above the lowest its tip is. A wall the tool cuts along stands
    /// right at its side, so the cells up to one past its radius count: the
    /// first whose middle the tool leaves standing. 0 where there is none.
    pub fn beside_the_flutes(&self, radius: f64, from: P3, to: P3, flutes: f64) -> f64 {
        // Level underneath and a cell wider: what it meets is what of the
        // material within that stands above the edges.
        self.rubbed(&ToolProfile::flat(2.0 * (radius + self.cell)), from, to, flutes)
    }

    /// How far material stands above the underside of `shank` on a move,
    /// before the move cuts: of the cells the axis comes within the shank's
    /// reach of, but never within the cutter's `radius`, as those the move
    /// cuts are. The underside over a cell is `shank.from` above the lowest
    /// the tip is while the shank covers the cell, at one end of that stretch
    /// of the move. 0 where there is none.
    pub fn met_by_shank(&self, radius: f64, shank: &Shank, from: P3, to: P3) -> f64 {
        // A hair beyond the radius, past what the cut itself lowers.
        let (inner, outer) = (radius + 1e-6, shank.diameter / 2.0);
        if inner >= outer || from[0].max(to[0]) + outer < self.start[0] || from[1].max(to[1]) + outer < self.start[1] {
            return 0.0;
        }
        let ix0 = (((from[0].min(to[0]) - outer - self.start[0]) / self.cell).floor().max(0.0)) as usize;
        let iy0 = (((from[1].min(to[1]) - outer - self.start[1]) / self.cell).floor().max(0.0)) as usize;
        let ix1 = (((from[0].max(to[0]) + outer - self.start[0]) / self.cell)
            .ceil()
            .min(self.nx as f64)) as usize;
        let iy1 = (((from[1].max(to[1]) + outer - self.start[1]) / self.cell)
            .ceil()
            .min(self.ny as f64)) as usize;
        let (dx, dy, dz) = (to[0] - from[0], to[1] - from[1], to[2] - from[2]);
        let a = dx * dx + dy * dy;
        // A move that goes nowhere across, by less than a micron: the
        // shank covers what it covers all the way.
        let plunge = a < 1e-12;
        let (inner2, outer2) = (inner * inner, outer * outer + 1e-9);
        let mut most: f64 = 0.0;
        for iy in iy0..iy1 {
            for ix in ix0..ix1 {
                let [cx, cy] = self.centre(ix, iy);
                // The squared distance from the cell to the axis at t along
                // the move: a t² + b t + c.
                let (ex, ey) = (from[0] - cx, from[1] - cy);
                let (b, c) = (2.0 * (ex * dx + ey * dy), ex * ex + ey * ey);
                let nearest = if plunge {
                    c
                } else {
                    let t = (-b / (2.0 * a)).clamp(0.0, 1.0);
                    a * t * t + b * t + c
                };
                if nearest <= inner2 || nearest > outer2 {
                    continue;
                }
                // Where the shank covers the cell: between the roots of
                // a t² + b t + c = R², within the move.
                let (lo, hi) = if plunge {
                    (0.0, 1.0)
                } else {
                    let root = (b * b - 4.0 * a * (c - outer2)).max(0.0).sqrt();
                    (
                        ((-b - root) / (2.0 * a)).clamp(0.0, 1.0),
                        ((-b + root) / (2.0 * a)).clamp(0.0, 1.0),
                    )
                };
                let under = from[2] + (dz * lo).min(dz * hi) + shank.from;
                most = most.max(self.z[iy * self.nx + ix] as f64 - under);
            }
        }
        most
    }
}

/// Where a tool widens above its flutes to a shank wider than it cuts:
/// `from` above its tip up, it is `diameter` wide.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shank {
    /// From the tip to where the tool widens, mm.
    pub from: f64,
    /// Its diameter, mm.
    pub diameter: f64,
}

impl Shank {
    /// The shank of `tool` where it is wider than the tool cuts, from its
    /// shoulder, or from where its flutes end where no shoulder is given.
    /// `None` where it is no wider, or neither is known.
    pub fn of(tool: &Tool) -> Option<Self> {
        let from = tool.shoulder_length.or(tool.flute_length)?;
        (tool.shank_diameter > tool.diameter + 1e-9).then_some(Self {
            from,
            diameter: tool.shank_diameter,
        })
    }

    /// What is said of a move where it meets material: the same for every
    /// move of the tool.
    pub fn problem(&self) -> String {
        let num = |v: f64| {
            let s = format!("{:.3}", (v * 1000.0).round() / 1000.0);
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        };
        format!(
            "the shank, {} mm wide from {} mm above the tip, meets material",
            num(self.diameter),
            num(self.from)
        )
    }
}

/// What the simulation checks of a tool above its cutting shape: how long
/// its cutting edges are, and its shank.
#[derive(Debug, Clone, PartialEq)]
pub struct AboveFlutes {
    /// How long its cutting edges are, when known.
    pub flutes: Option<f64>,
    /// Its shank, where it is wider than the tool cuts.
    pub shank: Option<Shank>,
}

impl AboveFlutes {
    pub fn of(tool: &Tool) -> Self {
        Self {
            flutes: tool.flute_length,
            shank: Shank::of(tool),
        }
    }
}

/// A tool as the simulator sees it: a shape turned around its axis. The
/// underside is flat out to `tip_radius`, then rises at `slope` (height per
/// mm of radius) out to `radius`. A corner-rounding bit has `round` instead
/// of a slope: beyond the tip its underside rises along a quarter circle of
/// that radius, steep at the tip and level at the top, and is flat from there.
///
/// A ball end mill has `ball`, the radius of the ball at its tip: its
/// underside is that ball out to its `radius`, which is its `ball` and its
/// `tip_radius` too, with no slope. A reader that does not know `ball` sees
/// it as the cylinder it was simulated as before.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolProfile {
    pub radius: f64,
    /// The radius of the flat tip: the underside is level out to it. For a
    /// ball end mill it is the tool's radius, as for a flat end mill; the
    /// height of a ball's underside does not read it (`ball` does), only the
    /// sweep's list of radii at which the underside changes.
    pub tip_radius: f64,
    pub slope: f64,
    pub round: f64,
    /// The radius of the ball at the tip; 0, and not written, for a tool
    /// that has none.
    #[serde(default, skip_serializing_if = "no_ball")]
    pub ball: f64,
}

fn no_ball(ball: &f64) -> bool {
    *ball == 0.0
}

impl ToolProfile {
    pub fn flat(diameter: f64) -> Self {
        Self {
            radius: diameter / 2.0,
            tip_radius: diameter / 2.0,
            slope: 0.0,
            round: 0.0,
            ball: 0.0,
        }
    }

    /// A corner-rounding bit that cuts a rounded edge of radius `corner`.
    pub fn corner_round(diameter: f64, tip_diameter: f64, corner: f64) -> Self {
        Self {
            radius: diameter / 2.0,
            tip_radius: tip_diameter / 2.0,
            slope: 0.0,
            round: corner,
            ball: 0.0,
        }
    }

    /// A V-bit: `angle` is the included angle in degrees.
    pub fn v_bit(diameter: f64, tip_diameter: f64, angle: f64) -> Self {
        let half = (angle / 2.0).to_radians();
        Self {
            radius: diameter / 2.0,
            tip_radius: tip_diameter / 2.0,
            slope: 1.0 / half.tan(),
            round: 0.0,
            ball: 0.0,
        }
    }

    /// A ball end mill: a ball as wide as the tool.
    pub fn ball(diameter: f64) -> Self {
        Self {
            radius: diameter / 2.0,
            tip_radius: diameter / 2.0,
            slope: 0.0,
            round: 0.0,
            ball: diameter / 2.0,
        }
    }

    /// The same tool with `by` mm taken off its side all round: its underside
    /// stays as it is, as far out as it still reaches.
    fn narrower(&self, by: f64) -> Self {
        let radius = self.radius - by;
        Self {
            radius,
            tip_radius: self.tip_radius.min(radius),
            ..self.clone()
        }
    }

    pub fn of(tool: &Tool) -> Self {
        match tool.kind {
            // A thread mill is its cylinder, as wide as its teeth: the grid
            // of heights cannot hold the thread, an undercut, and what the
            // cylinder sweeps is the hole at the thread's outer width.
            ToolKind::FlatEnd | ToolKind::ThreadMill => Self::flat(tool.diameter),
            ToolKind::BallEnd => Self::ball(tool.diameter),
            // A drill's point is a cone as wide as the drill.
            ToolKind::Drill => {
                Self::v_bit(tool.diameter, 0.0, tool.tip_angle.unwrap_or(118.0))
            }
            ToolKind::VBit => Self::v_bit(
                tool.diameter,
                tool.tip_diameter.unwrap_or(0.0),
                tool.tip_angle.unwrap_or(90.0),
            ),
            ToolKind::CornerRound => Self::corner_round(
                tool.diameter,
                tool.tip_diameter.unwrap_or(0.0),
                tool.corner_radius.unwrap_or(0.0),
            ),
        }
    }

    /// Height of the tool's underside above its tip at radius `r`, or `None`
    /// outside the tool.
    pub fn height(&self, r: f64) -> Option<f64> {
        (r <= self.radius + 1e-9).then(|| {
            if self.ball > 0.0 {
                return self.ball_height(r);
            }
            let beyond = (r - self.tip_radius).max(0.0);
            if self.round > 0.0 {
                // The quarter circle's centre is level with the tip, one radius out.
                let short = (self.round - beyond).max(0.0);
                (self.round * self.round - short * short).sqrt()
            } else {
                beyond * self.slope
            }
        })
    }

    /// The underside of a ball at `r` from the axis: `R − sqrt(R² − r²)`,
    /// worked out as `r² / (R + sqrt(R² − r²))`, which loses nothing to
    /// cancellation near the axis.
    fn ball_height(&self, r: f64) -> f64 {
        let r = r.clamp(0.0, self.ball);
        r * r / (self.ball + (self.ball * self.ball - r * r).max(0.0).sqrt())
    }

    /// How far out from the axis the underside reaches at `depth` above the
    /// tip: the largest radius at which it is no higher than that, never
    /// more than `radius`. 0 below the tip. The inverse of [`Self::height`]
    /// where that rises; where the underside is level (a flat tip, the top of
    /// a rounding) the outer end of the level part.
    pub fn radius_at(&self, depth: f64) -> f64 {
        if !(depth >= 0.0) {
            return 0.0;
        }
        let out = if self.ball > 0.0 {
            if depth < self.ball {
                // r² = 2 R d − d², from R − sqrt(R² − r²) = d.
                (depth * (2.0 * self.ball - depth)).max(0.0).sqrt()
            } else {
                self.radius
            }
        } else if self.round > 0.0 {
            if depth >= self.round {
                self.radius
            } else {
                let short = (self.round * self.round - depth * depth).max(0.0).sqrt();
                self.tip_radius + self.round - short
            }
        } else if self.slope > 0.0 {
            self.tip_radius + depth / self.slope
        } else {
            self.radius
        };
        out.min(self.radius)
    }

    /// Lowest height the tool's underside reaches over one point during a
    /// move, where the point's squared distance to the tool axis is
    /// `a t² + b t + c` and the tip height is `z0 + dz t`, for t in 0..=1.
    /// `None` when the tool never passes over the point.
    ///
    /// The underside height over the point is convex in t on each stretch
    /// where the tool covers it, so the minimum is at an end of the move,
    /// where the tool's edge or tip flat crosses the point, or where the cone
    /// part's slope cancels the move's descent. Those are all tried.
    ///
    /// A ball is exact the same way. Its underside `R − sqrt(R² − r²)` is
    /// convex and rising in r, and r is convex in t, so the height over the
    /// point is convex in t. Inside the ball the height's derivative in t
    /// vanishes where `(2a t + b)² = 4 dz² (R² − q)`, a quadratic in t solved
    /// outright. So the lowest point is among the candidates, with no search.
    pub(crate) fn lowest_over(&self, a: f64, b: f64, c: f64, z0: f64, dz: f64) -> Option<f64> {
        let mut candidates = [f64::NAN; 32];
        candidates[0] = 0.0;
        candidates[1] = 1.0;
        let mut n = 2;
        let mut add = |t: f64| {
            if t > 0.0 && t < 1.0 && n < candidates.len() {
                candidates[n] = t;
                n += 1;
            }
        };

        if a > 0.0 {
            // Where the tool's edge, and the edge of its tip flat, cross the point.
            for radius in [self.radius, self.tip_radius] {
                let disc = b * b - 4.0 * a * (c - radius * radius);
                if disc >= 0.0 {
                    let root = disc.sqrt();
                    add((-b - root) / (2.0 * a));
                    add((-b + root) / (2.0 * a));
                }
            }
            // Closest approach. On a sloped move it is the lowest point only
            // for a cell right under a pointed tip's path, where the height
            // has a kink that none of the other candidates finds reliably.
            add(-b / (2.0 * a));
            if self.slope > 0.0 && dz != 0.0 {
                {
                    // d/dt [dz t + slope * sqrt(q)] = 0, with q = a t² + b t + c.
                    let k2 = self.slope * self.slope;
                    let s2 = dz * dz;
                    let (qa, qb, qc) = (
                        a * (a * k2 - s2),
                        b * (a * k2 - s2),
                        b * b * k2 / 4.0 - s2 * c,
                    );
                    if qa.abs() > 1e-12 {
                        let disc = qb * qb - 4.0 * qa * qc;
                        if disc >= 0.0 {
                            let root = disc.sqrt();
                            for t in [(-qb - root) / (2.0 * qa), (-qb + root) / (2.0 * qa)] {
                                // Squaring added a false root: keep the one where the
                                // distance changes against the descent.
                                if (2.0 * a * t + b) * dz <= 0.0 {
                                    add(t);
                                }
                            }
                        }
                    }
                }
            }
            if self.ball > 0.0 && dz != 0.0 {
                // d/dt [dz t + R − sqrt(R² − q)] = 0: (2a t + b)² = 4 dz² (R² − q),
                // that is a t² + b t + (b² + 4 dz² (c − R²)) / (4 (a + dz²)) = 0.
                let (r2, s2) = (self.ball * self.ball, dz * dz);
                let k = (b * b + 4.0 * s2 * (c - r2)) / (4.0 * (a + s2));
                let disc = b * b - 4.0 * a * k;
                if disc >= 0.0 {
                    let root = disc.sqrt();
                    for t in [(-b - root) / (2.0 * a), (-b + root) / (2.0 * a)] {
                        // Squaring added a false root: keep the one where the
                        // distance changes against the descent.
                        if (2.0 * a * t + b) * dz <= 0.0 {
                            add(t);
                        }
                    }
                }
            }
        }

        let at = |t: f64| {
            let d = (a * t * t + b * t + c).max(0.0).sqrt();
            self.height(d).map(|h| z0 + dz * t + h)
        };
        let mut best: Option<f64> = None;
        for &t in &candidates[..n] {
            if let Some(z) = at(t) {
                best = Some(best.map_or(z, |current: f64| current.min(z)));
            }
        }
        // A rounding bit's underside has no slope to solve for: on a move
        // that also changes height, look for the lowest point along each
        // stretch where the tool covers the cell with its rounded part, then
        // narrow in on it. Over the tip's flat the underside is the line of
        // the move and its ends are candidates already. The error stays far
        // below a hundredth of a millimetre however long the move, for the
        // stretches, not the whole move, are sampled.
        if a > 0.0 && self.round > 0.0 && dz != 0.0 {
            let roots = |radius: f64| {
                let disc = b * b - 4.0 * a * (c - radius * radius);
                (disc > 0.0).then(|| {
                    let root = disc.sqrt();
                    ((-b - root) / (2.0 * a), (-b + root) / (2.0 * a))
                })
            };
            if let Some((edge_in, edge_out)) = roots(self.radius) {
                let (from, to) = (edge_in.max(0.0), edge_out.min(1.0));
                let mut stretches = [(from, to), (1.0, 0.0)];
                if let Some((flat_in, flat_out)) =
                    roots(self.tip_radius).filter(|_| self.tip_radius > 0.0)
                {
                    stretches = [(from, flat_in.min(to)), (flat_out.max(from), to)];
                }
                // Nothing in a span can be lower than the lowest the tip gets
                // there plus the least the underside is at the nearest the
                // axis comes to the cell in it.
                let floor = |lo: f64, hi: f64| {
                    let t_near = (-b / (2.0 * a)).clamp(lo, hi);
                    let near = (a * t_near * t_near + b * t_near + c).max(0.0).sqrt();
                    (z0 + dz * lo).min(z0 + dz * hi) + self.height(near).unwrap_or(0.0)
                };
                for (from, to) in stretches {
                    if from >= to || best.is_some_and(|best| floor(from, to) >= best) {
                        continue;
                    }
                    const STEPS: usize = 8;
                    let step = (to - from) / STEPS as f64;
                    let mut samples = [f64::INFINITY; STEPS + 1];
                    for (k, sample) in samples.iter_mut().enumerate() {
                        *sample = at(from + step * k as f64).unwrap_or(f64::INFINITY);
                    }
                    // Where the underside rises after the closest approach and
                    // falls again, there is a dip of its own beside the one at
                    // the stretch's end: each sample lower than its neighbours
                    // may sit beside a dip between them, so it is narrowed in
                    // on, whichever end of the stretch it is at.
                    for k in 0..=STEPS {
                        let z = samples[k];
                        let before = if k > 0 { samples[k - 1] } else { f64::INFINITY };
                        let after = samples.get(k + 1).copied().unwrap_or(f64::INFINITY);
                        if !z.is_finite() || z > before || z > after {
                            continue;
                        }
                        let (mut lo, mut hi) = (
                            from + step * k.saturating_sub(1) as f64,
                            (from + step * (k + 1) as f64).min(to),
                        );
                        if best.is_some_and(|best| floor(lo, hi) >= best) {
                            continue;
                        }
                        // Golden section: one evaluation to a round.
                        const G: f64 = 0.381_966_011_250_105;
                        let at_or_high = |t: f64| at(t).unwrap_or(f64::INFINITY);
                        let (mut m1, mut m2) = (lo + G * (hi - lo), hi - G * (hi - lo));
                        let (mut z1, mut z2) = (at_or_high(m1), at_or_high(m2));
                        for _ in 0..10 {
                            if z1 < z2 {
                                hi = m2;
                                (m2, z2) = (m1, z1);
                                m1 = lo + G * (hi - lo);
                                z1 = at_or_high(m1);
                            } else {
                                lo = m1;
                                (m1, z1) = (m2, z2);
                                m2 = hi - G * (hi - lo);
                                z2 = at_or_high(m2);
                            }
                        }
                        let z = z.min(z1).min(z2);
                        best = Some(best.map_or(z, |current: f64| current.min(z)));
                    }
                }
            }
        }
        best
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Simulation {
    pub map: HeightMap,
    pub problems: Vec<SimProblem>,
}

/// Cuts a fresh block with an interpreted program. `tools` maps the
/// program's tool numbers to tools; `thickness` is the stock's thickness.
pub fn simulate(
    program: &Interpreted,
    tools: &HashMap<u32, Tool>,
    width: f64,
    height: f64,
    thickness: f64,
    cell: f64,
) -> Simulation {
    let mut map = HeightMap::new(width, height, cell);
    let problems = simulate_onto(&mut map, program, tools, thickness);
    Simulation { map, problems }
}

/// Cuts a block as it already is with an interpreted program: one that was
/// cut before, or has material standing on it. Returns the problems found.
pub fn simulate_onto(
    map: &mut HeightMap,
    program: &Interpreted,
    tools: &HashMap<u32, Tool>,
    thickness: f64,
) -> Vec<SimProblem> {
    simulate_segments(map, &program.segments, tools, thickness)
}

/// Cuts a block as it already is with a stretch of an interpreted program.
pub fn simulate_segments(
    map: &mut HeightMap,
    segments: &[Segment],
    tools: &HashMap<u32, Tool>,
    thickness: f64,
) -> Vec<SimProblem> {
    simulate_segments_timed(map, segments, tools, thickness).0
}

/// How long a stretch of moves cut, and how much of that went through air.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Feeding {
    /// Minutes of moves at a feed, whatever they cut: their length over
    /// their feed. Rapids are not counted.
    pub minutes: f64,
    /// Of those, the minutes of moves that took nothing off the block: the
    /// material they go through is gone already.
    pub air: f64,
}

/// As [`simulate_segments`], with how long its moves at a feed ran and how
/// much of that removed nothing.
///
/// A move counts whole: one that takes anything off, a single cell's worth
/// at one end of a long stretch of air, counts wholly as cutting. So the air
/// is never more than it is, and may be less.
pub fn simulate_segments_timed(
    map: &mut HeightMap,
    segments: &[Segment],
    tools: &HashMap<u32, Tool>,
    thickness: f64,
) -> (Vec<SimProblem>, Feeding) {
    let (problems, feeding, _) = simulate_segments_held(map, segments, tools, thickness, None);
    (problems, feeding)
}

/// As [`simulate_segments_timed`], with the least each tool must stick out of
/// `holder` for it and the spindle to keep off the stock, by tool number:
/// see [`Least`]. Without a holder nothing of it is worked out and the list
/// is empty.
pub fn simulate_segments_held(
    map: &mut HeightMap,
    segments: &[Segment],
    tools: &HashMap<u32, Tool>,
    thickness: f64,
    holder: Option<Holder>,
) -> (Vec<SimProblem>, Feeding, Vec<Least>) {
    run_segments(map, segments, tools, thickness, holder, true)
}

/// Cuts a block as it already is with a stretch of an interpreted program,
/// for what it leaves alone: where its problems are not wanted, its shank is
/// not looked for, nor any holder.
pub fn cut_ahead(map: &mut HeightMap, segments: &[Segment], tools: &HashMap<u32, Tool>, thickness: f64) {
    run_segments(map, segments, tools, thickness, None, false);
}

/// How far material may stand above a shank's underside before it is
/// reported, mm. The underside is flat and a cell's height is a height, so
/// it is no more than a rounding's worth.
pub(crate) const SHANK_SLACK: f64 = 0.05;

/// How far material may stand above where a straight tool's cutting edges
/// end before it is reported, mm: what the file's thousandths and the
/// grid's heights round off.
pub(crate) const FLUTE_SLACK: f64 = 0.002;

/// How far into the side of the tool material may reach on a rapid move
/// before it is reported, mm. A bit that comes down fast beside a wall cut
/// at the level above touches that wall, and where it is is known only so
/// well: the areas of two levels of one wall may lie a hundredth apart at a
/// corner, the file follows its path to within
/// [`crate::toolpath::ARC_FIT_TOLERANCE`], [`crate::toolpath::THIN_TOLERANCE`]
/// and its thousandths, and an arc is cut here along chords up to
/// [`crate::gcode::ARC_TOLERANCE`] inside it. What the file and the chords
/// round off is 0.0164 at most; with the hundredth between two areas all of
/// it one way would be more than this, but the widest met, over 10,800
/// pockets down to a part, was 0.0112. The build counts a tool as standing
/// over what is cleared to within as much as this (`STANDS_WITHIN`). Only
/// the side is let off: material further in under the tool is reported
/// however thin.
pub(crate) const RAPID_SLACK: f64 = 0.02;

#[cfg(test)]
thread_local! {
    static EXACT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// For tests: `run`, with every rapid move simulated on this thread judged
/// with no slack, so that the least wood at the bit's side is reported:
/// for what keeps the bit off wood by less than [`RAPID_SLACK`]. A thread
/// `run` starts judges with the slack, unless it asks for this itself.
#[cfg(test)]
pub(crate) fn with_no_rapid_slack<T>(run: impl FnOnce() -> T) -> T {
    // Put back whatever comes of it, for a test run after on this thread.
    struct AsItWas(bool);
    impl Drop for AsItWas {
        fn drop(&mut self) {
            EXACT.with(|e| e.set(self.0));
        }
    }
    let _as_it_was = AsItWas(EXACT.with(|e| e.replace(true)));
    run()
}

/// [`RAPID_SLACK`], but none in a test that asks for that.
fn rapid_slack() -> f64 {
    #[cfg(test)]
    if EXACT.with(|e| e.get()) {
        return 0.0;
    }
    RAPID_SLACK
}

/// The one run of the moves behind the functions above: with `holder`, the
/// least stick-out of each tool is worked out; with `shanks`, a shank wider
/// than its tool cuts is looked for.
fn run_segments(
    map: &mut HeightMap,
    segments: &[Segment],
    tools: &HashMap<u32, Tool>,
    thickness: f64,
    holder: Option<Holder>,
    shanks: bool,
) -> (Vec<SimProblem>, Feeding, Vec<Least>) {
    let mut holding = holder.map(|holder| holder::Holding::new(map, holder, tools));
    let mut feeding = Feeding::default();
    let mut problems: Vec<SimProblem> = Vec::new();
    // One report per line and kind is enough to find the cause.
    let mut report = |problem: SimProblem| {
        if problems.len() < 50
            && !problems
                .iter()
                .any(|p| p.line == problem.line && p.message == problem.message)
        {
            problems.push(problem);
        }
    };
    let mut profiles: HashMap<u32, Option<(ToolProfile, AboveFlutes)>> = HashMap::new();
    // The highest material of the block, found when a tool with a shank
    // first cuts: cutting only lowers it, so no shank whose underside stays
    // above it meets anything, and the cells are not looked at.
    let mut top: Option<f64> = None;

    let pace = progress::every(segments.len());
    for (at, segment) in segments.iter().enumerate() {
        progress::turn(Stage::Cut, at, segments.len(), pace);
        let Segment {
            from,
            to,
            rapid,
            tool,
            line,
            ..
        } = *segment;
        if segment.turns.is_some() {
            report(SimProblem::new(ProblemKind::Turning, line, TURNS_ON_FLAT));
            continue;
        }
        let entry = profiles.entry(tool).or_insert_with(|| {
            tools
                .get(&tool)
                .map(|t| {
                    let mut above = AboveFlutes::of(t);
                    if !shanks {
                        above.shank = None;
                    }
                    (ToolProfile::of(t), above)
                })
        });
        let Some((profile, above)) = entry else {
            report(SimProblem::new(ProblemKind::NoTool, line, format!("tool T{tool} is used but not defined")));
            continue;
        };

        let lowest = from[2].min(to[2]);
        if let Some(holding) = &mut holding {
            holding.before(map, tool, profile.radius, from, to, line);
        }
        if !rapid {
            if lowest < -thickness - 1e-9 {
                report(SimProblem::new(
                    ProblemKind::Bottom,
                    line,
                    format!(
                        "cuts {:.2} mm below the bottom of the stock",
                        -thickness - lowest
                    ),
                ));
            }
            if let Some(flutes) = above.flutes {
                // A V-bit or a corner-rounding bit may go deeper than its
                // flutes where the material above has been taken already, as a
                // wide chamfer's layers do: what counts is material its part
                // above the flutes would take. Allowing for a cell's width,
                // over which its flank rises at its slope.
                //
                // A straight tool likewise, a ball end mill among them, whose
                // side is straight above its ball: it may go deeper than its edges
                // are long where the material round it is gone down to them,
                // as in a pocket cleared before. Buried past them along a
                // wall, it rubs. No deeper than they are long, it never does.
                let shaped = profile.slope > 0.0 || profile.round > 0.0;
                let rubs = if shaped {
                    let slack = map.cell * profile.slope.max(1.0) + 0.02;
                    map.rubbed(profile, from, to, flutes) > slack
                } else {
                    -lowest > flutes + 1e-9
                        && map.beside_the_flutes(profile.radius, from, to, flutes) > FLUTE_SLACK
                };
                if rubs {
                    let said = format!("cuts {:.2} mm deep, but the tool's cutting edges are only {flutes:.2} mm long", -lowest);
                    report(SimProblem::new(ProblemKind::Flutes, line, said));
                }
            }
            if let Some(shank) = above.shank {
                let top = *top.get_or_insert_with(|| {
                    map.z.iter().fold(f32::NEG_INFINITY, |m, &z| m.max(z)) as f64
                });
                if lowest + shank.from + SHANK_SLACK < top
                    && map.met_by_shank(profile.radius, &shank, from, to) > SHANK_SLACK
                {
                    report(SimProblem::new(ProblemKind::Shank, line, shank.problem()));
                    // Said once for the tool, at the first line: on every
                    // line it would crowd out what comes later.
                    above.shank = None;
                }
            }
        }
        if rapid {
            if let Some(deepest) = map.cut_at_rapid(profile, from, to) {
                report(SimProblem::rapid(line, RapidAt { from, to, tool, deepest }));
            }
            continue;
        }
        let removed = map.cut(profile, from, to);
        if segment.feed > 0.0 {
            let minutes = segment.length() / segment.feed;
            feeding.minutes += minutes;
            if !removed {
                feeding.air += minutes;
            }
        }
    }
    (problems, feeding, holding.map_or_else(Vec::new, holder::Holding::leasts))
}

/// Material no thicker than this over the stock's bottom, mm, is cut right
/// through. After a turn, material no thicker than this between the side up
/// and the underside is open (see [`crate::views`]).
pub(crate) const THROUGH: f64 = 1e-4;

/// A piece no wider than this many cells anywhere is a sliver: it is not
/// said to be cut free.
pub const NARROWEST: usize = 2;

/// Material of the stock that hangs together: cells that are not cut right
/// through, each joined to those beside it. Two that touch only corner to
/// corner are not joined.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    /// How many cells it has.
    pub cells: usize,
    /// Its area, mm².
    pub area: f64,
    /// Its box, `[x0, y0, x1, y1]` mm: the outer edges of its outermost cells.
    pub bounds: [f64; 4],
    /// Its first cell, row by row from Y = 0.
    pub first: usize,
    /// Somewhere it is [`NARROWEST`] cells wide both ways: it is no sliver.
    pub wide: bool,
    /// How many of its cells lie on the edge of the grid: the board's edge,
    /// where it is held.
    pub edge: usize,
}

impl Piece {
    /// Its box's width and height, mm.
    pub fn size(&self) -> [f64; 2] {
        let [x0, y0, x1, y1] = self.bounds;
        [x1 - x0, y1 - y0]
    }

    /// The middle of its box, mm.
    pub fn middle(&self) -> [f64; 2] {
        let [x0, y0, x1, y1] = self.bounds;
        [(x0 + x1) / 2.0, (y0 + y1) / 2.0]
    }
}

/// The pieces of material of a map, and which piece each cell is in.
#[derive(Debug, Clone, PartialEq)]
pub struct Pieces {
    /// Per cell, row by row, the piece it is in, counted from 1; 0 where it
    /// is cut right through.
    pub of: Vec<u32>,
    pub pieces: Vec<Piece>,
}

#[cfg(test)]
thread_local! {
    /// How many times this thread has looked for the pieces of a map.
    pub(crate) static SEARCHES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

impl Pieces {
    /// The pieces of a grid `nx` cells wide with `cell` mm cells, `material`
    /// saying for each cell, row by row, whether material is there.
    pub fn find(solid: &[bool], nx: usize, cell: f64) -> Pieces {
        Pieces::find_on(solid, nx, cell, [0.0; 2])
    }

    /// As [`Pieces::find`], on a grid whose first cell begins at `start`.
    fn find_on(solid: &[bool], nx: usize, cell: f64, start: [f64; 2]) -> Pieces {
        #[cfg(test)]
        SEARCHES.with(|s| s.set(s.get() + 1));
        let ny = solid.len() / nx.max(1);
        let mut of = vec![0u32; solid.len()];
        let mut pieces: Vec<Piece> = Vec::new();
        let mut stack: Vec<usize> = Vec::new();
        for first in 0..solid.len() {
            if !solid[first] || of[first] != 0 {
                continue;
            }
            let label = pieces.len() as u32 + 1;
            let (mut cells, mut edge, mut lo, mut hi) = (0, 0, [usize::MAX; 2], [0usize; 2]);
            of[first] = label;
            stack.push(first);
            while let Some(at) = stack.pop() {
                let (ix, iy) = (at % nx, at / nx);
                cells += 1;
                if ix == 0 || iy == 0 || ix + 1 == nx || iy + 1 == ny {
                    edge += 1;
                }
                lo = [lo[0].min(ix), lo[1].min(iy)];
                hi = [hi[0].max(ix), hi[1].max(iy)];
                let mut join = |next: usize| {
                    if solid[next] && of[next] == 0 {
                        of[next] = label;
                        stack.push(next);
                    }
                };
                if ix > 0 {
                    join(at - 1);
                }
                if ix + 1 < nx {
                    join(at + 1);
                }
                if iy > 0 {
                    join(at - nx);
                }
                if iy + 1 < ny {
                    join(at + nx);
                }
            }
            pieces.push(Piece {
                cells,
                area: cells as f64 * cell * cell,
                bounds: [
                    start[0] + lo[0] as f64 * cell,
                    start[1] + lo[1] as f64 * cell,
                    start[0] + (hi[0] + 1) as f64 * cell,
                    start[1] + (hi[1] + 1) as f64 * cell,
                ],
                first,
                wide: false,
                edge,
            });
        }
        // Wide where some block of cells, as many as the narrowest a side,
        // is material throughout: joined, they are one piece's.
        let n = NARROWEST;
        if nx >= n && ny >= n {
            for iy in 0..=ny - n {
                for ix in 0..=nx - n {
                    let at = iy * nx + ix;
                    let label = of[at];
                    if label == 0 || pieces[label as usize - 1].wide {
                        continue;
                    }
                    if (0..n).all(|j| (0..n).all(|i| solid[at + j * nx + i])) {
                        pieces[label as usize - 1].wide = true;
                    }
                }
            }
        }
        Pieces { of, pieces }
    }

    /// The board: the piece with the most cells on the edge of the grid,
    /// since that is where a board is held. Of two with as much edge, or
    /// where none reaches it, the largest; of two as large, the first.
    pub fn board(&self) -> Option<usize> {
        self.board_among(0..self.pieces.len())
    }

    /// The board by the same rule, of the pieces `among`.
    fn board_among(&self, among: impl IntoIterator<Item = usize>) -> Option<usize> {
        let rank = |k: usize| (self.pieces[k].edge, self.pieces[k].cells);
        let mut best: Option<usize> = None;
        for k in among {
            if best.is_none_or(|b| rank(k) > rank(b)) {
                best = Some(k);
            }
        }
        best
    }
}

impl HeightMap {
    /// Where there is material: each cell, row by row, that is not cut right
    /// through a stock `bottom` mm thick.
    pub fn material(&self, bottom: f64) -> Vec<bool> {
        let through = (-bottom + THROUGH) as f32;
        self.z.iter().map(|&z| z > through).collect()
    }
}

/// Whether any of `segments` goes down to the bottom of a stock `bottom` mm
/// thick: only such moves can cut it right through anywhere.
pub fn reaches_bottom(segments: &[Segment], bottom: f64) -> bool {
    segments
        .iter()
        .any(|s| s.from[2].min(s.to[2]) <= -bottom + THROUGH)
}

/// What a cut has cut free of the board: the pieces of material after it, where
/// there is material as `after` says, that were part of the board before it,
/// where there was material as `before` says, but for the one of them that is
/// the board now, by the rule of [`Pieces::board`]. Of a grid `nx` cells wide
/// with `cell` mm cells. Slivers are left out; the largest comes first. A
/// piece that was loose before is not cut free again, nor can it be the
/// board now.
pub fn cut_free(before: &[bool], after: &[bool], nx: usize, cell: f64) -> Vec<Piece> {
    cut_free_found(before, after, nx, cell, [0.0; 2]).0
}

/// As [`cut_free`], with the pieces of the material after the cut, by which a
/// piece cut free is known by its cells: `of[cell] == of[piece.first]`. None
/// where nothing was looked for. The grid's first cell begins at `start`.
pub fn cut_free_found(before: &[bool], after: &[bool], nx: usize, cell: f64, start: [f64; 2]) -> (Vec<Piece>, Option<Pieces>) {
    let now = Pieces::find_on(after, nx, cell, start);
    // Only where there is more than one piece, and one of them is no
    // sliver, is the material before looked at.
    if now.pieces.len() < 2 || !now.pieces.iter().any(|p| p.wide) {
        return (Vec::new(), None);
    }
    let was = Pieces::find(before, nx, cell);
    let Some(was_board) = was.board() else {
        return (Vec::new(), None);
    };
    // Cutting takes material away: all of a piece was in one piece before.
    let of_board: Vec<usize> = (0..now.pieces.len())
        .filter(|&k| was.of[now.pieces[k].first] == was_board as u32 + 1)
        .collect();
    let board = now.board_among(of_board.iter().copied());
    let mut freed: Vec<Piece> = of_board
        .into_iter()
        .filter(|&k| Some(k) != board && now.pieces[k].wide)
        .map(|k| now.pieces[k].clone())
        .collect();
    freed.sort_by(|a, b| b.cells.cmp(&a.cells).then(a.first.cmp(&b.first)));
    (freed, Some(now))
}

/// What is said of the pieces a file or a step cuts free, largest first:
/// how many, and of the largest its size and the middle of its box, which
/// are those of its cells and so about right, to a cell. `None` when there
/// are none. `own_board`: they are cut from a board of their
/// own, whose place is said in that board's millimetres.
pub fn cut_free_check(freed: &[Piece], own_board: bool) -> Option<String> {
    let largest = freed.first()?;
    let tenth = |v: f64| {
        let s = format!("{:.1}", (v * 10.0).round() / 10.0 + 0.0);
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    };
    let [w, h] = largest.size();
    let [x, y] = largest.middle();
    let on = if own_board { " on its board" } else { "" };
    let what = format!(
        "about {} by {} mm, with its middle at X {} Y {} mm{on}",
        tenth(w),
        tenth(h),
        tenth(x),
        tenth(y)
    );
    Some(if freed.len() == 1 {
        format!("One piece is cut free, {what}: it is loose once cut and can be thrown by the tool.")
    } else {
        format!(
            "{} pieces are cut free, the largest {what}: they are loose once cut and can be thrown by the tool.",
            freed.len()
        )
    })
}

/// Of a piece cut free: the parts it is whole, and those it is a piece of,
/// by their names.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OfParts<'a> {
    pub whole: Vec<&'a str>,
    pub pieces_of: Vec<&'a str>,
}

/// What is said of the pieces a step cuts free where some of them are parts
/// of the drawing's models, or pieces of them: `parts` gives, for each piece
/// of `freed`, what it is of them. A piece that is a whole part is said
/// first, by its part; then the pieces of parts, part by part; then the rest
/// as more, as [`cut_free_check`] says them. Every sentence keeps "is cut
/// free, " or "are cut free, ". Where no piece is of a part, what
/// [`cut_free_check`] says.
pub fn cut_free_check_naming(freed: &[Piece], parts: &[OfParts]) -> Option<String> {
    if parts.iter().all(|p| p.whole.is_empty() && p.pieces_of.is_empty()) {
        return cut_free_check(freed, false);
    }
    let what = |piece: &Piece| {
        let tenth = |v: f64| {
            let s = format!("{:.1}", (v * 10.0).round() / 10.0 + 0.0);
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        };
        let ([w, h], [x, y]) = (piece.size(), piece.middle());
        format!("about {} by {} mm, with its middle at X {} Y {} mm", tenth(w), tenth(h), tenth(x), tenth(y))
    };
    let named = |names: &[&str]| {
        let quoted: Vec<String> = names.iter().map(|n| format!("\"{n}\"")).collect();
        match quoted.len() {
            1 => format!("the part {}", quoted[0]),
            n => format!("the parts {} and {}", quoted[..n - 1].join(", "), quoted[n - 1]),
        }
    };
    let loose = "loose once cut and can be thrown by the tool.";
    let mut said = Vec::new();
    for (piece, of) in freed.iter().zip(parts) {
        match of.whole.len() {
            0 => {}
            1 => said.push(format!("The part \"{}\" is cut free, {}: it is {loose}", of.whole[0], what(piece))),
            _ => {
                let names = named(&of.whole);
                said.push(format!("The{} are cut free together, {}: they are {loose}", &names[3..], what(piece)))
            }
        }
    }
    // The pieces of parts, part by part, largest first.
    let mut groups: Vec<(&Vec<&str>, Vec<&Piece>)> = Vec::new();
    for (piece, of) in freed.iter().zip(parts) {
        if !of.whole.is_empty() || of.pieces_of.is_empty() {
            continue;
        }
        match groups.iter_mut().find(|(names, _)| **names == of.pieces_of) {
            Some((_, pieces)) => pieces.push(piece),
            None => groups.push((&of.pieces_of, vec![piece])),
        }
    }
    for (names, pieces) in &groups {
        let of = named(names);
        said.push(match pieces.len() {
            1 => format!("A piece of {of} is cut free, {}: it is {loose}", what(pieces[0])),
            n => format!("{n} pieces of {of} are cut free, the largest {}: they are {loose}", what(pieces[0])),
        });
    }
    let rest: Vec<&Piece> = freed
        .iter()
        .zip(parts)
        .filter(|(_, of)| of.whole.is_empty() && of.pieces_of.is_empty())
        .map(|(p, _)| p)
        .collect();
    match rest.len() {
        0 => {}
        1 => said.push(format!("One more piece is cut free, {}: it is {loose}", what(rest[0]))),
        n => said.push(format!("{n} more pieces are cut free, the largest {}: they are {loose}", what(rest[0]))),
    }
    Some(said.join(" "))
}

/// Of a sentence that pieces are cut free: the largest's width, height and
/// the middle of its box, mm.
#[cfg(test)]
pub(crate) fn said_size_and_place(said: &str) -> [f64; 4] {
    let number = |after: &str| -> f64 {
        let at = said.find(after).unwrap_or_else(|| panic!("{said}")) + after.len();
        said[at..]
            .split(' ')
            .next()
            .unwrap()
            .parse()
            .unwrap_or_else(|_| panic!("{said}"))
    };
    [number(" about "), number(" by "), number(" at X "), number(" Y ")]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gcode::interpret;
    use crate::tools::fixtures::{end_mill, v_bit};

    const CELL: f64 = 0.05;

    fn close(actual: f32, expected: f64, tolerance: f64) {
        assert!(
            (actual as f64 - expected).abs() <= tolerance,
            "{actual} is not within {tolerance} of {expected}"
        );
    }

    #[test]
    fn flat_tool_cuts_a_slot_exactly_as_wide_as_itself() {
        let mut map = HeightMap::new(30.0, 20.0, CELL);
        assert!(map.cut(
            &ToolProfile::flat(4.0),
            [5.0, 10.0, -1.5],
            [25.0, 10.0, -1.5]
        ));
        for iy in 0..map.ny {
            for ix in 0..map.nx {
                let [x, y] = map.centre(ix, iy);
                // Distance from the cell to the slot's centre line.
                let d = if x < 5.0 {
                    (x - 5.0).hypot(y - 10.0)
                } else if x > 25.0 {
                    (x - 25.0).hypot(y - 10.0)
                } else {
                    (y - 10.0).abs()
                };
                let expected = if d <= 2.0 { -1.5 } else { 0.0 };
                assert_eq!(
                    map.at(ix, iy) as f64,
                    expected,
                    "at ({x}, {y}), {d} from the centre line"
                );
            }
        }
    }

    #[test]
    fn v_bit_cuts_a_groove_with_its_own_cross_section() {
        // 60 degree bit with a 0.1 mm tip flat, tip 2 mm below the surface.
        let tool = ToolProfile::v_bit(12.0, 0.1, 60.0);
        let mut map = HeightMap::new(30.0, 20.0, CELL);
        map.cut(&tool, [5.0, 10.0, -2.0], [25.0, 10.0, -2.0]);
        let slope = 1.0 / 30f64.to_radians().tan();
        for iy in 0..map.ny {
            let [_, y] = map.centre(300, iy);
            let d = (y - 10.0).abs();
            let expected = (-2.0 + (d - 0.05).max(0.0) * slope).min(0.0);
            close(map.at(300, iy), expected, 1e-5);
        }
        // Width at the surface: tip flat plus 2 mm depth on each wall.
        let half_width = 0.05 + 2.0 * 30f64.to_radians().tan();
        assert!(map.sample(15.0, 10.0 + half_width - 0.06).unwrap() < 0.0);
        assert_eq!(map.sample(15.0, 10.0 + half_width + 0.06).unwrap(), 0.0);
    }

    #[test]
    fn a_corner_rounding_bit_cuts_a_quarter_circle() {
        // Radius 3 on a 2 mm tip, tip 3 mm below the surface.
        let tool = ToolProfile::corner_round(8.0, 2.0, 3.0);
        let mut map = HeightMap::new(30.0, 20.0, CELL);
        map.cut(&tool, [5.0, 10.0, -3.0], [25.0, 10.0, -3.0]);
        for iy in 0..map.ny {
            let [_, y] = map.centre(300, iy);
            let d = (y - 10.0).abs();
            let expected = if d <= 1.0 {
                -3.0
            } else if d <= 4.0 {
                // On the circle of radius 3 centred 4 mm out, at the tip's height.
                -3.0 + (9.0 - (4.0 - d) * (4.0 - d)).sqrt()
            } else {
                0.0
            };
            close(map.at(300, iy), expected, 1e-5);
        }
    }

    #[test]
    fn a_sloped_flat_tool_move_leaves_its_deepest_reach_at_each_point() {
        // Ramp from the surface down to -2 over 20 mm, tool diameter 4.
        let mut map = HeightMap::new(30.0, 20.0, CELL);
        map.cut(
            &ToolProfile::flat(4.0),
            [5.0, 10.0, 0.0],
            [25.0, 10.0, -2.0],
        );
        // On the centre line the deepest point of the flat bottom is its
        // leading edge, 2 mm ahead of the axis.
        for x in [8.0_f64, 12.0, 18.0, 22.0] {
            let leading: f64 = ((x + 2.0).min(25.0) - 5.0) / 20.0 * -2.0;
            let cell_x = ((x / CELL) as usize as f64 + 0.5) * CELL;
            let exact: f64 = ((cell_x + 2.0).min(25.0) - 5.0) / 20.0 * -2.0;
            // Cell centres sit 0.025 mm off the centre line, which shortens the reach a hair.
            close(map.sample(x, 10.0).unwrap(), exact, 1e-4);
            assert!((exact - leading).abs() < 0.01);
        }
    }

    #[test]
    fn a_sloped_v_bit_move_matches_a_brute_force_sweep() {
        let tool = ToolProfile::v_bit(6.0, 0.2, 60.0);
        let (from, to) = ([4.0, 3.0, -0.5], [16.0, 9.0, -3.0]);
        let mut map = HeightMap::new(20.0, 12.0, 0.1);
        map.cut(&tool, from, to);
        for iy in 0..map.ny {
            for ix in 0..map.nx {
                let [x, y] = map.centre(ix, iy);
                let mut brute = 0.0f64;
                for k in 0..=4000 {
                    let t = k as f64 / 4000.0;
                    let p = [
                        from[0] + (to[0] - from[0]) * t,
                        from[1] + (to[1] - from[1]) * t,
                        from[2] + (to[2] - from[2]) * t,
                    ];
                    if let Some(h) = tool.height((p[0] - x).hypot(p[1] - y)) {
                        brute = brute.min(p[2] + h);
                    }
                }
                // The exact answer can only be at or below a sampled sweep, and close to it.
                let exact = map.at(ix, iy) as f64;
                assert!(
                    exact <= brute + 1e-6 && brute - exact < 0.01,
                    "at ({x}, {y}): exact {exact}, brute force {brute}"
                );
            }
        }
    }

    #[test]
    fn a_plunge_cuts_the_tool_footprint() {
        let mut map = HeightMap::new(10.0, 10.0, CELL);
        map.cut(&ToolProfile::flat(3.0), [5.0, 5.0, 2.0], [5.0, 5.0, -1.0]);
        close(map.sample(5.0, 5.0).unwrap(), -1.0, 1e-6);
        close(map.sample(6.4, 5.0).unwrap(), -1.0, 1e-6);
        assert_eq!(map.sample(6.6, 5.0).unwrap(), 0.0);
    }

    #[test]
    fn cutting_never_raises_the_surface_and_order_does_not_matter() {
        let tool = ToolProfile::flat(3.0);
        let moves = [
            ([2.0, 2.0, -2.0], [8.0, 8.0, -2.0]),
            ([2.0, 8.0, -1.0], [8.0, 2.0, -1.0]),
        ];
        let mut forward = HeightMap::new(10.0, 10.0, CELL);
        let mut backward = forward.clone();
        for (from, to) in moves {
            forward.cut(&tool, from, to);
        }
        for (from, to) in moves.iter().rev() {
            backward.cut(&tool, *from, *to);
        }
        assert_eq!(forward, backward);
        assert!(forward.z.iter().all(|z| *z <= 0.0));
        close(forward.sample(5.0, 5.0).unwrap(), -2.0, 1e-6);
    }

    #[test]
    fn moves_outside_the_stock_are_ignored() {
        let mut map = HeightMap::new(10.0, 10.0, CELL);
        assert!(!map.cut(
            &ToolProfile::flat(3.0),
            [-20.0, -20.0, -1.0],
            [-10.0, -20.0, -1.0]
        ));
        assert!(!map.cut(
            &ToolProfile::flat(3.0),
            [50.0, 5.0, -1.0],
            [60.0, 5.0, -1.0]
        ));
        assert!(map.z.iter().all(|z| *z == 0.0));
    }

    fn tools() -> HashMap<u32, Tool> {
        HashMap::from([(7, end_mill()), (8, v_bit())])
    }

    fn run(body: &str) -> Simulation {
        let text = format!("G90 G94\nG21\nM6 T7\nS12000 M3\nG54\nG0 X10.000 Y10.000\nG0 Z5.000\n{body}G0 Z5.000\nM5\nG28\nM30\n");
        simulate(&interpret(&text).unwrap(), &tools(), 40.0, 20.0, 10.0, 0.1)
    }

    #[test]
    fn a_clean_program_cuts_with_no_problems() {
        let sim = run("G1 Z-1.000 F90\nG1 X30.000 F600\n");
        assert_eq!(sim.problems, []);
        close(sim.map.sample(20.0, 10.0).unwrap(), -1.0, 1e-6);
        assert_eq!(sim.map.sample(20.0, 15.0).unwrap(), 0.0);
    }

    #[test]
    fn a_rapid_through_the_stock_is_reported_with_its_line() {
        let sim = run("G1 Z-1.000 F90\nG0 X30.000\n");
        let said: Vec<_> = sim.problems.iter().map(|p| (p.line, p.message.as_str(), p.kind)).collect();
        assert_eq!(said, [(9, "a rapid move goes through the stock", ProblemKind::Rapid)]);
    }

    /// The lines a rapid move through the stock is reported on, cutting
    /// `body` with `tool` on a block 40 by 20, on cells of 0.1 mm.
    fn rapid_lines(tool: Tool, body: &str) -> Vec<u32> {
        let text = format!("G90 G94\nG21\nM6 T7\nS12000 M3\nG54\nG0 X10.000 Y10.000\nG0 Z5.000\n{body}G0 Z5.000\nM5\nG28\nM30\n");
        let sim = simulate(&interpret(&text).unwrap(), &HashMap::from([(7, tool)]), 40.0, 20.0, 10.0, 0.1);
        sim.problems
            .iter()
            .filter(|p| p.message == "a rapid move goes through the stock")
            .map(|p| p.line)
            .collect()
    }

    /// A wall cut at one level is touched, not cut through, by a bit that
    /// comes down fast beside it for the next: a hundredth of a millimetre
    /// is where the wall is known to. If this fails, files that are right
    /// are said not to be run, or one that rapids into a wall is let by.
    #[test]
    fn a_rapid_down_beside_a_wall_is_reported_only_past_the_slack() {
        // Ø3.175: its side along the slot at Y 10.062 is at 11.6495, just
        // short of the cells whose middles are at 11.65.
        let beside = |y: &str| {
            let body = format!("G1 Y10.062 F600\nG1 Z-2.000 F90\nG1 X30.000 F600\nG0 Z5.000\nG0 X20.050 Y{y}\nG0 Z-1.000\n");
            let text = format!("G90 G94\nG21\nM6 T7\nS12000 M3\nG54\nG0 X10.000 Y10.000\nG0 Z5.000\n{body}G0 Z5.000\nM5\nG28\nM30\n");
            let sim = simulate(&interpret(&text).unwrap(), &tools(), 40.0, 20.0, 10.0, 0.1);
            // What it touches is taken off all the same.
            assert!((sim.map.sample(20.05, 11.65).unwrap() + 1.0).abs() < 1e-6, "Y{y}");
            rapid_lines(end_mill(), &body)
        };
        for y in ["10.063", "10.070", "10.080"] {
            assert_eq!(beside(y), [0u32; 0], "Y{y}");
        }
        for y in ["10.090", "10.100", "10.500"] {
            assert_eq!(beside(y), [13], "Y{y}");
        }
    }

    /// Only the tool's side is let off. Under it, and on the way across,
    /// wood is reported however little of it there is; and so is what the
    /// flank or the point of a shaped bit goes through.
    #[test]
    fn a_rapid_through_a_skin_or_a_thin_wall_is_reported() {
        // Over a floor cut 1 mm deep, a hundredth into it.
        let skin = "G1 Z-1.000 F90\nG1 X30.000 F600\nG0 Z5.000\nG0 X20.000\nG0 Z-1.010\n";
        assert_eq!(rapid_lines(end_mill(), skin), [12]);
        // Along a slot and through a wall 0.1 mm thick left across it.
        let wall = "G1 Z-2.000 F90\nG1 X20.000 F600\nG0 Z5.000\nG0 X23.275\nG1 Z-2.000 F90\nG1 X30.000 F600\nG0 X10.000\n";
        assert_eq!(rapid_lines(end_mill(), wall), [14]);
        // A V-bit let down fast where nothing is cut, its point only just in.
        assert_eq!(rapid_lines(v_bit(), "G0 X20.050 Y10.050\nG0 Z-0.010\n"), [9]);
        let ball = Tool { kind: ToolKind::BallEnd, ..end_mill() };
        assert_eq!(rapid_lines(ball, "G0 X20.050 Y10.050\nG0 Z-0.010\n"), [9]);
    }

    /// However a rapid move goes, down, across or aslant, and whatever the
    /// tool, the stock is left as a cut on the same way leaves it, and the
    /// move is said to go through it just where a tool narrower by the slack
    /// would take something off. If this fails, the stock after a file hangs
    /// on what is let off, or a slanted rapid is judged otherwise than one
    /// straight down.
    #[test]
    fn a_rapid_leaves_the_stock_as_a_cut_does_and_is_judged_by_a_narrower_tool() {
        let tools = [
            ToolProfile::flat(3.175),
            ToolProfile::flat(0.4),
            ToolProfile::ball(3.0),
            ToolProfile::v_bit(6.0, 0.2, 60.0),
            ToolProfile::v_bit(6.0, 0.0, 90.0),
            ToolProfile::corner_round(8.0, 2.0, 3.0),
        ];
        // Places from a fixed sequence, the same each time.
        let mut state = 7u64;
        let mut next = |low: f64, high: f64| {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            low + (high - low) * ((state >> 33) as f64 / (1u64 << 31) as f64)
        };
        let (mut said, mut let_off) = (0, 0);
        for tool in &tools {
            let mut map = HeightMap::new(30.0, 20.0, 0.1);
            for k in 0..120 {
                let from = [next(-2.0, 32.0), next(-2.0, 22.0), next(-4.0, 1.0)];
                let mut to = [next(-2.0, 32.0), next(-2.0, 22.0), next(-4.0, 1.0)];
                // Every third straight down, every third a hair beside the last.
                if k % 3 == 0 {
                    to = [from[0], from[1], to[2]];
                }
                let beside = |p: P3| [p[0] + 0.012, p[1] - 0.009, p[2]];
                for (a, b) in [(from, to), (beside(from), beside(to))] {
                    let (mut cut, mut narrow) = (map.clone(), map.clone());
                    let removed = cut.cut(tool, a, b);
                    let inner = narrow.cut(&tool.narrower(RAPID_SLACK), a, b);
                    let through = map.cut_at_rapid(tool, a, b).is_some();
                    assert_eq!(through, inner, "{tool:?} {a:?} {b:?}");
                    assert!(map.z == cut.z, "{tool:?} {a:?} {b:?}");
                    said += usize::from(through);
                    let_off += usize::from(removed && !through);
                }
            }
        }
        assert!(said > 100 && let_off > 10, "{said} said, {let_off} let off");
    }

    /// The slack is no less than what the file and the arcs of this
    /// simulation may be off by together.
    #[test]
    fn the_slack_of_a_rapid_holds_what_the_file_rounds_off() {
        use crate::toolpath::{ARC_FIT_TOLERANCE, THIN_TOLERANCE};
        // Two places to the thousandth, each half of one off both ways.
        let places = 2.0 * 0.0005 * std::f64::consts::SQRT_2;
        assert!(RAPID_SLACK >= ARC_FIT_TOLERANCE + THIN_TOLERANCE + crate::gcode::ARC_TOLERANCE + places);
    }

    /// A rapid straight down into uncut stock is reported wherever between
    /// the cells the bit stands, however thin the bit: wherever it takes
    /// anything off at all. If this fails, a thin bit driven fast into solid
    /// material goes unsaid.
    #[test]
    fn a_thin_bit_rapiding_into_solid_stock_is_always_reported() {
        for diameter in [0.03, 0.1, 0.15, 0.2, 0.3, 0.4, 0.8, 1.0, 3.175] {
            for cell in [0.02, 0.05, 0.08, 0.1, 0.25, 0.5] {
                let tool = ToolProfile::flat(diameter);
                for k in 0..400 {
                    let at = |k: usize| 20.0 * cell + cell * k as f64 / 20.0;
                    let (x, y) = (at(k % 20), at(k / 20));
                    let mut map = HeightMap::on(cell, 41, 41);
                    let removed = map.clone().cut(&tool, [x, y, 1.0], [x, y, -2.0]);
                    let said = map.cut_at_rapid(&tool, [x, y, 1.0], [x, y, -2.0]).is_some();
                    assert_eq!(said, removed, "{diameter} wide on cells of {cell} at {x}, {y}");
                }
            }
        }
    }

    #[test]
    fn cutting_through_the_stock_or_past_the_flutes_is_reported() {
        let sim = run("G1 Z-10.500 F90\n");
        assert!(sim.problems[0].message.contains("0.50 mm below the bottom"));

        // The end mill fixture has 22 mm flutes; give it thicker stock.
        let text = "G90 G94\nG21\nM6 T7\nS12000 M3\nG54\nG0 X10.000 Y10.000\nG0 Z5.000\nG1 Z-23.000 F90\nG0 Z5.000\nM5\nG28\nM30\n";
        let sim = simulate(&interpret(text).unwrap(), &tools(), 40.0, 20.0, 30.0, 0.1);
        assert!(sim.problems[0]
            .message
            .contains("cutting edges are only 22.00 mm"));

        // A V-bit (15.5 mm flutes) plunged 17 mm into material meets it all the way up.
        let text = "G90 G94\nG21\nM6 T8\nS12000 M3\nG54\nG0 X20.000 Y10.000\nG0 Z5.000\nG1 Z-17.000 F90\nG0 Z5.000\nM5\nG28\nM30\n";
        let sim = simulate(&interpret(text).unwrap(), &tools(), 40.0, 20.0, 30.0, 0.1);
        assert!(sim.problems[0]
            .message
            .contains("cutting edges are only 15.50 mm"));
    }

    #[test]
    fn a_v_bit_may_go_past_its_flutes_where_the_material_above_is_gone() {
        // The end mill clears a 12 mm deep pit first; the V-bit then goes 17
        // mm down in it, meeting only 5 mm of material.
        let mut text =
            String::from("G90 G94\nG21\nM6 T7\nS12000 M3\nG54\nG0 X20.000 Y10.000\nG0 Z5.000\n");
        for y in [4.0, 6.0, 8.0, 10.0, 12.0, 14.0, 16.0] {
            text += &format!("G1 X12.000 Y{y:.3} Z-12.000 F90\nG1 X28.000 Y{y:.3} F300\n");
        }
        text += "G0 Z5.000\nM5\nM6 T8\nS12000 M3\nG0 X20.000 Y10.000\nG0 Z-11.000\nG1 Z-17.000 F90\nG0 Z5.000\nM5\nG28\nM30\n";
        let sim = simulate(&interpret(&text).unwrap(), &tools(), 40.0, 20.0, 30.0, 0.1);
        assert!(
            !sim.problems.iter().any(|p| p.message.contains("15.50 mm")),
            "{:?}",
            sim.problems
        );
    }

    /// A 1 mm end mill with `flutes` and a `shoulder`, on a shank `shank` wide.
    fn small_bit(flutes: Option<f64>, shoulder: Option<f64>, shank: f64) -> Tool {
        Tool {
            id: "t-small".into(),
            flute_length: flutes,
            shoulder_length: shoulder,
            shank_diameter: shank,
            ..Tool::new("Ø1", ToolKind::FlatEnd, 1.0)
        }
    }

    /// The 1 mm bit of 2.5 mm flutes, its shank 3.175 mm wide from 3 mm up.
    fn shanked() -> Tool {
        small_bit(Some(2.5), Some(3.0), 3.175)
    }

    const SHANK: &str = "the shank, 3.175 mm wide from 3 mm above the tip, meets material";

    /// Runs `body` with `tool` as T5 from X10 Y10 Z5 onto `map`, its first
    /// line line 8, in stock 10 mm thick.
    fn run_onto(map: &mut HeightMap, tool: Tool, body: &str) -> Vec<SimProblem> {
        let text = format!("G90 G94\nG21\nM6 T5\nS12000 M3\nG54\nG0 X10.000 Y10.000\nG0 Z5.000\n{body}G0 Z5.000\nM5\nG28\nM30\n");
        simulate_onto(map, &interpret(&text).unwrap(), &HashMap::from([(5, tool)]), 10.0)
    }

    fn run_small(tool: Tool, body: &str) -> Vec<SimProblem> {
        run_onto(&mut HeightMap::new(40.0, 20.0, CELL), tool, body)
    }

    fn shank_lines(problems: &[SimProblem]) -> Vec<u32> {
        problems
            .iter()
            .filter(|p| p.message.starts_with("the shank, "))
            .map(|p| p.line)
            .collect()
    }

    /// A wall the bit comes near only between the ends of a move: the corner
    /// of the wood beside a diagonal. If this fails, a bit is buried past its
    /// edges on the way between two places that are both clear.
    #[test]
    fn a_diagonal_move_past_a_corner_of_the_wood_is_judged_all_along_it() {
        // Low everywhere but where X and Y are both past 10.
        let corner = || {
            let mut map = HeightMap::new(40.0, 20.0, CELL);
            for iy in 0..map.ny {
                for ix in 0..map.nx {
                    let [x, y] = map.centre(ix, iy);
                    if x < 10.0 || y < 10.0 {
                        map.z[iy * map.nx + ix] = -2.0;
                    }
                }
            }
            map
        };
        // Its middle passes the corner at 0.42 mm, less than its radius, and
        // at 0.85, clear of it.
        let past = |from: &str, to: &str| format!("G0 X{from} Y6.000\nG1 Z-4.000 F90\nG1 X6.000 Y{to} F300\n");
        assert_eq!(edge_lines(&run_onto(&mut corner(), short_bit(), &past("13.400", "13.400"))), [10]);
        assert_eq!(run_onto(&mut corner(), short_bit(), &past("12.800", "12.800")), []);
    }

    /// The grid's cells: a wall that stands a cell away from the bit's side
    /// is not beside it, and one nearer than that is.
    #[test]
    fn a_wall_one_cell_away_is_not_beside_the_bit() {
        let down = |x: f64| format!("G0 X{x:.3} Y8.000\nG1 Z-4.000 F90\nG1 Y12.000 F300\n");
        assert_eq!(run_onto(&mut with_a_pit(2.0), short_bit(), &down(14.5 - CELL)), []);
        assert_eq!(edge_lines(&run_onto(&mut with_a_pit(2.0), short_bit(), &down(14.5 - 0.2 * CELL))), [9, 10]);
    }

    /// Down a ramp and round a helix into a pit: clear of its walls they go
    /// deeper than the edges are long, along a wall or in fresh wood they are
    /// told of.
    #[test]
    fn a_ramp_and_a_helix_into_a_pit_are_judged_as_a_straight_move_is() {
        let ramp = |y: &str| format!("G0 X8.000 Y{y}\nG1 Z-2.000 F90\nG1 X12.000 Z-4.000 F90\n");
        assert_eq!(run_onto(&mut with_a_pit(2.0), short_bit(), &ramp("10.000")), []);
        assert_eq!(edge_lines(&run_onto(&mut with_a_pit(2.0), short_bit(), &ramp("5.500"))), [10]);
        assert_eq!(edge_lines(&run_small(short_bit(), &ramp("10.000"))), [10]);
        // A turn of 2 mm radius round X10 Y10, and one that comes to the
        // wall at X15.
        let told = |problems: Vec<SimProblem>| {
            let mut lines = edge_lines(&problems);
            lines.dedup();
            lines
        };
        let helix = |x: &str| format!("G0 X{x} Y10.000\nG1 Z-2.000 F90\nG3 X{x} Y10.000 I-2.000 J0.000 Z-4.000 F90\n");
        assert_eq!(run_onto(&mut with_a_pit(2.0), short_bit(), &helix("12.000")), []);
        assert_eq!(told(run_onto(&mut with_a_pit(2.0), short_bit(), &helix("14.500"))), [10]);
        assert_eq!(told(run_small(short_bit(), &helix("12.000"))), [10]);
    }

    /// Past the stock's edge there is no wood: a bit beside the stock goes as
    /// deep as it likes, and one that runs along the edge half in it is told
    /// of, as are its corners.
    #[test]
    fn at_the_stocks_edge_only_the_wood_of_the_stock_counts() {
        let along = |y: &str| format!("G0 X5.000 Y{y}\nG1 Z-4.000 F90\nG1 X10.000 F300\n");
        for y in ["-0.600", "20.600"] {
            assert_eq!(run_small(short_bit(), &along(y)), [], "{y}");
        }
        for y in ["-0.400", "0.000", "20.000"] {
            assert_eq!(edge_lines(&run_small(short_bit(), &along(y))), [9, 10], "{y}");
        }
        // From outside it into it, past its corner.
        let corner = "G0 X-2.000 Y1.000\nG1 Z-4.000 F90\nG1 X1.000 Y-2.000 F300\n";
        assert_eq!(run_small(short_bit(), corner), []);
        let into = "G0 X-2.000 Y2.000\nG1 Z-4.000 F90\nG1 X2.000 Y-1.000 F300\n";
        assert_eq!(edge_lines(&run_small(short_bit(), into)), [10]);
    }

    /// A 1 mm bit with 2.5 mm cutting edges, no wider above them.
    fn short_bit() -> Tool {
        small_bit(Some(2.5), None, 1.0)
    }

    /// A block 40 by 20 mm with a pit from X5 Y5 to X15 Y15, `deep` mm deep.
    fn with_a_pit(deep: f32) -> HeightMap {
        let mut map = HeightMap::new(40.0, 20.0, CELL);
        for iy in 0..map.ny {
            for ix in 0..map.nx {
                let [x, y] = map.centre(ix, iy);
                if (5.0..15.0).contains(&x) && (5.0..15.0).contains(&y) {
                    map.z[iy * map.nx + ix] = -deep;
                }
            }
        }
        map
    }

    fn edge_lines(problems: &[SimProblem]) -> Vec<u32> {
        problems
            .iter()
            .filter(|p| p.message.ends_with("deep, but the tool's cutting edges are only 2.50 mm long"))
            .map(|p| p.line)
            .collect()
    }

    #[test]
    fn an_end_mill_may_go_deeper_than_its_edges_are_long_where_the_wood_round_it_is_gone() {
        // Out in the pit, 4 mm below the surface and 2 below the pit's floor.
        let dig = "G1 Z-4.000 F90\nG1 X12.000 F300\n";
        assert_eq!(run_onto(&mut with_a_pit(2.0), short_bit(), dig), []);
        // In the fresh block it is buried past its edges.
        assert_eq!(edge_lines(&run_small(short_bit(), dig)), [8, 9]);
        // Right at the limit, the floor 2.5 mm above its tip, and a hair past it.
        assert_eq!(run_onto(&mut with_a_pit(2.0), short_bit(), "G1 Z-4.500 F90\n"), []);
        assert_eq!(edge_lines(&run_onto(&mut with_a_pit(2.0), short_bit(), "G1 Z-4.510 F90\n")), [8]);
        // At the limit of heights the grid's numbers do not hold exactly.
        assert_eq!(run_onto(&mut with_a_pit(1.7), short_bit(), "G1 Z-4.200 F90\nG1 X12.000 F300\n"), []);
    }

    #[test]
    fn an_end_mill_buried_past_its_edges_along_a_wall_is_reported() {
        // Along the pit's wall at X15, its side right at it: all the wood
        // under it is low, and the wall beside it stands to the surface.
        let down = |x: &str| format!("G0 X{x} Y8.000\nG1 Z-4.000 F90\nG1 Y12.000 F300\n");
        assert_eq!(edge_lines(&run_onto(&mut with_a_pit(2.0), short_bit(), &down("14.500"))), [9, 10]);
        // Clear of it by half a millimetre, it is not.
        assert_eq!(run_onto(&mut with_a_pit(2.0), short_bit(), &down("14.000")), []);
        // Past the edges by a hair along the wall, and right at them.
        let at = |z: &str| format!("G0 X14.500 Y8.000\nG1 Z{z} F90\nG1 Y12.000 F300\n");
        assert_eq!(edge_lines(&run_onto(&mut with_a_pit(2.0), short_bit(), &at("-2.510"))), [9, 10]);
        assert_eq!(run_onto(&mut with_a_pit(2.0), short_bit(), &at("-2.500")), []);
    }

    #[test]
    fn a_straight_bit_is_never_found_past_its_edges_where_it_goes_no_deeper_than_they_are_long() {
        // Wood glued on stands 3 mm above the surface beside it.
        let mut map = with_a_pit(2.0);
        map.z.iter_mut().filter(|z| **z == 0.0).for_each(|z| *z = 3.0);
        let body = "G0 X14.500 Y8.000\nG1 Z-2.500 F90\nG1 Y12.000 F300\n";
        assert!(edge_lines(&run_onto(&mut map, short_bit(), body)).is_empty());
    }

    #[test]
    fn a_shank_wider_than_the_bit_is_known_from_its_shoulder_or_its_flutes() {
        assert_eq!(
            Shank::of(&shanked()),
            Some(Shank { from: 3.0, diameter: 3.175 })
        );
        assert_eq!(
            Shank::of(&small_bit(Some(2.5), None, 3.175)),
            Some(Shank { from: 2.5, diameter: 3.175 })
        );
        // Neither known: nothing is checked.
        assert_eq!(Shank::of(&small_bit(None, None, 3.175)), None);
        // No wider than the bit.
        assert_eq!(Shank::of(&small_bit(Some(2.5), Some(3.0), 1.0)), None);
        assert_eq!(Shank::of(&small_bit(Some(2.5), Some(3.0), 1.0 + 1e-10)), None);
        assert_eq!(AboveFlutes::of(&end_mill()).shank, None);
        assert_eq!(AboveFlutes::of(&v_bit()).shank, None);
        assert_eq!(Shank::of(&shanked()).unwrap().problem(), SHANK);
    }

    #[test]
    fn a_shank_in_a_slot_deeper_than_the_shoulder_is_reported_with_its_line() {
        let problems = run_small(shanked(), "G1 Z-5.000 F90\nG1 X30.000 F300\n");
        assert!(
            problems.contains(&SimProblem::new(ProblemKind::Shank, 8, SHANK)),
            "{problems:?}"
        );
        // Said once, at the plunge where it first meets material; the flutes
        // too short on both lines.
        assert_eq!(shank_lines(&problems), [8]);
        assert!(problems.iter().any(|p| p.line == 9 && p.message.contains("cutting edges are only 2.50 mm")));
        // Down within the shoulder first, the slot's own plunge is the line.
        let problems = run_small(shanked(), "G1 Z-2.500 F90\nG1 X30.000 F300\nG1 Z-5.000 F90\nG1 X10.000 F300\n");
        assert_eq!(shank_lines(&problems), [10], "{problems:?}");
    }

    /// The stock cleared 9 mm deep but where `solid` says, from a cell's centre.
    fn cleared_but(solid: impl Fn(f64, f64) -> bool) -> HeightMap {
        let mut map = HeightMap::new(40.0, 20.0, CELL);
        for iy in 0..map.ny {
            for ix in 0..map.nx {
                let [x, y] = map.centre(ix, iy);
                if !solid(x, y) {
                    map.z[iy * map.nx + ix] = -9.0;
                }
            }
        }
        map
    }

    #[test]
    fn a_shank_a_little_wider_than_the_cutter_is_checked_on_a_coarse_grid() {
        // A 3 mm end mill on a 3.175 mm shank from 3 mm up, on cells of 0.35
        // mm: the ring between them is narrower than a cell.
        let bit = || Tool {
            id: "t-three".into(),
            shoulder_length: Some(3.0),
            shank_diameter: 3.175,
            ..Tool::new("Ø3", ToolKind::FlatEnd, 3.0)
        };
        let run = |depth: f64| {
            let mut map = HeightMap::new(40.0, 20.0, 0.35);
            let body = format!("G1 Z-{depth:.3} F90\nG1 X30.000 F300\nG1 Y12.000\nG1 X10.000\n");
            run_onto(&mut map, bit(), &body)
        };
        // Plunged and slotted in solid within the shoulder: nothing.
        assert_eq!(run(3.0), []);
        assert_eq!(run(2.96), []);
        // A pocket 3.3 mm deep, 0.3 mm past the shoulder: more than the slack.
        let said = "the shank, 3.175 mm wide from 3 mm above the tip, meets material";
        assert_eq!(run(3.3), [SimProblem::new(ProblemKind::Shank, 8, said)]);
    }

    #[test]
    fn passes_side_by_side_report_the_shank_only_where_it_meets_a_wall() {
        // Rings of the 1 mm bit 0.8 mm apart, from the middle out, 5 mm deep
        // in a hollow 4.5 mm deep cleared before; the outermost ring 10 by 4
        // mm from the middle.
        let mut body = String::from("G0 X20.000 Y10.000\nG1 Z-5.000 F90\n");
        let mut firsts = Vec::new();
        let mut line = 10;
        for k in (0..=4).rev() {
            let (hx, hy) = (10.0 - 0.8 * k as f64, 4.0 - 0.8 * k as f64);
            firsts.push(line);
            for (x, y) in [(-hx, -hy), (hx, -hy), (hx, hy), (-hx, hy), (-hx, -hy)] {
                body += &format!("G1 X{:.3} Y{:.3} F300\n", 20.0 + x, 10.0 + y);
                line += 1;
            }
        }
        let hollow = |x0: f64, y0: f64| {
            let mut map = HeightMap::new(40.0, 20.0, CELL);
            for iy in 0..map.ny {
                for ix in 0..map.nx {
                    let [x, y] = map.centre(ix, iy);
                    if (x - 20.0).abs() <= x0 && (y - 10.0).abs() <= y0 {
                        map.z[iy * map.nx + ix] = -4.5;
                    }
                }
            }
            map
        };
        let bit = || small_bit(None, Some(3.0), 3.175);
        // Cleared wide of every ring: nothing.
        assert_eq!(run_onto(&mut hollow(15.0, 8.0), bit(), &body), []);
        // Cleared just as wide as the outermost ring cuts: the wall is 0.5 mm
        // beyond it, 1.3 mm beyond the next one in, within the shank's 1.59;
        // 2.1 mm beyond the one in from that. So the next ring in is the first.
        let problems = run_onto(&mut hollow(10.5, 4.5), bit(), &body);
        assert_eq!(shank_lines(&problems), [firsts[3]], "{problems:?}");
    }

    #[test]
    fn a_moving_shank_is_judged_at_the_lowest_it_is_over_each_cell() {
        let bit = || small_bit(None, Some(3.0), 3.175);
        // A block of material standing beside the path, 1.2 mm from its axis.
        let block = |x: f64, y: f64| (11.5..=12.5).contains(&x) && (12.0..=13.0).contains(&y);
        // A ramp of 45 degrees down past it: over the block the tip is no
        // lower than 3 mm where it passes nearest, but 3.5 mm as the shank
        // first comes over it.
        let problems = run_onto(&mut cleared_but(block), bit(), "G0 X14.000 Y10.800\nG0 Z0.000\nG1 X10.000 Z-4.000 F300\n");
        assert_eq!(problems, [SimProblem::new(ProblemKind::Shank, 10, SHANK)]);
        // Rising away from it, the same.
        let problems = run_onto(&mut cleared_but(block), bit(), "G0 X10.000 Y10.800\nG0 Z-4.000\nG1 X14.000 Z0.000 F300\n");
        assert_eq!(problems, [SimProblem::new(ProblemKind::Shank, 10, SHANK)]);
        // Nearly straight down, beside a wall on the side the move leaves.
        let wall = |x: f64, _: f64| x <= 18.9;
        let problems = run_onto(&mut cleared_but(wall), bit(), "G0 X20.000 Y10.000\nG0 Z0.000\nG1 X20.001 Z-5.000 F90\n");
        assert_eq!(problems, [SimProblem::new(ProblemKind::Shank, 10, SHANK)]);
        // Within the shoulder all the way, nothing.
        let problems = run_onto(&mut cleared_but(wall), bit(), "G0 X20.000 Y10.000\nG0 Z0.000\nG1 X20.001 Z-2.900 F90\n");
        assert_eq!(problems, []);
    }

    #[test]
    fn the_shank_and_the_holder_each_speak_for_what_they_measure() {
        // The 1 mm bit 5 mm deep in a slot: its shank, from 3 mm up, meets the
        // walls; a holder 8 mm in radius needs it 6 mm out of it, the depth
        // and the clearance.
        let text = "G90 G94\nG21\nM6 T5\nS12000 M3\nG54\nG0 X10.000 Y10.000\nG0 Z5.000\nG1 Z-5.000 F90\nG1 X30.000 F300\nG0 Z5.000\nM5\nG28\nM30\n";
        let segments = interpret(text).unwrap().segments;
        let held = |tool: Tool, holder: Option<Holder>| {
            let mut map = HeightMap::new(40.0, 20.0, CELL);
            simulate_segments_held(&mut map, &segments, &HashMap::from([(5, tool)]), 10.0, holder)
        };
        let ring = Some(Holder { radius: 8.0, spindle: None });
        // Both: the shank's sentence, and the holder's least.
        let (problems, _, leasts) = held(small_bit(None, Some(3.0), 3.175), ring);
        assert_eq!(problems, [SimProblem::new(ProblemKind::Shank, 8, SHANK)]);
        assert_eq!(leasts.len(), 1);
        assert!((leasts[0].least - 6.0).abs() < 1e-6, "{leasts:?}");
        // The shank alone, with no holder known.
        let (problems, _, leasts) = held(small_bit(None, Some(3.0), 3.175), None);
        assert_eq!(problems, [SimProblem::new(ProblemKind::Shank, 8, SHANK)]);
        assert_eq!(leasts, []);
        // The holder alone, on a shank no wider than the bit.
        let (problems, _, leasts) = held(small_bit(None, Some(3.0), 1.0), ring);
        assert_eq!(problems, []);
        assert!((leasts[0].least - 6.0).abs() < 1e-6, "{leasts:?}");
    }

    /// The test board's pocket, 5 mm deep, by its end mill made 13 mm long,
    /// with a shank `shank` wide from 3 mm up, under a holder 20 mm wide
    /// that grips 10 mm where `holder`.
    fn held_pocket(shank: f64, holder: bool) -> Vec<SimProblem> {
        use crate::project::{PassDirection, Pattern, Task};
        let mut p = crate::build::tests::project();
        p.steps[0].region_ids = vec![0];
        p.steps[0].task = Task::Pocket {
            depth: 5.0,
            start_depth: 0.0,
            pattern: Pattern::Offset,
            direction: PassDirection::Longer,
            clearing_tool_ids: vec!["t-endmill".into()],
            rest: false,
        };
        let mill = &mut p.tools[0];
        (mill.flute_length, mill.shoulder_length, mill.shank_diameter, mill.length) = (None, Some(3.0), shank, Some(13.0));
        if holder {
            p.machine.holder_diameter = Some(20.0);
            p.machine.min_grip = Some(10.0);
        }
        crate::build::preview(&p, "j", crate::build::Part::Pocket).unwrap().problems
    }

    #[test]
    fn a_built_file_says_the_shank_and_the_stick_out_apart() {
        let bit = "Ø3.175×22 1F Downcut";
        let shank = "the shank, 6 mm wide from 3 mm above the tip, meets material";
        let short = format!("\"{bit}\" must stick out 6 mm to keep the collet off the stock, but it is 13 mm long and the collet grips at least 10 mm.");
        let said = |problems: &[SimProblem]| problems.iter().map(|p| p.message.clone()).collect::<Vec<_>>();
        // Both, each once, each at a line of the file.
        let both = held_pocket(6.0, true);
        assert_eq!(said(&both).iter().filter(|m| **m == shank).count(), 1, "{both:?}");
        assert_eq!(said(&both).iter().filter(|m| **m == short).count(), 1, "{both:?}");
        assert_eq!(both.len(), 2, "{both:?}");
        assert!(both.iter().all(|p| p.line > 0));
        // The shank alone, with no holder known.
        assert_eq!(said(&held_pocket(6.0, false)), [shank]);
        // The stick-out alone, on a shank as wide as the bit.
        assert_eq!(said(&held_pocket(3.175, true)), [short]);
    }

    #[test]
    fn a_run_ahead_cuts_as_the_simulation_does_and_says_nothing() {
        let text = "G90 G94\nG21\nM6 T5\nS12000 M3\nG54\nG0 X10.000 Y10.000\nG0 Z5.000\nG1 Z-5.000 F90\nG1 X30.000 F300\nG0 Z5.000\nM5\nG28\nM30\n";
        let segments = interpret(text).unwrap().segments;
        let tools = HashMap::from([(5, small_bit(None, Some(3.0), 3.175))]);
        let (mut ahead, mut simulated) = (HeightMap::new(40.0, 20.0, CELL), HeightMap::new(40.0, 20.0, CELL));
        cut_ahead(&mut ahead, &segments, &tools, 10.0);
        let (problems, _) = simulate_segments_timed(&mut simulated, &segments, &tools, 10.0);
        assert_eq!(problems, [SimProblem::new(ProblemKind::Shank, 8, SHANK)]);
        assert_eq!(ahead, simulated);
        // Its run looks for no shank.
        let mut map = HeightMap::new(40.0, 20.0, CELL);
        assert_eq!(run_segments(&mut map, &segments, &tools, 10.0, None, false).0, []);
    }

    #[test]
    fn a_shank_said_once_leaves_room_for_what_comes_later() {
        // A hundred passes along a slot 5 mm deep, each meeting material,
        // then a rapid move through the stock.
        let mut body = String::from("G1 Z-5.000 F90\n");
        for k in 0..100 {
            body += if k % 2 == 0 { "G1 X30.000 F300\n" } else { "G1 X10.000 F300\n" };
        }
        body += "G0 X20.000 Y15.000\n";
        let problems = run_small(small_bit(None, Some(3.0), 3.175), &body);
        let said: Vec<_> = problems.iter().map(|p| (p.line, p.message.as_str(), p.kind)).collect();
        assert_eq!(
            said,
            [
                (8, SHANK, ProblemKind::Shank),
                (109, "a rapid move goes through the stock", ProblemKind::Rapid),
            ]
        );
    }

    #[test]
    fn a_shank_in_a_hollow_cleared_wide_enough_meets_nothing() {
        // A hollow 4.5 mm deep and 10 mm wide, cleared before: the 1 mm bit
        // goes on to 5 mm in its middle, the shank 2.5 mm above the hollow's floor.
        let hollow = |half: f64| {
            let mut map = HeightMap::new(40.0, 20.0, CELL);
            for iy in 0..map.ny {
                for ix in 0..map.nx {
                    let [x, y] = map.centre(ix, iy);
                    if (5.0..=35.0).contains(&x) && (y - 10.0).abs() <= half {
                        map.z[iy * map.nx + ix] = -4.5;
                    }
                }
            }
            map
        };
        let body = "G1 Z-5.000 F90\nG1 X30.000 F300\n";
        let problems = run_onto(&mut hollow(5.0), shanked(), body);
        assert_eq!(shank_lines(&problems), [] as [u32; 0], "{problems:?}");
        // Cleared 2 mm wide, narrower than the shank: its walls are met.
        let problems = run_onto(&mut hollow(1.0), shanked(), body);
        assert_eq!(shank_lines(&problems), [8], "{problems:?}");
    }

    #[test]
    fn a_shank_above_the_material_meets_nothing() {
        // 2.5 mm deep: the shank stays half a millimetre above the surface.
        assert_eq!(run_small(shanked(), "G1 Z-2.500 F90\nG1 X30.000 F300\n"), []);
        // In steps of 1 mm to 3: the shank's underside comes down to the surface, no lower.
        let problems = run_small(
            small_bit(None, Some(3.0), 3.175),
            "G1 Z-1.000 F90\nG1 X30.000 F300\nG1 Z-2.000 F90\nG1 X10.000 F300\nG1 Z-3.000 F90\nG1 X30.000 F300\n",
        );
        assert_eq!(problems, []);
    }

    #[test]
    fn a_tool_with_no_shoulder_given_has_its_shank_from_where_its_flutes_end() {
        let problems = run_small(small_bit(Some(2.5), None, 3.175), "G1 Z-2.800 F90\nG1 X30.000 F300\n");
        let said = "the shank, 3.175 mm wide from 2.5 mm above the tip, meets material";
        assert!(problems.contains(&SimProblem::new(ProblemKind::Shank, 8, said)), "{problems:?}");
        // Nor flutes nor shoulder known: no shank is checked.
        let problems = run_small(small_bit(None, None, 3.175), "G1 Z-5.000 F90\nG1 X30.000 F300\n");
        assert_eq!(problems, []);
    }

    #[test]
    fn a_shank_no_wider_than_the_bit_is_never_reported() {
        for shank in [1.0, 0.8, 1.0 + 1e-10] {
            let problems = run_small(small_bit(None, Some(3.0), shank), "G1 Z-5.000 F90\nG1 X30.000 F300\n");
            assert_eq!(problems, [], "shank {shank}");
        }
    }

    #[test]
    fn a_plunge_into_solid_deeper_than_the_shoulder_is_reported_once() {
        let problems = run_small(small_bit(None, Some(3.0), 3.175), "G1 Z-5.000 F90\n");
        assert_eq!(problems, [SimProblem::new(ProblemKind::Shank, 8, SHANK)]);
        // To the shoulder and no deeper, nothing.
        assert_eq!(run_small(small_bit(None, Some(3.0), 3.175), "G1 Z-3.000 F90\n"), []);
    }

    #[test]
    fn a_ramp_is_judged_where_the_axis_passes_each_cell() {
        // From the surface down to 5 mm over 20 mm: the shank goes below the
        // surface over the last 8 mm of it.
        let bit = || small_bit(None, Some(3.0), 3.175);
        let problems = run_small(bit(), "G1 Z0.000 F90\nG1 X30.000 Z-5.000 F300\n");
        assert_eq!(problems, [SimProblem::new(ProblemKind::Shank, 9, SHANK)]);
        // Down to 2.5 mm only, nothing.
        assert_eq!(run_small(bit(), "G1 Z0.000 F90\nG1 X30.000 Z-2.500 F300\n"), []);
        // Down to 5 mm in a slot cleared wide to 3 mm on the ramp's first half
        // and to 4.5 on its second: the shank stays above the floor.
        let mut map = HeightMap::new(40.0, 20.0, CELL);
        for iy in 0..map.ny {
            for ix in 0..map.nx {
                let [x, y] = map.centre(ix, iy);
                if (y - 10.0).abs() <= 3.0 && (5.0..=35.0).contains(&x) {
                    map.z[iy * map.nx + ix] = if x < 20.0 { -3.0 } else { -4.5 };
                }
            }
        }
        let problems = run_onto(&mut map, bit(), "G1 Z0.000 F90\nG1 X30.000 Z-5.000 F300\n");
        assert_eq!(problems, [], "{problems:?}");
    }

    #[test]
    fn an_undefined_tool_is_reported() {
        let text = "G90 G94\nG21\nM6 T9\nS12000 M3\nG54\nG0 X10.000 Y10.000\nG0 Z5.000\nG1 Z-1.000 F90\nG0 Z5.000\nM5\nG28\nM30\n";
        let sim = simulate(&interpret(text).unwrap(), &tools(), 40.0, 20.0, 10.0, 0.1);
        assert!(sim.problems[0]
            .message
            .contains("T9 is used but not defined"));
    }

    /// A grid drawn row by row from the top, as it is seen: `#` material, `.`
    /// cut right through. Its rows, from Y = 0, and its width.
    fn drawn(rows: &[&str]) -> (Vec<bool>, usize) {
        let nx = rows[0].len();
        let solid = rows.iter().rev().flat_map(|row| row.chars().map(|c| c == '#')).collect();
        (solid, nx)
    }

    #[test]
    fn material_that_hangs_together_is_one_piece() {
        let (solid, nx) = drawn(&["#####", "##.##", "#####"]);
        let found = Pieces::find(&solid, nx, 0.5);
        assert_eq!(found.pieces.len(), 1);
        let piece = &found.pieces[0];
        assert_eq!(piece.cells, 14);
        assert_eq!(piece.area, 3.5);
        assert_eq!(piece.bounds, [0.0, 0.0, 2.5, 1.5]);
        assert_eq!(piece.size(), [2.5, 1.5]);
        assert_eq!(piece.middle(), [1.25, 0.75]);
        assert!(piece.wide);
        assert_eq!(found.of[nx + 2], 0, "a cell cut through is in no piece");
        // A ring a cell wide hangs together, but is a sliver.
        let (ring, nx) = drawn(&["####", "#..#", "####"]);
        let found = Pieces::find(&ring, nx, 0.5);
        assert_eq!(found.pieces.len(), 1);
        assert!(!found.pieces[0].wide);
        assert_eq!(found.board(), Some(0));
    }

    #[test]
    fn material_parted_by_a_cut_is_two_pieces_and_the_larger_is_the_board() {
        let (solid, nx) = drawn(&["##.####", "##.####", "##.####"]);
        let found = Pieces::find(&solid, nx, 1.0);
        assert_eq!(found.pieces.len(), 2);
        let cells: Vec<usize> = found.pieces.iter().map(|p| p.cells).collect();
        assert_eq!(cells, [6, 12]);
        assert_eq!(found.board(), Some(1));
        assert_eq!(found.pieces[1].bounds, [3.0, 0.0, 7.0, 3.0]);
    }

    #[test]
    fn material_that_touches_only_corner_to_corner_is_two_pieces() {
        let (solid, nx) = drawn(&["##..", "##..", "..##", "..##"]);
        let found = Pieces::find(&solid, nx, 1.0);
        assert_eq!(found.pieces.len(), 2);
        assert_ne!(found.of[2], found.of[3 * nx]);
        // Of two with as much edge and as large, the first is the board.
        assert_eq!(found.board(), Some(0));
    }

    #[test]
    fn a_sliver_a_cell_wide_is_dropped() {
        // A long strip one cell wide, and a block, cut free of the board round them.
        let (before, nx) = drawn(&["############"; 9]);
        let (after, _) = drawn(&[
            "############",
            "#..........#",
            "#.########.#",
            "#..........#",
            "#..........#",
            "#.##.......#",
            "#.##.......#",
            "#..........#",
            "############",
        ]);
        let pieces = Pieces::find(&after, nx, 1.0);
        let strip = pieces.of[6 * nx + 2] as usize - 1;
        assert_eq!(pieces.pieces[strip].cells, 8);
        assert!(!pieces.pieces[strip].wide);
        let freed = cut_free(&before, &after, nx, 1.0);
        assert_eq!(freed.len(), 1, "{freed:?}");
        assert_eq!(freed[0].bounds, [2.0, 2.0, 4.0, 4.0]);
        // Nor is it said with nothing else beside it.
        let (alone, _) = drawn(&[
            "############",
            "#..........#",
            "#.########.#",
            "#..........#",
            "#..........#",
            "#..........#",
            "#..........#",
            "#..........#",
            "############",
        ]);
        assert_eq!(cut_free(&before, &alone, nx, 1.0), []);
    }

    #[test]
    fn a_skin_of_a_tenth_of_a_millimetre_at_the_bottom_joins() {
        // A square cut round in a 6 mm board, down to a tenth above its
        // bottom, and then right through.
        let ring = |depth: f64| {
            let mut map = HeightMap::new(20.0, 20.0, 0.1);
            let tool = ToolProfile::flat(1.0);
            let corners = [[5.0, 5.0], [15.0, 5.0], [15.0, 15.0], [5.0, 15.0], [5.0, 5.0]];
            let before = map.material(6.0);
            for pair in corners.windows(2) {
                map.cut(&tool, [pair[0][0], pair[0][1], -depth], [pair[1][0], pair[1][1], -depth]);
            }
            cut_free(&before, &map.material(6.0), map.nx, map.cell)
        };
        assert_eq!(ring(5.9), []);
        let freed = ring(6.0);
        assert_eq!(freed.len(), 1);
        let [w, h] = freed[0].size();
        assert!((w - 9.0).abs() < 0.15 && (h - 9.0).abs() < 0.15, "{w} by {h}");
        let [x, y] = freed[0].middle();
        assert!((x - 10.0).abs() < 1e-9 && (y - 10.0).abs() < 1e-9, "{x} {y}");
    }

    #[test]
    fn a_piece_loose_before_is_not_cut_free_again() {
        let (before, nx) = drawn(&[
            "#########",
            "#.......#",
            "#.#####.#",
            "#.#####.#",
            "#.......#",
            "#########",
        ]);
        // The loose block is cut in two: neither half was the board's.
        let (after, _) = drawn(&[
            "#########",
            "#.......#",
            "#.##.##.#",
            "#.##.##.#",
            "#.......#",
            "#########",
        ]);
        assert_eq!(Pieces::find(&after, nx, 1.0).pieces.len(), 3);
        assert_eq!(cut_free(&before, &after, nx, 1.0), []);
    }

    #[test]
    fn the_board_is_the_piece_with_the_most_of_the_grids_edge_not_the_largest() {
        // A frame a cell wide round a part larger than it, cut free between them.
        let (before, nx) = drawn(&["############"; 10]);
        let mut rows = vec!["############", "#..........#"];
        rows.extend(["#.########.#"; 6]);
        rows.extend(["#..........#", "############"]);
        let (after, _) = drawn(&rows);
        let found = Pieces::find(&after, nx, 1.0);
        let part = found.of[5 * nx + 5] as usize - 1;
        assert!(found.pieces[part].cells > found.pieces[found.board().unwrap()].cells);
        assert_ne!(found.board(), Some(part));
        let freed = cut_free(&before, &after, nx, 1.0);
        assert_eq!(freed.len(), 1);
        assert_eq!(freed[0].bounds, [2.0, 2.0, 10.0, 8.0]);
    }

    #[test]
    fn several_pieces_cut_free_come_largest_first() {
        let (before, nx) = drawn(&["##########"; 8]);
        let (after, _) = drawn(&[
            "##########",
            "#........#",
            "#.##.###.#",
            "#.##.###.#",
            "#....###.#",
            "#........#",
            "#........#",
            "##########",
        ]);
        let freed = cut_free(&before, &after, nx, 1.0);
        let cells: Vec<usize> = freed.iter().map(|p| p.cells).collect();
        assert_eq!(cells, [9, 4]);
        assert_eq!(freed[0].bounds, [5.0, 3.0, 8.0, 6.0]);
    }

    #[test]
    fn a_piece_cut_free_at_the_grids_edge_is_loose_where_the_board_has_more_edge() {
        let (before, nx) = drawn(&["########"; 6]);
        // A corner parted from the rest by a cut.
        let (after, _) = drawn(&["########", "########", "########", "..######", "##.#####", "##.#####"]);
        let found = Pieces::find(&after, nx, 1.0);
        assert_eq!(found.pieces.len(), 2);
        assert_eq!(found.pieces[0].edge, 3);
        let freed = cut_free(&before, &after, nx, 1.0);
        assert_eq!(freed.len(), 1);
        assert_eq!(freed[0].bounds, [0.0, 0.0, 2.0, 2.0]);
    }

    #[test]
    fn a_map_one_cell_wide_or_high_has_pieces_and_no_piece_cut_free() {
        let (column, nx) = drawn(&["#", ".", "#", "#"]);
        assert_eq!(nx, 1);
        let found = Pieces::find(&column, nx, 1.0);
        assert_eq!(found.pieces.len(), 2);
        assert!(found.pieces.iter().all(|p| !p.wide && p.edge == p.cells));
        assert_eq!(cut_free(&[true; 4], &column, nx, 1.0), []);
        let (row, nx) = drawn(&["##.###"]);
        let found = Pieces::find(&row, nx, 1.0);
        assert_eq!(found.pieces.iter().map(|p| p.cells).collect::<Vec<_>>(), [2, 3]);
        assert_eq!(found.board(), Some(1));
        assert_eq!(cut_free(&[true; 6], &row, nx, 1.0), []);
    }

    #[test]
    fn a_cut_into_the_board_beside_a_loose_piece_frees_only_what_it_parts_from_the_board() {
        // On the left a piece that an earlier cut left loose, with more of
        // the edge than what this cut leaves of the board on the right.
        let (before, nx) = drawn(&["####.#####"; 6]);
        let (after, _) = drawn(&[
            "####......",
            "####.###..",
            "####.###..",
            "####......",
            "####....##",
            "####....##",
        ]);
        let found = Pieces::find(&after, nx, 1.0);
        assert_eq!(found.board(), Some(0), "by the edge alone the loose piece would be the board");
        let freed = cut_free(&before, &after, nx, 1.0);
        assert_eq!(freed.len(), 1, "{freed:?}");
        assert_eq!(freed[0].bounds, [5.0, 3.0, 8.0, 5.0]);
    }

    #[test]
    fn what_is_cut_free_is_said_with_how_many_and_the_largest() {
        let piece = |bounds: [f64; 4]| Piece {
            cells: 1,
            area: 1.0,
            bounds,
            first: 0,
            wide: true,
            edge: 0,
        };
        assert_eq!(cut_free_check(&[], false), None);
        assert_eq!(
            cut_free_check(&[piece([5.0, 5.0, 35.04, 25.0])], false).as_deref(),
            Some("One piece is cut free, about 30 by 20 mm, with its middle at X 20 Y 15 mm: it is loose once cut and can be thrown by the tool.")
        );
        assert_eq!(
            cut_free_check(&[piece([0.0, 0.0, 3.6, 3.66]), piece([0.0, 0.0, 1.0, 1.0])], true).as_deref(),
            Some("2 pieces are cut free, the largest about 3.6 by 3.7 mm, with its middle at X 1.8 Y 1.8 mm on its board: they are loose once cut and can be thrown by the tool.")
        );
    }

    /// How long the pieces of a full board take to find, a board of about 2
    /// million cells cut into 484 pieces: `cargo test --release -p inlay-core
    /// the_pieces_of_a_full_board -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn the_pieces_of_a_full_board_are_found_in_a_time_that_is_printed() {
        let cell = HeightMap::cell_for(300.0, 200.0, 2_000_000.0, 0.05);
        let mut map = HeightMap::new(300.0, 200.0, cell);
        let before = map.material(18.0);
        // Cut right through by 21 lines each way across it: 22 by 22 pieces.
        let tool = ToolProfile::flat(1.0);
        for k in 0..=20 {
            let (x, y) = (50.0 + 10.0 * k as f64, 50.0 + 5.0 * k as f64);
            map.cut(&tool, [x, 0.0, -18.0], [x, 200.0, -18.0]);
            map.cut(&tool, [0.0, y, -18.0], [300.0, y, -18.0]);
        }
        let after = map.material(18.0);
        println!("{} by {} cells, {} in all", map.nx, map.ny, map.z.len());
        let start = std::time::Instant::now();
        let pieces = Pieces::find(&after, map.nx, map.cell);
        println!("one search: {:?}, {} pieces", start.elapsed(), pieces.pieces.len());
        let start = std::time::Instant::now();
        let freed = cut_free(&before, &after, map.nx, map.cell);
        println!("what is cut free, before and after: {:?}, {} pieces", start.elapsed(), freed.len());
        assert_eq!(freed.len(), 22 * 22 - 1);
    }

    #[test]
    fn cell_size_tracks_the_stock_size() {
        assert_eq!(HeightMap::cell_for(100.0, 80.0, 2_000_000.0, 0.05), 0.07);
        assert_eq!(HeightMap::cell_for(20.0, 20.0, 2_000_000.0, 0.05), 0.05);
    }

    #[test]
    fn a_pointed_bit_on_a_sloped_move_cuts_to_its_tip_right_under_the_path() {
        // Ramp from 2 mm deep up to the surface along a diagonal.
        let bit = ToolProfile::v_bit(12.0, 0.0, 60.0);
        let mut map = HeightMap::new(10.0, 10.0, 0.05);
        map.cut(&bit, [2.0, 8.0, -2.0], [8.0, 2.0, 0.0]);
        for i in 1..10 {
            let t = i as f64 / 10.0;
            let (x, y) = (2.0 + 6.0 * t, 8.0 - 6.0 * t);
            let z = map.interpolate(x, y).unwrap();
            // Sampled up to half a cell off the path, where the cone is 0.04 higher.
            assert!((z - (-2.0 + 2.0 * t)).abs() < 0.06, "at {t}: {z}");
        }
    }

    #[test]
    fn a_sloped_corner_rounding_bit_move_matches_a_brute_force_sweep() {
        let tool = ToolProfile::corner_round(8.0, 2.0, 3.0);
        let (from, y) = ([3.0, 10.0], 6.0);
        for degrees in [5.0f64, 10.0, 20.0, 45.0] {
            let start = [from[0], from[1], -1.0];
            let end = [23.0, from[1] + y, -1.0 - 20.0 * degrees.to_radians().tan()];
            let mut map = HeightMap::new(40.0, 20.0, 0.1);
            map.cut(&tool, start, end);
            let (mut too_high, mut too_deep) = (0.0f64, 0.0f64);
            // Only the cells the tool can reach are swept: the rest stay as they were.
            for iy in 0..map.ny {
                for ix in 0..map.nx {
                    let [x, y] = map.centre(ix, iy);
                    if x < 3.0 - 4.2 || x > 23.0 + 4.2 || y < 10.0 - 4.2 || y > 16.0 + 4.2 {
                        assert_eq!(map.at(ix, iy), 0.0);
                        continue;
                    }
                    let mut brute = 0.0f64;
                    for k in 0..=3000 {
                        let t = k as f64 / 3000.0;
                        let p = [
                            start[0] + (end[0] - start[0]) * t,
                            start[1] + (end[1] - start[1]) * t,
                            start[2] + (end[2] - start[2]) * t,
                        ];
                        if let Some(h) = tool.height((p[0] - x).hypot(p[1] - y)) {
                            brute = brute.min(p[2] + h);
                        }
                    }
                    let found = map.at(ix, iy) as f64;
                    too_high = too_high.max(found - brute);
                    too_deep = too_deep.max(brute - found);
                }
            }
            assert!(
                too_high < 0.01,
                "at {degrees} degrees material is left {too_high:.4} mm higher than the bit reaches"
            );
            assert!(
                too_deep < 0.01,
                "at {degrees} degrees material is cut {too_deep:.4} mm deeper than the bit reaches"
            );
        }
    }

    // ---- Balls ----

    /// A ball end mill as the brute-force sweeps below see it, from its
    /// geometry alone and not from `ToolProfile`: a ball of radius `radius`
    /// whose centre is `radius` above the tip.
    #[derive(Clone, Copy, Debug)]
    struct Nose {
        radius: f64,
    }

    impl Nose {
        fn ball(diameter: f64) -> Self {
            Nose { radius: diameter / 2.0 }
        }

        fn profile(&self) -> ToolProfile {
            ToolProfile::ball(2.0 * self.radius)
        }

        /// The underside at `r` from the axis.
        fn underside(&self, r: f64) -> Option<f64> {
            if r > self.radius + 1e-9 {
                return None;
            }
            Some(self.radius - (self.radius * self.radius - r * r).max(0.0).sqrt())
        }

        /// The lowest the underside comes over (`x`, `y`) on the move, by
        /// trying `steps` + 1 evenly spaced positions over the stretch of
        /// the move where the bit covers the point, its ends included.
        fn brute(&self, from: P3, to: P3, x: f64, y: f64, steps: usize) -> Option<f64> {
            let (dx, dy, dz) = (to[0] - from[0], to[1] - from[1], to[2] - from[2]);
            let (ex, ey) = (from[0] - x, from[1] - y);
            let (a, b, c) = (dx * dx + dy * dy, 2.0 * (ex * dx + ey * dy), ex * ex + ey * ey);
            let (lo, hi) = if a == 0.0 {
                (0.0, 1.0)
            } else {
                let disc = b * b - 4.0 * a * (c - self.radius * self.radius);
                if disc < 0.0 {
                    return None;
                }
                let root = disc.sqrt();
                (((-b - root) / (2.0 * a)).max(0.0), ((-b + root) / (2.0 * a)).min(1.0))
            };
            if lo > hi {
                return None;
            }
            (0..=steps)
                .filter_map(|k| {
                    let t = lo + (hi - lo) * k as f64 / steps as f64;
                    let r = (ex + dx * t).hypot(ey + dy * t);
                    self.underside(r).map(|h| from[2] + dz * t + h)
                })
                .reduce(f64::min)
        }
    }

    fn noses() -> Vec<Nose> {
        vec![Nose::ball(6.0), Nose::ball(1.0), Nose::ball(3.175)]
    }

    /// Level moves, moves that climb and dive at several slopes, a slanted
    /// diagonal, plunges down and up, and a move almost straight down.
    fn ball_moves() -> Vec<(P3, P3)> {
        let mut moves = vec![
            ([2.0, 5.0, -1.0], [12.0, 5.0, -1.0]),
            ([3.0, 2.0, -0.5], [11.0, 9.0, -0.5]),
            ([7.0, 5.0, 1.0], [7.0, 5.0, -2.0]),
            ([7.0, 5.0, -2.0], [7.0, 5.0, 0.5]),
            ([7.0, 5.0, 0.0], [7.01, 5.0, -2.0]),
        ];
        for degrees in [2.0f64, 10.0, 30.0, 60.0, 85.0] {
            let rise = 10.0 * degrees.to_radians().tan();
            moves.push(([2.0, 5.0, -0.5], [12.0, 5.0, -0.5 - rise]));
            moves.push(([2.0, 5.0, -0.5 - rise], [12.0, 5.0, -0.5]));
        }
        moves.push(([3.0, 2.0, -0.2], [11.0, 9.0, -3.0]));
        moves
    }

    /// The profile of a ball is its exact underside, worked out another way.
    #[test]
    fn a_balls_profile_is_its_exact_underside() {
        for nose in noses() {
            let profile = nose.profile();
            for k in 0..=2000 {
                let r = nose.radius * 1.01 * k as f64 / 2000.0;
                match (profile.height(r), nose.underside(r)) {
                    (Some(got), Some(want)) => {
                        assert!((got - want).abs() < 1e-9, "{nose:?} at {r}: {got} and {want}")
                    }
                    (None, None) => {}
                    other => panic!("{nose:?} at {r}: {other:?}"),
                }
            }
            // The widths at a depth are where the underside reaches it.
            for k in 0..=200 {
                let depth = 1.2 * nose.radius * k as f64 / 200.0;
                let r = profile.radius_at(depth);
                assert!(r <= profile.radius);
                if r < profile.radius - 1e-9 {
                    assert!((nose.underside(r).unwrap() - depth).abs() < 1e-9, "{nose:?} at {depth}");
                } else {
                    assert!(nose.underside(profile.radius).unwrap() <= depth + 1e-9);
                }
            }
        }
    }

    /// Over points at many distances from the path and beyond its ends, the
    /// lowest the underside comes on a move is what a brute-force sweep of
    /// the bit's exact underside finds, stepped finely along the move: never
    /// above it, and below it by no more than a step's worth, 0.002 mm.
    #[test]
    fn a_balls_lowest_point_on_a_move_matches_a_brute_force_sweep() {
        let mut worst: f64 = 0.0;
        for nose in noses() {
            let profile = nose.profile();
            for (from, to) in ball_moves() {
                let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
                let length = dx.hypot(dy);
                // Along and across the move, in mm; a plunge has no along.
                let (ux, uy) = if length > 0.0 { (dx / length, dy / length) } else { (1.0, 0.0) };
                for i in 0..=24 {
                    let along = -nose.radius - 0.3 + (length + 2.0 * nose.radius + 0.6) * i as f64 / 24.0;
                    for j in 0..=30 {
                        let across = nose.radius * 1.04 * (j as f64 / 15.0 - 1.0);
                        let (x, y) = (from[0] + ux * along - uy * across, from[1] + uy * along + ux * across);
                        let (ex, ey) = (from[0] - x, from[1] - y);
                        let (a, b, c) = (dx * dx + dy * dy, 2.0 * (ex * dx + ey * dy), ex * ex + ey * ey);
                        let exact = profile.lowest_over(a, b, c, from[2], to[2] - from[2]);
                        let brute = nose.brute(from, to, x, y, 4000);
                        match (exact, brute) {
                            (Some(exact), Some(brute)) => {
                                assert!(
                                    exact <= brute + 1e-9 && brute - exact < 0.002,
                                    "{nose:?}, {from:?} to {to:?}, at ({x}, {y}): exact {exact}, brute force {brute}"
                                );
                                worst = worst.max(brute - exact);
                            }
                            (None, None) => {}
                            // At the very rim one may see the point and the other not.
                            (exact, brute) => {
                                let r = |t: f64| (ex + dx * t).hypot(ey + dy * t);
                                let nearest = (0..=1000).map(|k| r(k as f64 / 1000.0)).fold(f64::INFINITY, f64::min);
                                assert!(
                                    (nearest - nose.radius).abs() < 1e-3,
                                    "{nose:?}, {from:?} to {to:?}, at ({x}, {y}): {exact:?} and {brute:?}"
                                );
                            }
                        }
                    }
                }
            }
        }
        assert!(worst < 0.002, "{worst}");
    }

    /// A height map cut with a ball is, cell by cell, what
    /// a brute-force sweep of the bit's exact underside leaves, and cells it
    /// cannot reach keep their height.
    #[test]
    fn a_balls_cut_in_a_height_map_matches_a_brute_force_sweep() {
        for nose in [Nose::ball(4.0), Nose::ball(1.0)] {
            let profile = nose.profile();
            for (from, to) in [
                ([3.0, 5.0, -1.5], [13.0, 5.0, -1.5]),
                ([3.0, 5.0, -0.2], [13.0, 7.0, -0.2 - 10.0 * 20f64.to_radians().tan()]),
                ([13.0, 3.0, -4.0], [4.0, 8.0, -0.3]),
                ([8.0, 5.0, 2.0], [8.0, 5.0, -2.5]),
            ] {
                let mut map = HeightMap::new(16.0, 10.0, 0.1);
                map.cut(&profile, from, to);
                let (mut too_high, mut too_deep) = (0.0f64, 0.0f64);
                for iy in 0..map.ny {
                    for ix in 0..map.nx {
                        let [x, y] = map.centre(ix, iy);
                        let want = nose.brute(from, to, x, y, 3000).map_or(0.0, |z| z.min(0.0));
                        let found = map.at(ix, iy) as f64;
                        too_high = too_high.max(found - want);
                        too_deep = too_deep.max(want - found);
                    }
                }
                assert!(too_high < 0.002, "{nose:?} {from:?} to {to:?}: left {too_high} mm high");
                assert!(too_deep < 1e-5, "{nose:?} {from:?} to {to:?}: cut {too_deep} mm too deep");
            }
        }
    }

    /// Through the G-code: a ball end mill's groove is round, as wide at the
    /// surface as its ball is there, where it was simulated as a flat end
    /// mill as wide as itself; deeper than its ball, as wide as itself.
    #[test]
    fn a_ball_cuts_its_own_groove_from_a_file() {
        let ball = Tool { id: "b".into(), ..Tool::new("Ball 6", ToolKind::BallEnd, 6.0) };
        let tools = HashMap::from([(1, ball.clone()), (2, ball.clone())]);
        let text = "G90 G94\nG21\nM6 T1\nS12000 M3\nG54\nG0 X5.000 Y5.000\nG0 Z5.000\nG1 Z-1.000 F300\nG1 X35.000 F600\nG0 Z5.000\nM5\nM6 T2\nS12000 M3\nG0 X5.000 Y15.000\nG0 Z5.000\nG1 Z-3.000 F300\nG1 X35.000 F600\nG0 Z5.000\nM5\nG28\nM30\n";
        let sim = simulate(&interpret(text).unwrap(), &tools, 40.0, 20.0, 10.0, 0.05);
        assert!(sim.problems.is_empty(), "{:?}", sim.problems);
        let ix = (20.0 / 0.05) as usize;
        for (tool, y0, depth) in [(&ball, 5.0, 1.0), (&ball, 15.0, 3.0)] {
            for iy in 0..sim.map.ny {
                let [_, y] = sim.map.centre(ix, iy);
                let d = (y - y0).abs();
                if d > 4.5 {
                    continue;
                }
                let want = tool.underside_height(d).map_or(0.0, |h| (h - depth).min(0.0));
                close(sim.map.at(ix, iy), want, 1e-5);
            }
            // The groove's width at the surface is the width the bit cuts at that depth.
            let half = tool.cutting_width_at(depth) / 2.0;
            assert!(sim.map.sample(20.0, y0 + half - 0.06).unwrap() < 0.0);
            assert_eq!(sim.map.sample(20.0, y0 + half + 0.06).unwrap(), 0.0);
        }
        // 1 mm into a 6 mm ball: 2 sqrt(1 · 5) wide, not 6.
        assert!((ball.cutting_width_at(1.0) - 2.0 * 5f64.sqrt()).abs() < 1e-12);
    }

    /// A profile is read by the page: a tool with no ball is written as it
    /// always was, one with a ball says so.
    #[test]
    fn a_profile_names_its_ball_only_when_it_has_one() {
        let json = |p: &ToolProfile| serde_json::to_string(p).unwrap();
        assert_eq!(json(&ToolProfile::flat(3.0)), r#"{"radius":1.5,"tipRadius":1.5,"slope":0.0,"round":0.0}"#);
        assert_eq!(json(&ToolProfile::v_bit(6.0, 0.0, 90.0)).contains("ball"), false);
        assert_eq!(json(&ToolProfile::ball(3.0)), r#"{"radius":1.5,"tipRadius":1.5,"slope":0.0,"round":0.0,"ball":1.5}"#);
    }
}
