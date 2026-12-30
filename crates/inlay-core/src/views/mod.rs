//! The stock as a list of views: one height map for each direction the
//! material was cut from, each in the frame of the lie it was cut in.
//!
//! The view of the face up is the stock's own map ([`Workpiece::map`]), with
//! its owners, the byte of who cut into a part, and the pieces glued in on it.
//! The others are kept aside ([`Aside`]), each once for all the stocks of a
//! stretch: a view that is not up does not change until the next turn, so the
//! stocks the list keeps share it.
//!
//! - **At a turn** the view of the face that comes up is set to the top of
//!   the material as seen from there: its own map as it was last cut, brought
//!   into the frame as the material now lies (two turns, about X then about Y,
//!   bring the first face up again spun half round), or a fresh face where it
//!   was never cut. Nothing of what is left changes.
//! - **A face at right angles to one cut before** (the material stood on an
//!   edge, or laid down again after an edge was cut): the view that comes up
//!   is lowered, and the underside raised, cube by cube by what every other
//!   view took (`cubes`): up to a cell more material than stands, never
//!   less. A hole into an edge that breaks out of no face up is not seen
//!   from above: the edge's view keeps it, and shows it again when that edge
//!   comes up. Where no view at right angles has cut, no cell changes. What
//!   those views leave of each column is kept beside the views ([`runs`]):
//!   what stands in it, at any step of the stretch, is read from that.
//! - **Two opposite sides**: the view of the face underneath, mirrored into
//!   the frame of the side up, is the underside: a height for each cell, `-t`
//!   where that side is uncut. What is left at a cell is its top less its
//!   underside.
//! - **A round bar on the 4th axis** ([`round`]) is the arch of the bar where
//!   another stock is flat: the view of a direction never cut, and the
//!   underside where the direction opposite never was. It has its underside
//!   from the first stock, before any turn.
//! - **A cell is open** where the top has come down to the underside, to
//!   within [`sim::THROUGH`]. An open cell is lowered to right through, `-t`
//!   as the material lies: at the turn, and after each cut over the cells the
//!   cut can have reached. So whatever reads the map as cut right through
//!   below `-t` (the pieces cut free, rapid moves, the holder, the stick-out,
//!   a pocket of what is left, a typed start, the snapshot handed out) takes a
//!   cell as open by every view. A cell is lowered only where no material is
//!   left, and every cell where none is left is lowered by the end of the step
//!   that opened it. Within the stretch of the step that opens it, the cell
//!   still shows the depth the step cut it to: what the step's own later moves
//!   meet there is more material than there is, never less. A cut that goes
//!   below the underside of an open place cuts air; one below `-t` is still
//!   said to cut below the bottom of the stock.
//!
//! - **A list that turns the bar to a slant** is none of the above but the
//!   last: its views are kept by angle, laid from the axis and read by the
//!   walk at every turn ([`by_angle`]). What was cut from it while the bar
//!   turned is one more, kept round the axis ([`crate::around`]).
//!
//! **How a cell of one view is found in another**: every view's grid lies on
//! the one sheet ([`crate::sheet`]): along an axis a lie reverses, its grid
//! starts where the first lie's grid ends, as seen from that side. So cell
//! `i` along such an axis is cell `nx - 1 - i` of the other view, exactly,
//! whatever the material's size, and a cut from the other side is seen in
//! the very cells it cut. Spun a quarter round on the bed, the columns of
//! the view up are the rows of the view before, cell for cell: its grid is
//! `ny` by `nx` ([`Flip`]).
//!
//! Beside the views stand the rules for what cuts alone do not say:
//!
//! - A glue-up and a sawing off work on the view up; the piece glued in stays
//!   with that view (`Body::face`).
//! - A turn with material standing above the face it puts down is a problem
//!   said on the turn ([`ProblemKind::NotFlat`]), naming the side the turn
//!   ends. The stock is taken as said, the view of that face as it is: its
//!   material stands below `-t`, as seen from the side up, and is left there.
//! - A cut from the side up that reaches a piece glued in from underneath is a
//!   problem said on that step ([`ProblemKind::GluedIn`]), where it lowers the
//!   stock, naming the side the piece was glued in on as the list numbered it
//!   then; what it leaves of the piece is not worked out.
//! - A turn onto an edge with a piece glued in before is a problem said on
//!   the turn ([`GLUED_ON_EDGE`]): from the edge the piece is the stock's own
//!   material.
//!
//! A side is named by its number in the list ([`crate::turn::side_numbers`]),
//! which the stock counts at each turn ([`Workpiece::side`]); the views are
//! kept by the face, so that after a second turn over side 3 finds side 1's
//! cuts.

use std::borrow::Cow;
use std::collections::HashMap;
use std::rc::Rc;

use serde::Serialize;

use crate::against::Window;
use crate::gcode::Segment;
use crate::geom::distance;
use crate::project::Project;
use crate::sheet::{cells_from, middle};
use crate::sim::{self, HeightMap, ProblemKind, SimProblem, THROUGH};
use crate::timeline::{Body, Timeline, Workpiece};
use crate::tools::Tool;
use crate::turn::{side_name, Face, Lie, Lying};

mod bar;
mod by_angle;
mod cubes;
mod own;
mod round;
pub(crate) mod runs;
pub(crate) mod walk;

