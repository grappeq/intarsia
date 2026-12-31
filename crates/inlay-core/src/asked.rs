//! What a step is asked to cut of a part beyond what the part has: material
//! the user typed away, which the check of the stock against the part takes
//! as asked for and not as cut into the part.
//!
//! Now: a bevel of a chamfer tied to the model, typed wider than the part has
//! it, and a part's plain edge bevelled or rounded by such a chamfer, the
//! part having it 0 wide ([`bevels_of`]). Any other bevel cut by a width
//! typed is a [`Bevel`] as well, and is asked for the same way:
//! [`Asked::add`] takes it in, once the step that cuts it has cut, for the
//! part the edge is of: which cells of the stock's grid it asks for, and how
//! low the stock may stand at each, no lower than the bevel's slope nor than
//! the step really cut. The check (`against::check_part`) counts a cell as
//! cut into the part only below that: a cut deeper than the bevel typed, or
//! than the step cut, or outside its band, or into another part, is still a
//! cut into a part.
//!
//! And: the ring a thread tied to the model bores out beyond the wall of a
//! part's hole, out to the thread's outer width ([`rings_of`]). A thread
//! is cut into the wall of its hole, which the part has smooth: that much
//! of the wall is asked for, down to where the hole goes, no lower than the
//! step cut.

use crate::against::{Grid, ModelMap};
use crate::geom::{length, point_segment_distance, Point, Region};
use crate::heights::{capital, list_of_shapes, plain_cut, shape_cuts, shapes_named, PlainCut};
use crate::project::{FeatureKind, Project, Side, Step, Task};
use crate::sim::HeightMap;

pub(crate) mod turning;

/// A width in whole thousandths of a mm, as the file keeps a width typed
/// and the page compares it: two widths are one where these are.
pub fn thousandths(mm: f64) -> i64 {
    (mm * 1000.0).round() as i64
}

/// Whether a width typed is wider than the part's own, to the thousandth.
pub fn wider(typed: f64, own: f64) -> bool {
    thousandths(typed) > thousandths(own)
}

/// A bevel cut along an edge to a width of the user's, in a section square
/// to the edge as `ops::chamfer` plans it: from the edge's line, where the
/// wall drops, into the material that stays, the bevel goes down from its
/// top, `width` in, to `width` over the tangent of its angle below that, at
/// the edge's line.
#[derive(Debug, Clone, PartialEq)]
pub struct Bevel {
    /// The shape whose edge it is.
    pub shape: u32,
    /// The part the edge is of, by its id among the drawing's models: the
    /// one part it is asked of.
    pub model: u32,
    /// The edge's line, placed on the stock: the drawing's millimetres from
    /// the stock's lower left corner.
    pub region: Region,
    /// Where the material is cut away: outside the region, the material
    /// that stays being inside it, or inside it, the material outside.
    pub side: Side,
    /// How far below the stock's top the bevel starts, mm.
    pub top: f64,
    /// How wide it is seen from above, mm.
    pub width: f64,
    /// Its slope, degrees off upright.
    pub angle: f64,
    /// Of an edge along part of its rim: the stretch of the edge's line it
    /// runs along, placed on the stock. The band beside it alone is asked.
    pub stretch: Option<crate::edges::Stretch>,
}

impl Bevel {
    /// How low the bevel leaves the stock at `p`, in the stock's Z, the top
    /// face at 0: on the side of the material that stays and within its
    /// width of the edge's line, else None. The edge's line itself is the
    /// bevel's foot. Of an edge along part of its rim, within its width of
    /// the stretch and past neither of its ends.
    pub fn floor_at(&self, p: Point) -> Option<f64> {
        let staying = self.region.contains(p) == (self.side == Side::Outside);
        let x = match &self.stretch {
            Some(stretch) if stretch.past_an_end(p) => return None,
            Some(stretch) => stretch.distance(p),
            None => self.region.distance_to_boundary(p),
        };
        let tan = self.angle.to_radians().tan();
        (staying && x <= self.width && tan > 0.0).then(|| -(self.top + (self.width - x) / tan))
    }
}

