//! Turns an inlay step into a G-code file, and simulates that file.
//!
//! This is the whole pipeline in one place: geometry -> moves -> G-code text
//! -> interpreted moves -> simulated stock.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::analysis::{self, Fit, PlugFrame};
use crate::feeds;
use crate::gcode::{self, Interpreted};
use crate::geom::boolean::{difference, intersection, union};
use crate::geom::offset::{close, offset, open, stroke, total_area};
use crate::geom::{distance, point_segment_distance, Point, Region};
use crate::heights::{LevelNames, Named};
use crate::ops::chamfer::EdgeBit;
use crate::ops::pass_count;
use crate::ops::rest::{Cells, Tops};
use crate::parts::Parts;
use crate::ops::clear::{
    centres, clear_centres, finish_wall_pieces, finish_walls, raster_centres, tracks_within, ClearParams,
};
use crate::ops::profile::{
    follow, follow_depths, follow_line, follow_runs, follow_with, profile, profile_with, LaidRing, Laps, Placed,
    ProfileError, ProfileParams, ProfileReport, Tabs,
};
use crate::ops::vcarve::narrow_parts;
use crate::post::carvera;
use crate::progress::{self, Stage};
use crate::project::{
    DrillDepth, FacingStop, FeatureKind, Hand, InsertStyle, Machine, OriginX, OriginY, OriginZ, PassDirection,
    Pattern, Project, Setup, Side, Step, Task, TabsBy,
};
use crate::sim::{self, HeightMap, ToolProfile};
use crate::toolpath::{
    fit_arcs_in_a_file, measure_from, thin, Helices, Move, PathBuilder, Program, ProgramTool, ARC_FIT_TOLERANCE, THIN_TOLERANCE,
};
use crate::tools::{CuttingSettings, Material, Profile, Tool, ToolKind};

mod frames;
use self::frames::Frames;
mod output;
pub use self::output::*;
mod thread;
pub(crate) use self::thread::*;
mod drill;
use self::drill::*;
pub(crate) use self::drill::drilled_holes;
mod chamfer;
pub use self::chamfer::*;
pub(crate) mod finish;
mod over_the_path;
mod facing;
pub use self::facing::*;
mod reach;
pub use self::reach::*;
mod too_deep;
pub(crate) use self::too_deep::{cutting_length, of_a_cut, of_a_hole};
mod down_to_part;
mod in_the_bar;
mod means;
pub use self::means::{Means, Neck};
pub(crate) use self::in_the_bar::{goes_through, right_through};
mod kept_off;
pub(crate) use self::kept_off::kept_off;
use self::down_to_part::*;
mod slopes_left;
mod inlay_vcarve;
use self::inlay_vcarve::*;
mod inlay_flat;
use self::inlay_flat::*;
mod contour;
use self::contour::*;
mod pocket;
pub use self::pocket::*;
mod tied;
use self::tied::*;
mod mouths;
mod grooves;
pub use self::grooves::Grooves;
mod turning_tasks;
pub use self::lathe::FACES_NOT_BUILT;
pub use self::turning_tasks::{Lathe, PartOff, NEEDS_THE_AXIS, NO_PART};
pub(crate) use self::turning_tasks::{key as turning_key, refusal as turning_refusal};
pub(crate) mod lathe;
pub(crate) use self::lathe::parting::THROUGH;
pub use self::lathe::LeftStanding;
mod driven;
pub(crate) mod counts;
pub use self::counts::counts_as_cut;
mod part_off;
pub(crate) use self::part_off::SLOT;
mod turned_path;
mod turning_file;
pub use self::part_off::{Parted, NOTHING_HOLDS};
mod other_sides;
mod clearing;
pub use self::clearing::*;
mod context;
use self::context::*;

/// The two halves of an task: each is cut from its own board, with its own file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    /// The recess in the stock.
    Pocket,
    /// The piece that fills it: carved face down in its own blank, mirrored.
    Plug,
}

/// What a part of this kind of inlay is called.
fn part_name(part: Part, task: &Task) -> &'static str {
    match (part, task) {
        (Part::Pocket, _) => "pocket",
        (Part::Plug, Task::Vcarve { .. }) => "plug",
        (
            Part::Plug,
            Task::Flat {
                insert_style: InsertStyle::Backer,
                ..
            },
        ) => "plug",
        (Part::Plug, Task::Flat { .. }) => "insert",
        (_, Task::Pocket { .. }) => "pocket",
        (_, Task::Facing { .. }) => "facing",
        (_, Task::Contour { .. }) => "contour",
        (_, Task::Chamfer { .. }) => "chamfer",
        (_, Task::Drill { .. }) => "drilling",
        (_, Task::Thread { .. }) => "thread",
        (_, Task::Finish(_)) => "finishing",
        (_, Task::Glue { .. }) => "glue-up",
        (_, Task::Saw { .. }) => "sawing",
        (_, Task::Turn(_)) => "turn",
        (_, Task::Lathe(_)) => "lathe profile",
        (_, Task::PartOff(_)) => "parting off",
        (_, Task::Grooves(_)) => "grooves",
        (Part::Plug, Task::Locate(_)) => "board",
    }
}

/// How a flat insert and its pocket go together, from the shapes the tool
/// actually leaves. Lengths in mm, areas in mm².
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FlatFit {
    /// Smallest and largest gap between the insert's edge and the pocket's wall.
    pub gap_min: f64,
    pub gap_max: f64,
    /// Area where the insert would overlap the stock.
    pub interference_area: f64,
    /// How far the insert stands above the stock's surface.
    pub proud: f64,
    /// Area of the drawing the tool cannot reproduce and leaves out, and
    /// area it has to add, both before the allowance.
    pub removed_area: f64,
    pub added_area: f64,
    /// The parts follow the drawing: what is left out and added is too
    /// little to say.
    pub as_drawn: bool,
    /// The insert overlaps the stock by more than the rounding of
    /// curves: it will not go in.
    pub interferes: bool,
}