pub use bar::Shape;
pub use by_angle::RoundUp;
pub use cubes::Side;
pub(crate) use round::Fresh;

/// Material standing less than this above the face a turn puts down, mm,
/// lets the stock lie flat: what the heights of a glue-up round off.
pub const STANDS: f32 = 0.01;

/// Material thinner than this, mm, is not there: as the timeline has it.
const SLIVER: f32 = 1e-4;

/// The stock seen from a direction it is not up in now: the top of the
/// material as it was last cut from there.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct View {
    /// The face up when it was cut, and how the material lay: the frame its
    /// map is in.
    face: Face,
    lie: Lie,
    map: HeightMap,
    owner: Vec<u8>,
    cut_by: Vec<u8>,
    /// The cells of the map a turn lowered by other views' cuts and no cut
    /// from this face has lowered since, each with its own height (`own`).
    own: Vec<(u32, f32)>,
}

/// What the stock holds beside the view up, after a turn; of a round bar
/// from the first stock, with no view in it yet.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Aside {
    /// How the material lies for the view up: the frame of what follows.
    lying: Lying,
    /// The number of the side up: one more than the turns so far, as
    /// [`crate::turn::side_numbers`] counts it, whichever face is up.
    side: usize,
    /// For each piece glued in before the side up began, the side it was
    /// glued in on, in the order they were glued in. One glued in since is
    /// of the side up.
    glued_on: Vec<usize>,
    /// How thick the material is as it lies; and to the bit, mm.
    thickness: f32,
    thick: f64,
    /// The material's size as it first lay.
    size: [f64; 3],
    /// The views that are not up, each once. A glue-up, a sawing off and an
    /// inlay's steps are refused once a view of an edge has cut
    /// ([`crate::turn::unbuilt`]), so the pieces glued in stay with the face
    /// first up and the one underneath.
    views: Vec<Rc<View>>,
    /// Per cell of the view up: the underside, `-t` where the face
    /// underneath is uncut.
    under: Vec<f32>,
    /// Per cell of the view up: where a piece glued in from underneath is
    /// reached, the floor it rests on as seen from the side up; NaN where
    /// there is none. Empty where nothing is glued in underneath.
    glued: Vec<f32>,
    /// Per cell, beside `glued`: the number of the piece reached, counted
    /// from 1 as the owners are, 0 where there is none.
    glued_by: Vec<u8>,
    /// The underside thinned for drawing: of each block its highest, so that
    /// a narrow cut from underneath stays visible.
    shown: Rc<Vec<f32>>,
    /// Each view that is neither up nor underneath, thinned for drawing as
    /// it stood at the turn ([`Side`]). None where there is none.
    sides: Option<Rc<Vec<Side>>>,
    /// What the views at right angles to the one up leave of its columns,
    /// once for every stock of the stretch. None where none has cut.
    runs: Option<Rc<runs::Runs>>,
    /// The cells of the view up this turn lowered (`own`).
    lowered: Rc<own::Lowered>,
    /// The bar, where the stock is a round one on the 4th axis.
    round: Option<round::Round>,
    /// Of a list with a slant alone: its other views, by angle. `views`,
    /// `sides`, `runs` and `round` hold nothing then.
    by_angle: Option<by_angle::ByAngle>,
}

impl Aside {
    /// The underside thinned for drawing.
    pub(crate) fn shown(&self) -> Rc<Vec<f32>> {
        self.shown.clone()
    }

    /// The views neither up nor underneath, thinned for drawing.
    pub(crate) fn sides(&self) -> Option<Rc<Vec<Side>>> {
        self.sides.clone()
    }
}

/// What a turn onto an edge says of a piece glued in before it.
pub const GLUED_ON_EDGE: &str =
    "a piece glued in before stands in the material stood on an edge: from this side it is taken as the stock's own material, and what it leaves of the piece is not worked out";

/// The size of a project's stock as it first lies: width, depth, thickness.
pub fn size_of(project: &Project) -> [f64; 3] {
    let (w, h) = project.design.as_ref().map_or((0.0, 0.0), |d| d.placed_size());
    [w, h, project.base.thickness]
}

/// The face opposite another.
pub(crate) fn opposite(face: Face) -> Face {
    match face {
        Face::Top => Face::Bottom,
        Face::Bottom => Face::Top,
        Face::Front => Face::Back,
        Face::Back => Face::Front,
        Face::Right => Face::Left,
        Face::Left => Face::Right,
    }
}

/// How each cell of a grid as the material lies at one lie is found in the
/// same grid as it lay at another: for each column and row, the column and
/// row read (the very cell: see the module's notes), and whether heights
/// are turned upside down. Between two lies a spin a quarter round apart,
/// a column is a row of the grid read, and the grid brought to is `ny` by
/// `nx`. A part is seen from each side by the same rule (`crate::between`),
/// so that part and stock agree cell for cell.
pub(crate) struct Flip {
    /// For each column of the grid brought to, the column read, or the row
    /// read where `swap`; for each of its rows, the row read, or the column.
    xs: Vec<usize>,
    ys: Vec<usize>,
    swap: bool,
    /// The cells to a row of the grid read.
    width: usize,
    over: bool,
}