/// The bevels a step asks to be cut wider than the part has them: of a
/// chamfer tied to the model, each edge bevelled (not rounded) with a width
/// typed wider than the part's, to the thousandth ([`wider`]), and each
/// plain edge, whose width the part has as 0: bevelled to its width, the
/// row's or the step's, at the V-bit's angle, or rounded by a
/// corner-rounding bit, which a bevel of 45° as wide as its radius holds;
/// where the step's shapes can be cut. Whether the step's file could be made
/// is not asked here: the list asks only of one that was ([`Asked::add`]),
/// and no lower than it really cut. In the step's order, each shape once.
pub fn bevels_of(project: &Project, step: &Step) -> Vec<Bevel> {
    let (Task::Chamfer { .. }, Some(tied), Some(design)) = (&step.task, step.from_model.as_ref(), project.design.as_ref()) else {
        return Vec::new();
    };
    let Ok(cuts) = shape_cuts(project, step) else {
        return Vec::new();
    };
    let mut out: Vec<Bevel> = Vec::new();
    for cut in cuts {
        if out.iter().any(|b| b.shape == cut.shape) || cut.nothing_to_cut.is_some() {
            continue;
        }
        let Some((model, edge)) = design
            .regions
            .iter()
            .find(|r| r.id == cut.shape)
            .and_then(|r| r.feature.as_ref())
            .filter(|f| f.kind == FeatureKind::Edge)
            .and_then(|f| Some((f.model, f.edge?)))
        else {
            continue;
        };
        let (width, angle) = if crate::edges::is_plain(&edge) {
            // As its cut has it: the width it is bevelled to, or the
            // rounding's radius.
            let Some(width) = cut.width else {
                continue;
            };
            match plain_cut(project, step) {
                PlainCut::Bevel(angle) => (width, angle),
                PlainCut::Round(_) => (width, 45.0),
            }
        } else {
            let (Some(width), Some(angle)) = (tied.width_of(cut.shape), edge.angle) else {
                continue;
            };
            (width, angle)
        };
        if !wider(width, edge.width) {
            continue;
        }
        let Some(region) = design.placed_regions(&[cut.shape]).into_iter().next() else {
            continue;
        };
        let stretch = match edge.along {
            Some(_) => match design.placed_along(cut.shape) {
                Some(points) => Some(crate::edges::Stretch { points }),
                None => continue,
            },
            None => None,
        };
        out.push(Bevel {
            shape: cut.shape,
            model,
            region,
            side: cut.side.unwrap_or(edge.side),
            top: cut.start,
            width,
            angle,
            stretch,
        });
    }
    out
}

/// The ring a thread step tied to the model bores beyond the wall of a
/// part's hole: from the hole's wall out to the thread's outer width, from
/// where the hole begins down to where the part has it go.
#[derive(Debug, Clone, PartialEq)]
pub struct Ring {
    /// The shape of the hole.
    pub shape: u32,
    /// The part the hole is of, by its id among the drawing's models.
    pub model: u32,
    /// The hole's centre, placed on the stock.
    pub at: Point,
    /// The hole's radius, as the part has it, mm.
    pub inner: f64,
    /// The thread's outer radius, as the simulation bores it, mm.
    pub outer: f64,
    /// How far below the stock's top the hole begins, mm.
    pub top: f64,
    /// How far below the stock's top it goes, mm: past the stock's bottom
    /// for one right through.
    pub bottom: f64,
}

/// The rings a thread step tied to the model bores beyond the walls of its
/// part's holes, one a hole it threads, where its thread mill is chosen and
/// cuts the thread, and the thread is wider than the hole; where the step's
/// shapes can be cut. Whether the step's file could be made is not asked
/// here, as of [`bevels_of`]. In the step's order, each shape once.
pub fn rings_of(project: &Project, step: &Step) -> Vec<Ring> {
    let (Task::Thread { .. }, Some(_), Some(design)) = (&step.task, step.from_model.as_ref(), project.design.as_ref()) else {
        return Vec::new();
    };
    let Some(outer) = crate::build::thread_outer_radius(project, step) else {
        return Vec::new();
    };
    let Ok(cuts) = shape_cuts(project, step) else {
        return Vec::new();
    };
    let thickness = project.base.thickness;
    let mut out: Vec<Ring> = Vec::new();
    for cut in cuts {
        if out.iter().any(|r| r.shape == cut.shape) || cut.nothing_to_cut.is_some() {
            continue;
        }
        let Some((model, hole)) = design
            .regions
            .iter()
            .find(|r| r.id == cut.shape)
            .and_then(|r| r.feature.as_ref())
            .and_then(|f| Some((f.model, f.hole?)))
        else {
            continue;
        };
        let inner = hole.diameter / 2.0;
        if outer <= inner {
            continue;
        }
        let Some(region) = design.placed_regions(&[cut.shape]).into_iter().next() else {
            continue;
        };
        out.push(Ring {
            shape: cut.shape,
            model,
            at: crate::build::hole_centre(&region),
            inner,
            outer,
            top: cut.start,
            // Where the part has the hole go, a depth typed deeper being no
            // hole of the part's: right through, past the stock's bottom.
            bottom: match cut.part.map_or((cut.through, cut.depth), |own| (own.through, own.depth)) {
                (true, _) | (false, None) => thickness + 1.0,
                (false, Some(depth)) => depth,
            },
        });
    }
    out
}

/// The line of a thread's file that says it bores the holes of the part
/// out to the thread's outer width, which the check against the part takes
/// as asked for. None where it bores none so.
pub fn ring_said(project: &Project, step: &Step) -> Option<String> {
    let rings = rings_of(project, step);
    let ids: Vec<u32> = rings.iter().map(|r| r.shape).collect();
    let outer = rings.first()?.outer;
    Some(format!(
        "{} threaded wider than the part has {}, to the thread's outer width, {} mm: the check against the part takes that as asked for.",
        capital(&shapes_named(&ids, "is", "are")),
        if ids.len() == 1 { "it" } else { "them" },
        crate::heights::millimetres((outer * 200.0).round() / 100.0),
    ))
}