/// The board a part is cut from, in its own frame: X and Y from its
/// bottom-left corner, Z0 on its top face. The file is measured from the
/// project's work origin on it instead.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stock {
    pub width: f64,
    pub height: f64,
    pub thickness: f64,
    /// How far below the board's bottom the file cuts on purpose.
    pub through: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Built {
    pub part: Part,
    pub stock: Stock,
    /// Stretches of the design, as it sits on the stock, too narrow for
    /// the plug to seat. V-carve inlays only.
    pub narrow: Vec<[Point; 2]>,
    /// Flat inlays: the outline both parts are cut to before the allowance,
    /// as it sits on the stock: the drawing with every corner the tool
    /// cannot cut rounded off. One list of points per closed outline.
    pub cuttable: Vec<Vec<Point>>,
    /// Flat inlays: how insert and pocket go together.
    pub flat_fit: Option<FlatFit>,
    pub file_name: String,
    pub gcode: String,
    pub stats: Stats,
    /// What to do before the file is run: what to put under the board, hold
    /// down or keep clear. Each is one thing to do, said first.
    pub before: Vec<String>,
    /// What is worth checking before the file is run: where what it cuts
    /// may not be what was drawn or meant.
    pub warnings: Vec<String>,
    /// What the file does as it was asked to, worth knowing but asking for
    /// nothing: its passes, tabs, pecks and the like.
    pub notes: Vec<String>,
    /// For a plug: where its blank lies on the stock once turned over.
    #[serde(skip)]
    pub frame: Option<PlugFrame>,
    /// For loose inserts that go in the way up they were cut: where their
    /// board's origin lies on the stock. Those cut mirrored, to go in
    /// face down, have a `frame` instead.
    #[serde(skip)]
    pub origin: Option<Point>,
    /// For a plug cut out of a larger board: the plug itself on that board,
    /// as `[x0, y0, x1, y1]`.
    pub piece: Option<[f64; 4]>,
    /// Width of the cut that frees that plug: the diameter of the tool.
    pub cut_width: Option<f64>,
    /// The extent of the shapes on the part's board, as `[x0, y0, x1, y1]`:
    /// what is left around it is margin.
    pub shapes: Option<[f64; 4]>,
    /// The tabs a contour or a flat inlay's inserts leave across the cut
    /// round its shapes, as they sit on the stock. Not those that hold
    /// a plug's blank in a larger board.
    pub tabs: Vec<TabLeft>,
    #[serde(skip)]
    pub program: Program,
    #[serde(skip)]
    pub interpreted: Interpreted,
    /// The part's outline in its own board's coordinates. For a flat pocket,
    /// what the tool's edge can reach; for a facing, what of its area is cut,
    /// which is all of it but where it stops inside; for a V-carved pocket, the shapes; for
    /// a plug, the mirrored shapes as they are at the engagement depth.
    #[serde(skip)]
    pub pocket: Vec<Region>,
    /// Material the file expects to be gone before it runs.
    #[serde(skip)]
    pub gone: Option<Gone>,
    /// Of a lathe profile: the places of the part's outline that no mill of the step
    /// cuts down to it, in order along the part. Of a joined file, all its parts'.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub left_standing: Vec<LeftStanding>,
    /// Of a parting off: how the part hangs on the bar once it is done. Of a joined
    /// file, one for each part it parts off.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub parted: Vec<Parted>,
    /// Of a step that turns the bar in its cuts: how fast the material goes
    /// that is furthest out in its slowest cut, as a share of its row's feed. The
    /// 4th axis turns so fast and no faster, and it goes down no faster than the
    /// row's plunge. Cuts of material nearer the axis than the mill's radius are left
    /// out, where there are others. Of a joined file, the least of its parts'.
    pub slowest: Option<f64>,
    /// Of a lathe profile on picked faces: how far the bar turns over the faces of each
    /// place it is cut at, degrees, 0 where it is held still. In a joined file those of
    /// all its steps. Empty of every other step.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub bar_turns: Vec<f64>,
    /// What it means to do to the bar that would else be a fault. Of a joined file
    /// nothing: it is asked step by step.
    #[serde(skip)]
    pub means: Means,
    /// How far each bit must stick out of the holder, in the order of the
    /// file's tools: empty while the machine's holder is not known. From the
    /// bits themselves, and on the 4th axis what holds the bar, until the file
    /// is simulated, and then with what the simulation found as well.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub stick_out: Vec<crate::stick_out::StickOut>,
    /// Of a file on the 4th axis, what its stick-outs hang on there.
    #[serde(skip)]
    pub(crate) on_axis: Option<crate::stick_out::OnAxis>,
    /// Of a file that finishes to the model, each part its path leaves more
    /// than the ridge asked for on between passes, which a warning says, with
    /// how much, mm ([`finish`]).
    #[serde(skip)]
    pub(crate) left_between: Vec<(u32, f64)>,
    /// The machine the file is for: what it is simulated with.
    #[serde(skip)]
    pub machine: Machine,
}

/// A tab a file leaves across a cut.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TabLeft {
    /// Its shape seen from above, as a closed ring: the strip the tool cuts
    /// over the stretch where it is lifted, less its round at both ends. As
    /// wide as a tab in the middle of the cut, and by the tool's diameter
    /// wider at the walls.
    pub outline: Vec<Point>,
    /// Its middle, on the tool's centre line.
    pub at: Point,
    /// It stands where one was put by hand.
    pub placed: bool,
}

/// Material a file expects to be gone before it runs: a strip beside the edges
/// it shapes, which another file cut. A file simulated on its own is run on
/// a board with that strip taken out; in a list of steps the board is as the
/// steps before left it.
#[derive(Debug, Clone, PartialEq)]
pub struct Gone {
    /// The strips: the lines each runs along, how wide it is and how deep, mm.
    pub strips: Vec<(Vec<Region>, f64, f64)>,
    /// Whole areas, and how deep they are gone, mm.
    pub areas: Vec<(Vec<Region>, f64)>,
    /// Strips along open lines: the lines, how wide and how deep, mm.
    pub lines: Vec<(Vec<Vec<Point>>, f64, f64)>,
    /// The stock as the steps before left it over an area, as a pocket down
    /// to the part that clears only what is left found it.
    pub heights: Vec<Heights>,
}

/// A piece of a stock's heights cut out of its grid: a cell's height where
/// its middle lies in an area, +infinity where it does not.
#[derive(Debug, Clone, PartialEq)]
pub struct Heights {
    /// Size of a cell, mm.
    pub cell: f64,
    /// Where the piece's first cell's lower left corner is, mm.
    pub origin: Point,
    /// How many cells a row has.
    pub nx: usize,
    /// Row by row from the lowest, mm.
    pub z: Vec<f32>,
}

impl Heights {
    /// What `map` holds over the cells whose middles lie in `area`, which do
    /// not overlap. None where it stands at or above the surface over all of
    /// them, or where none does.
    fn of(map: &HeightMap, area: &[Region]) -> Option<Heights> {
        let cells = crate::ops::rest::Cells::of(map, area);
        let (mut x0, mut x1, mut y0, mut y1) = (usize::MAX, 0, usize::MAX, 0);
        let mut low = false;
        for (iy, from, to) in cells.spans() {
            (x0, x1, y0, y1) = (x0.min(from), x1.max(to), y0.min(iy), y1.max(iy + 1));
            low |= map.z[iy * map.nx + from..iy * map.nx + to].iter().any(|&z| z < 0.0);
        }
        if !low {
            return None;
        }
        let nx = x1 - x0;
        let mut z = vec![f32::INFINITY; nx * (y1 - y0)];
        for (iy, from, to) in cells.spans() {
            let row = (iy - y0) * nx;
            z[row + from - x0..row + to - x0].copy_from_slice(&map.z[iy * map.nx + from..iy * map.nx + to]);
        }
        let [sx, sy] = map.start;
        Some(Heights { cell: map.cell, origin: [sx + x0 as f64 * map.cell, sy + y0 as f64 * map.cell], nx, z })
    }

    /// Lowers `map` to it, cell by cell, at the height of the piece's cell
    /// each cell's middle lies in.
    fn lower(&self, map: &mut HeightMap) {
        if self.nx == 0 || self.z.is_empty() {
            return;
        }
        let ny = self.z.len() / self.nx;
        let [x0, y0] = self.origin;
        let (x1, y1) = (x0 + self.nx as f64 * self.cell, y0 + ny as f64 * self.cell);
        // The map's cells whose middles may lie in the piece.
        let index = |v: f64, n: usize| ((v - 0.5).floor().max(0.0) as usize).min(n);
        for iy in index(map.row_of(y0), map.ny)..(index(map.row_of(y1), map.ny) + 1).min(map.ny) {
            for ix in index(map.column_of(x0), map.nx)..(index(map.column_of(x1), map.nx) + 1).min(map.nx) {
                let [x, y] = map.centre(ix, iy);
                let (u, v) = (((x - x0) / self.cell).floor(), ((y - y0) / self.cell).floor());
                if u < 0.0 || v < 0.0 || u >= self.nx as f64 || v >= ny as f64 {
                    continue;
                }
                let h = self.z[v as usize * self.nx + u as usize];
                let z = &mut map.z[iy * map.nx + ix];
                *z = z.min(h);
            }
        }
    }
}

impl Gone {
    /// A strip `width` wide beside the outlines of `regions`, on one side.
    fn beside(regions: &[Region], side: Side, width: f64, depth: f64) -> Gone {
        let toward = if side == Side::Inside { -1.0 } else { 1.0 };
        let mut strips = Vec::new();
        // An end mill as wide as the strip, taken along its middle. Narrower
        // ones as well, nearer the edge: a shape narrower than the strip has
        // no room for the wide one, and is cleared as far as they get.
        for n in [1, 2, 4] {
            let across = width / n as f64;
            for i in 0..n {
                let aside = (i as f64 + 0.5) * across;
                strips.push((offset(regions, toward * aside), across, depth));
            }
        }
        Gone {
            strips,
            areas: Vec::new(),
            lines: Vec::new(),
            heights: Vec::new(),
        }
    }