impl Flip {
    /// From the lie `from` into the lie `to`, from the grid of `map`, the
    /// grid as the material lies at `from`. Only two lies with one face up,
    /// or opposite faces, come here, spun or not: a view at right angles is
    /// read cube by cube (`cubes`).
    fn between(from: Lie, to: Lie, map: &HeightMap) -> Flip {
        Flip::on(from, to, map.nx, map.ny)
    }

    /// As [`Flip::between`], from a grid of `nx` by `ny` cells as the
    /// material lies at `from`. Every lie's grid lies on the one sheet
    /// ([`crate::sheet`]), so a cell along an axis the two lies run opposite
    /// ways is the cell as far from the other end: the very cell, whatever
    /// the material's size.
    pub(crate) fn on(from: Lie, to: Lie, nx: usize, ny: usize) -> Flip {
        let (a, b) = (from.rotation(), to.rotation());
        // A direction as the material lies at `to`, as it lay at `from`.
        let rel = |i: usize, j: usize| -> i32 { (0..3).map(|k| i32::from(a[i][k]) * i32::from(b[j][k])).sum() };
        debug_assert!(rel(2, 0) == 0 && rel(2, 1) == 0 && rel(2, 2) != 0, "only a lie that keeps the material's upright is built");
        let along = |n: usize, turned: bool| -> Vec<usize> { (0..n).map(|i| if turned { n - 1 - i } else { i }).collect() };
        // The axes of the grid read that the columns and the rows run along.
        let swap = rel(0, 0) == 0;
        let (p, q) = if swap { (1, 0) } else { (0, 1) };
        let n = [nx, ny];
        Flip { xs: along(n[p], rel(p, 0) < 0), ys: along(n[q], rel(q, 1) < 0), swap, width: nx, over: rel(2, 2) < 0 }
    }

    /// The cells along X and Y of the grid brought to.
    pub(crate) fn size(&self) -> (usize, usize) {
        (self.xs.len(), self.ys.len())
    }

    /// The cell read for column `i`, row `j`.
    pub(crate) fn of(&self, i: usize, j: usize) -> usize {
        let (x, y) = self.read(i, j);
        y * self.width + x
    }

    /// The column and row read for column `i`, row `j`.
    pub(crate) fn read(&self, i: usize, j: usize) -> (usize, usize) {
        if self.swap {
            (self.ys[j], self.xs[i])
        } else {
            (self.xs[i], self.ys[j])
        }
    }

    /// The cells whose cells read lie in `window`: no cells where none do.
    pub(crate) fn window(&self, window: Window) -> Window {
        let span = |read: &[usize], from: usize, len: usize| {
            let inside = || (0..read.len()).filter(move |&i| read[i] >= from && read[i] < from + len);
            Some((inside().next()?, inside().last()? + 1))
        };
        let (columns, rows) = if self.swap { ((window.y0, window.h), (window.x0, window.w)) } else { ((window.x0, window.w), (window.y0, window.h)) };
        match (span(&self.xs, columns.0, columns.1), span(&self.ys, rows.0, rows.1)) {
            (Some((x0, x1)), Some((y0, y1))) => Window { x0, y0, w: x1 - x0, h: y1 - y0 },
            _ => Window { x0: 0, y0: 0, w: 0, h: 0 },
        }
    }

    /// A value per cell brought across; nothing of nothing.
    pub(crate) fn cells<T: Copy>(&self, from: &[T]) -> Vec<T> {
        if from.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(self.xs.len() * self.ys.len());
        for j in 0..self.ys.len() {
            out.extend((0..self.xs.len()).map(|i| from[self.of(i, j)]));
        }
        out
    }

    /// A piece glued in, brought across with its face's view.
    fn body(&self, body: &mut Body) {
        let Window { x0, y0, w, h } = self.window(Window { x0: body.x0, y0: body.y0, w: body.w, h: body.h });
        if w == 0 || h == 0 {
            (body.w, body.h) = (0, 0);
            body.under.clear();
            body.floor.clear();
            return;
        }
        let (mut under, mut floor) = (Vec::new(), Vec::new());
        for j in y0..y0 + h {
            for i in x0..x0 + w {
                let (x, y) = self.read(i, j);
                let k = (y - body.y0) * body.w + x - body.x0;
                under.push(body.under[k]);
                floor.push(body.floor[k]);
            }
        }
        *body = Body { x0, y0, w, h, under, floor, face: body.face };
    }
}

/// Where the surface of a view, at cell `at` of its grid `nx` cells to a
/// row, is in a piece glued in on `face`: the floor the piece rests on there,
/// in that view's frame, and the piece's number from 1. None elsewhere.
fn floor_under(bodies: &[Body], owner: &[u8], at: usize, face: Face, nx: usize) -> Option<(f32, u8)> {
    let body = bodies.get(usize::from(owner[at].checked_sub(1)?))?;
    let (x, y) = (at % nx, at / nx);
    let inside = x >= body.x0 && y >= body.y0 && x < body.x0 + body.w && y < body.y0 + body.h;
    (body.face == face && inside).then(|| (body.floor[(y - body.y0) * body.w + x - body.x0], owner[at]))
}