/// What the steps so far asked of the parts: for each part asked of, by its
/// model id, how low the stock may stand at each cell of the stock's grid,
/// row by row from its lowest, NaN where nothing is asked.
///
/// Of the face of the material first up, as the material first lay
/// (`parts`). Of another face, asked by a step after a turn, as the side
/// with that face up sees the part (`faces`): its cells as the material
/// lies when [`crate::turn::shapes::lie_of`] lays it with that face up, its
/// heights below that face, as the stock of that side has them. Of a slant of
/// a bar on the 4th axis (`slants`), its cells and its heights as the stock
/// has them with the bar turned there, the one grid of every side at it. And of
/// the round stock of a bar (`rounds`), line by line ([`turning`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Asked {
    parts: Vec<(u32, Vec<f32>)>,
    faces: Vec<(u32, crate::turn::Face, Vec<f32>)>,
    slants: Vec<(u32, crate::turn::Slant, Vec<f32>)>,
    rounds: Vec<(u32, Vec<f32>)>,
}

impl Asked {
    /// Of part `model` alone the floors `floors`, as the side they are seen from has
    /// them: to be taken in ([`Asked::add_seen`], [`Asked::add_seen_at`]).
    pub(crate) fn seen(model: u32, floors: Vec<f32>) -> Asked {
        Asked { parts: vec![(model, floors)], ..Asked::default() }
    }

    /// The floors asked of part `model` from the face first up, one a cell;
    /// empty where none is.
    pub fn of(&self, model: u32) -> &[f32] {
        self.parts.iter().find(|(m, _)| *m == model).map_or(&[], |(_, f)| &f[..])
    }

    /// The floors asked of part `model` from `face`, as [`Asked`] keeps them
    /// for that face; empty where none is.
    pub fn of_face(&self, model: u32, face: crate::turn::Face) -> &[f32] {
        if face == crate::turn::Face::Top {
            return self.of(model);
        }
        self.faces.iter().find(|(m, f, _)| *m == model && *f == face).map_or(&[], |(_, _, floors)| &floors[..])
    }

    /// The floors asked of part `model` with the bar turned to `slant`; empty
    /// where none is.
    pub(crate) fn of_slant(&self, model: u32, slant: crate::turn::Slant) -> &[f32] {
        self.slants.iter().find(|(m, s, _)| *m == model && *s == slant).map_or(&[], |(_, _, floors)| &floors[..])
    }

    /// Takes in `seen`, the floors asked of the parts by a step cut with the
    /// bar turned to `slant`, as they are, the lowest kept where both ask.
    pub(crate) fn add_seen_at(&mut self, seen: &Asked, slant: crate::turn::Slant) {
        for (model, floors) in &seen.parts {
            match self.slants.iter_mut().find(|(m, s, _)| m == model && *s == slant) {
                Some((_, _, kept)) => {
                    for (here, &new) in kept.iter_mut().zip(floors) {
                        if !new.is_nan() && (here.is_nan() || new < *here) {
                            *here = new;
                        }
                    }
                }
                None => self.slants.push((*model, slant, floors.clone())),
            }
        }
    }

    /// Takes in `seen`, the floors asked of the parts by a step cut with the
    /// material lying as `lie`, on its grid of `nx` by `ny` cells and as the
    /// side up sees the parts, kept as of the face of the first lie: each
    /// cell brought to where [`Asked`] keeps the face up, the lowest kept
    /// where both ask. With an edge up, kept as the edge's page lays the
    /// material ([`crate::turn::shapes::lie_of`]), so that a bevel typed
    /// wider from an edge is asked for there as from a face.
    pub(crate) fn add_seen(&mut self, seen: &Asked, lie: crate::turn::Lie, nx: usize, ny: usize) {
        let face = lie.up();
        let Some(kept) = crate::turn::shapes::lie_of(face) else {
            return;
        };
        let flip = crate::views::Flip::on(lie, kept, nx, ny);
        for (model, floors) in &seen.parts {
            let moved = flip.cells(floors);
            let at = if face == crate::turn::Face::Top {
                match self.parts.iter().position(|(m, _)| m == model) {
                    Some(k) => &mut self.parts[k].1,
                    None => {
                        self.parts.push((*model, vec![f32::NAN; moved.len()]));
                        &mut self.parts.last_mut().expect("pushed").1
                    }
                }
            } else {
                match self.faces.iter().position(|(m, f, _)| m == model && *f == face) {
                    Some(k) => &mut self.faces[k].2,
                    None => {
                        self.faces.push((*model, face, vec![f32::NAN; moved.len()]));
                        &mut self.faces.last_mut().expect("pushed").2
                    }
                }
            };
            for (here, new) in at.iter_mut().zip(moved) {
                if !new.is_nan() && (here.is_nan() || new < *here) {
                    *here = new;
                }
            }
        }
    }

