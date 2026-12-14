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
use crate::ops::chamfer::{self, EdgeBit, EdgePlan, EdgeSpec};
use crate::ops::pass_count;
use crate::ops::rest::{Cells, Tops};
use crate::parts::Parts;
use crate::ops::clear::{
    centres, clear_centres, finish_wall_pieces, finish_walls, raster_centres, tracks_within, ClearParams,
};
use crate::ops::profile::{
    follow, follow_depths, follow_line, follow_runs, follow_with, profile, profile_with, Laps, Placed,
    ProfileError, ProfileParams, ProfileReport, Tabs,
};
use crate::ops::vcarve::{
    narrow_parts, plug_relief, vcarve, vcarve_plug, VcarveError, VcarveParams,
};
use crate::post::carvera;
use crate::progress::{self, Stage};
use crate::project::{
    DrillDepth, FacingStop, FeatureKind, Hand, InsertStyle, Machine, OriginX, OriginY, OriginZ, PassDirection,
    Pattern, Project, Setup, Side, Step, Task, TabsBy, VcarveTuning,
};
use crate::sim::{self, HeightMap, ToolProfile};
use crate::toolpath::{
    fit_arcs, measured_from, thin, Helices, Move, PathBuilder, Program, ProgramTool, ARC_FIT_TOLERANCE, THIN_TOLERANCE,
};
use crate::tools::{CuttingSettings, Material, Profile, Tool, ToolKind};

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
        (_, Task::Glue { .. }) => "glue-up",
        (_, Task::Saw { .. }) => "sawing",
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

/// A flat inlay follows its drawing while the area the tool leaves out and
/// adds is no more than this share of the drawing's.
const AS_DRAWN_SHARE: f64 = 0.002;

/// Overlap of a flat insert and the stock under this, mm², is the
/// rounding of curves.
const INTERFERENCE_AREA: f64 = 0.01;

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
    /// How far each bit must stick out of the holder, in the order of the
    /// file's tools: empty while the machine's holder is not known. From the
    /// file's heights alone until it is simulated, and then with what the
    /// simulation found as well.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub stick_out: Vec<crate::stick_out::StickOut>,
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
        Some(Heights { cell: map.cell, origin: [x0 as f64 * map.cell, y0 as f64 * map.cell], nx, z })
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
        let index = |v: f64, n: usize| ((v / map.cell - 0.5).floor().max(0.0) as usize).min(n);
        for iy in index(y0, map.ny)..(index(y1, map.ny) + 1).min(map.ny) {
            for ix in index(x0, map.nx)..(index(x1, map.nx) + 1).min(map.nx) {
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
            let index = |v: f64, n: usize| ((v / map.cell).floor().max(0.0) as usize).min(n);
            for iy in index(y0, map.ny)..index(y1 + map.cell, map.ny) {
                for ix in index(x0, map.nx)..index(x1 + map.cell, map.nx) {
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
pub fn build_listed(
    project: &Project,
    step_id: &str,
    part: Part,
    standing: Option<f64>,
    stock: Option<OnStock>,
    parts: &Parts,
) -> Result<Built, Vec<String>> {
    progress::report(Stage::Paths, 0, 0);
    let machine = &project.machine;
    let step = project
        .steps
        .iter()
        .find(|j| j.id == step_id)
        .ok_or_else(|| vec!["This inlay no longer exists.".to_string()])?;
    if step.task.is_by_hand() {
        return Err(vec![format!(
            "\"{}\" is done by hand: it has no file.",
            step.name
        )]);
    }
    // What of a model's shapes keeps the step from being cut. A pocket, a
    // contour, a chamfer, a drilling or a thread that takes its heights from the model
    // cuts each shape from where to where the model says, and never to the
    // depths typed into it.
    let refused = crate::heights::refusals(project, step);
    let cuts = match (&step.from_model, &step.task) {
        (
            Some(_),
            Task::Pocket { .. }
            | Task::Contour { .. }
            | Task::Chamfer { .. }
            | Task::Drill { .. }
            | Task::Thread { .. },
        ) => Some(crate::heights::shape_cuts(project, step)?),
        _ => None,
    };
    if !refused.is_empty() {
        return Err(refused);
    }
    // A pocket that clears down to the part needs each part whose outline
    // it holds: without it, it is refused, never cut as its flat levels.
    let wanted = crate::parts::wanted_by(project, step);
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
    let through_cut = Setup::of(project, step).through_cut;
    let design = project
        .design
        .as_ref()
        .ok_or_else(|| vec!["The project has no design.".to_string()])?;
    // Of a step tied to the model, its shapes band by band, or a drilling's
    // and a chamfer's shape by shape, and what is to be said of them.
    let shape_by_shape = matches!(step.task, Task::Chamfer { .. } | Task::Drill { .. } | Task::Thread { .. });
    let mut down: Vec<DownTo> = Vec::new();
    let (bands, said_of_bands) = match (&cuts, &to_model) {
        (Some(cuts), Some(to_model)) => {
            let (plan, bands, said) = down_to_the_part_plan(project, step, cuts, parts, to_model)?;
            down = plan;
            (bands, said)
        }
        (Some(cuts), None) if !shape_by_shape => tied_bands(project, step, cuts, through_cut)?,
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
        // Worked out from the V-bit once it is known.
        (_, Task::Chamfer { .. } | Task::Glue { .. } | Task::Saw { .. }) => {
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
    } else if tied {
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
            _ if plain => format!(
                "The cut is {} mm deep but the stock is only {} mm thick.{}",
                num(depth),
                num(thickness),
                match v_bit.and_then(|tool| Some((tool, groove_kind(tool.kind)?.1))) {
                    Some((tool, kind)) => format!(
                        " \"{}\" is {kind}, which does not cut through the stock: make the cut shallower.",
                        tool.name
                    ),
                    None if matches!(
                        &step.task,
                        Task::Contour { .. } | Task::Drill { .. } | Task::Thread { .. }
                    ) =>
                    {
                        " To cut right through, choose \"through the stock\".".into()
                    }
                    None => String::new(),
                }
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
    };
    let cut = match (part, &step.task) {
        // Turned away above.
        (_, Task::Glue { .. } | Task::Saw { .. }) => None,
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
        && regions
            .iter()
            .flat_map(|r| r.outer.iter())
            .chain(cut.lines.iter().flatten())
            .any(|p| p[0] < -slack || p[1] < -slack || p[0] > width + slack || p[1] > height + slack)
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
        origin: Some(project.base.origin.describe(part == Part::Plug)),
        tools: cut.tools,
        safe_z: Setup::of(project, step).safe_height,
        moves: cut.moves,
    };
    project_numbers(project, &mut program);
    let origin_at = project.base.origin.offset(width, height, thickness);
    let blank = part == Part::Plug;
    let (gcode, interpreted, stats, stick_out) =
        finish(&program, machine, name, origin_at, thickness, blank)?;
    before.extend(origin_before(project, thickness, blank));
    before.extend(origin_probe_before(project, blank));
    if size_given {
        before.extend(exact_board_before(project, width, height, blank));
    }
    before.extend(stick_out.iter().filter_map(|s| s.said.clone()));

    Ok(Built {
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
        file_name: project_file_name(project, place_of(project, &step.id), &cut_label(step, part)),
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
        stick_out,
        machine: machine.clone(),
    })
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
/// project says.
fn origin_before(project: &Project, thickness: f64, blank: bool) -> Option<String> {
    (project.base.origin.z == OriginZ::Bed).then(|| {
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
    (project.base.origin.z == OriginZ::Bed).then(|| {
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
    if origin.x == OriginX::Left && origin.y == OriginY::Bottom {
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
/// the file is measured from `origin`, where the project's work origin lies
/// in that frame, and what is read back is in the board's frame again.
///
/// The file is cut on a board `thickness` thick (`blank`: a board of its
/// own, not the stock): with the machine's holder known, how far each bit
/// must stick out is worked out from the file's heights, and the file is
/// refused where no seating of a bit can work.
fn finish(
    program: &Program,
    machine: &Machine,
    name: &str,
    origin: [f64; 3],
    thickness: f64,
    blank: bool,
) -> Result<(String, Interpreted, Stats, Vec<crate::stick_out::StickOut>), Vec<String>> {
    progress::report(Stage::Write, 0, 0);
    // Curves are worked out as short straight cuts; they are written as arcs,
    // and what is left without the points that add nothing to its shape.
    let moves = thin(&fit_arcs(&program.moves, ARC_FIT_TOLERANCE), THIN_TOLERANCE);
    let gcode = carvera::write(&Program {
        moves: measured_from(&moves, origin),
        ..program.clone()
    });
    // A line for each bit's stick-out after the program's name, its tools
    // and where its origin is.
    let header = 1 + program.tools.len() + usize::from(program.origin.is_some());
    let mut gcode = crate::stick_out::with_header_lines(gcode, machine, &program.tools, header);

    // The file must satisfy the firmware's rules and read back cleanly. A
    // failure here is a bug in this app, never the user's doing.
    let lint = carvera::lint(&gcode);
    if !lint.is_empty() {
        return Err(vec![format!(
            "Internal error: the G-code breaks a firmware rule ({}).",
            lint[0]
        )]);
    }
    let interpreted = gcode::interpret_at(&gcode, origin).map_err(|e| {
        vec![format!(
            "Internal error: the G-code does not read back ({e})."
        )]
    })?;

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
    let stick_out =
        crate::stick_out::of_heights(&mut gcode, machine, &program.tools, &interpreted, thickness, blank)?;

    let stats = Stats {
        lines: interpreted.lines,
        cutting_length: interpreted.cutting_length(),
        minutes: interpreted.minutes(machine.rapid_rate),
        tool_change_minutes: interpreted.tool_changes.len() as f64 * machine.tool_change_seconds
            / 60.0,
        tools: program.tools.iter().map(|t| t.tool.name.clone()).collect(),
        tool_changes: interpreted.tool_changes.len() as u32,
        per_tool: program
            .tools
            .iter()
            .map(|t| {
                let mine = || interpreted.segments.iter().filter(|s| s.tool == t.number);
                ToolStats {
                    number: t.number,
                    tool_id: t.tool.id.clone(),
                    name: t.tool.name.clone(),
                    cutting_length: mine().filter(|s| !s.rapid).map(|s| s.length()).sum(),
                    minutes: mine()
                        .map(|s| s.length() / if s.rapid { machine.rapid_rate } else { s.feed })
                        .sum::<f64>()
                        + interpreted.dwell_minutes(Some(t.number)),
                    profile: crate::sim::ToolProfile::of(&t.tool),
                }
            })
            .collect(),
    };
    Ok((gcode, interpreted, stats, stick_out))
}

/// What is known while a step is turned into moves, and what has been found
/// wrong with it so far.
struct Context<'a> {
    project: &'a Project,
    step: &'a Step,
    /// What the part is cut in: the stock's material, or the material of a plug.
    material: &'a Material,
    machine: &'a Machine,
    /// Depth of the pocket floor, mm.
    depth: f64,
    /// How deep an end mill starts clearing, where the material above is gone
    /// already, mm. 0 but in a pocket that starts below the surface.
    start: f64,
    /// The shape of the path an end mill clears an area along.
    pattern: Pattern,
    /// Which way its side-to-side passes run.
    direction: PassDirection,
    errors: Vec<String>,
    /// What to do before the file is run.
    before: Vec<String>,
    /// What may not be cut as drawn or meant: worth checking.
    warnings: Vec<String>,
    /// What it does as asked, worth knowing.
    notes: Vec<String>,
    /// How its end mills went down into the areas they cleared, where a
    /// helix was asked for.
    helices: Helices,
    /// The stock as it stands when the list gets to the step, for a pocket or
    /// a contour that hangs on it. None where it is not known.
    stock: Option<OnStock<'a>>,
    /// Material that steps above this one took away and a bit longer than its
    /// cutting edges counts on being gone.
    counted: Vec<Counted>,
    /// How a contour's end mill goes, with the band each way is of.
    laps: Vec<(usize, Laps)>,
}

/// Material gone before a step that its file is right only without.
#[derive(Debug, Clone)]
struct Counted {
    /// Over what.
    over: Vec<Region>,
    /// How deep it is gone, mm: the stock there stands no higher.
    gone: f64,
    /// How deep it has to be gone for the file to be right, mm.
    needed: f64,
}

/// The open lines among these shapes of a drawing, where they lie on the
/// stock, without points on top of one another.
fn open_lines(design: &crate::project::Design, ids: &[u32]) -> Vec<Vec<Point>> {
    let mut lines = design.placed_lines(ids);
    for line in &mut lines {
        line.dedup_by(|a, b| distance(*a, *b) < 1e-9);
    }
    lines.retain(|line| line.len() >= 2);
    lines
}

/// The moves that cut one part, and the tools they use.
#[derive(Default)]
struct Cut {
    tools: Vec<ProgramTool>,
    moves: Vec<Move>,
    pocket: Vec<Region>,
    /// Size of the board when it is not the stock.
    board: Option<(f64, f64)>,
    /// For a plug: where its blank lies on the stock once turned over.
    frame: Option<PlugFrame>,
    /// For loose inserts: where their board's origin lies on the stock.
    origin: Option<Point>,
    flat_fit: Option<FlatFit>,
    cuttable: Vec<Vec<Point>>,
    /// How far below the board's bottom the moves cut on purpose.
    through: f64,
    /// The plug on its board, when it is cut out of a larger one.
    piece: Option<[f64; 4]>,
    /// Width of the cut that frees that plug.
    cut_width: Option<f64>,
    /// How far beyond the plug's edge the end mills cleared, when the plug
    /// is cut out of a larger board.
    overrun: f64,
    /// For a plug with a flat floor round it: what the end mills cut down to
    /// that floor, in the blank's own place, and how deep the floor lies.
    floor: Option<(Vec<Region>, f64)>,
    /// Material the moves expect to be gone already.
    gone: Option<Gone>,
    /// Open lines the moves run along, beside the areas of `pocket`.
    lines: Vec<Vec<Point>>,
    /// The board's size is one to use at least, or to trim to afterwards:
    /// the board the user clamps may be larger than `board`.
    size_given: bool,
    /// The tabs left across the cut round the shapes, on the stock.
    tabs: Vec<TabLeft>,
}

/// The shapes of a pocket or a contour that are cut from one depth to
/// another on one side of their outlines: all the shapes of a step on drawn
/// shapes, or those of a step tied to the model to which the model gives
/// the same heights.
#[derive(Debug, Clone)]
struct Band {
    /// The shapes' ids, in the step's order.
    shapes: Vec<u32>,
    /// Their areas as they sit on the stock: of drawn shapes, joined where
    /// they touch; of a model's, joined within the band only.
    regions: Vec<Region>,
    /// How deep the cut starts, where the material above is gone already, mm.
    start: f64,
    /// How deep it ends, mm: past the stock's bottom for a cut right
    /// through.
    depth: f64,
    /// Cut right through the stock on purpose.
    through: bool,
    /// Which side of their outlines a contour runs on.
    side: Side,
    /// Of a step tied to the model, each shape's own area as it is cut,
    /// before the band's are joined, and for an area a pocket on a part's
    /// outline clears, how deep it ends and which level it is. Empty for drawn
    /// shapes.
    parts: Vec<(u32, Vec<Region>, Option<(f64, String)>)>,
    /// Of the areas a pocket on a part's outline clears, the outline's id and
    /// the key of the level each is.
    levels: Vec<(u32, String)>,
    /// Of the model's areas that run past the part's open edges into the
    /// waste, with the tool let past them: how far each runs.
    open: Vec<OpenRun>,
}

impl Band {
    /// What it cuts, as a sentence names it: the levels of a part's outline
    /// that can be told apart each, and every other shape.
    fn named(&self) -> Vec<Named> {
        let mut out: Vec<Named> = Vec::new();
        for (shape, _, within) in &self.parts {
            let key = within.as_ref().map(|(_, key)| key.clone()).filter(|key| !key.is_empty());
            if !out.contains(&(*shape, key.clone())) {
                out.push((*shape, key));
            }
        }
        out
    }
}

/// How far a model's area runs past its part's open edges into the waste,
/// for a tool let past them.
#[derive(Debug, Clone)]
struct OpenRun {
    /// The shape, and which level of it, where it is a part's outline.
    shape: Named,
    /// An area a pocket on the outline `shape` clears, run into the waste
    /// by the step's margin; else an area an older app wrote open, run as
    /// far as it was written.
    margin: bool,
    /// How far the area as written runs past the part, mm.
    open: f64,
    /// The area as written.
    written: Vec<Region>,
    /// The part's outline, its outer edge only; empty where the drawing has
    /// none.
    outline: Vec<Region>,
    /// What is cut of the area: the stock's edge and the other parts take
    /// their share of its run.
    cut: Vec<Region>,
}

impl OpenRun {
    /// How the area's run past the part falls short of `radius`, which a
    /// round tool needs past the part's open edges to leave what it leaves
    /// at the end of its run in the waste: by how it was written, by the
    /// stock's edge or another part, or not at all.
    fn short_of(&self, radius: f64) -> Option<Short> {
        if radius > self.open + 1e-9 {
            return Some(Short::Written);
        }
        if self.outline.is_empty() {
            return None;
        }
        // The waste within the tool's radius of the part, where the area
        // runs into it, and what of that is not cut.
        let ring: Vec<Region> = offset(&self.outline, radius)
            .iter()
            .flat_map(|r| difference(r, &self.outline))
            .collect();
        let needed: Vec<Region> = self
            .written
            .iter()
            .flat_map(|r| intersection(r, &ring))
            .collect();
        let missing: Vec<Region> = needed
            .iter()
            .flat_map(|r| difference(r, &self.cut))
            .collect();
        let missing = open(&missing, SLIVER_WIDTH / 2.0);
        (total_area(&missing) > SLIVER_AREA).then_some(Short::CutShort)
    }
}

/// Why an open area runs less far past its part than a tool's radius.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Short {
    /// It was written so.
    Written,
    /// The stock's edge or another part cuts its run short.
    CutShort,
}

/// A band whose area is nowhere less than this, mm², is none: what the
/// rounding of two outlines that run along each other leaves.
const SLIVER_AREA: f64 = 0.01;

/// Of what is left between two outlines that run along each other, what is
/// thinner than this is the rounding of each, mm: a curved wall thinned
/// once for one shape and once for another leaves hairlines along it, long
/// enough to pass [`SLIVER_AREA`].
const SLIVER_WIDTH: f64 = 0.05;

/// What of band `index`'s area the bands before it in the same step do not
/// clear down to its start: where a pocket, cutting band by band, expects
/// the material above the band to be gone before it runs. All of it for a step
/// that does not clear areas, as a contour does not.
fn uncovered(bands: &[Band], index: usize, clears_areas: bool) -> Vec<Region> {
    let band = &bands[index];
    let round: Vec<Region> = bands[..index]
        .iter()
        .filter(|b| clears_areas && b.depth >= band.start - 1e-9)
        .flat_map(|b| b.regions.iter().cloned())
        .collect();
    if round.is_empty() {
        return band.regions.clone();
    }
    let round = union(&round);
    let left: Vec<Region> = band
        .regions
        .iter()
        .flat_map(|r| difference(r, &round))
        .collect();
    open(&left, SLIVER_WIDTH / 2.0)
        .into_iter()
        .filter(|r| r.area() > SLIVER_AREA)
        .collect()
}

/// The outer edges of the outlines of the parts in the drawing, of the part
/// `model` or of every other part: a part's outline is its outer edge alone,
/// whatever ways through it there are.
fn outlines_of(design: &crate::project::Design, model: u32, same: bool) -> Vec<Region> {
    design
        .regions
        .iter()
        .filter(|r| {
            r.feature.as_ref().is_some_and(|f| {
                (f.model == model) == same && f.kind == FeatureKind::Outline && !f.lost
            })
        })
        .map(|r| Region::new(r.outer.clone()))
        .collect()
}

/// The bands of a pocket or a contour tied to the model, from where to where
/// it cuts each of its shapes, and what is to be said of them: the shapes
/// cut alike gathered in one band, the bands the shallowest first, then by
/// depth, those right through the stock last, and of those the ones cut
/// inside their shapes before the ones cut outside, so that a window is cut
/// out before the part round it is cut free. Fails with what cannot be cut
/// as the step asks.
///
/// A part's outline is cut round its outer edge alone: a way through it is a
/// shape of its own, cut when it is chosen.
///
/// The waste an open area runs into is taken as far as the stock's edge
/// only, past which is air, and is kept off every other part. Where the
/// step keeps the tool inside the part, an open area is cut off at the
/// part's outline as well, a shape of the same part in the drawing.
///
/// A shape with nothing to cut is left out, with a warning; the step is
/// refused when it has nothing else.
fn tied_bands(
    project: &Project,
    step: &Step,
    cuts: &[crate::heights::ShapeCut],
    through_cut: f64,
) -> Result<(Vec<Band>, Vec<String>), Vec<String>> {
    let Some(design) = &project.design else {
        return Ok((Vec::new(), Vec::new()));
    };
    let thickness = project.base.thickness;
    let tie = step.from_model.clone().unwrap_or_default();
    let (width, height) = design.placed_size();
    let stock = Region::new(vec![[0.0, 0.0], [width, 0.0], [width, height], [0.0, height]]);
    let on_the_stock = |q: &Point| [q[0].clamp(0.0, width), q[1].clamp(0.0, height)];
    let mut errors: Vec<String> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    // Each shape left out, and why: it has nothing to cut, or nothing of it
    // is left once it is kept where the tool may go.
    let mut nothing: Vec<String> = Vec::new();
    // The shapes of the part that reach past the stock's edge.
    let mut past_the_edge: Vec<Named> = Vec::new();
    let names = LevelNames::of(project, step);
    let within_the_stock = |regions: &[Region]| -> Vec<Region> {
        regions
            .iter()
            .flat_map(|r| intersection(r, std::slice::from_ref(&stock)))
            .map(|r| {
                Region::with_holes(
                    r.outer.iter().map(on_the_stock).collect(),
                    r.holes
                        .iter()
                        .map(|h| h.iter().map(on_the_stock).collect())
                        .collect(),
                )
            })
            .filter(|r| r.area() > SLIVER_AREA)
            .collect()
    };
    // Each band, with its shapes' areas as yet apart.
    let mut bands: Vec<Band> = Vec::new();
    for cut in cuts {
        let Some(feature) = design
            .regions
            .iter()
            .find(|r| r.id == cut.shape)
            .and_then(|r| r.feature.as_ref())
        else {
            continue;
        };
        if let Some(why) = &cut.nothing_to_cut {
            nothing.push(format!("{why} It is left out."));
            continue;
        }
        // A pocket on the part's outline: each area it keeps, a band of its
        // own heights, the open ones run into the ring of waste round it.
        if feature.kind == FeatureKind::Outline && matches!(step.task, Task::Pocket { .. }) {
            let areas = match crate::heights::outline_areas(project, step, cut.shape, feature, tie.leave) {
                Ok(areas) => areas,
                Err(e) => {
                    errors.push(e);
                    continue;
                }
            };
            let own: Vec<Region> = design
                .placed_regions(&[cut.shape])
                .into_iter()
                .map(|r| Region::new(r.outer))
                .collect();
            let margin = tie.margin;
            // The other parts stand where they stand: neither the areas nor
            // the ring go into them.
            let others = other_outlines(design, cut.shape);
            let mut ring: Vec<Region> = if margin > 0.0 && areas.iter().any(|a| a.open) {
                offset(&own, margin)
                    .iter()
                    .flat_map(|r| difference(r, &own))
                    .flat_map(|r| difference(&r, &others))
                    .collect()
            } else {
                Vec::new()
            };
            // Of some levels picked, the ring beside those open alone; the
            // levels not picked are left as they stand, and the material round
            // them with them.
            if tie.levels_of(cut.shape).is_some() && !ring.is_empty() {
                ring = beside_open_edges(&ring, &own, &areas, margin);
            }
            let lost = crate::heights::lost_levels(step, cut.shape, feature);
            if !lost.is_empty() {
                warnings.push(crate::heights::lost_levels_said(cut.shape, lost.len()));
            }
            // A level of which what is typed leaves nothing. One the part
            // has nothing of is left out without a word, as ever.
            for level in cut.levels.iter().filter(|level| level.by_typing) {
                nothing.extend(level.nothing_to_cut.iter().map(|why| format!("{why} It is left out.")));
            }
            for area in areas {
                let key = Some(area.key.clone()).filter(|key| !key.is_empty());
                let floor = feature.areas.iter().find(|a| a.key == area.key).map_or(thickness, |a| a.floor);
                // Of a level that nothing is left of, as it lies.
                let mut left_out = |wholly: &str| {
                    let said = match &key {
                        Some(key) => format!(
                            "{} lies wholly {wholly}, so it is not cut.",
                            crate::heights::capital(&names.with_its_depth(cut.shape, key, thickness - floor))
                        ),
                        None => format!("Of shape {}, the part's outline, an area lies wholly {wholly}, so it is not cut.", cut.shape),
                    };
                    if !nothing.contains(&said) {
                        nothing.push(said);
                    }
                };
                let open = area.open && !ring.is_empty();
                let mut written = if others.is_empty() {
                    vec![area.region]
                } else {
                    difference(&area.region, &others)
                        .into_iter()
                        .filter(|r| r.area() > SLIVER_AREA)
                        .collect()
                };
                if written.is_empty() {
                    left_out("under another part");
                    continue;
                }
                if open {
                    written.extend(ring.iter().cloned());
                    written = union(&written);
                }
                let whole = total_area(&written);
                let regions = within_the_stock(&written);
                if regions.is_empty() {
                    left_out("outside the stock");
                    continue;
                }
                let past = (cut.shape, key.clone());
                if !open && whole - total_area(&regions) > SLIVER_AREA && !past_the_edge.contains(&past) {
                    past_the_edge.push(past);
                }
                let open_run = open.then(|| OpenRun {
                    shape: (cut.shape, Some(area.key.clone()).filter(|key| !key.is_empty())),
                    margin: true,
                    open: margin,
                    written,
                    outline: own.clone(),
                    cut: regions.clone(),
                });
                // Not as one right through, also where it is typed so: those
                // go last, and it is to be cut before the levels in it that
                // start lower down.
                add_to_bands(&mut bands, cut.shape, regions, area.start, area.depth, false, Side::Inside, open_run, Some((area.depth, area.key)));
            }
            continue;
        }
        let mut regions = design.placed_regions(&[cut.shape]);
        if feature.kind == FeatureKind::Outline {
            regions = regions.into_iter().map(|r| Region::new(r.outer)).collect();
        }
        let mut open_run = None;
        if let Some(margin) = feature.open {
            let written = regions.clone();
            let outline = outlines_of(design, feature.model, true);
            let inside = tie.margin == 0.0;
            if inside {
                if outline.is_empty() {
                    errors.push(format!(
                        "Shape {} runs past the part's open edges, and the step keeps the tool inside the part, but the part's outline is not in the drawing to keep it to: write the part's shapes anew (in Edit, with the part selected: Its file, Write the shapes anew), or set Clear round the part to more than 0.",
                        cut.shape
                    ));
                    continue;
                }
                regions = regions
                    .iter()
                    .flat_map(|r| intersection(r, &outline))
                    .collect();
            }
            let others = outlines_of(design, feature.model, false);
            if !others.is_empty() {
                regions = regions
                    .iter()
                    .flat_map(|r| difference(r, &others))
                    .collect();
            }
            regions = within_the_stock(&regions);
            if regions.is_empty() {
                nothing.push(format!(
                    "Nothing is left of shape {} once it is kept within the stock{} and off the other parts, so it is not cut.",
                    cut.shape,
                    if inside { " and the part's outline" } else { "" }
                ));
                continue;
            }
            if !inside {
                open_run = Some(OpenRun {
                    shape: (cut.shape, None),
                    margin: false,
                    open: margin,
                    written,
                    outline,
                    cut: regions.clone(),
                });
            }
        }
        // Every shape but the outline is cut within the stock alone, past
        // which is air: so the bands of one step all end at its edge alike,
        // and none goes past it where one round it was kept from cutting.
        // The outline is cut round outside, wherever it runs.
        if feature.open.is_none() && feature.kind != FeatureKind::Outline {
            let whole = total_area(&regions);
            regions = within_the_stock(&regions);
            if regions.is_empty() {
                nothing.push(format!(
                    "Nothing of shape {} lies within the stock, so it is not cut.",
                    cut.shape
                ));
                continue;
            }
            if whole - total_area(&regions) > SLIVER_AREA {
                past_the_edge.push((cut.shape, None));
            }
        }
        if regions.is_empty() {
            continue;
        }
        let start = cut.start;
        // Right through as the part has it, the step's through cut past the
        // bottom; or to a depth typed for the shape, through or not.
        let depth = cut.depth.unwrap_or(thickness + through_cut);
        let side = cut.side.unwrap_or(Side::Inside);
        add_to_bands(&mut bands, cut.shape, regions, start, depth, cut.through, side, open_run, None);
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    // With nothing else to cut, what was left out is why nothing is.
    if bands.is_empty() && !nothing.is_empty() {
        return Err(nothing
            .into_iter()
            .map(|why| why.trim_end_matches(" It is left out.").to_string())
            .collect());
    }
    if !past_the_edge.is_empty() {
        warnings.push(format!(
            "{} past the edge of the stock: what of {} lies outside it is not cut.",
            crate::heights::capital(&names.named(&past_the_edge, "reaches", "reach")),
            if names.count(&past_the_edge) == 1 { "it" } else { "them" }
        ));
    }
    warnings.extend(nothing);
    for band in &mut bands {
        band.regions = union(&band.regions);
    }
    let outside = |b: &Band| b.through && b.side != Side::Inside;
    bands.sort_by(|a, b| {
        a.through
            .cmp(&b.through)
            .then(outside(a).cmp(&outside(b)))
            .then(a.start.total_cmp(&b.start))
            .then(a.depth.total_cmp(&b.depth))
    });
    if matches!(step.task, Task::Pocket { .. }) {
        through_before_what_lies_in_it(&mut bands);
    }
    Ok((bands, warnings))
}

/// Puts each band of a pocket that goes right through before the first band
/// that lies in it, starts below where it does, and that no band before it
/// clears down to there: a wide hole typed right through, with a narrower one
/// in its floor. Last, as a band right through goes otherwise, it would
/// leave its own material standing where the other's tool comes fast down.
fn through_before_what_lies_in_it(bands: &mut Vec<Band>) {
    for at in 0..bands.len() {
        if !bands[at].through {
            continue;
        }
        let first = (0..at).find(|&i| {
            bands[i].start > bands[at].start + 1e-9
                && uncovered(bands, i, true)
                    .iter()
                    .flat_map(|r| intersection(r, &bands[at].regions))
                    .map(|r| r.area())
                    .sum::<f64>()
                    > SLIVER_AREA
        });
        if let Some(first) = first {
            let band = bands.remove(at);
            bands.insert(first, band);
        }
    }
}

/// Adds a shape's areas, cut from `start` to `depth`, to the band of those
/// heights and side, or to a new one. `within`: of an area a pocket on the
/// part's outline clears, how deep it ends, and which level it is.
#[allow(clippy::too_many_arguments)]
fn add_to_bands(
    bands: &mut Vec<Band>,
    shape: u32,
    regions: Vec<Region>,
    start: f64,
    depth: f64,
    through: bool,
    side: Side,
    open_run: Option<OpenRun>,
    within: Option<(f64, String)>,
) {
    let level = within.as_ref().map(|(_, key)| (shape, key.clone()));
    let alike = |b: &&mut Band| {
        b.through == through
            && (b.start - start).abs() < 1e-9
            && (b.depth - depth).abs() < 1e-9
            && b.side == side
    };
    match bands.iter_mut().find(alike) {
        Some(band) => {
            if !band.shapes.contains(&shape) {
                band.shapes.push(shape);
            }
            band.regions.extend(regions.iter().cloned());
            band.parts.push((shape, regions, within));
            band.levels.extend(level);
            band.open.extend(open_run);
        }
        None => bands.push(Band {
            shapes: vec![shape],
            regions: regions.clone(),
            start,
            depth,
            through,
            side,
            parts: vec![(shape, regions, within)],
            levels: level.into_iter().collect(),
            open: open_run.into_iter().collect(),
        }),
    }
}

/// How far past the outline an open area's edge is looked for, mm: more than
/// the thinning of the area and of the outline, each written apart, leaves
/// between them, and less than any wall the tool is to keep off.
const OPEN_EDGE: f64 = 0.02;

/// Of the ring of waste round a part's outline `own`, what lies beside the
/// edges of the open `areas`, where they run out to the outline: within
/// `margin` of where each crosses it. The ring beside a wall stays, as the
/// material above a level not cleared does.
fn beside_open_edges(ring: &[Region], own: &[Region], areas: &[crate::heights::AreaCut], margin: f64) -> Vec<Region> {
    let open: Vec<Region> = areas.iter().filter(|a| a.open).map(|a| a.region.clone()).collect();
    let edges: Vec<Region> = offset(&open, OPEN_EDGE)
        .iter()
        .flat_map(|r| difference(r, own))
        .collect();
    if edges.is_empty() {
        return Vec::new();
    }
    let near = offset(&edges, margin);
    ring.iter()
        .flat_map(|r| intersection(r, &near))
        .filter(|r| r.area() > SLIVER_AREA)
        .collect()
}

/// The outer edges of the outlines of every part in the drawing but the
/// outline `shape`: of the other parts, and of the other bodies of its own.
fn other_outlines(design: &crate::project::Design, shape: u32) -> Vec<Region> {
    design
        .regions
        .iter()
        .filter(|r| {
            r.id != shape
                && r.feature.as_ref().is_some_and(|f| f.kind == FeatureKind::Outline && !f.lost)
        })
        .flat_map(|r| design.placed_regions(&[r.id]))
        .map(|r| Region::new(r.outer))
        .collect()
}

/// For a step tied to the model, what is to be gone before it runs: the
/// material above its shapes that start below the surface and that no band
/// before them in the step clears. None when there is none.
fn material_above(project: &Project, step: &Step, bands: &[Band]) -> Option<String> {
    let clears_areas = matches!(step.task, Task::Pocket { .. });
    let below: Vec<(f64, Vec<Named>)> = bands
        .iter()
        .enumerate()
        .filter(|(i, band)| band.start > 0.0 && !uncovered(bands, *i, clears_areas).is_empty())
        .map(|(_, band)| (band.start, band.named()))
        .collect();
    let all = bands.iter().map(|b| b.named().len()).sum();
    material_above_shapes(project, step, &below, all)
}

/// What is to be gone before a step tied to the model runs: the material above
/// `below`, each shape, or level of a part's outline, that starts below the
/// surface with how deep, of `all` those the step cuts. None when there are
/// none.
fn material_above_shapes(project: &Project, step: &Step, below: &[(f64, Vec<Named>)], all: usize) -> Option<String> {
    let names = LevelNames::of(project, step);
    // Each depth, with the shapes that start there.
    let mut starts: Vec<(f64, Vec<Named>)> = Vec::new();
    for (start, its) in below {
        match starts.iter_mut().find(|(s, _)| (s - start).abs() < 1e-9) {
            Some((_, shapes)) => shapes.extend(its.iter().cloned()),
            None => starts.push((*start, its.clone())),
        }
    }
    let design = project.design.as_ref()?;
    // Whether a shape begins at the top of its part.
    let at_the_top = |(id, level): &Named| {
        let feature = design
            .regions
            .iter()
            .find(|r| r.id == *id)
            .and_then(|r| r.feature.as_ref());
        feature.is_some_and(|f| {
            let part = design.models.iter().find(|m| m.id == f.model);
            let top = match level {
                Some(key) => f.areas.iter().find(|a| a.key == *key).and_then(|a| a.top),
                None => f.top,
            };
            match (top, part) {
                (Some(top), Some(part)) => (top - (part.lift + part.size[2])).abs() < 1e-6,
                _ => false,
            }
        })
    };
    match starts.as_slice() {
        [] => None,
        [(start, shapes)] if shapes.iter().all(at_the_top) => {
            let all = all == shapes.len();
            Some(format!(
                "Run this after the material above {} mm is gone: {} at the part's top.",
                num(*start),
                if all {
                    "its shapes start".to_string()
                } else {
                    names.named(shapes, "starts", "start")
                }
            ))
        }
        [(start, shapes)] => Some(format!(
            "Run this after the material above {} mm is gone over {}, where {}.",
            num(*start),
            names.list(shapes),
            if names.count(shapes) == 1 { "it starts" } else { "they start" }
        )),
        several => Some(format!(
            "Run this after the material above its shapes is gone: {}.",
            several
                .iter()
                .map(|(start, shapes)| format!("{} mm over {}", num(*start), names.list(shapes)))
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

/// A shape of a drilling or a chamfer tied to the model: where it lies,
/// what the model says of it, and from where to where the step cuts it.
#[derive(Debug, Clone)]
struct TiedShape {
    shape: u32,
    /// Where it lies on the stock.
    region: Region,
    feature: crate::project::Feature,
    cut: crate::heights::ShapeCut,
    /// Of an edge along part of its rim: the stretch of its outline it runs
    /// along, as it lies on the stock.
    stretch: Option<crate::edges::Stretch>,
}

/// The shapes of a drilling or a chamfer tied to the model, one by one, and
/// what is to be said of them. A shape with nothing to cut, and one that
/// lies outside the stock (a hole whose centre does, an edge wholly), is
/// left out with a word; the step is refused when nothing else is left.
fn tied_shapes(
    project: &Project,
    step: &Step,
    cuts: &[crate::heights::ShapeCut],
) -> Result<(Vec<TiedShape>, Vec<String>), Vec<String>> {
    let Some(design) = &project.design else {
        return Ok((Vec::new(), Vec::new()));
    };
    let (width, height) = design.placed_size();
    let stock = Region::new(vec![[0.0, 0.0], [width, 0.0], [width, height], [0.0, height]]);
    // A thread's hole is taken as a drilling's.
    let drilling = matches!(step.task, Task::Drill { .. } | Task::Thread { .. });
    let threading = matches!(step.task, Task::Thread { .. });
    let mut shapes: Vec<TiedShape> = Vec::new();
    let mut nothing: Vec<String> = Vec::new();
    let mut past_the_edge: Vec<u32> = Vec::new();
    for cut in cuts {
        let Some(feature) = design
            .regions
            .iter()
            .find(|r| r.id == cut.shape)
            .and_then(|r| r.feature.clone())
        else {
            continue;
        };
        if let Some(why) = &cut.nothing_to_cut {
            nothing.push(format!("{why} It is left out."));
            continue;
        }
        let Some(region) = design.placed_regions(&[cut.shape]).into_iter().next() else {
            continue;
        };
        // An edge along part of its rim lies where its band does. One whose
        // stretch is not on its outline is refused: cut all round, it would
        // cut the rim the part has sharp.
        let partial = feature.edge.is_some_and(|e| e.along.is_some());
        let stretch = partial
            .then(|| design.placed_along(cut.shape))
            .flatten()
            .map(|points| crate::edges::Stretch { points });
        if partial && stretch.is_none() {
            return Err(vec![format!(
                "The stretch of shape {} does not lie on its outline, so it cannot be cut along it.",
                cut.shape
            )]);
        }
        let lies: Vec<Region> = match (&stretch, feature.edge) {
            (Some(stretch), Some(edge)) => {
                let band: Vec<Region> = union(&stretch.band(&region, edge.side, cut.width.unwrap_or(edge.width).max(edge.width)))
                    .into_iter()
                    .filter(|r| r.area() > SLIVER_AREA)
                    .collect();
                if band.is_empty() {
                    return Err(vec![format!(
                        "Shape {} has no band beside its stretch to cut, so it cannot be cut along it.",
                        cut.shape
                    )]);
                }
                band
            }
            _ => vec![region.clone()],
        };
        let within: Vec<Region> = lies
            .iter()
            .flat_map(|lies| intersection(lies, std::slice::from_ref(&stock)))
            .filter(|r| r.area() > SLIVER_AREA)
            .collect();
        // A hole is drilled at its centre; an edge is shaped wherever it
        // runs, past the edge of the stock in air.
        let lies_in = if drilling {
            stock.contains(Hole::of(&region).at)
        } else {
            !within.is_empty()
        };
        if !lies_in {
            nothing.push(if drilling {
                format!(
                    "The centre of shape {} lies outside the stock, so it is not {}. It is left out.",
                    cut.shape,
                    if threading { "threaded" } else { "drilled" }
                )
            } else {
                format!(
                    "Nothing of shape {} lies within the stock, so it is not cut. It is left out.",
                    cut.shape
                )
            });
            continue;
        }
        if total_area(&lies) - total_area(&within) > SLIVER_AREA {
            past_the_edge.push(cut.shape);
        }
        shapes.push(TiedShape {
            shape: cut.shape,
            region,
            feature,
            cut: cut.clone(),
            stretch,
        });
    }
    if shapes.is_empty() && !nothing.is_empty() {
        return Err(nothing
            .into_iter()
            .map(|why| why.trim_end_matches(" It is left out.").to_string())
            .collect());
    }
    let mut warnings = Vec::new();
    if !past_the_edge.is_empty() {
        warnings.push(format!(
            "{} past the edge of the stock: what of {} lies outside it is not cut.",
            crate::heights::capital(&crate::heights::shapes_named(&past_the_edge, "reaches", "reach")),
            if past_the_edge.len() == 1 { "it" } else { "them" }
        ));
    }
    warnings.extend(nothing);
    Ok((shapes, warnings))
}

/// One hole of a drilling tied to the model.
#[derive(Debug, Clone)]
struct ModelHole {
    /// The shapes it is drilled for: two with one centre are one hole.
    shapes: Vec<u32>,
    at: Point,
    /// How wide the model has it.
    diameter: f64,
    /// How deep it starts, where the material above is gone already.
    start: f64,
    /// How deep the tool's tip goes.
    bottom: f64,
    /// Right through the stock.
    through: bool,
}

/// A drilling tied to the model: each hole from where it starts to its own
/// depth, with the step's drill or end mill. A hole right through is
/// drilled through as any is, its point past the stock's bottom. A hole of
/// a part lifted off the stock's bottom goes through the part: full width
/// down to the part's bottom, the point below it. A hole that ends in a
/// point is drilled to its point, less what is left above it, and no
/// deeper than a drill's own point lets it go without cutting the hole's
/// sides wider: a blunter drill stops short of the point, at the hole's
/// full width. An end mill leaves a flat floor where the hole's full width
/// ends. A flat-bottomed hole is plunged to its floor, by an end mill flat
/// and by a drill with its point, which then ends at the floor.
///
/// A depth typed for a hole ([`crate::project::FromModel::depths`]) is where
/// it ends in place of the part's, with nothing left above it: of a hole
/// ending in a point, where the point ends, the whole hole moved with it; of
/// a flat hole, its floor; of a hole right through, where its full width
/// ends, the point below it. At or past the stock's thickness any hole goes
/// right through to the depth typed, its full width there and the point past
/// it.
fn drill_tied(ctx: &mut Context, shapes: &[TiedShape], pause: u32, tool_id: Option<&str>) -> Option<Cut> {
    use crate::heights::{capital, shapes_named};
    use crate::project::HoleEnd;
    let setup = ctx.setup();
    let thickness = ctx.project.base.thickness;
    let leave = ctx.step.from_model.as_ref().map_or(0.0, |f| f.leave);
    let chosen = tool_id.and_then(|id| ctx.project.tools.iter().find(|t| t.id == id));
    let mill = chosen.is_some_and(|t| t.kind == ToolKind::FlatEnd);
    let point = chosen
        .filter(|t| t.kind == ToolKind::Drill)
        .map_or(0.0, drill_point);
    // Checked below, hole by hole.
    ctx.depth = 0.0;
    let (tool, cutting) = ctx.tool(
        tool_id,
        if mill {
            ToolKind::FlatEnd
        } else {
            ToolKind::Drill
        },
        "a drill or an end mill",
    )?;
    if !ctx.errors.is_empty() || shapes.is_empty() {
        return None;
    }
    let cents = |v: f64| num((v * 100.0).round() / 100.0);
    // To a thousandth, upwards, as the file is written: rounded there a cut
    // right through could end a hair above what it is said to cut.
    let upwards = |v: f64| (v * 1000.0 - 1e-6).ceil() / 1000.0;

    let mut holes: Vec<ModelHole> = Vec::new();
    let mut flat_with_a_drill: Vec<u32> = Vec::new();
    let mut said: Vec<(bool, String)> = Vec::new();
    // How steep a drill's point is: the tangent of its half-angle.
    let steep_d = (chosen.and_then(|t| t.tip_angle).unwrap_or(118.0) / 2.0)
        .to_radians()
        .tan();
    let on_the_bottom = |depth: f64| depth >= thickness - crate::heights::ON_THE_BOTTOM;
    for s in shapes {
        let Some(hole) = s.feature.hole else {
            continue;
        };
        let n = s.shape;
        let start = s.cut.start;
        // A depth typed: where the hole ends in place of the part's.
        let typed = ctx.step.from_model.as_ref().and_then(|tie| tie.depth_of(n)).and(s.cut.depth);
        let leave = if typed.is_some() { 0.0 } else { leave };
        // Where the model has the hole full width down to, less what is
        // left above its floor; with a depth typed, the hole as the part has
        // it moved to end there.
        // Typed at or past the stock's thickness, any hole is right through:
        // its full width to the depth typed.
        let full = match (typed, hole.end, hole.tip) {
            (Some(depth), _, _) if s.cut.through => depth,
            (Some(depth), HoleEnd::Point, Some(tip)) => depth - (s.feature.floor - tip),
            (Some(depth), _, _) => depth,
            (None, ..) => thickness - s.feature.floor - leave,
        };
        // A point typed to end less than its length below where the hole
        // starts: the hole's full width is not reached in the stock.
        let reached = full > start + 0.005;
        let short_of = if leave > 0.0 {
            format!("{} mm above", num(leave))
        } else {
            "at".to_string()
        };
        let (bottom, through) = match hole.end {
            // Typed at or past the stock's thickness: right through, the full
            // width to the depth typed and the point past it.
            _ if typed.is_some() && s.cut.through => (upwards(full + point), true),
            HoleEnd::Through if s.cut.through => (upwards(thickness + setup.through_cut + point), true),
            // Through a part lifted off the stock's bottom: full width down
            // to the part's bottom, the point on below it.
            HoleEnd::Through => {
                let bottom = s.cut.depth.unwrap_or(full) + point;
                (bottom, bottom >= thickness)
            }
            HoleEnd::Flat => {
                if s.cut.through || on_the_bottom(full) {
                    ctx.errors.push(format!(
                        "Shape {n} has its flat floor on the stock's bottom, and is no hole right through: drilled to it, the tool would cut through the stock there. Leave material above the floors, or make the stock thicker."
                    ));
                    continue;
                }
                if !mill {
                    flat_with_a_drill.push(n);
                }
                (full, false)
            }
            HoleEnd::Point => {
                let tip = match typed {
                    Some(depth) => hole.tip.map(|_| depth),
                    None => hole.tip.map(|tip| thickness - tip - leave),
                };
                if tip.is_some_and(on_the_bottom) || on_the_bottom(full) {
                    ctx.errors.push(format!(
                        "Shape {n} ends in a point on the stock's bottom: drilled to it, the tool would cut through the stock there. Leave material above the floors, or make the stock thicker."
                    ));
                    continue;
                }
                match tip {
                    None => {
                        said.push((
                            true,
                            format!(
                                "Shape {n} ends in a point whose depth is not known: the {} goes down to where the hole's full width ends, {} mm deep, and no further.",
                                if mill { "end mill" } else { "drill's tip" },
                                cents(full)
                            ),
                        ));
                        (full, false)
                    }
                    Some(_) if mill => {
                        said.push((
                            true,
                            format!(
                                "\"{}\" leaves a flat floor in shape {n} where its full width ends, {} mm deep: the point below it is not cut.",
                                tool.name,
                                cents(full.max(start))
                            ),
                        ));
                        (full.max(start), false)
                    }
                    Some(tip) => {
                        // How steep the hole's point is: from its angle, or
                        // from how long it is for its width.
                        // Of the two, the sharper, where they differ: the
                        // safer to keep within.
                        let long = tip - full;
                        let by_length = if long > 1e-9 {
                            hole.diameter / 2.0 / long
                        } else {
                            f64::INFINITY
                        };
                        let steep_h = hole
                            .angle
                            .map_or(by_length, |angle| (angle / 2.0).to_radians().tan().min(by_length));
                        // A drill blunter than the hole's point, its tip at
                        // the point, would cut the point's sides wider where
                        // its full width begins: it stops short by as much
                        // as keeps it within them.
                        let radius = tool.diameter / 2.0;
                        let short = if steep_d > steep_h {
                            radius * (1.0 / steep_h - 1.0 / steep_d)
                        } else {
                            0.0
                        };
                        let bottom = tip - short;
                        if short > 0.005 {
                            said.push((
                                true,
                                format!(
                                    "The point of \"{}\" is blunter than that of shape {n}: so as not to cut the hole's sides wider, it stops {} mm short of where it is to end, {short_of} the hole's point, at {} mm deep.",
                                    tool.name,
                                    cents(short),
                                    cents(bottom)
                                ),
                            ));
                        } else {
                            let mut text = if leave > 0.0 {
                                format!(
                                    "Shape {n} is drilled to {} mm above its point, {} mm deep.",
                                    num(leave),
                                    cents(bottom)
                                )
                            } else {
                                format!("Shape {n} is drilled to its point, {} mm deep.", cents(bottom))
                            };
                            let higher = full - (bottom - point);
                            let as_wide = (tool.diameter - hole.diameter).abs() <= HOLE_SIZE_TOLERANCE;
                            if !reached {
                                text.push_str(&format!(
                                    " Its full width is not reached: the point is typed to end {} mm deep, less than its own length, {} mm, below where the hole starts.",
                                    cents(tip),
                                    cents(tip - full)
                                ));
                            } else if as_wide && higher > 0.005 {
                                text.push_str(&format!(
                                    " The point of \"{}\" is sharper than the hole's, so its full width ends {} mm higher than the hole's.",
                                    tool.name,
                                    cents(higher)
                                ));
                            }
                            said.push((false, text));
                        }
                        (bottom, false)
                    }
                }
            }
        };
        if bottom <= start + 1e-9 {
            ctx.errors.push(format!(
                "Shape {n} starts {} mm deep, and the {} would go only {} mm deep in it.",
                cents(start),
                if mill { "end mill" } else { "drill" },
                cents(bottom)
            ));
            continue;
        }
        let at = Hole::of(&s.region).at;
        let alike = |h: &&mut ModelHole| {
            distance(h.at, at) <= 0.01 && (h.diameter - hole.diameter).abs() <= HOLE_SIZE_TOLERANCE
        };
        match holes.iter_mut().find(alike) {
            // Two shapes of one width on one centre are one hole, the
            // deeper, drilled from where the higher starts: the material of the
            // one above the other is drilled on the way down. Of two widths
            // they are holes of their own.
            Some(other) => {
                other.shapes.push(n);
                other.start = other.start.min(start);
                if bottom > other.bottom {
                    other.bottom = bottom;
                    other.through = through;
                }
            }
            None => holes.push(ModelHole {
                shapes: vec![n],
                at,
                diameter: hole.diameter,
                start,
                bottom,
                through,
            }),
        }
    }
    // A tool wider than a hole cuts into the part round it.
    let wide: Vec<&ModelHole> = holes
        .iter()
        .filter(|h| tool.diameter > h.diameter + HOLE_SIZE_TOLERANCE)
        .collect();
    for hole in &wide {
        ctx.errors.push(format!(
            "{} a hole {} mm wide, and \"{}\" is {} mm: it would cut into the part round it. Choose one no wider than the hole.",
            capital(&shapes_named(&hole.shapes, "is", "are")),
            cents(hole.diameter),
            tool.name,
            num(tool.diameter)
        ));
    }
    if !ctx.errors.is_empty() {
        return None;
    }
    let narrow: Vec<u32> = holes
        .iter()
        .filter(|h| tool.diameter < h.diameter - HOLE_SIZE_TOLERANCE)
        .flat_map(|h| h.shapes.iter().copied())
        .collect();
    if !narrow.is_empty() {
        ctx.warnings.push(format!(
            "{} wider than \"{}\", which is {} mm: {} out {} mm wide.",
            capital(&shapes_named(&narrow, "is a hole", "are holes")),
            tool.name,
            num(tool.diameter),
            if narrow.len() == 1 { "it comes" } else { "they come" },
            num(tool.diameter)
        ));
    }
    // What the cutting edges have to reach, hole by hole, as a drawn
    // drilling holds them: a drill's from where it starts to feed, an end
    // mill's the whole depth.
    let reach_of = |h: &ModelHole| {
        if mill {
            h.bottom
        } else {
            h.bottom - (h.start - setup.plunge_clearance).max(0.0)
        }
    };
    let deepest = holes
        .iter()
        .max_by(|a, b| reach_of(a).total_cmp(&reach_of(b)))?
        .clone();
    if let Some(flutes) = tool.flute_length.filter(|f| reach_of(&deepest) > *f) {
        let reach = reach_of(&deepest);
        ctx.errors.push(format!(
            "{} drilled {} mm deep{}, but the cutting edges of \"{}\" are only {} mm long.",
            capital(&shapes_named(&deepest.shapes, "is", "are")),
            cents(deepest.bottom),
            if reach < deepest.bottom {
                format!(", {} mm of it below where the drill starts to feed", cents(reach))
            } else {
                String::new()
            },
            tool.name,
            num(flutes)
        ));
        return None;
    }
    // Above its cutting edges a drill is as wide as its shank from the
    // shoulder up: below the surface only the user knows how wide the material
    // above a hole is gone.
    let neck = tool.shoulder_length.or(tool.flute_length);
    if let Some(neck) = neck.filter(|_| !mill && tool.shank_diameter > tool.diameter + 1e-9) {
        if let Some(hole) = holes.iter().filter(|h| reach_of(h) > neck).max_by(|a, b| a.bottom.total_cmp(&b.bottom)) {
            ctx.errors.push(format!(
                "{} drilled {} mm deep, but \"{}\" is as wide as its shank, {} mm, from {} mm up.",
                capital(&shapes_named(&hole.shapes, "is", "are")),
                cents(hole.bottom),
                tool.name,
                num(tool.shank_diameter),
                num(neck)
            ));
            return None;
        }
        let lowest = holes.iter().map(|h| h.bottom).fold(0.0, f64::max);
        if lowest > neck {
            ctx.before.push(format!(
                "Make sure the material above the start is gone at least {} mm wide over each hole: the shank of \"{}\", that wide, comes {} mm below the surface.",
                num(tool.shank_diameter),
                tool.name,
                cents(lowest - neck)
            ));
        }
    }
    if mill {
        ctx.warnings.push(format!(
            "\"{}\" is plunged straight down, which only an end mill that cuts at its centre can do. The {} a flat floor.",
            tool.name,
            if holes.len() == 1 { "hole has" } else { "holes have" }
        ));
    }
    if !flat_with_a_drill.is_empty() {
        let them = if flat_with_a_drill.len() == 1 { "it" } else { "them" };
        ctx.warnings.push(format!(
            "{} a flat floor, and \"{}\" leaves a point in {them}: its full width ends {} mm above {}. An end mill plunged cuts {them} flat.",
            capital(&shapes_named(&flat_with_a_drill, "has", "have")),
            tool.name,
            cents(point),
            if leave > 0.0 {
                format!("where it stops, {} mm above the floor", num(leave))
            } else {
                "the floor".to_string()
            }
        ));
    }
    for (warn, text) in said {
        let list = if warn { &mut ctx.warnings } else { &mut ctx.notes };
        if !list.contains(&text) {
            list.push(text);
        }
    }

    // Nearest first, from the origin; of holes on one centre, the one that
    // starts highest first, so that each starts where the one above ends.
    let mut ordered: Vec<ModelHole> = Vec::with_capacity(holes.len());
    let mut from = [0.0, 0.0];
    while !holes.is_empty() {
        let next = (0..holes.len())
            .min_by(|a, b| {
                let (da, db) = (distance(from, holes[*a].at), distance(from, holes[*b].at));
                if (da - db).abs() <= 0.01 {
                    holes[*a].start.total_cmp(&holes[*b].start)
                } else {
                    da.total_cmp(&db)
                }
            })
            .unwrap_or(0);
        let hole = holes.remove(next);
        from = hole.at;
        ordered.push(hole);
    }
    let number = ctx.project.machine.first_tool;
    let mut path = ctx.path();
    path.start_tool(number, cutting.rpm);
    let back_off = PECK_BACK_OFF.min(path.clearance());
    let mut lifts = 0;
    for hole in &ordered {
        let above = -hole.start + path.clearance();
        path.rapid_to(hole.at, above);
        let mut z = -hole.start;
        loop {
            z = (z - cutting.stepdown).max(-hole.bottom);
            path.feed_to([hole.at[0], hole.at[1], z], cutting.plunge);
            if z <= -hole.bottom + 1e-9 {
                break;
            }
            // Out of the hole, to clear the chips, and back to just above
            // where it stopped.
            path.rapid_z(above);
            path.dwell(pause);
            path.rapid_z((z + back_off).min(above));
            lifts += 1;
        }
        path.retract();
    }
    if lifts > 0 {
        ctx.notes.push(format!(
            "\"{}\" {} {} mm at a time, its depth per pass, and lifts out of the hole between to clear the chips{}.",
            tool.name,
            if mill { "plunges" } else { "drills" },
            num(cutting.stepdown),
            match pause {
                0 => String::new(),
                1 => ", waiting 1 second there".to_string(),
                n => format!(", waiting {n} seconds there"),
            }
        ));
    }
    let past = ordered
        .iter()
        .filter(|h| h.through)
        .map(|h| h.bottom - thickness)
        .fold(0.0, f64::max);
    if ordered.iter().any(|h| h.through) {
        ctx.before.push(format!(
            "Put a spoilboard under the stock: the {} goes {} mm past its bottom.",
            if mill { "end mill" } else { "drill's point" },
            cents(past)
        ));
    }
    // Over each hole, a little wider than the tool for the grid the
    // simulation runs on, down to where it starts.
    let gone = ordered
        .iter()
        .filter(|h| h.start > 0.0)
        .map(|h| Gone::over(&[disc(h.at, tool.diameter / 2.0 + 0.2)], h.start))
        .reduce(Gone::and);
    Some(Cut {
        tools: vec![ProgramTool {
            number,
            tool: tool.clone(),
        }],
        moves: path.finish(),
        pocket: shapes.iter().map(|s| s.region.clone()).collect(),
        cuttable: outlines(
            &ordered
                .iter()
                .map(|h| disc(h.at, tool.diameter / 2.0))
                .collect::<Vec<_>>(),
        ),
        through: past,
        gone,
        ..Cut::default()
    })
}

/// One edge of a chamfer tied to the model, as its bit goes round it.
struct EdgeRun<'a> {
    shape: &'a TiedShape,
    side: Side,
    /// Where the edge's top is, which its bevel is shaped from.
    start: f64,
    /// Where the bit comes down to before it feeds: higher than `start` by
    /// what tied steps may leave on the floor round the edge.
    approach: f64,
    /// How deep the bit's tip goes.
    bottom: f64,
    /// Its tracks, each with the depths the tip goes round it at.
    tracks: Vec<(Track, Vec<f64>)>,
    /// How far the last pass's axis is from the edge.
    aside: f64,
    /// What is to be cut beside the edge first, in words.
    firsts: Vec<String>,
}

/// Where a chamfer's bit runs beside an edge: round rings, for an edge all
/// round, or along open runs, for one along part of its rim.
#[derive(Debug, Clone)]
enum Track {
    Round(Vec<Region>),
    Runs(Vec<Vec<Point>>),
}

impl Track {
    /// Places along it, at every corner and at least every millimetre
    /// between, for what lies under a bit that runs along it.
    fn places(&self) -> Vec<Point> {
        match self {
            Track::Round(rings) => along(rings),
            Track::Runs(runs) => along_runs(runs),
        }
    }

    /// How far a point is from it, mm.
    fn distance(&self, p: Point) -> f64 {
        match self {
            Track::Round(rings) => rings.iter().map(|t| t.distance_to_boundary(p)).fold(f64::INFINITY, f64::min),
            Track::Runs(runs) => runs
                .iter()
                .flat_map(|r| {
                    let one = (r.len() == 1).then(|| distance(p, r[0]));
                    r.windows(2).map(move |w| point_segment_distance(p, w[0], w[1])).chain(one)
                })
                .fold(f64::INFINITY, f64::min),
        }
    }
}

/// Places along open runs, at every corner, both ends and at least every
/// millimetre between.
fn along_runs(runs: &[Vec<Point>]) -> Vec<Point> {
    let mut out = Vec::new();
    for run in runs {
        for w in run.windows(2) {
            let (a, b) = (w[0], w[1]);
            let steps = distance(a, b).ceil().max(1.0) as usize;
            for i in 0..steps {
                let t = i as f64 / steps as f64;
                out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
            }
        }
        out.extend(run.last());
    }
    out
}

/// The point `s` mm along an open run from its first point.
fn point_on_run(run: &[Point], s: f64) -> Point {
    let mut left = s.max(0.0);
    for w in run.windows(2) {
        let d = distance(w[0], w[1]);
        if left <= d && d > 0.0 {
            let t = left / d;
            return [w[0][0] + (w[1][0] - w[0][0]) * t, w[0][1] + (w[1][1] - w[0][1]) * t];
        }
        left -= d;
    }
    run[run.len() - 1]
}

/// How long an open run is, mm.
fn run_length(run: &[Point]) -> f64 {
    run.windows(2).map(|w| distance(w[0], w[1])).sum()
}

/// The part of an open run from `a` mm along it to `b` mm.
fn run_between(run: &[Point], a: f64, b: f64) -> Vec<Point> {
    let mut out = vec![point_on_run(run, a)];
    let mut s = 0.0;
    for w in run.windows(2) {
        s += distance(w[0], w[1]);
        if s > a + 1e-9 && s < b - 1e-9 {
            out.push(w[1]);
        }
    }
    out.push(point_on_run(run, b));
    out.dedup_by(|x, y| distance(*x, *y) < 1e-9);
    out
}

/// What a chamfer refused along a stretch too short for its bit says to
/// choose: a bit no wider than twice `rho`, the nearest the part past the
/// ends comes to the run's middle, to a tenth of a mm down; or, where that
/// is narrower than `least`, the narrowest bit of the kind, that none
/// passes.
fn narrower_bit(rho: f64, least: f64) -> String {
    let width = (2.0 * rho * 10.0).floor() / 10.0;
    if width < least - 1e-9 {
        "no bit of this kind passes there.".to_string()
    } else {
        format!("choose a bit no more than {} mm wide.", num(width))
    }
}

/// An open run cut short at each end as far as it must be for `clean` to
/// hold of a bit at its end: from each end the first place it holds of, to a
/// hundredth of a mm (taken a hair further in). None where it holds nowhere
/// between what is cut off at the two ends. With how much is cut off at
/// each end.
fn trimmed(run: &[Point], clean: impl Fn(Point) -> bool) -> Option<(Vec<Point>, [f64; 2])> {
    let length = run_length(run);
    let reversed: Vec<Point> = run.iter().rev().copied().collect();
    let from_end = |line: &[Point]| -> Option<f64> {
        if clean(point_on_run(line, 0.0)) {
            return Some(0.0);
        }
        let step = 0.25;
        let mut s = step;
        while s <= length + step {
            let at = s.min(length);
            if clean(point_on_run(line, at)) {
                let (mut lo, mut hi) = (s - step, at);
                while hi - lo > 0.005 {
                    let mid = (lo + hi) / 2.0;
                    if clean(point_on_run(line, mid)) {
                        hi = mid;
                    } else {
                        lo = mid;
                    }
                }
                return Some(hi + 0.005);
            }
            s += step;
        }
        None
    };
    let a = from_end(run)?;
    let b = from_end(&reversed)?;
    if a + b >= length - 0.01 {
        return None;
    }
    Some((run_between(run, a, length - b), [a, b]))
}

/// Places along tracks, at every corner and at least every millimetre
/// between, for what lies under a bit that runs round them.
fn along(tracks: &[Region]) -> Vec<Point> {
    let mut out = Vec::new();
    for ring in tracks.iter().flat_map(Region::rings) {
        for k in 0..ring.len() {
            let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
            let steps = distance(a, b).ceil().max(1.0) as usize;
            for i in 0..steps {
                let t = i as f64 / steps as f64;
                out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
            }
        }
    }
    out
}

/// What is said of a pass that finishes walls held to its row's stepdown,
/// taking `allowance` off them, more than a light cut for its tool, where
/// that made it take more passes.
fn held_finish(tool: &Tool, allowance: f64, step: f64) -> String {
    format!(
        "\"{}\" finishes the walls {} mm at a time: the {} mm it takes off them is more than a tenth of its {} mm width.",
        tool.name,
        num((step * 1000.0).round() / 1000.0),
        num(allowance),
        num(tool.diameter)
    )
}

/// How far beside an edge the floor beside it is asked for, past where the
/// bit's tip runs, mm.
const BESIDE_THE_EDGE: f64 = 0.01;

/// Of a bit run along `tracks`, each with the depths its tip goes to below
/// the edge's top at `top` (mm above the stock's bottom), its surface `lift`
/// above its tip at a distance from its axis, `body` wide each way: the
/// nearest place to its axis where what `height` says stands there, mm
/// above the stock's bottom, is higher than the bit's surface, with the
/// shape that says so. None where nothing is.
fn reaching(
    tracks: &[(Track, Vec<f64>)],
    height: impl Fn(Point) -> Option<(u32, f64, bool)>,
    lift: impl Fn(f64) -> Option<f64>,
    body: f64,
    top: f64,
) -> Option<(u32, f64, bool)> {
    let over = |q: Point, tip: f64, rho: f64, a: f64| -> Option<(u32, bool)> {
        let p = [q[0] + rho * a.cos(), q[1] + rho * a.sin()];
        let (id, h, known) = height(p)?;
        let surface = tip + lift(rho)?;
        (h > surface + 0.01).then_some((id, known))
    };
    let mut nearest: Option<(u32, f64, bool)> = None;
    let step = 0.25;
    for (track, depths) in tracks {
        let tip = top - depths.iter().copied().fold(0.0, f64::max);
        for q in track.places() {
            for k in 0..16 {
                let a = k as f64 / 16.0 * std::f64::consts::TAU;
                let mut inner = 0.0;
                let mut rho = step / 2.0;
                while rho <= body + 1e-9 {
                    if nearest.is_some_and(|(_, r, _)| rho >= r) {
                        break;
                    }
                    if let Some(id) = over(q, tip, rho, a) {
                        // Where it begins, between the last place clear and
                        // this one.
                        let (mut lo, mut hi, mut by) = (inner, rho, id);
                        for _ in 0..20 {
                            let mid = (lo + hi) / 2.0;
                            match over(q, tip, mid, a) {
                                Some(id) => {
                                    hi = mid;
                                    by = id;
                                }
                                None => lo = mid,
                            }
                        }
                        if nearest.is_none_or(|(_, r, _)| hi < r) {
                            nearest = Some((by.0, hi, by.1));
                        }
                        break;
                    }
                    inner = rho;
                    rho += step;
                }
            }
        }
    }
    nearest
}

/// How much of an edge a round bit leaves standing in the corners it cannot
/// reach into, run along `tracks` (each with its depths below the edge's
/// top), seen from above, mm², and the most material left there, mm: at each
/// corner of the edge's outline that turns into the material by more than ten
/// degrees, the edge as the model has it held against the surface the bit
/// leaves. Of an edge along part of its rim, only the corners within its
/// stretch, not at its ends.
fn left_in_corners(
    region: &Region,
    side: Side,
    edge: &crate::project::EdgeShape,
    tracks: &[(Track, Vec<f64>)],
    stretch: Option<&crate::edges::Stretch>,
    lift: impl Fn(f64) -> Option<f64>,
) -> (f64, f64) {
    let w = edge.width;
    if w.is_nan() || w <= 0.0 {
        return (0.0, 0.0);
    }
    // How deep below the edge's top the model has it, `d` into the material
    // from where the corner was.
    let needed = |d: f64| match (edge.angle, edge.radius) {
        (Some(angle), _) => (w - d).max(0.0) / angle.to_radians().tan(),
        (None, Some(r)) => r - (r * r - (r - d.min(r)) * (r - d.min(r))).max(0.0).sqrt(),
        _ => 0.0,
    };
    let ring = &region.outer;
    let n = ring.len();
    if n < 3 {
        return (0.0, 0.0);
    }
    let ccw = crate::geom::ring_area(ring) > 0.0;
    let step = (w / 40.0).max(0.01);
    let mut seen = std::collections::HashSet::new();
    let (mut area, mut most) = (0.0, 0.0f64);
    for i in 0..n {
        let (a, v, b) = (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]);
        let (e1, e2) = ([v[0] - a[0], v[1] - a[1]], [b[0] - v[0], b[1] - v[1]]);
        let cross = e1[0] * e2[1] - e1[1] * e2[0];
        let turn = cross.abs().atan2(e1[0] * e2[0] + e1[1] * e2[1]);
        let convex = (cross > 0.0) == ccw;
        // The material is outside an inside edge's outline, inside an outside
        // one's: a corner the bit cannot follow turns into it.
        let into_material = if side == Side::Inside { convex } else { !convex };
        if !into_material || turn < 10f64.to_radians() {
            continue;
        }
        if let Some(stretch) = stretch {
            let ends = [stretch.points[0], stretch.points[stretch.points.len() - 1]];
            if stretch.distance(v) > 1e-6 || ends.iter().any(|e| distance(*e, v) < 0.1) {
                continue;
            }
        }
        let half = (w / (turn / 2.0).cos()).min(3.0 * w) + step;
        let cells = (half / step).ceil() as i64;
        let (cx, cy) = ((v[0] / step).round() as i64, (v[1] / step).round() as i64);
        for gx in cx - cells..=cx + cells {
            for gy in cy - cells..=cy + cells {
                if !seen.insert((gx, gy)) {
                    continue;
                }
                let p = [gx as f64 * step, gy as f64 * step];
                let solid = (side == Side::Inside) != region.contains(p);
                if !solid {
                    continue;
                }
                // Into the material from each of the corner's two sides, as their
                // lines go on: the model's edge meets itself at the corner's
                // mitre, each face on its side of it, where it is further
                // from its side than from the other.
                let into = |from: Point, to: Point| {
                    let e = [to[0] - from[0], to[1] - from[1]];
                    let l = e[0].hypot(e[1]).max(1e-12);
                    let left = (e[0] * (p[1] - from[1]) - e[1] * (p[0] - from[0])) / l;
                    // The material is on the left of a ring that goes round
                    // counter-clockwise for an outside edge, on its right
                    // for an inside one.
                    if ccw == (side == Side::Inside) {
                        -left
                    } else {
                        left
                    }
                };
                // Within the edge where it is within its width of both
                // sides it is in the material of, as a mitred band is.
                let sides: Vec<f64> = [into(a, v), into(v, b)].into_iter().filter(|d| *d >= 0.0).collect();
                if sides.is_empty() || sides.iter().any(|d| *d >= w) {
                    continue;
                }
                let d = sides.iter().copied().fold(0.0, f64::max);
                let cut = tracks
                    .iter()
                    .filter_map(|(track, depths)| {
                        let deepest = depths.iter().copied().fold(0.0, f64::max);
                        lift(track.distance(p)).map(|l| deepest - l)
                    })
                    .fold(f64::NEG_INFINITY, f64::max);
                let left = needed(d) - cut.max(0.0);
                if left > 0.05 {
                    area += step * step;
                    most = most.max(left);
                }
            }
        }
    }
    (area, most)
}

/// How much of an edge along part of its rim a bit run along `tracks`
/// (each with its depths below the edge's top) leaves standing near the
/// ends of its stretch, where it stops short, seen from above, mm², the most
/// material left there, mm, and at how many of the two ends: within `reach`
/// of each end, the edge as the model has it held against the surface the
/// bit leaves.
fn left_at_ends(
    region: &Region,
    side: Side,
    edge: &crate::project::EdgeShape,
    stretch: &crate::edges::Stretch,
    tracks: &[(Track, Vec<f64>)],
    reach: [f64; 2],
    lift: impl Fn(f64) -> Option<f64>,
) -> (f64, f64, usize) {
    let w = edge.width;
    if w.is_nan() || w <= 0.0 || stretch.points.len() < 2 {
        return (0.0, 0.0, 0);
    }
    let needed = |d: f64| match (edge.angle, edge.radius) {
        (Some(angle), _) => (w - d).max(0.0) / angle.to_radians().tan(),
        (None, Some(r)) => r - (r * r - (r - d.min(r)) * (r - d.min(r))).max(0.0).sqrt(),
        _ => 0.0,
    };
    let step = (w / 15.0).clamp(0.02, 0.1);
    let ends = [stretch.points[0], stretch.points[stretch.points.len() - 1]];
    let mut seen = std::collections::HashSet::new();
    let (mut area, mut most, mut at) = (0.0, 0.0f64, 0);
    // Each end is counted where material is left near it, a cell near both
    // ends of a short stretch for each; its area once.
    for (end, reach) in ends.iter().zip(reach) {
        let (mut here, mut left_here) = (0.0, false);
        let cells = (reach / step).ceil() as i64;
        let (cx, cy) = ((end[0] / step).round() as i64, (end[1] / step).round() as i64);
        for gx in cx - cells..=cx + cells {
            for gy in cy - cells..=cy + cells {
                let p = [gx as f64 * step, gy as f64 * step];
                if distance(p, *end) > reach || !stretch.covers(p, w) {
                    continue;
                }
                let fresh = seen.insert((gx, gy));
                let solid = (side == Side::Inside) != region.contains(p);
                // How far into the material from where the corner was: from
                // the stretch, which near an end at a corner of the outline
                // is not the outline's nearest side.
                let d = stretch.distance(p);
                if !solid || d >= w {
                    continue;
                }
                let cut = tracks
                    .iter()
                    .filter_map(|(track, depths)| {
                        let deepest = depths.iter().copied().fold(0.0, f64::max);
                        lift(track.distance(p)).map(|l| deepest - l)
                    })
                    .fold(f64::NEG_INFINITY, f64::max);
                let left = needed(d) - cut.max(0.0);
                if left > 0.05 {
                    left_here = true;
                    if fresh {
                        here += step * step;
                        most = most.max(left);
                    }
                }
            }
        }
        area += here;
        at += left_here as usize;
    }
    (area, most, at)
}

/// How high above its tip an edge bit's surface is at `rho` from its axis:
/// its cone or its rounding, then its body. None beyond the bit.
fn bit_lift(bit: &EdgeBit, rho: f64) -> Option<f64> {
    match *bit {
        EdgeBit::V {
            half_angle,
            tip_radius,
            radius,
            ..
        } => (rho <= radius).then(|| (rho - tip_radius).max(0.0) / half_angle.tan()),
        EdgeBit::Round {
            tip_radius,
            corner,
            radius,
            ..
        } => (rho <= radius.max(tip_radius + corner)).then(|| {
            let out = (rho - tip_radius).clamp(0.0, corner);
            (corner * corner - (corner - out) * (corner - out)).max(0.0).sqrt()
        }),
    }
}

/// Where a chamfer's tip runs round its edges, in words: of each edge (its
/// shape, side, how far the tip's axis is from its outline and how deep the
/// tip goes), those whose numbers read the same named together, as "0.25 mm
/// inside the outline of shapes 7, 9, 11 and 12, 1.7 mm deep", the deepest
/// first and the others after it, joined by "and".
fn tip_runs(runs: &[(u32, Side, f64, f64, bool)]) -> String {
    use crate::heights::list_of_shapes;
    let mm = |v: f64| num((v * 100.0).round() / 100.0);
    // By what is said of it: its side, how far aside, how deep, and whether
    // it runs along part of the outline only.
    let mut groups: Vec<(Side, String, String, f64, Vec<u32>, bool)> = Vec::new();
    for &(shape, side, aside, bottom, partial) in runs {
        let (aside, deep) = (mm(aside), mm(bottom));
        match groups.iter_mut().find(|g| g.0 == side && g.1 == aside && g.2 == deep && g.5 == partial) {
            Some(group) => {
                group.3 = group.3.max(bottom);
                group.4.push(shape);
            }
            None => groups.push((side, aside, deep, bottom, vec![shape], partial)),
        }
    }
    groups.sort_by(|a, b| b.3.total_cmp(&a.3));
    let said: Vec<String> = groups
        .into_iter()
        .map(|(side, aside, deep, _, mut shapes, partial)| {
            shapes.sort_unstable();
            shapes.dedup();
            let side = if side == Side::Inside { "inside" } else { "outside" };
            let along = match (partial, shapes.len()) {
                (false, _) => "",
                (true, 1) => ", along part of it",
                (true, _) => ", along part of each",
            };
            format!("{aside} mm {side} the outline of {}{along}, {deep} mm deep", list_of_shapes(&shapes))
        })
        .collect();
    match said.as_slice() {
        [rest @ .., last] if !rest.is_empty() => format!("{}, and {last}", rest.join(", ")),
        _ => said.join(""),
    }
}

/// A chamfer tied to the model: each edge shaped from its own top, as wide
/// as the model has it, or as the width typed for it, and on its own side, with the step's V-bit or
/// corner-rounding bit, which must be the edge's: a V-bit of the bevel's
/// angle, a corner-rounding bit of the rounding's radius. A plain edge, sharp
/// in the model, takes any: a V-bit bevels it at its own angle, as wide as
/// its row or the step says, and a corner-rounding bit rounds it to its
/// radius ([`crate::heights::plain_cut`]). The passes are
/// planned once for each width. Nothing is left above a floor: the edge is
/// shaped whole.
///
/// The bit's tip runs below the foot of the edge, beside it, where the material
/// is to be gone already: never below the floor of the shape beside the
/// edge, nor so near another part that the bit's body reaches it.
fn chamfer_tied(
    ctx: &mut Context,
    shapes: &[TiedShape],
    tip_clearance: f64,
    tool_id: Option<&str>,
) -> Option<Cut> {
    let chosen = tool_id.and_then(|id| ctx.project.tools.iter().find(|t| t.id == id));
    let rounding = chosen.is_some_and(|t| t.kind == ToolKind::CornerRound);
    // The plan checks the bit's reach itself.
    ctx.depth = 0.0;
    let (bit, cutting) = ctx.tool(
        tool_id,
        if rounding {
            ToolKind::CornerRound
        } else {
            ToolKind::VBit
        },
        "a V-bit or a corner-rounding bit",
    )?;
    if !ctx.errors.is_empty() || shapes.is_empty() {
        return None;
    }
    let thickness = ctx.project.base.thickness;
    let degrees = |v: f64| num((v * 10.0).round() / 10.0);
    // Each edge is the bit's, or is refused.
    let half = vbit_shape(bit).0.to_degrees();
    let corner = bit.corner_radius.unwrap_or(0.0);
    for s in shapes {
        let n = s.shape;
        let Some(edge) = s.feature.edge else {
            continue;
        };
        // As wide as it is cut: the part's, or the width typed.
        let width = num(plan_width(s));
        let refused = match (rounding, edge.angle, edge.radius) {
            (false, Some(angle), _) if (angle - half).abs() > 0.5 => Some(format!(
                "Shape {n} is a bevel of {}° off upright, {width} mm wide, and \"{}\" cuts one of {}°: choose a V-bit of {}°.",
                degrees(angle),
                bit.name,
                degrees(half),
                degrees(2.0 * angle)
            )),
            (false, None, Some(radius)) => Some(format!(
                "Shape {n} is rounded to a radius of {} mm, which a V-bit does not cut: choose a corner-rounding bit of {} mm.",
                num(radius),
                num(radius)
            )),
            (true, Some(angle), _) => Some(format!(
                "Shape {n} is a bevel of {}° off upright, which \"{}\" does not cut: it rounds. Choose a V-bit of {}°.",
                degrees(angle),
                bit.name,
                degrees(2.0 * angle)
            )),
            (true, None, Some(radius)) if (radius - corner).abs() > 0.05 => Some(format!(
                "Shape {n} is rounded to a radius of {} mm, and \"{}\" rounds to {} mm: choose a corner-rounding bit of {} mm.",
                num(radius),
                bit.name,
                num(corner),
                num(radius)
            )),
            _ => None,
        };
        if let Some(refused) = refused {
            ctx.errors.push(refused);
        }
    }
    if !ctx.errors.is_empty() {
        return None;
    }
    // A plan for each width.
    let mut plans: Vec<(f64, EdgePlan)> = Vec::new();
    for s in shapes {
        let width = s.cut.width.or(s.feature.edge.map(|e| e.width)).unwrap_or(0.0);
        if plans.iter().any(|(w, _)| (w - width).abs() < 1e-9) {
            continue;
        }
        match edge_plan(bit, &cutting, width, tip_clearance) {
            Ok(plan) => plans.push((width, plan)),
            Err(reason) => {
                ctx.errors.push(format!("Shape {}: {reason}", s.shape));
                return None;
            }
        }
    }
    let plan_of = |s: &TiedShape| -> &EdgePlan {
        let width = s.cut.width.or(s.feature.edge.map(|e| e.width)).unwrap_or(0.0);
        &plans.iter().find(|(w, _)| (w - width).abs() < 1e-9).expect("planned above").1
    };
    let body = edge_bit(bit).map_or(bit.diameter / 2.0, |b| b.body_radius());
    let shape_of_bit = edge_bit(bit)?;
    let project = ctx.project;
    let design = project.design.as_ref()?;
    let mm = |v: f64| num((v * 100.0).round() / 100.0);
    let mut runs: Vec<EdgeRun> = Vec::new();
    for s in shapes {
        let n = s.shape;
        let plan = plan_of(s);
        let start = s.cut.start;
        let bottom = start + plan.depth();
        // An edge along part of its rim is cut along its stretch alone.
        let stretch = s.stretch.as_ref();
        let going = match stretch {
            Some(_) => format!("Along shape {n}"),
            None => format!("Going round shape {n}"),
        };
        if bottom >= thickness {
            ctx.errors.push(format!(
                "{going}, the bit's tip would run {} mm deep, but the stock is only {} mm thick.",
                mm(bottom),
                num(thickness)
            ));
            return None;
        }
        let side = s.cut.side.unwrap_or(Side::Outside);
        let toward = if side == Side::Inside { -1.0 } else { 1.0 };
        // Each track, with the depths its tip goes round it at; and which
        // of them run beside the edge, and not over the bevel.
        let mut tracks = Vec::new();
        let mut beside_the_edge = Vec::new();
        let mut asides = Vec::new();
        for (aside, depths) in plan.tracks() {
            beside_the_edge.push(aside >= 0.0);
            asides.push(aside);
            let track = offset(std::slice::from_ref(&s.region), toward * aside);
            let track = match stretch {
                Some(stretch) if !track.is_empty() => {
                    let runs = stretch.runs_beside(&track, aside.abs());
                    if runs.is_empty() {
                        Track::Round(Vec::new())
                    } else {
                        Track::Runs(runs)
                    }
                }
                _ => Track::Round(track),
            };
            if matches!(&track, Track::Round(t) if t.is_empty()) {
                ctx.errors.push(if aside < 0.0 {
                    format!(
                        "Shape {n} is too narrow for its bevel, {} mm wide.",
                        num(plan_width(s))
                    )
                } else {
                    format!("Shape {n} is too small for \"{}\" to run inside it.", bit.name)
                });
                return None;
            }
            tracks.push((track, depths));
        }
        let aside = plan.passes.last().map_or(0.0, |p| p.aside);
        let outline = outlines_of(design, s.feature.model, true);
        // The areas of the part, with the floor of each and how high the
        // part stands round it: up to the floor of the area round it, or
        // the stock's surface for one that has none. A hole ending in a
        // point is air down to the bottom of its cylinder, as an area is.
        // The areas the part's outline keeps are its as well, each of the
        // outline's id. Those open to the side run out to the outline: no
        // wall there.
        let areas: Vec<(u32, Region, f64, Option<f64>, bool)> = design
            .regions
            .iter()
            .flat_map(|r| {
                let mut out = Vec::new();
                let Some(f) = r.feature.as_ref().filter(|f| f.model == s.feature.model && !f.lost) else {
                    return out;
                };
                if matches!(f.kind, FeatureKind::Area | FeatureKind::Hole) {
                    out.push((r.id, r.to_region(), f.floor, f.top, f.open.is_some()));
                }
                out.extend(f.areas.iter().map(|a| (r.id, a.region(), a.floor, a.top, a.open)));
                out
            })
            .collect();
        let on_the_part = |q: Point| outline.iter().any(|r| r.contains(q));
        // The floor beside the edge, where the tip runs: of each place along
        // each track beside the edge and on the part, the smallest area of
        // the part there; the shallowest of those floors holds. Off the
        // part's outline is its waste, which the outline's contour cuts.
        // Over the bevel the tip runs above the bevel, by its plan.
        let mut beside: Option<(u32, f64)> = None;
        let mut firsts: Vec<String> = Vec::new();
        let mut off_the_part = false;
        for (((_, depths), _), aside) in tracks.iter().zip(&beside_the_edge).zip(&asides).filter(|((_, b), _)| **b) {
            let tip = start + depths.iter().copied().fold(0.0, f64::max);
            // Where the tip runs, a hair further beside the edge: a track on
            // the edge itself, as a corner-rounding bit's without a tip
            // runs, is beside the wall the edge's foot goes down, and not on
            // the part's top.
            let probe = offset(std::slice::from_ref(&s.region), toward * (aside + BESIDE_THE_EDGE));
            // Along part of the rim, beside its stretch alone.
            let beside_it = |q: Point| {
                stretch.is_none_or(|st| st.distance(q) <= aside + BESIDE_THE_EDGE + 0.01 && !st.past_an_end(q))
            };
            for q in along(&probe).into_iter().filter(|q| beside_it(*q)) {
                if !on_the_part(q) {
                    off_the_part = true;
                    continue;
                }
                let Some((id, _, floor, ..)) = areas
                    .iter()
                    .filter(|(_, r, ..)| r.contains(q))
                    .min_by(|a, b| a.1.area().total_cmp(&b.1.area()))
                else {
                    continue;
                };
                let first = format!("shape {id}");
                if !firsts.contains(&first) {
                    firsts.push(first);
                }
                let limit = thickness - floor;
                if tip > limit + 1e-6 && beside.is_none_or(|(_, l)| limit < l) {
                    beside = Some((*id, limit));
                }
            }
        }
        if let Some((id, limit)) = beside {
            // What would help: a V-bit's tip comes up as its tip clearance
            // is lessened; a corner-rounding bit's goes as deep as its
            // radius takes it, whatever the step says.
            let help = if rounding {
                format!(
                    "a corner-rounding bit's tip goes as deep as its radius takes it, so this edge cannot be rounded with \"{}\" over that floor.",
                    bit.name
                )
            } else {
                let fits = |c: f64| {
                    edge_plan(bit, &cutting, plan_width(s), c)
                        .is_ok_and(|p| start + p.depth() <= limit + 1e-6)
                };
                if !fits(0.0) {
                    format!(
                        "even with no tip clearance it would, so this edge cannot be shaped with \"{}\" over that floor.",
                        bit.name
                    )
                } else {
                    let (mut low, mut high) = (0.0, tip_clearance);
                    for _ in 0..30 {
                        let mid = (low + high) / 2.0;
                        if fits(mid) {
                            low = mid;
                        } else {
                            high = mid;
                        }
                    }
                    format!(
                        "lessen the step's tip clearance from {} mm to {} mm or less.",
                        num(tip_clearance),
                        num((low * 100.0).floor() / 100.0)
                    )
                }
            };
            ctx.errors.push(format!(
                "{going}, the tip of \"{}\" would run {} mm deep, below the floor of shape {id} beside the edge, {} mm deep: {help}",
                bit.name,
                mm(bottom),
                mm(limit)
            ));
            return None;
        }
        if off_the_part && !outline.is_empty() {
            firsts.push("the part's outline".into());
        }
        if firsts.is_empty() {
            firsts.push(format!("the material beside shape {n}"));
        }
        // The bit's body against the part's own walls: round each area the
        // bit runs in, the part stands up to the floor of the area round it,
        // and the bit's surface at that distance from its axis is to stay
        // above. The edge's own outline is the wall it shapes. What stands
        // in an area's island, or round an area with no floor round it, is
        // not known: it is taken to stand to the stock's surface.
        let own = std::slice::from_ref(&s.region);
        let is_own = |ring: &[Point]| {
            ring.iter()
                .all(|q| own.iter().any(|r| r.distance_to_boundary(*q) <= plan_width(s) + 0.05))
        };
        // The box round each area, quick to ask first.
        let boxes: Vec<[f64; 4]> = areas
            .iter()
            .map(|(_, r, ..)| {
                r.outer.iter().fold([f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY], |b, p| {
                    [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])]
                })
            })
            .collect();
        // The smallest area of the part that holds a place, and its floor.
        let area_at = |q: Point| {
            areas
                .iter()
                .zip(&boxes)
                .filter(|(_, b)| q[0] >= b[0] && q[0] <= b[2] && q[1] >= b[1] && q[1] <= b[3])
                .map(|(a, _)| a)
                .filter(|(_, r, ..)| r.contains(q))
                .min_by(|a, b| a.1.area().total_cmp(&b.1.area()))
                .map(|(id, _, floor, ..)| (*id, *floor))
        };
        let edge_top = thickness - start;
        // Past an end of a stretch, the part as its areas have it, or else,
        // on the material's side, standing to the edge's top: what the bit
        // is never to cut into. Said as of the edge's own shape.
        let past_the_ends = |q: Point| -> Option<(u32, f64, bool)> {
            let stretch = stretch?;
            if !on_the_part(q) || !stretch.past_an_end(q) {
                return None;
            }
            let solid = (side == Side::Inside) != s.region.contains(q);
            match area_at(q) {
                Some((_, floor)) => Some((n, floor, true)),
                None => solid.then_some((n, edge_top, true)),
            }
        };
        // Along part of the rim, each run stops short as far as the bit must
        // so as not to cut into the part past the ends of the stretch.
        let mut trims: [f64; 2] = [0.0, 0.0];
        if let Some(stretch) = stretch {
            let lift = |rho: f64| bit_lift(&shape_of_bit, rho);
            // Each end, and the way along the line square to the stretch
            // there, a hair past it: where the part past the end comes
            // nearest a bit beside the stretch, which rays out from its axis
            // may pass between.
            let ends: Vec<(Point, Point)> = stretch.ends().map(Vec::from).unwrap_or_default();
            // How near the axis of a bit at `q`, its tip at these depths, the
            // part past the ends stands higher than its surface, mm. Along
            // each end's line, sampled a hair past it and every 0.02 across,
            // the part stands as much nearer as the samples may miss by: a
            // narrow bit's body cuts as deep at its rim as at its axis.
            const MISSED: f64 = 0.01 + 0.02;
            let nearest_past = |q: Point, depths: &[f64]| -> Option<f64> {
                let tip = edge_top - depths.iter().copied().fold(0.0, f64::max);
                let mut nearest = reaching(&[(Track::Runs(vec![vec![q]]), depths.to_vec())], past_the_ends, lift, body, edge_top)
                    .map(|(_, rho, _)| rho);
                for (end, d) in &ends {
                    // Across from the bit, as far each way as it reaches: it
                    // runs as far aside from the stretch as the band is wide.
                    let across = [-d[1], d[0]];
                    let beside = (q[0] - end[0]) * across[0] + (q[1] - end[1]) * across[1];
                    let span = body + MISSED;
                    let mut t = beside - span;
                    while t <= beside + span {
                        let p = [end[0] + across[0] * t - d[0] * 0.01, end[1] + across[1] * t - d[1] * 0.01];
                        let rho = (distance(p, q) - MISSED).max(0.0);
                        if rho <= body && nearest.is_none_or(|n| rho < n) {
                            if let (Some((_, h, _)), Some(l)) = (past_the_ends(p), lift(rho)) {
                                if h > tip + l + 0.01 {
                                    nearest = Some(rho);
                                }
                            }
                        }
                        t += 0.02;
                    }
                }
                nearest
            };
            for (track, depths) in tracks.iter_mut() {
                let Track::Runs(runs) = track else {
                    continue;
                };
                let mut kept = Vec::new();
                // The ends of the stretch, first and last, each with the end
                // of a run nearer it: a run may go either way along it.
                let (first, last) = (stretch.points[0], stretch.points[stretch.points.len() - 1]);
                for run in runs.iter() {
                    let clean = |q: Point| nearest_past(q, depths).is_none();
                    let (start, end) = (run[0], run[run.len() - 1]);
                    let same_way = distance(start, first) + distance(end, last) <= distance(start, last) + distance(end, first);
                    match trimmed(run, clean) {
                        Some((run, [a, b])) => {
                            let (a, b) = if same_way { (a, b) } else { (b, a) };
                            trims = [trims[0].max(a), trims[1].max(b)];
                            kept.push(run);
                        }
                        None => {
                            let middle = point_on_run(run, run_length(run) / 2.0);
                            // How near its axis the part past the ends comes,
                            // halfway along; and no nearer than the lines
                            // square to the stretch at its ends that stand
                            // past it, which any bit's passes along it come
                            // as near: a smaller bit runs other passes.
                            let square = ends
                                .iter()
                                .filter(|(end, d)| past_the_ends([end[0] - d[0] * 0.01, end[1] - d[1] * 0.01]).is_some())
                                .map(|(end, d)| ((middle[0] - end[0]) * d[0] + (middle[1] - end[1]) * d[1]).abs())
                                .fold(f64::INFINITY, f64::min);
                            let rho = nearest_past(middle, depths).map_or(0.0, |rho| rho.min(square) - 0.01).max(0.0);
                            // The least width of a bit of this kind for it: a
                            // corner-rounding bit is as wide as twice the
                            // rounding's radius at the least.
                            let least = s.feature.edge.and_then(|e| e.radius).map_or(0.1, |r| 2.0 * r);
                            let narrower = narrower_bit(rho, least);
                            ctx.errors.push(format!(
                                "{going}, \"{}\" would cut into the part past the ends of its {}, wherever it ran: {narrower}",
                                bit.name,
                                if s.feature.edge.is_some_and(|e| e.radius.is_some()) { "rounding" } else { "bevel" }
                            ));
                            return None;
                        }
                    }
                }
                *runs = kept;
            }
        }
        let mut hit: Option<(u32, f64, bool)> = None;
        for (track, depths) in &tracks {
            let tip = thickness - (start + depths.iter().copied().fold(0.0, f64::max));
            for q in track.places() {
                for (id, region, _, top, _) in areas.iter().filter(|a| a.1.contains(q) && !a.4) {
                    // An island's height is for the check of all within reach
                    // below, which finds it.
                    let rings = std::iter::once((&region.outer, *top));
                    for (ring, stands) in rings {
                        if is_own(ring) {
                            continue;
                        }
                        let rho = (0..ring.len())
                            .map(|k| point_segment_distance(q, ring[k], ring[(k + 1) % ring.len()]))
                            .fold(f64::INFINITY, f64::min);
                        let Some(lift) = bit_lift(&shape_of_bit, rho) else {
                            continue;
                        };
                        let known = stands.is_some();
                        let wall = stands.unwrap_or(thickness);
                        if tip + lift < wall - 0.01 && hit.is_none_or(|(_, r, _)| rho < r) {
                            hit = Some((*id, rho, known));
                        }
                    }
                }
            }
        }
        // And against everything of the part within the bit's reach, round
        // every place along every track, whatever area holds the track or
        // none: what stands higher than the edge's top on its material side, an
        // island of the area its top is the floor of or what lies beyond
        // it, as well as what is beside the edge. The edge's own band is
        // what the bit shapes.
        if hit.is_none() {
            hit = reaching(&tracks, |q: Point| {
                let d = s.region.distance_to_boundary(q);
                let solid = (side == Side::Inside) != s.region.contains(q);
                // The edge's own band is what the bit shapes: along part of
                // the rim, where its stretch runs.
                let held = stretch.is_none_or(|st| st.covers(q, plan_width(s) + 0.05));
                if solid && d <= plan_width(s) + 0.05 && held {
                    return None;
                }
                if !on_the_part(q) {
                    return None;
                }
                if let Some(past) = past_the_ends(q) {
                    return Some(past);
                }
                // Where no area of the part holds it, nothing of the part's
                // is known there: the part's shapes as written always have
                // an area at its top, holding all of it.
                area_at(q).map(|(id, floor)| (id, floor, true))
            }, |rho| bit_lift(&shape_of_bit, rho), body, thickness - start)
            // A hundredth inside where it begins, so that a bit as wide as
            // said passes.
            .map(|(id, rho, known)| (id, (rho - 0.01).max(0.0), known));
        }
        if let Some((id, rho, known)) = hit {
            let narrower = if rho < 0.05 {
                "no bit of this kind passes there.".to_string()
            } else {
                format!(
                    "choose a bit no more than {} mm wide.",
                    num((2.0 * rho * 10.0).floor() / 10.0)
                )
            };
            ctx.errors.push(if id == n {
                format!(
                    "{going}, \"{}\" would cut into the part past the ends of its {}, {} mm from its axis: {narrower}",
                    bit.name,
                    if s.feature.edge.is_some_and(|e| e.radius.is_some()) { "rounding" } else { "bevel" },
                    mm(rho)
                )
            } else if known {
                format!(
                    "{going}, \"{}\" would cut into the wall of shape {id}, {} mm from its axis: {narrower}",
                    bit.name,
                    mm(rho)
                )
            } else {
                format!(
                    "{going}, \"{}\" would come within {} mm of its axis to what stands in or round shape {id}, which is taken to stand to the stock's surface, to be safe, as how high it stands is not known: {narrower}",
                    bit.name,
                    mm(rho)
                )
            });
            return None;
        }
        // Outside the edge, the bit's body is not to reach another part.
        if side == Side::Outside {
            let others = outlines_of(design, s.feature.model, false);
            let reach = aside + body;
            // Along part of the rim, where its runs take it.
            let swept = match stretch {
                Some(_) => {
                    let runs: Vec<Vec<Point>> = tracks
                        .iter()
                        .flat_map(|(t, _)| match t {
                            Track::Runs(runs) => runs.clone(),
                            Track::Round(_) => Vec::new(),
                        })
                        .collect();
                    stroke(&runs, false, body)
                }
                None => offset(std::slice::from_ref(&s.region), reach),
            };
            let into: f64 = swept
                .iter()
                .map(|r| total_area(&intersection(r, &others)))
                .sum();
            if into > SLIVER_AREA {
                ctx.errors.push(format!(
                    "{going}, \"{}\" reaches {} mm out from the edge, and another part lies within that: move the parts further apart.",
                    bit.name,
                    mm(reach)
                ));
                return None;
            }
        }
        // What a round bit leaves of the edge in the corners it cannot
        // reach into.
        if let Some(edge) = s.feature.edge {
            // A plain edge has none of its own: the bevel or the rounding
            // as the bit cuts it.
            let edge = match crate::edges::is_plain(&edge) {
                true if rounding => crate::project::EdgeShape { radius: Some(corner), ..edge },
                true => crate::project::EdgeShape { angle: Some(half), ..edge },
                false => edge,
            };
            let edge = crate::project::EdgeShape { width: plan_width(s), ..edge };
            let (area, most) = left_in_corners(&s.region, side, &edge, &tracks, stretch, |rho| bit_lift(&shape_of_bit, rho));
            let what = if edge.radius.is_some() { "rounding" } else { "bevel" };
            if area > SLIVER_AREA {
                ctx.warnings.push(format!(
                    "{} mm² of the {what} of shape {n} is left in its corners, up to {} mm of material: a round bit does not reach into a corner.",
                    num((area * 10.0).round() / 10.0),
                    mm(most)
                ));
            }
            // And at the ends of its stretch, where it stops short.
            if let Some(stretch) = stretch {
                let reach = trims.map(|t| t + plan_width(s) + body + aside.abs() + 0.5);
                let (area, most, ends) =
                    left_at_ends(&s.region, side, &edge, stretch, &tracks, reach, |rho| bit_lift(&shape_of_bit, rho));
                if area > SLIVER_AREA {
                    ctx.warnings.push(format!(
                        "{} mm² of the {what} of shape {n} is left at {}, up to {} mm of material: the bit stops short so as not to cut into the part past the end of the {what}.",
                        num((area * 10.0).round() / 10.0),
                        if ends > 1 { "its ends" } else { "its end" },
                        mm(most)
                    ));
                }
            }
        }
        // It comes down from as much higher as tied steps leave on the
        // floor its edge's top is on: its bevel stays where the model has
        // it, and its tip does not come fast down into what was left.
        let approach =
            (start - crate::heights::left_under_shape(project, ctx.step, s.shape)).max(0.0);
        runs.push(EdgeRun {
            shape: s,
            side,
            start,
            approach,
            bottom,
            tracks,
            aside,
            firsts,
        });
    }
    // The shallowest first.
    runs.sort_by(|a, b| a.start.total_cmp(&b.start));

    let number = ctx.project.machine.first_tool;
    let mut path = ctx.path();
    path.start_tool(number, cutting.rpm);
    for run in &runs {
        let above = run.start - run.approach;
        for (track, depths) in &run.tracks {
            let depths: Vec<f64> = depths.iter().map(|d| d + above).collect();
            match track {
                Track::Round(track) => follow_depths(&mut path, track, &depths, run.approach, cutting.feed, cutting.plunge),
                Track::Runs(runs) => follow_runs(&mut path, runs, &depths, run.approach, ctx.ramp_slope(), cutting.feed, cutting.plunge),
            }
        }
    }
    // What is to be cut first beside the edges, and where the tip runs round
    // each of them: the edges it runs alike round named together, the
    // deepest first.
    if !runs.is_empty() {
        // The shapes named together, "shapes 6, 8, 10 and 13", where the
        // first of them is named.
        let mut firsts: Vec<String> = Vec::new();
        let mut numbered: Vec<u32> = Vec::new();
        for first in runs.iter().flat_map(|r| &r.firsts) {
            if let Some(n) = first.strip_prefix("shape ").and_then(|n| n.parse::<u32>().ok()) {
                if numbered.is_empty() {
                    firsts.push(String::new());
                }
                if !numbered.contains(&n) {
                    numbered.push(n);
                }
            } else if !firsts.contains(first) {
                firsts.push(first.clone());
            }
        }
        numbered.sort_unstable();
        for first in firsts.iter_mut().filter(|f| f.is_empty()) {
            *first = crate::heights::list_of_shapes(&numbered);
        }
        let first = match firsts.as_slice() {
            [one] if numbered.len() > 1 && one.starts_with("shapes ") => format!("{one} have"),
            [one] => format!("{one} has"),
            [rest @ .., last] => format!("{} and {last} have", rest.join(", ")),
            [] => "the material beside the edges has".into(),
        };
        let where_to = tip_runs(
            &runs
                .iter()
                .map(|run| (run.shape.shape, run.side, run.aside, run.bottom, run.shape.stretch.is_some()))
                .collect::<Vec<_>>(),
        );
        ctx.before.push(if rounding {
            format!(
                "Run this after {first} been cut. The bit rounds the {} to {} {} mm radius; its tip runs {where_to}, where it expects the material to be gone already. In uncut material it cuts a groove as wide as the bit instead.",
                if runs.len() > 1 { "edges" } else { "edge" },
                if runs.len() > 1 { "their" } else { "its" },
                num(corner)
            )
        } else {
            format!(
                "Run this after {first} been cut. The V-bit's tip runs {where_to}, where it expects the material to be gone already; in uncut material it leaves a V-groove instead."
            )
        });
    }
    for (width, plan) in &plans {
        if plan.layers > 1 {
            let instead = one_track_bit(ctx, bit, *width, tip_clearance)
                .map(|t| format!(" \"{}\" would cut it from one track.", t.name))
                .unwrap_or_default();
            // Along each edge where every edge of that width runs along part
            // of its rim.
            let along_each = shapes
                .iter()
                .filter(|s| (plan_width(s) - width).abs() < 1e-9)
                .all(|s| s.stretch.is_some());
            ctx.notes.push(format!(
                "\"{}\" bevels {} mm from one track, so a {} mm bevel is cut in {} layers, {} times {}.{instead}",
                bit.name,
                num((plan.one_track * 100.0).floor() / 100.0),
                num(*width),
                plan.layers,
                plan.passes.len(),
                if along_each { "along each edge" } else { "round each outline" }
            ));
        }
    }
    // Edges typed wider than the part has them: said once, and taken by the
    // check against the part as asked for.
    ctx.notes.extend(crate::asked::wider_said(project, ctx.step));
    ctx.notes.extend(crate::asked::narrower_said(project, ctx.step));
    ctx.notes.extend(crate::asked::plain_said(project, ctx.step));
    // Beside each edge, room for the whole bit on its last track, down to
    // its tip; and over the shape, where its material begins below the surface:
    // on the material's side as far as the bevel and the bit's body over it
    // reach, which the bit comes down over on its first layers.
    let gone = runs
        .iter()
        .map(|run| {
            let region = std::slice::from_ref(&run.shape.region);
            let width = run.aside + body + 0.2;
            let beside = match &run.shape.stretch {
                Some(stretch) => Gone::beside_along(&run.shape.region, run.side, width, run.bottom, stretch),
                None => Gone::beside(region, run.side, width, run.bottom),
            };
            if run.start > 0.0 {
                let reach = if run.side == Side::Inside {
                    plan_width(run.shape) + body + 0.2
                } else {
                    0.2
                };
                let over = offset(region, reach);
                // Along part of the rim, over its stretch alone.
                let over = match &run.shape.stretch {
                    Some(stretch) => {
                        let near = stroke(std::slice::from_ref(&stretch.points), false, plan_width(run.shape) + width);
                        over.iter().flat_map(|r| intersection(r, &near)).collect()
                    }
                    None => over,
                };
                beside.and(Gone::over(&over, run.start))
            } else {
                beside
            }
        })
        .reduce(Gone::and);
    // What it shapes: of an edge along part of its rim, its band.
    let pocket = shapes
        .iter()
        .flat_map(|s| match (&s.stretch, s.cut.side) {
            (Some(stretch), side) => stretch.band(&s.region, side.unwrap_or(Side::Outside), plan_width(s)),
            (None, _) => vec![s.region.clone()],
        })
        .collect();
    Some(Cut {
        tools: vec![ProgramTool {
            number,
            tool: bit.clone(),
        }],
        moves: path.finish(),
        pocket,
        gone,
        ..Cut::default()
    })
}

/// How wide a tied chamfer's edge is cut: the width typed for it, which the
/// shape's cut carries, or the part's.
fn plan_width(s: &TiedShape) -> f64 {
    s.cut.width.or(s.feature.edge.map(|e| e.width)).unwrap_or(0.0)
}

/// How far beyond the edge of a plug an end mill this wide may clear when the
/// plug is cut out of a larger board. The material there is waste, and the cut
/// that frees the plug goes through it anyway.
///
/// Half the tool is always enough to take the blank's corners. More is needed
/// where the strip between the shapes and the edge is narrower than the tool:
/// then the tool hangs over the edge by what it lacks, so that it clears the
/// strip instead of leaving it to a smaller tool or the V-bit, and no sliver
/// of material is left standing along the edge.
fn edge_overrun(diameter: f64, strip: f64) -> f64 {
    (diameter - strip + 0.25).clamp(diameter / 2.0, diameter)
}

/// The smallest upright rectangle around some regions, as `[x0, y0, x1, y1]`.
fn extent(regions: &[Region]) -> Option<[f64; 4]> {
    let mut points = regions.iter().flat_map(|r| r.outer.iter());
    let first = points.next()?;
    Some(
        points.fold([first[0], first[1], first[0], first[1]], |b, p| {
            [
                b[0].min(p[0]),
                b[1].min(p[1]),
                b[2].max(p[0]),
                b[3].max(p[1]),
            ]
        }),
    )
}

impl<'a> Context<'a> {
    /// The inlay's clearances and tabs.
    fn setup(&self) -> Setup {
        Setup::of(self.project, self.step)
    }

    /// Depth gained per mm of travel as an end mill ramps down into what
    /// this file cuts: the stock, or the material of the plug or insert.
    fn ramp_slope(&self) -> f64 {
        self.setup().ramp_slope_for(self.project, self.material)
    }

    /// An empty path that travels and plunges at the inlay's heights.
    fn path(&self) -> PathBuilder {
        let setup = self.setup();
        PathBuilder::new(setup.safe_height).with_clearance(setup.plunge_clearance)
    }

    /// Looks up a tool for the step and checks it can do the work: right kind,
    /// cutting settings for the material, speed within the machine's range and
    /// cutting edges long enough for the depth.
    fn tool(
        &mut self,
        id: Option<&str>,
        kind: ToolKind,
        what: &str,
    ) -> Option<(&'a Tool, CuttingSettings)> {
        let tool = checked_tool(self.project, &self.step.task, id, kind, what, &mut self.errors)?;
        let profile = self.step.row_profiles.get(&tool.id).map(String::as_str);
        let label = profile.map(|key| {
            let known = self.project.profiles.iter().find(|p| p.key == key);
            known.map_or(key, |p| p.label.as_str())
        });
        if let (Some(key), Some(label)) = (profile, label) {
            let known = self.project.profiles.iter().find(|p| p.key == key);
            // The app has no adaptive toolpath: its pockets start with a
            // full-width cut, which is what such a row must never be run as.
            if known.map_or(key == "adaptive", Profile::is_adaptive) {
                self.errors.push(format!(
                    "\"{}\" is set to its {label} row, which is for adaptive clearing. This app has no such toolpath and would bury the tool at full width. Choose another row.",
                    tool.name
                ));
                return None;
            }
        }
        let Some(row) = tool.cutting_row(self.material, profile) else {
            self.errors.push(match label {
                None => format!(
                    "\"{}\" has no cutting settings for {}. Add them in the tool list.",
                    tool.name,
                    material_name(self.material)
                ),
                Some(label) => format!(
                    "\"{}\" has no {label} row for {}. Choose another row, or add it in the tool list.",
                    tool.name,
                    material_name(self.material)
                ),
            });
            return None;
        };
        // The step's own numbers, where it changes the row's.
        let cutting = match self.step.cut_overrides.get(&tool.id) {
            Some(change) => change.apply(row),
            None => row.clone(),
        };
        if cutting.stepover > tool.diameter + 1e-9 {
            self.errors.push(format!(
                "\"{}\" is set to a stepover of {} mm, more than its {} mm width.",
                tool.name,
                num(cutting.stepover),
                num(tool.diameter)
            ));
            return None;
        }
        if let Some(label) = label {
            let note = format!(
                "\"{}\" runs its {label} row: {} rpm, feed {} mm/min, {} mm per pass.",
                tool.name,
                cutting.rpm,
                num(cutting.feed),
                num(cutting.stepdown)
            );
            if !self.notes.contains(&note) {
                self.notes.push(note);
            }
        }
        if cutting.rpm > self.machine.max_rpm {
            self.errors.push(format!(
                "\"{}\" is set to {} rpm, but the {} spindle tops out at {} rpm.",
                tool.name, cutting.rpm, self.machine.name, self.machine.max_rpm
            ));
        }
        match tool.flute_length {
            Some(flutes) if self.depth > flutes => self.errors.push(format!(
                "The {} {} mm deep, but the cutting edges of \"{}\" are only {} mm long.",
                if self.step.task.is_inlay() {
                    "pocket is"
                } else {
                    "cut goes"
                },
                num(self.depth),
                tool.name,
                num(flutes)
            )),
            Some(_) => {}
            None => self.warnings.push(format!(
                "The flute length of \"{}\" is unknown, so the depth could not be checked against it.",
                tool.name
            )),
        }
        Some((tool, cutting))
    }
}

/// A clearing tool that removes less than this share of the floor is hardly
/// worth its tool change when a V-bit finishes the floor anyway.
const SMALL_SHARE: f64 = 0.01;

impl<'a> Context<'a> {
    /// Looks up and checks every clearing end mill of the step, in the order
    /// given. `None` when any of them cannot be used.
    fn end_mills(&mut self, ids: &[String]) -> Option<Vec<(&'a Tool, CuttingSettings)>> {
        let found: Vec<_> = ids
            .iter()
            .map(|id| self.tool(Some(id), ToolKind::FlatEnd, "an end mill"))
            .collect();
        found.into_iter().collect()
    }

    /// Clears `area` to the step's depth with the end mills in the order
    /// given: each cuts only what those before it left. A tool that fits
    /// nowhere, or finds nothing left, is not loaded at all, with a warning.
    /// Tools are numbered from `number` on, which is advanced. Returns the
    /// area cut and the tools used.
    ///
    /// `matters` is the part of `area` whose edges are walls. The rest is
    /// waste the tools run out over, as round a plug's blank: its edge is not
    /// followed for its own sake, neither by a smaller tool after the material a
    /// larger one left in its corners nor by the pass that finishes the walls.
    #[allow(clippy::too_many_arguments)]
    fn clear_in_order(
        &mut self,
        path: &mut PathBuilder,
        area: &[Region],
        matters: Option<&[Region]>,
        end_mills: &[(&Tool, CuttingSettings)],
        number: &mut u32,
        what: &str,
        vbit_follows: bool,
    ) -> (Vec<Region>, Vec<ProgramTool>) {
        self.clear_after(
            path,
            area,
            matters,
            end_mills,
            number,
            what,
            vbit_follows,
            Vec::new(),
        )
    }

    /// As [`Self::clear_in_order`], after a tool that is in the spindle
    /// already has cut `already` of the area by other means.
    #[allow(clippy::too_many_arguments)]
    fn clear_after(
        &mut self,
        path: &mut PathBuilder,
        area: &[Region],
        matters: Option<&[Region]>,
        end_mills: &[(&Tool, CuttingSettings)],
        number: &mut u32,
        what: &str,
        vbit_follows: bool,
        already: Vec<Region>,
    ) -> (Vec<Region>, Vec<ProgramTool>) {
        // One level, from the step's start to its depth.
        let level = Level {
            area,
            matters,
            already,
            start: self.start,
            depth: self.depth,
            finish_near: None,
        };
        let (mut cleared, tools) =
            self.clear_levels(path, vec![level], end_mills, number, what, vbit_follows);
        (cleared.pop().unwrap_or_default(), tools)
    }

    /// Clears each of `levels` from its start to its depth with the end
    /// mills in the order given: each tool is loaded once and clears every
    /// level in turn, the levels in the order given, and cuts only what the
    /// tools before it left of each. The smallest then finishes the walls,
    /// level by level. A tool that fits nowhere, or finds nothing left, in
    /// any level is not loaded at all, with a warning. Tools are numbered from
    /// `number` on, which is advanced. Returns the area cut of each level,
    /// in their order, and the tools used.
    ///
    /// A level that lies inside another starts on that one's floor: it is to
    /// come after it, so that every tool finds the material above it gone where
    /// it goes down, as far as that tool or one before it reached in the
    /// level round it.
    fn clear_levels(
        &mut self,
        path: &mut PathBuilder,
        levels: Vec<Level>,
        end_mills: &[(&Tool, CuttingSettings)],
        number: &mut u32,
        what: &str,
        vbit_follows: bool,
    ) -> (Vec<Vec<Region>>, Vec<ProgramTool>) {
        let setup = self.setup();
        let ramp = self.ramp_slope();
        let counted = path.helices();
        // The smallest end mill reaches every wall the others do, so it is
        // the one that finishes them. A V-bit that follows cuts the walls itself.
        let finisher = end_mills
            .iter()
            .min_by(|a, b| a.0.diameter.total_cmp(&b.0.diameter))
            .filter(|_| !vbit_follows && setup.finish_allowance > 0.0);
        let mut levels = clearings(levels, finisher.map(|f| f.0), setup.finish_allowance);
        let whole: f64 = levels.iter().map(|l| total_area(&l.area)).sum();
        // After a tool that cut by other means, one that finds nothing left
        // is no mistake in the order of the list.
        let seeded = levels.iter().any(|l| l.seeded);
        let mut tools: Vec<ProgramTool> = Vec::new();
        // The id of the tool in the spindle.
        let mut loaded: Option<&str> = None;
        for (tool, cutting) in end_mills {
            let fits = levels
                .iter()
                .any(|l| !offset(&l.area, -tool.diameter / 2.0).is_empty());
            // Where it goes in each level.
            let where_to: Vec<Vec<Region>> = levels
                .iter()
                .map(|l| {
                    // What a tool before left in the waste is not gone back for.
                    if l.cleared.is_empty() || l.waste.is_empty() {
                        centres(&l.area, &l.cleared, tool.diameter)
                    } else {
                        let mut gone = l.cleared.clone();
                        gone.extend(l.waste.iter().cloned());
                        centres(&l.area, &union(&gone), tool.diameter)
                    }
                })
                .collect();
            if where_to.iter().all(Vec::is_empty) {
                if levels.iter().all(|l| l.area.is_empty()) || (seeded && fits) {
                    continue;
                }
                self.warnings.push(if !fits {
                    format!(
                        "\"{}\" ({} mm) is too wide to fit anywhere in {what}, so it is not used.",
                        tool.name,
                        num(tool.diameter)
                    )
                } else {
                    format!(
                        "\"{}\" finds nothing left to cut in {what} after the tools before it, so it is not used. Put larger tools first.",
                        tool.name
                    )
                });
                continue;
            }
            path.start_tool(*number, cutting.rpm);
            loaded = Some(&tool.id);
            let after = levels.iter().any(|l| !l.cleared.is_empty());
            let mut fresh: Vec<f64> = Vec::new();
            for (level, where_to) in levels.iter_mut().zip(&where_to) {
                if where_to.is_empty() {
                    continue;
                }
                let params = ClearParams {
                    start: level.start,
                    helix: setup.helix,
                    ..clear_params(tool, cutting, level.depth, ramp)
                };
                let swept = match self.pattern {
                    Pattern::Offset => clear_centres(path, where_to, &params),
                    Pattern::Raster => raster_centres(path, where_to, &params, true, self.direction),
                };
                fresh.push(
                    swept
                        .iter()
                        .flat_map(|r| difference(r, &level.cleared))
                        .map(|r| r.area())
                        .sum(),
                );
                level.cleared.extend(swept);
                level.cleared = union(&level.cleared);
            }
            let fresh: f64 = fresh.iter().sum();
            if vbit_follows && after && fresh < SMALL_SHARE * whole {
                self.notes.push(format!(
                    "\"{}\" removes only {} mm² of {what}. The V-bit could do that without the extra tool change.",
                    tool.name,
                    num((fresh * 10.0).round() / 10.0)
                ));
            }
            tools.push(ProgramTool {
                number: *number,
                tool: (*tool).clone(),
            });
            *number += 1;
        }
        if let Some((tool, cutting)) = finisher {
            for level in levels.iter_mut().filter(|l| !l.walls.is_empty() || !l.pieces.is_empty()) {
                // It keeps its number if it has been in the spindle before.
                if loaded != Some(tool.id.as_str()) {
                    let known = tools
                        .iter()
                        .find(|t| t.tool.same_bit(tool))
                        .map(|t| t.number);
                    let its = known.unwrap_or(*number);
                    if known.is_none() {
                        tools.push(ProgramTool {
                            number: its,
                            tool: (*tool).clone(),
                        });
                        *number += 1;
                    }
                    path.start_tool(its, cutting.rpm);
                    loaded = Some(&tool.id);
                }
                let params = ClearParams {
                    start: level.start,
                    ..clear_params(tool, cutting, level.depth, ramp)
                };
                let whole = (!level.walls.is_empty())
                    .then(|| finish_walls(path, &level.walls, &level.wanted, &params, setup.finish_allowance))
                    .flatten();
                let pieces = finish_wall_pieces(path, &level.pieces, &params, setup.finish_allowance);
                if let Some(step) = whole.or(pieces) {
                    let note = held_finish(tool, setup.finish_allowance, step);
                    if !self.notes.contains(&note) {
                        self.notes.push(note);
                    }
                }
                // What it went over, which in the waste it did not.
                let swept = offset(&level.tracks, tool.diameter / 2.0);
                match level.matters {
                    Some(matters) => level
                        .cleared
                        .extend(swept.iter().flat_map(|r| intersection(r, matters))),
                    None => level.cleared.extend(swept),
                }
                level.cleared = union(&level.cleared);
            }
        }
        self.helices.add(path.helices().since(counted));
        (levels.into_iter().map(|l| l.cleared).collect(), tools)
    }
}

/// An area cleared by end mills from one depth to another.
struct Level<'r> {
    area: &'r [Region],
    /// The part of `area` whose edges are walls; the rest is waste. See
    /// [`Context::clear_in_order`].
    matters: Option<&'r [Region]>,
    /// What a tool in the spindle already cut of it by other means.
    already: Vec<Region>,
    /// How deep it starts, where the material above is gone already, mm.
    start: f64,
    /// How deep its floor is, mm.
    depth: f64,
    /// Where the walls are to be finished, for a pocket that clears only
    /// what is left: near the material left, where this step roughs. Elsewhere an
    /// earlier step finished them. None for all of them.
    finish_near: Option<Vec<Region>>,
}

/// The levels as the end mills clear them, with `finisher` to finish the
/// walls, `allowance` short of them.
///
/// A level that lies inside another, starting on its floor, is not roughed
/// where that one leaves material on its wall for the finisher: that material stands
/// above the level's start until the finisher, which comes after all the
/// roughing, takes it, and a tool going down into the level there would go
/// down through it. One level is cleared as it always was.
fn clearings<'r>(levels: Vec<Level<'r>>, finisher: Option<&Tool>, allowance: f64) -> Vec<Clearing<'r>> {
    let mut levels: Vec<Clearing> = levels
        .into_iter()
        .map(|level| Clearing::of(level, finisher, allowance))
        .collect();
    for i in 1..levels.len() {
        let start = levels[i].start;
        let left: Vec<Region> = levels[..i]
            .iter()
            .filter(|round| round.depth >= start - 1e-9)
            .flat_map(|round| round.wanted.iter().flat_map(|w| difference(w, &round.area)))
            .collect();
        if left.is_empty() {
            continue;
        }
        let area = levels[i]
            .area
            .iter()
            .flat_map(|r| difference(r, &left))
            .collect();
        levels[i].area = area;
    }
    levels
}

/// A level as the end mills clear it, and what they have cleared of it.
struct Clearing<'r> {
    /// The level's area.
    wanted: Vec<Region>,
    /// What the end mills clear: the level's area, short of the walls by
    /// what is left for the finishing pass.
    area: Vec<Region>,
    matters: Option<&'r [Region]>,
    /// What of the area is no wall.
    waste: Vec<Region>,
    /// Where the finishing tool's centre goes round the area.
    tracks: Vec<Region>,
    /// Those of the tracks that follow a wall, whole rings.
    walls: Vec<Region>,
    /// And stretches of them, as open lines, where only those are finished.
    pieces: Vec<Vec<Point>>,
    seeded: bool,
    cleared: Vec<Region>,
    start: f64,
    depth: f64,
}

impl<'r> Clearing<'r> {
    fn of(level: Level<'r>, finisher: Option<&Tool>, allowance: f64) -> Clearing<'r> {
        let wanted = level.area;
        let matters = level.matters;
        let waste: Vec<Region> = matters.map_or(Vec::new(), |matters| {
            wanted.iter().flat_map(|r| difference(r, matters)).collect()
        });
        let tracks = finisher.map_or(Vec::new(), |tool| offset(wanted, -tool.diameter / 2.0));
        // The tracks that follow a wall: not those that only go round the waste.
        let walls: Vec<Region> = match matters {
            Some(matters) => {
                let within = offset(matters, -WALL_INSET);
                tracks
                    .iter()
                    .flat_map(|track| track.rings())
                    .filter(|ring| {
                        ring.iter()
                            .any(|q| within.iter().any(|region| region.contains(*q)))
                    })
                    .map(|ring| Region::new(ring.clone()))
                    .collect()
            }
            None => tracks.clone(),
        };
        // Only near the material left, where that is said.
        let (walls, pieces) = match &level.finish_near {
            Some(near) => tracks_within(&walls, near),
            None => (walls, Vec::new()),
        };
        let area = match finisher {
            Some(tool) if !tracks.is_empty() => {
                let radius = tool.diameter / 2.0;
                // Everything is cleared short of the walls by the allowance.
                // Where the tool only just fits, that would leave it out
                // altogether: those parts are cleared as they are. The margin
                // keeps the corners, which the tool rounds, from counting.
                let margin = allowance / 2.0 + 0.02;
                let reached = offset(
                    &offset(wanted, -(radius + allowance)),
                    radius + allowance + margin,
                );
                let tight: Vec<Region> = wanted
                    .iter()
                    .flat_map(|r| difference(r, &reached))
                    .collect();
                let mut rough = offset(wanted, -allowance);
                rough.extend(tight);
                // No wall at the edge of the waste, so nothing to leave on it.
                rough.extend(waste.iter().cloned());
                union(&rough)
            }
            _ => wanted.to_vec(),
        };
        Clearing {
            wanted: wanted.to_vec(),
            area,
            matters,
            waste,
            tracks,
            walls,
            pieces,
            seeded: !level.already.is_empty(),
            cleared: level.already,
            start: level.start,
            depth: level.depth,
        }
    }
}

/// How far beyond the reach of the widest tool from the material left a pocket
/// that clears only what is left still finishes its walls, mm.
const FINISH_NEAR_MARGIN: f64 = 0.5;

/// How far inside the part of an area that matters a track has to come to
/// count as following one of its walls, mm.
const WALL_INSET: f64 = 0.05;

/// The diameter of the end mill that will cut a plug out of a board
/// `thickness` thick, as [`cut_piece_out`] chooses it: the one named for it,
/// or the largest of the inlay's that is long enough. `None` when there is
/// none; `cut_piece_out` says why.
fn cut_out_diameter(ctx: &Context, thickness: f64, tool_ids: &[String]) -> Option<f64> {
    let depth = thickness + ctx.setup().through_cut;
    let end_mill = |id: &str| {
        ctx.project
            .tools
            .iter()
            .find(|t| t.id == id && t.kind == ToolKind::FlatEnd)
    };
    match ctx.step.cut_out_tool_id.as_deref() {
        Some(id) => end_mill(id).map(|t| t.diameter),
        None => tool_ids
            .iter()
            .filter_map(|id| end_mill(id))
            .filter(|t| t.flute_length.is_none_or(|flutes| flutes >= depth))
            .map(|t| t.diameter)
            .max_by(f64::total_cmp),
    }
}

/// The id of the smallest end mill among `ids`, which is the one that sets
/// the corner radius of a flat inlay's pocket. When none of
/// the ids is an end mill of the project, the first id, so that looking it
/// up says what is wrong.
fn smallest_end_mill<'a>(project: &Project, ids: &'a [String]) -> Option<&'a str> {
    ids.iter()
        .filter_map(|id| {
            project
                .tools
                .iter()
                .find(|t| &t.id == id && t.kind == ToolKind::FlatEnd)
                .map(|t| (id, t.diameter))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id.as_str())
        .or(ids.first().map(String::as_str))
}

/// The flat end mills of the project among `ids`.
fn flat_end_mills<'a>(project: &'a Project, ids: &[String]) -> Vec<&'a Tool> {
    ids.iter()
        .filter_map(|id| {
            project
                .tools
                .iter()
                .find(|t| &t.id == id && t.kind == ToolKind::FlatEnd)
        })
        .collect()
}

/// The end mill that cuts the loose inserts of a flat inlay out of a board
/// `thickness` thick: the smallest of the inlay's whose cutting edges reach
/// through it, so that a short tool does not stop a long one from doing the
/// work. A tool of unknown length is taken to reach. `None` when none does.
fn insert_cutter<'a>(
    project: &'a Project,
    step: &Step,
    ids: &[String],
    thickness: f64,
) -> Option<&'a Tool> {
    let depth = thickness + Setup::of(project, step).through_cut;
    flat_end_mills(project, ids)
        .into_iter()
        .filter(|t| t.flute_length.is_none_or(|flutes| flutes >= depth))
        .min_by(|a, b| a.diameter.total_cmp(&b.diameter))
}

/// What a file says of the helix asked for where the tool did not go down
/// round one: nothing where it did everywhere, or where none was asked for.
pub fn helix_notes(h: Helices) -> Vec<String> {
    let mut notes = Vec::new();
    if h.unsloped > 0 {
        notes.push(
            "The ramp angle is 0, so the tool goes straight down into the areas it clears instead of round a helix."
                .to_string(),
        );
    }
    let places = h.fitted + h.ramped + h.plunged;
    let missed = h.ramped + h.plunged;
    if missed > 0 {
        let lead = if places == 1 {
            "The helix did not fit where the tool goes down".to_string()
        } else if missed == places {
            format!("The helix did not fit in any of the {places} places the tool goes down")
        } else {
            format!("The helix did not fit in {missed} of {places} places the tool goes down")
        };
        let how = match (h.ramped, h.plunged) {
            (_, 0) => "it ramps along its path there".to_string(),
            (0, _) => "it plunges straight down there".to_string(),
            (ramped, plunged) => format!(
                "it ramps along its path in {ramped} of them and plunges straight down in {plunged}"
            ),
        };
        notes.push(format!("{lead}: {how}."));
    }
    notes
}

fn clear_params(tool: &Tool, cutting: &CuttingSettings, depth: f64, ramp: f64) -> ClearParams {
    ClearParams {
        ramp,
        tool_diameter: tool.diameter,
        depth,
        start: 0.0,
        stepover: cutting.stepover,
        stepdown: cutting.stepdown,
        feed: cutting.feed,
        plunge: cutting.plunge,
        helix: false,
    }
}

/// The shapes of a flat inlay as an end mill can cut them.
struct FlatShapes {
    /// The drawing with every corner the tool cannot cut rounded to its
    /// radius: inward corners for the pocket's sake, outward ones for the
    /// insert's. Both parts are cut to this, less the allowance.
    cuttable: Vec<Region>,
    /// The pocket: the cuttable shape grown by half the allowance.
    pocket: Vec<Region>,
    /// The insert: the cuttable shape shrunk by half the allowance, as the
    /// tool leaves it.
    insert: Vec<Region>,
}

fn flat_shapes(regions: &[Region], radius: f64, allowance: f64) -> FlatShapes {
    // One shape at a time: closing them together would join shapes that are
    // closer than the tool is wide, which is a matter for laying the inserts
    // out, not a reason to change the design.
    let cuttable: Vec<Region> = regions
        .iter()
        .flat_map(|r| open(&close(std::slice::from_ref(r), radius), radius))
        .collect();
    let pocket = open(&offset(&cuttable, allowance / 2.0), radius);
    // Cutting round the outside leaves inward corners rounded once more.
    let insert: Vec<Region> = offset(&cuttable, -allowance / 2.0)
        .iter()
        .flat_map(|r| close(std::slice::from_ref(r), radius))
        .collect();
    FlatShapes {
        cuttable,
        pocket,
        insert,
    }
}

/// Measures how the insert sits in the pocket and how far both are from the
/// drawing, and warns about what the user should know.
fn flat_fit(
    ctx: &mut Context,
    regions: &[Region],
    shapes: &FlatShapes,
    tool: &Tool,
    proud: f64,
) -> FlatFit {
    let area_outside = |of: &[Region], clip: &[Region]| -> f64 {
        of.iter()
            .flat_map(|r| difference(r, clip))
            .map(|r| r.area())
            .sum()
    };
    let removed_area = area_outside(regions, &shapes.cuttable);
    let added_area = area_outside(&shapes.cuttable, regions);
    // Overlap thinner than a hundredth is the rounding of curves, not material.
    let interference_area = area_outside(&offset(&shapes.insert, -0.01), &shapes.pocket);

    // Walk the insert's edge and measure to the pocket's wall.
    let boxes: Vec<[f64; 4]> = shapes
        .pocket
        .iter()
        .map(|r| {
            r.outer.iter().fold(
                [
                    f64::INFINITY,
                    f64::INFINITY,
                    f64::NEG_INFINITY,
                    f64::NEG_INFINITY,
                ],
                |b, q| {
                    [
                        b[0].min(q[0]),
                        b[1].min(q[1]),
                        b[2].max(q[0]),
                        b[3].max(q[1]),
                    ]
                },
            )
        })
        .collect();
    let (mut gap_min, mut gap_max) = (f64::INFINITY, f64::NEG_INFINITY);
    for ring in shapes.insert.iter().flat_map(|r| r.rings()) {
        for i in 0..ring.len() {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            let steps = (distance(a, b) / 0.5).ceil().max(1.0) as usize;
            for k in 0..steps {
                let t = k as f64 / steps as f64;
                let q = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                // Only pockets the point is in or right beside can matter.
                let near = || {
                    shapes
                        .pocket
                        .iter()
                        .zip(&boxes)
                        .filter(|(_, b)| {
                            q[0] > b[0] - 2.0
                                && q[1] > b[1] - 2.0
                                && q[0] < b[2] + 2.0
                                && q[1] < b[3] + 2.0
                        })
                        .map(|(r, _)| r)
                };
                if near().next().is_none() {
                    continue;
                }
                let to_wall = near()
                    .map(|r| r.distance_to_boundary(q))
                    .fold(f64::INFINITY, f64::min);
                let gap = if near().any(|r| r.contains(q)) {
                    to_wall
                } else {
                    -to_wall
                };
                gap_min = gap_min.min(gap);
                gap_max = gap_max.max(gap);
            }
        }
    }
    if !gap_min.is_finite() {
        (gap_min, gap_max) = (0.0, 0.0);
    }

    let wanted = total_area(regions);
    let as_drawn = removed_area + added_area <= AS_DRAWN_SHARE * wanted;
    let interferes = interference_area > INTERFERENCE_AREA;
    if !as_drawn {
        ctx.warnings.push(format!(
            "The parts cannot follow the drawing exactly: \"{}\" rounds every corner to its {} mm radius and cannot enter anything narrower than {} mm, which leaves out {} mm² and adds {} mm². What is cut is dashed on the drawing.",
            tool.name,
            num(tool.diameter / 2.0),
            num(tool.diameter),
            num((removed_area * 10.0).round() / 10.0),
            num((added_area * 10.0).round() / 10.0)
        ));
    }
    if interferes {
        ctx.warnings.push(format!(
            "The insert overlaps the stock by {} mm²: it will not go in without trimming.",
            num((interference_area * 100.0).round() / 100.0)
        ));
    }
    FlatFit {
        gap_min,
        gap_max,
        interference_area,
        proud,
        removed_area,
        added_area,
        as_drawn,
        interferes,
    }
}

fn outlines(regions: &[Region]) -> Vec<Vec<Point>> {
    regions.iter().flat_map(|r| r.rings().cloned()).collect()
}

/// A flat-floored pocket with upright walls, cut with one end mill or with
/// several in order, each clearing what those before it left. The smallest
/// decides how sharp the corners can be.
fn flat_pocket(
    ctx: &mut Context,
    regions: &[Region],
    tool_ids: &[String],
    allowance: f64,
    proud: f64,
) -> Option<Cut> {
    if tool_ids.is_empty() {
        ctx.errors.push("Choose an end mill for this inlay.".into());
        return None;
    }
    let end_mills = ctx.end_mills(tool_ids)?;
    if !ctx.errors.is_empty() {
        return None;
    }
    let smallest = end_mills
        .iter()
        .map(|(tool, _)| *tool)
        .min_by(|a, b| a.diameter.total_cmp(&b.diameter))?;
    let shapes = flat_shapes(regions, smallest.diameter / 2.0, allowance);
    if shapes.pocket.is_empty() || shapes.insert.is_empty() {
        ctx.errors.push(format!(
            "\"{}\" ({} mm) is too wide to fit inside any of the selected shapes.",
            smallest.name,
            num(smallest.diameter)
        ));
        return None;
    }

    let mut number = ctx.project.machine.first_tool;
    let mut path = ctx.path();
    let (_, tools) = ctx.clear_in_order(
        &mut path,
        &shapes.pocket,
        None,
        &end_mills,
        &mut number,
        "the pocket",
        false,
    );
    let fit = flat_fit(ctx, regions, &shapes, smallest, proud);
    Some(Cut {
        tools,
        moves: path.finish(),
        pocket: shapes.pocket,
        flat_fit: Some(fit),
        cuttable: outlines(&shapes.cuttable),
        ..Cut::default()
    })
}

struct FlatInsert {
    allowance: f64,
    tabs: bool,
    pocket_depth: f64,
    thickness: f64,
    margin: f64,
    saw_gap: f64,
}

/// The insert of a flat task: the shapes, less the allowance, cut right out
/// of their own board by the smallest end mill that reaches through it.
///
/// Where that is the smallest of all, one tool does it and the inserts go
/// into the pocket the way up they were cut. Where the smaller ones are too
/// short, the inserts are cut mirrored, to go in face down, in three stages:
/// the tool that reaches cuts round them as deep as the end that goes into
/// the pocket, the smaller ones cut what it left in the corners there, as
/// they do in the pocket, and it then goes on through the board.
fn flat_insert<'a>(
    ctx: &mut Context<'a>,
    regions: &[Region],
    insert: FlatInsert,
    tool_ids: &[String],
) -> Option<Cut> {
    let project = ctx.project;
    let known = flat_end_mills(project, tool_ids);
    let cutter = insert_cutter(project, ctx.step, tool_ids, insert.thickness);
    let smallest = known
        .iter()
        .copied()
        .min_by(|a, b| a.diameter.total_cmp(&b.diameter));
    if let (Some(smallest), None) = (smallest, cutter) {
        ctx.errors.push(if known.len() == 1 {
            format!(
                "The cutting edges of \"{}\" are {} mm long, too short to cut the inserts out of a {} mm board: {} mm are needed. Add a longer end mill to the inlay.",
                smallest.name,
                smallest.flute_length.map_or_else(String::new, num),
                num(insert.thickness),
                num(ctx.depth)
            )
        } else {
            format!(
                "None of the inlay's end mills has cutting edges long enough to cut the inserts out of a {} mm board: {} mm are needed. Add a longer one to the inlay.",
                num(insert.thickness),
                num(ctx.depth)
            )
        });
        return None;
    }
    let tool_id = cutter
        .map(|t| t.id.as_str())
        .or_else(|| smallest_end_mill(project, tool_ids));
    let (tool, cutting) = ctx.tool(tool_id, ToolKind::FlatEnd, "an end mill")?;
    // The smaller end mills, in the order they are listed: they have only
    // the pocket's depth to reach.
    let mut smaller: Vec<&str> = Vec::new();
    for t in &known {
        if t.diameter < tool.diameter - 1e-9 && !smaller.contains(&t.id.as_str()) {
            smaller.push(&t.id);
        }
    }
    let through = ctx.depth;
    ctx.depth = insert.pocket_depth;
    let fitters: Option<Vec<(&Tool, CuttingSettings)>> = smaller
        .iter()
        .map(|id| ctx.tool(Some(id), ToolKind::FlatEnd, "an end mill"))
        .collect();
    ctx.depth = through;
    let fitters = fitters?;
    let staged = !fitters.is_empty();
    let smallest = fitters
        .iter()
        .map(|(t, _)| *t)
        .min_by(|a, b| a.diameter.total_cmp(&b.diameter))
        .unwrap_or(tool);

    if insert.thickness < insert.pocket_depth {
        ctx.errors.push(format!(
            "The insert board is {} mm thick but the pocket is {} mm deep, so the insert would sit below the surface.",
            num(insert.thickness),
            num(insert.pocket_depth)
        ));
    }
    let needed = tool.diameter + 1.0;
    if insert.margin < needed {
        ctx.errors.push(format!(
            "The board beyond the shapes, {} mm, is too small: \"{}\" needs {} mm around the shapes to cut them out.",
            num(insert.margin),
            tool.name,
            num((needed * 10.0).ceil() / 10.0)
        ));
    }
    if !ctx.errors.is_empty() || regions.is_empty() {
        return None;
    }
    let shapes = flat_shapes(regions, smallest.diameter / 2.0, insert.allowance);
    if shapes.insert.is_empty() || shapes.pocket.is_empty() {
        ctx.errors.push(format!(
            "\"{}\" ({} mm) is too wide to fit inside any of the selected shapes.",
            smallest.name,
            num(smallest.diameter)
        ));
        return None;
    }

    // The board is the inserts' bounding box plus the margin, with its
    // bottom-left corner at the work origin.
    let (mut x0, mut y0, mut x1, mut y1) = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    for q in shapes.insert.iter().flat_map(|r| r.outer.iter()) {
        x0 = x0.min(q[0]);
        y0 = y0.min(q[1]);
        x1 = x1.max(q[0]);
        y1 = y1.max(q[1]);
    }
    let (width, height) = (x1 - x0 + 2.0 * insert.margin, y1 - y0 + 2.0 * insert.margin);
    // Mirrored left to right where the inserts go in face down.
    let place_point = |q: Point| -> Point {
        let x = if staged {
            x1 + insert.margin - q[0]
        } else {
            q[0] - (x0 - insert.margin)
        };
        [x, q[1] - (y0 - insert.margin)]
    };
    // And back to the stock.
    let unplace_point = |q: Point| -> Point {
        let x = if staged {
            x1 + insert.margin - q[0]
        } else {
            q[0] + (x0 - insert.margin)
        };
        [x, q[1] + (y0 - insert.margin)]
    };
    let place = |ring: &Vec<Point>| -> Vec<Point> { ring.iter().map(|q| place_point(*q)).collect() };
    let placed =
        |r: &Region| Region::with_holes(place(&r.outer), r.holes.iter().map(place).collect());
    let parts: Vec<Region> = if staged {
        // One at a time, so that each stays a part of its own: the union
        // puts its rings the right way round again.
        shapes
            .insert
            .iter()
            .flat_map(|r| union(&[placed(r)]))
            .collect()
    } else {
        shapes.insert.iter().map(placed).collect()
    };

    let setup = ctx.setup();
    let number = ctx.project.machine.first_tool;
    let mut path = ctx.path();
    path.start_tool(number, cutting.rpm);
    let mut tools = vec![ProgramTool {
        number,
        tool: tool.clone(),
    }];
    let tab_thickness = setup.tab_thickness_on(insert.thickness);
    let mut params = ProfileParams {
        tool_diameter: tool.diameter,
        depth: ctx.depth,
        start: 0.0,
        stepdown: cutting.stepdown,
        feed: cutting.feed,
        plunge: cutting.plunge,
        tabs: insert.tabs.then_some(Tabs {
            // The thickness asked for, or half the board if that is less.
            height: setup.through_cut + tab_thickness,
            width: setup.tab_width,
            spacing: setup.tab_spacing,
        }),
        ramp: ctx.ramp_slope(),
        finish: setup.finish_allowance,
    };
    let too_close = |ctx: &mut Context| {
        ctx.errors.push(format!(
            "Some of the shapes are closer together than \"{}\" is wide ({} mm), so their inserts cannot be cut apart where they are drawn. Put them in separate inlays.",
            tool.name,
            num(tool.diameter)
        ));
    };
    // How deep the end that goes into the pocket is cut, and how thick that
    // leaves the tabs.
    let mut fitted = 0.0;
    let mut tabs_are = tab_thickness;
    if staged {
        // A little past the pocket's depth, so that what the wide tool leaves
        // in the corners further down stays clear of the surface. No deeper
        // than the smaller tools cut, and not into the tabs if that can be
        // helped; never less than the pocket's depth.
        let reach = fitters
            .iter()
            .filter_map(|(t, _)| t.flute_length)
            .fold(insert.thickness, f64::min);
        let room = if insert.tabs {
            insert.thickness - tab_thickness
        } else {
            insert.thickness
        };
        fitted = (insert.pocket_depth + setup.insert_fit_extra)
            .min(reach)
            .min(room)
            .max(insert.pocket_depth);
        tabs_are = tab_thickness.min(insert.thickness - fitted);

        // The wide tool first, short of the walls by the finishing
        // allowance: the smallest takes that off in its pass along them. On
        // the very track it comes back to when it goes through the board,
        // worked out as `profile` works it out, so that it comes down into
        // its own trench: where the allowance would close the way between
        // two inserts, there is none.
        let radius = tool.diameter / 2.0;
        if offset(&parts, radius).len() < parts.len() {
            too_close(ctx);
            return None;
        }
        let further = radius + setup.finish_allowance;
        let allowance = if setup.finish_allowance > 0.0
            && offset(&parts, further).len() >= parts.len()
        {
            setup.finish_allowance
        } else {
            0.0
        };
        let tracks: Vec<Vec<Region>> = parts
            .iter()
            .map(|part| offset(std::slice::from_ref(part), radius + allowance))
            .collect();
        let round = ProfileParams {
            depth: fitted,
            tabs: None,
            finish: 0.0,
            ..params.clone()
        };
        follow(&mut path, &tracks, None, &round);
        // The trench it cut, and what it could not reach of it.
        let trench = offset(&parts, allowance + tool.diameter);
        let kept = offset(
            &offset(&parts, allowance + tool.diameter / 2.0),
            -tool.diameter / 2.0,
        );
        let area: Vec<Region> = trench.iter().flat_map(|r| difference(r, &parts)).collect();
        let cut: Vec<Region> = trench.iter().flat_map(|r| difference(r, &kept)).collect();
        // The trench's outer edge is not a wall: nothing is followed there.
        let matters = offset(
            &parts,
            allowance + tool.diameter - smallest.diameter / 2.0 - 2.0 * WALL_INSET,
        );
        let mut next = number + 1;
        ctx.depth = fitted;
        let (_, more) = ctx.clear_after(
            &mut path,
            &area,
            Some(&matters),
            &fitters,
            &mut next,
            "the end of the inserts that goes into the pocket",
            false,
            cut,
        );
        ctx.depth = through;
        if !more.is_empty() {
            tools.extend(more);
            path.start_tool(number, cutting.rpm);
        }
        params.start = fitted;
    }
    // No board left under that end for tabs: the inserts come loose.
    let tabbed = insert.tabs && tabs_are > 1e-6;
    if !tabbed {
        params.tabs = None;
    }
    // Tabs put where they are wanted, on the inserts' own board.
    let places = Places::of(ctx.project, ctx.step, &ctx.step.region_ids);
    let placed = if tabbed {
        // Against the shapes as drawn, on this board: the inserts' rings lie
        // off them by the allowance.
        let drawn: Vec<Region> = regions.iter().map(placed).collect();
        places.on(&ctx.step.region_ids, place_point).cut_by(&drawn)
    } else {
        Placed::default()
    };
    let report = match profile_with(&mut path, &parts, &params, &placed) {
        Ok(report) => report,
        Err(ProfileError::PartsTooClose) => {
            too_close(ctx);
            return None;
        }
    };
    if tabbed {
        let mut said = TabsSaid::of(&places);
        said.add(&report, true);
        said.say(&mut ctx.warnings);
    } else if insert.tabs {
        // No board is left under the tabs: those put by hand do nothing.
        TabsSaid {
            idle: places.at.len(),
            ..TabsSaid::default()
        }
        .say(&mut ctx.warnings);
    }
    let left_tabs = tabs_left(&report, unplace_point);
    if let Some(step) = report.held {
        let note = held_finish(tool, setup.finish_allowance, step);
        if !ctx.notes.contains(&note) {
            ctx.notes.push(note);
        }
    }

    let fit = flat_fit(
        ctx,
        regions,
        &shapes,
        smallest,
        insert.thickness - insert.pocket_depth,
    );
    if staged {
        ctx.notes
            .push("The inserts are mirrored: glue them in face down.".into());
        ctx.notes.push(format!(
            "\"{}\" cuts the inserts out. Below the first {} mm it leaves inward corners rounded to {} mm.",
            tool.name,
            num(fitted),
            num(tool.diameter / 2.0)
        ));
    }
    let without = report.tabs.iter().filter(|n| **n == 0).count();
    if tabbed {
        // Those too small for tabs, and those left without them otherwise:
        // kept free of them, or with no room between them.
        let small = report.short.iter().filter(|s| **s).count();
        for (count, why) in [(small, "too small for tabs"), (without - small, "left without tabs")] {
            if count > 0 {
                ctx.before.push(format!(
                    "Hold {} down with tape: {} {why} and will come loose on the last pass.",
                    if count == 1 { "it" } else { "them" },
                    if parts.len() == 1 {
                        "the insert is".to_string()
                    } else {
                        format!("{count} of the {} inserts are", parts.len())
                    }
                ));
            }
        }
        if without < parts.len() || report.hole_tabs > 0 {
            let (count, width, thick) = (
                report.tabs.iter().sum::<usize>() + report.hole_tabs,
                num(setup.tab_width),
                num(tabs_are),
            );
            ctx.notes.push(tabs_note(count, &width, &thick, INSERT_TABS));
        }
    } else {
        ctx.before.push(
            "Hold the inserts down with tape: without tabs they come loose on the last pass and can be thrown by the tool.".into(),
        );
    }
    // What comes loose besides the inserts without tabs: the waste in
    // their holes.
    let rings: Vec<Vec<Point>> = parts
        .iter()
        .flat_map(|part| offset(std::slice::from_ref(part), params.tool_diameter / 2.0))
        .flat_map(|track| track.rings().cloned().collect::<Vec<_>>())
        .collect();
    let slugs = freed(
        (width, height),
        &rings,
        &[],
        params.tool_diameter / 2.0,
        &report.tabs_at,
    )
    .saturating_sub(without);
    if slugs > 0 {
        ctx.before.push(format!(
            "Hold the waste in the inserts' holes down with tape: {} cut round without a tab and will come loose on the last pass.",
            if slugs == 1 {
                "one piece is".to_string()
            } else {
                format!("{slugs} pieces are")
            }
        ));
    }
    ctx.before.push(format!(
        "Put a spoilboard under the insert board: the cut goes {} mm past its bottom.",
        num(setup.through_cut)
    ));
    Some(Cut {
        tools,
        moves: path.finish(),
        pocket: parts,
        board: Some((width, height)),
        // Worked out from the shapes and the margin: a board the user cuts
        // may well be larger.
        size_given: true,
        frame: staged.then_some(PlugFrame {
            mirror_x: x1 + insert.margin,
            offset_y: y0 - insert.margin,
        }),
        origin: (!staged).then_some([x0 - insert.margin, y0 - insert.margin]),
        flat_fit: Some(fit),
        cuttable: outlines(&shapes.cuttable),
        through: setup.through_cut,
        tabs: left_tabs,
        ..Cut::default()
    })
}

/// The insert of a flat inlay as one plug: the shapes, less the allowance,
/// left standing on a shared backer in a blank that is otherwise cut down to
/// a flat floor. Mirrored, because it is glued in face down; the backer then
/// ends up `saw_gap` above the stock and is sawn or planed off.
fn flat_backer(
    ctx: &mut Context,
    regions: &[Region],
    insert: FlatInsert,
    tool_ids: &[String],
    cut_out: bool,
) -> Option<Cut> {
    if tool_ids.is_empty() {
        ctx.errors.push("Choose an end mill for this inlay.".into());
        return None;
    }
    let end_mills = ctx.end_mills(tool_ids)?;
    let smallest = end_mills
        .iter()
        .map(|(tool, _)| *tool)
        .min_by(|a, b| a.diameter.total_cmp(&b.diameter))?;
    let largest = end_mills
        .iter()
        .map(|(tool, _)| tool.diameter)
        .fold(0.0, f64::max);
    let needed = largest + 1.0;
    if insert.margin < needed {
        ctx.errors.push(format!(
            "The blank beyond the shapes, {} mm, is too small: the tools need {} mm around the shapes.",
            num(insert.margin),
            num((needed * 10.0).ceil() / 10.0)
        ));
    }
    if !ctx.errors.is_empty() || regions.is_empty() {
        return None;
    }
    let shapes = flat_shapes(regions, smallest.diameter / 2.0, insert.allowance);
    if shapes.insert.is_empty() || shapes.pocket.is_empty() {
        ctx.errors.push(format!(
            "\"{}\" ({} mm) is too wide to fit inside any of the selected shapes.",
            smallest.name,
            num(smallest.diameter)
        ));
        return None;
    }

    // The blank is the inserts' bounding box plus the margin, mirrored left
    // to right because the plug goes in face down.
    let (mut x0, mut y0, mut x1, mut y1) = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    for q in shapes.insert.iter().flat_map(|r| r.outer.iter()) {
        x0 = x0.min(q[0]);
        y0 = y0.min(q[1]);
        x1 = x1.max(q[0]);
        y1 = y1.max(q[1]);
    }
    let (width, height) = (x1 - x0 + 2.0 * insert.margin, y1 - y0 + 2.0 * insert.margin);
    let place = |ring: &Vec<Point>| -> Vec<Point> {
        ring.iter()
            .map(|q| [x1 + insert.margin - q[0], q[1] - (y0 - insert.margin)])
            .collect()
    };
    // The union also puts the rings the right way round again.
    let standing = union(
        &shapes
            .insert
            .iter()
            .map(|r| Region::with_holes(place(&r.outer), r.holes.iter().map(place).collect()))
            .collect::<Vec<_>>(),
    );
    let blank = Region::new(vec![
        [0.0, 0.0],
        [width, 0.0],
        [width, height],
        [0.0, height],
    ]);
    // The blank's edge is not a wall: the tools run over it, so that no
    // corner of the blank is left standing as high as the inserts. Further
    // still on a plug that is cut out of a larger board, where needed.
    let overrun = if cut_out {
        let overrun = edge_overrun(largest, insert.margin);
        // As far as the cut that frees the plug is wide, where that is no
        // more than a tool's width: the floor then takes in the whole of that
        // cut, which has only the backer left to go through.
        match cut_out_diameter(ctx, insert.thickness, tool_ids) {
            Some(width) if width > overrun && width <= largest => width,
            _ => overrun,
        }
    } else {
        largest / 2.0
    };
    let reach = offset(std::slice::from_ref(&blank), overrun);
    let floor: Vec<Region> = reach
        .iter()
        .flat_map(|r| difference(r, &standing))
        .collect();

    let mut number = ctx.project.machine.first_tool;
    let mut path = ctx.path();
    let (cleared, tools) = ctx.clear_in_order(
        &mut path,
        &floor,
        Some(std::slice::from_ref(&blank)),
        &end_mills,
        &mut number,
        "the plug's floor",
        false,
    );
    // Material left standing between two inserts would keep the plug out.
    let left: f64 = open(
        &difference(&blank, &standing)
            .iter()
            .flat_map(|r| difference(r, &cleared))
            .collect::<Vec<_>>(),
        0.05,
    )
    .iter()
    .map(|r| r.area())
    .sum();
    if left > 0.5 {
        ctx.errors.push(format!(
            "Some of the shapes are closer together than \"{}\" is wide ({} mm), so the material between their inserts cannot be removed. Put them in separate inlays or use a smaller end mill.",
            smallest.name,
            num(smallest.diameter)
        ));
        return None;
    }

    let fit = flat_fit(ctx, regions, &shapes, smallest, insert.saw_gap);
    ctx.notes.push(format!(
        "The plug is mirrored: glue it in face down, then saw or plane off the backer, {} mm above the surface.",
        num(insert.saw_gap)
    ));
    if !cut_out {
        ctx.before.push(format!(
            "Keep clamps and stops {} mm clear of the plug blank's edges, and use a blank of {} × {} mm or trim it to that afterwards.",
            num((largest / 2.0 * 10.0).ceil() / 10.0),
            num((width * 100.0).round() / 100.0),
            num((height * 100.0).round() / 100.0)
        ));
    }
    Some(Cut {
        size_given: !cut_out,
        tools,
        moves: path.finish(),
        pocket: standing,
        board: Some((width, height)),
        frame: Some(PlugFrame {
            mirror_x: x1 + insert.margin,
            offset_y: y0 - insert.margin,
        }),
        flat_fit: Some(fit),
        cuttable: outlines(&shapes.cuttable),
        overrun: if cut_out { overrun } else { 0.0 },
        floor: Some((cleared, ctx.depth)),
        ..Cut::default()
    })
}

/// Material thinner than twice this in the way of the cut that frees a plug is
/// the rounding of curves, not material, mm.
const CUT_OUT_SLIVER: f64 = 0.02;

/// What a file's tabs do, one way for one tab and another for more: what
/// they do, and what is done with them after.
type TabsSaying = ([&'static str; 2], &'static str);
const CONTOUR_TABS: TabsSaying = (["is left across the cut", "are left across the cut"], "trim the edge afterwards");
const INSERT_TABS: TabsSaying = (
    ["holds the insert to its board", "hold the inserts to their board"],
    "sand the edge flush before fitting",
);
const PLUG_TABS: TabsSaying = (["holds the plug to its board", "hold the plug to its board"], "trim the edge before use");

/// The note of a file's tabs: how many, how wide and how thick.
fn tabs_note(count: usize, width: &str, thick: &str, (does, then): TabsSaying) -> String {
    if count == 1 {
        format!("1 tab {width} mm wide and {thick} mm thick {}. Cut it and {then}.", does[0])
    } else {
        format!("{count} tabs {width} mm wide and {thick} mm thick {}. Cut them and {then}.", does[1])
    }
}

/// Takes a finished plug, whose blank so far was the whole board, and cuts it
/// out of a larger board as one piece: the board grows by a border all round,
/// everything moves over by that border, and the largest end mill that is
/// long enough goes round the blank's edge until it is through.
fn cut_piece_out(
    ctx: &mut Context,
    mut cut: Cut,
    thickness: f64,
    tabs: bool,
    tool_ids: &[String],
) -> Option<Cut> {
    let (width, height) = cut.board?;
    let setup = ctx.setup();
    let depth = thickness + setup.through_cut;
    let tool: &Tool = if let Some(id) = ctx.step.cut_out_tool_id.as_deref() {
        // The tool chosen for the cut-out, whatever else it does.
        let tool = checked_tool(
            ctx.project,
            &ctx.step.task,
            Some(id),
            ToolKind::FlatEnd,
            "an end mill to cut the plug out",
            &mut ctx.errors,
        )?;
        if let Some(flutes) = tool.flute_length.filter(|flutes| *flutes < depth) {
            ctx.errors.push(format!(
                "The cutting edges of \"{}\" are {} mm long, too short to cut the plug out of a {} mm board: {} mm are needed.",
                tool.name,
                num(flutes),
                num(thickness),
                num(depth)
            ));
            return None;
        }
        tool
    } else {
        // The largest of the inlay's end mills that reaches through the board.
        let mut candidates: Vec<&Tool> = tool_ids
            .iter()
            .filter_map(|id| {
                ctx.project
                    .tools
                    .iter()
                    .find(|t| &t.id == id && t.kind == ToolKind::FlatEnd)
            })
            .collect();
        candidates.sort_by(|a, b| b.diameter.total_cmp(&a.diameter));
        if candidates.is_empty() {
            ctx.errors.push(
                "Cutting the plug out of its board needs an end mill. Choose one for the cut-out."
                    .into(),
            );
            return None;
        }
        let Some(tool) = candidates
            .iter()
            .find(|t| t.flute_length.is_none_or(|flutes| flutes >= depth))
        else {
            ctx.errors.push(format!(
                "None of the chosen end mills has cutting edges long enough to cut the plug out of a {} mm board: {} mm are needed. Choose a longer one for the cut-out.",
                num(thickness),
                num(depth)
            ));
            return None;
        };
        tool
    };
    let Some(cutting) = tool.cutting_for(ctx.material) else {
        ctx.errors.push(format!(
            "\"{}\" has no cutting settings for {}. Add them in the tool list.",
            tool.name,
            material_name(ctx.material)
        ));
        return None;
    };
    if cutting.rpm > ctx.machine.max_rpm {
        ctx.errors.push(format!(
            "\"{}\" is set to {} rpm, but the {} spindle tops out at {} rpm.",
            tool.name, cutting.rpm, ctx.machine.name, ctx.machine.max_rpm
        ));
        return None;
    }
    if tool.flute_length.is_none() {
        let note = format!(
            "The flute length of \"{}\" is unknown, so the depth could not be checked against it.",
            tool.name
        );
        if !ctx.warnings.contains(&note) {
            ctx.warnings.push(note);
        }
    }

    // A whole number of millimetres, so the plug keeps its place on the
    // simulation's grid and its fit reads the same cut out or not.
    // The border starts beyond the widest thing cut outside the plug.
    let border = (tool.diameter.max(cut.overrun) + setup.cut_out_border).ceil();
    let shift = |q: &mut [f64]| {
        q[0] += border;
        q[1] += border;
    };
    for m in &mut cut.moves {
        match m {
            Move::RapidXy { to } => shift(to),
            Move::Rapid { to } | Move::Feed { to, .. } => shift(to),
            Move::Arc { to, center, .. } => {
                shift(to);
                shift(center);
            }
            Move::ToolChange { .. }
            | Move::SpindleOn { .. }
            | Move::SpindleOff
            | Move::Dwell { .. }
            | Move::Comment { .. } => {}
        }
    }
    for region in &mut cut.pocket {
        for q in region
            .outer
            .iter_mut()
            .chain(region.holes.iter_mut().flatten())
        {
            shift(q);
        }
    }
    if let Some(frame) = &mut cut.frame {
        frame.mirror_x += border;
        frame.offset_y -= border;
    }

    // The same tool keeps its number if it was used before.
    let number = match cut.tools.iter().find(|t| t.tool.same_bit(tool)) {
        Some(used) => used.number,
        None => {
            let number = cut
                .tools
                .iter()
                .map(|t| t.number)
                .max()
                .map_or(ctx.project.machine.first_tool, |n| n + 1);
            cut.tools.push(ProgramTool {
                number,
                tool: (*tool).clone(),
            });
            number
        }
    };
    let piece = Region::new(vec![
        [border, border],
        [border + width, border],
        [border + width, border + height],
        [border, border + height],
    ]);
    // Where the end mills cut a floor round the plug that takes in the whole
    // width of this cut, it starts on that floor: the material above is gone.
    let start = cut
        .floor
        .as_ref()
        .filter(|(_, floor)| *floor < depth - 1e-9)
        .and_then(|(cleared, floor)| {
            let blank = Region::new(vec![
                [0.0, 0.0],
                [width, 0.0],
                [width, height],
                [0.0, height],
            ]);
            let standing: Vec<Region> = offset(std::slice::from_ref(&blank), tool.diameter)
                .iter()
                .flat_map(|r| difference(r, std::slice::from_ref(&blank)))
                .flat_map(|r| difference(&r, cleared))
                .collect();
            open(&standing, CUT_OUT_SLIVER).is_empty().then_some(*floor)
        })
        .unwrap_or(0.0);
    // A tab is no thicker than the material the floor left under it.
    let tab_height = setup
        .tab_thickness_on(thickness)
        .min((thickness - start).max(0.0));
    let mut path = ctx.path();
    path.start_tool(number, cutting.rpm);
    let report = profile(
        &mut path,
        std::slice::from_ref(&piece),
        &ProfileParams {
            tool_diameter: tool.diameter,
            depth,
            start,
            stepdown: cutting.stepdown,
            feed: cutting.feed,
            plunge: cutting.plunge,
            tabs: tabs.then_some(Tabs {
                height: setup.through_cut + tab_height,
                width: setup.tab_width,
                spacing: setup.tab_spacing,
            }),
            ramp: ctx.ramp_slope(),
            finish: 0.0,
        },
    )
    .ok()?;
    cut.moves.extend(path.finish());

    let (board_width, board_height) = (width + 2.0 * border, height + 2.0 * border);
    let round = |v: f64| num((v * 100.0).round() / 100.0);
    ctx.before.push(format!(
        "Use a board of at least {} × {} mm, {} mm more than the plug on every side: the plug is cut out of it last, with \"{}\".",
        round(board_width),
        round(board_height),
        round(border),
        tool.name
    ));
    if tabs {
        let (count, width, thick) = (
            report.tabs.iter().sum::<usize>(),
            num(setup.tab_width),
            num((tab_height * 100.0).round() / 100.0),
        );
        ctx.notes.push(tabs_note(count, &width, &thick, PLUG_TABS));
        let asked = setup.tab_thickness_on(thickness);
        if tab_height < asked - 1e-9 {
            ctx.before.push(format!(
                "Hold the plug down with tape as well: its tabs are {} mm thick, not {} mm, because the floor round the plug is cut {} mm into a {} mm board. A thicker board gives thicker tabs.",
                num((tab_height * 100.0).round() / 100.0),
                num(asked),
                num(start),
                num(thickness)
            ));
        }
    } else {
        ctx.before.push("Hold the plug down with tape: without tabs it comes loose on the last pass and can be thrown by the tool.".into());
    }
    ctx.before.push(format!(
        "Put a spoilboard under the board: the cut goes {} mm past its bottom.",
        num(setup.through_cut)
    ));
    cut.board = Some((board_width, board_height));
    cut.size_given = true;
    cut.through = setup.through_cut;
    cut.piece = Some([border, border, border + width, border + height]);
    cut.cut_width = Some(tool.diameter);
    Some(cut)
}

/// Half angle in radians and tip flat radius in mm of a V-bit.
/// A V-carve inlay's finer points, or the usual ones for anything else.
fn vcarve_tuning(task: &Task) -> VcarveTuning {
    match task {
        Task::Vcarve { tuning, .. } => *tuning,
        _ => VcarveTuning::default(),
    }
}

fn vbit_shape(vbit: &Tool) -> (f64, f64) {
    (
        (vbit.tip_angle.unwrap_or(90.0) / 2.0).to_radians(),
        vbit.tip_diameter.unwrap_or(0.0) / 2.0,
    )
}

/// The tools of a V-carve step, checked, and how the V-bit is to be run.
struct VcarveSetup<'a> {
    vbit: &'a Tool,
    vbit_rpm: u32,
    end_mills: Vec<(&'a Tool, CuttingSettings)>,
    params: VcarveParams,
}

/// Looks up and checks the tools of a V-carve step. `flat_depth` is how far the
/// floor is below the level where the outline is met; `ctx.depth` is how far
/// it is below the surface.
fn vcarve_setup<'a>(
    ctx: &mut Context<'a>,
    flat_depth: f64,
    end_mill_ids: &[String],
    vbit_id: Option<&str>,
) -> Option<VcarveSetup<'a>> {
    let vbit = ctx.tool(vbit_id, ToolKind::VBit, "a V-bit");
    let end_mills = ctx.end_mills(end_mill_ids);
    let (vbit, vcutting) = vbit?;
    let end_mills = end_mills?;
    if !ctx.errors.is_empty() {
        return None;
    }

    // On a flat floor only the bit's tip cuts, so passes further apart than
    // this leave ridges higher than the inlay allows whatever the tool's own
    // stepover says (tool libraries often give a share of the body diameter).
    let (half_angle, tip_radius) = vbit_shape(vbit);
    let floor_ridge = vcarve_tuning(&ctx.step.task).floor_ridge;
    let floor_stepover = 2.0 * tip_radius + 2.0 * floor_ridge * half_angle.tan();
    if vcutting.stepover > floor_stepover + 0.005 {
        ctx.notes.push(format!(
            "On the flat floor \"{}\" takes passes {} mm apart, not the {} mm of its cutting settings, to keep the ridges between them to {} mm.",
            vbit.name,
            num((floor_stepover * 100.0).round() / 100.0),
            num(vcutting.stepover),
            num(floor_ridge)
        ));
    }
    let params = VcarveParams {
        half_angle,
        tip_radius,
        depth: flat_depth,
        stepdown: vcutting.stepdown,
        stepover: vcutting.stepover.min(floor_stepover),
        feed: vcutting.feed,
        plunge: vcutting.plunge,
    };
    let reach = params.radius_at(ctx.depth);
    if reach > vbit.diameter / 2.0 + 1e-9 {
        ctx.errors.push(format!(
            "At {} mm deep \"{}\" would have to be {} mm wide, but it is {} mm. Use a wider V-bit or a shallower cut.",
            num(ctx.depth),
            vbit.name,
            num(reach * 2.0),
            num(vbit.diameter)
        ));
        return None;
    }
    Some(VcarveSetup {
        vbit,
        vbit_rpm: vcutting.rpm,
        end_mills,
        params,
    })
}

/// Clears `floor` with the end mills that are chosen, in order, then loads
/// the V-bit. Returns the floor the end mills cut and the tools used so far;
/// the V-bit is the last of them.
fn clear_floor_then_load_vbit(
    ctx: &mut Context,
    setup: &VcarveSetup,
    path: &mut PathBuilder,
    floor: &[Region],
    matters: Option<&[Region]>,
    whose: &str,
) -> (Vec<Region>, Vec<ProgramTool>) {
    let mut number = ctx.project.machine.first_tool;
    let (cleared, mut tools) = ctx.clear_in_order(
        path,
        floor,
        matters,
        &setup.end_mills,
        &mut number,
        &format!("the {whose} flat floor"),
        true,
    );
    if !floor.is_empty() && tools.is_empty() {
        ctx.notes.push(if setup.end_mills.is_empty() {
            format!("No end mill is chosen, so the V-bit clears the {whose} flat floor on its own, which takes much longer.")
        } else {
            format!("The V-bit clears the {whose} flat floor on its own, which takes much longer.")
        });
    }
    path.start_tool(number, setup.vbit_rpm);
    tools.push(ProgramTool {
        number,
        tool: setup.vbit.clone(),
    });
    (cleared, tools)
}

/// Tells why a shape could not be carved. `to_drawing` takes a place in the
/// part's own board to the drawing.
fn carving_failed(ctx: &mut Context, e: VcarveError, to_drawing: impl Fn(Point) -> Point) {
    ctx.errors.push(carving_error(&e, to_drawing));
}

fn carving_error(e: &VcarveError, to_drawing: impl Fn(Point) -> Point) -> String {
    // To the hundredth, and never "-0".
    let place = |v: f64| num((v * 100.0).round() / 100.0 + 0.0);
    match e {
        VcarveError::Crossing(at) => {
            let [x, y] = to_drawing(*at);
            format!(
                "A shape's outlines cross near X {} Y {} mm, by more than rounding to a thousandth of a millimetre can account for, so that it cannot be carved. Redraw it there so that they do not.",
                place(x),
                place(y)
            )
        }
        VcarveError::Unsure(at) => {
            let [x, y] = to_drawing(*at);
            format!(
                "The middle line of a shape near X {} Y {} mm could not be worked out reliably, so it is not carved: its outline has very fine detail close together there. Simplify the outline there.",
                place(x),
                place(y)
            )
        }
        VcarveError::Geometry(_) => {
            "A shape could not be carved: its outline may cross itself or be too small to work out."
                .to_string()
        }
    }
}

/// A V-carved pocket: an end mill (when one is chosen and fits) clears the
/// flat floor, then the V-bit cuts the sloped walls, the corners and whatever
/// floor is left.
fn vcarve_pocket(
    ctx: &mut Context,
    regions: &[Region],
    end_mill_ids: &[String],
    vbit_id: Option<&str>,
) -> Option<Cut> {
    let setup = vcarve_setup(ctx, ctx.depth, end_mill_ids, vbit_id)?;
    let floor = setup.params.floor(regions);
    let mut path = ctx.path();
    let (cleared, tools) =
        clear_floor_then_load_vbit(ctx, &setup, &mut path, &floor, None, "pocket's");
    if let Err(e) = vcarve(&mut path, regions, &cleared, &setup.params) {
        carving_failed(ctx, e, |q| q);
        return None;
    }
    Some(Cut {
        tools,
        moves: path.finish(),
        pocket: regions.to_vec(),
        board: None,
        ..Cut::default()
    })
}

struct PlugShape {
    engagement: f64,
    /// Space the pocket leaves under the plug.
    glue_gap: f64,
    /// Cut the tips of narrow ridges back by the glue gap.
    relief: bool,
    /// How far below the finished face a relief cut stays.
    relief_keep: f64,
    saw_gap: f64,
    margin: f64,
    /// The plug will be cut out of a larger board afterwards.
    cut_out: bool,
}

/// The plug of a V-carve task: the shapes mirrored, left standing in a blank
/// that is otherwise cut down to a flat floor. Turned over, the shapes go
/// `engagement` deep into the pocket and the floor ends up `saw_gap` above
/// the stock.
fn vcarve_plug_cut(
    ctx: &mut Context,
    regions: &[Region],
    plug: PlugShape,
    end_mill_ids: &[String],
    vbit_id: Option<&str>,
) -> Option<Cut> {
    let setup = vcarve_setup(ctx, plug.saw_gap, end_mill_ids, vbit_id)?;
    let p = &setup.params;
    if regions.is_empty() {
        return None;
    }

    // The bit runs this far outside the shapes at floor depth.
    let needed = p.radius_at(plug.saw_gap) + 0.5;
    if plug.margin < needed {
        ctx.errors.push(format!(
            "The blank beyond the shapes, {} mm, is too small: the V-bit needs {} mm around the shapes.",
            num(plug.margin),
            num((needed * 10.0).ceil() / 10.0)
        ));
        return None;
    }

    // The blank is the shapes' bounding box plus the margin. Mirrored left to
    // right, because the plug goes in face down.
    let (mut x0, mut y0, mut x1, mut y1) = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    for q in regions.iter().flat_map(|r| r.outer.iter()) {
        x0 = x0.min(q[0]);
        y0 = y0.min(q[1]);
        x1 = x1.max(q[0]);
        y1 = y1.max(q[1]);
    }
    let (width, height) = (x1 - x0 + 2.0 * plug.margin, y1 - y0 + 2.0 * plug.margin);
    let place = |ring: &Vec<Point>| -> Vec<Point> {
        ring.iter()
            .map(|q| [x1 + plug.margin - q[0], q[1] - (y0 - plug.margin)])
            .collect()
    };
    // The union also puts the rings the right way round again.
    let shapes = union(
        &regions
            .iter()
            .map(|r| Region::with_holes(place(&r.outer), r.holes.iter().map(place).collect()))
            .collect::<Vec<_>>(),
    );
    let blank = Region::new(vec![
        [0.0, 0.0],
        [width, 0.0],
        [width, height],
        [0.0, height],
    ]);
    let frame = PlugFrame {
        mirror_x: x1 + plug.margin,
        offset_y: y0 - plug.margin,
    };
    // A place in the blank, told on the drawing.
    let to_drawing = |q: Point| frame.to_base(q);

    // On a plug cut out of a larger board, the end mills clear out over its
    // edge: see `edge_overrun`.
    let largest = setup
        .end_mills
        .iter()
        .map(|(tool, _)| tool.diameter)
        .fold(0.0, f64::max);
    let overrun = if plug.cut_out && largest > 0.0 {
        edge_overrun(largest, plug.margin - plug.saw_gap * p.tan())
    } else {
        0.0
    };
    let ground = if overrun > 0.0 {
        offset(std::slice::from_ref(&blank), overrun)
    } else {
        vec![blank.clone()]
    };
    let standing = offset(&shapes, plug.saw_gap * p.tan());
    let floor: Vec<Region> = ground
        .iter()
        .flat_map(|r| difference(r, &standing))
        .collect();
    let mut path = ctx.path();
    let (cleared, tools) = clear_floor_then_load_vbit(
        ctx,
        &setup,
        &mut path,
        &floor,
        (overrun > 0.0).then_some(std::slice::from_ref(&blank)),
        "plug's",
    );
    if let Err(e) = vcarve_plug(&mut path, &shapes, &blank, &cleared, plug.engagement, p) {
        carving_failed(ctx, e, to_drawing);
        return None;
    }
    if plug.relief {
        match plug_relief(
            &mut path,
            &shapes,
            plug.engagement,
            plug.glue_gap,
            plug.relief_keep,
            p,
        ) {
            Ok(length) if length >= 0.5 => ctx.notes.push(format!(
                "The plug's narrow ridges and corner edges are cut back along {} mm, by up to {} mm, to leave room for glue.",
                num(length.round()),
                num(((plug.glue_gap + p.tip_radius / p.tan()) * 100.0).round() / 100.0)
            )),
            Ok(_) => {}
            Err(e) => {
                carving_failed(ctx, e, to_drawing);
                return None;
            }
        }
    }
    if !plug.cut_out {
        ctx.before.push(format!(
            "Keep clamps and stops {} mm clear of the plug blank's edges, and use a blank of {} × {} mm or trim it to that afterwards.",
            num((p.radius_at(ctx.depth) * 10.0).ceil() / 10.0),
            num((width * 100.0).round() / 100.0),
            num((height * 100.0).round() / 100.0)
        ));
    }
    Some(Cut {
        size_given: !plug.cut_out,
        tools,
        moves: path.finish(),
        pocket: shapes,
        board: Some((width, height)),
        frame: Some(frame),
        overrun,
        ..Cut::default()
    })
}

/// What a pocket that clears only what is left says when the stock at its
/// place in the list is not given to the build.
pub const REST_NOT_KNOWN: &str =
    "The stock as it stands at this step's place in the list is not known here, so the whole of its shapes is cleared.";

/// What it says of the material it does not see, where an earlier step cut: what
/// is thinner than two cells of the stock's grid of `cell` mm.
pub fn rest_thin(cell: f64) -> String {
    format!(
        "Material thinner than {} mm along a wall an earlier step cut is not seen, and is left.",
        num(2.0 * cell)
    )
}

/// What it says when an earlier step took everything already, on a grid of
/// `cell` mm.
pub fn rest_nothing_left(cell: f64) -> String {
    format!(
        "Nothing of its shapes is left to clear when the list gets here, so it cuts nothing. {}",
        rest_thin(cell)
    )
}

/// A plain pocket: the shapes cleared to a flat floor with one end mill, or
/// with several in order. Inside corners are left rounded to the smallest.
/// Band by band, each from its start to its depth: the shallowest first,
/// those right through the stock last.
///
/// One that clears only what is left, given the stock as it stands at its
/// place in the list, sends the tools only where material stands above each
/// band's floor (see [`crate::ops::rest`]), as a smaller tool goes only where
/// a larger one of the same pocket did not, and starts each band no higher
/// than the highest material over it. Where an earlier step cut some of it to
/// the floor, the walls are not finished: that step finished its own, and
/// what is left is cleared to the walls.
fn plain_pocket(ctx: &mut Context, bands: &[Band], tool_ids: &[String]) -> Option<Cut> {
    if tool_ids.is_empty() {
        ctx.errors
            .push("Choose an end mill for this pocket.".into());
        return None;
    }
    let tied = ctx.step.from_model.is_some();
    let end_mills = if tied || ctx.stock.is_some() {
        held_to_their_levels(ctx, bands, tool_ids)?
    } else {
        ctx.end_mills(tool_ids)?
    };
    let regions: Vec<Region> = bands.iter().flat_map(|b| b.regions.iter().cloned()).collect();
    if !ctx.errors.is_empty() || regions.is_empty() {
        return None;
    }
    let thickness = ctx.project.base.thickness;
    for band in bands {
        let start = band.start;
        if start >= band.depth {
            ctx.errors.push(format!(
                "The pocket starts {} mm deep, but its floor is only {} mm deep. Start it higher.",
                num(start),
                num(band.depth)
            ));
            return None;
        }
        if start >= thickness {
            ctx.errors.push(format!(
                "The pocket starts {} mm deep, but the stock is only {} mm thick. Start it higher.",
                num(start),
                num(thickness)
            ));
            return None;
        }
    }
    let deepest = bands
        .iter()
        .map(|b| b.depth)
        .fold(f64::NEG_INFINITY, f64::max);
    // As deep as the stock or deeper, the pocket's shapes come out as holes.
    let past = (deepest - thickness).max(0.0);
    if deepest >= thickness {
        ctx.notes.push(if tied {
            let names = LevelNames::of(ctx.project, ctx.step);
            let through: Vec<Named> = bands.iter().filter(|b| b.depth >= thickness).flat_map(Band::named).collect();
            // Those with a depth typed are cut through as typed, whatever
            // the part has: so is a part's outline, by its levels alone.
            let tie = ctx.step.from_model.as_ref();
            let (typed, own): (Vec<Named>, Vec<Named>) =
                through.into_iter().partition(|(id, _)| tie.is_some_and(|tie| tie.depths.contains_key(id) || tie.level_cuts.contains_key(id)));
            let said = |its: &[Named], why: &str| {
                format!(
                    "{} cut right through the stock, {why}.",
                    crate::heights::capital(&names.named(its, "is", "are")),
                )
            };
            match (own.is_empty(), typed.is_empty()) {
                (_, true) => said(
                    &own,
                    if own.len() == 1 { "as it goes through the part" } else { "as they go through the part" },
                ),
                (true, false) => said(&typed, "to the depth typed"),
                (false, false) => format!(
                    "{} {}",
                    said(&own, if own.len() == 1 { "as it goes through the part" } else { "as they go through the part" }),
                    said(&typed, "to the depth typed")
                ),
            }
        } else {
            format!(
                "The pocket is {} mm deep and the stock {} mm thick, so its shapes are cut right through as holes.",
                num(deepest),
                num(thickness)
            )
        });
        ctx.before.push(if past > 0.0 {
            format!(
                "Put a spoilboard under the stock: the pocket goes {} mm past its bottom.",
                num(past)
            )
        } else {
            "Put a spoilboard under the stock: the pocket goes down to its bottom.".into()
        });
    }
    let smallest = end_mills
        .iter()
        .map(|(tool, _)| *tool)
        .min_by(|a, b| a.diameter.total_cmp(&b.diameter))?;
    if offset(&regions, -smallest.diameter / 2.0).is_empty() {
        ctx.errors.push(format!(
            "\"{}\" ({} mm) is too wide to fit inside any of the selected shapes.",
            smallest.name,
            num(smallest.diameter)
        ));
        return None;
    }
    // Of a model's shapes, each that no tool of the step fits in.
    let names = LevelNames::of(ctx.project, ctx.step);
    for (shape, part, within) in bands.iter().flat_map(|b| &b.parts) {
        if offset(part, -smallest.diameter / 2.0).is_empty() {
            let warning = match within {
                Some((_, key)) if names.called(*shape, key).is_some() => format!(
                    "No end mill of the step fits in {}, so it is not cut: the smallest, \"{}\", is {} mm wide.",
                    names.with_its_depth(*shape, key, 0.0),
                    smallest.name,
                    num(smallest.diameter)
                ),
                Some((depth, _)) => format!(
                    "No end mill of the step fits in an area of shape {shape}, the part's outline, {} mm deep, so it is not cut: the smallest, \"{}\", is {} mm wide.",
                    num(*depth),
                    smallest.name,
                    num(smallest.diameter)
                ),
                None => format!(
                    "No end mill of the step fits in shape {shape}, so it is not cut: the smallest, \"{}\", is {} mm wide.",
                    smallest.name,
                    num(smallest.diameter)
                ),
            };
            if !ctx.warnings.contains(&warning) {
                ctx.warnings.push(warning);
            }
        }
    }
    // The smallest goes last into the corners.
    open_edges_warning(ctx, bands, smallest, &vec![smallest.diameter / 2.0; bands.len()]);

    // Only what is left: of each band, what an earlier step cut down to its
    // floor already, and from how deep material stands.
    let rest = matches!(ctx.step.task, Task::Pocket { rest: true, .. });
    let mut owned: Vec<Band> = bands.to_vec();
    let mut already: Vec<Vec<Region>> = vec![Vec::new(); bands.len()];
    let mut finish_near: Vec<Option<Vec<Region>>> = vec![None; bands.len()];
    // Of each band started lower down, where its tools go and how deep.
    let mut raised: Vec<(Vec<Region>, f64)> = Vec::new();
    if rest {
        match ctx.stock {
            None => ctx.warnings.push(REST_NOT_KNOWN.into()),
            Some(OnStock { map: stock, .. }) => {
                let mut nothing_left = true;
                // Where a tool of it roughs, it leaves the allowance on the
                // walls, which the finishing pass then takes: within the
                // widest tool's width of the material left. Elsewhere an earlier
                // step cut the walls, and they are not gone over again.
                let widest = end_mills.iter().map(|(t, _)| t.diameter).fold(0.0, f64::max);
                for ((band, already), near) in owned.iter_mut().zip(&mut already).zip(&mut finish_near) {
                    let found = crate::ops::rest::left_over(stock, &band.regions, band.depth);
                    if found.left.is_empty() {
                        *already = band.regions.clone();
                        *near = Some(Vec::new());
                        continue;
                    }
                    nothing_left = false;
                    // The passes above the highest material left would go
                    // through air: it starts on that material. Of the material any
                    // tool of it can reach: the smallest reaches wherever
                    // the others do, and what stands in corners no tool
                    // reaches is never cut.
                    let reach = open(&band.regions, smallest.diameter / 2.0);
                    if !found.gone.is_empty() {
                        // Of the material left, what a tool of it reaches by more
                        // than the grid's rounding: not what stands in
                        // corners no tool of it gets into.
                        let reached: Vec<Region> = offset(&reach, -2.0 * stock.cell)
                            .iter()
                            .flat_map(|r| intersection(r, &found.left))
                            .collect();
                        *near = Some(offset(&reached, widest + FINISH_NEAR_MARGIN));
                    }
                    if let Some(top) = crate::ops::rest::highest(stock, &reach) {
                        // Never on the floor itself: what is left there
                        // stands where no tool reaches.
                        let below = ((-top * 100.0).floor() / 100.0).min(band.depth - 0.05);
                        if below > band.start {
                            band.start = below;
                            raised.push((reach.clone(), below));
                        }
                    }
                    *already = found.gone;
                }
                if nothing_left {
                    ctx.warnings.push(rest_nothing_left(stock.cell));
                } else if already.iter().any(|a| !a.is_empty()) {
                    ctx.notes.push(rest_thin(stock.cell));
                }
            }
        }
    }
    let given = bands;
    let bands: &[Band] = &owned;

    let mut number = ctx.project.machine.first_tool;
    let mut path = ctx.path();
    let levels = bands
        .iter()
        .zip(&already)
        .zip(finish_near)
        .map(|((band, already), finish_near)| Level {
            area: &band.regions,
            matters: None,
            already: already.clone(),
            start: band.start,
            depth: band.depth,
            finish_near,
        })
        .collect();
    let (cleared, tools) = ctx.clear_levels(
        &mut path,
        levels,
        &end_mills,
        &mut number,
        "the pocket",
        false,
    );
    let wanted: f64 = bands.iter().map(|b| total_area(&b.regions)).sum();
    let left = wanted - cleared.iter().map(|c| total_area(c)).sum::<f64>();
    let through: Vec<Region> = bands
        .iter()
        .zip(&cleared)
        .filter(|(band, _)| band.depth >= thickness)
        .flat_map(|(_, cleared)| cleared.iter().cloned())
        .collect();
    let cleared: Vec<Region> = cleared.concat();
    if left > 0.002 * wanted && left > 0.05 {
        ctx.warnings.push(format!(
            "{} mm² of the shapes is not cut: \"{}\" rounds inside corners to its {} mm radius and cannot enter anything narrower than {} mm. What is cut is dashed on the drawing.",
            num((left * 10.0).round() / 10.0),
            smallest.name,
            num(smallest.diameter / 2.0),
            num(smallest.diameter)
        ));
    }
    if deepest >= thickness && cuts_loose(ctx.project, &through) {
        ctx.before.push("Hold what the pocket cuts loose down with tape: cut right through all round, it comes free of the stock and can be thrown by the tool.".into());
    }
    // Over the shapes of each band, down to where it starts, and a little
    // over for the grid the simulation runs on: not where a band before in
    // the step clears it down to there itself.
    let gone = (0..given.len())
        .filter(|&i| given[i].start > 0.0)
        .map(|i| (uncovered(given, i, true), given[i].start))
        .filter(|(over, _)| !over.is_empty())
        .map(|(over, start)| Gone::over(&offset(&over, 0.2), start))
        // For a pocket that clears only what is left, started on the highest
        // material left: down to there where its tools go, and no further, so
        // that what stands in corners they do not reach stands in its file
        // run by itself.
        .chain(raised.iter().map(|(reach, start)| Gone::over(reach, *start)))
        // And what an earlier step cut to the floor: its file run by itself
        // shows that cut too.
        .chain(
            bands
                .iter()
                .zip(&already)
                .filter(|(_, already)| !already.is_empty())
                .map(|(band, already)| Gone::over(already, band.depth)),
        )
        // And what a bit deeper than its edges are long counts on.
        .chain(ctx.counted.iter().map(|counted| Gone::over(&counted.over, counted.gone)))
        .reduce(Gone::and);
    run_after(ctx, || {
        let below = (0..given.len()).filter(|&i| given[i].start > 0.0);
        below.map(|i| (uncovered(given, i, true), given[i].start)).collect()
    });
    // Nothing it can reach is left: no tool is loaded, and the file has no
    // moves.
    let moves = if rest && tools.is_empty() {
        Vec::new()
    } else {
        path.finish()
    };
    Some(Cut {
        tools,
        moves,
        cuttable: outlines(&cleared),
        pocket: cleared,
        through: past,
        gone,
        ..Cut::default()
    })
}

/// One outline a pocket clears down to the part: its part's levels, and the
/// areas of those asked for, kept within the stock and off the other parts.
/// Or the sloped or curved faces of one part a pocket is held to: the same,
/// bounded to beside and over those faces.
struct DownTo<'m> {
    /// The outline's id; or the faces' ids, in the step's order.
    shapes: Vec<u32>,
    /// It is held to sloped or curved faces, not cleared over its outline.
    surfaces: bool,
    levels: crate::levels::Levels<'m>,
    /// The outer edges of the outlines of the other parts.
    others: Vec<Region>,
    /// The stock's size, mm: no area goes past its edge.
    stock: (f64, f64),
    /// Of sloped or curved faces, what the areas are bounded to: the faces
    /// seen from above, grown by the widest of the step's tools. None for an
    /// outline.
    bound: Option<Vec<Region>>,
    /// How far the faces are grown to make the bound, mm: the widest tool.
    reach: f64,
    /// The areas kept, by the depth's bits and how far within the bound.
    kept: HashMap<(u64, u64), Vec<Region>>,
    /// Some area asked for runs out into the waste beside the part.
    open: bool,
}

/// How much further within its bound each level a pocket held to sloped or
/// curved faces cuts keeps than every level cut before it, mm: past the
/// bound the wood is never cut, and the tool runs along the bound's edge
/// on chords and arcs that leave the areas' rings by up to
/// [`crate::geom::offset::ARC_TOLERANCE`], one way at one level and the
/// other at the next, where the two levels' areas meet the bound in rings of
/// their own. Kept further within, a tool coming down fast onto the level
/// above never reaches wood standing at the stock's top that the level above
/// passed by a hair.
const BOUND_STAIR: f64 = 2.0 * crate::geom::offset::ARC_TOLERANCE + 0.002;

/// For tests: the stair as it is, none, or never capped, to show what
/// guards what.
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq)]
enum Stair {
    AsItIs,
    None,
}

#[cfg(test)]
thread_local! {
    static STAIR: std::cell::Cell<Stair> = const { std::cell::Cell::new(Stair::AsItIs) };
    /// For tests: the start of a pocket held to faces tested as an
    /// outline's is, not strictly.
    static LOOSE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether the start of a pocket with a bound is held strictly: always,
/// but in tests that show what the stair alone does.
fn held_strictly() -> bool {
    #[cfg(test)]
    if LOOSE.with(|l| l.get()) {
        return false;
    }
    true
}

/// The stair, `steps` of it, and the most it may come to: see
/// [`BOUND_STAIR`] and [`DownTo::kept_within`].
fn stair(steps: usize, reach: f64) -> f64 {
    let most = reach / 4.0;
    #[cfg(test)]
    match STAIR.with(|s| s.get()) {
        Stair::AsItIs => {}
        Stair::None => return 0.0,
    }
    (BOUND_STAIR * steps as f64).min(most)
}

impl DownTo<'_> {
    /// The areas of the level at `depth`, each apart, kept within the stock
    /// and off the other parts' outlines as a pocket on the part's flat levels
    /// keeps them, and within the bound where there is one.
    fn kept(&mut self, depth: f64) -> Vec<Region> {
        self.kept_within(depth, 0)
    }

    /// As [`Self::kept`], `steps` of [`BOUND_STAIR`] inside the bound where
    /// there is one. Never so far in that the widest tool could no longer
    /// stand beside a face: no more than a quarter of the reach ([`stair`]).
    fn kept_within(&mut self, depth: f64, steps: usize) -> Vec<Region> {
        let within = if self.bound.is_some() { stair(steps, self.reach) } else { 0.0 };
        if let Some(kept) = self.kept.get(&(depth.to_bits(), within.to_bits())) {
            return kept.clone();
        }
        let areas = self.levels.area(depth).to_vec();
        let regions: Vec<Region> = match &self.bound {
            None => {
                self.open |= areas.iter().any(|a| a.open);
                areas.into_iter().map(|a| a.region).collect()
            }
            Some(bound) => {
                let inside = if within > 0.0 { offset(bound, -within) } else { bound.clone() };
                let model = self.levels.model();
                let mut regions = Vec::new();
                for area in areas {
                    let within: Vec<Region> =
                        intersection(&area.region, &inside).into_iter().filter(|r| r.area() > SLIVER_AREA).collect();
                    // Open where a piece kept itself runs out into the waste,
                    // not where the level does far from the faces.
                    self.open |= area.open && within.iter().any(|piece| model.runs_off(piece));
                    regions.extend(within);
                }
                regions
            }
        };
        let off: Vec<Region> = if self.others.is_empty() {
            regions
        } else {
            regions
                .iter()
                .flat_map(|r| difference(r, &self.others))
                .filter(|r| r.area() > SLIVER_AREA)
                .collect()
        };
        let kept = within_the_stock(&off, self.stock);
        self.kept.insert((depth.to_bits(), within.to_bits()), kept.clone());
        kept
    }

    /// What it clears, as a sentence names it: "shape 13, the part's
    /// outline", "shape 21, a sloped or curved face", "shapes 21 and 22,
    /// sloped or curved faces".
    fn said(&self) -> String {
        if self.surfaces {
            surfaces_said(&self.shapes)
        } else {
            format!("shape {}, the part's outline", self.shapes[0])
        }
    }
}

/// Sloped or curved faces of a part, `ids`, as a sentence names them: "shape
/// 21, a sloped or curved face", "shapes 21 and 22, sloped or curved faces".
fn surfaces_said(ids: &[u32]) -> String {
    let named = crate::heights::list_of_shapes(ids);
    if ids.len() == 1 {
        format!("{named}, a sloped or curved face")
    } else {
        format!("{named}, sloped or curved faces")
    }
}

/// `regions` within the stock `width` by `height`, each apart: past its edge
/// is air. What rounding leaves a hair outside is put on the edge, and what is
/// left of less than [`SLIVER_AREA`] is none.
fn within_the_stock(regions: &[Region], (width, height): (f64, f64)) -> Vec<Region> {
    let stock = Region::new(vec![[0.0, 0.0], [width, 0.0], [width, height], [0.0, height]]);
    let on_the_stock = |q: &Point| [q[0].clamp(0.0, width), q[1].clamp(0.0, height)];
    regions
        .iter()
        .flat_map(|r| intersection(r, std::slice::from_ref(&stock)))
        .map(|r| {
            Region::with_holes(
                r.outer.iter().map(on_the_stock).collect(),
                r.holes.iter().map(|h| h.iter().map(on_the_stock).collect()).collect(),
            )
        })
        .filter(|r| r.area() > SLIVER_AREA)
        .collect()
}

/// The outlines of a pocket that clears down to the part, each with its part's
/// levels, and a band for each, from where it starts to its last level over
/// the area just below the start, for what is said of it as of a band: the
/// material to be gone before it runs, the shapes outside the stock. A shape
/// with nothing to cut is left out, with a warning; the step is refused when
/// it has nothing else.
///
/// The sloped or curved faces it is held to, all of one part's together, are
/// one more such: the part's levels bounded to beside and over them, none
/// below their lowest point. Each belongs to the outline of its part it lies
/// in; where the step holds that outline too, the part is cleared whole, and
/// they add nothing.
fn down_to_the_part_plan<'m>(
    project: &Project,
    step: &Step,
    cuts: &[crate::heights::ShapeCut],
    parts: &'m Parts,
    to_model: &crate::project::ToModel,
) -> Result<(Vec<DownTo<'m>>, Vec<Band>, Vec<String>), Vec<String>> {
    let Some(design) = &project.design else {
        return Err(vec!["Choose a part's outline to clear down to the part.".into()]);
    };
    let tie = step.from_model.clone().unwrap_or_default();
    let clearing = crate::levels::Clearing {
        thickness: project.base.thickness,
        allowance: to_model.allowance,
        start: to_model.start,
        deepest: to_model.deepest,
        margin: tie.margin,
        skin: Setup::of(project, step).tab_thickness,
    };
    let mut down = Vec::new();
    let mut bands = Vec::new();
    let mut nothing: Vec<String> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    let feature_of = |id: u32| design.regions.iter().find(|r| r.id == id).and_then(|r| r.feature.as_ref());
    // The outlines the step holds, which clear their parts whole.
    let outlines: Vec<u32> = cuts
        .iter()
        .filter(|cut| feature_of(cut.shape).is_some_and(|f| f.kind == FeatureKind::Outline && !f.lost))
        .map(|cut| cut.shape)
        .collect();
    // The sloped or curved faces, by the part and the outline they belong
    // to, in the step's order: each group is cleared at its first face.
    let mut groups: Vec<(u32, Option<u32>, Vec<&crate::heights::ShapeCut>)> = Vec::new();
    for cut in cuts {
        let Some(feature) = feature_of(cut.shape) else { continue };
        if feature.kind != FeatureKind::Surface || feature.lost || !design.models.iter().any(|m| m.id == feature.model) {
            continue;
        }
        let owner = owning_outline(design, cut.shape, feature.model);
        match groups.iter_mut().find(|(model, of, _)| *model == feature.model && *of == owner) {
            Some((_, _, them)) => them.push(cut),
            None => groups.push((feature.model, owner, vec![cut])),
        }
    }
    for cut in cuts {
        let feature = feature_of(cut.shape).filter(|f| matches!(f.kind, FeatureKind::Outline | FeatureKind::Surface));
        let Some(feature) = feature else {
            nothing.push(format!(
                "Shape {} is neither a part's outline nor a sloped or curved face of one, so there is no part to clear down to.",
                cut.shape
            ));
            continue;
        };
        if feature.lost {
            nothing.push(format!("Shape {} is no longer in its part's file.", cut.shape));
            continue;
        }
        let Some(placed) = design.models.iter().find(|m| m.id == feature.model) else {
            nothing.push(match feature.kind {
                FeatureKind::Surface => format!("Shape {} is a sloped or curved face of a part that is no longer in the project.", cut.shape),
                _ => format!("Shape {} is the outline of a part that is no longer in the project.", cut.shape),
            });
            continue;
        };
        if feature.kind == FeatureKind::Surface {
            // Its group, at its first face; nothing where the step clears
            // the part whole.
            let Some(at) = groups.iter().position(|(_, _, them)| them[0].shape == cut.shape) else { continue };
            let (model, owner, them) = &groups[at];
            if owner.is_some_and(|o| outlines.contains(&o)) {
                continue;
            }
            let Some(part_model) = parts.of(placed) else {
                errors.push(parts.why_not(placed));
                continue;
            };
            if let Some((part, band)) =
                surfaces_down_to(project, step, design, them, *model, *owner, part_model, clearing, to_model, &mut nothing)
            {
                bands.push(band);
                down.push(part);
            }
            continue;
        }
        let Some(model) = parts.of(placed) else {
            errors.push(parts.why_not(placed));
            continue;
        };
        let mut part = DownTo {
            shapes: vec![cut.shape],
            surfaces: false,
            levels: crate::levels::Levels::new(model, clearing),
            others: other_outlines(design, cut.shape),
            stock: design.placed_size(),
            bound: None,
            reach: 0.0,
            kept: HashMap::new(),
            open: false,
        };
        // The last level is the same whatever the stepdown.
        let Some(&last) = part.levels.depths(f64::MAX).last() else {
            nothing.push(cut.nothing_to_cut.clone().unwrap_or_else(|| {
                format!(
                    "Shape {}, the part's outline, has nothing to cut down to the part below {} mm.",
                    cut.shape,
                    num(to_model.start)
                )
            }));
            continue;
        };
        let widest = part.kept(to_model.start + 1e-4);
        if widest.is_empty() {
            nothing.push(format!(
                "Of shape {}, the part's outline, nothing lies within the stock and off the other parts, so it is not cut.",
                cut.shape
            ));
            continue;
        }
        bands.push(Band {
            shapes: vec![cut.shape],
            regions: union(&widest),
            start: to_model.start,
            depth: last,
            through: false,
            side: Side::Inside,
            parts: Vec::new(),
            levels: Vec::new(),
            open: Vec::new(),
        });
        down.push(part);
    }
    if !errors.is_empty() {
        errors.dedup();
        return Err(errors);
    }
    if down.is_empty() && !nothing.is_empty() {
        return Err(nothing);
    }
    if down.is_empty() {
        return Err(vec!["Choose a part's outline to clear down to the part.".into()]);
    }
    let warnings = nothing.into_iter().map(|why| format!("{why} It is left out.")).collect();
    Ok((down, bands, warnings))
}

/// The outline of part `model` that sloped or curved face `shape` belongs
/// to: of its part's outlines in the drawing, the one that shares the most
/// of it, else the first. None where the drawing has none.
fn owning_outline(design: &crate::project::Design, shape: u32, model: u32) -> Option<u32> {
    let face = design.placed_regions(&[shape]);
    let outlines: Vec<u32> = design
        .regions
        .iter()
        .filter(|r| r.feature.as_ref().is_some_and(|f| f.model == model && f.kind == FeatureKind::Outline && !f.lost))
        .map(|r| r.id)
        .collect();
    let shared = |id: u32| -> f64 {
        let outline = design.placed_regions(&[id]);
        face.iter().map(|f| total_area(&intersection(f, &outline))).sum()
    };
    outlines
        .iter()
        .map(|&id| (id, shared(id)))
        .filter(|(_, area)| *area > SLIVER_AREA)
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
        .or_else(|| outlines.first().copied())
}

/// The sloped or curved faces `them` of part `model`, of outline `owner`,
/// that a pocket down to the part is held to, as one [`DownTo`] and its
/// band: the part's levels, none below the lowest of the faces less the
/// allowance, each bounded to the faces grown by the widest of the step's
/// end mills. A face with nothing to cut, or that lies off the stock, is
/// left out, with what is said of it in `nothing`; None where none is left
/// or nothing is to be cut of them.
#[allow(clippy::too_many_arguments)]
fn surfaces_down_to<'m>(
    project: &Project,
    step: &Step,
    design: &crate::project::Design,
    them: &[&crate::heights::ShapeCut],
    model: u32,
    owner: Option<u32>,
    part: &'m crate::model::Model,
    clearing: crate::levels::Clearing,
    to_model: &crate::project::ToModel,
    nothing: &mut Vec<String>,
) -> Option<(DownTo<'m>, Band)> {
    let stock = design.placed_size();
    let mut ids: Vec<u32> = Vec::new();
    let mut lowest = f64::INFINITY;
    for cut in them {
        if let Some(why) = &cut.nothing_to_cut {
            nothing.push(why.clone());
            continue;
        }
        let placed = design.placed_regions(&[cut.shape]);
        if within_the_stock(&placed, stock).is_empty() {
            nothing.push(format!("Of {}, nothing lies within the stock, so it is not cut.", surfaces_said(&[cut.shape])));
            continue;
        }
        let Some(feature) = design.regions.iter().find(|r| r.id == cut.shape).and_then(|r| r.feature.as_ref()) else {
            continue;
        };
        lowest = lowest.min(feature.floor);
        ids.push(cut.shape);
    }
    if ids.is_empty() {
        return None;
    }
    // No level below the lowest of the faces, less the allowance.
    let floor = project.base.thickness - lowest - to_model.allowance;
    let deepest = Some(to_model.deepest.map_or(floor, |d| d.min(floor)));
    // The widest of the step's end mills: the faces are reached from as far
    // off as that.
    let widest = match &step.task {
        Task::Pocket { clearing_tool_ids, .. } => clearing_tool_ids
            .iter()
            .filter_map(|id| project.tools.iter().find(|t| &t.id == id))
            .map(|t| t.diameter)
            .filter(|d| d.is_finite() && *d > 0.0)
            .fold(0.0, f64::max),
        _ => 0.0,
    };
    let faces = union(&design.placed_regions(&ids));
    let bound = if widest > 0.0 { offset(&faces, widest) } else { faces };
    let others = match owner {
        Some(owner) => other_outlines(design, owner),
        None => design
            .regions
            .iter()
            .filter(|r| r.feature.as_ref().is_some_and(|f| f.kind == FeatureKind::Outline && !f.lost && f.model != model))
            .flat_map(|r| design.placed_regions(&[r.id]))
            .map(|r| Region::new(r.outer))
            .collect(),
    };
    let mut down = DownTo {
        shapes: ids.clone(),
        surfaces: true,
        levels: crate::levels::Levels::new(part, crate::levels::Clearing { deepest, ..clearing }),
        others,
        stock,
        bound: Some(bound),
        reach: widest,
        kept: HashMap::new(),
        open: false,
    };
    let Some(&last) = down.levels.depths(f64::MAX).last() else {
        let (named, has) = if ids.len() == 1 { (surfaces_said(&ids), "has") } else { (surfaces_said(&ids), "have") };
        nothing.push(format!(
            "{}, {has} nothing to cut down to the part below {} mm.",
            crate::heights::capital(&named),
            num(to_model.start)
        ));
        return None;
    };
    let widest = down.kept(to_model.start + 1e-4);
    if widest.is_empty() {
        nothing.push(format!(
            "Of {}, nothing lies within the stock and off the other parts, so it is not cut.",
            surfaces_said(&ids)
        ));
        return None;
    }
    let band = Band {
        shapes: ids,
        regions: union(&widest),
        start: to_model.start,
        depth: last,
        through: false,
        side: Side::Inside,
        parts: Vec::new(),
        levels: Vec::new(),
        open: Vec::new(),
    };
    Some((down, band))
}

/// The most levels one tool goes down in to clear down to one part: 50 mm
/// of stock at a stepdown of 0.1 mm. More is a stepdown mistyped, and would
/// take minutes to work out before a line of the file is written.
const MOST_LEVELS: usize = 500;

/// How far inside what is cleared the tool may stand and still count as
/// over it, mm: what drawing round arcs leaves between two outlines of
/// one place. The simulation lets the bit's side off as much on a rapid move
/// (`RAPID_SLACK` in `sim/mod.rs`), and must not let it off less: a tool
/// started so far past what is cleared would be told of.
const STANDS_WITHIN: f64 = 0.02;
const _: () = assert!(sim::RAPID_SLACK >= STANDS_WITHIN);

/// The depth a tool of `radius` starts at, mm below the stock's top, to clear
/// the places `to` of its centre at its next level below `above`, its levels
/// above it: the deepest of those levels at which all it stands over is known
/// to be cleared, or `first`, the start of the pocket, where none is. What is
/// cleared at a depth is what the tool swept already at its levels at or
/// below it, `own`, and what the tools before it swept there, `earlier`, each
/// at its depth: so it never feeds through standing material from the level
/// it starts at down. Where it stands over what it swept at the level just
/// above, it starts there. The build asks [`start_on`], which this is
/// without the stock.
#[cfg(test)]
fn start_over(
    to: &[Region],
    radius: f64,
    above: &[f64],
    own: &[(f64, &[Region])],
    earlier: &[(f64, &[Region])],
    first: f64,
) -> f64 {
    start_on(to, radius, above, own, earlier, first, None).0
}

/// As [`start_over`], for a pocket that clears only what is left, with the
/// stock as the steps before left it and the depth of the level, `stock`:
/// at a level above, the stock may hold no material above it where the
/// tool's own sweeps and those of the tools before it have not cleared; and
/// the tool starts lower still, on the highest material over all it stands
/// over, where that is below the level so found, or below `first` where none
/// is, but never on the level itself. The stock's heights are asked, not
/// what is traced of them, which takes material thinner than two cells for
/// gone; where no cell's middle lies in more than a sliver of what is asked
/// of, nothing is known of it, and it is not counted as clear. With the
/// depth, the area over
/// which the stock was counted on where it was: the file is right only once
/// the steps that took that wood are done. With no stock, as
/// [`start_over`].
fn start_on(
    to: &[Region],
    radius: f64,
    above: &[f64],
    own: &[(f64, &[Region])],
    earlier: &[(f64, &[Region])],
    first: f64,
    stock: Option<(&HeightMap, f64)>,
) -> (f64, Option<Vec<Region>>) {
    start_held(to, radius, above, own, earlier, first, stock, None)
}

/// How far what a tool sweeps may fall short of the rings it is sent round,
/// mm: the chords and arcs of the file leave them by up to
/// [`crate::geom::offset::ARC_TOLERANCE`], one way, and the rings of the
/// level it starts on may have been left the other way; and a hair.
const SWEPT_SHORT: f64 = 2.0 * crate::geom::offset::ARC_TOLERANCE + 0.001;

/// As [`start_on`], and held strictly near the edge of a bound, outside
/// `inner`: there the tool starts on a level above only where all it stands
/// over, to its full radius, lies inside what was swept there drawn in by
/// [`SWEPT_SHORT`], with nothing given as slack. Past the bound of a pocket
/// held to faces the wood is never cut, and the levels' rings by it are not
/// the same rings: a level's plunge may stand a hair past what the level
/// above truly swept, beside wood as high as the stock's top. Inside
/// `inner`, the tool stands beside the part's walls, other parts and the
/// stock's edge, where every level's areas meet in the same rings, as for an
/// outline: there the slack holds, as it does for every outline.
#[allow(clippy::too_many_arguments)]
fn start_held(
    to: &[Region],
    radius: f64,
    above: &[f64],
    own: &[(f64, &[Region])],
    earlier: &[(f64, &[Region])],
    first: f64,
    stock: Option<(&HeightMap, f64)>,
    inner: Option<&[Region]>,
) -> (f64, Option<Vec<Region>>) {
    let over = offset(to, radius - STANDS_WITHIN);
    if over.is_empty() {
        return (first, None);
    }
    // All the tool stands over near the bound's edge, to its full radius.
    let near: Vec<Region> = match inner {
        Some(inner) => offset(to, radius).iter().flat_map(|r| difference(r, inner)).collect(),
        None => Vec::new(),
    };
    // All of it: what the stock is asked about.
    let both: Vec<Region> = if near.is_empty() { Vec::new() } else { [over.as_slice(), &near].concat() };
    let stood: &[Region] = if near.is_empty() { &over } else { &both };
    let Some(within) = extent(stood) else {
        return (first, None);
    };
    let near_by = |r: &&Region| {
        extent(std::slice::from_ref(*r)).is_some_and(|b| b[0] <= within[2] && b[2] >= within[0] && b[1] <= within[3] && b[3] >= within[1])
    };
    // Over all the tool stands over, how high the stock stands, and how much
    // that is: asked once, whatever the level.
    let whole = stock.map(|(map, _)| (crate::ops::rest::highest(map, stood), total_area(stood)));
    // No material of the stock stands above the level at `depth`, where it
    // stands `top` high over so much: where no cell's middle lies in what is
    // more than a sliver, it is not known, and not clear.
    let clear = |top: Option<f64>, area: f64, depth: f64| match top {
        Some(top) => top <= -depth + crate::ops::rest::ON_THE_FLOOR,
        None => area < SLIVER_AREA,
    };
    // The deepest level above that holds, by the sweeps or by the stock.
    let mut found: (f64, Option<Vec<Region>>) = (first, None);
    for &depth in above.iter().rev() {
        let cleared: Vec<Region> = own
            .iter()
            .chain(earlier)
            .filter(|(at, _)| *at >= depth - 1e-6)
            .flat_map(|(_, swept)| swept.iter().filter(near_by).cloned())
            .collect();
        if cleared.is_empty() {
            if whole.is_some_and(|(top, area)| clear(top, area, depth)) && near.is_empty() {
                found = (depth, Some(over.clone()));
                break;
            }
            continue;
        }
        let cleared = union(&cleared);
        let by_piece: Vec<Vec<Region>> = over.iter().map(|r| difference(r, &cleared)).collect();
        let mut left: f64 = by_piece.iter().map(|piece| total_area(piece)).sum();
        let mut pieces: Vec<Region> = by_piece.concat();
        // Near the bound's edge, nothing may be left at all.
        let mut short = 0.0;
        if !near.is_empty() {
            let truly = offset(&cleared, -SWEPT_SHORT);
            let out: Vec<Region> = near.iter().flat_map(|r| difference(r, &truly)).collect();
            short = total_area(&out);
            left += short;
            pieces.extend(out);
        }
        if left - short < SLIVER_AREA && short < 1e-6 {
            found = (depth, None);
            break;
        }
        if let Some((map, _)) = stock {
            if clear(crate::ops::rest::highest(map, &pieces), left, depth) {
                found = (depth, Some(pieces));
                break;
            }
        }
    }
    // On the highest material over all of it, where that is deeper still;
    // where no cell's middle lies in it, that is not known.
    if let (Some((_, level)), Some((Some(top), _))) = (stock, whole) {
        let below = ((-top * 100.0).floor() / 100.0).min(level - 0.05);
        if below > found.0 {
            return (below, Some(if near.is_empty() { over } else { both }));
        }
    }
    found
}

/// Where a tool goes at one area of one of its levels: the area, and the
/// places of its centre there, none where nothing it can reach is left.
type Goes = (Region, Vec<Region>);

/// For each area of each level but the first, which area of the level above
/// it lies in: the one it shares the most with. None where it shares less
/// than [`SLIVER_AREA`] with any, which rounding may make.
fn above_of(levels: &[Vec<Goes>]) -> Vec<Vec<Option<usize>>> {
    let mut out: Vec<Vec<Option<usize>>> = vec![vec![None; levels.first().map_or(0, Vec::len)]];
    for k in 1..levels.len() {
        let boxes: Vec<Option<[f64; 4]>> =
            levels[k - 1].iter().map(|(r, _)| extent(std::slice::from_ref(r))).collect();
        out.push(
            levels[k]
                .iter()
                .map(|(area, _)| {
                    let own = extent(std::slice::from_ref(area))?;
                    let mut best: Option<(usize, f64)> = None;
                    for (j, (above, _)) in levels[k - 1].iter().enumerate() {
                        let Some(b) = boxes[j] else { continue };
                        if b[0] > own[2] || own[0] > b[2] || b[1] > own[3] || own[1] > b[3] {
                            continue;
                        }
                        let shared = total_area(&intersection(area, std::slice::from_ref(above)));
                        if shared > SLIVER_AREA && best.is_none_or(|(_, most)| shared > most) {
                            best = Some((j, shared));
                        }
                    }
                    best.map(|(j, _)| j)
                })
                .collect(),
        );
    }
    out
}

/// The order the areas of a tool's levels are cut in, as (level, area): an
/// area, then every area of the next level that lies in it, each with all
/// that lies in it in turn, before the next area of the same level; so a
/// separate hollow is taken to its bottom before the next is begun. An area
/// that lies in none above is cut, with what lies in it, after the rest, in
/// the order of the levels.
fn tree_order(levels: &[Vec<Goes>]) -> Vec<(usize, usize)> {
    let above = above_of(levels);
    let mut below: Vec<Vec<Vec<usize>>> = levels.iter().map(|l| vec![Vec::new(); l.len()]).collect();
    let mut roots: Vec<(usize, usize)> = (0..levels.first().map_or(0, Vec::len)).map(|i| (0, i)).collect();
    let mut lost: Vec<(usize, usize)> = Vec::new();
    for k in 1..levels.len() {
        for (i, parent) in above[k].iter().enumerate() {
            match parent {
                Some(j) => below[k - 1][*j].push(i),
                None => lost.push((k, i)),
            }
        }
    }
    roots.extend(lost);
    let mut order = Vec::new();
    for root in roots {
        let mut stack = vec![root];
        while let Some((k, i)) = stack.pop() {
            order.push((k, i));
            if k + 1 < levels.len() {
                // The first of them on top, to be cut next.
                stack.extend(below[k][i].iter().rev().map(|&c| (k + 1, c)));
            }
        }
    }
    order
}

/// A pocket that clears down to the part: everything above the part inside
/// its outline and the ring round it, level by level, with the end mills in
/// the order given, each loaded once.
///
/// Each tool has its own levels, as its stepdown asks ([`crate::levels`]),
/// and cuts them from the top down, each from the floor of the level above
/// it to its own. What is left for it at a level is the level's area less
/// what each tool before it swept at its own shallowest level at or below
/// this one: that tool took everything above its floor there. So wherever a
/// tool comes down into a level, it or a tool before it has cleared the
/// material above the level above, and starting there holds. The areas are
/// taken as they lie in one another, a hollow to its bottom before the next.
///
/// Each level is cleared to its edge: there is no pass along the walls, and
/// the step's finishing allowance is not used. Each tool is held to its own
/// deepest level where it cuts, not to the pocket's depth.
///
/// One that clears only what is left, given the stock as the steps before it
/// left it, takes at each level also what the stock shows cut down to it
/// already as gone ([`crate::ops::rest::left_over`]): a tool goes only where
/// material is left for it after those steps and the tools before it. Each
/// area starts where no material of the stock stands above it over all the
/// tool stands over ([`start_on`]), and the file names the steps that took
/// the wood it counts on gone there. Its file run by itself starts from the
/// stock as it found it over the first level's area. Not given the stock, it
/// clears all of its levels, and says the stock is not known.
fn down_to_the_part(
    ctx: &mut Context,
    down: &mut [DownTo],
    tool_ids: &[String],
    to_model: &crate::project::ToModel,
) -> Option<Cut> {
    if tool_ids.is_empty() {
        ctx.errors.push("Choose an end mill for this pocket.".into());
        return None;
    }
    let rest = matches!(ctx.step.task, Task::Pocket { rest: true, .. });
    // Each tool with its row; its flutes are held to its own levels below.
    let deepest = ctx.depth;
    ctx.depth = 0.0;
    let found: Vec<_> = tool_ids
        .iter()
        .map(|id| ctx.tool(Some(id), ToolKind::FlatEnd, "an end mill"))
        .collect();
    ctx.depth = deepest;
    let end_mills: Vec<(&Tool, CuttingSettings)> = found.into_iter().collect::<Option<_>>()?;
    if down.is_empty() {
        ctx.errors.push("Choose a part's outline to clear down to the part.".into());
    }
    if !ctx.errors.is_empty() {
        return None;
    }
    // Each tool's levels, of each outline.
    let depths: Vec<Vec<Vec<f64>>> = end_mills
        .iter()
        .map(|(_, cutting)| down.iter().map(|part| part.levels.depths(cutting.stepdown)).collect())
        .collect();
    for ((tool, cutting), its) in end_mills.iter().zip(&depths) {
        let most = its.iter().map(Vec::len).max().unwrap_or(0);
        if its.iter().all(Vec::is_empty) {
            ctx.errors.push(format!(
                "\"{}\" is set to a stepdown of {} mm, which gives no levels to clear down to the part.",
                tool.name,
                num(cutting.stepdown)
            ));
        } else if most > MOST_LEVELS {
            ctx.errors.push(format!(
                "\"{}\" would go down in {most} levels at a stepdown of {} mm: at most {MOST_LEVELS} are made. Give it a larger stepdown.",
                tool.name,
                num(cutting.stepdown)
            ));
        }
    }
    if !ctx.errors.is_empty() {
        return None;
    }
    // The stock as the steps before left it, for one that clears only what
    // is left.
    let stock: Option<&HeightMap> = match (rest, ctx.stock) {
        (true, Some(OnStock { map, .. })) => Some(map),
        (true, None) => {
            ctx.warnings.push(REST_NOT_KNOWN.into());
            None
        }
        (false, _) => None,
    };
    // What the stock shows cut down to each level already, of each outline,
    // by the depth's bits: the tools share the flat levels.
    let mut cut_already: HashMap<(usize, u64), Vec<Region>> = HashMap::new();
    // The stock showed something cut down to a level somewhere.
    let mut seen_gone = false;
    // Where a tool starts on what the stock shows gone, deeper than its own
    // sweeps and those of the tools before it would let it: over what, and
    // how deep.
    let mut counted_on: Vec<(Vec<Region>, f64)> = Vec::new();
    // Some tool fits somewhere in the pocket.
    let mut any_fits = false;
    // What is said of each tool that is not used.
    let mut unused: Vec<String> = Vec::new();
    let total: usize = depths.iter().flatten().map(Vec::len).sum();
    let mut done = 0;
    progress::report(Stage::Paths, done, total);

    let ramp = ctx.ramp_slope();
    let setup = ctx.setup();
    let mut path = ctx.path();
    let counted = path.helices();
    let mut number = ctx.project.machine.first_tool;
    let mut tools: Vec<ProgramTool> = Vec::new();
    // What each tool swept at each of its levels, of each outline.
    let mut swept: Vec<Vec<Vec<Vec<Region>>>> = Vec::new();
    // The levels each tool cut, by its name.
    let mut cut_by: Vec<(&str, usize)> = Vec::new();
    // Held to faces, what guards a tool coming down fast onto a level above
    // from the wood past the bound, which is never cut: the stair keeps each
    // level within its bound further than every level cut before it
    // ([`BOUND_STAIR`]), and the start is held strictly ([`start_held`]).
    // While the stair holds, the strict start finds the levels above clear
    // as the usual one would; past its cap, where the levels share one
    // bound, the strict start alone does, and the tool starts higher. Beside
    // the part's walls, other parts and the stock's edge, every level's
    // areas meet in the same rings, as for an outline.
    // Where the strict start holds: outside what lies further within the
    // bound than the stair ever draws a level in, and the swept short.
    let inner: Vec<Option<Vec<Region>>> = down
        .iter()
        .map(|part| match &part.bound {
            Some(bound) if held_strictly() => Some(offset(bound, -(part.reach / 4.0 + SWEPT_SHORT + 0.01))),
            _ => None,
        })
        .collect();
    for (t, (tool, cutting)) in end_mills.iter().enumerate() {
        // Where it goes, worked out before it cuts: it hangs only on the
        // tools before it, and on the steps before where it clears only
        // what is left.
        let mut goes: Vec<Vec<Vec<Goes>>> = Vec::with_capacity(down.len());
        for (s, part) in down.iter_mut().enumerate() {
            let mut levels: Vec<Vec<Goes>> = Vec::with_capacity(depths[t][s].len());
            // Held to faces, each level of each tool within the bound by a
            // stair more than every one cut before it.
            let most = depths.iter().map(|its| its[s].len()).max().unwrap_or(0);
            for (k, &depth) in depths[t][s].iter().enumerate() {
                let mut before: Vec<Region> = (0..t)
                    .filter_map(|u| {
                        let j = depths[u][s].iter().position(|&e| e >= depth - 1e-6)?;
                        Some(swept[u][s][j].clone())
                    })
                    .flatten()
                    .collect();
                let kept = part.kept_within(depth, t * most + k + 1);
                if let Some(map) = stock {
                    let already = cut_already
                        .entry((s, depth.to_bits()))
                        .or_insert_with(|| crate::ops::rest::left_over(map, &kept, depth).gone);
                    if !already.is_empty() {
                        seen_gone = true;
                        before.extend(already.iter().cloned());
                    }
                }
                let gone = if before.is_empty() { before } else { union(&before) };
                levels.push(
                    kept.into_iter()
                        .map(|area| {
                            let to = centres(std::slice::from_ref(&area), &gone, tool.diameter);
                            (area, to)
                        })
                        .collect(),
                );
            }
            goes.push(levels);
        }
        let mut deepest_cut: Option<f64> = None;
        for (s, levels) in goes.iter().enumerate() {
            for (k, level) in levels.iter().enumerate() {
                if level.iter().any(|(_, to)| !to.is_empty()) {
                    deepest_cut = Some(deepest_cut.map_or(depths[t][s][k], |m: f64| m.max(depths[t][s][k])));
                }
            }
        }
        // Each level is said done once its last area is cut: cutting is
        // the slow part, not working out where.
        let mut left_at: Vec<Vec<usize>> = goes
            .iter()
            .map(|levels| levels.iter().map(|level| level.iter().filter(|(_, to)| !to.is_empty()).count()).collect())
            .collect();
        let empty = left_at.iter().flatten().filter(|&&n| n == 0).count();
        if empty > 0 {
            done += empty;
            progress::report(Stage::Paths, done, total);
        }
        let Some(deepest_cut) = deepest_cut else {
            let fits = goes
                .iter()
                .flatten()
                .flatten()
                .any(|(area, _)| !offset(std::slice::from_ref(area), -tool.diameter / 2.0).is_empty());
            any_fits |= fits;
            unused.push(if fits && stock.is_some() {
                format!(
                    "\"{}\" finds nothing left to cut in the pocket after the steps before and the tools before it, so it is not used.",
                    tool.name
                )
            } else if fits {
                format!(
                    "\"{}\" finds nothing left to cut in the pocket after the tools before it, so it is not used. Put larger tools first.",
                    tool.name
                )
            } else {
                format!(
                    "\"{}\" ({} mm) is too wide to fit anywhere in the pocket, so it is not used.",
                    tool.name,
                    num(tool.diameter)
                )
            });
            swept.push(depths[t].iter().map(|its| vec![Vec::new(); its.len()]).collect());
            continue;
        };
        if let Some(flutes) = tool.flute_length.filter(|&flutes| deepest_cut > flutes) {
            ctx.errors.push(format!(
                "The cut goes {} mm deep, but the cutting edges of \"{}\" are only {} mm long.",
                num(deepest_cut),
                tool.name,
                num(flutes)
            ));
        }
        path.start_tool(number, cutting.rpm);
        let mut its: Vec<Vec<Vec<Region>>> = Vec::new();
        let mut levels_cut: Vec<f64> = Vec::new();
        for (s, levels) in goes.iter().enumerate() {
            let at = &depths[t][s];
            let mut by_level: Vec<Vec<Region>> = vec![Vec::new(); at.len()];
            // What the tools before it swept, each at its depth.
            let earlier: Vec<(f64, &[Region])> = (0..t)
                .flat_map(|u| depths[u][s].iter().zip(&swept[u][s]).map(|(&d, r)| (d, &r[..])))
                .collect();
            for (k, i) in tree_order(levels) {
                let to = &levels[k][i].1;
                if to.is_empty() {
                    continue;
                }
                let own: Vec<(f64, &[Region])> = at.iter().zip(&by_level).map(|(&d, r)| (d, &r[..])).collect();
                let on_stock = stock.map(|map| (map, at[k]));
                let (start, counted) =
                    start_held(to, tool.diameter / 2.0, &at[..k], &own, &earlier, to_model.start, on_stock, inner[s].as_deref());
                counted_on.extend(counted.map(|over| (over, start)));
                let params = ClearParams {
                    start,
                    helix: setup.helix,
                    ..clear_params(tool, cutting, at[k], ramp)
                };
                let reached = match ctx.pattern {
                    Pattern::Offset => clear_centres(&mut path, to, &params),
                    Pattern::Raster => raster_centres(&mut path, to, &params, true, ctx.direction),
                };
                by_level[k].extend(reached);
                left_at[s][k] -= 1;
                if left_at[s][k] == 0 {
                    done += 1;
                    progress::report(Stage::Paths, done, total);
                }
                if !levels_cut.iter().any(|d| (d - at[k]).abs() < 1e-6) {
                    levels_cut.push(at[k]);
                }
            }
            its.push(by_level.into_iter().map(|r| if r.is_empty() { r } else { union(&r) }).collect());
        }
        swept.push(its);
        cut_by.push((tool.name.as_str(), levels_cut.len()));
        tools.push(ProgramTool {
            number,
            tool: (*tool).clone(),
        });
        number += 1;
    }
    // Where it clears only what is left and the stock is known, nothing it
    // can reach is left: no tool is loaded, and the file has no moves.
    let nothing_left = tools.is_empty() && any_fits;
    let (nothing_left, cell) = match stock {
        Some(map) if nothing_left => (true, map.cell),
        Some(map) => (false, map.cell),
        None => (false, 0.0),
    };
    if nothing_left {
        let said = "finds nothing left to cut";
        unused.retain(|w| !w.contains(said));
    }
    ctx.warnings.extend(unused);
    if !ctx.errors.is_empty() {
        return None;
    }
    // Its file run by itself starts from the stock as the steps before left
    // it, over the first level's area and a little over for the grid; and
    // with the material above the start gone over that area, and no wider:
    // beside it the part may stand above the start.
    // Only where it is wanted: a step that does neither is made as it was.
    let first: Vec<Region> = if to_model.start > 0.0 || stock.is_some() {
        down.iter_mut().flat_map(|part| part.kept(to_model.start + 1e-4)).collect()
    } else {
        Vec::new()
    };
    let first = if first.is_empty() { first } else { union(&first) };
    let gone = (to_model.start > 0.0 && !first.is_empty()).then(|| Gone::over(&first, to_model.start));
    let found = stock
        .filter(|_| !first.is_empty())
        .and_then(|map| Heights::of(map, &union(&offset(&first, 2.0 * map.cell))))
        .map(Gone::as_left);
    let gone = match (gone, found) {
        (Some(gone), Some(found)) => Some(gone.and(found)),
        (gone, found) => gone.or(found),
    };
    if nothing_left {
        ctx.warnings.push(rest_nothing_left(cell));
        return Some(Cut {
            tools,
            moves: Vec::new(),
            through: 0.0,
            gone,
            ..Cut::default()
        });
    }
    if seen_gone {
        ctx.notes.push(rest_thin(cell));
    }
    // The steps that took the wood it starts on, once for each depth.
    let mut by_depth: Vec<(f64, Vec<Region>)> = Vec::new();
    for (over, start) in counted_on {
        match by_depth.iter_mut().find(|(at, _)| at.to_bits() == start.to_bits()) {
            Some((_, all)) => all.extend(over),
            None => by_depth.push((start, over)),
        }
    }
    let counted_on: Vec<(Vec<Region>, f64)> = by_depth.into_iter().map(|(start, over)| (union(&over), start)).collect();
    run_after_over(ctx, &counted_on);
    let Some(smallest) = end_mills
        .iter()
        .filter(|(tool, _)| tools.iter().any(|t| t.tool.id == tool.id))
        .map(|(tool, _)| *tool)
        .min_by(|a, b| a.diameter.total_cmp(&b.diameter))
    else {
        let smallest = end_mills.iter().map(|(t, _)| *t).min_by(|a, b| a.diameter.total_cmp(&b.diameter))?;
        ctx.errors.push(format!(
            "\"{}\" ({} mm) is too wide to fit inside any of the selected shapes.",
            smallest.name,
            num(smallest.diameter)
        ));
        return None;
    };
    // Where the part is open to the side, the smallest goes last into where
    // its open edges meet its walls, and leaves material on it there with a
    // ring narrower than its radius.
    let margin = ctx.step.from_model.as_ref().map_or(0.0, |tie| tie.margin);
    let radius = smallest.diameter / 2.0;
    for part in down.iter().filter(|part| part.open) {
        if margin > 0.0 && radius > margin + 1e-9 {
            let warning = format!(
                "The radius of \"{}\" is {} mm, and Clear round the part is only {} mm at {}: the tool leaves material on the part where its open edges meet its walls. Set Clear round the part to at least the radius, or choose a smaller tool.",
                smallest.name,
                num(radius),
                num(margin),
                part.said()
            );
            if !ctx.warnings.contains(&warning) {
                ctx.warnings.push(warning);
            }
        }
    }
    ctx.notes.push(match cut_by.as_slice() {
        [(_, levels)] => format!(
            "Cleared down to the part in {levels} levels, each to its edge: there is no finishing pass along the walls."
        ),
        several => format!(
            "Cleared down to the part in {}, each to its edge: there is no finishing pass along the walls.",
            several
                .iter()
                .enumerate()
                .map(|(i, (name, levels))| if i == 0 {
                    format!("{levels} levels of \"{name}\"")
                } else {
                    format!("{levels} of \"{name}\"")
                })
                .collect::<Vec<_>>()
                .join(" and ")
        ),
    });
    ctx.helices.add(path.helices().since(counted));
    let cleared = union(&swept.iter().flatten().flatten().flatten().cloned().collect::<Vec<_>>());
    Some(Cut {
        tools,
        moves: path.finish(),
        cuttable: outlines(&cleared),
        pocket: cleared,
        through: 0.0,
        gone,
        ..Cut::default()
    })
}

/// Looks up and checks every clearing end mill of a pocket tied to the model,
/// or made on the stock as it stands, as [`Context::end_mills`] does, each
/// held to the deepest band it fits in, which is the deepest it cuts: a short
/// tool that clears only the shallow bands is not refused for a deep hole it
/// does not fit in. One that fits in none is held to the shallowest, and is
/// left out with a warning.
///
/// One whose cutting edges are shorter than that is held to the wood round
/// each band, where the stock is known and every step above could be made
/// ([`Reach::reaches`]); elsewhere to the stock's surface.
fn held_to_their_levels<'a>(
    ctx: &mut Context<'a>,
    bands: &[Band],
    ids: &[String],
) -> Option<Vec<(&'a Tool, CuttingSettings)>> {
    let deepest = ctx.depth;
    let project = ctx.project;
    let known = |id: &String| project.tools.iter().find(|t| &t.id == id && t.kind == ToolKind::FlatEnd);
    let tools: Vec<&Tool> = ids.iter().filter_map(known).collect();
    let mut found = Vec::new();
    // The stock and the times the end mills get to the bands, for all of the
    // tools that are too short.
    let mut reach: Option<Reach> = None;
    for (at, id) in ids.iter().enumerate() {
        let tool = known(id);
        let its = tool.map_or(Vec::new(), |tool| bands_of(bands, tool));
        ctx.depth = if tool.is_some() { deepest_of(bands, &its) } else { None }.unwrap_or(deepest);
        let mut refused = None;
        if let (Some(stock), Some(tool)) = (ctx.stock.filter(|stock| stock.whole), tool) {
            // All of them known: with one that is not, nothing is cut.
            if tool.flute_length.is_some_and(|flutes| ctx.depth > flutes) && tools.len() == ids.len() {
                let allowance = ctx.setup().finish_allowance;
                let rest = matches!(ctx.step.task, Task::Pocket { rest: true, .. });
                let reach = reach.get_or_insert_with(|| Reach::of(stock.map, bands, &tools, allowance));
                match reach.reaches(&its, at, rest) {
                    Ok(counted) => ctx.counted.extend(counted),
                    Err(why) => refused = Some(why),
                }
                // Looked at here, and not from the surface.
                ctx.depth = 0.0;
            }
        }
        found.push(ctx.tool(Some(id), ToolKind::FlatEnd, "an end mill"));
        ctx.errors.extend(refused);
    }
    ctx.depth = deepest;
    found.into_iter().collect()
}

/// The bands an end mill is held to, by their places: those it fits in, or
/// where it fits in none, the shallowest.
fn bands_of(bands: &[Band], tool: &Tool) -> Vec<usize> {
    let fits: Vec<usize> = (0..bands.len())
        .filter(|&i| !offset(&bands[i].regions, -tool.diameter / 2.0).is_empty())
        .collect();
    if !fits.is_empty() {
        return fits;
    }
    (0..bands.len())
        .min_by(|&a, &b| bands[a].depth.total_cmp(&bands[b].depth))
        .into_iter()
        .collect()
}

/// How deep the deepest of the bands at `its` ends.
fn deepest_of(bands: &[Band], its: &[usize]) -> Option<f64> {
    its.iter().map(|&i| bands[i].depth).reduce(f64::max)
}

/// Whether a pocket or a contour is built on the stock as it stands when the
/// list gets to it, though it does not clear only what is left: one tied to
/// the model with a start typed for a shape or a level it cuts, or one with
/// an end mill whose cutting edges are shorter than the deepest it cuts. It
/// hangs on every step above it; every other step is built by itself.
///
/// Not a pocket that clears down to the part, which is measured from the
/// surface, nor a contour cut with a V-bit, which is measured by its cone.
/// One down to the part that clears only what is left is built on the stock
/// for that alone.
/// A contour cut with a ball end mill is held to its flutes as one with an
/// end mill is. A thread stands on the stock, which it asks whether its
/// holes are there, unless the step says they are.
pub fn stands_on_the_stock(project: &Project, step: &Step) -> bool {
    let through = project.base.thickness + Setup::of(project, step).through_cut;
    let (depth, tool_ids): (f64, &[String]) = match &step.task {
        Task::Pocket { depth, clearing_tool_ids, .. } => (*depth, clearing_tool_ids),
        Task::Contour { depth, tool_id, .. } => (depth.unwrap_or(through), tool_id.as_slice()),
        // A thread looks for its holes in the stock, but where the step
        // says they are there.
        Task::Thread { holes_there, .. } => return !holes_there,
        _ => return false,
    };
    let contour = matches!(step.task, Task::Contour { .. });
    let kinds: &[ToolKind] = if contour {
        &[ToolKind::FlatEnd, ToolKind::BallEnd]
    } else {
        &[ToolKind::FlatEnd]
    };
    let tools: Vec<&Tool> = tool_ids
        .iter()
        .filter_map(|id| project.tools.iter().find(|t| &t.id == id && kinds.contains(&t.kind)))
        .collect();
    let short = |tool: &Tool, depth: f64| tool.flute_length.is_some_and(|flutes| depth > flutes);
    let Some(tie) = &step.from_model else {
        return tools.iter().any(|tool| short(tool, depth));
    };
    if tie.to_model.is_some() || (contour && tools.is_empty()) {
        return false;
    }
    if step.region_ids.iter().any(|id| tie.starts.contains_key(id)) {
        return true;
    }
    let Ok(cuts) = crate::heights::shape_cuts(project, step) else {
        return false;
    };
    let level_start = |shape: u32, key: &String| tie.level_ends(shape, key).start.is_some();
    if cuts.iter().any(|cut| cut.levels.iter().any(|level| level_start(cut.shape, &level.key))) {
        return true;
    }
    // No band is worked out where none can be too deep.
    let through_cut = Setup::of(project, step).through_cut;
    let deepest = cuts
        .iter()
        .filter(|cut| cut.nothing_to_cut.is_none())
        .map(|cut| cut.depth.unwrap_or(through))
        .fold(0.0, f64::max);
    if !tools.iter().any(|tool| short(tool, deepest)) {
        return false;
    }
    let Ok((bands, _)) = tied_bands(project, step, &cuts, through_cut) else {
        return false;
    };
    // A contour's one end mill cuts every band.
    if contour {
        return tools.iter().any(|tool| bands.iter().any(|band| short(tool, band.depth)));
    }
    tools
        .iter()
        .any(|tool| deepest_of(&bands, &bands_of(&bands, tool)).is_some_and(|depth| short(tool, depth)))
}

/// How far beside a band the wood counts for how deep a bit reaches into it,
/// mm, or two cells of the stock's grid where those are wider.
const BESIDE_A_BAND: f64 = 0.5;

/// What stands above this over a depth, mm, stands above it: less is what
/// the stock's heights are rounded by.
const REACH_SLACK: f64 = 0.001;

/// The bands of a pocket as its end mills clear them one after another, on the
/// stock as it stands before it: worked out once for all that is asked of it.
struct Reach<'a> {
    bands: &'a [Band],
    tools: &'a [&'a Tool],
    /// The stock before the pocket, with the floors of the bands.
    standing: Standing<'a>,
    turns: Vec<Turn>,
}

/// One time an end mill clears a band: to rough it, or to finish its walls.
struct Turn {
    /// The end mill, by its place among the tools, and the band, by its own.
    at: usize,
    band: usize,
    /// What it is to clear of the band: short of the walls by what is left
    /// on them for the finishing pass, where it roughs.
    area: Vec<Region>,
    /// What it really clears of that, down to the band's floor: not the
    /// corners it does not get into.
    reached: Vec<Region>,
}

/// The stock before a step, and the floors the step itself cuts it down to one
/// after another: what stands anywhere at any time while it cuts.
struct Standing<'a> {
    stock: Tops<'a>,
    /// How deep each floor lies, mm.
    floors: Vec<f64>,
    /// The floors by their places, the deepest first.
    deepest_first: Vec<usize>,
}

/// Wood that an end mill finds somewhere, of one floor that the step itself
/// has cut it to by then: how deep the highest of it stands before the step,
/// and the floor the step cut it to, None where it has not.
struct Piece {
    stands: f64,
    own: Option<usize>,
}

impl<'a> Standing<'a> {
    fn of(stock: &'a HeightMap, floors: Vec<f64>) -> Standing<'a> {
        let mut deepest_first: Vec<usize> = (0..floors.len()).collect();
        deepest_first.sort_by(|&a, &b| floors[b].total_cmp(&floors[a]));
        Standing { stock: Tops::of(stock), floors, deepest_first }
    }

    /// How deep the highest wood stands over `area`, mm below the surface,
    /// less than 0 where it stands above it: on the stock, less what the
    /// step itself has `cleared` by then, the cells of each floor. With
    /// the pieces of that wood. 0 where the area holds no cell.
    fn wood_over(&self, area: &Cells, cleared: &[Cells]) -> (f64, Vec<Piece>) {
        let mut pieces = Vec::new();
        let mut left = area.clone();
        for &floor in &self.deepest_first {
            if left.is_empty() {
                break;
            }
            if cleared[floor].is_empty() {
                continue;
            }
            let its = left.both(&cleared[floor]);
            if let Some(top) = self.stock.highest(&its) {
                pieces.push(Piece { stands: -top, own: Some(floor) });
                left = left.without(&cleared[floor]);
            }
        }
        if let Some(top) = self.stock.highest(&left) {
            pieces.push(Piece { stands: -top, own: None });
        }
        let from = pieces
            .iter()
            .map(|piece| piece.own.map_or(piece.stands, |own| piece.stands.max(self.floors[own])))
            .reduce(f64::min)
            .unwrap_or(0.0);
        ((from * 1000.0).round() / 1000.0, pieces)
    }

    /// Where in `area` the wood stands from `from`, mm below the surface, as
    /// the middle of the first such run of cells. None where all of it stands
    /// so high, or none.
    fn only_near(&self, area: &Cells, cleared: &[Cells], from: f64) -> Option<Point> {
        let map = self.stock.map;
        let (mut near, mut lower) = (None, false);
        let mut left = area.clone();
        let layers = self.deepest_first.iter().map(|&floor| Some(floor)).chain([None]);
        for layer in layers {
            let its = layer.map_or_else(|| left.clone(), |floor| left.both(&cleared[floor]));
            let floor = layer.map_or(f64::NEG_INFINITY, |floor| self.floors[floor]);
            for (iy, first, end) in its.spans() {
                let high = |ix: &usize| floor.max(-map.at(*ix, iy) as f64) <= from + REACH_SLACK;
                let run = (first..end).find(high).map(|a| (a, (a..end).take_while(high).count()));
                lower |= run.is_none_or(|(_, long)| long < end - first);
                if let (None, Some((a, long))) = (near, run) {
                    near = Some(map.centre(a + long / 2, iy));
                }
            }
            if let Some(floor) = layer {
                left = left.without(&cleared[floor]);
            }
        }
        near.filter(|_| lower)
    }

    /// What of those pieces is counted on being gone, by a bit that needs
    /// it gone down to `needed`: how deep each stands before the step, with
    /// the floor the step cut it to, where it stands lower than both that
    /// floor and the surface.
    fn taken_before<'p>(&'p self, pieces: &'p [Piece]) -> impl Iterator<Item = (f64, Option<f64>)> + 'p {
        pieces
            .iter()
            .map(|piece| (piece.stands, piece.own.map(|own| self.floors[own])))
            .filter(|(stands, own)| *stands > own.unwrap_or(0.0) + REACH_SLACK)
    }
}

/// What of `area` is cut down to the floor `own`, mm, by what `cuts` cut, and no
/// deeper, or where it is None, not at all. Each of them with its floor.
fn cleared_to<'r>(area: &[Region], own: Option<f64>, cuts: impl Iterator<Item = (f64, &'r [Region])>) -> Vec<Region> {
    let (mut its, mut deeper): (Vec<Region>, Vec<Region>) = (Vec::new(), Vec::new());
    for (floor, over) in cuts {
        match own {
            Some(own) if floor == own => its.extend(over.iter().cloned()),
            Some(own) if floor < own => {}
            _ => deeper.extend(over.iter().cloned()),
        }
    }
    let area: Vec<Region> = match own {
        None => area.to_vec(),
        Some(_) => {
            let its = union(&its);
            area.iter().flat_map(|r| intersection(r, &its)).collect()
        }
    };
    if deeper.is_empty() {
        return area;
    }
    let deeper = union(&deeper);
    let left: Vec<Region> = area.iter().flat_map(|r| difference(r, &deeper)).collect();
    open(&left, SLIVER_WIDTH / 2.0).into_iter().filter(|r| r.area() > SLIVER_AREA).collect()
}

impl<'a> Reach<'a> {
    fn of(stock: &'a HeightMap, bands: &'a [Band], tools: &'a [&'a Tool], allowance: f64) -> Reach<'a> {
        let standing = Standing::of(stock, bands.iter().map(|band| band.depth).collect());
        Reach { bands, tools, standing, turns: turns_of(bands, tools, allowance) }
    }

    /// Tells `look` of every turn in its order, with the cells of each band
    /// that the turns before it have cleared.
    fn walk(&self, mut look: impl FnMut(usize, &Turn, &[Cells])) {
        let map = self.standing.stock.map;
        let mut cleared = vec![Cells::none(map); self.bands.len()];
        for (k, turn) in self.turns.iter().enumerate() {
            look(k, turn, &cleared);
            // Hairlines between two outlines that run along each other are
            // no wood left standing.
            let wide = offset(&turn.reached, SLIVER_WIDTH / 2.0);
            cleared[turn.band] = cleared[turn.band].either(&Cells::of(map, &wide));
        }
    }

    /// Whether end mill `at`, whose cutting edges may be shorter than a band is
    /// deep, reaches the floor of each of the bands at `its`: the wood over the
    /// band and beside it stands no higher above its floor than the edges are
    /// long, and where its shank is wider than it cuts, none within the shank's
    /// reach higher than the shank begins. The wood as it stands each time the
    /// bit gets to the band ([`turns_of`]).
    ///
    /// Returns what of that the steps above took away, where it would not reach
    /// without; or why it does not reach, of the band it lacks the most for. Of
    /// a pocket that clears only what is left, `rest`, they took what of its own
    /// bands it finds cut down to the floor.
    fn reaches(&self, its: &[usize], at: usize, rest: bool) -> Result<Vec<Counted>, String> {
        let (tool, stock) = (self.tools[at], self.standing.stock.map);
        let Some(flutes) = tool.flute_length else {
            return Ok(Vec::new());
        };
        // How long the bit is there, and how far beside a band it counts.
        let mut lengths = vec![(flutes, BESIDE_A_BAND.max(2.0 * stock.cell))];
        if let Some(shank) = sim::Shank::of(tool) {
            lengths.push((shank.from, (shank.diameter - tool.diameter) / 2.0));
        }
        // Each look, by its band, its turn and its length: how deep the wood
        // stands there, and what is counted on being gone.
        let mut looks: Vec<(usize, f64, f64, Vec<Counted>)> = Vec::new();
        // What is gone already of the bands before one, of a pocket that
        // clears only what is left.
        let mut gone: Vec<Option<Vec<Region>>> = vec![None; self.bands.len()];
        self.walk(|k, turn, cleared| {
            let (i, depth) = (turn.band, self.bands[turn.band].depth);
            if turn.at != at || !its.contains(&i) {
                return;
            }
            for &(length, beside) in lengths.iter().filter(|(length, _)| depth > *length) {
                let round = offset(&turn.area, beside);
                let (from, pieces) = self.standing.wood_over(&Cells::of(stock, &round), cleared);
                let from = from.max(0.0);
                let mut counted = Vec::new();
                if !lacks(depth - from - length, from) {
                    for (stands, own) in self.standing.taken_before(&pieces) {
                        let before = self.turns[..k].iter().map(|t| (self.bands[t.band].depth, &t.reached[..]));
                        let over = cleared_to(&round, own, before);
                        if !over.is_empty() {
                            counted.push(Counted { over, gone: stands, needed: depth - length });
                        }
                    }
                    if rest {
                        for (band, gone) in self.bands[..i].iter().zip(&mut gone) {
                            let gone = gone.get_or_insert_with(|| {
                                crate::ops::rest::left_over(stock, &band.regions, band.depth).gone
                            });
                            let over: Vec<Region> = round.iter().flat_map(|r| intersection(r, gone)).collect();
                            if !over.is_empty() {
                                counted.push(Counted { over, gone: band.depth, needed: depth - length });
                            }
                        }
                    }
                }
                looks.push((i, length, from, counted));
            }
        });
        // Band by band, as they are said.
        looks.sort_by_key(|look| look.0);
        let mut worst: Option<(f64, f64, f64, f64)> = None;
        let mut all = Vec::new();
        for (i, length, from, counted) in looks {
            let depth = self.bands[i].depth;
            let short = depth - from - length;
            if lacks(short, from) && worst.is_none_or(|w| short > w.0) {
                worst = Some((short, depth, from + length, from));
            }
            all.extend(counted);
        }
        match worst {
            None => Ok(all),
            Some((_, depth, reach, from)) => Err(reaches_only(tool, depth, reach, from)),
        }
    }
}

/// Why `tool` is too short for a cut `depth` mm deep: the wood beside it stands
/// from `from`, so that it reaches only to `reach`.
fn reaches_only(tool: &Tool, depth: f64, reach: f64, from: f64) -> String {
    format!(
        "The cut goes {} mm deep, but \"{}\" reaches only {} mm there: the material beside it stands from {} mm.",
        num(depth),
        tool.name,
        num(reach),
        num(from)
    )
}

/// A contour's end mill as it goes along its ways lap by lap, on the stock as
/// it stands before the step: what stands beside it and ahead of it on each lap.
///
/// Made of what the path really does ([`Laps`]): the laps down short of the
/// wall, the pass that takes what was left on it, down its whole height at
/// once where that is light, the laps below the tabs' tops between the tabs, and the
/// laps along open lines.
struct Along<'a> {
    bands: &'a [Band],
    /// The stock before the contour, with every depth its laps end at.
    standing: Standing<'a>,
    /// Half as wide as the end mill cuts, mm.
    radius: f64,
    /// The ways the tool's centre takes, as open lines.
    ways: Vec<Vec<Vec<Point>>>,
    laps: Vec<Lap>,
}

/// The tool's centre taken once along a way: one lap, or the last of several
/// on which nothing else stands.
struct Lap {
    /// The band it is of, and its way, by their places.
    band: usize,
    way: usize,
    /// The floor it cuts down to, by its place.
    floor: usize,
    /// What stands beside it is looked at. Of the laps between the first along a
    /// way and the last, nothing stands more above the tip than on those.
    looked: bool,
}

impl<'a> Along<'a> {
    fn of(stock: &'a HeightMap, bands: &'a [Band], taken: &[(usize, Laps)], radius: f64) -> Along<'a> {
        let (mut floors, mut ways, mut laps): (Vec<f64>, Vec<Vec<Vec<Point>>>, Vec<Lap>) = Default::default();
        for (band, its) in taken {
            let z = |lap: usize| its.from + (its.to - its.from) * lap as f64 / its.laps as f64;
            let between = |first: usize, last: usize| {
                let mut some = Vec::new();
                if first <= last {
                    some.push((z(first), true));
                }
                if first + 1 < last {
                    some.push((z(last - 1), false));
                }
                if first < last {
                    some.push((z(last), true));
                }
                some
            };
            // The laps that go all the way round, over the tabs' tops.
            let round = if its.over.is_empty() {
                its.laps
            } else {
                (1..=its.laps).take_while(|&lap| z(lap) <= its.tab_top + 1e-9).count()
            };
            let mut go = |way: &Vec<Vec<Point>>, to: Vec<(f64, bool)>| {
                ways.push(way.clone());
                for (to, looked) in to {
                    let known = floors.iter().position(|floor| (floor - to).abs() < 1e-6);
                    let floor = known.unwrap_or_else(|| {
                        floors.push(to);
                        floors.len() - 1
                    });
                    laps.push(Lap { band: *band, way: ways.len() - 1, floor, looked });
                }
            };
            if round > 0 {
                go(&its.along.iter().chain(&its.over).cloned().collect(), between(1, round));
            }
            if round < its.laps {
                // The first below the tabs' tops meets the tabs as high as
                // the lap before left them, and takes them down to their tops.
                go(&its.along, between(round + 1, round + 1));
                if its.tab_top > its.from.max(z(round)) + 1e-9 {
                    go(&its.over, vec![(its.tab_top, true)]);
                }
                go(&its.along, between(round + 2, its.laps));
            }
        }
        Along { bands, standing: Standing::of(stock, floors), radius, ways, laps }
    }

    /// Tells `look` of every lap that is looked at, in their order, with its
    /// place among them all and the cells of each floor that the laps before it
    /// have cleared.
    fn walk(&self, mut look: impl FnMut(usize, &Lap, &[Cells])) {
        let map = self.standing.stock.map;
        let mut cleared = vec![Cells::none(map); self.standing.floors.len()];
        let mut under: Option<(usize, Cells)> = None;
        for (k, lap) in self.laps.iter().enumerate() {
            if lap.looked {
                look(k, lap, &cleared);
            }
            let its = match under.take() {
                Some((way, its)) if way == lap.way => its,
                _ => Cells::along(map, &self.ways[lap.way], self.radius),
            };
            cleared[lap.floor] = cleared[lap.floor].either(&its);
            under = Some((lap.way, its));
        }
    }

    /// What the laps before lap `k` cut, each with its floor, where that is
    /// `from` or deeper. What is cut deeper than `from` a hair narrower than
    /// it is made, and what is cut down to it a hair wider, as far as the
    /// file's path may lie off the way it was made from: what is counted
    /// beside it leaves out no cell between the two. Only what comes within
    /// `reach` of `lines`.
    fn cut_before(&self, k: usize, from: f64, lines: &[Vec<Point>], reach: f64) -> Vec<(f64, Vec<Region>)> {
        let box_of = |lines: &[Vec<Point>]| {
            lines.iter().flatten().fold([f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY], |b, q| {
                [b[0].min(q[0]), b[1].min(q[1]), b[2].max(q[0]), b[3].max(q[1])]
            })
        };
        let (near, apart) = (box_of(lines), reach + self.radius + 1.0);
        let comes_near = |way: usize| {
            let b = box_of(&self.ways[way]);
            b[0] <= near[2] + apart && b[2] >= near[0] - apart && b[1] <= near[3] + apart && b[3] >= near[1] - apart
        };
        let mut cuts: Vec<(f64, usize)> =
            self.laps[..k].iter().map(|lap| (self.standing.floors[lap.floor], lap.way)).collect();
        // Of a way gone along again and again, the last.
        cuts.reverse();
        let mut seen = Vec::new();
        cuts.retain(|(floor, way)| {
            let first = !seen.contains(way);
            seen.push(*way);
            first && *floor > from - REACH_SLACK && comes_near(*way)
        });
        let wide = |floor: f64| self.radius + if floor > from + REACH_SLACK { -ROUNDING_ROOM } else { ROUNDING_ROOM };
        cuts.into_iter().map(|(floor, way)| (floor, stroke(&self.ways[way], false, wide(floor)))).collect()
    }

    /// How far beside what the end mill cuts the wood counts, mm, for how
    /// deep it reaches.
    fn beside(&self) -> f64 {
        BESIDE_A_BAND.max(2.0 * self.standing.stock.map.cell)
    }

    /// Whether `tool`, the contour's end mill, whose cutting edges may be shorter
    /// than a band is deep, reaches down to where each lap ends: the wood
    /// under it and beside it, on both sides, stands no higher above its tip
    /// than the edges are long, and where its shank is wider than it cuts,
    /// none within the shank's reach higher than the shank begins.
    ///
    /// Returns what of that the steps above took away, where it would not
    /// reach without; or why it does not reach, of the lap it lacks the most
    /// on, and where, if the wood does not stand so high all along.
    fn reaches(&self, tool: &Tool) -> Result<Vec<Counted>, String> {
        let Some(flutes) = tool.flute_length else {
            return Ok(Vec::new());
        };
        let map = self.standing.stock.map;
        let mut lengths = vec![(flutes, self.radius + self.beside())];
        if let Some(shank) = sim::Shank::of(tool) {
            // As far as the file's path may lie off the way it was made from.
            lengths.push((shank.from, (shank.diameter + ROUNDING_ROOM) / 2.0));
        }
        let mut worst: Option<(f64, String)> = None;
        let mut all: Vec<Counted> = Vec::new();
        self.walk(|k, lap, cleared| {
            let to = self.standing.floors[lap.floor];
            for &(length, aside) in lengths.iter().filter(|(length, _)| to > *length) {
                let round = Cells::along(map, &self.ways[lap.way], aside);
                // Past the stock's edge nothing stands.
                if round.is_empty() {
                    continue;
                }
                let (from, pieces) = self.standing.wood_over(&round, cleared);
                let from = from.max(0.0);
                let short = to - from - length;
                if lacks(short, from) {
                    if worst.as_ref().is_none_or(|w| short > w.0) {
                        let mut why = reaches_only(tool, self.bands[lap.band].depth, from + length, from);
                        // Of the walls the band's own laps leave standing.
                        let mut walls = round.clone();
                        let its = self.laps.iter().take(k + 1).filter(|its| its.band == lap.band);
                        let mut ways: Vec<usize> = its.map(|its| its.way).collect();
                        ways.dedup();
                        for way in ways {
                            walls = walls.without(&Cells::along(map, &self.ways[way], self.radius));
                        }
                        if let Some([x, y]) = self.standing.only_near(&walls, cleared, from) {
                            let tenth = |v: f64| num((v * 10.0).round() / 10.0);
                            why += &format!(" It stands so high near X {} Y {} mm, and lower elsewhere.", tenth(x), tenth(y));
                        }
                        worst = Some((short, why));
                    }
                    continue;
                }
                if worst.is_some() {
                    continue;
                }
                for (stands, own) in self.standing.taken_before(&pieces) {
                    let before = self.cut_before(k, own.unwrap_or(0.0), &self.ways[lap.way], aside);
                    // A hair wider: the round of it is made of straight
                    // pieces, which leave out cells right at its edge.
                    let over = cleared_to(
                        &stroke(&self.ways[lap.way], false, aside + ROUNDING_ROOM),
                        own,
                        before.iter().map(|(floor, over)| (*floor, &over[..])),
                    );
                    if over.is_empty() {
                        continue;
                    }
                    // Those of the same wood in one.
                    let needed = to - length;
                    match all.iter_mut().find(|c| (c.gone, c.needed) == (stands, needed)) {
                        Some(same) => same.over.extend(over),
                        None => all.push(Counted { over, gone: stands, needed }),
                    }
                }
            }
        });
        match worst {
            None => Ok(all),
            Some((_, why)) => Err(why),
        }
    }

    /// Of each band, how deep the wood under and beside the end mill may be
    /// taken to stand from, mm, for how far it must reach down to the band's
    /// floor: where it really stands, beside the laps that end there, and beside
    /// one that ends above the floor, as that of the wall down to the tabs' tops
    /// does, as much deeper. None of a band nothing stands beside. The wood in
    /// the way of the shank of `tool`, where that is wider than it cuts, counts
    /// as [`shank_aside`] has it.
    fn reach_from(&self, tool: &Tool) -> Vec<Option<f64>> {
        let map = self.standing.stock.map;
        let mut rounds = vec![(self.radius + self.beside(), 0.0)];
        rounds.extend(shank_aside(tool).map(|(aside, deeper)| (self.radius + aside + ROUNDING_ROOM / 2.0, deeper)));
        let mut round: Vec<Option<f64>> = vec![None; self.bands.len()];
        self.walk(|_, lap, cleared| {
            let above = self.bands[lap.band].depth - self.standing.floors[lap.floor];
            for &(aside, deeper) in &rounds {
                let beside = Cells::along(map, &self.ways[lap.way], aside);
                if beside.is_empty() {
                    continue;
                }
                let from = self.standing.wood_over(&beside, cleared).0.max(0.0) + above + deeper;
                let known = &mut round[lap.band];
                *known = Some(known.map_or(from, |known| known.min(from)));
            }
        });
        round
    }

    /// Where the laps of each band that starts below the surface run, with
    /// where it starts: what it counts on being gone above. Not where the laps
    /// of the bands before it cut down to there themselves.
    fn above_the_starts(&self) -> Vec<(Vec<Region>, f64)> {
        let starts = self.bands.iter().enumerate().filter(|(_, band)| band.start > 0.0);
        starts
            .filter_map(|(i, band)| {
                let first = self.laps.iter().position(|lap| lap.band == i)?;
                let its = self.laps[first..].iter().take_while(|lap| lap.band == i);
                let mut ways: Vec<usize> = its.map(|lap| lap.way).collect();
                ways.dedup();
                let lines: Vec<Vec<Point>> = ways.iter().flat_map(|&way| self.ways[way].iter().cloned()).collect();
                let before = self.cut_before(first, band.start, &lines, self.radius);
                let cuts = before.iter().map(|(floor, over)| (*floor, &over[..]));
                let over = cleared_to(&stroke(&lines, false, self.radius), None, cuts);
                (!over.is_empty()).then_some((over, band.start))
            })
            .collect()
    }
}

/// Of `tool`, where its shank is wider than it cuts: how much wider on each
/// side, mm, and how much further up the shank begins than the cutting edges
/// end. Wood that far beside the tool is in the way of a cut as deep as wood
/// beside its edges that stands so much deeper would be.
fn shank_aside(tool: &Tool) -> Option<(f64, f64)> {
    let shank = sim::Shank::of(tool)?;
    Some(((shank.diameter - tool.diameter) / 2.0, shank.from - tool.flute_length?))
}

/// Whether a bit that is `short` by so much, mm, of wood that stands from
/// `from`, is too short: from the surface, to the hair, as where the stock is
/// not known.
fn lacks(short: f64, from: f64) -> bool {
    short > if from > 0.0 { REACH_SLACK } else { 0.0 }
}

/// Each time one of `tools`, the step's end mills in their order, gets to a
/// band, in the order [`Context::clear_levels`] sends them there: each in its
/// turn roughs every band, and when all of them have, the smallest finishes
/// the walls of every band.
fn turns_of(bands: &[Band], tools: &[&Tool], allowance: f64) -> Vec<Turn> {
    let levels = bands
        .iter()
        .map(|band| Level {
            area: &band.regions,
            matters: None,
            already: Vec::new(),
            start: band.start,
            depth: band.depth,
            finish_near: None,
        })
        .collect();
    let smallest = (0..tools.len())
        .min_by(|&a, &b| tools[a].diameter.total_cmp(&tools[b].diameter))
        .filter(|_| allowance > 0.0);
    let roughed: Vec<Vec<Region>> =
        clearings(levels, smallest.map(|k| tools[k]), allowance).into_iter().map(|l| l.area).collect();
    let turn = |at: usize, band: usize, area: &Vec<Region>| Turn {
        at,
        band,
        area: area.clone(),
        reached: open(area, tools[at].diameter / 2.0),
    };
    let roughing = (0..tools.len()).flat_map(|at| roughed.iter().enumerate().map(move |(band, area)| (at, band, area)));
    let finishing = smallest.into_iter().flat_map(|at| bands.iter().enumerate().map(move |(band, b)| (at, band, &b.regions)));
    roughing
        .chain(finishing)
        .filter(|(_, _, area)| !area.is_empty())
        .map(|(at, band, area)| turn(at, band, area))
        .collect()
}

/// Says which steps above a pocket or a contour must have been run before its
/// file: those that took the wood a bit deeper than its edges are long counts
/// on being gone, and where the step [`stands_on_the_stock`], the wood above
/// where its bands start, `above`: over what, and down to how deep. Nothing
/// where the steps are not known.
fn run_after(ctx: &mut Context, above: impl FnOnce() -> Vec<(Vec<Region>, f64)>) {
    let known = ctx.stock.and_then(|stock| stock.taken_by).is_some();
    let over = if known && stands_on_the_stock(ctx.project, ctx.step) { above() } else { Vec::new() };
    run_after_over(ctx, &over);
}

/// As [`run_after`], with the wood the file counts on gone given as it is,
/// whatever the step: over what, and down to how deep.
fn run_after_over(ctx: &mut Context, over: &[(Vec<Region>, f64)]) {
    let Some(taken_by) = ctx.stock.and_then(|stock| stock.taken_by) else {
        return;
    };
    let mut steps: Vec<usize> = Vec::new();
    for counted in &ctx.counted {
        steps.extend(taken_by(&counted.over, counted.needed));
    }
    for (over, start) in over.iter().filter(|(over, _)| !over.is_empty()) {
        steps.extend(taken_by(over, *start));
    }
    steps.sort_unstable();
    steps.dedup();
    let names: Vec<String> = steps
        .iter()
        .filter_map(|&i| ctx.project.steps.get(i))
        .map(|step| format!("\"{}\"", step.name))
        .collect();
    ctx.before.extend(match names.as_slice() {
        [] => None,
        [one] => Some(format!("Run this after {one} is done: it takes away material this file counts on being gone.")),
        [rest @ .., last] => Some(format!(
            "Run this after {} and {last} are done: they take away material this file counts on being gone.",
            rest.join(", ")
        )),
    });
}

/// The wood over a shape or a level before a step and what a bit's reach is
/// measured from there, mm below the stock's surface: larger is deeper.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Wood {
    /// How deep the highest wood over it stands, and nothing beside it, as
    /// the step gets to it: before the step, less what a pocket's own bands
    /// before it have really cleared by then. Over what the pocket's end mills
    /// reach of it: what stands in a corner they do not get into is never in
    /// their way. Less than 0 where something glued in stands above the
    /// surface.
    pub over: f64,
    /// How deep the highest wood over and beside it stands then: what a
    /// bit's reach is measured from, as a pocket's build measures it
    /// ([`Reach::reaches`]). Of a contour, the wood on both sides of the strip
    /// its end mill runs in, as it stands on each lap ([`Along::reach_from`]).
    /// 0, the surface, for a contour cut with a V-bit, a drilling and a
    /// pocket down to the part, and where a glue-up above could not be done.
    pub reach_from: f64,
}

/// The wood over each shape a tied step holds, and each level of the parts'
/// outlines a pocket holds, with the regions it was looked for over.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WoodOver {
    pub shapes: std::collections::BTreeMap<u32, Wood>,
    pub levels: std::collections::BTreeMap<u32, std::collections::BTreeMap<String, Wood>>,
    pub regions: Vec<Region>,
}

/// Of each shape that a contour tied to the model cuts, how deep its end mill's
/// reach is measured from on `stock`, as its build measures it, as
/// [`Along::reach_from`] has it. None of a shape it does not cut, and nothing
/// where it cannot be built.
fn contour_reach(project: &Project, step: &Step, cuts: &[crate::heights::ShapeCut], stock: &HeightMap) -> HashMap<u32, f64> {
    let Task::Contour { tabs, tool_id, .. } = &step.task else {
        return HashMap::new();
    };
    let through_cut = Setup::of(project, step).through_cut;
    let (Some(design), Ok((bands, _))) = (&project.design, tied_bands(project, step, cuts, through_cut)) else {
        return HashMap::new();
    };
    let Some(tool) = tool_id.as_ref().and_then(|id| project.tools.iter().find(|t| &t.id == id)) else {
        return HashMap::new();
    };
    // Built as the list builds it, for the way its end mill goes: however
    // short that is.
    let mut ctx = Context {
        project,
        step,
        material: project.cut_material(step, false),
        machine: &project.machine,
        depth: 0.0,
        start: 0.0,
        pattern: Pattern::Offset,
        direction: PassDirection::Longer,
        errors: Vec::new(),
        before: Vec::new(),
        warnings: Vec::new(),
        notes: Vec::new(),
        helices: Helices::default(),
        stock: None,
        counted: Vec::new(),
        laps: Vec::new(),
    };
    contour(&mut ctx, &bands, &open_lines(design, &step.region_ids), *tabs, Some(&tool.id));
    let round = Along::of(stock, &bands, &ctx.laps, tool.diameter / 2.0).reach_from(tool);
    let its = bands.iter().zip(round).filter_map(|(band, from)| Some((band, from?)));
    its.flat_map(|(band, from)| band.shapes.iter().map(move |&shape| (shape, from))).collect()
}

/// The wood over the shapes of a pocket, a contour or a drilling tied to the
/// model, on `stock`, the stock as it stands before the step; `whole` as
/// [`OnStock::whole`]. Of a contour, over the strip its tool runs in. None
/// for any other step.
pub fn wood_over(project: &Project, step: &Step, stock: &HeightMap, whole: bool) -> Option<WoodOver> {
    let tie = step.from_model.as_ref()?;
    let tool_ids: Vec<&String> = match &step.task {
        Task::Pocket { clearing_tool_ids, .. } => clearing_tool_ids.iter().collect(),
        Task::Contour { tool_id, .. } => tool_id.iter().collect(),
        Task::Drill { .. } => Vec::new(),
        _ => return None,
    };
    let tools: Vec<&Tool> =
        tool_ids.iter().filter_map(|id| project.tools.iter().find(|t| &&t.id == id)).collect();
    let design = project.design.as_ref()?;
    let pocket = matches!(step.task, Task::Pocket { .. }) && tie.to_model.is_none();
    let setup = Setup::of(project, step);
    let cuts = crate::heights::shape_cuts(project, step).unwrap_or_default();
    let (bands, mills) = if pocket {
        let bands = tied_bands(project, step, &cuts, setup.through_cut).map(|(bands, _)| bands).unwrap_or_default();
        let mills: Vec<&Tool> = tools.iter().copied().filter(|t| t.kind == ToolKind::FlatEnd).collect();
        (bands, mills)
    } else {
        (Vec::new(), Vec::new())
    };
    let beside = BESIDE_A_BAND.max(2.0 * stock.cell);
    let thickness = project.base.thickness;
    let reach = Reach::of(stock, &bands, &mills, setup.finish_allowance);
    // Each shape, and each level of an outline by its key, with its area and
    // the bands that are its own.
    let mut areas: Vec<(u32, Option<String>, Vec<Region>, Vec<usize>)> = Vec::new();
    let of_bands = |its: &dyn Fn(&Band) -> bool| -> Vec<usize> { (0..bands.len()).filter(|&i| its(&bands[i])).collect() };
    for &id in &step.region_ids {
        let Some(feature) = design.regions.iter().find(|r| r.id == id).and_then(|r| r.feature.as_ref()) else {
            continue;
        };
        let mut area = design.placed_regions(&[id]);
        if feature.kind == FeatureKind::Outline {
            area = area.into_iter().map(|r| Region::new(r.outer)).collect();
        }
        if matches!(step.task, Task::Contour { .. }) {
            let wide = tools.first().map_or(0.0, |tool| tool.diameter).max(2.0 * stock.cell);
            let side = cuts.iter().find(|cut| cut.shape == id).and_then(|cut| cut.side).unwrap_or(Side::Outside);
            let (out, inside) = match side {
                Side::Inside => (0.0, wide),
                Side::Outside => (wide, 0.0),
                Side::On => (wide / 2.0, wide / 2.0),
            };
            let within = offset(&area, -inside);
            area = offset(&area, out).iter().flat_map(|r| difference(r, &within)).collect();
        }
        areas.push((id, None, area, of_bands(&|band| band.shapes.contains(&id))));
        if !pocket || feature.kind != FeatureKind::Outline {
            continue;
        }
        for level in feature.areas.iter().filter(|level| !level.key.is_empty()) {
            let area = vec![design.placed_area(level).region()];
            let its = of_bands(&|band| band.levels.iter().any(|(shape, key)| *shape == id && *key == level.key));
            areas.push((id, Some(level.key.clone()), area, its));
        }
    }
    // Not the cells along its edge, which the rounding of a wall it shares
    // with a pocket cut before leaves standing.
    let within: Vec<Vec<Region>> = areas
        .iter()
        .map(|(_, _, area, _)| {
            let inset = offset(area, -WALL_INSET);
            if inset.is_empty() { area.clone() } else { inset }
        })
        .collect();
    let cells: Vec<Cells> = within.iter().map(|area| Cells::of(stock, area)).collect();
    // As each end mill gets to a band it fits in: of the band, the highest
    // beside it, and of each shape and level, the highest over what is
    // reached of it then. Of any of those times, the highest.
    let fits: Vec<Vec<usize>> = mills.iter().map(|tool| bands_of(&bands, tool)).collect();
    let mut round: Vec<Option<f64>> = vec![None; bands.len()];
    let mut over: Vec<Option<f64>> = vec![None; areas.len()];
    let higher = |known: &mut Option<f64>, from: f64| *known = Some(known.map_or(from, |known| known.min(from)));
    reach.walk(|_, turn, cleared| {
        if !fits[turn.at].contains(&turn.band) {
            return;
        }
        if whole {
            for (aside, deeper) in std::iter::once((beside, 0.0)).chain(shank_aside(mills[turn.at])) {
                let beside = Cells::of(stock, &offset(&turn.area, aside));
                higher(&mut round[turn.band], reach.standing.wood_over(&beside, cleared).0 + deeper);
            }
        }
        let reached = Cells::of(stock, &turn.reached);
        for (k, _) in areas.iter().enumerate().filter(|(_, (_, _, _, its))| its.contains(&turn.band)) {
            let its = cells[k].both(&reached);
            if !its.is_empty() {
                higher(&mut over[k], reach.standing.wood_over(&its, cleared).0);
            }
        }
    });
    let rounded = |v: f64| (v.min(thickness) * 1000.0).round() / 1000.0 + 0.0;
    // Of a shape the step does not cut, what its smallest end mill would reach.
    let smallest = mills.iter().map(|tool| tool.diameter).reduce(f64::min).unwrap_or(0.0);
    let highest = |area: &[Region]| reach.standing.stock.highest(&Cells::of(stock, area)).map(|top| -top);
    // A contour with a V-bit is measured by its cone; one with a ball end
    // mill by its flutes, as one with an end mill.
    let milled = matches!(step.task, Task::Contour { .. })
        && tools.iter().all(|tool| matches!(tool.kind, ToolKind::FlatEnd | ToolKind::BallEnd));
    let along = if milled && whole { contour_reach(project, step, &cuts, stock) } else { HashMap::new() };
    let mut out = WoodOver::default();
    for (k, (id, level, area, its)) in areas.into_iter().enumerate() {
        let over = over[k]
            .or_else(|| highest(&open(&within[k], smallest / 2.0)))
            .or_else(|| highest(&within[k]))
            .unwrap_or(0.0);
        let reach_from = if !(pocket || milled) || !whole {
            0.0
        } else {
            let of_its = its.iter().filter_map(|&i| round[i]).reduce(f64::min).or_else(|| along.get(&id).copied());
            of_its.or_else(|| highest(&offset(&within[k], beside))).unwrap_or(0.0).max(0.0)
        };
        let wood = Wood { over: rounded(over), reach_from: rounded(reach_from) };
        match level {
            None => {
                out.shapes.insert(id, wood);
            }
            Some(key) => {
                out.levels.entry(id).or_default().insert(key, wood);
            }
        }
        out.regions.extend(area);
    }
    Some(out)
}

/// Warns of each of the model's areas that runs past the part's open edges
/// less far than `tool` reaches round its centre in that area's band, by
/// `radii`, one to a band: what the tool leaves where such an edge meets a
/// wall then stands on the part, and not in the waste. As the area was
/// written, or as the stock's edge or another part cut it short.
fn open_edges_warning(ctx: &mut Context, bands: &[Band], tool: &Tool, radii: &[f64]) {
    let names = LevelNames::of(ctx.project, ctx.step);
    let mut said: Vec<String> = Vec::new();
    // The levels of outlines of which the same is to be said, in one.
    let mut alike: Vec<(Short, f64, f64, Vec<Named>)> = Vec::new();
    for (band, &radius) in bands.iter().zip(radii) {
        for run in &band.open {
            let warning = match run.short_of(radius) {
                None => continue,
                Some(short) if run.shape.1.is_some() => {
                    match alike.iter_mut().find(|(s, r, open, _)| (*s, *r, *open) == (short, radius, run.open)) {
                        Some((.., its)) => its.push(run.shape.clone()),
                        None => alike.push((short, radius, run.open, vec![run.shape.clone()])),
                    }
                    continue;
                }
                Some(Short::Written) if run.margin => {
                    too_wide_for_the_margin(tool, radius, run.open, &format!("shape {}, the part's outline", run.shape.0))
                }
                Some(Short::Written) => format!(
                    "The radius of \"{}\" is {} mm, and shape {} runs only {} mm past the part's open edges: the tool leaves material on the part where those edges meet its walls. Write the part's shapes anew for the tool (in Edit, with the part selected: Its file, Write the shapes anew), or choose a smaller one.",
                    tool.name,
                    num(radius),
                    run.shape.0,
                    num(run.open)
                ),
                Some(Short::CutShort) => cut_short_of_the_radius(tool, radius, &format!("shape {}", run.shape.0)),
            };
            said.push(warning);
        }
    }
    for (short, radius, open, its) in alike {
        said.push(match short {
            Short::Written => too_wide_for_the_margin(tool, radius, open, &names.list(&its)),
            Short::CutShort => cut_short_of_the_radius(tool, radius, &names.list(&its)),
        });
    }
    for warning in said {
        if !ctx.warnings.contains(&warning) {
            ctx.warnings.push(warning);
        }
    }
}

/// What is said of a tool whose radius is more than the `margin` cleared
/// round a part, at `place`: a level open to the side, or the outline.
fn too_wide_for_the_margin(tool: &Tool, radius: f64, margin: f64, place: &str) -> String {
    format!(
        "The radius of \"{}\" is {} mm, and Clear round the part is only {} mm at {place}: the tool leaves material on the part where its open edges meet its walls. Set Clear round the part to at least the radius, or choose a smaller tool.",
        tool.name,
        num(radius),
        num(margin)
    )
}

/// What is said of a tool whose radius is more than what the stock's edge or
/// another part leaves `place` past the part's open edges.
fn cut_short_of_the_radius(tool: &Tool, radius: f64, place: &str) -> String {
    format!(
        "The radius of \"{}\" is {} mm, and the stock's edge or another part leaves {place} less than that past the part's open edges: the tool leaves material on the part where those edges meet its walls. Move the part further from them, or choose a smaller tool.",
        tool.name,
        num(radius)
    )
}

/// Whether cutting `through` right through the stock leaves it in more than
/// one piece: an island inside a shape, or a strip across the stock.
fn cuts_loose(project: &Project, through: &[Region]) -> bool {
    let Some(design) = project.design.as_ref() else {
        return false;
    };
    let (width, height) = design.placed_size();
    let stock = Region::new(vec![
        [0.0, 0.0],
        [width, 0.0],
        [width, height],
        [0.0, height],
    ]);
    // Slivers thinner than the simulation sees are not pieces.
    let pieces = difference(&stock, through);
    pieces
        .iter()
        .filter(|r| total_area(std::slice::from_ref(r)) > 0.01)
        .count()
        > 1
}

/// How many pieces a cut right through a `width` × `height` board frees
/// from the rest. The tool's centre runs round `rings` and along `lines`,
/// taking out `radius` on either side, but for the tabs, each given as
/// points along the track it leaves standing: a tab holds together what
/// runs beside it on either side.
fn freed(
    (width, height): (f64, f64),
    rings: &[Vec<Point>],
    lines: &[Vec<Point>],
    radius: f64,
    tabs: &[Vec<Point>],
) -> usize {
    let board = Region::new(vec![
        [0.0, 0.0],
        [width, 0.0],
        [width, height],
        [0.0, height],
    ]);
    let mut cut = stroke(rings, true, radius);
    cut.extend(stroke(lines, false, radius));
    // Slivers thinner than the simulation sees are not pieces.
    let pieces: Vec<Region> = difference(&board, &cut)
        .into_iter()
        .filter(|r| r.area() > 0.01)
        .collect();
    let mut held: Vec<usize> = (0..pieces.len()).collect();
    fn root(held: &mut [usize], mut i: usize) -> usize {
        while held[i] != i {
            held[i] = held[held[i]];
            i = held[i];
        }
        i
    }
    // Each ring of each piece with the box round it: only those near a tab
    // are measured, though the stock round the parts has a ring for each.
    let reach = radius + 0.05;
    let rings_of: Vec<Vec<(&Vec<Point>, [f64; 4])>> = pieces
        .iter()
        .map(|piece| {
            piece
                .rings()
                .map(|ring| {
                    (
                        ring,
                        extent(&[Region::new(ring.clone())]).unwrap_or_default(),
                    )
                })
                .collect()
        })
        .collect();
    let near = |i: usize, q: Point| {
        rings_of[i].iter().any(|(ring, b)| {
            q[0] > b[0] - reach
                && q[0] < b[2] + reach
                && q[1] > b[1] - reach
                && q[1] < b[3] + reach
                && (0..ring.len())
                    .any(|k| point_segment_distance(q, ring[k], ring[(k + 1) % ring.len()]) < reach)
        })
    };
    for tab in tabs {
        // The pieces whose edge runs beside the tab, along half of it at
        // least: a corner that touches it by a hair is not held.
        let mut beside = (0..pieces.len()).filter(|&i| {
            let along = tab.iter().filter(|q| near(i, **q)).count();
            2 * along >= tab.len().max(1)
        });
        if let Some(first) = beside.next() {
            for other in beside {
                let (a, b) = (root(&mut held, first), root(&mut held, other));
                held[a] = b;
            }
        }
    }
    let apart = (0..pieces.len())
        .filter(|&i| root(&mut held, i) == i)
        .count();
    apart.saturating_sub(1)
}

/// The rectangle a facing covers: the whole stock without shapes, else the
/// rectangle around the shapes grown by the margin.
fn facing_rect(regions: &[Region], stock: (f64, f64), margin: f64) -> [f64; 4] {
    match extent(regions) {
        Some(b) => [b[0] - margin, b[1] - margin, b[2] + margin, b[3] + margin],
        None => [0.0, 0.0, stock.0, stock.1],
    }
}

/// A rectangle grown by `by` on every side, or shrunk by less than 0.
fn grown(rect: [f64; 4], by: f64) -> [f64; 4] {
    [rect[0] - by, rect[1] - by, rect[2] + by, rect[3] + by]
}

/// How far past the edge of its area a facing's tool's centre goes, mm,
/// when it stops past the edge; 0 when it stops on it or inside the area,
/// and for any other step.
fn facing_past(task: &Task) -> f64 {
    match task {
        Task::Facing {
            stop: FacingStop::Past,
            stop_past,
            ..
        } => *stop_past,
        _ => 0.0,
    }
}

/// How far beyond the rectangle around its shapes a facing reaches: its own
/// margin, or, when it takes it from the inlays, the widest plug margin of
/// the inlays its shapes belong to. 0 for any other step.
pub fn facing_margin(project: &Project, step: &Step) -> f64 {
    let Task::Facing {
        margin,
        margin_auto,
        ..
    } = &step.task
    else {
        return 0.0;
    };
    if !*margin_auto {
        return *margin;
    }
    project
        .steps
        .iter()
        .filter(|other| {
            other
                .region_ids
                .iter()
                .any(|id| step.region_ids.contains(id))
        })
        .filter_map(|other| match &other.task {
            Task::Vcarve { plug_margin, .. } => Some(*plug_margin),
            Task::Flat {
                insert_margin,
                insert_style: InsertStyle::Backer,
                ..
            } => Some(*insert_margin),
            _ => None,
        })
        .reduce(f64::max)
        .unwrap_or(*margin)
}

/// Where a facing cuts and where it starts: its rectangle on the stock, and
/// how far above the surface its first pass begins. That height is the one
/// the facing gives, or the one the list gives when it is to be taken from
/// there. `None` for any other step. The rectangle is the area, grown by how
/// far the tool's centre goes past its edge when it stops past it.
pub fn facing_start(project: &Project, step_id: &str) -> Option<([f64; 4], f64)> {
    let design = project.design.as_ref()?;
    let index = project.steps.iter().position(|j| j.id == step_id)?;
    let step = &project.steps[index];
    let Task::Facing {
        above, above_auto, ..
    } = &step.task
    else {
        return None;
    };
    let rect = grown(
        facing_rect(
            &design.placed_regions(&step.region_ids),
            design.placed_size(),
            facing_margin(project, step),
        ),
        facing_past(&step.task),
    );
    let above = if *above_auto {
        standing_in(project, index, rect)
    } else {
        *above
    };
    Some((rect, above))
}

/// How far glued-in material stands above the surface within `rect` when the
/// list has got to entry `index`, by the inlays' own numbers: the highest of
/// the plugs and inserts glued in before it whose blanks reach into the
/// rectangle, each as an earlier facing over it has left it.
fn standing_in(project: &Project, index: usize, rect: [f64; 4]) -> f64 {
    let Some(design) = &project.design else {
        return 0.0;
    };
    let overlap =
        |a: &[f64; 4], b: &[f64; 4]| a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3];
    let mut standing: Vec<(&str, [f64; 4], f64)> = Vec::new();
    for step in &project.steps[..index] {
        match &step.task {
            Task::Glue { inlay_id } => {
                let Some(inlay) = project.steps.iter().find(|j| &j.id == inlay_id) else {
                    continue;
                };
                let (height, margin) = match &inlay.task {
                    Task::Vcarve {
                        plug_thickness,
                        engagement_depth,
                        plug_margin,
                        ..
                    } => (plug_thickness - engagement_depth, *plug_margin),
                    Task::Flat {
                        insert_thickness,
                        pocket_depth,
                        insert_margin,
                        insert_style,
                        ..
                    } => (
                        insert_thickness - pocket_depth,
                        // Loose inserts have no blank around them.
                        if *insert_style == InsertStyle::Backer {
                            *insert_margin
                        } else {
                            0.0
                        },
                    ),
                    _ => continue,
                };
                // Its pocket may be cut into a surface below the stock's.
                let height = height - inlay.task.inlay_start();
                if let Some(b) = extent(&design.placed_regions(&inlay.region_ids)) {
                    if height > 0.0 {
                        standing.push((
                            inlay_id.as_str(),
                            [b[0] - margin, b[1] - margin, b[2] + margin, b[3] + margin],
                            height,
                        ));
                    }
                }
            }
            // One whose tool stays inside its area leaves material in its corners
            // and beyond it: reasoned about without the stock, it is taken to
            // lower nothing, so that a later cut starts in the air, not in
            // what it left.
            Task::Facing {
                stop: FacingStop::Inside,
                ..
            } => {}
            Task::Facing {
                depth, start_depth, ..
            } => {
                let faced = grown(
                    facing_rect(
                        &design.placed_regions(&step.region_ids),
                        design.placed_size(),
                        facing_margin(project, step),
                    ),
                    facing_past(&step.task),
                );
                for (_, blank, height) in &mut standing {
                    // One that starts below the surface takes off nothing
                    // that stands above it: it expects that material gone.
                    if overlap(blank, &faced) && *start_depth <= 0.0 {
                        *height = height.min((-depth).max(0.0));
                    }
                }
            }
            // Sawn off: what the saw left is what stands.
            Task::Saw { inlay_id, leave } => {
                for (id, _, height) in &mut standing {
                    if *id == inlay_id.as_str() {
                        *height = height.min(*leave);
                    }
                }
            }
            _ => {}
        }
    }
    standing
        .iter()
        .filter(|(_, blank, _)| overlap(blank, &rect))
        .map(|(_, _, height)| *height)
        .fold(0.0, f64::max)
}

/// Facing: an area milled flat with an end mill, from `above` the stock's
/// surface down to the step's depth below it. Without shapes the area is the
/// whole stock; with shapes, the rectangle around them grown by `margin`.
/// Where the tool stops is `stop`, with how far past the edge it goes: on the
/// edge, its centre goes right to the edge of the area, so no wall is left
/// around it above the surface; inside, its edge does, and its corners are
/// left round; past it, its centre goes that far beyond.
fn facing(
    ctx: &mut Context,
    regions: &[Region],
    stock: (f64, f64),
    above: f64,
    margin: f64,
    (stop, past): (FacingStop, f64),
    tool_id: Option<&str>,
) -> Option<Cut> {
    let depth = ctx.depth;
    let start = ctx.start;
    if start > 0.0 && start >= depth {
        ctx.errors.push(format!(
            "The facing starts {} mm deep, but it ends only {} mm deep. Start it higher.",
            num(start),
            num(depth)
        ));
        return None;
    }
    let total = above + depth;
    if total <= 0.0 {
        ctx.errors.push(
            "There is nothing to face: give the material above the surface, a depth below it, or both."
                .into(),
        );
        return None;
    }
    let (tool, cutting) = ctx.tool(tool_id, ToolKind::FlatEnd, "an end mill")?;
    if !ctx.errors.is_empty() {
        return None;
    }
    let radius = tool.diameter / 2.0;
    // With shapes, the rectangle around them: a plug's blank is one, whatever
    // the shapes on it.
    let whole = regions.is_empty();
    let rect = facing_rect(regions, stock, margin);
    let [x0, y0, x1, y1] = rect;
    let wanted = vec![Region::new(vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]])];
    // How far beyond the area the tool's centre goes, and its edge.
    let centre_beyond = stop.centre_beyond(past, radius);
    let reach = centre_beyond + radius;
    let where_to = match stop {
        // The tool's edge stays in the area.
        FacingStop::Inside => {
            let inside = centres(&wanted, &[], tool.diameter);
            // An area as wide as the tool, give or take a thousandth, leaves
            // its centre no room but a line: it is given that thousandth, for
            // one pass down the middle.
            const EXACT: f64 = 0.001;
            if inside.is_empty() && (x1 - x0).min(y1 - y0) >= tool.diameter - EXACT {
                centres(&offset(&wanted, EXACT), &[], tool.diameter)
            } else {
                inside
            }
        }
        // Cleared as an area one radius larger, the tool's centre covers
        // `wanted`, or the rectangle that far past it.
        FacingStop::Edge => centres(&offset(&wanted, radius), &[], tool.diameter),
        FacingStop::Past => {
            let [a, b, c, d] = grown(rect, past);
            let beyond = vec![Region::new(vec![[a, b], [c, b], [c, d], [a, d]])];
            centres(&offset(&beyond, radius), &[], tool.diameter)
        }
    };
    if where_to.is_empty() {
        if stop == FacingStop::Inside {
            ctx.errors.push(format!(
                "\"{}\" ({} mm) is too wide to stay inside the area, {} by {} mm. Let the tool stop on the edge, or choose a smaller end mill.",
                tool.name,
                num(tool.diameter),
                num(x1 - x0),
                num(y1 - y0)
            ));
        }
        return None;
    }

    let safe = ctx.setup().safe_height;
    let number = ctx.project.machine.first_tool;
    let mut path = ctx.path();
    path.start_tool(number, cutting.rpm);
    // The area has no walls: straight passes need no pass round its edge.
    // Below the surface the passes start at `start`; above it, at the
    // surface, and are lifted below.
    let params = ClearParams {
        start,
        helix: ctx.setup().helix,
        ..clear_params(tool, &cutting, total, ctx.ramp_slope())
    };
    match ctx.pattern {
        Pattern::Offset => clear_centres(&mut path, &where_to, &params),
        Pattern::Raster => raster_centres(&mut path, &where_to, &params, false, ctx.direction),
    };
    ctx.helices.add(path.helices());
    let mut moves = path.finish();
    // Worked out as if the top of the standing material were the surface: lift it there.
    if above > 0.0 {
        for m in &mut moves {
            match m {
                Move::Rapid { to } | Move::Feed { to, .. } | Move::Arc { to, .. } => to[2] += above,
                Move::RapidXy { .. }
                | Move::ToolChange { .. }
                | Move::SpindleOn { .. }
                | Move::SpindleOff
                | Move::Dwell { .. }
                | Move::Comment { .. } => {}
            }
        }
        ctx.notes.push(if depth < 0.0 {
            format!(
                "All {} mm are cut above the stock's surface, and the cut ends {} mm above it. The tool travels {} mm above the surface.",
                num(total),
                num(-depth),
                num(safe + above)
            )
        } else {
            format!(
                "The first {} mm are cut above the stock's surface. The tool travels {} mm above the surface.",
                num(above),
                num(safe + above)
            )
        });
    }
    match (stop, whole) {
        (FacingStop::Inside, true) => ctx.notes.push(format!(
            "The tool stays on the stock: it leaves the stock's corners uncut, round to {} mm.",
            num(radius)
        )),
        (FacingStop::Inside, false) => ctx.notes.push(format!(
            "The tool stays inside the area: nothing beyond it is cut, and its corners are left round to {} mm.",
            num(radius)
        )),
        (_, true) => ctx.before.push(format!(
            "Keep clamps below the surface or out of the way: the tool runs {} mm out over every edge of the stock.",
            num(reach)
        )),
        (FacingStop::Edge, false) => ctx.notes.push(format!(
            "The tool's centre goes to the edge of the area, so it cuts up to {} mm beyond it.",
            num(radius)
        )),
        (FacingStop::Past, false) => ctx.notes.push(format!(
            "The tool's centre goes {} mm past the edge of the area, so it cuts up to {} mm beyond it.",
            num(past),
            num(reach)
        )),
    }
    if stop == FacingStop::Inside && above > 0.0 {
        ctx.notes.push(
            "The material standing above the surface is left in the corners of the area, and wherever it reaches beyond the area."
                .into(),
        );
    }
    Some(Cut {
        tools: vec![ProgramTool {
            number,
            tool: tool.clone(),
        }],
        moves,
        // Over the area and as far as the tool reaches beyond it, and a
        // little over for the grid the simulation runs on.
        gone: (start > 0.0).then(|| {
            let reached = if stop == FacingStop::Edge {
                offset(&wanted, radius + 0.2)
            } else {
                // Round the rectangle the tool's centre covers.
                let [a, b, c, d] = grown(rect, centre_beyond);
                offset(
                    &[Region::new(vec![[a, b], [c, b], [c, d], [a, d]])],
                    radius + 0.2,
                )
            };
            Gone::over(&reached, start)
        }),
        // What of the area is cut: all of it on the edge and past it, and
        // inside it, all but its corners, left round to the tool's radius.
        pocket: if stop == FacingStop::Inside {
            offset(&where_to, radius)
        } else {
            wanted
        },
        ..Cut::default()
    })
}

/// The pocket of an inlay worked out at the surface, lowered by `start` into
/// a surface below it: every move but those at the travel height, which
/// stays where it is. Its file alone is simulated with the material above that
/// surface gone over `blank`. A rapid comes down into it only where all the
/// tool that is below the stock's surface is over `cleared`, where that material
/// is surely gone, give or take how far the path may lie off its track;
/// elsewhere it stops at the plunge height above the surface, and the
/// plunge feed that follows takes the tool on down.
fn lower_pocket(
    mut cut: Cut,
    start: f64,
    setup: Setup,
    blank: Vec<Region>,
    cleared: &[Region],
) -> Cut {
    let safe = setup.safe_height;
    let above = setup.plunge_clearance.min(safe);
    let profiles: HashMap<u32, ToolProfile> = cut
        .tools
        .iter()
        .map(|t| (t.number, ToolProfile::of(&t.tool)))
        .collect();
    let mut tool: Option<&ToolProfile> = None;
    for m in &mut cut.moves {
        match m {
            Move::ToolChange { number } => tool = profiles.get(number),
            Move::Rapid { to } if to[2] < safe - 1e-9 => {
                to[2] -= start;
                let reach = tool.map_or(f64::INFINITY, |t| reach_at(t, -to[2]));
                let at = [to[0], to[1]];
                let over = cleared
                    .iter()
                    .any(|r| r.contains(at) && r.distance_to_boundary(at) >= reach - ROUNDING_ROOM);
                if to[2] < above && !over {
                    to[2] = above;
                }
            }
            Move::Feed { to, .. } | Move::Arc { to, .. } if to[2] < safe - 1e-9 => to[2] -= start,
            _ => {}
        }
    }
    cut.gone = Some(Gone::over(&blank, start));
    cut
}

/// How far from its axis a tool reaches at `height` above its tip, mm.
fn reach_at(tool: &ToolProfile, height: f64) -> f64 {
    if tool.slope > 0.0 && tool.round == 0.0 {
        (tool.tip_radius + height.max(0.0) / tool.slope).min(tool.radius)
    } else {
        tool.radius
    }
}

/// What of an inlay rests on the surface its pocket is cut into: the plug's
/// blank, the rectangle around the shapes grown by its margin, or loose
/// inserts, inside their pockets. The material above must be gone over it.
///
/// Gives where the file alone is simulated with that material gone, a little
/// over for the grid the simulation runs on: the blank, or the pockets the
/// tools cut, `pocket`, rounded inside corners and all. And where it is
/// surely gone, for the tools to come down fast into: the blank, or the
/// drawing grown by half the allowance, as an earlier pocket with sharp
/// inside corners may have left it.
fn inlay_blank(regions: &[Region], pocket: &[Region], task: &Task) -> (Vec<Region>, Vec<Region>) {
    let margin = match task {
        Task::Vcarve { plug_margin, .. } => *plug_margin,
        Task::Flat {
            insert_style: InsertStyle::Backer,
            insert_margin,
            ..
        } => *insert_margin,
        Task::Flat { allowance, .. } => {
            return (offset(pocket, 0.2), offset(regions, allowance / 2.0))
        }
        _ => 0.0,
    };
    let blank = match extent(regions) {
        Some([x0, y0, x1, y1]) => {
            let m = margin + 0.2;
            vec![Region::new(vec![
                [x0 - m, y0 - m],
                [x1 + m, y0 - m],
                [x1 + m, y1 + m],
                [x0 - m, y1 + m],
            ])]
        }
        None => Vec::new(),
    };
    (blank.clone(), blank)
}

/// How much wider than the tool the material counted as gone above a start
/// depth is, mm: on each side, as far as the file's path may lie off the
/// track it was made from, by the arcs fitted to it, the points left out of
/// it and the rounding of its places.
const ROUNDING_ROOM: f64 = 2.0 * (ARC_FIT_TOLERANCE + THIN_TOLERANCE + 0.001);

/// The tabs a step puts where they are wanted, by hand, or the stretches it
/// keeps free of those worked out, as they sit on the stock, each with
/// the shape it is on and whether it is on one of the shape's holes.
#[derive(Debug, Default)]
struct Places {
    /// The tabs are put by hand: `at` are all of them. Else `free`.
    by_hand: bool,
    at: Vec<(u32, Point, bool)>,
    free: Vec<(u32, Vec<Point>, bool)>,
    /// How many are on no shape the step cuts, or past the end of the
    /// shape's outline, or on a hole it does not have: placed tabs, and
    /// stretches kept free.
    gone_at: usize,
    gone_free: usize,
}

impl Places {
    /// Of a contour or a flat inlay with tabs, cutting the shapes `cut`.
    fn of(project: &Project, step: &Step, cut: &[u32]) -> Places {
        let mut out = Places {
            by_hand: step.task.tabs_by() == Some(TabsBy::Hand),
            ..Places::default()
        };
        let (at, free) = step.task.placed_tabs();
        let design = project.design.as_ref();
        for t in at {
            match design
                .filter(|_| cut.contains(&t.shape))
                .and_then(|d| d.placed_point(t.shape, t.ring, t.at))
            {
                Some(q) => out.at.push((t.shape, q, t.ring > 0)),
                None => out.gone_at += 1,
            }
        }
        for t in free {
            match design
                .filter(|_| cut.contains(&t.shape))
                .and_then(|d| d.placed_stretch(t.shape, t.ring, t.from, t.to))
            {
                Some(run) => out.free.push((t.shape, run, t.ring > 0)),
                None => out.gone_free += 1,
            }
        }
        out
    }

    /// Those on the shapes `ids`, in the coordinates `to` takes a point of
    /// the stock to.
    fn on(&self, ids: &[u32], to: impl Fn(Point) -> Point) -> Placed {
        let mut out = Placed {
            by_hand: self.by_hand,
            ..Placed::default()
        };
        for (id, q, hole) in &self.at {
            if ids.contains(id) {
                if *hole { &mut out.hole_at } else { &mut out.at }.push(to(*q));
            }
        }
        for (id, run, hole) in &self.free {
            if ids.contains(id) {
                let run = run.iter().map(|q| to(*q)).collect();
                if *hole { &mut out.hole_free } else { &mut out.free }.push(run);
            }
        }
        out
    }
}

/// What is to be said of tabs put where they are wanted, and of the parts
/// they hold, counted over a file's cuts.
#[derive(Debug, Default)]
struct TabsSaid {
    /// Placed tabs, and stretches kept free, on no shape the step cuts or
    /// past the end of the shape's outline.
    gone_at: usize,
    gone_free: usize,
    /// Those found on their shapes, but too far from every outline of the
    /// cut to stand on one.
    far_at: usize,
    far_free: usize,
    /// Those on a hole the cut does not have, as one another of the step's
    /// shapes covers.
    uncut_at: usize,
    uncut_free: usize,
    /// Outlines left without tabs for want of room between them.
    crowded: usize,
    /// Parts held by one tab.
    single: usize,
    /// Tabs of which less than half is left by the cut beside them.
    cut_into: usize,
    /// Placed tabs on a cut that leaves no tabs.
    idle: usize,
    /// Outlines cut right through with tabs put by hand, and none put on
    /// them.
    unplaced: usize,
    /// The tabs are put by hand, and none is.
    none_placed: bool,
}

impl TabsSaid {
    fn of(places: &Places) -> TabsSaid {
        TabsSaid {
            gone_at: places.gone_at,
            gone_free: places.gone_free,
            none_placed: places.by_hand && places.at.is_empty() && places.gone_at == 0,
            ..TabsSaid::default()
        }
    }

    /// What a report says, of a cut right through or not: only through
    /// one does an outline with no tab put on it come loose.
    fn add(&mut self, report: &ProfileReport, through: bool) {
        self.far_at += report.placed_lost;
        self.far_free += report.free_lost;
        self.uncut_at += report.uncut_at;
        self.uncut_free += report.uncut_free;
        self.crowded += report.crowded;
        self.single += report.tabs.iter().filter(|n| **n == 1).count();
        self.cut_into += report.cut_into;
        if through {
            self.unplaced += report.unplaced;
        }
    }

    /// One short line for each.
    fn say(&self, warnings: &mut Vec<String>) {
        let line = |n: usize, one: &str, many: String| -> Option<String> {
            match n {
                0 => None,
                1 => Some(one.to_string()),
                _ => Some(many),
            }
        };
        let gone_at = self.gone_at;
        let gone_free = self.gone_free;
        let far_at = self.far_at;
        let far_free = self.far_free;
        let uncut_at = self.uncut_at;
        let uncut_free = self.uncut_free;
        let crowded = self.crowded;
        let single = self.single;
        let cut_into = self.cut_into;
        let idle = self.idle;
        // By hand with none put at all, said once for the whole cut.
        let unplaced = if self.none_placed { 0 } else { self.unplaced };
        warnings.extend(
            [
                (self.none_placed && self.unplaced > 0)
                    .then(|| "No tabs are placed: nothing holds what the cut frees.".to_string()),
                line(
                    unplaced,
                    "An outline has no tab placed on it: nothing holds what it frees.",
                    format!("{unplaced} outlines have no tab placed on them: nothing holds what they free."),
                ),
                line(
                    gone_at,
                    "A placed tab is on a shape this step no longer cuts, or past the end of its outline: place it again.",
                    format!("{gone_at} placed tabs are on shapes this step no longer cuts, or past the ends of their outlines: place them again."),
                ),
                line(
                    far_at,
                    "A placed tab is too far from the cut to be left: place it again.",
                    format!("{far_at} placed tabs are too far from the cut to be left: place them again."),
                ),
                line(
                    uncut_at,
                    "A placed tab is on a hole this step does not cut, as another of its shapes covers it: place it again.",
                    format!("{uncut_at} placed tabs are on holes this step does not cut, as other shapes of it cover them: place them again."),
                ),
                line(
                    gone_free,
                    "A stretch kept free of tabs is on a shape this step no longer cuts, or past the end of its outline: set it again.",
                    format!("{gone_free} stretches kept free of tabs are on shapes this step no longer cuts, or past the ends of their outlines: set them again."),
                ),
                line(
                    far_free,
                    "A stretch kept free of tabs is too far from the cut: set it again.",
                    format!("{far_free} stretches kept free of tabs are too far from the cut: set them again."),
                ),
                line(
                    uncut_free,
                    "A stretch kept free of tabs is on a hole this step does not cut, as another of its shapes covers it.",
                    format!("{uncut_free} stretches kept free of tabs are on holes this step does not cut, as other shapes of it cover them."),
                ),
                line(
                    crowded,
                    "An outline has no room for the tool between its tabs, so none are left on it.",
                    format!("{crowded} outlines have no room for the tool between their tabs, so none are left on them."),
                ),
                line(
                    idle,
                    "A placed tab is on a cut that leaves no tabs.",
                    format!("{idle} placed tabs are on cuts that leave no tabs."),
                ),
                line(
                    single,
                    "A part is held by one tab only.",
                    format!("{single} parts are held by one tab only."),
                ),
                line(
                    cut_into,
                    "A tab is cut into by the cut beside it.",
                    format!("{cut_into} tabs are cut into by the cut beside them."),
                ),
            ]
            .into_iter()
            .flatten(),
        );
    }
}

/// The tabs of a report, as [`TabLeft`]s, each point taken by `back` to the
/// stock.
fn tabs_left(report: &ProfileReport, back: impl Fn(Point) -> Point) -> Vec<TabLeft> {
    report
        .tabs_lifted
        .iter()
        .zip(&report.tabs_placed)
        .zip(&report.tabs_outline)
        .filter(|((line, _), _)| line.len() >= 2)
        .map(|((line, &placed), outline)| {
            let line: Vec<Point> = line.iter().map(|q| back(*q)).collect();
            TabLeft {
                outline: outline.iter().map(|q| back(*q)).collect(),
                at: halfway(&line),
                placed,
            }
        })
        .collect()
}

/// The point halfway along a line.
fn halfway(line: &[Point]) -> Point {
    let total: f64 = line.windows(2).map(|w| distance(w[0], w[1])).sum();
    let mut left = total / 2.0;
    for w in line.windows(2) {
        let d = distance(w[0], w[1]);
        if d >= left && d > 0.0 {
            let t = left / d;
            return [w[0][0] + (w[1][0] - w[0][0]) * t, w[0][1] + (w[1][1] - w[0][1]) * t];
        }
        left -= d;
    }
    line.last().copied().unwrap_or([0.0, 0.0])
}


/// A contour: an end mill, a ball end mill or a V-bit taken along the outlines of the shapes, outside
/// them, inside them or on them, down to the step's depth or right through
/// the stock. Band by band, each from its start, where the material above is
/// gone already, to its depth, on its side: the shallowest first, those
/// right through the stock last, with one tool. The open lines go with the
/// last band, which is the only one of a step on drawn shapes.
fn contour(
    ctx: &mut Context,
    bands: &[Band],
    lines: &[Vec<Point>],
    tabs: bool,
    tool_id: Option<&str>,
) -> Option<Cut> {
    let regions: Vec<Region> = bands.iter().flat_map(|b| b.regions.iter().cloned()).collect();
    let tied = ctx.step.from_model.is_some();
    // An open line has no inside and no outside. With one among the shapes
    // the whole contour runs on the line: one step cuts one way.
    if let Some(band) = bands.iter().find(|b| b.side != Side::On) {
        if !lines.is_empty() && !regions.is_empty() {
            // Said, since the shapes come out a tool's radius off from what
            // the step's own side would give.
            ctx.warnings.push(format!(
                "The shapes are cut on their outlines, not {} them: an open line is among them, and one contour cuts one way. Put them in a contour of their own to cut {} them.",
                if band.side == Side::Inside { "inside" } else { "outside" },
                if band.side == Side::Inside { "inside" } else { "outside" }
            ));
        }
    }
    let bands: Vec<Band> = bands
        .iter()
        .map(|b| Band {
            side: if lines.is_empty() { b.side } else { Side::On },
            ..b.clone()
        })
        .collect();
    let through = bands.iter().any(|b| b.through);
    // How far past the stock's bottom a band right through goes: the step's
    // through cut, or of a shape of the part, to the depth typed for it.
    // A depth typed a hair short of the bottom still counts as through: it
    // goes no distance past it.
    let (thickness, through_cut) = (ctx.project.base.thickness, ctx.setup().through_cut);
    let typed_of = move |band: &Band| tied && (band.depth - (thickness + through_cut)).abs() > 1e-9;
    let past_of = move |band: &Band| {
        if typed_of(band) {
            (band.depth - thickness).max(0.0)
        } else {
            through_cut
        }
    };
    let past = bands
        .iter()
        .filter(|b| b.through)
        .map(past_of)
        .fold(0.0, f64::max);
    let typed_through = bands.iter().any(|b| b.through && typed_of(b));
    let chosen = tool_id.and_then(|id| ctx.project.tools.iter().find(|t| t.id == id));
    // A V-bit and a ball end mill cut a groove along the way, as wide as
    // its depth makes it, to a depth and without tabs.
    let grooving = chosen.and_then(|t| groove_kind(t.kind));
    let engraving = grooving.is_some();
    let vbit = chosen.is_some_and(|t| t.kind == ToolKind::VBit);
    let depth = ctx.depth;
    // An end mill whose cutting edges are shorter than the cut is deep is held to
    // the wood that really stands beside it, where the stock is known and
    // every step above could be made: below, once its path is known. A ball
    // end mill is held to its flutes as an end mill is.
    let flutes = chosen.filter(|_| !vbit).and_then(|tool| tool.flute_length);
    let on_the_stock = ctx.stock.filter(|stock| stock.whole && flutes.is_some_and(|flutes| depth > flutes));
    if vbit || (engraving && through) || on_the_stock.is_some() {
        // A cone is not held to its flute length as a cylinder is: how deep
        // it may go is checked below, against the height of its cone. A
        // ball sent through the stock is refused that, below.
        ctx.depth = 0.0;
    }
    let found = ctx.tool(
        tool_id,
        match grooving {
            Some((kind, _)) => kind,
            None => ToolKind::FlatEnd,
        },
        "an end mill, a ball end mill or a V-bit",
    );
    ctx.depth = depth;
    let (tool, cutting) = found?;
    if !ctx.errors.is_empty() || (regions.is_empty() && lines.is_empty()) {
        return None;
    }
    if let Some((_, kind)) = grooving.filter(|_| through || tabs) {
        if through {
            ctx.errors.push(format!(
                "\"{}\" is {kind}, which does not cut through the stock. Give the cut a depth.",
                tool.name
            ));
        }
        if tabs {
            ctx.errors.push(format!(
                "\"{}\" is {kind}, which leaves no tabs. Turn the tabs off.",
                tool.name
            ));
        }
        return None;
    }
    // Half the width of what the tool cuts at the level each band's cut
    // starts from: an end mill's own, a V-bit's or a ball's as wide as its
    // depth makes it.
    let mut radii: Vec<f64> = Vec::new();
    for band in &bands {
        let (depth, start) = (band.depth, band.start);
        radii.push(if engraving && !vbit {
            // A ball end mill deeper than its ball cuts with its straight
            // flutes, as wide as it is, and is held to them as an end mill is.
            tool.cutting_width_at((depth - start).max(0.0)) / 2.0
        } else if engraving {
            let (half, tip) = vbit_shape(tool);
            let reach = edge_bit(tool).map_or(f64::INFINITY, |b| b.cut_height());
            if depth - start > reach + 1e-9 {
                ctx.errors.push(format!(
                    "The cut goes {} mm deep, but the cutting edges of \"{}\" only reach {} mm up from its tip.",
                    num(depth - start),
                    tool.name,
                    num((reach * 100.0).floor() / 100.0)
                ));
                return None;
            }
            tip + (depth - start).max(0.0) * half.tan()
        } else {
            tool.diameter / 2.0
        });
    }
    let wide = if engraving {
        format!("the line \"{}\" cuts is wide", tool.name)
    } else {
        format!("\"{}\" is wide", tool.name)
    };
    // Shapes cut round outside, at whatever depth, are to leave the tool a
    // way between them.
    let (outside, radius): (Vec<Region>, f64) = bands.iter().zip(&radii).fold(
        (Vec::new(), 0.0),
        |(mut regions, most), (band, radius)| {
            if band.side != Side::Outside {
                return (regions, most);
            }
            regions.extend(band.regions.iter().cloned());
            (regions, f64::max(most, *radius))
        },
    );
    if !outside.is_empty() && offset(&outside, radius).len() < outside.len() {
        ctx.errors.push(format!(
            "Two of the shapes are closer together than {wide} ({} mm), so it cannot pass between them. Move them apart, use a smaller tool, or cut them in separate operations.",
            num(2.0 * radius)
        ));
        return None;
    }
    // Where the tool's centre runs: of each band, round each of its areas.
    let mut tracks: Vec<Vec<Vec<Region>>> = Vec::new();
    for (band, &radius) in bands.iter().zip(&radii) {
        let delta = match band.side {
            Side::Outside => radius,
            Side::Inside => -radius,
            Side::On => 0.0,
        };
        let its: Vec<Vec<Region>> = band
            .regions
            .iter()
            .map(|r| offset(std::slice::from_ref(r), delta))
            .collect();
        if its.iter().any(Vec::is_empty) {
            ctx.errors.push(format!(
                "{} ({} mm) is too wide to run inside {}.",
                if engraving {
                    format!("The line \"{}\" cuts", tool.name)
                } else {
                    format!("\"{}\"", tool.name)
                },
                num(2.0 * radius),
                match (tied, band.shapes.as_slice()) {
                    (true, [one]) => format!("shape {one}"),
                    (true, many) => format!("one of {}", crate::heights::list_of_shapes(many)),
                    (false, _) if regions.len() == 1 => "the shape".into(),
                    (false, _) => "one of the shapes".into(),
                }
            ));
            return None;
        }
        tracks.push(its);
    }
    // What the tool cannot reach of the outlines: a hole or a gap narrower
    // than it, cut outside, a neck or a corner, cut inside. Corners rounded
    // to its radius go without saying; what lies further from where it runs
    // is said, as a pocket says what it cannot cut. Shape by shape: what
    // the tool leaves of each, and how much that differs from it. Of the
    // shapes cut outside, and of those cut inside, each said once.
    let mut reached: Vec<Region> = Vec::new();
    let (mut missed, mut beyond, mut widest) = ([0.0; 2], [0.0; 2], [0.0_f64; 2]);
    for ((band, its), &radius) in bands.iter().zip(&tracks).zip(&radii) {
        for (region, track) in band.regions.iter().zip(its) {
            match band.side {
                Side::Outside => {
                    let kept = offset(track, -radius);
                    missed[0] += total_area(&kept) - region.area();
                    beyond[0] += offset(&kept, -radius)
                        .iter()
                        .map(|deep| total_area(&difference(deep, std::slice::from_ref(region))))
                        .sum::<f64>();
                    widest[0] = widest[0].max(radius);
                    reached.extend(kept);
                }
                Side::Inside => {
                    let opened = offset(track, radius);
                    missed[1] += region.area() - total_area(&opened);
                    beyond[1] += total_area(&difference(region, &offset(&opened, radius)));
                    widest[1] = widest[1].max(radius);
                    reached.extend(opened);
                }
                Side::On => {}
            }
        }
    }
    let short = beyond.map(|b| b > 0.01);
    for (k, side) in [Side::Outside, Side::Inside].into_iter().enumerate() {
        if !short[k] {
            continue;
        }
        let radius = widest[k];
        let who = if engraving {
            format!("\"{}\" at this depth", tool.name)
        } else {
            format!("\"{}\"", tool.name)
        };
        // A V-bit's width at a depth is any number: to a hundredth.
        let round = |v: f64| {
            if engraving {
                num((v * 100.0).round() / 100.0)
            } else {
                num(v)
            }
        };
        let area = num((missed[k].max(0.0) * 10.0).round() / 10.0);
        ctx.warnings.push(if side == Side::Outside {
            format!(
                "{area} mm² is left on the shapes: {who} rounds their inside corners to a {} mm radius and cannot enter a hole or a gap narrower than {} mm. What is cut is dashed on the drawing.",
                round(radius),
                round(2.0 * radius)
            )
        } else {
            format!(
                "{area} mm² of the shapes is not cut: {who} rounds inside corners to a {} mm radius and cannot enter anything narrower than {} mm. What is cut is dashed on the drawing.",
                round(radius),
                round(2.0 * radius)
            )
        });
    }
    let cuttable = if short.contains(&true) {
        outlines(&reached)
    } else {
        Vec::new()
    };

    let setup = ctx.setup();
    let thickness = ctx.project.base.thickness;
    for band in &bands {
        let (depth, start) = (band.depth, band.start);
        if start >= depth.min(thickness) {
            ctx.errors.push(format!(
                "The cut starts {} mm deep, but {}. Start it higher.",
                num(start),
                if band.through {
                    format!("the stock is only {} mm thick", num(thickness))
                } else {
                    format!("it goes only {} mm deep", num(depth))
                }
            ));
            return None;
        }
    }
    // The open lines go with the last band.
    let last = bands.len().saturating_sub(1);
    let lines_of = |i: usize| if i == last { lines } else { &[][..] };
    open_edges_warning(ctx, &bands, tool, &radii);
    if engraving {
        // A V-bit goes straight down and round at each depth in turn: it
        // never ramps, and its line has no wall to finish. A ball's groove
        // is cut as a V-bit's line is.
        let number = ctx.project.machine.first_tool;
        let mut path = ctx.path();
        path.start_tool(number, cutting.rpm);
        let mut gone: Option<Gone> = None;
        for (i, (band, its)) in bands.iter().zip(&tracks).enumerate() {
            let (depth, start) = (band.depth, band.start);
            let span = depth - start;
            let passes = pass_count(span, cutting.stepdown);
            let depths: Vec<f64> = (1..=passes)
                .map(|k| span * k as f64 / passes as f64)
                .collect();
            for track in its {
                follow_depths(&mut path, track, &depths, start, cutting.feed, cutting.plunge);
                // A ball is held to its flutes as an end mill is, lap by
                // lap: round each ring, all the way, at each depth in turn.
                if !vbit {
                    let laps = track.iter().flat_map(|t| t.rings()).filter(|ring| ring.len() >= 2).map(|ring| Laps {
                        along: vec![ring.iter().chain(ring.first()).copied().collect()],
                        over: Vec::new(),
                        tab_top: depth,
                        from: start,
                        to: depth,
                        laps: passes,
                    });
                    ctx.laps.extend(laps.map(|laps| (i, laps)).collect::<Vec<_>>());
                }
            }
            let along = follow_line(
                &mut path,
                lines_of(i),
                &ProfileParams {
                    tool_diameter: 0.0,
                    depth,
                    start,
                    stepdown: cutting.stepdown,
                    feed: cutting.feed,
                    plunge: cutting.plunge,
                    tabs: None,
                    ramp: 0.0,
                    finish: 0.0,
                },
            );
            if !vbit {
                ctx.laps.extend(along.into_iter().map(|laps| (i, laps)));
            }
            // Above a start depth the whole cone has to pass: as wide as it is
            // at the surface, and a little over for the grid of the simulation.
            // A ball's, as wide as it cuts with its tip so deep.
            let body = if vbit {
                let (half, tip) = vbit_shape(tool);
                2.0 * (tip + depth * half.tan()).min(tool.diameter / 2.0)
            } else {
                tool.cutting_width_at(depth)
            };
            let above = body + 0.2;
            if start > 0.0 {
                // The file alone is simulated with that much gone: said, since
                // a pocket narrower than the cone would be cut into by it.
                let said = format!(
                    "Make sure the material above the start is gone at least {} mm wide along the line: \"{}\" is that wide at the surface.",
                    num((body * 100.0).ceil() / 100.0),
                    tool.name
                );
                if !ctx.before.contains(&said) {
                    ctx.before.push(said);
                }
                let strips = Gone {
                    strips: its.iter().map(|t| (t.clone(), above, start)).collect(),
                    areas: Vec::new(),
                    lines: vec![(lines_of(i).to_vec(), above, start)],
                    heights: Vec::new(),
                };
                gone = Some(match gone {
                    Some(gone) => gone.and(strips),
                    None => strips,
                });
            }
        }
        // A ball's flutes, as an end mill's, against the wood that really
        // stands beside its groove, as wide as the ball is.
        if let Some(stock) = ctx.stock.filter(|_| !vbit && stands_on_the_stock(ctx.project, ctx.step)) {
            let along = Along::of(stock.map, &bands, &ctx.laps, tool.diameter / 2.0);
            if on_the_stock.is_some() {
                match along.reaches(tool) {
                    Ok(counted) => ctx.counted.extend(counted),
                    Err(why) => ctx.errors.push(why),
                }
            }
            run_after(ctx, || along.above_the_starts());
            for counted in &ctx.counted {
                let more = Gone::over(&counted.over, counted.gone);
                gone = Some(match gone {
                    Some(gone) => gone.and(more),
                    None => more,
                });
            }
        }
        return Some(Cut {
            tools: vec![ProgramTool {
                number,
                tool: tool.clone(),
            }],
            moves: path.finish(),
            pocket: regions,
            gone,
            lines: lines.to_vec(),
            cuttable,
            ..Cut::default()
        });
    }
    let allowance = setup.finish_allowance;
    let radius = tool.diameter / 2.0;
    let number = ctx.project.machine.first_tool;
    let mut path = ctx.path();
    path.start_tool(number, cutting.rpm);
    // Tabs hold what a cut frees. On a part, only what is cut right
    // through is freed: nothing is left standing in a groove round an area.
    let tabbed = |band: &Band| tabs && (!tied || band.through);
    // Tabs put where they are wanted, on the shapes the bands cut.
    let cut_ids: Vec<u32> = bands.iter().flat_map(|b| b.shapes.iter().copied()).collect();
    let places = Places::of(ctx.project, ctx.step, &cut_ids);
    let mut said = TabsSaid::of(&places);
    // Those on shapes of a cut that leaves no tabs do nothing.
    said.idle = places
        .at
        .iter()
        .filter(|(id, _, _)| !bands.iter().any(|b| tabbed(b) && b.shapes.contains(id)))
        .count();
    let (mut short, mut kept_free, mut unplaced) = (false, 0, 0);
    let mut left_tabs: Vec<TabLeft> = Vec::new();
    let mut left = 0;
    let mut tabs_at: Vec<Vec<Point>> = Vec::new();
    let mut thick: Vec<f64> = Vec::new();
    let mut gone: Option<Gone> = None;
    for (i, (band, its)) in bands.iter().zip(&tracks).enumerate() {
        let (depth, start, regions) = (band.depth, band.start, &band.regions);
        // No thicker than half of what is cut, also in what a through cut has
        // left to cut below a deep start.
        let tab_thickness = if band.through {
            setup
                .tab_thickness_on(thickness)
                .min((thickness - start) / 2.0)
        } else {
            setup.tab_thickness.min((depth - start) / 2.0)
        };
        // Cutting down a little further from the material that stays leaves its edge
        // for one clean pass. Not where that would close the way between two
        // shapes, or leave the tool no room inside one.
        let further: Option<Vec<Vec<Region>>> = match band.side {
            _ if allowance <= 0.0 => None,
            Side::On => None,
            Side::Outside => (offset(regions, radius + allowance).len() >= regions.len()).then(|| {
                regions
                    .iter()
                    .map(|r| offset(std::slice::from_ref(r), radius + allowance))
                    .collect()
            }),
            Side::Inside => {
                let inner: Vec<Vec<Region>> = regions
                    .iter()
                    .map(|r| offset(std::slice::from_ref(r), -(radius + allowance)))
                    .collect();
                inner.iter().all(|t| !t.is_empty()).then_some(inner)
            }
        };
        let params = ProfileParams {
                tool_diameter: tool.diameter,
                depth,
                start,
                stepdown: cutting.stepdown,
                feed: cutting.feed,
                plunge: cutting.plunge,
                tabs: tabbed(band).then_some(Tabs {
                    height: tab_thickness + if band.through { past_of(band) } else { 0.0 },
                    width: setup.tab_width,
                    spacing: setup.tab_spacing,
                }),
                ramp: ctx.ramp_slope(),
                finish: allowance,
        };
        let placed = if tabbed(band) {
            places.on(&band.shapes, |q| q).cut_by(regions)
        } else {
            Placed::default()
        };
        let report = follow_with(&mut path, its, further.as_deref(), &params, &placed);
        said.add(&report, band.through);
        short |= report.short.contains(&true);
        kept_free += report.kept_free;
        unplaced += report.unplaced;
        left_tabs.extend(tabs_left(&report, |q| q));
        if let Some(step) = report.held {
            let note = held_finish(tool, allowance, step);
            if !ctx.notes.contains(&note) {
                ctx.notes.push(note);
            }
        }
        ctx.laps.extend(report.laps.into_iter().map(|laps| (i, laps)));
        // The lines after the outlines: a slot as wide as the tool, without tabs.
        let along = follow_line(&mut path, lines_of(i), &params);
        ctx.laps.extend(along.into_iter().map(|laps| (i, laps)));
        // Those on holes too, which hold what is in them.
        let these: usize = report.tabs.iter().sum::<usize>() + report.hole_tabs;
        if these > 0 && !thick.contains(&tab_thickness) {
            thick.push(tab_thickness);
        }
        left += these;
        tabs_at.extend(report.tabs_at);
        // Where the tool runs, down to where it starts. A hair wider than
        // the tool: the file's places are rounded to a thousandth, and a
        // cell on the very edge would else be material under a rapid move.
        if start > 0.0 {
            let strips = Gone {
                strips: its
                    .iter()
                    .chain(further.iter().flatten())
                    .map(|t| (t.clone(), tool.diameter + ROUNDING_ROOM, start))
                    .collect(),
                areas: Vec::new(),
                lines: vec![(lines_of(i).to_vec(), tool.diameter + ROUNDING_ROOM, start)],
                heights: Vec::new(),
            };
            gone = Some(match gone {
                Some(gone) => gone.and(strips),
                None => strips,
            });
        }
    }
    if let Some(stock) = ctx.stock.filter(|_| stands_on_the_stock(ctx.project, ctx.step)) {
        let along = Along::of(stock.map, &bands, &ctx.laps, radius);
        if on_the_stock.is_some() {
            match along.reaches(tool) {
                Ok(counted) => ctx.counted.extend(counted),
                Err(why) => ctx.errors.push(why),
            }
        }
        run_after(ctx, || along.above_the_starts());
        // Its file run by itself shows what it counts on gone.
        for counted in &ctx.counted {
            let more = Gone::over(&counted.over, counted.gone);
            gone = Some(match gone {
                Some(gone) => gone.and(more),
                None => more,
            });
        }
    }
    let held = bands.iter().any(|b| tabbed(b) && !b.regions.is_empty());
    said.say(&mut ctx.warnings);
    if tabs && left > 0 {
        thick.sort_by(f64::total_cmp);
        let (width, thick) = (
            num(setup.tab_width),
            thick.iter().map(|t| num(*t)).collect::<Vec<_>>().join(" to "),
        );
        ctx.notes.push(tabs_note(left, &width, &thick, CONTOUR_TABS));
    } else if held && unplaced > 0 {
        // Put by hand, and none put where it is cut through: said with the
        // warnings; none put on a groove needs no word.
    } else if held && (short || kept_free == 0 && said.crowded == 0 && said.cut_into == 0) {
        ctx.warnings
            .push("The outlines are too short for tabs, so none are left.".into());
    } else if held && kept_free > 0 {
        ctx.warnings
            .push("No tabs are left: the outlines are kept free of them.".into());
    } else if held {
        // The warnings said why: no room between them, or cut into.
    } else if tabs && tied {
        ctx.notes
            .push("No tabs are left: they hold what is cut right through, and nothing is.".into());
    }
    if through {
        // What is cut right through, and round what.
        let freeing: Vec<&Band> = bands.iter().filter(|b| b.through).collect();
        if freeing.iter().any(|b| !b.regions.is_empty()) && (!tabs || left == 0) {
            ctx.before.push("Hold what the cut frees down with tape: without tabs it comes loose on the last pass and can be thrown by the tool.".into());
        } else {
            // With tabs, what is cut round without one all the same: the
            // waste in a hole, an island, a part too small for tabs. A line
            // frees nothing by itself, but one that crosses itself, another
            // line or an outline closes round material.
            let rings: Vec<Vec<Point>> = bands
                .iter()
                .zip(&tracks)
                .filter(|(band, _)| band.through)
                .flat_map(|(_, its)| its.iter().flatten())
                .flat_map(|t| t.rings().cloned())
                .collect();
            let stock = ctx
                .project
                .design
                .as_ref()
                .map_or((0.0, 0.0), |d| d.placed_size());
            let loose = freed(stock, &rings, lines, radius, &tabs_at);
            if loose > 0 {
                ctx.before.push(format!(
                    "Hold what the cut frees down with tape: {} cut round without a tab and will come loose on the last pass.",
                    if loose == 1 {
                        "one piece is".to_string()
                    } else {
                        format!("{loose} pieces are")
                    }
                ));
            }
        }
        // A depth typed at the stock's thickness goes down to its bottom;
        // the step's own through cut of 0 is said as it always was.
        ctx.before.push(if past > 0.0 || !typed_through {
            format!(
                "Put a spoilboard under the stock: the cut goes {} mm past its bottom.",
                num(past)
            )
        } else {
            "Put a spoilboard under the stock: the cut goes down to its bottom.".into()
        });
    }
    Some(Cut {
        tools: vec![ProgramTool {
            number,
            tool: tool.clone(),
        }],
        moves: path.finish(),
        pocket: regions,
        through: if through { past } else { 0.0 },
        gone,
        lines: lines.to_vec(),
        cuttable,
        tabs: left_tabs,
        ..Cut::default()
    })
}

/// Of a kind of tool that a contour runs as a groove along its way, to a
/// depth and as wide as that depth makes it, the kind and what such a tool
/// is called: a V-bit or a ball end mill. `None` for any other kind.
fn groove_kind(kind: ToolKind) -> Option<(ToolKind, &'static str)> {
    match kind {
        ToolKind::VBit => Some((kind, "a V-bit")),
        ToolKind::BallEnd => Some((kind, "a ball end mill")),
        _ => None,
    }
}

/// The bit of a chamfer as its section sees it. `None` for a tool that does
/// not shape an edge.
fn edge_bit(bit: &Tool) -> Option<EdgeBit> {
    match bit.kind {
        ToolKind::VBit => {
            let (half_angle, tip_radius) = vbit_shape(bit);
            Some(EdgeBit::V {
                half_angle,
                tip_radius,
                radius: bit.diameter / 2.0,
                flutes: bit.flute_length,
            })
        }
        ToolKind::CornerRound => Some(EdgeBit::Round {
            tip_radius: bit.tip_diameter.unwrap_or(0.0) / 2.0,
            corner: bit.corner_radius.unwrap_or(0.0),
            radius: bit.diameter / 2.0,
            flutes: bit.flute_length,
        }),
        ToolKind::FlatEnd | ToolKind::BallEnd | ToolKind::Drill | ToolKind::ThreadMill => None,
    }
}

/// How far a drill comes back down short of where it stopped cutting, after
/// a lift out of the hole, mm: chips that fell in lie on the bottom.
const PECK_BACK_OFF: f64 = 0.5;

/// A drawn hole whose outline lies within this of a circle is one, mm.
const ROUND_TOLERANCE: f64 = 0.1;

/// A hole drawn within this of the drill's width is drawn at its size, mm.
const HOLE_SIZE_TOLERANCE: f64 = 0.05;

/// The length of a drill's point: how far its tip is below where it cuts
/// its full width.
fn drill_point(drill: &Tool) -> f64 {
    let half = (drill.tip_angle.unwrap_or(118.0) / 2.0).to_radians();
    drill.diameter / 2.0 / half.tan()
}

/// One hole of a drilling.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Hole {
    /// The centre of area of the shape's outline.
    at: Point,
    /// The nearest and the furthest the outline comes to it: the same for
    /// a circle.
    near: f64,
    far: f64,
    /// Whether the centre lies within the outline: not so for a shape bent
    /// round it, like a C.
    inside: bool,
    /// Whether the centre lies in a hole of the shape's own, as a ring's or
    /// a frame's does.
    hollow: bool,
}

impl Hole {
    fn of(region: &Region) -> Hole {
        let ring = &region.outer;
        let (mut area, mut cx, mut cy) = (0.0, 0.0, 0.0);
        for k in 0..ring.len() {
            let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
            let cross = a[0] * b[1] - b[0] * a[1];
            area += cross;
            cx += (a[0] + b[0]) * cross;
            cy += (a[1] + b[1]) * cross;
        }
        let at = if area.abs() > 1e-12 {
            [cx / (3.0 * area), cy / (3.0 * area)]
        } else {
            // An outline without area: the middle of the rectangle round it.
            let [x0, y0, x1, y1] = extent(std::slice::from_ref(region)).unwrap_or([0.0; 4]);
            [(x0 + x1) / 2.0, (y0 + y1) / 2.0]
        };
        let outline = Region::new(ring.clone());
        let inside = outline.contains(at);
        Hole {
            at,
            inside,
            hollow: inside && !region.contains(at),
            near: outline.distance_to_boundary(at),
            far: ring.iter().map(|p| distance(at, *p)).fold(0.0, f64::max),
        }
    }

    fn is_round(&self) -> bool {
        self.far - self.near <= ROUND_TOLERANCE
    }

    /// The width it is drawn at, for a round one.
    fn drawn(&self) -> f64 {
        self.near + self.far
    }
}

/// A circle of radius `r` round `centre`, as a region that holds all of it.
fn disc(centre: Point, r: f64) -> Region {
    const SIDES: usize = 48;
    let out = r / (std::f64::consts::PI / SIDES as f64).cos();
    Region::new(
        (0..SIDES)
            .map(|k| {
                let a = k as f64 / SIDES as f64 * std::f64::consts::TAU;
                [centre[0] + out * a.cos(), centre[1] + out * a.sin()]
            })
            .collect(),
    )
}

/// The holes of some shapes in the order they are drilled: first the one
/// nearest the origin, then the nearest to the last each time. Two shapes
/// with one centre are one hole.
fn holes_in_order(regions: &[Region]) -> Vec<Hole> {
    let mut left: Vec<Hole> = Vec::new();
    for hole in regions.iter().map(Hole::of) {
        if left.iter().all(|other| distance(other.at, hole.at) > 0.01) {
            left.push(hole);
        }
    }
    let mut ordered = Vec::with_capacity(left.len());
    let mut at = [0.0, 0.0];
    while !left.is_empty() {
        let next = (0..left.len())
            .min_by(|a, b| distance(at, left[*a].at).total_cmp(&distance(at, left[*b].at)))
            .unwrap_or(0);
        let hole = left.remove(next);
        at = hole.at;
        ordered.push(hole);
    }
    ordered
}

/// "The shape is", "One of the shapes is", "3 of the shapes are": how many
/// of all, as the start of a sentence.
fn some_of(n: usize, all: usize, one: &str, many: &str) -> String {
    match (n, all) {
        (1, 1) => format!("The {one} is"),
        (n, all) if n == all => format!("The {many} are"),
        (1, _) => format!("One of the {many} is"),
        (n, _) => format!("{n} of the {many} are"),
    }
}

/// How a drilling's holes are made, beside its depth and its tool.
#[derive(Debug, Clone, Copy)]
struct Drilling {
    /// How deep the holes start, where the material above is gone already.
    start: f64,
    /// Right through the stock.
    through: bool,
    /// The depth is that of the hole at its full width, not of the point.
    full_width: bool,
    /// Seconds the tool waits out of the hole between two pecks.
    pause: u32,
}

/// A drilling: a drill taken straight down at the centre of each shape, to
/// the step's depth or right through the stock, in pecks of the cutting
/// row's depth per pass with a lift out of the hole between them, and a
/// wait there when asked for. The holes start `start` deep, where the material
/// above is gone already. A flat end mill may stand in for the drill: it
/// has no point, and leaves a flat floor.
fn drill(
    ctx: &mut Context,
    regions: &[Region],
    how: Drilling,
    tool_id: Option<&str>,
) -> Option<Cut> {
    let Drilling {
        start,
        through,
        full_width,
        pause,
    } = how;
    let setup = ctx.setup();
    let thickness = ctx.project.base.thickness;
    let chosen = tool_id.and_then(|id| ctx.project.tools.iter().find(|t| t.id == id));
    let mill = chosen.is_some_and(|t| t.kind == ToolKind::FlatEnd);
    // Called by what it is, in what the file says of it.
    let what = if mill { "end mill" } else { "drill" };
    let point = chosen
        .filter(|t| t.kind == ToolKind::Drill)
        .map_or(0.0, drill_point);
    // How deep the tip ends. A hole through the stock is full width at the
    // bottom: the point goes its own length further, as it does below a
    // depth given for the full width.
    let asked = ctx.depth;
    let bottom = if through {
        // To a thousandth, upwards, as the file is written: rounded there
        // it could end a hair below what it is said to cut.
        ((thickness + setup.through_cut + point) * 1000.0 - 1e-6).ceil() / 1000.0
    } else if full_width {
        asked + point
    } else {
        asked
    };
    // What the cutting edges have to reach. A drill's only meet the material it
    // drills. In holes that start below the surface that is taken from
    // where it starts to feed, the plunge height above the start, and not
    // from the start itself: material left standing higher than that is run
    // into at full speed, which the simulation of the stock reports, but
    // material standing lower is drilled without a word. The build's check is
    // the only one for it: the simulation sees a hole the drill's own pecks
    // have opened, and no material above its cutting edges. An end mill's are
    // held to the whole depth, as in any other cut.
    let feeds_from = (start - setup.plunge_clearance).max(0.0);
    let reach = if mill { bottom } else { bottom - feeds_from };
    // Checked below, with the numbers of a hole.
    ctx.depth = 0.0;
    let (tool, cutting) = ctx.tool(
        tool_id,
        if mill {
            ToolKind::FlatEnd
        } else {
            ToolKind::Drill
        },
        "a drill or an end mill",
    )?;
    let cents = |v: f64| num((v * 100.0).round() / 100.0);
    if let Some(flutes) = tool.flute_length.filter(|flutes| reach > *flutes) {
        ctx.errors.push(format!(
            "The holes go {} mm deep{}, but the cutting edges of \"{}\" are only {} mm long.",
            cents(bottom),
            if reach < bottom {
                format!(", {} mm of it below where the drill starts to feed", cents(reach))
            } else {
                String::new()
            },
            tool.name,
            num(flutes)
        ));
    }
    if !ctx.errors.is_empty() || regions.is_empty() {
        return None;
    }
    if !through && bottom >= thickness {
        // A depth at or past the stock's own is refused before this.
        ctx.errors.push(format!(
            "The holes are full width down to {} mm and the drill's point goes on to {} mm, but the stock is only {} mm thick. To cut right through, choose \"through the stock\".",
            num(asked),
            cents(bottom),
            num(thickness)
        ));
        return None;
    }
    if start >= bottom.min(thickness) {
        ctx.errors.push(format!(
            "The holes start {} mm deep, but {}. Start them higher.",
            num(start),
            if through {
                format!("the stock is only {} mm thick", num(thickness))
            } else {
                format!("they go only {} mm deep", cents(bottom))
            }
        ));
        return None;
    }

    let holes = holes_in_order(regions);
    let odd = holes.iter().filter(|h| !h.is_round()).count();
    if odd > 0 {
        ctx.warnings.push(format!(
            "{} not {}: {} drilled at its centre of area, {} mm wide.",
            some_of(odd, holes.len(), "shape", "shapes"),
            if odd == 1 { "a circle" } else { "circles" },
            if odd == 1 { "it is" } else { "each is" },
            num(tool.diameter)
        ));
    }
    let astray = holes.iter().filter(|h| !h.inside).count();
    if astray > 0 {
        ctx.warnings.push(format!(
            "{} bent round {} centre of area, so {} outside {}. Draw a circle where the hole is to be.",
            some_of(astray, holes.len(), "shape", "shapes"),
            if astray == 1 { "its" } else { "their" },
            if astray == 1 { "its hole lands" } else { "their holes land" },
            if astray == 1 { "it" } else { "them" }
        ));
    }
    let hollow = holes.iter().filter(|h| h.hollow).count();
    if hollow > 0 {
        ctx.warnings.push(format!(
            "{} hollow at {} centre of area, so {} in the hollow, outside {}. Draw a circle where the hole is to be.",
            some_of(hollow, holes.len(), "shape", "shapes"),
            if hollow == 1 { "its" } else { "their" },
            if hollow == 1 { "its hole lands" } else { "their holes land" },
            if hollow == 1 { "it" } else { "them" }
        ));
    }
    let drawn: Vec<f64> = holes
        .iter()
        .filter(|h| h.is_round())
        .map(Hole::drawn)
        .filter(|d| (d - tool.diameter).abs() > HOLE_SIZE_TOLERANCE)
        .collect();
    if !drawn.is_empty() {
        // To a tenth: a drawn circle is straight pieces, a hair inside its size.
        let tenths = |v: f64| num((v * 10.0).round() / 10.0);
        let low = tenths(drawn.iter().copied().fold(f64::INFINITY, f64::min));
        let high = tenths(drawn.iter().copied().fold(0.0, f64::max));
        ctx.warnings.push(format!(
            "{} drawn {} mm wide, but \"{}\" is {} mm: {} as wide as the {what}.",
            some_of(drawn.len(), holes.len(), "hole", "holes"),
            if low == high {
                low
            } else {
                format!("{low} to {high}")
            },
            tool.name,
            num(tool.diameter),
            if drawn.len() == 1 {
                "it comes out"
            } else {
                "they come out"
            }
        ));
    }
    if mill {
        // Worth checking: an end mill that does not cut at its centre
        // cannot go straight down.
        ctx.warnings.push(format!(
            "\"{}\" is plunged straight down, which only an end mill that cuts at its centre can do. The {} a flat floor.",
            tool.name,
            if holes.len() == 1 { "hole has" } else { "holes have" }
        ));
    } else if !through {
        let full = bottom - point;
        if full_width {
            ctx.notes.push(format!(
                "The depth is measured to the full width: the drill's point goes on to {} mm.",
                cents(bottom)
            ));
        } else if full > start + 1e-9 {
            ctx.notes.push(format!(
                "The depth is measured to the drill's point: the {} full width down to {} mm.",
                if holes.len() == 1 { "hole is" } else { "holes are" },
                cents(full)
            ));
        } else {
            // Not as wide as drawn: worth checking.
            ctx.warnings.push(format!(
                "The drill's point is {} mm long, so a hole this shallow never gets as wide as the drill.",
                cents(point)
            ));
        }
    }

    let number = ctx.project.machine.first_tool;
    let mut path = ctx.path();
    path.start_tool(number, cutting.rpm);
    let above = -start + path.clearance();
    let back_off = PECK_BACK_OFF.min(path.clearance());
    let mut lifts = 0;
    for Hole { at, .. } in &holes {
        path.rapid_to(*at, above);
        let mut z = -start;
        loop {
            z = (z - cutting.stepdown).max(-bottom);
            path.feed_to([at[0], at[1], z], cutting.plunge);
            if z <= -bottom + 1e-9 {
                break;
            }
            // Out of the hole, to clear the chips, and back to just above
            // where it stopped.
            path.rapid_z(above);
            path.dwell(pause);
            path.rapid_z((z + back_off).min(above));
            lifts += 1;
        }
        path.retract();
    }
    if lifts > 0 {
        ctx.notes.push(format!(
            "\"{}\" {} {} mm at a time, its depth per pass, and lifts out of the hole between to clear the chips{}.",
            tool.name,
            if mill { "plunges" } else { "drills" },
            num(cutting.stepdown),
            match pause {
                0 => String::new(),
                1 => ", waiting 1 second there".to_string(),
                n => format!(", waiting {n} seconds there"),
            }
        ));
    }
    // Above its cutting edges a drill is as wide as its shank from the
    // shoulder up: in a hole that starts below the surface that part may
    // come below the surface too, where only the user knows how wide the
    // material is gone.
    let neck = tool.shoulder_length.or(tool.flute_length);
    if let Some(neck) = neck.filter(|neck| !mill && bottom > *neck) {
        if tool.shank_diameter > tool.diameter + 1e-9 {
            // Where the cutting edges are not known to be too short, the
            // shoulder still is: the shank does not go into the hole.
            if reach > neck {
                ctx.errors.push(format!(
                    "The holes go {} mm deep, but \"{}\" is as wide as its shank, {} mm, from {} mm up.",
                    cents(bottom),
                    tool.name,
                    num(tool.shank_diameter),
                    num(neck)
                ));
                return None;
            }
            ctx.before.push(format!(
                "Make sure the material above the start is gone at least {} mm wide over each hole: the shank of \"{}\", that wide, comes {} mm below the surface.",
                num(tool.shank_diameter),
                tool.name,
                cents(bottom - neck)
            ));
        }
    }
    if through {
        ctx.before.push(format!(
            "Put a spoilboard under the stock: the {} goes {} mm past its bottom.",
            if mill { "end mill" } else { "drill's point" },
            cents(bottom - thickness)
        ));
    }
    Some(Cut {
        tools: vec![ProgramTool {
            number,
            tool: tool.clone(),
        }],
        moves: path.finish(),
        pocket: regions.to_vec(),
        // The holes as they are drilled, for the drawing.
        cuttable: outlines(
            &holes
                .iter()
                .map(|h| disc(h.at, tool.diameter / 2.0))
                .collect::<Vec<_>>(),
        ),
        through: if through { bottom - thickness } else { 0.0 },
        // Over each hole, a little wider than the drill for the grid the
        // simulation runs on, down to where the holes start.
        gone: (start > 0.0).then(|| {
            let over: Vec<Region> = holes
                .iter()
                .map(|h| disc(h.at, tool.diameter / 2.0 + 0.2))
                .collect();
            Gone::over(&over, start)
        }),
        ..Cut::default()
    })
}

/// How a thread step's holes are threaded, beside its tool.
#[derive(Debug, Clone, Copy)]
struct Threading {
    thread: crate::threads::Thread,
    hand: Hand,
    /// How deep the holes start, where the material above is gone already.
    start: f64,
    /// How far below the start the tool's end goes; `None` right through.
    length: Option<f64>,
    /// The drilled hole's width; `None` for the thread's usual drill.
    hole: Option<f64>,
    /// Passes in the radius; `None` for the row's, else 2.
    passes: Option<u32>,
    /// The last pass run twice.
    spring: bool,
    /// Added to the thread's diameter.
    looser: f64,
    /// The holes were made outside the app: the stock is not asked for them.
    holes_there: bool,
}

/// How much deeper than the tool's end a blind hole is to be drilled, mm, so
/// that the tool stops short of its floor.
const SHORT_OF_THE_FLOOR: f64 = 0.2;

/// What the stock as it stands holds at one hole of a thread step, over a
/// disc as wide as its cutter.
#[derive(Debug, Clone, Copy, PartialEq)]
enum HoleInStock {
    /// Deep enough over the whole disc.
    Ready,
    /// Nothing taken at the hole's centre below where the holes start: how
    /// deep the highest of the stock over the disc stands, mm below the
    /// surface.
    Missing { top: f64 },
    /// Cut at the centre, but the stock stands at the start within the
    /// disc: about how wide the hole is, mm.
    Narrow { width: f64 },
    /// As wide as the cutter, not as deep as needed: the shallowest over the
    /// disc, mm below the surface.
    Shallow { depth: f64 },
}

/// What `map` holds at `at`, over a disc of `radius`, for a hole that starts
/// `start` mm below the surface and is to go `needed` mm below it: taken
/// over the cells whose middles lie in the disc, or the one the centre lies
/// in where none does. A cell cut to within [`crate::ops::rest::ON_THE_FLOOR`]
/// of a depth counts as cut to it.
fn hole_in_stock(map: &HeightMap, at: Point, radius: f64, start: f64, needed: f64) -> HoleInStock {
    let tolerance = crate::ops::rest::ON_THE_FLOOR;
    let cell = map.cell;
    let range = |c: f64, n: usize| {
        let low = ((c - radius) / cell - 0.5).ceil().max(0.0) as usize;
        let high = (((c + radius) / cell - 0.5).floor().max(-1.0) + 1.0) as usize;
        low..high.min(n)
    };
    // Each cell's depth below the surface, and how far its middle is from
    // the centre.
    let mut cells: Vec<(f64, f64)> = Vec::new();
    for iy in range(at[1], map.ny) {
        for ix in range(at[0], map.nx) {
            let [x, y] = map.centre(ix, iy);
            let off = (x - at[0]).hypot(y - at[1]);
            if off <= radius {
                cells.push((-(map.at(ix, iy) as f64), off));
            }
        }
    }
    let centre = map.sample(at[0], at[1]).map(|z| -(z as f64));
    if cells.is_empty() {
        cells.extend(centre.map(|depth| (depth, 0.0)));
    }
    let Some(centre) = centre.or_else(|| cells.first().map(|c| c.0)) else {
        // Outside the stock: nothing there to cut.
        return HoleInStock::Ready;
    };
    let shallowest = cells.iter().map(|c| c.0).fold(f64::INFINITY, f64::min);
    if shallowest >= needed - tolerance {
        return HoleInStock::Ready;
    }
    if centre <= start + tolerance {
        return HoleInStock::Missing { top: shallowest };
    }
    let wall = cells
        .iter()
        .filter(|(depth, _)| *depth <= start + tolerance)
        .map(|c| c.1)
        .fold(f64::INFINITY, f64::min);
    if wall.is_finite() {
        return HoleInStock::Narrow {
            width: 2.0 * (wall - cell / 2.0).max(0.0),
        };
    }
    HoleInStock::Shallow { depth: shallowest }
}

/// A thread too fine for wood, below this pitch, is warned of, mm.
const FINE_IN_WOOD: f64 = 1.5;

/// A thread longer than this many times its diameter is warned of.
const LONG_THREAD: f64 = 3.0;

/// The words for a share of the depth a thread should have: "half" near a
/// half, else a percentage to 5.
fn share_of(share: f64) -> String {
    if (0.45..=0.55).contains(&share) {
        "half".into()
    } else {
        format!("{}%", ((share * 20.0).round() * 5.0) as i64)
    }
}

/// "a" or "an" before a thread's name, as it is said.
fn article(name: &str) -> &'static str {
    if name.starts_with('M') {
        "an"
    } else {
        "a"
    }
}

/// One hole of a thread step, as it is threaded.
#[derive(Debug, Clone)]
struct ThreadHole {
    /// The shapes of a part it is threaded for: two with one centre are
    /// one hole. Empty for a drawn step's.
    shapes: Vec<u32>,
    at: Point,
    /// How wide it is drilled.
    hole: f64,
    /// How deep it starts, where the material above is gone already.
    start: f64,
    /// How deep the tool's end goes.
    bottom: f64,
    /// Right through the stock.
    through: bool,
    /// How deep below the surface the hole is to go for it.
    needed: f64,
}

/// What a thread step on drawn shapes gives [`thread_cut`] beside its
/// holes, which are all alike: checked even where there are none.
struct DrawnThread {
    /// How wide the holes are drilled.
    hole: f64,
    /// How deep the thread goes from where the holes start, mm.
    long: f64,
    /// The refusal of where the holes start, said after the tool's.
    too_low: Option<String>,
    /// What is to be said of the shapes, once the step can be made.
    said: Vec<String>,
}

/// The holes of `holes` by the widths they are drilled, in the order first
/// met: each width with the shapes of its holes.
fn by_width(holes: &[ThreadHole]) -> Vec<(f64, Vec<u32>)> {
    let mut out: Vec<(f64, Vec<u32>)> = Vec::new();
    for h in holes {
        match out.iter_mut().find(|(w, _)| (w - h.hole).abs() < 1e-6) {
            Some((_, shapes)) => shapes.extend(&h.shapes),
            None => out.push((h.hole, h.shapes.clone())),
        }
    }
    out
}

/// A thread step on drawn shapes: a thread milled in the hole at the centre
/// of each shape, all of one width, start and length (see [`thread_cut`]).
fn thread(ctx: &mut Context, regions: &[Region], how: Threading, tool_id: Option<&str>) -> Option<Cut> {
    let Threading {
        thread, start, length, hole, ..
    } = how;
    let setup = ctx.setup();
    let thickness = ctx.project.base.thickness;
    let pitch = thread.pitch;
    let cents = |v: f64| num((v * 100.0).round() / 100.0);
    let hole = hole.unwrap_or(thread.usual_drill());
    // How deep the tool's end goes. A thread right through goes past the
    // stock's bottom by its pitch, so that its last turn is whole.
    let through = length.is_none();
    let bottom = match length {
        // To a thousandth, upwards, as the file is written.
        None => ((thickness + setup.through_cut + pitch) * 1000.0 - 1e-6).ceil() / 1000.0,
        Some(length) => start + length,
    };
    let too_low = (start >= bottom.min(thickness)).then(|| {
        format!(
            "The holes start {} mm deep, but {}. Start them higher.",
            num(start),
            if through {
                format!("the stock is only {} mm thick", num(thickness))
            } else {
                format!("the thread ends {} mm deep", cents(bottom))
            }
        )
    });
    // How deep below the surface each hole is to go: right through, or
    // short of the tool's end by a little, which is right through where
    // that is past the stock's bottom.
    let needed = if through { thickness } else { (bottom + SHORT_OF_THE_FLOOR).min(thickness) };
    let holes = holes_in_order(regions);
    // Of the drawn shapes, as a drilling says them.
    let mut said: Vec<String> = Vec::new();
    let odd = holes.iter().filter(|h| !h.is_round()).count();
    if odd > 0 {
        said.push(format!(
            "{} not {}: {} threaded at its centre of area.",
            some_of(odd, holes.len(), "shape", "shapes"),
            if odd == 1 { "a circle" } else { "circles" },
            if odd == 1 { "it is" } else { "each is" },
        ));
    }
    let astray = holes.iter().filter(|h| !h.inside).count();
    if astray > 0 {
        said.push(format!(
            "{} bent round {} centre of area, so {} outside {}. Draw a circle where the hole is to be.",
            some_of(astray, holes.len(), "shape", "shapes"),
            if astray == 1 { "its" } else { "their" },
            if astray == 1 { "its thread lands" } else { "their threads land" },
            if astray == 1 { "it" } else { "them" }
        ));
    }
    let hollow = holes.iter().filter(|h| h.hollow).count();
    if hollow > 0 {
        said.push(format!(
            "{} hollow at {} centre of area, so {} in the hollow, outside {}. Draw a circle where the hole is to be.",
            some_of(hollow, holes.len(), "shape", "shapes"),
            if hollow == 1 { "its" } else { "their" },
            if hollow == 1 { "its thread lands" } else { "their threads land" },
            if hollow == 1 { "it" } else { "them" }
        ));
    }
    // A circle drawn as wide as the hole, or as the thread, is as meant.
    let drawn: Vec<f64> = holes
        .iter()
        .filter(|h| h.is_round())
        .map(Hole::drawn)
        .filter(|w| (w - hole).abs() > HOLE_SIZE_TOLERANCE && (w - thread.diameter).abs() > HOLE_SIZE_TOLERANCE)
        .collect();
    if !drawn.is_empty() {
        let tenths = |v: f64| num((v * 10.0).round() / 10.0);
        let low = tenths(drawn.iter().copied().fold(f64::INFINITY, f64::min));
        let high = tenths(drawn.iter().copied().fold(0.0, f64::max));
        said.push(format!(
            "{} {} drawn {} mm wide, and {} is drilled {} mm: the thread is cut at {} centre.",
            drawn.len(),
            if drawn.len() == 1 { "shape is" } else { "shapes are" },
            if low == high {
                low
            } else {
                format!("{low} to {high}")
            },
            thread.name(),
            num(hole),
            if drawn.len() == 1 { "its" } else { "each one's" }
        ));
    }
    let holes: Vec<ThreadHole> = holes
        .iter()
        .map(|h| ThreadHole {
            shapes: Vec::new(),
            at: h.at,
            hole,
            start,
            bottom,
            through,
            needed,
        })
        .collect();
    let drawn = DrawnThread {
        hole,
        long: bottom - start,
        too_low,
        said,
    };
    thread_cut(ctx, &holes, regions, how, Some(drawn), tool_id)
}

/// A thread step tied to the model: a thread in each round hole of a part
/// it holds, as wide as the part has the hole, from where its material
/// begins. A hole right through the stock is threaded right through, past
/// the stock's bottom by the pitch. One through a part lifted off the
/// stock's bottom, one with a flat floor, and one ending in a point, whose
/// floor is where its full width ends, is threaded to 0.2 mm short of the
/// part's bottom or that floor, and needed down to it; one whose floor is
/// the stock's bottom is needed only as deep as the tool goes. A depth typed for a hole is where
/// its full width ends in place of the part's; typed at or past the stock's
/// thickness the hole is right through. What is left above the floors
/// (`leave`) is not taken: the hole is the part's.
fn thread_tied(ctx: &mut Context, shapes: &[TiedShape], how: Threading, tool_id: Option<&str>) -> Option<Cut> {
    use crate::project::HoleEnd;
    let setup = ctx.setup();
    let thickness = ctx.project.base.thickness;
    let pitch = how.thread.pitch;
    let cents = |v: f64| num((v * 100.0).round() / 100.0);
    let upwards = |v: f64| (v * 1000.0 - 1e-6).ceil() / 1000.0;
    let mut holes: Vec<ThreadHole> = Vec::new();
    for s in shapes {
        let n = s.shape;
        let Some(hole) = s.feature.hole else {
            ctx.errors.push(format!(
                "Shape {n} is a hole whose width the part does not give, so it is not threaded."
            ));
            continue;
        };
        let start = s.cut.start;
        let full = s.cut.depth.unwrap_or(thickness);
        let (bottom, through, needed) = match hole.end {
            // Right through the stock, as the part has it or as typed: past
            // its bottom by the pitch, so that the last turn is whole.
            _ if s.cut.through && (hole.end == HoleEnd::Through || s.cut.depth.is_some()) => {
                (upwards(thickness + setup.through_cut + pitch), true, thickness)
            }
            // A floor on the stock's bottom: no drilling makes that hole,
            // so it is needed as deep as the tool goes, short of the floor.
            HoleEnd::Flat | HoleEnd::Point if full >= thickness - 1e-6 => {
                (full - SHORT_OF_THE_FLOOR, false, full - SHORT_OF_THE_FLOOR)
            }
            // Short of the floor, as in any blind hole; through a part
            // lifted off the stock's bottom, short of the part's bottom, on
            // which a drilling's point may leave less than the full width.
            HoleEnd::Through | HoleEnd::Flat | HoleEnd::Point => (full - SHORT_OF_THE_FLOOR, false, full),
        };
        if bottom <= start + 1e-9 {
            ctx.errors.push(format!(
                "Shape {n} is too shallow to thread: it starts {} mm deep, and the thread would end {} mm deep.",
                cents(start),
                cents(bottom)
            ));
            continue;
        }
        let at = Hole::of(&s.region).at;
        let alike = |h: &&mut ThreadHole| distance(h.at, at) <= 0.01 && (h.hole - hole.diameter).abs() <= HOLE_SIZE_TOLERANCE;
        match holes.iter_mut().find(alike) {
            // Two shapes of one width on one centre are one hole, the deeper,
            // threaded from where the higher starts.
            Some(other) => {
                other.shapes.push(n);
                other.start = other.start.min(start);
                if bottom > other.bottom {
                    (other.bottom, other.through, other.needed) = (bottom, through, needed);
                }
            }
            None => holes.push(ThreadHole {
                shapes: vec![n],
                at,
                hole: hole.diameter,
                start,
                bottom,
                through,
                needed,
            }),
        }
    }
    if !ctx.errors.is_empty() {
        return None;
    }
    // Every shape left out: what was said of them is why.
    if holes.is_empty() {
        let why = std::mem::take(&mut ctx.warnings);
        ctx.errors.push("No hole is left to thread.".to_string());
        ctx.errors.extend(why);
        return None;
    }
    // Nearest first, from the origin.
    let mut ordered: Vec<ThreadHole> = Vec::with_capacity(holes.len());
    let mut from = [0.0, 0.0];
    while !holes.is_empty() {
        let next = (0..holes.len())
            .min_by(|a, b| distance(from, holes[*a].at).total_cmp(&distance(from, holes[*b].at)))
            .unwrap_or(0);
        let hole = holes.remove(next);
        from = hole.at;
        ordered.push(hole);
    }
    let regions: Vec<Region> = shapes.iter().map(|s| s.region.clone()).collect();
    let cut = thread_cut(ctx, &ordered, &regions, how, None, tool_id);
    if cut.is_some() {
        ctx.notes.extend(crate::asked::ring_said(ctx.project, ctx.step));
    }
    cut
}

/// The thread of a step, in `holes`, as the thread milling plan's path says
/// (see [`crate::ops::thread`]): down the middle of each hole, round its
/// wall one pitch to a turn, in passes of equal area in the radius out to the
/// circle [`crate::threads::circle`] gives, with the last run again when
/// asked. The feed at the teeth is the row's in every pass, so that a pass on
/// a smaller circle is written slower. `drawn` is what a step on drawn
/// shapes says of them.
///
/// Unless the step says the holes are there, each is looked for in the stock
/// as the steps before leave it, where that is known.
fn thread_cut(
    ctx: &mut Context,
    holes: &[ThreadHole],
    regions: &[Region],
    how: Threading,
    drawn: Option<DrawnThread>,
    tool_id: Option<&str>,
) -> Option<Cut> {
    use crate::heights::{capital, shapes_named};
    use crate::ops::thread::{half_turns, Helix};
    use crate::threads::{self, CircleError, Cutter};
    let Threading {
        thread,
        hand,
        passes,
        spring,
        looser,
        holes_there,
        ..
    } = how;
    let thickness = ctx.project.base.thickness;
    let name = thread.name();
    // As in "an M4 thread".
    let short = thread.short_name();
    let pitch = thread.pitch;
    let cents = |v: f64| num((v * 100.0).round() / 100.0);
    // Checked below, against the tool's reach.
    ctx.depth = 0.0;
    let (tool, cutting) = ctx.tool(tool_id, ToolKind::ThreadMill, "a thread mill")?;
    let d = tool.diameter;

    if let Some(rows) = tool.teeth_rows.filter(|rows| *rows > 1) {
        ctx.errors.push(format!(
            "\"{}\" has {rows} rows of teeth: a thread mill with more than one is not cut with yet. Choose one with a single row.",
            tool.name
        ));
    }
    // An angle not given, or given as 0, is taken as the profile's.
    if let Some(angle) = tool.tip_angle.filter(|a| *a > 0.0 && (a - 60.0).abs() > 0.5) {
        ctx.errors.push(format!(
            "The teeth of \"{}\" are {}°, and a thread here has a 60° profile.",
            tool.name,
            num(angle)
        ));
    }
    let cutter = Cutter {
        diameter: d,
        tip_flat: tool.tip_flat,
    };
    // Whether the circle is there with the fit as the thread has it: where
    // it is and "Looser by" takes it away, that is what is said.
    let fits_as_drawn = threads::circle(thread, 0.0, cutter).is_ok_and(|c| c.radius >= threads::SMALLEST_CIRCLE);
    let circle = match threads::circle(thread, looser, cutter) {
        Ok(circle) if circle.radius >= threads::SMALLEST_CIRCLE => Some(circle),
        Err(CircleError::ToothTooFlat { tip_flat, finest, .. }) => {
            ctx.errors.push(format!(
                "The flat on the teeth of \"{}\" is {} mm, too wide for a pitch of {} mm: the finest it cuts is {} mm.",
                tool.name,
                num(tip_flat),
                num(pitch),
                num(finest)
            ));
            None
        }
        Ok(_) | Err(CircleError::CutterTooWide { .. }) if fits_as_drawn && looser < 0.0 => {
            ctx.errors.push(format!(
                "Looser by {} mm leaves \"{}\" no room to go round inside {} {short} thread: make the fit less tight.",
                num(looser),
                tool.name,
                article(&short)
            ));
            None
        }
        Ok(_) | Err(CircleError::CutterTooWide { .. }) => {
            ctx.errors.push(format!(
                "\"{}\" is {} mm across its teeth, too wide to go round inside {} {short} thread.",
                tool.name,
                num(d),
                article(&short)
            ));
            None
        }
    };
    let usual = thread.usual_drill();
    let widths = match &drawn {
        Some(drawn) => vec![(drawn.hole, Vec::new())],
        None => by_width(holes),
    };
    for (hole, shapes) in &widths {
        let hole = *hole;
        let fit = circle.map_or(
            if hole <= d + 1e-9 { threads::HoleFit::TooNarrow } else { threads::HoleFit::Fits },
            |c| threads::hole_fit(thread, hole, d, c.radius),
        );
        if fit == threads::HoleFit::TooNarrow {
            ctx.errors.push(if shapes.is_empty() {
                format!(
                    "\"{}\" is {} mm across its teeth, and the hole is {} mm: it does not go in.{}",
                    tool.name,
                    num(d),
                    num(hole),
                    if usual > d + 1e-9 {
                        format!(" Drill the hole {} mm.", num(usual))
                    } else {
                        String::new()
                    }
                )
            } else {
                format!(
                    "{} a hole {} mm wide, and \"{}\" is {} mm across its teeth: it does not go in.",
                    capital(&shapes_named(shapes, "is", "are")),
                    cents(hole),
                    tool.name,
                    num(d)
                )
            });
        } else if fit == threads::HoleFit::NothingLeft {
            ctx.errors.push(if shapes.is_empty() {
                format!("The hole is {} mm wide: nothing is left for {} {short} thread.", num(hole), article(&short))
            } else {
                format!(
                    "{} a hole {} mm wide: nothing is left for {} {short} thread.",
                    capital(&shapes_named(shapes, "is", "are")),
                    cents(hole),
                    article(&short)
                )
            });
        }
    }
    let (said, deepest) = match drawn {
        Some(drawn) => {
            ctx.errors.extend(drawn.too_low);
            (drawn.said, Some((drawn.long, Vec::new())))
        }
        None => (
            Vec::new(),
            holes
                .iter()
                .max_by(|a, b| (a.bottom - a.start).total_cmp(&(b.bottom - b.start)))
                .map(|h| (h.bottom - h.start, h.shapes.clone())),
        ),
    };
    // How far the tool reaches: to its shoulder, where the tool gives one,
    // else as long as its cutting edges.
    let reach = tool.shoulder_length.or(tool.flute_length);
    if let (Some(reach), Some((long, shapes))) = (reach, deepest) {
        if long > reach + 1e-9 {
            ctx.errors.push(if shapes.is_empty() {
                format!("The thread goes {} mm deep, but \"{}\" reaches only {} mm.", cents(long), tool.name, num(reach))
            } else {
                format!(
                    "The thread in {} goes {} mm deep, but \"{}\" reaches only {} mm.",
                    crate::heights::list_of_shapes(&shapes),
                    cents(long),
                    tool.name,
                    num(reach)
                )
            });
        }
    }
    let Some(circle) = circle else {
        return None;
    };
    // The row's feed is the centre's for the thread the tool is sold for;
    // its teeth are kept at what that means in every pass.
    let teeth = threads::teeth_feed(cutting.feed, threads::sold_for(tool.thread_diameter, d, thread), d);
    let count = threads::pass_count(passes.or(cutting.passes));
    let passes_of = |hole: f64| threads::passes(hole, d, circle.radius, Some(count), spring, teeth);
    // Of each width of hole that takes the tool: no pass cuts more than
    // half the tool's width into the wall, and none is fed slower than a
    // feed to cut with.
    let ordinal = |i: usize| match i {
        0 => "first".to_string(),
        1 => "second".to_string(),
        2 => "third".to_string(),
        i => format!("{}th", i + 1),
    };
    if ctx.errors.is_empty() {
        for (hole, shapes) in &widths {
            let all = passes_of(*hole);
            let whose = if shapes.is_empty() {
                String::new()
            } else {
                format!(" in {}", crate::heights::list_of_shapes(shapes))
            };
            let deepest = all
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.cut.total_cmp(&b.1.cut))
                .filter(|(_, p)| p.cut > d / 2.0 + 1e-9);
            if let Some((i, deepest)) = deepest {
                ctx.errors.push(format!(
                    "The {} pass{whose} would cut {} mm into the wall of the hole, more than half the width of \"{}\", {} mm. Drill the hole wider or take more passes.",
                    ordinal(i),
                    cents(deepest.cut),
                    tool.name,
                    num(d / 2.0)
                ));
            }
            if let Some(slowest) = all.iter().find(|p| p.feed < threads::LEAST_FEED) {
                ctx.errors.push(format!(
                    "On its circle of {} mm{whose}, \"{}\" would be fed only {} mm/min at its centre to keep its teeth at {} mm/min: choose a narrower thread mill, or give its row a faster feed.",
                    num(slowest.radius),
                    tool.name,
                    num(slowest.feed),
                    num(teeth.round())
                ));
            }
        }
        // Above its teeth a thread mill is as wide as its neck: where the
        // thread is longer than the teeth are tall, the neck goes down the
        // threaded hole, and on the last pass it may reach its crests.
        let teeth_tall = tool.teeth_rows.unwrap_or(1) as f64 * pitch;
        if let Some(neck) = tool.neck_diameter {
            let rubbed = holes
                .iter()
                .filter(|h| h.bottom - h.start > teeth_tall + 1e-9 && circle.radius + neck / 2.0 > h.hole / 2.0 + 1e-9)
                .min_by(|a, b| a.hole.total_cmp(&b.hole));
            if let Some(h) = rubbed {
                ctx.errors.push(format!(
                    "The neck of \"{}\" is {} mm wide: on the last pass it would rub the wall of the {} mm hole above its teeth{}. Choose a thread mill with a slimmer neck.",
                    tool.name,
                    num(neck),
                    cents(h.hole),
                    if h.shapes.is_empty() {
                        String::new()
                    } else {
                        format!(" ({})", crate::heights::list_of_shapes(&h.shapes))
                    }
                ));
            }
        }
    }
    if !ctx.errors.is_empty() || holes.is_empty() {
        return None;
    }
    ctx.warnings.extend(said);
    // A hole narrower than the thread's smallest bore: the first pass takes
    // the more.
    for (hole, shapes) in &widths {
        if *hole >= thread.minor() - 1e-9 {
            continue;
        }
        let first = passes_of(*hole).first().map_or(0.0, |p| p.cut);
        ctx.warnings.push(format!(
            "{}, under the {} mm {} wants at the least: the first pass cuts {} mm into the wall.",
            if shapes.is_empty() {
                format!("The hole is {} mm wide", num(*hole))
            } else {
                format!("{} a hole {} mm wide", capital(&shapes_named(shapes, "is", "are")), cents(*hole))
            },
            cents(thread.minor()),
            name,
            cents(first)
        ));
    }
    for (hole, shapes) in &widths {
        let Some(largest) = thread.largest_bore().filter(|largest| *hole > largest + 1e-9) else {
            continue;
        };
        let share = ((thread.diameter - hole) / 2.0 / thread.depth()).max(0.0);
        ctx.warnings.push(format!(
            "{}, and {name} wants {} to {} mm: the thread comes out about {} as deep as it should.",
            if shapes.is_empty() {
                format!("The hole is {} mm wide", num(*hole))
            } else {
                format!("{} a hole {} mm wide", capital(&shapes_named(shapes, "is", "are")), cents(*hole))
            },
            cents(thread.minor()),
            cents(largest),
            share_of(share)
        ));
    }
    if circle.warns {
        ctx.warnings.push(format!(
            "\"{}\" is {}% of the thread's width: the flanks come out {} mm thin. A looser fit, not a fault.",
            tool.name,
            (d / thread.diameter * 100.0).round() as i64,
            num(circle.left_across)
        ));
    }
    // Whether each hole is there, as wide as the cutter and as deep as the
    // thread needs, in the stock as the steps before leave it; or, where
    // the step says the holes are there, what it counts on.
    if holes_there {
        let first = &holes[0];
        let alike = holes
            .iter()
            .all(|h| (h.hole - first.hole).abs() < 1e-6 && (h.needed - first.needed).abs() < 1e-6);
        ctx.notes.push(if alike {
            format!(
                "Make sure each hole is there, {} mm wide and {}: the app did not check.",
                num(first.hole),
                if first.needed >= thickness {
                    "right through".to_string()
                } else {
                    format!("at least {} mm deep", num(first.needed))
                }
            )
        } else {
            "Make sure each hole is there, as wide and as deep as the part has it: the app did not check.".to_string()
        });
        ctx.notes.push(
            "The holes are taken as there, as the step says: the simulation shows the tool going down where the stock has none."
                .to_string(),
        );
    } else if let Some(stock) = ctx.stock {
        let tenths = |v: f64| num((v * 10.0).round() / 10.0);
        let mut faults: Vec<String> = Vec::new();
        for h in holes {
            let place = format!("X {}, Y {}", tenths(h.at[0]), tenths(h.at[1]));
            let through = h.needed >= thickness;
            faults.push(match hole_in_stock(stock.map, h.at, d / 2.0, h.start, h.needed) {
                HoleInStock::Ready => continue,
                HoleInStock::Missing { top } => format!(
                    "There is no hole at {place}: the stock stands {} mm high where the tool goes down. Drill it first, {} mm wide{}.",
                    tenths((h.bottom.min(h.needed) - top).max(0.1)),
                    num(h.hole),
                    if through {
                        ", right through".to_string()
                    } else {
                        format!(" and {} mm deep", num(h.needed))
                    }
                ),
                HoleInStock::Narrow { width } => format!(
                    "The hole at {place} is about {} mm wide in the stock, and the tool is {} mm.",
                    tenths(width),
                    num(d)
                ),
                HoleInStock::Shallow { depth } => format!(
                    "The hole at {place} is {} mm deep, and the thread needs {}.",
                    tenths(depth),
                    if through {
                        "it right through".to_string()
                    } else {
                        format!("{} mm", num(h.needed))
                    }
                ),
            });
        }
        // The first few, and how many more.
        const SAID: usize = 3;
        if faults.len() > SAID {
            let more = faults.len() - SAID;
            faults.truncate(SAID);
            faults.push(format!(
                "{more} more {} not ready for the thread either.",
                if more == 1 { "hole is" } else { "holes are" }
            ));
        }
        // A step above that could not be made may be what made a hole.
        if !faults.is_empty() && !stock.not_made.is_empty() {
            let names: Vec<String> = stock
                .not_made
                .iter()
                .filter_map(|&i| ctx.project.steps.get(i))
                .map(|step| format!("\"{}\"", step.name))
                .collect();
            let (list, them) = match names.as_slice() {
                [one] => (one.clone(), "it"),
                [rest @ .., last] => (format!("{} and {last}", rest.join(", ")), "them"),
                [] => (String::new(), "them"),
            };
            faults.push(format!(
                "{list} further up the list could not be made, so the holes are looked for without {them}."
            ));
        }
        ctx.errors.extend(faults);
        // The steps that made the holes, and that took the material above
        // where they start.
        let over: Vec<(Vec<Region>, f64)> = holes
            .iter()
            .map(|h| (vec![disc(h.at, d / 2.0)], h.needed))
            .chain(
                holes
                    .iter()
                    .filter(|h| h.start > 0.0)
                    .map(|h| (vec![disc(h.at, circle.radius + d / 2.0)], h.start)),
            )
            .collect();
        run_after_over(ctx, &over);
    } else {
        ctx.warnings.push(
            "Whether the holes are there could not be checked: the steps before this one are not built.".to_string(),
        );
    }
    if !ctx.errors.is_empty() {
        return None;
    }
    let material = ctx.material.key();
    if material.contains("wood") && pitch < FINE_IN_WOOD {
        ctx.warnings.push(format!(
            "A thread this fine in {material} is weak across the grain. Makera gives no feed for it."
        ));
    }
    // The thread itself, without the pitch a thread right through goes on.
    let long = holes
        .iter()
        .map(|h| if h.through { thickness - h.start } else { h.bottom - h.start })
        .fold(0.0, f64::max);
    if long > LONG_THREAD * thread.diameter + 1e-9 {
        ctx.warnings.push(format!(
            "The thread is {} mm long, more than 3 times its width: the far end adds little and the tool bends.",
            cents(long)
        ));
    }


    let number = ctx.project.machine.first_tool;
    let mut path = ctx.path();
    path.start_tool(number, cutting.rpm);
    let back_off = PECK_BACK_OFF.min(path.clearance());
    for h in holes {
        let at = h.at;
        let above = -h.start + path.clearance();
        let turns = half_turns(-h.bottom, -h.start, pitch);
        for (pass, one) in passes_of(h.hole).iter().enumerate() {
            let helix = Helix {
                at,
                radius: one.radius,
                pitch,
                bottom: -h.bottom,
                half_turns: turns,
                hand,
            };
            let begin = helix.start();
            match hand {
                // Down the middle of the hole to the bottom: fed the first
                // time, and after that fast to just above the bottom, where
                // chips may lie, and fed the rest.
                Hand::Right => {
                    if pass == 0 {
                        path.rapid_to(at, above);
                    } else {
                        let here = path.position().map_or(above, |p| p[2]);
                        path.rapid_z((begin[2] + back_off).min(here));
                    }
                    path.feed_to(begin, cutting.plunge);
                }
                // To the top of the helix, above where the holes start.
                Hand::Left => {
                    let over = above.max(begin[2]);
                    if pass == 0 {
                        path.rapid_to(at, over);
                    } else {
                        path.rapid_z(over);
                    }
                    path.feed_to(begin, cutting.plunge);
                }
            }
            helix.cut(&mut path, one.feed);
            // Up the middle after a left-hand pass, which ends at the bottom.
            if hand == Hand::Left {
                path.rapid_z(above);
            }
        }
        path.retract();
    }

    // What was done of the cutter's size, as the step's facts say it.
    let mm = |v: f64| format!("{:.3}", v.max(0.0));
    ctx.notes.push(match tool.tip_flat {
        Some(_) => format!("Taken back for the cutter's size: {} mm.", mm(circle.taken_back)),
        None => format!(
            "Taken back for the cutter's size: nothing, as \"{}\" gives no flat on its teeth.",
            tool.name
        ),
    });
    ctx.notes.push(format!("Flanks still thinned by: {} mm.", mm(circle.left_across)));
    ctx.notes.push(format!(
        "{name} {}, in {} {} round each hole{}, the feed at the teeth {} mm/min.",
        match hand {
            Hand::Right => "right hand, climbing from the bottom",
            Hand::Left => "left hand, going down from the top",
        },
        count,
        if count == 1 { "pass" } else { "passes" },
        if spring { " and the last once more" } else { "" },
        num(teeth.round())
    ));
    let outer = circle.radius + d / 2.0;
    ctx.notes.push(format!(
        "The simulation shows the hole at the thread's outer width, {} mm. The thread itself is not drawn.",
        cents(2.0 * outer)
    ));
    // Above its reach a thread mill is as wide as its shank: in a hole that
    // starts below the surface that part may come below the surface too.
    let lowest = holes.iter().map(|h| h.bottom).fold(0.0, f64::max);
    let narrowest = holes.iter().map(|h| h.hole).fold(f64::INFINITY, f64::min);
    if let Some(reach) = reach.filter(|reach| lowest > *reach && tool.shank_diameter > narrowest) {
        ctx.before.push(format!(
            "Make sure the material above the start is gone at least {} mm wide over each hole: the shank of \"{}\", that wide, comes {} mm below the surface.",
            num(tool.shank_diameter),
            tool.name,
            cents(lowest - reach)
        ));
    }
    let past = holes
        .iter()
        .filter(|h| h.through)
        .map(|h| h.bottom - thickness)
        .fold(0.0, f64::max);
    if holes.iter().any(|h| h.through) {
        ctx.before.push(format!(
            "Put a spoilboard under the stock: the thread mill goes {} mm past its bottom.",
            cents(past)
        ));
    }
    // Over each hole, a little wider than the thread for the grid the
    // simulation runs on, down to where it starts: the teeth come out of the
    // top of each hole there.
    let gone = holes
        .iter()
        .filter(|h| h.start > 0.0)
        .map(|h| Gone::over(&[disc(h.at, outer + 0.2)], h.start))
        .reduce(Gone::and);
    Some(Cut {
        tools: vec![ProgramTool {
            number,
            tool: tool.clone(),
        }],
        moves: path.finish(),
        pocket: regions.to_vec(),
        // The threads at their outer width, for the drawing.
        cuttable: outlines(&holes.iter().map(|h| disc(h.at, outer)).collect::<Vec<_>>()),
        through: past,
        gone,
        ..Cut::default()
    })
}

/// The circle a thread step's tool bores each hole out to, its radius, mm:
/// the thread's outer width as the simulation shows it. None where the step
/// is no thread, or its tool is not chosen or cannot cut it.
pub(crate) fn thread_outer_radius(project: &Project, step: &Step) -> Option<f64> {
    let Task::Thread {
        diameter,
        pitch,
        looser,
        tool_id,
        ..
    } = &step.task
    else {
        return None;
    };
    let tool = project.tools.iter().find(|t| Some(&t.id) == tool_id.as_ref())?;
    let circle = crate::threads::circle(
        crate::threads::Thread::new(*diameter, *pitch),
        *looser,
        crate::threads::Cutter {
            diameter: tool.diameter,
            tip_flat: tool.tip_flat,
        },
    )
    .ok()?;
    Some(circle.radius + tool.diameter / 2.0)
}

/// The centre of area of a shape's outline, where a hole of it is drilled
/// or threaded.
pub(crate) fn hole_centre(region: &Region) -> Point {
    Hole::of(region).at
}

/// How a chamfer's edge is cut with `bit` on its cutting row, pass by pass.
fn edge_plan(
    bit: &Tool,
    cutting: &CuttingSettings,
    width: f64,
    tip_clearance: f64,
) -> Result<EdgePlan, String> {
    let shape = edge_bit(bit)
        .ok_or_else(|| format!("\"{}\" is not a V-bit or a corner-rounding bit.", bit.name))?;
    if matches!(shape, EdgeBit::Round { corner, .. } if corner <= 0.0) {
        return Err(format!(
            "\"{}\" has no corner radius. Give it in the tool list.",
            bit.name
        ));
    }
    chamfer::plan(
        &shape,
        &EdgeSpec {
            width,
            tip_clearance,
            stepdown: cutting.stepdown,
            groove: feeds::groove_area(bit, cutting.stepdown),
        },
    )
    .map_err(|reason| format!("\"{}\" cannot shape this edge. {reason}", bit.name))
}

/// For a chamfer: how its edge would be cut, pass by pass, with its bit on
/// its row. `None` for any other step, the reason when there is no plan.
pub fn chamfer_plan(project: &Project, step_id: &str) -> Option<Result<EdgePlan, String>> {
    let step = project.steps.iter().find(|j| j.id == step_id)?;
    let Task::Chamfer {
        width,
        tip_clearance,
        tool_id,
        ..
    } = &step.task
    else {
        return None;
    };
    // A chamfer tied to the model has a width to each edge, which its
    // panel shows shape by shape.
    if step.from_model.is_some() {
        return None;
    }
    let Some(bit) = tool_id
        .as_deref()
        .and_then(|id| project.tools.iter().find(|t| t.id == id))
    else {
        return Some(Err("Choose a V-bit or a corner-rounding bit.".into()));
    };
    let profile = step.row_profiles.get(&bit.id).map(String::as_str);
    let material = project.cut_material(step, false);
    let Some(row) = bit.cutting_row(material, profile) else {
        return Some(Err(format!(
            "\"{}\" has no cutting settings for {}.",
            bit.name,
            material_name(material)
        )));
    };
    let cutting = match step.cut_overrides.get(&bit.id) {
        Some(change) => change.apply(row),
        None => row.clone(),
    };
    Some(edge_plan(bit, &cutting, *width, *tip_clearance))
}

/// How wide a bevel each tool cuts from one track, its tip `tip_clearance`
/// clear of the edge, mm, as a chamfer judges it
/// ([`chamfer::one_track_width`]): None for a tool that is no V-bit. What the
/// page asks to name a V-bit of the owner's tool list, which the core does
/// not see (`withOneTrackBit` in web/src/model/edgeBits.ts).
pub fn one_track_widths(tools: &[Tool], tip_clearance: f64) -> Vec<Option<f64>> {
    tools
        .iter()
        .map(|tool| match tool.kind {
            ToolKind::VBit => edge_bit(tool).map(|bit| chamfer::one_track_width(&bit, tip_clearance)),
            _ => None,
        })
        .collect()
}

/// A V-bit the project carries with the same angle that would cut a bevel
/// this wide from one track, on its row for the step's material: the
/// narrowest. The project carries only the tools its steps use; the page
/// names one of the owner's tool list where this finds none
/// (`withOneTrackBit` in web/src/model/edgeBits.ts).
fn one_track_bit<'a>(
    ctx: &Context<'a>,
    like: &Tool,
    width: f64,
    tip_clearance: f64,
) -> Option<&'a Tool> {
    let angle = like.tip_angle.unwrap_or(90.0);
    let project = ctx.project;
    project
        .tools
        .iter()
        .filter(|t| {
            t.kind == ToolKind::VBit
                && t.id != like.id
                && (t.tip_angle.unwrap_or(90.0) - angle).abs() < 0.5
                && t.cutting_row(ctx.material, None).is_some()
                && edge_bit(t).is_some_and(|b| width <= chamfer::one_track_width(&b, tip_clearance))
        })
        .min_by(|a, b| a.diameter.total_cmp(&b.diameter))
}

/// A chamfer or a rounded edge: a V-bit or a corner-rounding bit taken along
/// the outlines of the shapes, on the side where the material has been cut away,
/// so that it shapes the top edge. The passes are planned in a section
/// through the edge (`ops::chamfer`). The edge lies `start` deep, where the
/// material above it is gone already, as on the floor of a pocket.
fn chamfer(
    ctx: &mut Context,
    regions: &[Region],
    side: Side,
    width: f64,
    start: f64,
    tip_clearance: f64,
    tool_id: Option<&str>,
) -> Option<Cut> {
    let chosen = tool_id.and_then(|id| ctx.project.tools.iter().find(|t| t.id == id));
    let rounding = chosen.is_some_and(|t| t.kind == ToolKind::CornerRound);
    // The plan checks the bit's reach itself: a wide bevel takes the tip
    // further down than the cutting edges reach, on purpose.
    ctx.depth = 0.0;
    let (bit, cutting) = ctx.tool(
        tool_id,
        if rounding {
            ToolKind::CornerRound
        } else {
            ToolKind::VBit
        },
        "a V-bit or a corner-rounding bit",
    )?;
    if !ctx.errors.is_empty() || regions.is_empty() {
        return None;
    }
    let plan = match edge_plan(bit, &cutting, width, tip_clearance) {
        Ok(plan) => plan,
        Err(reason) => {
            ctx.errors.push(reason);
            return None;
        }
    };
    let depth = plan.depth();
    let bottom = start + depth;
    if bottom >= ctx.project.base.thickness {
        ctx.errors.push(format!(
            "The bit's tip would run {} mm deep, but the stock is only {} mm thick.",
            num((bottom * 100.0).round() / 100.0),
            num(ctx.project.base.thickness)
        ));
        return None;
    }
    let toward = if side == Side::Inside { -1.0 } else { 1.0 };
    let tracks = plan.tracks();
    let mut runs: Vec<(Vec<Region>, &[f64])> = Vec::new();
    for region in regions {
        for (aside, depths) in &tracks {
            let track = offset(std::slice::from_ref(region), toward * aside);
            if track.is_empty() {
                ctx.errors.push(if *aside < 0.0 {
                    format!(
                        "One of the shapes is too narrow for a bevel {} mm wide.",
                        num(width)
                    )
                } else {
                    "One of the shapes is too small for the bit to run inside it.".into()
                });
                return None;
            }
            runs.push((track, depths));
        }
    }

    let number = ctx.project.machine.first_tool;
    let mut path = ctx.path();
    path.start_tool(number, cutting.rpm);
    for (track, depths) in &runs {
        follow_depths(
            &mut path,
            track,
            depths,
            start,
            cutting.feed,
            cutting.plunge,
        );
    }

    let last = plan.passes.last()?;
    let where_to = format!(
        "{} mm {} the outline, {} mm deep",
        num((last.aside * 100.0).round() / 100.0),
        if side == Side::Inside {
            "inside"
        } else {
            "outside"
        },
        num((bottom * 100.0).round() / 100.0)
    );
    ctx.before.push(if rounding {
        format!(
            "Run this after the edge has been cut. The bit rounds the edge to its {} mm radius; its tip runs {where_to}, where it expects the material to be gone already. In uncut material it cuts a groove as wide as the bit instead.",
            num(depth)
        )
    } else {
        format!(
            "Run this after the edge has been cut. The V-bit's tip runs {where_to}, where it expects the material to be gone already; in uncut material it leaves a V-groove instead."
        )
    });
    if plan.layers > 1 {
        let instead = one_track_bit(ctx, bit, width, tip_clearance)
            .map(|t| format!(" \"{}\" would cut it from one track.", t.name))
            .unwrap_or_default();
        ctx.notes.push(format!(
            "\"{}\" bevels {} mm from one track, so this {} mm bevel is cut in {} layers, {} times round each outline.{instead}",
            bit.name,
            num((plan.one_track * 100.0).floor() / 100.0),
            num(width),
            plan.layers,
            plan.passes.len()
        ));
    }
    Some(Cut {
        tools: vec![ProgramTool {
            number,
            tool: bit.clone(),
        }],
        moves: path.finish(),
        pocket: regions.to_vec(),
        // Room for the whole bit beside the edge on its last track, and a
        // little over for the grid the simulation runs on. Below the
        // surface, the material above the edge is gone on its other side too.
        gone: Some({
            let body = edge_bit(bit).map_or(bit.diameter / 2.0, |b| b.body_radius());
            let beside = Gone::beside(regions, side, last.aside + body + 0.2, bottom);
            // The shapes, and as far round them as the bit reaches: strips
            // would leave the sharp inside corners of the material that stays.
            if start > 0.0 {
                let reach = if side == Side::Inside {
                    body + 0.2
                } else {
                    0.2
                };
                beside.and(Gone::over(&offset(regions, reach), start))
            } else {
                beside
            }
        }),
        ..Cut::default()
    })
}

/// Builds one file that runs the stock's part of several steps one after the
/// other, in the order given: an inlay's pocket, or a plain operation. A tool
/// that the next step also starts with stays in the spindle, and tools keep
/// one number each through the whole file: a bit the project carries under
/// two ids is one tool there (`Tool::same_bit`).
pub fn build_combined(project: &Project, step_ids: &[String]) -> Result<Built, Vec<String>> {
    build_combined_given(project, step_ids, &Parts::none())
}

/// As [`build_combined`], with the placed parts at hand, as [`build_given`]
/// takes them.
pub fn build_combined_given(project: &Project, step_ids: &[String], given: &Parts) -> Result<Built, Vec<String>> {
    if step_ids.is_empty() {
        return Err(vec!["Tick what the file should cut.".to_string()]);
    }
    let name_of = |id: &str| {
        project
            .steps
            .iter()
            .find(|j| j.id == id)
            .map_or("?", |j| j.name.as_str())
    };

    let mut parts: Vec<(&str, Built)> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    for id in step_ids {
        match build_given(project, id, Part::Pocket, None, None, given) {
            Ok(built) => parts.push((name_of(id), built)),
            Err(reasons) => errors.extend(
                reasons
                    .into_iter()
                    .map(|reason| format!("{}: {reason}", name_of(id))),
            ),
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let borrowed: Vec<(&str, &Built)> = parts.iter().map(|(name, b)| (*name, b)).collect();
    let ids: Vec<&str> = step_ids.iter().map(String::as_str).collect();
    let (first, what) = stock_file_label(project, &ids, true);
    let mut built = join(project, &borrowed, first, &what)?.built;

    let mut before: Vec<String> = Vec::new();
    // Material standing above the surface is only allowed for by the step that faces it off.
    for (i, id) in step_ids.iter().enumerate().skip(1) {
        if let Some((_, above)) = facing_start(project, id) {
            if above > 0.0 {
                before.push(format!(
                    "Make sure nothing stands in the way of {2} before \"{0}\", or put the facing first: it faces off {1} mm of material standing above the surface, but {2} {3} as if the surface were clear.",
                    name_of(id),
                    num(above),
                    if i == 1 { "the step" } else { "the steps" },
                    if i == 1 { "travels" } else { "travel" }
                ));
            }
        }
    }
    before.append(&mut built.before);
    built.before = before;
    Ok(built)
}

/// What the comment says that stands where a part begins in a joined file.
fn marker_text(index: usize, name: &str) -> String {
    format!("Step {}: {name}", index + 1)
}

/// Several parts cut from the stock, joined into one file.
#[derive(Debug, Clone, PartialEq)]
pub struct Joined {
    pub built: Built,
    /// For each part, the line of the file its comment stands on: the part
    /// is every line from there to the next part's.
    pub starts: Vec<u32>,
}

/// Joins the files of several parts cut from the stock into one, in the
/// order given; each comes with the name of its step. A tool that the next
/// part also starts with stays in the spindle, and tools keep one number
/// each through the whole file. The file is named by [`project_file_name`]
/// from `first`, the place in the list of the first entry it cuts, and
/// `what` it cuts: "stock", or the entries picked.
pub fn join(
    project: &Project,
    parts: &[(&str, &Built)],
    first: usize,
    what: &str,
) -> Result<Joined, Vec<String>> {
    let label = format!("{:02} {what}", first + 1);
    let design = project
        .design
        .as_ref()
        .ok_or_else(|| vec!["The project has no design.".to_string()])?;

    let mut tools: Vec<ProgramTool> = Vec::new();
    let mut moves: Vec<Move> = Vec::new();
    // The tool in the spindle and its speed, and where the tool is.
    let mut loaded: Option<(u32, u32)> = None;
    let mut at: Option<[f64; 3]> = None;
    for (index, (name, built)) in parts.iter().enumerate() {
        // Says where the part begins, for whoever reads the file and for
        // finding the part's lines again.
        let mut marker = Some(Move::Comment {
            text: marker_text(index, name),
        });
        // This part's tool numbers as they are in the whole file.
        let mut numbers: HashMap<u32, u32> = HashMap::new();
        for t in &built.program.tools {
            let number = match tools.iter().find(|known| known.tool.same_bit(&t.tool)) {
                Some(known) => known.number,
                None => {
                    let number = project.machine.first_tool + tools.len() as u32;
                    tools.push(ProgramTool {
                        number,
                        tool: t.tool.clone(),
                    });
                    number
                }
            };
            numbers.insert(t.number, number);
        }

        let part = &built.program.moves;
        let mut i = 0;
        while i < part.len() {
            match &part[i] {
                Move::ToolChange { number } => {
                    let number = numbers[number];
                    let rpm = match part.get(i + 1) {
                        Some(Move::SpindleOn { rpm }) => *rpm,
                        _ => 0,
                    };
                    match (loaded, at) {
                        (Some((have, have_rpm)), Some(from)) if have == number && rpm > 0 => {
                            // The same tool again: it stays in, still turning.
                            // The comment of a part with no moves between
                            // stays where it is.
                            if let Some(off) = moves.iter().rposition(|m| !matches!(m, Move::Comment { .. })) {
                                if matches!(moves[off], Move::SpindleOff) {
                                    moves.remove(off);
                                }
                            }
                            moves.extend(marker.take());
                            if rpm != have_rpm {
                                moves.push(Move::SpindleOn { rpm });
                            }
                            loaded = Some((number, rpm));
                            i += 2;
                            // It is not parked high above the work this time: travel at
                            // the higher of the two parts' travel heights.
                            if let Some(Move::RapidXy { to }) = part.get(i) {
                                let next = match part.get(i + 1) {
                                    Some(Move::Rapid { to }) => to[2],
                                    _ => from[2],
                                };
                                let z = from[2].max(next);
                                moves.push(Move::Rapid {
                                    to: [from[0], from[1], z],
                                });
                                moves.push(Move::Rapid {
                                    to: [to[0], to[1], z],
                                });
                                at = Some([to[0], to[1], z]);
                                i += 1;
                            }
                            continue;
                        }
                        _ => {
                            moves.extend(marker.take());
                            moves.push(Move::ToolChange { number });
                            loaded = Some((number, rpm));
                            at = None;
                        }
                    }
                }
                m @ (Move::Rapid { to } | Move::Feed { to, .. } | Move::Arc { to, .. }) => {
                    at = Some(*to);
                    moves.extend(marker.take());
                    moves.push(m.clone());
                }
                m => {
                    moves.extend(marker.take());
                    moves.push(m.clone());
                }
            }
            i += 1;
        }
        // A part with no moves, as a pocket that finds nothing left to
        // clear: its comment still says where it stands.
        moves.extend(marker.take());
    }

    let names: Vec<&str> = parts.iter().map(|(name, _)| *name).collect();
    let mut program = Program {
        name: format!("{} - {label} - {}", project.name, names.join(", ")),
        origin: Some(project.base.origin.describe(false)),
        tools,
        safe_z: parts
            .iter()
            .map(|(_, b)| b.program.safe_z)
            .fold(0.0, f64::max),
        moves,
    };
    project_numbers(project, &mut program);
    let (width, height) = design.placed_size();
    let thickness = project.base.thickness;
    let origin_at = project.base.origin.offset(width, height, thickness);
    let (gcode, interpreted, stats, stick_out) =
        finish(&program, &project.machine, "file", origin_at, thickness, false)?;

    // Where each part's comment came to stand.
    let mut starts: Vec<u32> = Vec::with_capacity(parts.len());
    let mut lines = gcode.lines().enumerate();
    for (index, (name, _)) in parts.iter().enumerate() {
        let wanted = carvera::comment_line(&marker_text(index, name));
        let line = lines
            .find(|(_, text)| *text == wanted)
            .map(|(at, _)| at as u32 + 1)
            .ok_or_else(|| {
                vec!["Internal error: a part of the joined file was not found again.".to_string()]
            })?;
        starts.push(line);
    }

    let mut before: Vec<String> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    // Said once for the whole file, not for each of its parts.
    let once: Vec<String> = origin_before(project, thickness, false)
        .into_iter()
        .chain(origin_probe_before(project, false))
        .chain(exact_board_before(project, width, height, false))
        .collect();
    let mut said: Vec<String> = Vec::new();
    for (name, built) in parts {
        // How far its bits stick out is said of the whole file, below.
        let own: Vec<&String> = built.stick_out.iter().filter_map(|s| s.said.as_ref()).collect();
        for w in built.before.iter().filter(|w| !own.contains(w)) {
            if once.contains(w) {
                if !said.contains(w) {
                    said.push(w.clone());
                }
            } else {
                before.push(format!("{name}: {w}"));
            }
        }
        warnings.extend(built.warnings.iter().map(|w| format!("{name}: {w}")));
        notes.extend(built.notes.iter().map(|w| format!("{name}: {w}")));
    }
    // The thickness always, with Z0 on the bed; the size where a part asked for it.
    said.sort_by_key(|w| once.iter().position(|o| o == w));
    before.extend(said);
    for item in origin_before(project, thickness, false)
        .into_iter()
        .chain(origin_probe_before(project, false))
    {
        if !before.contains(&item) {
            before.push(item);
        }
    }
    before.extend(stick_out.iter().filter_map(|s| s.said.clone()));
    let pocket: Vec<Region> = parts.iter().flat_map(|(_, b)| b.pocket.clone()).collect();
    let built = Built {
        part: Part::Pocket,
        stock: Stock {
            width,
            height,
            thickness,
            through: parts
                .iter()
                .map(|(_, b)| b.stock.through)
                .fold(0.0, f64::max),
        },
        narrow: parts.iter().flat_map(|(_, b)| b.narrow.clone()).collect(),
        cuttable: parts.iter().flat_map(|(_, b)| b.cuttable.clone()).collect(),
        flat_fit: None,
        frame: None,
        origin: None,
        piece: None,
        cut_width: None,
        shapes: extent(&pocket),
        tabs: parts.iter().flat_map(|(_, b)| b.tabs.clone()).collect(),
        file_name: project_file_name(project, first, what),
        stats,
        gcode,
        before,
        warnings,
        notes,
        program,
        interpreted,
        pocket,
        // The steps before it in the file are to have cut what one needs gone.
        gone: None,
        stick_out,
        machine: project.machine.clone(),
    };
    Ok(Joined { built, starts })
}

/// Why a ball end mill, `tool`, will not do for `task` where it asks for
/// `what`: of the operations only a contour cuts with one. `None` for any
/// other tool, and where there is nothing more to say than that it is not
/// what is asked for.
fn ball_refused(tool: &Tool, task: &Task, what: &str) -> Option<String> {
    if tool.kind != ToolKind::BallEnd {
        return None;
    }
    let why = match (what, task) {
        ("an end mill to cut the plug out", _) => {
            "which does not cut a square wall to the bottom: a plug is cut out with a flat end mill"
        }
        ("an end mill", Task::Pocket { .. }) => "which leaves no flat floor: a pocket takes a flat end mill",
        ("an end mill", Task::Facing { .. }) => "which leaves no flat floor: a facing takes a flat end mill",
        ("an end mill", Task::Flat { .. } | Task::Vcarve { .. }) => {
            "which leaves no flat floor: an inlay takes a flat end mill"
        }
        ("a drill or an end mill", _) => "which leaves a round bottom: a drilling takes a drill or a flat end mill",
        ("a V-bit", _) => "which has no point for sharp corners: a V-carve takes a V-bit",
        ("a V-bit or a corner-rounding bit", _) => {
            "which cuts no bevel or rounded edge: a chamfer takes a V-bit or a corner-rounding bit"
        }
        _ => return None,
    };
    Some(format!("\"{}\" is a ball end mill, {why}.", tool.name))
}

fn checked_tool<'a>(
    project: &'a Project,
    task: &Task,
    id: Option<&str>,
    kind: ToolKind,
    what: &str,
    errors: &mut Vec<String>,
) -> Option<&'a Tool> {
    let Some(id) = id else {
        errors.push(format!("Choose {what}."));
        return None;
    };
    let tool = project.tools.iter().find(|t| t.id == id);
    match tool {
        None => errors.push(format!(
            "The chosen tool is missing from the project. Choose {what} again."
        )),
        Some(t) if t.kind != kind => errors.push(
            ball_refused(t, task, what).unwrap_or_else(|| format!("\"{}\" is not {what}.", t.name)),
        ),
        Some(_) => {}
    }
    tool.filter(|t| t.kind == kind)
}

fn material_name(material: &Material) -> &str {
    material.key()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Preview {
    pub map: HeightMap,
    /// Problems found while cutting, each with its G-code line.
    pub problems: Vec<sim::SimProblem>,
    /// What is worth checking that the simulation found: the pieces the
    /// file cuts free. Not among the file's own warnings, which come from
    /// its shapes.
    pub checks: Vec<String>,
    pub built: Built,
}

/// Builds a step's pocket file and simulates that file on the stock.
pub fn preview_pocket(project: &Project, step_id: &str) -> Result<Preview, Vec<String>> {
    preview(project, step_id, Part::Pocket)
}

/// Builds the file for one part of a step and simulates that file on the
/// part's board.
pub fn preview(project: &Project, step_id: &str, part: Part) -> Result<Preview, Vec<String>> {
    Ok(simulated(build(project, step_id, part)?))
}

/// As [`preview`], with the height a facing that takes it from the list is
/// to start at, as [`build_with`] takes it.
pub fn preview_with(
    project: &Project,
    step_id: &str,
    part: Part,
    standing: Option<f64>,
) -> Result<Preview, Vec<String>> {
    Ok(simulated(build_with(project, step_id, part, standing)?))
}

/// As [`preview`], with the placed parts at hand, as [`build_given`] takes
/// them.
pub fn preview_given(project: &Project, step_id: &str, part: Part, parts: &Parts) -> Result<Preview, Vec<String>> {
    Ok(simulated(build_given(project, step_id, part, None, None, parts)?))
}

/// Builds one file that runs several steps on the stock, and simulates it.
pub fn preview_combined(project: &Project, step_ids: &[String]) -> Result<Preview, Vec<String>> {
    Ok(simulated(build_combined(project, step_ids)?))
}

/// As [`preview_combined`], with the placed parts at hand, as
/// [`build_given`] takes them.
pub fn preview_combined_given(project: &Project, step_ids: &[String], parts: &Parts) -> Result<Preview, Vec<String>> {
    Ok(simulated(build_combined_given(project, step_ids, parts)?))
}

/// Simulates a built file on its board.
/// A file already built, simulated by itself on a fresh board with what it
/// expects to be gone taken out, as [`preview`] simulates the files it
/// builds: for a file the list of steps built, such as that of a pocket that
/// clears only what is left.
pub fn preview_built(built: Built) -> Preview {
    simulated(built)
}

fn simulated(built: Built) -> Preview {
    let Stock {
        width,
        height,
        thickness,
        through,
    } = built.stock;
    let tools: HashMap<u32, Tool> = built
        .program
        .tools
        .iter()
        .map(|t| (t.number, t.tool.clone()))
        .collect();
    let mut map = crate::against::Grid::of_stock(width, height).block();
    if let Some(gone) = &built.gone {
        gone.clear(&mut map);
    }
    // The material before the file runs, where it goes down to the board's
    // bottom: what it cuts free is looked for only then.
    let segments = &built.interpreted.segments;
    let before = sim::reaches_bottom(segments, thickness).then(|| map.material(thickness));
    // Simulate what the file says, read back from its text.
    let holder = crate::stick_out::holder_of(&built.machine);
    let (mut problems, _, leasts) =
        sim::simulate_segments_held(&mut map, segments, &tools, thickness + through, holder);
    let mut built = built;
    problems.extend(crate::stick_out::settle(&mut built, &crate::stick_out::held(&leasts, &tools)));
    let checks = before
        .map(|before| sim::cut_free(&before, &map.material(thickness), map.nx, map.cell))
        .and_then(|freed| sim::cut_free_check(&freed, built.part == Part::Plug))
        .into_iter()
        .collect();
    Preview {
        map,
        problems,
        checks,
        built,
    }
}

/// Both parts of a V-carve inlay, simulated, and how they fit together.
#[derive(Debug, Clone, PartialEq)]
pub struct FitCheck {
    pub fit: Fit,
    pub pocket: Preview,
    pub plug: Preview,
}

/// Builds and simulates the pocket and the plug of a V-carve inlay, then
/// lowers the plug into the pocket and measures the fit.
pub fn check_fit(project: &Project, step_id: &str) -> Result<FitCheck, Vec<String>> {
    // Fail early for a flat inlay, before anything is simulated.
    fit_settings(project, step_id)?;
    let pocket = preview(project, step_id, Part::Pocket)?;
    let plug = preview(project, step_id, Part::Plug)?;
    let fit = fit_of(project, step_id, &pocket, &plug)?;
    Ok(FitCheck { fit, pocket, plug })
}

/// What a V-carve inlay's fit is measured against: all of
/// [`analysis::FitSettings`] but the problems of its two files.
fn fit_settings(project: &Project, step_id: &str) -> Result<analysis::FitSettings, Vec<String>> {
    let step = project
        .steps
        .iter()
        .find(|j| j.id == step_id)
        .ok_or_else(|| vec!["This inlay no longer exists.".to_string()])?;
    let Task::Vcarve {
        engagement_depth,
        glue_gap,
        vbit_tool_id,
        tuning,
        ..
    } = &step.task
    else {
        return Err(vec![
            "A flat inlay's fit is worked out from its outlines when a part is generated.".into(),
        ]);
    };
    // How high a V-bit's tip flat can hold a plug off at a sharp corner: the
    // pocket's corner is rounded to the flat's radius while the plug's stays
    // sharp, and the plug has to rise by that radius over the wall's slope
    // to clear it. 0 for a pointed bit.
    let tip_rise = vbit_tool_id
        .as_deref()
        .and_then(|id| project.tools.iter().find(|t| t.id == id))
        .map_or(0.0, |bit| {
            let (half_angle, tip_radius) = vbit_shape(bit);
            tip_radius / half_angle.tan()
        });
    Ok(analysis::FitSettings {
        engagement: *engagement_depth,
        pocket_depth: engagement_depth + glue_gap,
        trim_depth: tuning.trim_depth,
        tip_rise,
        problems: 0,
    })
}

/// Lowers an already simulated plug into an already simulated pocket of the
/// same V-carve inlay and measures the fit.
pub fn fit_of(
    project: &Project,
    step_id: &str,
    pocket: &Preview,
    plug: &Preview,
) -> Result<Fit, Vec<String>> {
    progress::report(Stage::Fit, 0, 0);
    let settings = analysis::FitSettings {
        problems: pocket.problems.len() + plug.problems.len(),
        ..fit_settings(project, step_id)?
    };
    let frame = plug.built.frame.ok_or_else(|| {
        vec!["Internal error: the plug has no position on the stock.".to_string()]
    })?;
    // A plug cut out of a larger board is only what lies inside the cut: the
    // rest of that board is not there when the plug goes in.
    // A pocket cut into a surface below the stock's is measured from that
    // surface, as one at the stock's surface is.
    let start = project
        .steps
        .iter()
        .find(|j| j.id == step_id)
        .map_or(0.0, |j| j.task.inlay_start());
    let raised;
    let pocket_map = if start > 0.0 {
        let mut map = pocket.map.clone();
        for z in &mut map.z {
            *z += start as f32;
        }
        raised = map;
        &raised
    } else {
        &pocket.map
    };
    let masked;
    let plug_map = match plug.built.piece {
        Some([x0, y0, x1, y1]) => {
            let mut map = plug.map.clone();
            for iy in 0..map.ny {
                for ix in 0..map.nx {
                    let [x, y] = map.centre(ix, iy);
                    if x < x0 || x > x1 || y < y0 || y > y1 {
                        map.z[iy * map.nx + ix] = f32::NAN;
                    }
                }
            }
            masked = map;
            &masked
        }
        None => &plug.map,
    };
    analysis::fit(pocket_map, plug_map, frame, &settings)
        .ok_or_else(|| vec!["The plug does not lie over the stock at all.".to_string()])
}

fn num(v: f64) -> String {
    let s = format!("{:.3}", (v * 1000.0).round() / 1000.0);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// The name of every file the project makes, wherever it is made (an
/// operation's own file, the Files tab, an agent's export): the project's
/// name, the place in the list of the first entry the file cuts, from 1, so
/// that the machine's file list shows the files in the order they are cut,
/// and `what` the file cuts, in words.
pub(crate) fn project_file_name(project: &Project, first: usize, what: &str) -> String {
    let called = format!("{} {:02} {what}", project.name, first + 1);
    format!("{}.{}", file_stem(&called), carvera::FILE_EXTENSION)
}

/// What one entry's file cuts, in words, for [`project_file_name`]: an
/// operation by its name; an inlay's file also says which part it is.
pub(crate) fn cut_label(step: &Step, part: Part) -> String {
    if step.task.is_inlay() {
        format!("{} {}", step.name, part_name(part, &step.task))
    } else {
        step.name.clone()
    }
}

/// Where a file cut from the stock begins in the list and what it cuts, for
/// [`project_file_name`], from the ids of the entries it cuts in their order:
/// one entry is named after itself, so its file has the name it has in its
/// own panel; a whole stretch between two steps done by hand is "stock"; a
/// few of a stretch are named after the first of them.
pub(crate) fn stock_file_label(
    project: &Project,
    step_ids: &[&str],
    whole: bool,
) -> (usize, String) {
    let first = step_ids.first().map_or(0, |id| place_of(project, id));
    let one = || {
        project
            .steps
            .get(first)
            .map_or_else(|| "stock".to_string(), |step| cut_label(step, Part::Pocket))
    };
    let what = match step_ids.len() {
        0 | 1 => one(),
        _ if whole => "stock".to_string(),
        n => format!("{} and {} more", one(), n - 1),
    };
    (first, what)
}

/// The place of an entry in the project's list, from 0.
pub(crate) fn place_of(project: &Project, step_id: &str) -> usize {
    project
        .steps
        .iter()
        .position(|step| step.id == step_id)
        .unwrap_or(0)
}

/// Letters, digits, dashes and underscores only, so the name is safe on the
/// machine's SD card and in its file list.
fn file_stem(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-').to_string();
    if out.is_empty() {
        "inlay".into()
    } else {
        out
    }
}

#[cfg(test)]
pub(crate) mod tests;