impl Workpiece {
    /// How the material lies for the view up, one of the 24 lies or a slant.
    pub(crate) fn lying(&self) -> Lying {
        self.aside.as_ref().map_or(Lying::FIRST, |aside| aside.lying)
    }

    /// How the material lies for the view up, in a list of quarter turns: at
    /// a slant, which is none of the 24, the first lie. What can be asked of a
    /// list with a slant asks [`Workpiece::lying`].
    pub(crate) fn lie(&self) -> Lie {
        self.lying().lie().unwrap_or(Lie::FIRST)
    }

    /// The number of the side up: 1 before the first turn.
    pub(crate) fn side(&self) -> usize {
        self.aside.as_ref().map_or(1, |aside| aside.side)
    }

    /// The face up.
    pub(crate) fn up(&self) -> Face {
        self.lie().up()
    }

    /// Turns the material so that it lies as `to`, of a material `size`
    /// large as it first lay, keeping the underside thinned by `stride` for
    /// drawing. The view up goes aside; the view of the face that comes up is
    /// brought into the frame as it now lies, open where the face underneath
    /// has cut through to it; where a view at right angles has cut, lowered,
    /// and the underside raised, by the cubes (`cubes`), and each view
    /// neither up nor underneath thinned for drawing. What is said: material
    /// standing above the face that goes down, and on a turn onto an edge a
    /// piece glued in before.
    pub(crate) fn turn(&mut self, to: Lie, size: [f64; 3], stride: usize) -> Vec<SimProblem> {
        let from = self.lie();
        // The side the turn ends; the pieces glued in on it are of it.
        let ending = self.side();
        let round = self.aside.as_ref().and_then(|aside| aside.round);
        let mut glued_on = self.aside.as_ref().map(|aside| aside.glued_on.clone()).unwrap_or_default();
        glued_on.resize(self.bodies.len(), ending);
        let thick = to.size(size)[2];
        let t = thick as f32;
        // The grid as the material now lies, on the one sheet: spun a
        // quarter round, as many cells along X as there were along Y.
        let cell = self.map.cell;
        let block = crate::sheet::Block::seen(size, cell, from, [self.map.nx, self.map.ny]);
        let crate::sheet::Lying { n: [nx, ny], start, .. } = block.lying(to);
        let parts = !self.cut_by.is_empty();
        let own = self.aside.as_ref().map(|aside| aside.lowered.still(&self.map.z)).unwrap_or_default();
        let mut views: Vec<Rc<View>> = self.aside.take().map(|aside| aside.views.clone()).unwrap_or_default();
        views.retain(|view| view.face != from.up());
        views.push(Rc::new(View {
            face: from.up(),
            lie: from,
            map: std::mem::replace(&mut self.map, HeightMap::on(cell, 0, 0)),
            owner: std::mem::take(&mut self.owner),
            cut_by: std::mem::take(&mut self.cut_by),
            own,
        }));

        // The face that comes up: as it was last cut, in the frame as the
        // material now lies; else a fresh face.
        let up = to.up();
        let n = nx * ny;
        // Its own heights, where a turn before lowered it.
        let mut own: Option<Vec<f32>> = None;
        match views.iter().position(|view| view.face == up) {
            Some(k) => {
                let view = Rc::try_unwrap(views.remove(k)).unwrap_or_else(|kept| (*kept).clone());
                if !view.own.is_empty() {
                    let heights = own::heights(&view.map.z, &view.own);
                    own = Some(Flip::between(view.lie, to, &view.map).cells(&heights));
                }
                if view.lie == to {
                    (self.map, self.owner, self.cut_by) = (view.map, view.owner, view.cut_by);
                } else {
                    let flip = Flip::between(view.lie, to, &view.map);
                    for body in self.bodies.iter_mut().filter(|body| body.face == up) {
                        flip.body(body);
                    }
                    self.owner = flip.cells(&view.owner);
                    self.cut_by = flip.cells(&view.cut_by);
                    self.map = HeightMap { z: flip.cells(&view.map.z), nx, ny, start, ..view.map };
                }
            }
            None => {
                self.map = HeightMap { start, ..HeightMap::on(cell, nx, ny) };
                if let Some(round) = round {
                    self.map.z = round::laid(&round.arch(&block, to), nx);
                }
                self.owner = vec![0; n];
            }
        }
        if self.cut_by.is_empty() == parts {
            self.cut_by = if parts { vec![0; n] } else { Vec::new() };
        }

        // The underside: the face underneath, mirrored into this frame, `-t`
        // where it was never cut (of a round bar, its arch from below). One
        // pass over the cells gives it, how high material stands on that
        // face, and where a piece glued in from it is reached; then, where a
        // view at right angles has cut, the face up is lowered and the
        // underside raised by the cubes (`cubes`); a second pass gives the
        // cells open, and the underside thinned for drawing.
        let down = opposite(up);
        let below = views.iter().find(|view| view.face == down).map(|view| (view, Flip::between(view.lie, to, &view.map)));
        debug_assert!(below.as_ref().is_none_or(|(_, flip)| flip.over));
        let glued_down = below.is_some() && self.bodies.iter().any(|body| body.face == down);
        let (dx, dy) = (nx.div_ceil(stride), ny.div_ceil(stride));
        let mut under = match round.filter(|_| below.is_none()) {
            Some(round) => round::laid(&round.under(&block, to), nx),
            None => vec![-t; n],
        };
        let mut shown = vec![f32::NEG_INFINITY; dx * dy];
        let mut glued = if glued_down { vec![f32::NAN; n] } else { Vec::new() };
        let mut glued_by = if glued_down { vec![0; n] } else { Vec::new() };
        let (mut stands, mut in_glued) = (0.0f32, false);
        if let Some((view, flip)) = &below {
            for j in 0..ny {
                for i in 0..nx {
                    let at = j * nx + i;
                    let from = flip.of(i, j);
                    let height = view.map.z[from];
                    stands = stands.max(height);
                    under[at] = -t - height;
                    if glued_down {
                        if let Some((floor, body)) = floor_under(&self.bodies, &view.owner, from, down, view.map.nx) {
                            (glued[at], glued_by[at]) = (-t - floor, body);
                        }
                    }
                }
            }
        }
        let axis = cubes::axis_of(up);
        let mut runs = None;
        let sides = if views.iter().any(|view| cubes::axis_of(view.face) != axis) {
            own.get_or_insert_with(|| self.map.z.clone());
            let cubes = {
                let all = views.iter().map(|view| (view.lie, Cow::Borrowed(view.map.z.as_slice()))).chain([(to, Cow::Borrowed(self.map.z.as_slice()))]);
                let all = round::for_cubes(round, &block, all.collect(), round::Uncut::Beside);
                cubes::Cubes::of(block, size, all.iter().map(|(lie, z)| (*lie, z.as_ref())))
            };
            cubes.lower(to, &mut self.map.z, Some(&mut under));
            // What they leave of each column, by their own cuts alone.
            let across = || views.iter().filter(|view| cubes::axis_of(view.face) != axis);
            runs = if round.is_none() && across().all(|view| view.own.is_empty()) {
                runs::Runs::of(&cubes, to)
            } else {
                let own: Vec<(Lie, Cow<[f32]>)> = across().map(|view| (view.lie, own::heights(&view.map.z, &view.own))).collect();
                let own = round::for_cubes(round, &block, own, round::Uncut::Nothing);
                runs::Runs::of(&cubes::Cubes::of(block, size, own.iter().map(|(lie, z)| (*lie, z.as_ref()))), to)
            };
            let aside = views.iter().filter(|view| view.face != down);
            aside.map(|view| cubes.side(view.face, Some((view.lie, &view.map.z)), stride)).collect()
        } else {
            Vec::new()
        };
        for j in 0..ny {
            for i in 0..nx {
                let at = j * nx + i;
                let block = &mut shown[(j / stride) * dx + i / stride];
                *block = block.max(under[at]);
                let z = &mut self.map.z[at];
                if *z > -t && *z <= under[at] + THROUGH as f32 {
                    *z = -t;
                    in_glued |= self.owner[at] != 0;
                    // Cut through from the other side: by the kind of step that cut it there.
                    if let (Some(mark), Some((view, flip))) = (self.cut_by.get_mut(at), &below) {
                        *mark = (*mark).max(view.cut_by.get(flip.of(i, j)).copied().unwrap_or(0));
                    }
                }
            }
        }
        let mut said = Vec::new();
        if stands >= STANDS {
            said.push(SimProblem::new(
                ProblemKind::NotFlat,
                0,
                format!(
                    "material stands {} mm above {}, the face the turn puts down: the stock would not lie flat. Saw or face it off before the turn.",
                    num(f64::from(stands)),
                    side_name(ending)
                ),
            ));
        }
        if axis != 2 && !self.bodies.is_empty() {
            said.push(SimProblem::new(ProblemKind::GluedIn, 0, GLUED_ON_EDGE.to_string()));
        }
        let shown = Rc::new(shown);
        let side = ending + 1;
        let sides = (!sides.is_empty()).then(|| Rc::new(sides));
        let lowered = Rc::new(own.map(|own| own::Lowered::of(&own, &self.map.z)).unwrap_or_default());
        let runs = runs.map(Rc::new);
        self.aside = Some(Rc::new(Aside { lying: to.into(), side, glued_on, thickness: t, thick, size, views, under, glued, glued_by, shown, sides, runs, lowered, round, by_angle: None }));
        if in_glued {
            self.settle();
        }
        said
    }