    /// Takes in `bevels`, cut by a step whose file was made, the stock as it
    /// stands after that step being `stock`: each asks of its own part the
    /// cells it reaches, down to its slope, but no lower than the stock
    /// stands there now, what the step really cut, and only where the part
    /// stands no higher than the bevel's top, `part` giving each part's map
    /// by its model id: a wall of the part standing in the band is not the
    /// face the bevel is cut from. Where several ask, the lowest.
    pub fn add<'a>(&mut self, bevels: &[Bevel], stock: &HeightMap, part: impl Fn(u32) -> Option<&'a ModelMap>) {
        let grid = Grid { cell: stock.cell, nx: stock.nx, ny: stock.ny, start: stock.start };
        for bevel in bevels {
            let k = match self.parts.iter().position(|(m, _)| *m == bevel.model) {
                Some(k) => k,
                None => {
                    self.parts.push((bevel.model, vec![f32::NAN; grid.nx * grid.ny]));
                    self.parts.len() - 1
                }
            };
            floors(std::slice::from_ref(bevel), grid, Some(&stock.z), part(bevel.model), &mut self.parts[k].1);
        }
    }

    /// Takes in `rings`, bored by a thread step whose file was made, as
    /// [`Asked::add`] takes in bevels: each asks of its own part the cells
    /// whose middles lie beyond the hole's wall and within the thread's
    /// outer width, down to where the hole goes, but no lower than the stock
    /// stands there now, and only where the part stands no higher than where
    /// the hole begins. Only what the thread itself took is asked: a cell
    /// that `before`, the stock's height there before the step by the
    /// part's id and the cell's column and row, has cut into the part
    /// already, below its top there, or that it does not give, is not, so
    /// that a cut an earlier step made into the wall stays one.
    pub fn add_rings<'a>(
        &mut self,
        rings: &[Ring],
        stock: &HeightMap,
        part: impl Fn(u32) -> Option<&'a ModelMap>,
        before: impl Fn(u32, usize, usize) -> Option<f32>,
    ) {
        let grid = Grid { cell: stock.cell, nx: stock.nx, ny: stock.ny, start: stock.start };
        if grid.nx == 0 || grid.ny == 0 {
            return;
        }
        for ring in rings {
            let k = match self.parts.iter().position(|(m, _)| *m == ring.model) {
                Some(k) => k,
                None => {
                    self.parts.push((ring.model, vec![f32::NAN; grid.nx * grid.ny]));
                    self.parts.len() - 1
                }
            };
            let map = part(ring.model);
            let floors = &mut self.parts[k].1;
            let range = |c: f64, s: f64, n: usize| {
                let low = ((c - ring.outer - s) / grid.cell - 0.5).ceil().max(0.0) as usize;
                let high = (((c + ring.outer - s) / grid.cell - 0.5).floor().max(-1.0) + 1.0) as usize;
                low..high.min(n)
            };
            for iy in range(ring.at[1], grid.start[1], grid.ny) {
                for ix in range(ring.at[0], grid.start[0], grid.nx) {
                    let [x, y] = grid.centre(ix, iy);
                    let off = length(x - ring.at[0], y - ring.at[1]);
                    if off <= ring.inner || off > ring.outer {
                        continue;
                    }
                    // A wall of the part standing above where the hole begins.
                    let top = map.and_then(|m| m.at(ix, iy).top);
                    if top.is_some_and(|top| top > -(ring.top as f32) + ON_THE_FACE) {
                        continue;
                    }
                    // Cut into before the thread came to it.
                    let intact = top.unwrap_or(-(ring.top as f32)) - UNTOUCHED;
                    if before(ring.model, ix, iy).is_none_or(|z| z < intact) {
                        continue;
                    }
                    let at = iy * grid.nx + ix;
                    // No lower than the step cut.
                    let floor = (-(ring.bottom) as f32).max(stock.z[at]);
                    let here = &mut floors[at];
                    if here.is_nan() || floor < *here {
                        *here = floor;
                    }
                }
            }
        }
    }
}

/// How far above a bevel's top the part may stand where it is asked, mm:
/// the face the bevel is cut from, as its map has it.
const ON_THE_FACE: f32 = 0.01;

/// How far below the part's top the stock may stand where a thread's ring
/// is asked, mm, before the thread, and the wall still be taken as whole
/// there: what a step that cleared down to the face may leave below it.
const UNTOUCHED: f32 = 0.05;