    /// A strip `width` wide beside the outline of `region`, on one side,
    /// along `stretch` alone: as [`Gone::beside`], along open lines.
    fn beside_along(region: &Region, side: Side, width: f64, depth: f64, stretch: &crate::edges::Stretch) -> Gone {
        let toward = if side == Side::Inside { -1.0 } else { 1.0 };
        let mut lines = Vec::new();
        for n in [1, 2, 4] {
            let across = width / n as f64;
            for i in 0..n {
                let aside = (i as f64 + 0.5) * across;
                let runs = stretch.runs_beside(&offset(std::slice::from_ref(region), toward * aside), aside);
                lines.push((runs, across, depth));
            }
        }
        Gone {
            strips: Vec::new(),
            areas: Vec::new(),
            lines,
            heights: Vec::new(),
        }
    }

    /// The area of `regions`, down to `depth`.
    fn over(regions: &[Region], depth: f64) -> Gone {
        Gone {
            strips: Vec::new(),
            areas: vec![(regions.to_vec(), depth)],
            lines: Vec::new(),
            heights: Vec::new(),
        }
    }

    /// The stock as `heights` has it, where it does.
    fn as_left(heights: Heights) -> Gone {
        Gone {
            strips: Vec::new(),
            areas: Vec::new(),
            lines: Vec::new(),
            heights: vec![heights],
        }
    }

    /// This and `other` both.
    fn and(mut self, other: Gone) -> Gone {
        self.strips.extend(other.strips);
        self.areas.extend(other.areas);
        self.lines.extend(other.lines);
        self.heights.extend(other.heights);
        self
    }