    /// Lowers to right through every cell of `window` where the top has come
    /// down to the underside; where one was in a piece glued in, finds whose
    /// material the surface is in again. Nothing before a turn.
    fn open(&mut self, window: Window) {
        let Some(aside) = &self.aside else {
            return;
        };
        let (nx, bottom) = (self.map.nx, -aside.thickness);
        let mut in_glued = false;
        for j in window.y0..window.y0 + window.h {
            for i in window.x0..window.x0 + window.w {
                let at = j * nx + i;
                let z = &mut self.map.z[at];
                if *z > bottom && *z <= aside.under[at] + THROUGH as f32 {
                    *z = bottom;
                    in_glued |= self.owner[at] != 0;
                }
            }
        }
        if in_glued {
            self.settle();
        }
    }

    /// After a cut that can have reached the cells `touched`: whose material
    /// the surface is in, and after a turn, the cells met from both sides
    /// open.
    pub(crate) fn after_cut(&mut self, touched: Option<Window>) {
        self.settle();
        if let Some(window) = touched {
            self.open(window);
        }
    }

    /// How deep below the face up, of a stock `bottom` thick, a cut that can
    /// have reached the cells `touched` must go to open any cell: the
    /// shallowest of the underside there after a turn, else `bottom`.
    pub(crate) fn opens_below(&self, bottom: f64, touched: Option<Window>) -> f64 {
        let (Some(aside), Some(window)) = (&self.aside, touched) else {
            return bottom;
        };
        let nx = self.map.nx;
        let mut highest = f32::NEG_INFINITY;
        for j in window.y0..window.y0 + window.h {
            for i in window.x0..window.x0 + window.w {
                highest = highest.max(aside.under[j * nx + i]);
            }
        }
        bottom.min(-f64::from(highest))
    }