/// Lowers `floors`, one a cell of `grid` row by row from its lowest, to how
/// low each of `bevels` asks the stock to stand there (see
/// [`Bevel::floor_at`]), raised to `cut` where given, the stock's heights
/// after the step that cut them, and only where `part`, given, stands no
/// higher than the bevel's top: the lowest asked, where several are. A cell
/// none asks for is NaN, as `floors` starts; it is made so when it is not as
/// long as the grid. Only the cells within a bevel's width of one of its
/// edge's segments are looked at, so the cost follows the band, not the
/// shape's area.
pub fn floors(bevels: &[Bevel], grid: Grid, cut: Option<&[f32]>, part: Option<&ModelMap>, floors: &mut Vec<f32>) {
    if bevels.is_empty() {
        return;
    }
    if floors.len() != grid.nx * grid.ny {
        *floors = vec![f32::NAN; grid.nx * grid.ny];
    }
    if grid.nx == 0 || grid.ny == 0 {
        return;
    }
    for bevel in bevels {
        let tan = bevel.angle.to_radians().tan();
        let width = bevel.width;
        if !(tan > 0.0) || !(width >= 0.0) {
            continue;
        }
        let segments: Vec<(Point, Point)> = bevel
            .region
            .rings()
            .flat_map(|ring| {
                let n = ring.len();
                (0..n).map(move |i| (ring[i], ring[(i + 1) % n]))
            })
            .collect();
        if segments.is_empty() {
            continue;
        }
        // The band is beside the stretch alone, of an edge along part of
        // its rim; which side of the line a cell is on is of the whole ring.
        let near_to: Vec<(Point, Point)> = match &bevel.stretch {
            Some(stretch) => stretch.points.windows(2).map(|w| (w[0], w[1])).collect(),
            None => segments.clone(),
        };
        // The cells of the grid from `lo` to `hi`, as columns or rows.
        let first = |v: f64, s: f64, n: usize| (((v - s) / grid.cell).floor().max(0.0) as usize).min(n);
        let span = |lo: f64, hi: f64, s: f64, n: usize| (first(lo - width, s, n), (first(hi + width, s, n - 1) + 1).min(n));
        let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for &(a, b) in &near_to {
            lo = [lo[0].min(a[0]).min(b[0]), lo[1].min(a[1]).min(b[1])];
            hi = [hi[0].max(a[0]).max(b[0]), hi[1].max(a[1]).max(b[1])];
        }
        let ((x0, x1), (y0, y1)) = (span(lo[0], hi[0], grid.start[0], grid.nx), span(lo[1], hi[1], grid.start[1], grid.ny));
        if x1 <= x0 || y1 <= y0 {
            continue;
        }
        let w = x1 - x0;
        // The distance of each cell near the edge's line to it, from the
        // segments it lies near: within the width, the nearest of all.
        let mut near = vec![f64::INFINITY; w * (y1 - y0)];
        let mut touched: Vec<usize> = Vec::new();
        for &(a, b) in &near_to {
            let (sx0, sx1) = span(a[0].min(b[0]), a[0].max(b[0]), grid.start[0], grid.nx);
            let (sy0, sy1) = span(a[1].min(b[1]), a[1].max(b[1]), grid.start[1], grid.ny);
            for iy in sy0.max(y0)..sy1.min(y1) {
                for ix in sx0.max(x0)..sx1.min(x1) {
                    let d = point_segment_distance(grid.centre(ix, iy), a, b);
                    if d > width {
                        continue;
                    }
                    let k = (iy - y0) * w + ix - x0;
                    if near[k].is_infinite() {
                        touched.push(k);
                    }
                    near[k] = near[k].min(d);
                }
            }
        }
        touched.sort_unstable();
        // Which side of the line a cell is on, row by row: where the row's
        // middle crosses the rings, as `Region::contains` counts them.
        let mut row: Option<(usize, Vec<f64>)> = None;
        for k in touched {
            let (iy, ix) = (y0 + k / w, x0 + k % w);
            let p = grid.centre(ix, iy);
            if row.as_ref().is_none_or(|(at, _)| *at != iy) {
                let y = p[1];
                let mut xs: Vec<f64> = segments
                    .iter()
                    .filter(|(a, b)| (a[1] > y) != (b[1] > y))
                    .map(|(a, b)| a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]))
                    .collect();
                xs.sort_unstable_by(f64::total_cmp);
                row = Some((iy, xs));
            }
            let xs = &row.as_ref().expect("made above").1;
            let inside = (xs.len() - xs.partition_point(|&x| x <= p[0])) % 2 == 1;
            if inside != (bevel.side == Side::Outside) {
                continue;
            }
            if bevel.stretch.as_ref().is_some_and(|stretch| stretch.past_an_end(p)) {
                continue;
            }
            let at = iy * grid.nx + ix;
            // A wall of the part standing above the bevel's top.
            if part.and_then(|map| map.at(ix, iy).top).is_some_and(|top| top > -(bevel.top as f32) + ON_THE_FACE) {
                continue;
            }
            let floor = (-(bevel.top + (width - near[k]) / tan)) as f32;
            // No lower than the step cut.
            let floor = match cut.and_then(|z| z.get(at)) {
                Some(&z) => floor.max(z),
                None => floor,
            };
            let here = &mut floors[at];
            if here.is_nan() || floor < *here {
                *here = floor;
            }
        }
    }
}

/// The line of a chamfer's file that says it bevels edges wider than the
/// part has them, as typed, which the check against the part takes as asked
/// for. None where it bevels none so.
pub fn wider_said(project: &Project, step: &Step) -> Option<String> {
    let ids: Vec<u32> = bevels_of(project, step).iter().filter(|b| !is_plain(project, b.shape)).map(|b| b.shape).collect();
    if ids.is_empty() {
        return None;
    }
    let one = ids.len() == 1;
    Some(format!(
        "{} bevelled wider than the part has {}, to the width typed: the check against the part takes that as asked for.",
        capital(&shapes_named(&ids, "is", "are")),
        if one { "it" } else { "them" },
    ))
}

/// Whether shape `shape` of the drawing is a part's plain edge.
fn is_plain(project: &Project, shape: u32) -> bool {
    project
        .design
        .iter()
        .flat_map(|d| &d.regions)
        .find(|r| r.id == shape)
        .and_then(|r| r.feature.as_ref())
        .is_some_and(crate::heights::is_plain_edge)
}