    /// Takes the strips and the areas out of `map`, and lowers it to the
    /// heights.
    fn clear(&self, map: &mut HeightMap) {
        for heights in &self.heights {
            heights.lower(map);
        }
        for (tracks, width, depth) in &self.strips {
            let mill = ToolProfile::flat(*width);
            for ring in tracks.iter().flat_map(Region::rings) {
                for k in 0..ring.len() {
                    let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
                    map.cut(&mill, [a[0], a[1], -depth], [b[0], b[1], -depth]);
                }
            }
        }
        for (lines, width, depth) in &self.lines {
            let mill = ToolProfile::flat(*width);
            for pair in lines.iter().flat_map(|line| line.windows(2)) {
                let (a, b) = (pair[0], pair[1]);
                map.cut(&mill, [a[0], a[1], -depth], [b[0], b[1], -depth]);
            }
        }
        // One by one: many of them lie far apart.
        for (region, depth) in self.areas.iter().flat_map(|(regions, depth)| regions.iter().map(move |r| (r, depth))) {
            let Some([x0, y0, x1, y1]) = extent(std::slice::from_ref(region)) else {
                continue;
            };
            let index = |v: f64, n: usize| (v.floor().max(0.0) as usize).min(n);
            for iy in index(map.row_of(y0), map.ny)..index(map.row_of(y1 + map.cell), map.ny) {
                for ix in index(map.column_of(x0), map.nx)..index(map.column_of(x1 + map.cell), map.nx) {
                    let centre = map.centre(ix, iy);
                    if region.contains(centre) {
                        let z = &mut map.z[iy * map.nx + ix];
                        *z = z.min(-*depth as f32);
                    }
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub lines: u32,
    /// Total length of cutting moves, mm.
    pub cutting_length: f64,
    /// Estimated running time, minutes, without tool changes.
    pub minutes: f64,
    /// What the tool changes add, minutes, by the machine's time for one. 0
    /// when the machine gives none.
    pub tool_change_minutes: f64,
    /// Names of the tools in the order they are loaded.
    pub tools: Vec<String>,
    /// What each tool does, in the order they are first loaded.
    pub per_tool: Vec<ToolStats>,
    /// How many times a tool is put in the spindle, the first included.
    pub tool_changes: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolStats {
    /// The tool's number in the file.
    pub number: u32,
    /// The id of the tool of the project it is, to tell which tool's rows
    /// ran: of two that are the same bit under one number, the first used.
    pub tool_id: String,
    pub name: String,
    /// Length of its cutting moves, mm.
    pub cutting_length: f64,
    /// Its share of the running time, minutes.
    pub minutes: f64,
    /// Its shape, as the simulation has it: how wide it cuts at any depth.
    pub profile: crate::sim::ToolProfile,
}

/// Builds the pocket file for a step.
pub fn build_pocket(project: &Project, step_id: &str) -> Result<Built, Vec<String>> {
    build(project, step_id, Part::Pocket)
}

/// Builds the file for one part of a step. On failure returns every reason
/// found, in plain words.
pub fn build(project: &Project, step_id: &str, part: Part) -> Result<Built, Vec<String>> {
    build_with(project, step_id, part, None)
}

/// As [`build`], for a facing that takes the material above the surface from
/// the list: with `standing`, that height is the one given, as measured on
/// the stock, in place of the one the inlays' numbers come to.
pub fn build_with(
    project: &Project,
    step_id: &str,
    part: Part,
    standing: Option<f64>,
) -> Result<Built, Vec<String>> {
    build_on(project, step_id, part, standing, None)
}

/// As [`build_with`], for a pocket that clears only what is left: `stock` is
/// the stock as it stands when the list gets to the step, on the grid the
/// list is taken through on. Without it, such a pocket clears the whole of
/// its shapes, and says the stock is not known.
pub fn build_on(
    project: &Project,
    step_id: &str,
    part: Part,
    standing: Option<f64>,
    stock: Option<&HeightMap>,
) -> Result<Built, Vec<String>> {
    build_given(project, step_id, part, standing, stock, &Parts::none())
}

/// As [`build_on`], with the placed parts at hand: a pocket that clears down
/// to the part works from the part's triangles, and is refused in words where
/// its part is not among `parts`. Every other step is built as without them.
pub fn build_given(
    project: &Project,
    step_id: &str,
    part: Part,
    standing: Option<f64>,
    stock: Option<&HeightMap>,
    parts: &Parts,
) -> Result<Built, Vec<String>> {
    let stock = stock.map(|map| OnStock { map, whole: true, taken_by: None, not_made: &[] });
    build_listed(project, step_id, part, standing, stock, parts)
}

/// The stock as it stands when the list gets to a step.
#[derive(Clone, Copy)]
pub struct OnStock<'a> {
    pub map: &'a HeightMap,
    /// No wood may stand that the map lacks: every glue-up above this step
    /// could be done. Where one could not, how far a bit reaches is measured
    /// from the surface. A step above that cuts and could not be made took
    /// nothing, and the map shows what it left.
    pub whole: bool,
    /// The places in the project's list of the steps that took the material
    /// over an area down to a depth, mm: those after which it no longer
    /// stands above it. None where they are not known.
    pub taken_by: Option<&'a TakenBy<'a>>,
    /// The places in the project's list of the steps above that could not be
    /// made: the stock lacks what they would have cut.
    pub not_made: &'a [usize],
}

/// See [`OnStock::taken_by`].
pub type TakenBy<'a> = dyn Fn(&[Region], f64) -> Vec<usize> + 'a;

/// As [`build_given`], for a step the list makes on the stock as it stands
/// at its place: a pocket that clears only what is left, on drawn shapes, on
/// a model's or down to the part, and a pocket or a contour that
/// [`stands_on_the_stock`].
///
/// A step after a turn of the material is built from the project as the
/// material then lies ([`crate::turn::as_it_lies`]), and in a list with a
/// turn its file of the stock says the side in its header and its name.
/// `stock` is then the stock as seen from the side up.
pub fn build_listed(
    project: &Project,
    step_id: &str,
    part: Part,
    standing: Option<f64>,
    stock: Option<OnStock>,
    parts: &Parts,
) -> Result<Built, Vec<String>> {
    let index = project
        .steps
        .iter()
        .position(|j| j.id == step_id)
        .ok_or_else(|| vec!["This inlay no longer exists.".to_string()])?;
    if project.steps[index].task.cuts() {
        let refused = crate::turn::refusals(project, index);
        if !refused.is_empty() {
            return Err(refused);
        }
    }
    // A step that turns the bar in its cuts is built from the bar as it first
    // lies, whatever angle it begins at.
    if project.steps[index].task.cuts_while_turning() {
        return turning(project, index, part, parts, &[]);
    }
    // Locating holes are built by the builders there are: see `crate::locate`.
    if let Task::Locate(locate) = &project.steps[index].task {
        return crate::locate::build(project, index, locate, part, stock, parts);
    }
    let side = crate::turn::FileSide::of(project, index);
    // After a turn, tabs laid by spacing stand where the step lays them as
    // the material first lay, or it says they cannot.
    let given = crate::turn::tabs::as_first_laid(project, index, part);
    let lying = crate::turn::as_it_lies(project, index);
    let as_first_laid = parts;
    let parts = crate::turn::place::parts_at(project, index, parts);
    // What the earlier sides cleared, for a piece to run out into.
    let _list = other_sides::in_the_list(project, index);
    let (mut built, laid) = build_lying(&lying, step_id, part, standing, stock, &parts, &side, given.tabs())?;
    if let Some(through) = in_the_bar::refusal(&lying, index, &built) {
        return Err(vec![through]);
    }
    // A step on two parts' shapes, on those of the one alone.
    let alone = |shapes: &[u32]| {
        let mut own = lying.as_ref().clone();
        own.steps[index].region_ids.retain(|id| shapes.contains(id));
        build_lying(&own, step_id, part, standing, stock, &parts, &side, None).ok().map(|(built, _)| built)
    };
    let in_the_way = crate::turn::in_the_way::refusals(project, index, &built, &alone);
    if !in_the_way.is_empty() {
        return Err(in_the_way);
    }
    built.warnings.extend(crate::turn::hangs_out::warnings(project, index));
    built.warnings.extend(crate::axis::warnings_of_the_bar(project));
    driven::checked(project, index, given.said(built, &laid), as_first_laid, &[])
}

/// Builds a step that turns the bar in its cuts, as [`build_listed`] does. `not_run` are
/// the places in the list of the steps above it whose files are not to be run, and of a
/// parting off below it that is refused or has such a file.
fn turning(project: &Project, index: usize, part: Part, parts: &Parts, not_run: &[usize]) -> Result<Built, Vec<String>> {
    let built = turning_tasks::build(project, index, part, parts, not_run).and_then(|built| driven::checked(project, index, built, parts, not_run));
    if part != Part::Plug && not_run.is_empty() {
        counts::keep(project, index, parts, built.is_ok());
    }
    built
}

/// The file `built` of step `index`, as it is where those of the steps `not_run` are not to
/// be run ([`turning`]): it warns of the bar that then still stands, and of what a neck
/// covers of the part. Its moves and its G-code stay those the stock was cut with, whatever
/// it is told: only what is said is taken from the file made again. None where nothing else
/// is said.
pub(crate) fn below_not_run(project: &Project, index: usize, built: &Built, parts: &Parts, not_run: &[usize]) -> Option<Built> {
    let again = if project.steps[index].task.cuts_while_turning() {
        turning(project, index, Part::Pocket, parts, not_run).ok()
    } else {
        driven::said_again(project, index, built, parts, not_run)
    };
    debug_assert!(again.as_ref().is_none_or(|again| again.program.moves == built.program.moves), "other moves below a file not to run");
    let again = again.filter(|again| again.warnings != built.warnings)?;
    Some(Built { warnings: again.warnings, left_standing: again.left_standing, ..built.clone() })
}

/// The tabs a step's part lays by spacing, ring by ring, as they sit on the
/// stock: the part built from `project` as it is, on its own.
pub(crate) fn laid_tabs(project: &Project, step_id: &str, part: Part) -> Result<Vec<LaidRing>, Vec<String>> {
    let side = crate::turn::FileSide::of(project, place_of(project, step_id));
    build_lying(project, step_id, part, None, None, &Parts::none(), &side, None).map(|(_, laid)| laid)
}

/// As [`build_listed`], of a project as the material lies at the step, with
/// what its file says of the side up, and the tabs it is to lay by spacing
/// where they were worked out elsewhere (`given`). With the tabs it laid by
/// spacing, ring by ring.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_lying(
    project: &Project,
    step_id: &str,
    part: Part,
    standing: Option<f64>,
    stock: Option<OnStock>,
    parts: &Parts,
    side: &crate::turn::FileSide,
    given: Option<&[LaidRing]>,
) -> Result<(Built, Vec<LaidRing>), Vec<String>> {
    progress::report(Stage::Paths, 0, 0);
    let machine = &project.machine;
    let step = project
        .steps
        .iter()
        .find(|j| j.id == step_id)
        .ok_or_else(|| vec!["This inlay no longer exists.".to_string()])?;
    if let Some(why) = crate::axis::no_file(step) {
        return Err(vec![why]);
    }
    // What of a model's shapes keeps the step from being cut. A pocket, a
    // contour, a chamfer, a drilling or a thread that takes its heights from the model
    // cuts each shape from where to where the model says, and never to the
    // depths typed into it. Finishing to the model has none typed into it.
    let refused = crate::heights::refusals(project, step);
    let cuts = match (&step.from_model, &step.task) {
        (
            Some(_),
            Task::Pocket { .. }
            | Task::Contour { .. }
            | Task::Chamfer { .. }
            | Task::Drill { .. }
            | Task::Thread { .. }
            | Task::Finish(_),
        ) => Some(crate::heights::shape_cuts(project, step)?),
        _ => None,
    };
    if !refused.is_empty() {
        return Err(refused);
    }
    // A pocket that clears down to the part needs each part whose outline
    // it holds: without it, it is refused, never cut as its flat levels. So
    // does a step that finishes to the model.
    let wanted = crate::parts::cut_from(project, step);
    if !wanted.is_empty() {
        let models = project.design.as_ref().map_or(&[][..], |d| &d.models[..]);
        let missing: Vec<String> = models
            .iter()
            .filter(|m| wanted.contains(&m.id) && parts.of(m).is_none())
            .map(|m| parts.why_not(m))
            .collect();
        if !missing.is_empty() {
            return Err(missing);
        }
    }
    // A pocket that clears down to the part, level by level.
    let to_model = match &step.task {
        Task::Pocket { .. } => step.from_model.as_ref().and_then(|tie| tie.to_model.clone()),
        _ => None,
    };
    // On the 4th axis, where the file is measured from, and the angle.
    let axis = frames::OnAxis::of(project, step, side)?;
    let through_cut = Setup::of(project, step).through_cut;
    let design = project
        .design
        .as_ref()
        .ok_or_else(|| vec!["The project has no design.".to_string()])?;
    // Of a step tied to the model, its shapes band by band, or a drilling's
    // and a chamfer's shape by shape, and what is to be said of them.
    let shape_by_shape = matches!(step.task, Task::Chamfer { .. } | Task::Drill { .. } | Task::Thread { .. });
    // Finishing to the model has none of either: it goes over the part itself.
    let finishing = matches!(step.task, Task::Finish(_));
    let mut down: Vec<DownTo> = Vec::new();
    let (bands, said_of_bands) = match (&cuts, &to_model) {
        (Some(cuts), Some(to_model)) => {
            let (plan, bands, said) = down_to_the_part_plan(project, step, cuts, parts, to_model)?;
            down = plan;
            (bands, said)
        }
        (Some(cuts), None) if !shape_by_shape && !finishing => tied_bands(project, step, cuts, through_cut)?,
        _ => (Vec::new(), Vec::new()),
    };
    let (shapes, said_of_shapes) = match &cuts {
        Some(cuts) if shape_by_shape => tied_shapes(project, step, cuts)?,
        _ => (Vec::new(), Vec::new()),
    };

    let plain = !step.task.is_inlay();
    if plain && part == Part::Plug {
        return Err(vec![
            "Only an inlay has a second part. This operation has one file.".to_string(),
        ]);
    }

    // How deep the part is cut, and how thick its board is.
    let (depth, thickness) = match (part, &step.task) {
        (_, Task::Pocket { depth, .. }) => (*depth, project.base.thickness),
        (_, Task::Facing { depth, .. }) => (*depth, project.base.thickness),
        // A drill that goes through goes further by its point, which is
        // added once the drill is known.
        (_, Task::Contour { depth, .. } | Task::Drill { depth, .. }) => (
            depth.unwrap_or(project.base.thickness + through_cut),
            project.base.thickness,
        ),
        // A thread's length is from where its holes start; one right through
        // goes on by its pitch, which is added once the thread is known.
        (
            _,
            Task::Thread {
                depth, start_depth, ..
            },
        ) => (
            depth.map_or(project.base.thickness + through_cut, |d| start_depth + d),
            project.base.thickness,
        ),
        // As deep as the part, which its path says.
        (_, Task::Finish(_)) => (0.0, project.base.thickness),
        // Worked out from the V-bit once it is known.
        (_, Task::Chamfer { .. } | Task::Glue { .. } | Task::Saw { .. } | Task::Turn(_) | Task::Locate(_) | Task::Lathe(_) | Task::PartOff(_) | Task::Grooves(_)) => {
            (0.0, project.base.thickness)
        }
        (Part::Pocket, Task::Flat { pocket_depth, .. }) => (*pocket_depth, project.base.thickness),
        (
            Part::Pocket,
            Task::Vcarve {
                engagement_depth,
                glue_gap,
                ..
            },
        ) => (engagement_depth + glue_gap, project.base.thickness),
        (
            Part::Plug,
            Task::Vcarve {
                engagement_depth,
                saw_gap,
                plug_thickness,
                ..
            },
        ) => (engagement_depth + saw_gap, *plug_thickness),
        (
            Part::Plug,
            Task::Flat {
                insert_style: InsertStyle::Backer,
                pocket_depth,
                saw_gap,
                insert_thickness,
                ..
            },
        ) => (pocket_depth + saw_gap, *insert_thickness),
        (
            Part::Plug,
            Task::Flat {
                insert_thickness, ..
            },
        ) => (insert_thickness + through_cut, *insert_thickness),
    };
    // A loose insert is cut right through its board on purpose.
    let loose = matches!(
        (part, &step.task),
        (
            Part::Plug,
            Task::Flat {
                insert_style: InsertStyle::Loose,
                ..
            }
        )
    );
    let name = part_name(part, &step.task);
    // A contour without a depth goes right through the stock on purpose, and
    // a pocket as deep as the stock or deeper makes holes, with a warning.
    // Tied to the model, as deep as the deepest shape, which may go through.
    let tied = cuts.is_some();
    let depth = if tied {
        // A drilling's and a chamfer's depths are each shape's own, checked
        // with it.
        bands.iter().map(|b| b.depth).fold(0.0, f64::max)
    } else {
        depth
    };
    let through_stock = if tied {
        matches!(&step.task, Task::Pocket { .. }) || bands.iter().any(|b| b.through)
    } else {
        matches!(
            &step.task,
            Task::Contour { depth: None, .. }
                | Task::Drill { depth: None, .. }
                | Task::Thread { depth: None, .. }
                | Task::Pocket { .. }
        )
    };

    // An inlay's pocket cut into a surface below the stock's: worked out
    // as at the surface, then lowered.
    let lowered = match part {
        Part::Pocket => step.task.inlay_start(),
        Part::Plug => 0.0,
    };

    let mut errors: Vec<String> = Vec::new();
    let before: Vec<String> = Vec::new();

    // A drilling takes each shape for itself: shapes that overlap are still
    // a hole each, where any other operation cuts them as one area.
    // A model's shapes are taken band by band, each band's joined in it.
    let regions = if tied && shape_by_shape {
        shapes.iter().map(|s| s.region.clone()).collect()
    } else if tied && !finishing {
        bands.iter().flat_map(|b| b.regions.iter().cloned()).collect()
    } else if matches!(&step.task, Task::Drill { .. } | Task::Thread { .. }) {
        design.placed_regions(&step.region_ids)
    } else {
        union(&design.placed_regions(&step.region_ids))
    };
    // A V-carve works from the middle line of each piece. A piece that the
    // grid folds to nothing all over, such as the hair a union leaves where
    // a hole runs out over its shape's edge, has none and nothing to carve:
    // it is left out, of the plug's blank and the narrow marks as well.
    let (regions, all_folded): (Vec<Region>, bool) = if matches!(&step.task, Task::Vcarve { .. }) {
        let any = !regions.is_empty();
        let kept: Vec<Region> = regions
            .into_iter()
            .filter(|r| !crate::geom::medial::folds_to_nothing(r))
            .collect();
        let none = any && kept.is_empty();
        (kept, none)
    } else {
        (regions, false)
    };
    if all_folded {
        errors.push(
            "Every shape of the inlay is narrower than about a thousandth of a millimetre all over: there is nothing to carve."
                .into(),
        );
    }
    // Open lines have no area: a contour runs along them, and nothing else
    // can be made of them.
    let mut lines = open_lines(design, &step.region_ids);
    let mut warnings: Vec<String> = said_of_bands;
    warnings.extend(said_of_shapes);
    if !matches!(&step.task, Task::Contour { .. }) && !lines.is_empty() {
        let count = lines.len();
        lines.clear();
        if regions.is_empty() {
            errors.push(format!(
                "{}, which only a contour can run along. Choose shapes with an area.",
                if count == 1 {
                    "What is chosen is an open line"
                } else {
                    "All that is chosen are open lines"
                }
            ));
        } else {
            warnings.push(format!(
                "{} left out: only a contour can run along {}.",
                if count == 1 {
                    "An open line is".to_string()
                } else {
                    format!("{count} open lines are")
                },
                if count == 1 { "it" } else { "them" }
            ));
        }
    } else if regions.is_empty()
        && lines.is_empty()
        && !all_folded
        && !matches!(&step.task, Task::Facing { .. })
    {
        errors.push(if plain {
            "The operation has no shapes. Click shapes in the drawing to add them.".into()
        } else {
            "The inlay has no shapes. Click shapes in the drawing to add them.".into()
        });
    }
    if lowered > 0.0 && lowered + depth >= thickness {
        errors.push(format!(
            "The pocket starts {} mm deep and goes {} mm further, but the stock is only {} mm thick.",
            num(lowered),
            num(depth),
            num(thickness)
        ));
    } else if depth >= thickness && !loose && !through_stock {
        // A V-bit has no such choice: it does not cut through the stock. Nor
        // does a ball end mill.
        let v_bit = match &step.task {
            Task::Contour {
                tool_id: Some(id), ..
            } => project
                .tools
                .iter()
                .find(|t| &t.id == id && groove_kind(t.kind).is_some()),
            _ => None,
        };
        errors.push(match part {
            _ if plain => too_deep::past_the_stock(
                depth,
                thickness,
                v_bit,
                matches!(&step.task, Task::Contour { .. } | Task::Drill { .. } | Task::Thread { .. }),
            ),
            Part::Pocket => format!(
                "The pocket is {} mm deep but the stock is only {} mm thick.",
                num(depth),
                num(thickness)
            ),
            Part::Plug => format!(
                "The plug is cut {} mm deep but its board is only {} mm thick, which leaves no backer. Use a thicker board.",
                num(depth),
                num(thickness)
            ),
        });
    }

    let mut ctx = Context {
        project,
        step,
        material: project.cut_material(step, part == Part::Plug),
        machine,
        travel: axis.as_ref().map(|on| on.travel),
        depth,
        start: match &step.task {
            _ if tied => bands
                .iter()
                .map(|b| b.start)
                .reduce(f64::min)
                .unwrap_or(0.0),
            Task::Pocket { start_depth, .. } | Task::Facing { start_depth, .. } => *start_depth,
            _ => 0.0,
        },
        pattern: match &step.task {
            Task::Pocket { pattern, .. } | Task::Facing { pattern, .. } => *pattern,
            _ => Pattern::Offset,
        },
        direction: match &step.task {
            Task::Pocket { direction, .. } | Task::Facing { direction, .. } => *direction,
            _ => PassDirection::Longer,
        },
        errors,
        before,
        warnings,
        notes: Vec::new(),
        helices: Helices::default(),
        stock,
        counted: Vec::new(),
        laps: Vec::new(),
        tabs_given: given,
        tabs_laid: Vec::new(),
    };
    // What is to be gone first: of a pocket's or a contour's bands; of a
    // drilling's holes and a chamfer's edges, each from where it starts. A
    // chamfer says too what is to be cut beside its edges first.
    let first = match &step.task {
        Task::Drill { .. } | Task::Chamfer { .. } | Task::Thread { .. } => {
            let below: Vec<(f64, Vec<Named>)> = shapes
                .iter()
                .filter(|s| s.cut.start > 0.0)
                .map(|s| (s.cut.start, vec![(s.shape, None)]))
                .collect();
            material_above_shapes(project, step, &below, shapes.len())
        }
        _ => material_above(project, step, &bands),
    };
    if let (true, Some(said)) = (tied && plain, first) {
        ctx.before.push(said);
    }
    // A step on drawn shapes is one band, with its own numbers.
    let drawn = |start: f64, through: bool, side: Side| Band {
        shapes: step.region_ids.clone(),
        regions: regions.clone(),
        start,
        depth,
        through,
        side,
        parts: Vec::new(),
        levels: Vec::new(),
        open: Vec::new(),
        run_out: Vec::new(),
    };
    let cut = match (part, &step.task) {
        // Turned away above.
        (_, Task::Glue { .. } | Task::Saw { .. } | Task::Turn(_) | Task::Locate(_)) => None,
        // Built by [`build_listed`] alone.
        (_, Task::Lathe(_) | Task::PartOff(_) | Task::Grooves(_)) => {
            ctx.errors.push("Internal error: a step that turns the bar is not built here.".into());
            None
        }
        (
            _,
            Task::Pocket {
                clearing_tool_ids, ..
            },
        ) => match &to_model {
            Some(to_model) => down_to_the_part(&mut ctx, &mut down, clearing_tool_ids, to_model),
            None => {
                let bands = if tied {
                    bands.clone()
                } else {
                    vec![drawn(ctx.start, false, Side::Inside)]
                };
                plain_pocket(&mut ctx, &bands, clearing_tool_ids)
            }
        },
        (
            _,
            Task::Facing {
                above_auto,
                stop,
                stop_past,
                tool_id,
                ..
            },
        ) => {
            let above = standing
                .filter(|_| *above_auto)
                .or_else(|| facing_start(project, step_id).map(|(_, above)| above))
                .unwrap_or(0.0);
            if ctx.start > 0.0 && (*above_auto || above > 0.0) {
                ctx.errors.push(
                    "A facing starts below the surface or on material above it, not both. Set the start depth to 0, or take no material above the surface."
                        .into(),
                );
                None
            } else if *above_auto && above + depth <= 0.0 {
                ctx.errors.push(
                    "There is nothing to face: when the list gets to this facing, nothing glued in stands above the surface where it cuts. Put it below the glue-up, or give the material above the surface by hand."
                        .into(),
                );
                None
            } else {
                facing(
                    &mut ctx,
                    &regions,
                    design.placed_size(),
                    above,
                    facing_margin(project, step),
                    (*stop, *stop_past),
                    tool_id.as_deref(),
                )
            }
        }
        (
            _,
            Task::Contour {
                side,
                start_depth,
                tabs,
                tool_id,
                ..
            },
        ) => {
            let bands = if tied {
                bands.clone()
            } else {
                vec![drawn(*start_depth, through_stock, *side)]
            };
            contour(&mut ctx, &bands, &lines, *tabs, tool_id.as_deref())
        }
        (_, Task::Finish(how)) => {
            let (width, height) = design.placed_size();
            let zero = side.offset(&project.base.origin, [width, height, project.base.thickness], false);
            finish::finish(&mut ctx, cuts.as_deref().unwrap_or_default(), how, parts, zero)
        }
        (
            _,
            Task::Chamfer {
                tip_clearance,
                tool_id,
                ..
            },
        ) if tied => chamfer_tied(&mut ctx, &shapes, *tip_clearance, tool_id.as_deref()),
        (
            _,
            Task::Chamfer {
                side,
                width,
                start_depth,
                tip_clearance,
                tool_id,
            },
        ) => chamfer(
            &mut ctx,
            &regions,
            *side,
            *width,
            *start_depth,
            *tip_clearance,
            tool_id.as_deref(),
        ),
        (
            _,
            Task::Drill { pause, tool_id, .. },
        ) if tied => drill_tied(&mut ctx, &shapes, *pause, tool_id.as_deref()),
        (
            _,
            Task::Drill {
                depth,
                depth_of,
                start_depth,
                pause,
                tool_id,
            },
        ) => drill(
            &mut ctx,
            &regions,
            Drilling {
                start: *start_depth,
                through: depth.is_none(),
                full_width: *depth_of == DrillDepth::FullWidth,
                pause: *pause,
            },
            tool_id.as_deref(),
        ),
        (
            _,
            Task::Thread {
                diameter,
                pitch,
                hand,
                depth,
                start_depth,
                hole,
                passes,
                spring,
                looser,
                tool_id,
                holes_there,
            },
        ) => {
            let how = Threading {
                thread: crate::threads::Thread::new(*diameter, *pitch),
                hand: *hand,
                start: *start_depth,
                length: *depth,
                hole: *hole,
                passes: *passes,
                spring: *spring,
                looser: *looser,
                holes_there: *holes_there,
            };
            if tied {
                thread_tied(&mut ctx, &shapes, how, tool_id.as_deref())
            } else {
                thread(&mut ctx, &regions, how, tool_id.as_deref())
            }
        }
        (
            Part::Pocket,
            Task::Flat {
                clearing_tool_ids,
                allowance,
                pocket_depth,
                insert_thickness,
                ..
            },
        ) => flat_pocket(
            &mut ctx,
            &regions,
            clearing_tool_ids,
            *allowance,
            insert_thickness - pocket_depth,
        ),
        (
            Part::Plug,
            Task::Flat {
                clearing_tool_ids,
                allowance,
                tabs,
                pocket_depth,
                insert_thickness,
                insert_margin,
                insert_style,
                saw_gap,
                cut_out,
                ..
            },
        ) => {
            let insert = FlatInsert {
                allowance: *allowance,
                tabs: *tabs,
                pocket_depth: *pocket_depth,
                thickness: *insert_thickness,
                margin: *insert_margin,
                saw_gap: *saw_gap,
            };
            match insert_style {
                InsertStyle::Loose => flat_insert(&mut ctx, &regions, insert, clearing_tool_ids),
                InsertStyle::Backer => {
                    let cut = flat_backer(&mut ctx, &regions, insert, clearing_tool_ids, *cut_out);
                    match cut {
                        Some(cut) if *cut_out => cut_piece_out(
                            &mut ctx,
                            cut,
                            *insert_thickness,
                            *tabs,
                            clearing_tool_ids,
                        ),
                        other => other,
                    }
                }
            }
        }
        (
            Part::Pocket,
            Task::Vcarve {
                clearing_tool_ids,
                vbit_tool_id,
                ..
            },
        ) => vcarve_pocket(
            &mut ctx,
            &regions,
            clearing_tool_ids,
            vbit_tool_id.as_deref(),
        ),
        (
            Part::Plug,
            Task::Vcarve {
                engagement_depth,
                saw_gap,
                glue_gap,
                relief,
                tuning,
                plug_margin,
                plug_thickness,
                clearing_tool_ids,
                vbit_tool_id,
                cut_out,
                tabs,
                ..
            },
        ) => {
            let cut = vcarve_plug_cut(
                &mut ctx,
                &regions,
                PlugShape {
                    engagement: *engagement_depth,
                    glue_gap: *glue_gap,
                    relief: *relief,
                    relief_keep: tuning.relief_keep,
                    saw_gap: *saw_gap,
                    margin: *plug_margin,
                    cut_out: *cut_out,
                },
                clearing_tool_ids,
                vbit_tool_id.as_deref(),
            );
            match cut {
                Some(cut) if *cut_out => {
                    cut_piece_out(&mut ctx, cut, *plug_thickness, *tabs, clearing_tool_ids)
                }
                other => other,
            }
        }
    };
    let cut = match cut {
        Some(cut) if lowered > 0.0 => {
            let (blank, cleared) = inlay_blank(&regions, &cut.pocket, &step.task);
            Some(lower_pocket(
                cut,
                lowered,
                Setup::of(project, step),
                blank,
                &cleared,
            ))
        }
        other => other,
    };
    // Where the pocket ends up shallower than the plug needs to go in.
    let mut narrow: Vec<[Point; 2]> = Vec::new();
    if let (
        Task::Vcarve {
            engagement_depth,
            vbit_tool_id,
            ..
        },
        Some(_),
    ) = (&step.task, &cut)
    {
        if let Some(vbit) = vbit_tool_id
            .as_deref()
            .and_then(|id| project.tools.iter().find(|t| t.id == id))
        {
            let (half_angle, tip_radius) = vbit_shape(vbit);
            let radius = tip_radius + engagement_depth * half_angle.tan();
            // The drawn shapes lie on the grid otherwise than the plug's
            // mirrored ones: if they cannot be carved, the plug is refused
            // with the pocket's error, not made alone.
            narrow = match narrow_parts(&regions, radius) {
                Ok(found) => found,
                Err(e) => {
                    ctx.errors.push(carving_error(&e, |q| q));
                    Vec::new()
                }
            };
            let length: f64 = narrow.iter().map(|s| distance(s[0], s[1])).sum();
            if length < 0.5 {
                narrow.clear();
            } else {
                ctx.warnings.push(format!(
                    "About {} mm of the design is too narrow for the plug to seat: it goes in by {} mm. These parts are marked on the drawing.",
                    num(length.round()),
                    num(*engagement_depth)
                ));
            }
        }
    }
    let Context {
        errors,
        mut before,
        mut warnings,
        mut notes,
        helices,
        tabs_laid,
        ..
    } = ctx;
    notes.extend(helix_notes(helices));
    let (Some(cut), true) = (cut, errors.is_empty()) else {
        return Err(errors);
    };
    let pocket = cut.pocket;
    let frame = cut.frame;
    let origin = cut.origin;
    let flat_fit = cut.flat_fit;
    let cuttable = cut.cuttable;
    let through = cut.through;
    let piece = cut.piece;
    let cut_width = cut.cut_width;
    let gone = cut.gone;
    let size_given = cut.size_given;
    let tabs_left = cut.tabs;
    // The lines a contour ran along count with the areas.
    let shapes = extent(
        &pocket
            .iter()
            .cloned()
            .chain(cut.lines.iter().cloned().map(Region::new))
            .collect::<Vec<_>>(),
    );

    let (width, height) = cut.board.unwrap_or_else(|| design.placed_size());
    // A model's shapes, placed by turning and moving its part, may stand a
    // hair off an edge they lie on: what rounding leaves is not outside.
    let slack = if tied { 1e-6 } else { 0.0 };
    if part == Part::Pocket
        && crate::axis::WholeStock::of(project).is_some_and(|stock| {
            regions.iter().flat_map(|r| r.outer.iter()).chain(cut.lines.iter().flatten()).any(|p| !stock.holds(p, slack))
        })
    {
        warnings.push(
            "Some of the shapes lie outside the stock, and the tool cuts there too. Keep clamps, stops and pins out of its way.".into(),
        );
    }

    // An operation is named by the user; an inlay's two files also say which part they are.
    let title = if plain {
        format!("{} - {}", project.name, step.name)
    } else {
        format!("{} - {} - {}", project.name, step.name, name)
    };
    let mut program = Program {
        name: title.clone(),
        // On the 4th axis none of the stock's origin is true.
        origin: axis.is_none().then(|| side.origin(&project.base.origin, part == Part::Plug)),
        side: side.header(part == Part::Pocket),
        tools: cut.tools,
        safe_z: axis.as_ref().map_or_else(|| Setup::of(project, step).safe_height, |on| on.travel),
        moves: match &axis {
            Some(on) => on.turned(cut.moves),
            None => cut.moves,
        },
        as_laid: Vec::new(),
    };
    if cut.as_laid {
        program.as_laid = vec![[0, program.moves.len()]];
    }
    project_numbers(project, &mut program);
    let blank = part == Part::Plug;
    let frames = match &axis {
        Some(on) => on.frames(&program.moves),
        None => Frames::one(side.offset(&project.base.origin, [width, height, thickness], blank)),
    };
    let places = crate::axis::Places::of(project, [width, height, thickness]).map_err(|why| vec![why])?;
    let (gcode, interpreted, stats, stick_out, on_axis) = finish(&program, machine, name, &frames, blank, places.as_ref())?;
    before.extend(origin_before(project, thickness, blank));
    before.extend(origin_probe_before(project, blank));
    before.extend(side.before(blank));
    if size_given && !side.moved(blank) {
        before.extend(exact_board_before(project, width, height, blank));
    }
    before.extend(stick_out.iter().filter_map(|s| s.said.clone()));
    let before = crate::axis::before_run_of(&gcode, crate::axis::true_of_the_bar(project, before));

    let built = Built {
        part,
        stock: Stock {
            width,
            height,
            thickness,
            through,
        },
        narrow,
        cuttable,
        flat_fit,
        frame,
        origin,
        piece,
        cut_width,
        shapes,
        tabs: tabs_left,
        file_name: project_file_name(
            project,
            place_of(project, &step.id),
            &side.label(&cut_label(step, part), part == Part::Pocket),
        ),
        stats,
        gcode,
        before,
        warnings,
        // What the step cuts otherwise than when it was last generated, for
        // the user to see: not a fault.
        notes: {
            let mut notes = notes;
            if let Some(changed) = cuts
                .as_ref()
                .and_then(|cuts| crate::heights::since_built(project, step, cuts))
            {
                notes.push(changed);
            }
            if let Some(unused) = cuts
                .as_ref()
                .and_then(|cuts| crate::heights::leave_not_applied(project, step, cuts))
            {
                notes.push(unused);
            }
            if let Some(short) = cuts
                .as_ref()
                .and_then(|cuts| crate::heights::cut_short(step, cuts))
            {
                notes.push(short);
            }
            notes
        },
        program,
        interpreted,
        pocket,
        gone,
        left_standing: Vec::new(),
        parted: Vec::new(),
        slowest: None,
        bar_turns: Vec::new(),
        means: Means::default(),
        stick_out,
        on_axis,
        left_between: cut.left_between,
        machine: machine.clone(),
    };
    Ok((built, tabs_laid))
}

/// Gives a program's tools the numbers the project has for them, so that
/// every file of the project calls for a tool by the same number. A tool the
/// project has no number for takes the lowest one that is free, from the
/// machine's first. Without any numbers in the project the program keeps
/// its own, counted from the machine's first in the order of use.
fn project_numbers(project: &Project, program: &mut Program) {
    if project.tool_numbers.is_empty() {
        return;
    }
    let mut taken: Vec<u32> = project.tool_numbers.values().copied().collect();
    let mut to: HashMap<u32, u32> = HashMap::new();
    for t in &program.tools {
        let number = project.tool_number(&t.tool).unwrap_or_else(|| {
            let free = (project.machine.first_tool..)
                .find(|n| !taken.contains(n))
                .unwrap_or(project.machine.first_tool);
            taken.push(free);
            free
        });
        to.insert(t.number, number);
    }
    for t in &mut program.tools {
        t.number = to[&t.number];
    }
    for m in &mut program.moves {
        if let Move::ToolChange { number } = m {
            *number = to.get(number).copied().unwrap_or(*number);
        }
    }
    // One line for a bit that came under two numbers, and in the order of
    // the numbers: the order the machine is loaded in.
    program.tools.sort_by_key(|t| t.number);
    program.tools.dedup_by_key(|t| t.number);
}

/// What a file is cut from, for what it asks to be done before it is run:
/// the stock, or the blank of a plug or an insert, which is a board of its
/// own.
pub(crate) fn blank_word(blank: bool) -> &'static str {
    if blank {
        "board"
    } else {
        "stock"
    }
}

/// What to do before a file is run on a stock (or, with `blank`, a plug's or
/// insert's board) `thickness` thick, for where the project's work origin
/// is: with Z0 on the bed, every depth counts on it being as thick as the
/// project says. Nothing of it is true of a file on the 4th axis, here or in
/// the two below.
fn origin_before(project: &Project, thickness: f64, blank: bool) -> Option<String> {
    (project.base.origin.z == OriginZ::Bed && !project.base.held.on_axis()).then(|| {
        format!(
            "Check that the {} is {} mm thick, as Z0 is on the bed under it and every depth counts on that thickness.",
            blank_word(blank),
            num(thickness)
        )
    })
}

/// What to do before a file is run with Z0 on the bed: the Carvera's
/// automatic Z probe sets Z0 on the top of the stock (or the board of a
/// plug or an insert, with `blank`), where the file does not count from.
fn origin_probe_before(project: &Project, blank: bool) -> Option<String> {
    (project.base.origin.z == OriginZ::Bed && !project.base.held.on_axis()).then(|| {
        let what = blank_word(blank);
        format!("Set Z0 on the bed by hand, or turn the automatic Z probe off: the Carvera's probe sets Z0 on the top of the {what}, and every cut would be made the {what}'s thickness too high.")
    })
}

/// What to do before a file is run on a stock (or, with `blank`, a board)
/// `width` × `height` whose
/// size the file only gives as one to use at least, or to trim to after:
/// with the work origin away from the bottom-left corner, the point the file
/// is measured from is where the board ends, so the board must be that size.
fn exact_board_before(project: &Project, width: f64, height: f64, blank: bool) -> Option<String> {
    let origin = project.base.origin;
    if origin.x == OriginX::Left && origin.y == OriginY::Bottom || project.base.held.on_axis() {
        return None;
    }
    let x = match origin.x {
        OriginX::Left => "left",
        OriginX::Middle => "middle",
        OriginX::Right => "right",
    };
    let y = match origin.y {
        OriginY::Bottom => "bottom",
        OriginY::Middle => "middle",
        OriginY::Top => "top",
    };
    let point = match (origin.x, origin.y) {
        (OriginX::Middle, OriginY::Middle) => "its centre".to_string(),
        (OriginX::Middle, _) => format!("the middle of its {y} edge"),
        (_, OriginY::Middle) => format!("the middle of its {x} edge"),
        _ => format!("its {y} {x} corner"),
    };
    let round = |v: f64| num((v * 100.0).round() / 100.0);
    Some(format!(
        "Cut the {} to exactly {} × {} mm, as the work origin is {point}.",
        blank_word(blank),
        round(width),
        round(height)
    ))
}

/// Writes a program as G-code, checks the text and reads it back. `name` is
/// what the file cuts, for messages. The program is in its board's frame;
/// the file is measured from where the project's work origin lies in that
/// frame ([`Frames`]), and what is read back is in the board's frame again,
/// of a file with several sides in that of its first.
///
/// `blank`: the file is cut on a board of its own, not the stock. With the
/// machine's holder known, how far each bit must stick out is worked out as
/// far as it is known before the file is simulated, and the file is
/// refused where no seating of a bit can work. On the 4th axis it is refused
/// too where a tool comes too near one of `places`, and the holder is kept
/// off them.
fn finish(
    program: &Program,
    machine: &Machine,
    name: &str,
    frames: &Frames,
    blank: bool,
    places: Option<&crate::axis::Places>,
) -> Result<(String, Interpreted, Stats, Vec<crate::stick_out::StickOut>, Option<crate::stick_out::OnAxis>), Vec<String>> {
    let (mut gcode, interpreted, stats) = written(program, machine, name, frames)?;
    let (stick_out, on_axis) = kept_off(&mut gcode, &interpreted, &program.tools, machine, blank, places)?;
    Ok((gcode, interpreted, stats, stick_out, on_axis))
}

/// [`finish`] up to how far the bits must stick out, whose lines in the
/// header are there and say nothing yet.
fn written(program: &Program, machine: &Machine, name: &str, frames: &Frames) -> Result<(String, Interpreted, Stats), Vec<String>> {
    progress::report(Stage::Write, 0, 0);
    // Named one by one: a clone of `program` would copy its moves for nothing.
    let gcode = frames.text(&Program {
        name: program.name.clone(),
        origin: program.origin.clone(),
        side: program.side.clone(),
        tools: program.tools.clone(),
        safe_z: program.safe_z,
        moves: frames.as_written(&program.moves, &program.as_laid),
        as_laid: Vec::new(),
    });
    let (gcode, asked) = crate::axis::with_firmware(gcode);
    // A line for each bit's stick-out after the program's name, its tools
    // and where its origin is.
    let header = asked + 1 + program.tools.len() + usize::from(program.origin.is_some()) + program.side.len();
    let gcode = crate::stick_out::with_header_lines(gcode, frames.on_axis() || machine.holding_known(), &program.tools, header);

    // The file must satisfy the firmware's rules and read back cleanly. A
    // failure here is a bug in this app, never the user's doing.
    let lint = frames.lint(&gcode);
    if !lint.is_empty() {
        return Err(vec![format!(
            "Internal error: the G-code breaks a firmware rule ({}).",
            lint[0]
        )]);
    }
    let interpreted = frames.read(&gcode, frames.first())?;

    if let Some(why) = program.on_axis().then(|| crate::axis::past_the_machine(&interpreted, frames.first(), machine, name)).flatten() {
        return Err(vec![why]);
    }

    // Everything the tool does, from the first move to the last, has to fit
    // within the machine's travel wherever the board is clamped.
    for (axis, along) in [(0, "X"), (1, "Y")] {
        let (low, high) = interpreted
            .segments
            .iter()
            .flat_map(|s| [s.from[axis], s.to[axis]])
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), v| {
                (low.min(v), high.max(v))
            });
        if high - low > machine.travel[axis] {
            return Err(vec![format!(
                "The {} spans {} mm in {along}, more than the {} can travel ({} mm).",
                name,
                num((high - low).ceil()),
                machine.name,
                num(machine.travel[axis])
            )]);
        }
    }

    let stats = Stats {
        lines: interpreted.lines,
        cutting_length: interpreted.cutting_length(),
        minutes: interpreted.minutes(machine.rapid_rate) + frames.turn_minutes(&interpreted, None),
        tool_change_minutes: interpreted.tool_changes.len() as f64 * machine.tool_change_seconds
            / 60.0,
        tools: program.tools.iter().map(|t| t.tool.name.clone()).collect(),
        tool_changes: interpreted.tool_changes.len() as u32,
        per_tool: program
            .tools
            .iter()
            .map(|t| {
                ToolStats {
                    number: t.number,
                    tool_id: t.tool.id.clone(),
                    name: t.tool.name.clone(),
                    cutting_length: interpreted.cutting_length_with(Some(t.number)),
                    minutes: interpreted.moving_minutes(machine.rapid_rate, Some(t.number))
                        + interpreted.dwell_minutes(Some(t.number))
                        + frames.turn_minutes(&interpreted, Some(t.number)),
                    profile: crate::sim::ToolProfile::of(&t.tool),
                }
            })
            .collect(),
    };
    Ok((gcode, interpreted, stats))
}

#[cfg(test)]
pub(crate) mod tests;