    /// Before a cut over the cells `touched`: the heights of the view up
    /// there, for [`Workpiece::glued_reached`] to tell the cells the cut
    /// lowers. None where nothing is glued in underneath.
    pub(crate) fn before_cut(&self, touched: Option<Window>) -> Option<BeforeCut> {
        self.aside.as_ref().filter(|aside| !aside.glued.is_empty())?;
        let window = touched?;
        let nx = self.map.nx;
        let z = (window.y0..window.y0 + window.h)
            .flat_map(|j| (window.x0..window.x0 + window.w).map(move |i| j * nx + i))
            .map(|at| self.map.z[at])
            .collect();
        Some(BeforeCut { window, z })
    }

    /// After a cut by `segments` with `tools`, of which `before` holds the
    /// stock before it: where it reached a piece glued in from underneath,
    /// at a cell it lowered, the problem, on the line of the first cutting
    /// move that went there that deep. The deepest place is said, and the
    /// side the piece there was glued in on. A cell an
    /// earlier step took down to the piece, and this one does not lower, is
    /// not this step's to say.
    pub(crate) fn glued_reached(&self, segments: &[Segment], tools: &HashMap<u32, Tool>, before: Option<BeforeCut>) -> Option<SimProblem> {
        let aside = self.aside.as_ref().filter(|aside| !aside.glued.is_empty())?;
        let BeforeCut { window, z: was } = before?;
        let nx = self.map.nx;
        let mut most: Option<(f32, usize)> = None;
        for (k, at) in (window.y0..window.y0 + window.h)
            .flat_map(|j| (window.x0..window.x0 + window.w).map(move |i| j * nx + i))
            .enumerate()
        {
            if self.map.z[at] >= was[k] - SLIVER {
                continue;
            }
            let past = aside.glued[at] - self.map.z[at];
            if past >= -SLIVER && most.is_none_or(|(m, _)| past > m) {
                most = Some((past, at));
            }
        }
        let (past, at) = most?;
        // The side the piece was glued in on, as the list numbered it then.
        let body = usize::from(aside.glued_by[at].saturating_sub(1));
        let glued_on = aside.glued_on.get(body).copied().unwrap_or(aside.side);
        let [x, y] = self.map.centre(at % nx, at / nx);
        let level = f64::from(aside.glued[at] + SLIVER);
        let reach = |s: &Segment| tools.get(&s.tool).map_or(0.0, |tool| sim::ToolProfile::of(tool).radius) + self.map.cell;
        let cutting = || segments.iter().filter(|s| !s.rapid);
        let line = cutting()
            .find(|s| s.from[2].min(s.to[2]) <= level && off_the_move(s, [x, y]) <= reach(s))
            .or_else(|| cutting().next())
            .map_or(0, |s| s.line);
        Some(SimProblem::new(
            ProblemKind::GluedIn,
            line,
            format!(
                "reaches a piece glued in from {}, {} mm past the floor it rests on, at X {} Y {} mm: what is left of it there is not worked out",
                side_name(glued_on),
                num(f64::from(past.max(0.0))),
                num(x),
                num(y)
            ),
        ))
    }

    /// What is left between the sides over the rectangle `[x0, y0, x1, y1]`
    /// of the stock as it lies, a stock `thickness` thick: see [`Left`].
    pub fn left(&self, thickness: f64, rect: [f64; 4]) -> Left {
        let under = self.aside.as_ref().map(|aside| aside.under.as_slice());
        left_over(&self.map.z, under, self.map.nx, self.map.cell, self.map.start, thickness, rect)
    }

    /// How thick the material is at a place of the stock as it lies, a stock
    /// `thickness` thick: its top less its underside, 0 where it is open.
    /// None off the stock.
    pub fn thickness_at(&self, thickness: f64, x: f64, y: f64) -> Option<f64> {
        let under = self.aside.as_ref().map(|aside| aside.under.as_slice());
        thickness_over(&self.map.z, under, self.map.nx, self.map.cell, self.map.start, thickness, x, y)
    }

    /// After a turn, the underside per cell of the view up, as the side up
    /// sees it, and how thick the material is as it lies. None before, but
    /// of a round bar, which has it from the first stock.
    pub(crate) fn underside(&self) -> Option<(&[f32], f32)> {
        self.aside.as_ref().map(|aside| (aside.under.as_slice(), aside.thickness))
    }