/// The line of a chamfer's file that says it shapes plain edges of the part,
/// which the check against the part takes as asked for: "Shapes 8 and 9 are
/// plain edges of the part, bevelled 1 mm wide as typed: the check against
/// the part takes that as asked for." Edges of several widths are said each
/// with its own; edges a corner-rounding bit rounds, with its radius. None
/// where it shapes none.
pub fn plain_said(project: &Project, step: &Step) -> Option<String> {
    let bevels: Vec<Bevel> = bevels_of(project, step).into_iter().filter(|b| is_plain(project, b.shape)).collect();
    if bevels.is_empty() {
        return None;
    }
    let ids: Vec<u32> = bevels.iter().map(|b| b.shape).collect();
    let mm = crate::heights::millimetres;
    let how = match plain_cut(project, step) {
        PlainCut::Round(radius) => format!("rounded to the bit's {} mm radius", mm(radius)),
        PlainCut::Bevel(_) => {
            // By width, in the order first met.
            let mut widths: Vec<(i64, Vec<u32>)> = Vec::new();
            for b in &bevels {
                match widths.iter_mut().find(|(w, _)| *w == thousandths(b.width)) {
                    Some((_, shapes)) => shapes.push(b.shape),
                    None => widths.push((thousandths(b.width), vec![b.shape])),
                }
            }
            if let [(width, _)] = widths.as_slice() {
                format!("bevelled {} mm wide as typed", mm(*width as f64 / 1000.0))
            } else {
                let each: Vec<String> = widths
                    .iter()
                    .map(|(width, shapes)| format!("{} mm wide ({})", mm(*width as f64 / 1000.0), list_of_shapes(shapes)))
                    .collect();
                let (last, rest) = each.split_last().expect("two or more");
                format!("bevelled as typed, {} and {last}", rest.join(", "))
            }
        }
    };
    Some(format!(
        "{} of the part, {how}: the check against the part takes that as asked for.",
        capital(&shapes_named(&ids, "is a plain edge", "are plain edges")),
    ))
}

/// The shapes a chamfer tied to the model bevels narrower than the part has
/// them, to a width typed, to the thousandth ([`wider`]), where the step's
/// shapes can be cut: material of the part's own bevel is left there. In
/// the step's order, each once.
pub fn narrower_of(project: &Project, step: &Step) -> Vec<u32> {
    let (Task::Chamfer { .. }, Some(tied), Some(design)) = (&step.task, step.from_model.as_ref(), project.design.as_ref()) else {
        return Vec::new();
    };
    let Ok(cuts) = shape_cuts(project, step) else {
        return Vec::new();
    };
    let mut out: Vec<u32> = Vec::new();
    for cut in cuts {
        if out.contains(&cut.shape) || cut.nothing_to_cut.is_some() {
            continue;
        }
        let edge = design
            .regions
            .iter()
            .find(|r| r.id == cut.shape)
            .and_then(|r| r.feature.as_ref())
            .filter(|f| f.kind == FeatureKind::Edge)
            .and_then(|f| f.edge);
        let narrower = edge.zip(tied.width_of(cut.shape)).is_some_and(|(edge, width)| edge.angle.is_some() && wider(edge.width, width));
        if narrower {
            out.push(cut.shape);
        }
    }
    out
}

