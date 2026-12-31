//! The stock step by step: what the list of inlays and operations leaves of
//! it, in the order of the list.
//!
//! A file on its own is simulated on a fresh block. Here one block goes
//! through every step: a step with a file cuts it as the step before left
//! it, and a glue-up puts the material of a plug or of inserts on it. That material
//! is then there for the steps that follow, to be faced off, cut into, or
//! run into.

use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use serde::Serialize;

use crate::against::{self, Compared, Found, Grid, Judged, Maps, ModelMap, Overlap, Places, Unchecked, Window};
use crate::asked::Asked;
use crate::analysis::PlugFrame;
use crate::build::{self, Built, Part, Preview};
use crate::parts::Parts;
use crate::gcode::{Segment, Segments};
use crate::geom::boolean::union;
use crate::geom::row::Row;
use crate::geom::{Point, Region};
use crate::ops::rest::Cells;
use crate::progress::{self, Stage};
use crate::project::{Check, InsertStyle, ModelCheckKind, Project, Step, Task};
use crate::sim::{self, HeightMap, SimProblem};
use crate::tools::Tool;

pub(crate) mod cut_through;
pub(crate) mod facing_into;
mod finished;
mod from_angle;
mod from_the_list;
mod in_a_run;
mod loose_on_a_bar;
mod lying;
mod made_once;
mod not_in_the_file;
mod not_run;
mod turning;

use facing_into::By;
pub use from_angle::{seen_at_angle, SeenAtAngle};
pub use from_the_list::{by_the_list, from_the_list, FromTheList};
pub use made_once::own_preview;

/// Most cells per side of the stock as it is handed out for drawing. The
/// steps are simulated on the finer grid a single file is simulated on.
pub const DISPLAY_CELLS: usize = 600;

/// A glued-in part rests this much higher than designed, mm, before the
/// step says so. Less is what a V-bit's tip flat leaves in sharp corners,
/// which gives when the plug is pressed in.
pub const PROUD: f64 = 0.25;

/// Material thinner than this, mm, is not there.
const SLIVER: f32 = 1e-4;

/// The material one glue-up put on the stock: a plug, or the inserts of one
/// inlay. Kept over the cells of a window of the stock's grid.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Body {
    /// The window's first cell and its size, in cells.
    pub(crate) x0: usize,
    pub(crate) y0: usize,
    pub(crate) w: usize,
    pub(crate) h: usize,
    /// The material's underside per cell of the window, in the stock's Z. NaN
    /// where it has no material.
    pub(crate) under: Vec<f32>,
    /// The stock's surface under it when it was glued in.
    pub(crate) floor: Vec<f32>,
    /// The face up when it was glued in: the view it is kept with, in whose
    /// frame its window and heights are (see [`crate::views`]).
    pub(crate) face: crate::turn::Face,
}

/// The stock as the steps so far have left it.
#[derive(Debug, Clone, PartialEq)]
pub struct Workpiece {
    /// Its top surface.
    pub map: HeightMap,
    /// Whose material the surface is in at each cell: 0 for the stock's own, or
    /// the number of a glue-up, counted from 1 in the order they were done.
    pub owner: Vec<u8>,
    /// Which kind of step has cut into a part at each cell:
    /// `against::CUT_BY_DRAWN`, `CUT_BY_TIED` (a facing too), or 0 for none. Empty while no
    /// part is checked.
    pub cut_by: Vec<u8>,
    /// Every glue-up's material, numbered in the order they were done, each
    /// kept with the view it was glued in on.
    pub(crate) bodies: Vec<Body>,
    /// After a turn: the views that are not up, and the underside as the side
    /// up sees it. None before the first turn, but of a round bar, which has
    /// its underside from the first stock.
    pub(crate) aside: Option<Rc<crate::views::Aside>>,
}

impl Workpiece {
    /// Puts material on the stock: `under` and `top` per cell of the window
    /// from cell (`x0`, `y0`), `w` cells wide; NaN in `under` where there is
    /// none.
    fn glue(&mut self, x0: usize, y0: usize, w: usize, under: Vec<f32>, top: &[f32]) {
        let h = under.len() / w.max(1);
        let number = self.bodies.len() as u8 + 1;
        let mut floor = vec![f32::NAN; under.len()];
        for j in 0..h {
            for i in 0..w {
                let (k, cell) = (j * w + i, (y0 + j) * self.map.nx + x0 + i);
                if !under[k].is_nan() {
                    floor[k] = self.map.z[cell];
                    self.map.z[cell] = top[k];
                    self.owner[cell] = number;
                }
            }
        }
        self.bodies.push(Body {
            x0,
            y0,
            w,
            h,
            under,
            floor,
            face: self.up(),
        });
    }

    /// After a cut: finds whose material the surface is now in. Where a cut went
    /// right through glued-in material, the surface is what lies under it.
    pub(crate) fn settle(&mut self) {
        self.owner.fill(0);
        let up = self.up();
        // From the last glue-up down: what was glued in later lies on top.
        for (b, body) in self.bodies.iter().enumerate().rev().filter(|(_, body)| body.face == up) {
            for j in 0..body.h {
                for i in 0..body.w {
                    let (k, cell) = (j * body.w + i, (body.y0 + j) * self.map.nx + body.x0 + i);
                    if body.under[k].is_nan() || self.owner[cell] != 0 {
                        continue;
                    }
                    if self.map.z[cell] > body.under[k] + SLIVER {
                        self.owner[cell] = b as u8 + 1;
                    } else {
                        self.map.z[cell] = self.map.z[cell].min(body.floor[k]);
                    }
                }
            }
        }
    }

    /// Saws the material of one glue-up off level, `leave` above the stock's
    /// surface: what it has above that is gone, and where all of it was
    /// above, as a backer is, the surface is what lay under it. Returns how
    /// far above the saw's level its top stood.
    fn saw(&mut self, body: usize, leave: f32) -> f32 {
        let Some(glued) = self.bodies.get(body).filter(|glued| glued.face == self.up()) else {
            return 0.0;
        };
        let mut over = 0.0f32;
        for j in 0..glued.h {
            for i in 0..glued.w {
                let (k, cell) = (j * glued.w + i, (glued.y0 + j) * self.map.nx + glued.x0 + i);
                if glued.under[k].is_nan() || self.owner[cell] != body as u8 + 1 {
                    continue;
                }
                over = over.max(self.map.z[cell] - leave);
                self.map.z[cell] = self.map.z[cell].min(leave);
            }
        }
        self.settle();
        over
    }

    /// The highest the surface stands within a rectangle of the stock.
    fn top_in(&self, rect: [f64; 4]) -> Option<f64> {
        let (x0, y0, w, h) = self.window(rect)?;
        let mut top = f32::NEG_INFINITY;
        for j in 0..h {
            for i in 0..w {
                top = top.max(self.map.at(x0 + i, y0 + j));
            }
        }
        Some(top as f64)
    }

    /// The cells of the grid that lie within the rectangle, as a window:
    /// first cell and size.
    fn window(&self, [x0, y0, x1, y1]: [f64; 4]) -> Option<(usize, usize, usize, usize)> {
        let map = &self.map;
        let (first, end) = (|v: f64| v.floor().max(0.0) as usize, |v: f64, n: usize| (v.ceil().max(0.0) as usize).min(n));
        let (ix0, iy0) = (first(map.column_of(x0)), first(map.row_of(y0)));
        let (ix1, iy1) = (end(map.column_of(x1), map.nx), end(map.row_of(y1), map.ny));
        (ix1 > ix0 && iy1 > iy0).then(|| (ix0, iy0, ix1 - ix0, iy1 - iy0))
    }

    /// The stock thinned for drawing: of each block of cells the deepest,
    /// so that narrow cuts stay visible, with whose material that cell is in.
    /// Of a stock `thickness` thick as it first lay.
    fn snapshot(&self, stride: usize, thickness: f64) -> Snapshot {
        let (nx, ny) = (self.map.nx, self.map.ny);
        let (dx, dy) = (nx.div_ceil(stride), ny.div_ceil(stride));
        let mut heights = Vec::with_capacity(dx * dy);
        let mut owners = Vec::with_capacity(dx * dy);
        let mut unders = Vec::with_capacity(dx * dy);
        let mut floors = Vec::with_capacity(dx * dy);
        for j in 0..dy {
            for i in 0..dx {
                let mut lowest = (f32::INFINITY, 0u8);
                let mut at = 0;
                for jj in j * stride..((j + 1) * stride).min(ny) {
                    for ii in i * stride..((i + 1) * stride).min(nx) {
                        let cell = jj * nx + ii;
                        if self.map.z[cell] < lowest.0 {
                            lowest = (self.map.z[cell], self.owner[cell]);
                            at = cell;
                        }
                    }
                }
                heights.push(lowest.0);
                owners.push(lowest.1);
                // Under glued-in material: where its underside is, and the surface it was put on.
                let below = (lowest.1 > 0)
                    .then(|| &self.bodies[lowest.1 as usize - 1])
                    .and_then(|glued| {
                        let (x, y) = (at % nx, at / nx);
                        (x >= glued.x0
                            && y >= glued.y0
                            && x < glued.x0 + glued.w
                            && y < glued.y0 + glued.h)
                            .then(|| (y - glued.y0) * glued.w + x - glued.x0)
                            .map(|k| (glued.under[k], glued.floor[k]))
                    })
                    .unwrap_or((f32::NAN, f32::NAN));
                unders.push(below.0);
                floors.push(below.1);
            }
        }
        Snapshot {
            heights,
            owners,
            unders,
            floors,
            underside: self.aside.as_ref().map(|aside| aside.shown()),
            sides: self.aside.as_ref().and_then(|aside| aside.sides()),
            start: self.map.start,
            nx: dx,
            ny: dy,
            thickness: self.thickness(thickness),
            ..Snapshot::default()
        }
    }
}

/// How a glued-in part sits. Heights in mm, in the stock's Z.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Seat {
    /// Where the part's face rests: the face of a plug's blank, turned
    /// down, or the underside of the highest insert.
    pub height: f64,
    /// How much higher that is than designed.
    pub proud: f64,
    /// How far the part stands above the stock's surface.
    pub above: f64,
}

/// One entry of the list, as it went.
#[derive(Debug, Clone, PartialEq)]
pub struct StepRun {
    pub step_id: String,
    /// Done by hand: there is no file.
    pub by_hand: bool,
    /// A turn on the 4th axis, made inside a file: it has none of its own.
    pub turns_on_axis: bool,
    /// The file the step is cut by: an index into [`Timeline::files`].
    pub file: Option<usize>,
    /// What the step cuts on its own, before it is joined with others into
    /// a file, or why it cannot be made. `None` for a step done by hand.
    pub part: Option<Rc<Result<Built, Vec<String>>>>,
    /// The step's stretch of that file, as it was run on the stock. Its
    /// lines and tool numbers are the file's.
    pub segments: Segments,
    /// Problems found while cutting the stock as it was, each with its
    /// G-code line.
    pub problems: Vec<SimProblem>,
    /// Why the step could not be done. The stock is then left as it was.
    pub errors: Vec<String>,
    /// Things worth knowing about how the step went.
    pub warnings: Vec<String>,
    /// A glue-up: how the part sits.
    pub seat: Option<Seat>,
    /// A facing that takes the material above the surface from the list: the
    /// height it was given, as measured on the stock, mm.
    pub starts_above: Option<f64>,
    /// Left out: it has no file and leaves the stock as it was.
    pub suppressed: bool,
    /// The step is tied to the model: it is held to the model, and what it
    /// cuts into a part is a check among its warnings.
    pub tied: bool,
    /// For each part checked, in the order of the drawing's models: what
    /// the stock holds over it after this step, and what this step cut into
    /// it.
    pub against: Vec<Against>,
    /// The parts checked that this step cut loose: pieces it cut free that
    /// are those parts whole (see [`PART_WHOLE`]).
    pub cut_loose: Vec<Loose>,
    /// Minutes of its moves at a feed, as its stretch was run on the stock,
    /// and of those the minutes of moves that took nothing off it: through
    /// material that is gone already. None for a step whose stretch was not run:
    /// done by hand, suppressed, or not made.
    pub feed_minutes: Option<f64>,
    pub air_minutes: Option<f64>,
    /// For a pocket that clears only what is left: the ids of the steps
    /// above it in the list that could not be made. What is left is worked
    /// out without what they would have done.
    pub rest_without: Vec<String>,
    /// The least each tool of its stretch must stick out of the holder for
    /// it to keep off the stock as it was, with the file's lines: empty
    /// while the holder's diameter is not set.
    pub leasts: Vec<crate::stick_out::Held>,
    /// Where it stops short of another side's cut at the end of the list.
    pub short_of: Option<crate::between::ShortOf>,
    /// Of a step with tabs, at the end of a list that turns the material.
    pub tabs_held: Option<crate::between::TabsHeld>,
}

/// A part cut loose by a step: which, and the piece, the middle of its box
/// and its area, in the drawing's millimetres, to a hundredth.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Loose {
    pub model: u32,
    pub at: [f64; 2],
    pub area: f64,
}

/// A part cut loose, at the end of the list: by which step, the middle of
/// the piece's box and its area, mm.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CutLoose {
    pub step_id: String,
    pub at: [f64; 2],
    pub area: f64,
}

/// One part checked, after one entry of the list.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Against {
    /// The part's id among the drawing's models.
    pub model: u32,
    /// What the stock holds over the part after the entry.
    pub held: Compared,
    /// What the entry took of the part itself: at each cell, from where the
    /// stock stood before it, or the part's lowest where that is lower, down
    /// to where it stands now, held at the part's bottom; where that comes to
    /// the smallest difference said or more. None for an entry done by hand.
    pub cut_into: Option<Found>,
    /// The same of a step that turned the bar in its cuts, `cut_into` then none.
    #[serde(flatten)]
    pub round: turning::TookRound,
}

/// A part of the drawing's models as the whole list leaves it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelCheck {
    /// The part's id among the drawing's models, and its name.
    pub model: u32,
    pub name: String,
    /// Why it is not checked, in words, and as a kind. None for a part that
    /// is checked.
    pub unchecked: Option<String>,
    pub why: Option<Unchecked>,
    /// How many cells of the stock's grid hold the part: 0 for a part with
    /// nothing to compare, off the stock or with nothing seen from above.
    pub cells: usize,
    /// What the stock holds over it at the end of the list.
    pub end: Compared,
    /// The worst any step tied to the model ever took of it, the worst any
    /// facing did, which warns of it as a tied one does, and the worst any
    /// other drawn step did, each with the step: what it took, as it took it,
    /// though a later step may have filled it again since, as a glued-in
    /// insert fills a pocket. What the stock holds over the part at the end
    /// is in `end`.
    pub tied: Option<Worst>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub faced: Option<Worst>,
    pub drawn: Option<Worst>,
    /// The same of the steps that turned the bar in their cuts, those of them it was
    /// not checked against, and what they left on it.
    #[serde(flatten)]
    pub round: turning::WorstRound,
    /// The step that cut it loose, right through all round, and where the
    /// piece lies and its area: the last of the list to do so. Nothing in the
    /// list joins material to a piece again, but for a glue-up into a pocket, so
    /// it is loose at the end. None where no step cut it loose.
    pub cut_loose: Option<CutLoose>,
    /// Where material is left on its level faces at the end of the list.
    pub places: Places,
    /// How far each of its shapes in the drawing is cut at the end of the
    /// list, in the order of the drawing's regions: those of this part that
    /// are areas, not open lines, and not lost. A lost shape is cut by
    /// nothing, and is left out.
    pub shapes: Vec<Judged>,
    /// Where the list turns the material: side by side, and what is left
    /// between two sides; `end`, `places` and `shapes` are then the face first up.
    #[serde(flatten)]
    pub turned: crate::between::TurnedCheck,
}

/// The worst cut into a part, with the step that made it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Worst {
    #[serde(flatten)]
    pub found: Found,
    pub step_id: String,
}

impl StepRun {
    fn of(step: &Step, file: Option<usize>) -> Self {
        StepRun {
            step_id: step.id.clone(),
            by_hand: step.task.is_by_hand(),
            turns_on_axis: step.task.turns_on_axis(),
            file,
            part: None,
            segments: Segments::default(),
            problems: Vec::new(),
            errors: Vec::new(),
            warnings: Vec::new(),
            seat: None,
            starts_above: None,
            suppressed: false,
            tied: step.from_model.is_some(),
            against: Vec::new(),
            cut_loose: Vec::new(),
            feed_minutes: None,
            air_minutes: None,
            rest_without: Vec::new(),
            leasts: Vec::new(),
            short_of: None,
            tabs_held: None,
        }
    }
}

/// A step whose moves at a feed run this many minutes or more through material
/// that is gone already, and that much of all its time at a feed or more
/// (see [`AIR_SHARE`]), says so: its file goes over what an earlier step
/// cleared. Less is what any pocket spends going round to where it cuts.
pub const AIR_MINUTES: f64 = 5.0;

/// The share of its time at a feed a step has to spend in material that is gone
/// already, with [`AIR_MINUTES`], to say so.
pub const AIR_SHARE: f64 = 0.6;

/// What step `index` says whose moves go mostly through material that is gone, or
/// never was there ([`AIR_MINUTES`], [`crate::axis::runs_in_air`]). A pocket that
/// does not clear only what is left is told that it can.
fn air_warning(project: &Project, index: usize, feeding: sim::Feeding) -> Option<String> {
    if feeding.air < AIR_MINUTES || feeding.air < AIR_SHARE * feeding.minutes {
        return None;
    }
    let mut said = format!(
        "{} of its {} minutes of cutting run {} when the list gets here.",
        num(feeding.air), num(feeding.minutes),
        crate::axis::runs_in_air(project, index)
    );
    if matches!(project.steps[index].task, Task::Pocket { rest: false, .. }) {
        said.push_str(" Set to Only what is left, the pocket goes only where material stands.");
    }
    Some(said)
}

/// A pocket that clears only what is left: its file hangs on the stock as
/// it stands when the list gets to it.
fn is_rest(task: &Task) -> bool {
    matches!(task, Task::Pocket { rest: true, .. })
}

/// What a pocket that clears only what is left says of the steps above it
/// that could not be made, by their names.
fn rest_without_warning(names: &[&str]) -> String {
    let quoted: Vec<String> = names.iter().map(|n| format!("\"{n}\"")).collect();
    let (list, them) = match quoted.as_slice() {
        [one] => (one.clone(), "it"),
        [rest @ .., last] => (format!("{} and {last}", rest.join(", ")), "them"),
        [] => (String::new(), "them"),
    };
    format!(
        "{list} further up the list could not be made, so what is left to clear is worked out without {them}."
    )
}

/// One file for the stock: the entries of the list from one step done by
/// hand to the next, which is where the machine stops anyway.
#[derive(Debug, Clone, PartialEq)]
pub struct StockFile {
    /// The ids of its entries, in the order they are cut.
    pub step_ids: Vec<String>,
    /// The file. `None` when nothing of it could be made. Its moves are
    /// those read back from it: its program holds none, only its tools.
    pub built: Option<Built>,
    /// Every one of its entries is in the file. A file that lacks one is
    /// still run on the stock, to show the rest, but is not one to cut with.
    pub complete: bool,
    /// Why the file could not be put together.
    pub errors: Vec<String>,
    /// Problems found while it cut the stock as it was, each with its
    /// G-code line.
    pub problems: Vec<SimProblem>,
}

/// The second file of an task: its plug or its inserts, cut from a board of
/// their own.
#[derive(Debug, Clone, PartialEq)]
pub struct PartFile {
    /// The id of the inlay.
    pub step_id: String,
    /// The file. `None` when it could not be made.
    pub built: Option<Built>,
    /// Why it could not be made.
    pub errors: Vec<String>,
    /// Problems found while simulating it on its own board.
    pub problems: Vec<SimProblem>,
    /// What is worth checking that the simulation on its own board found:
    /// the pieces it cuts free.
    pub checks: Vec<String>,
}

/// The stock at one point of the list, thinned for drawing.
#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    /// Height per cell, row by row from Y = 0.
    pub heights: Vec<f32>,
    /// Whose material each cell is in: 0 for the stock's own, else the number
    /// of an entry of [`Timeline::glued`], counted from 1.
    pub owners: Vec<u8>,
    /// Where a cell is in glued-in material: the height of that material's
    /// underside there. NaN elsewhere.
    pub unders: Vec<f32>,
    /// And the surface that material was put on, which shows where it stands
    /// off it. NaN elsewhere.
    pub floors: Vec<f32>,
    /// The difference from the parts checked, as `against::thinned` gives
    /// it: per cell the worst of its block, positive for material left and
    /// negative for a cut into a part, NaN off the parts and where nothing
    /// is said. Empty where no part is checked.
    pub against: Vec<f32>,
    /// Per cell, the bits `against::THIN_ON_PART`, `THIN_SLOPED`,
    /// `THIN_DRAWN` and `THIN_TIED`. Empty where no part is checked.
    pub against_kinds: Vec<u8>,
    /// After a turn, the underside as the side up sees it, thinned as the
    /// heights are: see [`crate::views`]. None before the first turn.
    pub underside: Option<Rc<Vec<f32>>>,
    /// The views neither up nor underneath, thinned, as they stood at the last turn: see [`crate::views::Side`].
    pub sides: Option<Rc<Vec<crate::views::Side>>>,
    /// After a turn, the difference of the face underneath: see [`crate::between::Below`].
    pub below: Option<Rc<crate::between::Below>>,
    /// The bar seen round, from the first step on that turned it in its cuts.
    pub round: Option<Rc<crate::around::Shown>>,
    /// Where the grid's first cell begins, mm, as the material lies: see [`crate::sheet`].
    pub start: [f64; 2],
    /// The cells along X and Y as handed out, and how thick the material is,
    /// as it lies: spun a quarter round, `ny` by `nx` of the first lie.
    pub nx: usize,
    pub ny: usize,
    pub thickness: f64,
}

/// Two are the same when every cell is: "no material here" is the same as itself.
impl PartialEq for Snapshot {
    fn eq(&self, other: &Self) -> bool {
        let same = |a: &[f32], b: &[f32]| {
            a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits())
        };
        same(&self.heights, &other.heights)
            && self.owners == other.owners
            && same(&self.unders, &other.unders)
            && same(&self.floors, &other.floors)
            && same(&self.against, &other.against)
            && self.against_kinds == other.against_kinds
            && self.below == other.below
            && self.round == other.round
            && self.sides == other.sides
            && self.start == other.start
            && (self.nx, self.ny, self.thickness.to_bits()) == (other.nx, other.ny, other.thickness.to_bits())
            && match (&self.underside, &other.underside) {
                (Some(a), Some(b)) => same(a, b),
                (a, b) => a.is_none() && b.is_none(),
            }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Timeline {
    /// The grid the snapshots are on; `nx`, `ny` and `thickness` are the
    /// material's as it first lay: each snapshot says its own, as it lies.
    pub cell: f64,
    pub nx: usize,
    pub ny: usize,
    /// The cell size the steps were simulated at, mm.
    pub simulated_cell: f64,
    /// The grid they were simulated on, which the parts' maps are on.
    pub grid: Grid,
    /// The smallest difference from a part that is said, mm.
    pub smallest: f64,
    /// Each of the drawing's models, as the list leaves it.
    pub models: Vec<ModelCheck>,
    /// Where two checked parts both hold cells, seen from above, whatever
    /// their heights. It hangs on their maps alone.
    pub overlaps: Vec<Overlap>,
    pub thickness: f64,
    /// The ids of the inlays that were glued in, in the order of their
    /// glue-ups.
    pub glued: Vec<String>,
    /// The files for the stock, in the order they are run.
    pub files: Vec<StockFile>,
    pub steps: Vec<StepRun>,
    /// The plug or insert file of every inlay, in the order of the list.
    pub parts: Vec<PartFile>,
    /// The fresh stock, then the stock after each step.
    pub snapshots: Vec<Rc<Snapshot>>,
}

/// The stock is kept after each of this many steps at the end of the list,
/// to go on from when the list is taken through again. Each is a copy of
/// the whole block.
const KEPT_STOCKS: usize = 24;

/// What one step came to, kept to be used again while nothing before the
/// step, and nothing of it, has changed.
#[derive(Debug, Clone)]
struct Outcome {
    /// Problems found while cutting, each with its line counted from where
    /// the step begins in its file.
    problems: Vec<SimProblem>,
    /// What a step done by hand could not do.
    errors: Vec<String>,
    warnings: Vec<String>,
    seat: Option<Seat>,
    starts_above: Option<f64>,
    against: Vec<Against>,
    cut_loose: Vec<Loose>,
    /// How long its stretch ran at a feed, and through air.
    feeding: Option<sim::Feeding>,
    /// The least stick-out of each of its tools, with its line counted from
    /// where the step begins in its file.
    leasts: Vec<crate::stick_out::Held>,
    /// The key of what it was checked against: the maps at hand and the
    /// smallest difference said. None where it was not checked.
    check: Option<u64>,
    snapshot: Rc<Snapshot>,
    /// The stock after the step.
    after: Option<Rc<Workpiece>>,
    /// See [`build::OnStock::whole`]: nothing up to it and it could not be
    /// glued in.
    whole: bool,
    /// What the steps up to it asked of the parts, the step's own with it:
    /// what the steps after it are checked with.
    asked: Rc<Asked>,
    /// What the finishing steps up to it left and cut, beside the stock.
    finished: Rc<finished::Finished>,
}

impl Outcome {
    /// Its problems and the least stick-outs of its tools, where it begins in
    /// its file at line `start`.
    fn from(&self, start: u32) -> (Vec<SimProblem>, Vec<crate::stick_out::Held>) {
        let problems = self.problems.iter();
        let leasts = self.leasts.iter();
        (
            problems.map(|p| SimProblem { line: start + p.line, ..p.clone() }).collect(),
            leasts.map(|l| crate::stick_out::Held { line: start + l.line, ..l.clone() }).collect(),
        )
    }
}

/// What taking a project's stock through its list came to last time. Given
/// to [`timeline_with`] again, only the steps from the first that changed
/// are built, glued and cut anew.
#[derive(Debug, Default, Clone)]
pub struct Cache {
    plugs: HashMap<u64, Rc<Result<Preview, Vec<String>>>>,
    builds: HashMap<u64, Rc<Result<Built, Vec<String>>>>,
    /// The files previews of single steps made, for the list to take.
    made: made_once::Made,
    outcomes: HashMap<u64, Outcome>,
    /// The fresh stock's snapshot and what it holds over each part checked,
    /// by the key of what it was checked against.
    first: Option<(u64, Rc<Snapshot>, Vec<Compared>)>,
    /// What is named of each part checked at the end of the list, by the key
    /// of the list and of the check.
    named: Option<(u64, Vec<(Places, Vec<Judged>, Option<crate::around::RoundLeft>)>)>,
    /// Where the parts checked overlap, by the key of the check.
    overlaps: Option<(u64, Vec<Overlap>)>,
    /// The parts as each side sees them, and what the end of a list that turns came to.
    seen: crate::between::Seen,
    /// The step, by its key, that [`wood_before`] asked for the stock after
    /// last: that is kept too, where it stands too far up the list for the
    /// list to keep it.
    stood: Option<u64>,
    /// How many steps the last call did anew.
    pub redone: usize,
    /// How many steps have cut the stock, in all the calls so far. A step
    /// done anew for another check alone, on a stock that is kept, cuts
    /// nothing.
    pub cuts: usize,
}

#[cfg(test)]
impl Cache {
    /// Forgets the files of the steps, keeping the stock after each.
    pub(crate) fn drop_builds(&mut self) {
        self.builds.clear();
    }

    /// After how many steps the stock is kept.
    pub(crate) fn stocks(&self) -> usize {
        self.outcomes.values().filter(|outcome| outcome.after.is_some()).count()
    }
}

/// A number for what something hangs on: `seed` for what came before, and
/// the texts that come with it.
fn hash_of(seed: u64, parts: &[&str]) -> u64 {
    let mut hasher = DefaultHasher::new();
    seed.hash(&mut hasher);
    for part in parts {
        part.hash(&mut hasher);
    }
    hasher.finish()
}

/// Takes the stock through every inlay and operation of the project, in the
/// order of the list. The entries between two steps done by hand are one
/// file, and it is that file that cuts the stock. A step that cannot be done
/// says why and leaves the stock as it was; the steps after it go on from
/// there.
///
/// Without the maps of its parts, every part of the drawing's models is
/// unchecked: see [`timeline_with`].
pub fn timeline(project: &Project) -> Result<Timeline, Vec<String>> {
    timeline_with(project, &mut Cache::default(), Some(&Maps::default()))
}

/// As [`timeline`], going on from what `cache` holds of the last time: the
/// steps up to the first that has changed are not done again.
///
/// With `check`, the store of the parts' maps, each part of the drawing's
/// models whose map it holds, for the stock's grid and thickness, is checked
/// after every entry of the list: what the stock holds over it, and what the
/// entry cut into it. A part without one is unchecked, and says why; the
/// rest are checked. Without `check` nothing is checked and the parts are
/// not said, and no step is done anew for the check: what the stock and the
/// files are hangs on nothing of it.
pub fn timeline_with(project: &Project, cache: &mut Cache, check: Option<&Maps>) -> Result<Timeline, Vec<String>> {
    timeline_given(project, cache, check, &Parts::none())
}

/// As [`timeline_with`], with the placed parts at hand, as
/// [`build::build_given`] takes them: a pocket that clears down to the part
/// is built from its part where that is among `parts`, and refused where it
/// is not. What such a step's file and outcome are kept by says which of its
/// parts were at hand, so that one made without a part is made again once the
/// part is given; every other step is kept by what it was kept by.
pub fn timeline_given(
    project: &Project,
    cache: &mut Cache,
    check: Option<&Maps>,
    parts: &Parts,
) -> Result<Timeline, Vec<String>> {
    taken_through(project, cache, check, parts, project.steps.len())
}

/// What each step of a list is kept by: see [`keys_of`].
struct Keys {
    /// Of everything that is not a step.
    base: u64,
    /// Each step as it is cut.
    texts: Vec<String>,
    /// Of a pocket that clears down to the part, which of its parts are at
    /// hand; None for every other step.
    at_hand: Vec<Option<String>>,
    /// Of what each step came to.
    keys: Vec<u64>,
}

/// What each step of the list hangs on, as a number: everything that is not
/// a step, then every step up to it. A glue-up or a sawing also hangs on its
/// inlay, wherever in the list that is.
fn keys_of(project: &Project, parts: &Parts) -> Keys {
    // What a step was last generated as changes nothing it cuts: kept by
    // without it. Where a step tied to the model starts its cuts may hang on
    // any other step, one after it too: on what that is typed to leave on a
    // floor.
    let text = |step: &Step| {
        let cut = Step {
            from_model: step.from_model.as_ref().map(|f| f.as_cut()),
            ..step.clone()
        };
        serde_json::to_string(&cut).unwrap_or_default() + &crate::heights::hangs_on(project, step)
    };
    // Nothing of the check: what the stock and the files are hangs on
    // nothing of it. And the grid, which the lies of the list choose, and
    // whether it is laid from the axis.
    let base = {
        let mut bare = project.clone();
        bare.steps.clear();
        bare.check = Check::default();
        hash_of(0, &[&serde_json::to_string(&bare).unwrap_or_default(), &format!("{:?}{}", Grid::of(project).map(|g| g.cell), crate::turn::laying_key(project))])
    };
    // A step after a turn is cut as the material then lies.
    let texts: Vec<String> =
        project.steps.iter().enumerate().map(|(at, step)| text(step) + &crate::turn::key(project, at)).collect();
    let texts = made_once::with_those_beside(project, texts);
    // Of a pocket that clears down to the part, which of its parts are at
    // hand; None for every other step.
    let at_hand: Vec<Option<String>> = project
        .steps
        .iter()
        .map(|step| crate::parts::at_hand_key(project, step, parts))
        .collect();
    let mut keys: Vec<u64> = Vec::with_capacity(project.steps.len());
    for (index, step) in project.steps.iter().enumerate() {
        let before = keys.last().copied().unwrap_or(base);
        let other: String = match &step.task {
            Task::Glue { inlay_id } | Task::Saw { inlay_id, .. } => project
                .steps
                .iter()
                .position(|s| &s.id == inlay_id)
                .map_or(String::new(), |at| texts[at].clone()),
            // Its margin is that of the inlays its shapes belong to.
            Task::Facing {
                margin_auto: true, ..
            } => project
                .steps
                .iter()
                .enumerate()
                .filter(|(_, other)| {
                    other.task.is_inlay()
                        && other
                            .region_ids
                            .iter()
                            .any(|id| step.region_ids.contains(id))
                })
                .map(|(at, _)| texts[at].as_str())
                .collect(),
            _ => String::new(),
        };
        keys.push(match &at_hand[index] {
            Some(here) => hash_of(before, &[texts[index].as_str(), other.as_str(), here.as_str()]),
            None => hash_of(before, &[texts[index].as_str(), other.as_str()]),
        });
    }
    Keys { base, texts, at_hand, keys }
}

/// As [`timeline_given`], through the first `count` steps of the list alone:
/// what stands below them is not built, cut or said, and what `cache` holds
/// of it stays.
fn taken_through(
    project: &Project,
    cache: &mut Cache,
    check: Option<&Maps>,
    parts: &Parts,
    count: usize,
) -> Result<Timeline, Vec<String>> {
    let design = project
        .design
        .as_ref()
        .ok_or_else(|| vec!["The project has no design.".to_string()])?;
    let grid = Grid::of(project).expect("a project with a design has a grid");
    let simulated_cell = grid.cell;
    let thickness = project.base.thickness;
    // What the parts' maps are made on: the stock's own cells as it first lies.
    let first_grid = crate::between::laying::Laying::of(project).map_or(grid, |laying| laying.first());
    // The parts, each with its map, or why it has none. A part that does
    // not fit in the stock is not checked, though its map be at hand.
    let refused = project.model_checks();
    let too_high = |id: u32| {
        refused
            .iter()
            .find(|c| c.model == id && c.refused && c.kind == ModelCheckKind::TooHigh)
            .map(|c| c.text.as_str())
    };
    let statuses: Vec<Result<&ModelMap, Unchecked>> = match check {
        None => Vec::new(),
        Some(maps) => design
            .models
            .iter()
            .map(|placed| {
                if too_high(placed.id).is_some() {
                    return Err(Unchecked::TooHigh);
                }
                let key = against::map_key(placed, first_grid, thickness);
                maps.get(&key).ok_or_else(|| maps.why_none(&key).unwrap_or(Unchecked::NotHere))
            })
            .collect(),
    };
    let checked: Vec<(u32, &str, &ModelMap)> = design
        .models
        .iter()
        .zip(&statuses)
        .filter_map(|(placed, status)| status.as_ref().ok().map(|map| (placed.id, placed.name.as_str(), *map)))
        .collect();
    let smallest = project.check.smallest;
    // Their maps for the lies with an edge up the list cuts on, those at hand.
    let edges = crate::between::edge_maps::EdgeMaps::given(project, check, &checked);
    // What the check hangs on: the parts checked, by their maps' keys, those
    // for an edge among them, and the smallest difference said.
    let check_key = check.map(|_| {
        let at_hand: Vec<String> = checked.iter().map(|(id, _, map)| format!("{id}:{}", map.key())).collect();
        match edges.key() {
            on_edges if !on_edges.is_empty() => hash_of(1, &[&format!("{smallest:?}"), &at_hand.join("\n"), &on_edges]),
            _ => hash_of(1, &[&format!("{smallest:?}"), &at_hand.join("\n")]),
        }
    });
    let (nx, ny) = (grid.nx, grid.ny);
    let stride = nx.max(ny).div_ceil(DISPLAY_CELLS).max(1);
    // The parts as each side of the list sees them.
    let kept_sides = crate::between::seen(&mut cache.seen, project, &checked, &edges);
    let sides = kept_sides.sides(&checked);

    // What a step's outcome hangs on.
    cache.made.now = made_once::of_project(project, parts);
    let Keys { base, texts, at_hand, keys: of_all } = keys_of(project, parts);
    let keys = &of_all[..count];
    if count < of_all.len() {
        cache.stood = keys.last().copied();
    }
    // Where the stock after a step is kept: near the end of the whole list,
    // and where it was asked for.
    let stood = cache.stood;
    let keeps = |index: usize| index + KEPT_STOCKS >= of_all.len() || stood == Some(of_all[index]);

    // Every inlay's plug or inserts, simulated on their own board: what a
    // glue-up puts on the stock, and a file to cut either way.
    let mut used_plugs: HashSet<u64> = HashSet::new();
    let mut plugs: HashMap<&str, Rc<Result<Preview, Vec<String>>>> = HashMap::new();
    for (index, step) in project.steps.iter().enumerate() {
        if !step.task.has_second_file() || project.is_suppressed(step) {
            continue;
        }
        let key = made_once::plug_key(project, index, base, &texts[index]);
        used_plugs.insert(key);
        // Through a part of the list, only what is glued in there.
        let glued_in = |s: &Step| matches!(&s.task, Task::Glue { inlay_id } if *inlay_id == step.id);
        if count < project.steps.len() && !project.steps[..count].iter().any(glued_in) {
            continue;
        }
        let plug = cache
            .plugs
            .entry(key)
            .or_insert_with(|| cache.made.plug_or_built(project, index, key, count))
            .clone();
        plugs.insert(step.id.as_str(), plug);
    }

    // Where to go on from: after the last step that is known, checked as
    // it is to be where the check is wanted, and has its stock kept.
    // Everything before it is taken as it came out last time.
    let known = keys
        .iter()
        .take_while(|key| {
            cache
                .outcomes
                .get(key)
                .is_some_and(|outcome| check_key.is_none() || outcome.check == check_key)
        })
        .count();
    // A stock kept without the check does not say who cut into a part.
    let goes_on = |stock: &Rc<Workpiece>| checked.is_empty() || !stock.cut_by.is_empty();
    let kept_before = |at: usize| {
        (0..=at)
            .rev()
            .find(|&r| r == 0 || cache.outcomes[&keys[r - 1]].after.as_ref().is_some_and(goes_on))
            .unwrap_or(0)
    };
    let mut resume = kept_before(known);
    // A step built on the stock as it stands at its place, whose file is not
    // kept, is built again on that stock: from before it. The stock where the
    // list goes on is that of a later place.
    let stands: Vec<bool> = project
        .steps
        .iter()
        .take(count)
        .map(|step| !project.is_suppressed(step) && build::stands_on_the_stock(project, step))
        .collect();
    let on_the_stock = |index: usize| {
        let step = &project.steps[index];
        !project.is_suppressed(step)
            && (is_rest(&step.task)
                || stands[index]
                || matches!(
                    step.task,
                    Task::Facing {
                        above_auto: true,
                        ..
                    }
                ))
    };
    if let Some(lost) =
        (0..resume).find(|&i| on_the_stock(i) && !cache.builds.contains_key(&hash_of(keys[i], &[&made_once::word(project, i)])))
    {
        resume = kept_before(lost);
    }
    cache.redone = count - resume;
    if resume < count {
        progress::report(Stage::List, resume, count);
    }
    let parts_checked: Vec<&ModelMap> = checked.iter().map(|(_, _, map)| *map).collect();
    // The fresh stock's snapshot, and what it holds over each part: made
    // again only for another stock or another check.
    let first_key = hash_of(base, &[&format!("{check_key:?}")]);
    if cache.first.as_ref().is_none_or(|(key, ..)| *key != first_key) {
        let fresh = Workpiece::first(project, grid, false, stride);
        let mut first = fresh.snapshot(stride, thickness);
        if !parts_checked.is_empty() {
            (first.against, first.against_kinds) = sides.thinned(0, &fresh.map, &parts_checked, &[], &[], smallest, stride, None);
        }
        let held = parts_checked
            .iter()
            .map(|map| sides.held(0, &fresh.map, map, smallest, &[], against::compare(&fresh.map, map, smallest).unwrap_or_default()))
            .collect();
        cache.first = Some((first_key, Rc::new(first), held));
    }
    let (_, first, fresh_held) = cache.first.clone().unwrap();
    let stock = if resume == 0 {
        Workpiece::first(project, grid, !checked.is_empty(), stride)
    } else {
        let mut kept = (**cache.outcomes[&keys[resume - 1]].after.as_ref().unwrap()).clone();
        // Taken through without the check, it has no byte of who cut.
        if check_key.is_none() {
            kept.cut_by.clear();
        }
        kept
    };

    let mut pass = Pass {
        project,
        base,
        texts: &texts,
        at_hand: &at_hand,
        parts,
        keys,
        keeps: &keeps,
        stands: &stands,
        resume,
        stride,
        stock,
        cache,
        used_builds: HashSet::new(),
        checked: sides.list(resume),
        sides: &sides,
        now: sides.stretch(resume),
        smallest,
        check_key,
        last_held: fresh_held.clone(),
        last_snapshot: first.clone(),
        changed: false,
        touched: None,
        failed: Vec::new(),
        in_the_stock: Vec::new(),
        asked: Rc::new(Asked::default()),
        finished: Rc::default(),
        turned: crate::turn::first_turn(project).is_some_and(|at| at < resume),
    };
    let mut glued: Vec<String> = Vec::new();
    let mut files: Vec<StockFile> = Vec::new();
    let mut steps: Vec<StepRun> = Vec::new();
    let mut snapshots = vec![first];
    // The entries since the last step done by hand. One that is suppressed, or
    // turns the 4th axis, is among them: the machine does not stop for it.
    let mut run: Vec<usize> = Vec::new();
    for index in 0..=count {
        let step = project.steps.get(index).filter(|_| index < count);
        if step.is_some_and(|s| !s.task.is_by_hand() || project.is_suppressed(s)) {
            run.push(index);
            continue;
        }
        if !run.is_empty() {
            let (file, cut) = pass.cut_run(&run, files.len());
            files.extend(file);
            for (went, snapshot) in cut {
                steps.push(went);
                snapshots.push(snapshot);
            }
            run.clear();
        }
        let Some(step) = step else { break };
        if index >= resume {
            progress::report(Stage::Step, index, count);
        }
        let (went, snapshot) = pass.by_hand(index, step, &glued, &plugs);
        if let (Task::Glue { inlay_id }, Some(_)) = (&step.task, &went.seat) {
            glued.push(inlay_id.clone());
        }
        steps.push(went);
        snapshots.push(snapshot);
    }
    pass.warn_below_files_not_to_run(&mut steps, &mut files);
    not_in_the_file::warn_each(project, &steps, &mut files);

    progress::report(Stage::List, count, count);

    // What is named of each part at the end of the list: from the stock at
    // the end, made again only where the list or the check is another.
    let named_key = hash_of(keys.last().copied().unwrap_or(base), &[&format!("{check_key:?}")]);
    // After a turn, the stock as the face first up sees it, every view counted.
    let first_face = crate::between::first_face(&pass.stock);
    if !checked.is_empty() && pass.cache.named.as_ref().is_none_or(|(key, _)| *key != named_key) {
        let turned = turning::Turned::of(project, &pass.stock, &steps, &sides, smallest);
        let named: Vec<_> = checked
            .iter()
            .map(|(id, _, map)| {
                // The areas an outline keeps, placed as its shape is.
                let regions: Vec<(u32, crate::project::Feature, Region)> = design
                    .regions
                    .iter()
                    .filter(|r| !r.open)
                    .filter_map(|r| {
                        // Of the face first up: the stock is read as it sees it.
                        let f = r.feature.as_ref().filter(|f| f.model == *id && !f.lost && crate::turn::shapes::face_of(&f.key) == crate::turn::Face::Top)?;
                        let f = crate::project::Feature {
                            areas: f.areas.iter().map(|a| design.placed_area(a)).collect(),
                            ..f.clone()
                        };
                        Some((r.id, f, design.placed_regions(&[r.id]).into_iter().next()?))
                    })
                    .collect();
                let shapes: Vec<against::Shape> = regions
                    .iter()
                    .map(|(id, feature, region)| against::Shape {
                        id: *id,
                        feature,
                        region,
                        stretch: feature
                            .edge
                            .and_then(|e| e.along)
                            .and_then(|_| design.placed_along(*id))
                            .map(|points| crate::edges::Stretch { points }),
                    })
                    .collect();
                debug_assert!(map.grid().fits(&first_face), "a part not on the grid of the face first up");
                let mut places = against::places(&first_face, map, sides.least(0, smallest, simulated_cell));
                against::place_shapes(&mut places, map, thickness, &shapes);
                (places, against::judge(&first_face, map, smallest, thickness, &shapes), turned.as_ref().and_then(|turned| turned.left_on(*id)))
            })
            .collect();
        pass.cache.named = Some((named_key, named));
    }
    let named = pass.cache.named.as_ref().filter(|_| !checked.is_empty()).map(|(_, named)| named.clone()).unwrap_or_default();
    // Where parts overlap hangs on their maps alone.
    if let Some(key) = check_key {
        if pass.cache.overlaps.as_ref().is_none_or(|(k, _)| *k != key) {
            let found = against::overlaps(&checked.iter().map(|(id, _, map)| (*id, *map)).collect::<Vec<_>>());
            pass.cache.overlaps = Some((key, found));
        }
    }
    let overlaps = match check_key {
        Some(_) => pass.cache.overlaps.as_ref().map(|(_, found)| found.clone()).unwrap_or_default(),
        None => Vec::new(),
    };
    // Where the list turns: each part side by side, what is left between the sides, who stops short.
    let at_end = crate::between::end::End { project, stock: &pass.stock, first: &first_face, steps: &steps, files: &files, asked: &pass.asked, smallest };
    let ends = crate::between::end::ends(&mut pass.cache.seen, named_key, &sides, at_end);
    ends.tell(&mut steps);
    crate::axis::warn_of_many(project, &mut steps);

    // What is not part of this list any more is let go.
    let Pass {
        cache, mut used_builds, finished, stock, ..
    } = pass;
    // The files of the steps below, by either of the keys [`Pass::part`] may
    // keep them by.
    for index in count..of_all.len() {
        let word = made_once::word(project, index);
        used_builds.insert(hash_of(of_all[index], &[&word]));
        used_builds.insert(own_part_key(base, &texts[index], &word, at_hand[index].as_deref()));
    }
    cache.stood = stood.filter(|key| of_all.contains(key));
    cache.outcomes.retain(|key, _| of_all.contains(key));
    for (_, key) in of_all.iter().enumerate().filter(|(index, _)| !keeps(*index)) {
        if let Some(outcome) = cache.outcomes.get_mut(key) {
            outcome.after = None;
        }
    }
    cache.builds.retain(|key, _| used_builds.contains(key));
    cache.plugs.retain(|key, _| used_plugs.contains(key));
    cache.made.let_go(&used_builds, &used_plugs, count == of_all.len());

    let parts = project
        .steps
        .iter()
        .filter_map(|step| {
            let part = plugs.get(step.id.as_str())?;
            Some(match part.as_ref() {
                Ok(preview) => PartFile {
                    step_id: step.id.clone(),
                    // Named as every file is, by its inlay's place in the
                    // list now, next to the pocket it fills: the plug kept
                    // from an earlier working out may have stood elsewhere.
                    built: Some(Built {
                        file_name: build::project_file_name(
                            project,
                            build::place_of(project, &step.id),
                            &build::cut_label(step, Part::Plug),
                        ),
                        ..preview.built.clone()
                    }),
                    errors: Vec::new(),
                    problems: preview.problems.clone(),
                    checks: preview.checks.clone(),
                },
                Err(errors) => PartFile {
                    step_id: step.id.clone(),
                    built: None,
                    errors: errors.clone(),
                    problems: Vec::new(),
                    checks: Vec::new(),
                },
            })
        })
        .collect();

    // Each part as the list leaves it.
    let mut models: Vec<ModelCheck> = design
        .models
        .iter()
        .zip(&statuses)
        .map(|(placed, status)| {
            let map = match status {
                Ok(map) => map,
                Err(why) => {
                    return ModelCheck {
                        model: placed.id,
                        name: placed.name.clone(),
                        unchecked: Some(against::unchecked_sentence(&placed.name, why, too_high(placed.id))),
                        why: Some(why.clone()),
                        cells: 0,
                        end: Compared::default(),
                        tied: None,
                        faced: None,
                        drawn: None,
                        round: Default::default(),
                        cut_loose: None,
                        places: Places::default(),
                        shapes: Vec::new(),
                        turned: Default::default(),
                    }
                }
            };
            let at = checked.iter().position(|(id, ..)| *id == placed.id).unwrap_or(0);
            let end = ends.end(at).unwrap_or_else(|| steps
                .last()
                .and_then(|went| went.against.iter().find(|a| a.model == placed.id))
                .map_or(fresh_held[at], |a| a.held));
            let worst = |by: By| facing_into::worst(project, steps.iter().enumerate(), placed.id, by);
            let (places, shapes, left_round) = named.get(at).cloned().unwrap_or_default();
            ModelCheck {
                model: placed.id,
                name: placed.name.clone(),
                unchecked: None,
                why: None,
                cells: map.cells().filter(|(_, _, cell)| cell.top.is_some()).count(),
                end,
                tied: worst(By::Tied),
                faced: worst(By::Faced),
                drawn: worst(By::Drawn),
                round: turning::WorstRound { left_round, ..turning::WorstRound::of(&steps, placed.id).not_checked(project, &steps, &sides, placed.id) },
                cut_loose: steps.iter().rev().find_map(|went| {
                    let loose = went.cut_loose.iter().find(|l| l.model == placed.id)?;
                    Some(CutLoose {
                        step_id: went.step_id.clone(),
                        at: loose.at,
                        area: loose.area,
                    })
                }),
                places,
                shapes,
                turned: ends.part(at),
            }
        })
        .collect();
    finished.at_the_end(&mut models, &sides, &stock);

    Ok(Timeline {
        cell: simulated_cell * stride as f64,
        nx: nx.div_ceil(stride),
        ny: ny.div_ceil(stride),
        simulated_cell,
        grid,
        smallest,
        models,
        overlaps,
        thickness: project.base.thickness,
        glued,
        files,
        steps,
        parts,
        snapshots,
    })
}

/// One file for the entries of the list that are picked, in the order of the
/// list: what [`timeline_with`] joins from one step done by hand to the
/// next, but of these entries only. They have to stand between the same two
/// steps done by hand, since the machine stops there anyway. All the entries
/// of such a stretch give the file the timeline has for it; fewer give a
/// file named after the first of them.
pub fn export(
    project: &Project,
    step_ids: &[String],
    cache: &mut Cache,
) -> Result<Built, Vec<String>> {
    export_given(project, step_ids, cache, &Parts::none())
}

/// As [`export`], with the placed parts at hand, as [`timeline_given`]
/// takes them.
pub fn export_given(
    project: &Project,
    step_ids: &[String],
    cache: &mut Cache,
    parts: &Parts,
) -> Result<Built, Vec<String>> {
    // The files hang on nothing of the check: the list is taken as it is
    // kept, checked or not, and nothing is done anew for the check.
    let timeline = timeline_given(project, cache, None, parts)?;
    let (left_out, picked): (Vec<&StepRun>, Vec<&StepRun>) = timeline
        .steps
        .iter()
        // A turn on the 4th axis, picked or not, is no part of a file.
        .filter(|step| step_ids.contains(&step.step_id) && (step.suppressed || !step.turns_on_axis))
        .partition(|step| step.suppressed);
    let Some(first) = picked.first() else {
        return Err(vec![match left_out.first() {
            Some(step) => format!(
                "\"{}\" is suppressed: there is no file for it.",
                name_of(project, &step.step_id)
            ),
            None => crate::axis::only_turns(project, step_ids).unwrap_or_else(|| "Nothing is picked.".to_string()),
        }]);
    };
    let Some(file) = first.file else {
        return Err(vec![format!(
            "\"{}\" is done by hand: there is no file for it.",
            name_of(project, &first.step_id)
        )]);
    };
    if picked.iter().any(|step| step.file != Some(file)) {
        return Err(vec![
            "A step done by hand stands between these: they cannot be one file.".to_string(),
        ]);
    }
    let mut errors: Vec<String> = Vec::new();
    let mut parts: Vec<(&str, &Built)> = Vec::new();
    for step in &picked {
        let name = name_of(project, &step.step_id);
        match step.part.as_deref() {
            Some(Ok(built)) => parts.push((name, built)),
            Some(Err(reasons)) => errors.extend(reasons.iter().map(|e| format!("{name}: {e}"))),
            None => {}
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    // Named as every file of the project is, by the place of its first entry.
    let whole = picked.len() == timeline.files[file].step_ids.len();
    let ids: Vec<&str> = picked.iter().map(|step| step.step_id.as_str()).collect();
    let (at, what) = build::stock_file_label(project, &ids, whole);
    let places: Vec<usize> = picked.iter().filter(|step| matches!(step.part.as_deref(), Some(Ok(_)))).map(|step| build::place_of(project, &step.step_id)).collect();
    let mut built = build::join_at(project, &parts, &places, at, &what)?.built;
    // How far its bits stick out, from what the picked steps asked of the
    // holder on the stock as the list had it. A bit no seating works for is
    // a problem of the list's file too, but the step it is put on may not be
    // among these: the file warns of it, without a line, as the lines of the
    // list's file are not this file's.
    let held: Vec<crate::stick_out::Held> = picked.iter().flat_map(|step| step.leasts.iter().cloned()).collect();
    let problems = crate::stick_out::settle(&mut built, &held);
    built.warnings.extend(problems.into_iter().map(|p| p.message));
    not_in_the_file::warn(project, &timeline.steps, step_ids, true, &mut built);
    Ok(built)
}

/// Which file for the stock each entry of the list goes into, counted from
/// 1: the entries from one step done by hand to the next share a file.
/// `None` for a step done by hand, one suppressed, and a turn on the 4th axis.
pub fn file_numbers(project: &Project) -> Vec<Option<usize>> {
    let (mut number, mut open) = (0, false);
    project
        .steps
        .iter()
        .map(|step| {
            // Left out, it neither has a file nor ends one.
            if project.is_suppressed(step) || step.task.turns_on_axis() {
                return None;
            }
            if step.task.is_by_hand() {
                open = false;
                return None;
            }
            if !open {
                number += 1;
                open = true;
            }
            Some(number)
        })
        .collect()
}

/// What the file of a step is kept by that hangs on the step itself alone,
/// and of a pocket that clears down to the part on which parts are at hand.
/// `word` is [`crate::turn::part_key`].
fn own_part_key(base: u64, text: &str, word: &str, at_hand: Option<&str>) -> u64 {
    match at_hand {
        Some(here) => hash_of(base, &[text, word, here]),
        None => hash_of(base, &[text, word]),
    }
}

/// What one part cuts the stock with: its moves, the tools by their
/// numbers, how deep the stock goes, and the line of its file it begins on.
type Stretch = (Segments, HashMap<u32, Tool>, f64, u32);

/// One going through the list: the stock as it stands, and what is known
/// from the last time.
struct Pass<'a> {
    project: &'a Project,
    base: u64,
    texts: &'a [String],
    /// Of each step, which of the parts it needs are at hand: see
    /// [`crate::parts::at_hand_key`].
    at_hand: &'a [Option<String>],
    /// The placed parts at hand.
    parts: &'a Parts,
    keys: &'a [u64],
    /// Whether the stock after a step is to be kept.
    keeps: &'a dyn Fn(usize) -> bool,
    /// Which of the steps stand on the stock as it is at their place, though
    /// they do not clear only what is left: see
    /// [`build::stands_on_the_stock`].
    stands: &'a [bool],
    /// The first step that is done anew. The stock is the one after the
    /// step before it.
    resume: usize,
    stride: usize,
    stock: Workpiece,
    cache: &'a mut Cache,
    used_builds: HashSet<u64>,
    /// The parts checked: the id of each among the drawing's models, its
    /// name and its map.
    checked: &'a [(u32, &'a str, &'a ModelMap)],
    /// The smallest difference from a part that is said, mm.
    smallest: f64,
    /// The key of what is checked against, or None where it is not wanted.
    check_key: Option<u64>,
    /// What the stock held over each part checked after the entry before,
    /// and the snapshot of then: what an entry that changes nothing over the
    /// parts takes over.
    last_held: Vec<Compared>,
    last_snapshot: Rc<Snapshot>,
    /// The last entry changed the stock over a part, and where it could
    /// have.
    changed: bool,
    touched: Option<Window>,
    /// The entries so far that could not be made: a file that could not be
    /// built, a step done by hand that could not be done.
    failed: Vec<usize>,
    /// Those so far that the stock was cut with (`build::counts::in_the_stock`).
    in_the_stock: Vec<usize>,
    /// What the steps so far asked of the parts (see `asked`): of each part,
    /// how low the stock may stand at each cell.
    asked: Rc<Asked>,
    finished: Rc<finished::Finished>,
    /// The material has been turned over: the parts' difference is made anew
    /// whole.
    turned: bool,
    /// The parts checked as each stretch sees them, and the stretch at hand.
    sides: &'a crate::between::Sides<'a>,
    now: usize,
}

/// Whether two windows of the stock's grid share a cell.
fn meet(a: Window, b: Window) -> bool {
    a.w > 0 && b.w > 0 && a.h > 0 && b.h > 0 && a.x0 < b.x0 + b.w && b.x0 < a.x0 + a.w && a.y0 < b.y0 + b.h && b.y0 < a.y0 + a.h
}

/// The cells a stretch of moves can have cut: those within the widest of its
/// tools of its moves, with a cell to spare. None for no move.
fn swept(map: &HeightMap, segments: &[Segment], tools: &HashMap<u32, Tool>) -> Option<Window> {
    let radius = tools
        .values()
        .map(|tool| sim::ToolProfile::of(tool).radius)
        .fold(0.0, f64::max)
        + map.cell;
    let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for s in segments {
        for p in [s.from, s.to] {
            lo = [lo[0].min(p[0]), lo[1].min(p[1])];
            hi = [hi[0].max(p[0]), hi[1].max(p[1])];
        }
    }
    if !lo[0].is_finite() {
        return None;
    }
    let first = |v: f64, n: usize| (v.floor().max(0.0) as usize).min(n);
    let (x0, y0) = (first(map.column_of(lo[0] - radius), map.nx), first(map.row_of(lo[1] - radius), map.ny));
    let (x1, y1) = (first(map.column_of(hi[0] + radius), map.nx - 1) + 1, first(map.row_of(hi[1] + radius), map.ny - 1) + 1);
    (x1 > x0 && y1 > y0).then_some(Window { x0, y0, w: x1 - x0, h: y1 - y0 })
}

impl Pass<'_> {
    /// Takes in what step `index` asks of the parts checked, a bevel typed
    /// wider than a part has it or the ring a thread bores beyond the wall
    /// of a part's hole, once the step has cut the stock: the cells
    /// it asks for are no cut into the edge's own part down to its slope,
    /// and no lower than the step really cut, in its check and every later
    /// one. Only of a step whose file was made and that cut: a step that
    /// could not be made, or is suppressed, asks nothing. A step known from
    /// last time brings back what was asked up to it (`known`). `before` is
    /// the stock over each part checked before the step, as `check` takes it.
    ///
    /// After a turn, as the side up sees the parts ([`crate::between::asked`]).
    fn ask(&mut self, index: usize, before: &[Option<Vec<f32>>]) {
        if !self.checked.is_empty() {
            let (sides, now) = (self.sides, self.now);
            crate::between::asked::take_in(self.project, index, &self.stock.map, self.checked, before, &mut self.asked, |k| sides.missing(now, k));
        }
    }

    /// The floors asked of each part checked, in their order.
    fn asked_of_parts(&self) -> Vec<std::borrow::Cow<'_, [f32]>> {
        self.checked.iter().map(|(model, _, _)| self.sides.asked(self.now, &self.asked, *model)).collect()
    }

    /// Keeps what a step came to, with the stock after it if the step is
    /// near enough to the end of the list.
    fn keep(&mut self, index: usize, went: &StepRun, start: u32) -> Rc<Snapshot> {
        let mut snapshot = self.stock.snapshot(self.stride, self.project.base.thickness);
        // With an edge up and no part's map for it at hand, nothing is checked.
        if self.sides.checks(self.now) {
            // Made again only where the entry changed the stock over a part;
            // after a turn whole, with what is left between the sides.
            if self.changed || (self.turned && self.touched.is_some()) {
                let parts: Vec<&ModelMap> = self.checked.iter().map(|(_, _, map)| *map).collect();
                debug_assert!(parts.iter().all(|map| map.grid().fits(&self.stock.map)), "a part not on the stock's grid");
                let asked = self.asked_of_parts();
                let asked: Vec<&[f32]> = asked.iter().map(|floors| floors.as_ref()).collect();
                let last = (&self.last_snapshot.against[..], &self.last_snapshot.against_kinds[..]);
                let again = self.touched.filter(|_| !self.turned).map(|region| (last, region));
                (snapshot.against, snapshot.against_kinds) = self.sides.thinned(self.now, &self.stock.map, &parts, &self.stock.cut_by, &asked, self.smallest, self.stride, again);
                crate::between::shot::shot(&mut snapshot, &self.stock, self.sides, self.now, &self.asked, self.smallest, self.stride);
            } else {
                snapshot.against = self.last_snapshot.against.clone();
                snapshot.against_kinds = self.last_snapshot.against_kinds.clone();
                snapshot.below = self.last_snapshot.below.clone();
            }
            self.draw_finished(&mut snapshot);
        }
        let snapshot = self.seen_round(index, snapshot);
        self.last_snapshot = snapshot.clone();
        let after = (self.keeps)(index).then(|| Rc::new(self.stock.clone()));
        // What is known of it with a check is not given up for this, which
        // is the same without.
        if self.check_key.is_none() {
            if let Some(known) = self.cache.outcomes.get_mut(&self.keys[index]).filter(|known| known.check.is_some()) {
                known.after = known.after.take().or(after);
                return snapshot;
            }
        }
        self.cache.outcomes.insert(
            self.keys[index],
            Outcome {
                problems: went
                    .problems
                    .iter()
                    .map(|p| SimProblem { line: p.line.saturating_sub(start), ..p.clone() })
                    .collect(),
                errors: if went.cuts() {
                    Vec::new()
                } else {
                    went.errors.clone()
                },
                warnings: went.warnings.clone(),
                seat: went.seat,
                starts_above: went.starts_above,
                against: went.against.clone(),
                cut_loose: went.cut_loose.clone(),
                feeding: went.feed_minutes.zip(went.air_minutes).map(|(minutes, air)| sim::Feeding { minutes, air }),
                leasts: went
                    .leasts
                    .iter()
                    .map(|l| crate::stick_out::Held {
                        line: l.line.saturating_sub(start),
                        ..l.clone()
                    })
                    .collect(),
                check: self.check_key,
                snapshot: snapshot.clone(),
                after,
                // Of a file's steps, those after it are built by now too.
                whole: !self.lacks_wood(index),
                asked: self.asked.clone(),
                finished: self.finished.clone(),
            },
        );
        snapshot
    }

    /// A step as it came out last time. `start` is where it begins in its
    /// file now.
    fn known(&mut self, index: usize, went: &mut StepRun, start: u32) -> Rc<Snapshot> {
        let outcome = &self.cache.outcomes[&self.keys[index]];
        (went.problems, went.leasts) = outcome.from(start);
        if !went.cuts() {
            went.errors = outcome.errors.clone();
        }
        went.warnings = outcome.warnings.clone();
        went.seat = outcome.seat;
        went.starts_above = outcome.starts_above;
        went.against = outcome.against.clone();
        went.cut_loose = outcome.cut_loose.clone();
        went.feed_minutes = outcome.feeding.map(|f| f.minutes);
        went.air_minutes = outcome.feeding.map(|f| f.air);
        let snapshot = outcome.snapshot.clone();
        self.asked = outcome.asked.clone();
        self.finished = outcome.finished.clone();
        // By the part: on an edge a part with no map there has none.
        for a in &went.against {
            if let Some(k) = self.checked.iter().position(|(id, ..)| *id == a.model).filter(|&k| k < self.last_held.len()) {
                self.last_held[k] = a.held;
            }
        }
        self.last_snapshot = snapshot.clone();
        snapshot
    }

    /// The stock after step `index`, where it is kept though the step is done
    /// anew: for another check, or for a file that is not kept. What the step
    /// cuts hangs on nothing of either.
    fn cut_already(&self, index: usize) -> Option<(Rc<Workpiece>, &Outcome)> {
        let outcome = self.cache.outcomes.get(&self.keys[index])?;
        Some((outcome.after.clone()?, outcome))
    }

    /// The stock over each part checked that `touched` reaches, before an
    /// entry: for [`Pass::check`]. None for the parts it does not reach.
    fn over_parts(&self, touched: Option<Window>) -> Vec<Option<Vec<f32>>> {
        self.checked
            .iter()
            .map(|(_, _, map)| {
                touched
                    .filter(|t| meet(*t, map.window()))
                    .map(|_| against::heights_over(&self.stock.map, map))
            })
            .collect()
    }

    /// The cells the glued-in bodies lie over: what a glue-up or a sawing,
    /// and the settling after it, can change.
    fn bodies_window(&self) -> Option<Window> {
        self.stock.bodies.iter().fold(None, |all: Option<Window>, b| {
            if b.w == 0 || b.h == 0 {
                return all;
            }
            let this = Window { x0: b.x0, y0: b.y0, w: b.w, h: b.h };
            Some(match all {
                None => this,
                Some(a) => {
                    let (x0, y0) = (a.x0.min(this.x0), a.y0.min(this.y0));
                    let (x1, y1) = ((a.x0 + a.w).max(this.x0 + this.w), (a.y0 + a.h).max(this.y0 + this.h));
                    Window { x0, y0, w: x1 - x0, h: y1 - y0 }
                }
            })
        })
    }

    /// After an entry that may have changed the cells `touched`: what the
    /// stock holds over each part, and what a cutting entry took of it, from
    /// the stock over each part as [`Pass::over_parts`] gave it before,
    /// marked beside the stock as its kind of step's. Where a cell is no
    /// longer cut into, its mark is cleared. A step tied to the model, or a
    /// facing, that took of a part says so among its warnings. A part the entry did not
    /// reach is as it was after the entry before. An entry done by hand,
    /// `cutting` false, takes nothing of a part and marks nothing.
    fn check(&mut self, went: &mut StepRun, before: &[Option<Vec<f32>>], cutting: bool, touched: Option<Window>) {
        self.changed = false;
        self.touched = touched;
        if self.checked.is_empty() {
            return;
        }
        self.after_no_cut(cutting || touched.is_none());
        let smallest = self.smallest;
        let project = self.project;
        let Some(step) = project.steps.iter().find(|s| s.id == went.step_id) else {
            return;
        };
        let by = By::of(step);
        // Of a step that cuts into a part where a depth typed has it: that
        // it is cut as typed. Said with each part it cuts into.
        let typed_past = || crate::heights::typed_past_said(project, step);
        let windows: Vec<Window> = self.checked.iter().map(|(_, _, map)| map.window()).collect();
        let (asked, sides, now) = (self.asked.clone(), self.sides, self.now);
        let Workpiece { map: stock, cut_by, .. } = &mut self.stock;
        let floor = (cutting && by == By::Faced).then(|| facing_into::floor(went)).flatten();
        let mut against = Vec::with_capacity(self.checked.len());
        for (k, ((model, name, map), before)) in self.checked.iter().zip(before).enumerate() {
            // With an edge up and its map for it not at hand: nothing is said
            // of it here, and it says so at the end (`between::end`).
            if sides.missing(now, k) {
                continue;
            }
            let Some(before) = before else {
                against.push(Against {
                    model: *model,
                    held: self.last_held[k],
                    cut_into: None,
                    round: Default::default(),
                });
                continue;
            };
            self.changed = true;
            // A cell under another part as well is left to be cleared by it.
            let others: Vec<Window> = windows
                .iter()
                .enumerate()
                .filter(|&(j, w)| j != k && meet(*w, map.window()))
                .map(|(_, w)| *w)
                .collect();
            let nx = stock.nx;
            let floors = sides.asked(now, &asked, *model);
            let own = floor.map(|floor| facing_into::as_faced(before, stock, map, &floors, floor));
            let (stood, before) = (before, own.as_ref().unwrap_or(before));
            // After a cut standing on an edge the stock read from a face is up to a cell fuller where
            // that cut shows, and blind to it inside: that cut is held from its edge
            // (`between::edge_maps`), or named as not checked (`between::end`, `notCheckedOn`).
            let (held, took) = against::check_part(stock, map, smallest, &floors, cutting.then_some(before.as_slice()), None, |at, cut, taken| {
                let Some(mark) = cut_by.get_mut(at) else {
                    return;
                };
                if taken && cutting {
                    if *mark != against::CUT_BY_TIED {
                        *mark = by.mark();
                    }
                } else if cut && *mark == 0 && floor.is_some_and(|floor| facing_into::opened_by_it(stood, map, stock, at, floor, smallest)) {
                    // Opened by a facing, not cut by it: what an inlay left beside its plug.
                    *mark = against::CUT_BY_DRAWN;
                } else if !cut {
                    let (ix, iy) = (at % nx, at / nx);
                    let shared = others
                        .iter()
                        .any(|w| ix >= w.x0 && ix < w.x0 + w.w && iy >= w.y0 && iy < w.y0 + w.h);
                    if !shared {
                        *mark = 0;
                    }
                }
            });
            let held = sides.held(now, stock, map, smallest, &floors, held);
            let (held, took) = self.finished.with(sides.lying(now), *model, &went.step_id, stock.cell, held, took);
            let (held, took) = sides.drawn(now, held, took);
            let cut_into = if cutting { took } else { None };
            if let (By::Tied | By::Faced, Some(cut)) = (by, &cut_into) {
                let mut said = cut_into_check(name, cut, &sides.page_said(now));
                if let Some(typed) = typed_past() {
                    said = format!("{said} {typed}");
                }
                if by == By::Faced && !sides.at_a_slant(now) {
                    said += &facing_into::stays_clear(step, went, map, &self.last_snapshot, stock.cell * self.stride as f64);
                }
                went.warnings.push(said);
            }
            self.last_held[k] = held;
            against.push(Against {
                model: *model,
                held,
                cut_into,
                round: Default::default(),
            });
        }
        went.against = against;
    }

    /// Whether the stock as it was taken through step `index` may lack wood
    /// that stands there: where a glue-up up to it could not be done. A step
    /// that cuts and could not be made leaves the wood it was to take, which
    /// the stock shows.
    fn lacks_wood(&self, index: usize) -> bool {
        self.failed
            .iter()
            .any(|&failed| failed <= index && matches!(self.project.steps[failed].task, Task::Glue { .. }))
    }

    /// A step that cuts nothing: a glue-up, the sawing off of a backer, a turn.
    fn by_hand(
        &mut self,
        index: usize,
        step: &Step,
        glued: &[String],
        plugs: &HashMap<&str, Rc<Result<Preview, Vec<String>>>>,
    ) -> (StepRun, Rc<Snapshot>) {
        let mut went = StepRun::of(step, None);
        if index < self.resume {
            let snapshot = self.known(index, &mut went, 0);
            if !went.errors.is_empty() {
                self.failed.push(index);
            }
            return (went, snapshot);
        }
        let project = self.project;
        let refused = crate::turn::unbuilt::by_hand(project, index);
        match &step.task {
            _ if refused.is_some() => went.errors.extend(refused),
            // To the angle the bar is at: nothing is turned, no side begins.
            Task::Turn(_) if crate::axis::stays(project, index) => {}
            // The view of the side now up comes up: see `crate::views`.
            Task::Turn(_) => {
                let lying = crate::turn::lyings(project)[index];
                went.problems.extend(self.stock.turn_to(lying, crate::views::size_of(project), self.stride));
                went.problems.extend(crate::locate::at_turn(project, index, &self.stock));
                let sides = self.sides;
                (self.turned, self.now, self.checked) = (true, sides.stretch(index), sides.list(index));
                self.finished_turned();
            }
            Task::Glue { inlay_id } => {
                let later = project.steps[index..].iter().any(|j| &j.id == inlay_id);
                match glue(
                    project,
                    &mut self.stock,
                    inlay_id,
                    glued.contains(inlay_id),
                    plugs,
                ) {
                    Ok(seat) => {
                        let name = name_of(project, inlay_id);
                        if later {
                            went.warnings.push(format!(
                                "The pocket of \"{name}\" is cut later in the list, so there is nothing to glue into yet. Move this step below it."
                            ));
                        } else if seat.proud > PROUD {
                            went.warnings.push(format!(
                                "It rests {} mm higher than designed: something on the stock holds it up.",
                                num(seat.proud)
                            ));
                        }
                        went.seat = Some(seat);
                    }
                    Err(errors) => went.errors = errors,
                }
            }
            Task::Saw { inlay_id, leave } => {
                let name = name_of(project, inlay_id);
                match glued.iter().position(|id| id == inlay_id) {
                    None => went.errors.push(format!(
                        "\"{name}\" is not glued in when the list gets here, so there is no backer to saw off. Put this step below its glue-up."
                    )),
                    Some(body) => {
                        let over = self.stock.saw(body, *leave as f32);
                        if over <= SLIVER {
                            went.warnings.push(format!(
                                "Nothing of \"{name}\" stands more than {} mm above the surface any more: there is nothing to saw off.",
                                num(*leave)
                            ));
                        }
                    }
                }
            }
            _ => {}
        }
        // What a glue-up or a sawing changes lies under the bodies glued in.
        if !went.errors.is_empty() {
            self.failed.push(index);
        }
        // After a turn every part is seen anew.
        let whole = Window { x0: 0, y0: 0, w: self.stock.map.nx, h: self.stock.map.ny };
        let touched = self.touched_by_hand(index, whole);
        let before = self.over_parts(touched);
        self.check(&mut went, &before, false, touched);
        let snapshot = self.keep(index, &went, 0);
        (went, snapshot)
    }

    /// The file of one part cut from the stock, as it was built last time
    /// or anew. A facing that takes the material above the surface from the
    /// list is given what stands on `on`, the stock as it is when the
    /// facing gets to it, and a pocket that clears only what is left or
    /// [`build::stands_on_the_stock`] that stock itself. `ahead` is the stock
    /// after each entry before it that is cut on `on` alone as yet.
    fn part(
        &mut self,
        index: usize,
        on: Option<&Workpiece>,
        ahead: &[(usize, Rc<Snapshot>)],
    ) -> (Rc<Result<Built, Vec<String>>>, Option<f64>) {
        let step = &self.project.steps[index];
        let listed = matches!(
            step.task,
            Task::Facing {
                above_auto: true,
                ..
            }
        );
        let rest = is_rest(&step.task) || self.stands[index];
        let key = self.build_key(index);
        self.used_builds.insert(key);
        if rest {
            if !self.cache.builds.contains_key(&key) {
                progress::report(Stage::Build, index, self.project.steps.len());
                let map = &on.unwrap_or(&self.stock).map;
                // Of this side's steps alone.
                let shots: Vec<(usize, Rc<Snapshot>)> = (crate::turn::stretch_start(self.project, index)..index)
                    .filter_map(|i| {
                        let cut = ahead.iter().find(|(at, _)| *at == i).map(|(_, shot)| shot);
                        let shot = cut.or_else(|| self.cache.outcomes.get(&self.keys[i]).map(|o| &o.snapshot))?;
                        Some((i, shot.clone()))
                    })
                    .collect();
                let stride = self.stride;
                let cell = map.cell * stride as f64;
                // The stock after the turn that begins the side, if one does,
                // is what its steps cut from: the turn took nothing.
                let taken_by = |over: &[Region], depth: f64| {
                    let tolerance = crate::ops::rest::ON_THE_FLOOR;
                    let deep = (tolerance - depth) as f32;
                    let found = lowered(&shots, cell, over, |before, after| before > deep && after <= deep);
                    found.into_iter().filter(|&i| !matches!(self.project.steps[i].task, Task::Turn(_))).collect()
                };
                let whole = !self.lacks_wood(index);
                // The steps above that could not be made: a thread says them
                // where its holes are not there.
                let side = crate::turn::stretch_start(self.project, index);
                let not_made: Vec<usize> = self.failed.iter().copied().filter(|&at| at >= side).collect();
                let stock = build::OnStock { map, whole, taken_by: Some(&taken_by), not_made: &not_made };
                let built = build::build_listed(self.project, &step.id, Part::Pocket, None, Some(stock), self.parts);
                self.cache.builds.insert(key, Rc::new(built));
            }
            return (self.cache.builds[&key].clone(), None);
        }
        let standing = (listed && index >= self.resume)
            .then(|| build::facing_start(self.project, &step.id))
            .flatten()
            .and_then(|(rect, _)| on.unwrap_or(&self.stock).top_in(rect))
            // A hair over, so that the first pass starts in the air.
            .map(|top| (top.max(0.0) * 100.0).ceil() / 100.0);
        if !self.cache.builds.contains_key(&key) || (listed && index >= self.resume) {
            let built = self.cache.made.file_or_built(self.project, index, key, standing, self.parts);
            self.cache.builds.insert(key, built);
        }
        (self.cache.builds[&key].clone(), standing)
    }

    /// Makes the one file of a run of entries and cuts the stock with it,
    /// entry by entry. Returns the file, and each entry as it went with the
    /// stock after it.
    /// The file of the entries of `run`, and how each of them went. There
    /// is no file when every one of them is suppressed.
    fn cut_run(
        &mut self,
        run: &[usize],
        file: usize,
    ) -> (Option<StockFile>, Vec<(StepRun, Rc<Snapshot>)>) {
        let project = self.project;
        // What is suppressed keeps its place in the list, but not in the file.
        let cutting: Vec<usize> = run
            .iter()
            .copied()
            .filter(|&index| !project.is_suppressed(&project.steps[index]) && project.steps[index].task.cuts())
            .collect();
        let tools_of = |built: &Built| -> HashMap<u32, Tool> {
            built
                .program
                .tools
                .iter()
                .map(|t| (t.number, t.tool.clone()))
                .collect()
        };
        // A step whose file hangs on the stock as the steps before it in
        // this file leave it.
        let listed = |index: usize| {
            matches!(
                project.steps[index].task,
                Task::Facing {
                    above_auto: true,
                    ..
                }
            ) || is_rest(&project.steps[index].task)
                || self.stands[index]
        };
        let resume = self.resume;
        let hang_from = |k: usize| cutting[k..].iter().any(|&later| later >= resume && listed(later));

        // The parts, in order. A facing that takes its height from the
        // stock needs the stock as the parts before it in this file leave
        // it: those are run on a copy, each from its own file, which cuts
        // the same material as its stretch of the joined one.
        let mut ahead: Option<Workpiece> = None;
        // The stock after each of those, thinned, for the pockets and contours that say
        // which steps took away what they count on being gone.
        let mut shots: Vec<(usize, Rc<Snapshot>)> = Vec::new();
        let mut parts: Vec<Rc<Result<Built, Vec<String>>>> = Vec::new();
        let mut starts_above: Vec<Option<f64>> = Vec::new();
        // For each pocket that clears only what is left, the steps above it
        // that could not be made.
        let mut without: Vec<Vec<usize>> = Vec::new();
        for (k, &index) in cutting.iter().enumerate() {
            if hang_from(k) {
                self.turn_ahead(if k == 0 { run[0] } else { cutting[k - 1] + 1 }..index, &mut ahead, &mut shots);
            }
            without.push(if is_rest(&project.steps[index].task) {
                let side = crate::turn::stretch_start(project, index);
                self.failed.iter().copied().filter(|&at| at >= side).collect()
            } else {
                Vec::new()
            });
            let (part, standing) = self.part(index, ahead.as_ref(), &shots);
            if part.is_err() {
                self.failed.push(index);
            }
            let more = hang_from(k + 1);
            let already = (more && index >= self.resume && part.is_ok()).then(|| self.cut_already(index)).flatten();
            if let Some((stock, outcome)) = already {
                shots.push((index, outcome.snapshot.clone()));
                ahead = Some((*stock).clone());
            } else if let (true, true, Ok(built)) = (more, index >= self.resume, part.as_ref()) {
                progress::report(Stage::Ahead, index, project.steps.len());
                let copy = ahead.get_or_insert_with(|| self.stock.clone());
                let (segments, tools) = (&built.interpreted.segments, tools_of(built));
                // What it can have met of the other side's cuts: after a turn only.
                let touched = copy.aside.as_ref().and_then(|_| turning::swept(copy, segments, &tools, crate::axis::turns_between(project, index)));
                let thickness = built.stock.thickness + built.stock.through;
                turning::With { project, index, tools: &tools, thickness, file: Some(&built.interpreted), stride: self.stride, own: Some(built) }.cut_ahead(copy, segments);
                copy.after_cut(touched);
                shots.push((index, Rc::new(copy.snapshot(self.stride, project.base.thickness))));
            }
            parts.push(part);
            starts_above.push(standing);
        }
        drop(ahead);

        let good: Vec<(&str, &Built)> = cutting
            .iter()
            .zip(&parts)
            .filter_map(|(&index, part)| {
                part.as_ref()
                    .as_ref()
                    .ok()
                    .map(|built| (project.steps[index].name.as_str(), built))
            })
            .collect();
        let mut record = StockFile {
            step_ids: cutting
                .iter()
                .map(|&index| project.steps[index].id.clone())
                .collect(),
            built: None,
            complete: good.len() == parts.len(),
            errors: Vec::new(),
            problems: Vec::new(),
        };

        // What each part that could be made cuts the stock with: its
        // stretch of the joined file and the line that begins on, or its
        // own file when they could not be joined.
        let mut stretches: Vec<Stretch> = Vec::new();
        match (!good.is_empty()).then(|| {
            let ids: Vec<&str> = cutting
                .iter()
                .map(|&i| project.steps[i].id.as_str())
                .collect();
            let (at, what) = build::stock_file_label(project, &ids, true);
            let places: Vec<usize> = cutting.iter().zip(&parts).filter(|(_, part)| part.is_ok()).map(|(&i, _)| i).collect();
            build::join_at(project, &good, &places, at, &what)
        }) {
            Some(Ok(mut joined)) => {
                // Written, and wanted no more: the parts keep their own.
                joined.built.program.moves = Vec::new();
                let tools = tools_of(&joined.built);
                for (k, from) in joined.starts.iter().enumerate() {
                    let to = joined.starts.get(k + 1).copied().unwrap_or(u32::MAX);
                    let segments = joined.built.interpreted.segments.of_lines(*from, to);
                    stretches.push((segments, tools.clone(), joined.deep[k], *from));
                }
                record.built = Some(joined.built);
            }
            Some(Err(errors)) => {
                record.errors = errors;
                record.complete = false;
                for (_, built) in &good {
                    stretches.push((
                        built.interpreted.segments.clone(),
                        tools_of(built),
                        built.stock.thickness + built.stock.through,
                        0,
                    ));
                }
            }
            None => {}
        }

        let mut stretches = stretches.into_iter();
        let mut cut: Vec<(StepRun, Rc<Snapshot>)> = Vec::new();
        let mut k = 0;
        for &index in run {
            let step = &project.steps[index];
            if project.is_suppressed(step) {
                let mut went = StepRun::of(step, None);
                went.suppressed = true;
                let snapshot = if index < self.resume {
                    self.known(index, &mut went, 0)
                } else {
                    progress::report(Stage::Step, index, project.steps.len());
                    let before = vec![None; self.checked.len()];
                    self.check(&mut went, &before, false, None);
                    self.keep(index, &went, 0)
                };
                cut.push((went, snapshot));
                continue;
            }
            if !step.task.cuts() {
                cut.push(self.turn_in_the_run(index));
                continue;
            }
            let mut went = StepRun::of(step, Some(file));
            went.part = Some(parts[k].clone());
            went.rest_without = without[k].iter().map(|&i| project.steps[i].id.clone()).collect();
            let stretch = match parts[k].as_ref() {
                Ok(_) => stretches.next(),
                Err(errors) => {
                    went.errors = errors.clone();
                    None
                }
            };
            let file_of = record.built.as_ref().or(parts[k].as_ref().as_ref().ok());
            let stretch = self.at_its_angle(index, stretch, file_of, &mut went);
            if crate::build::counts::in_the_stock(&went) {
                self.in_the_stock.push(index);
            }
            let start = stretch.as_ref().map_or(0, |s| s.3);
            let snapshot = if index < self.resume {
                let snapshot = self.known(index, &mut went, start);
                if let Some((segments, ..)) = stretch {
                    went.segments = segments;
                }
                snapshot
            } else {
                progress::report(Stage::Step, index, project.steps.len());
                let touched = stretch
                    .as_ref()
                    .and_then(|(segments, tools, ..)| turning::swept(&self.stock, segments, tools, crate::axis::turns_between(project, index)));
                let before = self.over_parts(touched);
                let round = self.before_turning(index, stretch.as_ref());
                if let Some((segments, tools, thickness, _)) = stretch {
                    went.starts_above = starts_above[k];
                    if went.starts_above.is_none() {
                        went.warnings
                            .extend(facing_start_warning(project, &self.stock, step));
                    }
                    // The material before the step, where it goes down to the
                    // stock's bottom, or after a turn to the underside: what it
                    // cuts free is looked for only then.
                    let bottom = self.stock.thickness(project.base.thickness);
                    let (material_before, bar_before) = self.before_freeing(&segments, bottom, touched);
                    let already = self.cut_already(index).and_then(|(stock, outcome)| {
                        let (problems, leasts) = outcome.from(start);
                        Some((stock, problems, outcome.feeding?, leasts))
                    });
                    let feeding = match already {
                        Some((stock, problems, feeding, leasts)) => {
                            (went.problems, went.leasts) = (problems, leasts);
                            // All but who cut into a part, which the check says.
                            let cut_by = std::mem::take(&mut self.stock.cut_by);
                            self.stock = Workpiece { cut_by, ..(*stock).clone() };
                            feeding
                        }
                        None => {
                            let (feeding, leasts);
                            let glued = self.stock.before_cut(touched);
                            (went.problems, feeding, leasts) = self.cut_with(index, &segments, &tools, thickness, [file_of, parts[k].as_ref().as_ref().ok()]);
                            went.leasts = crate::stick_out::held(&leasts, &tools);
                            self.stock.after_cut(touched);
                            went.problems.extend(self.stock.glued_reached(&segments, &tools, glued));
                            self.cache.cuts += 1;
                            feeding
                        }
                    };
                    went.feed_minutes = Some(feeding.minutes);
                    went.air_minutes = Some(feeding.air);
                    if !without[k].is_empty() {
                        let names: Vec<&str> = without[k].iter().map(|&i| project.steps[i].name.as_str()).collect();
                        went.warnings.push(rest_without_warning(&names));
                    }
                    went.warnings.extend(air_warning(project, index, feeding));
                    self.freed_on_the_bar(index, bar_before, &mut went);
                    if let Some(material_before) = material_before {
                        let map = &self.stock.map;
                        let (freed, found) = sim::cut_free_found(&material_before, &map.material(bottom), map.nx, map.cell, map.start);
                        // Which of the pieces are parts checked: those that
                        // hold most of a part's cells.
                        let parts: Vec<sim::OfParts> = freed
                            .iter()
                            .map(|piece| {
                                let mut of = sim::OfParts::default();
                                let Some(found) = &found else {
                                    return of;
                                };
                                for (id, name, part) in self.checked {
                                    match piece_of_part(&found.of, found.of[piece.first], map.nx, map.cell, part) {
                                        Some(true) => {
                                            let [x, y] = piece.middle();
                                            went.cut_loose.push(Loose {
                                                model: *id,
                                                at: self.sides.point(self.now, [rounded2(x), rounded2(y)]),
                                                area: rounded2(piece.area),
                                            });
                                            of.whole.push(*name);
                                        }
                                        Some(false) => of.pieces_of.push(*name),
                                        None => {}
                                    }
                                }
                                of
                            })
                            .collect();
                        went.warnings.extend(sim::cut_free_check_naming(&freed, &parts));
                    }
                    self.after_finishing(index, &mut went, &segments, &tools);
                    went.segments = segments;
                    // Cut: what it asks of the parts, from what it cut.
                    self.ask(index, &before);
                    self.ask_round(index, round.as_deref());
                }
                self.check(&mut went, &before, round.is_none(), touched);
                self.after_turning(index, &mut went, round, file_of);
                self.keep(index, &went, start)
            };
            record.problems.extend(went.problems.iter().cloned());
            cut.push((went, snapshot));
            k += 1;
        }
        // How far its bits stick out, with what each step's stretch asked of
        // the holder: a bit no seating works for is a problem of the step
        // whose move asks the most of it, and so of the file.
        if let Some(built) = &mut record.built {
            let held: Vec<crate::stick_out::Held> = cut.iter().flat_map(|(went, _)| went.leasts.iter().cloned()).collect();
            for problem in crate::stick_out::settle(built, &held) {
                let by = cut.iter_mut().find(|(went, _)| {
                    went.leasts.iter().any(|l| l.line == problem.line)
                });
                if let Some((went, _)) = by {
                    went.problems.push(problem.clone());
                }
                record.problems.push(problem);
            }
        }
        ((!cutting.is_empty()).then_some(record), cut)
    }
}

/// For a facing that takes the material above the surface from the list: the
/// height its file is to start at, as it stands on the stock when the list
/// gets to it. Takes the stock through the list for it, going on from what
/// `cache` holds. `None` for any other step.
pub fn starts_above(project: &Project, step_id: &str, cache: &mut Cache) -> Option<f64> {
    starts_above_given(project, step_id, cache, &Parts::none())
}

/// As [`starts_above`], with the placed parts at hand, as [`timeline_given`]
/// takes them: a pocket down to the part above the facing cuts what it cuts
/// only with its part.
pub fn starts_above_given(project: &Project, step_id: &str, cache: &mut Cache, parts: &Parts) -> Option<f64> {
    let step = project.steps.iter().find(|s| s.id == step_id)?;
    if !matches!(
        step.task,
        Task::Facing {
            above_auto: true,
            ..
        }
    ) {
        return None;
    }
    let timeline = timeline_given(project, cache, None, parts).ok()?;
    timeline
        .steps
        .iter()
        .find(|went| went.step_id == step_id)?
        .starts_above
}

/// For a pocket that clears only what is left, or another step that
/// [`build::stands_on_the_stock`]: its file as the list makes it, on the
/// stock as it stands when the list gets to it, which is the file its part
/// of the stock's file is. Takes the stock through the list
/// for it, going on from what `cache` holds. One that is suppressed has no
/// file in the list: it is built by itself, on a stock that is not known,
/// which for what is left clears the whole of its shapes and says so. `None` for any other step.
pub fn listed_part(project: &Project, step_id: &str, cache: &mut Cache) -> Option<Result<Built, Vec<String>>> {
    listed_part_given(project, step_id, cache, &Parts::none())
}

/// As [`listed_part`], with the placed parts at hand, as [`timeline_given`]
/// takes them.
pub fn listed_part_given(
    project: &Project,
    step_id: &str,
    cache: &mut Cache,
    parts: &Parts,
) -> Option<Result<Built, Vec<String>>> {
    let step = project.steps.iter().find(|s| s.id == step_id)?;
    if !is_rest(&step.task) && !build::stands_on_the_stock(project, step) {
        return None;
    }
    let timeline = match timeline_given(project, cache, None, parts) {
        Ok(timeline) => timeline,
        Err(reasons) => return Some(Err(reasons)),
    };
    let part = timeline
        .steps
        .iter()
        .find(|went| went.step_id == step_id)
        .and_then(|went| went.part.clone());
    Some(match part {
        Some(part) => (*part).clone(),
        None => build::build_given(project, step_id, Part::Pocket, None, None, parts),
    })
}

/// The steps of `shots`, each with the stock after it, thinned to blocks of
/// `cell` mm, on its own grid, that lowered the stock somewhere in `over`, from
/// a height to another that `counts`. The stock begins at its surface. The
/// shots are of one lie, on one grid: cell by cell they are the same places.
fn lowered(
    shots: &[(usize, Rc<Snapshot>)],
    cell: f64,
    over: &[Region],
    counts: impl Fn(f32, f32) -> bool,
) -> Vec<usize> {
    let Some((nx, ny, start)) = shots.first().map(|(_, shot)| (shot.nx, shot.ny, shot.start)) else {
        return Vec::new();
    };
    debug_assert!(shots.iter().all(|(_, shot)| (shot.nx, shot.start) == (nx, start)), "the shots of more than one lie");
    // The blocks whose middles lie in it. Its regions may overlap.
    let blocks = over
        .iter()
        .map(|region| Cells::on(cell, start, [nx, ny], std::slice::from_ref(region)))
        .reduce(|all, its| all.either(&its));
    let at: Vec<usize> =
        blocks.iter().flat_map(Cells::spans).flat_map(|(iy, from, to)| iy * nx + from..iy * nx + to).collect();
    let mut stood: Vec<f32> = vec![0.0; at.len()];
    let mut found = Vec::new();
    for (index, shot) in shots {
        let mut any = false;
        for (stood, &block) in stood.iter_mut().zip(&at) {
            let stands = shot.heights[block];
            any |= counts(*stood, stands);
            *stood = stands;
        }
        if any {
            found.push(*index);
        }
    }
    found
}

/// The wood before a step, for the page: see [`wood_before`]. All depths mm
/// below the stock's surface, larger is deeper.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WoodBefore {
    /// Over each shape the step holds.
    pub shapes: BTreeMap<u32, build::Wood>,
    /// Of a pocket on a part's outline: over each level of the outline, by
    /// its shape id and the level's key.
    pub levels: BTreeMap<u32, BTreeMap<String, build::Wood>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<WoodLine>,
    /// The names of the steps whose cuts lowered the wood over the shapes, in
    /// the list's order.
    pub after: Vec<String>,
}

/// The wood along a line across the stock.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WoodLine {
    /// How long the line is, mm.
    pub length: f64,
    /// How deep the wood stands at even places from its first point to its
    /// last. Where there is none, cut right through or past the stock's
    /// edge, the stock's thickness.
    pub wood: Vec<f64>,
}

/// The wood is looked at along a line at no more places than this.
const MOST_ALONG: usize = 600;

/// The wood as it stands before step `step_id`, a pocket, a contour or a
/// drilling tied to the model: over and beside its shapes and levels
/// ([`build::Wood`]), and along `line` where one is given. After a turn, of
/// the material as it lies at the step. None for any other step, for one the
/// lie refuses, and where the stock cannot be worked out.
///
/// Where `cache` holds the stock before the step, as it does of the last steps
/// of a list that was taken through and of the step asked of last, nothing is
/// built or cut. Else the steps before it are, going on from what `cache`
/// holds, and what they came to is kept in it: the list taken through
/// afterwards, checked or not, builds and cuts none of them again.
pub fn wood_before(
    project: &Project,
    step_id: &str,
    line: Option<[Point; 2]>,
    cache: &mut Cache,
    parts: &Parts,
) -> Option<WoodBefore> {
    let index = project.steps.iter().position(|s| s.id == step_id)?;
    let step = &project.steps[index];
    step.from_model.as_ref()?;
    if !matches!(step.task, Task::Pocket { .. } | Task::Contour { .. } | Task::Drill { .. }) {
        return None;
    }
    let lying = lying::Lying::of(project, index)?;
    let grid = Grid::of(project)?;
    let stock = from_angle::stock_at(project, index, cache, parts)?;
    let keys = keys_of(project, parts).keys;
    let whole = index == 0 || cache.outcomes.get(&keys[index - 1]).is_some_and(|last| last.whole);
    if !lying.is_of(&stock) {
        return None;
    }
    let found = build::wood_over(&lying.project, &lying.project.steps[index], &stock.map, whole)?;
    // The list's, whatever the lie: what its snapshots are thinned by.
    let stride = grid.nx.max(grid.ny).div_ceil(DISPLAY_CELLS).max(1);
    // Of this side's steps alone, from the turn that began it: what stood
    // lowered then is the turn's, which took nothing and is not named.
    let shots: Vec<(usize, Rc<Snapshot>)> = (lying.start..index)
        .filter_map(|i| Some((i, cache.outcomes.get(&keys[i])?.snapshot.clone())))
        .collect();
    let least = crate::ops::rest::ON_THE_FLOOR as f32;
    let after = lowered(&shots, grid.cell * stride as f64, &found.regions, |before, after| {
        before > after + least
    });
    Some(WoodBefore {
        shapes: found.shapes,
        levels: found.levels,
        line: line.map(|ends| wood_along(&stock.map, lying.line(ends), stock.thickness(project.base.thickness))),
        after: after
            .into_iter()
            .filter(|&i| !matches!(project.steps[i].task, Task::Turn(_)))
            .map(|i| project.steps[i].name.clone())
            .collect(),
    })
}

/// The wood of `map`, in a stock `thickness` thick, along the line from
/// `from` to `to`.
fn wood_along(map: &HeightMap, [from, to]: [Point; 2], thickness: f64) -> WoodLine {
    let length = crate::geom::distance(from, to);
    let places = ((length / map.cell).ceil().max(1.0) as usize).min(MOST_ALONG);
    let wood = (0..=places)
        .map(|k| {
            let t = k as f64 / places as f64;
            let [x, y] = [from[0] + t * (to[0] - from[0]), from[1] + t * (to[1] - from[1])];
            // On the stock or the grid, past the grid's edge, the nearest cell.
            let on_edge = |v: f64, s: f64, n: usize| if v >= s.min(0.0) && v <= s + n as f64 * map.cell { v.max(s).min(s + (n as f64 - 0.5) * map.cell) } else { v };
            let top = map.sample(on_edge(x, map.start[0], map.nx), on_edge(y, map.start[1], map.ny));
            let deep = top.map_or(thickness, |top| (-f64::from(top)).min(thickness));
            (deep * 1000.0).round() / 1000.0 + 0.0
        })
        .collect();
    WoodLine { length: (length * 1000.0).round() / 1000.0, wood }
}

/// For a facing: what there is to say when more material stands where it cuts
/// than it starts above.
fn facing_start_warning(project: &Project, stock: &Workpiece, step: &Step) -> Option<String> {
    let (rect, above) = build::facing_start(project, &step.id)?;
    // A facing that starts below the surface starts there, whatever `above` says.
    let start = match &step.task {
        Task::Facing { start_depth, .. } if *start_depth > 0.0 => -start_depth,
        _ => above,
    };
    let top = stock.top_in(rect)?;
    let level = |z: f64| {
        if z < 0.0 {
            format!("{} mm below", num(-z))
        } else {
            format!("{} mm above", num(z))
        }
    };
    (top > start + PROUD).then(|| {
        format!(
            "The material stands {} the surface where this facing cuts, but its first pass starts {} it: the tool would go {} mm into the material at once.",
            level(top),
            level(start),
            num(top - start)
        )
    })
}

fn name_of<'a>(project: &'a Project, step_id: &str) -> &'a str {
    project
        .steps
        .iter()
        .find(|j| j.id == step_id)
        .map_or("?", |j| j.name.as_str())
}

/// Glues the plug or the inserts of an inlay onto the stock as it is.
fn glue(
    project: &Project,
    stock: &mut Workpiece,
    inlay_id: &str,
    done: bool,
    plugs: &HashMap<&str, Rc<Result<Preview, Vec<String>>>>,
) -> Result<Seat, Vec<String>> {
    let step: &Step = project
        .steps
        .iter()
        .find(|j| j.id == inlay_id)
        .ok_or_else(|| vec!["The inlay it glues in no longer exists.".to_string()])?;
    if done {
        return Err(vec![format!(
            "\"{}\" is glued in already, further up the list.",
            step.name
        )]);
    }
    if stock.bodies.len() >= u8::MAX as usize {
        return Err(vec!["There are too many glue-ups in the list.".to_string()]);
    }
    let not_an_inlay = || {
        vec![format!(
            "\"{}\" is not an inlay: it has nothing to glue in.",
            step.name
        )]
    };
    let plug = plugs
        .get(inlay_id)
        .ok_or_else(not_an_inlay)?
        .as_ref()
        .as_ref()
        .map_err(|errors| -> Vec<String> {
            errors
                .iter()
                .map(|e| format!("{}: {e}", step.name))
                .collect()
        })?;
    // Its pocket may be cut into a surface below the stock's.
    let start = step.task.inlay_start();
    match &step.task {
        Task::Vcarve {
            engagement_depth, ..
        } => seat_plug(stock, plug, -engagement_depth - start),
        Task::Flat {
            insert_style: InsertStyle::Backer,
            pocket_depth,
            ..
        } => seat_plug(stock, plug, -pocket_depth - start),
        Task::Flat { pocket_depth, .. } => seat_inserts(stock, &plug.built, -pocket_depth - start),
        _ => Err(not_an_inlay()),
    }
}

/// Turns a simulated plug over and lowers it onto the stock until it
/// touches. Its blank's back is then the surface there.
fn seat_plug(stock: &mut Workpiece, plug: &Preview, intended: f64) -> Result<Seat, Vec<String>> {
    let off = || vec!["The plug does not lie over the stock at all.".to_string()];
    let PlugFrame { mirror_x, offset_y } = plug.built.frame.ok_or_else(|| {
        vec!["Internal error: the plug has no position on the stock.".to_string()]
    })?;
    let board = plug.built.stock;
    // A plug cut out of a larger board is only what lies inside the cut.
    let [px0, py0, px1, py1] = plug
        .built
        .piece
        .unwrap_or([0.0, 0.0, board.width, board.height]);
    let (x0, y0, w, h) = stock
        .window([
            mirror_x - px1,
            py0 + offset_y,
            mirror_x - px0,
            py1 + offset_y,
        ])
        .ok_or_else(off)?;

    // The plug's cut surface over each cell, in the plug's own terms: 0 at
    // its face, negative where it was cut. NaN where it has no material.
    let mut over = vec![f32::NAN; w * h];
    let mut seat = f64::NEG_INFINITY;
    for j in 0..h {
        for i in 0..w {
            let [x, y] = stock.map.centre(x0 + i, y0 + j);
            let (px, py) = (mirror_x - x, y - offset_y);
            if px < px0 || px > px1 || py < py0 || py > py1 {
                continue;
            }
            let Some(cut) = plug.map.interpolate(px, py) else {
                continue;
            };
            // Cut right through: there is no material here.
            if cut <= -board.thickness + SLIVER as f64 {
                continue;
            }
            over[j * w + i] = cut as f32;
            seat = seat.max(stock.map.at(x0 + i, y0 + j) as f64 + cut);
        }
    }
    if !seat.is_finite() {
        return Err(off());
    }
    // Turned over, a point cut to height `cut` sits at seat - cut.
    let top = (seat + board.thickness) as f32;
    let under: Vec<f32> = over.iter().map(|cut| seat as f32 - cut).collect();
    stock.glue(x0, y0, w, under, &vec![top; w * h]);
    Ok(Seat {
        height: seat,
        proud: seat - intended,
        above: seat + board.thickness,
    })
}

/// Puts loose inserts into the stock where they were drawn, each the way up
/// it was cut, or turned over where it was cut mirrored, resting on the
/// highest material under it. Each stands as a plain block of its outline.
fn seat_inserts(
    stock: &mut Workpiece,
    inserts: &Built,
    intended: f64,
) -> Result<Seat, Vec<String>> {
    let off = || vec!["The inserts do not lie over the stock at all.".to_string()];
    // Cut the way up they go in, or mirrored and turned over.
    let on_stock: Box<dyn Fn(&Point) -> Point> = match (inserts.origin, inserts.frame) {
        (Some([ox, oy]), _) => Box::new(move |p| [p[0] + ox, p[1] + oy]),
        (None, Some(PlugFrame { mirror_x, offset_y })) => {
            Box::new(move |p| [mirror_x - p[0], p[1] + offset_y])
        }
        (None, None) => {
            return Err(vec![
                "Internal error: the inserts have no position on the stock.".to_string(),
            ])
        }
    };
    let thickness = inserts.stock.thickness;
    // Turning a piece over turns its rings round: the union turns them back.
    let pieces: Vec<Region> = inserts
        .pocket
        .iter()
        .flat_map(|r| {
            union(&[Region::with_holes(
                r.outer.iter().map(&on_stock).collect(),
                r.holes
                    .iter()
                    .map(|ring| ring.iter().map(&on_stock).collect())
                    .collect(),
            )])
        })
        .collect();
    let mut all = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for p in pieces.iter().flat_map(|r| r.outer.iter()) {
        all = [
            all[0].min(p[0]),
            all[1].min(p[1]),
            all[2].max(p[0]),
            all[3].max(p[1]),
        ];
    }
    let (x0, y0, w, h) = stock.window(all).ok_or_else(off)?;

    let mut under = vec![f32::NAN; w * h];
    let mut top = vec![f32::NAN; w * h];
    let mut highest = f64::NEG_INFINITY;
    for piece in &pieces {
        let mut cells: Vec<usize> = Vec::new();
        let mut seat = f32::NEG_INFINITY;
        for j in 0..h {
            let row = Row::of(piece, stock.map.centre(x0, y0 + j)[1]);
            for i in 0..w {
                if row.contains(stock.map.centre(x0 + i, y0 + j)[0]) {
                    cells.push(j * w + i);
                    seat = seat.max(stock.map.at(x0 + i, y0 + j));
                }
            }
        }
        for k in cells {
            under[k] = seat;
            top[k] = seat + thickness as f32;
        }
        highest = highest.max(seat as f64);
    }
    if !highest.is_finite() {
        return Err(off());
    }
    stock.glue(x0, y0, w, under, &top);
    Ok(Seat {
        height: highest,
        proud: highest - intended,
        above: highest + thickness,
    })
}

/// A piece cut free is a whole part where it holds this share or more of
/// the part's cells farther than [`PART_EDGE`] from its edge: a cut beside
/// the part, a kerf that grazes its side, takes cells along that edge,
/// which are not counted, and a speck the share leaves room for. A strip of
/// waste still joined to the part is the piece's all the same. Then the
/// part is cut loose.
pub const PART_WHOLE: f64 = 0.99;

/// The band along a part's edge, mm, that a piece cut free may lack and still
/// be the whole part: what a kerf a little off the outline takes.
pub const PART_EDGE: f64 = 0.5;

/// A piece cut free that is no whole part is a piece of the part where it
/// holds this share or more of the cells that hold the part: less is a
/// sliver taken off its edge. The slug of a window holds none of them.
pub const PART_PIECE: f64 = 0.05;

/// Of the piece `label` of the pieces `of`, over a grid `nx` cells wide of
/// cells `cell` mm, and the part of `map`: Some(true) where it is the whole
/// part (see [`PART_WHOLE`]), Some(false) where it is a piece of it
/// ([`PART_PIECE`]), None where it is neither.
fn piece_of_part(of: &[u32], label: u32, nx: usize, cell: f64, map: &ModelMap) -> Option<bool> {
    let against::Window { w, h, .. } = map.window();
    let on: Vec<bool> = map.cells().map(|(_, _, c)| c.top.is_some()).collect();
    // How far along its row and its column, in cells, each cell of the part
    // is from the part's edge, the nearer of both ways.
    let mut far = vec![u32::MAX; w * h];
    let mut runs = |count: usize, len: usize, at: &dyn Fn(usize, usize) -> usize| {
        for line in 0..count {
            let mut run = 0u32;
            for k in 0..len {
                let i = at(line, k);
                run = if on[i] { run + 1 } else { 0 };
                far[i] = far[i].min(run);
            }
            run = 0;
            for k in (0..len).rev() {
                let i = at(line, k);
                run = if on[i] { run + 1 } else { 0 };
                far[i] = far[i].min(run);
            }
        }
    };
    runs(h, w, &|j, i| j * w + i);
    runs(w, h, &|i, j| j * w + i);
    let edge = (PART_EDGE / cell).ceil() as u32;
    let (mut cells, mut inside, mut inner, mut inner_inside) = (0usize, 0usize, 0usize, 0usize);
    for (k, (ix, iy, _)) in map.cells().enumerate() {
        if !on[k] {
            continue;
        }
        let here = of.get(iy * nx + ix) == Some(&label);
        cells += 1;
        inside += here as usize;
        if far[k] > edge {
            inner += 1;
            inner_inside += here as usize;
        }
    }
    if cells == 0 {
        return None;
    }
    let whole = if inner > 0 {
        inner_inside as f64 >= PART_WHOLE * inner as f64
    } else {
        inside as f64 >= PART_WHOLE * cells as f64
    };
    if whole {
        Some(true)
    } else {
        (inside as f64 >= PART_PIECE * cells as f64).then_some(false)
    }
}

fn rounded2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0 + 0.0
}

/// What a step tied to the model, or a facing, says when it cuts into a part: the part,
/// how deep at most, to a hundredth, where, to a tenth, and over how much:
/// whole square millimetres from 10 up, a tenth below, and "less than 0.1"
/// below that. `page` follows the place ([`between::Sides::page_said`]).
fn cut_into_check(name: &str, cut: &Found, page: &str) -> String {
    let decimals = |v: f64, n: i32| {
        // From the ten-thousandths the numbers are handed on in, so that 1.925 is 1.93.
        let scale = 10f64.powi(n);
        let v = ((v * 1e4).round() / 1e4 * scale).round() / scale + 0.0;
        let s = format!("{v:.*}", n as usize);
        if s.contains('.') {
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            s
        }
    };
    let area = if cut.area >= 10.0 {
        format!("about {} mm²", decimals(cut.area, 0))
    } else if cut.area >= 0.1 {
        format!("about {} mm²", decimals(cut.area, 1))
    } else {
        "less than 0.1 mm²".to_string()
    };
    format!(
        "Cuts into the part \"{name}\": up to {} mm deep, the deepest at X {} Y {} mm{page}, over {area}.",
        decimals(cut.most, 2),
        decimals(cut.at[0], 1),
        decimals(cut.at[1], 1),
    )
}

fn num(v: f64) -> String {
    let s = format!("{:.2}", v);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::build::tests::{backer_project, project, short_and_long, vcarve_project};
    use crate::project::{DesignRegion, PassDirection, Pattern, Side};
    use crate::tools::Material;

    mod sheet;

    fn step(id: &str, task: Task) -> Step {
        Step {
            id: id.into(),
            name: id.into(),
            material: Material::HARDWOOD,
            region_ids: vec![],
            color: None,
            setup: None,
            cut_out_tool_id: None,
            row_profiles: Default::default(),
            cut_overrides: Default::default(),
            suppressed: false,
            task,
            from_model: None,
        }
    }

    fn glue_up() -> Step {
        step(
            "glue",
            Task::Glue {
                inlay_id: "j".into(),
            },
        )
    }

    /// A facing over the inlay's shapes and `margin` around them, from
    /// `above` the surface down to it.
    fn trim(above: f64, margin: f64) -> Step {
        Step {
            region_ids: vec![0, 1],
            ..step(
                "trim",
                Task::Facing {
                    start_depth: 0.0,
                    above,
                    above_auto: false,
                    depth: 0.0,
                    margin,
                    margin_auto: false,
                    stop: crate::project::FacingStop::Edge,
                    stop_past: 0.0,
                    pattern: Pattern::Raster,
                    direction: PassDirection::Longer,
                    tool_id: Some("t-endmill".into()),
                },
            )
        }
    }

    /// The snapshot's cell at a point of the stock: height and owner.
    fn at(t: &Timeline, snapshot: usize, x: f64, y: f64) -> (f32, u8) {
        let (ix, iy) = ((x / t.cell) as usize, (y / t.cell) as usize);
        let s = &t.snapshots[snapshot];
        (s.heights[iy * t.nx + ix], s.owners[iy * t.nx + ix])
    }

    #[test]
    fn a_plug_on_a_backer_is_glued_in_and_faced_flush() {
        let mut p = backer_project();
        // 4 mm board in a 2 mm pocket: the backer's back is 2 mm above the surface.
        p.steps.push(glue_up());
        p.steps.push(trim(2.0, 8.0));
        p.validate().unwrap();
        let t = timeline(&p).unwrap();
        assert_eq!(t.steps.len(), 3);
        assert_eq!(t.snapshots.len(), 4);
        assert_eq!(t.glued, vec!["j".to_string()]);
        for s in &t.steps {
            assert!(s.errors.is_empty(), "{:?}", s.errors);
            assert!(s.problems.is_empty(), "{:?}", s.problems);
        }

        // Fresh, then the pocket: 2 mm deep inside the rectangle, in the stock's own material.
        assert_eq!(at(&t, 0, 20.0, 15.0), (0.0, 0));
        assert_eq!(at(&t, 1, 20.0, 15.0), (-2.0, 0));
        assert_eq!(at(&t, 1, 2.0, 2.0), (0.0, 0));

        // Glued in: the plug sits at its depth, and its backer is the
        // surface over the shapes and the margin around them.
        let seat = t.steps[1].seat.unwrap();
        assert!(seat.proud.abs() < 0.02, "{seat:?}");
        assert!((seat.above - 2.0).abs() < 0.02, "{seat:?}");
        assert!(t.steps[1].warnings.is_empty(), "{:?}", t.steps[1].warnings);
        for (x, y) in [(20.0, 15.0), (2.0, 2.0), (37.5, 30.0)] {
            let (z, owner) = at(&t, 2, x, y);
            assert!(
                (z - 2.0).abs() < 0.02 && owner == 1,
                "({x}, {y}): {z} {owner}"
            );
        }

        // Faced off: flat at the surface, the plug's material showing inside
        // the shapes and the stock's own around them.
        for (x, y, owner) in [
            (20.0, 15.0, 1),
            (43.5, 30.0, 1),
            (2.0, 2.0, 0),
            (37.5, 30.0, 0),
        ] {
            let (z, is) = at(&t, 3, x, y);
            assert!(z.abs() < 0.02, "({x}, {y}): {z}");
            assert_eq!(is, owner, "({x}, {y})");
        }
    }

    #[test]
    fn a_v_carved_plug_seats_in_its_pocket() {
        let mut p = vcarve_project(true);
        p.steps.push(glue_up());
        // 8 mm blank, 2 mm in: 6 mm stands above the surface.
        p.steps.push(trim(6.0, 6.0));
        let t = timeline(&p).unwrap();
        for s in &t.steps {
            assert!(s.errors.is_empty(), "{:?}", s.errors);
        }
        let seat = t.steps[1].seat.unwrap();
        assert!(seat.proud > -0.02 && seat.proud < PROUD, "{seat:?}");
        assert!((seat.above - 6.0).abs() < PROUD, "{seat:?}");
        assert!(t.steps[1].warnings.is_empty(), "{:?}", t.steps[1].warnings);
        let (z, owner) = at(&t, 2, 20.0, 15.0);
        assert!((z as f64 - seat.above).abs() < 1e-3 && owner == 1);
        // Trimmed: the middle of the rectangle is the plug's material, at the surface.
        let (z, owner) = at(&t, 3, 20.0, 15.0);
        assert!(z.abs() < 0.02 && owner == 1, "{z} {owner}");
        assert_eq!(at(&t, 3, 2.0, 2.0).1, 0);
    }

    #[test]
    fn a_plug_seats_in_a_pocket_cut_into_a_lower_surface() {
        let mut p = vcarve_project(true);
        p.base.thickness = 12.0;
        if let Task::Vcarve { start_depth, .. } = &mut p.steps[0].task {
            *start_depth = 3.0;
        }
        // The whole stock faced 3 mm down first.
        p.steps.insert(0, lowered(3.0));
        p.steps.push(glue_up());
        // Trimmed with the height from the list, down to the lower surface.
        let mut flush = trim(0.0, 6.0);
        if let Task::Facing {
            above_auto, depth, ..
        } = &mut flush.task
        {
            *above_auto = true;
            *depth = 3.0;
        }
        p.steps.push(flush);
        p.validate().unwrap();

        // 8 mm blank, 2 mm in, 3 mm down: 3 mm stands above the surface.
        assert_eq!(
            crate::build::facing_start(&p, "trim").map(|(_, above)| above),
            Some(3.0)
        );
        let t = timeline(&p).unwrap();
        for s in &t.steps {
            assert!(s.errors.is_empty(), "{:?}", s.errors);
            assert!(s.problems.is_empty(), "{:?}", s.problems);
        }
        let seat = t.steps[2].seat.unwrap();
        assert!(seat.proud > -0.02 && seat.proud < PROUD, "{seat:?}");
        assert!((seat.above - 3.0).abs() < PROUD, "{seat:?}");
        // Trimmed: the plug's material at the lower surface, the stock's around it.
        let (z, owner) = at(&t, 4, 20.0, 15.0);
        assert!((z + 3.0).abs() < 0.02 && owner == 1, "{z} {owner}");
        let (z, owner) = at(&t, 4, 37.5, 30.0);
        assert!((z + 3.0).abs() < 0.02 && owner == 0, "{z} {owner}");
    }

    /// The whole stock faced `depth` down.
    fn lowered(depth: f64) -> Step {
        let mut down = trim(0.0, 0.0);
        down.id = "down".into();
        down.region_ids = vec![];
        if let Task::Facing { depth: d, .. } = &mut down.task {
            *d = depth;
        }
        down
    }

    #[test]
    fn plugs_and_inserts_seat_in_pockets_cut_into_a_lower_surface() {
        for backer in [false, true] {
            let mut p = if backer { backer_project() } else { project() };
            p.base.thickness = 12.0;
            if let Task::Flat { start_depth, .. } = &mut p.steps[0].task {
                *start_depth = 1.0;
            }
            p.steps.insert(0, lowered(1.0));
            p.steps.push(glue_up());
            let t = timeline(&p).unwrap();
            for s in &t.steps {
                assert!(s.errors.is_empty(), "{backer}: {:?}", s.errors);
                assert!(s.problems.is_empty(), "{backer}: {:?}", s.problems);
            }
            // A 4 mm board on the floor of a 2 mm pocket 1 mm down: its top
            // stands 1 mm above the stock's surface.
            let seat = t.steps[2].seat.unwrap();
            assert!(seat.proud.abs() < 0.02, "{backer}: {seat:?}");
            assert!((seat.above - 1.0).abs() < 0.02, "{backer}: {seat:?}");
            let (z, owner) = at(&t, 3, 20.0, 15.0);
            assert!(
                (z - 1.0).abs() < 0.02 && owner == 1,
                "{backer}: {z} {owner}"
            );
        }
    }

    #[test]
    fn a_facing_that_starts_below_the_surface_says_when_material_stands_higher() {
        let mut p = vcarve_project(true);
        p.base.thickness = 12.0;
        p.steps.push(glue_up());
        // 6 mm of plug stands above the surface; the facing starts 1 mm below it.
        let mut low = trim(0.0, 6.0);
        if let Task::Facing {
            start_depth, depth, ..
        } = &mut low.task
        {
            *start_depth = 1.0;
            *depth = 2.0;
        }
        p.steps.push(low);
        let t = timeline(&p).unwrap();
        let warnings = t.steps[2].warnings.join(" | ");
        assert!(
            warnings.contains("starts 1 mm below it") && warnings.contains("into the material at once"),
            "{warnings}"
        );
        // It takes nothing off what stands above it, for the steps after it.
        let mut after = trim(0.0, 6.0);
        after.id = "after".into();
        if let Task::Facing { above_auto, .. } = &mut after.task {
            *above_auto = true;
        }
        p.steps.push(after);
        assert_eq!(
            crate::build::facing_start(&p, "after").map(|(_, above)| above),
            Some(6.0)
        );
    }

    #[test]
    fn loose_inserts_stand_in_their_pockets() {
        let mut p = project();
        p.steps.push(glue_up());
        let t = timeline(&p).unwrap();
        assert!(t.steps[1].errors.is_empty(), "{:?}", t.steps[1].errors);
        let seat = t.steps[1].seat.unwrap();
        // A 4 mm insert on the floor of a 2 mm pocket.
        assert!(
            seat.proud.abs() < 1e-3 && (seat.above - 2.0).abs() < 1e-3,
            "{seat:?}"
        );
        let (z, owner) = at(&t, 2, 20.0, 15.0);
        assert!((z - 2.0).abs() < 1e-3 && owner == 1, "{z} {owner}");
        let (z, owner) = at(&t, 2, 43.5, 30.0);
        assert!((z - 2.0).abs() < 1e-3 && owner == 1, "{z} {owner}");
        // Between the two shapes, and outside them, nothing was put down.
        assert_eq!(at(&t, 2, 37.5, 30.0), (0.0, 0));
        assert_eq!(at(&t, 2, 52.0, 30.0), (0.0, 0));
    }

    #[test]
    fn inserts_cut_mirrored_by_a_longer_end_mill_stand_where_they_were_drawn() {
        let mut p = short_and_long();
        p.steps.push(glue_up());
        let t = timeline(&p).unwrap();
        assert!(t.steps[1].errors.is_empty(), "{:?}", t.steps[1].errors);
        let seat = t.steps[1].seat.unwrap();
        assert!(
            seat.proud.abs() < 1e-3 && (seat.above - 2.0).abs() < 1e-3,
            "{seat:?}"
        );
        // The rectangle and the L's upright, on the side they were drawn.
        for (x, y) in [(20.0, 15.0), (43.5, 30.0)] {
            let (z, owner) = at(&t, 2, x, y);
            assert!(
                (z - 2.0).abs() < 1e-3 && owner == 1,
                "({x}, {y}): {z} {owner}"
            );
        }
        assert_eq!(at(&t, 2, 37.5, 30.0), (0.0, 0));
        assert_eq!(at(&t, 2, 52.0, 30.0), (0.0, 0));
    }

    #[test]
    fn a_glue_up_out_of_place_says_so_and_a_cut_into_the_plug_is_a_problem() {
        // Glued before its pocket is cut: the plug lies on the surface.
        let mut p = backer_project();
        p.steps.insert(0, glue_up());
        let t = timeline(&p).unwrap();
        let seat = t.steps[0].seat.unwrap();
        assert!((seat.proud - 2.0).abs() < 0.02, "{seat:?}");
        assert!(t.steps[0].warnings[0].contains("later in the list"));
        // The pocket's file then travels as if the surface were clear, and
        // cuts into the plug on its way.
        assert!(t.steps[1]
            .problems
            .iter()
            .any(|p| p.message.contains("rapid move goes through")));

        // Glued in twice.
        let mut p = backer_project();
        p.steps.push(glue_up());
        p.steps.push(Step {
            id: "again".into(),
            ..glue_up()
        });
        let t = timeline(&p).unwrap();
        assert!(t.steps[2].errors[0].contains("glued in already"));
        assert_eq!(t.snapshots[2], t.snapshots[3]);

        // An inlay that cannot be built stops its glue-up, not the list.
        let mut p = backer_project();
        p.steps.push(glue_up());
        p.tools.clear();
        let t = timeline(&p).unwrap();
        assert!(!t.steps[0].errors.is_empty() && !t.steps[1].errors.is_empty());
        assert_eq!(t.snapshots[0], t.snapshots[2]);
    }

    #[test]
    fn the_lines_between_glue_ups_are_one_file_each() {
        let mut p = backer_project();
        // A plain pocket in the same run as the inlay's own, then the glue-up, then the trim.
        p.steps.push(Step {
            region_ids: vec![1],
            ..step(
                "extra",
                Task::Pocket {
                    start_depth: 0.0,
                    depth: 1.0,
                    pattern: Pattern::Offset,
                    direction: PassDirection::Longer,
                    clearing_tool_ids: vec!["t-endmill".into()],
                    rest: false,
                },
            )
        });
        if let Task::Flat { .. } = &p.steps[0].task {
            p.steps[0].region_ids = vec![0];
        }
        p.steps.push(glue_up());
        p.steps.push(Step {
            region_ids: vec![0],
            ..trim(2.0, 8.0)
        });
        assert_eq!(file_numbers(&p), vec![Some(1), Some(1), None, Some(2)]);
        let t = timeline(&p).unwrap();
        assert_eq!(t.files.len(), 2);
        // The inlay's plug comes with them: the one file that is not cut from the stock.
        assert_eq!(t.parts.len(), 1);
        assert_eq!(t.parts[0].step_id, "j");
        let plug = t.parts[0].built.as_ref().unwrap();
        assert!(plug.part == Part::Plug && t.parts[0].problems.is_empty());
        assert_eq!(plug.file_name, "Test-board-01-Flat-inlay-1-plug.cnc");
        // Every file is named the same from the Files tab as from its own step.
        let own = |id: &str, part: Part| build::build(&p, id, part).unwrap().file_name;
        assert_eq!(plug.file_name, own("j", Part::Plug));
        // Moved down the list, the inlay's plug kept from before takes its new number.
        {
            let mut cache = Cache::default();
            timeline_with(&p, &mut cache, Some(&Maps::default())).unwrap();
            let mut moved = p.clone();
            let j = moved.steps.remove(0);
            moved.steps.insert(1, j);
            let again = timeline_with(&moved, &mut cache, Some(&Maps::default())).unwrap();
            let plug = again.parts[0].built.as_ref().unwrap();
            assert_eq!(plug.file_name, "Test-board-02-Flat-inlay-1-plug.cnc");
            assert_eq!(
                plug.file_name,
                build::build(&moved, "j", Part::Plug).unwrap().file_name
            );
        }
        assert_eq!(
            t.files[0].step_ids,
            vec!["j".to_string(), "extra".to_string()]
        );
        assert_eq!(t.files[1].step_ids, vec!["trim".to_string()]);
        let steps: Vec<Option<usize>> = t.steps.iter().map(|s| s.file).collect();
        assert_eq!(steps, vec![Some(0), Some(0), None, Some(1)]);
        for file in &t.files {
            assert!(file.complete && file.errors.is_empty() && file.problems.is_empty());
        }

        // The first file names its parts where they begin, and is run in two
        // stretches: the stock after the first has the first pocket only.
        let first = t.files[0].built.as_ref().unwrap();
        assert_eq!(first.file_name, "Test-board-01-stock.cnc");
        assert_eq!(
            t.files[1].built.as_ref().unwrap().file_name,
            "Test-board-04-trim.cnc"
        );
        // A stretch of one entry is that entry's file, named as in its own panel.
        assert_eq!(
            t.files[1].built.as_ref().unwrap().file_name,
            build::build(&p, "trim", Part::Pocket).unwrap().file_name
        );
        assert!(first.gcode.contains("\n(Step 1: Flat inlay 1)\n"));
        assert!(first.gcode.contains("\n(Step 2: extra)\n"));
        // One tool for both: it is loaded once.
        assert_eq!(first.stats.tool_changes, 1);

        // Picked entries make a file of their own. All of a stretch is the
        // file the timeline has; one alone is named after itself.
        let ids = |ids: &[&str]| ids.iter().map(|id| id.to_string()).collect::<Vec<_>>();
        let mut cache = Cache::default();
        let whole = export(&p, &ids(&["extra", "j"]), &mut cache).unwrap();
        assert_eq!(whole.gcode, first.gcode);
        assert_eq!(whole.file_name, first.file_name);
        let one = export(&p, &ids(&["extra"]), &mut cache).unwrap();
        assert_eq!(one.file_name, "Test-board-02-extra.cnc");
        assert_eq!(one.file_name, own("extra", Part::Pocket));
        let pocket = export(&p, &ids(&["j"]), &mut cache).unwrap();
        assert_eq!(pocket.file_name, "Test-board-01-Flat-inlay-1-pocket.cnc");
        assert_eq!(pocket.file_name, own("j", Part::Pocket));
        assert!(one.gcode.contains("\n(Step 1: extra)\n"));
        assert!(!one.gcode.contains("Flat inlay 1)"));
        // Across the glue-up there is no one file, and none for the glue-up.
        assert!(export(&p, &ids(&["j", "trim"]), &mut cache).unwrap_err()[0]
            .contains("cannot be one file"));
        assert!(export(&p, &ids(&["glue"]), &mut cache).is_err());
        assert!(export(&p, &[], &mut cache).is_err());
        assert_eq!(at(&t, 1, 20.0, 15.0), (-2.0, 0));
        assert_eq!(at(&t, 1, 43.5, 30.0), (0.0, 0));
        assert_eq!(at(&t, 2, 43.5, 30.0), (-1.0, 0));
        // Every cutting line of the file is in one stretch or the other.
        let lines = |i: usize| -> (u32, u32) {
            let s = &t.steps[i].segments;
            (s.first().unwrap().line, s.last().unwrap().line)
        };
        assert!(lines(0).1 < lines(1).0);
        assert_eq!(
            t.steps[0].segments.len() + t.steps[1].segments.len(),
            first.interpreted.segments.len()
        );

        // Without a glue-up there is one file, numbered all the same.
        p.steps.retain(|j| j.id != "glue" && j.id != "trim");
        let t = timeline(&p).unwrap();
        assert_eq!(t.files.len(), 1);
        assert_eq!(
            t.files[0].built.as_ref().unwrap().file_name,
            "Test-board-01-stock.cnc"
        );

        // A line that cannot be made leaves its file incomplete; the rest is still shown.
        if let Task::Pocket {
            clearing_tool_ids, ..
        } = &mut p.steps[1].task
        {
            clearing_tool_ids.clear();
        }
        let t = timeline(&p).unwrap();
        assert!(!t.files[0].complete && t.files[0].built.is_some());
        assert!(!t.steps[1].errors.is_empty());
        assert_eq!(at(&t, 2, 20.0, 15.0), (-2.0, 0));
    }

    #[test]
    fn a_suppressed_step_keeps_its_place_but_cuts_nothing() {
        let mut p = backer_project();
        p.steps.push(Step {
            region_ids: vec![1],
            ..step(
                "extra",
                Task::Pocket {
                    start_depth: 0.0,
                    depth: 1.0,
                    pattern: Pattern::Offset,
                    direction: PassDirection::Longer,
                    clearing_tool_ids: vec!["t-endmill".into()],
                    rest: false,
                },
            )
        });
        if let Task::Flat { .. } = &p.steps[0].task {
            p.steps[0].region_ids = vec![0];
        }
        p.steps.push(glue_up());
        p.steps.push(Step {
            region_ids: vec![0],
            ..trim(2.0, 8.0)
        });
        let ids = |ids: &[&str]| ids.iter().map(|id| id.to_string()).collect::<Vec<_>>();

        // A plain pocket left out: it has no file, the stock is as the inlay
        // left it, and the files keep the names they had.
        p.steps[1].suppressed = true;
        assert_eq!(file_numbers(&p), vec![Some(1), None, None, Some(2)]);
        let t = timeline(&p).unwrap();
        assert_eq!(t.steps.len(), 4);
        assert_eq!(t.snapshots.len(), 5);
        assert!(t.steps[1].suppressed && t.steps[1].file.is_none());
        assert!(t.steps[1].segments.is_empty() && t.steps[1].part.is_none());
        assert_eq!(t.snapshots[2], t.snapshots[1]);
        assert_eq!(at(&t, 2, 43.5, 30.0), (0.0, 0));
        assert_eq!(t.files.len(), 2);
        assert_eq!(t.files[0].step_ids, ids(&["j"]));
        assert!(t.files[0].complete);
        assert_eq!(
            t.files[1].built.as_ref().unwrap().file_name,
            "Test-board-04-trim.cnc"
        );
        let mut cache = Cache::default();
        assert!(export(&p, &ids(&["extra"]), &mut cache).unwrap_err()[0].contains("suppressed"));
        // Picked with the rest of its stretch, it is left out of the file,
        // which has the inlay's pocket alone and its name.
        let rest = export(&p, &ids(&["j", "extra"]), &mut cache).unwrap();
        assert_eq!(rest.file_name, "Test-board-01-Flat-inlay-1-pocket.cnc");
        assert_eq!(rest.file_name, t.files[0].built.as_ref().unwrap().file_name);
        assert!(!rest.gcode.contains("extra)"));

        // The inlay left out: no pocket, no plug, and its glue-up goes with
        // it, so the facing is in the same file as the pocket before it.
        p.steps[1].suppressed = false;
        p.steps[0].suppressed = true;
        assert!(p.is_suppressed(&p.steps[2]) && !p.steps[2].suppressed);
        assert_eq!(file_numbers(&p), vec![None, Some(1), None, Some(1)]);
        let t = timeline(&p).unwrap();
        assert!(t.parts.is_empty() && t.glued.is_empty());
        assert!(t.steps[2].suppressed && t.steps[2].errors.is_empty());
        assert_eq!(t.files.len(), 1);
        assert_eq!(t.files[0].step_ids, ids(&["extra", "trim"]));
        assert_eq!(at(&t, 1, 20.0, 15.0), (0.0, 0));

        // Everything that was there comes back as it was.
        p.steps[0].suppressed = false;
        let mut cache = Cache::default();
        let before = timeline_with(&p, &mut cache, Some(&Maps::default())).unwrap();
        p.steps[3].suppressed = true;
        let without = timeline_with(&p, &mut cache, Some(&Maps::default())).unwrap();
        assert_eq!(cache.redone, 1);
        assert_eq!(without.files.len(), 1);
        p.steps[3].suppressed = false;
        assert_eq!(timeline_with(&p, &mut cache, Some(&Maps::default())).unwrap(), before);
    }

    #[test]
    fn a_facing_takes_its_height_from_the_list() {
        let auto = |p: &mut Project| {
            let mut step = trim(0.0, 8.0);
            if let Task::Facing { above_auto, .. } = &mut step.task {
                *above_auto = true;
            }
            p.steps.push(step);
        };
        // After the glue-up: the 2 mm the backer stands above the surface.
        let mut p = backer_project();
        p.steps.push(glue_up());
        auto(&mut p);
        p.validate().unwrap();
        let (rect, above) = build::facing_start(&p, "trim").unwrap();
        assert_eq!(rect, [-3.0, -3.0, 63.0, 43.0]);
        assert!((above - 2.0).abs() < 1e-9);
        let t = timeline(&p).unwrap();
        assert!(t.steps[2].errors.is_empty(), "{:?}", t.steps[2].errors);
        assert!(t.steps[2].warnings.is_empty(), "{:?}", t.steps[2].warnings);
        assert!(t.steps[2].problems.is_empty(), "{:?}", t.steps[2].problems);
        let (z, owner) = at(&t, 3, 20.0, 15.0);
        assert!(z.abs() < 0.02 && owner == 1, "{z} {owner}");

        // A second facing over it finds it flush already, and has nothing to do.
        let mut again = p.clone();
        let mut second = again.steps[2].clone();
        second.id = "second".into();
        again.steps.push(second);
        assert_eq!(build::facing_start(&again, "second").unwrap().1, 0.0);
        let reasons = build::build(&again, "second", Part::Pocket).unwrap_err();
        assert!(
            reasons[0].contains("nothing glued in stands above"),
            "{reasons:?}"
        );

        // Before the glue-up nothing stands there.
        let mut p = backer_project();
        auto(&mut p);
        p.steps.push(glue_up());
        assert_eq!(build::facing_start(&p, "trim").unwrap().1, 0.0);

        // A height given by hand that is too low is found on the stock itself.
        let mut p = backer_project();
        p.steps.push(glue_up());
        p.steps.push(trim(0.5, 8.0));
        let t = timeline(&p).unwrap();
        assert!(
            t.steps[2].warnings[0].contains("1.5 mm into the material at once"),
            "{:?}",
            t.steps[2].warnings
        );
    }

    /// A facing as `trim`, its tool stopping as asked.
    fn trim_stopping(above: f64, margin: f64, stop: crate::project::FacingStop, past: f64) -> Step {
        let mut step = trim(above, margin);
        if let Task::Facing { stop: s, stop_past, .. } = &mut step.task {
            *s = stop;
            *stop_past = past;
        }
        step
    }

    /// The tester's and reviewer's case: a facing inside its area over a
    /// plug's blank leaves the blank in its corners and beyond it. Reasoned
    /// about without the stock, a later facing that takes its height from the
    /// list starts no lower than that material; on the stock it starts on it.
    #[test]
    fn a_facing_inside_lowers_nothing_that_a_later_one_from_the_list_starts_below() {
        use crate::project::FacingStop;
        let mut p = backer_project();
        p.steps.push(glue_up());
        // The shapes' rectangle alone, 5..55 by 5..35: the blank reaches 8 mm beyond it.
        p.steps.push(trim_stopping(2.0, 0.0, FacingStop::Inside, 0.0));
        let mut after = listed_trim(8.0);
        after.id = "after".into();
        p.steps.push(after);
        p.validate().unwrap();
        let (_, listed) = build::facing_start(&p, "after").unwrap();
        let t = timeline(&p).unwrap();
        // What stands where the later facing cuts once the inside one is done.
        let mut left = f32::NEG_INFINITY;
        for (x, y) in [(2.0, 2.0), (5.15, 5.15), (30.0, 37.0), (58.0, 20.0)] {
            left = left.max(at(&t, 3, x, y).0);
        }
        assert!((left - 2.0).abs() < 0.02, "{left}");
        assert!(listed >= left as f64 - 0.02, "starts {listed} below the material left, {left}");
        // On the stock, it starts on that material, and says nothing of starting in it.
        let went = &t.steps[3];
        assert!((went.starts_above.unwrap() - 2.0).abs() < 0.02, "{:?}", went.starts_above);
        assert!(went.warnings.iter().all(|w| !w.contains("into the material")), "{:?}", went.warnings);
        assert!(went.errors.is_empty() && went.problems.is_empty(), "{went:?}");
        // On the edge, the trim takes the blank down where it cuts, as before.
        let mut edge = p.clone();
        edge.steps[2] = trim_stopping(2.0, 0.0, FacingStop::Edge, 0.0);
        assert_eq!(build::facing_start(&edge, "after").unwrap().1, 0.0);
    }

    /// Inside and past the edge go through the list: what stands after them,
    /// a facing typed in too low after one inside, a facing that takes its
    /// margin from the inlay, and a pocket in a faced floor.
    #[test]
    fn facings_that_stop_inside_and_past_the_edge_go_through_the_list() {
        use crate::project::FacingStop;
        let r = 3.175 / 2.0;
        for (stop, past) in [(FacingStop::Inside, 0.0), (FacingStop::Past, 1.0)] {
            let mut p = backer_project();
            p.steps.push(glue_up());
            p.steps.push(trim_stopping(2.0, 0.0, stop, past));
            p.validate().unwrap();
            let t = timeline(&p).unwrap();
            for s in &t.steps {
                assert!(s.errors.is_empty() && s.problems.is_empty(), "{stop:?}: {s:?}");
            }
            // Faced in the area, the blank standing beyond its reach.
            assert!(at(&t, 3, 30.0, 20.0).0.abs() < 0.02);
            assert!((at(&t, 3, 2.0, 20.0).0 - 2.0).abs() < 0.02, "{stop:?}");
            let (edge_x, corner) = (at(&t, 3, 4.5, 20.0).0, at(&t, 3, 5.15, 5.15).0);
            match stop {
                // Nothing beyond the area, and the corners left.
                FacingStop::Inside => {
                    assert!((edge_x - 2.0).abs() < 0.02 && (corner - 2.0).abs() < 0.02, "{edge_x} {corner}")
                }
                // Up to 1 + r beyond it, the corners cut.
                _ => {
                    assert!(edge_x.abs() < 0.02 && corner.abs() < 0.02, "{edge_x} {corner}");
                    assert!(at(&t, 3, 5.0 - 1.0 - r + 0.3, 20.0).0.abs() < 0.02);
                }
            }
            // A facing typed in to start at the surface after it starts in
            // the material left: said, not hidden.
            let mut low = p.clone();
            let mut second = trim(0.0, 8.0);
            second.id = "second".into();
            if let Task::Facing { depth, .. } = &mut second.task {
                *depth = 0.2;
            }
            low.steps.push(second);
            let t = timeline(&low).unwrap();
            assert!(
                t.steps[3].warnings.iter().any(|w| w.contains("2 mm above the surface where this facing cuts")),
                "{stop:?}: {:?}",
                t.steps[3].warnings
            );
        }

        // The margin taken from the inlay, 8 mm, with the tool past the
        // edge: the list reads the blank grown by how far it goes past.
        let mut p = backer_project();
        p.steps.push(glue_up());
        let mut follows = trim_stopping(2.0, 1.0, FacingStop::Past, 1.5);
        if let Task::Facing { margin_auto, .. } = &mut follows.task {
            *margin_auto = true;
        }
        p.steps.push(follows);
        p.validate().unwrap();
        assert_eq!(build::facing_start(&p, "trim").unwrap().0, [-4.5, -4.5, 64.5, 44.5]);
        let t = timeline(&p).unwrap();
        assert!(t.steps[2].errors.is_empty() && t.steps[2].problems.is_empty(), "{:?}", t.steps[2]);

        // A pocket in the floor of a facing of the whole stock, 1 mm deep:
        // the material above it is gone where it cuts, inside or past.
        for (stop, past) in [(FacingStop::Inside, 0.0), (FacingStop::Past, 2.0), (FacingStop::Edge, 0.0)] {
            let mut p = project();
            let mut face = trim_stopping(0.0, 0.0, stop, past);
            face.region_ids = vec![];
            if let Task::Facing { depth, .. } = &mut face.task {
                *depth = 1.0;
            }
            let mut pocket = step(
                "pocket",
                Task::Pocket {
                    depth: 2.0,
                    start_depth: 1.0,
                    pattern: Pattern::Offset,
                    direction: PassDirection::Longer,
                    clearing_tool_ids: vec!["t-endmill".into()],
                    rest: false,
                },
            );
            pocket.region_ids = vec![0];
            p.steps = vec![face, pocket];
            let t = timeline(&p).unwrap();
            for s in &t.steps {
                assert!(s.errors.is_empty() && s.problems.is_empty(), "{stop:?}: {s:?}");
            }
            assert!((at(&t, 2, 20.0, 15.0).0 + 2.0).abs() < 0.02);
            // Inside, the stock's corners stand; past and on the edge, they are faced.
            let corner = at(&t, 2, 0.1, 0.1).0;
            if stop == FacingStop::Inside {
                assert!(corner.abs() < 0.02, "{corner}");
            } else {
                assert!((corner + 1.0).abs() < 0.02, "{stop:?}: {corner}");
            }
        }
    }

    fn saw(leave: f64) -> Step {
        step(
            "saw",
            Task::Saw {
                inlay_id: "j".into(),
                leave,
            },
        )
    }

    fn listed_trim(margin: f64) -> Step {
        let mut step = trim(0.0, margin);
        if let Task::Facing { above_auto, .. } = &mut step.task {
            *above_auto = true;
        }
        step
    }

    #[test]
    fn a_backer_is_sawn_off_and_the_rest_faced_flush() {
        let mut p = backer_project();
        p.steps.push(glue_up());
        p.steps.push(saw(0.5));
        p.steps.push(listed_trim(8.0));
        p.validate().unwrap();
        assert_eq!(file_numbers(&p), vec![Some(1), None, None, Some(2)]);
        // By the list, half a millimetre is left for the facing.
        assert!((build::facing_start(&p, "trim").unwrap().1 - 0.5).abs() < 1e-9);
        let t = timeline(&p).unwrap();
        for s in &t.steps {
            assert!(s.errors.is_empty(), "{:?}", s.errors);
            assert!(s.problems.is_empty(), "{:?}", s.problems);
            assert!(s.warnings.is_empty(), "{:?}", s.warnings);
        }
        // Glued in: the backer covers shapes and margin alike, 2 mm up, and
        // stands off the stock around the shapes.
        let glued = &t.snapshots[2];
        let cell = |x: f64, y: f64| (y / t.cell) as usize * t.nx + (x / t.cell) as usize;
        assert_eq!(at(&t, 2, 2.0, 2.0).1, 1);
        assert!(glued.unders[cell(2.0, 2.0)] > 1.0 && glued.floors[cell(2.0, 2.0)] == 0.0);
        assert!(glued.unders[cell(20.0, 15.0)] < -1.9);
        assert!(glued.unders[cell(58.0, 38.0)].is_nan() == (at(&t, 2, 58.0, 38.0).1 == 0));
        // Sawn off: the backer is gone, and the plug stands half a millimetre.
        assert_eq!(at(&t, 3, 2.0, 2.0), (0.0, 0));
        assert_eq!(at(&t, 3, 37.5, 30.0), (0.0, 0));
        let (z, owner) = at(&t, 3, 20.0, 15.0);
        assert!((z - 0.5).abs() < 1e-6 && owner == 1, "{z} {owner}");
        // Faced: flush, from where the stock says the material stands.
        assert!((t.steps[3].starts_above.unwrap() - 0.5).abs() < 0.011);
        let (z, owner) = at(&t, 4, 20.0, 15.0);
        assert!(z.abs() < 0.02 && owner == 1, "{z} {owner}");

        // Sawn before it is glued in, and sawn where nothing stands any more.
        let mut early = backer_project();
        early.steps.push(saw(0.5));
        early.steps.push(glue_up());
        let t = timeline(&early).unwrap();
        assert!(t.steps[1].errors[0].contains("not glued in"));
        assert_eq!(t.snapshots[1], t.snapshots[2]);
        let mut twice = p.clone();
        twice.steps.push(Step {
            id: "again".into(),
            ..saw(0.5)
        });
        let t = timeline(&twice).unwrap();
        assert!(t.steps[4].warnings[0].contains("nothing to saw off"));
    }

    #[test]
    fn a_facing_starts_where_the_material_stands_on_the_stock() {
        // Glued in before its pocket is cut, the plug lies on the surface:
        // 4 mm up, where the inlay's numbers say 2.
        let mut p = backer_project();
        p.steps.insert(0, glue_up());
        p.steps.insert(1, listed_trim(8.0));
        assert!((build::facing_start(&p, "trim").unwrap().1 - 2.0).abs() < 1e-9);
        let t = timeline(&p).unwrap();
        let went = &t.steps[1];
        assert!(went.errors.is_empty(), "{:?}", went.errors);
        assert!((went.starts_above.unwrap() - 4.0).abs() < 0.03, "{went:?}");
        // The file was made for that height: nothing runs into the plug.
        assert!(went.problems.is_empty(), "{:?}", went.problems);
        assert!(went.warnings.is_empty(), "{:?}", went.warnings);
        assert!(at(&t, 2, 20.0, 15.0).0.abs() < 0.02);

        // In one file with a facing before it, it starts where that one left the material.
        let mut p = backer_project();
        p.steps.push(glue_up());
        if let Task::Facing { depth, .. } = &mut p.steps.last_mut().unwrap().task {
            *depth = 0.0;
        }
        let mut rough = trim(2.0, 8.0);
        rough.id = "rough".into();
        if let Task::Facing { depth, .. } = &mut rough.task {
            *depth = -1.0;
        }
        p.steps.push(rough);
        p.steps.push(listed_trim(8.0));
        let t = timeline(&p).unwrap();
        assert_eq!(
            t.files[1].step_ids,
            vec!["rough".to_string(), "trim".to_string()]
        );
        assert!(
            (t.steps[3].starts_above.unwrap() - 1.0).abs() < 0.03,
            "{:?}",
            t.steps[3]
        );
        assert!(t.files[1].problems.is_empty(), "{:?}", t.files[1].problems);
        assert!(at(&t, 4, 20.0, 15.0).0.abs() < 0.02);
    }

    #[test]
    fn a_trim_follows_its_inlays_margin_and_its_own_file_starts_on_the_stock() {
        let mut p = backer_project();
        p.steps.push(glue_up());
        let mut follows = listed_trim(1.0);
        if let Task::Facing { margin_auto, .. } = &mut follows.task {
            *margin_auto = true;
        }
        p.steps.push(follows);
        p.validate().unwrap();
        // The inlay's margin is 8, whatever the facing's own number says.
        assert_eq!(build::facing_margin(&p, &p.steps[2]), 8.0);
        assert_eq!(
            build::facing_start(&p, "trim").unwrap().0,
            [-3.0, -3.0, 63.0, 43.0]
        );
        let mut cache = Cache::default();
        let t = timeline_with(&p, &mut cache, Some(&Maps::default())).unwrap();
        // The whole blank is faced off: nothing of the backer is left at its rim.
        assert_eq!(at(&t, 3, 0.5, 0.5).1, 0);
        assert!(at(&t, 3, 0.5, 0.5).0.abs() < 0.02);

        // The inlay's margin changes: the facing follows, and is done again.
        if let Task::Flat { insert_margin, .. } = &mut p.steps[0].task {
            *insert_margin = 10.0;
        }
        assert_eq!(build::facing_margin(&p, &p.steps[2]), 10.0);
        let t = timeline_with(&p, &mut cache, Some(&Maps::default())).unwrap();
        assert_eq!(cache.redone, 3);
        assert_eq!(t, timeline(&p).unwrap());

        // Shapes of no inlay: its own number.
        let mut alone = p.clone();
        alone.steps[2].region_ids.clear();
        assert_eq!(build::facing_margin(&alone, &alone.steps[2]), 1.0);

        // Its own file starts where its part of the stock's file does: on a
        // plug glued in before its pocket, 4 mm up and not the 2 of the numbers.
        let mut p = backer_project();
        p.steps.insert(0, glue_up());
        p.steps.insert(1, listed_trim(8.0));
        let mut cache = Cache::default();
        let standing = starts_above(&p, "trim", &mut cache).unwrap();
        assert!((standing - 4.0).abs() < 0.03, "{standing}");
        assert_eq!(starts_above(&p, "j", &mut cache), None);
        let own = build::preview_with(&p, "trim", Part::Pocket, Some(standing)).unwrap();
        let top = own
            .built
            .interpreted
            .segments
            .iter()
            .filter(|s| !s.rapid)
            .map(|s| s.from[2].max(s.to[2]))
            .fold(f64::NEG_INFINITY, f64::max);
        assert!(top > 3.0, "the own file cuts no higher than {top}");
    }

    #[test]
    fn only_the_steps_from_the_first_that_changed_are_done_again() {
        let mut p = backer_project();
        p.steps.push(glue_up());
        p.steps.push(listed_trim(8.0));
        let mut cache = Cache::default();
        let first = timeline_with(&p, &mut cache, Some(&Maps::default())).unwrap();
        assert_eq!(cache.redone, 3);
        assert_eq!(first, timeline(&p).unwrap());
        // Nothing changed: nothing is done, and nothing comes out different.
        let again = timeline_with(&p, &mut cache, Some(&Maps::default())).unwrap();
        assert_eq!(cache.redone, 0);
        assert_eq!(again, first);

        // The last step changed: it alone is done again.
        if let Task::Facing { depth, .. } = &mut p.steps[2].task {
            *depth = 0.5;
        }
        let changed = timeline_with(&p, &mut cache, Some(&Maps::default())).unwrap();
        assert_eq!(cache.redone, 1);
        assert_eq!(changed, timeline(&p).unwrap());
        assert_ne!(changed.snapshots[3], first.snapshots[3]);

        // A step added at the end; then the inlay changed, which the glue-up hangs on too.
        p.steps.push(Step {
            region_ids: vec![1],
            ..step(
                "extra",
                Task::Pocket {
                    start_depth: 0.0,
                    depth: 1.0,
                    pattern: Pattern::Offset,
                    direction: PassDirection::Longer,
                    clearing_tool_ids: vec!["t-endmill".into()],
                    rest: false,
                },
            )
        });
        let longer = timeline_with(&p, &mut cache, Some(&Maps::default())).unwrap();
        assert_eq!(cache.redone, 1);
        assert_eq!(longer, timeline(&p).unwrap());
        if let Task::Flat { pocket_depth, .. } = &mut p.steps[0].task {
            *pocket_depth = 1.5;
        }
        let deeper = timeline_with(&p, &mut cache, Some(&Maps::default())).unwrap();
        assert_eq!(cache.redone, 4);
        assert_eq!(deeper, timeline(&p).unwrap());

        // Something that is not a step: everything again.
        p.base.thickness = 20.0;
        timeline_with(&p, &mut cache, Some(&Maps::default())).unwrap();
        assert_eq!(cache.redone, 4);
        // What is kept is for this list only.
        assert_eq!(cache.outcomes.len(), 4);
    }

    #[test]
    fn a_pocket_cut_through_a_plug_ends_in_the_material_under_it() {
        // A second inlay's worth: a plain pocket deeper than the plug goes in.
        let mut p = backer_project();
        p.steps.push(glue_up());
        p.steps.push(trim(2.0, 8.0));
        p.steps.push(Step {
            region_ids: vec![0],
            ..step(
                "deep",
                Task::Pocket {
                    start_depth: 0.0,
                    depth: 3.0,
                    pattern: Pattern::Offset,
                    direction: PassDirection::Longer,
                    clearing_tool_ids: vec!["t-endmill".into()],
                    rest: false,
                },
            )
        });
        let t = timeline(&p).unwrap();
        for s in &t.steps {
            assert!(s.errors.is_empty(), "{:?}", s.errors);
        }
        assert_eq!(at(&t, 4, 20.0, 15.0), (-3.0, 0));
        // The other shape's plug is untouched.
        let (z, owner) = at(&t, 4, 43.5, 30.0);
        assert!(z.abs() < 0.02 && owner == 1);
    }

    #[test]
    fn a_pocket_deeper_than_the_stock_cuts_a_hole_in_it() {
        let mut p = backer_project();
        p.base.thickness = 2.0;
        p.steps = vec![Step {
            region_ids: vec![0],
            ..step(
                "hole",
                Task::Pocket {
                    start_depth: 0.0,
                    depth: 2.5,
                    pattern: Pattern::Offset,
                    direction: PassDirection::Longer,
                    clearing_tool_ids: vec!["t-endmill".into()],
                    rest: false,
                },
            )
        }];
        let t = timeline(&p).unwrap();
        let s = &t.steps[0];
        assert!(s.errors.is_empty(), "{:?}", s.errors);
        assert!(s.problems.is_empty(), "{:?}", s.problems);
        // Down past the bottom of the stock, which it is drawn open at.
        let (z, _) = at(&t, 1, 20.0, 15.0);
        assert!((z + 2.5).abs() < 0.02, "{z}");
    }

    /// A pocket deeper than its end mill's shoulder, on a shank wider than
    /// it cuts, has the shank meet its walls, and the list says so as a
    /// problem of its file; no deeper than the shoulder, nothing. If this
    /// fails, a file whose shank rubs the material is said to be without
    /// problems.
    #[test]
    fn a_shank_wider_than_the_bit_below_the_surface_is_a_problem_of_the_file() {
        let pocket = |depth: f64| {
            let mut p = backer_project();
            p.base.thickness = 10.0;
            let mill = p.tools.iter_mut().find(|t| t.id == "t-endmill").unwrap();
            mill.flute_length = None;
            mill.shoulder_length = Some(3.0);
            mill.shank_diameter = 6.0;
            p.steps = vec![Step {
                region_ids: vec![0],
                ..step(
                    "deep",
                    Task::Pocket {
                        start_depth: 0.0,
                        depth,
                        pattern: Pattern::Offset,
                        direction: PassDirection::Longer,
                        clearing_tool_ids: vec!["t-endmill".into()],
                        rest: false,
                    },
                )
            }];
            timeline(&p).unwrap()
        };
        let said = "the shank, 6 mm wide from 3 mm above the tip, meets material";
        let t = pocket(5.0);
        assert!(t.steps[0].errors.is_empty(), "{:?}", t.steps[0].errors);
        assert!(t.steps[0].problems.iter().any(|p| p.message == said && p.line > 0), "{:?}", t.steps[0].problems);
        let t = pocket(2.5);
        assert!(t.steps[0].problems.is_empty(), "{:?}", t.steps[0].problems);
    }

    /// A contour right through the stock round the shapes `regions`.
    fn through(id: &str, regions: Vec<u32>, side: Side, tabs: bool) -> Step {
        Step {
            region_ids: regions,
            ..step(
                id,
                Task::Contour {
                    tabs_at: Vec::new(),
                    tabs_free: Vec::new(),
                    tabs_by: Default::default(),
                    side,
                    depth: None,
                    start_depth: 0.0,
                    tabs,
                    tool_id: Some("t-endmill".into()),
                },
            )
        }
    }

    /// The test board, 6 mm thick, with these steps and no other. Open
    /// lines are added to its shapes from id 5 up.
    fn board(steps: Vec<Step>, lines: &[Vec<Point>]) -> Project {
        let mut p = project();
        p.base.thickness = 6.0;
        p.steps = steps;
        for (k, line) in lines.iter().enumerate() {
            p.design.as_mut().unwrap().regions.push(DesignRegion {
                open: true,
                id: 5 + k as u32,
                color: None,
                layer: 0,
                outer: line.clone(),
                holes: vec![],
                feature: None,
            });
        }
        p.validate().unwrap();
        p
    }

    /// What each step of the list says it cuts free, if anything.
    fn cut_free_of(t: &Timeline) -> Vec<Option<String>> {
        t.steps
            .iter()
            .map(|s| {
                let said: Vec<&String> =
                    s.warnings.iter().filter(|w| w.contains(" cut free, ")).collect();
                assert!(said.len() <= 1, "{said:?}");
                said.first().map(|w| w.to_string())
            })
            .collect()
    }

    fn near(found: [f64; 4], expected: [f64; 4], said: &str) {
        for (f, e) in found.iter().zip(expected) {
            assert!((f - e).abs() <= 0.2, "{said}: {found:?}, not {expected:?}");
        }
    }

    #[test]
    fn a_contour_through_without_tabs_frees_its_inside_and_with_tabs_nothing() {
        let p = board(vec![through("c", vec![0], Side::Outside, false)], &[]);
        let mut cache = Cache::default();
        let t = timeline_with(&p, &mut cache, Some(&Maps::default())).unwrap();
        let said = cut_free_of(&t)[0].clone().expect("the rectangle is cut free");
        assert!(
            said.starts_with("One piece is cut free, about 30 by 20 mm, with its middle at X 20 Y 15 mm:")
                && said.ends_with("it is loose once cut and can be thrown by the tool."),
            "{said}"
        );
        // A check on the step, and the file is still given.
        assert!(t.steps[0].problems.is_empty(), "{:?}", t.steps[0].problems);
        assert!(t.files[0].complete && t.files[0].built.is_some());
        // Taken through again, it is said as it was, of what is kept.
        let again = timeline_with(&p, &mut cache, Some(&Maps::default())).unwrap();
        assert_eq!(cache.redone, 0);
        assert_eq!(cut_free_of(&again), cut_free_of(&t));
        // What the step's own shapes say to do stays as it was.
        let built = t.steps[0].part.as_deref().unwrap().as_ref().unwrap();
        assert!(
            built.before.iter().any(|b| b.starts_with("Hold what the cut frees down with tape")),
            "{:?}",
            built.before
        );
        assert!(!built.warnings.iter().any(|w| w.contains(" cut free, ")));

        let tabbed = board(vec![through("c", vec![0], Side::Outside, true)], &[]);
        assert_eq!(cut_free_of(&timeline(&tabbed).unwrap()), [None]);
    }

    /// The test board with its rectangle drawn from (5, 5) to (55, 35),
    /// larger than the material round it, and these steps.
    fn large_part(steps: Vec<Step>) -> Project {
        let mut p = board(steps, &[]);
        p.design.as_mut().unwrap().regions[0].outer =
            vec![[5.0, 5.0], [55.0, 5.0], [55.0, 35.0], [5.0, 35.0]];
        p
    }

    #[test]
    fn a_part_larger_than_the_material_round_it_is_what_is_cut_free() {
        let p = large_part(vec![through("c", vec![0], Side::Outside, false)]);
        let said = cut_free_of(&timeline(&p).unwrap())[0].clone().expect("the part is cut free");
        assert!(said.starts_with("One piece is cut free, "), "{said}");
        near(sim::said_size_and_place(&said), [50.0, 30.0, 30.0, 20.0], &said);
        // With a hole, the waste in it as well: the part is still the largest.
        let mut ring = p.clone();
        ring.design.as_mut().unwrap().regions[0].holes =
            vec![vec![[20.0, 15.0], [20.0, 25.0], [40.0, 25.0], [40.0, 15.0]]];
        let said = cut_free_of(&timeline(&ring).unwrap())[0].clone().expect("two pieces");
        assert!(said.starts_with("2 pieces are cut free, the largest about "), "{said}");
        near(sim::said_size_and_place(&said), [50.0, 30.0, 30.0, 20.0], &said);
    }

    #[test]
    fn a_frame_cut_wholly_away_leaves_one_piece_and_nothing_is_said() {
        let mut p = board(vec![through("c", vec![0], Side::Outside, false)], &[]);
        p.design.as_mut().unwrap().regions[0].outer =
            vec![[1.0, 1.0], [59.0, 1.0], [59.0, 39.0], [1.0, 39.0]];
        let t = timeline(&p).unwrap();
        assert!(t.steps[0].errors.is_empty(), "{:?}", t.steps[0].errors);
        assert_eq!(cut_free_of(&t), [None]);
    }

    #[test]
    fn a_cut_into_the_board_beside_a_larger_loose_half_frees_only_what_it_parts() {
        // The board cut in two: the narrower half has less of the edge.
        // Then most of the other half is cut out round a rectangle, which
        // leaves less of it than the loose half.
        let mut p = board(
            vec![through("saw", vec![5], Side::On, false)],
            &[vec![[35.0, -2.0], [35.0, 42.0]]],
        );
        p.steps.push(through("out", vec![2], Side::Outside, false));
        p.design.as_mut().unwrap().regions.push(DesignRegion {
            open: false,
            id: 2,
            color: None,
            layer: 0,
            outer: vec![[5.0, 5.0], [30.0, 5.0], [30.0, 35.0], [5.0, 35.0]],
            holes: vec![],
            feature: None,
        });
        p.validate().unwrap();
        let t = timeline(&p).unwrap();
        let said = cut_free_of(&t);
        let r = 3.175 / 2.0;
        let half = said[0].clone().expect("the narrower half is cut free");
        near(
            sim::said_size_and_place(&half),
            [25.0 - r, 40.0, 60.0 - (25.0 - r) / 2.0, 20.0],
            &half,
        );
        let out = said[1].clone().expect("the rectangle is cut free");
        assert!(out.starts_with("One piece is cut free, "), "{out}");
        near(sim::said_size_and_place(&out), [25.0, 30.0, 17.5, 20.0], &out);
    }

    #[test]
    fn a_board_cut_in_two_leaves_loose_the_part_with_less_of_the_stocks_edge() {
        // Cut round a corner: the strip along the bottom and the right is the
        // smaller part, but has more of the edge.
        let p = board(
            vec![through("saw", vec![5], Side::On, false)],
            &[vec![[-2.0, 5.0], [55.0, 5.0], [55.0, 42.0]]],
        );
        let said = cut_free_of(&timeline(&p).unwrap())[0].clone().expect("a part is cut free");
        let r = 3.175 / 2.0;
        let (w, h) = (55.0 - r, 40.0 - 5.0 - r);
        near(
            sim::said_size_and_place(&said),
            [w, h, w / 2.0, 40.0 - h / 2.0],
            &said,
        );
    }

    #[test]
    fn a_check_kept_from_last_time_is_said_again_when_a_later_step_changed() {
        let pocket = Step {
            region_ids: vec![1],
            ..step(
                "p",
                Task::Pocket {
                    start_depth: 0.0,
                    depth: 1.0,
                    pattern: Pattern::Offset,
                    direction: PassDirection::Longer,
                    clearing_tool_ids: vec!["t-endmill".into()],
                    rest: false,
                },
            )
        };
        let mut p = board(vec![through("c", vec![0], Side::Outside, false), pocket], &[]);
        let mut cache = Cache::default();
        let first = timeline_with(&p, &mut cache, Some(&Maps::default())).unwrap();
        assert!(cut_free_of(&first)[0].is_some());
        if let Task::Pocket { depth, .. } = &mut p.steps[1].task {
            *depth = 2.0;
        }
        let again = timeline_with(&p, &mut cache, Some(&Maps::default())).unwrap();
        assert_eq!(cache.redone, 1);
        assert_eq!(cut_free_of(&again), cut_free_of(&first));
    }

    #[test]
    fn a_suppressed_step_between_two_cuts_leaves_the_piece_to_the_second() {
        let mut left_out = through("left out", vec![1], Side::Outside, false);
        left_out.suppressed = true;
        let p = board(
            vec![
                through("open", vec![5], Side::On, false),
                left_out,
                through("closing", vec![6], Side::On, false),
            ],
            &[
                vec![[8.0, 10.0], [30.0, 10.0], [30.0, 22.0], [8.0, 22.0]],
                vec![[10.0, 6.0], [10.0, 26.0]],
            ],
        );
        let t = timeline(&p).unwrap();
        assert!(t.steps[1].suppressed);
        let said = cut_free_of(&t);
        assert_eq!(&said[..2], [None, None]);
        assert!(said[2].is_some());
    }

    #[test]
    fn the_waste_in_a_hole_of_a_tabbed_contour_is_one_piece() {
        let mut p = board(vec![through("c", vec![0], Side::Outside, true)], &[]);
        p.design.as_mut().unwrap().regions[0].holes =
            vec![vec![[15.0, 10.0], [15.0, 20.0], [25.0, 20.0], [25.0, 10.0]]];
        let t = timeline(&p).unwrap();
        let said = cut_free_of(&t)[0].clone().expect("the waste is cut free");
        assert!(said.starts_with("One piece is cut free, "), "{said}");
        // The hole less the tool's width each side, in its middle.
        let waste = 10.0 - 3.175 * 2.0;
        near(sim::said_size_and_place(&said), [waste, waste, 20.0, 15.0], &said);
    }

    #[test]
    fn two_cuts_that_close_a_loop_between_them_free_a_piece_at_the_second() {
        let p = board(
            vec![
                through("open", vec![5], Side::On, false),
                through("closing", vec![6], Side::On, false),
            ],
            &[
                vec![[8.0, 10.0], [30.0, 10.0], [30.0, 22.0], [8.0, 22.0]],
                vec![[10.0, 6.0], [10.0, 26.0]],
            ],
        );
        let t = timeline(&p).unwrap();
        let said = cut_free_of(&t);
        assert_eq!(said[0], None);
        let second = said[1].clone().expect("the loop is closed by the second");
        let r = 3.175 / 2.0;
        near(
            sim::said_size_and_place(&second),
            [20.0 - 2.0 * r, 12.0 - 2.0 * r, 20.0, 16.0],
            &second,
        );
        // Each alone frees nothing.
        for (k, id) in ["open", "closing"].iter().enumerate() {
            let preview = crate::build::preview(&p, id, Part::Pocket).unwrap();
            assert!(preview.checks.is_empty(), "{k}: {:?}", preview.checks);
        }
    }

    #[test]
    fn a_skin_of_a_tenth_at_the_bottom_joins() {
        let mut skin = through("c", vec![0], Side::Outside, false);
        if let Task::Contour { depth, .. } = &mut skin.task {
            *depth = Some(5.9);
        }
        let t = timeline(&board(vec![skin], &[])).unwrap();
        assert_eq!(cut_free_of(&t), [None]);
    }

    #[test]
    fn a_board_cut_straight_in_two_leaves_loose_the_narrower_half() {
        let p = board(
            vec![through("saw", vec![5], Side::On, false)],
            &[vec![[20.0, -2.0], [20.0, 42.0]]],
        );
        let t = timeline(&p).unwrap();
        let said = cut_free_of(&t)[0].clone().expect("a half is cut free");
        let r = 3.175 / 2.0;
        near(
            sim::said_size_and_place(&said),
            [20.0 - r, 40.0, (20.0 - r) / 2.0, 20.0],
            &said,
        );
    }

    #[test]
    fn a_glued_plug_is_not_a_piece() {
        // A plug on a backer glued into both shapes' pockets and faced off;
        // then the L shape is cut out right through, plug and all.
        let mut p = backer_project();
        p.base.thickness = 6.0;
        p.steps.push(glue_up());
        p.steps.push(trim(2.0, 8.0));
        p.steps.push(through("out", vec![1], Side::Outside, false));
        p.validate().unwrap();
        let t = timeline(&p).unwrap();
        for s in &t.steps {
            assert!(s.errors.is_empty(), "{:?}", s.errors);
        }
        let said = cut_free_of(&t);
        assert_eq!(&said[..3], [None, None, None]);
        // One piece, the L: the plug in the rectangle hangs on the board.
        let out = said[3].clone().expect("the L is cut free");
        assert!(out.starts_with("One piece is cut free, "), "{out}");
        near(sim::said_size_and_place(&out), [15.0, 30.0, 47.5, 20.0], &out);
    }

    #[test]
    fn an_entry_that_cuts_nothing_through_is_not_searched() {
        let pocket = |id: &str, region: u32| Step {
            region_ids: vec![region],
            ..step(
                id,
                Task::Pocket {
                    start_depth: 0.0,
                    depth: 2.0,
                    pattern: Pattern::Offset,
                    direction: PassDirection::Longer,
                    clearing_tool_ids: vec!["t-endmill".into()],
                    rest: false,
                },
            )
        };
        let searches = || sim::SEARCHES.with(|s| s.get());
        let p = board(vec![pocket("a", 0), pocket("b", 1)], &[]);
        let before = searches();
        let t = timeline(&p).unwrap();
        assert_eq!(searches(), before);
        assert_eq!(cut_free_of(&t), [None, None]);
        // One that goes right through is.
        let p = board(vec![pocket("a", 0), through("c", vec![1], Side::Outside, false)], &[]);
        let before = searches();
        timeline(&p).unwrap();
        assert!(searches() > before);
    }

    #[test]
    fn loose_inserts_are_cut_free_of_their_board_and_said_on_their_file() {
        // The flat inlay's inserts, cut out without tabs: the rectangle and the L.
        let t = timeline(&project()).unwrap();
        let checks = &t.parts[0].checks;
        assert_eq!(checks.len(), 1, "{checks:?}");
        assert!(
            checks[0].starts_with("2 pieces are cut free, the largest ")
                && checks[0].contains(" mm on its board: they are loose"),
            "{checks:?}"
        );
        // The pocket cuts nothing free.
        assert_eq!(cut_free_of(&t), [None]);
        // With tabs, they stay on their board.
        let mut tabbed = project();
        if let Task::Flat { tabs, .. } = &mut tabbed.steps[0].task {
            *tabs = true;
        }
        assert_eq!(timeline(&tabbed).unwrap().parts[0].checks, Vec::<String>::new());
    }

    // The check against the model. A block 40 by 30 by 10 with a pocket 20
    // by 14 in its top down to 6, made by hand, placed with its corner at
    // (5, 5) in the test board, 10 thick: its top is the stock's, and the
    // pocket from (15, 13) to (35, 27) has its floor 4 below the surface.

    use crate::model::fixtures::{cap, plate_below, plate_with_pocket};
    use crate::model::Triangle;
    use crate::project::{Feature, FeatureKind, FromModel, Layer, PlacedModel, Up};

    /// A part placed with its corner at `at`, standing on the stock's bottom.
    fn part(id: u32, name: &str, at: [f64; 2]) -> PlacedModel {
        PlacedModel {
            id,
            fingerprint: format!("{id:064x}"),
            name: name.into(),
            body: None,
            up: Up::PlusZ,
            tilt: None,
            scale: 1.0,
            turn: 0.0,
            at,
            lift: 0.0,
            size: [40.0, 30.0, 10.0],
        }
    }

    /// The pocket's shape, `dx` mm to the right of where it is, as a part's
    /// shape: its top the stock's surface, its floor 6 above the bottom.
    fn pocket_shape(id: u32, dx: f64) -> DesignRegion {
        let (x0, x1) = (15.0 + dx, 35.0 + dx);
        DesignRegion {
            open: false,
            id,
            color: None,
            layer: 1,
            outer: vec![[x0, 13.0], [x1, 13.0], [x1, 27.0], [x0, 27.0]],
            holes: vec![],
            feature: Some(Feature {
                model: 1,
                key: format!("area@{id}"),
                kind: FeatureKind::Area,
                top: None,
                floor: 6.0,
                open: None,
                hole: None,
                edge: None,
                lost: false,
                areas: Vec::new(),
            }),
        }
    }

    /// The test board, 10 thick, with the block placed in it, its pocket's
    /// shape (20) and the same 1 mm to the right (21), and these steps.
    pub(crate) fn on_block(steps: Vec<Step>) -> Project {
        let mut p = project();
        p.base.thickness = 10.0;
        p.steps = steps;
        let design = p.design.as_mut().unwrap();
        design.layers = vec![
            Layer {
                id: 0,
                name: "Drawing".into(),
                hidden: false,
                locked: false,
                color: None,
                model: None,
            },
            Layer {
                id: 1,
                name: "block.step".into(),
                hidden: false,
                locked: true,
                color: None,
                model: Some(1),
            },
        ];
        design.models = vec![part(1, "block.step", [5.0, 5.0])];
        design.regions.extend([pocket_shape(20, 0.0), pocket_shape(21, 1.0)]);
        p.validate().unwrap();
        p
    }

    /// A pocket of shape `shape` tied to the model, leaving `leave` above
    /// its floor.
    fn tied_pocket(id: &str, shape: u32, leave: f64) -> Step {
        Step {
            region_ids: vec![shape],
            from_model: Some(FromModel {
                leave,
                ..FromModel::default()
            }),
            ..step(
                id,
                Task::Pocket {
                    start_depth: 0.0,
                    depth: 1.0,
                    pattern: Pattern::Offset,
                    direction: PassDirection::Longer,
                    clearing_tool_ids: vec!["t-endmill".into()],
                    rest: false,
                },
            )
        }
    }

    /// A drawn pocket of shape `shape`, `depth` deep.
    fn drawn_pocket(id: &str, shape: u32, depth: f64) -> Step {
        Step {
            region_ids: vec![shape],
            ..step(
                id,
                Task::Pocket {
                    start_depth: 0.0,
                    depth,
                    pattern: Pattern::Offset,
                    direction: PassDirection::Longer,
                    clearing_tool_ids: vec!["t-endmill".into()],
                    rest: false,
                },
            )
        }
    }

    /// The maps of `parts` of the project, each from its triangles.
    pub(crate) fn maps_of(p: &Project, parts: &[(u32, Vec<Triangle>)]) -> Maps {
        let grid = crate::between::laying::Laying::of(p).unwrap().first();
        let mut maps = Maps::default();
        for (id, triangles) in parts {
            let placed = p.design.as_ref().unwrap().models.iter().find(|m| m.id == *id).unwrap();
            maps.keep(ModelMap::new(triangles, placed, grid, p.base.thickness).unwrap()).unwrap();
        }
        maps
    }

    /// The stock after step `index` of `p`, whole, where `cache` keeps it
    /// from the list taken through last.
    pub(crate) fn stock_after(cache: &Cache, p: &Project, index: usize) -> Option<Rc<Workpiece>> {
        let key = keys_of(p, &Parts::none()).keys[index];
        cache.outcomes.get(&key)?.after.clone()
    }

    /// The block's map, and the list taken through with it.
    fn checked(p: &Project) -> Timeline {
        let t = timeline_with(p, &mut Cache::default(), Some(&maps_of(p, &[(1, plate_with_pocket())]))).unwrap();
        for went in &t.steps {
            assert!(went.errors.is_empty(), "{}: {:?}", went.step_id, went.errors);
            assert!(went.problems.is_empty(), "{}: {:?}", went.step_id, went.problems);
        }
        t
    }

    fn near_at(found: &Found, at: [f64; 2], within: f64) {
        assert!(
            (found.at[0] - at[0]).abs() <= within && (found.at[1] - at[1]).abs() <= within,
            "{found:?} not near {at:?}"
        );
    }

    /// The cut-into checks a step says.
    fn cut_into_said(went: &StepRun) -> Vec<&String> {
        went.warnings.iter().filter(|w| w.starts_with("Cuts into the part ")).collect()
    }

    #[test]
    fn a_block_with_a_pocket_uncut_has_the_pockets_depth_left_over_its_floor() {
        let t = checked(&on_block(vec![]));
        assert_eq!(t.models.len(), 1);
        let block = &t.models[0];
        assert_eq!(block.unchecked, None);
        assert!(block.cells > 0);
        let left = block.end.left.expect("material left over the floor");
        assert!((left.most - 4.0).abs() < 1e-5, "{left:?}");
        // The floor less a cell along each wall, where the walls are of the nine.
        assert!((left.area - 19.9 * 13.9).abs() < 1.0, "{left:?}");
        // Of the cells where it is most, the one nearest their middle.
        near_at(&left, [25.0, 20.0], 0.051);
        assert_eq!(block.end.left_sloped, None);
        assert_eq!(block.end.cut_into, None);
        // The fresh stock's snapshot: material left over the pocket, on a level face.
        let fresh = &t.snapshots[0];
        let (ix, iy) = ((25.0 / t.cell) as usize, (20.0 / t.cell) as usize);
        let k = iy * t.nx + ix;
        assert!((fresh.against[k] - 4.0).abs() < 1e-5, "{}", fresh.against[k]);
        assert_eq!(fresh.against_kinds[k], against::THIN_ON_PART);
        // Off the part: nothing.
        let off = ((55.0 / t.cell) as usize) + ((38.0 / t.cell) as usize) * t.nx;
        assert!(fresh.against[off].is_nan());
        assert_eq!(fresh.against_kinds[off], 0);
    }

    #[test]
    fn a_tied_pocket_leaves_nothing_but_the_corners_a_round_bit_leaves() {
        let t = checked(&on_block(vec![tied_pocket("tied", 20, 0.0)]));
        assert!(t.steps[0].tied);
        assert!(cut_into_said(&t.steps[0]).is_empty(), "{:?}", t.steps[0].warnings);
        let end = t.models[0].end;
        assert_eq!(end.cut_into, None);
        let corners = end.left.expect("material in the corners");
        assert!((corners.most - 4.0).abs() < 1e-5, "{corners:?}");
        // Four corners of a 3.175 mm bit: some 2.2 mm² at most.
        assert!(corners.area > 0.1 && corners.area < 2.5, "{corners:?}");
        let corner = [[15.0, 13.0], [35.0, 13.0], [15.0, 27.0], [35.0, 27.0]]
            .into_iter()
            .any(|c| (corners.at[0] - c[0]).abs() < 1.6 && (corners.at[1] - c[1]).abs() < 1.6);
        assert!(corner, "{corners:?}");
        assert_eq!(t.steps[0].against[0].held, end);
        assert_eq!(t.steps[0].against[0].cut_into, None);
    }

    #[test]
    fn a_pocket_a_millimetre_off_cuts_into_one_wall_and_leaves_material_along_the_other() {
        let t = checked(&on_block(vec![tied_pocket("off", 21, 0.0)]));
        let went = &t.steps[0];
        let cut = went.against[0].cut_into.expect("cut into the right wall");
        assert!((cut.most - 4.0).abs() < 1e-4, "{cut:?}");
        assert!(cut.at[0] > 35.0 && cut.at[0] < 36.0, "{cut:?}");
        // The wall's metre less what a cell's slack and the corners take.
        assert!(cut.area > 0.85 * 14.0 && cut.area < 14.5, "{cut:?}");
        let end = t.models[0].end;
        assert_eq!(end.cut_into, Some(cut));
        let left = end.left.expect("material left along the left wall");
        assert!((left.most - 4.0).abs() < 1e-5);
        assert!(left.at[0] > 15.0 && left.at[0] < 16.0, "{left:?}");
        assert!(left.area > 0.85 * 14.0 && left.area < 14.5, "{left:?}");
        // The tied step has the check, in words.
        let said = cut_into_said(went);
        assert_eq!(said.len(), 1, "{:?}", went.warnings);
        assert!(
            said[0].starts_with("Cuts into the part \"block.step\": up to 4 mm deep, the deepest at X 35.")
                && said[0].contains(" mm², ") == false
                && said[0].ends_with(" mm²."),
            "{}",
            said[0]
        );
        let worst = t.models[0].tied.as_ref().expect("the worst by a tied step");
        assert_eq!((worst.found, worst.step_id.as_str()), (cut, "off"));
        assert_eq!(t.models[0].drawn, None);
        // In the snapshot, a cut into the part by a tied step.
        let after = &t.snapshots[1];
        let (ix, iy) = ((35.5 / t.cell) as usize, (20.0 / t.cell) as usize);
        let k = iy * t.nx + ix;
        assert!(after.against[k] < -3.9, "{}", after.against[k]);
        assert_eq!(after.against_kinds[k], against::THIN_ON_PART | against::THIN_TIED);
    }

    /// A floor typed deeper than the part's is cut, and the check against
    /// the part says what it cuts into, as of any tied step; typed shallower,
    /// the material over the floor is what is left. If this fails, a depth
    /// typed into the part is cut with no word of it.
    #[test]
    fn a_depth_typed_below_the_parts_floor_is_a_cut_into_the_part() {
        let mut deep = tied_pocket("deep", 20, 0.0);
        deep.from_model.as_mut().unwrap().depths = [(20, 5.0)].into();
        let t = checked(&on_block(vec![deep]));
        let went = &t.steps[0];
        let cut = went.against[0].cut_into.expect("cut below the pocket's floor");
        assert!((cut.most - 1.0).abs() < 1e-4, "{cut:?}");
        let said = cut_into_said(went);
        assert_eq!(said.len(), 1, "{:?}", went.warnings);
        assert!(said[0].starts_with("Cuts into the part \"block.step\": up to 1 mm deep"), "{}", said[0]);
        let mut short = tied_pocket("short", 20, 0.0);
        short.from_model.as_mut().unwrap().depths = [(20, 3.0)].into();
        let t = checked(&on_block(vec![short]));
        assert_eq!(t.models[0].end.cut_into, None);
        // Over the whole floor, and more in the corners a round bit leaves.
        let left = t.models[0].end.left.expect("material left over the floor");
        assert!(left.area > 250.0, "{left:?}");
    }

    /// The block with the bevel of its pocket's rim, 45 degrees and `width`
    /// wide as the part has it (22, though the block's rim is sharp), a
    /// V-bit of 90 degrees, and these steps.
    fn on_block_with_a_rim(width: f64, steps: Vec<Step>) -> Project {
        let mut p = on_block(vec![]);
        let cutting = p.tools.iter().find(|t| t.id == "t-endmill").unwrap().cutting.clone();
        p.tools.push(crate::tools::Tool {
            id: "t-v90".into(),
            tip_angle: Some(90.0),
            tip_diameter: Some(0.1),
            flute_length: Some(3.0),
            shank_diameter: 6.0,
            cutting,
            ..crate::tools::Tool::new("90° V Ø6", crate::tools::ToolKind::VBit, 6.0)
        });
        let mut rim = pocket_shape(22, 0.0);
        let feature = rim.feature.as_mut().unwrap();
        feature.key = "edge@22".into();
        feature.kind = FeatureKind::Edge;
        feature.floor = 10.0 - width;
        feature.edge = Some(crate::project::EdgeShape {
            side: Side::Inside,
            width,
            angle: Some(45.0),
            radius: None,
            along: None,
        });
        p.design.as_mut().unwrap().regions.push(rim);
        p.steps = steps;
        p.validate().unwrap();
        p
    }

    /// A chamfer of the rim tied to the model, its width typed `typed`.
    fn rim_chamfer(typed: Option<f64>) -> Step {
        Step {
            region_ids: vec![22],
            from_model: Some(FromModel {
                widths: typed.map(|w| [(22, w)].into()).unwrap_or_default(),
                ..FromModel::default()
            }),
            ..step(
                "rim",
                Task::Chamfer {
                    side: Side::Inside,
                    width: 1.0,
                    start_depth: 0.0,
                    tip_clearance: crate::project::DEFAULT_TIP_CLEARANCE,
                    tool_id: Some("t-v90".into()),
                },
            )
        }
    }

    /// A bevel typed wider than the part has it is asked for: the check
    /// against the part takes the band it bevels, down to its slope, as no
    /// cut into the part, in the step's words, its check and the stock's
    /// picture alike, and the file says it once, in its notes. The same
    /// bevel as the part has it at that width is the part's own, and the
    /// check finds it cut into the part. If this fails, a bevel the user
    /// typed is told as a fault, or a cut into the part is not.
    #[test]
    fn a_bevel_typed_wider_than_the_parts_is_asked_for_and_no_cut_into_it() {
        let steps = || vec![tied_pocket("pocket", 20, 0.0)];
        let mut typed = steps();
        typed.push(rim_chamfer(Some(1.5)));
        let t = timeline_with(&on_block_with_a_rim(0.5, typed), &mut Cache::default(), Some(&maps_of(&on_block(vec![]), &[(1, plate_with_pocket())]))).unwrap();
        let went = &t.steps[1];
        assert!(went.errors.is_empty(), "{:?}", went.errors);
        assert!(cut_into_said(went).is_empty(), "{:?}", went.warnings);
        assert_eq!(went.against[0].cut_into, None);
        assert_eq!(t.models[0].end.cut_into, None);
        assert_eq!(t.models[0].tied, None);
        let notes = match went.part.as_deref() {
            Some(Ok(built)) => built.notes.clone(),
            other => panic!("{other:?}"),
        };
        let said: Vec<&String> = notes.iter().filter(|n| n.contains("bevelled wider than the part has it")).collect();
        assert_eq!(said.len(), 1, "{notes:?}");
        // In the picture: the rim's band is no cut. 0.5 mm in from the rim at
        // X 15, the bevel is 1 mm deep.
        let after = t.snapshots.last().unwrap();
        let (ix, iy) = ((14.5 / t.cell) as usize, (20.0 / t.cell) as usize);
        let k = iy * t.nx + ix;
        assert_eq!(after.against_kinds[k] & (against::THIN_TIED | against::THIN_DRAWN), 0, "{}", after.against[k]);
        // Not typed: the same bevel, the part's rim sharp, is a cut into it.
        let mut own = steps();
        own.push(rim_chamfer(None));
        let t = timeline_with(&on_block_with_a_rim(1.5, own), &mut Cache::default(), Some(&maps_of(&on_block(vec![]), &[(1, plate_with_pocket())]))).unwrap();
        let went = &t.steps[1];
        assert!(went.errors.is_empty(), "{:?}", went.errors);
        let cut = went.against[0].cut_into.expect("the bevel cut into the sharp rim");
        assert!(cut.most > 1.0, "{cut:?}");
        assert_eq!(cut_into_said(went).len(), 1, "{:?}", went.warnings);
    }

    /// The block's outer edge as a shape (23): the material inside it, a
    /// bevel `width` wide at `angle` off upright, as the part has it (the
    /// block's edge is sharp); and a V-bit of 60 degrees.
    fn with_the_outer_edge(p: &mut Project, width: f64, angle: f64) {
        let mut edge = pocket_shape(23, 0.0);
        edge.outer = vec![[5.0, 5.0], [45.0, 5.0], [45.0, 35.0], [5.0, 35.0]];
        let feature = edge.feature.as_mut().unwrap();
        feature.key = "edge@23".into();
        feature.kind = FeatureKind::Edge;
        feature.floor = 10.0 - width / angle.to_radians().tan();
        feature.edge = Some(crate::project::EdgeShape { side: Side::Outside, width, angle: Some(angle), radius: None, along: None });
        p.design.as_mut().unwrap().regions.push(edge);
        let v90 = p.tools.iter().find(|t| t.id == "t-v90").unwrap().clone();
        p.tools.push(crate::tools::Tool { id: "t-v60".into(), tip_angle: Some(60.0), ..v90 });
        p.validate().unwrap();
    }

    /// A chamfer of these edges tied to the model, with these widths typed.
    fn edges_chamfer(shapes: Vec<u32>, widths: &[(u32, f64)], tool: &str) -> Step {
        let mut chamfer = rim_chamfer(None);
        chamfer.id = "edges".into();
        chamfer.region_ids = shapes;
        chamfer.from_model.as_mut().unwrap().widths = widths.iter().copied().collect();
        if let Task::Chamfer { tool_id, side, .. } = &mut chamfer.task {
            *tool_id = Some(tool.into());
            *side = Side::Outside;
        }
        chamfer
    }

    /// A bevel on the material's side of an outer edge, at 30 degrees off
    /// upright, is asked for as one round a pocket at 45 is: typed wider
    /// than the part's, no cut into it; the same as the part's own on its
    /// sharp edge, a cut as deep as its foot. If this fails, the band of an
    /// outside edge, or of a slope other than 45 degrees, is taken on the
    /// wrong side or at the wrong depth.
    #[test]
    fn a_bevel_outside_at_another_slope_is_asked_for_as_typed() {
        let mut p = on_block_with_a_rim(0.5, vec![tied_pocket("pocket", 20, 0.0)]);
        with_the_outer_edge(&mut p, 0.5, 30.0);
        p.steps.push(edges_chamfer(vec![23], &[(23, 1.5)], "t-v60"));
        let t = timeline_with(&p, &mut Cache::default(), Some(&block_maps())).unwrap();
        let went = &t.steps[1];
        assert!(went.errors.is_empty(), "{:?}", went.errors);
        assert_eq!(went.against[0].cut_into, None, "{:?}", went.warnings);
        assert!(cut_into_said(went).is_empty(), "{:?}", went.warnings);
        // As wide as the part's own: the sharp edge bevelled, 1.5 / tan 30° deep at the foot.
        let mut own = on_block_with_a_rim(0.5, vec![tied_pocket("pocket", 20, 0.0)]);
        with_the_outer_edge(&mut own, 1.5, 30.0);
        own.steps.push(edges_chamfer(vec![23], &[], "t-v60"));
        let t = timeline_with(&own, &mut Cache::default(), Some(&block_maps())).unwrap();
        let went = &t.steps[1];
        assert!(went.errors.is_empty(), "{:?}", went.errors);
        let cut = went.against[0].cut_into.expect("the sharp edge cut into");
        assert!((cut.most - 1.5 / 30f64.to_radians().tan()).abs() < 0.3, "{cut:?}");
        assert_eq!(cut_into_said(went).len(), 1, "{:?}", went.warnings);
    }

    /// A chamfer of a bevel along part of the block's rim, the lower side
    /// alone: the check against the part finds no cut into it, and the
    /// shape cut, judged by its band beside the stretch; before any step,
    /// not cut. The same bevel taken all round bevels the sharp sides, a cut
    /// into the part. A bevel along that stretch typed wider is asked for
    /// there alone. If this fails, a bevel along part of a rim is told as
    /// cut into the part where the chamfer cut it as the model has it, or a
    /// cut past its stretch is not.
    #[test]
    fn a_chamfer_along_part_of_a_rim_is_no_cut_into_the_part() {
        let partial = |width: f64, typed: &[(u32, f64)]| {
            let mut p = on_block_with_a_rim(0.5, vec![]);
            with_the_outer_edge(&mut p, width, 45.0);
            let design = p.design.as_mut().unwrap();
            let edge = design.regions.iter_mut().find(|r| r.id == 23).unwrap();
            edge.feature.as_mut().unwrap().edge.as_mut().unwrap().along = Some(crate::project::Along { from: 0.0, to: 1.0 });
            p.steps = vec![edges_chamfer(vec![23], typed, "t-v90")];
            p.validate().unwrap();
            p
        };
        let bevelled = |p: &Project| maps_of(p, &[(1, crate::model::fixtures::block_bevelled_along_one_side())]);
        let p = partial(1.5, &[]);
        let t = timeline_with(&p, &mut Cache::default(), Some(&bevelled(&p))).unwrap();
        let went = &t.steps[0];
        assert!(went.errors.is_empty(), "{:?}", went.errors);
        assert_eq!(went.against[0].cut_into, None, "{:?}", went.warnings);
        assert!(cut_into_said(went).is_empty(), "{:?}", went.warnings);
        assert_eq!(t.models[0].end.cut_into, None);
        let judged = t.models[0].shapes.iter().find(|s| s.shape == 23).unwrap();
        assert_eq!(judged.verdict, against::Verdict::Cut, "{judged:?}");
        let band = judged.cells;
        let mut none = p.clone();
        none.steps.clear();
        let t = timeline_with(&none, &mut Cache::default(), Some(&bevelled(&none))).unwrap();
        assert_eq!(t.models[0].shapes.iter().find(|s| s.shape == 23).unwrap().verdict, against::Verdict::NotCut);
        // All round: the sharp sides bevelled.
        let mut round = p.clone();
        round.design.as_mut().unwrap().regions.iter_mut().find(|r| r.id == 23).unwrap().feature.as_mut().unwrap().edge.as_mut().unwrap().along = None;
        let t = timeline_with(&round, &mut Cache::default(), Some(&bevelled(&round))).unwrap();
        let went = &t.steps[0];
        assert!(went.errors.is_empty(), "{:?}", went.errors);
        let cut = went.against[0].cut_into.expect("the sharp sides cut into");
        assert!(cut.most > 1.0, "{cut:?}");
        // Judged by its band, 40 by 1.5, and not the block's whole top as
        // an edge all round is, 40 by 30.
        let whole = t.models[0].shapes.iter().find(|s| s.shape == 23).unwrap().cells;
        assert!(band * 15 < whole && band * 25 > whole, "{band} {whole}");
        // On the block that is sharp all round, the stretch's bevel typed
        // wider than its 0.5: asked for along the stretch, no cut into it.
        let typed = partial(0.5, &[(23, 1.5)]);
        let t = timeline_with(&typed, &mut Cache::default(), Some(&block_maps())).unwrap();
        let went = &t.steps[0];
        assert!(went.errors.is_empty(), "{:?}", went.errors);
        assert_eq!(went.against[0].cut_into, None, "{:?}", went.warnings);
    }

    /// Two edges in one chamfer, one typed wider than the part's and one
    /// as the part has it: the first's band is asked for, the second's cut
    /// into the sharp edge is still one. If this fails, one edge's width
    /// typed hides what another edge of the step cuts into the part.
    #[test]
    fn of_two_edges_only_the_one_typed_wider_is_asked_for() {
        let mut p = on_block_with_a_rim(0.5, vec![tied_pocket("pocket", 20, 0.0)]);
        with_the_outer_edge(&mut p, 1.0, 45.0);
        p.steps.push(edges_chamfer(vec![22, 23], &[(22, 1.5)], "t-v90"));
        let t = timeline_with(&p, &mut Cache::default(), Some(&block_maps())).unwrap();
        let went = &t.steps[1];
        assert!(went.errors.is_empty(), "{:?}", went.errors);
        let cut = went.against[0].cut_into.expect("the outer edge cut into");
        assert!((cut.most - 1.0).abs() < 0.2, "{cut:?}");
        // On the outer edge, not round the pocket's rim.
        let on_rim = (13.5..=36.5).contains(&cut.at[0]) && (11.5..=28.5).contains(&cut.at[1]);
        assert!(!on_rim, "{cut:?}");
        assert_eq!(cut_into_said(went).len(), 1, "{:?}", went.warnings);
        // In the picture: the rim's band no cut, the outer edge's a cut.
        let after = t.snapshots.last().unwrap();
        let kind = |x: f64, y: f64| after.against_kinds[((y / t.cell) as usize) * t.nx + (x / t.cell) as usize];
        assert_eq!(kind(14.5, 20.0) & (against::THIN_TIED | against::THIN_DRAWN), 0);
        assert_ne!(kind(5.3, 20.0) & against::THIN_TIED, 0);
    }

    /// The block with its pocket's rim (22) a plain edge, sharp, at the
    /// block's top, as the part has it, and these steps.
    fn on_block_with_a_plain_rim(steps: Vec<Step>) -> Project {
        let mut p = on_block_with_a_rim(0.5, steps);
        let design = p.design.as_mut().unwrap();
        let rim = design.regions.iter_mut().find(|r| r.id == 22).unwrap().feature.as_mut().unwrap();
        (rim.top, rim.floor) = (Some(10.0), 10.0);
        rim.edge = Some(crate::project::EdgeShape { side: Side::Inside, width: 0.0, angle: None, radius: None, along: None });
        p.validate().unwrap();
        p
    }

    /// A plain rim bevelled by a chamfer, to the step's width or its row's,
    /// or rounded by a corner-rounding bit: the check against the part takes
    /// it as asked for, silent, and the file says so once. A later step
    /// cutting the band half a millimetre deeper than asked is a cut into
    /// the part. If this fails, bevelling a sharp edge the user asked for is
    /// told as a fault, or a cut past it is not.
    #[test]
    fn a_plain_rim_bevelled_is_asked_for_and_a_cut_deeper_is_not() {
        let maps = block_maps();
        let notes_of = |went: &StepRun| match went.part.as_deref() {
            Some(Ok(built)) => built.notes.clone(),
            other => panic!("{other:?}"),
        };
        for typed in [None, Some(1.5)] {
            let p = on_block_with_a_plain_rim(vec![tied_pocket("pocket", 20, 0.0), rim_chamfer(typed)]);
            let t = timeline_with(&p, &mut Cache::default(), Some(&maps)).unwrap();
            let went = &t.steps[1];
            assert!(went.errors.is_empty(), "{typed:?}: {:?}", went.errors);
            assert_eq!(went.against[0].cut_into, None, "{typed:?}: {:?}", went.warnings);
            assert!(cut_into_said(went).is_empty(), "{typed:?}: {:?}", went.warnings);
            assert_eq!(t.models[0].end.cut_into, None);
            let wide = typed.unwrap_or(1.0);
            let said = format!("Shape 22 is a plain edge of the part, bevelled {wide} mm wide as typed: the check against the part takes that as asked for.");
            let notes = notes_of(went);
            assert_eq!(notes.iter().filter(|n| **n == said).count(), 1, "{notes:?}");
            assert!(!notes.iter().any(|n| n.contains("wider than the part") || n.contains("narrower")), "{notes:?}");
        }
        // A drawn chamfer after it, 1.5 wide, its foot 0.5 deeper than the 1
        // asked: a cut into the part; 1 wide, none.
        let drawn = |width: f64| {
            let mut again = rim_chamfer(None);
            again.id = "later".into();
            again.from_model = None;
            if let Task::Chamfer { width: w, .. } = &mut again.task {
                *w = width;
            }
            again
        };
        for (width, deeper) in [(1.0, false), (1.5, true)] {
            let p = on_block_with_a_plain_rim(vec![tied_pocket("pocket", 20, 0.0), rim_chamfer(None), drawn(width)]);
            let t = timeline_with(&p, &mut Cache::default(), Some(&maps)).unwrap();
            assert_eq!(t.steps[1].against[0].cut_into, None, "{width}");
            let later = &t.steps[2];
            assert!(later.errors.is_empty(), "{:?}", later.errors);
            let cut = later.against[0].cut_into;
            assert_eq!(cut.is_some(), deeper, "{width}: {:?}", later.against[0]);
            if let Some(cut) = cut {
                assert!(cut.most > 0.3 && cut.most < 0.6, "{cut:?}");
            }
        }
        // Rounded by a corner-rounding bit of 3 mm: asked as a bevel of 45
        // degrees as wide as its radius holds it, and silent.
        let mut p = on_block_with_a_plain_rim(vec![tied_pocket("pocket", 20, 0.0), rim_chamfer(Some(0.4))]);
        p.tools.push(crate::tools::fixtures::fillet_bit());
        if let Task::Chamfer { tool_id, .. } = &mut p.steps[1].task {
            *tool_id = Some("t-fillet".into());
        }
        let asked = crate::asked::bevels_of(&p, &p.steps[1]);
        assert_eq!(asked.iter().map(|b| (b.shape, b.width, b.angle)).collect::<Vec<_>>(), [(22, 3.0, 45.0)]);
        let t = timeline_with(&p, &mut Cache::default(), Some(&maps)).unwrap();
        let went = &t.steps[1];
        assert!(went.errors.is_empty(), "{:?}", went.errors);
        assert_eq!(went.against[0].cut_into, None, "{:?}", went.warnings);
        assert!(notes_of(went).contains(&"Shape 22 is a plain edge of the part, rounded to the bit's 3 mm radius: the check against the part takes that as asked for.".to_string()));
    }

    /// The block's outer edge a plain edge, sharp, its material inside it,
    /// bevelled outside by a V-bit of 60 degrees to the width typed: the
    /// check against the part takes the band outside the edge as asked for,
    /// silent, and the file says so once. If this fails, bevelling the outer
    /// edge of a part the user asked for is told as a fault, or its band is
    /// taken on the wrong side of the edge.
    #[test]
    fn a_plain_outer_edge_bevelled_is_asked_for() {
        let mut p = on_block_with_a_rim(0.5, vec![tied_pocket("pocket", 20, 0.0)]);
        with_the_outer_edge(&mut p, 1.0, 45.0);
        let edge = p.design.as_mut().unwrap().regions.iter_mut().find(|r| r.id == 23).unwrap().feature.as_mut().unwrap();
        (edge.top, edge.floor) = (Some(10.0), 10.0);
        edge.key = "edge@23/plain-out".into();
        edge.edge = Some(crate::project::EdgeShape { side: Side::Outside, width: 0.0, angle: None, radius: None, along: None });
        p.validate().unwrap();
        p.steps.push(edges_chamfer(vec![23], &[(23, 1.5)], "t-v60"));
        let cut = &crate::heights::shape_cuts(&p, &p.steps[1]).unwrap()[0];
        assert_eq!((cut.start, cut.side, cut.width), (0.0, Some(Side::Outside), Some(1.5)));
        let asked = crate::asked::bevels_of(&p, &p.steps[1]);
        assert_eq!(asked.iter().map(|b| (b.shape, b.width, b.angle)).collect::<Vec<_>>(), [(23, 1.5, 30.0)]);
        let t = timeline_with(&p, &mut Cache::default(), Some(&block_maps())).unwrap();
        let went = &t.steps[1];
        assert!(went.errors.is_empty(), "{:?}", went.errors);
        assert_eq!(went.against[0].cut_into, None, "{:?}", went.warnings);
        assert!(cut_into_said(went).is_empty(), "{:?}", went.warnings);
        let notes = match went.part.as_deref() {
            Some(Ok(built)) => built.notes.clone(),
            other => panic!("{other:?}"),
        };
        let said = "Shape 23 is a plain edge of the part, bevelled 1.5 mm wide as typed: the check against the part takes that as asked for.";
        assert_eq!(notes.iter().filter(|n| *n == said).count(), 1, "{notes:?}");
        // In the picture: outside the edge, in the band, no cut.
        let after = t.snapshots.last().unwrap();
        let kind = |x: f64, y: f64| after.against_kinds[((y / t.cell) as usize) * t.nx + (x / t.cell) as usize];
        assert_eq!(kind(5.3, 20.0) & (against::THIN_TIED | against::THIN_DRAWN), 0);
    }

    /// What a plain edge's bevel asks is asked of its own part only: another
    /// part standing in its band is cut into, and said so. If this fails, a
    /// part beside a sharp edge bevelled is cut into with no word.
    #[test]
    fn a_plain_rim_bevelled_asks_nothing_of_another_part_in_its_band() {
        let mut p = on_block_with_a_plain_rim(vec![tied_pocket("pocket", 20, 0.0), rim_chamfer(Some(2.5))]);
        p.design.as_mut().unwrap().models.push(PlacedModel {
            size: [2.0, 4.0, 10.0],
            ..part(2, "pin.step", [13.0, 18.0])
        });
        p.validate().unwrap();
        let maps = maps_of(&p, &[(1, plate_with_pocket()), (2, plain_plate(2.0, 4.0, 10.0))]);
        let t = timeline_with(&p, &mut Cache::default(), Some(&maps)).unwrap();
        let went = &t.steps[1];
        assert!(went.errors.is_empty(), "{:?}", went.errors);
        assert_eq!(went.against[0].cut_into, None, "the block's band is asked");
        let cut = went.against[1].cut_into.expect("the pin is cut into");
        assert!(cut.most > 1.5, "{cut:?}");
        let said = cut_into_said(went);
        assert_eq!(said.len(), 1, "{:?}", went.warnings);
        assert!(said[0].starts_with("Cuts into the part \"pin.step\""), "{}", said[0]);
    }

    /// The block's map alone, for the list of `p`.
    fn block_maps() -> Maps {
        maps_of(&on_block(vec![]), &[(1, plate_with_pocket())])
    }

    /// A chamfer that cannot be made cuts nothing and asks nothing: a later
    /// step that bevels the part's sharp rim is a cut into it. If this
    /// fails, a chamfer refused for its bit still hides what later steps cut
    /// into its band.
    #[test]
    fn a_chamfer_that_could_not_be_made_asks_nothing() {
        let mut refused = rim_chamfer(Some(2.5));
        refused.id = "refused".into();
        if let Task::Chamfer { tool_id, .. } = &mut refused.task {
            *tool_id = Some("t-v60".into());
        }
        let mut p = on_block_with_a_rim(1.5, vec![tied_pocket("pocket", 20, 0.0), refused, rim_chamfer(None)]);
        let v90 = p.tools.iter().find(|t| t.id == "t-v90").unwrap().clone();
        p.tools.push(crate::tools::Tool { id: "t-v60".into(), tip_angle: Some(60.0), ..v90 });
        let t = timeline_with(&p, &mut Cache::default(), Some(&block_maps())).unwrap();
        assert!(!t.steps[1].errors.is_empty(), "the 60° bit is refused");
        let went = &t.steps[2];
        assert!(went.errors.is_empty(), "{:?}", went.errors);
        let cut = went.against[0].cut_into.expect("the part's own bevel cut into the sharp rim");
        assert!((cut.most - 1.5).abs() < 0.2, "{cut:?}");
        assert_eq!(cut_into_said(went).len(), 1, "{:?}", went.warnings);
    }

    /// What a bevel asks is asked of its own part only: another part
    /// standing in its band is cut into, and said so. If this fails, a part
    /// beside a bevel typed wide is cut into with no word.
    #[test]
    fn a_bevel_asks_nothing_of_another_part_in_its_band() {
        let mut p = on_block_with_a_rim(0.5, vec![tied_pocket("pocket", 20, 0.0), rim_chamfer(Some(2.5))]);
        // A pin 2 by 4 as high as the stock, beside the rim at X 15, in the band.
        p.design.as_mut().unwrap().models.push(PlacedModel {
            size: [2.0, 4.0, 10.0],
            ..part(2, "pin.step", [13.0, 18.0])
        });
        p.validate().unwrap();
        let maps = maps_of(&p, &[(1, plate_with_pocket()), (2, plain_plate(2.0, 4.0, 10.0))]);
        let t = timeline_with(&p, &mut Cache::default(), Some(&maps)).unwrap();
        let went = &t.steps[1];
        assert!(went.errors.is_empty(), "{:?}", went.errors);
        assert_eq!(went.against[0].cut_into, None, "the block's band is asked");
        let cut = went.against[1].cut_into.expect("the pin is cut into");
        assert!(cut.most > 1.5, "{cut:?}");
        let said = cut_into_said(went);
        assert_eq!(said.len(), 1, "{:?}", went.warnings);
        assert!(said[0].starts_with("Cuts into the part \"pin.step\""), "{}", said[0]);
    }

    /// A bevel is asked only where the part stands no higher than the
    /// bevel's top: where its face stands above, a wall of it, the bevel is
    /// a cut into it, as deep as it goes. If this fails, a wall of the part
    /// in the band of a bevel typed wide is cut with no word.
    #[test]
    fn a_bevel_asks_nothing_of_a_wall_of_its_part_above_its_top() {
        let mut p = on_block_with_a_rim(0.5, vec![tied_pocket("pocket", 20, 0.0), rim_chamfer(Some(1.5))]);
        // The rim's edge 1 below the block's top: the face around it a wall.
        let design = p.design.as_mut().unwrap();
        let rim = design.regions.iter_mut().find(|r| r.id == 22).unwrap().feature.as_mut().unwrap();
        (rim.top, rim.floor) = (Some(9.0), 8.5);
        p.validate().unwrap();
        let t = timeline_with(&p, &mut Cache::default(), Some(&block_maps())).unwrap();
        let went = &t.steps[1];
        assert!(went.errors.is_empty(), "{:?}", went.errors);
        let cut = went.against[0].cut_into.expect("the wall cut into");
        // At the foot, 1 + 1.5 deep.
        assert!(cut.most > 2.0, "{cut:?}");
        assert_eq!(cut_into_said(went).len(), 1, "{:?}", went.warnings);
    }

    /// What a bevel asks holds for later steps no lower than it cut: a later
    /// step cutting the band as deep stays silent, one cutting it deeper is
    /// a cut into the part. If this fails, a later step cuts below the
    /// bevel with no word, or one that goes no deeper is told as a fault.
    #[test]
    fn a_later_step_in_the_band_is_a_cut_only_below_what_the_bevel_cut() {
        let drawn = |id: &str, width: f64| {
            let mut again = rim_chamfer(None);
            again.id = id.into();
            again.from_model = None;
            if let Task::Chamfer { width: w, .. } = &mut again.task {
                *w = width;
            }
            again
        };
        for (width, deeper) in [(1.5, false), (2.0, true)] {
            let p = on_block_with_a_rim(0.5, vec![tied_pocket("pocket", 20, 0.0), rim_chamfer(Some(1.5)), drawn("later", width)]);
            let t = timeline_with(&p, &mut Cache::default(), Some(&block_maps())).unwrap();
            assert_eq!(t.steps[1].against[0].cut_into, None, "{width}");
            let later = &t.steps[2];
            assert!(later.errors.is_empty(), "{:?}", later.errors);
            assert_eq!(later.against[0].cut_into.is_some(), deeper, "{width}: {:?}", later.against[0]);
        }
    }

    /// The list kept from last time is taken through again when the part's
    /// own bevel width changes under a width typed: what the step asks
    /// follows the part, as from a fresh start. If this fails, a bevel no
    /// longer wider than the part's is still taken as asked for.
    #[test]
    fn a_bevel_asked_follows_the_parts_width_when_the_list_is_kept() {
        let steps = vec![tied_pocket("pocket", 20, 0.0), rim_chamfer(Some(1.5))];
        let maps = block_maps();
        let mut cache = Cache::default();
        let t = timeline_with(&on_block_with_a_rim(0.5, steps.clone()), &mut cache, Some(&maps)).unwrap();
        assert_eq!(t.steps[1].against[0].cut_into, None);
        // The part's own as wide as typed: the part's, and its sharp rim cut into.
        let p = on_block_with_a_rim(1.5, steps);
        let again = timeline_with(&p, &mut cache, Some(&maps)).unwrap();
        assert!(again.steps[1].against[0].cut_into.is_some(), "{:?}", again.steps[1].against);
        assert_eq!(again, timeline_with(&p, &mut Cache::default(), Some(&maps)).unwrap());
    }

    #[test]
    fn a_drawn_step_that_cuts_into_the_part_is_carried_as_drawn_and_is_no_warning() {
        // The test board's rectangle, from (5, 5) to (35, 25), over the block's top.
        let t = checked(&on_block(vec![drawn_pocket("drawn", 0, 1.0)]));
        let went = &t.steps[0];
        assert!(!went.tied);
        assert!(cut_into_said(went).is_empty(), "{:?}", went.warnings);
        let cut = went.against[0].cut_into.expect("cut into the block's top");
        assert!((cut.most - 1.0).abs() < 1e-4, "{cut:?}");
        let drawn = t.models[0].drawn.as_ref().expect("the worst by a drawn step");
        assert_eq!(drawn.step_id, "drawn");
        assert_eq!(t.models[0].tied, None);
        let after = &t.snapshots[1];
        let (ix, iy) = ((8.0 / t.cell) as usize, (20.0 / t.cell) as usize);
        let k = iy * t.nx + ix;
        assert!(after.against[k] < -0.9, "{}", after.against[k]);
        assert_eq!(after.against_kinds[k], against::THIN_ON_PART | against::THIN_DRAWN);
    }

    /// A plate `w` by `h` by `high`, from its corner.
    fn plain_plate(w: f64, h: f64, high: f64) -> Vec<Triangle> {
        let ring = crate::geom::fixtures::rect(0.0, 0.0, w, h);
        let mut part: Vec<Triangle> = plate_below(&ring)
            .into_iter()
            .map(|t| t.map(|q| [q[0], q[1], q[2] * high / 10.0]))
            .collect();
        part.extend(cap(&ring, high));
        part
    }

    #[test]
    fn a_tied_step_of_one_part_that_cuts_into_another_part_has_the_check() {
        let mut p = on_block(vec![tied_pocket("tied", 20, 0.0)]);
        // A small part 8 high in the block's pocket: its top 2 below the surface.
        p.design.as_mut().unwrap().models.push(PlacedModel {
            size: [4.0, 4.0, 8.0],
            ..part(2, "pin.step", [22.0, 18.0])
        });
        p.validate().unwrap();
        let maps = maps_of(&p, &[(1, plate_with_pocket()), (2, plain_plate(4.0, 4.0, 8.0))]);
        let t = timeline_with(&p, &mut Cache::default(), Some(&maps)).unwrap();
        let said = cut_into_said(&t.steps[0]);
        assert_eq!(said.len(), 1, "{:?}", t.steps[0].warnings);
        assert!(said[0].starts_with("Cuts into the part \"pin.step\": up to 2 mm deep"), "{}", said[0]);
        assert_eq!(t.models[1].tied.as_ref().unwrap().step_id, "tied");
        assert_eq!(t.models[0].tied, None);
    }

    /// A depth typed deeper than the part's is said with the cut into each
    /// part it cuts into, the second as the first. If this fails, the
    /// second part's warning does not say the depth was typed.
    #[test]
    fn a_depth_typed_deeper_is_said_with_each_part_cut_into() {
        let mut deep = tied_pocket("deep", 20, 0.0);
        deep.from_model.as_mut().unwrap().depths = [(20, 5.0)].into();
        let mut p = on_block(vec![deep]);
        // A small part 8 high in the block's pocket: its top 2 below the surface.
        p.design.as_mut().unwrap().models.push(PlacedModel {
            size: [4.0, 4.0, 8.0],
            ..part(2, "pin.step", [22.0, 18.0])
        });
        p.validate().unwrap();
        let maps = maps_of(&p, &[(1, plate_with_pocket()), (2, plain_plate(4.0, 4.0, 8.0))]);
        let t = timeline_with(&p, &mut Cache::default(), Some(&maps)).unwrap();
        let said = cut_into_said(&t.steps[0]);
        assert_eq!(said.len(), 2, "{:?}", t.steps[0].warnings);
        for said in said {
            assert!(said.contains("a depth typed deeper than the part has it: cut as typed."), "{said}");
        }
    }

    #[test]
    fn the_list_taken_through_again_gives_the_same_and_keeps_what_earlier_steps_cut_into() {
        let mut p = on_block(vec![tied_pocket("off", 21, 0.0), drawn_pocket("drawn", 0, 1.0)]);
        let maps = maps_of(&p, &[(1, plate_with_pocket())]);
        let mut cache = Cache::default();
        let first = timeline_with(&p, &mut cache, Some(&maps)).unwrap();
        assert_eq!(cache.redone, 2);
        let again = timeline_with(&p, &mut cache, Some(&maps)).unwrap();
        assert_eq!(cache.redone, 0);
        assert_eq!(again, first);
        // The later step edited: the earlier is kept, and what it cut into
        // the part is as it was, beside the stock as in the numbers.
        if let Task::Pocket { depth, .. } = &mut p.steps[1].task {
            *depth = 0.5;
        }
        let edited = timeline_with(&p, &mut cache, Some(&maps)).unwrap();
        assert_eq!(cache.redone, 1);
        assert_eq!(edited.steps[0].against, first.steps[0].against);
        assert_eq!(edited.snapshots[1], first.snapshots[1]);
        assert_eq!(edited, timeline_with(&p, &mut Cache::default(), Some(&maps)).unwrap());
        // Where the tied step cut into the part, the end's byte says tied still.
        let (ix, iy) = ((35.5 / first.cell) as usize, (20.0 / first.cell) as usize);
        let k = iy * first.nx + ix;
        assert_eq!(edited.snapshots[2].against_kinds[k], against::THIN_ON_PART | against::THIN_TIED);
    }

    #[test]
    fn a_part_moved_redoes_everything() {
        let mut p = on_block(vec![tied_pocket("tied", 20, 0.0), drawn_pocket("drawn", 0, 1.0)]);
        let mut cache = Cache::default();
        timeline_with(&p, &mut cache, Some(&maps_of(&p, &[(1, plate_with_pocket())]))).unwrap();
        p.design.as_mut().unwrap().models[0].at = [6.0, 5.0];
        let maps = maps_of(&p, &[(1, plate_with_pocket())]);
        let moved = timeline_with(&p, &mut cache, Some(&maps)).unwrap();
        assert_eq!(cache.redone, 2);
        assert_eq!(moved, timeline_with(&p, &mut Cache::default(), Some(&maps)).unwrap());
        // The same part with its map gone: everything again, and unchecked.
        let without = timeline_with(&p, &mut cache, Some(&Maps::default())).unwrap();
        assert_eq!(cache.redone, 2);
        assert!(without.models[0].unchecked.is_some());
        assert!(without.steps.iter().all(|went| went.against.is_empty()));
    }

    #[test]
    fn a_part_without_a_map_is_unchecked_and_the_others_are_checked() {
        let mut p = on_block(vec![tied_pocket("tied", 20, 0.0)]);
        p.design.as_mut().unwrap().models.push(PlacedModel {
            size: [4.0, 4.0, 8.0],
            ..part(2, "pin.step", [22.0, 18.0])
        });
        p.validate().unwrap();
        let t = timeline_with(&p, &mut Cache::default(), Some(&maps_of(&p, &[(1, plate_with_pocket())]))).unwrap();
        assert_eq!(t.models[0].unchecked, None);
        assert_eq!(
            t.models[1].unchecked.as_deref(),
            Some("\"pin.step\" is not checked against: its STEP file is not here.")
        );
        assert_eq!(t.models[1].cells, 0);
        assert!(t.steps[0].against.iter().all(|a| a.model == 1));
        // What it would have cut into the unchecked part is not said.
        assert!(cut_into_said(&t.steps[0]).is_empty());
        // Without any map, no part is checked, and the snapshots carry nothing of them.
        let none = timeline(&p).unwrap();
        assert!(none.models.iter().all(|m| m.unchecked.is_some()));
        assert!(none.snapshots.iter().all(|s| s.against.is_empty() && s.against_kinds.is_empty()));
    }

    #[test]
    fn a_map_of_no_cells_is_a_part_with_nothing_to_compare() {
        let p = on_block(vec![tied_pocket("tied", 20, 0.0)]);
        let t = timeline_with(&p, &mut Cache::default(), Some(&maps_of(&p, &[(1, Vec::new())]))).unwrap();
        let block = &t.models[0];
        assert_eq!((block.unchecked.as_deref(), block.cells), (None, 0));
        assert_eq!(block.end, Compared::default());
        assert_eq!(t.steps[0].against[0].cut_into, None);
    }

    #[test]
    fn material_left_above_a_floor_is_said_from_the_smallest_difference_set() {
        let mut p = on_block(vec![tied_pocket("tied", 20, 0.2)]);
        let left = checked(&p).models[0].end.left.expect("left on the floor");
        assert!((left.most - 4.0).abs() < 1e-5, "the corners: {left:?}");
        assert!(left.area > 250.0, "the floor: {left:?}");
        p.check.smallest = 0.3;
        p.validate().unwrap();
        let t = checked(&p);
        assert_eq!(t.smallest, 0.3);
        let corners = t.models[0].end.left.expect("the corners still");
        assert!(corners.area < 2.5, "only the corners: {corners:?}");
    }

    #[test]
    fn a_part_lower_than_its_stock_is_left_on_until_it_is_faced() {
        let mut p = on_block(vec![]);
        p.base.thickness = 12.0;
        p.design.as_mut().unwrap().regions.retain(|r| r.feature.is_none());
        p.validate().unwrap();
        let maps = maps_of(&p, &[(1, plain_plate(40.0, 30.0, 10.0))]);
        let before = timeline_with(&p, &mut Cache::default(), Some(&maps)).unwrap();
        let left = before.models[0].end.left.expect("2 mm over the part's top");
        assert!((left.most - 2.0).abs() < 1e-5 && left.area > 1150.0, "{left:?}");
        p.steps = vec![lowered(2.0)];
        let faced = timeline_with(&p, &mut Cache::default(), Some(&maps)).unwrap();
        assert_eq!(faced.models[0].end, Compared::default());
        assert_eq!(faced.models[0].drawn, None);
        assert_eq!(faced.steps[0].against[0].held, Compared::default());
    }

    #[test]
    fn the_grid_of_a_file_alone_of_the_list_and_of_a_parts_map_are_the_same() {
        let shapes = |p: &mut Project, scale: f64, mirror: bool, size: [f64; 2]| {
            let design = p.design.as_mut().unwrap();
            design.scale = scale;
            design.mirror = mirror;
            design.width = size[0];
            design.height = size[1];
        };
        for (scale, mirror, size) in [
            (1.0, false, [60.0, 40.0]),
            (1.0, false, [300.0, 200.0]),
            (1.0, false, [123.4, 56.7]),
            (1.5, false, [61.3, 40.0]),
            (1.0, true, [77.7, 41.1]),
        ] {
            let mut p = project();
            shapes(&mut p, scale, mirror, size);
            p.validate().unwrap();
            let grid = Grid::of(&p).unwrap();
            let alone = build::preview(&p, "j", Part::Pocket).unwrap();
            let of_file = Grid {
                cell: alone.map.cell,
                nx: alone.map.nx,
                ny: alone.map.ny,
                start: alone.map.start,
            };
            assert_eq!(of_file, grid, "{scale} {mirror} {size:?}");
            assert_eq!(timeline(&p).unwrap().grid, grid, "{scale} {mirror} {size:?}");
        }
    }

    /// A part's shape on the block, from (x0, y0) to (x1, y1), its floor at
    /// `floor` above the stock's bottom.
    fn shape_at(id: u32, [x0, y0, x1, y1]: [f64; 4], floor: f64) -> DesignRegion {
        DesignRegion {
            outer: vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]],
            feature: Some(Feature {
                floor,
                key: format!("area@{id}"),
                ..pocket_shape(id, 0.0).feature.unwrap()
            }),
            ..pocket_shape(id, 0.0)
        }
    }

    /// A drawn shape from (x0, y0) to (x1, y1).
    fn drawn_at(id: u32, [x0, y0, x1, y1]: [f64; 4]) -> DesignRegion {
        DesignRegion {
            layer: 0,
            feature: None,
            ..shape_at(id, [x0, y0, x1, y1], 0.0)
        }
    }

    /// The block's board with these shapes besides, and these steps.
    fn with_shapes(steps: Vec<Step>, shapes: Vec<DesignRegion>) -> Project {
        let mut p = on_block(vec![]);
        p.design.as_mut().unwrap().regions.extend(shapes);
        p.steps = steps;
        p.validate().unwrap();
        p
    }

    /// The cell at (x, y) of a snapshot: the difference and its bits.
    fn thin_at(t: &Timeline, at: usize, x: f64, y: f64) -> (f32, u8) {
        let k = (y / t.cell) as usize * t.nx + (x / t.cell) as usize;
        (t.snapshots[at].against[k], t.snapshots[at].against_kinds[k])
    }

    #[test]
    fn a_part_without_a_map_says_truly_why() {
        let p = on_block(vec![tied_pocket("tied", 20, 0.0)]);
        let grid = Grid::of(&p).unwrap();
        let key = against::map_key(&p.design.as_ref().unwrap().models[0], grid, 10.0);
        let unchecked = |maps: &Maps| {
            let t = timeline_with(&p, &mut Cache::default(), Some(maps)).unwrap();
            assert!(t.steps[0].against.is_empty());
            (t.models[0].unchecked.clone().unwrap(), t.models[0].why.clone().unwrap())
        };
        assert_eq!(
            unchecked(&Maps::default()),
            ("\"block.step\" is not checked against: its STEP file is not here.".to_string(), Unchecked::NotHere)
        );
        let mut maps = Maps::default();
        maps.refuse(key.clone(), "part \"block.step\": a corner of its triangles is not a number, so it has no map".into());
        assert_eq!(
            unchecked(&maps).0,
            "\"block.step\" is not checked against: its map could not be made (part \"block.step\": a corner of its triangles is not a number, so it has no map)."
        );
        // A map larger than the bytes allowed for the project's maps.
        let mut maps = Maps::bounded(1000);
        maps.want([key.clone()]);
        assert!(maps.keep(ModelMap::new(&plate_with_pocket(), &p.design.as_ref().unwrap().models[0], grid, 10.0).unwrap()).is_err());
        assert_eq!(
            unchecked(&maps),
            (
                "\"block.step\" is not checked against: the maps of the project's parts would take more than 256 MB together.".to_string(),
                Unchecked::NoRoom
            )
        );
        // A part higher than the stock is thick is not checked, its map at hand or not.
        let mut high = p.clone();
        high.design.as_mut().unwrap().models[0].size[2] = 12.0;
        let t = timeline_with(&high, &mut Cache::default(), Some(&maps_of(&high, &[(1, plate_with_pocket())]))).unwrap();
        assert_eq!(t.models[0].why, Some(Unchecked::TooHigh));
        assert_eq!(
            t.models[0].unchecked.as_deref(),
            Some("\"block.step\" is not checked against. \"block.step\" is 12 mm high and the stock is 10 mm thick: the part does not fit in the stock.")
        );
        assert!(t.steps[0].against.is_empty() && t.steps[0].warnings.is_empty());
    }

    #[test]
    fn a_step_is_said_to_take_only_what_it_took_of_a_part() {
        // A drawn pocket 3.9 into the block's top, then a tied one down to its
        // top's floor... of a shape over the same cells, 4 below the surface.
        let p = |drawn: f64| {
            with_shapes(vec![drawn_pocket("drawn", 30, drawn), tied_pocket("tied", 31, 0.0)],
                vec![drawn_at(30, [8.0, 6.0, 14.0, 12.0]), shape_at(31, [9.0, 7.0, 13.0, 11.0], 6.0)],
            )
        };
        let t = checked(&p(3.9));
        let drawn = t.steps[0].against[0].cut_into.unwrap();
        assert_eq!(drawn.most, 3.9);
        let tied = t.steps[1].against[0].cut_into.expect("the tied step took 0.1");
        assert!((tied.most - 0.1).abs() < 1e-4, "{tied:?}");
        assert_eq!(t.steps[1].against[0].held.cut_into.unwrap().most, 4.0);
        let said = cut_into_said(&t.steps[1]);
        assert!(said[0].starts_with("Cuts into the part \"block.step\": up to 0.1 mm deep"), "{}", said[0]);
        assert_eq!(t.models[0].tied.as_ref().unwrap().found.most, tied.most);
        assert_eq!(t.models[0].drawn.as_ref().unwrap().found.most, 3.9);
        // A skim under the setting is not said of the step; the end has the whole.
        let t = checked(&p(3.97));
        assert_eq!(t.steps[1].against[0].cut_into, None);
        assert!(cut_into_said(&t.steps[1]).is_empty());
        assert_eq!(t.models[0].tied, None);
        assert_eq!(t.models[0].end.cut_into.unwrap().most, 4.0);
    }

    #[test]
    fn a_cut_right_through_is_not_said_deeper_than_the_part_goes() {
        // A contour inside the drawn rectangle, right through the block and 0.2 into the spoilboard.
        let contour = Step {
            region_ids: vec![0],
            ..step(
                "through",
                Task::Contour {
                    tabs_at: Vec::new(),
                    tabs_free: Vec::new(),
                    tabs_by: Default::default(),
                    side: Side::Inside,
                    depth: None,
                    start_depth: 0.0,
                    tabs: false,
                    tool_id: Some("t-endmill".into()),
                },
            )
        };
        let t = checked(&on_block(vec![contour.clone()]));
        assert_eq!(t.steps[0].against[0].cut_into.unwrap().most, 10.0);
        // The block lifted 2 in a stock 12 thick: its bottom 10 below the surface.
        let mut lifted = on_block(vec![contour]);
        lifted.base.thickness = 12.0;
        lifted.design.as_mut().unwrap().models[0].lift = 2.0;
        lifted.validate().unwrap();
        let t = checked(&lifted);
        assert_eq!(t.steps[0].against[0].cut_into.unwrap().most, 10.0);
    }

    /// A flat inlay of the drawn shape `region`, 2 deep, with no allowance
    /// and inserts 2 thick, so that they fill its pocket flush.
    fn flat_inlay(region: u32) -> Step {
        let mut j = project().steps.remove(0);
        j.region_ids = vec![region];
        if let Task::Flat {
            allowance,
            insert_thickness,
            ..
        } = &mut j.task
        {
            *allowance = 0.0;
            // Flush with the surface once glued in.
            *insert_thickness = 2.0;
        }
        j
    }

    #[test]
    fn what_is_cut_into_a_part_and_filled_again_is_carried_as_it_was_and_is_no_cut_now() {
        // The tester's case: a flat inlay cut 2 into the part, then glued.
        let p = with_shapes(vec![flat_inlay(30), glue_up()], vec![drawn_at(30, [36.0, 15.0, 42.0, 25.0])]);
        let t = checked(&p);
        let j = &t.models[0];
        let drawn = j.drawn.as_ref().expect("the worst any drawn step took");
        assert_eq!((drawn.found.most, drawn.step_id.as_str()), (2.0, "j"));
        assert_eq!(j.end.cut_into, None, "filled again");
        assert_eq!(t.steps[1].against[0].cut_into, None, "a glue-up takes nothing");
        assert_eq!(thin_at(&t, 1, 39.0, 20.0).1, against::THIN_ON_PART | against::THIN_DRAWN);
        assert_eq!(thin_at(&t, 2, 39.0, 20.0).1, against::THIN_ON_PART);
    }

    #[test]
    fn a_cell_filled_again_forgets_the_step_that_cut_it() {
        // A tied pocket a millimetre off cuts into the block's right wall;
        // an inlay over it is glued in; a drawn pocket then cuts it again.
        let p = with_shapes(vec![tied_pocket("off", 21, 0.0), flat_inlay(30), glue_up(), drawn_pocket("late", 30, 3.0) ],
            vec![drawn_at(30, [33.0, 15.0, 38.0, 25.0])],
        );
        // The inserts stand proud, so the last pocket's rapids run into them:
        // not what is looked at here.
        let t = timeline_with(&p, &mut Cache::default(), Some(&maps_of(&p, &[(1, plate_with_pocket())]))).unwrap();
        assert_eq!(thin_at(&t, 1, 35.5, 20.0).1, against::THIN_ON_PART | against::THIN_TIED);
        assert!(thin_at(&t, 3, 35.5, 20.0).0.is_nan() || thin_at(&t, 3, 35.5, 20.0).0 > 0.0);
        assert_eq!(thin_at(&t, 4, 35.5, 20.0).1, against::THIN_ON_PART | against::THIN_DRAWN);
    }

    #[test]
    fn a_cell_cut_by_a_drawn_step_and_a_tied_one_stays_the_tied_ones_either_way() {
        let drawn = drawn_at(22, [34.0, 15.0, 38.0, 25.0]);
        for (first, second) in [
            (drawn_pocket("drawn", 22, 1.0), tied_pocket("off", 21, 0.0)),
            (tied_pocket("off", 21, 0.0), drawn_pocket("drawn", 22, 5.0)),
        ] {
            let order = (first.id.clone(), second.id.clone());
            let t = checked(&with_shapes(vec![first, second], vec![drawn.clone()]));
            assert_eq!(thin_at(&t, 2, 35.5, 20.0).1, against::THIN_ON_PART | against::THIN_TIED, "{order:?}");
        }
    }

    #[test]
    fn a_sloped_face_has_its_material_left_apart_and_its_bit() {
        use crate::model::fixtures::pocket_with_fillet;
        let p = on_block(vec![]);
        let t = timeline_with(&p, &mut Cache::default(), Some(&maps_of(&p, &[(1, pocket_with_fillet())]))).unwrap();
        let sloped = t.models[0].end.left_sloped.expect("material over the slope");
        assert!(sloped.most > 1.9 && sloped.most <= 4.0, "{sloped:?}");
        assert!(sloped.at[0] > 15.0 && sloped.at[0] < 35.0, "{sloped:?}");
        let (d, bits) = thin_at(&t, 0, 16.0, 20.0);
        assert!(d > 0.0, "{d}");
        assert_eq!(bits, against::THIN_ON_PART | against::THIN_SLOPED);
        assert_eq!(thin_at(&t, 0, 25.0, 20.0).1, against::THIN_ON_PART);
    }

    #[test]
    fn at_the_parts_edge_nothing_counts_as_cut_into() {
        // The tester's case: a plate 6 high faced 4.06 down, 0.06 into its top.
        let mut p = on_block(vec![lowered(4.06)]);
        p.design.as_mut().unwrap().models[0].size[2] = 6.0;
        p.validate().unwrap();
        let t = timeline_with(&p, &mut Cache::default(), Some(&maps_of(&p, &[(1, plain_plate(40.0, 30.0, 6.0))]))).unwrap();
        let cut = t.models[0].end.cut_into.expect("0.06 into its top");
        assert!((cut.most - 0.06).abs() < 1e-4, "{cut:?}");
        // The plate covers 800 by 600 cells: all but the ring along its edge.
        assert_eq!(t.models[0].cells, 800 * 600);
        assert_eq!(cut.cells, 798 * 598);
    }

    #[test]
    fn the_setting_counts_from_itself_and_not_from_a_hair_less() {
        // A tied pocket whose shape's floor lies 0.05 below the part's, and 0.049.
        for (floor, said) in [(5.95, true), (5.951, false)] {
            let p = with_shapes(vec![tied_pocket("deep", 32, 0.0)], vec![shape_at(32, [16.0, 14.0, 34.0, 26.0], floor)]);
            let t = checked(&p);
            let cut = t.steps[0].against[0].cut_into;
            assert_eq!(cut.is_some(), said, "{floor}: {cut:?}");
            assert_eq!(t.steps[0].against[0].held.cut_into.is_some(), said, "{floor}");
            let words = cut_into_said(&t.steps[0]);
            assert_eq!(words.len(), said as usize, "{floor}");
            if said {
                assert_eq!(cut.unwrap().most, 0.05);
                assert!(words[0].starts_with("Cuts into the part \"block.step\": up to 0.05 mm deep"), "{}", words[0]);
            }
        }
    }

    #[test]
    fn the_numbers_handed_on_are_rounded_and_the_sentence_says_them_as_a_woodworker_reads_them() {
        let t = checked(&on_block(vec![tied_pocket("tied", 20, 0.05)]));
        let left = t.models[0].end.left.unwrap();
        let tenths = |v: f64, n: f64| ((v * n).round() / n - v).abs() < 1e-12;
        assert!(tenths(left.area, 100.0) && tenths(left.at[0], 100.0) && tenths(left.most, 1e4), "{left:?}");
        let cut = |most: f64, area: f64| Found {
            most,
            at: [35.075, 13.175],
            area,
            cells: 1,
        };
        assert_eq!(
            cut_into_check("p", &cut(1.925, 112.63), ""),
            "Cuts into the part \"p\": up to 1.93 mm deep, the deepest at X 35.1 Y 13.2 mm, over about 113 mm²."
        );
        assert!(cut_into_check("p", &cut(4.0, 3.24), "").ends_with("up to 4 mm deep, the deepest at X 35.1 Y 13.2 mm, over about 3.2 mm²."));
        assert!(cut_into_check("p", &cut(0.05, 0.05), "").ends_with("over less than 0.1 mm²."));
    }

    #[test]
    fn the_numbers_of_the_check_hang_on_nothing_of_the_stock_and_the_files_on_nothing_of_the_check() {
        let mut p = on_block(vec![tied_pocket("tied", 20, 0.0), drawn_pocket("drawn", 0, 1.0), listed_trim(8.0)]);
        let maps = maps_of(&p, &[(1, plate_with_pocket())]);
        let mut cache = Cache::default();
        let first = timeline_with(&p, &mut cache, Some(&maps)).unwrap();
        // A file and a facing's height between two workings out of the stock: nothing is done again.
        export(&p, &["drawn".to_string()], &mut cache).unwrap();
        assert_eq!(cache.redone, 0);
        starts_above(&p, "trim", &mut cache);
        assert_eq!(cache.redone, 0);
        assert_eq!(timeline_with(&p, &mut cache, Some(&maps)).unwrap(), first);
        assert_eq!(cache.redone, 0);
        // The same file and height as from a fresh start.
        assert_eq!(
            export(&p, &["drawn".to_string()], &mut cache).unwrap(),
            export(&p, &["drawn".to_string()], &mut Cache::default()).unwrap()
        );
        assert_eq!(starts_above(&p, "trim", &mut cache), starts_above(&p, "trim", &mut Cache::default()));
        // The setting changed: the check of the list is done again, and no
        // file is made again. (A facing that takes its height from the list
        // is made again whenever it is done again, as it always was.)
        p.steps.pop();
        timeline_with(&p, &mut cache, Some(&maps)).unwrap();
        p.check.smallest = 0.3;
        let (again, reports) = watched(|| timeline_with(&p, &mut cache, Some(&maps)).unwrap());
        assert_eq!(cache.redone, 2);
        assert!(of(&reports, Stage::Build).is_empty() && of(&reports, Stage::Plug).is_empty(), "{reports:?}");
        assert_eq!(again, timeline_with(&p, &mut Cache::default(), Some(&maps)).unwrap());
    }

    #[test]
    fn the_list_taken_through_again_from_what_is_kept_is_as_from_a_fresh_start() {
        let base = on_block(vec![tied_pocket("tied", 20, 0.0), drawn_pocket("drawn", 0, 1.0), drawn_pocket("more", 1, 0.5)]);
        let maps = maps_of(&base, &[(1, plate_with_pocket())]);
        let mut cache = Cache::default();
        let mut p = base.clone();
        let same = |p: &Project, cache: &mut Cache, maps: &Maps, what: &str| {
            let kept = timeline_with(p, cache, Some(maps)).unwrap();
            assert_eq!(kept, timeline_with(p, &mut Cache::default(), Some(maps)).unwrap(), "{what}");
        };
        same(&p, &mut cache, &maps, "first");
        same(&p, &mut cache, &maps, "the same list twice");
        if let Task::Pocket { depth, .. } = &mut p.steps[1].task {
            *depth = 1.5;
        }
        same(&p, &mut cache, &maps, "a middle step edited");
        p.steps[1].suppressed = true;
        same(&p, &mut cache, &maps, "a step suppressed");
        p.steps[1].suppressed = false;
        same(&p, &mut cache, &maps, "and unsuppressed");
        p.steps.push(drawn_pocket("appended", 1, 1.0));
        same(&p, &mut cache, &maps, "a step appended");
        same(&p, &mut cache, &Maps::default(), "the maps dropped");
        same(&p, &mut cache, &maps, "and given again");
        p.design.as_mut().unwrap().models[0].at = [6.0, 5.0];
        let moved = maps_of(&p, &[(1, plate_with_pocket())]);
        same(&p, &mut cache, &moved, "a part moved");
    }

    #[test]
    fn a_list_longer_than_the_stocks_kept_resumed_where_none_is_kept_is_as_from_a_fresh_start() {
        let mut steps = vec![tied_pocket("tied", 20, 0.0)];
        for k in 0..KEPT_STOCKS + 2 {
            let mut pocket = drawn_pocket(&format!("p{k}"), 1, 0.1 * (k + 1) as f64);
            pocket.name = pocket.id.clone();
            steps.push(pocket);
        }
        let mut p = on_block(steps);
        let maps = maps_of(&p, &[(1, plate_with_pocket())]);
        let mut cache = Cache::default();
        timeline_with(&p, &mut cache, Some(&maps)).unwrap();
        if let Task::Pocket { depth, .. } = &mut p.steps[1].task {
            *depth = 0.15;
        }
        let resumed = timeline_with(&p, &mut cache, Some(&maps)).unwrap();
        assert_eq!(cache.redone, p.steps.len());
        assert_eq!(resumed, timeline_with(&p, &mut Cache::default(), Some(&maps)).unwrap());
    }

    /// The wood before a step with an inlay glued in above it, sawn flush and
    /// faced, and one whose glue-up is below it: worked out through a part of
    /// the list, and the list after it, with what each step took of the part,
    /// as from a fresh start. If this fails, a look at a step's wood changes
    /// what the next Generate says.
    #[test]
    fn the_wood_asked_for_before_the_list_leaves_the_list_as_from_a_fresh_start() {
        let inlay = project().steps.remove(0);
        let mut p = on_block(vec![
            inlay,
            glue_up(),
            listed_trim(2.0),
            drawn_pocket("into", 21, 4.0),
            tied_pocket("tied", 20, 0.0),
            drawn_pocket("after", 0, 1.0),
        ]);
        let maps = maps_of(&p, &[(1, plate_with_pocket())]);
        for glued_at in [1, 5] {
            let glue = p.steps.iter().position(|s| s.id == "glue").unwrap();
            let glue = p.steps.remove(glue);
            p.steps.insert(glued_at, glue);
            p.validate().unwrap();
            let fresh = timeline_with(&p, &mut Cache::default(), Some(&maps)).unwrap();
            // With nothing glued in as yet there is nothing to trim.
            let wrong = fresh.steps.iter().filter(|s| !s.errors.is_empty()).count();
            assert_eq!(wrong, (glued_at == 5) as usize, "{:?}", fresh.steps.iter().map(|s| &s.errors).collect::<Vec<_>>());
            assert!(fresh.steps.iter().any(|s| s.against[0].cut_into.is_some()));
            let wood = |cache: &mut Cache| wood_before(&p, "tied", None, cache, &Parts::none()).unwrap();
            let mut cache = Cache::default();
            let told = wood(&mut cache);
            let above = cache.cuts;
            assert!(above > 0);
            assert_eq!(timeline_with(&p, &mut cache, Some(&maps)).unwrap(), fresh);
            // Only the steps from it on have cut anew.
            let mut alone = Cache::default();
            timeline_with(&p, &mut alone, Some(&maps)).unwrap();
            assert_eq!(cache.cuts, alone.cuts);
            assert_eq!(wood(&mut alone), told);
            assert_eq!(alone.cuts, cache.cuts);
        }
    }

    #[test]
    fn an_entry_that_changes_nothing_over_a_part_takes_what_it_had() {
        // A small plate at the corner, and a pocket of the L, far from it.
        let mut p = on_block(vec![drawn_pocket("far", 1, 1.0)]);
        p.design.as_mut().unwrap().models[0].size = [10.0, 10.0, 10.0];
        p.validate().unwrap();
        let t = timeline_with(&p, &mut Cache::default(), Some(&maps_of(&p, &[(1, plain_plate(10.0, 10.0, 8.0))]))).unwrap();
        let fresh = against::compare(&Grid::of(&p).unwrap().block(), &maps_of(&p, &[(1, plain_plate(10.0, 10.0, 8.0))]).find(&p.design.as_ref().unwrap().models[0], Grid::of(&p).unwrap(), 10.0).unwrap(), 0.05).unwrap();
        assert_eq!(t.steps[0].against[0].held, fresh);
        assert_eq!(t.models[0].end, fresh);
        let same = |a: &[f32], b: &[f32]| a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits());
        assert!(same(&t.snapshots[1].against, &t.snapshots[0].against));
        assert_eq!(t.snapshots[1].against_kinds, t.snapshots[0].against_kinds);
    }

    // What is named of a part at the end of the list.

    /// A part's shape of `kind` from (x0, y0) to (x1, y1), its floor at the
    /// part's bottom.
    fn wall_at(id: u32, kind: FeatureKind, rect: [f64; 4]) -> DesignRegion {
        let mut region = shape_at(id, rect, 0.0);
        region.feature.as_mut().unwrap().kind = kind;
        region
    }

    fn shape_of(t: &Timeline, id: u32) -> &against::Judged {
        t.models[0].shapes.iter().find(|s| s.shape == id).unwrap_or_else(|| panic!("shape {id}: {:?}", t.models[0].shapes))
    }

    /// A contour of the drawn shape `region`, right through or `depth` deep.
    fn contour(id: &str, region: u32, side: Side, depth: Option<f64>, tabs: bool) -> Step {
        Step {
            region_ids: vec![region],
            ..step(
                id,
                Task::Contour {
                    tabs_at: Vec::new(),
                    tabs_free: Vec::new(),
                    tabs_by: Default::default(),
                    side,
                    depth,
                    start_depth: 0.0,
                    tabs,
                    tool_id: Some("t-endmill".into()),
                },
            )
        }
    }

    #[test]
    fn a_pocket_rightly_cut_reads_as_cut_with_its_corners_as_places() {
        let t = checked(&on_block(vec![tied_pocket("tied", 20, 0.0)]));
        let pocket = shape_of(&t, 20);
        assert_eq!(pocket.verdict, against::Verdict::Cut, "{pocket:?}");
        assert!(pocket.share > 0.0 && pocket.share_inside == Some(0.0), "{pocket:?}");
        let places = &t.models[0].places;
        assert_eq!(places.count, 4, "the four corners: {places:?}");
        assert_eq!(places.largest.len(), 4);
        assert_eq!(places.largest[0].most, 4.0);
        // Never touched, it is not cut, and its floor is one place.
        let t = checked(&on_block(vec![]));
        assert_eq!(shape_of(&t, 20).verdict, against::Verdict::NotCut);
        assert_eq!(t.models[0].places.count, 1);
    }

    #[test]
    fn a_contour_through_with_tabs_holds_the_outline_in_as_many_places_as_it_has_tabs() {
        let p = with_shapes(
            vec![contour("round", 50, Side::Outside, None, true)],
            vec![drawn_at(50, [5.0, 5.0, 45.0, 35.0]), wall_at(51, FeatureKind::Outline, [5.0, 5.0, 45.0, 35.0])],
        );
        let t = checked(&p);
        let built = t.steps[0].part.as_deref().unwrap().as_ref().unwrap();
        let tabs: usize = built
            .notes
            .iter()
            .find_map(|n| n.split(" tabs ").next().and_then(|n| n.parse().ok()))
            .expect("the file says its tabs");
        let outline = shape_of(&t, 51);
        assert_eq!(outline.verdict, against::Verdict::InPart, "{outline:?}");
        let wall = outline.wall.clone().unwrap();
        assert_eq!(wall.places, tabs, "{wall:?}");
        assert!(wall.held > 0.0 && wall.held < wall.length && (wall.length - 140.0).abs() < 5.0, "{wall:?}");
        // No material is counted for the waste round the part: the one place is the pocket's floor.
        assert_eq!(t.models[0].places.count, 1, "{:?}", t.models[0].places);
        // Without tabs, free.
        let p = with_shapes(
            vec![contour("round", 50, Side::Outside, None, false)],
            vec![drawn_at(50, [5.0, 5.0, 45.0, 35.0]), wall_at(51, FeatureKind::Outline, [5.0, 5.0, 45.0, 35.0])],
        );
        assert_eq!(shape_of(&checked(&p), 51).verdict, against::Verdict::Cut);
    }

    /// The block's top with a window 12 mm square from (14, 9) of the part,
    /// right through, and no pocket.
    fn plate_with_window() -> Vec<Triangle> {
        use crate::geom::fixtures::rect;
        use crate::model::fixtures::cap_down;
        let (x0, y0, x1, y1) = (14.0, 9.0, 26.0, 21.0);
        let mut part = Vec::new();
        for piece in [rect(0.0, 0.0, 40.0, y0), rect(0.0, y1, 40.0, 30.0), rect(0.0, y0, x0, y1), rect(x1, y0, 40.0, y1)] {
            part.extend(cap(&piece, 10.0));
            part.extend(cap_down(&piece, 0.0));
        }
        part
    }

    #[test]
    fn a_window_cut_round_with_a_contour_is_free_though_its_slug_stands_and_one_not_cut_is_not_cut() {
        let shapes = || vec![drawn_at(53, [19.0, 14.0, 31.0, 26.0]), wall_at(52, FeatureKind::Area, [19.0, 14.0, 31.0, 26.0])];
        let window = |p: &Project| timeline_with(p, &mut Cache::default(), Some(&maps_of(p, &[(1, plate_with_window())]))).unwrap();
        let t = window(&with_shapes(vec![contour("round", 53, Side::Inside, None, false)], shapes()));
        let free = shape_of(&t, 52);
        assert_eq!(free.verdict, against::Verdict::Cut, "{free:?}");
        assert_eq!(free.wall.as_ref().unwrap().places, 0);
        // The slug stands, cut free.
        assert!(t.steps[0].warnings.iter().any(|w| w.starts_with("One piece is cut free")), "{:?}", t.steps[0].warnings);
        let t = window(&with_shapes(vec![], shapes()));
        assert_eq!(shape_of(&t, 52).verdict, against::Verdict::NotCut);
    }

    #[test]
    fn a_pocket_cut_by_an_inside_contour_alone_is_cut_in_part() {
        // A groove round inside the pocket's walls, down to its floor: the
        // middle of the floor stands, over some 37% of it.
        let p = with_shapes(vec![contour("groove", 54, Side::Inside, Some(4.0), false)], vec![drawn_at(54, [15.0, 13.0, 35.0, 27.0])]);
        let pocket = shape_of(&checked(&p), 20).clone();
        assert_eq!(pocket.verdict, against::Verdict::InPart, "{pocket:?}");
        assert!(pocket.share > 0.25 && pocket.share < 0.5, "{pocket:?}");
        assert_eq!(pocket.most, Some(4.0));
    }

    #[test]
    fn a_counterbore_cut_without_its_hole_has_its_own_floor_cut_and_the_hole_not() {
        use crate::geom::fixtures::circle;
        use crate::model::fixtures::counterbore;
        let mut p = with_shapes(
            vec![tied_pocket("bore", 55, 0.0)],
            vec![
                DesignRegion {
                    outer: circle(30.0, 20.0, 6.0, 64),
                    ..shape_at(55, [0.0; 4], 7.0)
                },
                DesignRegion {
                    outer: circle(30.0, 20.0, 3.0, 64),
                    feature: Some(Feature {
                        hole: Some(crate::project::HoleShape {
                            diameter: 6.0,
                            end: crate::project::HoleEnd::Flat,
                            angle: None,
                            tip: None,
                        }),
                        // Its material begins at the counterbore's floor.
                        top: Some(7.0),
                        ..shape_at(56, [0.0; 4], 2.0).feature.unwrap()
                    }),
                    ..shape_at(56, [0.0; 4], 2.0)
                },
            ],
        );
        p.design.as_mut().unwrap().models[0] = PlacedModel {
            size: [40.0, 40.0, 10.0],
            ..part(1, "block.step", [10.0, 0.0])
        };
        p.validate().unwrap();
        let t = timeline_with(&p, &mut Cache::default(), Some(&maps_of(&p, &[(1, counterbore(false))]))).unwrap();
        assert!(t.steps[0].errors.is_empty(), "{:?}", t.steps[0].errors);
        let bore = shape_of(&t, 55);
        assert_eq!(bore.verdict, against::Verdict::Cut, "{bore:?}");
        let hole = shape_of(&t, 56);
        assert_eq!((hole.verdict, hole.most), (against::Verdict::NotCut, Some(5.0)), "{hole:?}");
    }

    /// The counterbore part placed at (10, 0) on the block's board: the
    /// counterbore 12 mm wide down to 7 mm above the stock's bottom (55), a
    /// hole 6 mm wide below it at (30, 20), with a flat floor 2 mm above the
    /// bottom (56); a thread mill of 4.5 mm for M7×1; and these steps.
    fn on_the_counterbore(steps: Vec<Step>) -> Project {
        use crate::geom::fixtures::circle;
        let mut p = with_shapes(
            vec![],
            vec![
                DesignRegion {
                    outer: circle(30.0, 20.0, 6.0, 64),
                    ..shape_at(55, [0.0; 4], 7.0)
                },
                DesignRegion {
                    outer: circle(30.0, 20.0, 3.0, 64),
                    feature: Some(Feature {
                        hole: Some(crate::project::HoleShape {
                            diameter: 6.0,
                            end: crate::project::HoleEnd::Flat,
                            angle: None,
                            tip: None,
                        }),
                        top: Some(7.0),
                        ..shape_at(56, [0.0; 4], 2.0).feature.unwrap()
                    }),
                    ..shape_at(56, [0.0; 4], 2.0)
                },
            ],
        );
        p.design.as_mut().unwrap().models[0] = PlacedModel {
            size: [40.0, 40.0, 10.0],
            ..part(1, "block.step", [10.0, 0.0])
        };
        p.tools.push(crate::tools::Tool {
            id: "t-m7".into(),
            thread_diameter: Some(7.0),
            pitch: Some(1.0),
            flute_length: Some(15.0),
            tip_angle: Some(60.0),
            flutes: Some(3),
            cutting: vec![crate::tools::CuttingSettings::new(Material::HARDWOOD, 12000, 300.0, 100.0, 0.5, 1.0)],
            ..crate::tools::Tool::new("M7×1 Thread Mill", crate::tools::ToolKind::ThreadMill, 4.5)
        });
        p.steps = steps;
        p.validate().unwrap();
        p
    }

    /// An M7×1 thread tied to the model in shape 56.
    fn tied_m7(holes_there: bool) -> Step {
        Step {
            region_ids: vec![56],
            from_model: Some(FromModel::default()),
            ..step(
                "thread",
                Task::Thread {
                    diameter: 7.0,
                    pitch: 1.0,
                    hand: crate::project::Hand::Right,
                    depth: None,
                    start_depth: 0.0,
                    hole: None,
                    holes_there,
                    passes: Some(2),
                    spring: true,
                    looser: 0.0,
                    tool_id: Some("t-m7".into()),
                },
            )
        }
    }

    /// The counterbore and its hole pocketed to the part, then threaded: the
    /// thread bores the hole out past its wall to the thread's outer width,
    /// which the check against the part takes as asked for, in the step's
    /// words and the stock's picture alike, and the file says once. A
    /// thread typed deeper than the hole's floor still cuts into the part,
    /// and is said to. If this fails, every thread in a part's hole is told
    /// as a cut into the part, or a thread past the part's floor is not.
    #[test]
    fn a_threads_ring_beyond_the_parts_hole_is_asked_for_and_a_cut_below_its_floor_is_not() {
        use crate::model::fixtures::counterbore;
        let steps = || vec![tied_pocket("bore", 55, 0.0), tied_pocket("hole", 56, 0.0), tied_m7(false)];
        let p = on_the_counterbore(steps());
        let t = timeline_with(&p, &mut Cache::default(), Some(&maps_of(&p, &[(1, counterbore(false))]))).unwrap();
        for went in &t.steps {
            assert!(went.errors.is_empty(), "{}: {:?}", went.step_id, went.errors);
        }
        let thread = &t.steps[2];
        assert!(cut_into_said(thread).is_empty(), "{:?}", thread.warnings);
        assert_eq!(thread.against[0].cut_into, None);
        assert_eq!(t.models[0].end.cut_into, None);
        let notes = match thread.part.as_deref() {
            Some(Ok(built)) => built.notes.clone(),
            other => panic!("{other:?}"),
        };
        let said: Vec<&String> = notes.iter().filter(|n| n.contains("threaded wider than the part has it")).collect();
        assert_eq!(said.len(), 1, "{notes:?}");
        assert_eq!(
            said[0],
            "Shape 56 is threaded wider than the part has it, to the thread's outer width, 7 mm: the check against the part takes that as asked for."
        );
        // In the picture: 3.2 mm from the hole's centre, past its wall, the
        // ring is no cut.
        let after = t.snapshots.last().unwrap();
        let (ix, iy) = ((33.2 / t.cell) as usize, (20.0 / t.cell) as usize);
        let k = iy * t.nx + ix;
        assert_eq!(after.against_kinds[k] & (against::THIN_TIED | against::THIN_DRAWN), 0, "{}", after.against[k]);
        // Typed 1.5 mm deeper than the hole's floor, the holes ticked as
        // there: the thread cuts below the floor, into the part.
        let mut deeper = steps();
        deeper[2] = tied_m7(true);
        deeper[2].from_model.as_mut().unwrap().depths.insert(56, 9.5);
        let p = on_the_counterbore(deeper);
        let t = timeline_with(&p, &mut Cache::default(), Some(&maps_of(&p, &[(1, counterbore(false))]))).unwrap();
        let thread = &t.steps[2];
        assert!(thread.errors.is_empty(), "{:?}", thread.errors);
        let cut = thread.against[0].cut_into.expect("the thread cut below the hole's floor");
        assert!(cut.most > 1.0, "{cut:?}");
        assert_eq!(cut_into_said(thread).len(), 1, "{:?}", thread.warnings);
    }

    /// A drawn pocket 6.8 mm wide cut down the part's 6 mm hole, into its
    /// wall, before the thread: the thread's ring is asked only where the
    /// thread itself cut, so the pocket's cut into the wall stays a cut into
    /// the part at the end. If this fails, a thread excuses a gouge an
    /// earlier step made in the wall of the hole.
    #[test]
    fn a_threads_ring_does_not_excuse_an_earlier_cut_into_the_wall() {
        use crate::geom::fixtures::circle;
        use crate::model::fixtures::counterbore;
        let wide = DesignRegion {
            layer: 0,
            feature: None,
            outer: circle(30.0, 20.0, 3.4, 64),
            ..shape_at(57, [0.0; 4], 0.0)
        };
        let mut p = on_the_counterbore(vec![]);
        p.design.as_mut().unwrap().regions.push(wide);
        p.steps = vec![tied_pocket("bore", 55, 0.0), drawn_pocket("gouge", 57, 8.0), tied_m7(false)];
        p.validate().unwrap();
        let t = timeline_with(&p, &mut Cache::default(), Some(&maps_of(&p, &[(1, counterbore(false))]))).unwrap();
        for went in &t.steps {
            assert!(went.errors.is_empty(), "{}: {:?}", went.step_id, went.errors);
        }
        let end = t.models[0].end.cut_into.expect("the gouge stays a cut into the part");
        assert!(end.most > 4.0, "{end:?}");
    }

    #[test]
    fn a_floor_with_a_fillet_is_cut_with_the_fillets_material_apart() {
        use crate::model::fixtures::pocket_with_fillet;
        let p = with_shapes(vec![tied_pocket("floor", 57, 0.0)], vec![shape_at(57, [17.0, 15.0, 33.0, 25.0], 6.0)]);
        let t = timeline_with(&p, &mut Cache::default(), Some(&maps_of(&p, &[(1, pocket_with_fillet())]))).unwrap();
        let floor = shape_of(&t, 57);
        assert_eq!(floor.verdict, against::Verdict::Cut, "{floor:?}");
        let sloped = t.models[0].end.left_sloped.expect("the fillet's material");
        assert!(sloped.most > 1.0, "{sloped:?}");
        // Its material is not among the places.
        assert!(t.models[0].places.largest.iter().all(|place| place.at[0] > 17.0 && place.at[0] < 33.0), "{:?}", t.models[0].places);
    }

    #[test]
    fn two_parts_laid_over_one_another_overlap_on_the_timeline_and_two_side_by_side_do_not() {
        let mut p = on_block(vec![]);
        p.design.as_mut().unwrap().models.push(PlacedModel {
            size: [10.0, 10.0, 8.0],
            ..part(2, "over.step", [20.0, 15.0])
        });
        p.design.as_mut().unwrap().models.push(PlacedModel {
            size: [10.0, 10.0, 8.0],
            ..part(3, "beside.step", [48.0, 5.0])
        });
        p.validate().unwrap();
        let small = plain_plate(10.0, 10.0, 8.0);
        let maps = maps_of(&p, &[(1, plate_with_pocket()), (2, small.clone()), (3, small)]);
        let mut cache = Cache::default();
        let t = timeline_with(&p, &mut cache, Some(&maps)).unwrap();
        assert_eq!(t.overlaps.len(), 1, "{:?}", t.overlaps);
        // Kept with the maps, and the same from what is kept.
        assert_eq!(timeline_with(&p, &mut cache, Some(&maps)).unwrap().overlaps, t.overlaps);
        assert_eq!(t.overlaps[0].models, [1, 2]);
        assert!((t.overlaps[0].area - 100.0).abs() < 2.0, "{:?}", t.overlaps[0]);
        assert!((t.overlaps[0].at[0] - 25.0).abs() < 0.1 && (t.overlaps[0].at[1] - 20.0).abs() < 0.1);
    }

    #[test]
    fn the_ends_names_are_the_same_from_the_cache_as_from_a_fresh_run_and_made_again_when_a_step_changes() {
        let mut p = on_block(vec![tied_pocket("tied", 20, 0.0), drawn_pocket("drawn", 1, 1.0)]);
        let maps = maps_of(&p, &[(1, plate_with_pocket())]);
        let mut cache = Cache::default();
        let first = timeline_with(&p, &mut cache, Some(&maps)).unwrap();
        let again = timeline_with(&p, &mut cache, Some(&maps)).unwrap();
        assert_eq!(cache.redone, 0);
        assert_eq!(again.models, first.models);
        assert_eq!(first.models, timeline_with(&p, &mut Cache::default(), Some(&maps)).unwrap().models);
        assert_eq!(shape_of(&first, 20).verdict, against::Verdict::Cut);
        // The tied pocket suppressed: the pocket is not cut.
        p.steps[0].suppressed = true;
        let changed = timeline_with(&p, &mut cache, Some(&maps)).unwrap();
        assert_eq!(shape_of(&changed, 20).verdict, against::Verdict::NotCut);
        assert_eq!(changed.models, timeline_with(&p, &mut Cache::default(), Some(&maps)).unwrap().models);
    }

    /// A plate 40 by 30 and 10 high with a window right through it, from
    /// (x0, y0) to (x1, y1) of the part, as the triangles of its top and its
    /// bottom.
    fn plate_with_hole(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Triangle> {
        use crate::geom::fixtures::rect;
        use crate::model::fixtures::cap_down;
        let mut part = Vec::new();
        for piece in [rect(0.0, 0.0, 40.0, y0), rect(0.0, y1, 40.0, 30.0), rect(0.0, y0, x0, y1), rect(x1, y0, 40.0, y1)] {
            part.extend(cap(&piece, 10.0));
            part.extend(cap_down(&piece, 0.0));
        }
        part
    }

    /// The board with the block's place taken by `triangles`, the shapes and the steps.
    fn on_part(triangles: Vec<Triangle>, steps: Vec<Step>, shapes: Vec<DesignRegion>) -> Timeline {
        let p = with_shapes(steps, shapes);
        let t = timeline_with(&p, &mut Cache::default(), Some(&maps_of(&p, &[(1, triangles)]))).unwrap();
        for went in &t.steps {
            assert!(went.errors.is_empty(), "{}: {:?}", went.step_id, went.errors);
        }
        t
    }

    /// How many tabs a contour's file says it leaves.
    fn tabs_of(t: &Timeline, step: usize) -> usize {
        let built = t.steps[step].part.as_deref().unwrap().as_ref().unwrap();
        built
            .notes
            .iter()
            .find_map(|n| n.split(" tabs ").next().and_then(|n| n.parse().ok()))
            .unwrap_or(0)
    }

    #[test]
    fn a_window_cut_round_inside_with_tabs_is_held_in_as_many_places_as_the_file_has_tabs() {
        // The tester's case: a window 30 by 20 through a 40 by 30 plate at (5, 5).
        let t = on_part(
            plate_with_hole(5.0, 5.0, 35.0, 25.0),
            vec![contour("round", 53, Side::Inside, None, true)],
            vec![drawn_at(53, [10.0, 10.0, 40.0, 30.0]), wall_at(52, FeatureKind::Area, [10.0, 10.0, 40.0, 30.0])],
        );
        let tabs = tabs_of(&t, 0);
        assert!(tabs >= 3, "{tabs}");
        let window = shape_of(&t, 52);
        assert_eq!(window.verdict, against::Verdict::InPart, "{window:?}");
        let wall = window.wall.clone().unwrap();
        assert_eq!(wall.places, tabs, "{wall:?}");
        assert_eq!(wall.at.len(), tabs);
        assert!((wall.length - 100.0).abs() < 1e-6, "{wall:?}");
        assert!(wall.standing > 0.5 && wall.standing < 2.0, "the tabs' height: {wall:?}");
    }

    #[test]
    fn a_window_with_rounded_corners_cut_round_with_a_round_bit_is_free() {
        use crate::geom::fixtures::circle;
        // A window 20 by 14 whose corners are rounded with a radius of 1.6,
        // each in 8 straight pieces, cut round inside with a bit of 3.175.
        let (x0, y0, x1, y1, r) = (15.0, 13.0, 35.0, 27.0, 1.6);
        let mut ring: Vec<Point> = Vec::new();
        for (cx, cy, from) in [(x1 - r, y0 + r, -90.0f64), (x1 - r, y1 - r, 0.0), (x0 + r, y1 - r, 90.0), (x0 + r, y0 + r, 180.0)] {
            for k in 0..=8 {
                let a = (from + 90.0 * k as f64 / 8.0).to_radians();
                ring.push([cx + r * a.cos(), cy + r * a.sin()]);
            }
        }
        let _ = circle;
        let window = DesignRegion {
            outer: ring.clone(),
            ..wall_at(52, FeatureKind::Area, [0.0; 4])
        };
        let drawn = DesignRegion {
            outer: ring,
            ..drawn_at(53, [0.0; 4])
        };
        let t = on_part(plate_with_hole(10.0, 8.0, 30.0, 22.0), vec![contour("round", 53, Side::Inside, None, false)], vec![drawn, window]);
        let free = shape_of(&t, 52);
        assert_eq!((free.verdict, free.wall.as_ref().unwrap().places), (against::Verdict::Cut, 0), "{free:?}");
    }

    /// The test board, 100 by 80, with an end mill of `diameter` beside the others.
    fn with_bit(mut p: Project, diameter: f64) -> Project {
        p.design.as_mut().unwrap().width = 100.0;
        p.design.as_mut().unwrap().height = 80.0;
        let mut bit = Tool {
            id: format!("t-{diameter}"),
            flute_length: Some(22.0),
            ..Tool::new(format!("Ø{diameter}"), crate::tools::ToolKind::FlatEnd, diameter)
        };
        bit.cutting = p.tools[0].cutting.clone();
        p.tools.push(bit);
        p
    }

    #[test]
    fn an_l_shaped_part_cut_round_with_a_large_bit_is_free() {
        // The tester's case: an L, its inner corner left as a 12 mm bit leaves it.
        let l: Vec<Point> = [[0.0, 0.0], [40.0, 0.0], [40.0, 15.0], [20.0, 15.0], [20.0, 30.0], [0.0, 30.0]]
            .iter()
            .map(|q| [q[0] + 30.0, q[1] + 25.0])
            .collect();
        let part = {
            use crate::geom::fixtures::rect;
            use crate::model::fixtures::cap_down;
            let mut part = Vec::new();
            for piece in [rect(0.0, 0.0, 40.0, 15.0), rect(0.0, 15.0, 20.0, 30.0)] {
                part.extend(cap(&piece, 10.0));
                part.extend(cap_down(&piece, 0.0));
            }
            part
        };
        for diameter in [12.0, 12.7] {
            let mut cut = contour("round", 53, Side::Outside, None, false);
            if let Task::Contour { tool_id, .. } = &mut cut.task {
                *tool_id = Some(format!("t-{diameter}"));
            }
            let mut p = with_bit(on_block(vec![]), diameter);
            p.design.as_mut().unwrap().models[0] = PlacedModel {
                size: [40.0, 30.0, 10.0],
                ..part_at([30.0, 25.0])
            };
            p.design.as_mut().unwrap().regions.extend([
                DesignRegion {
                    outer: l.clone(),
                    ..drawn_at(53, [0.0; 4])
                },
                DesignRegion {
                    outer: l.clone(),
                    ..wall_at(52, FeatureKind::Outline, [0.0; 4])
                },
            ]);
            p.steps = vec![cut];
            p.validate().unwrap();
            let t = timeline_with(&p, &mut Cache::default(), Some(&maps_of(&p, &[(1, part.clone())]))).unwrap();
            assert!(t.steps[0].errors.is_empty(), "{:?}", t.steps[0].errors);
            let outline = shape_of(&t, 52);
            assert_eq!((outline.verdict, outline.wall.as_ref().unwrap().places), (against::Verdict::Cut, 0), "{diameter}: {outline:?}");
            assert!((outline.wall.as_ref().unwrap().length - 140.0).abs() < 1e-6);
        }
    }

    fn part_at(at: [f64; 2]) -> PlacedModel {
        part(1, "block.step", at)
    }

    #[test]
    fn a_round_part_cut_round_a_tenth_too_far_out_is_free_and_its_wall_is_as_long_as_its_outline() {
        use crate::geom::fixtures::circle;
        use crate::model::fixtures::{band, cap_down};
        let rim = circle(14.0, 14.0, 14.0, 64);
        let mut disc = band(&rim, 10.0, &rim, 0.0);
        disc.extend(cap(&rim, 10.0));
        disc.extend(cap_down(&rim, 0.0));
        let mut p = with_bit(on_block(vec![]), 3.175);
        p.design.as_mut().unwrap().models[0] = PlacedModel {
            size: [28.0, 28.0, 10.0],
            ..part_at([20.0, 20.0])
        };
        p.design.as_mut().unwrap().regions.extend([
            DesignRegion {
                outer: circle(34.0, 34.0, 14.1, 64),
                ..drawn_at(53, [0.0; 4])
            },
            DesignRegion {
                outer: circle(34.0, 34.0, 14.0, 64),
                ..wall_at(52, FeatureKind::Outline, [0.0; 4])
            },
        ]);
        p.steps = vec![contour("round", 53, Side::Outside, None, false)];
        p.validate().unwrap();
        let t = timeline_with(&p, &mut Cache::default(), Some(&maps_of(&p, &[(1, disc)]))).unwrap();
        let outline = shape_of(&t, 52);
        let wall = outline.wall.clone().unwrap();
        assert_eq!((outline.verdict, wall.places), (against::Verdict::Cut, 0), "{outline:?}");
        // Its outline of 64 straight pieces round a radius of 14.
        let around = 2.0 * 64.0 * 14.0 * (std::f64::consts::PI / 64.0).sin();
        assert!((wall.length - around).abs() < 0.01, "{wall:?} of {around}");
    }

    #[test]
    fn an_outline_not_cut_cut_on_three_sides_or_with_a_skin_left_says_so() {
        let outline = || wall_at(51, FeatureKind::Outline, [5.0, 5.0, 45.0, 35.0]);
        // Not cut at all.
        let t = checked(&with_shapes(vec![], vec![outline()]));
        assert_eq!(shape_of(&t, 51).verdict, against::Verdict::NotCut);
        // A line along three of its sides, right through, half the tool's width out.
        let p = board(vec![], &[vec![[3.45, 38.0], [3.45, 3.45], [46.55, 3.45], [46.55, 38.0]]]);
        let mut three = on_block(vec![]);
        three.design.as_mut().unwrap().regions.push(p.design.as_ref().unwrap().regions.last().unwrap().clone());
        three.design.as_mut().unwrap().regions.push(outline());
        three.steps = vec![through("three", vec![5], Side::On, false)];
        three.validate().unwrap();
        let t = checked(&three);
        let held = shape_of(&t, 51);
        assert_eq!((held.verdict, held.wall.as_ref().unwrap().places), (against::Verdict::InPart, 1), "{held:?}");
        assert!((held.wall.as_ref().unwrap().held - 40.0).abs() < 3.0, "the top side: {held:?}");
        // Round it 8 deep in a block 10 high: a skin of 2 holds it all round.
        let t = checked(&with_shapes(
            vec![contour("skin", 50, Side::Outside, Some(8.0), false)],
            vec![drawn_at(50, [5.0, 5.0, 45.0, 35.0]), outline()],
        ));
        let skin = shape_of(&t, 51);
        assert_eq!(skin.verdict, against::Verdict::NotCut, "{skin:?}");
        assert!((skin.wall.as_ref().unwrap().standing - 2.0).abs() < 1e-3, "{skin:?}");
    }

    #[test]
    fn a_small_pocket_rightly_cut_reads_as_cut_and_untouched_as_not_cut() {
        use crate::model::fixtures::plate_with;
        for side in [4.0, 3.5] {
            let pocket = shape_at(58, [23.0, 18.0, 23.0 + side, 18.0 + side], 6.0);
            let part = plate_with([18.0, 13.0, 18.0 + side, 13.0 + side]);
            let t = on_part(part.clone(), vec![tied_pocket("small", 58, 0.0)], vec![pocket.clone()]);
            let cut = shape_of(&t, 58);
            assert_eq!(cut.verdict, against::Verdict::Cut, "{side}: {cut:?}");
            assert_eq!(cut.share_inside, None);
            let t = on_part(part, vec![], vec![pocket]);
            assert_eq!(shape_of(&t, 58).verdict, against::Verdict::NotCut, "{side}");
        }
    }

    #[test]
    fn a_pocket_cut_nearly_to_its_floor_is_cut_in_part_and_not_not_cut() {
        let t = checked(&on_block(vec![tied_pocket("tied", 20, 0.5)]));
        let pocket = shape_of(&t, 20);
        assert_eq!(pocket.verdict, against::Verdict::InPart, "{pocket:?}");
        assert!(pocket.share == 1.0 && pocket.share_whole.unwrap() < 0.01, "only the corners stand whole: {pocket:?}");
        assert_eq!((pocket.most, pocket.most_inside), (Some(4.0), Some(0.5)), "the corners, and the floor: {pocket:?}");
        // Untouched it is not cut, at the whole height.
        let t = checked(&on_block(vec![]));
        let untouched = shape_of(&t, 20);
        assert_eq!((untouched.verdict, untouched.share_whole), (against::Verdict::NotCut, Some(1.0)), "{untouched:?}");
    }

    #[test]
    fn a_place_says_the_shape_whose_floor_it_lies_on() {
        let t = checked(&on_block(vec![]));
        let place = &t.models[0].places.largest[0];
        assert_eq!(place.shape, Some(20), "{place:?}");
        // The ring along the floor's walls is in no place: 276.6 of the floor's 280 mm².
        assert!((place.area - 276.61).abs() < 0.01, "{place:?}");
    }

    /// What a step says it cuts free, if anything.
    fn freed_said(went: &StepRun) -> Option<&String> {
        went.warnings.iter().find(|w| w.contains(" cut free, "))
    }

    #[test]
    fn a_part_cut_round_without_tabs_is_cut_loose_by_that_step_and_its_sentence_names_it() {
        let round = |tabs: bool| {
            with_shapes(vec![contour("round", 50, Side::Outside, None, tabs)], vec![drawn_at(50, [5.0, 5.0, 45.0, 35.0])])
        };
        let p = round(false);
        let maps = maps_of(&p, &[(1, plate_with_pocket())]);
        let mut cache = Cache::default();
        let t = timeline_with(&p, &mut cache, Some(&maps)).unwrap();
        let loose = t.models[0].cut_loose.clone().expect("cut loose");
        assert_eq!(loose.step_id, "round");
        assert!((loose.at[0] - 25.0).abs() < 0.1 && (loose.at[1] - 20.0).abs() < 0.1, "{loose:?}");
        assert!((loose.area - 1200.0).abs() < 5.0, "{loose:?}");
        assert_eq!(
            freed_said(&t.steps[0]).map(String::as_str),
            Some("The part \"block.step\" is cut free, about 40 by 30 mm, with its middle at X 25 Y 20 mm: it is loose once cut and can be thrown by the tool.")
        );
        // From what is kept, the same.
        let again = timeline_with(&p, &mut cache, Some(&maps)).unwrap();
        assert_eq!(cache.redone, 0);
        assert_eq!(again.models, t.models);
        assert_eq!(again.models, timeline_with(&p, &mut Cache::default(), Some(&maps)).unwrap().models);
        // Without the parts' maps, the sentence as it was.
        assert_eq!(
            freed_said(&timeline(&p).unwrap().steps[0]).map(String::as_str),
            Some("One piece is cut free, about 40 by 30 mm, with its middle at X 25 Y 20 mm: it is loose once cut and can be thrown by the tool.")
        );
        // With tabs, held: nothing is cut loose, and nothing said.
        let p = round(true);
        let t = timeline_with(&p, &mut Cache::default(), Some(&maps_of(&p, &[(1, plate_with_pocket())]))).unwrap();
        assert_eq!(t.models[0].cut_loose, None);
        assert_eq!(freed_said(&t.steps[0]), None);
    }

    #[test]
    fn the_slug_of_a_window_cut_round_is_a_piece_cut_free_and_not_the_part() {
        let t = on_part(
            plate_with_window(),
            vec![contour("round", 53, Side::Inside, None, false)],
            vec![drawn_at(53, [19.0, 14.0, 31.0, 26.0]), wall_at(52, FeatureKind::Area, [19.0, 14.0, 31.0, 26.0])],
        );
        assert_eq!(t.models[0].cut_loose, None);
        assert!(freed_said(&t.steps[0]).unwrap().starts_with("One piece is cut free, "), "{:?}", t.steps[0].warnings);
    }

    #[test]
    fn of_two_parts_on_one_board_only_the_one_cut_round_is_cut_loose() {
        let mut p = with_shapes(vec![contour("round", 60, Side::Outside, None, false)], vec![drawn_at(60, [48.0, 5.0, 58.0, 15.0])]);
        p.design.as_mut().unwrap().models.push(PlacedModel {
            size: [10.0, 10.0, 8.0],
            ..part(2, "small.step", [48.0, 5.0])
        });
        p.validate().unwrap();
        let t = timeline_with(&p, &mut Cache::default(), Some(&maps_of(&p, &[(1, plate_with_pocket()), (2, plain_plate(10.0, 10.0, 8.0))]))).unwrap();
        assert_eq!(t.models[0].cut_loose, None);
        assert_eq!(t.models[1].cut_loose.as_ref().map(|l| l.step_id.as_str()), Some("round"));
        assert!(freed_said(&t.steps[0]).unwrap().starts_with("The part \"small.step\" is cut free, about 10 by 10 mm"), "{:?}", t.steps[0].warnings);
    }

    #[test]
    fn a_part_cut_loose_with_a_strip_of_waste_still_joined_to_it_is_cut_loose() {
        // Cut round 5 mm wide of the block on its right.
        let p = with_shapes(vec![contour("round", 50, Side::Outside, None, false)], vec![drawn_at(50, [5.0, 5.0, 50.0, 35.0])]);
        let t = timeline_with(&p, &mut Cache::default(), Some(&maps_of(&p, &[(1, plate_with_pocket())]))).unwrap();
        let loose = t.models[0].cut_loose.clone().expect("cut loose with its strip");
        assert!((loose.area - 1350.0).abs() < 5.0, "{loose:?}");
        assert!((loose.at[0] - 27.5).abs() < 0.1, "{loose:?}");
    }

    #[test]
    fn pieces_cut_free_beside_a_part_are_said_after_it() {
        let piece = |x0: f64, w: f64| sim::Piece {
            cells: (w * 100.0) as usize,
            area: w * 10.0,
            bounds: [x0, 0.0, x0 + w, 10.0],
            first: 0,
            wide: true,
            edge: 0,
        };
        let freed = [piece(0.0, 40.0), piece(50.0, 5.0), piece(60.0, 3.0)];
        let whole = |names: &[&'static str]| sim::OfParts {
            whole: names.to_vec(),
            pieces_of: vec![],
        };
        let piece_of = |names: &[&'static str]| sim::OfParts {
            whole: vec![],
            pieces_of: names.to_vec(),
        };
        let none = sim::OfParts::default;
        assert_eq!(
            sim::cut_free_check_naming(&freed, &[whole(&["a.step"]), none(), none()]).unwrap(),
            "The part \"a.step\" is cut free, about 40 by 10 mm, with its middle at X 20 Y 5 mm: it is loose once cut and can be thrown by the tool. \
             2 more pieces are cut free, the largest about 5 by 10 mm, with its middle at X 52.5 Y 5 mm: they are loose once cut and can be thrown by the tool."
        );
        assert_eq!(
            sim::cut_free_check_naming(&freed[..2], &[none(), whole(&["b.step"])]).unwrap(),
            "The part \"b.step\" is cut free, about 5 by 10 mm, with its middle at X 52.5 Y 5 mm: it is loose once cut and can be thrown by the tool. \
             One more piece is cut free, about 40 by 10 mm, with its middle at X 20 Y 5 mm: it is loose once cut and can be thrown by the tool."
        );
        assert_eq!(
            sim::cut_free_check_naming(&freed[..1], &[whole(&["a.step", "b.step"])]).unwrap(),
            "The parts \"a.step\" and \"b.step\" are cut free together, about 40 by 10 mm, with its middle at X 20 Y 5 mm: they are loose once cut and can be thrown by the tool."
        );
        assert_eq!(
            sim::cut_free_check_naming(&freed, &[piece_of(&["a.step"]), piece_of(&["a.step"]), none()]).unwrap(),
            "2 pieces of the part \"a.step\" are cut free, the largest about 40 by 10 mm, with its middle at X 20 Y 5 mm: they are loose once cut and can be thrown by the tool. \
             One more piece is cut free, about 3 by 10 mm, with its middle at X 61.5 Y 5 mm: it is loose once cut and can be thrown by the tool."
        );
        assert_eq!(
            sim::cut_free_check_naming(&freed[..1], &[piece_of(&["a.step"])]).unwrap(),
            "A piece of the part \"a.step\" is cut free, about 40 by 10 mm, with its middle at X 20 Y 5 mm: it is loose once cut and can be thrown by the tool."
        );
        assert_eq!(sim::cut_free_check_naming(&freed[..1], &[none()]), sim::cut_free_check(&freed[..1], false));
    }

    /// A contour round the drawn shape 50 from (x0, y0) to (x1, y1), right
    /// through and without tabs, on the block with its map.
    fn round_shape(rects: &[[f64; 4]]) -> Timeline {
        let shapes: Vec<DesignRegion> = rects.iter().enumerate().map(|(k, r)| drawn_at(50 + k as u32, *r)).collect();
        let mut cut = contour("round", 50, Side::Outside, None, false);
        cut.region_ids = (0..rects.len() as u32).map(|k| 50 + k).collect();
        let p = with_shapes(vec![cut], shapes);
        timeline_with(&p, &mut Cache::default(), Some(&maps_of(&p, &[(1, plate_with_pocket())]))).unwrap()
    }

    #[test]
    fn a_part_partly_freed_is_said_to_be_a_piece_of_the_part_and_is_not_cut_loose() {
        // The tester's case: 60 % of the block cut round; and 52.5 %.
        for (x1, w) in [(29.0, "24"), (26.0, "21")] {
            let t = round_shape(&[[5.0, 5.0, x1, 35.0]]);
            assert_eq!(t.models[0].cut_loose, None, "{x1}");
            let said = freed_said(&t.steps[0]).unwrap();
            assert!(
                said.starts_with(&format!("A piece of the part \"block.step\" is cut free, about {w} by 30 mm")),
                "{x1}: {said}"
            );
        }
    }

    #[test]
    fn a_part_cut_in_two_by_one_step_is_two_pieces_of_the_part() {
        // Two halves with a strip between them wider than the bit.
        let t = round_shape(&[[5.0, 5.0, 23.0, 35.0], [28.0, 5.0, 45.0, 35.0]]);
        assert_eq!(t.models[0].cut_loose, None);
        let said = freed_said(&t.steps[0]).unwrap();
        assert!(said.starts_with("2 pieces of the part \"block.step\" are cut free, the largest about 18 by 30 mm"), "{said}");
        assert!(!said.contains("more piece"), "{said}");
    }

    #[test]
    fn a_whole_part_with_a_kerfs_worth_of_its_edge_cut_off_is_still_cut_loose() {
        // Cut round a tenth inside the block's left side; and 0.3 mm inside
        // all four.
        for rect in [[5.1, 5.0, 45.0, 35.0], [5.3, 5.3, 44.7, 34.7]] {
            let t = round_shape(&[rect]);
            let loose = t.models[0].cut_loose.clone().expect("cut loose");
            assert_eq!(loose.step_id, "round");
            assert!(freed_said(&t.steps[0]).unwrap().starts_with("The part \"block.step\" is cut free, "));
        }
        // A millimetre inside the left side is no longer the whole part.
        let t = round_shape(&[[6.0, 5.0, 45.0, 35.0]]);
        assert_eq!(t.models[0].cut_loose, None);
        assert!(freed_said(&t.steps[0]).unwrap().starts_with("A piece of the part \"block.step\" is cut free, "));
    }

    /// How long a list of 30 steps with 4 parts on a full board takes, from
    /// a fresh start and resumed after its last step is edited, with and
    /// without the check, and what the stocks kept weigh: `cargo test
    /// --release -p inlay-core a_list_of_thirty_steps -- --ignored --nocapture`.
    /// With `HOLDER_DIAMETER` set, the machine has a holder that wide.
    #[test]
    #[ignore]
    fn a_list_of_thirty_steps_with_four_parts_takes_a_time_that_is_printed() {
        let mut p = project();
        p.base.thickness = 10.0;
        p.machine.holder_diameter = std::env::var("HOLDER_DIAMETER").ok().map(|d| d.parse().unwrap());
        let design = p.design.as_mut().unwrap();
        design.width = 300.0;
        design.height = 200.0;
        design.regions = (0..30)
            .map(|k| drawn_at(100 + k, [10.0 + 9.5 * k as f64, 10.0 + 6.0 * (k % 25) as f64, 18.0 + 9.5 * k as f64, 18.0 + 6.0 * (k % 25) as f64]))
            .collect();
        design.models = [[2.0, 2.0], [152.0, 2.0], [2.0, 102.0], [152.0, 102.0]]
            .iter()
            .enumerate()
            .map(|(k, at)| PlacedModel {
                size: [145.0, 95.0, 8.0],
                ..part(k as u32 + 1, &format!("p{k}.step"), *at)
            })
            .collect();
        p.steps = (0..30).map(|k| drawn_pocket(&format!("s{k}"), 100 + k, 0.5 + 0.1 * (k % 5) as f64)).collect();
        // Each part's outline and its top as shapes, on its own layer.
        let design = p.design.as_mut().unwrap();
        design.layers = (0..=4)
            .map(|id| Layer {
                id,
                name: format!("layer {id}"),
                hidden: false,
                locked: id > 0,
                color: None,
                model: (id > 0).then_some(id),
            })
            .collect();
        let models = design.models.clone();
        for m in &models {
            let rect = [m.at[0], m.at[1], m.at[0] + 145.0, m.at[1] + 95.0];
            for (k, kind, floor) in [(0, FeatureKind::Outline, 0.0), (1, FeatureKind::Area, 8.0)] {
                let mut shape = shape_at(200 + 2 * m.id + k, rect, floor);
                shape.layer = m.id;
                let feature = shape.feature.as_mut().unwrap();
                feature.model = m.id;
                feature.kind = kind;
                design.regions.push(shape);
            }
        }
        p.validate().unwrap();
        let plate = plain_plate(145.0, 95.0, 8.0);
        let maps = maps_of(&p, &(1..=4).map(|id| (id, plate.clone())).collect::<Vec<_>>());
        let timed = |p: &Project, cache: &mut Cache, check: Option<&Maps>| {
            let start = std::time::Instant::now();
            let t = timeline_with(p, cache, check).unwrap();
            (start.elapsed(), t)
        };
        let (bare, _) = timed(&p, &mut Cache::default(), None);
        let mut cache = Cache::default();
        let (fresh, t) = timed(&p, &mut cache, Some(&maps));
        assert!(t.models.iter().all(|m| m.unchecked.is_none()));
        if let Task::Pocket { depth, .. } = &mut p.steps[29].task {
            *depth = 1.2;
        }
        let (resumed, resumed_t) = timed(&p, &mut cache, Some(&maps));
        assert_eq!(cache.redone, 1);
        assert!(resumed_t.models.iter().all(|m| m.shapes.len() == 2));
        // What the end's names take by themselves, on the stock at the end.
        let start = std::time::Instant::now();
        let stock = &cache.outcomes.values().find(|o| o.after.is_some()).unwrap().after.as_ref().unwrap().map;
        for model in &p.design.as_ref().unwrap().models {
            let map = maps.find(model, t.grid, 10.0).unwrap();
            let regions: Vec<(u32, Feature, Region)> = p
                .design
                .as_ref()
                .unwrap()
                .regions
                .iter()
                .filter(|r| r.feature.as_ref().is_some_and(|f| f.model == model.id))
                .map(|r| (r.id, r.feature.clone().unwrap(), p.design.as_ref().unwrap().placed_regions(&[r.id]).remove(0)))
                .collect();
            let shapes: Vec<against::Shape> = regions.iter().map(|(id, feature, region)| against::Shape { id: *id, feature, region, stretch: None }).collect();
            against::places(stock, map, 0.05);
            against::judge(stock, map, 0.05, 10.0, &shapes);
        }
        println!("the end's names of the 4 parts: {:?}", start.elapsed());
        let mut bare_cache = Cache::default();
        timed(&p, &mut bare_cache, None);
        if let Task::Pocket { depth, .. } = &mut p.steps[29].task {
            *depth = 1.3;
        }
        let (bare_resumed, _) = timed(&p, &mut bare_cache, None);
        let kept: usize = cache
            .outcomes
            .values()
            .filter_map(|o| o.after.as_ref())
            .map(|w| w.map.z.len() * 4 + w.owner.len() + w.cut_by.len())
            .sum();
        let stocks = cache.outcomes.values().filter(|o| o.after.is_some()).count();
        println!("{} by {} cells, 30 steps, 4 parts", t.grid.nx, t.grid.ny);
        println!("without the check: {bare:?} from a fresh start, {bare_resumed:?} resumed");
        println!("with the check: {fresh:?} from a fresh start, {resumed:?} resumed");
        println!("{stocks} stocks kept: {:.1} MB", kept as f64 / 1e6);
    }

    /// How long one part is compared over a full board, and what a snapshot
    /// weighs with the difference: `cargo test --release -p inlay-core
    /// the_comparison_over_a_full_board -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn the_comparison_over_a_full_board_takes_a_time_that_is_printed() {
        let grid = Grid::of_stock(300.0, 200.0);
        let placed = PlacedModel {
            size: [300.0, 200.0, 10.0],
            ..part(1, "board.step", [0.0, 0.0])
        };
        let mut triangles = plain_plate(300.0, 200.0, 10.0);
        triangles.extend(crate::model::fixtures::hill(100.0, 200).into_iter().map(|t| t.map(|q| [q[0] + 100.0, q[1] + 50.0, q[2]])));
        let map = ModelMap::new(&triangles, &placed, grid, 18.0).unwrap();
        let mut stock = grid.block();
        for (k, z) in stock.z.iter_mut().enumerate() {
            *z = -8.0 + 0.001 * (k % 7) as f32;
        }
        println!("{} by {} cells", grid.nx, grid.ny);
        let start = std::time::Instant::now();
        let compared = against::compare(&stock, &map, 0.05).unwrap();
        println!("compared: {:?}, {:?}", start.elapsed(), compared.left.map(|f| f.cells));
        let start = std::time::Instant::now();
        let before = against::heights_over(&stock, &map);
        let cut = against::cut_since(&before, &stock, &map, 0.05, |_| {});
        println!("what a step cut into it: {:?}, {cut:?}", start.elapsed());
        let stride = grid.nx.max(grid.ny).div_ceil(DISPLAY_CELLS);
        let start = std::time::Instant::now();
        let (worst, kinds) = against::thinned(&stock, &[&map], &[], &[], 0.05, stride);
        println!("thinned: {:?}, {} cells", start.elapsed(), worst.len());
        let heights = worst.len() * (4 + 1 + 4 + 4);
        let difference = worst.len() * 4 + kinds.len();
        println!(
            "a snapshot weighs {} bytes, {} of them the difference ({:.0} %)",
            heights + difference,
            difference,
            100.0 * difference as f64 / (heights + difference) as f64
        );
    }

    /// What the work of `work` reports, with what it gives.
    fn watched<T>(work: impl FnOnce() -> T) -> (T, Vec<progress::Report>) {
        let seen = Rc::new(std::cell::RefCell::new(Vec::new()));
        let into = seen.clone();
        let result = progress::watch(move |r| into.borrow_mut().push(r), work);
        let reports = seen.borrow().clone();
        (result, reports)
    }

    fn of(reports: &[progress::Report], stage: Stage) -> Vec<u32> {
        reports
            .iter()
            .filter(|r| r.stage == stage)
            .map(|r| r.done)
            .collect()
    }

    /// Every cutting is of something the list has just named: a plug's own
    /// board, a copy cut ahead, or the stock at a step. Never straight
    /// after a file was only worked out.
    fn every_cut_is_named(reports: &[progress::Report]) {
        let mut last = None;
        for r in reports {
            match r.stage {
                Stage::Cut => assert!(
                    matches!(last, Some(Stage::Plug | Stage::Ahead | Stage::Step)),
                    "a cut after {last:?}"
                ),
                Stage::Paths | Stage::Write | Stage::Fit => {}
                stage => last = Some(stage),
            }
        }
    }

    #[test]
    fn a_file_cut_ahead_is_said_to_be_also_when_it_was_kept() {
        let mut p = backer_project();
        p.steps.push(glue_up());
        // In one stretch of the list: a facing, then one that takes its
        // height from the stock as the first leaves it.
        p.steps.push(trim(2.0, 8.0));
        p.steps.push(Step {
            id: "trim2".into(),
            name: "trim2".into(),
            ..listed_trim(8.0)
        });
        p.validate().unwrap();
        let mut cache = Cache::default();
        let (_, first) = watched(|| timeline_with(&p, &mut cache, Some(&Maps::default())).unwrap());
        every_cut_is_named(&first);
        assert_eq!(of(&first, Stage::Ahead), vec![2]);
        assert_eq!(of(&first, Stage::Build), vec![0, 2, 3]);
        assert_eq!(of(&first, Stage::Step), vec![0, 1, 2, 3]);

        // The inlay changed: the list is gone through again from the start.
        // The first facing's file is kept, and is still cut ahead.
        p.steps[0].name = "renamed".into();
        let (_, again) = watched(|| timeline_with(&p, &mut cache, Some(&Maps::default())).unwrap());
        every_cut_is_named(&again);
        assert_eq!(of(&again, Stage::List), vec![0, 4]);
        assert_eq!(of(&again, Stage::Ahead), vec![2]);
        assert!(!of(&again, Stage::Build).contains(&2));
        assert_eq!(of(&again, Stage::Step), vec![0, 1, 2, 3]);
        // The cutting ahead comes before the stock is at the step after the glue-up.
        let ahead = again.iter().position(|r| r.stage == Stage::Ahead).unwrap();
        let at_two = again
            .iter()
            .position(|r| r.stage == Stage::Step && r.done == 2)
            .unwrap();
        assert!(ahead < at_two);
    }

    #[test]
    fn a_suppressed_step_is_reached_like_any_other() {
        let mut p = backer_project();
        p.steps.push(glue_up());
        let mut left_out = trim(2.0, 8.0);
        left_out.suppressed = true;
        p.steps.push(left_out);
        p.validate().unwrap();
        let (_, reports) = watched(|| timeline(&p).unwrap());
        assert_eq!(of(&reports, Stage::Step), vec![0, 1, 2]);
        // Nothing is worked out or cut for it.
        assert_eq!(of(&reports, Stage::Build), vec![0]);
        every_cut_is_named(&reports);
    }

    #[test]
    fn a_list_with_nothing_to_do_says_only_that_it_is_done() {
        let mut p = backer_project();
        p.steps.clear();
        let (_, reports) = watched(|| timeline(&p).unwrap());
        assert_eq!(
            reports,
            vec![progress::Report {
                stage: Stage::List,
                done: 0,
                total: 0
            }]
        );
    }

    #[test]
    fn the_list_says_which_step_it_is_at_as_it_goes() {
        let mut p = backer_project();
        p.steps.push(glue_up());
        p.steps.push(trim(2.0, 8.0));
        p.validate().unwrap();
        let (t, reports) = watched(|| timeline(&p).unwrap());
        // Watching changes nothing of what comes out.
        assert_eq!(t, timeline(&p).unwrap());

        // Every step is reached once, in the order of the list, counted in its steps.
        assert_eq!(of(&reports, Stage::Step), vec![0, 1, 2]);
        // It goes on from the start, once the plugs are made, and ends with all done.
        assert_eq!(of(&reports, Stage::List), vec![0, 3]);
        assert_eq!(reports.last().unwrap().stage, Stage::List);
        every_cut_is_named(&reports);
        // The inlay's plug is made first, then the files of the two steps that are cut.
        assert_eq!(of(&reports, Stage::Plug), vec![0]);
        assert_eq!(of(&reports, Stage::Build), vec![0, 2]);
        assert_eq!(reports[0].stage, Stage::Plug);
        for r in reports.iter().filter(|r| {
            matches!(
                r.stage,
                Stage::Step | Stage::Plug | Stage::Build | Stage::List
            )
        }) {
            assert_eq!(r.total, 3);
        }

        // A file is worked out, then written, then cut with: three files here, the plug and two on the stock.
        assert_eq!(of(&reports, Stage::Paths).len(), 3);
        assert!(of(&reports, Stage::Write).len() >= 3);
        // Each cutting starts at nothing and only goes on, short of its end.
        let mut cuts = 0;
        let mut last: Option<progress::Report> = None;
        for r in reports.iter().filter(|r| r.stage == Stage::Cut) {
            assert!(r.total > 0 && r.done < r.total, "{r:?}");
            match last {
                Some(before) if r.done != 0 => {
                    assert!(
                        r.done > before.done && r.total == before.total,
                        "{before:?} then {r:?}"
                    )
                }
                _ => {
                    assert_eq!(r.done, 0);
                    cuts += 1;
                }
            }
            last = Some(*r);
        }
        // The plug on its board, and the two steps on the stock.
        assert_eq!(cuts, 3);
        // The stock is cut with a step after the list says it is at that step.
        let first_step = reports.iter().position(|r| r.stage == Stage::Step).unwrap();
        assert!(reports[first_step + 1..]
            .iter()
            .any(|r| r.stage == Stage::Cut));
    }

    #[test]
    fn what_is_kept_from_last_time_is_not_reported_again() {
        let mut p = backer_project();
        p.steps.push(glue_up());
        p.steps.push(listed_trim(8.0));
        let mut cache = Cache::default();
        let (_, first) = watched(|| timeline_with(&p, &mut cache, Some(&Maps::default())).unwrap());
        assert_eq!(of(&first, Stage::Step), vec![0, 1, 2]);

        // Nothing changed: no step is done again. The files of the list are
        // still joined and written anew, and that is all that is said.
        let (_, again) = watched(|| timeline_with(&p, &mut cache, Some(&Maps::default())).unwrap());
        assert!(
            again
                .iter()
                .all(|r| matches!(r.stage, Stage::Write | Stage::List)),
            "{again:?}"
        );
        // It says only that all of it is done.
        assert_eq!(of(&again, Stage::List), vec![3]);

        // The last step changed: the list starts at it.
        if let Task::Facing { depth, .. } = &mut p.steps[2].task {
            *depth = 0.5;
        }
        let (_, changed) = watched(|| timeline_with(&p, &mut cache, Some(&Maps::default())).unwrap());
        assert_eq!(of(&changed, Stage::Step), vec![2]);
        assert_eq!(of(&changed, Stage::List), vec![2, 3]);
        assert_eq!(of(&changed, Stage::Build), vec![2]);
        assert_eq!(of(&changed, Stage::Plug), Vec::<u32>::new());
    }

    /// A Generate writes what a step tied to the model cut, `built` and the
    /// stock it was taken in, into the step: the stock is not taken through
    /// the list again for it, nor are the steps' files made again; a change
    /// to what the step cuts still is. If this fails, every Generate makes
    /// the next export or joined file work out the whole list again.
    #[test]
    fn what_a_step_was_last_generated_as_is_not_worked_out_again() {
        let mut p = crate::project::tests::sample_with_model_shapes();
        let mut cache = Cache::default();
        let first = timeline_with(&p, &mut cache, Some(&Maps::default())).unwrap();
        assert!(cache.redone > 0);
        let builds = cache.builds.len();
        let tie = p.steps.iter_mut().find(|s| s.id == "m-pocket").unwrap().from_model.as_mut().unwrap();
        tie.built = [(10, [0.0, 9.0])].into();
        tie.built_stock = Some(12.0);
        let again = timeline_with(&p, &mut cache, Some(&Maps::default())).unwrap();
        assert_eq!(cache.redone, 0);
        assert_eq!(cache.builds.len(), builds);
        assert_eq!(again, first);
        // What it cuts, changed: worked out again from it on.
        p.steps.iter_mut().find(|s| s.id == "m-pocket").unwrap().from_model.as_mut().unwrap().leave = 1.0;
        timeline_with(&p, &mut cache, Some(&Maps::default())).unwrap();
        assert!(cache.redone > 0);
    }
}


/// A pocket that clears only what is left, and what a step says that spends
/// its time where the material is gone already.
#[cfg(test)]
mod rest {
    use super::*;
    use crate::build::tests::{backer_project, big_end_mill, project, short_and_long, three_ops, vcarve_project};
    use crate::post::carvera;
    use crate::project::{DesignRegion, FacingStop, PassDirection, Pattern};
    use crate::tools::Material;

    fn pocket(id: &str, tools: &[&str], rest: bool) -> Step {
        Step {
            id: id.into(),
            name: id.into(),
            material: Material::HARDWOOD,
            region_ids: vec![0],
            color: None,
            setup: None,
            cut_out_tool_id: None,
            row_profiles: Default::default(),
            cut_overrides: Default::default(),
            suppressed: false,
            task: Task::Pocket {
                depth: 2.0,
                start_depth: 0.0,
                pattern: Pattern::Offset,
                direction: PassDirection::Longer,
                clearing_tool_ids: tools.iter().map(|t| t.to_string()).collect(),
                rest,
            },
            from_model: None,
        }
    }

    /// The test board, with a 6 mm end mill and a 1 mm one beside its own,
    /// and no steps.
    fn board() -> Project {
        let mut p = project();
        let mut fine = p.tools[0].clone();
        fine.id = "t-fine".into();
        fine.name = "Fine 1 mm".into();
        fine.diameter = 1.0;
        fine.cutting[0].stepover = 0.4;
        fine.cutting[0].stepdown = 0.5;
        p.tools.push(big_end_mill());
        p.tools.push(fine);
        p.steps.clear();
        p
    }

    /// The 30 by 20 mm rectangle cleared 2 mm deep with the 6 mm end mill,
    /// then a step of its own over it with the 1 mm one: the roadmap's case.
    fn wide_then_fine(rest: bool) -> Project {
        let mut p = board();
        p.steps = vec![pocket("wide", &["t-big"], false), pocket("fine", &["t-fine"], rest)];
        p
    }

    /// Both tools in one pocket: the 1 mm one goes only where the 6 mm one
    /// did not reach.
    fn one_pocket() -> Project {
        let mut p = board();
        p.steps = vec![pocket("wide", &["t-big", "t-fine"], false)];
        p
    }

    fn built(t: &Timeline, k: usize) -> &Built {
        t.steps[k].part.as_deref().unwrap().as_ref().unwrap()
    }

    /// The moves of a file, without the lines they stand on and the
    /// numbers of their tools, which a file joined with others has its own.
    fn feeds(built: &Built) -> Vec<Segment> {
        built
            .interpreted
            .segments
            .iter()
            .map(|s| Segment { line: 0, tool: 0, ..*s })
            .collect()
    }

    /// The material a step took off the stock, mm³, from the snapshots.
    fn removed(t: &Timeline, k: usize) -> f64 {
        let (a, b) = (&t.snapshots[k], &t.snapshots[k + 1]);
        a.heights.iter().zip(&b.heights).map(|(x, y)| (x - y).max(0.0) as f64).sum::<f64>() * t.cell * t.cell
    }

    /// A file simulated by itself on a fresh board of the stock's grid.
    fn cut_alone(built: &Built) -> HeightMap {
        let mut plain = built.clone();
        plain.gone = None;
        build::preview_built(plain).map
    }

    fn air_said(went: &StepRun) -> Option<&String> {
        went.warnings.iter().find(|w| w.contains("where the material is gone already"))
    }

    #[test]
    fn a_step_of_its_own_knows_nothing_of_the_step_before_it() {
        // Why a pocket needs to be told to clear only what is left: a step of
        // its own makes the same file whether or not a wider pocket was cut
        // over the same shapes before it, and runs it all again.
        let p = wide_then_fine(false);
        let t = timeline(&p).unwrap();
        let mut alone = board();
        alone.steps = vec![pocket("fine", &["t-fine"], false)];
        let fresh = build::build_pocket(&alone, "fine").unwrap();
        assert_eq!(feeds(built(&t, 1)), feeds(&fresh));
        let one = build::build_pocket(&one_pocket(), "wide").unwrap();
        let second = one.stats.per_tool.iter().find(|s| s.name == "Fine 1 mm").unwrap().minutes;
        let (wide, fine) = (built(&t, 0).stats.minutes, built(&t, 1).stats.minutes);
        eprintln!(
            "wide {wide:.2} min, {:.1} mm3; fine after it {fine:.2} min, {:.1} mm3; fine alone {:.2} min; fine as the second tool of one pocket {second:.2} min",
            removed(&t, 0),
            removed(&t, 1),
            fresh.stats.minutes
        );
        // Several times what the fine tool takes as the second of one pocket,
        assert!(fine > 4.0 * second, "{fine} against {second}");
        // for a small part of the material the wide step took.
        assert!(removed(&t, 1) < 0.05 * removed(&t, 0), "{} against {}", removed(&t, 1), removed(&t, 0));
    }

    #[test]
    fn a_step_that_runs_mostly_where_the_material_is_gone_says_so_and_names_the_setting() {
        let t = timeline(&wide_then_fine(false)).unwrap();
        let went = &t.steps[1];
        let (feed, air) = (went.feed_minutes.unwrap(), went.air_minutes.unwrap());
        eprintln!("fine after wide: {air:.2} of {feed:.2} min in the air, {:.1} %", 100.0 * air / feed);
        assert!(air >= AIR_MINUTES && air >= AIR_SHARE * feed, "{air} of {feed}");
        let said = air_said(went).unwrap();
        assert_eq!(
            said,
            &format!(
                "{} of its {} minutes of cutting run where the material is gone already when the list gets here. Set to Only what is left, the pocket goes only where material stands.",
                num(air),
                num(feed)
            )
        );
        // The wide step cut material nearly all the way, and says nothing.
        let wide = &t.steps[0];
        assert!(wide.air_minutes.unwrap() < 0.2 * wide.feed_minutes.unwrap(), "{wide:?}");
        assert!(air_said(wide).is_none());
    }

    #[test]
    fn the_roadmaps_case_twice_as_deep_says_so_of_twice_the_air() {
        let shallow = timeline(&wide_then_fine(false)).unwrap();
        let mut p = wide_then_fine(false);
        for step in &mut p.steps {
            if let Task::Pocket { depth, .. } = &mut step.task {
                *depth = 4.0;
            }
        }
        let deep = timeline(&p).unwrap();
        let (feed, air) = (deep.steps[1].feed_minutes.unwrap(), deep.steps[1].air_minutes.unwrap());
        eprintln!("fine after wide, 4 mm deep: {air:.2} of {feed:.2} min in the air, {:.1} %", 100.0 * air / feed);
        assert!(air_said(&deep.steps[1]).is_some(), "{air} of {feed}");
        assert!(air > 1.8 * shallow.steps[1].air_minutes.unwrap());
        assert!(air_said(&deep.steps[0]).is_none());
        // Set to what is left, it says nothing.
        if let Task::Pocket { rest, .. } = &mut p.steps[1].task {
            *rest = true;
        }
        let rest = timeline(&p).unwrap();
        assert!(air_said(&rest.steps[1]).is_none(), "{:?}", rest.steps[1].warnings);
    }

    /// The projects at hand in the tests: the project files of every version
    /// that have steps, and the test projects of the build.
    fn projects_at_hand() -> Vec<(String, Project)> {
        let mut found: Vec<(String, Project)> = Vec::new();
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        let mut names: Vec<_> = std::fs::read_dir(&folder)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| n.starts_with("project-v") && n.ends_with(".json"))
            .collect();
        names.sort();
        for name in names {
            let text = std::fs::read_to_string(folder.join(&name)).unwrap();
            if let Ok(p) = crate::project::project_from_file_json(&text) {
                if p.design.is_some() && !p.steps.is_empty() && !p.tools.is_empty() {
                    found.push((name, p));
                }
            }
        }
        found.push(("project()".into(), project()));
        found.push(("backer_project()".into(), backer_project()));
        found.push(("vcarve_project(true)".into(), vcarve_project(true)));
        found.push(("vcarve_project(false)".into(), vcarve_project(false)));
        found.push(("short_and_long()".into(), short_and_long()));
        found.push(("three_ops()".into(), three_ops()));
        found.push(("one pocket, two tools".into(), one_pocket()));
        found.push(("wide then fine, only what is left".into(), wide_then_fine(true)));
        found
    }

    #[test]
    fn of_the_projects_at_hand_only_a_pocket_cut_twice_says_it_runs_mostly_in_the_air() {
        let mut highest = (0.0, String::new());
        let mut taken = 0;
        let mut tripped: Vec<String> = Vec::new();
        // Each list is taken through on a thread of its own, as they do not depend on one
        // another: one after another they took two minutes. A thread hands back, of each
        // step, its id, its minutes and whether it says it runs in the air; what is said of
        // them, and judged, is in the order of the projects as before.
        let projects = projects_at_hand();
        let through: Vec<_> = std::thread::scope(|s| {
            let steps = |p| timeline(p).ok().map(|t| t.steps.iter().map(|w| (w.step_id.clone(), w.feed_minutes, w.air_minutes, air_said(w).is_some())).collect::<Vec<_>>());
            let at_work: Vec<_> = projects.iter().map(|(_, p)| s.spawn(move || steps(p))).collect();
            at_work.into_iter().map(|w| w.join().unwrap()).collect()
        });
        for ((name, _), steps) in projects.iter().zip(through) {
            let Some(steps) = steps else {
                eprintln!("{name}: the list could not be taken through");
                continue;
            };
            taken += 1;
            for (step_id, feed, air, said) in &steps {
                let (Some(feed), Some(air)) = (*feed, *air) else {
                    continue;
                };
                let share = if feed > 0.0 { air / feed } else { 0.0 };
                eprintln!("{name} | {step_id} | feed {feed:.2} min | air {air:.2} min | {:.1} %", 100.0 * share);
                if *said {
                    tripped.push(format!("{name} {step_id}"));
                } else if share > highest.0 {
                    highest = (share, format!("{name} {step_id}"));
                }
            }
        }
        eprintln!("highest share of those that say nothing: {:.1} % ({})", 100.0 * highest.0, highest.1);
        // But one: the projects with a model's shapes pocket the shape
        // "m-lost" a second time over, after "m-pocket" cleared it to the
        // same depth. That is what it is to say.
        assert!(!tripped.is_empty() && tripped.iter().all(|t| t.ends_with(" m-lost")), "{tripped:?}");
        assert!(taken >= 10, "{taken}");
    }

    #[test]
    fn set_to_what_is_left_the_fine_step_goes_only_into_the_corners() {
        let rest = timeline(&wide_then_fine(true)).unwrap();
        let went = &rest.steps[1];
        let file = built(&rest, 1);
        assert!(went.problems.is_empty(), "{:?}", went.problems);
        assert!(went.errors.is_empty() && rest.files[0].complete, "{:?}", went.errors);
        assert!(air_said(went).is_none(), "{:?}", went.warnings);
        let one = build::build_pocket(&one_pocket(), "wide").unwrap();
        let second = one.stats.per_tool.iter().find(|s| s.name == "Fine 1 mm").unwrap().minutes;
        let plain = built(&timeline(&wide_then_fine(false)).unwrap(), 1).stats.minutes;
        let minutes = file.stats.minutes;
        eprintln!(
            "fine set to what is left: {minutes:.2} min, of it {:.2} of {:.2} min at a feed in the air; as the second tool of one pocket {second:.2}; plain {plain:.2}",
            went.air_minutes.unwrap(),
            went.feed_minutes.unwrap()
        );
        assert!(minutes < 2.0 && minutes < plain / 4.0, "{minutes} against {plain}");
        // Its moves at a feed stay within 4 mm of the rectangle's corners.
        let corners = [[5.0, 5.0], [35.0, 5.0], [35.0, 25.0], [5.0, 25.0]];
        for s in file.interpreted.segments.iter().filter(|s| !s.rapid) {
            for q in [s.from, s.to] {
                let near = corners.iter().any(|c| (q[0] - c[0]).abs() <= 4.0 && (q[1] - c[1]).abs() <= 4.0);
                assert!(near, "a move at {q:?}, line {}", s.line);
            }
        }
        // After it the rectangle is at -2 everywhere the one pocket with
        // both tools leaves it there, but within a cell or two of the walls.
        let after = cut_alone(rest.files[0].built.as_ref().unwrap());
        let both = cut_alone(&one);
        let (mut wanted, mut missed) = (0, 0);
        for iy in 0..after.ny {
            for ix in 0..after.nx {
                let [x, y] = after.centre(ix, iy);
                if x < 5.1 || x > 34.9 || y < 5.1 || y > 24.9 {
                    continue;
                }
                if both.at(ix, iy) < -1.98 {
                    wanted += 1;
                    if after.at(ix, iy) > -1.98 {
                        missed += 1;
                    }
                }
            }
        }
        eprintln!("{missed} of {wanted} cells the one pocket cuts to the floor are not");
        assert!(missed * 10_000 < wanted, "{missed} of {wanted}");
    }

    /// A shape added to the board's drawing, as region `id`.
    fn with_region(p: &mut Project, id: u32, outer: Vec<[f64; 2]>) {
        p.design.as_mut().unwrap().regions.push(DesignRegion {
            open: false,
            id,
            color: None,
            layer: 0,
            outer,
            holes: vec![],
            feature: None,
        });
    }

    /// The moves at a feed of a file along the track the 1 mm tool's centre
    /// takes round the rectangle, half a millimetre in from its walls: the
    /// finishing pass. The roughing stays the allowance further in.
    fn on_the_track(built: &Built) -> Vec<Segment> {
        let on = |q: [f64; 3]| {
            ((q[0] - 5.5).abs() < 1e-6 || (q[0] - 34.5).abs() < 1e-6) && (5.5 - 1e-6..=24.5 + 1e-6).contains(&q[1])
                || ((q[1] - 5.5).abs() < 1e-6 || (q[1] - 24.5).abs() < 1e-6) && (5.5 - 1e-6..=34.5 + 1e-6).contains(&q[0])
        };
        feeds(built).into_iter().filter(|s| !s.rapid && on(s.from) && on(s.to)).collect()
    }

    fn length(segments: &[Segment]) -> f64 {
        segments.iter().map(|s| ((s.to[0] - s.from[0]).powi(2) + (s.to[1] - s.from[1]).powi(2) + (s.to[2] - s.from[2]).powi(2)).sqrt()).sum()
    }

    #[test]
    fn after_a_small_cut_inside_it_its_walls_are_finished_as_the_plain_pockets_are() {
        // A 2 mm square in the middle of the rectangle pocketed first: the
        // walls stand all round, and are finished all round.
        let made = |rest: bool| {
            let mut p = board();
            with_region(&mut p, 2, vec![[19.0, 14.0], [21.0, 14.0], [21.0, 16.0], [19.0, 16.0]]);
            let mut patch = pocket("patch", &["t-fine"], false);
            patch.region_ids = vec![2];
            p.steps = vec![patch, pocket("fine", &["t-fine"], rest)];
            timeline(&p).unwrap()
        };
        let (rest, plain) = (made(true), made(false));
        assert!(rest.steps[1].problems.is_empty() && rest.steps[1].errors.is_empty(), "{:?}", rest.steps[1]);
        let (finished, as_plain) = (on_the_track(built(&rest, 1)), on_the_track(built(&plain, 1)));
        assert!(!finished.is_empty());
        assert!((length(&finished) - length(&as_plain)).abs() < 0.01 * length(&as_plain), "{} against {}", length(&finished), length(&as_plain));
        // The board comes out the same as after the plain pocket, walls and all.
        assert_eq!(rest.snapshots.last(), plain.snapshots.last());
    }

    #[test]
    fn in_the_roadmaps_case_the_walls_are_finished_only_in_the_corners() {
        let rest = timeline(&wide_then_fine(true)).unwrap();
        let file = built(&rest, 1);
        let finished = on_the_track(file);
        assert!(!finished.is_empty());
        // Nowhere along the middle of a wall, where the wide step finished it.
        for s in &finished {
            for q in [s.from, s.to] {
                let middle = (12.0..=28.0).contains(&q[0]) || (12.0..=18.0).contains(&q[1]);
                assert!(!middle, "finished at {q:?}");
            }
        }
        // Every corner is.
        for c in [[5.5, 5.5], [34.5, 5.5], [34.5, 24.5], [5.5, 24.5]] {
            assert!(
                finished.iter().any(|s| (s.to[0] - c[0]).abs() < 3.0 && (s.to[1] - c[1]).abs() < 3.0),
                "the corner at {c:?}"
            );
        }
        // And the board comes out as after the plain pocket.
        let plain = timeline(&wide_then_fine(false)).unwrap();
        assert_eq!(rest.snapshots.last(), plain.snapshots.last());
    }

    #[test]
    fn a_shape_over_the_edge_of_the_board_with_nothing_cut_is_cleared_and_finished_as_the_plain_pocket_does() {
        let mut p = board();
        with_region(&mut p, 2, vec![[50.0, 20.0], [65.0, 20.0], [65.0, 30.0], [50.0, 30.0]]);
        let mut over = pocket("over", &["t-fine"], true);
        over.region_ids = vec![2];
        let mut plain = p.clone();
        plain.steps = vec![Step { task: pocket("over", &["t-fine"], false).task, ..over.clone() }];
        let own = build::build_pocket(&plain, "over").unwrap();
        // First in the list, and after a pocket elsewhere.
        for steps in [vec![over.clone()], vec![pocket("wide", &["t-big"], false), over.clone()]] {
            p.steps = steps;
            let t = timeline(&p).unwrap();
            let k = t.steps.len() - 1;
            assert_eq!(feeds(built(&t, k)), feeds(&own));
        }
    }

    #[test]
    fn it_says_how_thin_the_material_is_that_it_does_not_see() {
        // The test board's grid is of 0.05 mm cells.
        let t = timeline(&wide_then_fine(true)).unwrap();
        let said = "Material thinner than 0.1 mm along a wall an earlier step cut is not seen, and is left.";
        assert_eq!(built(&t, 1).notes, vec![said.to_string()]);
        assert!(!built(&t, 1).warnings.iter().any(|w| w.contains("thinner")), "{:?}", built(&t, 1).warnings);
        // A note, not a warning: the step says nothing that needs looking at.
        assert!(t.steps[1].warnings.is_empty(), "{:?}", t.steps[1].warnings);
        // First in the list, with nothing cut, there is nothing it does not see.
        let mut first = board();
        first.steps = vec![pocket("fine", &["t-fine"], true)];
        assert!(built(&timeline(&first).unwrap(), 0).notes.is_empty());
        // A board near the most the machine takes is simulated on cells of
        // 0.17 mm.
        let mut big = wide_then_fine(true);
        let design = big.design.as_mut().unwrap();
        (design.width, design.height) = (290.0, 190.0);
        assert!((crate::against::Grid::of(&big).unwrap().cell - 0.17).abs() < 1e-9);
        let t = timeline(&big).unwrap();
        assert_eq!(
            built(&t, 1).notes,
            vec!["Material thinner than 0.34 mm along a wall an earlier step cut is not seen, and is left.".to_string()]
        );
        // And said with nothing left, after the board is faced below the floor.
        big.steps = vec![faced(2.5), pocket("fine", &["t-fine"], true)];
        let t = timeline(&big).unwrap();
        assert!(t.steps[0].errors.is_empty(), "{:?}", t.steps[0].errors);
        assert_eq!(built(&t, 1).warnings, vec![build::rest_nothing_left(0.17)]);
        assert!(built(&t, 1).warnings[0].ends_with("Material thinner than 0.34 mm along a wall an earlier step cut is not seen, and is left."));
    }

    #[test]
    fn its_file_forgotten_it_is_built_again_on_the_stock_at_its_place() {
        // The three in one file; the last changed, the list goes on from
        // after the second, whose file is then not kept.
        let mut p = wide_then_fine(true);
        let mut after = pocket("after", &["t-big"], false);
        after.region_ids = vec![1];
        p.steps.push(after);
        let mut cache = Cache::default();
        timeline_with(&p, &mut cache, None).unwrap();
        // Kept, only the step changed is done again.
        if let Task::Pocket { depth, .. } = &mut p.steps[2].task {
            *depth = 1.5;
        }
        let warm = timeline_with(&p, &mut cache, None).unwrap();
        assert_eq!(cache.redone, 1);
        assert_eq!(warm, timeline_with(&p, &mut Cache::default(), None).unwrap());
        // Forgotten, it is built on the stock as the wide step left it, not
        // as it left it itself.
        cache.drop_builds();
        if let Task::Pocket { depth, .. } = &mut p.steps[2].task {
            *depth = 1.0;
        }
        let warm = timeline_with(&p, &mut cache, None).unwrap();
        let cold = timeline_with(&p, &mut Cache::default(), None).unwrap();
        assert_eq!(warm, cold);
        assert!(!built(&warm, 1).interpreted.segments.is_empty());
        // A facing that takes its height from the stock, the same.
        let mut p = board();
        let mut face = faced(0.5);
        if let Task::Facing { above_auto, .. } = &mut face.task {
            *above_auto = true;
        }
        p.steps = vec![pocket("wide", &["t-big"], false), face, pocket("after", &["t-big"], false)];
        let mut cache = Cache::default();
        timeline_with(&p, &mut cache, None).unwrap();
        cache.drop_builds();
        if let Task::Pocket { depth, .. } = &mut p.steps[2].task {
            *depth = 1.0;
        }
        assert_eq!(timeline_with(&p, &mut cache, None).unwrap(), timeline_with(&p, &mut Cache::default(), None).unwrap());
    }

    fn set_depth(step: &mut Step, to: f64) {
        if let Task::Pocket { depth, .. } = &mut step.task {
            *depth = to;
        }
    }

    #[test]
    fn a_second_set_to_what_is_left_sees_what_the_first_cut() {
        // The wide pocket 2 mm deep, the corners taken 1 mm down by the fine
        // tool, then to the floor by it again.
        let mut p = board();
        let mut half = pocket("half", &["t-fine"], true);
        set_depth(&mut half, 1.0);
        p.steps = vec![pocket("wide", &["t-big"], false), half, pocket("fine", &["t-fine"], true)];
        let mut cache = Cache::default();
        let t = timeline_with(&p, &mut cache, None).unwrap();
        assert!(t.steps.iter().all(|s| s.errors.is_empty() && s.problems.is_empty()), "{:?}", t.steps);
        // It starts below where the first left the corners: its first pass
        // is the one below 1 mm.
        assert!((first_pass(built(&t, 2)) + 1.5).abs() < 1e-6, "{}", first_pass(built(&t, 2)));
        assert!(!built(&t, 1).interpreted.segments.is_empty() && !built(&t, 2).interpreted.segments.is_empty());
        // The first deeper: the second starts deeper too, and the list kept
        // comes to the same as a fresh one.
        set_depth(&mut p.steps[1], 1.5);
        let deeper = timeline_with(&p, &mut cache, None).unwrap();
        assert_eq!(deeper, timeline_with(&p, &mut Cache::default(), None).unwrap());
        assert!((first_pass(built(&deeper, 2)) + 2.0).abs() < 1e-6, "{}", first_pass(built(&deeper, 2)));
        assert_ne!(feeds(built(&deeper, 2)), feeds(built(&t, 2)));
        // And the board comes out as after the plain pockets.
        let mut plain = p.clone();
        for step in &mut plain.steps {
            if let Task::Pocket { rest, .. } = &mut step.task {
                *rest = false;
            }
        }
        assert_eq!(deeper.snapshots.last(), timeline(&plain).unwrap().snapshots.last());
    }

    #[test]
    fn in_a_file_after_a_step_done_by_hand_it_follows_a_change_in_the_file_before() {
        let mut inlay = project().steps.remove(0);
        inlay.region_ids = vec![1];
        let glue = Step {
            id: "glue".into(),
            name: "Glue".into(),
            region_ids: vec![],
            task: Task::Glue { inlay_id: "j".into() },
            ..pocket("glue", &[], false)
        };
        let mut p = board();
        p.steps = vec![pocket("wide", &["t-big"], false), inlay, glue, pocket("fine", &["t-fine"], true)];
        let mut cache = Cache::default();
        let before = timeline_with(&p, &mut cache, None).unwrap();
        assert_eq!(before.files.len(), 2);
        set_depth(&mut p.steps[0], 1.0);
        let warm = timeline_with(&p, &mut cache, None).unwrap();
        assert_eq!(warm, timeline_with(&p, &mut Cache::default(), None).unwrap());
        assert_ne!(feeds(built(&warm, 3)), feeds(built(&before, 3)));
        // And back.
        set_depth(&mut p.steps[0], 2.0);
        assert_eq!(timeline_with(&p, &mut cache, None).unwrap(), before);
    }

    #[test]
    fn started_below_the_top_it_leaves_the_board_as_the_plain_pocket_does() {
        // Set to start 0.5 mm down, 2 mm deep, after the wide pocket 1 mm
        // deep, and after it 2 mm deep.
        for wide in [1.0, 2.0] {
            let made = |rest: bool| {
                let mut p = wide_then_fine(rest);
                set_depth(&mut p.steps[0], wide);
                if let Task::Pocket { start_depth, .. } = &mut p.steps[1].task {
                    *start_depth = 0.5;
                }
                timeline(&p).unwrap()
            };
            let (rest, plain) = (made(true), made(false));
            assert!(rest.steps[1].errors.is_empty(), "{:?}", rest.steps[1].errors);
            assert_eq!(rest.snapshots.last(), plain.snapshots.last(), "after the wide pocket {wide} mm deep");
            assert!(first_pass(built(&rest, 1)) <= -1.0 + 1e-9, "{}", first_pass(built(&rest, 1)));
        }
    }

    #[test]
    fn tied_to_the_model_with_material_left_on_the_floors_it_counts_that_material_as_gone() {
        // "m-pocket" leaves 0.5 mm above each floor; the same step again, set
        // to what is left, finds nothing it can reach.
        let text = include_str!("../tests/fixtures/project-v12-levels.json");
        let mut p = crate::project::project_from_file_json(text).unwrap();
        let at = p.steps.iter().position(|s| s.id == "m-pocket").unwrap();
        let tie = p.steps[at].from_model.as_ref().unwrap();
        assert!(tie.leave == 0.0 && tie.level_cuts[&13].len() == 2, "said by the ends typed: {tie:?}");
        let before = timeline(&p).unwrap();
        let mut again = p.steps[at].clone();
        again.id = "m-again".into();
        again.name = "m-again".into();
        if let Task::Pocket { rest, .. } = &mut again.task {
            *rest = true;
        }
        p.steps.insert(at + 1, again);
        p.validate().unwrap();
        let t = timeline(&p).unwrap();
        let went = &t.steps[at + 1];
        assert!(went.errors.is_empty() && went.problems.is_empty(), "{went:?}");
        assert!(air_said(went).is_none(), "{:?}", went.warnings);
        assert!(built(&t, at + 1).interpreted.segments.is_empty(), "{}", built(&t, at + 1).gcode);
        assert_eq!(t.snapshots.last(), before.snapshots.last());
    }

    #[test]
    fn a_slot_the_wide_tool_cannot_enter_is_cleared_whole() {
        // A slot 4 mm wide off the rectangle's top: the 6 mm tool does not go in.
        let mut p = wide_then_fine(true);
        let design = p.design.as_mut().unwrap();
        design.regions.push(DesignRegion {
            open: false,
            id: 2,
            color: None,
            layer: 0,
            outer: vec![[18.0, 24.0], [22.0, 24.0], [22.0, 33.0], [18.0, 33.0]],
            holes: vec![],
            feature: None,
        });
        for step in &mut p.steps {
            step.region_ids = vec![0, 2];
        }
        let t = timeline(&p).unwrap();
        assert!(t.steps[1].problems.is_empty(), "{:?}", t.steps[1].problems);
        let after = cut_alone(t.files[0].built.as_ref().unwrap());
        // Every cell more than the fine tool's radius from the slot's walls
        // is at the floor.
        for iy in 0..after.ny {
            for ix in 0..after.nx {
                let [x, y] = after.centre(ix, iy);
                if (18.55..=21.45).contains(&x) && (25.0..=32.45).contains(&y) {
                    assert!(after.at(ix, iy) < -1.98, "material at {x} {y}: {}", after.at(ix, iy));
                }
            }
        }
    }

    #[test]
    fn it_follows_the_steps_above_it_when_they_change() {
        let mut p = wide_then_fine(true);
        let mut cache = Cache::default();
        let first = timeline_with(&p, &mut cache, None).unwrap();
        let corners = built(&first, 1).stats.minutes;
        // The wide step shallower: nothing is at the floor, and all of it is
        // cleared, from where the material stands.
        if let Task::Pocket { depth, .. } = &mut p.steps[0].task {
            *depth = 1.0;
        }
        let shallower = timeline_with(&p, &mut cache, None).unwrap();
        assert_eq!(shallower, timeline_with(&p, &mut Cache::default(), None).unwrap());
        let whole = built(&shallower, 1).stats.minutes;
        assert!(whole > 3.0 * corners, "{whole} against {corners}");
        // Suppressed, the wide step cuts nothing: the fine one clears all of it,
        // as the plain pocket does.
        p.steps[0].suppressed = true;
        let alone = timeline_with(&p, &mut cache, None).unwrap();
        assert_eq!(alone, timeline_with(&p, &mut Cache::default(), None).unwrap());
        let mut plain = board();
        plain.steps = vec![pocket("fine", &["t-fine"], false)];
        assert_eq!(feeds(built(&alone, 1)), feeds(&build::build_pocket(&plain, "fine").unwrap()));
        // And back: the corners again.
        p.steps[0].suppressed = false;
        if let Task::Pocket { depth, .. } = &mut p.steps[0].task {
            *depth = 2.0;
        }
        let back = timeline_with(&p, &mut cache, None).unwrap();
        assert_eq!(back, first);
        // Taken away, the same as suppressed.
        p.steps.remove(0);
        let gone = timeline_with(&p, &mut cache, None).unwrap();
        assert_eq!(feeds(built(&gone, 0)), feeds(&build::build_pocket(&plain, "fine").unwrap()));
    }

    /// The highest level a file's moves at a feed run at: its first depth pass.
    fn first_pass(built: &Built) -> f64 {
        built
            .interpreted
            .segments
            .iter()
            .filter(|s| !s.rapid && (s.from[2] - s.to[2]).abs() < 1e-9)
            .map(|s| s.from[2])
            .fold(f64::NEG_INFINITY, f64::max)
    }

    /// The whole stock faced `depth` deep with the 6 mm end mill.
    fn faced(depth: f64) -> Step {
        Step {
            region_ids: vec![],
            task: Task::Facing {
                start_depth: 0.0,
                above: 0.0,
                above_auto: false,
                depth,
                margin: 0.0,
                margin_auto: false,
                stop: FacingStop::Edge,
                stop_past: 0.0,
                pattern: Pattern::Raster,
                direction: PassDirection::Longer,
                tool_id: Some("t-big".into()),
            },
            ..pocket("face", &[], false)
        }
    }

    #[test]
    fn it_starts_on_the_highest_material_left_over_its_shapes() {
        // Faced 1 mm down first: the passes above that would go through air.
        let mut p = board();
        p.steps = vec![faced(1.0), pocket("fine", &["t-fine"], true)];
        let t = timeline(&p).unwrap();
        assert!(t.steps.iter().all(|s| s.errors.is_empty() && s.problems.is_empty()), "{:?}", t.steps);
        let file = built(&t, 1);
        assert!((first_pass(file) + 1.5).abs() < 1e-6, "{}", first_pass(file));
        // The plain pocket starts at the surface, 0.5 mm down.
        let mut plain = board();
        plain.steps = vec![pocket("fine", &["t-fine"], false)];
        let own = build::build_pocket(&plain, "fine").unwrap();
        assert!((first_pass(&own) + 0.5).abs() < 1e-6, "{}", first_pass(&own));
        assert!(file.stats.minutes < 0.6 * own.stats.minutes, "{} against {}", file.stats.minutes, own.stats.minutes);
        // By itself it is simulated with the material above its start gone where
        // its tool goes,
        let preview = build::preview_built(file.clone());
        assert!(preview.problems.is_empty(), "{:?}", preview.problems);
        assert!(preview.map.sample(20.0, 15.0).unwrap() < -1.98);
        assert!(preview.map.sample(5.5, 15.0).unwrap() < -1.98);
        // and not in the corners, where it does not: there the step's own
        // start is the top of the board.
        for [x, y] in [[5.07, 5.07], [34.93, 24.93], [5.07, 24.93], [34.93, 5.07]] {
            assert_eq!(preview.map.sample(x, y), Some(0.0), "at {x} {y}");
        }
        // Outside its shapes, the board is whole.
        assert_eq!(preview.map.sample(20.0, 30.0), Some(0.0));
    }

    #[test]
    fn first_in_the_list_it_clears_everything_as_the_plain_pocket_does() {
        let mut p = board();
        p.steps = vec![pocket("fine", &["t-fine"], true)];
        let t = timeline(&p).unwrap();
        let mut plain = board();
        plain.steps = vec![pocket("fine", &["t-fine"], false)];
        let own = build::build_pocket(&plain, "fine").unwrap();
        assert_eq!(feeds(built(&t, 0)), feeds(&own));
        assert!(t.steps[0].warnings.is_empty() && built(&t, 0).warnings == own.warnings, "{:?}", t.steps[0].warnings);
    }

    #[test]
    fn after_a_step_done_by_hand_it_clears_what_it_does_in_the_same_file() {
        // The inlay's inserts go into the L, away from the rectangle: the
        // glue-up between puts the fine step in a file of its own.
        let mut inlay = project().steps.remove(0);
        inlay.region_ids = vec![1];
        let glue = Step {
            id: "glue".into(),
            name: "Glue".into(),
            region_ids: vec![],
            task: Task::Glue { inlay_id: "j".into() },
            ..pocket("glue", &[], false)
        };
        let mut apart = board();
        apart.steps = vec![pocket("wide", &["t-big"], false), inlay, glue, pocket("fine", &["t-fine"], true)];
        let apart = timeline(&apart).unwrap();
        assert!(apart.steps.iter().all(|s| s.errors.is_empty()), "{:?}", apart.steps);
        assert_eq!(apart.files.len(), 2);
        let together = timeline(&wide_then_fine(true)).unwrap();
        assert_eq!(together.files.len(), 1);
        assert_eq!(feeds(built(&apart, 3)), feeds(built(&together, 1)));
        assert!(apart.steps[3].problems.is_empty() && together.steps[1].problems.is_empty());
    }

    #[test]
    fn a_file_after_a_facing_in_an_earlier_file_asks_of_the_holder_what_the_faced_stock_does() {
        // The glue-up puts the last pocket in a file of its own, on the stock
        // the facing, 1 mm deep, left in the first; the holder, 10 mm
        // across, reaches over the board round the rectangle, and not as
        // far as the inserts glued into the L.
        let with = |facing: bool| {
            let mut inlay = project().steps.remove(0);
            inlay.region_ids = vec![1];
            let glue = Step {
                id: "glue".into(),
                name: "Glue".into(),
                region_ids: vec![],
                task: Task::Glue { inlay_id: "j".into() },
                ..pocket("glue", &[], false)
            };
            let mut p = board();
            p.machine.holder_diameter = Some(10.0);
            p.steps = vec![inlay, glue, pocket("after", &["t-endmill"], false)];
            if facing {
                p.steps.insert(0, faced(1.0));
            }
            let t = timeline(&p).unwrap();
            assert!(t.steps.iter().all(|s| s.errors.is_empty()), "{:?}", t.steps);
            assert_eq!(t.files.len(), 2);
            let file = t.files[1].built.as_ref().unwrap();
            let low = file.interpreted.segments.iter().map(|s| s.to[2]).fold(f64::INFINITY, f64::min);
            let leasts = &t.steps.last().unwrap().leasts;
            assert_eq!(leasts.len(), 1);
            assert_eq!(leasts[0].tool.id, "t-endmill");
            (leasts[0].least, low)
        };
        let (faced, low) = with(true);
        assert!((low + 2.0).abs() < 1e-6, "{low}");
        // The board round the rectangle stands at -1: -1 - (-2) + 1.
        assert!((faced - 2.0).abs() < 1e-6, "{faced}");
        // Not faced, it stands at 0.
        let (bare, _) = with(false);
        assert!((bare - 3.0).abs() < 1e-6, "{bare}");
    }

    #[test]
    fn with_nothing_left_it_cuts_nothing_and_the_file_is_still_made() {
        // The whole stock faced 2.5 mm down first: nothing of the rectangle
        // stands above its floor.
        let mut p = board();
        p.steps = vec![faced(2.5), pocket("fine", &["t-fine"], true), pocket("after", &["t-endmill"], false)];
        let t = timeline(&p).unwrap();
        let went = &t.steps[1];
        assert!(went.errors.is_empty(), "{:?}", went.errors);
        assert_eq!(
            built(&t, 1).warnings,
            vec!["Nothing of its shapes is left to clear when the list gets here, so it cuts nothing. Material thinner than 0.1 mm along a wall an earlier step cut is not seen, and is left.".to_string()]
        );
        assert!(built(&t, 1).notes.is_empty(), "{:?}", built(&t, 1).notes);
        assert!(built(&t, 1).interpreted.segments.is_empty() && built(&t, 1).program.tools.is_empty());
        assert!(went.segments.is_empty() && went.feed_minutes == Some(0.0));
        // The file of the three is made, and the step after it cuts as it would.
        let file = &t.files[0];
        assert!(file.complete && file.errors.is_empty() && file.problems.is_empty(), "{file:?}");
        assert_eq!(carvera::lint(&file.built.as_ref().unwrap().gcode), Vec::<String>::new());
        // The same pocket again with the same tool: what is left is in the
        // corners, which it cannot reach either; it says what is not cut.
        let mut p = board();
        p.steps = vec![pocket("wide", &["t-big"], false), pocket("again", &["t-big"], true), pocket("after", &["t-big"], false)];
        let t = timeline(&p).unwrap();
        assert!(t.steps[1].errors.is_empty() && t.files[0].complete, "{:?}", t.steps[1]);
        assert!(built(&t, 1).interpreted.segments.is_empty(), "{:?}", built(&t, 1).gcode);
        assert!(built(&t, 1).warnings.iter().any(|w| w.contains("of the shapes is not cut")), "{:?}", built(&t, 1).warnings);
        // The tool stays in for the step after it, and the spindle turning.
        let gcode = &t.files[0].built.as_ref().unwrap().gcode;
        assert_eq!(gcode.matches("M6 ").count(), 1, "{gcode}");
        assert_eq!(gcode.matches("M5").count(), 1, "{gcode}");
        assert!(t.files[0].problems.is_empty());
    }

    #[test]
    fn by_itself_it_clears_the_whole_of_its_shapes_and_says_the_stock_is_not_known() {
        let p = wide_then_fine(true);
        let own = build::build_pocket(&p, "fine").unwrap();
        assert!(own.warnings.contains(&build::REST_NOT_KNOWN.to_string()), "{:?}", own.warnings);
        let mut plain = board();
        plain.steps = vec![pocket("fine", &["t-fine"], false)];
        assert_eq!(feeds(&own), feeds(&build::build_pocket(&plain, "fine").unwrap()));
    }

    #[test]
    fn a_step_above_that_could_not_be_made_is_named_and_left_out() {
        let mut p = wide_then_fine(true);
        p.steps[0].name = "Wide pocket".into();
        if let Task::Pocket { clearing_tool_ids, .. } = &mut p.steps[0].task {
            *clearing_tool_ids = vec!["t-none".into()];
        }
        let t = timeline(&p).unwrap();
        assert!(!t.steps[0].errors.is_empty());
        let went = &t.steps[1];
        assert_eq!(went.rest_without, vec!["wide".to_string()]);
        assert!(
            went.warnings.contains(&"\"Wide pocket\" further up the list could not be made, so what is left to clear is worked out without it.".to_string()),
            "{:?}",
            went.warnings
        );
        // It clears the whole of its shapes, as on fresh stock.
        let mut plain = board();
        plain.steps = vec![pocket("fine", &["t-fine"], false)];
        assert_eq!(feeds(built(&t, 1)), feeds(&build::build_pocket(&plain, "fine").unwrap()));
        // Taken from what is kept, it says the same.
        let mut cache = Cache::default();
        timeline_with(&p, &mut cache, None).unwrap();
        let again = timeline_with(&p, &mut cache, None).unwrap();
        assert_eq!(cache.redone, 0);
        assert_eq!(again.steps[1].warnings, went.warnings);
        assert_eq!(again.steps[1].rest_without, went.rest_without);
        // Two of them, in the order of the list.
        assert_eq!(
            rest_without_warning(&["A", "B", "C"]),
            "\"A\", \"B\" and \"C\" further up the list could not be made, so what is left to clear is worked out without them."
        );
    }

    #[test]
    fn its_own_preview_and_its_export_are_the_file_the_list_runs() {
        let p = wide_then_fine(true);
        let mut cache = Cache::default();
        let t = timeline_with(&p, &mut cache, None).unwrap();
        let listed = listed_part(&p, "fine", &mut cache).unwrap().unwrap();
        assert_eq!(&listed, built(&t, 1));
        assert!(listed_part(&p, "wide", &mut cache).is_none());
        // By itself, on a fresh board with the wide step's cut taken out: the
        // rectangle is at the floor, its corners too, and nothing is wrong.
        let preview = build::preview_built(listed);
        assert!(preview.problems.is_empty(), "{:?}", preview.problems);
        for [x, y] in [[20.0, 15.0], [5.3, 5.3], [34.7, 24.7], [5.3, 24.7], [34.7, 5.3]] {
            let z = preview.map.sample(x, y).unwrap();
            assert!(z < -1.98, "{z} at {x} {y}");
        }
        // Outside it, the material stands.
        assert_eq!(preview.map.sample(20.0, 30.0), Some(0.0));
        // Exported alone, it is the file it is in the list.
        let alone = export(&p, &["fine".to_string()], &mut cache).unwrap();
        assert_eq!(feeds(&alone), feeds(built(&t, 1)));
    }

    #[test]
    fn a_pocket_tied_to_the_model_set_to_what_is_left_goes_only_where_material_stands() {
        // The shape "m-lost" pockets is pocketed by "m-pocket" before it, to
        // the same depths, band by band from the model.
        let text = include_str!("../tests/fixtures/project-v12-levels.json");
        let mut p = crate::project::project_from_file_json(text).unwrap();
        let at = p.steps.iter().position(|s| s.id == "m-lost").unwrap();
        let plain = timeline(&p).unwrap();
        if let Task::Pocket { rest, .. } = &mut p.steps[at].task {
            *rest = true;
        }
        p.validate().unwrap();
        let t = timeline(&p).unwrap();
        let (was, now) = (&plain.steps[at], &t.steps[at]);
        assert!(air_said(was).is_some() && air_said(now).is_none(), "{:?}", now.warnings);
        assert!(now.errors.is_empty() && now.problems.is_empty(), "{now:?}");
        let (was, now) = (built(&plain, at).stats.minutes, built(&t, at).stats.minutes);
        eprintln!("m-lost: {was:.2} min, set to what is left {now:.2} min");
        assert!(now < was / 4.0, "{now} against {was}");
        // And the stock comes out the same.
        assert_eq!(plain.snapshots.last(), t.snapshots.last());
    }

    #[test]
    fn rest_is_read_as_false_where_absent_and_written_only_when_set() {
        let read: Task = serde_json::from_str(
            r#"{"type":"pocket","depth":2.0,"clearingToolIds":["t"]}"#,
        )
        .unwrap();
        assert!(matches!(read, Task::Pocket { rest: false, .. }));
        let written = serde_json::to_string(&pocket("p", &["t"], false).task).unwrap();
        assert!(!written.contains("rest"), "{written}");
        let written = serde_json::to_string(&pocket("p", &["t"], true).task).unwrap();
        assert!(written.contains("\"rest\":true"), "{written}");
        let back: Task = serde_json::from_str(&written).unwrap();
        assert!(matches!(back, Task::Pocket { rest: true, .. }));
    }

    #[test]
    fn a_project_file_with_a_pocket_set_to_what_is_left_reads_back_the_same() {
        let p = wide_then_fine(true);
        let text = crate::project::project_to_file_json(&p);
        assert!(text.contains("\"rest\": true"), "{text}");
        let back = crate::project::project_from_file_json(&text).unwrap();
        assert_eq!(back.steps, p.steps);
        assert_eq!(crate::project::project_to_file_json(&back), text);
    }
}