    /// What the views at right angles to the one up leave of its columns,
    /// made at the turn. None before a turn, and where none has cut.
    pub(crate) fn runs(&self) -> Option<&runs::Runs> {
        self.aside.as_ref()?.runs.as_deref()
    }

    /// The stock seen from any of the six faces, and the frame it is given
    /// in: for the face up, its own map; for a face cut before, its map as
    /// last cut, in the lie it was cut in, lowered by what every other view
    /// took (`cubes`: up to a cell more material than stands, never less),
    /// a column open by every view right through, `-t` as it lies; for a
    /// face never cut, the top of the material seen from there, found the
    /// same way, in the lie of its page (`cubes::page_lie`: the face first
    /// up as it first lay, the face underneath turned over about Y, an edge
    /// by the one quarter turn about X or Y that brings it up). With it the
    /// byte of who cut into a part there, empty for a face never cut. Before
    /// the first turn, the face first up alone; of a round bar any.
    ///
    /// In a list with a slant the four faces about X, each by its angle
    /// ([`Workpiece::seen_at`]); None for the bar's two ends.
    pub(crate) fn seen_from(&self, face: Face) -> Option<(Lie, HeightMap, Vec<u8>)> {
        if self.laid_from_the_axis() {
            return self.face_by_angle(face, false);
        }
        if face == self.up() {
            return Some((self.lie(), self.map.clone(), self.cut_by.clone()));
        }
        let aside = self.aside.as_ref()?;
        let view = aside.views.iter().find(|view| view.face == face);
        let across = aside.views.iter().any(|view| cubes::axis_of(view.face) != cubes::axis_of(self.up()));
        let Some(view) = view.filter(|view| !across && view.face == opposite(self.up())) else {
            // Read cube by cube, every view counted.
            let block = crate::sheet::Block::of(aside.size, self.map.cell);
            let all = aside.views.iter().map(|view| (view.lie, Cow::Borrowed(view.map.z.as_slice()))).chain([(self.lie(), Cow::Borrowed(self.map.z.as_slice()))]);
            let all = round::for_cubes(aside.round, &block, all.collect(), round::Uncut::Beside);
            let cubes = cubes::Cubes::of(block, aside.size, all.iter().map(|(lie, z)| (*lie, z.as_ref())));
            // Never cut, a round bar is seen as its arch, but from its ends.
            let arch = aside.round.filter(|_| view.is_none() && cubes::axis_of(face) != 0).map(|round| {
                let lie = cubes::page_lie(face);
                (lie, round::laid(&round.arch(&block, lie), block.lying(lie).n[0]))
            });
            let own = view.map(|view| (view.lie, view.map.z.as_slice())).or(arch.as_ref().map(|(lie, z)| (*lie, z.as_slice())));
            let (lie, z) = cubes.seen(face, own);
            let lying = block.lying(lie);
            let map = HeightMap { z, cell: self.map.cell, nx: lying.n[0], ny: lying.n[1], start: lying.start };
            return Some((lie, map, view.map_or_else(Vec::new, |view| view.cut_by.clone())));
        };
        let (map, nx) = (&self.map, view.map.nx);
        // Each cell of the view, in the frame of the side up.
        let flip = Flip::between(self.lie(), view.lie, map);
        let mut seen = view.map.clone();
        for j in 0..view.map.ny {
            for i in 0..view.map.nx {
                let up = flip.of(i, j);
                if map.z[up] - aside.under[up] <= THROUGH as f32 {
                    seen.z[j * nx + i] = -aside.thickness;
                }
            }
        }
        Some((view.lie, seen, view.cut_by.clone()))
    }

    /// The stock seen from `face` as it stood when that face was last up,
    /// and the lie it was up in, the frame it is given in: the face up, its
    /// own map; a face up before, its view as it went aside at the turn that
    /// put it down, lowered then by what every other view had taken
    /// (`cubes`), and by nothing cut since. None for a face never up. What
    /// an edge's cuts took is read from this (`crate::between::end`), so
    /// that a later cut from another face is said on its own side only.
    ///
    /// In a list with a slant a face no step cut on is not kept, and the two
    /// ends are never up: None ([`Workpiece::as_last_up_at`]). Of an edge that
    /// was up all the same, [`Workpiece::as_passed`].
    pub(crate) fn as_last_up(&self, face: Face) -> Option<(Lie, HeightMap)> {
        if self.laid_from_the_axis() {
            return self.face_by_angle(face, true).map(|(lie, map, _)| (lie, map));
        }
        if face == self.up() {
            return Some((self.lie(), self.map.clone()));
        }
        let view = self.aside.as_ref()?.views.iter().find(|view| view.face == face)?;
        Some((view.lie, view.map.clone()))
    }

    /// After a turn, the byte of who cut into a part from the face
    /// underneath, per cell of the view up. Empty before, and while no part
    /// is checked.
    pub(crate) fn cut_by_underneath(&self) -> Vec<u8> {
        if self.laid_from_the_axis() {
            return self.cut_by_opposite();
        }
        let Some(aside) = &self.aside else {
            return Vec::new();
        };
        let down = opposite(self.up());
        let Some(view) = aside.views.iter().find(|view| view.face == down) else {
            return Vec::new();
        };
        Flip::between(view.lie, self.lie(), &view.map).cells(&view.cut_by)
    }