/// The line of a chamfer's file that says it bevels edges narrower than the
/// part has them, as typed: material is left there, which is no fault. None
/// where it bevels none so.
pub fn narrower_said(project: &Project, step: &Step) -> Option<String> {
    let ids = narrower_of(project, step);
    if ids.is_empty() {
        return None;
    }
    let one = ids.len() == 1;
    Some(format!(
        "{} bevelled narrower than the part has {}, to the width typed: material is left there.",
        capital(&shapes_named(&ids, "is", "are")),
        if one { "it" } else { "them" },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A square 20 mm a side, its lower left at (10, 10): a part's outline,
    /// the material inside it.
    fn square() -> Region {
        Region::new(vec![[10.0, 10.0], [30.0, 10.0], [30.0, 30.0], [10.0, 30.0]])
    }

    fn bevel(side: Side) -> Bevel {
        Bevel {
            shape: 7,
            model: 1,
            region: square(),
            side,
            top: 1.0,
            width: 3.0,
            angle: 45.0,
            stretch: None,
        }
    }

    /// What is asked of a part at a slant is kept as of that slant and that part
    /// alone, the lowest where two steps ask, and is given of no face. If this
    /// fails, a cut into the part from one direction is taken as asked for by
    /// a step cut from another.
    #[test]
    fn what_is_asked_at_a_slant_is_of_that_slant_alone() {
        let slant = |degrees: f64| crate::turn::Slant::of(crate::axis::Angle::of(degrees).unwrap()).unwrap();
        let of = |floors: [f32; 3]| Asked { parts: vec![(1, floors.to_vec())], ..Asked::default() };
        let mut asked = Asked::default();
        asked.add_seen_at(&of([f32::NAN, -2.0, -1.0]), slant(30.0));
        asked.add_seen_at(&of([-3.0, -1.0, f32::NAN]), slant(30.0));
        asked.add_seen_at(&of([f32::NAN, -9.0, f32::NAN]), slant(30.001));
        assert_eq!(asked.of_slant(1, slant(30.0)), [-3.0, -2.0, -1.0]);
        assert_eq!(asked.of_slant(1, slant(30.001))[1], -9.0);
        assert!(asked.of_slant(2, slant(30.0)).is_empty() && asked.of_slant(1, slant(210.0)).is_empty());
        assert!(asked.of(1).is_empty() && crate::turn::Face::ALL.iter().all(|&face| asked.of_face(1, face).is_empty()));
    }

    /// A bevel asks for the band of its width beside the edge's line, on the
    /// side of the material that stays, down to its slope: at its foot on
    /// the line as deep as it is wide, at its top as high as it starts, and
    /// nothing past either. If this fails, the check takes a cut into the
    /// part as asked for, or a bevel typed as cut into the part.
    #[test]
    fn a_bevel_asks_for_its_band_down_to_its_slope_and_nothing_else() {
        let outside = bevel(Side::Outside);
        // On the line: the foot, 1 + 3 deep.
        assert!((outside.floor_at([10.0, 20.0]).unwrap() + 4.0).abs() < 1e-9);
        // 1 mm in: 1 + 2 deep; 3 mm in, the top: 1 deep.
        assert!((outside.floor_at([11.0, 20.0]).unwrap() + 3.0).abs() < 1e-9);
        assert!((outside.floor_at([13.0, 20.0]).unwrap() + 1.0).abs() < 1e-9);
        // Past its width, and on the side cut away: nothing asked.
        assert_eq!(outside.floor_at([13.5, 20.0]), None);
        assert_eq!(outside.floor_at([9.0, 20.0]), None);
        // An edge whose material is cut away inside: the band is outside.
        let inside = bevel(Side::Inside);
        assert!((inside.floor_at([9.0, 20.0]).unwrap() + 3.0).abs() < 1e-9);
        assert_eq!(inside.floor_at([11.0, 20.0]), None);
        // Steeper: 60° off upright, as deep at the foot as 3 / tan 60°.
        let steep = Bevel { angle: 60.0, ..bevel(Side::Outside) };
        assert!((steep.floor_at([10.0, 20.0]).unwrap() + 1.0 + 3.0 / 60f64.to_radians().tan()).abs() < 1e-9);
    }

    /// A bevel along part of its rim, the lower side of the square from 15
    /// to 25, asks for its band beside that stretch alone: not past its
    /// ends, nor beside the rest of the square, and the band walked asks
    /// what every cell asked does. If this fails, a bevel typed wider along
    /// part of a rim takes a cut into the sharp rim beyond as asked for.
    #[test]
    fn a_bevel_along_part_of_its_rim_asks_for_the_band_of_its_stretch_alone() {
        let part = Bevel {
            stretch: Some(crate::edges::Stretch { points: vec![[15.0, 10.0], [25.0, 10.0]] }),
            ..bevel(Side::Outside)
        };
        assert!((part.floor_at([20.0, 10.0]).unwrap() + 4.0).abs() < 1e-9);
        assert!((part.floor_at([15.0, 11.0]).unwrap() + 3.0).abs() < 1e-9);
        assert_eq!(part.floor_at([14.5, 11.0]), None, "past an end");
        assert_eq!(part.floor_at([25.5, 11.0]), None, "past the other");
        assert_eq!(part.floor_at([11.0, 20.0]), None, "beside the rest of the rim");
        assert_eq!(part.floor_at([20.0, 9.0]), None, "on the side cut away");
        let grid = Grid { cell: 1.0, nx: 40, ny: 40, start: [0.0; 2] };
        let mut walked = Vec::new();
        floors(std::slice::from_ref(&part), grid, None, None, &mut walked);
        let every = floors_everywhere(std::slice::from_ref(&part), grid);
        let same = walked.iter().zip(&every).all(|(a, b)| (a.is_nan() && b.is_nan()) || (a - b).abs() < 1e-6);
        assert!(same);
        // Ten cells along, three across.
        assert_eq!(walked.iter().filter(|v| !v.is_nan()).count(), 30);
    }

    /// The cells asked are those whose centre a bevel asks for, each at the
    /// lowest asked; the rest are NaN. If this fails, cells are taken as
    /// asked for that no bevel reaches, or one is missed.
    #[test]
    fn the_cells_asked_are_those_a_bevel_reaches_each_at_the_lowest() {
        let grid = Grid { cell: 1.0, nx: 40, ny: 40, start: [0.0; 2] };
        let mut asked = Vec::new();
        floors(&[], grid, None, None, &mut asked);
        assert!(asked.is_empty(), "nothing asked, nothing made");
        floors(&[bevel(Side::Outside)], grid, None, None, &mut asked);
        assert_eq!(asked.len(), 1600);
        let at = |asked: &[f32], ix: usize, iy: usize| asked[iy * 40 + ix];
        // Cell (10, 20) has its centre at 10.5: 0.5 in, 1 + 2.5 deep.
        assert!((at(&asked, 10, 20) + 3.5).abs() < 1e-6);
        assert!((at(&asked, 12, 20) + 1.5).abs() < 1e-6);
        assert!(at(&asked, 13, 20).is_nan(), "3.5 in: past the width");
        assert!(at(&asked, 9, 20).is_nan(), "beside the edge, cut away");
        assert!(at(&asked, 20, 20).is_nan(), "the middle of the part");
        assert_eq!(asked.iter().filter(|v| !v.is_nan()).count(), 20 * 20 - 14 * 14);
        // A second bevel deeper over the same cells: the lowest holds.
        floors(&[Bevel { top: 2.0, ..bevel(Side::Outside) }], grid, None, None, &mut asked);
        assert!((at(&asked, 10, 20) + 4.5).abs() < 1e-6);
    }

    /// What is asked is asked of the edge's own part, and no lower than the
    /// step really cut: where the stock stands higher after it, there; where
    /// it was cut deeper than the slope, the slope. If this fails, a cut into
    /// another part under the band, or below what the chamfer left, is
    /// silent.
    #[test]
    fn what_is_asked_is_of_its_own_part_and_no_lower_than_was_cut() {
        let grid = Grid { cell: 1.0, nx: 40, ny: 40, start: [0.0; 2] };
        let mut stock = grid.block();
        // The chamfer cut only half its slope at cell (10, 20), and past it at (11, 20).
        stock.z[20 * 40 + 10] = -2.0;
        stock.z[20 * 40 + 11] = -9.0;
        let mut asked = Asked::default();
        asked.add(&[bevel(Side::Outside)], &stock, |_| None);
        assert!(asked.of(2).is_empty(), "nothing asked of another part");
        let of = asked.of(1);
        assert_eq!(of.len(), 1600);
        assert!((of[20 * 40 + 10] + 2.0).abs() < 1e-6, "{}", of[20 * 40 + 10]);
        // Centre 11.5: 1.5 in, 1 + 1.5 deep, the slope.
        assert!((of[20 * 40 + 11] + 2.5).abs() < 1e-6, "{}", of[20 * 40 + 11]);
        // Uncut: the stock's top, which asks nothing below the part.
        assert_eq!(of[20 * 40 + 12], 0.0);
        // Of a second part, kept apart.
        asked.add(&[Bevel { model: 2, ..bevel(Side::Outside) }], &grid.block(), |_| None);
        assert_eq!(asked.of(2)[20 * 40 + 10], 0.0);
        assert!((asked.of(1)[20 * 40 + 10] + 2.0).abs() < 1e-6);
    }

    /// The floors, cell by cell, as `Bevel::floor_at` gives them over every
    /// cell of the grid: the plain answer the band's walk must give.
    fn floors_everywhere(bevels: &[Bevel], grid: Grid) -> Vec<f32> {
        let mut out = vec![f32::NAN; grid.nx * grid.ny];
        for bevel in bevels {
            for iy in 0..grid.ny {
                for ix in 0..grid.nx {
                    if let Some(floor) = bevel.floor_at(grid.centre(ix, iy)) {
                        let at = &mut out[iy * grid.nx + ix];
                        if at.is_nan() || (floor as f32) < *at {
                            *at = floor as f32;
                        }
                    }
                }
            }
        }
        out
    }

    /// An ellipse of `n` segments about (`cx`, `cy`), `a` by `b` across.
    fn ellipse(cx: f64, cy: f64, a: f64, b: f64, n: usize) -> Region {
        let outer = (0..n)
            .map(|i| {
                let t = i as f64 / n as f64 * std::f64::consts::TAU;
                [cx + a / 2.0 * t.cos(), cy + b / 2.0 * t.sin()]
            })
            .collect();
        Region::new(outer)
    }

    /// Walking the band near the edge's segments gives what every cell
    /// asked of `floor_at` gives, a hole in the shape, both sides and a
    /// curve with them. If this fails, the quick walk asks other cells, or
    /// other floors, than the bevel does.
    #[test]
    fn the_band_walked_asks_what_every_cell_asked_does() {
        let grid = Grid { cell: 0.25, nx: 160, ny: 140, start: [0.0; 2] };
        let mut holed = square();
        holed.holes.push(vec![[16.0, 26.0], [16.0, 24.0], [14.0, 24.0], [14.0, 26.0]]);
        for bevels in [
            vec![bevel(Side::Outside)],
            vec![bevel(Side::Inside)],
            vec![Bevel { region: holed.clone(), ..bevel(Side::Outside) }],
            vec![Bevel { region: ellipse(20.0, 17.0, 19.0, 14.0, 40), angle: 30.0, ..bevel(Side::Inside) }, bevel(Side::Outside)],
        ] {
            let mut walked = Vec::new();
            floors(&bevels, grid, None, None, &mut walked);
            let plain = floors_everywhere(&bevels, grid);
            let same = walked.iter().zip(&plain).all(|(a, b)| (a.is_nan() && b.is_nan()) || (a - b).abs() < 1e-6);
            assert!(same, "{bevels:?}");
            assert!(walked.iter().any(|v| !v.is_nan()));
        }
    }

    /// A bevel along a long curve, on a large stock at a fine cell, is asked
    /// in a moment: the cost follows its band. If this fails, a chamfer of
    /// a large round part holds up every pass of the list.
    #[test]
    fn a_long_curve_is_asked_in_a_moment() {
        let grid = Grid { cell: 0.12, nx: (200.0 / 0.12) as usize, ny: (150.0 / 0.12) as usize, start: [0.0; 2] };
        let curve = Bevel { region: ellipse(100.0, 75.0, 190.0, 140.0, 400), width: 2.5, ..bevel(Side::Outside) };
        let start = std::time::Instant::now();
        let mut asked = Vec::new();
        floors(&[curve], grid, None, None, &mut asked);
        let took = start.elapsed();
        assert!(asked.iter().filter(|v| !v.is_nan()).count() > 50_000);
        assert!(took.as_secs_f64() < 1.5, "{took:?}");
    }

    /// A width typed is wider than the part's only by a thousandth or more,
    /// as the page has it. If this fails, the page and the core disagree on
    /// a width typed a hair over the part's.
    #[test]
    fn wider_is_told_to_the_thousandth() {
        assert!(wider(1.501, 1.5));
        assert!(!wider(1.5004, 1.5));
        assert!(!wider(1.5, 1.5004));
        assert!(wider(1.5006, 1.5));
        assert_eq!(thousandths(2.9004), 2900);
    }
}