    /// How thick the material is as it lies, of a stock `first` thick as it
    /// first lay: `first` before the first turn. A spin or a turn over keeps
    /// it, to the bit.
    pub(crate) fn thickness(&self, first: f64) -> f64 {
        self.aside.as_ref().map_or(first, |aside| aside.thick)
    }
}

/// The heights of the view up over the cells a cut can reach, before it:
/// see [`Workpiece::before_cut`].
pub(crate) struct BeforeCut {
    window: Window,
    /// Row by row over the window.
    z: Vec<f32>,
}

/// How far a point lies from a move, seen from above.
fn off_the_move(s: &Segment, [x, y]: [f64; 2]) -> f64 {
    let (dx, dy) = (s.to[0] - s.from[0], s.to[1] - s.from[1]);
    let length = dx * dx + dy * dy;
    let t = if length > 0.0 { (((x - s.from[0]) * dx + (y - s.from[1]) * dy) / length).clamp(0.0, 1.0) } else { 0.0 };
    distance([s.from[0] + t * dx, s.from[1] + t * dy], [x, y])
}

/// What is left between the sides over a rectangle of the stock.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Left {
    /// The thinnest material left over the cells that hold any, mm, to the
    /// ten-thousandth, and the middle of that cell. None where every cell is
    /// open, or there is none.
    pub thinnest: Option<f64>,
    pub at: Option<[f64; 2]>,
    /// How many cells the rectangle reaches, and how many of those are open.
    pub cells: usize,
    pub open: usize,
}

/// What is left over `rect`, `[x0, y0, x1, y1]` mm, of a stock whose top is
/// `heights`, `nx` cells to a row of `cell` mm from `start`, and whose
/// underside is `under`, or `-thickness` everywhere before a turn. A cell counts where the
/// rectangle reaches it. Of a stock thinned for drawing, each block's top is
/// its lowest and its underside its highest, so what is said there is the
/// least it can be.
#[allow(clippy::too_many_arguments)]
pub fn left_over(heights: &[f32], under: Option<&[f32]>, nx: usize, cell: f64, start: [f64; 2], thickness: f64, [x0, y0, x1, y1]: [f64; 4]) -> Left {
    let ny = heights.len() / nx.max(1);
    let first = |v: f64, s: f64| (cells_from(s, cell, v)).floor().max(0.0) as usize;
    let end = |v: f64, s: f64, n: usize| ((cells_from(s, cell, v)).ceil().max(0.0) as usize).min(n);
    let mut left = Left::default();
    let mut thinnest = f32::INFINITY;
    for j in first(y0, start[1])..end(y1, start[1], ny) {
        for i in first(x0, start[0])..end(x1, start[0], nx) {
            let at = j * nx + i;
            let here = heights[at] - under.map_or(-thickness as f32, |under| under[at]);
            left.cells += 1;
            if here <= THROUGH as f32 {
                left.open += 1;
            } else if here < thinnest {
                thinnest = here;
                left.at = Some([middle(start[0], cell, i), middle(start[1], cell, j)]);
            }
        }
    }
    left.thinnest = thinnest.is_finite().then(|| (f64::from(thinnest) * 1e4).round() / 1e4);
    left
}

/// How thick the material is at `x`, `y` of a stock as [`left_over`] takes
/// it: 0 where it is open, None off the stock.
#[allow(clippy::too_many_arguments)]
pub fn thickness_over(heights: &[f32], under: Option<&[f32]>, nx: usize, cell: f64, start: [f64; 2], thickness: f64, x: f64, y: f64) -> Option<f64> {
    let ny = heights.len() / nx.max(1);
    let (x, y) = (x - start[0], y - start[1]);
    if x < 0.0 || y < 0.0 {
        return None;
    }
    let (i, j) = ((x / cell) as usize, (y / cell) as usize);
    if i >= nx || j >= ny {
        return None;
    }
    let at = j * nx + i;
    let here = heights[at] - under.map_or(-thickness as f32, |under| under[at]);
    Some(if here <= THROUGH as f32 { 0.0 } else { f64::from(here) })
}

impl Timeline {
    /// What is left between the sides over a rectangle of the stock as it
    /// lies at point `at` of the list (0 the fresh stock, `n` after step
    /// `n`), at the grid handed out for drawing: the least it can be there.
    /// None for a point the list does not have. On the snapshot's own grid
    /// and thickness, which change with the lie.
    pub fn left(&self, at: usize, rect: [f64; 4]) -> Option<Left> {
        let shot = self.snapshots.get(at)?;
        Some(left_over(&shot.heights, shot.underside.as_deref().map(Vec::as_slice), shot.nx, self.cell, shot.start, shot.thickness, rect))
    }

    /// How thick the material is at a place, as [`Timeline::left`] takes it.
    pub fn thickness_at(&self, at: usize, x: f64, y: f64) -> Option<f64> {
        let shot = self.snapshots.get(at)?;
        thickness_over(&shot.heights, shot.underside.as_deref().map(Vec::as_slice), shot.nx, self.cell, shot.start, shot.thickness, x, y)
    }
}

/// A number as it is said: to a hundredth, without zeros that say nothing.
fn num(v: f64) -> String {
    let s = format!("{:.2}", v + 0.0);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

#[cfg(test)]
pub(crate) mod tests;
