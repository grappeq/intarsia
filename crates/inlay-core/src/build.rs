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
use crate::ops::chamfer::{self, EdgeBit, EdgePlan, EdgeSpec};
use crate::ops::pass_count;
use crate::ops::clear::{
    centres, clear_centres, finish_wall_pieces, finish_walls, raster_centres, tracks_within, ClearParams,
};
use crate::ops::profile::{
    follow, follow_depths, follow_line, follow_with, profile, profile_with, Placed, ProfileError,
    ProfileParams, ProfileReport, Tabs,
};
use crate::ops::vcarve::{
    narrow_parts, plug_relief, vcarve, vcarve_plug, VcarveError, VcarveParams,
};
use crate::post::carvera;
use crate::progress::{self, Stage};
use crate::project::{
    DrillDepth, FacingStop, FeatureKind, InsertStyle, Machine, OriginX, OriginY, OriginZ, PassDirection,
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
        }
    }

    /// The area of `regions`, down to `depth`.
    fn over(regions: &[Region], depth: f64) -> Gone {
        Gone {
            strips: Vec::new(),
            areas: vec![(regions.to_vec(), depth)],
            lines: Vec::new(),
        }
    }

    /// This and `other` both.
    fn and(mut self, other: Gone) -> Gone {
        self.strips.extend(other.strips);
        self.areas.extend(other.areas);
        self.lines.extend(other.lines);
        self
    }

    /// Takes the strips and the areas out of `map`.
    fn clear(&self, map: &mut HeightMap) {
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
        for (regions, depth) in &self.areas {
            let Some([x0, y0, x1, y1]) = extent(regions) else {
                continue;
            };
            let index = |v: f64, n: usize| ((v / map.cell).floor().max(0.0) as usize).min(n);
            for iy in index(y0, map.ny)..index(y1 + map.cell, map.ny) {
                for ix in index(x0, map.nx)..index(x1 + map.cell, map.nx) {
                    let centre = map.centre(ix, iy);
                    if regions.iter().any(|r| r.contains(centre)) {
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
    // contour, a chamfer or a drilling that takes its heights from the model
    // cuts each shape from where to where the model says, and never to the
    // depths typed into it.
    let refused = crate::heights::refusals(project, step);
    let cuts = match (&step.from_model, &step.task) {
        (
            Some(_),
            Task::Pocket { .. } | Task::Contour { .. } | Task::Chamfer { .. } | Task::Drill { .. },
        ) => Some(crate::heights::shape_cuts(project, step)?),
        _ => None,
    };
    if !refused.is_empty() {
        return Err(refused);
    }
    let through_cut = Setup::of(project, step).through_cut;
    let design = project
        .design
        .as_ref()
        .ok_or_else(|| vec!["The project has no design.".to_string()])?;
    // Of a step tied to the model, its shapes band by band, or a drilling's
    // and a chamfer's shape by shape, and what is to be said of them.
    let shape_by_shape = matches!(step.task, Task::Chamfer { .. } | Task::Drill { .. });
    let (bands, said_of_bands) = match &cuts {
        Some(cuts) if !shape_by_shape => tied_bands(project, step, cuts, through_cut)?,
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
            Task::Contour { depth: None, .. } | Task::Drill { depth: None, .. } | Task::Pocket { .. }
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
    } else if matches!(&step.task, Task::Drill { .. }) {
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
    let mut lines = design.placed_lines(&step.region_ids);
    for line in &mut lines {
        line.dedup_by(|a, b| distance(*a, *b) < 1e-9);
    }
    lines.retain(|line| line.len() >= 2);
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
        // A V-bit has no such choice: it does not cut through the stock.
        let v_bit = match &step.task {
            Task::Contour {
                tool_id: Some(id), ..
            } => project
                .tools
                .iter()
                .find(|t| &t.id == id && t.kind == ToolKind::VBit),
            _ => None,
        };
        errors.push(match part {
            _ if plain => format!(
                "The cut is {} mm deep but the stock is only {} mm thick.{}",
                num(depth),
                num(thickness),
                match v_bit {
                    Some(tool) => format!(
                        " \"{}\" is a V-bit, which does not cut through the stock: make the cut shallower.",
                        tool.name
                    ),
                    None if matches!(&step.task, Task::Contour { .. } | Task::Drill { .. }) => {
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
    };
    // What is to be gone first: of a pocket's or a contour's bands; of a
    // drilling's holes and a chamfer's edges, each from where it starts. A
    // chamfer says too what is to be cut beside its edges first.
    let first = match &step.task {
        Task::Drill { .. } | Task::Chamfer { .. } => {
            let below: Vec<(f64, Vec<u32>)> = shapes
                .iter()
                .filter(|s| s.cut.start > 0.0)
                .map(|s| (s.cut.start, vec![s.shape]))
                .collect();
            material_above_shapes(project, &below, shapes.len())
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
        ) => {
            let bands = if tied {
                bands.clone()
            } else {
                vec![drawn(ctx.start, false, Side::Inside)]
            };
            plain_pocket(&mut ctx, &bands, clearing_tool_ids)
        }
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
                .and_then(|cuts| crate::heights::since_built(step, cuts, project.base.thickness))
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
    /// The stock as it stands when the list gets to the step, for a pocket
    /// that clears only what is left. None where it is not known.
    stock: Option<&'a HeightMap>,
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
    /// outline clears, how deep it ends. Empty for drawn shapes.
    parts: Vec<(u32, Vec<Region>, Option<f64>)>,
    /// Of the model's areas that run past the part's open edges into the
    /// waste, with the tool let past them: how far each runs.
    open: Vec<OpenRun>,
}

/// How far a model's area runs past its part's open edges into the waste,
/// for a tool let past them.
#[derive(Debug, Clone)]
struct OpenRun {
    shape: u32,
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
    let mut past_the_edge: Vec<u32> = Vec::new();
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
            let mut past = false;
            let mut left_out = false;
            let mut under_others = false;
            for area in areas {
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
                    under_others = true;
                    continue;
                }
                if open {
                    written.extend(ring.iter().cloned());
                    written = union(&written);
                }
                let whole = total_area(&written);
                let regions = within_the_stock(&written);
                if regions.is_empty() {
                    left_out = true;
                    continue;
                }
                past |= !open && whole - total_area(&regions) > SLIVER_AREA;
                let open_run = open.then(|| OpenRun {
                    shape: cut.shape,
                    margin: true,
                    open: margin,
                    written,
                    outline: own.clone(),
                    cut: regions.clone(),
                });
                add_to_bands(&mut bands, cut.shape, regions, area.start, area.depth, false, Side::Inside, open_run, Some(area.depth));
            }
            if past && !past_the_edge.contains(&cut.shape) {
                past_the_edge.push(cut.shape);
            }
            if left_out {
                nothing.push(format!(
                    "Of shape {}, the part's outline, an area lies wholly outside the stock, so it is not cut.",
                    cut.shape
                ));
            }
            if under_others {
                nothing.push(format!(
                    "Of shape {}, the part's outline, an area lies wholly under another part, so it is not cut.",
                    cut.shape
                ));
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
                    shape: cut.shape,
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
                past_the_edge.push(cut.shape);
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
            crate::heights::capital(&crate::heights::shapes_named(&past_the_edge, "reaches", "reach")),
            if past_the_edge.len() == 1 { "it" } else { "them" }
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
    Ok((bands, warnings))
}

/// Adds a shape's areas, cut from `start` to `depth`, to the band of those
/// heights and side, or to a new one. `within`: of an area a pocket on the
/// part's outline clears, how deep it ends.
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
    within: Option<f64>,
) {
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
    let below: Vec<(f64, Vec<u32>)> = bands
        .iter()
        .enumerate()
        .filter(|(i, band)| band.start > 0.0 && !uncovered(bands, *i, clears_areas).is_empty())
        .map(|(_, band)| (band.start, band.shapes.clone()))
        .collect();
    let all = bands.iter().map(|b| b.shapes.len()).sum();
    material_above_shapes(project, &below, all)
}

/// What is to be gone before a step tied to the model runs: the material above
/// `below`, each shape that starts below the surface with how deep, of `all`
/// the shapes the step cuts. None when there are none.
fn material_above_shapes(project: &Project, below: &[(f64, Vec<u32>)], all: usize) -> Option<String> {
    use crate::heights::{list_of_shapes, shapes_named};
    // Each depth, with the shapes that start there.
    let mut starts: Vec<(f64, Vec<u32>)> = Vec::new();
    for (start, its) in below {
        match starts.iter_mut().find(|(s, _)| (s - start).abs() < 1e-9) {
            Some((_, shapes)) => shapes.extend(its),
            None => starts.push((*start, its.clone())),
        }
    }
    let design = project.design.as_ref()?;
    // Whether a shape begins at the top of its part.
    let at_the_top = |id: &u32| {
        let feature = design
            .regions
            .iter()
            .find(|r| r.id == *id)
            .and_then(|r| r.feature.as_ref());
        feature.is_some_and(|f| {
            let part = design.models.iter().find(|m| m.id == f.model);
            match (f.top, part) {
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
                    shapes_named(shapes, "starts", "start")
                }
            ))
        }
        [(start, shapes)] => Some(format!(
            "Run this after the material above {} mm is gone over {}, where {}.",
            num(*start),
            list_of_shapes(shapes),
            if shapes.len() == 1 { "it starts" } else { "they start" }
        )),
        several => Some(format!(
            "Run this after the material above its shapes is gone: {}.",
            several
                .iter()
                .map(|(start, shapes)| format!("{} mm over {}", num(*start), list_of_shapes(shapes)))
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
    let drilling = matches!(step.task, Task::Drill { .. });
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
        let within: Vec<Region> = intersection(&region, std::slice::from_ref(&stock))
            .into_iter()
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
                    "The centre of shape {} lies outside the stock, so it is not drilled. It is left out.",
                    cut.shape
                )
            } else {
                format!(
                    "Nothing of shape {} lies within the stock, so it is not cut. It is left out.",
                    cut.shape
                )
            });
            continue;
        }
        if region.area() - total_area(&within) > SLIVER_AREA {
            past_the_edge.push(cut.shape);
        }
        shapes.push(TiedShape {
            shape: cut.shape,
            region,
            feature,
            cut: cut.clone(),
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
        let typed = s.cut.part.as_ref().and(s.cut.depth);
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
    tracks: Vec<(Vec<Region>, Vec<f64>)>,
    /// How far the last pass's axis is from the edge.
    aside: f64,
    /// What is to be cut beside the edge first, in words.
    firsts: Vec<String>,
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
    tracks: &[(Vec<Region>, Vec<f64>)],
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
        for q in along(track) {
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
/// leaves.
fn left_in_corners(
    region: &Region,
    side: Side,
    edge: &crate::project::EdgeShape,
    tracks: &[(Vec<Region>, Vec<f64>)],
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
                        let rho = track.iter().map(|t| t.distance_to_boundary(p)).fold(f64::INFINITY, f64::min);
                        lift(rho).map(|l| deepest - l)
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
fn tip_runs(runs: &[(u32, Side, f64, f64)]) -> String {
    use crate::heights::list_of_shapes;
    let mm = |v: f64| num((v * 100.0).round() / 100.0);
    // By what is said of it: its side, how far aside, how deep.
    let mut groups: Vec<(Side, String, String, f64, Vec<u32>)> = Vec::new();
    for &(shape, side, aside, bottom) in runs {
        let (aside, deep) = (mm(aside), mm(bottom));
        match groups.iter_mut().find(|g| g.0 == side && g.1 == aside && g.2 == deep) {
            Some(group) => {
                group.3 = group.3.max(bottom);
                group.4.push(shape);
            }
            None => groups.push((side, aside, deep, bottom, vec![shape])),
        }
    }
    groups.sort_by(|a, b| b.3.total_cmp(&a.3));
    let said: Vec<String> = groups
        .into_iter()
        .map(|(side, aside, deep, _, mut shapes)| {
            shapes.sort_unstable();
            shapes.dedup();
            let side = if side == Side::Inside { "inside" } else { "outside" };
            format!("{aside} mm {side} the outline of {}, {deep} mm deep", list_of_shapes(&shapes))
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
        if bottom >= thickness {
            ctx.errors.push(format!(
                "Going round shape {n}, the bit's tip would run {} mm deep, but the stock is only {} mm thick.",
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
            if track.is_empty() {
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
            for q in along(&probe) {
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
                "Going round shape {n}, the tip of \"{}\" would run {} mm deep, below the floor of shape {id} beside the edge, {} mm deep: {help}",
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
        let mut hit: Option<(u32, f64, bool)> = None;
        for (track, depths) in &tracks {
            let tip = thickness - (start + depths.iter().copied().fold(0.0, f64::max));
            for q in along(track) {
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
            // The box round each area, quick to ask first.
            let boxes: Vec<[f64; 4]> = areas
                .iter()
                .map(|(_, r, ..)| {
                    r.outer.iter().fold([f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY], |b, p| {
                        [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])]
                    })
                })
                .collect();
            hit = reaching(&tracks, |q: Point| {
                let d = s.region.distance_to_boundary(q);
                let solid = (side == Side::Inside) != s.region.contains(q);
                if solid && d <= plan_width(s) + 0.05 {
                    return None;
                }
                if !on_the_part(q) {
                    return None;
                }
                // Where no area of the part holds it, nothing of the part's
                // is known there: the part's shapes as written always have
                // an area at its top, holding all of it.
                areas
                    .iter()
                    .zip(&boxes)
                    .filter(|(_, b)| q[0] >= b[0] && q[0] <= b[2] && q[1] >= b[1] && q[1] <= b[3])
                    .map(|(a, _)| a)
                    .filter(|(_, r, ..)| r.contains(q))
                    .min_by(|a, b| a.1.area().total_cmp(&b.1.area()))
                    .map(|(id, _, floor, ..)| (*id, *floor, true))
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
            ctx.errors.push(if known {
                format!(
                    "Going round shape {n}, \"{}\" would cut into the wall of shape {id}, {} mm from its axis: {narrower}",
                    bit.name,
                    mm(rho)
                )
            } else {
                format!(
                    "Going round shape {n}, \"{}\" would come within {} mm of its axis to what stands in or round shape {id}, which is taken to stand to the stock's surface, to be safe, as how high it stands is not known: {narrower}",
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
            let swept = offset(std::slice::from_ref(&s.region), reach);
            let into: f64 = swept
                .iter()
                .map(|r| total_area(&intersection(r, &others)))
                .sum();
            if into > SLIVER_AREA {
                ctx.errors.push(format!(
                    "Going round shape {n}, \"{}\" reaches {} mm out from the edge, and another part lies within that: move the parts further apart.",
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
            let (area, most) = left_in_corners(&s.region, side, &edge, &tracks, |rho| bit_lift(&shape_of_bit, rho));
            if area > SLIVER_AREA {
                ctx.warnings.push(format!(
                    "{} mm² of the {} of shape {n} is left in its corners, up to {} mm of material: a round bit does not reach into a corner.",
                    num((area * 10.0).round() / 10.0),
                    if edge.radius.is_some() { "rounding" } else { "bevel" },
                    mm(most)
                ));
            }
        }
        // It comes down from as much higher as tied steps leave on the
        // floor its edge's top is on: its bevel stays where the model has
        // it, and its tip does not come fast down into what was left.
        let approach =
            (start - crate::heights::left_on_the_floor_under(project, ctx.step, &s.feature)).max(0.0);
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
            follow_depths(&mut path, track, &depths, run.approach, cutting.feed, cutting.plunge);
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
                .map(|run| (run.shape.shape, run.side, run.aside, run.bottom))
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
            ctx.notes.push(format!(
                "\"{}\" bevels {} mm from one track, so a {} mm bevel is cut in {} layers, {} times round each outline.{instead}",
                bit.name,
                num((plan.one_track * 100.0).floor() / 100.0),
                num(*width),
                plan.layers,
                plan.passes.len()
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
            let beside = Gone::beside(region, run.side, run.aside + body + 0.2, run.bottom);
            if run.start > 0.0 {
                let reach = if run.side == Side::Inside {
                    plan_width(run.shape) + body + 0.2
                } else {
                    0.2
                };
                beside.and(Gone::over(&offset(region, reach), run.start))
            } else {
                beside
            }
        })
        .reduce(Gone::and);
    Some(Cut {
        tools: vec![ProgramTool {
            number,
            tool: bit.clone(),
        }],
        moves: path.finish(),
        pocket: shapes.iter().map(|s| s.region.clone()).collect(),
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
        let tool = checked_tool(self.project, id, kind, what, &mut self.errors)?;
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
    let end_mills = if tied {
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
            let through: Vec<u32> = bands
                .iter()
                .filter(|b| b.depth >= thickness)
                .flat_map(|b| b.shapes.iter().copied())
                .collect();
            // Those with a depth typed are cut through as typed, whatever
            // the part has.
            let typed = ctx.step.from_model.as_ref().map(|tie| &tie.depths);
            let (typed, own): (Vec<u32>, Vec<u32>) =
                through.iter().partition(|id| typed.is_some_and(|d| d.contains_key(id)));
            let said = |ids: &[u32], why: &str| {
                format!(
                    "{} cut right through the stock, {why}.",
                    crate::heights::capital(&crate::heights::shapes_named(ids, "is", "are")),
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
    for (shape, part, within) in bands.iter().flat_map(|b| &b.parts) {
        if offset(part, -smallest.diameter / 2.0).is_empty() {
            let warning = match within {
                Some(depth) => format!(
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
            Some(stock) => {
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
        .reduce(Gone::and);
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

/// Looks up and checks every clearing end mill of a step tied to the model,
/// as [`Context::end_mills`] does, each held to the deepest band it fits in,
/// which is the deepest it cuts: a short tool that clears only the shallow
/// bands is not refused for a deep hole it does not fit in. One that fits in
/// none is held to the shallowest, and is left out with a warning.
fn held_to_their_levels<'a>(
    ctx: &mut Context<'a>,
    bands: &[Band],
    ids: &[String],
) -> Option<Vec<(&'a Tool, CuttingSettings)>> {
    let deepest = ctx.depth;
    let mut found = Vec::new();
    for id in ids {
        let diameter = ctx
            .project
            .tools
            .iter()
            .find(|t| &t.id == id && t.kind == ToolKind::FlatEnd)
            .map(|t| t.diameter);
        let depths = bands.iter().filter(|b| {
            diameter.is_some_and(|d| !offset(&b.regions, -d / 2.0).is_empty())
        });
        ctx.depth = depths
            .map(|b| b.depth)
            .reduce(f64::max)
            .or_else(|| bands.iter().map(|b| b.depth).reduce(f64::min))
            .unwrap_or(deepest);
        found.push(ctx.tool(Some(id), ToolKind::FlatEnd, "an end mill"));
    }
    ctx.depth = deepest;
    found.into_iter().collect()
}

/// Warns of each of the model's areas that runs past the part's open edges
/// less far than `tool` reaches round its centre in that area's band, by
/// `radii`, one to a band: what the tool leaves where such an edge meets a
/// wall then stands on the part, and not in the waste. As the area was
/// written, or as the stock's edge or another part cut it short.
fn open_edges_warning(ctx: &mut Context, bands: &[Band], tool: &Tool, radii: &[f64]) {
    for (band, &radius) in bands.iter().zip(radii) {
        for run in &band.open {
            let warning = match run.short_of(radius) {
                None => continue,
                Some(Short::Written) if run.margin => format!(
                    "The radius of \"{}\" is {} mm, and Clear round the part is only {} mm at shape {}, the part's outline: the tool leaves material on the part where its open edges meet its walls. Set Clear round the part to at least the radius, or choose a smaller tool.",
                    tool.name,
                    num(radius),
                    num(run.open),
                    run.shape
                ),
                Some(Short::Written) => format!(
                    "The radius of \"{}\" is {} mm, and shape {} runs only {} mm past the part's open edges: the tool leaves material on the part where those edges meet its walls. Write the part's shapes anew for the tool (in Edit, with the part selected: Its file, Write the shapes anew), or choose a smaller one.",
                    tool.name,
                    num(radius),
                    run.shape,
                    num(run.open)
                ),
                Some(Short::CutShort) => format!(
                    "The radius of \"{}\" is {} mm, and the stock's edge or another part leaves shape {} less than that past the part's open edges: the tool leaves material on the part where those edges meet its walls. Move the part further from them, or choose a smaller tool.",
                    tool.name,
                    num(radius),
                    run.shape
                ),
            };
            if !ctx.warnings.contains(&warning) {
                ctx.warnings.push(warning);
            }
        }
    }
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


/// A contour: an end mill or a V-bit taken along the outlines of the shapes, outside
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
    let engraving = chosen.is_some_and(|t| t.kind == ToolKind::VBit);
    let depth = ctx.depth;
    if engraving {
        // A cone is not held to its flute length as a cylinder is: how deep
        // it may go is checked below, against the height of its cone.
        ctx.depth = 0.0;
    }
    let found = ctx.tool(
        tool_id,
        if engraving {
            ToolKind::VBit
        } else {
            ToolKind::FlatEnd
        },
        "an end mill or a V-bit",
    );
    ctx.depth = depth;
    let (tool, cutting) = found?;
    if !ctx.errors.is_empty() || (regions.is_empty() && lines.is_empty()) {
        return None;
    }
    if engraving && (through || tabs) {
        if through {
            ctx.errors.push(format!(
                "\"{}\" is a V-bit, which does not cut through the stock. Give the cut a depth.",
                tool.name
            ));
        }
        if tabs {
            ctx.errors.push(format!(
                "\"{}\" is a V-bit, which leaves no tabs. Turn the tabs off.",
                tool.name
            ));
        }
        return None;
    }
    // Half the width of what the tool cuts at the level each band's cut
    // starts from: an end mill's own, a V-bit's as wide as its depth makes it.
    let mut radii: Vec<f64> = Vec::new();
    for band in &bands {
        let (depth, start) = (band.depth, band.start);
        radii.push(if engraving {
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
        // never ramps, and its line has no wall to finish.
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
            }
            follow_line(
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
            // Above a start depth the whole cone has to pass: as wide as it is
            // at the surface, and a little over for the grid of the simulation.
            let (half, tip) = vbit_shape(tool);
            let body = 2.0 * (tip + depth * half.tan()).min(tool.diameter / 2.0);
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
                };
                gone = Some(match gone {
                    Some(gone) => gone.and(strips),
                    None => strips,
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
        // The lines after the outlines: a slot as wide as the tool, without tabs.
        follow_line(&mut path, lines_of(i), &params);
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
            };
            gone = Some(match gone {
                Some(gone) => gone.and(strips),
                None => strips,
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
        match build(project, id, Part::Pocket) {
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

fn checked_tool<'a>(
    project: &'a Project,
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
        Some(t) if t.kind != kind => errors.push(format!("\"{}\" is not {what}.", t.name)),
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

/// Builds one file that runs several steps on the stock, and simulates it.
pub fn preview_combined(project: &Project, step_ids: &[String]) -> Result<Preview, Vec<String>> {
    Ok(simulated(build_combined(project, step_ids)?))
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
pub(crate) mod tests {
    use super::*;
    use crate::project::{
        BaseStock, Design, DesignRegion, OriginX, OriginY, Step, WorkOrigin, DEFAULT_TIP_CLEARANCE,
    };
    use crate::tools::fixtures::{end_mill, v_bit};
    use crate::tools::CuttingSettings;

    /// A 60 x 40 mm page with a 30 x 20 mm rectangle and an L shape.
    pub(crate) fn project() -> Project {
        Project {
            id: "p".into(),
            name: "Test board".into(),
            design: Some(Design {
                source_name: "t.svg".into(),
                width: 60.0,
                height: 40.0,
                scale: 1.0,
                mirror: false,
                layers: Vec::new(),
                models: Vec::new(),
                regions: vec![
                    DesignRegion {
                        open: false,
                        id: 0,
                        color: None,
                        layer: 0,
                        outer: vec![[5.0, 5.0], [35.0, 5.0], [35.0, 25.0], [5.0, 25.0]],
                        holes: vec![],
                        feature: None,
                    },
                    DesignRegion {
                        open: false,
                        id: 1,
                        color: None,
                        layer: 0,
                        outer: vec![
                            [40.0, 5.0],
                            [55.0, 5.0],
                            [55.0, 12.0],
                            [47.0, 12.0],
                            [47.0, 35.0],
                            [40.0, 35.0],
                        ],
                        holes: vec![],
                        feature: None,
                    },
                ],
            }),
            steps: vec![Step {
                id: "j".into(),
                name: "Flat inlay 1".into(),
                material: Material::HARDWOOD,
                region_ids: vec![0, 1],
                setup: None,
                color: None,
                cut_out_tool_id: None,
                row_profiles: Default::default(),
                cut_overrides: Default::default(),
                suppressed: false,
                task: Task::Flat {
                    tabs_at: Vec::new(),
                    tabs_free: Vec::new(),
                    tabs_by: Default::default(),
                    start_depth: 0.0,
                    pocket_depth: 2.0,
                    allowance: 0.1,
                    tabs: false,
                    clearing_tool_ids: vec!["t-endmill".into()],
                    insert_thickness: 4.0,
                    insert_margin: 8.0,
                    insert_style: InsertStyle::Loose,
                    saw_gap: 1.5,
                    cut_out: false,
                },
                from_model: None,
            }],
            tools: vec![end_mill(), v_bit()],
            tool_numbers: Default::default(),
            profiles: Vec::new(),
            base: BaseStock::default(),
            machine: Machine::default(),
            setup: Setup::default(),
            ramp_angles: Default::default(),
            ramp_defaults: false,
            check: Default::default(),
        }
    }

    fn with_inlay(task: Task) -> Project {
        let mut p = project();
        p.steps[0].task = task;
        p
    }

    #[test]
    fn builds_a_file_that_obeys_the_firmware_rules_and_reads_back() {
        let built = build_pocket(&project(), "j").unwrap();
        assert_eq!(built.file_name, "Test-board-01-Flat-inlay-1-pocket.cnc");
        assert!(built.gcode.starts_with("(Test board - Flat inlay 1 - pocket)\n(T1  D3.175x22 1F Downcut  D=3.175 CR=0 SD=3.175 FL=22 - flat end mill)\n(Z0 = top of the stock, X0 Y0 = left bottom corner of the stock)\nG90 G94\nG17\nG21\nM6 T1\nS12000 M3\nG54\n"));
        assert!(built.gcode.ends_with("M5\nG28\nM30\n"));
        assert_eq!(carvera::lint(&built.gcode), Vec::<String>::new());
        assert_eq!(built.stats.tools, ["Ø3.175×22 1F Downcut"]);
        assert!(built.stats.cutting_length > 500.0);
        assert!(built.stats.minutes > 1.0);
    }

    #[test]
    fn a_model_placed_in_the_stock_changes_nothing_of_what_is_built() {
        // A project names its models by their fingerprints, and the core
        // never has the models themselves: what is built from the drawing
        // is built the same with a part placed, also one whose model is
        // nowhere, that does not fit the stock and lies off the board.
        let plain = build_pocket(&project(), "j").unwrap();
        let mut with_part = project();
        with_part
            .design
            .as_mut()
            .unwrap()
            .models
            .push(crate::project::PlacedModel {
                id: 1,
                fingerprint: "0123456789abcdef".repeat(4),
                name: "missing.step".into(),
                body: None,
                up: crate::project::Up::MinusZ,
                turn: 30.0,
                at: [-500.0, 900.0],
                lift: 4.0,
                size: [40.0, 20.0, 600.0],
            });
        with_part.validate().unwrap();
        assert!(!with_part.model_checks().is_empty());
        let built = build_pocket(&with_part, "j").unwrap();
        assert_eq!(built.gcode, plain.gcode);
        assert_eq!(built.file_name, plain.file_name);
    }

    /// The move list survives being written as G-code and read back.
    #[test]
    fn interpreted_file_matches_the_moves_it_was_written_from() {
        use crate::toolpath::Move;
        let built = build_pocket(&project(), "j").unwrap();
        // Moves too short to show in three decimals are not written, so the
        // count may differ; the cutting done may not.
        let mut written = 0.0;
        let mut at: Option<[f64; 3]> = None;
        for m in &built.program.moves {
            let to = match m {
                Move::Feed { to, .. } | Move::Rapid { to } => *to,
                Move::ToolChange { .. } => {
                    at = None;
                    continue;
                }
                _ => continue,
            };
            if let (Some(a), Move::Feed { .. }) = (at, m) {
                written += (0..3).map(|k| (to[k] - a[k]).powi(2)).sum::<f64>().sqrt();
            }
            at = Some(to);
        }
        let read = built.interpreted.cutting_length();
        assert!(written > 500.0);
        // Curves are written as arcs, a hair longer than the straight cuts they replace.
        assert!(
            (written - read).abs() < 2e-3 * written,
            "{written} mm written, {read} mm read back"
        );
        // The file ends where the moves end, and goes no deeper.
        let last = built
            .interpreted
            .segments
            .iter()
            .rfind(|s| !s.rapid)
            .unwrap();
        let end = built
            .program
            .moves
            .iter()
            .rev()
            .find_map(|m| match m {
                Move::Feed { to, .. } => Some(*to),
                _ => None,
            })
            .unwrap();
        for k in 0..3 {
            assert!((last.to[k] - end[k]).abs() <= 0.0005 + 1e-9);
        }
        let lowest = |zs: &mut dyn Iterator<Item = f64>| zs.fold(f64::INFINITY, f64::min);
        let deepest_read = lowest(&mut built.interpreted.segments.iter().map(|s| s.to[2]));
        assert!((deepest_read + 2.0).abs() < 1e-9);
    }

    /// The simulated pocket matches the shape the tool can reach: full depth
    /// everywhere inside it, untouched everywhere outside.
    #[test]
    fn simulated_pocket_has_no_gouges_and_no_leftover_material() {
        let project = project();
        let preview = preview_pocket(&project, "j").unwrap();
        assert_eq!(preview.problems, []);

        // The pocket the tool is asked for: the cuttable shape plus half the
        // allowance. Nothing may be cut outside it, and all of it must be cut.
        let wanted = preview.built.pocket.clone();
        let reachable = wanted.clone();
        let map = &preview.map;
        // A cell's centre can sit up to 0.71 cells from a boundary it straddles.
        let margin = map.cell;
        let (mut inside, mut outside) = (0, 0);
        for iy in 0..map.ny {
            for ix in 0..map.nx {
                let p = map.centre(ix, iy);
                let z = map.at(ix, iy) as f64;
                let in_design = wanted.iter().any(|r| r.contains(p));
                let edge_distance = wanted
                    .iter()
                    .map(|r| r.distance_to_boundary(p))
                    .fold(f64::INFINITY, f64::min);
                if !in_design && edge_distance > margin {
                    assert_eq!(z, 0.0, "gouge outside the shape at {p:?}");
                    outside += 1;
                }
                let reach = reachable.iter().any(|r| r.contains(p));
                let reach_edge = reachable
                    .iter()
                    .map(|r| r.distance_to_boundary(p))
                    .fold(f64::INFINITY, f64::min);
                if reach && reach_edge > margin {
                    assert!((z + 2.0).abs() < 1e-4, "material left at {p:?}: height {z}");
                    inside += 1;
                }
                assert!(z >= -2.0 - 1e-4, "cut too deep at {p:?}");
            }
        }
        assert!(inside > 10_000 && outside > 10_000);
    }

    #[test]
    fn flat_parts_are_cut_to_a_shape_the_tool_can_make_and_say_how_it_differs() {
        let built = build_pocket(&project(), "j").unwrap();
        assert!(
            built
                .warnings
                .iter()
                .any(|w| w.contains("cannot follow the drawing exactly")
                    && w.contains("1.588 mm radius")),
            "{:?}",
            built.warnings
        );
        let fit = built.flat_fit.unwrap();
        // Five sharp outward corners of the rectangle and four of the L are
        // rounded off; the L's one inward corner is filled in.
        let corner = (1.0 - std::f64::consts::FRAC_PI_4) * 1.5875 * 1.5875;
        assert!(
            (fit.removed_area - 9.0 * corner).abs() < 0.1,
            "removed {}",
            fit.removed_area
        );
        assert!(
            (fit.added_area - corner).abs() < 0.05,
            "added {}",
            fit.added_area
        );
        assert_eq!(built.cuttable.len(), 2);
        // The insert is 0.1 mm smaller than the pocket all round and stands
        // 2 mm proud of a 2 mm deep pocket in a 4 mm board.
        assert!((fit.gap_min - 0.1).abs() < 0.02, "gap min {}", fit.gap_min);
        assert!((fit.gap_max - 0.1).abs() < 0.02, "gap max {}", fit.gap_max);
        assert!(fit.interference_area < 1e-6);
        assert!((fit.proud - 2.0).abs() < 1e-9);
    }

    #[test]
    fn insert_is_cut_out_of_its_own_board_and_fits_the_pocket() {
        let project = project();
        let built = build(&project, "j", Part::Plug).unwrap();
        assert_eq!(built.file_name, "Test-board-01-Flat-inlay-1-insert.cnc");
        // Shapes span X 5..55 and Y 5..35, less 0.05 allowance each side,
        // plus an 8 mm margin all round.
        assert!((built.stock.width - 65.9).abs() < 0.01, "{:?}", built.stock);
        assert!((built.stock.height - 45.9).abs() < 0.01);
        assert_eq!(built.stock.thickness, 4.0);
        assert_eq!(carvera::lint(&built.gcode), Vec::<String>::new());
        assert!(built.before.iter().any(|w| w.contains("without tabs")));
        assert!(built.before.iter().any(|w| w.contains("spoilboard")));
        // The same fit either way round.
        let pocket = build_pocket(&project, "j").unwrap();
        assert_eq!(built.flat_fit, pocket.flat_fit);

        // Simulated: the inserts stand untouched, the tool went right through
        // around them, and going through is not reported as a problem.
        let preview = preview(&project, "j", Part::Plug).unwrap();
        assert_eq!(preview.problems, []);
        let map = &preview.map;
        let (mut kept, mut through) = (0, 0);
        for iy in 0..map.ny {
            for ix in 0..map.nx {
                let p = map.centre(ix, iy);
                let z = map.at(ix, iy) as f64;
                let inside = built.pocket.iter().any(|r| r.contains(p));
                let edge = built
                    .pocket
                    .iter()
                    .map(|r| r.distance_to_boundary(p))
                    .fold(f64::INFINITY, f64::min);
                if inside && edge > map.cell {
                    assert_eq!(z, 0.0, "insert cut into at {p:?}");
                    kept += 1;
                }
                if !inside && edge > map.cell && edge < 3.175 - map.cell {
                    assert!((z + 4.2).abs() < 1e-4, "not cut through at {p:?}: {z}");
                    through += 1;
                }
            }
        }
        assert!(kept > 10_000 && through > 1_000);
    }

    #[test]
    fn insert_tabs_and_reasons() {
        let mut p = project();
        if let Task::Flat { tabs, .. } = &mut p.steps[0].task {
            *tabs = true;
        }
        let built = build(&p, "j", Part::Plug).unwrap();
        assert!(
            built
                .notes
                .iter()
                .any(|w| w.contains("tabs 4 mm wide and 1 mm thick")),
            "{:?}",
            built.notes
        );
        // Tabs: level moves 1 mm above the bottom of the board.
        assert!(built.gcode.contains("Z-3.000"));

        let reasons = |p: &Project| build(p, "j", Part::Plug).unwrap_err().join(" | ");
        let mut p = project();
        if let Task::Flat {
            insert_thickness, ..
        } = &mut p.steps[0].task
        {
            *insert_thickness = 1.0;
        }
        assert!(reasons(&p).contains("would sit below the surface"));
        let mut p = project();
        if let Task::Flat { insert_margin, .. } = &mut p.steps[0].task {
            *insert_margin = 2.0;
        }
        assert!(reasons(&p).contains("board beyond the shapes, 2 mm, is too small"));
        // Rectangle and L are 5 mm apart: fine for a 3.175 mm tool, not for 6.
        let mut p = project();
        p.tools[0].diameter = 6.0;
        if let Task::Flat { insert_margin, .. } = &mut p.steps[0].task {
            *insert_margin = 10.0;
        }
        assert!(
            reasons(&p).contains("cannot be cut apart"),
            "{}",
            reasons(&p)
        );
    }

    #[test]
    fn explains_every_reason_a_step_cannot_be_built() {
        let reasons = |p: &Project| build_pocket(p, "j").unwrap_err().join(" | ");

        let p = with_inlay(Task::Flat {
            tabs_at: Vec::new(),
            tabs_free: Vec::new(),
            tabs_by: Default::default(),
            start_depth: 0.0,
            pocket_depth: 2.0,
            allowance: 0.1,
            tabs: false,
            clearing_tool_ids: vec![],
            insert_thickness: 4.0,
            insert_margin: 8.0,
            insert_style: InsertStyle::Loose,
            saw_gap: 1.5,
            cut_out: false,
        });
        assert!(reasons(&p).contains("Choose an end mill"));

        let p = with_inlay(Task::Flat {
            tabs_at: Vec::new(),
            tabs_free: Vec::new(),
            tabs_by: Default::default(),
            start_depth: 0.0,
            pocket_depth: 2.0,
            allowance: 0.1,
            tabs: false,
            clearing_tool_ids: vec!["t-vbit".into()],
            insert_thickness: 4.0,
            insert_margin: 8.0,
            insert_style: InsertStyle::Loose,
            saw_gap: 1.5,
            cut_out: false,
        });
        assert!(reasons(&p).contains("is not an end mill"));

        let p = with_inlay(Task::Flat {
            tabs_at: Vec::new(),
            tabs_free: Vec::new(),
            tabs_by: Default::default(),
            start_depth: 0.0,
            pocket_depth: 25.0,
            allowance: 0.1,
            tabs: false,
            clearing_tool_ids: vec!["t-endmill".into()],
            insert_thickness: 4.0,
            insert_margin: 8.0,
            insert_style: InsertStyle::Loose,
            saw_gap: 1.5,
            cut_out: false,
        });
        let text = reasons(&p);
        assert!(
            text.contains("only 18 mm thick") && text.contains("only 22 mm long"),
            "{text}"
        );

        let mut p = project();
        p.base.material = Material::SOFTWOOD;
        assert!(reasons(&p).contains("no cutting settings for softwood"));

        let mut p = project();
        p.tools[0].cutting[0].rpm = 15000;
        assert!(reasons(&p).contains("tops out at 13000 rpm"));

        let mut p = project();
        p.steps[0].region_ids.clear();
        assert!(reasons(&p).contains("has no shapes"));

        let mut p = project();
        p.tools[0].diameter = 30.0;
        p.tools[0].cutting[0].stepover = 10.0;
        assert!(reasons(&p).contains("too wide to fit"));

        assert!(reasons(&with_inlay(Task::default_vcarve())).contains("Choose a V-bit"));
        assert!(build_pocket(&project(), "nope").unwrap_err()[0].contains("no longer exists"));
    }

    #[test]
    fn scale_and_mirror_are_applied_before_cutting() {
        let mut p = project();
        let design = p.design.as_mut().unwrap();
        design.scale = 2.0;
        design.mirror = true;
        p.steps[0].region_ids = vec![0];
        let built = build_pocket(&p, "j").unwrap();
        // The rectangle spans X 5..35 of a 60 mm page: mirrored 25..55, doubled 50..110.
        let xs: Vec<f64> = built
            .interpreted
            .segments
            .iter()
            .filter(|s| !s.rapid)
            .map(|s| s.to[0])
            .collect();
        let (min, max) = (
            xs.iter().cloned().fold(f64::INFINITY, f64::min),
            xs.iter().cloned().fold(f64::NEG_INFINITY, f64::max),
        );
        // The pocket is half the 0.1 mm allowance larger all round.
        let r = 3.175 / 2.0 - 0.05;
        assert!(
            (min - (50.0 + r)).abs() < 0.01 && (max - (110.0 - r)).abs() < 0.01,
            "cut spans X {min}..{max}"
        );
    }

    /// 2 mm engagement plus 0.3 mm glue gap with the 60 degree bit and the
    /// 3.175 mm end mill.
    pub(crate) fn vcarve_project(clearing: bool) -> Project {
        let mut p = with_inlay(Task::Vcarve {
            start_depth: 0.0,
            engagement_depth: 2.0,
            glue_gap: 0.3,
            saw_gap: 1.5,
            plug_margin: 6.0,
            plug_thickness: 8.0,
            cut_out: false,
            tabs: false,
            clearing_tool_ids: if clearing {
                vec!["t-endmill".into()]
            } else {
                vec![]
            },
            vbit_tool_id: Some("t-vbit".into()),
            relief: false,
            tuning: Default::default(),
        });
        p.tools[1].cutting = vec![CuttingSettings::new(
            Material::HARDWOOD,
            12000,
            500.0,
            150.0,
            0.2,
            1.0,
        )];
        p
    }

    /// Compares the simulated V-carved pocket with the surface it should be:
    /// at each point as deep as its distance to the outline allows, down to
    /// the floor. Returns the largest amount cut too deep and left too high.
    fn deviation_from_ideal(project: &Project, preview: &Preview) -> (f64, f64) {
        let design = project.design.as_ref().unwrap();
        let shapes = union(&design.placed_regions(&[0, 1]));
        let tan = 30f64.to_radians().tan();
        let map = &preview.map;
        let (mut too_deep, mut too_high): (f64, f64) = (0.0, 0.0);
        for iy in 0..map.ny {
            for ix in 0..map.nx {
                let p = map.centre(ix, iy);
                let z = map.at(ix, iy) as f64;
                let inside = shapes.iter().any(|r| r.contains(p));
                let d = shapes
                    .iter()
                    .map(|r| r.distance_to_boundary(p))
                    .fold(f64::INFINITY, f64::min);
                let ideal = if inside { -(d / tan).min(2.3) } else { 0.0 };
                too_deep = too_deep.max(ideal - z);
                too_high = too_high.max(z - ideal);
            }
        }
        (too_deep, too_high)
    }

    #[test]
    fn vcarve_pocket_uses_the_end_mill_then_the_v_bit() {
        let built = build_pocket(&vcarve_project(true), "j").unwrap();
        assert_eq!(
            built.stats.tools,
            ["Ø3.175×22 1F Downcut", "60° V-groove Ø12 S6"]
        );
        assert!(built.gcode.contains("M6 T1\nS12000 M3\nG54\n"));
        assert!(built.gcode.contains("M5\nM6 T2\nS12000 M3\n"));
        assert_eq!(carvera::lint(&built.gcode), Vec::<String>::new());
        assert_eq!(built.warnings, Vec::<String>::new());
        assert!(built.narrow.is_empty());
    }

    #[test]
    fn simulated_vcarve_pocket_matches_the_ideal_surface() {
        let project = vcarve_project(true);
        let preview = preview_pocket(&project, "j").unwrap();
        assert_eq!(preview.problems, []);
        let (too_deep, too_high) = deviation_from_ideal(&project, &preview);
        // Nothing may be cut that should stay. What is left over is bounded by
        // the ridges between the V-bit's floor rings (0.2 mm apart with a
        // 0.1 mm tip: 0.087 mm) and the tip flat's reach into sharp corners.
        assert!(too_deep < 0.02, "cut {too_deep} mm too deep");
        assert!(too_high < 0.12, "left {too_high} mm too high");
    }

    #[test]
    fn vcarve_pocket_without_an_end_mill_is_cut_by_the_v_bit_alone() {
        let project = vcarve_project(false);
        let preview = preview_pocket(&project, "j").unwrap();
        assert_eq!(preview.problems, []);
        assert_eq!(preview.built.stats.tools, ["60° V-groove Ø12 S6"]);
        assert!(preview
            .built
            .notes
            .iter()
            .any(|w| w.contains("No end mill is chosen")));
        let (too_deep, too_high) = deviation_from_ideal(&project, &preview);
        assert!(too_deep < 0.02, "cut {too_deep} mm too deep");
        assert!(too_high < 0.12, "left {too_high} mm too high");
    }

    #[test]
    fn a_shape_that_cannot_be_carved_is_told_where_it_is_on_the_drawing() {
        let crossing = VcarveError::Crossing([12.3456, -0.001]);
        assert_eq!(
            carving_error(&crossing, |q| q),
            "A shape's outlines cross near X 12.35 Y 0 mm, by more than rounding to a thousandth of a millimetre can account for, so that it cannot be carved. Redraw it there so that they do not."
        );
        // Anything else is told without the program's own words for it.
        assert_eq!(
            carving_error(&VcarveError::Geometry("x".into()), |q| q),
            "A shape could not be carved: its outline may cross itself or be too small to work out."
        );

        // A place in the plug's blank is told where it is on the drawing:
        // the plug's shapes come back onto the pocket's.
        let project = vcarve_project(false);
        let pocket = build(&project, "j", Part::Pocket).unwrap();
        let plug = build(&project, "j", Part::Plug).unwrap();
        let frame = plug.frame.unwrap();
        for q in plug.pocket.iter().flat_map(|r| r.rings().flatten()) {
            let on = frame.to_base(*q);
            let off = pocket
                .pocket
                .iter()
                .map(|r| r.distance_to_boundary(on))
                .fold(f64::INFINITY, f64::min);
            assert!(off < 1e-9, "{q:?} comes to {on:?}, {off} mm off the pocket's outline");
        }
        let told = carving_error(&VcarveError::Crossing([12.3456, 7.0]), |q| frame.to_base(q));
        let [x, y] = frame.to_base([12.3456, 7.0]);
        let place = |v: f64| num((v * 100.0).round() / 100.0);
        assert!(
            told.contains(&format!("near X {} Y {} mm", place(x), place(y))),
            "{told}"
        );
    }

    /// A V-carve inlay of these shapes, as drawn.
    fn vcarve_of(shapes: Vec<(Vec<Point>, Vec<Vec<Point>>)>) -> Project {
        let mut p = vcarve_project(false);
        p.design.as_mut().unwrap().regions = shapes
            .into_iter()
            .enumerate()
            .map(|(i, (outer, holes))| DesignRegion {
                open: false,
                id: i as u32 + 1,
                color: None,
                layer: 0,
                outer,
                holes,
                feature: None,
            })
            .collect();
        p.steps[0].region_ids = (1..=p.design.as_ref().unwrap().regions.len() as u32).collect();
        p
    }

    /// The rule a V-carve rests on, checked on what the file does: wherever
    /// the V-bit cuts, sampled every 0.02 mm, the bit is no wider where it
    /// crosses the level of the outline than the room the shapes as drawn
    /// leave it, inside them for a pocket and outside for a plug. Where it is
    /// wider, what of its disc lies on the wrong side of the outline must be
    /// a hair's worth, under 0.003 mm²: a crack of the drawing that the grid
    /// closes, which the bit may cut across.
    fn assert_the_cone_keeps_to_the_shapes(built: &Built, start: f64) {
        let (tan, tip) = (30f64.to_radians().tan(), 0.05);
        let pocket = built.part == Part::Pocket;
        let shapes = &built.pocket;
        let inside = |q: Point| shapes.iter().any(|r| r.contains(q));
        let mut cut = 0;
        for s in built.interpreted.segments.iter().filter(|s| !s.rapid) {
            let steps = (s.length() / 0.02).ceil().max(1.0) as usize;
            for j in 0..=steps {
                let t = j as f64 / steps as f64;
                let q = [0, 1, 2].map(|c| s.from[c] + (s.to[c] - s.from[c]) * t);
                let below = -q[2] - start;
                if q[2] >= 0.0 || (pocket && below <= 0.0) {
                    continue;
                }
                cut += 1;
                let xy = [q[0], q[1]];
                let near = shapes
                    .iter()
                    .map(|r| r.distance_to_boundary(xy))
                    .fold(f64::INFINITY, f64::min);
                let room = if inside(xy) == pocket { near } else { -near };
                let width = tip + below * tan;
                if width <= room + 0.01 {
                    continue;
                }
                let n = (width / 0.02).ceil() as i64;
                let mut off = 0.0;
                for a in -n..=n {
                    for b in -n..=n {
                        let p = [xy[0] + a as f64 * 0.02, xy[1] + b as f64 * 0.02];
                        if distance(p, xy) <= width && inside(p) != pocket {
                            off += 0.02 * 0.02;
                        }
                    }
                }
                assert!(off < 0.003, "{off} mm² of the bit's disc off the shape at {q:?}");
            }
        }
        assert!(cut > 0);
    }

    #[test]
    fn a_hole_the_grid_lays_on_its_shapes_edge_is_carved_as_a_notch() {
        // The hole's bottom runs 0.3 µm above the shape's: on the micrometre
        // grid the two lie on each other for 6 mm, and the hole opens there.
        let square = vec![[20.0, 20.0], [40.0, 20.0], [40.0, 40.0], [20.0, 40.0]];
        let hole = vec![[22.0, 20.0003], [22.0, 30.0], [28.0, 30.0], [28.0, 20.0003]];
        for relief in [false, true] {
            let mut p = vcarve_of(vec![(square.clone(), vec![hole.clone()])]);
            if let Task::Vcarve { relief: on, .. } = &mut p.steps[0].task {
                *on = relief;
            }
            for part in [Part::Pocket, Part::Plug] {
                let first = build(&p, "j", part).unwrap();
                assert_eq!(build(&p, "j", part).unwrap().gcode, first.gcode);
                let start = if part == Part::Plug { 2.0 } else { 0.0 };
                assert_the_cone_keeps_to_the_shapes(&first, start);
            }
            // The plug carves the hole away, out through the notch: the bit
            // goes down inside the hole, near where the notch opens.
            let plug = build(&p, "j", Part::Plug).unwrap();
            let frame = plug.frame.unwrap();
            let in_the_notch = plug.interpreted.segments.iter().any(|s| {
                let [x, y] = frame.to_base([s.to[0], s.to[1]]);
                !s.rapid && s.to[2] < -2.0 && (22.5..27.5).contains(&x) && (20.0..21.0).contains(&y)
            });
            assert!(in_the_notch, "relief {relief}");
        }
    }

    #[test]
    fn a_pocket_and_a_plug_that_round_otherwise_are_both_made() {
        // Two shapes 0.4 µm apart. On the micrometre grid the pocket's edges
        // stay a unit apart and the plug's, mirrored about a place that is
        // not a whole micrometre, come onto each other: the plug's carving
        // has to mend what the pocket's does not.
        let left = vec![[20.0, 20.0], [25.0002, 20.0], [25.0002, 30.0], [20.0, 30.0]];
        let right = vec![[25.0006, 20.0], [40.0005, 20.0], [40.0005, 30.0], [25.0006, 30.0]];
        let p = vcarve_of(vec![(left, vec![]), (right, vec![])]);
        let pocket = build(&p, "j", Part::Pocket).unwrap();
        let plug = build(&p, "j", Part::Plug).unwrap();
        let mirror = plug.frame.unwrap().mirror_x;
        let grid = |x: f64| (x * 1000.0).round();
        assert_ne!(grid(25.0002), grid(25.0006));
        assert_eq!(grid(mirror - 25.0002), grid(mirror - 25.0006));
        assert_eq!(build(&p, "j", Part::Pocket).unwrap().gcode, pocket.gcode);
        assert_eq!(build(&p, "j", Part::Plug).unwrap().gcode, plug.gcode);
        assert_the_cone_keeps_to_the_shapes(&pocket, 0.0);
        assert_the_cone_keeps_to_the_shapes(&plug, 2.0);
    }

    #[test]
    fn hairs_the_grid_leaves_of_spikes_are_not_carved_round() {
        use crate::geom::fixtures::{folded_spikes, spike_hair};
        // Stars with spikes less than a micrometre wide that cross or fold
        // over themselves: on the grid one leaves a ring of its own beside
        // the outline, a unit wide, which the bit must not plunge beside.
        for shape in [spike_hair(), folded_spikes()] {
            let p = vcarve_of(vec![(shape.outer, vec![])]);
            for part in [Part::Pocket, Part::Plug] {
                let built = build(&p, "j", part).unwrap();
                assert_eq!(build(&p, "j", part).unwrap().gcode, built.gcode);
                let start = if part == Part::Plug { 2.0 } else { 0.0 };
                assert_the_cone_keeps_to_the_shapes(&built, start);
            }
        }
    }

    #[test]
    fn a_piece_the_grid_folds_to_nothing_is_left_out() {
        // A sliver 2 mm long and 0.3 µm high beside a square: on the grid its
        // three corners lie on one line, and there is nothing in it to carve.
        let square = vec![[20.0, 20.0], [40.0, 20.0], [40.0, 40.0], [20.0, 40.0]];
        let sliver = vec![[30.0, 45.0], [32.0, 45.0], [31.0, 45.0003]];
        let with = vcarve_of(vec![(square.clone(), vec![]), (sliver, vec![])]);
        let without = vcarve_of(vec![(square, vec![])]);
        for part in [Part::Pocket, Part::Plug] {
            let built = build(&with, "j", part).unwrap();
            assert_eq!(built.gcode, build(&without, "j", part).unwrap().gcode, "{part:?}");
            assert!(built.narrow.is_empty(), "{part:?}");
        }
    }

    #[test]
    fn a_hole_poking_out_of_its_shape_by_less_than_the_grid_is_a_notch() {
        // The union leaves the 0.1 µm of hole outside the shape as a piece of
        // its own, which the grid folds to nothing. The pocket is the one of
        // the hole 0.1 µm inside the edge, whose wall the grid closes.
        let square = vec![[20.0, 20.0], [40.0, 20.0], [40.0, 40.0], [20.0, 40.0]];
        let hole = |x: f64| vec![[x, 35.0], [30.0, 35.0], [30.0, 25.0], [x, 25.0]];
        let out = vcarve_of(vec![(square.clone(), vec![hole(19.9999)])]);
        let inside = vcarve_of(vec![(square, vec![hole(20.0001)])]);
        let pocket = build(&out, "j", Part::Pocket).unwrap();
        assert_eq!(pocket.gcode, build(&inside, "j", Part::Pocket).unwrap().gcode);
        // Not the plug: there the wall stands between two pieces of waste
        // carved apart, and is cut to as a wall. The hole poking out is an
        // open notch, carved the same every time, and the bit stays outside
        // the shape as it stands at the engagement depth.
        let plug = build(&out, "j", Part::Plug).unwrap();
        assert_eq!(build(&out, "j", Part::Plug).unwrap().gcode, plug.gcode);
        assert_the_cone_keeps_to_the_shapes(&pocket, 0.0);
        assert_the_cone_keeps_to_the_shapes(&plug, 2.0);
    }

    #[test]
    fn a_step_whose_every_piece_the_grid_folds_to_nothing_has_nothing_to_carve() {
        let sliver = vec![[30.0, 45.0], [32.0, 45.0], [31.0, 45.0003]];
        let p = vcarve_of(vec![(sliver, vec![])]);
        for part in [Part::Pocket, Part::Plug] {
            assert_eq!(
                build(&p, "j", part).unwrap_err(),
                ["Every shape of the inlay is narrower than about a thousandth of a millimetre all over: there is nothing to carve."],
                "{part:?}"
            );
        }
    }

    #[test]
    fn a_coarse_v_bit_stepover_does_not_leave_a_ridged_floor() {
        // As imported from a tool library: 40% of the 12 mm body.
        let mut project = vcarve_project(true);
        project.tools[1].cutting[0].stepover = 4.8;
        let preview = preview_pocket(&project, "j").unwrap();
        let (too_deep, too_high) = deviation_from_ideal(&project, &preview);
        assert!(too_deep < 0.02, "cut {too_deep} mm too deep");
        assert!(
            too_high < VcarveTuning::default().floor_ridge + 0.03,
            "left {too_high} mm too high"
        );
    }

    #[test]
    fn vcarve_reports_what_stops_or_limits_it() {
        let reasons = |p: &Project| build_pocket(p, "j").unwrap_err().join(" | ");

        let mut p = vcarve_project(true);
        p.tools[1].cutting.clear();
        assert!(reasons(&p).contains("no cutting settings for hardwood"));

        // 2.3 mm deep needs a bit 2.756 mm wide at the surface.
        let mut p = vcarve_project(true);
        p.tools[1].diameter = 2.0;
        assert!(
            reasons(&p).contains("would have to be 2.756 mm wide"),
            "{}",
            reasons(&p)
        );

        // A 2 mm strip lets the 60 degree bit down only 1.65 mm.
        let mut p = vcarve_project(true);
        p.design.as_mut().unwrap().regions[0].outer =
            vec![[5.0, 5.0], [35.0, 5.0], [35.0, 7.0], [5.0, 7.0]];
        p.steps[0].region_ids = vec![0];
        let built = build_pocket(&p, "j").unwrap();
        assert!(
            built
                .warnings
                .iter()
                .any(|w| w.contains("too narrow for the plug to seat")),
            "{:?}",
            built.warnings
        );
        assert_eq!(built.stats.tools, ["60° V-groove Ø12 S6"]);
    }

    /// Compares the simulated plug with the shape it should be: narrower
    /// than the outline at the top, the outline at the engagement depth, wider
    /// at the floor. Returns the most cut too deep and left too high.
    fn plug_deviation(preview: &Preview) -> (f64, f64) {
        let shapes = &preview.built.pocket;
        let tan = 30f64.to_radians().tan();
        let map = &preview.map;
        let (mut too_deep, mut too_high): (f64, f64) = (0.0, 0.0);
        for iy in 0..map.ny {
            for ix in 0..map.nx {
                let p = map.centre(ix, iy);
                let z = map.at(ix, iy) as f64;
                let d = shapes
                    .iter()
                    .map(|r| r.distance_to_boundary(p))
                    .fold(f64::INFINITY, f64::min);
                let outside = if shapes.iter().any(|r| r.contains(p)) {
                    -d
                } else {
                    d
                };
                let ideal = -(2.0 + outside / tan).clamp(0.0, 3.5);
                too_deep = too_deep.max(ideal - z);
                too_high = too_high.max(z - ideal);
            }
        }
        (too_deep, too_high)
    }

    #[test]
    fn plug_is_mirrored_in_a_blank_sized_from_the_shapes() {
        let built = build(&vcarve_project(true), "j", Part::Plug).unwrap();
        assert_eq!(built.file_name, "Test-board-01-Flat-inlay-1-plug.cnc");
        assert_eq!(built.part, Part::Plug);
        // Shapes span X 5..55 and Y 5..35; 6 mm margin all round.
        assert_eq!(
            built.stock,
            Stock {
                width: 62.0,
                height: 42.0,
                thickness: 8.0,
                through: 0.0,
            }
        );
        // The rectangle is on the left of the design, so on the right of the plug.
        let rectangle = built
            .pocket
            .iter()
            .find(|r| (r.area() - 600.0).abs() < 1e-6)
            .unwrap();
        let xs: Vec<f64> = rectangle.outer.iter().map(|q| q[0]).collect();
        assert!(xs.iter().all(|x| *x > 25.9 && *x < 56.1), "{xs:?}");
        assert_eq!(carvera::lint(&built.gcode), Vec::<String>::new());
        assert_eq!(
            built.stats.tools,
            ["Ø3.175×22 1F Downcut", "60° V-groove Ø12 S6"]
        );
    }

    #[test]
    fn simulated_plug_matches_the_ideal_shape() {
        for clearing in [true, false] {
            let preview = preview(&vcarve_project(clearing), "j", Part::Plug).unwrap();
            assert_eq!(preview.problems, []);
            let (too_deep, too_high) = plug_deviation(&preview);
            assert!(too_deep < 0.02, "cut {too_deep} mm too deep");
            assert!(too_high < 0.12, "left {too_high} mm too high");
        }
    }

    #[test]
    fn plug_reports_what_stops_it() {
        let reasons = |p: &Project| build(p, "j", Part::Plug).unwrap_err().join(" | ");

        let mut p = vcarve_project(true);
        if let Task::Vcarve { plug_margin, .. } = &mut p.steps[0].task {
            *plug_margin = 1.0;
        }
        assert!(
            reasons(&p).contains("blank beyond the shapes, 1 mm, is too small"),
            "{}",
            reasons(&p)
        );

        let mut p = vcarve_project(true);
        if let Task::Vcarve { plug_thickness, .. } = &mut p.steps[0].task {
            *plug_thickness = 3.0;
        }
        assert!(reasons(&p).contains("its board is only 3 mm thick"));
    }

    #[test]
    fn fit_of_a_generated_inlay_is_as_designed_with_a_pointed_bit() {
        // A perfect point: pocket and plug match exactly.
        let mut project = vcarve_project(true);
        project.tools[1].tip_diameter = Some(0.0);
        let check = check_fit(&project, "j").unwrap();
        let r = &check.fit.report;
        assert!(r.proud.abs() < 0.03, "proud {}", r.proud);
        assert!(
            (r.glue_gap_mean.unwrap() - 0.3).abs() < 0.03,
            "{:?}",
            r.glue_gap_mean
        );
        assert!(r.wall_contact > 0.9, "wall contact {}", r.wall_contact);
        assert!(r.void_width < 0.15, "void width {}", r.void_width);
        // The face shows plug inside the rectangle and base outside it.
        let at = |x: f64, y: f64| {
            let map = &check.pocket.map;
            check.fit.face[(y / map.cell) as usize * map.nx + (x / map.cell) as usize]
        };
        assert_eq!(at(20.0, 15.0), analysis::Face::Plug as u8);
        assert_eq!(at(2.0, 2.0), analysis::Face::Base as u8);
        assert_eq!(
            at(51.0, 25.0),
            analysis::Face::Base as u8,
            "inside the L's notch"
        );
    }

    #[test]
    fn fit_shows_what_a_tip_flat_costs() {
        // With a 0.1 mm tip flat the pocket's corner ramps are shallower than
        // the plug's corner ridges by 0.05 / tan 30 = 0.087 mm. The strip is
        // only 0.1 mm wide, two cells of the simulation, so part of it is seen.
        let check = check_fit(&vcarve_project(true), "j").unwrap();
        let r = &check.fit.report;
        assert!(r.proud > 0.01 && r.proud < 0.13, "proud {}", r.proud);
        assert!(r.press_overlap > 0.01 && r.press_overlap < 0.13);
        assert!(
            r.press_overlap_area < 5.0,
            "overlap area {}",
            r.press_overlap_area
        );
    }

    #[test]
    fn the_machine_and_the_setup_shape_the_files() {
        let mut p = project();
        if let Task::Flat { tabs, .. } = &mut p.steps[0].task {
            *tabs = true;
        }
        p.machine.first_tool = 7;
        p.setup = Setup {
            safe_height: 8.0,
            plunge_clearance: 2.0,
            through_cut: 0.5,
            tab_width: 6.0,
            tab_spacing: 20.0,
            tab_thickness: 1.5,
            cut_out_border: 5.0,
            ..Setup::default()
        };
        let insert = preview(&p, "j", Part::Plug).unwrap();
        assert_eq!(insert.problems, vec![]);
        let built = &insert.built;
        assert!(built.gcode.contains("M6 T7") && !built.gcode.contains("M6 T1"));
        assert_eq!(built.stats.per_tool[0].number, 7);
        // Travel at 8 mm, never at the usual 5.
        assert!(built.gcode.contains("Z8.000") && !built.gcode.contains("Z5.000"));
        // A 4 mm board cut 0.5 mm past its bottom, with tabs 1.5 mm thick.
        assert_eq!(built.stock.through, 0.5);
        assert!(built.gcode.contains("Z-4.500") && built.gcode.contains("Z-2.500"));
        assert!(
            built
                .notes
                .iter()
                .any(|w| w.contains("tabs 6 mm wide and 1.5 mm thick")),
            "{:?}",
            built.notes
        );
        let usual = {
            let mut q = p.clone();
            q.setup.tab_spacing = 40.0;
            build(&q, "j", Part::Plug).unwrap()
        };
        let tabs = |b: &Built| b.gcode.matches("Z-2.500").count();
        assert!(tabs(built) > tabs(&usual), "closer tabs, more of them");

        // The pocket: rapid descents stop 2 mm above the material.
        let pocket = preview(&p, "j", Part::Pocket).unwrap();
        assert_eq!(pocket.problems, vec![]);
        assert!(
            pocket.built.gcode.contains("G0 Z2.000"),
            "{}",
            pocket.built.gcode
        );

        // The machine's limits and name are the project's.
        p.machine.name = "Small mill".into();
        p.machine.travel = [20.0, 200.0];
        let reasons = build_pocket(&p, "j").unwrap_err().join(" | ");
        assert!(
            reasons.contains("The pocket spans")
                && reasons.contains("more than the Small mill can travel (20 mm)"),
            "{reasons}"
        );
        p.machine.travel = [300.0, 200.0];
        p.machine.max_rpm = 8000;
        let reasons = build_pocket(&p, "j").unwrap_err().join(" | ");
        assert!(
            reasons.contains("Small mill spindle tops out at 8000 rpm"),
            "{reasons}"
        );
    }

    #[test]
    fn a_wider_border_makes_a_larger_board_for_a_cut_out_plug() {
        let mut p = vcarve_project(true);
        set_cut_out(&mut p, true, true);
        let usual = build(&p, "j", Part::Plug).unwrap();
        p.setup.cut_out_border = 10.0;
        let wide = build(&p, "j", Part::Plug).unwrap();
        assert_eq!(wide.stock.width, usual.stock.width + 10.0);
        assert_eq!(wide.stock.height, usual.stock.height + 10.0);
    }

    #[test]
    fn an_inlay_cuts_with_its_own_clearances() {
        let mut p = vcarve_project(true);
        set_cut_out(&mut p, true, true);
        let usual = build(&p, "j", Part::Plug).unwrap();
        assert!(usual.gcode.contains("Z5.000") && !usual.gcode.contains("Z8.000"));

        // The inlay's own values win over the project's, which stay for
        // inlays that have none.
        p.setup.safe_height = 12.0;
        p.steps[0].setup = Some(Setup {
            safe_height: 8.0,
            cut_out_border: 10.0,
            through_cut: 0.5,
            ..Setup::default()
        });
        let own = build(&p, "j", Part::Plug).unwrap();
        assert!(own.gcode.contains("Z8.000"));
        assert!(!own.gcode.contains("Z5.000") && !own.gcode.contains("Z12.000"));
        assert_eq!(own.stock.width, usual.stock.width + 10.0);
        assert_eq!(own.stock.through, 0.5);
        let pocket = build(&p, "j", Part::Pocket).unwrap();
        assert!(pocket.gcode.contains("Z8.000") && !pocket.gcode.contains("Z12.000"));

        p.steps[0].setup = None;
        let inherited = build(&p, "j", Part::Plug).unwrap();
        assert!(inherited.gcode.contains("Z12.000"));

        p.steps[0].setup = Some(Setup {
            tab_width: 0.0,
            ..Setup::default()
        });
        assert!(p.validate().unwrap_err().contains("tab width"));
    }

    #[test]
    fn end_mills_clear_over_the_edge_of_a_plug_that_is_cut_out() {
        assert_eq!(edge_overrun(6.0, 10.0), 3.0);
        assert_eq!(edge_overrun(6.0, 2.0), 4.25);
        assert_eq!(edge_overrun(6.0, 0.1), 6.0);

        // A margin too narrow for the end mill: 2 mm, less the 0.87 mm the
        // shapes' walls spread at the floor.
        let narrow = |cut_out: bool| {
            let mut p = vcarve_project(true);
            if let Task::Vcarve { plug_margin, .. } = &mut p.steps[0].task {
                *plug_margin = 2.0;
            }
            set_cut_out(&mut p, cut_out, false);
            p
        };
        let vbit_length = |b: &Built| b.stats.per_tool.last().unwrap().cutting_length;

        // Cut to size beforehand, the blank's edge bounds every tool, so the
        // strip along it is left to the V-bit.
        let plain = build(&narrow(false), "j", Part::Plug).unwrap();
        // Cut out of a larger board, the end mill takes the strip, hanging
        // over the edge into material that is waste.
        let p = narrow(true);
        let cut = preview(&p, "j", Part::Plug).unwrap();
        assert_eq!(cut.problems, vec![]);
        assert!(
            vbit_length(&cut.built) < 0.8 * vbit_length(&plain),
            "{} against {}",
            vbit_length(&cut.built),
            vbit_length(&plain)
        );

        // Nothing is left standing along the plug's edge: from 2 mm outside
        // it to well into the strip, all is down to the floor or below.
        let [x0, y0, x1, _] = cut.built.piece.unwrap();
        let map = &cut.map;
        let floor = -(2.0 + 1.5) as f32;
        let mut checked = 0;
        for iy in 0..map.ny {
            for ix in 0..map.nx {
                let [x, y] = map.centre(ix, iy);
                if x > x0 + 1.0 && x < x1 - 1.0 && y > y0 - 2.0 && y < y0 + 0.8 {
                    assert!(
                        map.at(ix, iy) <= floor + 0.02,
                        "{} at {x}, {y}",
                        map.at(ix, iy)
                    );
                    checked += 1;
                }
            }
        }
        assert!(checked > 1000);
        // The plug still seats.
        let check = check_fit(&p, "j").unwrap();
        assert!(
            check.fit.report.proud.abs() < 0.03,
            "{:?}",
            check.fit.report
        );
        assert!(check.fit.report.wall_contact > 0.95);

        // A wide end mill hangs further over the edge than the cut that frees
        // the plug is wide. The border then starts beyond its reach.
        let mut q = narrow(true);
        let mut wide = end_mill();
        wide.id = "t-wide".into();
        wide.name = "6 mm".into();
        wide.diameter = 6.0;
        q.tools.push(wide);
        if let Task::Vcarve {
            clearing_tool_ids, ..
        } = &mut q.steps[0].task
        {
            *clearing_tool_ids = vec!["t-wide".into(), "t-endmill".into()];
        }
        q.steps[0].cut_out_tool_id = Some("t-endmill".into());
        let wide_cut = preview(&q, "j", Part::Plug).unwrap();
        assert_eq!(wide_cut.problems, vec![]);
        assert_eq!(wide_cut.built.cut_width, Some(3.175));
        // 6 - (2 - 0.87) + 0.25 = 5.12 mm over the edge, plus the 5 mm border, rounded up.
        assert_eq!(wide_cut.built.piece.unwrap()[0], 11.0);
        assert_eq!(wide_cut.built.stock.width, plain.stock.width + 22.0);
        // The board's outermost millimetres are untouched.
        assert_eq!(wide_cut.map.at(2, 2), 0.0);
    }

    #[test]
    fn the_tool_that_cuts_a_plug_out_can_be_chosen() {
        // A second, larger end mill that does nothing else in the inlay.
        let wide = |flutes: Option<f64>| {
            let mut tool = end_mill();
            tool.id = "t-wide".into();
            tool.name = "6 mm upcut".into();
            tool.diameter = 6.0;
            tool.shank_diameter = 6.0;
            tool.flute_length = flutes;
            tool
        };
        let reasons = |p: &Project| build(p, "j", Part::Plug).unwrap_err().join(" | ");

        // Without clearing end mills there is nothing to fall back on.
        let mut p = vcarve_project(false);
        set_cut_out(&mut p, true, true);
        assert!(reasons(&p).contains("Choose one for the cut-out"));

        p.tools.push(wide(Some(20.0)));
        p.steps[0].cut_out_tool_id = Some("t-wide".into());
        assert_eq!(p.steps[0].tool_ids(), vec!["t-vbit", "t-wide"]);
        let cut = preview(&p, "j", Part::Plug).unwrap();
        assert_eq!(cut.problems, vec![]);
        assert_eq!(cut.built.stats.tools.len(), 2);
        assert!(cut
            .built
            .before
            .iter()
            .any(|w| w.contains("is cut out of it last, with \"6 mm upcut\"")));
        // The board grows by the chosen tool's width plus the border.
        let plain = {
            let mut q = p.clone();
            set_cut_out(&mut q, false, false);
            build(&q, "j", Part::Plug).unwrap()
        };
        assert_eq!(cut.built.stock.width, plain.stock.width + 2.0 * 11.0);

        // Chosen over a clearing end mill that would otherwise do it.
        let mut q = vcarve_project(true);
        set_cut_out(&mut q, true, false);
        q.tools.push(wide(Some(20.0)));
        q.steps[0].cut_out_tool_id = Some("t-wide".into());
        let both = build(&q, "j", Part::Plug).unwrap();
        assert_eq!(both.stats.tools.len(), 3);
        assert!(both
            .before
            .iter()
            .any(|w| w.contains("with \"6 mm upcut\"")));

        // The 8 mm board needs 8.2 mm of cutting edge.
        p.tools[2] = wide(Some(8.0));
        let why = reasons(&p);
        assert!(
            why.contains("\"6 mm upcut\" are 8 mm long, too short")
                && why.contains("8.2 mm are needed"),
            "{why}"
        );
        p.tools[2] = wide(Some(8.2));
        assert!(build(&p, "j", Part::Plug).is_ok());
        p.tools[2] = wide(None);
        let unknown = build(&p, "j", Part::Plug).unwrap();
        assert_eq!(
            unknown
                .warnings
                .iter()
                .filter(|w| w.contains("flute length of \"6 mm upcut\" is unknown"))
                .count(),
            1
        );

        // It must be an end mill, in the project, with settings for the material
        // and a speed the spindle reaches.
        p.steps[0].cut_out_tool_id = Some("t-vbit".into());
        assert!(reasons(&p).contains("is not an end mill to cut the plug out"));
        p.steps[0].cut_out_tool_id = Some("gone".into());
        assert!(reasons(&p).contains("missing from the project"));
        p.steps[0].cut_out_tool_id = Some("t-wide".into());
        p.tools[2] = wide(Some(20.0));
        p.tools[2].cutting[0].rpm = 20000;
        assert!(reasons(&p).contains("tops out at 13000 rpm"));
        p.tools[2].cutting.clear();
        assert!(reasons(&p).contains("no cutting settings for hardwood"));
    }

    #[test]
    fn fit_is_only_for_v_carve_inlays_and_cuts_must_fit_the_machine() {
        assert!(check_fit(&project(), "j").unwrap_err()[0].contains("flat inlay"));
        let mut p = project();
        p.design.as_mut().unwrap().scale = 8.0;
        p.steps[0].region_ids = vec![0, 1];
        let reasons = build_pocket(&p, "j").unwrap_err().join(" | ");
        assert!(
            reasons.contains("more than the Carvera Air can travel"),
            "{reasons}"
        );
    }

    /// The 3.175 mm end mill's 6 mm big brother.
    pub(crate) fn big_end_mill() -> Tool {
        let mut big = end_mill();
        big.id = "t-big".into();
        big.name = "Big 6 mm".into();
        big.diameter = 6.0;
        big.shank_diameter = 6.0;
        big.cutting[0].stepover = 2.4;
        big
    }

    fn set_clearing(p: &mut Project, ids: &[&str]) {
        let ids: Vec<String> = ids.iter().map(|s| s.to_string()).collect();
        match &mut p.steps[0].task {
            Task::Flat {
                clearing_tool_ids, ..
            }
            | Task::Vcarve {
                clearing_tool_ids, ..
            } => *clearing_tool_ids = ids,
            _ => panic!("not an inlay"),
        }
    }

    /// Largest difference in height between two simulated boards, mm, and
    /// the share of cells that differ by more than `tolerance`.
    fn compare(a: &HeightMap, b: &HeightMap, tolerance: f32) -> (f32, f64) {
        assert_eq!((a.nx, a.ny), (b.nx, b.ny));
        let mut worst: f32 = 0.0;
        let mut differing = 0;
        for (x, y) in a.z.iter().zip(&b.z) {
            let d = (x - y).abs();
            worst = worst.max(d);
            if d > tolerance {
                differing += 1;
            }
        }
        (worst, differing as f64 / a.z.len() as f64)
    }

    #[test]
    fn two_end_mills_cut_the_same_flat_pocket_as_the_small_one_alone_in_less_time() {
        let mut p = project();
        p.tools.push(big_end_mill());
        let alone = preview(&p, "j", Part::Pocket).unwrap();

        set_clearing(&mut p, &["t-big", "t-endmill"]);
        let both = preview(&p, "j", Part::Pocket).unwrap();
        assert_eq!(both.problems, vec![]);
        assert_eq!(both.built.stats.tools, ["Big 6 mm", "Ø3.175×22 1F Downcut"]);
        assert!(both.built.gcode.contains("M6 T1\n") && both.built.gcode.contains("M6 T2\n"));
        assert!(both.built.warnings.iter().all(|w| !w.contains("not used")));

        // Same pocket: walls where the two tools meet may differ by a cell.
        let (_, differing) = compare(&alone.map, &both.map, 0.05);
        assert!(differing < 0.002, "{differing} of the cells differ");
        // Same fit and the same outline to cut to.
        assert_eq!(alone.built.cuttable, both.built.cuttable);
        assert_eq!(alone.built.flat_fit, both.built.flat_fit);

        // Clearly quicker, and the times per tool add up.
        assert!(
            both.built.stats.minutes < 0.8 * alone.built.stats.minutes,
            "{} against {}",
            both.built.stats.minutes,
            alone.built.stats.minutes
        );
        let per_tool = &both.built.stats.per_tool;
        assert_eq!(per_tool.len(), 2);
        assert_eq!((per_tool[0].number, per_tool[1].number), (1, 2));
        // Each by the id of the tool it is, as a run is logged with.
        assert_eq!((per_tool[0].tool_id.as_str(), per_tool[1].tool_id.as_str()), ("t-big", "t-endmill"));
        assert_eq!(alone.built.stats.per_tool[0].tool_id, "t-endmill");
        let sum: f64 = per_tool.iter().map(|t| t.minutes).sum();
        assert!((sum - both.built.stats.minutes).abs() < 1e-6);
        // The small tool does the lesser share.
        assert!(per_tool[1].cutting_length < alone.built.stats.cutting_length * 0.5);
    }

    #[test]
    fn a_tool_with_nothing_to_do_is_left_out_with_a_reason() {
        // Small before large: the large one finds nothing left.
        let mut p = project();
        p.tools.push(big_end_mill());
        set_clearing(&mut p, &["t-endmill", "t-big"]);
        let built = build_pocket(&p, "j").unwrap();
        assert_eq!(built.stats.tools, ["Ø3.175×22 1F Downcut"]);
        assert!(!built.gcode.contains("M6 T2"));
        assert!(
            built
                .warnings
                .iter()
                .any(|w| w.contains("\"Big 6 mm\" finds nothing left")
                    && w.contains("Put larger tools first")),
            "{:?}",
            built.warnings
        );

        // A tool wider than every shape: the L is 7 mm wide, the rectangle 20.
        let mut p = project();
        let mut huge = big_end_mill();
        huge.diameter = 25.0;
        p.tools.push(huge);
        set_clearing(&mut p, &["t-big", "t-endmill"]);
        let built = build_pocket(&p, "j").unwrap();
        assert_eq!(built.stats.tools, ["Ø3.175×22 1F Downcut"]);
        assert!(built
            .warnings
            .iter()
            .any(|w| w.contains("too wide to fit anywhere in the pocket")));
    }

    #[test]
    fn the_smallest_end_mill_sets_the_corners_and_cuts_the_insert() {
        let mut p = project();
        p.tools.push(big_end_mill());
        let alone = build(&p, "j", Part::Plug).unwrap();
        // Whatever the order.
        for ids in [["t-big", "t-endmill"], ["t-endmill", "t-big"]] {
            set_clearing(&mut p, &ids);
            let insert = build(&p, "j", Part::Plug).unwrap();
            assert_eq!(insert.stats.tools, ["Ø3.175×22 1F Downcut"]);
            assert_eq!(insert.gcode, alone.gcode);
        }
    }

    /// The fixture with a 4.5 mm end mill before its own, whose 3 mm of
    /// cutting edge do for the 2 mm pocket and not for the 4 mm insert board,
    /// which is cut 4.2 mm deep. The shapes are 5 mm apart.
    pub(crate) fn short_and_long() -> Project {
        let mut p = project();
        let mut big = big_end_mill();
        big.diameter = 4.5;
        p.tools.push(big);
        set_clearing(&mut p, &["t-big", "t-endmill"]);
        p.tools[0].flute_length = Some(3.0);
        p
    }

    #[test]
    fn a_longer_end_mill_cuts_the_inserts_out_where_the_smallest_is_too_short() {
        // Long enough, the small tool does it alone, the way up they go in.
        let mut usual = short_and_long();
        usual.tools[0].flute_length = Some(22.0);
        let usual_pocket = build_pocket(&usual, "j").unwrap();
        let usual = build(&usual, "j", Part::Plug).unwrap();
        assert_eq!(usual.stats.tools, ["Ø3.175×22 1F Downcut"]);
        assert!(usual.origin.is_some() && usual.frame.is_none());

        // Too short: the long one cuts round the end that goes into the
        // pocket, the short one cuts the corners there, and the long one
        // comes back to go through.
        let p = short_and_long();
        let cut = preview(&p, "j", Part::Plug).unwrap();
        assert_eq!(cut.problems, []);
        let insert = &cut.built;
        assert_eq!(carvera::lint(&insert.gcode), Vec::<String>::new());
        assert_eq!(insert.stats.tools, ["Big 6 mm", "Ø3.175×22 1F Downcut"]);
        assert_eq!(insert.stats.tool_changes, 3);
        let loads: Vec<usize> = ["M6 T1\n", "M6 T2\n"]
            .iter()
            .flat_map(|load| insert.gcode.match_indices(load).map(|(at, _)| at))
            .collect();
        assert!(
            loads.len() == 3 && loads[0] < loads[2] && loads[2] < loads[1],
            "{loads:?}"
        );
        // Mirrored, to go in face down.
        assert!(insert.frame.is_some() && insert.origin.is_none());
        assert!(
            insert
                .notes
                .contains(&"The inserts are mirrored: glue them in face down.".to_string())
                && insert.notes.iter().any(|w| w.contains(
                    "\"Big 6 mm\" cuts the inserts out. Below the first 2.5 mm it leaves inward corners rounded to 2.25 mm."
                )),
            "{:?}",
            insert.notes
        );
        // Both parts keep the small tool's corners, and their fit.
        let pocket = build_pocket(&p, "j").unwrap();
        assert_eq!(pocket.stats.tools, ["Big 6 mm", "Ø3.175×22 1F Downcut"]);
        assert_eq!(pocket.cuttable, usual_pocket.cuttable);
        assert_eq!(insert.cuttable, usual.cuttable);
        assert_eq!(pocket.flat_fit, insert.flat_fit);
        assert_eq!(insert.flat_fit, usual.flat_fit);

        // Simulated: the inserts stand untouched; all round them, the L's
        // inward corner included, the material is gone as deep as the end that
        // goes into the pocket; in that corner it is gone no deeper, as the
        // long tool does not fit there; and elsewhere it is cut through.
        let map = &cut.map;
        let (mut kept, mut fitted, mut through) = (0, 0, 0);
        for iy in 0..map.ny {
            for ix in 0..map.nx {
                let q = map.centre(ix, iy);
                let z = map.at(ix, iy) as f64;
                let inside = insert.pocket.iter().any(|r| r.contains(q));
                let edge = insert
                    .pocket
                    .iter()
                    .map(|r| r.distance_to_boundary(q))
                    .fold(f64::INFINITY, f64::min);
                if inside && edge > map.cell {
                    assert_eq!(z, 0.0, "insert cut into at {q:?}");
                    kept += 1;
                }
                if !inside && edge > map.cell && edge < 1.0 {
                    assert!(z < -2.5 + 1e-3, "material left beside the insert at {q:?}: {z}");
                    if (z + 2.5).abs() < 1e-3 {
                        fitted += 1;
                    }
                    if (z + 4.2).abs() < 1e-3 {
                        through += 1;
                    }
                }
            }
        }
        assert!(kept > 10_000 && through > 1_000, "{kept} {through}");
        assert!(fitted > 20 && fitted < through / 10, "{fitted} {through}");

        // How far past the pocket's depth that end is cut can be set, and is
        // held to what the short tool reaches.
        let first = |p: &Project| {
            let built = build(p, "j", Part::Plug).unwrap();
            let note = built.notes.iter().find(|w| w.contains("Below the first"));
            let note = note.unwrap();
            let from = note.find("the first ").unwrap() + "the first ".len();
            note[from..note[from..].find(" mm").unwrap() + from].to_string()
        };
        let mut q = p.clone();
        q.setup.insert_fit_extra = 0.0;
        assert_eq!(first(&q), "2");
        q.setup.insert_fit_extra = 0.75;
        assert_eq!(first(&q), "2.75");
        q.setup.insert_fit_extra = 5.0;
        assert_eq!(first(&q), "3");
        // Tabs 1 mm thick keep it out of the last millimetre of the board.
        if let Task::Flat { tabs, .. } = &mut q.steps[0].task {
            *tabs = true;
        }
        q.tools[0].flute_length = Some(3.9);
        assert_eq!(first(&q), "3");
        let tabbed = preview(&q, "j", Part::Plug).unwrap();
        assert_eq!(tabbed.problems, []);
        assert!(
            tabbed
                .built
                .notes
                .iter()
                .any(|w| w.contains("tabs 4 mm wide and 1 mm thick")),
            "{:?}",
            tabbed.built.notes
        );

        // Cutting edges just as long as the cut is deep reach.
        let mut p = short_and_long();
        p.tools[0].flute_length = Some(4.2);
        let exact = build(&p, "j", Part::Plug).unwrap();
        assert_eq!(exact.stats.tools, ["Ø3.175×22 1F Downcut"]);

        // A tool of unknown length is taken to reach, with the usual warning.
        p.tools[0].flute_length = None;
        let unknown = build(&p, "j", Part::Plug).unwrap();
        assert_eq!(unknown.stats.tools, ["Ø3.175×22 1F Downcut"]);
        assert!(unknown.warnings.iter().any(|w| w.contains("is unknown")));

        // No tool that reaches: the insert says so, and the pocket is made.
        let reasons = |p: &Project| build(p, "j", Part::Plug).unwrap_err().join(" | ");
        let mut p = short_and_long();
        p.tools[2].flute_length = Some(4.0);
        assert!(
            reasons(&p).contains("None of the inlay's end mills has cutting edges long enough to cut the inserts out of a 4 mm board: 4.2 mm are needed"),
            "{}",
            reasons(&p)
        );
        assert!(build_pocket(&p, "j").is_ok());
        set_clearing(&mut p, &["t-endmill"]);
        assert!(
            reasons(&p).contains("The cutting edges of \"Ø3.175×22 1F Downcut\" are 3 mm long, too short to cut the inserts out of a 4 mm board: 4.2 mm are needed"),
            "{}",
            reasons(&p)
        );
        // A short tool that does not reach the pocket's floor either.
        let mut p = short_and_long();
        p.tools[0].flute_length = Some(1.5);
        assert!(
            reasons(&p).contains("The pocket is 2 mm deep, but the cutting edges of \"Ø3.175×22 1F Downcut\" are only 1.5 mm long"),
            "{}",
            reasons(&p)
        );
        // Shapes closer together than the long tool is wide.
        let mut p = short_and_long();
        p.tools[2].diameter = 6.0;
        if let Task::Flat { insert_margin, .. } = &mut p.steps[0].task {
            *insert_margin = 10.0;
        }
        assert!(reasons(&p).contains("closer together than \"Big 6 mm\" is wide"));

        // A plug on a backer is not cut through: nothing changes for it.
        let mut p = backer_project();
        p.tools.push(big_end_mill());
        p.tools[2].diameter = 4.5;
        set_clearing(&mut p, &["t-big", "t-endmill"]);
        let was = build(&p, "j", Part::Plug).unwrap();
        p.tools[0].flute_length = Some(4.0);
        let now = build(&p, "j", Part::Plug).unwrap();
        assert!(was.program.moves == now.program.moves && was.cuttable == now.cuttable);
    }

    #[test]
    fn the_end_mills_between_cut_the_fitted_end_in_their_order() {
        // 4.5 mm reaches through, 3.175 and 2 mm do not: both cut the end
        // that goes into the pocket, the larger first.
        let mut p = short_and_long();
        let mut fine = end_mill();
        fine.id = "t-fine".into();
        fine.name = "Fine 2 mm".into();
        fine.diameter = 2.0;
        fine.shank_diameter = 2.0;
        fine.flute_length = Some(3.0);
        fine.cutting[0].stepover = 0.8;
        p.tools.push(fine);
        set_clearing(&mut p, &["t-big", "t-endmill", "t-fine"]);
        let cut = preview(&p, "j", Part::Plug).unwrap();
        assert_eq!(cut.problems, []);
        assert_eq!(
            cut.built.stats.tools,
            ["Big 6 mm", "Ø3.175×22 1F Downcut", "Fine 2 mm"]
        );
        let pocket = build_pocket(&p, "j").unwrap();
        assert_eq!(pocket.cuttable, cut.built.cuttable);
        assert_eq!(pocket.flat_fit, cut.built.flat_fit);
        let fit = pocket.flat_fit.unwrap();
        assert!(
            fit.interference_area < 1e-6 && (fit.gap_min - 0.1).abs() < 0.02,
            "{fit:?}"
        );

        // A tool wider than the one that cuts the inserts out has no part.
        let mut wide = big_end_mill();
        wide.id = "t-wide".into();
        wide.name = "Wide 6 mm".into();
        wide.flute_length = Some(3.0);
        p.tools.push(wide);
        set_clearing(&mut p, &["t-wide", "t-big", "t-endmill", "t-fine"]);
        let built = build(&p, "j", Part::Plug).unwrap();
        assert_eq!(
            built.stats.tools,
            ["Big 6 mm", "Ø3.175×22 1F Downcut", "Fine 2 mm"]
        );
    }

    #[test]
    fn mirrored_inserts_come_down_into_their_own_trench_and_say_only_what_is_so() {
        // An end that goes into the pocket nearly as deep as the board: the
        // long tool comes back to its own track, whatever is left to cut.
        for (board, flute) in [(4.0, 3.95), (4.0, 3.9), (4.0, 3.7), (10.0, 9.95)] {
            let mut p = short_and_long();
            p.tools[0].flute_length = Some(flute);
            p.tools[0].diameter = 2.0;
            p.tools[0].cutting[0].stepover = 0.8;
            p.setup.insert_fit_extra = 10.0;
            if let Task::Flat {
                insert_thickness, ..
            } = &mut p.steps[0].task
            {
                *insert_thickness = board;
            }
            for q in &mut p.design.as_mut().unwrap().regions[0].outer {
                if q[0] > 30.0 {
                    q[0] = 28.0;
                }
            }
            let cut = preview(&p, "j", Part::Plug).unwrap();
            assert_eq!(cut.problems, [], "board {board}, flute {flute}");
        }

        // Shapes with no inward corner: the short tool has only the walls to
        // take, and is not said to be out of place in the list.
        let mut p = short_and_long();
        p.steps[0].region_ids = vec![0];
        let built = build(&p, "j", Part::Plug).unwrap();
        assert_eq!(built.stats.tools, ["Big 6 mm", "Ø3.175×22 1F Downcut"]);
        assert!(
            built.warnings.iter().all(|w| !w.contains("nothing left")),
            "{:?}",
            built.warnings
        );
        // With nothing left for the walls either, it is not loaded at all.
        p.setup.finish_allowance = 0.0;
        let built = build(&p, "j", Part::Plug).unwrap();
        assert_eq!(built.stats.tools, ["Big 6 mm"]);
        assert!(
            built.warnings.iter().all(|w| !w.contains("nothing left")),
            "{:?}",
            built.warnings
        );
        // No finishing allowance, and corners to cut.
        let mut p = short_and_long();
        p.setup.finish_allowance = 0.0;
        let cut = preview(&p, "j", Part::Plug).unwrap();
        assert_eq!(cut.problems, []);
        assert_eq!(
            cut.built.stats.tools,
            ["Big 6 mm", "Ø3.175×22 1F Downcut"]
        );

        // Shapes a hair further apart than the long tool is wide: the
        // finishing allowance would close the way between them, so it is
        // done without, as it is where one tool cuts them out.
        let mut p = short_and_long();
        p.tools[2].diameter = 4.85;
        let cut = preview(&p, "j", Part::Plug).unwrap();
        assert_eq!(cut.problems, []);

        // A pocket as deep as the board leaves nothing under the end that
        // goes into it for tabs: no tabs are promised.
        let mut p = short_and_long();
        if let Task::Flat {
            tabs, pocket_depth, ..
        } = &mut p.steps[0].task
        {
            *tabs = true;
            *pocket_depth = 3.0;
        }
        p.tools[0].flute_length = Some(4.1);
        if let Task::Flat { pocket_depth, .. } = &mut p.steps[0].task {
            *pocket_depth = 4.0;
        }
        let built = build(&p, "j", Part::Plug).unwrap();
        assert!(built.warnings.iter().all(|w| !w.contains("tabs")));
        assert!(built.before.iter().any(|w| w.contains("without tabs")));
    }

    /// The steepest a G-code file goes down while it travels: the most
    /// depth gained per mm along a straight cut, of those that go down.
    fn steepest_ramp(gcode: &str) -> f64 {
        let (mut at, mut steepest) = ([0.0_f64; 3], 0.0_f64);
        for line in gcode.lines() {
            let word = |c: char| {
                line.split(' ')
                    .find_map(|w| w.strip_prefix(c))
                    .and_then(|v| v.parse::<f64>().ok())
            };
            let to = [
                word('X').unwrap_or(at[0]),
                word('Y').unwrap_or(at[1]),
                word('Z').unwrap_or(at[2]),
            ];
            let along = distance([at[0], at[1]], [to[0], to[1]]);
            if line.starts_with("G1 ") && to[2] < at[2] && along > 0.05 {
                steepest = steepest.max((at[2] - to[2]) / along);
            }
            if line.starts_with('G') {
                at = to;
            }
        }
        steepest
    }

    /// A flat inlay with a brass insert in a hardwood stock, the end mill
    /// with a row for each.
    fn brass_in_hardwood() -> Project {
        let mut p = project();
        let brass = Material::new("brass");
        p.steps[0].material = brass.clone();
        let tool = p.tools.iter_mut().find(|t| t.id == "t-endmill").unwrap();
        let mut row = tool.cutting[0].clone();
        row.material = brass;
        tool.cutting.push(row);
        p.ramp_angles = [("brass".to_string(), 2.0), ("hardwood".to_string(), 10.0)].into();
        p
    }

    #[test]
    fn the_pocket_and_the_insert_ramp_at_the_angles_of_their_own_materials() {
        let slope = |degrees: f64| degrees.to_radians().tan();
        let steepest = |p: &Project, part: Part| steepest_ramp(&build(p, "j", part).unwrap().gcode);
        let near = |found: f64, degrees: f64| (found - slope(degrees)).abs() < slope(degrees) * 0.02;
        let p = brass_in_hardwood();
        assert!(p.setup.ramp_by_material);
        // The pocket is in the stock's hardwood, the insert in brass.
        let (pocket, insert) = (steepest(&p, Part::Pocket), steepest(&p, Part::Plug));
        assert!(near(pocket, 10.0), "{} degrees", pocket.atan().to_degrees());
        assert!(near(insert, 2.0), "{} degrees", insert.atan().to_degrees());

        // A material without an angle ramps at the setup's.
        let mut p = brass_in_hardwood();
        p.ramp_angles.remove("brass");
        let insert = steepest(&p, Part::Plug);
        assert!(near(insert, 5.0), "{} degrees", insert.atan().to_degrees());
        assert!(near(steepest(&p, Part::Pocket), 10.0));

        // Not by material: the setup's angle everywhere, the map passed over.
        let mut p = brass_in_hardwood();
        p.setup.ramp_by_material = false;
        p.setup.ramp_angle = 4.0;
        for part in [Part::Pocket, Part::Plug] {
            let found = steepest(&p, part);
            assert!(near(found, 4.0), "{part:?}: {} degrees", found.atan().to_degrees());
        }
        // A step's own setup is the one that says.
        let mut p = brass_in_hardwood();
        p.steps[0].setup = Some(Setup {
            ramp_by_material: false,
            ramp_angle: 3.0,
            ..Setup::default()
        });
        assert!(near(steepest(&p, Part::Plug), 3.0));
        assert!(near(steepest(&p, Part::Pocket), 3.0));
    }

    /// A facing that trims a glued-in plug ramps at the plug's angle, as it
    /// cuts with the plug's rows.
    #[test]
    fn a_facing_over_a_plug_ramps_at_the_plugs_angle() {
        let p = brass_in_hardwood();
        let facing = |above: f64| Step {
            id: "f".into(),
            name: "Facing".into(),
            material: Material::HARDWOOD,
            region_ids: vec![0],
            setup: None,
            color: None,
            cut_out_tool_id: None,
            row_profiles: Default::default(),
            cut_overrides: Default::default(),
            suppressed: false,
            task: Task::Facing {
                start_depth: 0.0,
                pattern: Pattern::Offset,
                direction: PassDirection::Longer,
                above,
                above_auto: false,
                depth: 0.5,
                margin: 0.0,
                margin_auto: false,
                stop: FacingStop::Edge,
                stop_past: 0.0,
                tool_id: Some("t-endmill".into()),
            },
            from_model: None,
        };
        let mut trims = p.clone();
        trims.steps.push(facing(1.0));
        assert_eq!(trims.cut_material(&trims.steps[1], false).key(), "brass");
        let mut plain = p.clone();
        plain.steps.push(facing(0.0));
        assert_eq!(plain.cut_material(&plain.steps[1], false).key(), "hardwood");
        let ramps = |p: &Project| {
            let built = build(p, "f", Part::Pocket).unwrap();
            steepest_ramp(&built.gcode).atan().to_degrees()
        };
        let (trimmed, faced) = (ramps(&trims), ramps(&plain));
        assert!((trimmed - 2.0).abs() < 0.05, "{trimmed} degrees");
        assert!((faced - 10.0).abs() < 0.2, "{faced} degrees");
    }

    /// A version 8 project ramps at its setup's angle everywhere, as it did,
    /// whatever angles its materials are given; said to ramp by material, it
    /// takes them.
    #[test]
    fn a_version_8_project_builds_as_it_did() {
        let mut old = crate::project::project_from_file_json(include_str!("../tests/fixtures/project-v8.json")).unwrap();
        assert!(!old.setup.ramp_by_material);
        // Rows for every material each tool cuts, so that every file is made.
        for tool in &mut old.tools {
            for material in [Material::HARDWOOD, Material::SOFTWOOD] {
                if tool.cutting_for(&material).is_none() {
                    tool.cutting.push(CuttingSettings::new(material, 12000, 600.0, 90.0, 1.27, 0.62));
                }
            }
        }
        let all = |p: &Project| -> Vec<Option<String>> {
            p.steps
                .iter()
                .flat_map(|s| [Part::Pocket, Part::Plug].map(|part| build(p, &s.id, part).ok().map(|b| b.gcode)))
                .collect()
        };
        let before = all(&old);
        assert_eq!(before.iter().filter(|g| g.is_some()).count(), 4);
        old.ramp_angles = [("hardwood".to_string(), 20.0), ("softwood".to_string(), 1.0)].into();
        assert_eq!(all(&old), before);
        // With the usual setup the angles are taken; without them, the file is
        // the same as before.
        old.setup.ramp_by_material = true;
        assert_ne!(all(&old), before);
        old.ramp_angles.clear();
        assert_eq!(all(&old), before);
    }

    #[test]
    fn ramps_are_straight_cuts_or_arcs_and_not_runs_of_short_ones() {
        // Cuts that go down while they travel, by their length in the plane.
        let ramps = |gcode: &str| -> (usize, usize) {
            let (mut at, mut all, mut short) = ([0.0_f64; 2], 0, 0);
            for line in gcode.lines() {
                let word = |c: char| {
                    line.split(' ')
                        .find_map(|w| w.strip_prefix(c))
                        .and_then(|v| v.parse::<f64>().ok())
                };
                let to = [word('X').unwrap_or(at[0]), word('Y').unwrap_or(at[1])];
                let moved = distance(at, to);
                if line.starts_with("G1 ") && word('Z').is_some() && moved > 0.0 {
                    all += 1;
                    if moved < 0.5 {
                        short += 1;
                    }
                }
                if line.starts_with('G') {
                    at = to;
                }
            }
            (all, short)
        };
        // One tool round a rectangle and an L, seven passes each, with a
        // pass along the walls: every way down is on a straight side.
        let insert = build(&project(), "j", Part::Plug).unwrap();
        let (all, short) = ramps(&insert.gcode);
        assert!(short == 0 && all > 10 && all < 80, "{all} ramps, {short} short");
        assert!(insert.stats.lines < 400, "{} lines", insert.stats.lines);
        // The three stages of a mirrored insert, tabs and all.
        let mut p = short_and_long();
        if let Task::Flat { tabs, .. } = &mut p.steps[0].task {
            *tabs = true;
        }
        let cut = preview(&p, "j", Part::Plug).unwrap();
        assert_eq!(cut.problems, []);
        // The long tool's two stages: the short one, between them, clears
        // slivers in the corners, on paths no longer than they are.
        let stages: Vec<&str> = cut.built.gcode.split("M6 T").collect();
        assert_eq!(stages.len(), 4);
        for stage in [stages[1], stages[3]] {
            let (all, short) = ramps(stage);
            assert!(all > 5 && short <= 1, "{all} ramps, {short} short");
        }

        // A disc has no straight side: its ramps go down round it as arcs.
        let mut p = project();
        let design = p.design.as_mut().unwrap();
        design.regions[0].outer = (0..120)
            .map(|i| {
                let a = (i as f64 * 3.0).to_radians();
                [20.0 + 12.0 * a.cos(), 17.0 + 12.0 * a.sin()]
            })
            .collect();
        p.steps[0].region_ids = vec![0];
        let cut = preview(&p, "j", Part::Plug).unwrap();
        assert_eq!(cut.problems, []);
        let (_, short) = ramps(&cut.built.gcode);
        assert_eq!(short, 0);
        let helical = cut
            .built
            .gcode
            .lines()
            .filter(|l| (l.starts_with("G2 ") || l.starts_with("G3 ")) && l.contains(" Z"))
            .count();
        assert!(helical >= 7, "{helical} helical arcs");
    }

    #[test]
    fn several_end_mills_clear_a_v_carved_floor_before_the_v_bit() {
        let mut p = vcarve_project(true);
        p.tools.push(big_end_mill());
        let one = preview(&p, "j", Part::Pocket).unwrap();
        set_clearing(&mut p, &["t-big", "t-endmill"]);
        for part in [Part::Pocket, Part::Plug] {
            let both = preview(&p, "j", part).unwrap();
            assert_eq!(both.problems, vec![], "{part:?}");
            assert_eq!(
                both.built.stats.tools,
                ["Big 6 mm", "Ø3.175×22 1F Downcut", "60° V-groove Ø12 S6"],
                "{part:?}"
            );
            assert_eq!(both.built.stats.per_tool[2].number, 3);
            if part == Part::Pocket {
                // The V-bit finishes everything, so the result is the same.
                let (worst, differing) = compare(&one.map, &both.map, 0.05);
                assert!(
                    differing < 0.002,
                    "{differing} of the cells differ, worst {worst}"
                );
            }
        }
        // The fit is still as designed.
        let check = check_fit(&p, "j").unwrap();
        assert!(
            check.fit.report.proud.abs() < 0.03,
            "{:?}",
            check.fit.report
        );
        assert!(check.fit.report.wall_contact > 0.95);
    }

    fn set_cut_out(p: &mut Project, on: bool, with_tabs: bool) {
        match &mut p.steps[0].task {
            Task::Flat { cut_out, tabs, .. } | Task::Vcarve { cut_out, tabs, .. } => {
                *cut_out = on;
                *tabs = with_tabs;
            }
            _ => panic!("not an inlay"),
        }
    }

    /// The board grown by the 3.175 mm end mill's width plus the border,
    /// rounded up to a millimetre, on both sides.
    const GROWN: f64 = 2.0 * 9.0;

    #[test]
    fn a_v_carve_plug_can_be_cut_out_as_one_piece_and_still_fits() {
        let mut p = vcarve_project(true);
        let plain = preview(&p, "j", Part::Plug).unwrap();
        for tabs in [true, false] {
            set_cut_out(&mut p, true, tabs);
            let cut = preview(&p, "j", Part::Plug).unwrap();
            assert_eq!(cut.problems, vec![], "tabs: {tabs}");
            let (a, b) = (plain.built.stock, cut.built.stock);
            assert!((b.width - a.width - GROWN).abs() < 1e-9);
            assert!((b.height - a.height - GROWN).abs() < 1e-9);
            assert_eq!(b.through, Setup::default().through_cut);
            // Where things are on the board, for the view's dimensions: the
            // plug 9 mm in, cut free with the 3.175 mm tool, and the shapes
            // inside it by about the 6 mm margin.
            let [x0, y0, x1, y1] = cut.built.piece.unwrap();
            assert_eq!([x0, y0], [9.0, 9.0]);
            assert_eq!(cut.built.cut_width, Some(3.175));
            let shapes = cut.built.shapes.unwrap();
            assert!(shapes[0] > x0 && shapes[1] > y0 && shapes[2] < x1 && shapes[3] < y1);
            assert!((shapes[0] - x0 - 6.0).abs() < 1.5, "{shapes:?}");
            assert_eq!(plain.built.piece, None);
            assert_eq!(plain.built.cut_width, None);
            // The end mill comes back after the V-bit, under its own number.
            assert_eq!(cut.built.stats.tools, plain.built.stats.tools);
            assert_eq!(cut.built.stats.tool_changes, 3);
            assert_eq!(cut.built.gcode.matches("M6 T1\n").count(), 2);
            assert!(cut
                .built
                .before
                .iter()
                .any(|w| w.contains("is cut out of it last")));
            assert_eq!(
                cut.built
                    .notes
                    .iter()
                    .any(|w| w.contains("tabs 4 mm wide")),
                tabs
            );

            // One cut right round the plug, through the board except at tabs.
            let [x0, y0, x1, y1] = cut.built.piece.unwrap();
            let map = &cut.map;
            let bottom = -(b.thickness + Setup::default().through_cut) as f32;
            let track_y = y0 - 3.175 / 2.0;
            let through = (0..map.nx)
                .filter(|ix| {
                    let x = map.centre(*ix, 0)[0];
                    x > x0 && x < x1
                })
                .map(|ix| map.at(ix, (track_y / map.cell) as usize))
                .filter(|z| *z < bottom + 0.05)
                .count() as f64
                * map.cell;
            if tabs {
                assert!(
                    through < (x1 - x0) - 3.0 && through > (x1 - x0) * 0.5,
                    "{through}"
                );
            } else {
                assert!(through > (x1 - x0) - 0.5, "{through}");
            }
            // The board outside the cut is untouched.
            assert_eq!(map.at(2, 2), 0.0);
            let _ = y1;

            // The plug still seats: what is outside the cut is not part of it.
            let check = check_fit(&p, "j").unwrap();
            assert!(
                check.fit.report.proud.abs() < 0.03,
                "{:?}",
                check.fit.report
            );
            assert!(check.fit.report.wall_contact > 0.95);
        }

        // Without an end mill there is nothing to cut it out with.
        let mut p = vcarve_project(false);
        set_cut_out(&mut p, true, true);
        assert!(build(&p, "j", Part::Plug).unwrap_err()[0].contains("needs an end mill"));
    }

    #[test]
    fn a_v_carve_plug_cut_out_without_tabs_is_cut_free_where_it_lies_on_its_board() {
        let mut p = vcarve_project(true);
        set_cut_out(&mut p, true, true);
        assert_eq!(preview(&p, "j", Part::Plug).unwrap().checks, Vec::<String>::new());
        set_cut_out(&mut p, true, false);
        let plug = preview(&p, "j", Part::Plug).unwrap();
        assert_eq!(plug.checks.len(), 1, "{:?}", plug.checks);
        let said = &plug.checks[0];
        assert!(
            said.starts_with("One piece is cut free, about ") && said.contains(" mm on its board: "),
            "{said}"
        );
        // The plug inside the cut, in its board's own millimetres.
        let [x0, y0, x1, y1] = plug.built.piece.unwrap();
        let found = sim::said_size_and_place(said);
        let expected = [x1 - x0, y1 - y0, (x0 + x1) / 2.0, (y0 + y1) / 2.0];
        for (f, e) in found.iter().zip(expected) {
            assert!((f - e).abs() <= 0.2, "{said}: {found:?}, not {expected:?}");
        }
        // Not cut out, the plug is the blank itself: nothing comes loose.
        let whole = vcarve_project(true);
        assert_eq!(preview(&whole, "j", Part::Plug).unwrap().checks, Vec::<String>::new());
    }

    pub(crate) fn backer_project() -> Project {
        let mut p = project();
        if let Task::Flat { insert_style, .. } = &mut p.steps[0].task {
            *insert_style = InsertStyle::Backer;
        }
        p
    }

    #[test]
    fn a_flat_insert_can_be_one_mirrored_plug_on_a_backer() {
        let p = backer_project();
        let plug = preview(&p, "j", Part::Plug).unwrap();
        assert_eq!(plug.problems, vec![]);
        let stock = plug.built.stock;
        // Shapes span x 5..55 and y 5..35 less half the allowance, plus 8 mm all round.
        assert!(
            (stock.width - 65.9).abs() < 0.01 && (stock.height - 45.9).abs() < 0.01,
            "{stock:?}"
        );
        assert_eq!(stock.through, 0.0);
        assert_eq!(stock.thickness, 4.0);
        assert!(plug
            .built
            .notes
            .iter()
            .any(|w| w.contains("glue it in face down")));

        // Pocket 2 mm deep plus the 1.5 mm saw gap.
        let floor = -3.5;
        let map = &plug.map;
        let at = |x: f64, y: f64| map.at((x / map.cell) as usize, (y / map.cell) as usize) as f64;
        // Mirrored: the 30 x 20 rectangle drawn on the left stands on the right.
        assert_eq!(at(65.9 - 8.0 - 15.0, 8.0 + 10.0), 0.0);
        // The L drawn on the right stands on the left; its notch is floor.
        assert_eq!(at(19.0, 33.0), 0.0);
        assert_eq!(at(11.0, 11.0), 0.0);
        // Its notch, between the shapes, round them, and the blank's very corners.
        for (x, y) in [
            (11.0, 33.0),
            (25.5, 20.0),
            (32.9, 4.0),
            (0.3, 0.3),
            (65.6, 45.6),
        ] {
            assert!(
                (at(x, y) - floor).abs() < 0.01,
                "({x}, {y}) is at {}",
                at(x, y)
            );
        }
        // Standing material is the insert, exactly: the same area as the loose inserts.
        let standing = map.z.iter().filter(|z| **z > -0.01).count() as f64 * map.cell * map.cell;
        let loose = build(&project(), "j", Part::Plug).unwrap();
        let wanted: f64 = loose.pocket.iter().map(|r| r.area()).sum();
        assert!(
            (standing - wanted).abs() < 0.01 * wanted,
            "{standing} against {wanted}"
        );
        assert_eq!(
            plug.built.flat_fit.unwrap().gap_min,
            loose.flat_fit.unwrap().gap_min
        );
    }

    #[test]
    fn a_backer_plug_can_be_cut_out_with_and_without_tabs() {
        let mut p = backer_project();
        let plain = build(&p, "j", Part::Plug).unwrap();
        for tabs in [true, false] {
            set_cut_out(&mut p, true, tabs);
            let cut = preview(&p, "j", Part::Plug).unwrap();
            assert_eq!(cut.problems, vec![], "tabs: {tabs}");
            assert!((cut.built.stock.width - plain.stock.width - GROWN).abs() < 1e-9);
            assert_eq!(cut.built.stock.through, Setup::default().through_cut);
            assert_eq!(cut.built.stats.tool_changes, 2);
            assert_eq!(
                cut.built
                    .notes
                    .iter()
                    .any(|w| w.contains("tabs 4 mm wide")),
                tabs
            );
            assert!(cut
                .built
                .warnings
                .iter()
                .all(|w| !w.contains("beyond the edges")));
            // One piece: the inserts inside it still stand at full height.
            let [x0, y0, ..] = cut.built.piece.unwrap();
            let map = &cut.map;
            let at = |x: f64, y: f64| map.at((x / map.cell) as usize, (y / map.cell) as usize);
            assert_eq!(at(x0 + 19.0, y0 + 33.0), 0.0);
            assert!(at(x0 + 11.0, y0 + 33.0) < -3.4);
        }
    }

    #[test]
    fn the_waste_round_a_cut_out_plug_is_cut_once_and_the_cut_starts_on_its_floor() {
        // A 2 mm end mill follows the 3.175 mm one, finishes the walls and
        // cuts the plug out.
        let mut p = backer_project();
        let mut small = end_mill();
        small.id = "t-small".into();
        small.name = "2 mm end mill".into();
        small.diameter = 2.0;
        p.tools.push(small);
        if let Task::Flat {
            clearing_tool_ids, ..
        } = &mut p.steps[0].task
        {
            clearing_tool_ids.push("t-small".into());
        }
        p.steps[0].cut_out_tool_id = Some("t-small".into());
        set_cut_out(&mut p, true, true);
        let cut = preview(&p, "j", Part::Plug).unwrap();
        assert_eq!(cut.problems, vec![]);

        // Pocket 2 mm deep plus the 1.5 mm saw gap, in a 4 mm board.
        let floor = -3.5;
        let [x0, y0, x1, y1] = cut.built.piece.unwrap();
        let run = crate::gcode::interpret(&cut.built.gcode).unwrap();
        let small_tool = *run.tool_changes.last().unwrap();
        let outside = |q: [f64; 3]| {
            q[0] < x0 - 0.01 || q[0] > x1 + 0.01 || q[1] < y0 - 0.01 || q[1] > y1 + 0.01
        };
        // Beyond the blank's edge the small tool only cuts the plug out, and
        // that from the floor down: it neither goes after what the larger
        // tool left in the corners of the waste nor finishes its edge.
        let mut cut_out = 0.0;
        for s in run
            .segments
            .iter()
            .filter(|s| s.tool == small_tool && !s.rapid)
        {
            if outside(s.from) && outside(s.to) {
                // It comes down to the floor through air, and cuts below it.
                assert!(
                    s.to[2] <= floor + 1e-6,
                    "line {}: cuts in the waste at {:?}",
                    s.line,
                    s.to
                );
                cut_out += s.length();
            }
        }
        // Twice round for the 0.7 mm that is left, and the way down: not
        // once for every stepdown of the 4.2 mm from the top.
        let round = 2.0 * ((x1 - x0) + (y1 - y0));
        assert!(
            cut_out > round * 1.8 && cut_out < round * 2.6,
            "{cut_out} of {round}"
        );
        // The shapes still stand, and the floor is cut out to the blank's corners.
        let map = &cut.map;
        let at = |x: f64, y: f64| map.at((x / map.cell) as usize, (y / map.cell) as usize) as f64;
        assert_eq!(at(x0 + 19.0, y0 + 33.0), 0.0);
        assert!((at(x0 + 11.0, y0 + 33.0) - floor).abs() < 0.01);
        assert!((at(x0 + 0.3, y0 + 0.3) - floor).abs() < 0.01);

        // The tabs are as thick as the backer, and that is said.
        assert!(
            cut.built
                .notes
                .iter()
                .any(|w| w.contains("tabs 4 mm wide and 0.5 mm thick")),
            "{:?}",
            cut.built.notes
        );
        assert!(
            cut.built
                .before
                .iter()
                .any(|w| w.contains("tabs are 0.5 mm thick, not 1 mm")),
            "{:?}",
            cut.built.before
        );
    }

    #[test]
    fn a_backer_plug_says_when_material_would_be_left_between_shapes() {
        // Rectangle and L are 5 mm apart: no room for a 6 mm tool.
        let mut p = backer_project();
        p.tools[0].diameter = 6.0;
        if let Task::Flat { insert_margin, .. } = &mut p.steps[0].task {
            *insert_margin = 10.0;
        }
        let reasons = build(&p, "j", Part::Plug).unwrap_err().join(" | ");
        assert!(reasons.contains("material between their inserts"), "{reasons}");

        // A board too thin to leave a backer.
        let mut p = backer_project();
        if let Task::Flat {
            insert_thickness, ..
        } = &mut p.steps[0].task
        {
            *insert_thickness = 3.0;
        }
        let reasons = build(&p, "j", Part::Plug).unwrap_err().join(" | ");
        assert!(reasons.contains("leaves no backer"), "{reasons}");
    }

    #[test]
    fn file_names_are_safe_for_the_machine() {
        assert_eq!(file_stem("Żółw / coaster #2 (final)"), "w-coaster-2-final");
        assert_eq!(file_stem("???"), "inlay");
    }

    // Plain operations on the stock.

    /// The test board with one plain operation on the rectangle, and the
    /// V-bit given cutting settings.
    fn op_project(task: Task) -> Project {
        let mut p = with_inlay(task);
        p.steps[0].name = "Op".into();
        p.steps[0].region_ids = vec![0];
        p.tools[1].cutting = vec![CuttingSettings::new(
            Material::HARDWOOD,
            12000,
            500.0,
            150.0,
            0.2,
            1.0,
        )];
        p
    }

    fn cuts(built: &Built) -> Vec<[f64; 3]> {
        built
            .interpreted
            .segments
            .iter()
            .filter(|s| !s.rapid)
            .flat_map(|s| [s.from, s.to])
            .collect()
    }

    /// The rectangle of the test board.
    fn rectangle() -> Region {
        Region::new(vec![[5.0, 5.0], [35.0, 5.0], [35.0, 25.0], [5.0, 25.0]])
    }

    /// A pocket whose end mill also has a row for the profile `key`, with a
    /// feed of 250, and is set to run it.
    fn pocket_on_profile(key: &str, adaptive: Option<bool>) -> Project {
        let mut p = op_project(Task::Pocket {
            start_depth: 0.0,
            pattern: Pattern::Offset,
            direction: PassDirection::Longer,
            depth: 2.5,
            clearing_tool_ids: vec!["t-endmill".into()],
            rest: false,
        });
        let mut row = p.tools[0].cutting[0].clone();
        row.profile = Some(key.into());
        row.feed = 250.0;
        p.tools[0].cutting.push(row);
        p.profiles = vec![Profile {
            key: key.into(),
            label: "Face finish".into(),
            note: None,
            level: None,
            ramping: false,
            adaptive,
            lubricated: false,
            slot: false,
        }];
        p.steps[0]
            .row_profiles
            .insert("t-endmill".into(), key.into());
        p
    }

    #[test]
    fn a_tool_runs_the_row_of_the_profile_chosen_for_it() {
        let chosen = pocket_on_profile("face_finish", None);
        let built = build(&chosen, "j", Part::Pocket).unwrap();
        assert!(built.gcode.contains("F250") && !built.gcode.contains("F600"));
        assert!(built
            .notes
            .iter()
            .any(|w| w.contains("runs its Face finish row") && w.contains("feed 250")));

        // Without a choice it runs the plain row, as before.
        let mut plain = chosen.clone();
        plain.steps[0].row_profiles.clear();
        let built = build(&plain, "j", Part::Pocket).unwrap();
        assert!(built.gcode.contains("F600") && !built.gcode.contains("F250"));
        assert!(!built.warnings.iter().any(|w| w.contains("runs its")));

        // A choice for a tool the step does not use changes nothing.
        let key = "t-endmill".to_string();
        let choice = plain.steps[0].row_profiles.insert("t-other".into(), key);
        assert_eq!(choice, None);
        assert!(build(&plain, "j", Part::Pocket)
            .unwrap()
            .gcode
            .contains("F600"));

        // The file keeps the choice and the profile it names.
        let read =
            crate::project::project_from_file_json(&crate::project::project_to_file_json(&chosen))
                .unwrap();
        assert_eq!(read.steps[0].row_profiles, chosen.steps[0].row_profiles);
        assert_eq!(read.profiles, chosen.profiles);
    }

    #[test]
    fn a_row_for_adaptive_clearing_is_refused() {
        // Told by the profile, or by its key when the project has no copy.
        let by_flag = pocket_on_profile("fast", Some(true));
        let mut by_key = pocket_on_profile("adaptive", None);
        by_key.profiles.clear();
        for p in [by_flag, by_key] {
            let errors = build(&p, "j", Part::Pocket).unwrap_err();
            assert!(errors[0].contains("adaptive clearing"), "{errors:?}");
        }
        // A profile called adaptive that says it is not one may be used.
        let allowed = pocket_on_profile("adaptive", Some(false));
        assert!(build(&allowed, "j", Part::Pocket).is_ok());
    }

    #[test]
    fn a_chosen_row_the_tool_lacks_is_an_error_that_names_it() {
        let mut p = pocket_on_profile("face_finish", None);
        p.tools[0].cutting.pop();
        let errors = build(&p, "j", Part::Pocket).unwrap_err();
        assert!(
            errors[0].contains("has no Face finish row for hardwood"),
            "{errors:?}"
        );
    }

    /// The lines of a file that go round an arc and down at once.
    fn helical_lines(gcode: &str) -> usize {
        gcode
            .lines()
            .filter(|l| (l.starts_with("G2 ") || l.starts_with("G3 ")) && l.contains(" Z"))
            .count()
    }

    /// How many runs of lines going round an arc and down at once a file has:
    /// its helices.
    fn helices_in(gcode: &str) -> usize {
        let mut was = false;
        let mut runs = 0;
        for line in gcode.lines() {
            let is = (line.starts_with("G2 ") || line.starts_with("G3 ")) && line.contains(" Z");
            if is && !was {
                runs += 1;
            }
            was = is;
        }
        runs
    }

    /// The straight cuts of a file that go sideways and down at once.
    fn straight_ramps(gcode: &str) -> usize {
        let mut z: Option<f64> = None;
        let mut ramps = 0;
        for line in gcode.lines() {
            let word = |c: char| {
                line.split(' ')
                    .find(|w| w.starts_with(c))
                    .and_then(|w| w[1..].parse::<f64>().ok())
            };
            let to = word('Z');
            if line.starts_with("G1 ") && (word('X').is_some() || word('Y').is_some()) {
                if let (Some(from), Some(to)) = (z, to) {
                    if to < from {
                        ramps += 1;
                    }
                }
            }
            if to.is_some() {
                z = to;
            }
        }
        ramps
    }

    /// A pocket 2.5 mm deep in the test board's rectangle, with the helix
    /// asked for or not.
    fn helix_pocket(pattern: Pattern, helix: bool) -> Project {
        let mut p = op_project(Task::Pocket {
            start_depth: 0.0,
            pattern,
            direction: PassDirection::Longer,
            depth: 2.5,
            clearing_tool_ids: vec!["t-endmill".into()],
            rest: false,
        });
        p.setup.helix = helix;
        p
    }

    #[test]
    fn a_pocket_with_the_helix_goes_down_round_arcs_and_simulates_cleanly() {
        for (pattern, allowance) in [
            (Pattern::Offset, 0.0),
            (Pattern::Raster, 0.0),
            (Pattern::Offset, 0.1),
            (Pattern::Raster, 0.1),
        ] {
            let pocket = |helix: bool| {
                let mut p = helix_pocket(pattern, helix);
                p.setup.finish_allowance = allowance;
                p
            };
            let plain = build(&pocket(false), "j", Part::Pocket).unwrap();
            let preview = preview(&pocket(true), "j", Part::Pocket).unwrap();
            assert_eq!(preview.problems, vec![], "{pattern:?}");
            let built = &preview.built;
            assert_eq!(carvera::lint(&built.gcode), Vec::<String>::new());
            // Down round arcs, each pass: a few lines to each helix, not
            // hundreds of short cuts. Along a straight line only one or two
            // pieces at a helix's foot, which the longest arcs leave as few,
            // and where the walls are finished, which ramps as before.
            let helical = helical_lines(&built.gcode);
            let helices = helices_in(&built.gcode);
            assert!(helices >= 3 && helical <= 3 * helices, "{pattern:?}: {helical} helical arcs in {helices}");
            let (ramps, before) = (straight_ramps(&built.gcode), straight_ramps(&plain.gcode));
            if allowance == 0.0 {
                assert!(ramps <= 2 * helices, "{pattern:?}: {ramps}");
            }
            assert!(before > 0 && helical_lines(&plain.gcode) < helical, "{pattern:?}");
            assert!(
                (built.stats.lines as usize) < plain.stats.lines as usize + 2 * helical + 20,
                "{pattern:?}: {} lines, {} without",
                built.stats.lines,
                plain.stats.lines
            );
            assert!(built.stats.minutes > 0.0 && built.stats.minutes.is_finite());
            // It fitted everywhere: nothing is said of it.
            assert!(!built.notes.iter().any(|n| n.contains("helix")), "{:?}", built.notes);
            // The pocket is the same pocket.
            let floor = cuts(built).iter().map(|q| q[2]).fold(f64::INFINITY, f64::min);
            assert!((floor + 2.5).abs() < 1e-9, "{floor}");
        }
    }

    #[test]
    fn a_file_without_the_helix_and_one_with_it_false_build_the_same() {
        use crate::project::{project_from_file_json, project_to_file_json};
        for (p, parts) in [
            (helix_pocket(Pattern::Offset, false), &[Part::Pocket][..]),
            (helix_pocket(Pattern::Raster, false), &[Part::Pocket][..]),
            (project(), &[Part::Pocket, Part::Plug][..]),
        ] {
            let text = project_to_file_json(&p);
            assert!(!text.contains("helix"));
            let mut file: serde_json::Value = serde_json::from_str(&text).unwrap();
            file["project"]["setup"]["helix"] = serde_json::Value::Bool(false);
            let written = project_from_file_json(&file.to_string()).unwrap();
            let left_out = project_from_file_json(&text).unwrap();
            for part in parts {
                let (a, b) = (
                    build(&written, "j", *part).unwrap(),
                    build(&left_out, "j", *part).unwrap(),
                );
                assert_eq!(a.gcode, b.gcode);
                assert_eq!(a.notes, b.notes);
            }
        }
    }

    #[test]
    fn where_the_helix_does_not_fit_the_file_says_in_how_many_places() {
        let mut p = helix_pocket(Pattern::Offset, true);
        // A slot a hair wider than the tool, under the rectangle.
        p.design.as_mut().unwrap().regions.push(DesignRegion {
            open: false,
            id: 2,
            color: None,
            layer: 0,
            outer: vec![[5.0, 30.0], [35.0, 30.0], [35.0, 33.4], [5.0, 33.4]],
            holes: vec![],
            feature: None,
        });
        p.steps[0].region_ids = vec![0, 2];
        let both = build(&p, "j", Part::Pocket).unwrap();
        let said: Vec<&String> = both.notes.iter().filter(|n| n.contains("helix")).collect();
        assert_eq!(said.len(), 1, "{:?}", both.notes);
        assert!(
            said[0].starts_with("The helix did not fit in ")
                && said[0].contains(" of ")
                && said[0].ends_with(" places the tool goes down: it ramps along its path there."),
            "{}",
            said[0]
        );
        assert!(helical_lines(&both.gcode) >= 3);

        // The slot alone: as without the helix, and said of every place.
        p.steps[0].region_ids = vec![2];
        let slot = build(&p, "j", Part::Pocket).unwrap();
        let mut off = p.clone();
        off.setup.helix = false;
        let plain = build(&off, "j", Part::Pocket).unwrap();
        assert_eq!(slot.gcode, plain.gcode);
        let said: Vec<&String> = slot.notes.iter().filter(|n| n.contains("helix")).collect();
        assert!(
            said.len() == 1
                && said[0].starts_with("The helix did not fit in any of the ")
                && said[0].ends_with(" places the tool goes down: it ramps along its path there."),
            "{said:?}"
        );
        assert!(!plain.notes.iter().any(|n| n.contains("helix")));

        // With no ramp the tool goes straight down, and that is said instead.
        p.steps[0].region_ids = vec![0];
        p.setup.ramp_by_material = false;
        p.setup.ramp_angle = 0.0;
        let flat = build(&p, "j", Part::Pocket).unwrap();
        let said: Vec<&String> = flat.notes.iter().filter(|n| n.contains("helix")).collect();
        assert_eq!(
            said,
            ["The ramp angle is 0, so the tool goes straight down into the areas it clears instead of round a helix."]
        );
    }

    #[test]
    fn the_helix_is_said_in_one_line_as_it_went() {
        let said = |h: Helices| helix_notes(h);
        assert_eq!(said(Helices::default()), Vec::<String>::new());
        assert_eq!(said(Helices { fitted: 9, ..Default::default() }), Vec::<String>::new());
        assert_eq!(
            said(Helices { fitted: 7, ramped: 2, ..Default::default() }),
            ["The helix did not fit in 2 of 9 places the tool goes down: it ramps along its path there."]
        );
        assert_eq!(
            said(Helices { ramped: 1, ..Default::default() }),
            ["The helix did not fit where the tool goes down: it ramps along its path there."]
        );
        assert_eq!(
            said(Helices { plunged: 3, ..Default::default() }),
            ["The helix did not fit in any of the 3 places the tool goes down: it plunges straight down there."]
        );
        assert_eq!(
            said(Helices { fitted: 4, ramped: 2, plunged: 1, ..Default::default() }),
            ["The helix did not fit in 3 of 7 places the tool goes down: it ramps along its path in 2 of them and plunges straight down in 1."]
        );
        assert_eq!(
            said(Helices { unsloped: 4, ..Default::default() }),
            ["The ramp angle is 0, so the tool goes straight down into the areas it clears instead of round a helix."]
        );
    }

    #[test]
    fn inlays_and_facings_take_the_helix_and_simulate_cleanly() {
        let mut inlay = project();
        inlay.setup.helix = true;
        let pocket = preview(&inlay, "j", Part::Pocket).unwrap();
        assert_eq!(pocket.problems, vec![]);
        assert!(helical_lines(&pocket.built.gcode) >= 1);
        let plug = preview(&inlay, "j", Part::Plug).unwrap();
        assert_eq!(plug.problems, vec![]);

        let mut facing = op_project(Task::Facing {
            start_depth: 0.0,
            pattern: Pattern::Raster,
            direction: PassDirection::Longer,
            above: 2.0,
            above_auto: false,
            depth: 0.5,
            margin: 0.0,
            margin_auto: false,
            stop: FacingStop::Edge,
            stop_past: 0.0,
            tool_id: Some("t-endmill".into()),
        });
        facing.steps[0].region_ids = vec![];
        facing.setup.helix = true;
        let faced = preview(&facing, "j", Part::Pocket).unwrap();
        assert_eq!(faced.problems, []);
        assert!(helical_lines(&faced.built.gcode) >= 1);
        for z in &faced.map.z {
            assert!((*z + 0.5).abs() < 1e-4, "left at {z}");
        }
    }

    /// The test board with a shape added as region 2, and the step on it alone.
    fn with_shape(mut p: Project, outer: Vec<Point>) -> Project {
        p.design.as_mut().unwrap().regions.push(DesignRegion {
            open: false,
            id: 2,
            color: None,
            layer: 0,
            outer,
            holes: vec![],
            feature: None,
        });
        p.steps[0].region_ids = vec![2];
        p
    }

    /// A round hole this wide in the test board, centred at 20, 32.
    fn round_hole(wide: f64) -> Vec<Point> {
        (0..720)
            .map(|i| {
                let a = i as f64 / 720.0 * std::f64::consts::TAU;
                [20.0 + wide / 2.0 * a.cos(), 32.0 + wide / 2.0 * a.sin()]
            })
            .collect()
    }

    /// The slope of each helical arc of a file: drop over length round.
    fn helix_slopes(gcode: &str) -> Vec<f64> {
        let (mut x, mut y, mut z) = (0.0, 0.0, 0.0);
        let mut slopes = Vec::new();
        for line in gcode.lines() {
            let word = |c: char| {
                line.split(' ')
                    .find(|w| w.starts_with(c))
                    .and_then(|w| w[1..].parse::<f64>().ok())
            };
            let (nx, ny, nz) = (word('X').unwrap_or(x), word('Y').unwrap_or(y), word('Z').unwrap_or(z));
            let arc = line.starts_with("G2 ") || line.starts_with("G3 ");
            if arc && nz < z {
                let (i, j) = (word('I').unwrap(), word('J').unwrap());
                let (cx, cy) = (x + i, y + j);
                let r = (i * i + j * j).sqrt();
                let from = (y - cy).atan2(x - cx);
                let till = (ny - cy).atan2(nx - cx);
                let mut sweep = if line.starts_with("G3 ") { till - from } else { from - till };
                if sweep <= 0.0 {
                    sweep += std::f64::consts::TAU;
                }
                slopes.push((z - nz) / (r * sweep));
            }
            if line.starts_with("G0 ") || line.starts_with("G1 ") || arc {
                (x, y, z) = (nx, ny, nz);
            }
        }
        slopes
    }

    /// A press-fit hole is cut no wider with the helix: the stock after it is
    /// the stock after the file without.
    #[test]
    fn a_hole_a_little_wider_than_the_tool_is_cut_the_same_with_the_helix() {
        for wide in [4.76, 5.0, 6.35] {
            let mut p = with_shape(helix_pocket(Pattern::Offset, true), round_hole(wide));
            p.setup.finish_allowance = 0.0;
            let with = preview(&p, "j", Part::Pocket).unwrap();
            p.setup.helix = false;
            let without = preview(&p, "j", Part::Pocket).unwrap();
            assert_eq!(with.problems, vec![], "{wide}");
            let most = with
                .map
                .z
                .iter()
                .zip(&without.map.z)
                .map(|(a, b)| (a - b).abs())
                .fold(0.0_f32, f32::max);
            assert!(most < 1e-4, "{wide} mm: the stock differs by {most} mm");
            if wide > 6.0 {
                assert!(helical_lines(&with.built.gcode) > 0, "{wide}");
            }
        }
    }

    #[test]
    fn a_step_of_its_own_setup_takes_the_helix_from_it_not_from_the_project() {
        // The project asks for it; the step's own setup, which does not name it, does not.
        let mut p = helix_pocket(Pattern::Offset, true);
        p.steps[0].setup = Some(Setup { helix: false, ..p.setup });
        let built = build(&p, "j", Part::Pocket).unwrap();
        assert_eq!(helical_lines(&built.gcode), 0);
        assert!(!built.notes.iter().any(|n| n.contains("helix")));
        // A step's own setup read from a file without the field has it off too.
        let text = crate::project::project_to_file_json(&p);
        let read = crate::project::project_from_file_json(&text).unwrap();
        assert!(read.setup.helix && !read.steps[0].setup.unwrap().helix);
        assert_eq!(build(&read, "j", Part::Pocket).unwrap().gcode, built.gcode);
        // And the reverse.
        let mut q = helix_pocket(Pattern::Offset, false);
        q.steps[0].setup = Some(Setup { helix: true, ..q.setup });
        let built = preview(&q, "j", Part::Pocket).unwrap();
        assert_eq!(built.problems, vec![]);
        assert!(helical_lines(&built.built.gcode) >= 3);
    }

    #[test]
    fn the_helix_goes_down_at_the_ramp_angle_of_the_material() {
        let mut p = helix_pocket(Pattern::Offset, true);
        p.setup.ramp_by_material = true;
        p.setup.ramp_angle = 5.0;
        p.ramp_angles.insert(p.steps[0].material.key().to_string(), 3.0);
        let built = build(&p, "j", Part::Pocket).unwrap();
        let slopes = helix_slopes(&built.gcode);
        assert!(slopes.len() >= 3, "{slopes:?}");
        let want = 3.0_f64.to_radians().tan();
        for s in &slopes {
            // Ends and centres written to the micrometre.
            assert!((s - want).abs() < 0.02 * want, "{s} against {want}");
        }
        // Without the material's own angle, the setup's.
        p.ramp_angles.clear();
        let want = 5.0_f64.to_radians().tan();
        for s in helix_slopes(&build(&p, "j", Part::Pocket).unwrap().gcode) {
            assert!((s - want).abs() < 0.02 * want, "{s} against {want}");
        }
    }

    /// Parses the note of a helix that did not fit everywhere: how many
    /// places it missed, of how many.
    fn helix_missed(notes: &[String]) -> Option<(usize, usize)> {
        let said: Vec<&String> = notes.iter().filter(|n| n.contains("helix")).collect();
        assert!(said.len() <= 1, "{said:?}");
        let note = said.first()?;
        let words: Vec<&str> = note.split(' ').collect();
        let at = words.iter().position(|w| *w == "of")?;
        Some((words[at - 1].parse().ok()?, words[at + 1].parse().ok()?))
    }

    #[test]
    fn the_note_counts_every_tool_of_a_file_in_one_line() {
        // A 6 mm tool fits a helix in the rectangle and nowhere in the slot;
        // the 3.175 mm one after it clears what is left, where none fits.
        let mut p = helix_pocket(Pattern::Offset, true);
        p.setup.finish_allowance = 0.0;
        p.tools.push(six());
        if let Task::Pocket { clearing_tool_ids, .. } = &mut p.steps[0].task {
            *clearing_tool_ids = vec!["t-six".into(), "t-endmill".into()];
        }
        let p = with_shape(p, vec![[5.0, 30.0], [35.0, 30.0], [35.0, 33.4], [5.0, 33.4]]);
        let mut both = p.clone();
        both.steps[0].region_ids = vec![0, 2];
        let built = build(&both, "j", Part::Pocket).unwrap();
        assert_eq!(built.stats.tool_changes, 2);
        let (missed, places) = helix_missed(&built.notes).expect("a note");
        // The first tool's helices and the second's misses, in one count.
        assert!(missed > 0 && places > missed, "{missed} of {places}");
        assert!(helices_in(&built.gcode) >= places - missed);

        // An inlay's two files say each its own.
        let mut inlay = project();
        inlay.setup.helix = true;
        inlay.design.as_mut().unwrap().regions.push(DesignRegion {
            open: false,
            id: 2,
            color: None,
            layer: 0,
            outer: vec![[5.0, 30.0], [35.0, 30.0], [35.0, 33.6], [5.0, 33.6]],
            holes: vec![],
            feature: None,
        });
        inlay.steps[0].region_ids = vec![0, 2];
        let pocket = build(&inlay, "j", Part::Pocket).unwrap();
        let (missed, places) = helix_missed(&pocket.notes).expect("a note on the pocket");
        assert!(missed > 0 && places > missed, "{missed} of {places}");
        let plug = build(&inlay, "j", Part::Plug).unwrap();
        helix_missed(&plug.notes);
    }

    #[test]
    fn a_pocket_tied_to_a_model_takes_the_helix() {
        let mut p = on_a_part(vec![tied_pocket("p", vec![11], &["t-endmill"])]);
        p.setup.helix = true;
        let preview = preview(&p, "p", Part::Pocket).unwrap();
        assert_eq!(preview.problems, vec![]);
        assert!(helical_lines(&preview.built.gcode) >= 1);
        p.setup.helix = false;
        assert_eq!(helical_lines(&build(&p, "p", Part::Pocket).unwrap().gcode), 0);
    }

    #[test]
    fn a_step_in_another_material_uses_its_rows_and_builds_without_a_warning_of_it_being_unproven() {
        let mut p = op_project(Task::Pocket {
            start_depth: 0.0,
            pattern: Pattern::Offset,
            direction: PassDirection::Longer,
            depth: 2.5,
            clearing_tool_ids: vec!["t-endmill".into()],
            rest: false,
        });
        let aluminum = Material::new("aluminum");
        p.base.material = aluminum.clone();
        let errors = build(&p, "j", Part::Pocket).unwrap_err();
        assert!(errors[0].contains("no cutting settings for aluminum"));

        let mut row = p.tools[0].cutting[0].clone();
        row.material = aluminum;
        row.feed = 180.0;
        p.tools[0].cutting.push(row);
        let built = build(&p, "j", Part::Pocket).unwrap();
        assert!(built.gcode.contains("F180") && !built.gcode.contains("F600"));
        // Cut in a material other than the woods, it carries no warning that
        // the toolpaths are unproven there.
        assert!(!built.before.iter().chain(&built.warnings).any(|w| w.contains("proven") || w.contains("test piece")), "{:?} {:?}", built.before, built.warnings);
    }

    /// The stock's material is for what is cut in the stock; an inlay's own
    /// is for its plug, which is cut from another board.
    #[test]
    fn a_pocket_is_cut_in_the_stocks_material_and_a_plug_in_the_inlays() {
        let mut p = project();
        p.steps[0].material = Material::SOFTWOOD;
        assert!(build(&p, "j", Part::Pocket).is_ok());
        let errors = build(&p, "j", Part::Plug).unwrap_err();
        assert!(
            errors[0].contains("no cutting settings for softwood"),
            "{errors:?}"
        );
        // An operation has no material of its own.
        let mut op = op_project(Task::Pocket {
            pattern: Pattern::Offset,
            direction: PassDirection::Longer,
            depth: 2.5,
            start_depth: 0.0,
            clearing_tool_ids: vec!["t-endmill".into()],
            rest: false,
        });
        op.steps[0].material = Material::SOFTWOOD;
        assert!(build(&op, "j", Part::Pocket).is_ok());
    }

    #[test]
    fn a_step_runs_a_tool_at_the_numbers_it_changes() {
        use crate::project::CutOverride;
        let mut p = pocket_on_profile("face_finish", None);
        let on_row = build(&p, "j", Part::Pocket).unwrap();
        assert!(on_row.gcode.contains("F250") && on_row.gcode.contains("S12000"));
        p.steps[0].cut_overrides.insert(
            "t-endmill".into(),
            CutOverride {
                rpm: Some(9000),
                feed: Some(333.0),
                ..Default::default()
            },
        );
        let changed = build(&p, "j", Part::Pocket).unwrap();
        assert!(changed.gcode.contains("F333") && !changed.gcode.contains("F250"));
        assert!(changed.gcode.contains("S9000") && !changed.gcode.contains("S12000"));
        // A change for a tool the step does not use does nothing.
        let other = p.steps[0].cut_overrides.remove("t-endmill").unwrap();
        p.steps[0].cut_overrides.insert("t-other".into(), other);
        assert_eq!(build(&p, "j", Part::Pocket).unwrap().gcode, on_row.gcode);
        // The numbers are checked as a row's are.
        let wide = CutOverride {
            stepover: Some(50.0),
            ..Default::default()
        };
        p.steps[0].cut_overrides.insert("t-endmill".into(), wide);
        let errors = build(&p, "j", Part::Pocket).unwrap_err();
        assert!(errors[0].contains("stepover of 50 mm"), "{errors:?}");
        let fast = CutOverride {
            rpm: Some(90000),
            ..Default::default()
        };
        p.steps[0].cut_overrides.insert("t-endmill".into(), fast);
        let errors = build(&p, "j", Part::Pocket).unwrap_err();
        assert!(errors[0].contains("tops out"), "{errors:?}");
    }

    #[test]
    fn a_plain_pocket_is_cleared_to_its_depth_and_nothing_else_is_touched() {
        let p = op_project(Task::Pocket {
            start_depth: 0.0,
            pattern: Pattern::Offset,
            direction: PassDirection::Longer,
            depth: 2.5,
            clearing_tool_ids: vec!["t-endmill".into()],
            rest: false,
        });
        let preview = preview(&p, "j", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        assert_eq!(preview.built.file_name, "Test-board-01-Op.cnc");
        let map = &preview.map;
        let shape = rectangle();
        for iy in 0..map.ny {
            for ix in 0..map.nx {
                let q = map.centre(ix, iy);
                let z = map.at(ix, iy) as f64;
                let edge = shape.distance_to_boundary(q);
                if shape.contains(q) && edge > 1.6 {
                    assert!((z + 2.5).abs() < 1e-4, "not at depth at {q:?}: {z}");
                } else if !shape.contains(q) && edge > map.cell {
                    assert_eq!(z, 0.0, "cut outside the shape at {q:?}");
                }
            }
        }
        // The corners the tool cannot reach are reported.
        assert!(preview
            .built
            .warnings
            .iter()
            .any(|w| w.contains("is not cut")));
        // Only inlays have a second part.
        assert!(build(&p, "j", Part::Plug).is_err());
    }

    #[test]
    fn facing_the_whole_stock_starts_above_the_surface_and_leaves_it_flat() {
        let mut p = op_project(Task::Facing {
            start_depth: 0.0,
            pattern: Pattern::Raster,
            direction: PassDirection::Longer,
            above: 2.0,
            above_auto: false,
            depth: 0.5,
            margin: 0.0,
            margin_auto: false,
            stop: FacingStop::Edge,
            stop_past: 0.0,
            tool_id: Some("t-endmill".into()),
        });
        p.steps[0].region_ids = vec![];
        let preview = preview(&p, "j", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        // Every cell of the stock ends up at the depth.
        for z in &preview.map.z {
            assert!((*z + 0.5).abs() < 1e-4, "left at {z}");
        }
        let cuts = cuts(&preview.built);
        let top = cuts.iter().map(|q| q[2]).fold(f64::NEG_INFINITY, f64::max);
        let bottom = cuts.iter().map(|q| q[2]).fold(f64::INFINITY, f64::min);
        assert!(top > 1.0, "nothing is cut above the surface: {top}");
        assert!((bottom + 0.5).abs() < 1e-9);
        // Travel is above the material that stands on the surface.
        let travel = preview
            .built
            .interpreted
            .segments
            .iter()
            .filter(|s| s.rapid && s.from[2] == s.to[2] && s.length() > 1.0)
            .map(|s| s.to[2])
            .fold(f64::INFINITY, f64::min);
        assert!(travel >= 7.0 - 1e-9, "travels at {travel}");
    }

    #[test]
    fn facing_over_shapes_covers_them_and_their_margin_only() {
        let p = op_project(Task::Facing {
            start_depth: 0.0,
            pattern: Pattern::Raster,
            direction: PassDirection::Longer,
            above: 3.0,
            above_auto: false,
            depth: 0.0,
            margin: 2.0,
            margin_auto: false,
            stop: FacingStop::Edge,
            stop_past: 0.0,
            tool_id: Some("t-endmill".into()),
        });
        let built = build(&p, "j", Part::Pocket).unwrap();
        // The rectangle is 5..35 by 5..25; the area reaches 2 mm beyond it.
        let (mut low, mut high) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for q in cuts(&built) {
            for k in 0..2 {
                low[k] = low[k].min(q[k]);
                high[k] = high[k].max(q[k]);
            }
            assert!(q[2] >= -1e-9, "cut below the surface at {q:?}");
        }
        for (got, wanted) in low.iter().chain(&high).zip([3.0, 3.0, 37.0, 27.0]) {
            assert!(
                (got - wanted).abs() < 0.02,
                "the tool's centre went to {got}, not {wanted}"
            );
        }
        // A depth under 0 ends the cut that far above the surface.
        let mut proud = p.clone();
        proud.steps[0].task = Task::Facing {
            start_depth: 0.0,
            pattern: Pattern::Raster,
            direction: PassDirection::Longer,
            above: 3.0,
            above_auto: false,
            depth: -0.4,
            margin: 2.0,
            margin_auto: false,
            stop: FacingStop::Edge,
            stop_past: 0.0,
            tool_id: Some("t-endmill".into()),
        };
        let built = build(&proud, "j", Part::Pocket).unwrap();
        let heights: Vec<f64> = cuts(&built).iter().map(|q| q[2]).collect();
        let lowest = heights.iter().copied().fold(f64::INFINITY, f64::min);
        let highest = heights.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        assert!((lowest - 0.4).abs() < 1e-9, "ends at {lowest}");
        // The plunge begins its feed 1 mm above the material.
        assert!(highest <= 4.0 + 1e-9, "starts at {highest}");
        assert!(built
            .notes
            .iter()
            .any(|w| w.contains("ends 0.4 mm above")));
        // Nothing to do at all is refused.
        let mut none = p.clone();
        none.steps[0].task = Task::Facing {
            start_depth: 0.0,
            pattern: Pattern::Raster,
            direction: PassDirection::Longer,
            above: 0.0,
            above_auto: false,
            depth: 0.0,
            margin: 0.0,
            margin_auto: false,
            stop: FacingStop::Edge,
            stop_past: 0.0,
            tool_id: Some("t-endmill".into()),
        };
        assert!(build(&none, "j", Part::Pocket).unwrap_err()[0].contains("nothing to face"));
    }

    #[test]
    fn a_contour_keeps_the_tool_on_its_side_of_the_outline() {
        let shape = rectangle();
        for (side, inside, away) in [
            (Side::Outside, false, 1.5875),
            (Side::Inside, true, 1.5875),
            (Side::On, true, 0.0),
        ] {
            let p = op_project(Task::Contour {
                tabs_at: Vec::new(),
                tabs_free: Vec::new(),
                tabs_by: Default::default(),
                side,
                depth: Some(3.0),
                start_depth: 0.0,
                tabs: false,
                tool_id: Some("t-endmill".into()),
            });
            let preview = preview(&p, "j", Part::Pocket).unwrap();
            assert_eq!(preview.problems, []);
            assert_eq!(preview.built.stock.through, 0.0);
            let cuts = cuts(&preview.built);
            assert!(cuts.iter().any(|q| (q[2] + 3.0).abs() < 1e-9));
            for q in cuts {
                let xy = [q[0], q[1]];
                let edge = shape.distance_to_boundary(xy);
                // On its track, or 0.1 mm further from the material that stays
                // while cutting down, before the edge is finished.
                assert!(
                    (edge - away).abs() < 0.01 || (away > 0.0 && (edge - away - 0.1).abs() < 0.01),
                    "{side:?}: {edge} from the outline"
                );
                if away > 0.0 {
                    assert_eq!(shape.contains(xy), inside, "{side:?}: wrong side at {xy:?}");
                }
                assert!(q[2] >= -3.0 - 1e-9);
            }
        }
    }

    /// A contour 2 mm deep with the 60° V-bit, whose tip is 0.1 mm wide.
    fn engraving(side: Side, depth: Option<f64>, start_depth: f64, tabs: bool) -> Project {
        op_project(Task::Contour {
            tabs_at: Vec::new(),
            tabs_free: Vec::new(),
            tabs_by: Default::default(),
            side,
            depth,
            start_depth,
            tabs,
            tool_id: Some("t-vbit".into()),
        })
    }

    #[test]
    fn a_contour_with_a_v_bit_cuts_a_line_as_wide_as_its_depth_makes_it() {
        let shape = rectangle();
        // Half the line at the surface: the tip's 0.05 and 2 mm of a 30° slope.
        let half = 0.05 + 2.0 * 30f64.to_radians().tan();
        for (side, inside, away) in [
            (Side::Outside, false, half),
            (Side::Inside, true, half),
            (Side::On, true, 0.0),
        ] {
            let preview = preview(&engraving(side, Some(2.0), 0.0, false), "j", Part::Pocket).unwrap();
            assert_eq!(preview.problems, [], "{side:?}");
            let cuts = cuts(&preview.built);
            for q in &cuts {
                let xy = [q[0], q[1]];
                let edge = shape.distance_to_boundary(xy);
                assert!((edge - away).abs() < 0.01, "{side:?}: {edge} from the outline");
                if away > 0.0 {
                    assert_eq!(shape.contains(xy), inside, "{side:?}: wrong side at {xy:?}");
                }
            }
            // Two passes of the row's 1 mm, each gone straight down into:
            // a V-bit does not ramp.
            let mut levels: Vec<i64> = preview
                .built
                .interpreted
                .segments
                .iter()
                .filter(|s| !s.rapid && s.from[2] == s.to[2])
                .map(|s| (s.to[2] * 1000.0).round() as i64)
                .collect();
            levels.dedup();
            assert_eq!(levels, [-1000, -2000], "{side:?}");
            let descents: Vec<_> = preview
                .built
                .interpreted
                .segments
                .iter()
                .filter(|s| !s.rapid && s.from[2] != s.to[2])
                .collect();
            assert!(descents.len() >= 2, "{side:?}");
            assert!(descents.iter().all(|s| s.from[0] == s.to[0] && s.from[1] == s.to[1]));
            // The groove is there in the stock: full depth on the track,
            // and the surface untouched beyond the line's width.
            let map = &preview.map;
            let mut deepest = 0.0f64;
            for iy in 0..map.ny {
                for ix in 0..map.nx {
                    let p = map.centre(ix, iy);
                    let z = map.at(ix, iy) as f64;
                    deepest = deepest.min(z);
                    let from_track = (shape.distance_to_boundary(p) - away).abs();
                    if away == 0.0 && from_track > half + 2.0 * map.cell {
                        assert_eq!(z, 0.0, "cut beside the line at {p:?}");
                    }
                }
            }
            assert!(deepest < -1.7, "{side:?}: {deepest}");
        }
    }

    #[test]
    fn a_contour_with_a_v_bit_is_held_to_what_a_v_bit_can_do() {
        let reasons = |p: &Project| build(p, "j", Part::Pocket).unwrap_err().join(" | ");
        // Not through the stock, and without tabs.
        let said = reasons(&engraving(Side::On, None, 0.0, true));
        assert!(said.contains("does not cut through the stock"), "{said}");
        assert!(said.contains("leaves no tabs"), "{said}");
        // Deeper than the stock, it is not offered a cut through it.
        let mut deep = engraving(Side::On, Some(20.0), 0.0, false);
        deep.base.thickness = 18.0;
        assert_eq!(
            reasons(&deep),
            "The cut is 20 mm deep but the stock is only 18 mm thick. \"60° V-groove Ø12 S6\" is a V-bit, which does not cut through the stock: make the cut shallower."
        );
        // An end mill is.
        let mut milled = deep.clone();
        if let Task::Contour { tool_id, .. } = &mut milled.steps[0].task {
            *tool_id = Some("t-endmill".into());
        }
        let said = reasons(&milled);
        assert!(
            said.contains("To cut right through, choose \"through the stock\"."),
            "{said}"
        );
        // No deeper than its cone is high: 1.45 mm of slope at 30° a side.
        let mut narrow = engraving(Side::On, Some(3.0), 0.0, false);
        narrow.tools[1].diameter = 3.0;
        assert_eq!(
            reasons(&narrow),
            "The cut goes 3 mm deep, but the cutting edges of \"60° V-groove Ø12 S6\" only reach 2.51 mm up from its tip."
        );
        narrow.steps[0].task = Task::Contour {
            tabs_at: Vec::new(),
            tabs_free: Vec::new(),
            tabs_by: Default::default(),
            side: Side::On,
            depth: Some(2.5),
            start_depth: 0.0,
            tabs: false,
            tool_id: Some("t-vbit".into()),
        };
        assert!(build(&narrow, "j", Part::Pocket).is_ok());
        // Nor deeper than its cutting edges are long.
        narrow.tools[1].flute_length = Some(2.0);
        assert!(reasons(&narrow).contains("only reach 2 mm up"));
        // Shapes closer than the line is wide cannot be told apart.
        let mut close = engraving(Side::Outside, Some(2.0), 0.0, false);
        let design = close.design.as_mut().unwrap();
        let mut second = design.regions[0].clone();
        second.id = 7;
        for p in &mut second.outer {
            p[0] += 31.5;
        }
        design.regions.push(second);
        design.width += 40.0;
        close.steps[0].region_ids = vec![0, 7];
        let said = reasons(&close);
        assert!(said.contains("closer together than the line \"60° V-groove Ø12 S6\" cuts is wide (2.409 mm)"), "{said}");
    }

    #[test]
    fn a_contour_with_a_v_bit_can_start_below_the_surface() {
        let mut p = engraving(Side::On, Some(3.0), 1.0, false);
        p.base.thickness = 8.0;
        let preview = preview(&p, "j", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        let cuts = cuts(&preview.built);
        let lowest = cuts.iter().map(|q| q[2]).fold(f64::INFINITY, f64::min);
        assert!((lowest + 3.0).abs() < 1e-9, "{lowest}");
        // The file says how wide the material above has to be gone: the cone
        // at the surface, 3 mm above its 0.1 mm tip at 30° a side.
        assert_eq!(
            preview.built.before,
            ["Make sure the material above the start is gone at least 3.57 mm wide along the line: \"60° V-groove Ø12 S6\" is that wide at the surface."]
        );
        // No wider than the bit itself.
        let mut narrow = p.clone();
        narrow.tools[1].diameter = 3.0;
        if let Task::Contour { depth, start_depth, .. } = &mut narrow.steps[0].task {
            (*depth, *start_depth) = (Some(6.0), 4.0);
        }
        let before = build(&narrow, "j", Part::Pocket).unwrap().before.join(" | ");
        assert!(before.contains("at least 3 mm wide"), "{before}");
        // From the surface nothing has to be gone.
        assert!(build(&engraving(Side::On, Some(2.0), 0.0, false), "j", Part::Pocket)
            .unwrap()
            .before
            .is_empty());
        // It has to start above where it ends.
        let mut flat = engraving(Side::On, Some(3.0), 3.0, false);
        flat.base.thickness = 8.0;
        let reasons = build(&flat, "j", Part::Pocket).unwrap_err().join(" | ");
        assert!(reasons.contains("starts 3 mm deep"), "{reasons}");
    }

    /// The test board's project with an open line added to its drawing, id
    /// 5, and the step set to cut `ids`.
    fn with_line(mut p: Project, points: Vec<[f64; 2]>, ids: &[u32]) -> Project {
        p.design.as_mut().unwrap().regions.push(DesignRegion {
            open: true,
            id: 5,
            color: None,
            layer: 0,
            outer: points,
            holes: vec![],
            feature: None,
        });
        p.steps[0].region_ids = ids.to_vec();
        p
    }

    fn line_contour(depth: Option<f64>, start_depth: f64, tabs: bool, tool: &str) -> Project {
        with_line(
            op_project(Task::Contour {
                tabs_at: Vec::new(),
                tabs_free: Vec::new(),
                tabs_by: Default::default(),
                side: Side::Outside,
                depth,
                start_depth,
                tabs,
                tool_id: Some(tool.into()),
            }),
            vec![[8.0, 15.0], [32.0, 15.0]],
            &[5],
        )
    }

    #[test]
    fn a_contour_from_a_start_depth_with_a_finishing_pass_simulates_clean_on_every_side() {
        for side in [Side::Outside, Side::Inside, Side::On] {
            for depth in [None, Some(3.0)] {
                for tabs in [false, true] {
                    for start_depth in [0.5, 1.0, 2.5] {
                        let p = op_project(Task::Contour {
                            tabs_at: Vec::new(),
                            tabs_free: Vec::new(),
                            tabs_by: Default::default(),
                            side,
                            depth,
                            start_depth,
                            tabs,
                            tool_id: Some("t-endmill".into()),
                        });
                        assert!(p.setup.finish_allowance > 0.0);
                        let preview = preview(&p, "j", Part::Pocket).unwrap();
                        assert_eq!(
                            preview.problems,
                            [],
                            "{side:?} depth {depth:?} tabs {tabs} start {start_depth}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_contour_round_a_curve_from_a_start_depth_simulates_clean() {
        // Round shapes, whose tracks are written as arcs fitted to them.
        for (radius, corners) in [(8.0, 64), (5.0, 180), (9.5, 24)] {
            for side in [Side::Outside, Side::Inside, Side::On] {
                for start_depth in [1.5, 2.5] {
                    let mut p = op_project(Task::Contour {
                        tabs_at: Vec::new(),
                        tabs_free: Vec::new(),
                        tabs_by: Default::default(),
                        side,
                        depth: None,
                        start_depth,
                        tabs: false,
                        tool_id: Some("t-endmill".into()),
                    });
                    p.design.as_mut().unwrap().regions[0].outer = (0..corners)
                        .map(|i| {
                            let a = i as f64 * std::f64::consts::TAU / corners as f64;
                            [20.0 + radius * a.cos(), 15.0 + radius * a.sin()]
                        })
                        .collect();
                    let preview = preview(&p, "j", Part::Pocket).unwrap();
                    assert_eq!(
                        preview.problems,
                        [],
                        "{side:?} radius {radius} of {corners} start {start_depth}"
                    );
                }
            }
        }
    }

    fn cuts_of(preview: &Preview) -> Vec<[f64; 3]> {
        cuts(&preview.built)
    }

    /// How deep the simulated stock is cut at a point.
    fn depth_at(map: &HeightMap, at: [f64; 2]) -> f64 {
        let mut best = (f64::INFINITY, 0.0);
        for iy in 0..map.ny {
            for ix in 0..map.nx {
                let d = distance(map.centre(ix, iy), at);
                if d < best.0 {
                    best = (d, map.at(ix, iy) as f64);
                }
            }
        }
        best.1
    }

    #[test]
    fn a_contour_runs_an_end_mill_along_an_open_line_and_back() {
        let preview = preview(&line_contour(Some(3.0), 0.0, false, "t-endmill"), "j", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        assert_eq!(preview.built.warnings, Vec::<String>::new());
        // On the line whatever the side says: a line has no inside.
        let cuts = cuts(&preview.built);
        for q in &cuts {
            assert!((q[1] - 15.0).abs() < 1e-9 && q[0] > 8.0 - 1e-9 && q[0] < 32.0 + 1e-9, "{q:?}");
            assert!(q[2] >= -3.0 - 1e-9);
        }
        // Five passes of the row's 0.62 mm, one way and then the other.
        let ends: Vec<(i64, i64)> = preview
            .built
            .interpreted
            .segments
            .iter()
            .filter(|s| !s.rapid && s.from[2] == s.to[2] && (s.from[0] - s.to[0]).abs() > 20.0)
            .map(|s| (s.to[0].round() as i64, (s.to[2] * 1000.0).round() as i64))
            .collect();
        assert_eq!(ends, [(32, -600), (8, -1200), (32, -1800), (8, -2400), (32, -3000)]);
        // The tool goes down along the line, not straight into the material.
        let descents: Vec<_> = preview
            .built
            .interpreted
            .segments
            .iter()
            .filter(|s| !s.rapid && s.to[2] < s.from[2] && s.to[2] < -0.6 - 1e-9)
            .collect();
        assert!(descents.len() >= 4, "{}", descents.len());
        assert!(descents.iter().all(|s| (s.from[0] - s.to[0]).abs() > 1e-6));
        // A slot as wide as the tool, to its depth from end to end: the
        // way down leaves no wedge at either end.
        let map = &preview.map;
        for x in [8.0, 9.0, 20.0, 31.0, 32.0] {
            assert!((depth_at(map, [x, 15.0]) + 3.0).abs() < 0.01, "at {x}");
        }
        assert!((depth_at(map, [20.0, 16.4]) + 3.0).abs() < 0.01);
        assert_eq!(depth_at(map, [20.0, 17.0]), 0.0);
        assert_eq!(depth_at(map, [5.0, 15.0]), 0.0);
        assert_eq!(preview.built.shapes, Some([8.0, 15.0, 32.0, 15.0]));
    }

    #[test]
    fn a_line_cut_through_the_stock_is_a_slot_without_tabs() {
        let p = line_contour(None, 0.0, true, "t-endmill");
        let bottom = p.base.thickness + Setup::of(&p, &p.steps[0]).through_cut;
        let preview = preview(&p, "j", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        let lowest = cuts(&preview.built).iter().map(|q| q[2]).fold(f64::INFINITY, f64::min);
        assert!((lowest + bottom).abs() < 1e-9, "{lowest}");
        // Nothing is said of tabs or of a part coming loose: a line frees none.
        assert_eq!(preview.built.warnings, Vec::<String>::new());
        let before = preview.built.before.join(" | ");
        assert!(before.contains("Put a spoilboard under the stock"), "{before}");
        assert!(!before.contains("tape"), "{before}");
    }

    #[test]
    fn a_v_bit_engraves_an_open_line() {
        let p = with_line(
            engraving(Side::Inside, Some(2.0), 0.0, false),
            vec![[8.0, 8.0], [20.0, 8.0], [20.0, 20.0]],
            &[5],
        );
        let preview = preview(&p, "j", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        // Straight down at an end, then along the line and back.
        let segments = &preview.built.interpreted.segments;
        let descents: Vec<_> = segments
            .iter()
            .filter(|s| !s.rapid && s.from[2] != s.to[2])
            .collect();
        assert_eq!(descents.len(), 2);
        assert!(descents.iter().all(|s| s.from[0] == s.to[0] && s.from[1] == s.to[1]));
        let levels: Vec<i64> = segments
            .iter()
            .filter(|s| !s.rapid && s.from[2] == s.to[2])
            .map(|s| (s.to[2] * 1000.0).round() as i64)
            .collect();
        assert_eq!(levels, [-1000, -1000, -2000, -2000]);
        let map = &preview.map;
        for at in [[8.0, 8.0], [14.0, 8.0], [20.0, 8.0], [20.0, 14.0], [20.0, 20.0]] {
            assert!(depth_at(map, at) < -1.9, "at {at:?}");
        }
        assert_eq!(depth_at(map, [14.0, 10.0]), 0.0);
    }

    #[test]
    fn a_contour_cuts_shapes_and_lines_together_and_a_line_can_start_lower() {
        let mut p = line_contour(Some(3.0), 0.0, false, "t-endmill");
        p.design.as_mut().unwrap().regions[2].outer = vec![[2.0, 28.0], [38.0, 28.0]];
        p.steps[0].region_ids = vec![0, 5];
        let both = preview(&p, "j", Part::Pocket).unwrap();
        assert_eq!(both.problems, []);
        let cuts = cuts(&both.built);
        assert!(cuts.iter().any(|q| (q[1] - 28.0).abs() < 1e-9));
        // The shape is cut on its outline too, though the step says outside:
        // with a line among them there is one way to cut, on the line.
        let on_shape: Vec<f64> = cuts
            .iter()
            .filter(|q| (q[1] - 28.0).abs() > 1e-9)
            .map(|q| rectangle().distance_to_boundary([q[0], q[1]]))
            .collect();
        assert!(!on_shape.is_empty() && on_shape.iter().all(|d| *d < 0.01), "{on_shape:?}");
        // Without the line the same step keeps to the outside of the shape.
        p.steps[0].region_ids = vec![0];
        let alone = preview(&p, "j", Part::Pocket).unwrap();
        assert!(cuts_of(&alone).iter().all(|q| (rectangle().distance_to_boundary([q[0], q[1]]) - 1.5875).abs() < 0.11));

        // Below the surface the file alone is simulated with the material over
        // the line gone, as over an outline.
        let mut lowered = line_contour(Some(5.0), 3.0, false, "t-endmill");
        lowered.base.thickness = 8.0;
        let preview = preview(&lowered, "j", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        assert!((depth_at(&preview.map, [20.0, 15.0]) + 5.0).abs() < 0.01);
    }

    #[test]
    fn only_a_contour_takes_open_lines() {
        let pocket = |ids: &[u32]| {
            with_line(
                op_project(Task::Pocket {
                    start_depth: 0.0,
                    pattern: Pattern::Offset,
                    direction: PassDirection::Longer,
                    depth: 2.0,
                    clearing_tool_ids: vec!["t-endmill".into()],
                    rest: false,
                }),
                vec![[8.0, 15.0], [32.0, 15.0]],
                ids,
            )
        };
        let reasons = build(&pocket(&[5]), "j", Part::Pocket).unwrap_err().join(" | ");
        assert_eq!(
            reasons,
            "What is chosen is an open line, which only a contour can run along. Choose shapes with an area."
        );
        // Beside a shape it is left out, and said to be.
        let built = build(&pocket(&[0, 5]), "j", Part::Pocket).unwrap();
        assert!(built
            .warnings
            .contains(&"An open line is left out: only a contour can run along it.".to_string()));
        let alone = build(&pocket(&[0]), "j", Part::Pocket).unwrap();
        assert_eq!(built.gcode.lines().count(), alone.gcode.lines().count());
        // A facing of lines alone does not face the whole stock instead,
        // as one without any shapes does.
        let facing = |ids: &[u32]| {
            with_line(
                op_project(Task::Facing {
                    start_depth: 0.0,
                    pattern: Pattern::Raster,
                    direction: PassDirection::Longer,
                    above: 0.0,
                    above_auto: false,
                    depth: 0.5,
                    margin: 0.0,
                    margin_auto: false,
                    stop: FacingStop::Edge,
                    stop_past: 0.0,
                    tool_id: Some("t-endmill".into()),
                }),
                vec![[8.0, 15.0], [32.0, 15.0]],
                ids,
            )
        };
        assert_eq!(build(&facing(&[5]), "j", Part::Pocket).unwrap_err().join(" | "), reasons);
        assert!(build(&facing(&[]), "j", Part::Pocket).is_ok());
        // Two lines are said as two.
        let mut two = pocket(&[5, 6]);
        let design = two.design.as_mut().unwrap();
        let mut second = design.regions[2].clone();
        second.id = 6;
        design.regions.push(second);
        assert!(build(&two, "j", Part::Pocket)
            .unwrap_err()
            .join(" | ")
            .starts_with("All that is chosen are open lines"));
        assert!(build(&pocket(&[]), "j", Part::Pocket).unwrap_err().join(" ").contains("no shapes"));
    }

    #[test]
    fn a_contour_of_shapes_and_lines_through_the_stock_keeps_its_tabs_and_says_it_cuts_on_the_line() {
        let mut p = line_contour(None, 0.0, true, "t-endmill");
        p.steps[0].region_ids = vec![0, 5];
        let preview = preview(&p, "j", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        let warnings = preview.built.warnings.join(" | ");
        // The step says outside, and is cut on the outline: that is said.
        assert!(
            warnings.contains("The shapes are cut on their outlines, not outside them: an open line is among them"),
            "{warnings}"
        );
        // The shape's tabs are left, the line has none, and the part is held.
        let notes = preview.built.notes.join(" | ");
        assert!(notes.contains("tabs 4 mm wide") || notes.contains("tabs "), "{notes}");
        let before = preview.built.before.join(" | ");
        assert!(before.contains("Put a spoilboard under the stock"), "{before}");
        assert!(!before.contains("tape"), "{before}");
        // On the line already, or with lines alone, there is nothing to say.
        if let Task::Contour { side, .. } = &mut p.steps[0].task {
            *side = Side::On;
        }
        assert!(!build(&p, "j", Part::Pocket).unwrap().warnings.join(" ").contains("not outside"));
        let alone = line_contour(Some(2.0), 0.0, false, "t-endmill");
        assert_eq!(build(&alone, "j", Part::Pocket).unwrap().warnings, Vec::<String>::new());
        // A V-bit cuts shapes and lines together, each to its depth.
        let mut engraved = with_line(engraving(Side::Inside, Some(2.0), 0.0, false), vec![[8.0, 28.0], [32.0, 28.0]], &[0, 5]);
        engraved.design.as_mut().unwrap().height = 30.0;
        let both = super::preview(&engraved, "j", Part::Pocket).unwrap();
        assert_eq!(both.problems, []);
        assert!(both.built.warnings.join(" ").contains("not inside them"));
        assert!(depth_at(&both.map, [20.0, 28.0]) < -1.9);
        assert!(depth_at(&both.map, [20.0, 5.0]) < -1.9);
    }

    #[test]
    fn a_contour_can_start_below_the_surface() {
        let contour = |start_depth: f64, depth: Option<f64>, tabs: bool| {
            let mut p = op_project(Task::Contour {
                tabs_at: Vec::new(),
                tabs_free: Vec::new(),
                tabs_by: Default::default(),
                side: Side::Outside,
                depth,
                start_depth,
                tabs,
                tool_id: Some("t-endmill".into()),
            });
            p.base.thickness = 8.0;
            p
        };
        let length = |p: &Project| build(p, "j", Part::Pocket).unwrap().stats.cutting_length;
        for (depth, tabs, bottom) in [(Some(5.0), false, 5.0), (None, true, 8.2)] {
            let p = contour(3.0, depth, tabs);
            // The file alone is simulated with the material above the start gone
            // where the tool runs: it comes down there fast, and that is no fault.
            let preview = preview(&p, "j", Part::Pocket).unwrap();
            assert_eq!(preview.problems, [], "{depth:?}");
            let cuts = cuts(&preview.built);
            let lowest = cuts.iter().map(|q| q[2]).fold(f64::INFINITY, f64::min);
            assert!((lowest + bottom).abs() < 1e-9, "{lowest}");
            // Nothing is cut above the start but the way down to it, from
            // the plunge clearance above.
            let highest = cuts.iter().map(|q| q[2]).fold(f64::NEG_INFINITY, f64::max);
            assert!((highest + 2.0).abs() < 1e-9, "{depth:?}: {highest}");
            // Less to cut than from the surface.
            assert!(length(&p) < length(&contour(0.0, depth, tabs)) - 50.0);
        }

        // It has to start above where it ends.
        let reasons = build(&contour(8.0, None, false), "j", Part::Pocket)
            .unwrap_err()
            .join(" | ");
        assert!(reasons.contains("starts 8 mm deep"), "{reasons}");
        // Not a fault of the project, which is saved as it is: of its file.
        assert!(contour(5.0, Some(5.0), false).validate().is_ok());
        let reasons = build(&contour(5.0, Some(5.0), false), "j", Part::Pocket)
            .unwrap_err()
            .join(" | ");
        assert!(reasons.contains("it goes only 5 mm deep"), "{reasons}");
        assert!(contour(-1.0, None, false).validate().is_err());
        // A file written before there was a start depth starts at the surface.
        use crate::project::project_to_file_json;
        let text = project_to_file_json(&contour(0.0, None, false));
        assert!(!text.contains("startDepth"));
        assert!(project_to_file_json(&contour(3.0, None, false)).contains("\"startDepth\": 3"));
    }

    #[test]
    fn a_pocket_can_start_below_the_surface() {
        let pocket = |start_depth: f64| {
            let mut p = op_project(Task::Pocket {
                depth: 5.0,
                start_depth,
                pattern: Pattern::Offset,
                direction: PassDirection::Longer,
                clearing_tool_ids: vec!["t-endmill".into()],
                rest: false,
            });
            p.base.thickness = 8.0;
            p
        };
        let p = pocket(3.0);
        // Its file alone is simulated with the material above the start gone
        // over the shapes.
        let preview = preview(&p, "j", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        let cuts = cuts(&preview.built);
        let lowest = cuts.iter().map(|q| q[2]).fold(f64::INFINITY, f64::min);
        assert!((lowest + 5.0).abs() < 1e-9, "{lowest}");
        // Nothing is cut above the start but the way down to it.
        let highest = cuts.iter().map(|q| q[2]).fold(f64::NEG_INFINITY, f64::max);
        assert!(highest < -3.0 + 2.0 + 1e-9, "{highest}");
        let length = |p: &Project| build(p, "j", Part::Pocket).unwrap().stats.cutting_length;
        assert!(length(&p) < length(&pocket(0.0)));

        // It has to start above its floor.
        let reasons = build(&pocket(5.0), "j", Part::Pocket)
            .unwrap_err()
            .join(" | ");
        assert!(reasons.contains("starts 5 mm deep"), "{reasons}");
        assert!(pocket(5.0).validate().is_ok());
        assert!(pocket(-1.0).validate().is_err());
        use crate::project::project_to_file_json;
        assert!(!project_to_file_json(&pocket(0.0)).contains("startDepth"));
        assert!(project_to_file_json(&pocket(3.0)).contains("\"startDepth\": 3"));
    }

    #[test]
    fn a_facing_can_start_below_the_surface() {
        let facing = |start_depth: f64, above: f64| {
            let mut p = op_project(Task::Facing {
                start_depth,
                pattern: Pattern::Raster,
                direction: PassDirection::Longer,
                above,
                above_auto: false,
                depth: 4.0,
                margin: 2.0,
                margin_auto: false,
                stop: FacingStop::Edge,
                stop_past: 0.0,
                tool_id: Some("t-endmill".into()),
            });
            p.base.thickness = 10.0;
            p
        };
        let p = facing(2.5, 0.0);
        // Its file alone is simulated with the material above the start gone
        // over the area.
        let preview = preview(&p, "j", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        let cuts = cuts(&preview.built);
        let lowest = cuts.iter().map(|q| q[2]).fold(f64::INFINITY, f64::min);
        let highest = cuts.iter().map(|q| q[2]).fold(f64::NEG_INFINITY, f64::max);
        assert!((lowest + 4.0).abs() < 1e-9, "{lowest}");
        // Nothing is cut above the start: the highest feed is where the
        // same facing at the surface comes down from, 2.5 mm lower.
        let (_, at_surface) = cut_range(&build(&facing(0.0, 0.0), "j", Part::Pocket).unwrap());
        assert!(
            (highest - (at_surface - 2.5)).abs() < 1e-9,
            "{highest} {at_surface}"
        );
        let length = |p: &Project| build(p, "j", Part::Pocket).unwrap().stats.cutting_length;
        assert!(length(&p) < length(&facing(0.0, 0.0)));

        // It has to start above where it ends, and not on material above the surface too.
        let reasons = |p: &Project| build(p, "j", Part::Pocket).unwrap_err().join(" | ");
        assert!(reasons(&facing(4.0, 0.0)).contains("starts 4 mm deep"));
        assert!(reasons(&facing(1.0, 2.0)).contains("not both"));
        let mut listed = facing(1.0, 0.0);
        if let Task::Facing { above_auto, .. } = &mut listed.steps[0].task {
            *above_auto = true;
        }
        assert!(reasons(&listed).contains("not both"));
        assert!(facing(-1.0, 0.0).validate().is_err());
        use crate::project::project_to_file_json;
        assert!(!project_to_file_json(&facing(0.0, 0.0)).contains("startDepth"));
        assert!(project_to_file_json(&p).contains("\"startDepth\": 2.5"));
    }

    /// The lowest and highest the moves of a file cut.
    fn cut_range(built: &Built) -> (f64, f64) {
        let cuts = cuts(built);
        (
            cuts.iter().map(|q| q[2]).fold(f64::INFINITY, f64::min),
            cuts.iter().map(|q| q[2]).fold(f64::NEG_INFINITY, f64::max),
        )
    }

    fn set_inlay_start(p: &mut Project, start: f64) {
        match &mut p.steps[0].task {
            Task::Vcarve { start_depth, .. } | Task::Flat { start_depth, .. } => {
                *start_depth = start
            }
            _ => unreachable!(),
        }
    }

    #[test]
    fn a_v_carved_inlay_can_be_cut_into_a_lower_surface() {
        let at = |start: f64| {
            let mut p = vcarve_project(true);
            p.base.thickness = 12.0;
            set_inlay_start(&mut p, start);
            p
        };
        let (surface, lowered) = (at(0.0), at(3.0));
        // The pocket is the same, 3 mm lower; the plug is not changed.
        let pocket = |p: &Project| build(p, "j", Part::Pocket).unwrap();
        let (low0, high0) = cut_range(&pocket(&surface));
        let (low3, high3) = cut_range(&pocket(&lowered));
        assert!((low3 - (low0 - 3.0)).abs() < 1e-9, "{low0} {low3}");
        assert!((high3 - (high0 - 3.0)).abs() < 1e-9, "{high0} {high3}");
        assert_eq!(
            build(&surface, "j", Part::Plug).unwrap().gcode,
            build(&lowered, "j", Part::Plug).unwrap().gcode
        );
        // Travel stays at the travel height; every rapid below it, down to
        // where the cut starts, is 3 mm lower.
        let safe = Setup::of(&surface, &surface.steps[0]).safe_height;
        let rapids = |b: &Built| -> Vec<f64> {
            b.interpreted
                .segments
                .iter()
                .filter(|s| s.rapid)
                .map(|s| s.to[2])
                .collect()
        };
        let (r0, r3) = (rapids(&pocket(&surface)), rapids(&pocket(&lowered)));
        assert_eq!(r0.len(), r3.len());
        assert!(r0.iter().any(|z| *z < safe - 1e-9));
        for (a, b) in r0.iter().zip(&r3) {
            let wanted = if *a >= safe - 1e-9 { *a } else { a - 3.0 };
            assert!((b - wanted).abs() < 1e-9, "{a} -> {b}");
        }

        // Its file alone is simulated with the material above gone over the
        // plug's blank, and the plug fits it as it fits one at the surface.
        let check = check_fit(&lowered, "j").unwrap();
        assert_eq!(check.pocket.problems, []);
        let at_surface = check_fit(&surface, "j").unwrap();
        assert!(at_surface.fit.verdict.good);
        assert!(check.fit.verdict.good);
        assert!(
            (check.fit.report.proud - at_surface.fit.report.proud).abs() < 0.02,
            "{} {}",
            check.fit.report.proud,
            at_surface.fit.report.proud
        );

        // It must stay in the stock.
        let reasons = build(&at(10.0), "j", Part::Pocket).unwrap_err().join(" | ");
        assert!(reasons.contains("starts 10 mm deep"), "{reasons}");
        assert!(at(-1.0).validate().is_err());
        use crate::project::project_to_file_json;
        assert!(!project_to_file_json(&surface).contains("startDepth"));
        assert!(project_to_file_json(&lowered).contains("\"startDepth\": 3"));
    }

    #[test]
    fn a_flat_inlay_can_be_cut_into_a_lower_surface() {
        for backer in [false, true] {
            let at = |start: f64| {
                let mut p = if backer { backer_project() } else { project() };
                p.base.thickness = 12.0;
                set_inlay_start(&mut p, start);
                p
            };
            let pocket = |p: &Project| build(p, "j", Part::Pocket).unwrap();
            let (low0, high0) = cut_range(&pocket(&at(0.0)));
            let (low, high) = cut_range(&pocket(&at(2.0)));
            assert!((low - (low0 - 2.0)).abs() < 1e-9, "{backer}: {low0} {low}");
            assert!(
                (high - (high0 - 2.0)).abs() < 1e-9,
                "{backer}: {high0} {high}"
            );
            let preview = preview(&at(2.0), "j", Part::Pocket).unwrap();
            assert_eq!(preview.problems, [], "{backer}");
            // The floor of the pocket is 2 mm lower than at the surface.
            let floor = preview.map.z.iter().copied().fold(f32::INFINITY, f32::min);
            assert!((floor + 4.0).abs() < 1e-3, "{backer}: {floor}");
        }
    }

    #[test]
    fn a_flat_inlay_from_a_start_depth_comes_down_fast_only_where_the_drawing_is() {
        // An L with arms 5 mm wide, cleared by a 6 mm end mill and then a
        // 3.175 mm one, whose radius rounds the inside corner: the pocket
        // reaches past the drawing there, and the 6 mm one goes into it.
        let drawing = vec![
            [25.0, 5.0],
            [45.0, 5.0],
            [45.0, 10.0],
            [30.0, 10.0],
            [30.0, 35.0],
            [25.0, 35.0],
        ];
        let at = |start: f64| {
            let mut p = project();
            p.base.thickness = 12.0;
            let mut wide = end_mill();
            wide.id = "t-wide".into();
            wide.name = "6 mm".into();
            wide.diameter = 6.0;
            p.tools.push(wide);
            p.design.as_mut().unwrap().regions = vec![DesignRegion {
                open: false,
                id: 1,
                color: None,
                layer: 0,
                outer: drawing.clone(),
                holes: vec![],
                feature: None,
            }];
            p.steps[0].region_ids = vec![1];
            if let Task::Flat {
                clearing_tool_ids, ..
            } = &mut p.steps[0].task
            {
                *clearing_tool_ids = vec!["t-wide".into(), "t-endmill".into()];
            }
            set_inlay_start(&mut p, start);
            p
        };
        assert_eq!(preview(&at(0.0), "j", Part::Pocket).unwrap().problems, []);
        // Its file alone is simulated with the material above gone over the
        // pocket it cuts, rounded corners and all.
        let lowered = preview(&at(2.5), "j", Part::Pocket).unwrap();
        assert_eq!(lowered.problems, []);
        // Were the material above gone over the drawing only, as an earlier
        // pocket with sharp inside corners leaves it, no rapid goes into
        // what stands.
        let mut built = lowered.built.clone();
        built.gone = Some(Gone::over(
            &offset(&[Region::new(drawing.clone())], 0.2),
            2.5,
        ));
        assert_eq!(simulated(built).problems, []);
        // Where the drawing is, the tools still come down fast to 1 mm above
        // the start.
        // Every such rapid comes down over the drawing itself, never into
        // the rounded corner beyond it, and there is one.
        let region = Region::new(drawing.clone());
        let fast: Vec<_> = lowered
            .built
            .interpreted
            .segments
            .iter()
            .filter(|s| s.rapid && s.to[2] < s.from[2] && (s.to[2] + 1.5).abs() < 1e-9)
            .collect();
        assert!(!fast.is_empty());
        for s in fast {
            assert!(
                region.contains([s.to[0], s.to[1]]),
                "rapid down to {:?} is off the drawing",
                s.to
            );
        }
    }

    #[test]
    fn a_chamfer_can_shape_an_edge_below_the_surface() {
        let chamfer = |start_depth: f64, side: Side| {
            let mut p = op_project(Task::Chamfer {
                side,
                width: 1.5,
                start_depth,
                tip_clearance: DEFAULT_TIP_CLEARANCE,
                tool_id: Some("t-vbit".into()),
            });
            p.base.thickness = 15.0;
            p
        };
        let lowest = |p: &Project| {
            cuts(&build(p, "j", Part::Pocket).unwrap())
                .iter()
                .map(|q| q[2])
                .fold(f64::INFINITY, f64::min)
        };
        for side in [Side::Outside, Side::Inside] {
            let p = chamfer(4.0, side);
            // Its file alone is simulated with the material above the edge gone
            // on both sides of it.
            let preview = preview(&p, "j", Part::Pocket).unwrap();
            assert_eq!(preview.problems, [], "{side:?}");
            // The same bevel, as much lower as the edge is.
            let at_top = lowest(&chamfer(0.0, side));
            assert!((lowest(&p) - (at_top - 4.0)).abs() < 1e-9, "{side:?}");
        }
        // The tip must stay in the stock.
        let reasons = build(&chamfer(14.5, Side::Outside), "j", Part::Pocket)
            .unwrap_err()
            .join(" | ");
        assert!(reasons.contains("stock is only 15 mm thick"), "{reasons}");
        assert!(chamfer(-1.0, Side::Outside).validate().is_err());
        use crate::project::project_to_file_json;
        assert!(!project_to_file_json(&chamfer(0.0, Side::Outside)).contains("startDepth"));
    }

    #[test]
    fn a_pocket_as_deep_as_the_stock_or_deeper_cuts_holes_with_a_warning() {
        let pocket = |depth: f64, start_depth: f64| {
            let mut p = op_project(Task::Pocket {
                start_depth,
                pattern: Pattern::Offset,
                direction: PassDirection::Longer,
                depth,
                clearing_tool_ids: vec!["t-endmill".into()],
                rest: false,
            });
            p.base.thickness = 0.8;
            p
        };
        // 0.2 mm past the bottom: built and simulated without problems.
        let p = pocket(1.0, 0.0);
        let preview = preview(&p, "j", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        assert!((preview.built.stock.through - 0.2).abs() < 1e-9);
        let bottom = cuts(&preview.built)
            .iter()
            .map(|q| q[2])
            .fold(f64::INFINITY, f64::min);
        assert!((bottom + 1.0).abs() < 1e-9, "bottom at {bottom}");
        let notes = preview.built.notes.join(" | ");
        assert!(notes.contains("cut right through as holes"), "{notes}");
        let to_do = preview.built.before.join(" | ");
        assert!(to_do.contains("0.2 mm past its bottom"), "{to_do}");
        assert!(!to_do.contains("tape"), "{to_do}");

        // Exactly as deep as the stock: a hole, nothing cut below it, but the
        // tool reaches what is under it.
        let built = build(&pocket(0.8, 0.0), "j", Part::Pocket).unwrap();
        assert_eq!(built.stock.through, 0.0);
        assert!(built.notes.iter().any(|w| w.contains("as holes")));
        let to_do = built.before.join(" | ");
        assert!(
            to_do.contains("spoilboard") && to_do.contains("down to its bottom"),
            "{to_do}"
        );

        // Not as deep: no warning.
        let built = build(&pocket(0.5, 0.0), "j", Part::Pocket).unwrap();
        assert_eq!(built.stock.through, 0.0);
        assert!(!built.notes.iter().any(|w| w.contains("as holes")));
        assert!(!built.before.iter().any(|w| w.contains("spoilboard")));

        // An island in a shape cut through comes loose.
        let mut ring = pocket(1.0, 0.0);
        ring.design.as_mut().unwrap().regions[0].holes =
            vec![vec![[15.0, 10.0], [15.0, 20.0], [25.0, 20.0], [25.0, 10.0]]];
        let built = build(&ring, "j", Part::Pocket).unwrap();
        assert!(
            built.before.iter().any(|w| w.contains("tape")),
            "{:?}",
            built.before
        );
        // So does the stock on either side of a strip right across it, exactly
        // as deep as the stock too.
        for depth in [1.0, 0.8] {
            let mut strip = pocket(depth, 0.0);
            strip.design.as_mut().unwrap().regions[0].outer =
                vec![[-5.0, 10.0], [65.0, 10.0], [65.0, 20.0], [-5.0, 20.0]];
            let built = build(&strip, "j", Part::Pocket).unwrap();
            assert!(
                built.before.iter().any(|w| w.contains("tape")),
                "{:?}",
                built.before
            );
            // Not as deep, nothing comes loose.
            let mut shallow = strip.clone();
            if let Task::Pocket { depth, .. } = &mut shallow.steps[0].task {
                *depth = 0.5;
            }
            let built = build(&shallow, "j", Part::Pocket).unwrap();
            assert!(
                !built.before.iter().any(|w| w.contains("tape")),
                "{:?}",
                built.before
            );
        }
        // A notch in the edge of the stock leaves it whole.
        let mut notch = pocket(1.0, 0.0);
        notch.design.as_mut().unwrap().regions[0].outer =
            vec![[-5.0, 10.0], [20.0, 10.0], [20.0, 20.0], [-5.0, 20.0]];
        let built = build(&notch, "j", Part::Pocket).unwrap();
        assert!(
            !built.before.iter().any(|w| w.contains("tape")),
            "{:?}",
            built.before
        );

        // A start below the bottom of the stock leaves nothing to cut.
        let reasons = build(&pocket(1.0, 0.9), "j", Part::Pocket)
            .unwrap_err()
            .join(" | ");
        assert!(reasons.contains("stock is only 0.8 mm thick"), "{reasons}");
        // A start inside it is fine.
        assert!(build(&pocket(1.0, 0.5), "j", Part::Pocket).is_ok());
    }

    #[test]
    fn a_contour_without_a_depth_goes_through_the_stock_and_can_leave_tabs() {
        let mut p = op_project(Task::Contour {
            tabs_at: Vec::new(),
            tabs_free: Vec::new(),
            tabs_by: Default::default(),
            side: Side::Outside,
            depth: None,
            start_depth: 0.0,
            tabs: true,
            tool_id: Some("t-endmill".into()),
        });
        p.base.thickness = 6.0;
        let preview = preview(&p, "j", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        assert_eq!(preview.built.stock.through, 0.2);
        let cuts = cuts(&preview.built);
        let bottom = cuts.iter().map(|q| q[2]).fold(f64::INFINITY, f64::min);
        assert!((bottom + 6.2).abs() < 1e-9, "bottom at {bottom}");
        let notes = preview.built.notes.join(" | ");
        assert!(notes.contains("tabs 4 mm wide and 1 mm thick"), "{notes}");
        let to_do = preview.built.before.join(" | ");
        assert!(to_do.contains("spoilboard"), "{to_do}");
        // Tabs: level cuts 1.2 mm above the bottom of the cut.
        assert!(cuts.iter().any(|q| (q[2] + 5.0).abs() < 1e-9));

        // A depth of the whole stock or more is not a through cut by accident.
        p.steps[0].task = Task::Contour {
            tabs_at: Vec::new(),
            tabs_free: Vec::new(),
            tabs_by: Default::default(),
            side: Side::Outside,
            depth: Some(6.0),
            start_depth: 0.0,
            tabs: false,
            tool_id: Some("t-endmill".into()),
        };
        let reasons = build(&p, "j", Part::Pocket).unwrap_err().join(" | ");
        assert!(reasons.contains("through the stock"), "{reasons}");
    }

    /// A through contour with tabs on the test board's rectangle, 6 mm stock.
    fn tabbed_through(side: Side) -> Project {
        let mut p = op_project(Task::Contour {
            tabs_at: Vec::new(),
            tabs_free: Vec::new(),
            tabs_by: Default::default(),
            side,
            depth: None,
            start_depth: 0.0,
            tabs: true,
            tool_id: Some("t-endmill".into()),
        });
        p.base.thickness = 6.0;
        p
    }

    /// A square hole `side` mm wide in the middle of the rectangle.
    fn square_hole(p: &mut Project, side: f64) {
        let (x0, x1, y0, y1) = (
            20.0 - side / 2.0,
            20.0 + side / 2.0,
            15.0 - side / 2.0,
            15.0 + side / 2.0,
        );
        p.design.as_mut().unwrap().regions[0].holes =
            vec![vec![[x0, y0], [x0, y1], [x1, y1], [x1, y0]]];
    }

    fn tape(p: &Project) -> Option<String> {
        build(p, "j", Part::Pocket)
            .unwrap()
            .before
            .into_iter()
            .find(|w| w.contains("tape"))
    }

    #[test]
    fn a_tabbed_contour_through_the_stock_says_what_it_cuts_free_without_a_tab() {
        // The part alone is held by its tabs.
        assert_eq!(tape(&tabbed_through(Side::Outside)), None);
        // The waste in its hole, cut outside, and the island in it, cut
        // inside, are cut round without one: the waste wider than the tool
        // twice over, the island narrow enough to leave the material round it
        // whole, and held.
        for (side, width) in [(Side::Outside, 10.0), (Side::Inside, 4.0)] {
            let mut p = tabbed_through(side);
            square_hole(&mut p, width);
            assert_eq!(
                tape(&p).as_deref(),
                Some("Hold what the cut frees down with tape: one piece is cut round without a tab and will come loose on the last pass."),
                "{side:?}"
            );
        }
        // A hole the tool takes out whole leaves nothing to come loose.
        let mut p = tabbed_through(Side::Outside);
        square_hole(&mut p, 4.0);
        assert_eq!(tape(&p), None);
        // A part too small for tabs, beside one that has them: with the
        // waste in the hole, two pieces.
        let mut p = tabbed_through(Side::Outside);
        square_hole(&mut p, 10.0);
        p.design.as_mut().unwrap().regions.push(DesignRegion {
            open: false,
            id: 2,
            color: None,
            layer: 0,
            outer: vec![[52.0, 30.0], [55.0, 30.0], [55.0, 33.0], [52.0, 33.0]],
            holes: vec![],
            feature: None,
        });
        p.steps[0].region_ids = vec![0, 2];
        let built = build(&p, "j", Part::Pocket).unwrap();
        assert!(
            built.notes.iter().any(|w| w.contains("tabs 4 mm wide")),
            "{:?}",
            built.notes
        );
        assert_eq!(
            tape(&p).as_deref(),
            Some("Hold what the cut frees down with tape: 2 pieces are cut round without a tab and will come loose on the last pass.")
        );
        // Not right through, nothing comes loose.
        if let Task::Contour { depth, .. } = &mut p.steps[0].task {
            *depth = Some(3.0);
        }
        assert_eq!(tape(&p), None);
    }

    // Tabs put where they are wanted.

    /// The contour right through the stock round the rectangle, with tabs
    /// put at the places `at` of its outline and stretches `free` kept
    /// free: by hand where any is put, else worked out.
    fn tabs_put(at: &[f64], free: &[(f64, f64)]) -> Project {
        let mut p = tabbed_through(Side::Outside);
        if let Task::Contour {
            tabs_by,
            tabs_at,
            tabs_free,
            ..
        } = &mut p.steps[0].task
        {
            *tabs_by = if at.is_empty() { TabsBy::Spacing } else { TabsBy::Hand };
            *tabs_at = at.iter().map(|&at| crate::project::TabAt { shape: 0, ring: 0, at }).collect();
            *tabs_free = free
                .iter()
                .map(|&(from, to)| crate::project::TabFree { shape: 0, ring: 0, from, to })
                .collect();
        }
        p
    }

    /// The deepest the tool's centre goes where it passes within a hundredth
    /// of `q`, in the file's board.
    fn deepest_at(built: &Built, q: Point) -> f64 {
        built
            .interpreted
            .segments
            .iter()
            .filter(|s| !s.rapid)
            .filter(|s| point_segment_distance(q, [s.from[0], s.from[1]], [s.to[0], s.to[1]]) < 0.01)
            .map(|s| s.from[2].min(s.to[2]))
            .fold(f64::INFINITY, f64::min)
    }

    /// How wide a ring is where the line Y = `y` crosses it.
    fn span_across(ring: &[Point], y: f64) -> f64 {
        let n = ring.len();
        let xs: Vec<f64> = (0..n)
            .filter_map(|k| {
                let (a, b) = (ring[k], ring[(k + 1) % n]);
                ((a[1] - y) * (b[1] - y) <= 0.0 && a[1] != b[1])
                    .then(|| a[0] + (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]))
            })
            .collect();
        xs.iter().copied().fold(f64::NEG_INFINITY, f64::max) - xs.iter().copied().fold(f64::INFINITY, f64::min)
    }

    /// The inlay's inserts, cut out with tabs, and those put by hand on
    /// them: `at` places and `free` stretches, each on its shape; by hand
    /// where any is put, else worked out.
    fn inserts_with_tabs(mut p: Project, at: &[(u32, f64)], free: &[(u32, f64, f64)]) -> Project {
        if let Task::Flat {
            tabs,
            tabs_by,
            tabs_at,
            tabs_free,
            ..
        } = &mut p.steps[0].task
        {
            *tabs = true;
            *tabs_by = if at.is_empty() { TabsBy::Spacing } else { TabsBy::Hand };
            *tabs_at = at.iter().map(|&(shape, at)| crate::project::TabAt { shape, ring: 0, at }).collect();
            *tabs_free = free
                .iter()
                .map(|&(shape, from, to)| crate::project::TabFree { shape, ring: 0, from, to })
                .collect();
        }
        p
    }

    /// The rectangle cut right through on `side` with a square hole `width`
    /// mm wide in it, the tabs put by hand at these places: (ring, at), ring
    /// 0 the rectangle's outline and 1 the hole.
    fn holed_by_hand(side: Side, width: f64, at: &[(u32, f64)]) -> Project {
        let mut p = tabbed_through(side);
        square_hole(&mut p, width);
        if let Task::Contour { tabs_by, tabs_at, .. } = &mut p.steps[0].task {
            *tabs_by = TabsBy::Hand;
            *tabs_at = at
                .iter()
                .map(|&(ring, at)| crate::project::TabAt { shape: 0, ring, at })
                .collect();
        }
        p
    }

    /// A tab put on the hole of a shape is left on the cut round the hole,
    /// cut outside (the waste in it) and inside (the island in it); by
    /// hand the tabs left are exactly those put, also where only the hole
    /// has one, and then the outline with none is said. Held both ways,
    /// nothing is to be taped. If this fails, a tab put on a hole is lost
    /// or lands on the outer outline, the owner's complaint.
    #[test]
    fn a_tab_put_on_a_hole_stands_on_the_cut_round_it() {
        // The hole's first edge is its left side, its middle (20 - w / 2,
        // 15). Cut inside, a narrow hole, so that the material round it stays
        // whole between the two cuts.
        let on_outline = |t: &TabLeft| (t.at[0] - 20.0).abs() < 0.5 && (t.at[1] - 5.0).abs() < 2.5;
        for (side, width) in [(Side::Outside, 10.0), (Side::Inside, 4.0)] {
            let on_hole = |t: &TabLeft| (t.at[0] - (20.0 - width / 2.0)).abs() < 2.5 && (t.at[1] - 15.0).abs() < 0.5;
            let built = build(&holed_by_hand(side, width, &[(0, 0.5), (1, 0.5)]), "j", Part::Pocket).unwrap();
            assert_eq!(built.tabs.len(), 2, "{side:?}: {:?}", built.tabs);
            assert!(built.tabs.iter().all(|t| t.placed));
            assert!(built.tabs.iter().any(on_hole), "{side:?}: {:?}", built.tabs);
            assert!(built.tabs.iter().any(on_outline), "{side:?}: {:?}", built.tabs);
            assert!(!built.warnings.iter().any(|w| w.contains("placed")), "{side:?}: {:?}", built.warnings);
            assert!(!built.before.iter().any(|b| b.contains("tape")), "{side:?}: {:?}", built.before);
            assert!(built.notes.iter().any(|n| n.contains("2 tabs")), "{side:?}: {:?}", built.notes);
            // The tool goes up over the tab on the hole's cut, and not
            // across from it, on the hole's right side.
            let tab = built.tabs.iter().find(|t| on_hole(t)).unwrap();
            let full = deepest_at(&built, [40.0 - tab.at[0], 15.0]);
            assert!(full.is_finite(), "{side:?}");
            assert!(deepest_at(&built, tab.at) > full + 0.5, "{side:?}");

            // Only the hole has one: that one, and the outline said.
            let built = build(&holed_by_hand(side, width, &[(1, 0.5)]), "j", Part::Pocket).unwrap();
            assert_eq!(built.tabs.len(), 1, "{side:?}");
            assert!(on_hole(&built.tabs[0]), "{side:?}: {:?}", built.tabs);
            assert!(
                built.warnings.contains(&"An outline has no tab placed on it: nothing holds what it frees.".to_string()),
                "{side:?}: {:?}",
                built.warnings
            );
        }
    }

    /// A place on a hole the shape does not have, or past the end of the
    /// hole's ring, is said as a stale place is, and nothing is left for
    /// it. If this fails, such a place lands elsewhere, or is quietly
    /// dropped.
    #[test]
    fn a_place_on_a_hole_the_shape_has_not_is_said() {
        let said = "A placed tab is on a shape this step no longer cuts, or past the end of its outline: place it again.";
        for at in [(2, 0.5), (1, 4.0)] {
            let built = build(&holed_by_hand(Side::Outside, 10.0, &[(0, 0.5), at]), "j", Part::Pocket).unwrap();
            assert_eq!(built.tabs.len(), 1, "{at:?}");
            assert!(built.warnings.contains(&said.to_string()), "{at:?}: {:?}", built.warnings);
        }
        // A stretch kept free on such a hole likewise.
        let mut p = tabs_put(&[], &[]);
        square_hole(&mut p, 10.0);
        if let Task::Contour { tabs_free, .. } = &mut p.steps[0].task {
            tabs_free.push(crate::project::TabFree { shape: 0, ring: 2, from: 0.0, to: 1.0 });
        }
        let built = build(&p, "j", Part::Pocket).unwrap();
        assert!(
            built.warnings.iter().any(|w| w.starts_with("A stretch kept free of tabs is on a shape this step no longer cuts")),
            "{:?}",
            built.warnings
        );
    }

    /// A tab put on a hole that another shape of the step fills, so that
    /// the step cuts neither, is said, and left nowhere: not on the outline
    /// round it, though that is within the tool's reach. If this fails, a
    /// tab placed on a hole that is not cut lands on the outer outline.
    #[test]
    fn a_tab_put_on_a_hole_another_shape_fills_is_said_and_left_nowhere() {
        // The hole 2 mm in from the outline at the bottom; a tab in the
        // middle of its bottom side, (20, 7), within the tool's reach of
        // the outline's track.
        let mut p = holed_by_hand(Side::Outside, 16.0, &[(1, 3.5)]);
        let design = p.design.as_mut().unwrap();
        let mut filling = design.regions[0].clone();
        filling.id = 1;
        filling.outer = design.regions[0].holes[0].iter().rev().copied().collect();
        filling.holes = Vec::new();
        design.regions.push(filling);
        p.steps[0].region_ids = vec![0, 1];
        let built = build(&p, "j", Part::Pocket).unwrap();
        assert!(built.tabs.is_empty(), "{:?}", built.tabs);
        assert!(
            built.warnings.contains(&"A placed tab is on a hole this step does not cut, as another of its shapes covers it: place it again.".to_string()),
            "{:?}",
            built.warnings
        );
        // The frame alone: its hole is cut, and the tab stands on it.
        p.steps[0].region_ids = vec![0];
        let built = build(&p, "j", Part::Pocket).unwrap();
        assert_eq!(built.tabs.len(), 1, "{:?}", built.tabs);
        assert!((built.tabs[0].at[0] - 20.0).abs() < 0.5 && built.tabs[0].at[1] > 7.0, "{:?}", built.tabs);
    }

    /// Worked out, a hole has no tabs: a stretch of it kept free changes
    /// nothing in the file and is not said to be lost, and the file is as
    /// it was without it. If this fails, keeping a hole's edge free adds
    /// or moves tabs, or the G-code of a project with nothing on a hole
    /// changes.
    #[test]
    fn worked_out_a_hole_has_no_tabs_and_keeping_it_free_changes_nothing() {
        let mut p = tabs_put(&[], &[]);
        square_hole(&mut p, 10.0);
        let before = build(&p, "j", Part::Pocket).unwrap();
        assert!(!before.tabs.is_empty());
        assert!(before.tabs.iter().all(|t| !(t.at[0] > 13.0 && t.at[0] < 27.0 && t.at[1] > 8.0 && t.at[1] < 22.0)), "{:?}", before.tabs);
        if let Task::Contour { tabs_free, .. } = &mut p.steps[0].task {
            tabs_free.push(crate::project::TabFree { shape: 0, ring: 1, from: 0.0, to: 1.0 });
        }
        let after = build(&p, "j", Part::Pocket).unwrap();
        assert_eq!(after.gcode, before.gcode);
        assert_eq!(after.warnings, before.warnings);
    }

    /// The inserts of a flat inlay: a tab put on a hole of an insert stands
    /// on the cut round it, on the inserts' own board. If this fails, the
    /// waste in an insert's hole cannot be held.
    #[test]
    fn a_tab_put_on_an_inserts_hole_stands_there() {
        let mut p = inserts_with_tabs(project(), &[(0, 0.5)], &[]);
        p.steps[0].region_ids = vec![0];
        p.design.as_mut().unwrap().regions[0].holes = vec![vec![[15.0, 10.0], [15.0, 20.0], [25.0, 20.0], [25.0, 10.0]]];
        let without = build(&p, "j", Part::Plug).unwrap();
        assert_eq!(without.tabs.len(), 1);
        assert!(without.before.iter().any(|b| b.starts_with("Hold the waste in the inserts' holes down with tape")), "{:?}", without.before);
        if let Task::Flat { tabs_at, .. } = &mut p.steps[0].task {
            tabs_at.push(crate::project::TabAt { shape: 0, ring: 1, at: 0.5 });
        }
        let built = build(&p, "j", Part::Plug).unwrap();
        assert_eq!(built.tabs.len(), 2, "{:?}", built.tabs);
        assert!(built.tabs.iter().all(|t| t.placed));
        // In the drawing's coordinates: one by the hole's left side.
        assert!(
            built.tabs.iter().any(|t| (t.at[0] - 15.0).abs() < 2.5 && (t.at[1] - 15.0).abs() < 0.5),
            "{:?}",
            built.tabs
        );
        assert!(!built.before.iter().any(|b| b.contains("tape")), "{:?}", built.before);

        // Another insert filling the hole: the hole is not cut, and the tab
        // on it is said, and left nowhere.
        let design = p.design.as_mut().unwrap();
        let mut filling = design.regions[0].clone();
        filling.id = 7;
        filling.outer = design.regions[0].holes[0].iter().rev().copied().collect();
        filling.holes = Vec::new();
        design.regions.push(filling);
        p.steps[0].region_ids = vec![0, 7];
        let built = build(&p, "j", Part::Plug).unwrap();
        assert_eq!(built.tabs.len(), 1, "{:?}", built.tabs);
        assert!(
            built.warnings.iter().any(|w| w.starts_with("A placed tab is on a hole this step does not cut")),
            "{:?}",
            built.warnings
        );
    }

    /// An outline kept free of tabs all round is said to be so, not too
    /// short for them, and what it frees is still to be held down with
    /// tape; one truly too short is said to be. The inserts likewise. If
    /// this fails, the file says the wrong reason for having no tabs, or
    /// leaves a part loose without saying so.
    #[test]
    fn an_outline_kept_free_all_round_is_said_so_and_still_taped() {
        let built = build(&tabs_put(&[], &[(0.0, 0.0)]), "j", Part::Pocket).unwrap();
        assert!(built.tabs.is_empty());
        assert!(
            built.warnings.contains(&"No tabs are left: the outlines are kept free of them.".to_string()),
            "{:?}",
            built.warnings
        );
        assert!(!built.warnings.iter().any(|w| w.contains("too short")));
        assert!(!built.notes.iter().any(|n| n.contains("mm wide")), "{:?}", built.notes);
        assert!(built.before.iter().any(|b| b.starts_with("Hold what the cut frees down with tape")), "{:?}", built.before);
        // Too short, with nothing kept free.
        let mut p = tabs_put(&[], &[]);
        p.design.as_mut().unwrap().regions[0].outer = vec![[5.0, 5.0], [9.0, 5.0], [9.0, 9.0], [5.0, 9.0]];
        let built = build(&p, "j", Part::Pocket).unwrap();
        assert!(built.warnings.contains(&"The outlines are too short for tabs, so none are left.".to_string()), "{:?}", built.warnings);
        assert!(!built.warnings.iter().any(|w| w.contains("kept free")));
        assert!(built.before.iter().any(|b| b.starts_with("Hold what the cut frees down with tape")));

        // The insert kept free all round.
        let mut p = inserts_with_tabs(project(), &[], &[(0, 0.0, 0.0)]);
        p.steps[0].region_ids = vec![0];
        let built = build(&p, "j", Part::Plug).unwrap();
        assert!(built.tabs.is_empty());
        assert!(
            built.before.contains(&"Hold it down with tape: the insert is left without tabs and will come loose on the last pass.".to_string()),
            "{:?}",
            built.before
        );
        assert!(!built.before.iter().any(|b| b.contains("too small")));
        // One of two kept free, the other held.
        let built = build(&inserts_with_tabs(project(), &[], &[(0, 0.0, 0.0)]), "j", Part::Plug).unwrap();
        assert!(!built.tabs.is_empty());
        assert!(
            built.before.contains(&"Hold it down with tape: 1 of the 2 inserts are left without tabs and will come loose on the last pass.".to_string()),
            "{:?}",
            built.before
        );
        assert!(!built.before.iter().any(|b| b.contains("too small")));
    }

    /// A tab put on inserts with no board left under their tabs does
    /// nothing, and is said; with board left it stands, and nothing is
    /// said of it. If this fails, a place put by hand is quietly dropped.
    #[test]
    fn a_tab_put_where_the_cut_leaves_no_tabs_is_said() {
        let idle = "A placed tab is on a cut that leaves no tabs.".to_string();
        let mut p = inserts_with_tabs(short_and_long(), &[(0, 0.5)], &[(1, 0.2, 0.4)]);
        let built = build(&p, "j", Part::Plug).unwrap();
        assert!(!built.warnings.contains(&idle), "{:?}", built.warnings);
        assert_eq!(built.tabs.iter().filter(|t| t.placed).count(), 1);
        // The pocket as deep as the inserts are thick: the end that goes
        // into it is cut first, through all of them.
        if let Task::Flat {
            insert_thickness,
            pocket_depth,
            tabs_at,
            ..
        } = &mut p.steps[0].task
        {
            (*insert_thickness, *pocket_depth) = (3.0, 3.0);
            tabs_at.push(crate::project::TabAt { shape: 1, ring: 0, at: 1.5 });
        }
        let built = build(&p, "j", Part::Plug).unwrap();
        assert!(built.tabs.is_empty());
        assert!(
            built.warnings.contains(&"2 placed tabs are on cuts that leave no tabs.".to_string()),
            "{:?}",
            built.warnings
        );
        // A stretch kept free there needs no word.
        assert!(!built.warnings.iter().any(|w| w.contains("kept free")));
    }

    /// One tab is said as one: "1 tab … is left", "holds"; more as before.
    /// If this fails, the file speaks of "1 tabs".
    #[test]
    fn one_tab_is_said_as_one() {
        assert_eq!(
            tabs_note(1, "4", "1", CONTOUR_TABS),
            "1 tab 4 mm wide and 1 mm thick is left across the cut. Cut it and trim the edge afterwards."
        );
        assert_eq!(
            tabs_note(3, "4", "1", CONTOUR_TABS),
            "3 tabs 4 mm wide and 1 mm thick are left across the cut. Cut them and trim the edge afterwards."
        );
        assert_eq!(
            tabs_note(1, "4", "1.5", PLUG_TABS),
            "1 tab 4 mm wide and 1.5 mm thick holds the plug to its board. Cut it and trim the edge before use."
        );
        assert_eq!(
            tabs_note(4, "4", "1.5", PLUG_TABS),
            "4 tabs 4 mm wide and 1.5 mm thick hold the plug to its board. Cut them and trim the edge before use."
        );
        assert_eq!(
            tabs_note(6, "4", "1", INSERT_TABS),
            "6 tabs 4 mm wide and 1 mm thick hold the inserts to their board. Cut them and sand the edge flush before fitting."
        );
        // An insert too small for tabs, held by the one put on it.
        let mut p = inserts_with_tabs(project(), &[(0, 0.5)], &[]);
        p.steps[0].region_ids = vec![0];
        p.design.as_mut().unwrap().regions[0].outer = vec![[5.0, 5.0], [9.0, 5.0], [9.0, 9.0], [5.0, 9.0]];
        let built = build(&p, "j", Part::Plug).unwrap();
        assert_eq!(built.tabs.len(), 1, "{:?} {:?}", built.warnings, built.notes);
        assert!(
            built.notes.iter().any(|n| n.starts_with("1 tab ")
                && n.ends_with(" mm thick holds the insert to its board. Cut it and sand the edge flush before fitting.")),
            "{:?}",
            built.notes
        );
        assert!(!built.before.iter().any(|b| b.contains("tape")), "{:?}", built.before);
    }

    /// The tabs of each file joined into one, in the list and as the
    /// timeline joins them, are all given with the joined file. If this
    /// fails, the page loses the tabs of a file once it is joined.
    #[test]
    fn the_tabs_are_given_with_the_joined_file() {
        let mut p = tabs_put(&[0.5], &[]);
        let mut second = p.steps[0].clone();
        second.id = "k".into();
        second.name = "Again".into();
        if let Task::Contour { tabs_at, .. } = &mut second.task {
            tabs_at[0].at = 2.5;
        }
        p.steps.push(second);
        let (j, k) = (build(&p, "j", Part::Pocket).unwrap(), build(&p, "k", Part::Pocket).unwrap());
        assert!(!j.tabs.is_empty() && !k.tabs.is_empty());
        let both: Vec<TabLeft> = j.tabs.iter().chain(&k.tabs).cloned().collect();
        let joined = build_combined(&p, &["j".to_string(), "k".to_string()]).unwrap();
        assert_eq!(joined.tabs, both);
        let t = crate::timeline::timeline(&p).unwrap();
        let file = t
            .files
            .iter()
            .find(|f| f.step_ids == ["j", "k"])
            .unwrap_or_else(|| panic!("{:?}", t.files.iter().map(|f| &f.step_ids).collect::<Vec<_>>()));
        let parts: Vec<TabLeft> = t
            .steps
            .iter()
            .filter_map(|s| s.part.as_deref().and_then(|b| b.as_ref().ok()))
            .flat_map(|b| b.tabs.clone())
            .collect();
        assert_eq!(parts.len(), both.len());
        assert_eq!(file.built.as_ref().unwrap().tabs, parts);
    }

    /// The count of tabs the file's note says it leaves.
    fn tabs_said(built: &Built) -> usize {
        built
            .notes
            .iter()
            .find_map(|n| n.split(' ').next().filter(|_| n.contains(" tab")).and_then(|n| n.parse().ok()))
            .expect("the file says its tabs")
    }

    /// A tab put in the middle of the rectangle's bottom edge stands there:
    /// the tool goes over it at the tab's top and through the board beside
    /// it. The page is told it, placed, with its true shape: the tab's width
    /// in the middle of the cut and nearly the tool's diameter more by the
    /// walls, as the simulated stock has it too, to within its grid. If
    /// this fails, a tab put by hand is left elsewhere, or drawn otherwise
    /// than the tool leaves it.
    #[test]
    fn a_placed_tab_stands_where_it_was_put_and_the_page_is_given_its_shape() {
        let p = tabs_put(&[0.5], &[]);
        let made = preview(&p, "j", Part::Pocket).unwrap();
        let built = &made.built;
        let setup = Setup::of(&p, &p.steps[0]);
        let (w, r, thickness) = (setup.tab_width, 3.175 / 2.0, p.base.thickness);
        let centre = [20.0, 5.0 - r];
        let placed: Vec<&TabLeft> = built.tabs.iter().filter(|t| t.placed).collect();
        assert_eq!(placed.len(), 1, "{:?}", built.tabs);
        assert!(distance(placed[0].at, centre) < 0.01, "{:?}", placed[0].at);
        assert_eq!(tabs_said(built), built.tabs.len());
        // The only one, put by hand.
        assert_eq!(built.warnings, ["A part is held by one tab only."]);
        // Over it at the tab's top, through the board beside it.
        let top = deepest_at(built, centre);
        assert!(top > -thickness + 0.1 && top < -thickness / 2.0, "{top}");
        assert!(deepest_at(built, [20.0 - w / 2.0 - r - 1.0, centre[1]]) < -thickness);
        // Its shape, by how far from the tool's centre line across the cut.
        let width_at = |y: f64| {
            let d = (y - centre[1]).abs().min(r);
            w + 2.0 * (r - (r * r - d * d).sqrt())
        };
        let outline = &placed[0].outline;
        let map = &made.map;
        let mut widths = Vec::new();
        for y in [centre[1], 5.0 - 0.06, 5.0 - 2.0 * r + 0.06] {
            assert!((span_across(outline, y) - width_at(y)).abs() < 0.02, "{y}: {}", span_across(outline, y));
            // The row of cells there: material standing above the board's bottom.
            let iy = (y / map.cell) as usize;
            let yc = map.centre(0, iy)[1];
            let ix = (20.0 / map.cell) as usize;
            let stands = |ix: usize| map.at(ix, iy) as f64 > -thickness + 0.01;
            assert!(stands(ix), "{y}");
            let (mut lo, mut hi) = (ix, ix);
            while stands(lo - 1) {
                lo -= 1;
            }
            while stands(hi + 1) {
                hi += 1;
            }
            let got = (hi - lo + 1) as f64 * map.cell;
            assert!((got - width_at(yc)).abs() <= 2.5 * map.cell, "{y}: {got} for {}", width_at(yc));
            widths.push(got);
        }
        // By the walls, wider by most of the tool's diameter: 0.06 mm in
        // from them, by 2.3 mm of its 3.175, as its round leaves it there.
        assert!(widths[1] - widths[0] > 2.0 && widths[2] - widths[0] > 2.0, "{widths:?}");
        // Put by hand, it is the only one.
        assert_eq!(built.tabs.len(), 1);
    }

    /// A contour without tabs, or with nothing put by hand, gives the page
    /// its worked-out tabs or none; a file without tabs has none.
    #[test]
    fn the_worked_out_tabs_are_given_too_and_none_without_tabs() {
        let built = build(&tabbed_through(Side::Outside), "j", Part::Pocket).unwrap();
        assert!(!built.tabs.is_empty() && built.tabs.iter().all(|t| !t.placed));
        assert_eq!(tabs_said(&built), built.tabs.len());
        let mut p = tabs_put(&[0.5], &[]);
        if let Task::Contour { tabs, .. } = &mut p.steps[0].task {
            *tabs = false;
        }
        let built = build(&p, "j", Part::Pocket).unwrap();
        assert!(built.tabs.is_empty());
        let json = serde_json::to_value(&built).unwrap();
        assert_eq!(json["tabs"], serde_json::json!([]));
        let built = build(&tabs_put(&[0.5], &[]), "j", Part::Pocket).unwrap();
        let json = serde_json::to_value(&built).unwrap();
        let first = &json["tabs"][0];
        assert!(first["outline"].is_array() && first["at"].is_array() && first["placed"].is_boolean(), "{first}");
    }

    /// A place on a shape the step does not cut, or past the end of its
    /// outline, is skipped and said, as is a stretch kept free; a part
    /// held by one tab is said. If this fails, a stale place is quietly
    /// lost, or a part held by one tab is not pointed out.
    #[test]
    fn a_place_the_build_cannot_find_is_said_and_so_is_a_part_on_one_tab() {
        let mut p = tabs_put(&[0.5, 9.0], &[]);
        if let Task::Contour { tabs_at, .. } = &mut p.steps[0].task {
            tabs_at.push(crate::project::TabAt { shape: 1, ring: 0, at: 0.5 });
        }
        let built = build(&p, "j", Part::Pocket).unwrap();
        assert!(
            built.warnings.contains(&"2 placed tabs are on shapes this step no longer cuts, or past the ends of their outlines: place them again.".to_string()),
            "{:?}",
            built.warnings
        );
        // The one that was found stands, alone.
        assert_eq!(built.tabs.len(), 1);
        assert!(built.tabs[0].placed);
        let built = build(&tabs_put(&[], &[(4.5, 1.0)]), "j", Part::Pocket).unwrap();
        assert!(built.warnings.contains(&"A stretch kept free of tabs is on a shape this step no longer cuts, or past the end of its outline: set it again.".to_string()));
        let built = build(&tabs_put(&[9.0], &[]), "j", Part::Pocket).unwrap();
        assert!(built.warnings.contains(&"A placed tab is on a shape this step no longer cuts, or past the end of its outline: place it again.".to_string()));

        // A small square too short for tabs, with one put on it.
        let mut p = tabs_put(&[0.5], &[]);
        p.design.as_mut().unwrap().regions[0].outer = vec![[5.0, 5.0], [9.0, 5.0], [9.0, 9.0], [5.0, 9.0]];
        let built = build(&p, "j", Part::Pocket).unwrap();
        assert_eq!(built.tabs.len(), 1);
        assert!(built.warnings.contains(&"A part is held by one tab only.".to_string()), "{:?}", built.warnings);
        assert!(built.notes.iter().any(|n| n.starts_with("1 tab 4 mm wide") && n.contains(" is left across the cut. Cut it and trim")), "{:?}", built.notes);
        let made = preview(&p, "j", Part::Pocket).unwrap();
        assert!(made.checks.is_empty(), "{:?}", made.checks);
    }

    /// A stretch kept free has no tab: the tool goes through the board all
    /// along it. If this fails, a tab is left where the user asked for none.
    #[test]
    fn a_stretch_kept_free_is_cut_through_all_along() {
        let r = 3.175 / 2.0;
        let before = build(&tabs_put(&[], &[]), "j", Part::Pocket).unwrap();
        // Of the whole outline but the top edge, from (35, 25) round to (5, 25).
        let built = build(&tabs_put(&[], &[(3.0, 2.0)]), "j", Part::Pocket).unwrap();
        let thickness = 6.0;
        for k in 0..=60 {
            for q in [[5.0 + k as f64 * 0.5, 5.0 - r], [5.0 - r, 5.0 + k as f64 / 3.0], [35.0 + r, 5.0 + k as f64 / 3.0]] {
                assert!(deepest_at(&built, q) < -thickness, "{q:?}");
            }
        }
        // The tabs that were there stand on the top edge, or go.
        assert!(built.tabs.iter().all(|t| t.at[1] > 25.0), "{:?}", built.tabs);
        assert!(!built.tabs.is_empty() && built.tabs.len() <= before.tabs.len());
    }

    /// Put by hand, the tabs are those placed and no others, and a stretch
    /// kept free is not used; worked out, a place put by hand is not used,
    /// and the file is as with nothing placed. Both lists are kept in the
    /// project either way. If this fails, three placed come out as five, as
    /// the owner found, or switching the way loses what was set.
    #[test]
    fn by_hand_three_placed_are_three_and_evenly_the_placed_are_not_used() {
        let mut p = tabs_put(&[0.5, 1.5, 2.5], &[(0.0, 0.0)]);
        let built = build(&p, "j", Part::Pocket).unwrap();
        assert_eq!(built.tabs.len(), 3, "{:?}", built.tabs);
        assert!(built.tabs.iter().all(|t| t.placed));
        assert_eq!(tabs_said(&built), 3);
        assert!(!built.warnings.iter().any(|w| w.contains("kept free")), "{:?}", built.warnings);
        // Evenly: as with nothing placed, the whole outline kept free.
        if let Task::Contour { tabs_by, .. } = &mut p.steps[0].task {
            *tabs_by = TabsBy::Spacing;
        }
        let even = build(&p, "j", Part::Pocket).unwrap();
        let free_only = build(&tabs_put(&[], &[(0.0, 0.0)]), "j", Part::Pocket).unwrap();
        assert_eq!(even.gcode, free_only.gcode);
        assert!(even.tabs.is_empty());
        // Evenly with nothing kept free: the file of a contour with nothing placed.
        if let Task::Contour { tabs_free, .. } = &mut p.steps[0].task {
            tabs_free.clear();
        }
        let plain = build(&tabbed_through(Side::Outside), "j", Part::Pocket).unwrap();
        assert_eq!(build(&p, "j", Part::Pocket).unwrap().gcode, plain.gcode);
        if let Task::Contour { tabs_at, .. } = &p.steps[0].task {
            assert_eq!(tabs_at.len(), 3);
        }
        // The inserts likewise: two placed on the first, by hand, and the
        // second has none.
        let p = inserts_with_tabs(project(), &[(0, 0.5), (0, 2.5)], &[(0, 0.0, 0.0)]);
        let built = build(&p, "j", Part::Plug).unwrap();
        assert_eq!(built.tabs.len(), 2, "{:?}", built.tabs);
        assert!(built.tabs.iter().all(|t| t.placed));
    }

    /// The tabs a 30 mm square gets evenly, each put by hand at the nearest
    /// point of its outline, as the page's "Start from the even ones" puts
    /// them, stand where they stood, or for one on the arc the track goes
    /// round a corner with, no further than to the middle of that arc: the
    /// corner it is put on. If this fails, a tab taken from the even ones
    /// jumps to the far end of a corner's arc when it is put by hand.
    #[test]
    fn the_even_tabs_put_by_hand_stay_where_they_were() {
        let square: Vec<Point> = vec![[10.0, 10.0], [40.0, 10.0], [40.0, 40.0], [10.0, 40.0]];
        let mut p = tabs_put(&[], &[]);
        p.design.as_mut().unwrap().regions[0].outer = square.clone();
        p.setup.tab_spacing = 6.0;
        let r = 3.175 / 2.0;
        let even = build(&p, "j", Part::Pocket).unwrap();
        // One stands on a corner's arc, beyond the square both ways.
        let off = |v: f64| !(10.0..=40.0).contains(&v);
        assert!(even.tabs.iter().any(|t| off(t.at[0]) && off(t.at[1])), "{:?}", even.tabs);
        // Each at the nearest point of the outline, as an edge and a
        // fraction along it.
        let place = |q: Point| {
            let mut best = (0.0, f64::INFINITY);
            for i in 0..4 {
                let (a, b) = (square[i], square[(i + 1) % 4]);
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let t = (((q[0] - a[0]) * dx + (q[1] - a[1]) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
                let d = distance(q, [a[0] + dx * t, a[1] + dy * t]);
                if d < best.1 {
                    best = ((i as f64 + t) % 4.0, d);
                }
            }
            best.0
        };
        let places: Vec<f64> = even.tabs.iter().map(|t| place(t.at)).collect();
        assert!(places.contains(&2.0), "{places:?}");
        let mut hand = p.clone();
        if let Task::Contour { tabs_by, tabs_at, .. } = &mut hand.steps[0].task {
            *tabs_by = TabsBy::Hand;
            *tabs_at = places.iter().map(|&at| crate::project::TabAt { shape: 0, ring: 0, at }).collect();
        }
        let by_hand = build(&hand, "j", Part::Pocket).unwrap();
        assert_eq!(by_hand.tabs.len(), even.tabs.len(), "{:?}", by_hand.tabs);
        let half_arc = r * std::f64::consts::FRAC_PI_4;
        for t in &even.tabs {
            let moved = by_hand.tabs.iter().map(|h| distance(h.at, t.at)).fold(f64::INFINITY, f64::min);
            assert!(moved <= half_arc + 0.01, "{:?} moved {moved}", t.at);
        }
        // The one put on the corner stands in the middle of its arc.
        let middle = [40.0 + r / 2f64.sqrt(), 40.0 + r / 2f64.sqrt()];
        assert!(by_hand.tabs.iter().any(|h| distance(h.at, middle) < 0.01), "{:?}", by_hand.tabs);
    }

    /// Put by hand with none placed, nothing holds what a cut right through
    /// frees, and the build says so: once where none is placed at all, by
    /// outline where some have none. If this fails, a part comes loose with
    /// no word, or is said to be too short for tabs.
    #[test]
    fn by_hand_with_none_placed_the_build_warns() {
        let mut p = tabs_put(&[], &[]);
        if let Task::Contour { tabs_by, .. } = &mut p.steps[0].task {
            *tabs_by = TabsBy::Hand;
        }
        let built = build(&p, "j", Part::Pocket).unwrap();
        assert!(built.tabs.is_empty());
        assert!(
            built.warnings.contains(&"No tabs are placed: nothing holds what the cut frees.".to_string()),
            "{:?}",
            built.warnings
        );
        assert!(!built.warnings.iter().any(|w| w.contains("too short") || w.contains("outline has")), "{:?}", built.warnings);
        assert!(!built.notes.iter().any(|n| n.contains("mm wide")), "{:?}", built.notes);
        assert!(built.before.iter().any(|b| b.starts_with("Hold what the cut frees down with tape")), "{:?}", built.before);
        // Not cut through: a groove needs no word.
        if let Task::Contour { depth, .. } = &mut p.steps[0].task {
            *depth = Some(3.0);
        }
        let built = build(&p, "j", Part::Pocket).unwrap();
        assert!(!built.warnings.iter().any(|w| w.contains("tab")), "{:?}", built.warnings);
        // The inserts: one of two has a tab placed.
        let mut p = inserts_with_tabs(project(), &[(0, 0.5)], &[]);
        let built = build(&p, "j", Part::Plug).unwrap();
        assert!(
            built.warnings.contains(&"An outline has no tab placed on it: nothing holds what it frees.".to_string()),
            "{:?}",
            built.warnings
        );
        assert!(
            built.before.contains(&"Hold it down with tape: 1 of the 2 inserts are left without tabs and will come loose on the last pass.".to_string()),
            "{:?}",
            built.before
        );
        // None on either.
        if let Task::Flat { tabs_at, .. } = &mut p.steps[0].task {
            tabs_at.clear();
        }
        let built = build(&p, "j", Part::Plug).unwrap();
        assert!(built.warnings.contains(&"No tabs are placed: nothing holds what the cut frees.".to_string()), "{:?}", built.warnings);
    }

    /// A place is the same spot of the same edge of the shape's stored
    /// outline wherever the shape is moved, however it is scaled, and as
    /// the drawing is mirrored. If this fails, a tab moves off its spot
    /// when its shape is moved, or a mirrored drawing has it on the far side.
    #[test]
    fn a_placed_tab_follows_its_shape_moved_scaled_and_mirrored() {
        let r = 3.175 / 2.0;
        let placed_at = |p: &Project| -> Point {
            let built = build(p, "j", Part::Pocket).unwrap();
            let placed: Vec<Point> = built.tabs.iter().filter(|t| t.placed).map(|t| t.at).collect();
            assert_eq!(placed.len(), 1, "{:?} {:?}", built.tabs, built.warnings);
            placed[0]
        };
        let mut p = tabs_put(&[0.25], &[]);
        assert!(distance(placed_at(&p), [12.5, 5.0 - r]) < 0.01);
        // Moved and stretched: a quarter of the way along the first edge still.
        p.design.as_mut().unwrap().regions[0].outer = vec![[10.0, 8.0], [50.0, 8.0], [50.0, 30.0], [10.0, 30.0]];
        assert!(distance(placed_at(&p), [20.0, 8.0 - r]) < 0.01);
        // Scaled with the drawing.
        p.design.as_mut().unwrap().scale = 0.5;
        assert!(distance(placed_at(&p), [10.0, 4.0 - r]) < 0.01);
        // Mirrored: the drawing turned over left to right before it is scaled.
        let d = p.design.as_mut().unwrap();
        d.scale = 1.0;
        d.mirror = true;
        assert!(distance(placed_at(&p), [60.0 - 20.0, 8.0 - r]) < 0.01);
        // The fourth edge, from (10, 30) down to (10, 8), a quarter of the way.
        if let Task::Contour { tabs_at, .. } = &mut p.steps[0].task {
            tabs_at[0].at = 3.25;
        }
        assert!(distance(placed_at(&p), [50.0 + r, 30.0 - 5.5]) < 0.01);
    }

    /// The inserts of a flat inlay take their placed tabs on their own
    /// board, mirrored where they are cut to go in face down, and the page
    /// is told them where they sit on the stock. If this fails, an
    /// insert cut mirrored has its tab on the wrong side.
    #[test]
    fn an_inserts_placed_tab_is_where_it_was_put_also_cut_mirrored() {
        for (mut p, radius) in [(project(), 3.175 / 2.0), (short_and_long(), 2.25)] {
            if let Task::Flat {
                tabs, tabs_by, tabs_at, ..
            } = &mut p.steps[0].task
            {
                *tabs = true;
                *tabs_by = TabsBy::Hand;
                *tabs_at = vec![crate::project::TabAt { shape: 0, ring: 0, at: 0.5 }];
            }
            let built = build(&p, "j", Part::Plug).unwrap();
            // The insert is the drawing less half the allowance, 0.05.
            let centre = [20.0, 5.05 - radius];
            let placed: Vec<&TabLeft> = built.tabs.iter().filter(|t| t.placed).collect();
            assert_eq!(placed.len(), 1, "{radius}: {:?}", built.tabs);
            assert!(distance(placed[0].at, centre) < 0.01, "{radius}: {:?}", placed[0].at);
            assert!(built.tabs.iter().all(|t| t.outline.len() > 3));
            // On the insert board, the tool goes over it there.
            let on_board = match (built.frame, built.origin) {
                (Some(frame), None) => [frame.mirror_x - centre[0], centre[1] - frame.offset_y],
                (None, Some(origin)) => [centre[0] - origin[0], centre[1] - origin[1]],
                other => panic!("{other:?}"),
            };
            let top = deepest_at(&built, on_board);
            assert!(top > -built.stock.thickness + 0.1, "{radius}: {top}");
            assert!(deepest_at(&built, [on_board[0] + 8.0, on_board[1]]) < -built.stock.thickness);
            assert_eq!(radius == 2.25, built.frame.is_some());
        }
    }

    #[test]
    fn a_contour_simulated_alone_says_what_it_cuts_free() {
        let mut p = tabbed_through(Side::Outside);
        assert_eq!(preview(&p, "j", Part::Pocket).unwrap().checks, Vec::<String>::new());
        if let Task::Contour { tabs, .. } = &mut p.steps[0].task {
            *tabs = false;
        }
        let alone = preview(&p, "j", Part::Pocket).unwrap();
        assert_eq!(
            alone.checks,
            ["One piece is cut free, about 30 by 20 mm, with its middle at X 20 Y 15 mm: it is loose once cut and can be thrown by the tool."]
        );
        assert_eq!(alone.problems, []);
        // Said by the simulation, not among what the file says of itself,
        // which still says to hold it down.
        let built = &alone.built;
        assert!(!built.warnings.iter().chain(&built.notes).any(|w| w.contains("cut free, ")));
        assert_eq!(
            tape(&p).as_deref(),
            Some("Hold what the cut frees down with tape: without tabs it comes loose on the last pass and can be thrown by the tool.")
        );
    }

    #[test]
    fn a_tab_holds_what_runs_beside_it_and_not_what_touches_its_end() {
        let across = vec![vec![[20.0, -1.0], [20.0, 21.0]]];
        let tab =
            |from: f64| -> Vec<Point> { (0..=8).map(|k| [20.0, from + 0.5 * k as f64]).collect() };
        // A slot right across the board leaves two pieces: one comes loose.
        assert_eq!(freed((40.0, 20.0), &[], &across, 1.0, &[]), 1);
        // A tab across it holds them together.
        assert_eq!(freed((40.0, 20.0), &[], &across, 1.0, &[tab(8.0)]), 0);
        // One that only just reaches the board does not.
        assert_eq!(freed((40.0, 20.0), &[], &across, 1.0, &[tab(19.5)]), 1);
        // Nor does a slot that does not cross the board free anything.
        assert_eq!(
            freed(
                (40.0, 20.0),
                &[],
                &[vec![[20.0, 5.0], [20.0, 15.0]]],
                1.0,
                &[]
            ),
            0
        );
    }

    #[test]
    fn tabs_on_two_different_parts_each_hold_their_own_part() {
        let square = |x: f64| vec![[x, 10.0], [x + 10.0, 10.0], [x + 10.0, 20.0], [x, 20.0]];
        let rings = [square(5.0), square(30.0)];
        // A tab along the left side of a square, across the cut that is there.
        let tab = |x: f64| -> Vec<Point> { (0..=8).map(|k| [x, 13.0 + 0.5 * k as f64]).collect() };
        let freed_with = |tabs: &[Vec<Point>]| freed((50.0, 30.0), &rings, &[], 1.0, tabs);
        assert_eq!(freed_with(&[]), 2);
        assert_eq!(freed_with(&[tab(5.0)]), 1);
        assert_eq!(freed_with(&[tab(30.0)]), 1);
        assert_eq!(freed_with(&[tab(5.0), tab(30.0)]), 0);
    }

    #[test]
    fn a_line_cut_through_the_stock_says_what_it_closes_round() {
        let slot = |points: Vec<[f64; 2]>| {
            with_line(
                op_project(Task::Contour {
                    tabs_at: Vec::new(),
                    tabs_free: Vec::new(),
                    tabs_by: Default::default(),
                    side: Side::On,
                    depth: None,
                    start_depth: 0.0,
                    tabs: false,
                    tool_id: Some("t-endmill".into()),
                }),
                points,
                &[5],
            )
        };
        let one = "Hold what the cut frees down with tape: one piece is cut round without a tab and will come loose on the last pass.";
        // Round a square and on across its first side: the square comes loose.
        let crossing = slot(vec![
            [10.0, 10.0],
            [30.0, 10.0],
            [30.0, 22.0],
            [18.0, 22.0],
            [18.0, 6.0],
        ]);
        let built = build(&crossing, "j", Part::Pocket).unwrap();
        assert!(cuts(&built).iter().any(|q| q[2] <= -built.stock.thickness));
        assert_eq!(tape(&crossing).as_deref(), Some(one));
        // So does the stock on either side of a slot right across it.
        assert_eq!(
            tape(&slot(vec![[-2.0, 15.0], [62.0, 15.0]])).as_deref(),
            Some(one)
        );
        // Left open, the line frees nothing.
        assert_eq!(
            tape(&slot(vec![
                [10.0, 10.0],
                [30.0, 10.0],
                [30.0, 22.0],
                [18.0, 22.0]
            ])),
            None
        );
    }

    #[test]
    fn a_contour_says_what_it_cannot_reach_of_the_outlines() {
        let contour = |side: Side| {
            op_project(Task::Contour {
                tabs_at: Vec::new(),
                tabs_free: Vec::new(),
                tabs_by: Default::default(),
                side,
                depth: Some(3.0),
                start_depth: 0.0,
                tabs: false,
                tool_id: Some("t-endmill".into()),
            })
        };
        // Square corners rounded to the tool are what a contour does: unsaid.
        for side in [Side::Outside, Side::Inside] {
            let built = build(&contour(side), "j", Part::Pocket).unwrap();
            assert_eq!(built.warnings, Vec::<String>::new(), "{side:?}");
            assert!(built.cuttable.is_empty());
        }
        // Outside, a hole the tool cannot enter is left standing, and said.
        let mut p = contour(Side::Outside);
        square_hole(&mut p, 2.0);
        let built = build(&p, "j", Part::Pocket).unwrap();
        assert!(!cuts(&built)
            .iter()
            .any(|q| distance([q[0], q[1]], [20.0, 15.0]) < 2.0));
        assert_eq!(
            built.warnings,
            ["4 mm² is left on the shapes: \"Ø3.175×22 1F Downcut\" rounds their inside corners to a 1.588 mm radius and cannot enter a hole or a gap narrower than 3.175 mm. What is cut is dashed on the drawing."]
        );
        // What is cut is drawn: the rectangle, without its hole.
        assert_eq!(built.cuttable.len(), 1);
        // One it can enter is cut.
        let mut p = contour(Side::Outside);
        square_hole(&mut p, 8.0);
        let built = build(&p, "j", Part::Pocket).unwrap();
        assert_eq!(built.warnings, Vec::<String>::new());
        assert!(cuts(&built)
            .iter()
            .any(|q| distance([q[0], q[1]], [20.0, 15.0]) < 3.0));
        // Inside, a neck narrower than the tool between two squares.
        let mut p = contour(Side::Inside);
        p.design.as_mut().unwrap().regions[0].outer = vec![
            [10.0, 10.0],
            [20.0, 10.0],
            [20.0, 14.0],
            [30.0, 14.0],
            [30.0, 10.0],
            [40.0, 10.0],
            [40.0, 20.0],
            [30.0, 20.0],
            [30.0, 16.0],
            [20.0, 16.0],
            [20.0, 20.0],
            [10.0, 20.0],
        ];
        let built = build(&p, "j", Part::Pocket).unwrap();
        assert!(!cuts(&built).iter().any(|q| q[0] > 21.0 && q[0] < 29.0));
        assert_eq!(built.warnings.len(), 1, "{:?}", built.warnings);
        assert!(
            built.warnings[0].contains(" mm² of the shapes is not cut: \"Ø3.175×22 1F Downcut\" rounds inside corners to a 1.588 mm radius and cannot enter anything narrower than 3.175 mm."),
            "{:?}",
            built.warnings
        );
        assert_eq!(built.cuttable.len(), 2);
    }

    #[test]
    fn the_waste_in_a_loose_insert_s_hole_is_said_to_come_loose() {
        let insert = |hole: bool, with_tabs: bool| {
            let mut p = project();
            if hole {
                square_hole(&mut p, 10.0);
            }
            if let Task::Flat { tabs, .. } = &mut p.steps[0].task {
                *tabs = with_tabs;
            }
            build(&p, "j", Part::Plug).unwrap().before
        };
        let waste = "Hold the waste in the inserts' holes down with tape: one piece is cut round without a tab and will come loose on the last pass.";
        // Held by tabs, the inserts need no tape.
        assert!(!insert(false, true).iter().any(|w| w.contains("tape")));
        let before = insert(true, true);
        assert!(before.iter().any(|w| w == waste), "{before:?}");
        assert_eq!(
            before.iter().filter(|w| w.contains("tape")).count(),
            1,
            "{before:?}"
        );
        // Without tabs, the inserts and the waste in the hole both.
        let before = insert(true, false);
        assert!(before.iter().any(|w| w == waste), "{before:?}");
        assert!(
            before
                .iter()
                .any(|w| w.starts_with("Hold the inserts down with tape")),
            "{before:?}"
        );
        assert!(!insert(false, false)
            .iter()
            .any(|w| w.starts_with("Hold the waste")));
    }

    #[test]
    fn what_may_not_be_cut_as_drawn_is_kept_apart_from_what_the_file_does_as_asked() {
        // A rectangle drilled: that it is no circle is to be checked; how
        // deep the drill goes is only worth knowing.
        let mut p = drill_project(Some(4.0), 0.0);
        p.steps[0].region_ids = vec![0];
        let built = build(&p, "j", Part::Pocket).unwrap();
        assert!(built.warnings.iter().any(|w| w.contains("not a circle")), "{:?}", built.warnings);
        assert!(built.warnings.iter().all(|w| !w.contains("The depth is")), "{:?}", built.warnings);
        assert!(built.notes.iter().any(|w| w.contains("The depth is measured to")), "{:?}", built.notes);
        assert!(built.notes.iter().all(|w| !w.contains("circle")), "{:?}", built.notes);

        // A chamfer asks for its edge to be cut first: something to do.
        let p = op_project(Task::Chamfer {
            start_depth: 0.0,
            side: Side::Outside,
            width: 1.5,
            tip_clearance: DEFAULT_TIP_CLEARANCE,
            tool_id: Some("t-vbit".into()),
        });
        let built = build(&p, "j", Part::Pocket).unwrap();
        assert!(built.before.iter().any(|w| w.starts_with("Run this after the edge has been cut.")), "{:?}", built.before);
        assert!(built.warnings.iter().chain(&built.notes).all(|w| !w.contains("Run this after")));

        // A joined file keeps the two apart too, each said for its step.
        let joined = preview_combined(&p, &["j".to_string()]).unwrap().built;
        assert_eq!(joined.warnings.len(), built.warnings.len());
        assert_eq!(joined.notes.len(), built.notes.len());
        assert!(joined.notes.iter().all(|w| w.contains(": ")));
    }

    #[test]
    fn a_chamfer_bevels_the_edge_to_its_width() {
        let tan = 30f64.to_radians().tan();
        // 1.5 mm is cut from one track; 6 mm is wider than the 60° bit's
        // flank and is cut in layers.
        for (width, side) in [
            (1.5, Side::Outside),
            (1.5, Side::Inside),
            (6.0, Side::Outside),
        ] {
            let mut p = op_project(Task::Chamfer {
                start_depth: 0.0,
                side,
                width,
                tip_clearance: DEFAULT_TIP_CLEARANCE,
                tool_id: Some("t-vbit".into()),
            });
            p.base.thickness = p.base.thickness.max(15.0);
            let shape = if width > 3.0 {
                // Flutes shorter than the tip goes: the layers keep the
                // material off the bit above them, and the simulation agrees.
                // The shape fills the stock, so that beside its edge the
                // material is gone, as a chamfer needs.
                p.tools[1].flute_length = Some(5.0);
                let design = p.design.as_mut().unwrap();
                let whole = vec![[0.0, 0.0], [60.0, 0.0], [60.0, 40.0], [0.0, 40.0]];
                design.regions[0].outer = whole.clone();
                Region::new(whole)
            } else {
                rectangle()
            };
            let preview = preview(&p, "j", Part::Pocket).unwrap();
            assert_eq!(preview.problems, []);
            let layered = preview.built.notes.iter().any(|w| w.contains("layers"));
            assert_eq!(layered, width > 3.0, "{:?}", preview.built.notes);
            let map = &preview.map;
            // The grid's own step, up the slope of the bevel.
            let slack = 0.15 + map.cell / tan;
            let mut checked = 0;
            for iy in 0..map.ny {
                for ix in 0..map.nx {
                    let q = map.centre(ix, iy);
                    // Away from the corners, where the bevels of two edges meet.
                    if !(q[0] > 12.0 && q[0] < 28.0) {
                        continue;
                    }
                    // On the side of the outline where the material stays.
                    if shape.contains(q) != (side == Side::Outside) {
                        continue;
                    }
                    let d = shape.distance_to_boundary(q);
                    let z = map.at(ix, iy) as f64;
                    let ideal = if d < width { -(width - d) / tan } else { 0.0 };
                    assert!(
                        (z - ideal).abs() < slack,
                        "{side:?} {width}: {z} at {d} mm from the edge, wanted {ideal}"
                    );
                    checked += 1;
                }
            }
            assert!(checked > 1000);
        }
    }

    #[test]
    fn a_chamfers_own_file_is_simulated_with_the_edge_already_cut() {
        // A small 90° bit whose flank is 1.54 mm high bevels 2 mm in layers,
        // its tip 2.2 mm deep beside the edge. That is no fault where the
        // material beside the edge is gone, as the file expects.
        for side in [Side::Outside, Side::Inside] {
            let mut p = op_project(Task::Chamfer {
                start_depth: 0.0,
                side,
                width: 2.0,
                tip_clearance: DEFAULT_TIP_CLEARANCE,
                tool_id: Some("t-vbit".into()),
            });
            p.tools[1].diameter = 3.175;
            p.tools[1].tip_angle = Some(90.0);
            p.tools[1].flute_length = Some(1.54);
            let preview = preview(&p, "j", Part::Pocket).unwrap();
            assert!(preview.built.notes.iter().any(|w| w.contains("layers")));
            assert_eq!(preview.problems, [], "{side:?}");
            // The bevel is cut, and the material beyond it is left alone.
            let shape = rectangle();
            let map = &preview.map;
            let mut checked = 0;
            for iy in 0..map.ny {
                for ix in 0..map.nx {
                    let q = map.centre(ix, iy);
                    if !(q[0] > 12.0 && q[0] < 28.0) || shape.contains(q) != (side == Side::Outside)
                    {
                        continue;
                    }
                    let d = shape.distance_to_boundary(q);
                    let ideal = if d < 2.0 { -(2.0 - d) } else { 0.0 };
                    let z = map.at(ix, iy) as f64;
                    assert!(
                        (z - ideal).abs() < 0.2,
                        "{side:?}: {z} at {d}, wanted {ideal}"
                    );
                    checked += 1;
                }
            }
            assert!(checked > 1000);

            // In uncut material the bit's body would run through it, and that is said.
            let built = &preview.built;
            let tools = built
                .program
                .tools
                .iter()
                .map(|t| (t.number, t.tool.clone()))
                .collect();
            let fresh = sim::simulate(
                &built.interpreted,
                &tools,
                built.stock.width,
                built.stock.height,
                built.stock.thickness,
                map.cell,
            );
            assert!(fresh.problems[0].message.contains("only 1.54 mm long"));
        }
    }

    /// A pocket in the rectangle, a contour round it and a chamfer on it.
    #[test]
    fn a_part_with_no_moves_first_between_or_last_leaves_the_tool_in_and_turning() {
        // As a pocket that finds nothing left to clear: no tool, no moves.
        let p = three_ops();
        let full = build(&p, &p.steps[0].id, Part::Pocket).unwrap();
        let mut empty = full.clone();
        empty.program.moves.clear();
        empty.program.tools.clear();
        let parts = [("E1", &empty), ("A", &full), ("E2", &empty), ("B", &full), ("E3", &empty)];
        let joined = join(&p, &parts, 0, "pockets").unwrap().built;
        let gcode = &joined.gcode;
        assert_eq!(gcode.matches("M6 ").count(), 1, "{gcode}");
        assert_eq!(gcode.lines().filter(|l| l.ends_with(" M3")).count(), 1, "{gcode}");
        assert_eq!(gcode.matches("M5").count(), 1, "{gcode}");
        assert_eq!(carvera::lint(gcode), Vec::<String>::new());
        // Every part says where it stands, in order.
        let at: Vec<usize> = parts
            .iter()
            .enumerate()
            .map(|(i, (name, _))| gcode.find(&marker_text(i, name)).unwrap_or_else(|| panic!("{name}: {gcode}")))
            .collect();
        assert!(at.windows(2).all(|w| w[0] < w[1]), "{at:?}");
        // The spindle stops after the last cut, not before the second.
        let stop = gcode.find("M5").unwrap();
        assert!(stop > at[3], "{gcode}");
        // The moves are the two parts' own.
        let cuts = |b: &Built| b.program.moves.iter().filter(|m| matches!(m, Move::Feed { .. })).count();
        assert_eq!(cuts(&joined), 2 * cuts(&full));
    }

    pub(crate) fn three_ops() -> Project {
        let mut p = op_project(Task::Pocket {
            start_depth: 0.0,
            pattern: Pattern::Offset,
            direction: PassDirection::Longer,
            depth: 2.0,
            clearing_tool_ids: vec!["t-endmill".into()],
            rest: false,
        });
        p.base.thickness = 6.0;
        p.steps[0].name = "Recess".into();
        let mut outline = p.steps[0].clone();
        outline.id = "c".into();
        outline.name = "Outline".into();
        outline.region_ids = vec![0, 1];
        outline.task = Task::Contour {
            tabs_at: Vec::new(),
            tabs_free: Vec::new(),
            tabs_by: Default::default(),
            side: Side::Outside,
            depth: None,
            start_depth: 0.0,
            tabs: true,
            tool_id: Some("t-endmill".into()),
        };
        let mut bevel = p.steps[0].clone();
        bevel.id = "v".into();
        bevel.name = "Bevel".into();
        bevel.task = Task::Chamfer {
            start_depth: 0.0,
            side: Side::Inside,
            width: 1.0,
            tip_clearance: DEFAULT_TIP_CLEARANCE,
            tool_id: Some("t-vbit".into()),
        };
        p.steps.push(outline);
        p.steps.push(bevel);
        p
    }

    #[test]
    fn several_steps_go_into_one_file_and_a_shared_tool_stays_in() {
        let p = three_ops();
        let ids = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();

        // Pocket then contour, both with the end mill: one tool, loaded once.
        let two = preview_combined(&p, &ids(&["j", "c"])).unwrap();
        assert_eq!(two.problems, []);
        assert_eq!(two.built.interpreted.tool_changes, [1]);
        assert_eq!(two.built.gcode.matches("M6").count(), 1);
        assert_eq!(two.built.file_name, "Test-board-01-stock.cnc");
        assert_eq!(two.built.stock.through, 0.2);
        assert!(two
            .built
            .notes
            .iter()
            .any(|w| w.starts_with("Outline: ")));
        // The file cuts what the two files cut one after the other.
        let alone: f64 = ["j", "c"]
            .iter()
            .map(|id| build(&p, id, Part::Pocket).unwrap().stats.cutting_length)
            .sum();
        assert!((two.built.stats.cutting_length - alone).abs() < 1e-6);
        let lowest = two.map.z.iter().fold(f32::INFINITY, |a, b| a.min(*b));
        assert!((lowest + 6.2).abs() < 1e-4);

        // The same bit under another id, as a project carries a copy from
        // another tool list beside the list's own, is one tool in the file.
        let mut twice = p.clone();
        let mut copy = twice.tools[0].clone();
        copy.id = "t-endmill-copy".into();
        copy.note = Some("from another list".into());
        twice.tools.push(copy);
        if let Task::Contour { tool_id, .. } = &mut twice.steps[1].task {
            *tool_id = Some("t-endmill-copy".into());
        }
        let one = preview_combined(&twice, &ids(&["j", "c"])).unwrap();
        assert_eq!(one.problems, []);
        assert_eq!(one.built.program.tools.len(), 1);
        // Its line is the first id's, which has the time of both.
        assert_eq!(one.built.stats.per_tool.len(), 1);
        assert_eq!(one.built.stats.per_tool[0].tool_id, "t-endmill");
        assert_eq!(one.built.interpreted.tool_changes, [1]);
        assert_eq!(one.built.gcode.matches("M6").count(), 1);
        assert_eq!(one.built.gcode.matches("flat end mill)").count(), 1);
        assert_eq!(one.built.gcode, two.built.gcode);
        // One that differs in a measure is another tool.
        twice.tools[2].flute_length = Some(30.0);
        let other = preview_combined(&twice, &ids(&["j", "c"])).unwrap();
        assert_eq!(other.built.interpreted.tool_changes, [1, 2]);

        // Numbers kept in the project are the numbers in every file: alone
        // or joined, a tool is called for by its own, and one the project
        // has no number for takes the lowest that is free.
        let mut numbered = p.clone();
        numbered.tool_numbers.insert("t-endmill".into(), 4);
        let alone = build(&numbered, "c", Part::Pocket).unwrap();
        assert_eq!(alone.interpreted.tool_changes, [4]);
        assert_eq!(alone.stats.per_tool[0].number, 4);
        assert!(alone.gcode.contains("M6 T4") && alone.gcode.contains("(T4  "));
        let bevel = build(&numbered, "v", Part::Pocket).unwrap();
        assert_eq!(bevel.interpreted.tool_changes, [1]);
        let all = preview_combined(&numbered, &ids(&["j", "v", "c"])).unwrap();
        assert_eq!(all.problems, []);
        assert_eq!(all.built.interpreted.tool_changes, [4, 1, 4]);
        let listed: Vec<u32> = all.built.program.tools.iter().map(|t| t.number).collect();
        assert_eq!(listed, [1, 4]);
        numbered.tool_numbers.insert("t-vbit".into(), 1);
        numbered.tool_numbers.insert("t-other".into(), 2);
        assert!(numbered.validate().is_ok());
        let both = preview_combined(&numbered, &ids(&["j", "v", "c"])).unwrap();
        assert_eq!(both.built.interpreted.tool_changes, [4, 1, 4]);
        numbered.tool_numbers.insert("t-other".into(), 4);
        assert!(numbered
            .validate()
            .unwrap_err()
            .contains("share the number 4"));

        // With the chamfer between them the end mill is loaded twice, under one number.
        let three = preview_combined(&p, &ids(&["j", "v", "c"])).unwrap();
        assert_eq!(three.problems, []);
        assert_eq!(three.built.interpreted.tool_changes, [1, 2, 1]);
        assert_eq!(three.built.stats.per_tool.len(), 2);

        // One step that cannot be built stops the file, and says which.
        let mut bad = p.clone();
        bad.steps[2].task = Task::Chamfer {
            start_depth: 0.0,
            side: Side::Inside,
            width: 1.0,
            tip_clearance: DEFAULT_TIP_CLEARANCE,
            tool_id: None,
        };
        let reasons = build_combined(&bad, &ids(&["j", "v"]))
            .unwrap_err()
            .join(" | ");
        assert!(reasons.starts_with("Bevel: "), "{reasons}");
        assert!(build_combined(&p, &[]).is_err());
    }

    #[test]
    fn a_file_warns_when_material_above_the_surface_is_faced_after_other_steps() {
        let mut p = three_ops();
        p.steps[2].task = Task::Facing {
            start_depth: 0.0,
            pattern: Pattern::Raster,
            direction: PassDirection::Longer,
            above: 4.0,
            above_auto: false,
            depth: 0.0,
            margin: 3.0,
            margin_auto: false,
            stop: FacingStop::Edge,
            stop_past: 0.0,
            tool_id: Some("t-endmill".into()),
        };
        let ids = vec!["j".to_string(), "v".to_string()];
        let built = build_combined(&p, &ids).unwrap();
        assert!(built.before[0].contains("standing above the surface"));
        // The end mill stays in, and crosses to the facing above that material.
        assert_eq!(built.interpreted.tool_changes, [1]);
        let reversed = build_combined(&p, &["v".to_string(), "j".to_string()]).unwrap();
        assert!(!reversed
            .warnings
            .iter()
            .any(|w| w.contains("standing above")));
    }

    #[test]
    fn a_chamfer_goes_down_in_steps_that_get_shallower() {
        // The row's stepdown is 1 mm; the bevel widens as it deepens, so the
        // steps shrink to keep each pass within a 1 mm groove.
        let p = op_project(Task::Chamfer {
            start_depth: 0.0,
            side: Side::Outside,
            width: 2.5,
            tip_clearance: DEFAULT_TIP_CLEARANCE,
            tool_id: Some("t-vbit".into()),
        });
        let built = build(&p, "j", Part::Pocket).unwrap();
        let mut depths: Vec<f64> = cuts(&built)
            .iter()
            .map(|q| -q[2])
            .filter(|z| *z > 1e-6)
            .collect();
        depths.sort_by(f64::total_cmp);
        depths.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
        let steps: Vec<f64> = std::iter::once(0.0)
            .chain(depths.iter().copied())
            .collect::<Vec<_>>()
            .windows(2)
            .map(|w| w[1] - w[0])
            .collect();
        assert!((steps[0] - 1.0).abs() < 1e-3, "{steps:?}");
        assert!(steps.windows(2).all(|w| w[1] <= w[0] + 1e-3), "{steps:?}");
        assert!(steps.len() > 5, "{steps:?}");
        let deepest = depths.last().unwrap();
        assert!((deepest - 2.7 / 30f64.to_radians().tan()).abs() < 1e-3);
    }

    #[test]
    fn a_corner_rounding_bit_rounds_the_edge_to_its_radius() {
        use crate::tools::fixtures::fillet_bit;
        for side in [Side::Outside, Side::Inside] {
            let mut p = op_project(Task::Chamfer {
                start_depth: 0.0,
                side,
                // Ignored: the bit cuts its own radius.
                width: 0.5,
                tip_clearance: DEFAULT_TIP_CLEARANCE,
                tool_id: Some("t-fillet".into()),
            });
            p.tools.push(fillet_bit());
            let preview = preview(&p, "j", Part::Pocket).unwrap();
            assert_eq!(preview.problems, []);
            assert!(preview
                .built
                .gcode
                .contains("CR=3 SD=6 TD=2 FL=6 - radius mill"));
            let shape = rectangle();
            let map = &preview.map;
            let mut checked = 0;
            for iy in 0..map.ny {
                for ix in 0..map.nx {
                    let q = map.centre(ix, iy);
                    if !(q[0] > 12.0 && q[0] < 28.0) || shape.contains(q) != (side == Side::Outside)
                    {
                        continue;
                    }
                    let d = shape.distance_to_boundary(q);
                    let z = map.at(ix, iy) as f64;
                    // A quarter circle of radius 3 from the wall up to the surface.
                    let ideal = if d < 3.0 {
                        -3.0 + (9.0 - (3.0 - d) * (3.0 - d)).sqrt()
                    } else {
                        0.0
                    };
                    // Steep at the wall, so a cell's width counts for much there.
                    let slack = if d < 0.3 { 0.8 } else { 0.15 };
                    assert!(
                        (z - ideal).abs() < slack,
                        "{side:?}: {z} at {d} mm from the edge, wanted {ideal}"
                    );
                    checked += 1;
                }
            }
            assert!(checked > 1000);
        }
        // An end mill shapes no edges.
        let p = op_project(Task::Chamfer {
            start_depth: 0.0,
            side: Side::Outside,
            width: 1.0,
            tip_clearance: DEFAULT_TIP_CLEARANCE,
            tool_id: Some("t-endmill".into()),
        });
        let reasons = build(&p, "j", Part::Pocket).unwrap_err().join(" | ");
        assert!(
            reasons.contains("is not a V-bit or a corner-rounding bit"),
            "{reasons}"
        );
    }

    #[test]
    fn a_pocket_cut_side_to_side_matches_one_cut_in_rings() {
        let mut p = op_project(Task::Pocket {
            start_depth: 0.0,
            pattern: Pattern::Offset,
            direction: PassDirection::Longer,
            depth: 2.5,
            clearing_tool_ids: vec!["t-endmill".into()],
            rest: false,
        });
        p.steps[0].region_ids = vec![0, 1];
        let rings = preview(&p, "j", Part::Pocket).unwrap();
        if let Task::Pocket { pattern, .. } = &mut p.steps[0].task {
            *pattern = Pattern::Raster;
        }
        let across = preview(&p, "j", Part::Pocket).unwrap();
        assert_eq!(across.problems, []);
        let (worst, share) = compare(&rings.map, &across.map, 0.05);
        assert!(
            share < 0.002,
            "{share} of the cells differ, by up to {worst} mm"
        );
        // Straight passes along X make up most of the cutting.
        let (mut level, mut all) = (0.0, 0.0);
        for s in across
            .built
            .interpreted
            .segments
            .iter()
            .filter(|s| !s.rapid)
        {
            all += s.length();
            if s.from[1] == s.to[1] && s.from[2] == s.to[2] {
                level += s.length();
            }
        }
        assert!(level > 0.5 * all, "{level} of {all} mm");
    }

    #[test]
    fn pocket_passes_run_the_way_that_is_asked_for() {
        // The test rectangle is wider than it is deep, so its longer side is X.
        let pocket = |direction| {
            let p = op_project(Task::Pocket {
                start_depth: 0.0,
                pattern: Pattern::Raster,
                direction,
                depth: 2.5,
                clearing_tool_ids: vec!["t-endmill".into()],
                rest: false,
            });
            let preview = preview(&p, "j", Part::Pocket).unwrap();
            assert_eq!(preview.problems, []);
            // How far the level cuts travel along X only, and along Y only.
            let level = |axis: usize| {
                preview
                    .built
                    .interpreted
                    .segments
                    .iter()
                    .filter(|s| {
                        !s.rapid && s.from[2] == s.to[2] && s.from[1 - axis] == s.to[1 - axis]
                    })
                    .map(|s| (s.to[axis] - s.from[axis]).abs())
                    .sum::<f64>()
            };
            (level(0), level(1), preview.map)
        };
        let (x, y, longer) = pocket(PassDirection::Longer);
        assert!(
            x > 2.0 * y,
            "along the longer side: {x} along X, {y} along Y"
        );
        let (x2, y2, _) = pocket(PassDirection::X);
        assert_eq!((x2, y2), (x, y));
        let (x, y, across) = pocket(PassDirection::Y);
        assert!(y > 2.0 * x, "along Y: {x} along X, {y} along Y");
        // Either way the same material is gone.
        let (worst, share) = compare(&longer, &across, 0.05);
        assert!(
            share < 0.002,
            "{share} of the cells differ, by up to {worst} mm"
        );

        // A file without a direction means the longer side, and one with it keeps it.
        let mut p = op_project(Task::Pocket {
            start_depth: 0.0,
            pattern: Pattern::Raster,
            direction: PassDirection::Y,
            depth: 2.5,
            clearing_tool_ids: vec!["t-endmill".into()],
            rest: false,
        });
        let text = crate::project::project_to_file_json(&p);
        assert!(text.contains("\"direction\": \"y\""));
        assert_eq!(crate::project::project_from_file_json(&text).unwrap(), p);
        if let Task::Pocket { direction, .. } = &mut p.steps[0].task {
            *direction = PassDirection::Longer;
        }
        assert!(!crate::project::project_to_file_json(&p).contains("direction"));
    }

    #[test]
    fn a_chamfers_tip_clearance_moves_the_bit_and_not_the_bevel() {
        // A 60 degree V-bit with a pointed tip: its axis runs the clearance
        // from the edge, with the tip (width + clearance) / tan 30 deep.
        let tan = 30f64.to_radians().tan();
        let chamfer = |tip_clearance: f64| {
            let p = op_project(Task::Chamfer {
                start_depth: 0.0,
                side: Side::Outside,
                width: 1.5,
                tip_clearance,
                tool_id: Some("t-vbit".into()),
            });
            let preview = preview(&p, "j", Part::Pocket).unwrap();
            assert_eq!(preview.problems, []);
            let deepest = preview
                .built
                .interpreted
                .segments
                .iter()
                .map(|s| s.to[2])
                .fold(0.0, f64::min);
            assert!(
                (deepest + (1.5 + tip_clearance) / tan).abs() < 1e-3,
                "clearance {tip_clearance}: tip at {deepest}"
            );
            (p, preview.map)
        };
        let (p, usual) = chamfer(DEFAULT_TIP_CLEARANCE);
        let (wide, far) = chamfer(1.0);
        // The bevel on the material that stays is the same.
        let shape = rectangle();
        for iy in 0..usual.ny {
            for ix in 0..usual.nx {
                let q = usual.centre(ix, iy);
                if shape.contains(q) {
                    let (a, b) = (usual.at(ix, iy), far.at(ix, iy));
                    assert!((a - b).abs() < 0.1, "{a} and {b} at {q:?}");
                }
            }
        }
        // The usual clearance is not written to a file, another is, and a
        // file without one means the usual.
        let text = crate::project::project_to_file_json(&p);
        assert!(!text.contains("tipClearance"));
        assert_eq!(crate::project::project_from_file_json(&text).unwrap(), p);
        let text = crate::project::project_to_file_json(&wide);
        assert!(text.contains("\"tipClearance\": 1.0"), "{text}");
        assert_eq!(crate::project::project_from_file_json(&text).unwrap(), wide);
    }

    #[test]
    fn facing_passes_run_the_way_that_is_asked_for() {
        // The test board is wider than it is deep, so the longer side is X.
        let facing = |direction| {
            let mut p = op_project(Task::Facing {
                start_depth: 0.0,
                pattern: Pattern::Raster,
                direction,
                above: 0.0,
                above_auto: false,
                depth: 0.5,
                margin: 0.0,
                margin_auto: false,
                stop: FacingStop::Edge,
                stop_past: 0.0,
                tool_id: Some("t-endmill".into()),
            });
            p.steps[0].region_ids = vec![];
            let preview = preview(&p, "j", Part::Pocket).unwrap();
            assert_eq!(preview.problems, []);
            for z in &preview.map.z {
                assert!((*z + 0.5).abs() < 1e-4, "left at {z}");
            }
            // How far the level cuts travel along X, and along Y.
            let level = |axis: usize| {
                preview
                    .built
                    .interpreted
                    .segments
                    .iter()
                    .filter(|s| !s.rapid && s.from[2] == s.to[2])
                    .map(|s| (s.to[axis] - s.from[axis]).abs())
                    .sum::<f64>()
            };
            (level(0), level(1))
        };
        let (x, y) = facing(PassDirection::Longer);
        assert!(
            x > 5.0 * y,
            "along the longer side: {x} along X, {y} along Y"
        );
        assert_eq!(facing(PassDirection::X), (x, y));
        let (x, y) = facing(PassDirection::Y);
        assert!(y > 5.0 * x, "along Y: {x} along X, {y} along Y");

        // A file without a direction means the longer side, and one with it keeps it.
        let mut p = op_project(Task::Facing {
            start_depth: 0.0,
            pattern: Pattern::Raster,
            direction: PassDirection::Y,
            above: 0.0,
            above_auto: false,
            depth: 0.5,
            margin: 0.0,
            margin_auto: false,
            stop: FacingStop::Edge,
            stop_past: 0.0,
            tool_id: Some("t-endmill".into()),
        });
        let text = crate::project::project_to_file_json(&p);
        assert!(text.contains("\"direction\": \"y\""));
        assert_eq!(crate::project::project_from_file_json(&text).unwrap(), p);
        if let Task::Facing { direction, .. } = &mut p.steps[0].task {
            *direction = PassDirection::Longer;
        }
        assert!(!crate::project::project_to_file_json(&p).contains("direction"));
    }

    #[test]
    fn facing_goes_side_to_side_unless_rings_are_asked_for() {
        let facing = |pattern| {
            let mut p = op_project(Task::Facing {
                start_depth: 0.0,
                pattern,
                direction: PassDirection::Longer,
                above: 0.0,
                above_auto: false,
                depth: 0.5,
                margin: 0.0,
                margin_auto: false,
                stop: FacingStop::Edge,
                stop_past: 0.0,
                tool_id: Some("t-endmill".into()),
            });
            p.steps[0].region_ids = vec![];
            preview(&p, "j", Part::Pocket).unwrap()
        };
        let across = facing(Pattern::Raster);
        let rings = facing(Pattern::Offset);
        for preview in [&across, &rings] {
            assert_eq!(preview.problems, []);
            for z in &preview.map.z {
                assert!((*z + 0.5).abs() < 1e-4, "left at {z}");
            }
        }
        // Side to side: the passes run along X, the stock's longer side, and
        // the tool goes down once.
        let cuts = &across.built.interpreted.segments;
        let along_y: f64 = cuts
            .iter()
            .filter(|s| !s.rapid && s.from[0] == s.to[0] && s.from[2] == s.to[2])
            .map(|s| s.length())
            .sum();
        let along_x: f64 = cuts
            .iter()
            .filter(|s| !s.rapid && s.from[1] == s.to[1] && s.from[2] == s.to[2])
            .map(|s| s.length())
            .sum();
        assert!(
            along_x > 20.0 * along_y,
            "{along_x} mm along X, {along_y} along Y"
        );
        // It comes down from above the surface once.
        let entries = cuts
            .iter()
            .filter(|s| !s.rapid && s.from[2] > 0.0 && s.to[2] < s.from[2])
            .count();
        assert_eq!(entries, 1);
    }

    /// A facing of the test rectangle with a 2 mm margin, 0.5 mm deep, its
    /// tool stopping as asked.
    fn stopping(stop: FacingStop, stop_past: f64, pattern: Pattern, above: f64) -> Project {
        op_project(Task::Facing {
            start_depth: 0.0,
            pattern,
            direction: PassDirection::Longer,
            above,
            above_auto: false,
            depth: 0.5,
            margin: 2.0,
            margin_auto: false,
            stop,
            stop_past,
            tool_id: Some("t-endmill".into()),
        })
    }

    /// The lowest and highest X and Y the tool's centre cuts at.
    fn centre_extent(built: &Built) -> [f64; 4] {
        let mut e = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
        for q in cuts(built) {
            e = [e[0].min(q[0]), e[1].min(q[1]), e[2].max(q[0]), e[3].max(q[1])];
        }
        e
    }

    fn near_rect(got: [f64; 4], wanted: [f64; 4]) -> bool {
        got.iter().zip(wanted).all(|(g, w)| (g - w).abs() < 0.02)
    }

    #[test]
    fn a_facings_tool_stops_inside_the_area_on_its_edge_or_past_it() {
        // The area is 3..37 by 3..27; the end mill's radius is 1.5875.
        let r = 3.175 / 2.0;
        for pattern in [Pattern::Raster, Pattern::Offset] {
            let built = |stop, past| build(&stopping(stop, past, pattern, 0.0), "j", Part::Pocket).unwrap();
            let edge = built(FacingStop::Edge, 0.0);
            let e = centre_extent(&edge);
            assert!(near_rect(e, [3.0, 3.0, 37.0, 27.0]), "{pattern:?} on the edge: {e:?}");
            assert!(edge.notes.iter().any(|n| n == "The tool's centre goes to the edge of the area, so it cuts up to 1.588 mm beyond it."));

            let inside = built(FacingStop::Inside, 0.0);
            let e = centre_extent(&inside);
            assert!(near_rect(e, [3.0 + r, 3.0 + r, 37.0 - r, 27.0 - r]), "{pattern:?} inside: {e:?}");
            assert!(inside.notes.iter().any(|n| n == "The tool stays inside the area: nothing beyond it is cut, and its corners are left round to 1.588 mm."));
            assert!(!inside.notes.iter().any(|n| n.contains("beyond it.")), "{:?}", inside.notes);
            // How far past the edge is only used past it.
            assert_eq!(built(FacingStop::Inside, 4.0).gcode, inside.gcode);
            assert_eq!(built(FacingStop::Edge, 4.0).gcode, edge.gcode);

            let past = built(FacingStop::Past, 1.5);
            let e = centre_extent(&past);
            assert!(near_rect(e, [1.5, 1.5, 38.5, 28.5]), "{pattern:?} past: {e:?}");
            assert!(past.notes.iter().any(|n| n == "The tool's centre goes 1.5 mm past the edge of the area, so it cuts up to 3.088 mm beyond it."));
            for b in [&edge, &inside, &past] {
                assert!(b.before.iter().all(|line| !line.contains("clamps")), "{:?}", b.before);
            }
        }
        // In the floor of another, the material above is taken as gone as far as
        // the tool reaches, wherever it stops: the simulation finds the floor flat.
        for (stop, past) in [(FacingStop::Inside, 0.0), (FacingStop::Edge, 0.0), (FacingStop::Past, 1.0)] {
            let mut p = stopping(stop, past, Pattern::Offset, 0.0);
            if let Task::Facing { start_depth, .. } = &mut p.steps[0].task {
                *start_depth = 0.25;
            }
            let preview = preview(&p, "j", Part::Pocket).unwrap();
            assert_eq!(preview.problems, [], "{stop:?}");
            let low = preview.map.sample(20.0, 15.0).unwrap() as f64;
            assert!((low + 0.5).abs() < 1e-3, "{stop:?} left at {low}");
        }
    }

    #[test]
    fn a_facing_of_the_whole_stock_says_how_far_its_tool_runs_out() {
        let r = 3.175 / 2.0;
        let whole = |stop, past| {
            let mut p = stopping(stop, past, Pattern::Raster, 0.0);
            p.steps[0].region_ids = vec![];
            preview(&p, "j", Part::Pocket).unwrap()
        };
        let edge = whole(FacingStop::Edge, 0.0);
        assert!(edge.built.before.iter().any(|l| l.contains("the tool runs 1.588 mm out over every edge")));
        let past = whole(FacingStop::Past, 2.0);
        assert!(near_rect(centre_extent(&past.built), [-2.0, -2.0, 62.0, 42.0]));
        assert!(past.built.before.iter().any(|l| l.contains("the tool runs 3.588 mm out over every edge")));
        // Inside, the tool stays on the stock: no clamp is in its way, and
        // only the stock's corners are left.
        let inside = whole(FacingStop::Inside, 0.0);
        assert!(near_rect(centre_extent(&inside.built), [r, r, 60.0 - r, 40.0 - r]));
        assert!(inside.built.before.iter().all(|l| !l.contains("clamps")), "{:?}", inside.built.before);
        assert!(inside.built.notes.iter().any(|n| n == "The tool stays on the stock: it leaves the stock's corners uncut, round to 1.588 mm."));
        let at = |x: f64, y: f64| inside.map.sample(x, y).unwrap() as f64;
        assert!(at(0.2, 0.2).abs() < 1e-4, "the corner is cut: {}", at(0.2, 0.2));
        for (x, y) in [(30.0, 0.2), (0.2, 20.0), (30.0, 20.0), (59.8, 39.8 - r)] {
            assert!((at(x, y) + 0.5).abs() < 1e-3, "left at {} at {x}, {y}", at(x, y));
        }
        for p in [&edge, &inside, &past] {
            assert_eq!(p.problems, []);
        }
    }

    #[test]
    fn a_facing_inside_an_area_its_tool_does_not_fit_in_is_refused() {
        // The rectangle alone, 30 by 20 mm, and a 22 mm end mill.
        let mut p = stopping(FacingStop::Inside, 0.0, Pattern::Raster, 0.0);
        if let Task::Facing { margin, .. } = &mut p.steps[0].task {
            *margin = 0.0;
        }
        let tool = p.tools.iter_mut().find(|t| t.id == "t-endmill").unwrap();
        tool.diameter = 22.0;
        let refused = build(&p, "j", Part::Pocket).unwrap_err().join(" | ");
        assert!(
            refused.contains("(22 mm) is too wide to stay inside the area, 30 by 20 mm. Let the tool stop on the edge, or choose a smaller end mill."),
            "{refused}"
        );
        // On the edge it cuts.
        if let Task::Facing { stop, .. } = &mut p.steps[0].task {
            *stop = FacingStop::Edge;
        }
        assert!(build(&p, "j", Part::Pocket).is_ok());
    }

    #[test]
    fn a_facing_inside_an_area_as_wide_as_its_tool_cuts_one_pass_down_the_middle() {
        // The rectangle alone, 30 by 20 mm, and a 20 mm end mill.
        let mut p = stopping(FacingStop::Inside, 0.0, Pattern::Raster, 0.0);
        if let Task::Facing { margin, .. } = &mut p.steps[0].task {
            *margin = 0.0;
        }
        p.tools.iter_mut().find(|t| t.id == "t-endmill").unwrap().diameter = 20.0;
        let preview = preview(&p, "j", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        // Its centre along the middle, 15 to 25 in X at Y 15: its edge on the area's.
        let e = centre_extent(&preview.built);
        assert!(near_rect(e, [15.0, 15.0, 25.0, 15.0]), "{e:?}");
        assert!(preview.built.notes.iter().any(|n| n.contains("stays inside the area")));
        // A hair wider than the area is still refused.
        p.tools.iter_mut().find(|t| t.id == "t-endmill").unwrap().diameter = 20.01;
        let refused = build(&p, "j", Part::Pocket).unwrap_err().join(" | ");
        assert!(refused.contains("(20.01 mm) is too wide to stay inside the area, 30 by 20 mm"), "{refused}");
    }

    /// What a facing cuts of its area: all of it on the edge and past it,
    /// all but the corners inside it. The simulation finds no problem in any,
    /// with shapes or of the whole stock.
    #[test]
    fn what_a_facing_cuts_of_its_area_is_true_for_each_stop() {
        let r = 3.175 / 2.0;
        let corners = (4.0 - std::f64::consts::PI) * r * r;
        for whole in [false, true] {
            // The area: 3..37 by 3..27 with shapes, the 60 by 40 stock without.
            let area = if whole { 60.0 * 40.0 } else { 34.0 * 24.0 };
            for (stop, past, cut) in [
                (FacingStop::Edge, 0.0, area),
                (FacingStop::Past, 2.0, area),
                (FacingStop::Inside, 0.0, area - corners),
            ] {
                for pattern in [Pattern::Raster, Pattern::Offset] {
                    let mut p = stopping(stop, past, pattern, 0.0);
                    if whole {
                        p.steps[0].region_ids = vec![];
                    }
                    let preview = preview(&p, "j", Part::Pocket).unwrap();
                    assert_eq!(preview.problems, [], "{stop:?} {pattern:?} whole {whole}");
                    let got: f64 = preview.built.pocket.iter().map(|q| q.area()).sum();
                    assert!((got - cut).abs() < 0.05, "{stop:?} whole {whole}: {got} for {cut}");
                    // Everything said to be cut is cut to the depth.
                    for (x, y) in [(3.2, 15.0), (20.0, 15.0)] {
                        let z = preview.map.sample(x, y).unwrap() as f64;
                        assert!((z + 0.5).abs() < 1e-3, "{stop:?} whole {whole} at {x}, {y}: {z}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_facing_inside_over_material_standing_above_says_what_it_leaves() {
        let built = build(&stopping(FacingStop::Inside, 0.0, Pattern::Raster, 3.0), "j", Part::Pocket).unwrap();
        assert!(built.notes.iter().any(|n| n == "The material standing above the surface is left in the corners of the area, and wherever it reaches beyond the area."), "{:?}", built.notes);
        for stop in [FacingStop::Edge, FacingStop::Past] {
            let built = build(&stopping(stop, 1.0, Pattern::Raster, 3.0), "j", Part::Pocket).unwrap();
            assert!(!built.notes.iter().any(|n| n.contains("is left in the corners")));
        }
        // The rectangle the list and the timeline read grows with the tool
        // past the edge, and is the area otherwise.
        let rect = |stop, past| facing_start(&stopping(stop, past, Pattern::Raster, 3.0), "j").unwrap().0;
        assert_eq!(rect(FacingStop::Edge, 0.0), [3.0, 3.0, 37.0, 27.0]);
        assert_eq!(rect(FacingStop::Inside, 0.0), [3.0, 3.0, 37.0, 27.0]);
        assert_eq!(rect(FacingStop::Past, 1.5), [1.5, 1.5, 38.5, 28.5]);
    }

    #[test]
    fn where_a_facing_stops_is_kept_in_the_file_only_when_it_is_not_on_the_edge() {
        use crate::project::{project_from_file_json, project_to_file_json};
        let edge = stopping(FacingStop::Edge, 0.0, Pattern::Raster, 0.0);
        let text = project_to_file_json(&edge);
        assert!(!text.contains("\"stop") && !text.contains("stopPast"), "{text}");
        // An older file, with neither, cuts as it did: on the edge.
        let read = project_from_file_json(&text).unwrap();
        assert_eq!(read, edge);
        for (stop, past, said) in [
            (FacingStop::Inside, 0.0, "\"stop\": \"inside\""),
            (FacingStop::Past, 2.5, "\"stopPast\": 2.5"),
        ] {
            let p = stopping(stop, past, Pattern::Raster, 0.0);
            let text = project_to_file_json(&p);
            assert!(text.contains(said), "{text}");
            assert_eq!(project_from_file_json(&text).unwrap(), p);
        }
        // Said as the default, it builds the same file as said not at all.
        let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
        let task = value["project"]["steps"][0]["task"].as_object_mut().unwrap();
        task.insert("stop".into(), "edge".into());
        task.remove("stopPast");
        let said = project_from_file_json(&value.to_string()).unwrap();
        assert_eq!(
            build(&said, "j", Part::Pocket).unwrap().gcode,
            build(&edge, "j", Part::Pocket).unwrap().gcode
        );
    }

    #[test]
    fn how_far_a_facing_goes_past_the_edge_is_more_than_0_and_at_most_50_mm() {
        let valid = |stop, past| stopping(stop, past, Pattern::Raster, 0.0).validate();
        assert!(valid(FacingStop::Past, 0.01).is_ok());
        assert!(valid(FacingStop::Past, 50.0).is_ok());
        for past in [0.0, -1.0, 50.5, f64::NAN] {
            let refused = valid(FacingStop::Past, past).unwrap_err();
            assert!(refused.contains("past the edge must be more than 0 and at most 50 mm"), "{refused}");
        }
        // Kept while the tool stops elsewhere, but never below 0.
        assert!(valid(FacingStop::Inside, 3.0).is_ok());
        assert!(valid(FacingStop::Edge, 0.0).is_ok());
        assert!(valid(FacingStop::Edge, -1.0).is_err());
    }

    #[test]
    fn curves_are_written_as_arcs() {
        // A disc of 30 mm in the middle of the board, as a flat pocket.
        let mut p = project();
        let circle: Vec<[f64; 2]> = (0..240)
            .map(|i| {
                let a = (i as f64 * 1.5).to_radians();
                [30.0 + 15.0 * a.cos(), 20.0 + 15.0 * a.sin()]
            })
            .collect();
        p.design.as_mut().unwrap().regions[0].outer = circle;
        p.steps[0].region_ids = vec![0];
        let preview = preview(&p, "j", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        let built = &preview.built;
        let arcs = built
            .gcode
            .lines()
            .filter(|l| l.starts_with("G2 ") || l.starts_with("G3 "))
            .count();
        assert!(arcs > 20, "{arcs} arcs");
        // Far fewer lines than the same moves written straight.
        let straight = carvera::write(&built.program).lines().count();
        assert!(
            (built.stats.lines as usize) < straight / 3,
            "{} lines against {straight}",
            built.stats.lines
        );
        // The same cutting, and the same pocket: round, 2 mm deep.
        let written: f64 = gcode::interpret(&carvera::write(&built.program))
            .unwrap()
            .cutting_length();
        assert!((built.stats.cutting_length - written).abs() < 2e-3 * written);
        let map = &preview.map;
        for iy in 0..map.ny {
            for ix in 0..map.nx {
                let q = map.centre(ix, iy);
                let d = ((q[0] - 30.0).powi(2) + (q[1] - 20.0).powi(2)).sqrt();
                let z = map.at(ix, iy) as f64;
                if d < 15.0 - 2.0 * map.cell {
                    assert!((z + 2.0).abs() < 1e-4, "{z} at {d} mm from the middle");
                } else if d > 15.05 + 2.0 * map.cell {
                    assert_eq!(z, 0.0, "cut {d} mm from the middle");
                }
            }
        }
    }

    #[test]
    fn walls_are_left_for_one_pass_at_the_end_and_come_out_the_same() {
        let finished = preview(&project(), "j", Part::Pocket).unwrap();
        let mut plain = project();
        plain.setup.finish_allowance = 0.0;
        let unfinished = preview(&plain, "j", Part::Pocket).unwrap();
        assert_eq!(finished.problems, []);
        // The same pocket either way.
        let (worst, share) = compare(&finished.map, &unfinished.map, 0.05);
        assert!(
            share < 0.002,
            "{share} of the cells differ, by up to {worst} mm"
        );
        assert_eq!(finished.built.cuttable, unfinished.built.cuttable);
        // With the allowance, clearing keeps 0.1 mm from the walls until the
        // floor is reached; only the pass at full depth touches them.
        let wanted = &finished.built.pocket;
        let reach = |q: [f64; 3]| {
            wanted
                .iter()
                .map(|r| r.distance_to_boundary([q[0], q[1]]))
                .fold(f64::INFINITY, f64::min)
        };
        let radius = 3.175 / 2.0;
        let (mut at_wall, mut short) = (0, 0);
        for s in finished
            .built
            .interpreted
            .segments
            .iter()
            .filter(|s| !s.rapid)
        {
            let d = reach(s.to);
            if d < radius + 0.05 {
                at_wall += 1;
                // The way down to the floor is a ramp along the wall: its
                // steps are not level cuts, though the shortest round to one height.
                if s.to[2] > -2.0 + 1e-6 && s.from[2] == s.to[2] && s.length() > 0.05 {
                    short += 1;
                }
            }
        }
        assert!(at_wall > 20);
        assert_eq!(short, 0, "level cuts along the wall above the floor");
        // Without it, every depth pass runs along the walls.
        let passes_at_wall = unfinished
            .built
            .interpreted
            .segments
            .iter()
            .filter(|s| {
                !s.rapid
                    && s.from[2] == s.to[2]
                    && s.to[2] > -2.0 + 1e-6
                    && reach(s.to) < radius + 0.05
            })
            .count();
        assert!(passes_at_wall > 20);
    }

    #[test]
    fn relief_keeps_a_tip_flat_from_holding_the_plug_up() {
        // The same inlay as in "fit shows what a tip flat costs", where the
        // plug's corner edges ride on the pocket's rounded corners.
        let mut p = vcarve_project(true);
        let before = check_fit(&p, "j").unwrap().fit.report;
        if let Task::Vcarve { relief, .. } = &mut p.steps[0].task {
            *relief = true;
        }
        let check = check_fit(&p, "j").unwrap();
        assert_eq!(check.plug.problems, []);
        let after = &check.fit.report;
        assert!(
            after.press_overlap_area < 0.5 * before.press_overlap_area,
            "{} mm² in the way against {}",
            after.press_overlap_area,
            before.press_overlap_area
        );
        assert!(after.proud <= before.proud + 1e-9);
        // The face is as it was: the cut stays below it.
        assert!(after.void_width < 0.1, "void {}", after.void_width);
        assert!((after.void_area - before.void_area).abs() < 0.05);
        // The file says so, and the V-bit does the cutting.
        let notes = check.plug.built.notes.join(" | ");
        assert!(notes.contains("cut back along"), "{notes}");
        let plain = build(&vcarve_project(true), "j", Part::Plug).unwrap();
        assert!(check.plug.built.stats.cutting_length > plain.stats.cutting_length);
        assert_eq!(check.plug.built.stats.tools, plain.stats.tools);
    }

    #[test]
    fn a_vcarves_finer_points_change_the_cut_and_the_check() {
        // No end mill: the V-bit clears the flat floor itself.
        let usual = vcarve_project(false);
        let before = preview(&usual, "j", Part::Pocket).unwrap();
        assert!(!before.built.warnings.iter().any(|w| w.contains("apart")));

        // A lower ridge puts the passes on the floor closer, and says so.
        let mut fine = usual.clone();
        if let Task::Vcarve { tuning, .. } = &mut fine.steps[0].task {
            tuning.floor_ridge = 0.02;
        }
        let after = preview(&fine, "j", Part::Pocket).unwrap();
        assert!(
            after.built.stats.cutting_length > 1.2 * before.built.stats.cutting_length,
            "{} mm, was {} mm",
            after.built.stats.cutting_length,
            before.built.stats.cutting_length
        );
        let said = after.built.notes.join(" | ");
        assert!(said.contains("0.02 mm") && said.contains("apart"), "{said}");

        // The face is judged where the inlay says.
        let mut deep = usual.clone();
        if let Task::Vcarve { tuning, .. } = &mut deep.steps[0].task {
            tuning.trim_depth = 0.4;
        }
        assert_eq!(check_fit(&usual, "j").unwrap().fit.report.trim_depth, 0.1);
        assert_eq!(check_fit(&deep, "j").unwrap().fit.report.trim_depth, 0.4);

        // A tool change counts for what the machine says it takes.
        assert_eq!(before.built.stats.tool_change_minutes, 0.0);
        let mut timed = usual.clone();
        timed.machine.tool_change_seconds = 90.0;
        let stats = preview(&timed, "j", Part::Pocket).unwrap().built.stats;
        assert_eq!(stats.tool_change_minutes, 1.5 * stats.tool_changes as f64);
        assert_eq!(stats.minutes, before.built.stats.minutes);
    }

    /// A Ø3 mm drill with a 118° point and 20 mm of flutes.
    fn twist_drill() -> Tool {
        Tool {
            id: "t-drill".into(),
            tip_angle: Some(118.0),
            flute_length: Some(20.0),
            length: Some(50.0),
            flutes: Some(2),
            cutting: vec![CuttingSettings::new(
                Material::HARDWOOD,
                8000,
                300.0,
                100.0,
                1.0,
                2.0,
            )],
            ..Tool::new("Ø3 Drill", ToolKind::Drill, 3.0)
        }
    }

    /// A circle drawn with 64 sides.
    fn drawn_circle(id: u32, at: [f64; 2], diameter: f64) -> DesignRegion {
        DesignRegion {
            open: false,
            id,
            color: None,
            layer: 0,
            outer: (0..64)
                .map(|k| {
                    let a = k as f64 / 64.0 * std::f64::consts::TAU;
                    [
                        at[0] + diameter / 2.0 * a.cos(),
                        at[1] + diameter / 2.0 * a.sin(),
                    ]
                })
                .collect(),
            holes: vec![],
            feature: None,
        }
    }

    /// The test board, 8 mm thick, with a drilling of three Ø3 mm circles.
    pub(crate) fn drill_project(depth: Option<f64>, start_depth: f64) -> Project {
        let mut p = op_project(Task::Drill {
            depth,
            depth_of: DrillDepth::Point,
            start_depth,
            pause: 0,
            tool_id: Some("t-drill".into()),
        });
        p.base.thickness = 8.0;
        p.tools.push(twist_drill());
        let design = p.design.as_mut().unwrap();
        design.regions.push(drawn_circle(10, [50.0, 30.0], 3.0));
        design.regions.push(drawn_circle(11, [10.0, 10.0], 3.0));
        design.regions.push(drawn_circle(12, [30.0, 10.0], 3.0));
        p.steps[0].region_ids = vec![10, 11, 12];
        p
    }

    /// The length of the test drill's point.
    fn point() -> f64 {
        1.5 / 59.0_f64.to_radians().tan()
    }

    #[test]
    fn a_drilling_pecks_a_hole_at_the_centre_of_each_shape() {
        let p = drill_project(Some(5.0), 0.0);
        let preview = preview(&p, "j", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        let built = &preview.built;
        assert_eq!(built.stock.through, 0.0);
        assert_eq!(built.stats.tools, ["Ø3 Drill"]);
        assert!(built.gcode.contains("S8000 M3"));

        // Every cut is straight down at a centre, at the plunge feed, and the
        // holes are taken nearest first from the origin.
        let centres = [[10.0, 10.0], [30.0, 10.0], [50.0, 30.0]];
        let feeds: Vec<_> = built
            .interpreted
            .segments
            .iter()
            .filter(|s| !s.rapid)
            .collect();
        let mut visited: Vec<[f64; 2]> = Vec::new();
        for s in &feeds {
            assert_eq!([s.from[0], s.from[1]], [s.to[0], s.to[1]]);
            assert!(s.to[2] < s.from[2]);
            assert_eq!(s.feed, 100.0);
            let at = centres
                .iter()
                .find(|c| distance(**c, [s.to[0], s.to[1]]) < 0.002)
                .expect("a cut away from every centre");
            if visited.last() != Some(at) {
                visited.push(*at);
            }
        }
        assert_eq!(visited, centres);
        // The holes as drilled are given to the drawing: circles as wide
        // as the drill, in the order they are drilled.
        assert_eq!(built.cuttable.len(), 3);
        for (ring, centre) in built.cuttable.iter().zip(centres) {
            assert!(ring
                .iter()
                .all(|q| (distance(*q, centre) - 1.5).abs() < 0.01));
        }

        // Each hole in pecks of the row's 2 mm, ending at the depth: from
        // the plunge clearance above the surface, then from 0.5 mm above
        // where the last peck stopped, after a lift out of the hole.
        let first: Vec<(f64, f64)> = feeds
            .iter()
            .filter(|s| distance([s.to[0], s.to[1]], centres[0]) < 0.002)
            .map(|s| (s.from[2], s.to[2]))
            .collect();
        assert_eq!(first, [(1.0, -2.0), (-1.5, -4.0), (-3.5, -5.0)]);
        let lifts = built
            .interpreted
            .segments
            .iter()
            .filter(|s| s.rapid && s.from[2] < 0.0 && s.to[2] == 1.0)
            .count();
        assert_eq!(lifts, 6, "two lifts out of each hole between its pecks");
        let notes = built.notes.join(" | ");
        assert!(notes.contains("drills 2 mm at a time"), "{notes}");
        assert!(notes.contains("the holes are full width down to 4.1 mm"), "{notes}");
        let checks = built.warnings.join(" | ");
        assert!(!checks.contains("drawn") && !checks.contains("circle"), "{checks}");

        // The simulated hole has the drill's point at its bottom, and is as
        // wide as the drill above it.
        let map = &preview.map;
        let deep = map.sample(10.0, 10.0).unwrap() as f64;
        assert!((deep + 5.0).abs() < 0.05, "{deep}");
        let wall = map.sample(11.4, 10.0).unwrap() as f64;
        let cone = -5.0 + 1.4 / 59.0_f64.to_radians().tan();
        assert!((wall - cone).abs() < 0.06, "{wall} for {cone}");
        assert_eq!(map.sample(11.6, 10.0).unwrap(), 0.0);

        // A depth per pass as deep as the hole is one go, without a lift.
        let mut once = p.clone();
        once.tools[2].cutting[0].stepdown = 5.0;
        let built = build(&once, "j", Part::Pocket).unwrap();
        assert_eq!(built.interpreted.segments.iter().filter(|s| !s.rapid).count(), 3);
        assert!(!built.warnings.join(" ").contains("at a time"));
        // The step's own numbers are the ones run.
        let mut changed = p.clone();
        changed.steps[0].cut_overrides.insert(
            "t-drill".into(),
            crate::project::CutOverride {
                stepdown: Some(1.0),
                plunge: Some(60.0),
                ..Default::default()
            },
        );
        let built = build(&changed, "j", Part::Pocket).unwrap();
        let feeds: Vec<_> = built.interpreted.segments.iter().filter(|s| !s.rapid).collect();
        assert_eq!(feeds.len(), 15);
        assert!(feeds.iter().all(|s| s.feed == 60.0));
    }

    #[test]
    fn a_drilling_through_the_stock_goes_on_by_the_drills_point() {
        let p = drill_project(None, 0.0);
        let preview = preview(&p, "j", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        let built = &preview.built;
        let lowest = cuts(built).iter().map(|q| q[2]).fold(f64::INFINITY, f64::min);
        // Past the bottom by the usual 0.2 mm, and by the point: the hole
        // is full width where it leaves the stock.
        assert!((lowest + 8.2 + point()).abs() < 1e-3, "{lowest}");
        assert!((built.stock.through - 0.2 - point()).abs() < 1e-3);
        let before = built.before.join(" | ");
        assert!(before.contains("spoilboard") && before.contains("1.1 mm past"), "{before}");
        assert!(!built.warnings.join(" ").contains("full width"));

        // A point whose length does not end on a thousandth is cut as deep
        // as the file is said to go, not a hair deeper: with a 100° point
        // the bottom is at 9.45865 mm.
        let mut blunt = p.clone();
        blunt.tools[2].tip_angle = Some(100.0);
        let preview = super::preview(&blunt, "j", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        let lowest = cuts(&preview.built).iter().map(|q| q[2]).fold(f64::INFINITY, f64::min);
        assert!((lowest + 9.459).abs() < 1e-9, "{lowest}");

        // The cutting edges have to reach all the way.
        let mut short = p.clone();
        short.tools[2].flute_length = Some(9.0);
        let reasons = build(&short, "j", Part::Pocket).unwrap_err().join(" | ");
        assert!(reasons.contains("cutting edges of \"Ø3 Drill\" are only 9 mm"), "{reasons}");

        // A hole with a depth has to end in the stock.
        let reasons = build(&drill_project(Some(8.0), 0.0), "j", Part::Pocket)
            .unwrap_err()
            .join(" | ");
        assert!(reasons.contains("only 8 mm thick"), "{reasons}");
        assert!(reasons.contains("through the stock"), "{reasons}");
    }

    #[test]
    fn a_drilling_can_start_below_the_surface() {
        let p = drill_project(Some(6.0), 3.0);
        // Its file alone is simulated with the material above the start gone
        // over each hole: the drill comes down there fast.
        let preview = preview(&p, "j", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        let cuts = cuts(&preview.built);
        let highest = cuts.iter().map(|q| q[2]).fold(f64::NEG_INFINITY, f64::max);
        let lowest = cuts.iter().map(|q| q[2]).fold(f64::INFINITY, f64::min);
        assert!((highest + 2.0).abs() < 1e-9, "{highest}");
        assert!((lowest + 6.0).abs() < 1e-9, "{lowest}");
        // Between pecks it lifts to above where the holes start, no higher.
        assert!(preview
            .built
            .interpreted
            .segments
            .iter()
            .filter(|s| s.rapid && s.from[2] < -3.0)
            .all(|s| s.to[2] == -2.0 || s.to[2] > 0.0));
        let through = drill_project(None, 3.0);
        assert_eq!(super::preview(&through, "j", Part::Pocket).unwrap().problems, []);

        // It has to start above where it ends, which is the file's fault and
        // not the project's.
        let level = drill_project(Some(3.0), 3.0);
        assert!(level.validate().is_ok());
        let reasons = build(&level, "j", Part::Pocket).unwrap_err().join(" | ");
        assert!(reasons.contains("they go only 3 mm deep"), "{reasons}");
        let reasons = build(&drill_project(None, 8.0), "j", Part::Pocket)
            .unwrap_err()
            .join(" | ");
        assert!(reasons.contains("the stock is only 8 mm thick"), "{reasons}");
        // The start is kept in the project's file.
        use crate::project::{project_from_file_json, project_to_file_json};
        let text = project_to_file_json(&p);
        assert!(text.contains("\"startDepth\": 3") || text.contains("\"startDepth\":3"), "{text}");
        assert_eq!(project_from_file_json(&text).unwrap().steps[0].task, p.steps[0].task);
        assert!(drill_project(None, -1.0).validate().is_err());
        assert!(drill_project(Some(0.0), 0.0).validate().is_err());
    }

    #[test]
    fn a_drilling_says_what_is_not_drawn_as_it_is_drilled() {
        // A rectangle is drilled at its centre of area.
        let mut p = drill_project(Some(4.0), 0.0);
        p.steps[0].region_ids = vec![0];
        let built = build(&p, "j", Part::Pocket).unwrap();
        let notes = built.warnings.join(" | ");
        assert!(
            notes.contains("The shape is not a circle: it is drilled at its centre of area, 3 mm wide."),
            "{notes}"
        );
        assert!(built.notes.join(" | ").contains("the hole is full width"), "{:?}", built.notes);
        assert!(cuts(&built).iter().all(|q| distance([q[0], q[1]], [20.0, 15.0]) < 0.002));

        // Circles of another width come out as wide as the drill.
        let mut p = drill_project(Some(4.0), 0.0);
        let design = p.design.as_mut().unwrap();
        design.regions.push(drawn_circle(13, [20.0, 32.0], 5.0));
        p.steps[0].region_ids.push(13);
        let notes = build(&p, "j", Part::Pocket).unwrap().warnings.join(" | ");
        assert!(
            notes.contains("One of the holes is drawn 5 mm wide, but \"Ø3 Drill\" is 3 mm: it comes out as wide as the drill."),
            "{notes}"
        );
        p.steps[0].region_ids = vec![13, 0];
        let notes = build(&p, "j", Part::Pocket).unwrap().warnings.join(" | ");
        assert!(notes.contains("One of the shapes is not a circle"), "{notes}");
        assert!(notes.contains("One of the holes is drawn 5 mm wide"), "{notes}");

        // A hole no deeper than the point never gets its width.
        let checks = build(&drill_project(Some(0.5), 0.0), "j", Part::Pocket)
            .unwrap()
            .warnings
            .join(" | ");
        assert!(checks.contains("The drill's point is 0.9 mm long"), "{checks}");

        // Shapes that overlap are a hole each, not one in the middle of both.
        let mut p = drill_project(Some(4.0), 0.0);
        let design = p.design.as_mut().unwrap();
        design.regions.push(drawn_circle(13, [20.0, 20.0], 6.0));
        design.regions.push(drawn_circle(14, [23.0, 20.0], 6.0));
        p.steps[0].region_ids = vec![13, 14];
        let built = build(&p, "j", Part::Pocket).unwrap();
        assert_eq!(built.cuttable.len(), 2);
        let notes = built.warnings.join(" | ");
        assert!(!notes.contains("not a circle"), "{notes}");
        assert!(notes.contains("The holes are drawn 6 mm wide"), "{notes}");
        let cut = cuts(&built);
        for centre in [[20.0, 20.0], [23.0, 20.0]] {
            assert!(cut.iter().any(|q| distance([q[0], q[1]], centre) < 0.002));
        }

        // A shape bent round its centre of area is told that its hole
        // lands outside it.
        let mut p = drill_project(Some(4.0), 0.0);
        p.design.as_mut().unwrap().regions.push(DesignRegion {
            open: false,
            id: 15,
            color: None,
            layer: 0,
            outer: vec![
                [10.0, 10.0],
                [30.0, 10.0],
                [30.0, 14.0],
                [14.0, 14.0],
                [14.0, 26.0],
                [30.0, 26.0],
                [30.0, 30.0],
                [10.0, 30.0],
            ],
            holes: vec![],
            feature: None,
        });
        p.steps[0].region_ids = vec![15];
        let notes = build(&p, "j", Part::Pocket).unwrap().warnings.join(" | ");
        assert!(
            notes.contains("The shape is bent round its centre of area, so its hole lands outside it."),
            "{notes}"
        );
        assert!(!build(&drill_project(Some(4.0), 0.0), "j", Part::Pocket)
            .unwrap()
            .warnings
            .join(" ")
            .contains("bent round"));

        // A shape with a hole of its own round its centre of area, a frame,
        // is drilled there, in the hole, and is told so.
        let mut p = drill_project(Some(4.0), 0.0);
        p.design.as_mut().unwrap().regions.push(DesignRegion {
            open: false,
            id: 16,
            color: None,
            layer: 0,
            outer: crate::geom::fixtures::rect(10.0, 10.0, 40.0, 30.0),
            holes: vec![crate::geom::fixtures::rect_cw(20.0, 15.0, 30.0, 25.0)],
            feature: None,
        });
        p.steps[0].region_ids = vec![16];
        let built = build(&p, "j", Part::Pocket).unwrap();
        assert!(cuts(&built)
            .iter()
            .all(|q| distance([q[0], q[1]], [25.0, 20.0]) < 0.002));
        let notes = built.warnings.join(" | ");
        assert!(
            notes.contains("The shape is hollow at its centre of area, so its hole lands in the hollow, outside it."),
            "{notes}"
        );
        assert!(!notes.contains("bent round"), "{notes}");
        // A hole beside the centre of area is not in the way.
        let design = p.design.as_mut().unwrap();
        let frame = design.regions.iter_mut().find(|r| r.id == 16).unwrap();
        frame.holes = vec![crate::geom::fixtures::rect_cw(12.0, 12.0, 16.0, 16.0)];
        let notes = build(&p, "j", Part::Pocket).unwrap().warnings.join(" | ");
        assert!(!notes.contains("hollow"), "{notes}");

        // Two shapes round one centre are one hole.
        let twice = [
            Region::new(drawn_circle(0, [10.0, 10.0], 3.0).outer),
            Region::new(drawn_circle(1, [10.0, 10.0], 6.0).outer),
            Region::new(drawn_circle(2, [4.0, 4.0], 3.0).outer),
        ];
        let holes = holes_in_order(&twice);
        assert_eq!(holes.len(), 2);
        assert!(distance(holes[0].at, [4.0, 4.0]) < 0.002);
    }

    #[test]
    fn a_drilling_takes_a_drill_and_nothing_else() {
        let mut p = drill_project(Some(4.0), 0.0);
        if let Task::Drill { tool_id, .. } = &mut p.steps[0].task {
            *tool_id = Some("t-vbit".into());
        }
        let reasons = build(&p, "j", Part::Pocket).unwrap_err().join(" | ");
        assert!(reasons.contains("is not a drill or an end mill"), "{reasons}");
        if let Task::Drill { tool_id, .. } = &mut p.steps[0].task {
            *tool_id = None;
        }
        assert_eq!(
            build(&p, "j", Part::Pocket).unwrap_err(),
            ["Choose a drill or an end mill."]
        );
        let mut p = drill_project(Some(4.0), 0.0);
        p.steps[0].region_ids.clear();
        let reasons = build(&p, "j", Part::Pocket).unwrap_err().join(" | ");
        assert!(reasons.contains("has no shapes"), "{reasons}");
        assert_eq!(build(&p, "j", Part::Plug).unwrap_err().len(), 1);
    }

    #[test]
    fn a_drilling_goes_into_one_file_with_other_steps() {
        let mut p = drill_project(Some(4.0), 0.0);
        let mut pocket = p.steps[0].clone();
        pocket.id = "pocket".into();
        pocket.name = "Pocket".into();
        pocket.region_ids = vec![0];
        pocket.task = Task::Pocket {
            depth: 2.0,
            start_depth: 0.0,
            pattern: Pattern::Offset,
            direction: PassDirection::Longer,
            clearing_tool_ids: vec!["t-endmill".into()],
            rest: false,
        };
        p.steps.insert(0, pocket);
        let both = preview_combined(&p, &["pocket".into(), "j".into()]).unwrap();
        assert_eq!(both.problems, []);
        assert_eq!(both.built.stats.tool_changes, 2);
        assert_eq!(both.built.stats.tools, ["Ø3.175×22 1F Downcut", "Ø3 Drill"]);
        assert!(both.built.gcode.contains("- drill)"));
    }

    /// The drilling of `drill_project` with its settings changed.
    fn drilling(
        depth: Option<f64>,
        change: impl FnOnce(&mut DrillDepth, &mut u32, &mut Option<String>),
    ) -> Project {
        let mut p = drill_project(depth, 0.0);
        if let Task::Drill {
            depth_of,
            pause,
            tool_id,
            ..
        } = &mut p.steps[0].task
        {
            change(depth_of, pause, tool_id);
        }
        p
    }

    #[test]
    fn a_drilling_waits_out_of_the_hole_between_pecks_when_asked() {
        let p = drilling(Some(5.0), |_, pause, _| *pause = 2);
        let preview = preview(&p, "j", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        let built = &preview.built;
        // Two lifts in each of the three holes, each with its wait, written
        // in whole seconds on a line of its own, after the lift and before
        // the way back down.
        assert_eq!(built.gcode.matches("G4 S2\n").count(), 6);
        assert!(built.gcode.contains("G1 Z-2.000 F100\nG0 Z1.000\nG4 S2\nG0 Z-1.500\nG1 Z-4.000 F100\n"));
        assert_eq!(carvera::lint(&built.gcode), Vec::<String>::new());
        assert_eq!(built.interpreted.dwells, [(1, 2.0); 6]);
        // The spindle keeps its speed: the S of a wait is its time.
        assert!(built.interpreted.segments.iter().all(|s| s.rpm == 8000));
        let notes = built.notes.join(" | ");
        assert!(notes.contains("waiting 2 seconds there"), "{notes}");

        // The waits are in the file's time, and in the drill's.
        let plain = build(&drill_project(Some(5.0), 0.0), "j", Part::Pocket).unwrap();
        assert_eq!(plain.gcode.matches("G4").count(), 0);
        assert!(!plain.warnings.join(" ").contains("waiting"));
        assert!((built.stats.minutes - plain.stats.minutes - 12.0 / 60.0).abs() < 1e-9);
        assert!(
            (built.stats.per_tool[0].minutes - plain.stats.per_tool[0].minutes - 0.2).abs() < 1e-9
        );
        // A hole drilled in one go has no lift, and so no wait.
        let mut once = p.clone();
        once.tools[2].cutting[0].stepdown = 5.0;
        assert_eq!(build(&once, "j", Part::Pocket).unwrap().gcode.matches("G4").count(), 0);
        // No more than half a minute.
        assert!(drilling(Some(5.0), |_, pause, _| *pause = 30).validate().is_ok());
        assert!(drilling(Some(5.0), |_, pause, _| *pause = 31).validate().is_err());
        // In a file joined with another step the waits are kept.
        let mut two = p.clone();
        let mut again = two.steps[0].clone();
        again.id = "k".into();
        two.steps.push(again);
        let both = preview_combined(&two, &["j".into(), "k".into()]).unwrap();
        assert_eq!(both.problems, []);
        assert_eq!(both.built.gcode.matches("G4 S2\n").count(), 12);
    }

    #[test]
    fn a_drillings_depth_can_be_that_of_the_full_width() {
        let p = drilling(Some(5.0), |of, _, _| *of = DrillDepth::FullWidth);
        let preview = preview(&p, "j", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        let built = &preview.built;
        // The point goes its own length deeper than the depth given.
        let lowest = cuts(built).iter().map(|q| q[2]).fold(f64::INFINITY, f64::min);
        assert!((lowest + 5.0 + point()).abs() < 1e-3, "{lowest}");
        let notes = built.notes.join(" | ");
        assert!(
            notes.contains("The depth is measured to the full width: the drill's point goes on to 5.9 mm."),
            "{notes}"
        );
        // The hole is as wide as the drill at the depth given.
        let wall = preview.map.sample(11.4, 10.0).unwrap() as f64;
        assert!(wall < -5.0 + 0.1, "{wall}");

        // The point has to stay in the stock, and within the cutting edges.
        let reasons = build(
            &drilling(Some(7.5), |of, _, _| *of = DrillDepth::FullWidth),
            "j",
            Part::Pocket,
        )
        .unwrap_err()
        .join(" | ");
        assert!(
            reasons.contains("full width down to 7.5 mm and the drill's point goes on to 8.4 mm, but the stock is only 8 mm thick"),
            "{reasons}"
        );
        let mut short = p.clone();
        short.tools[2].flute_length = Some(5.5);
        let reasons = build(&short, "j", Part::Pocket).unwrap_err().join(" | ");
        assert!(reasons.contains("cutting edges of \"Ø3 Drill\" are only 5.5 mm"), "{reasons}");
        assert!(reasons.contains("The holes go 5.9 mm deep, but"), "{reasons}");
        // Nothing to a hole right through, which is full width at the bottom anyway.
        let through = |of: DrillDepth| {
            build(&drilling(None, |d, _, _| *d = of), "j", Part::Pocket)
                .unwrap()
                .gcode
        };
        assert_eq!(through(DrillDepth::FullWidth), through(DrillDepth::Point));
        // A start depth is measured against where the point ends.
        let mut low = p.clone();
        if let Task::Drill { start_depth, .. } = &mut low.steps[0].task {
            *start_depth = 5.5;
        }
        assert!(build(&low, "j", Part::Pocket).is_ok());
    }

    #[test]
    fn an_end_mill_can_be_plunged_for_a_hole_with_a_flat_floor() {
        let p = drilling(Some(3.0), |_, _, tool| *tool = Some("t-endmill".into()));
        let preview = preview(&p, "j", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        let built = &preview.built;
        assert_eq!(built.stats.tools, ["Ø3.175×22 1F Downcut"]);
        // Straight down at each centre, at the end mill's plunge feed, in
        // pecks of its depth per pass, to the depth and no further.
        let feeds: Vec<_> = built.interpreted.segments.iter().filter(|s| !s.rapid).collect();
        assert!(feeds.iter().all(|s| s.feed == 90.0
            && [s.from[0], s.from[1]] == [s.to[0], s.to[1]]
            && s.to[2] >= -3.0 - 1e-9));
        assert_eq!(feeds.len(), 3 * 5);
        // A flat floor, as wide as the end mill.
        let map = &preview.map;
        for x in [10.0, 11.4, 8.6] {
            let z = map.sample(x, 10.0).unwrap() as f64;
            assert!((z + 3.0).abs() < 1e-6, "{z} at {x}");
        }
        assert_eq!(map.sample(11.8, 10.0).unwrap(), 0.0);
        let notes = built.notes.join(" | ");
        assert!(built.warnings.join(" | ").contains("only an end mill that cuts at its centre"), "{:?}", built.warnings);
        assert!(built.warnings.join(" | ").contains("The holes have a flat floor"), "{:?}", built.warnings);
        assert!(notes.contains("plunges 0.62 mm at a time"), "{notes}");
        assert!(built.warnings.join(" | ").contains("they come out as wide as the end mill"), "{:?}", built.warnings);
        assert!(!notes.contains("point"), "{notes}");
        // The holes as cut are given to the drawing at the end mill's width.
        assert!(built.cuttable[0]
            .iter()
            .all(|q| (distance(*q, [10.0, 10.0]) - 1.5875).abs() < 0.01));

        // Right through, it goes past the bottom by the through cut alone,
        // and a depth of the full width is its depth: it has no point.
        let through = build(
            &drilling(None, |_, _, tool| *tool = Some("t-endmill".into())),
            "j",
            Part::Pocket,
        )
        .unwrap();
        let lowest = cuts(&through).iter().map(|q| q[2]).fold(f64::INFINITY, f64::min);
        assert!((lowest + 8.2).abs() < 1e-9, "{lowest}");
        assert!(through.before.join(" ").contains("the end mill goes 0.2 mm past its bottom"));
        let full = build(
            &drilling(Some(3.0), |of, _, tool| {
                *of = DrillDepth::FullWidth;
                *tool = Some("t-endmill".into());
            }),
            "j",
            Part::Pocket,
        )
        .unwrap();
        assert_eq!(full.gcode, built.gcode);

        // It waits between its pecks as a drill does, and in one file with
        // a drill each wait is counted to the tool that waits.
        let mut two = drilling(Some(3.0), |_, pause, tool| {
            *pause = 1;
            *tool = Some("t-endmill".into());
        });
        let mut drilled = drilling(Some(5.0), |_, pause, _| *pause = 2).steps.remove(0);
        drilled.id = "k".into();
        two.steps.push(drilled);
        let both = preview_combined(&two, &["j".into(), "k".into()]).unwrap();
        assert_eq!(both.problems, []);
        let waits = &both.built.interpreted.dwells;
        assert_eq!(waits.iter().filter(|w| **w == (1, 1.0)).count(), 3 * 4);
        assert_eq!(waits.iter().filter(|w| **w == (2, 2.0)).count(), 3 * 2);
        let stats = &both.built.stats;
        let each: f64 = stats.per_tool.iter().map(|t| t.minutes).sum();
        assert!((each - stats.minutes).abs() < 1e-9);
    }

    #[test]
    fn a_drills_cutting_edges_are_measured_from_where_its_holes_start() {
        // 12 mm stock, a drill with 5 mm of cutting edges, holes 9 mm deep
        // that start 6 mm down: 3 mm to drill.
        let deep = |depth: Option<f64>, start: f64, flutes: f64| {
            let mut p = drill_project(depth, start);
            p.base.thickness = 12.0;
            p.tools[2].flute_length = Some(flutes);
            p
        };
        let p = deep(Some(9.0), 6.0, 5.0);
        let preview = preview(&p, "j", Part::Pocket).unwrap();
        // Simulated with the material above the start gone over each hole, the
        // part of the drill above its cutting edges meets none.
        assert_eq!(preview.problems, []);
        assert!(preview.built.before.is_empty(), "{:?}", preview.built.before);
        // From the surface the same hole is too deep, and so is one that
        // starts too high for what is left to drill.
        let reasons = build(&deep(Some(9.0), 0.0, 5.0), "j", Part::Pocket)
            .unwrap_err()
            .join(" | ");
        assert_eq!(
            reasons,
            "The holes go 9 mm deep, but the cutting edges of \"Ø3 Drill\" are only 5 mm long."
        );
        // Measured from where the drill starts to feed, the plunge height
        // (1 mm) above the start: material left standing up to there would be
        // drilled without the simulation saying a word.
        let reasons = build(&deep(Some(9.0), 4.5, 5.0), "j", Part::Pocket)
            .unwrap_err()
            .join(" | ");
        assert_eq!(
            reasons,
            "The holes go 9 mm deep, 5.5 mm of it below where the drill starts to feed, but the cutting edges of \"Ø3 Drill\" are only 5 mm long."
        );
        assert!(build(&deep(Some(9.0), 5.0, 5.0), "j", Part::Pocket).is_ok());
        // A start no deeper than the plunge height changes nothing: the
        // drill feeds from the surface, as into uncut material.
        let mut shallow = drill_project(Some(4.0), 1.0);
        shallow.tools[2].flute_length = Some(3.0);
        let reasons = build(&shallow, "j", Part::Pocket).unwrap_err().join(" | ");
        assert_eq!(
            reasons,
            "The holes go 4 mm deep, but the cutting edges of \"Ø3 Drill\" are only 3 mm long."
        );
        // A higher plunge height asks for that much more of the drill.
        let mut high = deep(Some(9.0), 6.0, 5.0);
        high.setup.plunge_clearance = 2.5;
        assert!(build(&high, "j", Part::Pocket).is_err());
        // Right through: the point's length and the through cut count too.
        assert!(build(&deep(None, 6.0, 8.2), "j", Part::Pocket).is_ok());
        assert!(build(&deep(None, 6.0, 8.0), "j", Part::Pocket).is_err());

        // A shank wider than the drill that comes below the surface: the
        // material has to be gone that wide, which is said before cutting.
        let mut wide = deep(Some(9.0), 6.0, 5.0);
        wide.tools[2].shank_diameter = 3.175;
        let before = build(&wide, "j", Part::Pocket).unwrap().before.join(" | ");
        assert!(
            before.contains("gone at least 3.175 mm wide over each hole: the shank of \"Ø3 Drill\", that wide, comes 4 mm below the surface"),
            "{before}"
        );
        // Not while the shank stays above the surface, and from its
        // shoulder where the drill has one.
        wide.tools[2].shoulder_length = Some(9.5);
        assert!(build(&wide, "j", Part::Pocket).unwrap().before.is_empty());
        // A drill whose cutting edges are not known is still held to its
        // shoulder: the shank does not go into the hole.
        let mut blind = deep(Some(9.0), 0.0, 5.0);
        blind.tools[2].flute_length = None;
        blind.tools[2].shoulder_length = Some(6.0);
        assert!(build(&blind, "j", Part::Pocket).is_ok());
        blind.tools[2].shank_diameter = 3.175;
        let reasons = build(&blind, "j", Part::Pocket).unwrap_err().join(" | ");
        assert!(
            reasons.contains("The holes go 9 mm deep, but \"Ø3 Drill\" is as wide as its shank, 3.175 mm, from 6 mm up."),
            "{reasons}"
        );
        if let Task::Drill { start_depth, .. } = &mut blind.steps[0].task {
            *start_depth = 5.0;
        }
        let before = build(&blind, "j", Part::Pocket).unwrap().before.join(" | ");
        assert!(before.contains("comes 3 mm below the surface"), "{before}");

        // An end mill is held to the whole depth, as in any other cut.
        let mut mill = deep(Some(9.0), 6.0, 5.0);
        mill.tools[0].flute_length = Some(5.0);
        if let Task::Drill { tool_id, .. } = &mut mill.steps[0].task {
            *tool_id = Some("t-endmill".into());
        }
        let reasons = build(&mill, "j", Part::Pocket).unwrap_err().join(" | ");
        assert!(
            reasons.contains("The holes go 9 mm deep, but the cutting edges of \"Ø3.175×22 1F Downcut\" are only 5 mm long."),
            "{reasons}"
        );
    }


    // The files of drawn shapes, held as they are.
    //
    // Stage 3 of the 3D plan rewrites how a step is turned into toolpaths, so
    // that each shape can have a start and a depth of its own. A step on drawn
    // shapes is to come out of that as it did before, byte for byte. The
    // builds of `golden_builds` take the paths the rewrite goes through, and
    // the hash of everything each of them gives is kept in
    // `tests/fixtures/gcode-hashes.json`. Nothing built carries a date, a
    // version or a random id, and nothing is taken from a hash map in its
    // order. Lengths beside the G-code are hashed to a ten-thousandth, and the
    // circles drawn here are worked out without sines and cosines, so that
    // the hashes hang as little as can be on a machine's maths library.

    /// What a build of `golden_builds` makes.
    enum Golden {
        /// One file of one step, as `build_with` makes it: the step, its
        /// part, and the height a facing that takes it from the list is to
        /// start at.
        File(&'static str, Part, Option<f64>),
        /// One file of several steps, as `build_combined` makes it.
        Joined(&'static [&'static str]),
    }

    /// The stock's file of a step.
    fn stock_file(step: &'static str) -> Golden {
        Golden::File(step, Part::Pocket, None)
    }

    /// The second file of an inlay: its plug or its inserts.
    fn second_file(step: &'static str) -> Golden {
        Golden::File(step, Part::Plug, None)
    }

    /// A circle of 64 straight pieces round `at`. Its points are worked out
    /// without sines and cosines, whose last bits may differ from one
    /// machine's library to another's.
    fn round_shape(id: u32, at: [f64; 2], diameter: f64) -> DesignRegion {
        let r = diameter / 2.0;
        let quarter: Vec<[f64; 2]> = (0..16)
            .map(|k| {
                let t = k as f64 / 16.0;
                let d = 1.0 + t * t;
                [(1.0 - t * t) / d, 2.0 * t / d]
            })
            .collect();
        let mut outer = Vec::new();
        for turn in 0..4 {
            for &[c, s] in &quarter {
                let [x, y] = match turn {
                    0 => [c, s],
                    1 => [-s, c],
                    2 => [-c, -s],
                    _ => [s, -c],
                };
                outer.push([at[0] + r * x, at[1] + r * y]);
            }
        }
        shape(id, outer)
    }

    /// A shape of the drawing, without holes.
    fn shape(id: u32, outer: Vec<[f64; 2]>) -> DesignRegion {
        DesignRegion {
            open: false,
            id,
            color: None,
            layer: 0,
            outer,
            holes: vec![],
            feature: None,
        }
    }

    /// The drawing of `p` with `shapes` added, and its step set to `ids`.
    fn with_shapes(mut p: Project, shapes: Vec<DesignRegion>, ids: &[u32]) -> Project {
        p.design.as_mut().unwrap().regions.extend(shapes);
        p.steps[0].region_ids = ids.to_vec();
        p
    }

    /// A copy of the first step of `p`, as another step.
    fn another_step(p: &Project, id: &str, name: &str, task: Task) -> Step {
        let mut step = p.steps[0].clone();
        step.id = id.into();
        step.name = name.into();
        step.task = task;
        step
    }

    fn pocket_task(
        depth: f64,
        start_depth: f64,
        pattern: Pattern,
        direction: PassDirection,
        tools: &[&str],
    ) -> Task {
        Task::Pocket {
            depth,
            start_depth,
            pattern,
            direction,
            clearing_tool_ids: tools.iter().map(|t| t.to_string()).collect(),
            rest: false,
        }
    }

    fn contour_task(
        side: Side,
        depth: Option<f64>,
        start_depth: f64,
        tabs: bool,
        tool: &str,
    ) -> Task {
        Task::Contour {
            tabs_at: Vec::new(),
            tabs_free: Vec::new(),
            tabs_by: Default::default(),
            side,
            depth,
            start_depth,
            tabs,
            tool_id: Some(tool.into()),
        }
    }

    fn chamfer_task(side: Side, width: f64, start_depth: f64, tool: &str) -> Task {
        Task::Chamfer {
            side,
            width,
            start_depth,
            tip_clearance: DEFAULT_TIP_CLEARANCE,
            tool_id: Some(tool.into()),
        }
    }

    fn facing_task(
        above: f64,
        depth: f64,
        start_depth: f64,
        margin: f64,
        pattern: Pattern,
        direction: PassDirection,
    ) -> Task {
        Task::Facing {
            above,
            above_auto: false,
            depth,
            start_depth,
            margin,
            margin_auto: false,
            stop: FacingStop::Edge,
            stop_past: 0.0,
            pattern,
            direction,
            tool_id: Some("t-endmill".into()),
        }
    }

    /// The test board, 8 mm thick, with a drilling of three Ø3 mm circles.
    fn golden_drilling(
        depth: Option<f64>,
        depth_of: DrillDepth,
        start_depth: f64,
        pause: u32,
        tool: &str,
    ) -> Project {
        let mut p = op_project(Task::Drill {
            depth,
            depth_of,
            start_depth,
            pause,
            tool_id: Some(tool.into()),
        });
        p.base.thickness = 8.0;
        p.tools.push(twist_drill());
        with_shapes(
            p,
            vec![
                round_shape(10, [50.0, 30.0], 3.0),
                round_shape(11, [10.0, 10.0], 3.0),
                round_shape(12, [30.0, 10.0], 3.0),
            ],
            &[10, 11, 12],
        )
    }

    /// A V-bit of the same angle as the test one, wide and long enough to
    /// bevel a wide edge from one track.
    fn wide_v_bit() -> Tool {
        let mut wide = v_bit();
        wide.id = "t-vbit-wide".into();
        wide.name = "60° V-groove Ø25".into();
        wide.diameter = 25.0;
        wide.flute_length = Some(20.0);
        wide.cutting = vec![CuttingSettings::new(
            Material::HARDWOOD,
            12000,
            500.0,
            150.0,
            0.2,
            1.0,
        )];
        wide
    }

    /// A V-carve inlay on the test board with a glue-up after it and a
    /// facing of what stands above the surface, from the list, over the
    /// plug's blank.
    fn faced_after_glue() -> Project {
        let mut p = vcarve_project(true);
        let glue = another_step(
            &p,
            "glue",
            "Glue-up",
            Task::Glue {
                inlay_id: "j".into(),
            },
        );
        let trim = another_step(
            &p,
            "trim",
            "Trim",
            Task::Facing {
                above: 0.0,
                above_auto: true,
                depth: 0.0,
                start_depth: 0.0,
                margin: 2.0,
                margin_auto: true,
                stop: FacingStop::Edge,
                stop_past: 0.0,
                pattern: Pattern::Raster,
                direction: PassDirection::Longer,
                tool_id: Some("t-endmill".into()),
            },
        );
        p.steps.push(glue);
        p.steps.push(trim);
        p
    }

    /// Projects of drawn shapes that together take every path through the
    /// making of a file that stage 3 rewrites (a pocket's clearing with one
    /// end mill and with several, a contour, a chamfer and a drilling, each
    /// from the surface and from a start depth, as deep as the stock or
    /// not, and every inlay, which clears as a pocket does), and what is
    /// built of each. A build that is refused is in the list too: what it
    /// says is behaviour as well.
    fn golden_builds() -> Vec<(&'static str, Project, Golden)> {
        let mut all: Vec<(&'static str, Project, Golden)> = Vec::new();
        let one = ["t-endmill"];
        let two = ["t-big", "t-endmill"];
        let pocket = |task: Task, ids: &[u32]| {
            let mut p = op_project(task);
            p.steps[0].region_ids = ids.to_vec();
            p
        };
        let with_big = |mut p: Project| {
            p.tools.push(big_end_mill());
            p
        };
        let strip = || shape(2, crate::geom::fixtures::rect(10.0, 30.0, 40.0, 32.0));
        // Two squares joined by a neck 2 mm wide, narrower than the end mill.
        let neck = || {
            shape(
                2,
                vec![
                    [10.0, 10.0],
                    [20.0, 10.0],
                    [20.0, 14.0],
                    [30.0, 14.0],
                    [30.0, 10.0],
                    [40.0, 10.0],
                    [40.0, 20.0],
                    [30.0, 20.0],
                    [30.0, 16.0],
                    [20.0, 16.0],
                    [20.0, 20.0],
                    [10.0, 20.0],
                ],
            )
        };
        // A shape 1 mm from the rectangle and from the L, closer than any tool is wide.
        let squeezed = || shape(2, crate::geom::fixtures::rect(36.0, 5.0, 39.0, 25.0));

        // Pockets: rings and side to side, one end mill and a smaller one
        // after a larger, from the surface and from a start depth, as deep
        // as the stock and deeper.
        let (offset, raster) = (Pattern::Offset, Pattern::Raster);
        let longer = PassDirection::Longer;
        all.push((
            "pocket-offset-one-tool-two-shapes",
            pocket(pocket_task(2.5, 0.0, offset, longer, &one), &[0, 1]),
            stock_file("j"),
        ));
        all.push((
            "pocket-raster-one-tool-two-shapes",
            pocket(pocket_task(2.5, 0.0, raster, longer, &one), &[0, 1]),
            stock_file("j"),
        ));
        all.push((
            "pocket-raster-along-y",
            pocket(pocket_task(2.0, 0.0, raster, PassDirection::Y, &one), &[0]),
            stock_file("j"),
        ));
        all.push((
            "pocket-raster-along-x",
            pocket(pocket_task(2.0, 0.0, raster, PassDirection::X, &one), &[1]),
            stock_file("j"),
        ));
        all.push((
            "pocket-offset-rest-tool",
            with_big(pocket(pocket_task(3.0, 0.0, offset, longer, &two), &[0, 1])),
            stock_file("j"),
        ));
        all.push((
            "pocket-raster-rest-tool",
            with_big(pocket(pocket_task(3.0, 0.0, raster, longer, &two), &[0, 1])),
            stock_file("j"),
        ));
        let mut p = with_big(pocket(pocket_task(3.0, 0.0, offset, longer, &two), &[0, 1]));
        // The end mill without a number of its own takes the lowest free.
        p.tool_numbers = [("t-big".to_string(), 1)].into();
        all.push(("pocket-rest-tool-numbered", p, stock_file("j")));
        all.push((
            "pocket-offset-start-depth",
            pocket(pocket_task(3.0, 1.2, offset, longer, &one), &[0, 1]),
            stock_file("j"),
        ));
        all.push((
            "pocket-raster-start-depth-rest-tool",
            with_big(pocket(pocket_task(3.5, 1.0, raster, longer, &two), &[0, 1])),
            stock_file("j"),
        ));
        let mut p = pocket(pocket_task(6.0, 0.0, offset, longer, &one), &[0]);
        p.base.thickness = 6.0;
        p.design.as_mut().unwrap().regions[0].holes =
            vec![crate::geom::fixtures::rect_cw(15.0, 10.0, 25.0, 20.0)];
        all.push(("pocket-as-deep-as-stock-island", p, stock_file("j")));
        let mut p = pocket(pocket_task(6.5, 0.0, offset, longer, &one), &[0, 1]);
        p.base.thickness = 6.0;
        all.push(("pocket-past-stock", p, stock_file("j")));
        let mut p = with_big(pocket(pocket_task(6.5, 2.0, raster, longer, &two), &[0, 1]));
        p.base.thickness = 6.0;
        all.push((
            "pocket-past-stock-start-depth-rest-tool",
            p,
            stock_file("j"),
        ));
        let mut p = with_big(pocket(pocket_task(3.0, 0.0, offset, longer, &two), &[0]));
        square_hole(&mut p, 8.0);
        all.push(("pocket-island-rest-tool", p, stock_file("j")));
        all.push((
            "pocket-neck-narrower-than-tool",
            with_shapes(
                pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[]),
                vec![neck()],
                &[2],
            ),
            stock_file("j"),
        ));
        all.push((
            "pocket-too-narrow-for-tool",
            with_shapes(
                pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[]),
                vec![strip()],
                &[2],
            ),
            stock_file("j"),
        ));
        let mut p = pocket(
            pocket_task(2.0, 0.0, offset, longer, &["t-huge", "t-endmill"]),
            &[0, 1],
        );
        let mut huge = big_end_mill();
        huge.id = "t-huge".into();
        huge.name = "Huge 25 mm".into();
        huge.diameter = 25.0;
        p.tools.push(huge);
        all.push(("pocket-tool-too-wide-left-out", p, stock_file("j")));
        all.push((
            "pocket-larger-tool-finds-nothing",
            with_big(pocket(
                pocket_task(2.0, 0.0, offset, longer, &["t-endmill", "t-big"]),
                &[0, 1],
            )),
            stock_file("j"),
        ));
        all.push((
            "pocket-circle-rest-tool",
            with_shapes(
                with_big(pocket(pocket_task(2.5, 0.0, offset, longer, &two), &[])),
                vec![round_shape(2, [30.0, 20.0], 30.0)],
                &[2],
            ),
            stock_file("j"),
        ));
        all.push((
            "pocket-overlapping-shapes",
            with_shapes(
                pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[]),
                vec![shape(
                    2,
                    crate::geom::fixtures::rect(30.0, 20.0, 50.0, 32.0),
                )],
                &[0, 1, 2],
            ),
            stock_file("j"),
        ));
        // A strip 3.3 mm wide: the end mill fits in it, and not with the
        // finishing allowance left on both walls, so it is cleared as it is.
        all.push((
            "pocket-strip-the-finisher-only-just-fits",
            with_shapes(
                pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[]),
                vec![shape(2, crate::geom::fixtures::rect(8.0, 30.0, 36.0, 33.3))],
                &[0, 2],
            ),
            stock_file("j"),
        ));
        let mut p = with_big(pocket(pocket_task(3.0, 0.0, raster, longer, &two), &[0, 1]));
        p.steps[0].setup = Some(Setup {
            finish_allowance: 0.0,
            ramp_angle: 0.0,
            safe_height: 8.0,
            plunge_clearance: 2.0,
            ..Setup::default()
        });
        all.push(("pocket-step-setup-no-finish-no-ramp", p, stock_file("j")));
        let mut p = pocket_on_profile("face_finish", None);
        p.steps[0].cut_overrides.insert(
            "t-endmill".into(),
            crate::project::CutOverride {
                stepdown: Some(0.8),
                stepover: Some(1.0),
                ..Default::default()
            },
        );
        all.push(("pocket-row-of-a-profile-with-overrides", p, stock_file("j")));
        let mut p = pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[0, 1]);
        let acrylic = Material::new("acrylic");
        let mut row = p.tools[0].cutting[0].clone();
        row.material = acrylic.clone();
        row.feed = 300.0;
        p.tools[0].cutting.push(row);
        p.tools[0].flute_length = None;
        p.base.material = acrylic;
        all.push(("pocket-other-material-flutes-unknown", p, stock_file("j")));
        all.push((
            "pocket-shape-outside-stock",
            with_shapes(
                pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[]),
                vec![shape(
                    2,
                    crate::geom::fixtures::rect(-5.0, 28.0, 20.0, 36.0),
                )],
                &[0, 2],
            ),
            stock_file("j"),
        ));
        let mut p = pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[0, 1]);
        let design = p.design.as_mut().unwrap();
        (design.scale, design.mirror) = (1.5, true);
        all.push(("pocket-scaled-and-mirrored", p, stock_file("j")));
        all.push((
            "pocket-open-line-left-out",
            with_line(
                pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[]),
                vec![[8.0, 32.0], [50.0, 32.0]],
                &[0, 5],
            ),
            stock_file("j"),
        ));
        all.push((
            "pocket-only-an-open-line",
            with_line(
                pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[]),
                vec![[8.0, 32.0], [50.0, 32.0]],
                &[5],
            ),
            stock_file("j"),
        ));
        all.push((
            "pocket-no-tool",
            pocket(pocket_task(2.0, 0.0, offset, longer, &[]), &[0]),
            stock_file("j"),
        ));
        all.push((
            "pocket-no-shapes",
            pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[]),
            stock_file("j"),
        ));
        all.push((
            "pocket-starts-below-its-floor",
            pocket(pocket_task(2.0, 3.0, offset, longer, &one), &[0]),
            stock_file("j"),
        ));
        let mut p = pocket(pocket_task(1.0, 0.9, offset, longer, &one), &[0]);
        p.base.thickness = 0.8;
        all.push(("pocket-starts-below-the-stock", p, stock_file("j")));
        all.push((
            "pocket-has-no-second-part",
            pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[0]),
            second_file("j"),
        ));
        let mut p = pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[0, 1]);
        p.machine.travel = [40.0, 300.0];
        all.push(("pocket-wider-than-the-machine-travels", p, stock_file("j")));
        // The holder and the Z travel: how far the bit sticks out, said;
        // a bit too short for the holder, found by the simulation; a file
        // that spans more height than the bit can reach, refused.
        let held = |mut p: Project| {
            p.machine.holder_diameter = Some(20.0);
            p.machine.holder_above_bed = Some(150.0);
            p.machine.min_grip = Some(8.0);
            p
        };
        let p = held(pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[0, 1]));
        all.push(("pocket-holder-and-z-travel-set", p, stock_file("j")));
        let mut p = held(pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[0]));
        (p.tools[0].length, p.tools[0].flute_length) = (Some(10.5), Some(2.5));
        p.machine.holder_above_bed = Some(140.0);
        all.push(("pocket-bit-too-short-for-the-holder", p, stock_file("j")));
        let mut p = held(pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[0]));
        p.machine.travel_z = 5.0;
        all.push(("pocket-holder-cannot-reach-the-floor", p, stock_file("j")));
        let mut p = pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[0]);
        p.design = None;
        all.push(("pocket-without-a-drawing", p, stock_file("j")));
        let mut p = pocket(pocket_task(2.5, 0.0, offset, longer, &one), &[0]);
        p.tools[0].flute_length = Some(2.0);
        all.push(("pocket-deeper-than-the-flutes", p, stock_file("j")));
        all.push((
            "pocket-row-for-adaptive-clearing",
            pocket_on_profile("adaptive", Some(true)),
            stock_file("j"),
        ));
        let mut p = pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[0]);
        p.steps[0].cut_overrides.insert(
            "t-endmill".into(),
            crate::project::CutOverride {
                stepover: Some(5.0),
                ..Default::default()
            },
        );
        all.push(("pocket-stepover-wider-than-the-tool", p, stock_file("j")));
        let mut p = pocket(pocket_task(2.0, 0.0, offset, longer, &one), &[0]);
        p.tools[0].cutting[0].rpm = 30000;
        all.push(("pocket-faster-than-the-spindle", p, stock_file("j")));

        // Contours: outside, inside and on the outline, with and without
        // tabs, through the stock or to a depth, from the surface or from a
        // start depth, with an end mill or a V-bit, round shapes and along
        // open lines.
        let (outside, inside, on) = (Side::Outside, Side::Inside, Side::On);
        let contour = |task: Task, ids: &[u32], thickness: f64| {
            let mut p = op_project(task);
            p.steps[0].region_ids = ids.to_vec();
            p.base.thickness = thickness;
            p
        };
        all.push((
            "contour-outside-through-tabs",
            tabbed_through(outside),
            stock_file("j"),
        ));
        let mut p = tabbed_through(outside);
        square_hole(&mut p, 10.0);
        p.steps[0].region_ids = vec![0, 1];
        all.push((
            "contour-outside-through-tabs-hole-two-shapes",
            p,
            stock_file("j"),
        ));
        let mut p = tabbed_through(inside);
        square_hole(&mut p, 10.0);
        all.push(("contour-inside-through-tabs-island", p, stock_file("j")));
        all.push((
            "contour-outside-through-no-tabs",
            contour(
                contour_task(outside, None, 0.0, false, "t-endmill"),
                &[0, 1],
                6.0,
            ),
            stock_file("j"),
        ));
        all.push((
            "contour-outside-through-start-depth-tabs",
            contour(
                contour_task(outside, None, 2.0, true, "t-endmill"),
                &[0, 1],
                6.0,
            ),
            stock_file("j"),
        ));
        all.push((
            "contour-inside-depth-start-depth",
            contour(
                contour_task(inside, Some(4.0), 1.5, false, "t-endmill"),
                &[0, 1],
                10.0,
            ),
            stock_file("j"),
        ));
        all.push((
            "contour-inside-depth-start-depth-tabs",
            contour(
                contour_task(inside, Some(4.0), 1.5, true, "t-endmill"),
                &[0],
                10.0,
            ),
            stock_file("j"),
        ));
        all.push((
            "contour-outside-depth-tabs",
            contour(
                contour_task(outside, Some(3.0), 0.0, true, "t-endmill"),
                &[0, 1],
                10.0,
            ),
            stock_file("j"),
        ));
        all.push((
            "contour-outside-circle-start-depth",
            with_shapes(
                contour(
                    contour_task(outside, Some(3.0), 1.0, false, "t-endmill"),
                    &[],
                    10.0,
                ),
                vec![round_shape(2, [30.0, 20.0], 20.0)],
                &[2],
            ),
            stock_file("j"),
        ));
        all.push((
            "contour-on-the-outlines",
            contour(
                contour_task(on, Some(2.0), 0.0, false, "t-endmill"),
                &[0, 1],
                18.0,
            ),
            stock_file("j"),
        ));
        all.push((
            "contour-on-the-outlines-through-tabs",
            contour(contour_task(on, None, 0.0, true, "t-endmill"), &[0], 6.0),
            stock_file("j"),
        ));
        all.push((
            "contour-open-line",
            line_contour(Some(2.0), 0.0, false, "t-endmill"),
            stock_file("j"),
        ));
        let mut p = line_contour(Some(3.0), 1.0, false, "t-endmill");
        p.base.thickness = 10.0;
        all.push(("contour-open-line-start-depth", p, stock_file("j")));
        let mut p = line_contour(None, 0.0, false, "t-endmill");
        p.base.thickness = 6.0;
        all.push(("contour-open-line-through", p, stock_file("j")));
        all.push((
            "contour-open-line-through-closing-round",
            with_line(
                contour(
                    contour_task(outside, None, 0.0, false, "t-endmill"),
                    &[],
                    6.0,
                ),
                vec![
                    [10.0, 10.0],
                    [30.0, 10.0],
                    [30.0, 30.0],
                    [20.0, 30.0],
                    [20.0, 5.0],
                ],
                &[5],
            ),
            stock_file("j"),
        ));
        all.push((
            "contour-shapes-and-open-line-through-tabs",
            with_line(
                tabbed_through(outside),
                vec![[8.0, 32.0], [50.0, 32.0]],
                &[0, 5],
            ),
            stock_file("j"),
        ));
        all.push((
            "contour-v-bit-on-the-outline",
            engraving(on, Some(2.0), 0.0, false),
            stock_file("j"),
        ));
        let mut p = engraving(outside, Some(3.0), 1.0, false);
        p.base.thickness = 8.0;
        all.push(("contour-v-bit-outside-start-depth", p, stock_file("j")));
        let mut p = engraving(inside, Some(1.5), 0.0, false);
        p.steps[0].region_ids = vec![0, 1];
        all.push(("contour-v-bit-inside-two-shapes", p, stock_file("j")));
        all.push((
            "contour-v-bit-open-line",
            line_contour(Some(1.5), 0.0, false, "t-vbit"),
            stock_file("j"),
        ));
        let mut p = line_contour(Some(2.5), 1.0, false, "t-vbit");
        p.base.thickness = 8.0;
        all.push(("contour-v-bit-open-line-start-depth", p, stock_file("j")));
        all.push((
            "contour-through-tabs-and-a-part-too-small-for-them",
            with_shapes(
                tabbed_through(outside),
                vec![shape(
                    2,
                    crate::geom::fixtures::rect(51.0, 25.0, 55.0, 29.0),
                )],
                &[0, 2],
            ),
            stock_file("j"),
        ));
        let mut p = contour(
            contour_task(outside, Some(3.0), 0.0, false, "t-endmill"),
            &[0],
            18.0,
        );
        square_hole(&mut p, 2.0);
        all.push((
            "contour-outside-hole-too-small-to-enter",
            p,
            stock_file("j"),
        ));
        all.push((
            "contour-inside-neck-too-narrow-to-enter",
            with_shapes(
                contour(
                    contour_task(inside, Some(3.0), 0.0, false, "t-endmill"),
                    &[],
                    18.0,
                ),
                vec![neck()],
                &[2],
            ),
            stock_file("j"),
        ));
        let mut p = contour(
            contour_task(outside, Some(3.0), 0.0, true, "t-endmill"),
            &[0, 1],
            18.0,
        );
        p.setup.finish_allowance = 0.0;
        all.push(("contour-outside-no-finish", p, stock_file("j")));
        // 5 mm wide: room for the end mill, and none for it a finishing
        // allowance further in.
        let mut p = with_shapes(
            contour(
                contour_task(inside, Some(3.0), 1.0, false, "t-endmill"),
                &[],
                18.0,
            ),
            vec![shape(
                2,
                crate::geom::fixtures::rect(10.0, 30.0, 40.0, 35.0),
            )],
            &[2],
        );
        p.setup.finish_allowance = 1.0;
        all.push((
            "contour-inside-no-room-for-the-finishing-pass",
            p,
            stock_file("j"),
        ));
        // 3.5 mm from the rectangle: room for the end mill to pass, and none
        // for it a finishing allowance further out.
        let mut p = with_shapes(
            contour(
                contour_task(outside, Some(3.0), 0.0, false, "t-endmill"),
                &[],
                18.0,
            ),
            vec![shape(2, crate::geom::fixtures::rect(38.5, 5.0, 50.0, 25.0))],
            &[0, 2],
        );
        p.setup.finish_allowance = 1.0;
        all.push((
            "contour-outside-finishing-pass-would-close-the-way",
            p,
            stock_file("j"),
        ));
        let mut p = contour(
            contour_task(outside, Some(6.0), 0.0, false, "t-endmill"),
            &[0],
            18.0,
        );
        p.tools[0].flute_length = Some(5.0);
        all.push(("contour-deeper-than-the-flutes", p, stock_file("j")));
        all.push((
            "contour-tool-missing",
            contour(
                contour_task(outside, Some(2.0), 0.0, false, "t-gone"),
                &[0],
                18.0,
            ),
            stock_file("j"),
        ));
        let mut p = engraving(on, Some(3.0), 0.0, false);
        p.tools[1].diameter = 3.0;
        all.push(("contour-v-bit-deeper-than-its-cone", p, stock_file("j")));
        all.push((
            "contour-shapes-too-close",
            with_shapes(
                contour(
                    contour_task(outside, Some(3.0), 0.0, false, "t-endmill"),
                    &[],
                    18.0,
                ),
                vec![squeezed()],
                &[0, 2],
            ),
            stock_file("j"),
        ));
        all.push((
            "contour-too-wide-to-run-inside",
            with_shapes(
                contour(
                    contour_task(inside, Some(1.0), 0.0, false, "t-endmill"),
                    &[],
                    18.0,
                ),
                vec![strip()],
                &[2],
            ),
            stock_file("j"),
        ));
        all.push((
            "contour-starts-below-its-depth",
            contour(
                contour_task(outside, Some(2.0), 3.0, false, "t-endmill"),
                &[0],
                18.0,
            ),
            stock_file("j"),
        ));
        all.push((
            "contour-deeper-than-the-stock",
            contour(
                contour_task(outside, Some(20.0), 0.0, false, "t-endmill"),
                &[0],
                18.0,
            ),
            stock_file("j"),
        ));
        all.push((
            "contour-v-bit-through-with-tabs",
            engraving(on, None, 0.0, true),
            stock_file("j"),
        ));
        all.push((
            "contour-v-bit-deeper-than-the-stock",
            engraving(on, Some(20.0), 0.0, false),
            stock_file("j"),
        ));
        all.push((
            "contour-v-bit-to-a-depth-with-tabs",
            engraving(on, Some(2.0), 0.0, true),
            stock_file("j"),
        ));
        // Through with tabs, on one part too small for any.
        all.push((
            "contour-through-tabs-on-a-part-too-small-for-them",
            with_shapes(
                tabbed_through(outside),
                vec![shape(
                    2,
                    crate::geom::fixtures::rect(51.0, 25.0, 55.0, 29.0),
                )],
                &[2],
            ),
            stock_file("j"),
        ));
        // Tabs no thicker than half of what is cut: 1.5 mm deep, and 1 mm
        // left to cut through below a start 5 mm down.
        all.push((
            "contour-shallow-cut-with-thinner-tabs",
            contour(
                contour_task(outside, Some(1.5), 0.0, true, "t-endmill"),
                &[0],
                18.0,
            ),
            stock_file("j"),
        ));
        all.push((
            "contour-through-from-a-deep-start-with-thinner-tabs",
            contour(
                contour_task(outside, None, 5.0, true, "t-endmill"),
                &[0],
                6.0,
            ),
            stock_file("j"),
        ));

        // Chamfers: a V-bit and a corner-rounding bit, outside and inside,
        // from the surface and from a start depth, in one layer and in
        // several.
        let chamfer = |task: Task, ids: &[u32]| {
            let mut p = op_project(task);
            p.steps[0].region_ids = ids.to_vec();
            p
        };
        let with_fillet = |mut p: Project| {
            p.tools.push(crate::tools::fixtures::fillet_bit());
            p
        };
        all.push((
            "chamfer-v-bit-outside-two-shapes",
            chamfer(chamfer_task(outside, 1.5, 0.0, "t-vbit"), &[0, 1]),
            stock_file("j"),
        ));
        all.push((
            "chamfer-v-bit-outside-start-depth-two-shapes",
            chamfer(chamfer_task(outside, 1.0, 2.0, "t-vbit"), &[0, 1]),
            stock_file("j"),
        ));
        let mut p = chamfer(chamfer_task(inside, 4.0, 0.0, "t-vbit"), &[0]);
        p.tools[1].flute_length = Some(5.0);
        p.tools.push(wide_v_bit());
        all.push(("chamfer-v-bit-inside-in-layers", p, stock_file("j")));
        let mut p = chamfer(chamfer_task(outside, 2.0, 1.0, "t-vbit"), &[0]);
        p.tools[1].diameter = 3.175;
        p.tools[1].tip_angle = Some(90.0);
        p.tools[1].flute_length = Some(1.54);
        all.push((
            "chamfer-small-v-bit-in-layers-start-depth",
            p,
            stock_file("j"),
        ));
        let mut p = chamfer(chamfer_task(outside, 1.5, 0.0, "t-vbit"), &[0]);
        if let Task::Chamfer { tip_clearance, .. } = &mut p.steps[0].task {
            *tip_clearance = 0.5;
        }
        all.push(("chamfer-v-bit-tip-clearance", p, stock_file("j")));
        all.push((
            "chamfer-rounding-inside-start-depth",
            with_fillet(chamfer(chamfer_task(inside, 0.5, 2.0, "t-fillet"), &[0])),
            stock_file("j"),
        ));
        all.push((
            "chamfer-rounding-outside-circle",
            with_shapes(
                with_fillet(chamfer(chamfer_task(outside, 0.5, 0.0, "t-fillet"), &[])),
                vec![round_shape(2, [30.0, 20.0], 20.0)],
                &[2],
            ),
            stock_file("j"),
        ));
        let mut p = chamfer(chamfer_task(outside, 3.0, 0.0, "t-vbit"), &[0]);
        p.base.thickness = 2.0;
        all.push(("chamfer-deeper-than-the-stock", p, stock_file("j")));
        all.push((
            "chamfer-v-bit-inside-a-narrow-shape-in-layers",
            chamfer(chamfer_task(inside, 6.0, 0.0, "t-vbit"), &[1]),
            stock_file("j"),
        ));
        let mut p = with_shapes(
            chamfer(chamfer_task(outside, 6.0, 0.0, "t-vbit"), &[]),
            vec![strip()],
            &[2],
        );
        p.tools[1].flute_length = Some(5.0);
        all.push(("chamfer-bevel-wider-than-the-shape", p, stock_file("j")));
        all.push((
            "chamfer-rounding-inside-a-shape-too-small",
            with_shapes(
                with_fillet(chamfer(chamfer_task(inside, 0.5, 0.0, "t-fillet"), &[])),
                vec![strip()],
                &[2],
            ),
            stock_file("j"),
        ));
        all.push((
            "chamfer-with-an-end-mill",
            chamfer(chamfer_task(outside, 1.0, 0.0, "t-endmill"), &[0]),
            stock_file("j"),
        ));
        let mut p = with_fillet(chamfer(chamfer_task(outside, 0.5, 0.0, "t-fillet"), &[0]));
        p.tools[2].corner_radius = None;
        all.push((
            "chamfer-rounding-bit-without-a-corner-radius",
            p,
            stock_file("j"),
        ));

        // Drillings: a drill and an end mill, through the stock and to a
        // depth, from the surface and from a start depth, with and without
        // a wait between pecks.
        let (point_depth, full_width) = (DrillDepth::Point, DrillDepth::FullWidth);
        all.push((
            "drill-through",
            golden_drilling(None, point_depth, 0.0, 0, "t-drill"),
            stock_file("j"),
        ));
        all.push((
            "drill-depth-of-the-point",
            golden_drilling(Some(5.0), point_depth, 0.0, 0, "t-drill"),
            stock_file("j"),
        ));
        all.push((
            "drill-depth-of-the-full-width-wait",
            golden_drilling(Some(5.0), full_width, 0.0, 1, "t-drill"),
            stock_file("j"),
        ));
        all.push((
            "drill-start-depth-wait",
            golden_drilling(Some(6.0), point_depth, 2.0, 2, "t-drill"),
            stock_file("j"),
        ));
        all.push((
            "drill-through-start-depth",
            golden_drilling(None, point_depth, 3.0, 0, "t-drill"),
            stock_file("j"),
        ));
        all.push((
            "drill-end-mill-start-depth-wait",
            golden_drilling(Some(5.0), point_depth, 1.5, 2, "t-endmill"),
            stock_file("j"),
        ));
        all.push((
            "drill-end-mill-through",
            golden_drilling(None, full_width, 0.0, 0, "t-endmill"),
            stock_file("j"),
        ));
        all.push((
            "drill-shallower-than-the-point",
            golden_drilling(Some(0.5), point_depth, 0.0, 0, "t-drill"),
            stock_file("j"),
        ));
        all.push((
            "drill-shapes-not-drawn-as-drilled",
            with_shapes(
                golden_drilling(Some(4.0), point_depth, 0.0, 0, "t-drill"),
                vec![
                    round_shape(13, [20.0, 32.0], 5.0),
                    shape(
                        15,
                        vec![
                            [10.0, 10.0],
                            [30.0, 10.0],
                            [30.0, 14.0],
                            [14.0, 14.0],
                            [14.0, 26.0],
                            [30.0, 26.0],
                            [30.0, 30.0],
                            [10.0, 30.0],
                        ],
                    ),
                    DesignRegion {
                        holes: vec![crate::geom::fixtures::rect_cw(20.0, 15.0, 30.0, 25.0)],
                        ..shape(16, crate::geom::fixtures::rect(10.0, 10.0, 40.0, 30.0))
                    },
                    round_shape(17, [50.0, 30.0], 6.0),
                    round_shape(18, [52.0, 20.0], 6.0),
                    round_shape(19, [55.0, 20.0], 6.0),
                ],
                &[0, 10, 11, 12, 13, 15, 16, 17, 18, 19],
            ),
            stock_file("j"),
        ));
        let mut p = golden_drilling(Some(9.0), point_depth, 6.0, 0, "t-drill");
        p.base.thickness = 12.0;
        p.tools[2].flute_length = Some(5.0);
        p.tools[2].shank_diameter = 3.175;
        all.push(("drill-shank-below-the-surface", p, stock_file("j")));
        let mut p = golden_drilling(Some(9.0), point_depth, 0.0, 0, "t-drill");
        p.base.thickness = 12.0;
        p.tools[2].flute_length = Some(5.0);
        all.push(("drill-cutting-edges-too-short", p, stock_file("j")));
        let mut p = golden_drilling(Some(9.0), point_depth, 0.0, 0, "t-drill");
        p.base.thickness = 12.0;
        p.tools[2].flute_length = None;
        p.tools[2].shoulder_length = Some(6.0);
        p.tools[2].shank_diameter = 3.175;
        all.push(("drill-shank-into-the-hole", p, stock_file("j")));
        all.push((
            "drill-point-out-of-the-stock",
            golden_drilling(Some(7.5), full_width, 0.0, 0, "t-drill"),
            stock_file("j"),
        ));
        all.push((
            "drill-starts-below-its-point",
            golden_drilling(Some(3.0), point_depth, 3.5, 0, "t-drill"),
            stock_file("j"),
        ));
        all.push((
            "drill-as-deep-as-the-stock",
            golden_drilling(Some(8.0), point_depth, 0.0, 0, "t-drill"),
            stock_file("j"),
        ));

        // Facings: the whole stock and the rectangle round shapes, from
        // above the surface and from a start depth, and from the list.
        let facing = |task: Task, ids: &[u32]| {
            let mut p = op_project(task);
            p.steps[0].region_ids = ids.to_vec();
            p
        };
        all.push((
            "facing-whole-stock-from-above",
            facing(facing_task(1.0, 0.5, 0.0, 0.0, raster, longer), &[]),
            stock_file("j"),
        ));
        all.push((
            "facing-shapes-in-rings-with-a-margin",
            facing(facing_task(0.0, 1.0, 0.0, 3.0, offset, longer), &[0, 1]),
            stock_file("j"),
        ));
        all.push((
            "facing-start-depth-along-x",
            facing(
                facing_task(0.0, 2.0, 1.0, 2.0, raster, PassDirection::X),
                &[0],
            ),
            stock_file("j"),
        ));
        all.push((
            "facing-ends-above-the-surface",
            facing(
                facing_task(3.0, -1.0, 0.0, 1.0, raster, PassDirection::Y),
                &[0, 1],
            ),
            stock_file("j"),
        ));
        all.push((
            "facing-from-the-list-after-a-glue-up",
            faced_after_glue(),
            stock_file("trim"),
        ));
        all.push((
            "facing-from-the-list-as-measured",
            faced_after_glue(),
            Golden::File("trim", Part::Pocket, Some(2.5)),
        ));
        all.push((
            "facing-from-a-start-depth-and-above",
            facing(facing_task(1.0, 2.0, 1.0, 0.0, raster, longer), &[0]),
            stock_file("j"),
        ));
        all.push((
            "facing-nothing-to-face",
            facing(facing_task(0.0, 0.0, 0.0, 0.0, raster, longer), &[0]),
            stock_file("j"),
        ));
        all.push((
            "facing-as-deep-as-the-stock",
            facing(facing_task(0.0, 18.0, 0.0, 0.0, raster, longer), &[0]),
            stock_file("j"),
        ));
        let mut p = facing(facing_task(0.0, 0.0, 0.0, 0.0, raster, longer), &[0]);
        if let Task::Facing { above_auto, .. } = &mut p.steps[0].task {
            *above_auto = true;
        }
        all.push((
            "facing-from-the-list-with-nothing-glued",
            p,
            stock_file("j"),
        ));

        // V-carve inlays, both files: with an end mill, two or none, with
        // relief, cut out of a larger board, into a lower surface.
        all.push(("vcarve-pocket", vcarve_project(true), stock_file("j")));
        all.push(("vcarve-plug", vcarve_project(true), second_file("j")));
        all.push(("vcarve-plug-holder-set", held(vcarve_project(true)), second_file("j")));
        all.push((
            "vcarve-v-bit-alone-pocket",
            vcarve_project(false),
            stock_file("j"),
        ));
        all.push((
            "vcarve-v-bit-alone-plug",
            vcarve_project(false),
            second_file("j"),
        ));
        let mut p = with_big(vcarve_project(true));
        set_clearing(&mut p, &two);
        all.push(("vcarve-two-end-mills-pocket", p.clone(), stock_file("j")));
        all.push(("vcarve-two-end-mills-plug", p, second_file("j")));
        let mut p = vcarve_project(true);
        if let Task::Vcarve { relief, tuning, .. } = &mut p.steps[0].task {
            *relief = true;
            tuning.floor_ridge = 0.05;
            tuning.relief_keep = 0.3;
        }
        all.push((
            "vcarve-fine-floor-relief-pocket",
            p.clone(),
            stock_file("j"),
        ));
        all.push(("vcarve-fine-floor-relief-plug", p, second_file("j")));
        let mut p = vcarve_project(true);
        set_cut_out(&mut p, true, true);
        all.push(("vcarve-cut-out-tabs-plug", p, second_file("j")));
        let mut p = with_big(vcarve_project(true));
        set_cut_out(&mut p, true, false);
        p.steps[0].cut_out_tool_id = Some("t-big".into());
        all.push(("vcarve-cut-out-by-a-chosen-tool-plug", p, second_file("j")));
        let mut p = vcarve_project(true);
        p.base.thickness = 12.0;
        set_inlay_start(&mut p, 3.0);
        all.push(("vcarve-start-depth-pocket", p.clone(), stock_file("j")));
        all.push(("vcarve-start-depth-plug", p, second_file("j")));
        let p = with_shapes(
            vcarve_project(true),
            vec![
                shape(2, crate::geom::fixtures::rect(8.0, 30.0, 32.0, 32.0)),
                round_shape(3, [53.0, 30.0], 8.0),
            ],
            &[0, 1, 2, 3],
        );
        all.push(("vcarve-narrow-and-round-pocket", p.clone(), stock_file("j")));
        all.push(("vcarve-narrow-and-round-plug", p, second_file("j")));
        let mut p = vcarve_project(true);
        if let Task::Vcarve { vbit_tool_id, .. } = &mut p.steps[0].task {
            *vbit_tool_id = None;
        }
        all.push(("vcarve-no-v-bit", p, stock_file("j")));
        let mut p = vcarve_project(true);
        if let Task::Vcarve { plug_margin, .. } = &mut p.steps[0].task {
            *plug_margin = 0.5;
        }
        all.push(("vcarve-plug-margin-too-small", p, second_file("j")));
        // The large end mill clears a round floor all but whole.
        let mut p = with_shapes(
            with_big(vcarve_project(true)),
            vec![round_shape(2, [30.0, 20.0], 24.0)],
            &[2],
        );
        set_clearing(&mut p, &two);
        all.push((
            "vcarve-round-two-end-mills-pocket",
            p.clone(),
            stock_file("j"),
        ));
        all.push(("vcarve-round-two-end-mills-plug", p, second_file("j")));
        let mut p = vcarve_project(false);
        set_cut_out(&mut p, true, false);
        all.push(("vcarve-cut-out-without-an-end-mill", p, second_file("j")));
        let mut p = vcarve_project(true);
        p.tools[0].flute_length = Some(1.0);
        all.push(("vcarve-deeper-than-the-flutes", p, stock_file("j")));
        let mut p = vcarve_project(true);
        if let Task::Vcarve { plug_thickness, .. } = &mut p.steps[0].task {
            *plug_thickness = 3.0;
        }
        all.push(("vcarve-plug-board-too-thin", p, second_file("j")));
        // The small end mill takes only the corners of a large floor.
        let mut p = with_shapes(
            with_big(vcarve_project(true)),
            vec![shape(2, crate::geom::fixtures::rect(5.0, 5.0, 55.0, 35.0))],
            &[2],
        );
        set_clearing(&mut p, &two);
        all.push((
            "vcarve-large-floor-two-end-mills-pocket",
            p,
            stock_file("j"),
        ));
        let mut p = with_big(vcarve_project(true));
        set_cut_out(&mut p, true, false);
        p.steps[0].cut_out_tool_id = Some("t-big".into());
        p.tools[2].flute_length = Some(3.0);
        all.push(("vcarve-cut-out-tool-too-short", p, second_file("j")));
        let mut p = vcarve_project(true);
        p.tools[1].diameter = 2.0;
        all.push(("vcarve-v-bit-too-narrow-for-the-depth", p, stock_file("j")));

        // Flat inlays, both files: loose inserts cut by one end mill or
        // mirrored after a longer one, with and without tabs; one plug on a
        // backer, cut out of a larger board or not; into a lower surface.
        let set_tabs = |p: &mut Project, on: bool| {
            if let Task::Flat { tabs, .. } = &mut p.steps[0].task {
                *tabs = on;
            }
        };
        let backer = || {
            let mut p = project();
            if let Task::Flat { insert_style, .. } = &mut p.steps[0].task {
                *insert_style = InsertStyle::Backer;
            }
            p
        };
        all.push(("flat-loose-pocket", project(), stock_file("j")));
        all.push(("flat-loose-insert", project(), second_file("j")));
        let mut p = project();
        set_tabs(&mut p, true);
        square_hole(&mut p, 10.0);
        all.push(("flat-loose-tabs-hole-pocket", p.clone(), stock_file("j")));
        all.push(("flat-loose-tabs-hole-insert", p, second_file("j")));
        all.push((
            "flat-loose-mirrored-pocket",
            short_and_long(),
            stock_file("j"),
        ));
        all.push((
            "flat-loose-mirrored-insert",
            short_and_long(),
            second_file("j"),
        ));
        let mut p = short_and_long();
        set_tabs(&mut p, true);
        all.push(("flat-loose-mirrored-tabs-insert", p, second_file("j")));
        let mut p = project();
        p.base.thickness = 12.0;
        set_inlay_start(&mut p, 2.5);
        all.push(("flat-loose-start-depth-pocket", p, stock_file("j")));
        all.push(("flat-backer-pocket", backer(), stock_file("j")));
        all.push(("flat-backer-plug", backer(), second_file("j")));
        let mut p = backer();
        set_cut_out(&mut p, true, true);
        all.push(("flat-backer-cut-out-tabs-plug", p, second_file("j")));
        let mut p = with_big(backer());
        set_clearing(&mut p, &two);
        set_cut_out(&mut p, true, false);
        all.push((
            "flat-backer-two-end-mills-pocket",
            p.clone(),
            stock_file("j"),
        ));
        all.push((
            "flat-backer-two-end-mills-cut-out-plug",
            p,
            second_file("j"),
        ));
        let mut p = backer();
        p.base.thickness = 12.0;
        set_inlay_start(&mut p, 2.0);
        all.push(("flat-backer-start-depth-pocket", p.clone(), stock_file("j")));
        all.push(("flat-backer-start-depth-plug", p, second_file("j")));
        let mut p = project();
        if let Task::Flat { insert_margin, .. } = &mut p.steps[0].task {
            *insert_margin = 2.0;
        }
        all.push(("flat-insert-margin-too-small", p, second_file("j")));
        all.push((
            "flat-backer-shape-narrower-than-the-tool-plug",
            with_shapes(backer(), vec![squeezed()], &[0, 1, 2]),
            second_file("j"),
        ));
        all.push((
            "flat-backer-shapes-too-close",
            with_shapes(
                backer(),
                vec![shape(2, crate::geom::fixtures::rect(36.0, 5.0, 46.0, 25.0))],
                &[0, 2],
            ),
            second_file("j"),
        ));
        let mut p = with_big(backer());
        set_cut_out(&mut p, true, true);
        p.steps[0].cut_out_tool_id = Some("t-big".into());
        all.push((
            "flat-backer-cut-out-by-a-wider-tool-plug",
            p,
            second_file("j"),
        ));
        let mut p = project();
        if let Task::Flat {
            insert_thickness, ..
        } = &mut p.steps[0].task
        {
            *insert_thickness = 1.5;
        }
        all.push(("flat-insert-thinner-than-the-pocket", p, second_file("j")));
        let mut p = project();
        p.tools[0].flute_length = Some(3.0);
        all.push((
            "flat-loose-end-mill-too-short-for-the-inserts",
            p,
            second_file("j"),
        ));
        let mut p = project();
        p.base.thickness = 4.0;
        set_inlay_start(&mut p, 2.5);
        all.push(("flat-start-depth-through-the-board", p, stock_file("j")));
        let apart = || shape(2, crate::geom::fixtures::rect(36.0, 5.0, 46.0, 25.0));
        all.push((
            "flat-loose-inserts-too-close",
            with_shapes(project(), vec![apart()], &[0, 2]),
            second_file("j"),
        ));
        all.push((
            "flat-loose-mirrored-inserts-too-close",
            with_shapes(short_and_long(), vec![apart()], &[0, 2]),
            second_file("j"),
        ));
        let mut p = project();
        if let Task::Flat { pocket_depth, .. } = &mut p.steps[0].task {
            *pocket_depth = 18.0;
        }
        all.push(("flat-pocket-as-deep-as-the-stock", p, stock_file("j")));

        // Files of several steps.
        all.push((
            "joined-pocket-contour-chamfer",
            three_ops(),
            Golden::Joined(&["j", "c", "v"]),
        ));
        all.push((
            "joined-pocket-contour-chamfer-holder-set",
            held(three_ops()),
            Golden::Joined(&["j", "c", "v"]),
        ));
        all.push((
            "joined-chamfer-then-pocket",
            three_ops(),
            Golden::Joined(&["v", "j"]),
        ));
        let mut p = three_ops();
        p.tool_numbers = [("t-vbit".to_string(), 4), ("t-endmill".to_string(), 2)].into();
        all.push(("joined-numbered-tools", p, Golden::Joined(&["j", "c", "v"])));
        let mut p = three_ops();
        p.steps[2].task = facing_task(4.0, 0.0, 0.0, 3.0, raster, longer);
        all.push((
            "joined-facing-above-after-a-pocket",
            p,
            Golden::Joined(&["j", "v"]),
        ));
        let mut p = golden_drilling(Some(3.0), point_depth, 0.0, 1, "t-endmill");
        let drilled = golden_drilling(Some(5.0), point_depth, 0.0, 2, "t-drill")
            .steps
            .remove(0);
        p.steps.push(Step {
            id: "k".into(),
            ..drilled
        });
        all.push(("joined-two-drillings", p, Golden::Joined(&["j", "k"])));
        let mut p = vcarve_project(true);
        let recess = another_step(
            &p,
            "k",
            "Recess",
            pocket_task(1.5, 0.0, offset, longer, &one),
        );
        p.steps.push(Step {
            region_ids: vec![1],
            ..recess
        });
        all.push((
            "joined-pocket-and-v-carve-pocket",
            p,
            Golden::Joined(&["k", "j"]),
        ));
        let mut p = three_ops();
        p.steps[2].task = chamfer_task(inside, 1.0, 0.0, "t-endmill");
        all.push(("joined-with-a-step-refused", p, Golden::Joined(&["j", "v"])));
        all.push(("joined-of-nothing", three_ops(), Golden::Joined(&[])));
        let mut p = three_ops();
        p.steps[1].cut_overrides.insert(
            "t-endmill".into(),
            crate::project::CutOverride {
                rpm: Some(10000),
                ..Default::default()
            },
        );
        all.push((
            "joined-one-tool-at-another-speed",
            p,
            Golden::Joined(&["j", "c"]),
        ));
        let mut p = three_ops();
        p.steps[2].task = facing_task(4.0, 0.0, 0.0, 3.0, raster, longer);
        all.push((
            "joined-facing-above-after-two-steps",
            p,
            Golden::Joined(&["j", "c", "v"]),
        ));

        // A project as the app writes it, every file of it.
        let fixture = crate::project::project_from_file_json(include_str!(
            "../tests/fixtures/project-v4.json"
        ))
        .unwrap();
        all.push((
            "fixture-v4-vcarve-pocket",
            fixture.clone(),
            stock_file("j1"),
        ));
        all.push(("fixture-v4-vcarve-plug", fixture.clone(), second_file("j1")));
        all.push((
            "fixture-v4-flat-backer-pocket",
            fixture.clone(),
            stock_file("j2"),
        ));
        all.push((
            "fixture-v4-flat-backer-plug",
            fixture.clone(),
            second_file("j2"),
        ));
        // With the rows its tools lack for its stock and its plug's material.
        let mut fixture = fixture;
        for tool in &mut fixture.tools {
            let mut row = CuttingSettings::new(Material::HARDWOOD, 12000, 500.0, 150.0, 0.2, 1.0);
            if tool.kind == ToolKind::FlatEnd {
                row = tool.cutting[0].clone();
                row.material = Material::SOFTWOOD;
            }
            tool.cutting.push(row);
        }
        all.push((
            "fixture-v4-with-rows-vcarve-pocket",
            fixture.clone(),
            stock_file("j1"),
        ));
        all.push((
            "fixture-v4-with-rows-vcarve-plug",
            fixture.clone(),
            second_file("j1"),
        ));
        all.push((
            "fixture-v4-with-rows-flat-backer-plug",
            fixture,
            second_file("j2"),
        ));

        // Steps that have no file.
        all.push(("glue-up-by-hand", faced_after_glue(), stock_file("glue")));
        all.push(("no-such-step", project(), stock_file("gone")));
        all
    }

    /// The builds of `golden_builds` that are meant to be refused. Every
    /// other one is meant to be built: one refused by a slip in its project,
    /// a wrong id or a missing tool, would have its refusal hashed and guard
    /// nothing.
    const GOLDEN_REFUSALS: &[&str] = &[
        "pocket-too-narrow-for-tool",
        "pocket-only-an-open-line",
        "pocket-no-tool",
        "pocket-no-shapes",
        "pocket-starts-below-its-floor",
        "pocket-starts-below-the-stock",
        "pocket-has-no-second-part",
        "pocket-wider-than-the-machine-travels",
        "pocket-holder-cannot-reach-the-floor",
        "pocket-without-a-drawing",
        "pocket-deeper-than-the-flutes",
        "pocket-row-for-adaptive-clearing",
        "pocket-stepover-wider-than-the-tool",
        "pocket-faster-than-the-spindle",
        "contour-deeper-than-the-flutes",
        "contour-tool-missing",
        "contour-v-bit-deeper-than-its-cone",
        "contour-shapes-too-close",
        "contour-too-wide-to-run-inside",
        "contour-starts-below-its-depth",
        "contour-deeper-than-the-stock",
        "contour-v-bit-through-with-tabs",
        "contour-v-bit-deeper-than-the-stock",
        "contour-v-bit-to-a-depth-with-tabs",
        "chamfer-deeper-than-the-stock",
        "chamfer-bevel-wider-than-the-shape",
        "chamfer-rounding-inside-a-shape-too-small",
        "chamfer-with-an-end-mill",
        "chamfer-rounding-bit-without-a-corner-radius",
        "drill-cutting-edges-too-short",
        "drill-shank-into-the-hole",
        "drill-point-out-of-the-stock",
        "drill-starts-below-its-point",
        "drill-as-deep-as-the-stock",
        "facing-from-a-start-depth-and-above",
        "facing-nothing-to-face",
        "facing-as-deep-as-the-stock",
        "facing-from-the-list-with-nothing-glued",
        "vcarve-no-v-bit",
        "vcarve-plug-margin-too-small",
        "vcarve-cut-out-without-an-end-mill",
        "vcarve-deeper-than-the-flutes",
        "vcarve-plug-board-too-thin",
        "vcarve-cut-out-tool-too-short",
        "vcarve-v-bit-too-narrow-for-the-depth",
        "flat-insert-margin-too-small",
        "flat-backer-shapes-too-close",
        "flat-insert-thinner-than-the-pocket",
        "flat-loose-end-mill-too-short-for-the-inserts",
        "flat-start-depth-through-the-board",
        "flat-loose-inserts-too-close",
        "flat-loose-mirrored-inserts-too-close",
        "flat-pocket-as-deep-as-the-stock",
        "joined-with-a-step-refused",
        "joined-of-nothing",
        // The fixture as the app wrote it lacks rows for its V-bit and for
        // its plug's material; it is built with them below as well.
        "fixture-v4-vcarve-pocket",
        "fixture-v4-vcarve-plug",
        "fixture-v4-flat-backer-plug",
        "glue-up-by-hand",
        "no-such-step",
    ];

    /// Builds and simulates what a build of `golden_builds` asks for.
    fn golden_made(project: &Project, golden: &Golden) -> Result<Preview, Vec<String>> {
        match golden {
            Golden::File(step, part, standing) => preview_with(project, step, *part, *standing),
            Golden::Joined(steps) => preview_combined(
                project,
                &steps.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
            ),
        }
    }

    /// A length or a depth, mm, to a ten-thousandth: what is drawn and
    /// simulated does not hang on a number's last bits, which a machine's
    /// library may make otherwise.
    fn golden_mm(v: f64) -> String {
        let v = (v * 1e4).round() / 1e4;
        format!("{:.4}", if v == 0.0 { 0.0 } else { v })
    }

    fn golden_points(ring: &[Point]) -> String {
        ring.iter()
            .map(|q| format!("{},{}", golden_mm(q[0]), golden_mm(q[1])))
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn golden_regions(regions: &[Region]) -> Vec<String> {
        regions
            .iter()
            .flat_map(|r| {
                std::iter::once(format!("outer {}", golden_points(&r.outer)))
                    .chain(r.holes.iter().map(|h| format!("hole {}", golden_points(h))))
            })
            .collect()
    }

    /// Puts a part of a build's text: its heading after a group separator,
    /// and each of its items ended by a record separator. No file, message
    /// or number holds either character.
    fn golden_put(out: &mut String, heading: &str, items: impl IntoIterator<Item = String>) {
        out.push('\u{1d}');
        out.push_str(heading);
        out.push('\n');
        for item in items {
            out.push_str(&item);
            out.push_str("\u{1e}\n");
        }
    }

    /// Everything a build gives, as text: the file's G-code as written, what
    /// it says before cutting, its warnings and notes, the problems its
    /// simulation finds, and the rest of what is built of it (its board, its
    /// shapes as cut, the material it expects gone), in that order; or the
    /// reasons it is refused. Its stats are left out, being worked out from
    /// the G-code.
    fn golden_text(made: &Result<Preview, Vec<String>>) -> String {
        let mut out = String::new();
        let (built, problems) = match made {
            Err(reasons) => {
                golden_put(&mut out, "refused", reasons.iter().cloned());
                return out;
            }
            Ok(preview) => (&preview.built, &preview.problems),
        };
        let mm = golden_mm;
        golden_put(
            &mut out,
            "file",
            [format!("{:?}", built.part), built.file_name.clone()],
        );
        golden_put(&mut out, "gcode", [built.gcode.clone()]);
        golden_put(&mut out, "before", built.before.iter().cloned());
        golden_put(&mut out, "warnings", built.warnings.iter().cloned());
        golden_put(&mut out, "notes", built.notes.iter().cloned());
        golden_put(
            &mut out,
            "problems",
            problems
                .iter()
                .map(|p| format!("{}: {}", p.line, p.message)),
        );
        let Stock {
            width,
            height,
            thickness,
            through,
        } = built.stock;
        golden_put(
            &mut out,
            "stock",
            [width, height, thickness, through].map(mm),
        );
        let corners = |b: [f64; 4]| b.map(mm).join(" ");
        golden_put(
            &mut out,
            "board",
            [
                format!("piece {}", built.piece.map_or("-".into(), corners)),
                format!("cut width {}", built.cut_width.map_or("-".into(), mm)),
                format!("shapes {}", built.shapes.map_or("-".into(), corners)),
                format!(
                    "frame {}",
                    built.frame.map_or("-".into(), |f| format!(
                        "{} {}",
                        mm(f.mirror_x),
                        mm(f.offset_y)
                    ))
                ),
                format!(
                    "origin {}",
                    built.origin.map_or("-".into(), |o| golden_points(&[o]))
                ),
            ],
        );
        golden_put(
            &mut out,
            "flat fit",
            built.flat_fit.map(|f| {
                format!(
                    "gap {} to {}, interference {}, proud {}, removed {}, added {}, as drawn {}, interferes {}",
                    mm(f.gap_min),
                    mm(f.gap_max),
                    mm(f.interference_area),
                    mm(f.proud),
                    mm(f.removed_area),
                    mm(f.added_area),
                    f.as_drawn,
                    f.interferes
                )
            }),
        );
        golden_put(
            &mut out,
            "cuttable",
            built.cuttable.iter().map(|r| golden_points(r)),
        );
        golden_put(
            &mut out,
            "narrow",
            built.narrow.iter().map(|s| golden_points(s)),
        );
        golden_put(&mut out, "pocket", golden_regions(&built.pocket));
        let mut gone = Vec::new();
        if let Some(g) = &built.gone {
            for (regions, width, depth) in &g.strips {
                gone.push(format!("strip {} wide, {} deep", mm(*width), mm(*depth)));
                gone.extend(golden_regions(regions));
            }
            for (regions, depth) in &g.areas {
                gone.push(format!("area {} deep", mm(*depth)));
                gone.extend(golden_regions(regions));
            }
            for (lines, width, depth) in &g.lines {
                gone.push(format!("lines {} wide, {} deep", mm(*width), mm(*depth)));
                gone.extend(lines.iter().map(|l| golden_points(l)));
            }
        }
        golden_put(&mut out, "gone", gone);
        out
    }

    /// SHA-256 of `data`, in hex. The crate has no hash of its own that
    /// would do, and takes on no dependency for a test.
    fn sha256_hex(data: &[u8]) -> String {
        const K: [u32; 64] = [
            0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
            0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
            0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
            0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
            0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
            0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
            0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
            0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
            0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
            0xc67178f2,
        ];
        let mut h: [u32; 8] = [
            0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
            0x5be0cd19,
        ];
        let mut message = data.to_vec();
        message.push(0x80);
        while message.len() % 64 != 56 {
            message.push(0);
        }
        message.extend_from_slice(&(data.len() as u64 * 8).to_be_bytes());
        for block in message.chunks_exact(64) {
            let mut w = [0u32; 64];
            for i in 0..16 {
                w[i] = u32::from_be_bytes([
                    block[4 * i],
                    block[4 * i + 1],
                    block[4 * i + 2],
                    block[4 * i + 3],
                ]);
            }
            for i in 16..64 {
                let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
                let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
                w[i] = w[i - 16]
                    .wrapping_add(s0)
                    .wrapping_add(w[i - 7])
                    .wrapping_add(s1);
            }
            let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut k] = h;
            for i in 0..64 {
                let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
                let choice = (e & f) ^ (!e & g);
                let t1 = k
                    .wrapping_add(s1)
                    .wrapping_add(choice)
                    .wrapping_add(K[i])
                    .wrapping_add(w[i]);
                let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
                let majority = (a & b) ^ (a & c) ^ (b & c);
                let t2 = s0.wrapping_add(majority);
                k = g;
                g = f;
                f = e;
                e = d.wrapping_add(t1);
                d = c;
                c = b;
                b = a;
                a = t1.wrapping_add(t2);
            }
            for (sum, v) in h.iter_mut().zip([a, b, c, d, e, f, g, k]) {
                *sum = sum.wrapping_add(v);
            }
        }
        h.iter().map(|v| format!("{v:08x}")).collect()
    }

    #[test]
    fn the_hash_the_files_are_held_by_is_sha_256() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        // 56 bytes: the length no longer fits in the block, and takes another.
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        assert_eq!(
            sha256_hex(&[b'a'; 1_000_000]),
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
    }

    /// Where the hashes of the golden builds are kept.
    fn gcode_hashes_file() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/gcode-hashes.json")
    }

    /// The name of every build of `golden_builds` with its text, in the
    /// order of the list. Built on several threads at once, each build being
    /// a thing of its own. A build that panics has that for its text.
    fn golden_texts() -> Vec<(&'static str, String)> {
        use std::panic::{catch_unwind, AssertUnwindSafe};
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Mutex;

        let builds = golden_builds();
        let next = AtomicUsize::new(0);
        let texts: Mutex<Vec<String>> = Mutex::new(vec![String::new(); builds.len()]);
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(8));
        std::thread::scope(|scope| {
            for _ in 0..threads {
                std::thread::Builder::new()
                    .stack_size(32 << 20)
                    .spawn_scoped(scope, || loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some((_, project, golden)) = builds.get(i) else {
                            break;
                        };
                        let text = catch_unwind(AssertUnwindSafe(|| {
                            golden_text(&golden_made(project, golden))
                        }))
                        .unwrap_or_else(|_| "\u{1d}panicked\n".into());
                        texts.lock().unwrap()[i] = text;
                    })
                    .unwrap();
            }
        });
        let texts = texts.into_inner().unwrap();
        builds.iter().map(|(name, ..)| *name).zip(texts).collect()
    }

    /// With `GCODE_HASH_TEXTS` set to a name, writes the text of each build,
    /// the one that is hashed, to a file of its own in
    /// `target/gcode-hash-texts/<name>/`, emptied first so that no text of a
    /// build that is gone is left there; set to 1, in `latest/`.
    fn write_golden_texts(texts: &[(&str, String)]) {
        let Ok(asked) = std::env::var("GCODE_HASH_TEXTS") else {
            return;
        };
        let name = if asked.is_empty() || asked == "1" {
            "latest"
        } else {
            asked.as_str()
        };
        assert!(
            name.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'),
            "GCODE_HASH_TEXTS names a folder under target/gcode-hash-texts/: letters, digits, - and _ only"
        );
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/gcode-hash-texts")
            .join(name);
        if folder.exists() {
            std::fs::remove_dir_all(&folder).unwrap();
        }
        std::fs::create_dir_all(&folder).unwrap();
        for (name, text) in texts {
            std::fs::write(folder.join(format!("{name}.txt")), text).unwrap();
        }
    }

    /// The files of every kind of step on drawn shapes, and every file of
    /// every inlay, are as they were: their G-code, what they say and the
    /// rest of what is built, as `golden_text` gives it, by the hashes kept
    /// in `tests/fixtures/gcode-hashes.json`.
    #[test]
    fn the_files_of_drawn_shapes_are_as_they_were() {
        let kept: std::collections::BTreeMap<String, String> = serde_json::from_str(
            &std::fs::read_to_string(gcode_hashes_file())
                .expect("tests/fixtures/gcode-hashes.json is there"),
        )
        .expect("tests/fixtures/gcode-hashes.json is a map of names to hashes");
        let texts = golden_texts();
        write_golden_texts(&texts);
        let mut names: Vec<&str> = texts.iter().map(|(name, _)| *name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), texts.len(), "two golden builds have one name");

        let mut wrong: Vec<String> = Vec::new();
        for refused in GOLDEN_REFUSALS {
            if !names.contains(refused) {
                wrong.push(format!("{refused}: said to be refused, but no such build"));
            }
        }
        for (name, text) in &texts {
            if text.starts_with("\u{1d}panicked") {
                wrong.push(format!("{name}: the build panicked"));
                continue;
            }
            // A build refused by a slip in its project would hold nothing.
            let refused = text.starts_with("\u{1d}refused\n");
            if refused != GOLDEN_REFUSALS.contains(name) {
                wrong.push(format!(
                    "{name}: {}",
                    if refused {
                        "refused, but meant to be built"
                    } else {
                        "built, but meant to be refused"
                    }
                ));
                continue;
            }
            match kept.get(*name) {
                None => wrong.push(format!("{name}: no hash is kept for it")),
                Some(hash) if *hash != sha256_hex(text.as_bytes()) => {
                    wrong.push(format!("{name}: what it gives has changed"))
                }
                Some(_) => {}
            }
        }
        for name in kept.keys() {
            if !names.contains(&name.as_str()) {
                wrong.push(format!(
                    "{name}: a hash is kept for it, but it is no longer built"
                ));
            }
        }
        assert!(
            wrong.is_empty(),
            "The files of drawn shapes are not as they were:\n  {}\n\n\
             To see what changed, run `GCODE_HASH_TEXTS=after cargo test -p inlay-core \
             the_files_of_drawn_shapes`: it writes the text that is hashed, a file to a build, \
             into target/gcode-hash-texts/after/. Write the texts as they were the same way, \
             with `GCODE_HASH_TEXTS=before`, in a checkout of the last commit the test passed \
             on (`git worktree add ../before <commit>`; its texts land in its own target/), or \
             in this one before making the change; then compare the two folders. Only when the \
             change is meant, write the hashes anew with `cargo test -p inlay-core \
             write_gcode_hashes -- --ignored`, and say so in the commit.",
            wrong.join("\n  ")
        );
    }

    /// Writes `tests/fixtures/gcode-hashes.json` from the code as it is.
    /// Run it only when a change to the files of drawn shapes is meant, and
    /// then say so in the commit, with what changed and why:
    /// `cargo test -p inlay-core write_gcode_hashes -- --ignored`.
    #[test]
    #[ignore]
    fn write_gcode_hashes() {
        let texts = golden_texts();
        write_golden_texts(&texts);
        let mut json = String::from("{\n");
        for (i, (name, text)) in texts.iter().enumerate() {
            assert!(
                !text.starts_with("\u{1d}panicked"),
                "{name}: the build panicked"
            );
            assert_eq!(
                text.starts_with("\u{1d}refused\n"),
                GOLDEN_REFUSALS.contains(name),
                "{name}: refused where it is meant to be built, or the other way round"
            );
            json.push_str(&format!(
                "  {}: \"{}\"{}\n",
                serde_json::to_string(name).unwrap(),
                sha256_hex(text.as_bytes()),
                if i + 1 < texts.len() { "," } else { "" }
            ));
        }
        json.push_str("}\n");
        std::fs::write(gcode_hashes_file(), json).unwrap();
    }

    /// A chamfer or a drilling tied to the model is refused for what its
    /// shapes cannot be, as `heights` says it.
    #[test]
    fn a_chamfer_or_a_drilling_tied_to_the_model_is_refused_for_what_its_shapes_cannot_be() {
        // What keeps it from being cut is said as `heights` says it, and
        // nothing is made. If this fails, a step with a lost shape is cut.
        let mut p = crate::project::tests::sample_with_model_shapes();
        p.steps.iter_mut().find(|s| s.id == "m-drill").unwrap().region_ids.push(16);
        let said = build(&p, "m-drill", Part::Pocket).unwrap_err();
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].contains("not in the part's new STEP file (shape 16)"));
        let ids = vec!["m-drill".to_string()];
        assert!(build_combined(&p, &ids).is_err());
    }

    // Drillings and chamfers tied to the model.

    /// A drill of 3 mm with a point of 118 degrees: 0.901 mm long.
    fn drill_point_3() -> f64 {
        1.5 / 59f64.to_radians().tan()
    }

    fn circle_ring(at: [f64; 2], diameter: f64) -> Vec<Point> {
        crate::geom::fixtures::circle(at[0], at[1], diameter / 2.0, 64)
    }

    /// A model's shape like `like`, as another of the same part or another.
    fn another_shape(
        p: &mut Project,
        like: u32,
        id: u32,
        outer: Vec<Point>,
        change: impl FnOnce(&mut crate::project::Feature),
    ) {
        let mut shape = region_mut(p, like).clone();
        shape.id = id;
        shape.outer = outer;
        shape.holes.clear();
        let feature = shape.feature.as_mut().unwrap();
        feature.key = format!("shape@{id}");
        feature.hole = None;
        feature.edge = None;
        feature.open = None;
        change(feature);
        p.design.as_mut().unwrap().regions.push(shape);
    }

    /// `on_a_part`, with round holes and edges of every kind. Of the first
    /// part: a hole 3 mm wide right through the counterbore's floor (12, at
    /// 15, 12); a hole 3 mm wide from the part's top ending in a point
    /// whose angle is a drill's of 118 degrees (14, at 35, 12; full width
    /// to 2 mm above the stock's bottom); a hole 3 mm wide with a flat floor
    /// at 4 (30, at 25, 18); the bevel round the part's top, 45 degrees, 1
    /// mm wide, outside (15); a bevel of 45 degrees, 0.5 mm wide, round the
    /// counterbore's rim, inside (31). Of the second, lifted part: a bevel
    /// of 45 degrees, 1.5 mm wide, round a block on it, from 7.5 down to 6
    /// (33). And the tools: the 3 mm drill, a V-bit of 90 degrees 6 mm
    /// wide, one 12 mm wide, and a corner-rounding bit of 2 mm.
    fn with_holes_and_edges(steps: Vec<Step>) -> Project {
        use crate::project::{EdgeShape, FeatureKind as Kind, HoleEnd, HoleShape};
        let mut p = on_a_part(steps);
        let hole = |diameter: f64, end: HoleEnd| HoleShape {
            diameter,
            end,
            angle: None,
            tip: None,
        };
        let bevel = |side: Side, width: f64| EdgeShape {
            side,
            width,
            angle: Some(45.0),
            radius: None,
        };
        region_mut(&mut p, 12).outer = circle_ring([15.0, 12.0], 3.0);
        region_mut(&mut p, 12).feature.as_mut().unwrap().hole = Some(hole(3.0, HoleEnd::Through));
        region_mut(&mut p, 14).outer = circle_ring([35.0, 12.0], 3.0);
        region_mut(&mut p, 14).feature.as_mut().unwrap().hole = Some(HoleShape {
            angle: Some(118.0),
            tip: Some(2.0 - drill_point_3()),
            ..hole(3.0, HoleEnd::Point)
        });
        another_shape(&mut p, 11, 30, circle_ring([25.0, 18.0], 3.175), |f| {
            f.floor = 4.0;
            f.hole = Some(hole(3.175, HoleEnd::Flat));
        });
        another_shape(&mut p, 11, 31, square_ring(10.0, 8.0, 20.0, 16.0), |f| {
            f.kind = Kind::Edge;
            f.floor = 5.5;
            f.edge = Some(bevel(Side::Inside, 0.5));
        });
        another_shape(&mut p, 15, 33, square_ring(52.0, 6.0, 68.0, 42.0), |f| {
            f.model = 2;
            f.top = Some(7.5);
            f.floor = 6.0;
            f.edge = Some(bevel(Side::Outside, 1.5));
        });
        region_mut(&mut p, 33).layer = 2;
        let v90 = |id: &str, diameter: f64| Tool {
            id: id.into(),
            tip_angle: Some(90.0),
            tip_diameter: Some(0.1),
            flute_length: Some(diameter / 2.0),
            shank_diameter: diameter,
            cutting: vec![CuttingSettings::new(Material::HARDWOOD, 12000, 500.0, 150.0, 0.2, 1.0)],
            ..Tool::new(format!("90° V Ø{diameter}"), ToolKind::VBit, diameter)
        };
        p.tools[1].cutting = vec![CuttingSettings::new(Material::HARDWOOD, 12000, 500.0, 150.0, 0.2, 1.0)];
        p.tools.push(twist_drill());
        p.tools.push(v90("t-v90", 6.0));
        p.tools.push(v90("t-v90-wide", 12.0));
        let mut round = crate::tools::fixtures::fillet_bit();
        round.id = "t-round2".into();
        round.name = "R2 corner rounding".into();
        round.corner_radius = Some(2.0);
        p.tools.push(round);
        p.tools.push(crate::tools::fixtures::fillet_bit());
        let steps = std::mem::take(&mut p.steps);
        p.validate().unwrap();
        p.steps = steps;
        p
    }

    fn tied_drilling(id: &str, shapes: Vec<u32>, tool: &str) -> Step {
        tied_step(
            id,
            shapes,
            Task::Drill {
                // Its typed numbers would drill 1 mm deep from the surface.
                depth: Some(1.0),
                depth_of: DrillDepth::Point,
                start_depth: 0.0,
                pause: 0,
                tool_id: Some(tool.into()),
            },
        )
    }

    fn tied_chamfer(id: &str, shapes: Vec<u32>, tool: &str) -> Step {
        tied_step(
            id,
            shapes,
            Task::Chamfer {
                // Its typed numbers would bevel 3 mm at the surface.
                side: Side::Outside,
                width: 3.0,
                start_depth: 0.0,
                tip_clearance: DEFAULT_TIP_CLEARANCE,
                tool_id: Some(tool.into()),
            },
        )
    }

    /// The deepest and the shallowest a built file's cutting moves end at
    /// over `at`, within `r` of it.
    fn cut_over(built: &Built, at: [f64; 2], r: f64) -> (f64, f64) {
        ends(built)
            .iter()
            .filter(|q| distance([q[0], q[1]], at) <= r)
            .fold((0.0, f64::MIN), |(low, high), q| (low.min(q[2]), high.max(q[2])))
    }

    /// A hole right through the counterbore's floor is drilled from that
    /// floor, right through and the drill's point past it; in the list
    /// after the counterbore nothing goes into material, and without it the
    /// simulation finds the material above. If this fails, the drill goes down
    /// into standing material, stops short of the stock's bottom, or starts a
    /// hole from the surface where the model has a counterbore.
    #[test]
    fn a_hole_right_through_a_counterbore_is_drilled_from_its_floor() {
        let p = with_holes_and_edges(vec![tied_drilling("d", vec![12], "t-drill")]);
        let preview = preview(&p, "d", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        let built = &preview.built;
        // From 5 mm down, the counterbore's floor, to 8 mm, the
        // stock's bottom, 0.2 past it and the point past that.
        let (low, high) = cut_over(built, [15.0, 12.0], 1e-6);
        let bottom = ((8.0 + 0.2 + drill_point_3()) * 1000.0 - 1e-6).ceil() / 1000.0;
        assert!((low + bottom).abs() < 1e-6, "{low}");
        assert!(high <= -5.0 + 1e-6, "{high}");
        assert!(ends(built).iter().all(|q| distance([q[0], q[1]], [15.0, 12.0]) < 1e-6));
        assert!((built.stock.through - (bottom - 8.0)).abs() < 1e-9);
        assert_eq!(
            built.before,
            [
                "Run this after the material above 5 mm is gone over shape 12, where it starts.",
                &format!("Put a spoilboard under the stock: the drill's point goes {} mm past its bottom.", num(((bottom - 8.0) * 100.0).round() / 100.0)),
            ]
        );
        // After the part's top and the counterbore, nothing in the way;
        // alone in the list, the material above the hole is found.
        let mut list = with_holes_and_edges(vec![
            tied_pocket("top", vec![10], &["t-six"]),
            tied_pocket("bore", vec![11], &["t-endmill"]),
            tied_drilling("d", vec![12], "t-drill"),
        ]);
        tie_of(&mut list, "top").margin = 0.0;
        for step in &crate::timeline::timeline(&list).unwrap().steps {
            assert_eq!(step.problems, [], "{}", step.step_id);
        }
        let alone = crate::timeline::timeline(&p).unwrap();
        assert!(alone.steps[0].problems.iter().any(|p| p.message == "a rapid move goes through the stock"));
    }

    /// A hole ending in a point is drilled to its point, less what is left
    /// above it; a drill with a longer point stops there too, a blunter one
    /// short of it, where the hole's full width ends; an end mill leaves a
    /// flat floor there. If this fails, a drill goes below the hole's point
    /// into the part, or cuts the sides of the hole's point wider than the
    /// model has them, or goes through the stock where the hole does not.
    #[test]
    fn a_hole_ending_in_a_point_is_drilled_to_its_point_less_what_is_left() {
        let mut p = with_holes_and_edges(vec![tied_drilling("d", vec![14], "t-drill")]);
        tie_of(&mut p, "d").leave = 0.3;
        let point = drill_point_3();
        // The tip at 2 - 0.901 above the bottom, less 0.3 left.
        let tip = 8.0 - (2.0 - point) - 0.3;
        let built = build(&p, "d", Part::Pocket).unwrap();
        let (low, _) = cut_over(&built, [35.0, 12.0], 1e-6);
        assert!((low + tip).abs() < 1e-3, "{low} {tip}");
        assert!(built.notes.contains(&format!("Shape 14 is drilled to 0.3 mm above its point, {} mm deep.", num((tip * 100.0).round() / 100.0))), "{:?}", built.notes);
        assert_eq!(built.stock.through, 0.0);
        assert!(!built.before.iter().any(|b| b.contains("spoilboard")));
        // The hole's own point shorter than the drill's: to its point, the
        // drill's full width ending higher. Longer: short of its point.
        for (its, warned) in [(0.4, false), (1.5, true)] {
            region_mut(&mut p, 14).feature.as_mut().unwrap().hole.as_mut().unwrap().tip = Some(2.0 - its);
            let built = build(&p, "d", Part::Pocket).unwrap();
            let (low, _) = cut_over(&built, [35.0, 12.0], 1e-6);
            let (tip, full) = (8.0 - (2.0 - its) - 0.3, 8.0 - 2.0 - 0.3);
            // Never below the hole's point, never wider than its sides.
            assert!(-low <= tip + 1e-3, "{its}: {low}");
            assert!(-low - point <= full + 1e-3, "{its}: {low}");
            let said = if warned { &built.warnings } else { &built.notes };
            assert!(said.iter().any(|w| w.contains("shape 14") || w.starts_with("Shape 14")), "{its}: {said:?}");
        }
        // An end mill leaves a flat floor where the full width ends: in a
        // hole as wide as it.
        let mut mill = with_holes_and_edges(vec![tied_drilling("d", vec![14], "t-endmill")]);
        tie_of(&mut mill, "d").leave = 0.3;
        region_mut(&mut mill, 14).feature.as_mut().unwrap().hole.as_mut().unwrap().diameter = 3.175;
        let built = build(&mill, "d", Part::Pocket).unwrap();
        let (low, _) = cut_over(&built, [35.0, 12.0], 1e-6);
        assert!((low + (8.0 - 2.0 - 0.3)).abs() < 1e-3, "{low}");
        assert!(built.warnings.iter().any(|w| w.contains("leaves a flat floor in shape 14")));
    }

    /// A hole with a flat floor drilled with a drill: the point ends at the
    /// floor, with a word that it is left there. If this fails, the drill's
    /// point goes below the floor into the part, or the point left in the
    /// floor is not said.
    #[test]
    fn a_flat_bottomed_hole_drilled_with_a_drill_is_said_to_keep_a_point() {
        let p = with_holes_and_edges(vec![tied_drilling("d", vec![30], "t-drill")]);
        let built = build(&p, "d", Part::Pocket).unwrap();
        let (low, high) = cut_over(&built, [25.0, 18.0], 1e-6);
        assert!((low + 4.0).abs() < 1e-6, "{low}");
        assert!(high <= -2.0 + 1e-6);
        assert!(built.warnings.contains(&format!(
            "Shape 30 has a flat floor, and \"Ø3 Drill\" leaves a point in it: its full width ends {} mm above the floor. An end mill plunged cuts it flat.",
            num((drill_point_3() * 100.0).round() / 100.0)
        )));
        // With an end mill, flat to the floor and nothing said of a point.
        let p = with_holes_and_edges(vec![tied_drilling("d", vec![30], "t-endmill")]);
        let built = build(&p, "d", Part::Pocket).unwrap();
        assert!((cut_over(&built, [25.0, 18.0], 1e-6).0 + 4.0).abs() < 1e-6);
        assert!(!built.warnings.iter().any(|w| w.contains("leaves a point")));
    }

    /// A depth typed for a hole of a drilling ends it there, with nothing
    /// left above it: a hole ending in a point is moved whole, its point to
    /// the depth typed, as its row says it; a flat one has its floor there; a
    /// hole right through has its full width end there, the point below it;
    /// and typed at or past the stock's thickness, any goes right through. If
    /// this fails, a hole is not drilled to the depth the user typed.
    #[test]
    fn a_depth_typed_for_a_hole_is_drilled_to() {
        let point = drill_point_3();
        let low_of = |p: &Project, at: [f64; 2]| cut_over(&build(p, "d", Part::Pocket).unwrap(), at, 1e-6).0;
        // The point, 6.901 deep as the part has it, typed 7.4: the drill's
        // tip there, nothing left above it.
        let mut p = with_holes_and_edges(vec![tied_drilling("d", vec![14], "t-drill")]);
        tie_of(&mut p, "d").leave = 0.3;
        tie_of(&mut p, "d").depths = [(14, 7.4)].into();
        let built = build(&p, "d", Part::Pocket).unwrap();
        assert!((cut_over(&built, [35.0, 12.0], 1e-6).0 + 7.4).abs() < 1e-3);
        assert!(built.notes.contains(&"Shape 14 is drilled to its point, 7.4 mm deep.".to_string()), "{:?}", built.notes);
        assert_eq!(built.stock.through, 0.0);
        // The point typed 2.5 deep, less than its 0.901 below the hole's
        // start at 2: drilled to it, and no full width said to be reached.
        let mut p = with_holes_and_edges(vec![tied_drilling("d", vec![14], "t-drill")]);
        tie_of(&mut p, "d").depths = [(14, 2.5)].into();
        let built = build(&p, "d", Part::Pocket).unwrap();
        assert!((cut_over(&built, [35.0, 12.0], 1e-6).0 + 2.5).abs() < 1e-3);
        let said: Vec<&String> = built.notes.iter().filter(|n| n.starts_with("Shape 14 ")).collect();
        assert_eq!(
            said,
            ["Shape 14 is drilled to its point, 2.5 mm deep. Its full width is not reached: the point is typed to end 2.5 mm deep, less than its own length, 0.9 mm, below where the hole starts."],
            "{:?}",
            built.notes
        );
        assert!(!built.notes.iter().any(|n| n.contains("full width ends")), "{:?}", built.notes);
        // An end mill there: its floor would be where the full width ends,
        // above the start: refused, with no depth above the stock said.
        let mut p = with_holes_and_edges(vec![tied_drilling("d", vec![14], "t-endmill")]);
        tie_of(&mut p, "d").depths = [(14, 2.5)].into();
        let errors = build(&p, "d", Part::Pocket).unwrap_err();
        assert!(errors.iter().any(|e| e.starts_with("Shape 14 starts 2 mm deep, and the end mill would go only 2 mm deep in it.")), "{errors:?}");
        // A flat floor, 4 deep, typed 5.
        let mut p = with_holes_and_edges(vec![tied_drilling("d", vec![30], "t-drill")]);
        tie_of(&mut p, "d").depths = [(30, 5.0)].into();
        assert!((low_of(&p, [25.0, 18.0]) + 5.0).abs() < 1e-6);
        // A hole right through typed short: its full width to 6, the point below.
        let mut p = with_holes_and_edges(vec![tied_drilling("d", vec![12], "t-drill")]);
        tie_of(&mut p, "d").depths = [(12, 6.0)].into();
        let built = build(&p, "d", Part::Pocket).unwrap();
        assert!((cut_over(&built, [15.0, 12.0], 1e-6).0 + 6.0 + point).abs() < 1e-3);
        assert_eq!(built.stock.through, 0.0);
        // Typed past the bottom of the stock, 8 thick: right through to 9,
        // the point past it; the hole ending in a point too.
        for (shape, at) in [(12, [15.0, 12.0]), (14, [35.0, 12.0]), (30, [25.0, 18.0])] {
            let mut p = with_holes_and_edges(vec![tied_drilling("d", vec![shape], "t-drill")]);
            tie_of(&mut p, "d").depths = [(shape, 9.0)].into();
            let built = build(&p, "d", Part::Pocket).unwrap();
            assert!((cut_over(&built, at, 1e-6).0 + 9.0 + point).abs() < 1e-3, "{shape}");
            assert!((built.stock.through - (1.0 + point)).abs() < 1e-3, "{shape}: {}", built.stock.through);
        }
    }

    /// A bevel's width typed for an edge of a chamfer is cut: its passes,
    /// how deep the tip runs, and the note of a bevel cut in layers follow
    /// the width typed, as they follow the part's. If this fails, a bevel is
    /// cut as wide as the part has it whatever the user typed.
    #[test]
    fn a_width_typed_for_a_bevel_is_cut_to() {
        let mut typed = with_holes_and_edges(vec![tied_chamfer("c", vec![33], "t-v90")]);
        tie_of(&mut typed, "c").widths = [(33, 2.9)].into();
        let mut own = with_holes_and_edges(vec![tied_chamfer("c", vec![33], "t-v90")]);
        region_mut(&mut own, 33).feature.as_mut().unwrap().edge.as_mut().unwrap().width = 2.9;
        let (a, b) = (build(&typed, "c", Part::Pocket).unwrap(), build(&own, "c", Part::Pocket).unwrap());
        assert_eq!(a.gcode, b.gcode);
        assert_eq!(a.before, b.before);
        assert!(a.notes.iter().any(|n| n.contains("so a 2.9 mm bevel is cut in")), "{:?}", a.notes);
        // Wider than the part's 1.5: said once, as asked for; not of the
        // part's own.
        let wider = "Shape 33 is bevelled wider than the part has it, to the width typed: the check against the part takes that as asked for.";
        assert_eq!(a.notes.iter().filter(|n| *n == wider).count(), 1, "{:?}", a.notes);
        assert!(!b.notes.iter().any(|n| n.contains("bevelled wider")), "{:?}", b.notes);
        // Narrower than the part's 1.5: one track, not as deep.
        tie_of(&mut typed, "c").widths = [(33, 1.0)].into();
        let narrow = build(&typed, "c", Part::Pocket).unwrap();
        let wide = build(&with_holes_and_edges(vec![tied_chamfer("c", vec![33], "t-v90")]), "c", Part::Pocket).unwrap();
        let deepest = |b: &Built| ends(b).iter().map(|q| q[2]).fold(0.0, f64::min);
        assert!(deepest(&narrow) > deepest(&wide) + 0.4, "{} {}", deepest(&narrow), deepest(&wide));
        // Said once, as material left; not as asked for.
        let narrower = "Shape 33 is bevelled narrower than the part has it, to the width typed: material is left there.";
        assert_eq!(narrow.notes.iter().filter(|n| *n == narrower).count(), 1, "{:?}", narrow.notes);
        assert!(!narrow.notes.iter().any(|n| n.contains("bevelled wider")), "{:?}", narrow.notes);
        assert!(!a.notes.iter().chain(&b.notes).chain(&wide.notes).any(|n| n.contains("narrower")), "{:?}", a.notes);
    }

    /// `with_holes_and_edges`, with plain edges, sharp in the model: round
    /// the rim of the flat hole at the part's top (40, at 25, 18, 3.175 mm
    /// wide, 2 mm down), round the block on the lifted part (42, its top 0.5
    /// mm down), round the counterbore's rim (44, at the part's top) and
    /// round the rim of the hole right through the counterbore's floor (46,
    /// at 15, 12, 3 mm wide, 5 mm down); and a drawn circle where the first
    /// is (41).
    fn with_plain_edges(steps: Vec<Step>) -> Project {
        use crate::project::{EdgeShape, FeatureKind as Kind};
        let mut p = with_holes_and_edges(steps);
        let plain = |side: Side| EdgeShape { side, width: 0.0, angle: None, radius: None };
        another_shape(&mut p, 30, 40, circle_ring([25.0, 18.0], 3.175), |f| {
            f.kind = Kind::Edge;
            (f.top, f.floor) = (Some(6.0), 6.0);
            f.edge = Some(plain(Side::Inside));
        });
        another_shape(&mut p, 12, 46, circle_ring([15.0, 12.0], 3.0), |f| {
            f.kind = Kind::Edge;
            (f.top, f.floor) = (Some(3.0), 3.0);
            f.edge = Some(plain(Side::Inside));
        });
        another_shape(&mut p, 33, 42, square_ring(52.0, 6.0, 68.0, 42.0), |f| {
            f.floor = 7.5;
            f.edge = Some(plain(Side::Outside));
        });
        another_shape(&mut p, 11, 44, square_ring(10.0, 8.0, 20.0, 16.0), |f| {
            f.kind = Kind::Edge;
            f.floor = 6.0;
            f.edge = Some(plain(Side::Inside));
        });
        let mut drawn = region_mut(&mut p, 0).clone();
        (drawn.id, drawn.outer, drawn.holes, drawn.feature) = (41, circle_ring([25.0, 18.0], 3.175), Vec::new(), None);
        p.design.as_mut().unwrap().regions.push(drawn);
        let steps = std::mem::take(&mut p.steps);
        p.validate().unwrap();
        p.steps = steps;
        p
    }

    /// A chamfer on drawn shapes, as `tied_chamfer` is on the part's.
    fn drawn_chamfer(id: &str, shapes: Vec<u32>, side: Side, width: f64, start_depth: f64, tool: &str) -> Step {
        Step {
            from_model: None,
            task: Task::Chamfer {
                side,
                width,
                start_depth,
                tip_clearance: DEFAULT_TIP_CLEARANCE,
                tool_id: Some(tool.into()),
            },
            ..tied_chamfer(id, shapes, tool)
        }
    }

    /// A plain hole's rim at the part's top, with the step's width and no
    /// width typed for it: the same moves as a chamfer drawn round a circle
    /// of its size, from that top, inside, at that width; a width
    /// typed for its row, the same as one drawn at that width. The file says
    /// once that the check against the part takes the bevel as asked for. If
    /// this fails, a plain edge is bevelled elsewhere, deeper or wider than
    /// a chamfer drawn on it would be.
    #[test]
    fn a_plain_rim_is_bevelled_as_a_chamfer_drawn_round_it() {
        let tied = with_plain_edges(vec![tied_chamfer("c", vec![40], "t-v90")]);
        // The tied chamfer's own width is 3: its row's, 1.
        let mut tied_one = tied.clone();
        if let Task::Chamfer { width, .. } = &mut tied_one.steps[0].task {
            *width = 1.0;
        }
        let drawn = |width: f64| with_plain_edges(vec![drawn_chamfer("c", vec![41], Side::Inside, width, 2.0, "t-v90")]);
        let (a, b) = (build(&tied_one, "c", Part::Pocket).unwrap(), build(&drawn(1.0), "c", Part::Pocket).unwrap());
        assert_eq!(a.gcode, b.gcode);
        let said = "Shape 40 is a plain edge of the part, bevelled 1 mm wide as typed: the check against the part takes that as asked for.";
        assert_eq!(a.notes.iter().filter(|n| *n == said).count(), 1, "{:?}", a.notes);
        assert!(!a.notes.iter().any(|n| n.contains("wider than the part") || n.contains("narrower")), "{:?}", a.notes);
        assert!(a.before.iter().any(|n| n.starts_with("Run this after shape 30 has been cut. The V-bit's tip runs 0.25 mm inside the outline of shape 40, ")), "{:?}", a.before);
        // The row's own width, 0.6, over the step's 3.
        let mut row = tied.clone();
        tie_of(&mut row, "c").widths = [(40, 0.6)].into();
        let (a, b) = (build(&row, "c", Part::Pocket).unwrap(), build(&drawn(0.6), "c", Part::Pocket).unwrap());
        assert_eq!(a.gcode, b.gcode);
        assert!(a.notes.iter().any(|n| n.starts_with("Shape 40 is a plain edge of the part, bevelled 0.6 mm wide as typed")), "{:?}", a.notes);
        // Two of them at two widths: said in one line, each with its own.
        let mut two = with_plain_edges(vec![tied_chamfer("c", vec![40, 42], "t-v90")]);
        tie_of(&mut two, "c").widths = [(40, 0.6)].into();
        let built = build(&two, "c", Part::Pocket).unwrap();
        let said: Vec<&String> = built.notes.iter().filter(|n| n.contains("plain edge")).collect();
        assert_eq!(
            said,
            ["Shapes 40 and 42 are plain edges of the part, bevelled as typed, 0.6 mm wide (shape 40) and 3 mm wide (shape 42): the check against the part takes that as asked for."],
            "{:?}",
            built.notes
        );
    }

    /// A plain outer edge, the lifted part's block (42, its top 0.5 mm down),
    /// bevelled by a V-bit to the width typed for its row: the same moves as
    /// a chamfer drawn outside a square of the block's size, from that top,
    /// at that width. If this fails, a plain outer edge is bevelled on the
    /// wrong side of its line, or deeper or wider than one drawn.
    #[test]
    fn a_plain_outer_edge_is_bevelled_as_a_chamfer_drawn_outside_it() {
        let mut tied = with_plain_edges(vec![tied_chamfer("c", vec![42], "t-v90")]);
        tie_of(&mut tied, "c").widths = [(42, 1.2)].into();
        let cut = crate::heights::shape_cuts(&tied, &tied.steps[0]).unwrap()[0].clone();
        assert_eq!((cut.start, cut.side, cut.width), (0.5, Some(Side::Outside), Some(1.2)));
        assert!((cut.depth.unwrap() - 1.7).abs() < 1e-9, "{cut:?}");
        let built = build(&tied, "c", Part::Pocket).unwrap();
        let mut drawn = tied.clone();
        let mut block = region_mut(&mut drawn, 41).clone();
        (block.id, block.outer) = (45, square_ring(52.0, 6.0, 68.0, 42.0));
        drawn.design.as_mut().unwrap().regions.push(block);
        drawn.steps = vec![drawn_chamfer("c", vec![45], Side::Outside, 1.2, 0.5, "t-v90")];
        assert_eq!(build(&drawn, "c", Part::Pocket).unwrap().gcode, built.gcode);
        assert!(
            built.notes.contains(&"Shape 42 is a plain edge of the part, bevelled 1.2 mm wide as typed: the check against the part takes that as asked for.".to_string()),
            "{:?}",
            built.notes
        );
    }

    /// Two plain edges at two heights in one chamfer, at one width: each
    /// is bevelled from its own top to its own foot, the rim 2 mm down to
    /// 3, the block 0.5 mm down to 1.5, as each is alone. If this fails, the
    /// edges of one step are cut to one depth, one too deep or not at all.
    #[test]
    fn plain_edges_at_two_heights_each_get_their_own_foot() {
        let mut p = with_plain_edges(vec![tied_chamfer("c", vec![40, 42], "t-v90")]);
        tie_of(&mut p, "c").widths = [(40, 1.0), (42, 1.0)].into();
        let cuts = crate::heights::shape_cuts(&p, &p.steps[0]).unwrap();
        let feet: Vec<(u32, f64, String)> = cuts.iter().map(|c| (c.shape, c.start, crate::heights::millimetres(c.depth.unwrap()))).collect();
        assert_eq!(feet, [(40, 2.0, "3".to_string()), (42, 0.5, "1.5".to_string())]);
        let deepest = |b: &Built| ends(b).iter().map(|q| q[2]).fold(0.0, f64::min);
        let alone = |id: u32| {
            let mut q = p.clone();
            q.steps[0].region_ids = vec![id];
            build(&q, "c", Part::Pocket).unwrap()
        };
        let (both, rim, block) = (build(&p, "c", Part::Pocket).unwrap(), alone(40), alone(42));
        assert!(deepest(&rim) < deepest(&block) - 1.4, "{} {}", deepest(&rim), deepest(&block));
        assert!((deepest(&both) - deepest(&rim)).abs() < 1e-9);
        // The block's deepest pass, outside the rim's reach, is no deeper
        // than when it is cut alone.
        let near_the_block = |b: &Built| {
            ends(b).iter().filter(|q| q[0] > 45.0).map(|q| q[2]).fold(0.0, f64::min)
        };
        assert!((near_the_block(&both) - deepest(&block)).abs() < 1e-9, "{} {}", near_the_block(&both), deepest(&block));
    }

    /// A chamfer of edges the model bevels and one plain edge it cannot
    /// bevel, its width typed past the stock's bottom: the whole step is
    /// refused, with that edge's reason, and nothing is made of the others.
    /// Pinned as it is: a step is made whole or not at all.
    #[test]
    fn a_chamfer_with_one_plain_edge_refused_is_refused_whole() {
        let mut p = with_plain_edges(vec![tied_chamfer("c", vec![31, 33, 40], "t-v90")]);
        tie_of(&mut p, "c").widths = [(40, 50.0)].into();
        let refused = crate::heights::shape_cuts(&p, &p.steps[0]).unwrap_err();
        assert_eq!(refused.len(), 1, "{refused:?}");
        assert!(refused[0].starts_with("The width typed for shape 40, 50 mm, would take its bevel's foot below the stock's bottom: type at most "), "{refused:?}");
        let errors = build(&p, "c", Part::Pocket).unwrap_err();
        assert!(errors.contains(&refused[0]), "{errors:?}");
        // Without it, the others are made.
        p.steps[0].region_ids = vec![31, 33];
        assert!(build(&p, "c", Part::Pocket).is_ok());
    }

    /// A corner-rounding bit rounds a plain edge to its own radius, a width
    /// typed for its row unused: the same file as without it, and the file
    /// says the rounding as asked for. If this fails, a rounding bit is run
    /// as for a bevel, or a width typed keeps it from being run.
    #[test]
    fn a_plain_edge_is_rounded_by_a_corner_rounding_bit() {
        let p = with_plain_edges(vec![tied_chamfer("c", vec![42], "t-round2")]);
        let preview = preview(&p, "c", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        let built = &preview.built;
        assert!(built.before.iter().any(|b| b.contains("The bit rounds the edge to its 2 mm radius")), "{:?}", built.before);
        assert!(
            built.notes.contains(&"Shape 42 is a plain edge of the part, rounded to the bit's 2 mm radius: the check against the part takes that as asked for.".to_string()),
            "{:?}",
            built.notes
        );
        // As a drawn chamfer with that bit round the block, from its top.
        let mut drawn = p.clone();
        let mut block = region_mut(&mut drawn, 41).clone();
        (block.id, block.outer) = (45, square_ring(52.0, 6.0, 68.0, 42.0));
        drawn.design.as_mut().unwrap().regions.push(block);
        drawn.steps = vec![drawn_chamfer("c", vec![45], Side::Outside, 3.0, 0.5, "t-round2")];
        assert_eq!(build(&drawn, "c", Part::Pocket).unwrap().gcode, built.gcode);
        let mut typed = p.clone();
        tie_of(&mut typed, "c").widths = [(42, 0.7)].into();
        assert_eq!(build(&typed, "c", Part::Pocket).unwrap().gcode, built.gcode);
    }

    /// A plain rim on a counterbore's floor is shaped from that floor, and
    /// a bit too wide for it is refused by the counterbore's wall, as for the
    /// same rim bevelled in the model. If this fails, a plain edge's bit cuts
    /// into a wall of the part round it.
    #[test]
    fn a_plain_rim_on_a_counterbores_floor_is_held_against_its_wall() {
        use crate::project::EdgeShape;
        let mut p = with_plain_edges(vec![tied_chamfer("c", vec![46], "t-v90-wide")]);
        tie_of(&mut p, "c").widths = [(46, 1.0)].into();
        assert_eq!(crate::heights::shape_cuts(&p, &p.steps[0]).unwrap()[0].start, 5.0);
        let plain = build(&p, "c", Part::Pocket).unwrap_err();
        assert!(plain.iter().any(|e| e.starts_with("Going round shape 46, \"90° V Ø12\" would cut into the wall of shape 11")), "{plain:?}");
        let mut bevelled = p.clone();
        tie_of(&mut bevelled, "c").widths.clear();
        let f = region_mut(&mut bevelled, 46).feature.as_mut().unwrap();
        f.floor = 2.0;
        f.edge = Some(EdgeShape { side: Side::Inside, width: 1.0, angle: Some(45.0), radius: None });
        let bevel = build(&bevelled, "c", Part::Pocket).unwrap_err();
        assert!(bevel.iter().any(|e| e.starts_with("Going round shape 46, \"90° V Ø12\" would cut into the wall of shape 11")), "{bevel:?}");
    }

    /// What a round bit leaves of a plain edge's bevel in the corners it
    /// cannot reach into is said, as of a bevel the part has. If this fails,
    /// material stands in the corners of a chamfered sharp pocket without a
    /// word.
    #[test]
    fn what_a_plain_edges_bevel_leaves_in_its_corners_is_said() {
        let mut p = with_plain_edges(vec![tied_chamfer("c", vec![44], "t-v90")]);
        tie_of(&mut p, "c").widths = [(44, 1.0)].into();
        let built = build(&p, "c", Part::Pocket).unwrap();
        assert!(built.warnings.iter().any(|w| w.contains("of the bevel of shape 44 is left in its corners")), "{:?}", built.warnings);
    }

    /// Several holes in one drilling: each from its own start to its own
    /// depth, one tool, nearest first; two shapes on one centre one hole,
    /// the deeper. If this fails, a hole is drilled to another's depth, or
    /// twice.
    #[test]
    fn a_drilling_drills_each_hole_to_its_own_depth() {
        let mut p = with_holes_and_edges(vec![tied_drilling("d", vec![12, 14, 30], "t-drill")]);
        // A second shape on the through hole's centre, a flat hole there:
        // one hole, drilled through.
        another_shape(&mut p, 11, 32, circle_ring([15.0, 12.0], 3.0), |f| {
            f.top = Some(3.0);
            f.floor = 1.0;
            f.hole = Some(crate::project::HoleShape {
                diameter: 3.0,
                end: crate::project::HoleEnd::Flat,
                angle: None,
                tip: None,
            });
        });
        p.steps[0].region_ids.push(32);
        // Starting higher than the through hole, at 4 mm down: the hole is
        // drilled from there.
        region_mut(&mut p, 32).feature.as_mut().unwrap().top = Some(4.0);
        region_mut(&mut p, 32).feature.as_mut().unwrap().floor = 3.5;
        let preview = preview(&p, "d", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        let built = &preview.built;
        assert_eq!(tool_changes(built), [1]);
        let through = ((8.0 + 0.2 + drill_point_3()) * 1000.0 - 1e-6).ceil() / 1000.0;
        assert!((cut_over(built, [15.0, 12.0], 1e-6).0 + through).abs() < 1e-6);
        assert!(built.before[0].contains("4 mm"), "{:?}", built.before);
        assert!((cut_over(built, [35.0, 12.0], 1e-6).0 + (6.0 + drill_point_3())).abs() < 1e-3);
        assert!((cut_over(built, [25.0, 18.0], 1e-6).0 + 4.0).abs() < 1e-6);
        // Each hole once: the drill comes down over each centre from above
        // once, the pecks aside.
        // Each hole drilled once: the drill comes over each centre once.
        for at in [[15.0, 12.0], [35.0, 12.0], [25.0, 18.0]] {
            assert_eq!(comes_over(built, at), 1, "{at:?}");
        }
        assert!(built.stats.lines > 0 && built.stats.minutes > 0.0);
    }

    /// Of a drilling: a tool wider than a hole is refused, a hole outside
    /// the stock left out with a word, a hole with nothing to drill left
    /// out with a word, and the cutting edges held to the deepest hole. If
    /// this fails, a drill cuts into the part round a hole, drills air or a
    /// hole that is not there, or is buried past its flutes.
    #[test]
    fn a_drilling_says_what_of_its_holes_it_cannot_drill() {
        // The 6 mm end mill in a hole of 3.
        let p = with_holes_and_edges(vec![tied_drilling("d", vec![12], "t-six")]);
        assert_eq!(
            build(&p, "d", Part::Pocket).unwrap_err(),
            ["Shape 12 is a hole 3 mm wide, and \"Ø6 end mill\" is 6 mm: it would cut into the part round it. Choose one no wider than the hole."]
        );
        // A hole outside the stock, beside one in it.
        let mut p = with_holes_and_edges(vec![tied_drilling("d", vec![12, 30], "t-drill")]);
        region_mut(&mut p, 30).outer = circle_ring([-5.0, 18.0], 3.0);
        let built = build(&p, "d", Part::Pocket).unwrap();
        assert!(built
            .warnings
            .contains(&"The centre of shape 30 lies outside the stock, so it is not drilled. It is left out.".to_string()));
        assert!(ends(&built).iter().all(|q| q[0] > 0.0));
        p.steps[0].region_ids = vec![30];
        assert_eq!(
            build(&p, "d", Part::Pocket).unwrap_err(),
            ["The centre of shape 30 lies outside the stock, so it is not drilled."]
        );
        // One whose rim reaches in, its centre outside, is the same.
        region_mut(&mut p, 30).outer = circle_ring([-0.5, 18.0], 3.0);
        assert_eq!(
            build(&p, "d", Part::Pocket).unwrap_err(),
            ["The centre of shape 30 lies outside the stock, so it is not drilled."]
        );
        // What is left above the floors leaves nothing of the pointed hole.
        let mut p = with_holes_and_edges(vec![tied_drilling("d", vec![12, 14], "t-drill")]);
        tie_of(&mut p, "d").leave = 5.0;
        let built = build(&p, "d", Part::Pocket).unwrap();
        assert!(built.warnings.iter().any(|w| w.starts_with("Leaving 5 mm above the floor leaves nothing of shape 14")));
        // A drill whose flutes reach the shallow hole and not the through
        // one is refused for the through one.
        let mut p = with_holes_and_edges(vec![tied_drilling("d", vec![12, 30], "t-drill")]);
        p.tools.iter_mut().find(|t| t.id == "t-drill").unwrap().flute_length = Some(4.5);
        let said = build(&p, "d", Part::Pocket).unwrap_err();
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].starts_with("Shape 12 is drilled 9.1 mm deep, 5.1 mm of it below where the drill starts to feed"), "{said:?}");
        p.steps[0].region_ids = vec![30];
        assert!(build(&p, "d", Part::Pocket).is_ok());
    }

    /// A drilling's pecks lift out to just above where its hole starts and
    /// no higher than the stock's surface: in the list, after what is round
    /// each hole is cut, no move of it goes into material. If this fails, a peck
    /// lifts into the material above a hole and comes down through it.
    #[test]
    fn a_drillings_pecks_stay_in_the_material_it_has_opened() {
        let mut p = with_holes_and_edges(vec![
            tied_pocket("top", vec![10], &["t-six"]),
            tied_pocket("bore", vec![11], &["t-endmill"]),
            tied_drilling("d", vec![12, 14, 30], "t-drill"),
        ]);
        tie_of(&mut p, "top").margin = 0.0;
        let list = crate::timeline::timeline(&p).unwrap();
        for step in &list.steps {
            assert_eq!(step.errors, Vec::<String>::new(), "{}", step.step_id);
            assert_eq!(step.problems, [], "{}", step.step_id);
        }
        let built = build(&p, "d", Part::Pocket).unwrap();
        assert!(built.notes.iter().any(|n| n.contains("lifts out of the hole")));
    }

    /// The holes `features()` finds in a plate, drilled after the shapes
    /// round them: a round plate with a counterbore and a hole right
    /// through it, circles of 64 sides as the reader makes them. If this
    /// fails, a part's own round hole is drilled off its centre, at another
    /// size, from the wrong height, or into material.
    #[test]
    fn the_holes_features_finds_are_drilled_through_from_their_counterbore() {
        use crate::model::fixtures::counterbore;
        let (mut p, found) = with_features(&counterbore(true), placing(0.0, [30.0, 30.0]), 12.0);
        let outline = found_id(&found, FeatureKind::Outline, 0.0);
        let hole = found_id(&found, FeatureKind::Area, 0.0);
        let mut six = twist_drill();
        six.id = "t-drill6".into();
        six.name = "Ø6 Drill".into();
        six.diameter = 6.0;
        p.tools.push(six);
        p.steps = vec![
            tied_pocket("part", vec![outline], &["t-six", "t-endmill"]),
            tied_drilling("d", vec![hole], "t-drill6"),
        ];
        for step in &crate::timeline::timeline(&p).unwrap().steps {
            assert_eq!(step.errors, Vec::<String>::new(), "{}", step.step_id);
            assert_eq!(step.problems, [], "{}", step.step_id);
        }
        let built = build(&p, "d", Part::Pocket).unwrap();
        // At the plate's centre, from the counterbore's floor, 5 down.
        let (low, high) = cut_over(&built, [50.0, 50.0], 1e-3);
        assert!(high <= -5.0 + 1e-6 && low < -12.0, "{low} {high}");
        assert!(!built.warnings.iter().any(|w| w.contains("wide")), "{:?}", built.warnings);
    }

    /// Two edges at different heights and widths in one chamfer: each
    /// shaped from its own top, as wide as the model has it, on its own
    /// side. If this fails, an edge is bevelled at another's height or
    /// width, or on the wrong side.
    #[test]
    fn a_chamfer_shapes_each_edge_from_its_own_height_and_width() {
        let p = with_holes_and_edges(vec![tied_chamfer("c", vec![31, 33], "t-v90")]);
        let preview = preview(&p, "c", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        let built = &preview.built;
        assert_eq!(tool_changes(built), [1]);
        // The counterbore's rim, cut away inside, from 2 mm down: 0.25 out
        // into the part's top, the bevel 2.25 deep. The block on the lifted
        // part, cut away outside, from 0.5 down: 0.75 in, 1.25 deep.
        assert!((sampled(&preview, [9.75, 12.0]) + 2.25).abs() < 0.06, "{}", sampled(&preview, [9.75, 12.0]));
        assert!((sampled(&preview, [52.75, 24.0]) + 1.25).abs() < 0.06, "{}", sampled(&preview, [52.75, 24.0]));
        // Untouched further from each edge, into the material that stays.
        assert!(sampled(&preview, [9.0, 12.0]) >= -2.0 - 1e-6);
        assert!(sampled(&preview, [54.0, 24.0]) >= -0.5 - 1e-6);
        // The rim's moves inside the counterbore, the block's outside it.
        let rim = Region::new(square_ring(10.0, 8.0, 20.0, 16.0));
        let block = Region::new(square_ring(52.0, 6.0, 68.0, 42.0));
        for q in ends(built) {
            let at = [q[0], q[1]];
            assert!(rim.contains(at) || !block.contains(at), "{q:?}");
        }
        assert!(built.before[0].starts_with("Run this after "), "{:?}", built.before);
    }

    /// A chamfer refuses an edge its bit does not fit, in words: a bevel of
    /// another angle than its V-bit's, a rounding with a V-bit, a rounding
    /// of another radius than its bit's. If this fails, a bevel is cut at
    /// the wrong angle into the part, or a rounding as a bevel.
    #[test]
    fn a_chamfer_refuses_an_edge_its_bit_does_not_fit() {
        // The sample's V-bit is of 60 degrees.
        let p = with_holes_and_edges(vec![tied_chamfer("c", vec![31], "t-vbit")]);
        assert_eq!(
            build(&p, "c", Part::Pocket).unwrap_err(),
            ["Shape 31 is a bevel of 45° off upright, 0.5 mm wide, and \"60° V-groove Ø12 S6\" cuts one of 30°: choose a V-bit of 90°."]
        );
        // The second part's rounding, of 2 mm, with a V-bit, and with a
        // rounding bit of 3.
        let p = with_holes_and_edges(vec![tied_chamfer("c", vec![22], "t-v90")]);
        assert_eq!(
            build(&p, "c", Part::Pocket).unwrap_err(),
            ["Shape 22 is rounded to a radius of 2 mm, which a V-bit does not cut: choose a corner-rounding bit of 2 mm."]
        );
        let p = with_holes_and_edges(vec![tied_chamfer("c", vec![22], "t-fillet")]);
        assert_eq!(
            build(&p, "c", Part::Pocket).unwrap_err(),
            ["Shape 22 is rounded to a radius of 2 mm, and \"R3 corner rounding\" rounds to 3 mm: choose a corner-rounding bit of 2 mm."]
        );
        let p = with_holes_and_edges(vec![tied_chamfer("c", vec![31], "t-round2")]);
        assert!(build(&p, "c", Part::Pocket).unwrap_err()[0].contains("which \"R2 corner rounding\" does not cut: it rounds"));
        // Of 2 mm, the rounding is cut.
        let p = with_holes_and_edges(vec![tied_chamfer("c", vec![22], "t-round2")]);
        let preview = preview(&p, "c", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
    }

    /// What a chamfer on several edges asks to be run after names where the
    /// tip runs round every one of them: those it runs alike round together,
    /// as "shapes 31 and 36", and the others after. If this fails, the note
    /// names one edge of four, and the others' places go unsaid.
    #[test]
    fn a_chamfer_on_several_edges_says_where_its_tip_runs_round_each() {
        use crate::project::{EdgeShape, FeatureKind as Kind};
        // A second counterbore as the first, 11 mm to the right of it, with
        // the same bevel round its rim.
        let mut p = with_holes_and_edges(vec![]);
        another_shape(&mut p, 11, 35, square_ring(21.0, 4.5, 31.0, 12.5), |_| {});
        another_shape(&mut p, 11, 36, square_ring(21.0, 4.5, 31.0, 12.5), |f| {
            f.kind = Kind::Edge;
            f.floor = 5.5;
            f.edge = Some(EdgeShape {
                side: Side::Inside,
                width: 0.5,
                angle: Some(45.0),
                radius: None,
            });
        });
        p.steps = vec![tied_chamfer("c", vec![36, 31], "t-v90")];
        let built = build(&p, "c", Part::Pocket).unwrap();
        let note = built.before.iter().find(|w| w.contains("The V-bit's tip runs")).unwrap();
        assert!(note.starts_with("Run this after shapes 11 and 35 have been cut."), "{note}");
        assert!(note.contains(" inside the outline of shapes 31 and 36, "), "{note}");
        // With the bevel round the part's top, which the tip runs round
        // outside, at another depth: both said, the deepest first.
        p.steps = vec![tied_chamfer("c", vec![15, 31, 36], "t-v90")];
        let built = build(&p, "c", Part::Pocket).unwrap();
        let note = built.before.iter().find(|w| w.contains("The V-bit's tip runs")).unwrap();
        assert!(note.contains(" inside the outline of shapes 31 and 36, "), "{note}");
        assert!(note.contains(" outside the outline of shape 15, "), "{note}");
        assert!(note.contains("the part's outline"), "{note}");
    }

    #[test]
    fn where_a_chamfers_tip_runs_is_said_by_edges_alike() {
        let said = tip_runs(&[
            (12, Side::Inside, 0.25, 1.7),
            (7, Side::Inside, 0.25, 1.7),
            (0, Side::Outside, 0.25, 1.2),
            (11, Side::Inside, 0.251, 1.699),
            (9, Side::Inside, 0.25, 1.7),
        ]);
        assert_eq!(
            said,
            "0.25 mm inside the outline of shapes 7, 9, 11 and 12, 1.7 mm deep, and 0.25 mm outside the outline of shape 0, 1.2 mm deep"
        );
        assert_eq!(tip_runs(&[(3, Side::Outside, 0.2, 1.0)]), "0.2 mm outside the outline of shape 3, 1 mm deep");
    }

    /// What is unsafe at the machine round an edge: the bit's tip below the
    /// floor beside the edge, its body reaching another part, a rounding bit
    /// too large for the edge it runs inside. Each is refused in words; and
    /// what is to be cut first beside the edge is named. If this fails, the
    /// tip cuts into a floor of the part, the bit into the next part, or
    /// across a small hole into its far side.
    #[test]
    fn a_chamfer_refuses_what_would_cut_into_the_part() {
        use crate::project::{EdgeShape, FeatureKind as Kind};
        // A bevel round the counterbore's rim all the way down to its floor.
        let mut p = with_holes_and_edges(vec![]);
        p.steps = vec![tied_chamfer("c", vec![34], "t-v90")];
        another_shape(&mut p, 11, 34, square_ring(10.0, 8.0, 20.0, 16.0), |f| {
            f.kind = Kind::Edge;
            f.floor = 3.0;
            f.edge = Some(EdgeShape {
                side: Side::Inside,
                width: 3.0,
                angle: Some(45.0),
                radius: None,
            });
        });
        let said = build(&p, "c", Part::Pocket).unwrap_err();
        assert!(said[0].starts_with("Going round shape 34, the tip of \"90° V Ø6\" would run"), "{said:?}");
        assert!(said[0].contains("below the floor of shape 11 beside the edge, 5 mm deep"), "{said:?}");
        // The part's top edge with a bit wide enough to reach the part
        // beside, 5 mm away.
        let p = with_holes_and_edges(vec![tied_chamfer("c", vec![15], "t-v90-wide")]);
        let said = build(&p, "c", Part::Pocket).unwrap_err();
        assert!(said[0].starts_with("Going round shape 15, \"90° V Ø12\" reaches"), "{said:?}");
        assert!(said[0].ends_with("and another part lies within that: move the parts further apart."));
        // The narrow one goes round it, and says what is to be cut first:
        // the material above the edge, and beside it, the part's outline for the
        // edge round the part, the counterbore for the edge round its rim.
        let p = with_holes_and_edges(vec![tied_chamfer("c", vec![15], "t-v90")]);
        let built = build(&p, "c", Part::Pocket).unwrap();
        assert_eq!(built.before[0], "Run this after the material above 2 mm is gone: its shapes start at the part's top.");
        assert!(built.before[1].starts_with("Run this after the part's outline has been cut."), "{:?}", built.before);
        let p = with_holes_and_edges(vec![tied_chamfer("c", vec![31], "t-v90")]);
        let built = build(&p, "c", Part::Pocket).unwrap();
        assert!(built.before[1].starts_with("Run this after shape 11 has been cut."), "{:?}", built.before);
        // A rounding round a hole narrower than the bit's tip, which is 2
        // mm wide. Round a hole of 3 mm it fits: its body goes round
        // within the rounding on every side.
        let mut p = with_holes_and_edges(vec![]);
        p.steps = vec![tied_chamfer("c", vec![35], "t-round2")];
        another_shape(&mut p, 11, 35, circle_ring([15.0, 12.0], 1.5), |f| {
            f.kind = Kind::Edge;
            f.top = Some(3.0);
            f.floor = 1.0;
            f.edge = Some(EdgeShape {
                side: Side::Inside,
                width: 2.0,
                angle: None,
                radius: Some(2.0),
            });
        });
        assert_eq!(
            build(&p, "c", Part::Pocket).unwrap_err(),
            ["Shape 35 is too small for \"R2 corner rounding\" to run inside it."]
        );
        // Round a hole of 3 mm it fits the hole, but its body, 8 mm wide,
        // reaches the counterbore's wall round it, which stands 6 mm up.
        region_mut(&mut p, 35).outer = circle_ring([15.0, 12.0], 3.0);
        let said = build(&p, "c", Part::Pocket).unwrap_err();
        assert!(
            said[0].starts_with("Going round shape 35, \"R2 corner rounding\" would cut into the wall of shape 11,"),
            "{said:?}"
        );
    }

    /// A hole of a part lifted off the stock's bottom goes through the
    /// part, its point on into the waste below it and not through the
    /// stock; and a hole starts higher by what a step round it leaves. If
    /// this fails, a drill goes through the stock under a part where nothing
    /// asks it to, or comes down into material another step left.
    #[test]
    fn a_hole_through_a_lifted_part_ends_in_the_waste_below_it() {
        let mut p = with_holes_and_edges(vec![]);
        another_shape(&mut p, 12, 36, circle_ring([60.0, 30.0], 3.0), |f| {
            f.model = 2;
            f.top = Some(7.5);
            f.floor = 1.5;
            f.hole = Some(crate::project::HoleShape {
                diameter: 3.0,
                end: crate::project::HoleEnd::Through,
                angle: None,
                tip: None,
            });
        });
        region_mut(&mut p, 36).layer = 2;
        p.steps = vec![tied_drilling("d", vec![36], "t-drill")];
        let built = build(&p, "d", Part::Pocket).unwrap();
        let (low, high) = cut_over(&built, [60.0, 30.0], 1e-6);
        assert!((low + (8.0 - 1.5 + drill_point_3())).abs() < 1e-3, "{low}");
        assert!(high <= -0.5 + 1e-6);
        assert_eq!(built.stock.through, 0.0);
        assert!(!built.before.iter().any(|b| b.contains("spoilboard")));
        // A depth typed for it, shorter than the part's bottom: its full
        // width to there, the point below it, still not through the stock.
        let mut typed = p.clone();
        tie_of(&mut typed, "d").depths = [(36, 5.0)].into();
        let built = build(&typed, "d", Part::Pocket).unwrap();
        let (low, _) = cut_over(&built, [60.0, 30.0], 1e-6);
        assert!((low + 5.0 + drill_point_3()).abs() < 1e-3, "{low}");
        assert_eq!(built.stock.through, 0.0);
        // Typed past the stock's bottom: right through, as typed.
        tie_of(&mut typed, "d").depths = [(36, 9.0)].into();
        let built = build(&typed, "d", Part::Pocket).unwrap();
        let (low, _) = cut_over(&built, [60.0, 30.0], 1e-6);
        assert!((low + 9.0 + drill_point_3()).abs() < 1e-3, "{low}");
        assert!((built.stock.through - (1.0 + drill_point_3())).abs() < 1e-3, "{}", built.stock.through);
        // The through hole of the first part, after a pocket of its
        // counterbore that leaves 0.5 mm on its floor: from 4.5 down.
        let mut p = with_holes_and_edges(vec![
            tied_pocket("bore", vec![11], &["t-endmill"]),
            tied_drilling("d", vec![12], "t-drill"),
        ]);
        tie_of(&mut p, "bore").leave = 0.5;
        let built = build(&p, "d", Part::Pocket).unwrap();
        // The drill comes down fast to the plunge clearance above that,
        // before it first feeds.
        let moves = &built.program.moves;
        let first_feed = moves.iter().position(|m| matches!(m, Move::Feed { .. })).unwrap();
        let lowest_rapid = moves[..first_feed]
            .iter()
            .filter_map(|m| match m {
                Move::Rapid { to } => Some(to[2]),
                _ => None,
            })
            .fold(f64::INFINITY, f64::min);
        assert!((lowest_rapid + 4.5 - Setup::default().plunge_clearance).abs() < 1e-9, "{lowest_rapid}");
        // Its panel's diagram is for a drawn chamfer only.
        let p = with_holes_and_edges(vec![tied_chamfer("c", vec![31], "t-v90")]);
        assert!(chamfer_plan(&p, "c").is_none());
    }

    /// How many times the tool comes down over a place from the safe
    /// height: once for each hole drilled there, the pecks aside, which lift
    /// it only out of the hole.
    fn comes_over(built: &Built, at: [f64; 2]) -> usize {
        let safe = Setup::default().safe_height;
        let mut high = false;
        let mut count = 0;
        for m in &built.program.moves {
            let to = match m {
                Move::Rapid { to } | Move::Feed { to, .. } => *to,
                Move::RapidXy { .. } => {
                    high = true;
                    continue;
                }
                _ => continue,
            };
            if high && to[2] < safe && distance([to[0], to[1]], at) < 1e-6 {
                count += 1;
            }
            high = to[2] >= safe;
        }
        count
    }

    fn flat_hole(p: &mut Project, id: u32, at: [f64; 2], diameter: f64, top: f64, floor: f64) {
        another_shape(p, 11, id, circle_ring(at, diameter), |f| {
            f.top = Some(top);
            f.floor = floor;
            f.hole = Some(crate::project::HoleShape {
                diameter,
                end: crate::project::HoleEnd::Flat,
                angle: None,
                tip: None,
            });
        });
    }

    fn through_hole(p: &mut Project, id: u32, at: [f64; 2], diameter: f64, top: f64) {
        another_shape(p, 12, id, circle_ring(at, diameter), |f| {
            f.top = Some(top);
            f.floor = 0.0;
            f.hole = Some(crate::project::HoleShape {
                diameter,
                end: crate::project::HoleEnd::Through,
                angle: None,
                tip: None,
            });
        });
    }

    /// A wide flat-bottomed hole and a narrow one through its floor, on one
    /// centre, in one drilling: holes of their own, the wide one first, each
    /// said of as it is. If this fails, a 7 mm hole is drilled as a 3 mm
    /// one with nothing said, said to keep a point though it is drilled
    /// through, or refused for the narrow one's width.
    #[test]
    fn a_wide_and_a_narrow_hole_on_one_centre_are_holes_of_their_own() {
        let mut p = with_holes_and_edges(vec![]);
        flat_hole(&mut p, 37, [25.0, 10.0], 7.0, 6.0, 4.0);
        through_hole(&mut p, 38, [25.0, 10.0], 3.0, 4.0);
        p.steps = vec![tied_drilling("d", vec![38, 37], "t-drill")];
        let preview = preview(&p, "d", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        let built = &preview.built;
        assert_eq!(comes_over(built, [25.0, 10.0]), 2);
        assert!(built.warnings.contains(
            &"Shape 37 is a hole wider than \"Ø3 Drill\", which is 3 mm: it comes out 3 mm wide.".to_string()
        ));
        let flat = built.warnings.iter().find(|w| w.contains("flat floor")).unwrap();
        assert!(flat.starts_with("Shape 37 has a flat floor"), "{flat}");
        // The wide one from 2 mm to its floor at 4, then the narrow one from
        // there through.
        let moves = ends(built);
        let first_below = moves.iter().position(|q| q[2] < -4.0 - 1e-6).unwrap();
        assert!(moves[..first_below].iter().any(|q| (q[2] + 4.0).abs() < 1e-6));
        // A drill of 6 mm is refused for the narrow one alone.
        let mut six = twist_drill();
        six.id = "t-drill6".into();
        six.diameter = 6.0;
        p.tools.push(six);
        p.steps = vec![tied_drilling("d", vec![38, 37], "t-drill6")];
        let said = build(&p, "d", Part::Pocket).unwrap_err();
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].starts_with("Shape 38 is a hole 3 mm wide"), "{said:?}");
    }

    /// A lid's top bevelled all round, with a rebate 1.1 mm below it on one
    /// side: the floor beside the edge steps up there, and the bevel is
    /// judged by the shallowest floor along its whole track, wherever its
    /// track begins. If this fails, the tip runs into the rebate's floor
    /// because another stretch of the track lay over a deeper one.
    #[test]
    fn the_floor_beside_an_edge_is_read_all_along_it() {
        use crate::project::{EdgeShape, FeatureKind as Kind};
        let mut p = with_holes_and_edges(vec![]);
        // Nothing else of the part where the lid is: the hole ending in a
        // point, 14, lies across its east side.
        p.design.as_mut().unwrap().regions.retain(|r| ![11, 12, 14, 30, 31].contains(&r.id));
        let lid = square_ring(15.0, 8.0, 35.0, 20.0);
        let island: Vec<Point> = lid.iter().rev().copied().collect();
        // Round the lid, a floor at 3; on its east side, a rebate at 4.9,
        // and the lower floor inside it.
        another_shape(&mut p, 10, 51, square_ring(10.0, 6.0, 40.0, 22.0), |f| {
            f.top = Some(6.0);
            f.floor = 4.9;
        });
        another_shape(&mut p, 10, 52, square_ring(10.0, 6.0, 35.0, 22.0), |f| {
            f.top = Some(4.9);
            f.floor = 3.0;
        });
        for id in [51, 52] {
            region_mut(&mut p, id).holes = vec![island.clone()];
        }
        another_shape(&mut p, 10, 50, lid.clone(), |f| {
            f.kind = Kind::Edge;
            f.top = Some(6.0);
            f.floor = 5.0;
            f.edge = Some(EdgeShape {
                side: Side::Outside,
                width: 1.0,
                angle: Some(45.0),
                radius: None,
            });
        });
        // Every place the track might begin.
        for turn in 0..4 {
            let mut turned = lid.clone();
            turned.rotate_left(turn);
            region_mut(&mut p, 50).outer = turned;
            p.steps = vec![tied_chamfer("c", vec![50], "t-v90")];
            let said = build(&p, "c", Part::Pocket).unwrap_err();
            assert!(
                said[0].contains("below the floor of shape 51 beside the edge, 3.1 mm deep: lessen the step's tip clearance from 0.2 mm to "),
                "{turn}: {said:?}"
            );
        }
        // With what the words say, it is cut.
        let said = build(&p, "c", Part::Pocket).unwrap_err().remove(0);
        let to: f64 = said
            .split("to ")
            .last()
            .unwrap()
            .split(' ')
            .next()
            .unwrap()
            .parse()
            .unwrap();
        if let Task::Chamfer { tip_clearance, .. } = &mut p.steps[0].task {
            *tip_clearance = to;
        }
        let preview = preview(&p, "c", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
    }

    /// A boss in a pocket, its top 2 mm below the pocket's rim, bevelled
    /// round with a V-bit wide enough to reach the pocket's wall: the bit's
    /// cone would shave the wall's top; refused, naming the wall's shape and
    /// a bit narrow enough. With the wall low enough, it is cut. If this
    /// fails, the cone takes a strip off the pocket's wall all along it,
    /// which the simulation cannot hold against the model.
    #[test]
    fn a_chamfers_bit_is_held_against_the_parts_own_walls() {
        use crate::project::{EdgeShape, FeatureKind as Kind};
        let boss = square_ring(25.0, 9.0, 40.0, 19.0);
        let with_rim = |rim: f64| {
            let mut p = with_holes_and_edges(vec![]);
            p.design.as_mut().unwrap().regions.retain(|r| r.id != 30);
            another_shape(&mut p, 11, 40, square_ring(22.0, 6.0, 43.0, 22.0), |f| {
                f.top = Some(rim);
                f.floor = 2.0;
            });
            region_mut(&mut p, 40).holes = vec![boss.iter().rev().copied().collect()];
            // The boss's top, as the part's shapes have it: the pocket at
            // the height of its top, the boss in it; and the part's top at
            // the pocket's rim.
            another_shape(&mut p, 11, 42, square_ring(22.0, 6.0, 43.0, 22.0), |f| {
                f.top = Some(rim);
                f.floor = 4.0;
            });
            region_mut(&mut p, 10).feature.as_mut().unwrap().floor = rim;
            another_shape(&mut p, 11, 41, boss.clone(), |f| {
                f.kind = Kind::Edge;
                f.top = Some(4.0);
                f.floor = 3.0;
                f.edge = Some(EdgeShape {
                    side: Side::Outside,
                    width: 1.0,
                    angle: Some(45.0),
                    radius: None,
                });
            });
            p.steps = vec![tied_chamfer("c", vec![41], "t-v90")];
            p
        };
        let said = build(&with_rim(6.0), "c", Part::Pocket).unwrap_err();
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(
            said[0].starts_with("Going round shape 41, \"90° V Ø6\" would cut into the wall of shape 40, "),
            "{said:?}"
        );
        assert!(said[0].contains("choose a bit no more than 5."), "{said:?}");
        let preview = preview(&with_rim(5.5), "c", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
    }

    /// A chamfer after a pocket that leaves 1.5 mm on the floor its edge's
    /// top is on, in the list: it comes down from above what was left, and
    /// its bevel is where the model has it once the rest is taken. If this
    /// fails, the bit comes fast down into the material that was left.
    #[test]
    fn a_chamfer_after_material_left_on_its_floor_comes_down_above_it() {
        let mut p = with_holes_and_edges(vec![
            tied_pocket("rough", vec![10], &["t-six"]),
            tied_pocket("bore", vec![11], &["t-endmill"]),
            tied_chamfer("c", vec![31], "t-v90"),
            tied_pocket("finish", vec![10], &["t-six"]),
        ]);
        for id in ["rough", "finish"] {
            tie_of(&mut p, id).margin = 0.0;
        }
        tie_of(&mut p, "rough").leave = 1.5;
        let list = crate::timeline::timeline(&p).unwrap();
        for step in &list.steps {
            assert_eq!(step.errors, Vec::<String>::new(), "{}", step.step_id);
            assert_eq!(step.problems, [], "{}", step.step_id);
        }
        // The bevel's depths are the model's: from 2 mm at 0.5 out from the
        // rim to 2.5 at it.
        let built = build(&p, "c", Part::Pocket).unwrap();
        let deepest = ends(&built).iter().map(|q| q[2]).fold(0.0, f64::min);
        let alone = build(&with_holes_and_edges(vec![tied_chamfer("c", vec![31], "t-v90")]), "c", Part::Pocket).unwrap();
        let alone_deepest = ends(&alone).iter().map(|q| q[2]).fold(0.0, f64::min);
        assert!((deepest - alone_deepest).abs() < 1e-6, "{deepest} {alone_deepest}");
    }

    /// A wide inside bevel with a narrow V-bit: its first layers come down
    /// over the material beside the opening, which its own preview takes as
    /// gone to the edge's top as far as the bevel and the bit reach. If
    /// this fails, the step's own preview says a rapid goes into material the
    /// list knows is gone.
    #[test]
    fn a_wide_inside_bevels_own_preview_takes_the_material_above_it_as_gone() {
        let mut p = with_holes_and_edges(vec![]);
        {
            let f = region_mut(&mut p, 31).feature.as_mut().unwrap();
            let edge = f.edge.as_mut().unwrap();
            edge.angle = Some(60.0);
            edge.width = 3.0;
            f.floor = 6.0 - 3.0 / 60f64.to_radians().tan();
        }
        let mut narrow = p.tools.iter().find(|t| t.id == "t-v90").unwrap().clone();
        narrow.id = "t-v120".into();
        narrow.name = "120° V Ø3.175".into();
        narrow.tip_angle = Some(120.0);
        narrow.diameter = 3.175;
        narrow.shank_diameter = 3.175;
        p.tools.push(narrow);
        p.steps = vec![tied_chamfer("c", vec![31], "t-v120")];
        let preview = preview(&p, "c", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        assert!(preview.built.notes.iter().any(|n| n.contains("layers")), "{:?}", preview.built.notes);
    }

    /// What a step leaves above floors is for floors: a lifted part's
    /// outline, and a hole through it, go to the part's bottom whatever is
    /// left. If this fails, a hole meets the part's bottom narrower than it
    /// is, and the outline leaves the part on a skin of waste.
    #[test]
    fn what_is_left_above_floors_is_not_left_above_a_parts_bottom() {
        let mut p = with_holes_and_edges(vec![tied_contour("c", vec![20], false)]);
        tie_of(&mut p, "c").leave = 0.5;
        let cuts = crate::heights::shape_cuts(&p, &p.steps[0]).unwrap();
        assert_eq!(cuts[0].depth, Some(8.0 - 1.5));
        through_hole(&mut p, 36, [60.0, 30.0], 3.0, 7.5);
        {
            let f = region_mut(&mut p, 36).feature.as_mut().unwrap();
            f.model = 2;
            f.floor = 1.5;
        }
        region_mut(&mut p, 36).layer = 2;
        p.steps = vec![tied_drilling("d", vec![36], "t-drill")];
        tie_of(&mut p, "d").leave = 0.5;
        let built = build(&p, "d", Part::Pocket).unwrap();
        assert!((cut_over(&built, [60.0, 30.0], 1e-6).0 + (6.5 + drill_point_3())).abs() < 1e-3);
    }

    /// Material left above the floors that is not left on a shape cut right
    /// through, on a part's outline or down to its bottom is said once for the
    /// step, naming those shapes. If this fails, a leave that does nothing is
    /// not said, or is said for a step that has none, or once for each shape.
    #[test]
    fn a_leave_that_does_nothing_is_said_once_for_the_step() {
        let said = |b: &Built| -> Vec<String> {
            b.notes
                .iter()
                .filter(|n| n.contains("left above the floors was asked for"))
                .cloned()
                .collect()
        };
        // A contour round the lifted part's outline (20), and the first
        // part's (13), cut to their parts' bottoms.
        let mut p = with_holes_and_edges(vec![tied_contour("c", vec![20], false)]);
        tie_of(&mut p, "c").leave = 0.5;
        let notes = said(&build(&p, "c", Part::Pocket).unwrap());
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].starts_with("0.5 mm left above the floors was asked for, and none is left on shape 20:"), "{}", notes[0]);
        assert!(notes[0].contains("draw a shape with its own depth"));
        // Several shapes: still one note, naming each.
        p.steps = vec![tied_contour("c", vec![13, 20], false)];
        tie_of(&mut p, "c").leave = 0.5;
        let notes = said(&build(&p, "c", Part::Pocket).unwrap());
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].contains("shapes 13 and 20"), "{}", notes[0]);
        // Nothing asked for, nothing said.
        tie_of(&mut p, "c").leave = 0.0;
        assert!(said(&build(&p, "c", Part::Pocket).unwrap()).is_empty());
        // A pocket on floors that take it.
        let mut p = with_holes_and_edges(vec![tied_pocket("p", vec![11], &["t-endmill"])]);
        tie_of(&mut p, "p").leave = 0.5;
        assert!(said(&build(&p, "p", Part::Pocket).unwrap()).is_empty());
        // A pocket on the outline of a part lifted off the bottom, and one
        // on the first part's outline: its areas take the leave, so none is said.
        for outline in [13, 20] {
            let mut p = with_holes_and_edges(vec![tied_pocket("p", vec![outline], &["t-endmill"])]);
            tie_of(&mut p, "p").leave = 0.5;
            if let Ok(built) = build(&p, "p", Part::Pocket) {
                assert!(said(&built).is_empty(), "{outline}: {:?}", built.notes);
            }
        }
        // A step mixing shapes that take the leave (11) with one that does
        // not (12, right through): only the latter is named.
        let mut p = with_holes_and_edges(vec![tied_pocket("p", vec![11, 12], &["t-endmill"])]);
        tie_of(&mut p, "p").leave = 0.5;
        let notes = said(&build(&p, "p", Part::Pocket).unwrap());
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].contains("none is left on shape 12:"), "{}", notes[0]);
        assert!(!notes[0].contains("11"), "{}", notes[0]);
        // A drilling: a hole right through (12) is named, a blind one (14) is not.
        let mut p = with_holes_and_edges(vec![tied_drilling("d", vec![12, 14], "t-drill")]);
        tie_of(&mut p, "d").leave = 0.3;
        let notes = said(&build(&p, "d", Part::Pocket).unwrap());
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].contains("none is left on shape 12:"), "{}", notes[0]);
        let mut blind = with_holes_and_edges(vec![tied_drilling("d", vec![14], "t-drill")]);
        tie_of(&mut blind, "d").leave = 0.3;
        assert!(said(&build(&blind, "d", Part::Pocket).unwrap()).is_empty());
        // Leave 0 on a contour right through: nothing asked, nothing said.
        let mut p = with_holes_and_edges(vec![tied_contour("c", vec![13], false)]);
        tie_of(&mut p, "c").leave = 0.0;
        assert!(said(&build(&p, "c", Part::Pocket).unwrap()).is_empty());
        // A joined file carries the note once, with its part's name.
        let mut p = with_holes_and_edges(vec![
            tied_contour("c", vec![20], false),
            tied_pocket("p", vec![11], &["t-endmill"]),
        ]);
        tie_of(&mut p, "c").leave = 0.5;
        tie_of(&mut p, "p").leave = 0.5;
        let ids = vec!["c".to_string(), "p".to_string()];
        let joined = build_combined(&p, &ids).unwrap();
        let notes = said(&joined);
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].contains(": 0.5 mm left above the floors"), "{}", notes[0]);
        assert!(notes[0].contains("none is left on shape 20:"), "{}", notes[0]);
    }

    /// A pointed or flat hole whose bottom is the stock's bottom, and no
    /// hole right through: refused in words, as a drawn drilling to the
    /// bottom is. If this fails, the drill's tip ends on the spoilboard
    /// with nothing said, or a pointed hole is said to be of no known depth.
    #[test]
    fn a_blind_hole_on_the_stocks_bottom_is_refused_in_words() {
        let mut p = with_holes_and_edges(vec![tied_drilling("d", vec![30], "t-drill")]);
        region_mut(&mut p, 30).feature.as_mut().unwrap().floor = 0.0;
        assert_eq!(
            build(&p, "d", Part::Pocket).unwrap_err(),
            ["Shape 30 has its flat floor on the stock's bottom, and is no hole right through: drilled to it, the tool would cut through the stock there. Leave material above the floors, or make the stock thicker."]
        );
        let mut p = with_holes_and_edges(vec![tied_drilling("d", vec![14], "t-drill")]);
        region_mut(&mut p, 14).feature.as_mut().unwrap().hole.as_mut().unwrap().tip = Some(0.0);
        assert_eq!(
            build(&p, "d", Part::Pocket).unwrap_err(),
            ["Shape 14 ends in a point on the stock's bottom: drilled to it, the tool would cut through the stock there. Leave material above the floors, or make the stock thicker."]
        );
        // With material left above, it is drilled short of the bottom.
        tie_of(&mut p, "d").leave = 0.5;
        assert!(build(&p, "d", Part::Pocket).is_ok());
    }

    /// The words of a drilling, true in each case: a narrower drill with
    /// the hole's angle goes to the point; a hole whose point's depth is not
    /// known; a flat floor with material left above it; a drill to a point less
    /// what is left. If this fails, the words say what the file does not.
    #[test]
    fn a_drillings_words_say_what_it_does() {
        // A drill of 2 mm with the hole's angle in a hole of 3: to its point.
        let mut p = with_holes_and_edges(vec![tied_drilling("d", vec![14], "t-drill2")]);
        let mut two = twist_drill();
        two.id = "t-drill2".into();
        two.name = "Ø2 Drill".into();
        two.diameter = 2.0;
        p.tools.push(two);
        let built = build(&p, "d", Part::Pocket).unwrap();
        assert!(!built.warnings.iter().any(|w| w.contains("blunter")), "{:?}", built.warnings);
        let tip = 8.0 - (2.0 - drill_point_3());
        assert!((cut_over(&built, [35.0, 12.0], 1e-6).0 + tip).abs() < 1e-3);
        assert!(built.notes.iter().any(|n| n.starts_with("Shape 14 is drilled to its point")));
        // A hole whose point's depth is not known.
        let mut p = with_holes_and_edges(vec![tied_drilling("d", vec![14], "t-drill")]);
        region_mut(&mut p, 14).feature.as_mut().unwrap().hole.as_mut().unwrap().tip = None;
        let built = build(&p, "d", Part::Pocket).unwrap();
        assert!(built.warnings.contains(
            &"Shape 14 ends in a point whose depth is not known: the drill's tip goes down to where the hole's full width ends, 6 mm deep, and no further.".to_string()
        ));
        assert!((cut_over(&built, [35.0, 12.0], 1e-6).0 + 6.0).abs() < 1e-3);
        // A flat floor with 0.5 mm left above it.
        let mut p = with_holes_and_edges(vec![tied_drilling("d", vec![30], "t-drill")]);
        tie_of(&mut p, "d").leave = 0.5;
        let built = build(&p, "d", Part::Pocket).unwrap();
        assert!(built.warnings.iter().any(|w| w.ends_with(&format!(
            "its full width ends {} mm above where it stops, 0.5 mm above the floor. An end mill plunged cuts it flat.",
            num((drill_point_3() * 100.0).round() / 100.0)
        ))), "{:?}", built.warnings);
        assert!((cut_over(&built, [25.0, 18.0], 1e-6).0 + 3.5).abs() < 1e-3);
    }

    /// Edges with different shapes beside them are each named in what is to
    /// be cut first. If this fails, the step names only one, and the other
    /// edge's neighbour is not cut first.
    #[test]
    fn a_chamfer_names_what_is_to_be_cut_beside_each_edge() {
        let p = with_holes_and_edges(vec![tied_chamfer("c", vec![15, 31], "t-v90")]);
        let built = build(&p, "c", Part::Pocket).unwrap();
        let first = built.before.iter().find(|b| b.contains("has been cut") || b.contains("have been cut")).unwrap();
        assert!(first.starts_with("Run this after the part's outline and shape 11 have been cut.") || first.starts_with("Run this after shape 11 and the part's outline have been cut."), "{first}");
    }

    /// A bevel wider than its bit cuts from one track: in layers, said once
    /// for its width; and one on a shape too narrow for it is refused. If
    /// this fails, the bit's body runs through material on a wide bevel, or a
    /// bevel is cut past the far side of a narrow shape.
    #[test]
    fn a_wide_bevel_is_cut_in_layers_and_a_narrow_shape_refused() {
        let mut p = with_holes_and_edges(vec![tied_chamfer("c", vec![33], "t-v90")]);
        {
            let f = region_mut(&mut p, 33).feature.as_mut().unwrap();
            f.edge.as_mut().unwrap().width = 2.9;
            f.floor = 7.5 - 2.9;
        }
        let preview = preview(&p, "c", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        let notes: Vec<&String> = preview.built.notes.iter().filter(|n| n.contains("layers")).collect();
        assert_eq!(notes.len(), 1, "{:?}", preview.built.notes);
        assert!(notes[0].contains("so a 2.9 mm bevel is cut in"), "{notes:?}");
        // The narrowest V-bit the project carries that cuts it from one track
        // is named, whatever their order; the page reads the note so
        // (`withOneTrackBit` in web/src/model/edgeBits.ts, which a test there
        // pins to this sentence: LAYERED in edgeBits.test.ts. Change one, change both).
        assert!(notes[0].starts_with("\"90° V Ø6\" bevels "), "{notes:?}");
        assert!(notes[0].contains(" mm from one track, so a 2.9 mm bevel is cut in "), "{notes:?}");
        assert!(notes[0].ends_with(" times round each outline. \"90° V Ø12\" would cut it from one track."), "{notes:?}");
        let mut wider = p.tools.iter().find(|t| t.id == "t-v90-wide").unwrap().clone();
        wider.id = "t-v90-wider".into();
        wider.name = "90° V Ø20".into();
        wider.diameter = 20.0;
        p.tools.insert(0, wider);
        let again = super::preview(&p, "c", Part::Pocket).unwrap();
        let note = again.built.notes.iter().find(|n| n.contains("layers")).unwrap();
        assert!(note.ends_with("\"90° V Ø12\" would cut it from one track."), "{note}");
        region_mut(&mut p, 33).outer = square_ring(60.0, 20.0, 61.0, 22.0);
        assert_eq!(
            build(&p, "c", Part::Pocket).unwrap_err(),
            ["Shape 33 is too narrow for its bevel, 2.9 mm wide."]
        );
    }

    /// What the page asks of the tools of the owner's list, which the core
    /// does not see, to name one that cuts a bevel from one track: the same
    /// width the chamfer itself judges by. If this fails, the page names a
    /// bit the core would cut in layers too, or none where one would do.
    #[test]
    fn the_page_is_told_how_wide_each_v_bit_bevels_from_one_track() {
        let p = with_holes_and_edges(vec![]);
        let tools: Vec<Tool> = ["t-v90", "t-v90-wide", "t-round2", "t-drill"]
            .iter()
            .map(|id| p.tools.iter().find(|t| t.id == *id).unwrap().clone())
            .collect();
        let widths = one_track_widths(&tools, 0.2);
        for (tool, width) in tools.iter().zip(&widths) {
            match edge_bit(tool) {
                Some(bit @ EdgeBit::V { .. }) => {
                    assert_eq!(*width, Some(chamfer::one_track_width(&bit, 0.2)), "{}", tool.id)
                }
                _ => assert_eq!(*width, None, "{}", tool.id),
            }
        }
        // A wider V-bit bevels wider; more clearance, narrower.
        assert!(widths[1].unwrap() > widths[0].unwrap());
        assert!(one_track_widths(&tools, 0.6)[0].unwrap() < widths[0].unwrap());
        assert_eq!(one_track_widths(&tools[2..], 0.2), [None, None]);
    }

    /// A hole through a part lifted less than a drill's point goes through
    /// the stock by its point, and says so. If this fails, the drill's point
    /// cuts into the spoilboard unsaid.
    #[test]
    fn a_hole_through_a_part_lifted_less_than_the_point_says_where_the_point_goes() {
        let mut p = with_holes_and_edges(vec![]);
        through_hole(&mut p, 36, [60.0, 30.0], 3.0, 7.5);
        {
            let f = region_mut(&mut p, 36).feature.as_mut().unwrap();
            f.model = 2;
            f.top = Some(6.5);
            f.floor = 0.5;
        }
        region_mut(&mut p, 36).layer = 2;
        p.design.as_mut().unwrap().models[1].lift = 0.5;
        p.steps = vec![tied_drilling("d", vec![36], "t-drill")];
        let built = build(&p, "d", Part::Pocket).unwrap();
        let past = 7.5 + drill_point_3() - 8.0;
        assert!((built.stock.through - past).abs() < 1e-9);
        assert!(built.before.contains(&format!(
            "Put a spoilboard under the stock: the drill's point goes {} mm past its bottom.",
            num((past * 100.0).round() / 100.0)
        )));
    }

    /// An end mill through a hole as wide as it: the stock's through cut
    /// past the bottom, and its words. If this fails, an end mill stops
    /// short of the bottom, or its plunge is unsaid.
    #[test]
    fn an_end_mill_goes_through_a_hole_as_wide_as_it() {
        let mut p = with_holes_and_edges(vec![tied_drilling("d", vec![12], "t-endmill")]);
        region_mut(&mut p, 12).outer = circle_ring([15.0, 12.0], 3.175);
        region_mut(&mut p, 12).feature.as_mut().unwrap().hole.as_mut().unwrap().diameter = 3.175;
        let built = build(&p, "d", Part::Pocket).unwrap();
        assert!((cut_over(&built, [15.0, 12.0], 1e-6).0 + 8.2).abs() < 1e-6);
        assert!((built.stock.through - 0.2).abs() < 1e-9);
        assert!(built.before.contains(&"Put a spoilboard under the stock: the end mill goes 0.2 mm past its bottom.".to_string()));
        assert!(built.warnings.iter().any(|w| w.contains("is plunged straight down")));
    }

    /// A drill as wide as its shank only up to its shoulder is refused for a
    /// hole its shank would go into. If this fails, the shank is driven into
    /// the material round the hole.
    #[test]
    fn a_drills_shank_is_held_to_its_shoulder() {
        let mut p = with_holes_and_edges(vec![tied_drilling("d", vec![12], "t-drill")]);
        let drill = p.tools.iter_mut().find(|t| t.id == "t-drill").unwrap();
        drill.shank_diameter = 6.0;
        drill.shoulder_length = Some(4.0);
        let said = build(&p, "d", Part::Pocket).unwrap_err();
        assert_eq!(
            said,
            ["Shape 12 is drilled 9.1 mm deep, but \"Ø3 Drill\" is as wide as its shank, 6 mm, from 4 mm up."]
        );
    }

    /// A tied chamfer in one file with other steps, and in the list after
    /// what is beside its edge. If this fails, a file for the stock refuses
    /// it, or the list finds it in material.
    #[test]
    fn a_tied_chamfer_goes_into_one_file_and_into_the_list() {
        let mut p = with_holes_and_edges(vec![
            tied_pocket("top", vec![10], &["t-six"]),
            tied_pocket("bore", vec![11], &["t-endmill"]),
            tied_chamfer("c", vec![31], "t-v90"),
        ]);
        tie_of(&mut p, "top").margin = 0.0;
        let ids = vec!["top".to_string(), "bore".to_string(), "c".to_string()];
        let joined = preview_combined(&p, &ids).unwrap();
        assert_eq!(joined.problems, []);
        assert_eq!(tool_changes(&joined.built).len(), 3);
        for step in &crate::timeline::timeline(&p).unwrap().steps {
            assert_eq!(step.errors, Vec::<String>::new(), "{}", step.step_id);
        }
    }

    /// A chamfer shapes its edge where the model has it, though a step
    /// before leaves material on the face round it: what is left there is not
    /// its own to start above. If this fails, a bevel is cut too high by
    /// what another step leaves.
    #[test]
    fn a_chamfer_starts_at_its_edge_whatever_is_left_round_it() {
        let mut p = with_holes_and_edges(vec![
            tied_pocket("top", vec![10], &["t-six"]),
            tied_chamfer("c", vec![31], "t-v90"),
        ]);
        tie_of(&mut p, "top").leave = 0.5;
        let cuts = crate::heights::shape_cuts(&p, &p.steps[1]).unwrap();
        assert_eq!(cuts[0].start, 2.0);
    }

    /// What keeps a pocket or a contour tied to the model from being cut is
    /// said as `heights` says it, and nothing is made. If this fails, a step
    /// with a lost shape, a drawn shape or a part that does not fit is cut
    /// all the same, or refused for something else.
    #[test]
    fn a_tied_pocket_or_contour_is_refused_for_what_its_shapes_cannot_be() {
        let p = crate::project::tests::sample_with_model_shapes();
        let said = build(&p, "m-lost", Part::Pocket).unwrap_err();
        assert_eq!(
            said,
            ["1 of its shapes is not in the part's new STEP file (shape 16): take it out, or choose another."]
        );
        let mut mixed = p.clone();
        mixed.steps.iter_mut().find(|s| s.id == "m-contour").unwrap().region_ids.push(0);
        assert!(build(&mixed, "m-contour", Part::Pocket).unwrap_err()[0]
            .starts_with("The part's shapes and drawn shapes: not in one operation."));
        let mut thin = p.clone();
        thin.base.thickness = 5.0;
        assert!(build(&thin, "m-pocket", Part::Pocket).unwrap_err()[0]
            .ends_with("So shapes 10, 11 and 12 are not cut."));
        // A pocket has no second part, tied or not.
        assert!(build(&on_a_part(vec![tied_pocket("p", vec![11], &["t-endmill"])]), "p", Part::Plug).is_err());
    }

    // Steps tied to the model, on hand-made shapes of a part.

    /// An end mill of 6 mm.
    fn six() -> Tool {
        Tool {
            id: "t-six".into(),
            flute_length: Some(22.0),
            cutting: vec![CuttingSettings::new(Material::HARDWOOD, 12000, 1000.0, 300.0, 2.4, 2.0)],
            ..Tool::new("Ø6 end mill", ToolKind::FlatEnd, 6.0)
        }
    }

    /// A square from one corner to the other, counter-clockwise.
    fn square_ring(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Point> {
        vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
    }

    /// The sample with a model's shapes, in a stock 8 mm thick and with
    /// `steps` alone. Its first part, 6 mm high, stands on the stock's
    /// bottom, its top 2 mm below the surface. Of it: its top (10), open all
    /// round, running 6 mm into the waste and past the stock's corner; a
    /// counterbore from its top down to 3 mm above the stock's bottom (11,
    /// 10 to 20 by 8 to 16); a hole 4 mm square right through the
    /// counterbore's floor (12, 13 to 17 by 10 to 14); its outline (13, 5
    /// to 45 by 4 to 24), with the hole through it. The second part is
    /// lifted 1.5 mm off the stock's bottom: its outline (20). An end mill
    /// of 6 mm beside the sample's of 3.175.
    fn on_a_part(steps: Vec<Step>) -> Project {
        let mut p = crate::project::tests::sample_with_model_shapes();
        p.base.thickness = 8.0;
        let hole = square_ring(13.0, 10.0, 17.0, 14.0);
        for r in &mut p.design.as_mut().unwrap().regions {
            match r.id {
                12 => r.outer = hole.clone(),
                13 => r.holes.clear(),
                _ => {}
            }
        }
        p.tools.push(six());
        p.steps = steps;
        p
    }

    /// A step of the sample tied to the model, with nothing left above
    /// the floors and the tool let past the part's open edges.
    fn tied_step(id: &str, shapes: Vec<u32>, task: Task) -> Step {
        let sample = crate::project::tests::sample_with_model_shapes();
        let template = sample.steps.iter().find(|s| s.id == "m-pocket").unwrap();
        Step {
            id: id.into(),
            name: id.into(),
            region_ids: shapes,
            task,
            from_model: Some(crate::project::FromModel::default()),
            ..template.clone()
        }
    }

    /// A pocket tied to the model, with these end mills. Its typed depths
    /// would cut every shape 1 mm deep from the surface.
    fn tied_pocket(id: &str, shapes: Vec<u32>, tools: &[&str]) -> Step {
        tied_step(
            id,
            shapes,
            Task::Pocket {
                depth: 1.0,
                start_depth: 0.0,
                pattern: Pattern::Offset,
                direction: PassDirection::Longer,
                clearing_tool_ids: tools.iter().map(|t| t.to_string()).collect(),
                rest: false,
            },
        )
    }

    /// A contour tied to the model with the sample's end mill. Its typed
    /// numbers would cut inside, 1 mm deep.
    fn tied_contour(id: &str, shapes: Vec<u32>, tabs: bool) -> Step {
        tied_step(
            id,
            shapes,
            Task::Contour {
                tabs_at: Vec::new(),
                tabs_free: Vec::new(),
                tabs_by: Default::default(),
                side: Side::Inside,
                depth: Some(1.0),
                start_depth: 0.0,
                tabs,
                tool_id: Some("t-endmill".into()),
            },
        )
    }

    fn tie_of<'a>(p: &'a mut Project, id: &str) -> &'a mut crate::project::FromModel {
        let step = p.steps.iter_mut().find(|s| s.id == id).unwrap();
        step.from_model.as_mut().unwrap()
    }

    fn area_of(p: &Project, id: u32) -> Region {
        p.design.as_ref().unwrap().placed_regions(&[id]).remove(0)
    }

    /// Checks the simulated stock against what each shape may be cut to:
    /// every cell in the shapes no deeper than the deepest of those it lies
    /// in allows, and every cell outside them, where nothing was gone
    /// before, uncut. Cells within `edge` of an outline are left out, for
    /// the grid and what the file's own simulation takes as gone round a
    /// shape. Returns how many cells lie in the shapes.
    fn no_deeper_than(preview: &Preview, floors: &[(Region, f64)], edge: f64) -> usize {
        let map = &preview.map;
        let mut inside = 0;
        for iy in 0..map.ny {
            for ix in 0..map.nx {
                let q = map.centre(ix, iy);
                let z = map.at(ix, iy) as f64;
                if floors.iter().any(|(r, _)| r.distance_to_boundary(q) < edge) {
                    continue;
                }
                let most = floors
                    .iter()
                    .filter(|(r, _)| r.contains(q))
                    .map(|(_, depth)| *depth)
                    .fold(None, |most: Option<f64>, d| Some(most.map_or(d, |m| m.max(d))));
                match most {
                    Some(depth) => {
                        inside += 1;
                        assert!(z >= -depth - 1e-3, "cut to {z} at {q:?}, below {depth}");
                    }
                    None => assert_eq!(z, 0.0, "cut outside the shapes at {q:?}"),
                }
            }
        }
        inside
    }

    fn sampled(preview: &Preview, at: [f64; 2]) -> f64 {
        preview.map.sample(at[0], at[1]).unwrap() as f64
    }

    /// Where each cutting move of a built file ends, in order.
    fn ends(built: &Built) -> Vec<[f64; 3]> {
        built
            .interpreted
            .segments
            .iter()
            .filter(|s| !s.rapid)
            .map(|s| s.to)
            .collect()
    }

    fn near(a: Option<[f64; 4]>, b: [f64; 4]) -> bool {
        a.is_some_and(|a| (0..4).all(|k| (a[k] - b[k]).abs() < 1e-6))
    }

    /// The tool changes of a built file, in order: the numbers loaded.
    fn tool_changes(built: &Built) -> Vec<u32> {
        built
            .program
            .moves
            .iter()
            .filter_map(|m| match m {
                Move::ToolChange { number } => Some(*number),
                _ => None,
            })
            .collect()
    }

    /// Decision 8: a counterbore selected alone is cleared as a whole disc,
    /// over the hole in its floor as well, down to its own floor and no
    /// deeper, from where it starts. If this fails, a shape is cut into what
    /// is deeper inside it, or below its floor into the part, or not cut
    /// whole.
    #[test]
    fn a_counterbore_alone_is_cleared_as_a_whole_disc_to_its_floor() {
        let p = on_a_part(vec![tied_pocket("p", vec![11], &["t-endmill"])]);
        let preview = preview(&p, "p", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        let built = &preview.built;
        // Over the hole too, 5 mm down, and no deeper anywhere.
        assert!((sampled(&preview, [15.0, 12.0]) + 5.0).abs() < 1e-4);
        assert!((sampled(&preview, [11.5, 9.5]) + 5.0).abs() < 1e-4);
        let deepest = cuts(built).iter().map(|q| q[2]).fold(0.0, f64::min);
        assert!((deepest + 5.0).abs() < 1e-6, "{deepest}");
        // And from 2 mm down, where the counterbore starts: the material above
        // is the part's top, which this step does not cut.
        let highest = ends(built).iter().map(|q| q[2]).fold(f64::MIN, f64::max);
        assert!((highest + 2.0).abs() < 1e-6, "{highest}");
        assert!(no_deeper_than(&preview, &[(area_of(&p, 11), 5.0)], 0.3) > 1000);
        assert_eq!(built.stock.through, 0.0);
        assert_eq!(
            built.before,
            ["Run this after the material above 2 mm is gone: its shapes start at the part's top."]
        );
        assert!(!built.notes.iter().any(|n| n.contains("right through")));
    }

    /// With the hole selected as well, it is cut right through, starting
    /// from the counterbore's floor, which the same step cut first. If this
    /// fails, the tool goes down into the hole through material the step has
    /// not taken yet (a rapid move through the stock), the hole is not cut
    /// through, or the counterbore is cut deeper than its floor.
    #[test]
    fn a_hole_in_a_counterbore_goes_right_through_from_the_counterbores_floor() {
        let p = on_a_part(vec![tied_pocket("p", vec![12, 11], &["t-endmill"])]);
        let preview = preview(&p, "p", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        let built = &preview.built;
        // The counterbore to 5 mm, the hole through the stock and 0.2 past.
        assert!((sampled(&preview, [11.5, 9.5]) + 5.0).abs() < 1e-4);
        assert!(sampled(&preview, [15.0, 12.0]) <= -8.0);
        let floors = [(area_of(&p, 11), 5.0), (area_of(&p, 12), f64::INFINITY)];
        no_deeper_than(&preview, &floors, 0.3);
        // Every cut below the counterbore's floor is in the hole, and none
        // starts above that floor there.
        let hole = offset(&[area_of(&p, 12)], 0.01);
        for q in cuts(built).iter().filter(|q| q[2] < -5.0 - 1e-6) {
            assert!(hole[0].contains([q[0], q[1]]), "{q:?}");
        }
        // The counterbore first, down to its floor, the hole after it.
        let moves = cuts(built);
        let first_in_hole = moves.iter().position(|q| q[2] < -5.0 - 1e-6).unwrap();
        assert!(moves[..first_in_hole].iter().any(|q| (q[2] + 5.0).abs() < 1e-6));
        assert!((moves[first_in_hole - 1][2] + 5.0).abs() < 1e-6);
        assert!((built.stock.through - 0.2).abs() < 1e-9);
        assert!(built
            .notes
            .contains(&"Shape 12 is cut right through the stock, as it goes through the part.".to_string()));
        assert!(built
            .before
            .contains(&"Put a spoilboard under the stock: the pocket goes 0.2 mm past its bottom.".to_string()));
        // Only the counterbore expects material gone above it: the step cuts
        // what is above the hole itself.
        assert_eq!(
            built.before[0],
            "Run this after the material above 2 mm is gone: shape 11 starts at the part's top."
        );
        // The file's own simulation takes only that as gone.
        let gone = built.gone.as_ref().unwrap();
        assert_eq!(gone.areas.len(), 1);
        assert_eq!(gone.areas[0].1, 2.0);
    }

    /// A shape inside another starts from that one's floor, which must be
    /// cut first. Alone, its file is simulated with the material above it gone,
    /// and says so before it runs; in the list, where nothing cut it, the
    /// simulation finds the material there. If this fails, a step that plunges
    /// into standing material goes through the list unsaid, or one after the
    /// step that cleared the way is said to.
    #[test]
    fn an_inner_shape_without_the_one_round_it_is_found_in_the_list() {
        let alone = on_a_part(vec![tied_pocket("hole", vec![12], &["t-endmill"])]);
        let preview = preview(&alone, "hole", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        assert_eq!(
            preview.built.before[0],
            "Run this after the material above 5 mm is gone over shape 12, where it starts."
        );
        let list = crate::timeline::timeline(&alone).unwrap();
        assert!(
            list.steps[0]
                .problems
                .iter()
                .any(|p| p.message == "a rapid move goes through the stock"),
            "{:?}",
            list.steps[0].problems
        );
        // After the steps that clear the part's top and the counterbore.
        let mut after = on_a_part(vec![
            tied_pocket("top", vec![10], &["t-six"]),
            tied_pocket("bore", vec![11], &["t-endmill"]),
            tied_pocket("hole", vec![12], &["t-endmill"]),
        ]);
        tie_of(&mut after, "top").margin = 0.0;
        let list = crate::timeline::timeline(&after).unwrap();
        for step in &list.steps {
            assert_eq!(step.errors, Vec::<String>::new(), "{}", step.step_id);
            assert_eq!(step.problems, [], "{}", step.step_id);
        }
        // After a facing down to the part's top instead of the first.
        let mut faced = after.clone();
        faced.steps[0] = Step {
            from_model: None,
            region_ids: vec![11],
            task: Task::Facing {
                above: 0.0,
                above_auto: false,
                depth: 2.0,
                start_depth: 0.0,
                margin: 3.0,
                margin_auto: false,
                stop: FacingStop::Edge,
                stop_past: 0.0,
                pattern: Pattern::Raster,
                direction: PassDirection::Longer,
                tool_id: Some("t-six".into()),
            },
            ..faced.steps[0].clone()
        };
        let list = crate::timeline::timeline(&faced).unwrap();
        for step in &list.steps {
            assert_eq!(step.problems, [], "{}", step.step_id);
        }
    }

    /// The tools go round the bands, not the bands round the tools: each
    /// tool is loaded once and clears every height it can, the shallowest
    /// first, and the smallest takes what the larger left and the walls.
    /// If this fails, a tool is changed in the middle of the step's bands,
    /// or loaded twice, or a band is cut below its floor, or the time and
    /// the lines do not follow the moves.
    #[test]
    fn two_end_mills_over_several_heights_are_each_loaded_once() {
        let mut p = on_a_part(vec![tied_pocket("p", vec![10, 11, 12], &["t-six", "t-endmill"])]);
        tie_of(&mut p, "p").margin = 0.0;
        let preview = preview(&p, "p", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        let built = &preview.built;
        assert_eq!(tool_changes(built), [1, 2]);
        assert_eq!(built.stats.tool_changes, 2);
        assert_eq!(built.stats.tools, ["Ø6 end mill", "Ø3.175×22 1F Downcut"]);
        // The 6 mm clears the top and the counterbore, shallowest first, and
        // does not fit in the hole; the smaller clears all three.
        let depths_of = |tool: u32| -> Vec<f64> {
            let mut seen: Vec<f64> = Vec::new();
            for s in built.interpreted.segments.iter().filter(|s| s.tool == tool && !s.rapid) {
                let z = (s.to[2] * 1000.0).round() / 1000.0;
                if seen.last() != Some(&z) {
                    seen.push(z);
                }
            }
            seen
        };
        let floors = |tool: u32| -> Vec<f64> {
            let mut lowest: Vec<f64> = Vec::new();
            for z in depths_of(tool) {
                for floor in [-2.0, -5.0, -8.2] {
                    if (z - floor).abs() < 1e-9 && !lowest.contains(&floor) {
                        lowest.push(floor);
                    }
                }
            }
            lowest
        };
        assert_eq!(floors(1), [-2.0, -5.0]);
        assert_eq!(floors(2), [-2.0, -5.0, -8.2]);
        let part = area_of(&p, 13);
        let floors = [
            (Region::new(part.outer.clone()), 2.0),
            (area_of(&p, 11), 5.0),
            (area_of(&p, 12), f64::INFINITY),
        ];
        no_deeper_than(&preview, &floors, 0.3);
        // Time and lines, and more of both for more heights.
        assert!(built.stats.lines > 0 && built.stats.minutes > 0.0);
        let one = on_a_part(vec![tied_pocket("p", vec![11], &["t-six", "t-endmill"])]);
        let one = build(&one, "p", Part::Pocket).unwrap();
        assert!(one.stats.lines > 0 && one.stats.minutes > 0.0);
        assert!(built.stats.lines > one.stats.lines);
        assert!(built.stats.minutes > one.stats.minutes);
        assert!(built.stats.cutting_length > one.stats.cutting_length);
    }

    /// What is left above the floors is left above the floor of each
    /// shape, and a shape inside starts where the one round it ends, so
    /// that its tool goes down onto material that is there and no lower. If
    /// this fails, the floors are cut to the model's numbers less nothing,
    /// or the hole is begun inside the material that was left.
    #[test]
    fn what_is_left_above_the_floors_is_left_above_each() {
        let mut p = on_a_part(vec![tied_pocket("p", vec![11, 12], &["t-endmill"])]);
        tie_of(&mut p, "p").leave = 0.5;
        let preview = preview(&p, "p", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        assert!((sampled(&preview, [11.5, 9.5]) + 4.5).abs() < 1e-4);
        assert!(sampled(&preview, [15.0, 12.0]) <= -8.0);
        let built = &preview.built;
        // Nothing in the hole between where the counterbore ends and where
        // the model has the hole begin: the hole's first cut is at 4.5 mm,
        // not 5.
        let moves = cuts(built);
        let first = moves.iter().position(|q| q[2] < -4.5 - 1e-6).unwrap();
        assert!((moves[first - 1][2] + 4.5).abs() < 1e-6, "{:?}", moves[first - 1]);
        // From 1.5 mm, the part's top less what is left above it.
        assert_eq!(
            built.before[0],
            "Run this after the material above 1.5 mm is gone: shape 11 starts at the part's top."
        );
    }

    /// An open area runs into the waste as far as the stock's edge, and no
    /// further, with the tool let past the part's open edges; kept inside
    /// the part, it is cut off at the part's outline. If this fails, a tool
    /// meant to stay off a clamp beside the part runs past its edge, or an
    /// open area is said to lie outside the stock, or cut there.
    #[test]
    fn an_open_area_is_cut_to_the_stock_or_kept_inside_the_part() {
        let mut p = on_a_part(vec![tied_pocket("p", vec![10], &["t-six"])]);
        let outside = preview(&p, "p", Part::Pocket).unwrap();
        assert_eq!(outside.problems, []);
        // Past the part's outline, to the stock's edge and not past it.
        assert!((sampled(&outside, [2.0, 15.0]) + 2.0).abs() < 1e-4);
        assert!((sampled(&outside, [48.0, 26.0]) + 2.0).abs() < 1e-4);
        assert!((sampled(&outside, [0.05, 15.0]) + 2.0).abs() < 1e-4);
        for q in cuts(&outside.built) {
            assert!(q[0] >= 3.0 - 1e-3 && q[1] >= 3.0 - 1e-3, "{q:?}");
        }
        assert!(
            !outside.built.warnings.iter().any(|w| w.contains("outside the stock")),
            "{:?}",
            outside.built.warnings
        );
        // From the stock's corner; on the right, short of the second part.
        let [x0, y0, x1, y1] = outside.built.shapes.unwrap();
        assert!(x0.abs() < 1e-6 && y0.abs() < 1e-6 && (y1 - 30.0).abs() < 1e-6, "{x0} {y0} {y1}");
        assert!(x1 < 51.0 + 1e-6, "{x1}");
        // Kept inside the part, nothing outside its outline is cut.
        tie_of(&mut p, "p").margin = 0.0;
        let inside = preview(&p, "p", Part::Pocket).unwrap();
        assert_eq!(inside.problems, []);
        let part = Region::new(area_of(&p, 13).outer.clone());
        assert!(no_deeper_than(&inside, &[(part, 2.0)], 0.3) > 1000);
        assert!((sampled(&inside, [10.0, 15.0]) + 2.0).abs() < 1e-4);
        assert_eq!(sampled(&inside, [2.0, 15.0]), 0.0);
        assert!(near(inside.built.shapes, [5.0, 4.0, 45.0, 24.0]), "{:?}", inside.built.shapes);
        // Neither warns that the tool is wider than the waste.
        for built in [&outside.built, &inside.built] {
            assert!(!built.warnings.iter().any(|w| w.contains("open edges")));
        }
    }

    /// A tool whose radius is more than an open area runs past the part's
    /// edges leaves material on the part there, and is said to; kept inside the
    /// part it is by choice. A part with no outline to keep the tool inside
    /// is refused. If this fails, a corner is left on a part unsaid, or a
    /// tool meant to stay inside a part is let past it.
    #[test]
    fn a_tool_wider_than_the_waste_is_said_and_a_part_without_an_outline_refused() {
        let mut p = on_a_part(vec![tied_pocket("p", vec![10], &["t-six"])]);
        let design = p.design.as_mut().unwrap();
        let top = design.regions.iter_mut().find(|r| r.id == 10).unwrap();
        top.feature.as_mut().unwrap().open = Some(2.0);
        let built = build(&p, "p", Part::Pocket).unwrap();
        assert_eq!(
            built
                .warnings
                .iter()
                .filter(|w| w.contains("open edges"))
                .collect::<Vec<_>>(),
            ["The radius of \"Ø6 end mill\" is 3 mm, and shape 10 runs only 2 mm past the part's open edges: the tool leaves material on the part where those edges meet its walls. Write the part's shapes anew for the tool (in Edit, with the part selected: Its file, Write the shapes anew), or choose a smaller one."]
        );
        // The smallest of two takes the corners: of it alone it is not said.
        p.steps[0] = tied_pocket("p", vec![10], &["t-six", "t-endmill"]);
        let built = build(&p, "p", Part::Pocket).unwrap();
        assert!(!built.warnings.iter().any(|w| w.contains("open edges")));
        // The same for a contour round the area.
        p.steps[0] = Step {
            task: Task::Contour {
                tabs_at: Vec::new(),
                tabs_free: Vec::new(),
                tabs_by: Default::default(),
                side: Side::Inside,
                depth: Some(1.0),
                start_depth: 0.0,
                tabs: false,
                tool_id: Some("t-six".into()),
            },
            ..p.steps[0].clone()
        };
        let built = build(&p, "p", Part::Pocket).unwrap();
        assert!(built.warnings.iter().any(|w| w.starts_with("The radius of \"Ø6 end mill\" is 3 mm, and shape 10")));
        tie_of(&mut p, "p").margin = 0.0;
        let built = build(&p, "p", Part::Pocket).unwrap();
        assert!(!built.warnings.iter().any(|w| w.contains("open edges")));
        // Without the part's outline there is nothing to keep it inside.
        p.design.as_mut().unwrap().regions.retain(|r| r.id != 13);
        assert_eq!(
            build(&p, "p", Part::Pocket).unwrap_err(),
            ["Shape 10 runs past the part's open edges, and the step keeps the tool inside the part, but the part's outline is not in the drawing to keep it to: write the part's shapes anew (in Edit, with the part selected: Its file, Write the shapes anew), or set Clear round the part to more than 0."]
        );
        // Let past them, it is cut to the stock's edge.
        tie_of(&mut p, "p").margin = crate::project::FromModel::MARGIN;
        assert!(build(&p, "p", Part::Pocket).is_ok());
    }

    /// A contour of the part's outline goes right through the stock with
    /// tabs, and an area inside the part in the same step is cut inside,
    /// from its own top to its own floor, before the part is cut free and
    /// without tabs of its own. If this fails, the part is cut free before
    /// what is cut inside it, an area is cut deeper than its floor or left
    /// with tabs standing in its groove, or the tool is changed.
    #[test]
    fn a_tied_contour_cuts_the_outline_through_with_tabs_and_an_area_to_its_floor() {
        let p = on_a_part(vec![tied_contour("c", vec![13, 11], true)]);
        let preview = preview(&p, "c", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        let built = &preview.built;
        assert_eq!(tool_changes(built), [1]);
        assert!((built.stock.through - 0.2).abs() < 1e-9);
        // The area's groove inside it, from 2 mm to 5; then the outline,
        // outside the part, right through.
        let moves = ends(built);
        let area = area_of(&p, 11);
        // The outline from the stock's surface, above where the area starts.
        let outline = moves.iter().position(|q| q[2] > -2.0 + 1e-6).unwrap();
        assert!(outline > 0);
        for q in &moves[..outline] {
            assert!(area.contains([q[0], q[1]]), "{q:?}");
            assert!(q[2] >= -5.0 - 1e-6, "{q:?}");
        }
        assert!(moves[..outline].iter().any(|q| (q[2] + 5.0).abs() < 1e-6));
        let part = Region::new(area_of(&p, 13).outer.clone());
        let hole = area_of(&p, 12);
        for q in &moves[outline..] {
            let at = [q[0], q[1]];
            assert!(!part.contains(at) || hole.contains(at), "{q:?}");
        }
        assert!(moves[outline..].iter().any(|q| q[2] <= -8.2 + 1e-6));
        // Cut free beside the part, but for the tabs.
        let beside = (5..24).filter(|&y| sampled(&preview, [4.0, y as f64]) <= -8.0).count();
        assert!(beside > 10, "{beside}");
        // Inside the area, by its wall, down to its floor and no deeper.
        assert!((sampled(&preview, [10.3, 12.0]) + 5.0).abs() < 1e-4);
        // Tabs on the outline alone, as many as it has by itself.
        let alone = on_a_part(vec![tied_contour("c", vec![13], true)]);
        let alone = build(&alone, "c", Part::Pocket).unwrap();
        let tabs_of = |built: &Built| built.notes.iter().find(|n| n.contains(" tabs ")).cloned();
        assert!(tabs_of(built).is_some());
        assert_eq!(tabs_of(built), tabs_of(&alone));
        assert!(built
            .before
            .contains(&"Put a spoilboard under the stock: the cut goes 0.2 mm past its bottom.".to_string()));
        assert_eq!(
            built.before[0],
            "Run this after the material above 2 mm is gone: shape 11 starts at the part's top."
        );
    }

    /// A depth typed for the part's outline, which the part has right
    /// through, short of the stock's bottom: the contour ends there, leaves
    /// no tabs, needs no spoilboard, and its notes say why. Typed past the
    /// bottom: it goes right through to the depth typed, with its tabs, and
    /// the spoilboard's word says how far past. If this fails, a contour
    /// does not end where the user typed, or frees a part with no tabs.
    #[test]
    fn a_tied_contour_ends_at_the_depth_typed() {
        let mut p = on_a_part(vec![tied_contour("c", vec![13], true)]);
        tie_of(&mut p, "c").depths = [(13, 6.0)].into();
        let preview = preview(&p, "c", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        let built = &preview.built;
        let deepest = cuts(built).iter().map(|q| q[2]).fold(0.0, f64::min);
        assert!((deepest + 6.0).abs() < 1e-6, "{deepest}");
        assert_eq!(built.stock.through, 0.0);
        assert!(!built.before.iter().any(|b| b.contains("spoilboard") || b.contains("tape")), "{:?}", built.before);
        assert!(built.notes.contains(
            &"Shape 13 goes right through in the part, and is cut to the depth typed, short of the stock's bottom: not through, and with no tabs."
                .to_string()
        ), "{:?}", built.notes);
        assert!(built
            .notes
            .contains(&"No tabs are left: they hold what is cut right through, and nothing is.".to_string()));
        // Past the bottom: through to the depth typed, with the tabs the
        // part's own depth gives, standing as thick as there.
        tie_of(&mut p, "c").depths = [(13, 8.5)].into();
        let past = preview_ok(&p, "c");
        let own = preview_ok(&on_a_part(vec![tied_contour("c", vec![13], true)]), "c");
        let deepest = cuts(&past.built).iter().map(|q| q[2]).fold(0.0, f64::min);
        assert!((deepest + 8.5).abs() < 1e-6, "{deepest}");
        assert!((past.built.stock.through - 0.5).abs() < 1e-9);
        assert!(past
            .built
            .before
            .contains(&"Put a spoilboard under the stock: the cut goes 0.5 mm past its bottom.".to_string()));
        let tabs_of = |built: &Built| built.notes.iter().find(|n| n.contains(" tabs ")).cloned();
        assert!(tabs_of(&past.built).is_some());
        assert_eq!(tabs_of(&past.built), tabs_of(&own.built));
        assert!(!past.built.notes.iter().any(|n| n.contains("depth typed")), "{:?}", past.built.notes);
        assert_eq!(past.built.tabs.len(), own.built.tabs.len());
        // The tabs stand as high above the stock's bottom as with the part's
        // own depth: their tops 1 mm above it.
        for preview in [&own, &past] {
            assert!(!preview.built.tabs.is_empty());
            for tab in &preview.built.tabs {
                let top = sampled(preview, tab.at);
                assert!((top + 7.0).abs() < 1e-3, "{top} at {:?}", tab.at);
            }
        }
        // A pocket typed past the bottom on an area is cut right through,
        // as typed, and its notes say so.
        let mut q = on_a_part(vec![tied_pocket("p", vec![11], &["t-endmill"])]);
        tie_of(&mut q, "p").depths = [(11, 8.3)].into();
        let pocket = preview_ok(&q, "p");
        let deepest = cuts(&pocket.built).iter().map(|q| q[2]).fold(0.0, f64::min);
        assert!((deepest + 8.3).abs() < 1e-6, "{deepest}");
        assert!(pocket.built.notes.contains(&"Shape 11 is cut right through the stock, to the depth typed.".to_string()), "{:?}", pocket.built.notes);
        assert!(pocket
            .built
            .before
            .contains(&"Put a spoilboard under the stock: the pocket goes 0.3 mm past its bottom.".to_string()));
        // And short of its floor, to the depth typed, with nothing deeper.
        tie_of(&mut q, "p").depths = [(11, 4.0)].into();
        let pocket = preview_ok(&q, "p");
        let deepest = cuts(&pocket.built).iter().map(|q| q[2]).fold(0.0, f64::min);
        assert!((deepest + 4.0).abs() < 1e-6, "{deepest}");
        assert!(no_deeper_than(&pocket, &[(area_of(&q, 11), 4.0)], 0.3) > 1000);
        // Typed at the stock's thickness: right through, down to its bottom.
        tie_of(&mut p, "c").depths = [(13, 8.0)].into();
        let bottom = preview_ok(&p, "c");
        assert_eq!(bottom.built.stock.through, 0.0);
        assert!(bottom
            .built
            .before
            .contains(&"Put a spoilboard under the stock: the cut goes down to its bottom.".to_string()), "{:?}", bottom.built.before);
        assert_eq!(bottom.built.tabs.len(), own.built.tabs.len());
        // A through cut of 0 and no depth typed: said as it always was.
        let mut zero = on_a_part(vec![tied_contour("c", vec![13], true)]);
        zero.setup.through_cut = 0.0;
        let zero = preview_ok(&zero, "c");
        assert!(zero
            .built
            .before
            .contains(&"Put a spoilboard under the stock: the cut goes 0 mm past its bottom.".to_string()), "{:?}", zero.built.before);
        // Typed a hair short of the bottom, it is through and goes no
        // distance past it: its tabs stand as high as ever.
        tie_of(&mut p, "c").depths = [(13, 8.0 - 5e-7)].into();
        let hair = preview_ok(&p, "c");
        assert_eq!(hair.built.stock.through, 0.0);
        assert_eq!(hair.built.tabs.len(), own.built.tabs.len());
        for tab in &hair.built.tabs {
            assert!((sampled(&hair, tab.at) + 7.0).abs() < 1e-3);
        }
    }

    /// A depth typed is judged to the thousandth of a mm the G-code gives
    /// it: a hair past the bottom is either through to the thousandth past
    /// it, or down to the bottom, and the file, its simulation and its notes
    /// say the same. If this fails, a file cuts deeper than the stock the
    /// simulation thinks is gone, or a note says "0 mm past".
    #[test]
    fn a_depth_typed_is_judged_to_the_thousandth_the_file_gives() {
        let mut p = on_a_part(vec![tied_contour("c", vec![13], true)]);
        for (typed, past) in [(8.0006, 0.001), (8.0004, 0.0), (8.0005, f64::NAN)] {
            tie_of(&mut p, "c").depths = [(13, typed)].into();
            let got = preview_ok(&p, "c");
            let through = got.built.stock.through;
            if !past.is_nan() {
                assert!((through - past).abs() < 1e-12, "{typed}: {through}");
            }
            let deepest = cuts(&got.built).iter().map(|q| q[2]).fold(0.0, f64::min);
            assert!((deepest + 8.0 + through).abs() < 1e-9, "{typed}: {deepest}, {through}");
            let spoilboard = got.built.before.iter().find(|b| b.starts_with("Put a spoilboard")).unwrap();
            if through > 0.0 {
                assert_eq!(spoilboard, &format!("Put a spoilboard under the stock: the cut goes {} mm past its bottom.", num(through)));
                assert_ne!(num(through), "0");
            } else {
                assert_eq!(spoilboard, "Put a spoilboard under the stock: the cut goes down to its bottom.");
            }
        }
    }

    /// Two shapes of one contour right through, one to a depth typed 1.5 mm
    /// past the bottom (the lifted part's outline, 20) and one as the part
    /// has it (the first part's outline, 13): each keeps its tabs as
    /// high above the bottom, the spoilboard's word takes the larger, and
    /// so does the stock. With no through cut set, a depth typed past the
    /// bottom still goes past it. If this fails, a tab is cut thinner on a
    /// deeper shape, or the spoilboard's word is too small.
    #[test]
    fn shapes_through_to_different_depths_keep_their_tabs() {
        let mut p = on_a_part(vec![tied_contour("c", vec![13, 20], true)]);
        tie_of(&mut p, "c").depths = [(20, 9.5)].into();
        let got = preview_ok(&p, "c");
        assert!((got.built.stock.through - 1.5).abs() < 1e-9);
        assert!(got
            .built
            .before
            .contains(&"Put a spoilboard under the stock: the cut goes 1.5 mm past its bottom.".to_string()), "{:?}", got.built.before);
        let (lifted, outline) = (area_of(&p, 20), area_of(&p, 13));
        let on = |area: &Region, at: Point| area.distance_to_boundary(at) < 3.0;
        assert!(got.built.tabs.iter().any(|t| on(&lifted, t.at)), "no tab on the lifted part");
        assert!(got.built.tabs.iter().any(|t| on(&outline, t.at)), "no tab on the outline");
        let deepest = |area: &Region| {
            cuts(&got.built).iter().filter(|q| on(area, [q[0], q[1]])).map(|q| q[2]).fold(0.0, f64::min)
        };
        assert!((deepest(&lifted) + 9.5).abs() < 1e-6 && (deepest(&outline) + 8.2).abs() < 1e-6);
        for tab in &got.built.tabs {
            let top = sampled(&got, tab.at);
            assert!((top + 7.0).abs() < 1e-3, "{top} at {:?}", tab.at);
        }
        // No through cut of the step's own, and a depth typed past the bottom.
        let mut zero = on_a_part(vec![tied_contour("c", vec![13], true)]);
        zero.setup.through_cut = 0.0;
        tie_of(&mut zero, "c").depths = [(13, 8.5)].into();
        let zero = preview_ok(&zero, "c");
        assert!((zero.built.stock.through - 0.5).abs() < 1e-9);
        assert!(zero
            .built
            .before
            .contains(&"Put a spoilboard under the stock: the cut goes 0.5 mm past its bottom.".to_string()));
        assert!(!zero.built.tabs.is_empty());
        for tab in &zero.built.tabs {
            assert!((sampled(&zero, tab.at) + 7.0).abs() < 1e-3);
        }
    }

    /// Generated through to a depth typed, 8.5 in 8 mm stock, then the
    /// stock made 9 mm thick: the cut is no longer through, keeps no tabs,
    /// and its notes say what changed. If this fails, a part is freed with
    /// no tabs unsaid, or tabs are cut on a cut that frees nothing.
    #[test]
    fn a_depth_typed_through_is_not_through_in_thicker_stock() {
        let mut p = on_a_part(vec![tied_contour("c", vec![13], true)]);
        tie_of(&mut p, "c").depths = [(13, 8.5)].into();
        tie_of(&mut p, "c").built = [(13, [0.0, 8.5])].into();
        tie_of(&mut p, "c").built_stock = Some(8.0);
        assert!(preview_ok(&p, "c").built.notes.iter().all(|n| !n.starts_with("Since it was last generated")));
        p.base.thickness = 9.0;
        let cut = crate::heights::shape_cuts(&p, &p.steps[0]).unwrap().remove(0);
        assert!(!cut.through && cut.depth == Some(8.5), "{cut:?}");
        let got = preview_ok(&p, "c");
        assert!(got.built.tabs.is_empty());
        assert_eq!(got.built.stock.through, 0.0);
        let since = got.built.notes.iter().find(|n| n.starts_with("Since it was last generated")).unwrap();
        assert!(since.contains("the stock is 9 mm thick, was 8; shape 13 no longer goes right through: it is cut 8.5 mm deep"), "{since}");
        assert!(got.built.notes.iter().any(|n| n.contains("not through, and with no tabs")), "{:?}", got.built.notes);
    }

    /// A V-bit in a tied contour: refused where one shape is typed through,
    /// whatever another is typed, and not where both are typed short. If
    /// this fails, a V-bit is sent down through the stock.
    #[test]
    fn a_v_bit_is_refused_a_shape_typed_through() {
        let mut p = on_a_part(vec![tied_contour("c", vec![13, 12], false)]);
        p.tools[1].cutting = vec![CuttingSettings::new(Material::HARDWOOD, 12000, 500.0, 150.0, 0.2, 1.0)];
        if let Task::Contour { tool_id, .. } = &mut p.steps[0].task {
            *tool_id = Some("t-vbit".into());
        }
        tie_of(&mut p, "c").depths = [(13, 3.0), (12, 8.0)].into();
        let said = build(&p, "c", Part::Pocket).unwrap_err();
        assert!(said.iter().any(|e| e.contains("is a V-bit, which does not cut through the stock")), "{said:?}");
        tie_of(&mut p, "c").depths = [(13, 3.0), (12, 6.0)].into();
        let said = build(&p, "c", Part::Pocket).err().unwrap_or_default();
        assert!(!said.iter().any(|e| e.contains("does not cut through")), "{said:?}");
    }

    fn preview_ok(p: &Project, id: &str) -> Preview {
        let preview = preview(p, id, Part::Pocket).unwrap();
        assert_eq!(preview.problems, [], "{id}");
        preview
    }

    /// The outline of a part lifted off the stock's bottom ends at the
    /// part's bottom: it is not cut through, and leaves no tabs, which hold
    /// only what is cut free. If this fails, a contour cuts below a part
    /// into the material under it, or leaves tabs in a groove.
    #[test]
    fn a_lifted_parts_outline_is_not_cut_through() {
        let p = on_a_part(vec![tied_contour("c", vec![20], true)]);
        let preview = preview(&p, "c", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        let built = &preview.built;
        assert_eq!(built.stock.through, 0.0);
        let deepest = cuts(built).iter().map(|q| q[2]).fold(0.0, f64::min);
        assert!((deepest + 6.5).abs() < 1e-6, "{deepest}");
        assert!(!built.before.iter().any(|b| b.contains("spoilboard") || b.contains("tape")));
        assert!(!built.notes.iter().any(|n| n.contains(" tabs ") && n.contains("wide")));
        assert!(built
            .notes
            .contains(&"No tabs are left: they hold what is cut right through, and nothing is.".to_string()));
        // From the stock's surface: the outline has no top of its own.
        assert!(built.before.iter().all(|b| !b.starts_with("Run this after")));
    }

    /// A tab put on what a contour tied to the model does not cut right
    /// through does nothing, and is said; one on the outline it cuts
    /// through stands; a stretch kept free on either needs no word. If this
    /// fails, a place put by hand is quietly dropped, or one is said to be
    /// idle that holds the part.
    #[test]
    fn a_tab_put_on_a_tied_cut_that_leaves_none_is_said() {
        let mut p = on_a_part(vec![tied_contour("c", vec![13, 11], true)]);
        if let Task::Contour {
            tabs_by,
            tabs_at,
            tabs_free,
            ..
        } = &mut p.steps[0].task
        {
            *tabs_by = TabsBy::Hand;
            *tabs_at = vec![
                crate::project::TabAt { shape: 11, ring: 0, at: 0.5 },
                crate::project::TabAt { shape: 13, ring: 0, at: 0.5 },
            ];
            *tabs_free = vec![crate::project::TabFree { shape: 11, ring: 0, from: 1.0, to: 2.0 }];
        }
        let built = build(&p, "c", Part::Pocket).unwrap();
        assert!(
            built.warnings.contains(&"A placed tab is on a cut that leaves no tabs.".to_string()),
            "{:?}",
            built.warnings
        );
        assert_eq!(built.tabs.iter().filter(|t| t.placed).count(), 1, "{:?}", built.tabs);
        assert!(!built.warnings.iter().any(|w| w.contains("kept free")));
        // The outline of a lifted part is not cut through: both idle.
        let mut p = on_a_part(vec![tied_contour("c", vec![20], true)]);
        if let Task::Contour { tabs_by, tabs_at, .. } = &mut p.steps[0].task {
            *tabs_by = TabsBy::Hand;
            *tabs_at = vec![
                crate::project::TabAt { shape: 20, ring: 0, at: 0.5 },
                crate::project::TabAt { shape: 20, ring: 0, at: 1.5 },
            ];
        }
        let built = build(&p, "c", Part::Pocket).unwrap();
        assert!(built.tabs.is_empty());
        assert!(
            built.warnings.contains(&"2 placed tabs are on cuts that leave no tabs.".to_string()),
            "{:?}",
            built.warnings
        );
    }

    /// A contour clears no area, so each of its shapes that starts below
    /// the surface needs the material above it gone, said depth by depth; and a
    /// tool too wide for a shape is said of that shape. If this fails, a
    /// contour round an inner shape runs with no word of the material above
    /// it, or a refusal does not say which shape.
    #[test]
    fn a_tied_contour_says_what_is_to_be_gone_above_each_shape() {
        let p = on_a_part(vec![tied_contour("c", vec![12, 11], false)]);
        let built = build(&p, "c", Part::Pocket).unwrap();
        assert_eq!(
            built.before[0],
            "Run this after the material above its shapes is gone: 2 mm over shape 11, 5 mm over shape 12."
        );
        // Its own simulation takes as gone a strip along each, to its start.
        let gone = built.gone.as_ref().unwrap();
        let starts: Vec<f64> = gone.strips.iter().map(|s| s.2).collect();
        assert!(starts.contains(&2.0) && starts.contains(&5.0), "{starts:?}");
        let mut wide = p.clone();
        if let Task::Contour { tool_id, .. } = &mut wide.steps[0].task {
            *tool_id = Some("t-six".into());
        }
        assert_eq!(
            build(&wide, "c", Part::Pocket).unwrap_err(),
            ["\"Ø6 end mill\" (6 mm) is too wide to run inside shape 12."]
        );
    }

    /// A tied contour's own simulation takes as gone the material above its
    /// shapes; cut through a way through of the part that the tool takes out
    /// whole, it frees nothing. If this fails, what is taken as gone, or the
    /// hole, is said to be a piece cut free.
    #[test]
    fn a_tied_contour_on_a_stock_taken_as_cleared_frees_nothing_of_its_hole() {
        let p = on_a_part(vec![tied_contour("c", vec![12, 11], false)]);
        let alone = preview(&p, "c", Part::Pocket).unwrap();
        assert!(alone.built.gone.is_some());
        assert!(sim::reaches_bottom(&alone.built.interpreted.segments, alone.built.stock.thickness));
        assert_eq!(alone.checks, Vec::<String>::new());
    }

    /// An end mill of 12 mm.
    fn twelve() -> Tool {
        Tool {
            id: "t-twelve".into(),
            ..Tool::new("Ø12 end mill", ToolKind::FlatEnd, 12.0)
        }
        .with_cutting(&six())
    }

    trait WithCutting {
        fn with_cutting(self, like: &Tool) -> Tool;
    }

    impl WithCutting for Tool {
        /// The tool with the cutting rows and flutes of another.
        fn with_cutting(self, like: &Tool) -> Tool {
            Tool {
                cutting: like.cutting.clone(),
                flute_length: like.flute_length,
                ..self
            }
        }
    }

    fn region_mut(p: &mut Project, id: u32) -> &mut crate::project::DesignRegion {
        p.design.as_mut().unwrap().regions.iter_mut().find(|r| r.id == id).unwrap()
    }

    /// Point 1 of the review: a part's outline is cut round its outer edge,
    /// and a window in it, chosen too, is cut out before the part round it
    /// is cut free. If this fails, a contour of the outline cuts a window
    /// that was not chosen, or cuts the part free before its window, or
    /// counts tabs that hold nothing and leaves the core unsaid.
    #[test]
    fn a_window_chosen_with_the_outline_is_cut_out_before_the_part_is_cut_free() {
        // A window wide enough to leave a core when cut round inside.
        let mut p = on_a_part(vec![tied_contour("c", vec![13, 12], true)]);
        region_mut(&mut p, 12).outer = square_ring(10.5, 8.5, 19.5, 15.5);
        let built = build(&p, "c", Part::Pocket).unwrap();
        let hole = area_of(&p, 12);
        let part = Region::new(area_of(&p, 13).outer.clone());
        let moves = ends(&built);
        let first_outside = moves.iter().position(|q| !part.contains([q[0], q[1]])).unwrap();
        let last_in_window = moves.iter().rposition(|q| hole.contains([q[0], q[1]])).unwrap();
        assert!(last_in_window < first_outside, "{last_in_window} {first_outside}");
        // The window's core is held by tabs of its own, or said to come
        // loose: never counted as held by tabs that are not there.
        let mut alone = p.clone();
        alone.steps[0].region_ids = vec![13];
        let alone = build(&alone, "c", Part::Pocket).unwrap();
        let tabs = |b: &Built| -> usize {
            b.notes
                .iter()
                .find(|n| n.contains(" tabs "))
                .map_or(0, |n| n.split(' ').next().unwrap().parse().unwrap())
        };
        let taped = built
            .before
            .iter()
            .any(|b| b.starts_with("Hold what the cut frees down with tape: one piece is"));
        assert!(taped || tabs(&built) > tabs(&alone), "{:?} {:?}", built.before, built.notes);
        assert!(!alone.before.iter().any(|b| b.starts_with("Hold what the cut frees")));
        // The outline alone does not go into the window, even where an
        // older drawing gives the outline the window as a hole.
        assert!(!ends(&alone).iter().any(|q| hole.contains([q[0], q[1]])));
        let mut old = on_a_part(vec![tied_contour("c", vec![13], true)]);
        region_mut(&mut old, 13).holes = vec![region_mut(&mut old, 12).outer.iter().rev().copied().collect()];
        let old = build(&old, "c", Part::Pocket).unwrap();
        assert!(!ends(&old).iter().any(|q| hole.contains([q[0], q[1]])));
    }

    /// Point 2: an open area is kept off every other part, and a tool whose
    /// radius is more than what is left of its run past the part's open
    /// edge, by another part or the stock's edge, is said. If this fails, a
    /// pocket cuts a strip off the part beside it, or leaves a corner of
    /// material on its own part with no word.
    #[test]
    fn an_open_area_is_kept_off_the_other_parts_and_a_short_run_is_said() {
        let p = on_a_part(vec![tied_pocket("p", vec![10], &["t-six"])]);
        let preview = preview(&p, "p", Part::Pocket).unwrap();
        // Area 10 runs to x = 51; the second part begins at x = 50.
        let other = area_of(&p, 20);
        for y in [5.0, 10.0, 20.0, 29.0] {
            assert_eq!(sampled(&preview, [50.3, y]), 0.0, "{y}");
        }
        assert!(!cuts(&preview.built).iter().any(|q| other.contains([q[0], q[1]])));
        let short = |b: &Built| b.warnings.iter().filter(|w| w.contains("past the part's open edges")).cloned().collect::<Vec<_>>();
        assert_eq!(short(&preview.built), Vec::<String>::new());
        // The second part 2 mm from the first: a run of 2, a radius of 3.
        let mut near = p.clone();
        region_mut(&mut near, 20).outer = square_ring(47.0, 4.0, 70.0, 44.0);
        assert_eq!(
            short(&build(&near, "p", Part::Pocket).unwrap()),
            ["The radius of \"Ø6 end mill\" is 3 mm, and the stock's edge or another part leaves shape 10 less than that past the part's open edges: the tool leaves material on the part where those edges meet its walls. Move the part further from them, or choose a smaller tool."]
        );
        // The stock's edge 2 mm from the part does the same.
        let mut edge = p.clone();
        edge.design.as_mut().unwrap().width = 47.0;
        assert_eq!(short(&build(&edge, "p", Part::Pocket).unwrap()).len(), 1);
        // A tool of 3.175 mm has room in 2.
        near.steps[0] = tied_pocket("p", vec![10], &["t-endmill"]);
        assert_eq!(short(&build(&near, "p", Part::Pocket).unwrap()), Vec::<String>::new());
    }

    /// Point 3: a model's shape that no end mill of the step fits in is
    /// named. If this fails, a hole right through is left uncut with only
    /// the general word about corners.
    #[test]
    fn a_shape_no_end_mill_of_the_step_fits_in_is_named() {
        let p = on_a_part(vec![tied_pocket("p", vec![11, 12], &["t-six"])]);
        let built = build(&p, "p", Part::Pocket).unwrap();
        assert!(
            built.warnings.contains(&"No end mill of the step fits in shape 12, so it is not cut: the smallest, \"Ø6 end mill\", is 6 mm wide.".to_string()),
            "{:?}",
            built.warnings
        );
        let p = on_a_part(vec![tied_pocket("p", vec![11, 12], &["t-six", "t-endmill"])]);
        let built = build(&p, "p", Part::Pocket).unwrap();
        assert!(!built.warnings.iter().any(|w| w.starts_with("No end mill")));
    }

    /// Point 5: a level inside another is not roughed where that one leaves
    /// material on its wall for the finisher, which stands above the inner
    /// level's start until the finisher comes. One level is roughed as it
    /// was. If this fails, a tool goes down through that strip.
    #[test]
    fn an_inner_level_is_not_roughed_where_the_outer_leaves_material_on_its_wall() {
        let finisher = end_mill();
        let outer = vec![Region::new(square_ring(10.0, 8.0, 20.0, 16.0))];
        // A slot only just wider than the tool, along the outer's wall.
        let slot = vec![Region::new(square_ring(10.0, 8.0, 20.0, 11.3))];
        let level = |area: &'static [Region], start: f64, depth: f64| Level {
            area,
            matters: None,
            already: Vec::new(),
            start,
            depth,
            finish_near: None,
        };
        let outer: &'static [Region] = Box::leak(outer.into_boxed_slice());
        let slot: &'static [Region] = Box::leak(slot.into_boxed_slice());
        let both = clearings(vec![level(outer, 0.0, 2.0), level(slot, 2.0, 5.0)], Some(&finisher), 0.1);
        let left: Vec<Region> = both[0]
            .wanted
            .iter()
            .flat_map(|w| difference(w, &both[0].area))
            .collect();
        assert!(total_area(&left) > 0.5);
        let into = |area: &[Region]| -> f64 {
            area.iter().map(|r| total_area(&intersection(r, &left))).sum()
        };
        assert!(into(&both[1].area) < 1e-6, "{}", into(&both[1].area));
        // Alone, the slot is roughed into that strip: the case is real.
        let alone = clearings(vec![level(slot, 2.0, 5.0)], Some(&finisher), 0.1);
        assert!(into(&alone[0].area) > 0.5);
        // One level is as it was.
        let one = clearings(vec![level(outer, 0.0, 2.0)], Some(&finisher), 0.1);
        assert_eq!(one[0].area, Clearing::of(level(outer, 0.0, 2.0), Some(&finisher), 0.1).area);
        // And the pocket is cut all the same, with nothing found in the way.
        let mut p = on_a_part(vec![tied_pocket("p", vec![11, 99], &["t-endmill"])]);
        let mut slot_shape = region_mut(&mut p, 11).clone();
        slot_shape.id = 99;
        slot_shape.outer = square_ring(10.0, 8.0, 20.0, 11.3);
        let f = slot_shape.feature.as_mut().unwrap();
        f.top = Some(3.0);
        f.floor = 1.5;
        f.key = "area@slot".into();
        p.design.as_mut().unwrap().regions.push(slot_shape);
        let preview = preview(&p, "p", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        assert!((sampled(&preview, [15.0, 9.7]) + 6.5).abs() < 1e-4);
    }

    /// Point 6: hairlines left between an outer and an inner shape that run
    /// along one curved wall are not material the step expects gone. If this
    /// fails, the step says to clear material above a shape that its own band
    /// round it clears, and its own simulation takes 0.2 mm off the wall.
    #[test]
    fn hairlines_along_a_shared_curved_wall_are_no_material_above_a_band() {
        use crate::geom::fixtures::circle;
        let band = |ring: Vec<Point>, start: f64, depth: f64| Band {
            shapes: vec![1],
            regions: vec![Region::new(ring)],
            start,
            depth,
            through: false,
            side: Side::Inside,
            parts: Vec::new(),
            open: Vec::new(),
        };
        // The inner a hair wider than the outer along the whole of its wall.
        let bands = [
            band(circle(50.0, 50.0, 20.0, 256), 0.0, 2.0),
            band(circle(50.0, 50.0, 20.003, 256), 2.0, 5.0),
        ];
        let hair: Vec<Region> = bands[1]
            .regions
            .iter()
            .flat_map(|r| difference(r, &bands[0].regions))
            .collect();
        assert!(total_area(&hair) > SLIVER_AREA, "{}", total_area(&hair));
        assert_eq!(uncovered(&bands, 1, true), Vec::<Region>::new());
        // What really lies outside it still counts.
        let bands = [
            band(circle(50.0, 50.0, 20.0, 256), 0.0, 2.0),
            band(circle(53.0, 50.0, 20.0, 256), 2.0, 5.0),
        ];
        assert!(total_area(&uncovered(&bands, 1, true)) > 10.0);
    }

    /// Point 7: each end mill is held to the deepest band it cuts, not the
    /// deepest of the step. If this fails, a short tool is refused for a
    /// hole it does not fit in, or a tool too short for a band it cuts is
    /// let in.
    #[test]
    fn each_end_mill_is_held_to_the_deepest_band_it_cuts() {
        let mut p = on_a_part(vec![tied_pocket("p", vec![11, 12], &["t-six", "t-endmill"])]);
        p.tools.iter_mut().find(|t| t.id == "t-six").unwrap().flute_length = Some(6.0);
        // The 6 mm clears the counterbore, 5 deep, and does not fit in the
        // hole, which goes through the 8 mm stock.
        let preview = preview(&p, "p", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        // Shorter than the counterbore, it is refused.
        p.tools.iter_mut().find(|t| t.id == "t-six").unwrap().flute_length = Some(4.0);
        let said = build(&p, "p", Part::Pocket).unwrap_err();
        assert_eq!(said, ["The cut goes 5 mm deep, but the cutting edges of \"Ø6 end mill\" are only 4 mm long."]);
        // The one that cuts the hole is held to it.
        p.tools.iter_mut().find(|t| t.id == "t-six").unwrap().flute_length = Some(6.0);
        p.tools.iter_mut().find(|t| t.id == "t-endmill").unwrap().flute_length = Some(8.0);
        let said = build(&p, "p", Part::Pocket).unwrap_err();
        assert_eq!(said, ["The cut goes 8.2 mm deep, but the cutting edges of \"Ø3.175×22 1F Downcut\" are only 8 mm long."]);
    }

    /// Point 8: a shape with nothing to cut is left out with a word, and
    /// the step refused only when nothing else is left. If this fails, one
    /// such shape refuses the whole step, or is cut.
    #[test]
    fn a_shape_with_nothing_to_cut_is_left_out_with_a_word() {
        // The stock as thick as the part: its top has nothing above it.
        let mut p = on_a_part(vec![tied_pocket("p", vec![10, 11, 12], &["t-endmill"])]);
        p.base.thickness = 6.0;
        tie_of(&mut p, "p").margin = 0.0;
        let built = build(&p, "p", Part::Pocket).unwrap();
        assert!(built
            .warnings
            .contains(&"Shape 10 has nothing to cut: its floor is not below its top. It is left out.".to_string()));
        assert!(built.before.iter().all(|b| !b.starts_with("Run this after")), "{:?}", built.before);
        p.steps[0].region_ids = vec![10];
        assert_eq!(
            build(&p, "p", Part::Pocket).unwrap_err(),
            ["Shape 10 has nothing to cut: its floor is not below its top."]
        );
        // What is left above the floors leaves nothing of the part's top.
        let mut p = on_a_part(vec![tied_pocket("p", vec![10, 11], &["t-endmill"])]);
        tie_of(&mut p, "p").leave = 2.5;
        tie_of(&mut p, "p").margin = 0.0;
        let preview = preview(&p, "p", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        assert!(preview.built.warnings.iter().any(|w| w.starts_with("Leaving 2.5 mm above the floor leaves nothing of shape 10")));
        // The counterbore from the surface, the part's top and what is left
        // on it being above it, to 2.5 above its floor.
        assert!((sampled(&preview, [15.0, 12.0]) + 2.5).abs() < 1e-4);
    }

    /// Point 9: an open area of which nothing is left once it is kept in
    /// the stock and off the other parts is said to be left out. If this
    /// fails, a chosen shape is dropped without a word.
    #[test]
    fn an_open_area_of_which_nothing_is_left_is_said_to_be_left_out() {
        let mut p = on_a_part(vec![tied_pocket("p", vec![10, 11], &["t-endmill"])]);
        region_mut(&mut p, 10).outer = square_ring(-20.0, -20.0, -5.0, -5.0);
        let built = build(&p, "p", Part::Pocket).unwrap();
        assert!(built.warnings.contains(
            &"Nothing is left of shape 10 once it is kept within the stock and off the other parts, so it is not cut.".to_string()
        ));
        p.steps[0].region_ids = vec![10];
        assert_eq!(
            build(&p, "p", Part::Pocket).unwrap_err(),
            ["Nothing is left of shape 10 once it is kept within the stock and off the other parts, so it is not cut."]
        );
        tie_of(&mut p, "p").margin = 0.0;
        assert!(build(&p, "p", Part::Pocket).unwrap_err()[0].contains("within the stock and the part's outline"));
    }

    /// A project with one part of `triangles` placed `placed` in a stock
    /// `thickness` thick and 100 mm square, with the shapes `features`
    /// writes for it, ids from 100 in their order, and no steps.
    fn with_features(
        triangles: &[crate::model::Triangle],
        placed: crate::project::PlacedModel,
        thickness: f64,
    ) -> (Project, Vec<crate::features::Found>) {
        let mut p = on_a_part(Vec::new());
        p.base.thickness = thickness;
        // Of a part stood as its file has it, its size is its file's box.
        let (low, high) = crate::model::extent(triangles).unwrap();
        let placed = crate::project::PlacedModel {
            id: 1,
            size: [high[0] - low[0], high[1] - low[1], high[2] - low[2]],
            ..placed
        };
        let found = crate::features::features(triangles, &placed).unwrap();
        (with_found(p, placed, &found), found)
    }

    /// As [`with_features`], with the part's shapes as an app before
    /// version 8 wrote them, run into the waste by nothing: each of its
    /// areas at flat heights a shape of its own, which the outline does not
    /// keep.
    fn with_every_shape(
        triangles: &[crate::model::Triangle],
        placed: crate::project::PlacedModel,
        thickness: f64,
    ) -> (Project, Vec<crate::features::Found>) {
        let mut p = on_a_part(Vec::new());
        p.base.thickness = thickness;
        let (low, high) = crate::model::extent(triangles).unwrap();
        let placed = crate::project::PlacedModel {
            id: 1,
            size: [high[0] - low[0], high[1] - low[1], high[2] - low[2]],
            ..placed
        };
        let found = crate::features::every_found(triangles, None, &placed);
        (with_found(p, placed, &found), found)
    }

    /// `p` with the part `placed` and its shapes `found`, ids from 100.
    fn with_found(
        mut p: Project,
        placed: crate::project::PlacedModel,
        found: &[crate::features::Found],
    ) -> Project {
        let design = p.design.as_mut().unwrap();
        design.models = vec![placed];
        design.regions.retain(|r| r.feature.is_none());
        for (i, shape) in found.iter().enumerate() {
            design.regions.push(crate::project::DesignRegion {
                id: 100 + i as u32,
                color: None,
                layer: 1,
                outer: shape.region.outer.clone(),
                holes: shape.region.holes.clone(),
                open: false,
                feature: Some(shape.feature.clone()),
            });
        }
        p.validate().unwrap();
        p
    }

    /// The id `with_features` gave the one shape of this kind and floor.
    fn found_id(found: &[crate::features::Found], kind: FeatureKind, floor: f64) -> u32 {
        let mut it = found
            .iter()
            .enumerate()
            .filter(|(_, s)| s.feature.kind == kind && (s.feature.floor - floor).abs() < 1e-6);
        let (i, _) = it.next().unwrap_or_else(|| panic!("no {kind:?} at {floor}"));
        assert!(it.next().is_none());
        100 + i as u32
    }

    fn placing(turn: f64, at: [f64; 2]) -> crate::project::PlacedModel {
        crate::project::PlacedModel {
            id: 1,
            fingerprint: "0123456789abcdef".repeat(4),
            name: "part.step".into(),
            body: None,
            up: crate::project::Up::PlusZ,
            turn,
            at,
            lift: 0.0,
            size: [1.0, 1.0, 1.0],
        }
    }

    /// What `features()` really gives, built and simulated: a round plate
    /// with a round counterbore and a round hole right through it, circles
    /// of 64 sides as the reader makes them, standing in a stock 12 thick.
    /// If this fails, a part's own shapes cut below a floor, plunge or
    /// rapid into material, or are not cut through where the part is.
    #[test]
    fn the_shapes_features_finds_of_a_counterbored_plate_are_cut_safely() {
        use crate::model::fixtures::counterbore;
        let (mut p, found) = with_features(&counterbore(true), placing(0.0, [30.0, 30.0]), 12.0);
        let hole = found_id(&found, FeatureKind::Area, 0.0);
        let outline = found_id(&found, FeatureKind::Outline, 0.0);
        // The areas at flat heights, as shapes of their own, to check by.
        let (every, all_found) = with_every_shape(&counterbore(true), placing(0.0, [30.0, 30.0]), 12.0);
        let top = area_of(&every, found_id(&all_found, FeatureKind::Area, 10.0));
        let disc = area_of(&every, found_id(&all_found, FeatureKind::Area, 7.0));
        p.steps = vec![
            tied_pocket("part", vec![outline], &["t-six"]),
            tied_pocket("bore", vec![hole], &["t-six", "t-endmill"]),
            tied_contour("out", vec![outline], true),
        ];
        tie_of(&mut p, "part").margin = 0.0;
        let area = |id: u32| area_of(&p, id);
        // Each alone, against its floors: the top 2 down, the disc 5, the
        // hole through.
        let alone = preview(&p, "bore", Part::Pocket).unwrap();
        assert_eq!(alone.problems, []);
        no_deeper_than(&alone, &[(area(hole), f64::INFINITY)], 0.3);
        assert!(sampled(&alone, [50.0, 50.0]) <= -12.0);
        let first = preview(&p, "part", Part::Pocket).unwrap();
        assert_eq!(first.problems, []);
        let stock = Region::new(square_ring(0.0, 0.0, 100.0, 100.0));
        let within: Vec<Region> = intersection(&top, &[stock]);
        assert_eq!(within.len(), 1);
        no_deeper_than(&first, &[(within[0].clone(), 2.0), (disc.clone(), 5.0)], 0.3);
        assert!((sampled(&first, [50.0, 50.0]) + 5.0).abs() < 1e-4);
        // In the list, one after another, nothing goes into material that is
        // there.
        let list = crate::timeline::timeline(&p).unwrap();
        for step in &list.steps {
            assert_eq!(step.errors, Vec::<String>::new(), "{}", step.step_id);
            assert_eq!(step.problems, [], "{}", step.step_id);
        }
        // A pocket of the outline and the hole at once is the same.
        p.steps = vec![tied_pocket("all", vec![outline, hole], &["t-six", "t-endmill"])];
        tie_of(&mut p, "all").margin = 0.0;
        let all = preview(&p, "all", Part::Pocket).unwrap();
        assert_eq!(all.problems, []);
        no_deeper_than(
            &all,
            &[(within[0].clone(), 2.0), (disc, 5.0), (area_of(&p, hole), f64::INFINITY)],
            0.3,
        );
        assert!(all.built.before.iter().all(|b| !b.starts_with("Run this after")), "{:?}", all.built.before);
    }

    /// A plate 50 by 40 by 12 with three pockets one inside another, their
    /// floors at 9, 6 and 3, each 5 mm in from the one round it.
    fn three_nested_pockets() -> Vec<crate::model::Triangle> {
        use crate::geom::fixtures::rect;
        use crate::model::fixtures::{cap, cap_down};
        let mut part = Vec::new();
        let frame = |part: &mut Vec<crate::model::Triangle>, [x0, y0, x1, y1]: [f64; 4], m: f64, z: f64| {
            for [a, b, c, d] in [
                [x0, y0, x1, y0 + m],
                [x0, y1 - m, x1, y1],
                [x0, y0 + m, x0 + m, y1 - m],
                [x1 - m, y0 + m, x1, y1 - m],
            ] {
                part.extend(cap(&rect(a, b, c, d), z));
            }
        };
        frame(&mut part, [0.0, 0.0, 50.0, 40.0], 5.0, 12.0);
        frame(&mut part, [5.0, 5.0, 45.0, 35.0], 5.0, 9.0);
        frame(&mut part, [10.0, 10.0, 40.0, 30.0], 5.0, 6.0);
        part.extend(cap(&rect(15.0, 15.0, 35.0, 25.0), 3.0));
        part.extend(cap_down(&rect(0.0, 0.0, 50.0, 40.0), 0.0));
        part
    }

    /// A part that hangs over the stock's edge, its areas one inside
    /// another, all in one tied pocket: no band's tool goes down into material a
    /// band round it in the same step left at the stock's edge; it is cut
    /// with the warning it has today. If this fails, a rapid goes into material
    /// along the stock's edge.
    #[test]
    fn a_part_over_the_stocks_edge_is_cut_with_no_rapid_into_material() {
        for at in [[135.0, 100.0], [135.0, 85.0], [120.0, 100.0], [110.0, 80.0], [-10.0, -10.0]] {
            let (mut p, found) = with_features(&three_nested_pockets(), placing(0.0, at), 16.0);
            let design = p.design.as_mut().unwrap();
            design.width = 160.0;
            design.height = 120.0;
            let outline = found_id(&found, FeatureKind::Outline, 0.0);
            assert_eq!(found[(outline - 100) as usize].feature.areas.len(), 4, "{at:?}");
            p.steps = vec![tied_pocket("p", vec![outline], &["t-endmill"])];
            for edges in [crate::project::FromModel::MARGIN, 0.0] {
                tie_of(&mut p, "p").margin = edges;
                let preview = preview(&p, "p", Part::Pocket).unwrap();
                assert_eq!(preview.problems, [], "{at:?} {edges:?}");
                let warnings = &preview.built.warnings;
                // Flush with the edges at (110, 80): nothing past them.
                let past = at != [110.0, 80.0];
                assert_eq!(
                    warnings.iter().any(|w| w.contains("past the edge of the stock: what of")),
                    past,
                    "{at:?} {edges:?} {warnings:?}"
                );
                assert!(
                    !warnings.iter().any(|w| w.starts_with("Some of the shapes lie outside the stock")),
                    "{at:?} {edges:?} {warnings:?}"
                );
                // Nothing is cut outside the stock.
                for q in cuts(&preview.built) {
                    assert!(q[0] > -1e-6 && q[1] > -1e-6 && q[0] < 160.0 + 1e-6 && q[1] < 120.0 + 1e-6, "{q:?}");
                }
            }
        }
    }

    /// A part a thousandth below the stock's top: its shapes start at the
    /// surface, with nothing to be gone first. If this fails, a step asks
    /// for material to be gone that no machine can tell is there.
    #[test]
    fn a_part_a_hair_below_the_surface_starts_at_it() {
        let (mut p, found) = with_features(&three_nested_pockets(), placing(0.0, [20.0, 20.0]), 12.001);
        let outline = found_id(&found, FeatureKind::Outline, 0.0);
        p.steps = vec![tied_pocket("p", vec![outline], &["t-endmill"])];
        let built = build(&p, "p", Part::Pocket).unwrap();
        assert_eq!(built.before, Vec::<String>::new());
        assert_eq!(crate::heights::shape_cuts(&p, &p.steps[0]).unwrap()[0].start, 0.0);
        // A hundredth and more above the part the outline's pocket clears
        // itself, its top too.
        p.base.thickness = 12.02;
        let preview = preview(&p, "p", Part::Pocket).unwrap();
        assert_eq!(preview.built.before, Vec::<String>::new());
        assert!((sampled(&preview, [22.0, 22.0]) + 0.02).abs() < 1e-3);
        // A ring of the part as a shape of its own leaves it to be gone
        // first, and says so.
        let (mut p, found) = with_every_shape(&three_nested_pockets(), placing(0.0, [20.0, 20.0]), 12.02);
        let ring = found_id(&found, FeatureKind::Area, 9.0);
        p.steps = vec![tied_pocket("p", vec![ring], &["t-endmill"])];
        let built = build(&p, "p", Part::Pocket).unwrap();
        assert_eq!(built.before, ["Run this after the material above 0.02 mm is gone: its shapes start at the part's top."]);
    }

    /// The triangles of a real part's file under tests/fixtures/faces.
    fn real_part(json: &str) -> Vec<crate::model::Triangle> {
        let file: serde_json::Value = serde_json::from_str(json).unwrap();
        let numbers: Vec<f64> = file["triangles"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap() as f32 as f64).collect();
        numbers
            .as_chunks::<9>()
            .0
            .iter()
            .map(|c| [[c[0], c[1], c[2]], [c[3], c[4], c[5]], [c[6], c[7], c[8]]])
            .collect()
    }

    /// The parts the outline's pocket is checked on: made ones and real
    /// ones, each with the thickness of the stock it stands in.
    fn parts_to_pocket() -> Vec<(&'static str, Vec<crate::model::Triangle>, f64)> {
        use crate::geom::fixtures::rect;
        use crate::model::fixtures::{cap, cap_down, counterbore, rebate};
        let mut ell = Vec::new();
        for [x0, y0, x1, y1] in [[0.0, 0.0, 30.0, 10.0], [0.0, 10.0, 10.0, 30.0]] {
            ell.extend(cap(&rect(x0, y0, x1, y1), 10.0));
            ell.extend(cap_down(&rect(x0, y0, x1, y1), 0.0));
        }
        ell.extend(cap(&rect(30.0, 0.0, 40.0, 10.0), 6.0));
        ell.extend(cap_down(&rect(30.0, 0.0, 40.0, 10.0), 0.0));
        let mut parts = vec![
            ("counterbore", counterbore(true), 12.0),
            ("three nested", three_nested_pockets(), 13.0),
            ("stepped", stepped_pocket(), 10.0),
            ("rebate", rebate(), 10.0),
            ("ell", ell, 11.0),
        ];
        for (name, json) in [
            ("real counterbore", include_str!("../tests/fixtures/faces/counterbore.json")),
            ("real coaxial", include_str!("../tests/fixtures/faces/coaxial.json")),
            ("real slotted", include_str!("../tests/fixtures/faces/slotted.json")),
            ("real holecav", include_str!("../tests/fixtures/faces/holecav.json")),
            ("real two halves", include_str!("../tests/fixtures/faces/two-halves.json")),
            ("real two bodies", include_str!("../tests/fixtures/faces/two-bodies-small.json")),
        ] {
            let part = real_part(json);
            let (_, high) = crate::model::extent(&part).unwrap();
            parts.push((name, part, high[2] + 1.0));
        }
        parts
    }

    /// A pocket on each part's outline, with no margin, clears the material
    /// all its areas at flat heights cleared together as shapes of their
    /// own, on made parts and on real ones. If this fails, a part pocketed
    /// on its outline is cut otherwise than its areas were.
    #[test]
    fn a_pocket_on_the_outline_clears_what_its_areas_did_together() {
        for (name, part, thickness) in parts_to_pocket() {
            let place = || placing(0.0, [15.0, 40.0]);
            let sized = |mut p: Project| {
                let design = p.design.as_mut().unwrap();
                design.width = 120.0;
                design.height = 120.0;
                p
            };
            let (p, found) = with_features(&part, place(), thickness);
            let mut p = sized(p);
            let outlines: Vec<u32> = (0..found.len())
                .filter(|&i| found[i].feature.kind == FeatureKind::Outline)
                .map(|i| 100 + i as u32)
                .collect();
            assert!(!outlines.is_empty(), "{name}");
            p.steps = vec![tied_pocket("p", outlines, &["t-six", "t-endmill"])];
            tie_of(&mut p, "p").margin = 0.0;
            let (q, every) = with_every_shape(&part, place(), thickness);
            let mut q = sized(q);
            let areas: Vec<u32> = (0..every.len())
                .filter(|&i| {
                    let f = &every[i].feature;
                    f.kind == FeatureKind::Area && f.hole.is_none() && f.floor > 1e-3
                })
                .map(|i| 100 + i as u32)
                .collect();
            assert!(!areas.is_empty(), "{name}");
            q.steps = vec![tied_pocket("p", areas, &["t-six", "t-endmill"])];
            tie_of(&mut q, "p").margin = 0.0;
            let new = preview(&p, "p", Part::Pocket).unwrap();
            let old = preview(&q, "p", Part::Pocket).unwrap();
            assert_eq!(new.problems, [], "{name}");
            assert_eq!(old.problems, [], "{name}");
            let (a, b) = (&new.map, &old.map);
            assert_eq!((a.nx, a.ny), (b.nx, b.ny), "{name}");
            let mut cut = 0;
            let mut differ = Vec::new();
            for iy in 0..a.ny {
                for ix in 0..a.nx {
                    let (za, zb) = (a.at(ix, iy) as f64, b.at(ix, iy) as f64);
                    if zb < -1e-3 {
                        cut += 1;
                    }
                    if (za - zb).abs() > 0.01 {
                        differ.push((a.centre(ix, iy), za, zb));
                    }
                }
            }
            assert!(cut > 100, "{name}: {cut}");
            assert!(differ.is_empty(), "{name}: {} of {cut} differ: {:?}", differ.len(), &differ[..differ.len().min(8)]);
        }
    }

    /// The outline's pocket with no margin cuts nothing outside the part's
    /// outline; with one, the ring round a part open to the side is cut
    /// down to its lowest open floor and no further out than the margin,
    /// and a wider margin cuts a wider ring; and, checked against the
    /// part's map, nothing is cut into the part. If this fails, the margin
    /// cuts into the waste where it should not, or not where it should, or
    /// the pocket cuts the part.
    #[test]
    fn the_margin_of_an_outline_pocket_is_the_ring_it_clears_round_the_part() {
        use crate::against::{Grid, Maps, ModelMap};
        let mut open_parts = 0;
        for (name, part, thickness) in parts_to_pocket() {
            let (mut p, found) = with_features(&part, placing(0.0, [15.0, 40.0]), thickness);
            let design = p.design.as_mut().unwrap();
            design.width = 120.0;
            design.height = 120.0;
            let outlines: Vec<u32> = (0..found.len())
                .filter(|&i| found[i].feature.kind == FeatureKind::Outline)
                .map(|i| 100 + i as u32)
                .collect();
            let own: Vec<Region> = outlines.iter().map(|id| Region::new(area_of(&p, *id).outer.clone())).collect();
            let lowest_open = outlines
                .iter()
                .flat_map(|id| found[(id - 100) as usize].feature.areas.iter())
                .filter(|a| a.open)
                .map(|a| a.floor)
                .fold(None, |low: Option<f64>, f| Some(low.map_or(f, |l| l.min(f))));
            let ring_depth = lowest_open.map_or(0.0, |f| thickness - f);
            let open = ring_depth > 0.1;
            open_parts += open as usize;
            p.steps = vec![tied_pocket("p", outlines.clone(), &["t-six", "t-endmill"])];
            let mut maps = Maps::default();
            let grid = Grid::of(&p).unwrap();
            maps.keep(ModelMap::new(&part, &p.design.as_ref().unwrap().models[0], grid, thickness).unwrap()).unwrap();
            let mut rings = Vec::new();
            for margin in [0.0, 6.0, 10.0] {
                tie_of(&mut p, "p").margin = margin;
                let preview = preview(&p, "p", Part::Pocket).unwrap();
                assert_eq!(preview.problems, [], "{name} {margin}");
                let map = &preview.map;
                let (mut ring, mut deepest) = (0, 0.0_f64);
                for iy in 0..map.ny {
                    for ix in 0..map.nx {
                        let q = map.centre(ix, iy);
                        let z = map.at(ix, iy) as f64;
                        if z > -1e-3 || own.iter().any(|r| r.contains(q) || r.distance_to_boundary(q) < 0.3) {
                            continue;
                        }
                        let out = own.iter().map(|r| r.distance_to_boundary(q)).fold(f64::INFINITY, f64::min);
                        assert!(out <= margin + 0.3, "{name} {margin}: cut {out} mm out at {q:?}");
                        assert!(-z <= ring_depth + 1e-3, "{name} {margin}: cut to {z} at {q:?}, below {ring_depth}");
                        ring += 1;
                        deepest = deepest.max(-z);
                    }
                }
                if open && margin > 0.0 {
                    assert!(ring > 0 && (deepest - ring_depth).abs() < 1e-3, "{name} {margin}: {ring} cells, to {deepest}");
                } else {
                    assert_eq!(ring, 0, "{name} {margin}");
                }
                rings.push(ring);
                let t = crate::timeline::timeline_with(&p, &mut crate::timeline::Cache::default(), Some(&maps)).unwrap();
                assert_eq!(t.models.len(), 1, "{name}");
                assert_eq!(t.models[0].tied, None, "{name} {margin}: the pocket cuts into the part");
            }
            if open {
                assert!(rings[2] > rings[1], "{name}: {rings:?}");
            }
        }
        assert!(open_parts >= 3, "{open_parts}");
    }

    /// Where the ring meets an open area, along the part's outline, the
    /// material is gone to the open floor: no strip is left on the seam, on a
    /// part as it is or turned. If this fails, a ridge of material stands along
    /// the part's open edges.
    #[test]
    fn the_ring_and_an_open_area_meet_with_no_material_left_between() {
        use crate::geom::fixtures::rect;
        use crate::model::fixtures::{cap, cap_down, rebate};
        let mut ell = Vec::new();
        for [x0, y0, x1, y1] in [[0.0, 0.0, 30.0, 10.0], [0.0, 10.0, 10.0, 30.0]] {
            ell.extend(cap(&rect(x0, y0, x1, y1), 10.0));
            ell.extend(cap_down(&rect(x0, y0, x1, y1), 0.0));
        }
        ell.extend(cap(&rect(30.0, 0.0, 40.0, 10.0), 6.0));
        ell.extend(cap_down(&rect(30.0, 0.0, 40.0, 10.0), 0.0));
        for (name, part, turn) in [("rebate", rebate(), 0.0), ("rebate", rebate(), 37.0), ("ell", ell.clone(), 0.0), ("ell", ell, 37.0)] {
            let (mut p, found) = with_features(&part, placing(turn, [30.0, 30.0]), 10.0);
            let id = found_id(&found, FeatureKind::Outline, 0.0);
            p.steps = vec![tied_pocket("p", vec![id], &["t-endmill"])];
            let design = p.design.as_ref().unwrap();
            let outline = design.placed_regions(&[id]).remove(0);
            let open = found[(id - 100) as usize].feature.areas.iter().find(|a| a.open && a.floor == 6.0).unwrap();
            let open = design.placed_area(open).region();
            let preview = preview(&p, "p", Part::Pocket).unwrap();
            assert_eq!(preview.problems, [], "{name} {turn}");
            let mut seen = 0;
            // Along each edge of the outline that the open area runs out
            // to, on both sides of it.
            let ring = &outline.outer;
            for k in 0..ring.len() {
                let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
                let at = |t: f64| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                if open.distance_to_boundary(at(0.5)) > 1e-6 {
                    continue;
                }
                let length = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
                let normal = [(b[1] - a[1]) / length, (a[0] - b[0]) / length];
                for t in [0.3, 0.4, 0.5, 0.6, 0.7] {
                    for off in [-0.15, -0.05, 0.0, 0.05, 0.15] {
                        let q = at(t);
                        let q = [q[0] + normal[0] * off, q[1] + normal[1] * off];
                        let z = sampled(&preview, q);
                        assert!((z + 4.0).abs() < 1e-3, "{name} {turn}: {z} at {q:?}");
                        seen += 1;
                    }
                }
            }
            assert!(seen >= 25, "{name} {turn}: {seen}");
        }
    }

    /// A part freed by a contour and pocketed by nothing: the stock step by
    /// step says what material is left on it, at places on its floors that it
    /// names by the outline, the shape whose areas they are. If this fails,
    /// material left on a part's levels is said of no shape.
    #[test]
    fn material_left_on_a_parts_levels_is_named_by_its_outline() {
        use crate::against::{Grid, Maps, ModelMap};
        use crate::model::fixtures::rebate;
        let (mut p, found) = with_features(&rebate(), placing(0.0, [30.0, 30.0]), 12.0);
        let outline = found_id(&found, FeatureKind::Outline, 0.0);
        p.steps = vec![tied_contour("out", vec![outline], false)];
        let mut maps = Maps::default();
        maps.keep(ModelMap::new(&rebate(), &p.design.as_ref().unwrap().models[0], Grid::of(&p).unwrap(), 12.0).unwrap()).unwrap();
        let t = crate::timeline::timeline_with(&p, &mut crate::timeline::Cache::default(), Some(&maps)).unwrap();
        for went in &t.steps {
            assert_eq!(went.errors, Vec::<String>::new());
        }
        let part = &t.models[0];
        assert_eq!(part.tied, None);
        let left = part.end.left.as_ref().expect("material left on the part");
        assert!((left.most - 6.0).abs() < 1e-3, "{left:?}");
        // The top, 2 mm under material, and the rebate, 6, are one place, the
        // whole part, its middle on the top: the outline's.
        let places = &part.places.largest;
        assert_eq!(places.len(), 1, "{places:?}");
        assert_eq!(places[0].shape, Some(outline), "{places:?}");
        assert!((places[0].most - 6.0).abs() < 1e-3 && (places[0].area - 1200.0).abs() < 1.0, "{places:?}");
    }

    /// Two parts whose outlines overlap: a pocket on the one's outline
    /// cuts none of the other's material, its areas and its ring kept off it.
    /// If this fails, pocketing one part cuts into the part beside it.
    #[test]
    fn a_pocket_on_an_outline_keeps_off_a_part_it_overlaps() {
        use crate::against::{Grid, Maps, ModelMap};
        use crate::geom::fixtures::rect;
        use crate::model::fixtures::{cap, cap_down, rebate};
        // A block 20 by 30 by 10 over the rebate's far end.
        let mut block = cap(&rect(0.0, 0.0, 20.0, 30.0), 10.0);
        block.extend(cap_down(&rect(0.0, 0.0, 20.0, 30.0), 0.0));
        let (mut p, found) = with_features(&rebate(), placing(0.0, [15.0, 40.0]), 10.0);
        let outline = found_id(&found, FeatureKind::Outline, 0.0);
        let other = crate::project::PlacedModel {
            id: 2,
            size: [20.0, 30.0, 10.0],
            ..placing(0.0, [50.0, 40.0])
        };
        let theirs = crate::features::features(&block, &other).unwrap();
        let design = p.design.as_mut().unwrap();
        design.models.push(other.clone());
        for (i, shape) in theirs.iter().enumerate() {
            design.regions.push(crate::project::DesignRegion {
                id: 200 + i as u32,
                color: None,
                layer: 1,
                outer: shape.region.outer.clone(),
                holes: shape.region.holes.clone(),
                open: false,
                feature: Some(shape.feature.clone()),
            });
        }
        p.steps = vec![tied_pocket("p", vec![outline], &["t-endmill"])];
        let grid = Grid::of(&p).unwrap();
        let mut maps = Maps::default();
        maps.keep(ModelMap::new(&rebate(), &p.design.as_ref().unwrap().models[0], grid, 10.0).unwrap()).unwrap();
        maps.keep(ModelMap::new(&block, &other, grid, 10.0).unwrap()).unwrap();
        for margin in [0.0, crate::project::FromModel::MARGIN] {
            tie_of(&mut p, "p").margin = margin;
            let preview = preview(&p, "p", Part::Pocket).unwrap();
            assert_eq!(preview.problems, [], "{margin}");
            // The rebate is cut where the block is not.
            assert!((sampled(&preview, [47.0, 55.0]) + 4.0).abs() < 1e-3, "{margin}");
            assert_eq!(sampled(&preview, [53.0, 55.0]), 0.0, "{margin}");
            let t = crate::timeline::timeline_with(&p, &mut crate::timeline::Cache::default(), Some(&maps)).unwrap();
            assert_eq!(t.models.len(), 2);
            for model in &t.models {
                assert_eq!(model.tied, None, "{margin}: the pocket cuts into a part");
            }
        }
    }

    /// A margin narrower than the tool's radius is said, for the outline,
    /// and a wider one is not. If this fails, material left on the part's open
    /// edges goes unsaid, or a margin wide enough is warned of.
    #[test]
    fn a_margin_narrower_than_the_tool_is_said() {
        use crate::model::fixtures::rebate;
        let (mut p, found) = with_features(&rebate(), placing(0.0, [20.0, 20.0]), 10.0);
        let outline = found_id(&found, FeatureKind::Outline, 0.0);
        p.steps = vec![tied_pocket("p", vec![outline], &["t-six"])];
        let said = |p: &Project| {
            preview(p, "p", Part::Pocket)
                .unwrap()
                .built
                .warnings
                .into_iter()
                .filter(|w| w.contains("Clear round the part is only"))
                .collect::<Vec<_>>()
        };
        tie_of(&mut p, "p").margin = 2.0;
        assert_eq!(
            said(&p),
            [format!(
                "The radius of \"Ø6 end mill\" is 3 mm, and Clear round the part is only 2 mm at shape {outline}, the part's outline: the tool leaves material on the part where its open edges meet its walls. Set Clear round the part to at least the radius, or choose a smaller tool."
            )]
        );
        // As wide as the radius, the tool's edge runs just past the part's:
        // nothing is said, nor of a wider one.
        for margin in [3.0, 4.0] {
            tie_of(&mut p, "p").margin = margin;
            assert_eq!(said(&p), Vec::<String>::new(), "{margin}");
        }
    }

    /// A plate 40 by 30 by 10 with a rebate from x = 30 on, its floor at 6,
    /// open to three sides, and a closed pocket over 8 to 18 by 8 to 22,
    /// its floor at 4. Of caps alone.
    fn rebated_with_pocket() -> Vec<crate::model::Triangle> {
        use crate::geom::fixtures::rect;
        use crate::model::fixtures::{cap, cap_down};
        let mut part = Vec::new();
        for [x0, y0, x1, y1] in [[0.0, 0.0, 30.0, 8.0], [0.0, 22.0, 30.0, 30.0], [0.0, 8.0, 8.0, 22.0], [18.0, 8.0, 30.0, 22.0]] {
            part.extend(cap(&rect(x0, y0, x1, y1), 10.0));
        }
        part.extend(cap(&rect(8.0, 8.0, 18.0, 22.0), 4.0));
        part.extend(cap(&rect(30.0, 0.0, 40.0, 30.0), 6.0));
        part.extend(cap_down(&rect(0.0, 0.0, 40.0, 30.0), 0.0));
        part
    }

    /// [`rebated_with_pocket`] at (30, 30) in a stock as thick as it is
    /// high, with a pocket on its outline and the part's map to check the
    /// stock against: the project, the outline's id, the keys of the
    /// rebate's level and the pocket's, and the maps.
    fn rebated_pocketed() -> (Project, u32, String, String, crate::against::Maps) {
        use crate::against::{Grid, Maps, ModelMap};
        let part = rebated_with_pocket();
        let (mut p, found) = with_features(&part, placing(0.0, [30.0, 30.0]), 10.0);
        let outline = found_id(&found, FeatureKind::Outline, 0.0);
        let areas = &found[(outline - 100) as usize].feature.areas;
        assert_eq!(areas.len(), 3, "{areas:#?}");
        let key_at = |floor: f64| areas.iter().find(|a| (a.floor - floor).abs() < 1e-6).unwrap().key.clone();
        let (rebate, pocket) = (key_at(6.0), key_at(4.0));
        p.steps = vec![tied_pocket("p", vec![outline], &["t-endmill"])];
        let mut maps = Maps::default();
        maps.keep(ModelMap::new(&part, &p.design.as_ref().unwrap().models[0], Grid::of(&p).unwrap(), 10.0).unwrap()).unwrap();
        (p, outline, rebate, pocket, maps)
    }

    /// The step's levels picked on `outline`, with `margin`, built and
    /// simulated, and checked against the part: nothing cut into it.
    fn picked_preview(p: &mut Project, outline: u32, keys: &[&str], margin: f64, maps: &crate::against::Maps) -> Preview {
        let tie = tie_of(p, "p");
        tie.margin = margin;
        tie.levels = if keys.is_empty() {
            std::collections::BTreeMap::new()
        } else {
            [(outline, keys.iter().map(|k| k.to_string()).collect())].into()
        };
        p.validate().unwrap();
        let preview = preview(p, "p", Part::Pocket).unwrap();
        assert_eq!(preview.problems, [], "{keys:?} {margin}");
        let t = crate::timeline::timeline_with(p, &mut crate::timeline::Cache::default(), Some(maps)).unwrap();
        assert_eq!(t.models[0].tied, None, "{keys:?} {margin}: the pocket cuts into the part");
        preview
    }

    /// A pocket on the outline with one level picked clears that level
    /// alone, down to its floor and no deeper; a closed level, with no ring
    /// round the part whatever the margin. If this fails, a pocket picked
    /// for one level clears the others, or the waste round the part.
    #[test]
    fn a_pocket_on_one_picked_level_clears_it_alone_to_its_floor() {
        let (mut p, outline, rebate, pocket, maps) = rebated_pocketed();
        let pocket_region = Region::new(square_ring(38.0, 38.0, 48.0, 52.0));
        let rebate_region = Region::new(square_ring(60.0, 30.0, 70.0, 60.0));
        for margin in [0.0, 6.0] {
            let preview = picked_preview(&mut p, outline, &[&pocket], margin, &maps);
            let inside = no_deeper_than(&preview, &[(pocket_region.clone(), 6.0)], 0.3);
            assert!(inside > 50, "{inside}");
            assert!((sampled(&preview, [43.0, 45.0]) + 6.0).abs() < 1e-3);
            let cuts = crate::heights::shape_cuts(&p, &p.steps[0]).unwrap();
            assert_eq!((cuts[0].start, cuts[0].depth), (0.0, Some(6.0)));
        }
        // The rebate alone, with no margin: it alone, to its floor 4 down.
        let preview = picked_preview(&mut p, outline, &[&rebate], 0.0, &maps);
        no_deeper_than(&preview, &[(rebate_region.clone(), 4.0)], 0.3);
        assert!((sampled(&preview, [65.0, 45.0]) + 4.0).abs() < 1e-3);
        let cuts = crate::heights::shape_cuts(&p, &p.steps[0]).unwrap();
        assert_eq!((cuts[0].start, cuts[0].depth), (0.0, Some(4.0)));
    }

    /// The ring round the part, with some levels picked: beside the open
    /// picked levels alone, down to the lowest of them, and none where no
    /// picked level is open; with none picked, round the whole part as it
    /// was. If this fails, a pocket on a rebate clears the waste on the far
    /// side of the part, or not beside the rebate.
    #[test]
    fn the_ring_is_cleared_beside_the_open_picked_levels_alone() {
        let (mut p, outline, rebate, pocket, maps) = rebated_pocketed();
        let rebate_region = Region::new(square_ring(60.0, 30.0, 70.0, 60.0));
        let own = Region::new(square_ring(30.0, 30.0, 70.0, 60.0));
        for keys in [vec![rebate.as_str()], vec![rebate.as_str(), pocket.as_str()]] {
            let preview = picked_preview(&mut p, outline, &keys, 6.0, &maps);
            // Beside the rebate, on its three open sides, to its floor.
            for q in [[73.0, 45.0], [65.0, 27.0], [65.0, 63.0], [58.0, 27.0]] {
                assert!((sampled(&preview, q) + 4.0).abs() < 1e-3, "{keys:?} {q:?}: {}", sampled(&preview, q));
            }
            // Not beside the part's top, which is not picked.
            for q in [[27.0, 45.0], [45.0, 27.0], [40.0, 63.0]] {
                assert_eq!(sampled(&preview, q), 0.0, "{keys:?} {q:?}");
            }
            // Nothing outside the part further than the margin from the
            // rebate, nor deeper than its floor.
            let map = &preview.map;
            for iy in 0..map.ny {
                for ix in 0..map.nx {
                    let q = map.centre(ix, iy);
                    let z = map.at(ix, iy) as f64;
                    if z > -1e-3 || own.contains(q) || own.distance_to_boundary(q) < 0.3 {
                        continue;
                    }
                    assert!(-z <= 4.0 + 1e-3, "{keys:?}: cut to {z} at {q:?}");
                    assert!(rebate_region.distance_to_boundary(q) <= 6.0 + 0.3, "{keys:?}: cut at {q:?}");
                }
            }
        }
        // The pocket alone is closed: no ring.
        let preview = picked_preview(&mut p, outline, &[&pocket], 6.0, &maps);
        for q in [[73.0, 45.0], [65.0, 27.0], [27.0, 45.0]] {
            assert_eq!(sampled(&preview, q), 0.0, "{q:?}");
        }
        // None picked: the ring all round, down to the rebate's floor.
        let preview = picked_preview(&mut p, outline, &[], 6.0, &maps);
        for q in [[73.0, 45.0], [27.0, 45.0], [45.0, 27.0], [40.0, 63.0]] {
            assert!((sampled(&preview, q) + 4.0).abs() < 1e-3, "{q:?}: {}", sampled(&preview, q));
        }
    }

    /// A level picked that the outline no longer has is said, as a shape
    /// lost is, and the others are cut; with none left, the step is
    /// refused. If this fails, a step whose level went with a new file
    /// cuts on without a word, or cuts what was not picked.
    #[test]
    fn a_level_picked_and_lost_is_said_and_the_rest_cut() {
        let (mut p, outline, _, pocket, _) = rebated_pocketed();
        let lost = "area@99.00,99.00,6.00".to_string();
        tie_of(&mut p, "p").levels = [(outline, vec![pocket.clone(), lost.clone()])].into();
        let built = build(&p, "p", Part::Pocket).unwrap();
        let said = format!("1 of the levels picked on shape {outline}, the part's outline, is not in the part's new STEP file: take it out, or choose another.");
        assert!(built.warnings.contains(&said), "{:?}", built.warnings);
        assert_eq!(crate::heights::lost_levels(&p.steps[0], outline, area_feature(&p, outline)), [lost.clone()]);
        let preview = preview(&p, "p", Part::Pocket).unwrap();
        assert!((sampled(&preview, [43.0, 45.0]) + 6.0).abs() < 1e-3);
        assert_eq!(sampled(&preview, [65.0, 45.0]), 0.0);
        // All of them lost: nothing to cut, and nothing else in the step.
        tie_of(&mut p, "p").levels = [(outline, vec![lost, "area@1.00,1.00,1.00".into()])].into();
        let refused = build(&p, "p", Part::Pocket).unwrap_err();
        assert!(
            refused.iter().any(|r| r.contains(&format!("2 of the levels picked on shape {outline}, the part's outline, are not in the part's new STEP file: take them out, or choose others."))),
            "{refused:?}"
        );
        // The same step with the outline's levels unpicked cuts them all.
        tie_of(&mut p, "p").levels = std::collections::BTreeMap::new();
        assert!(build(&p, "p", Part::Pocket).is_ok());
    }

    /// A pocket on two parts' outlines, with levels of each lost, says each
    /// outline's lost levels once: if this fails, a warning is said twice,
    /// or not at all for one of them.
    #[test]
    fn a_lost_level_is_said_once_for_each_outline() {
        let (mut p, outline, rebate, pocket, _) = rebated_pocketed();
        let lost = "area@99.00,99.00,6.00".to_string();
        let said = |shape: u32| format!("1 of the levels picked on shape {shape}, the part's outline, is not in the part's new STEP file: take it out, or choose another.");
        let count = |texts: &[String], text: &str| texts.iter().filter(|t| t.contains(text)).count();
        // Some left: a warning, once.
        tie_of(&mut p, "p").levels = [(outline, vec![pocket.clone(), lost.clone()])].into();
        let built = build(&p, "p", Part::Pocket).unwrap();
        assert_eq!(count(&built.warnings, &said(outline)), 1, "{:?}", built.warnings);
        assert_eq!(count(&built.notes, &said(outline)), 0, "{:?}", built.notes);
        // A second part's outline in the same pocket, with all its picked
        // levels lost: said for it once, as what it has nothing to cut,
        // and for the first once, as before.
        let design = p.design.as_mut().unwrap();
        let mut second = design.regions.iter().find(|r| r.id == outline).unwrap().clone();
        let model = design.models[0].clone();
        let other = crate::project::PlacedModel { id: model.id + 1, at: [model.at[0] + 0.0, model.at[1] + 45.0], ..model };
        second.id = outline + 1000;
        second.feature.as_mut().unwrap().model = other.id;
        let shift = |ring: &mut Vec<[f64; 2]>| ring.iter_mut().for_each(|q| q[1] += 45.0);
        shift(&mut second.outer);
        second.holes.iter_mut().for_each(shift);
        for area in &mut second.feature.as_mut().unwrap().areas {
            shift(&mut area.outer);
            area.holes.iter_mut().for_each(shift);
        }
        design.models.push(other);
        design.regions.push(second);
        p.steps[0].region_ids.push(outline + 1000);
        tie_of(&mut p, "p").levels = [(outline, vec![pocket.clone(), lost.clone()]), (outline + 1000, vec![lost.clone()])].into();
        let _ = rebate;
        let built = build(&p, "p", Part::Pocket).unwrap();
        let all: Vec<String> = built.warnings.iter().chain(built.notes.iter()).cloned().collect();
        assert_eq!(count(&all, &said(outline)), 1, "{all:?}");
        assert_eq!(count(&all, &said(outline + 1000)), 1, "{all:?}");
    }

    /// A counterbore at 4 in the floor of a rebate at 6, in a part 10 high
    /// and stock as thick, picked alone, is cleared from the stock's
    /// surface; with the rebate's level, from the rebate's floor, as before.
    /// Either way nothing is cut into the part. If this fails, the material above
    /// a level picked alone is never cleared, and the tool is fed into it.
    #[test]
    fn a_nested_level_picked_alone_is_cleared_from_the_surface() {
        use crate::against::{Grid, Maps, ModelMap};
        use crate::geom::fixtures::rect;
        use crate::model::fixtures::{cap, cap_down};
        let mut part = Vec::new();
        part.extend(cap(&rect(0.0, 0.0, 20.0, 30.0), 10.0));
        for [x0, y0, x1, y1] in [[20.0, 0.0, 40.0, 10.0], [20.0, 20.0, 40.0, 30.0], [20.0, 10.0, 25.0, 20.0], [32.0, 10.0, 40.0, 20.0]] {
            part.extend(cap(&rect(x0, y0, x1, y1), 6.0));
        }
        part.extend(cap(&rect(25.0, 10.0, 32.0, 20.0), 4.0));
        part.extend(cap_down(&rect(0.0, 0.0, 40.0, 30.0), 0.0));
        let (mut p, found) = with_features(&part, placing(0.0, [30.0, 30.0]), 10.0);
        let outline = found_id(&found, FeatureKind::Outline, 0.0);
        let areas = &found[(outline - 100) as usize].feature.areas;
        let at = |floor: f64| areas.iter().find(|a| (a.floor - floor).abs() < 1e-6).unwrap();
        assert_eq!(at(4.0).top, Some(6.0), "{areas:#?}");
        let (rebate, bore) = (at(6.0).key.clone(), at(4.0).key.clone());
        p.steps = vec![tied_pocket("p", vec![outline], &["t-endmill"])];
        let mut maps = Maps::default();
        maps.keep(ModelMap::new(&part, &p.design.as_ref().unwrap().models[0], Grid::of(&p).unwrap(), 10.0).unwrap()).unwrap();
        let starts = |p: &Project| -> Vec<(f64, f64)> {
            let mut out: Vec<(f64, f64)> = crate::heights::outline_areas(p, &p.steps[0], outline, area_feature(p, outline), 0.0)
                .unwrap()
                .into_iter()
                .map(|a| (a.start, a.depth))
                .collect();
            out.sort_by(|a, b| a.1.total_cmp(&b.1));
            out
        };
        picked_preview(&mut p, outline, &[&bore], 0.0, &maps);
        assert_eq!(starts(&p), [(0.0, 6.0)]);
        picked_preview(&mut p, outline, &[&rebate, &bore], 0.0, &maps);
        assert_eq!(starts(&p), [(0.0, 4.0), (4.0, 6.0)]);
    }

    fn area_feature(p: &Project, id: u32) -> &crate::project::Feature {
        p.design.as_ref().unwrap().regions.iter().find(|r| r.id == id).unwrap().feature.as_ref().unwrap()
    }

    /// A pocket on a part's outline with no level picked is made as it was
    /// before levels could be picked, byte for byte, with no margin and
    /// with one, of a file read as version 8 or 9 too. The hashes are of what
    /// the app made then, at version 9. If this fails, a project made before
    /// levels could be picked is cut otherwise.
    #[test]
    fn an_outline_pocket_with_no_level_picked_is_made_as_it_was() {
        let kept = [
            ("counterbore", "9d48e399625e01bf5a88eb625625621401b9675ebe60a62f779c1600bbe68f5c", "1e6f9e1a2cf82f58a8f0798d2bc8283c7ebaf2c08010aeaafbce44505f6e0c31"),
            ("three nested", "49d7ae5d0a805896c799d162759f22d43281d2c65c806c53c63c9c30934f3513", "9a818de9405b8218f6d97cbfdde1ea9ddccea0b2b786d7a73c5ceaa882c240e4"),
            ("stepped", "1cbfda4acd1c538003a693948e6d7eb14fa882a5063c555ecdde932f2017759b", "1cbfda4acd1c538003a693948e6d7eb14fa882a5063c555ecdde932f2017759b"),
            ("rebate", "b9e838e3c0753632ced8b94c85d55fc8c67fd46d082e438e9a54e396574a6966", "e415ad59777181e4000812be4595209e7504bfaa2df02601bf44abbd95f7372a"),
            ("ell", "49dd146b9d0518978f786270cf1a744ab9ac4675f0653ab5165be7cb4ac9232e", "297ca0b735026fa90cdf8f6211e1e4b32a795f14f9cf3b0e5c11269b0e8c62ed"),
        ];
        let mut made = Vec::new();
        for (name, part, thickness) in parts_to_pocket().into_iter().filter(|(name, ..)| !name.starts_with("real")) {
            let (mut p, found) = with_features(&part, placing(0.0, [15.0, 40.0]), thickness);
            let design = p.design.as_mut().unwrap();
            design.width = 120.0;
            design.height = 120.0;
            let outlines: Vec<u32> = (0..found.len())
                .filter(|&i| found[i].feature.kind == FeatureKind::Outline)
                .map(|i| 100 + i as u32)
                .collect();
            p.steps = vec![tied_pocket("p", outlines, &["t-six", "t-endmill"])];
            // As a version 8 or 9 file has it, its areas without keys, and as
            // the file of this version has it, each read: what is read of a
            // file is cut, and its numbers may differ in their last bits from
            // those worked out.
            let text = crate::project::project_to_file_json(&p);
            let mut p = crate::project::project_from_file_json(&text).unwrap();
            assert!(text.contains("\"key\": \"area@"), "{name}");
            let mut olds: Vec<Project> = [8, 9]
                .into_iter()
                .map(|version| {
                    let mut old: serde_json::Value = serde_json::from_str(&text).unwrap();
                    old["formatVersion"] = version.into();
                    for r in old["project"]["design"]["regions"].as_array_mut().unwrap() {
                        let areas = r.get_mut("feature").and_then(|f| f.get_mut("areas")).and_then(|a| a.as_array_mut());
                        for a in areas.into_iter().flatten() {
                            assert!(a.as_object_mut().unwrap().remove("key").is_some(), "{name}");
                        }
                    }
                    crate::project::project_from_file_json(&old.to_string()).unwrap()
                })
                .collect();
            let mut hashes = Vec::new();
            for margin in [0.0, 6.0] {
                tie_of(&mut p, "p").margin = margin;
                let text = golden_text(&preview(&p, "p", Part::Pocket));
                for old in &mut olds {
                    tie_of(old, "p").margin = margin;
                    assert_eq!(golden_text(&preview(old, "p", Part::Pocket)), text, "{name} {margin}");
                }
                hashes.push(sha256_hex(text.as_bytes()));
            }
            made.push((name, hashes));
        }
        let made: Vec<String> = made.iter().map(|(name, h)| format!("{name} {} {}", h[0], h[1])).collect();
        let kept: Vec<String> = kept.iter().map(|(name, a, b)| format!("{name} {a} {b}")).collect();
        assert_eq!(made, kept);
    }

    /// The areas of a pocket on the outline lie on the stock as the
    /// outline does, of a drawing mirrored too. If this fails, a mirrored
    /// drawing's part is pocketed where it is not.
    #[test]
    fn an_outline_pockets_areas_are_placed_as_its_outline_is() {
        let (mut p, found) = with_features(&stepped_pocket(), placing(0.0, [20.0, 20.0]), 10.0);
        let outline = found_id(&found, FeatureKind::Outline, 0.0);
        p.steps = vec![tied_pocket("p", vec![outline], &["t-endmill"])];
        for mirror in [false, true] {
            p.design.as_mut().unwrap().mirror = mirror;
            let own = Region::new(area_of(&p, outline).outer.clone());
            let feature = p.design.as_ref().unwrap().regions.iter().find(|r| r.id == outline).unwrap().feature.clone().unwrap();
            let areas = crate::heights::outline_areas(&p, &p.steps[0], outline, &feature, 0.0).unwrap();
            assert_eq!(areas.len(), 2, "{mirror}");
            for area in &areas {
                let inside = total_area(&intersection(&area.region, &[own.clone()]));
                assert!((inside - area.region.area()).abs() < 1e-6, "{mirror}: {inside} of {}", area.region.area());
            }
        }
    }

    /// A plate 40 by 30 by 10 whose pocket steps down: from its top to 6
    /// over 10 to 30 by 8 to 22, and on to 3 over its left half, which
    /// shares three walls with it. Of caps alone, which is all the areas of
    /// upright walls need.
    fn stepped_pocket() -> Vec<crate::model::Triangle> {
        use crate::geom::fixtures::rect;
        use crate::model::fixtures::{cap, cap_down};
        let mut part = Vec::new();
        for [x0, y0, x1, y1] in [
            [0.0, 0.0, 40.0, 8.0],
            [0.0, 22.0, 40.0, 30.0],
            [0.0, 8.0, 10.0, 22.0],
            [30.0, 8.0, 40.0, 22.0],
        ] {
            part.extend(cap(&rect(x0, y0, x1, y1), 10.0));
        }
        part.extend(cap(&rect(20.0, 8.0, 30.0, 22.0), 6.0));
        part.extend(cap(&rect(10.0, 8.0, 20.0, 22.0), 3.0));
        part.extend(cap_down(&rect(0.0, 0.0, 40.0, 30.0), 0.0));
        part
    }

    /// A stepped pocket whose deeper half shares walls with the shallower,
    /// from `features()`, built and simulated. If this fails, the deeper
    /// half's tool goes down through material the shallower left on their
    /// shared walls, or below a floor.
    #[test]
    fn a_stepped_pocket_from_features_is_cut_safely() {
        let (mut p, found) = with_features(&stepped_pocket(), placing(0.0, [20.0, 20.0]), 10.0);
        let outline = found_id(&found, FeatureKind::Outline, 0.0);
        let (every, all_found) = with_every_shape(&stepped_pocket(), placing(0.0, [20.0, 20.0]), 10.0);
        let upper = area_of(&every, found_id(&all_found, FeatureKind::Area, 6.0));
        let lower = found_id(&all_found, FeatureKind::Area, 3.0);
        assert_eq!(all_found[(lower - 100) as usize].feature.top, Some(6.0));
        let lower = area_of(&every, lower);
        p.steps = vec![tied_pocket("p", vec![outline], &["t-six", "t-endmill"])];
        for pattern in [Pattern::Offset, Pattern::Raster] {
            if let Task::Pocket { pattern: p_, .. } = &mut p.steps[0].task {
                *p_ = pattern;
            }
            let preview = preview(&p, "p", Part::Pocket).unwrap();
            assert_eq!(preview.problems, [], "{pattern:?}");
            no_deeper_than(&preview, &[(upper.clone(), 4.0), (lower.clone(), 7.0)], 0.3);
            // The part lies from (20, 20): the upper half of the pocket from
            // x = 40, the lower one from 30.
            assert!((sampled(&preview, [45.0, 35.0]) + 4.0).abs() < 1e-4, "{pattern:?}");
            assert!((sampled(&preview, [35.0, 35.0]) + 7.0).abs() < 1e-4, "{pattern:?}");
            assert_eq!(tool_changes(&preview.built), [1, 2], "{pattern:?}");
        }
    }

    /// The raster pattern over several levels, each tool loaded once. If
    /// this fails, side-to-side passes cut below a floor or into material.
    #[test]
    fn the_raster_pattern_clears_several_levels() {
        let mut p = on_a_part(vec![tied_pocket("p", vec![10, 11, 12], &["t-six", "t-endmill"])]);
        tie_of(&mut p, "p").margin = 0.0;
        if let Task::Pocket { pattern, .. } = &mut p.steps[0].task {
            *pattern = Pattern::Raster;
        }
        let preview = preview(&p, "p", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        assert_eq!(tool_changes(&preview.built), [1, 2]);
        let floors = [
            (Region::new(area_of(&p, 13).outer.clone()), 2.0),
            (area_of(&p, 11), 5.0),
            (area_of(&p, 12), f64::INFINITY),
        ];
        assert!(no_deeper_than(&preview, &floors, 0.3) > 1000);
        assert!((sampled(&preview, [11.5, 9.5]) + 5.0).abs() < 1e-4);
    }

    /// End mills listed small before large over several levels: the
    /// larger finds nothing left and is not loaded, and the smallest, the
    /// one in the spindle, finishes every level without another change. If
    /// this fails, a tool is loaded for nothing, or changed again.
    #[test]
    fn end_mills_listed_small_before_large_load_the_small_one_alone() {
        let mut p = on_a_part(vec![tied_pocket("p", vec![10, 11, 12], &["t-endmill", "t-six"])]);
        tie_of(&mut p, "p").margin = 0.0;
        let preview = preview(&p, "p", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        assert_eq!(tool_changes(&preview.built), [1]);
        assert!(preview.built.warnings.iter().any(|w| w.starts_with("\"Ø6 end mill\" finds nothing left to cut in the pocket")));
    }

    /// Inside containment on a part turned 37 degrees and on one whose
    /// outline is concave: nothing outside the part is cut. If this fails,
    /// a tool kept off a clamp beside a turned or an L-shaped part runs
    /// past its edge.
    #[test]
    fn inside_containment_keeps_the_tool_in_a_turned_or_concave_part() {
        use crate::geom::fixtures::rect;
        use crate::model::fixtures::{cap, cap_down, rebate};
        // An L of a plate, its top at 10, with a rebate at 6 at the end of
        // its foot, open on three sides.
        let mut ell = Vec::new();
        for [x0, y0, x1, y1] in [[0.0, 0.0, 30.0, 10.0], [0.0, 10.0, 10.0, 30.0]] {
            ell.extend(cap(&rect(x0, y0, x1, y1), 10.0));
            ell.extend(cap_down(&rect(x0, y0, x1, y1), 0.0));
        }
        ell.extend(cap(&rect(30.0, 0.0, 40.0, 10.0), 6.0));
        ell.extend(cap_down(&rect(30.0, 0.0, 40.0, 10.0), 0.0));
        for (part, turn) in [(rebate(), 37.0), (ell.clone(), 0.0), (ell, 37.0)] {
            let (mut p, found) = with_features(&part, placing(turn, [20.0, 20.0]), 10.0);
            let id = found_id(&found, FeatureKind::Outline, 0.0);
            assert!(found[(id - 100) as usize].feature.areas.iter().any(|a| a.open && a.floor == 6.0));
            let outline = Region::new(area_of(&p, id).outer.clone());
            p.steps = vec![tied_pocket("p", vec![id], &["t-endmill"])];
            tie_of(&mut p, "p").margin = 0.0;
            let preview = preview(&p, "p", Part::Pocket).unwrap();
            assert_eq!(preview.problems, [], "{turn}");
            assert!(no_deeper_than(&preview, &[(outline, 4.0)], 0.3) > 1000, "{turn}");
            // Let past the edges, the cut runs out beyond the part.
            tie_of(&mut p, "p").margin = crate::project::FromModel::MARGIN;
            let past = build(&p, "p", Part::Pocket).unwrap();
            let part_box = Region::new(area_of(&p, found_id(&found, FeatureKind::Outline, 0.0)).outer.clone());
            assert!(cuts(&past).iter().any(|q| !part_box.contains([q[0], q[1]])), "{turn}");
        }
    }

    /// A V-bit in a contour tied to the model: down from the shape's top
    /// to its floor, inside it. If this fails, a V-bit goes below a floor
    /// or starts in material unsaid.
    #[test]
    fn a_v_bit_in_a_tied_contour_cuts_from_the_shapes_top_to_its_floor() {
        let mut p = on_a_part(vec![tied_contour("c", vec![11], false)]);
        p.tools[1].cutting = vec![CuttingSettings::new(Material::HARDWOOD, 12000, 500.0, 150.0, 0.2, 1.0)];
        if let Task::Contour { tool_id, .. } = &mut p.steps[0].task {
            *tool_id = Some("t-vbit".into());
        }
        let preview = preview(&p, "c", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        let ends = ends(&preview.built);
        let deepest = ends.iter().map(|q| q[2]).fold(0.0, f64::min);
        assert!((deepest + 5.0).abs() < 1e-6, "{deepest}");
        assert!(ends.iter().all(|q| q[2] <= -2.0 + 1e-6));
        let area = area_of(&p, 11);
        assert!(ends.iter().all(|q| area.contains([q[0], q[1]])));
        assert!(preview.built.before.iter().any(|b| b.starts_with("Make sure the material above the start is gone")));
    }

    /// What is left above the floors larger than where a shape starts: it
    /// starts at the surface, and the shapes round it have nothing to cut.
    /// If this fails, a shape starts above the stock, or is cut in material
    /// that was to be left.
    #[test]
    fn what_is_left_more_than_a_shape_starts_below_starts_it_at_the_surface() {
        let mut p = on_a_part(vec![tied_pocket("p", vec![11, 12], &["t-endmill"])]);
        tie_of(&mut p, "p").leave = 6.0;
        let preview = preview(&p, "p", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        let built = &preview.built;
        assert!(built.warnings.iter().any(|w| w.starts_with("Leaving 6 mm above the floor leaves nothing of shape 11")));
        let ends = ends(built);
        let highest = ends.iter().map(|q| q[2]).fold(f64::MIN, f64::max);
        assert!(highest <= 0.0 + 1e-9 && highest > -1.0, "{highest}");
        let hole = offset(&[area_of(&p, 12)], 0.01);
        assert!(ends.iter().all(|q| hole[0].contains([q[0], q[1]])));
        assert!(sampled(&preview, [15.0, 12.0]) <= -8.0);
    }

    /// Shapes of two parts at the same heights are one band, cut together.
    /// If this fails, the tool is changed between them, or one is cut to
    /// the other's heights.
    #[test]
    fn shapes_of_two_parts_at_the_same_heights_are_one_band() {
        let mut p = on_a_part(vec![tied_pocket("p", vec![11, 30], &["t-endmill"])]);
        let mut other = region_mut(&mut p, 11).clone();
        other.id = 30;
        other.layer = 2;
        other.outer = square_ring(55.0, 10.0, 65.0, 18.0);
        let f = other.feature.as_mut().unwrap();
        f.model = 2;
        f.key = "area@other".into();
        p.design.as_mut().unwrap().regions.push(other);
        let preview = preview(&p, "p", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        assert_eq!(tool_changes(&preview.built), [1]);
        assert!((sampled(&preview, [11.5, 9.5]) + 5.0).abs() < 1e-4);
        assert!((sampled(&preview, [60.0, 14.0]) + 5.0).abs() < 1e-4);
        assert_eq!(
            preview.built.before[0],
            "Run this after the material above 2 mm is gone over shapes 11 and 30, where they start."
        );
        no_deeper_than(&preview, &[(area_of(&p, 11), 5.0), (area_of(&p, 30), 5.0)], 0.3);
    }

    /// A contour tied to the model on an open area: inside it, kept to the
    /// stock and off the other part. If this fails, the tool runs off the
    /// stock or into the part beside.
    #[test]
    fn a_tied_contour_on_an_open_area_keeps_to_the_stock_and_off_the_other_part() {
        let p = on_a_part(vec![tied_contour("c", vec![10], false)]);
        let preview = preview(&p, "c", Part::Pocket).unwrap();
        assert_eq!(preview.problems, []);
        let other = area_of(&p, 20);
        let r = 3.175 / 2.0;
        for q in ends(&preview.built) {
            assert!(q[0] >= r - 1e-3 && q[1] >= r - 1e-3, "{q:?}");
            assert!(!other.contains([q[0], q[1]]), "{q:?}");
            assert!(q[2] >= -2.0 - 1e-6);
        }
        assert!(!preview.built.warnings.iter().any(|w| w.contains("outside the stock")));
    }

    /// Point 11: of three end mills, the smallest is the one whose radius
    /// is held against the run past the open edges; and a part whose size
    /// is the reader's box, not quite its triangles', is said of in the
    /// other words. If this fails, the warning names a tool that does not
    /// take the corners, or says "at the part's top" of what is not.
    #[test]
    fn the_smallest_of_three_end_mills_is_held_to_the_open_edges() {
        let mut p = on_a_part(vec![tied_pocket("p", vec![10], &["t-twelve", "t-six", "t-endmill"])]);
        p.tools.push(twelve());
        region_mut(&mut p, 10).feature.as_mut().unwrap().open = Some(1.0);
        let built = build(&p, "p", Part::Pocket).unwrap();
        let said: Vec<&String> = built.warnings.iter().filter(|w| w.contains("open edges")).collect();
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].starts_with("The radius of \"Ø3.175×22 1F Downcut\" is 1.58"), "{said:?}");
        assert!(said[0].contains("mm, and shape 10 runs only 1 mm past"), "{said:?}");
        // A part's height a hair off its shapes' top.
        let mut p = on_a_part(vec![tied_pocket("p", vec![11], &["t-endmill"])]);
        p.design.as_mut().unwrap().models[0].size[2] = 6.001;
        assert_eq!(
            build(&p, "p", Part::Pocket).unwrap().before,
            ["Run this after the material above 2 mm is gone over shape 11, where it starts."]
        );
    }

    /// A step tied to the model that is cut goes into a file for the stock
    /// with others. If this fails, the files of the stock refuse what the
    /// step's own file makes.
    #[test]
    fn a_tied_pocket_goes_into_one_file_with_others() {
        let mut p = on_a_part(vec![
            tied_pocket("top", vec![10], &["t-six"]),
            tied_pocket("bore", vec![11, 12], &["t-endmill"]),
        ]);
        tie_of(&mut p, "top").margin = 0.0;
        let ids = vec!["top".to_string(), "bore".to_string()];
        let joined = preview_combined(&p, &ids).unwrap();
        assert_eq!(joined.problems, []);
        assert!(joined.built.stats.lines > 0);
    }

    #[test]
    fn an_inlay_holding_a_models_shape_is_not_built() {
        let mut p = crate::project::tests::sample_with_model_shapes();
        p.steps[0].region_ids.push(11);
        for part in [Part::Pocket, Part::Plug] {
            let said = build(&p, "j1", part).unwrap_err();
            assert_eq!(
                said,
                ["Shape 11 is the part's: an inlay is for drawn shapes. Draw it over the part, as on any stock."]
            );
        }
        // An operation that is not tied, on a part that does not fit.
        let mut p = crate::project::tests::sample_with_model_shapes();
        p.base.thickness = 5.0;
        p.steps[2].from_model = None;
        let said = build(&p, "m-pocket", Part::Pocket).unwrap_err();
        assert!(
            said[0].ends_with("So shapes 10, 11 and 12 are not cut."),
            "{said:?}"
        );
    }

    #[test]
    fn a_drawn_step_beside_a_models_shapes_is_built_as_before() {
        let mut with = crate::project::tests::sample_with_model_shapes();
        // A pocket on a drawn shape, beside the inlays.
        let mut drawn = with.steps[2].clone();
        drawn.id = "d-pocket".into();
        drawn.from_model = None;
        drawn.region_ids = vec![0];
        with.steps.push(drawn);
        let mut without = with.clone();
        let design = without.design.as_mut().unwrap();
        design.regions.retain(|r| r.feature.is_none());
        design.layers.clear();
        design.models.clear();
        without.steps.retain(|s| s.from_model.is_none());
        let files = |p: &Project, id: &str, part: Part| {
            build(p, id, part).map(|b| (b.gcode, b.warnings, b.notes, b.before))
        };
        assert!(files(&with, "d-pocket", Part::Pocket).is_ok());
        for (id, part) in [
            ("d-pocket", Part::Pocket),
            ("j1", Part::Pocket),
            ("j1", Part::Plug),
            ("j2", Part::Pocket),
            ("j2", Part::Plug),
        ] {
            assert_eq!(files(&with, id, part), files(&without, id, part), "{id}");
        }
    }

    // A contour never bites into the outline it runs round.

    /// The tester's ring: a vertex on a straight side, 4 mm from a corner,
    /// first, and a hole.
    fn bitten_ring() -> (Vec<Point>, Vec<Point>) {
        let outer = vec![
            [33.194542, 72.339036],
            [29.999999977, 69.931775],
            [60.090751, 30.000000030],
            [108.008881, 66.108901],
            [77.918131, 106.040677],
        ];
        let mut hole = vec![[48.4027, 68.7736], [73.9590, 88.0316], [89.6062, 67.2671], [64.0499, 48.0090]];
        hole.reverse();
        (outer, hole)
    }

    /// A drawn region cut by a pocket (`side` None) or a contour on its
    /// side, with a tool and numbers of its own.
    struct BiteCase {
        name: &'static str,
        outer: Vec<Point>,
        holes: Vec<Vec<Point>>,
        side: Option<Side>,
        tabs: bool,
        /// None: right through.
        depth: Option<f64>,
        thickness: f64,
        /// Diameter, feed, plunge, stepover and stepdown.
        tool: (f64, f64, f64, f64, f64),
        finish: f64,
        ramp: f64,
    }

    impl BiteCase {
        /// A contour round `outer` and `holes`, right through 14 mm, with
        /// the 3.175 mm end mill and the usual numbers.
        fn contour(outer: Vec<Point>, holes: Vec<Vec<Point>>, side: Side, tabs: bool) -> BiteCase {
            BiteCase {
                name: "ring",
                outer,
                holes,
                side: Some(side),
                tabs,
                depth: None,
                thickness: 14.0,
                tool: (3.175, 600.0, 90.0, 1.27, 0.62),
                finish: Setup::default().finish_allowance,
                ramp: Setup::default().ramp_angle,
            }
        }

        /// The same shape cleared by a pocket 2 mm deep.
        fn pocket(self) -> BiteCase {
            BiteCase {
                side: None,
                depth: Some(2.0),
                ..self
            }
        }

        /// How much nearer the shape's outline than the tool's radius a
        /// cutting move of its file ends, on the side the tool is to keep
        /// to, or how far on the other side; 0 when none does.
        fn bite(&self) -> f64 {
            let region = Region::with_holes(self.outer.clone(), self.holes.clone());
            let shape = union(std::slice::from_ref(&region));
            let mut p = project();
            p.base.thickness = self.thickness;
            p.setup.finish_allowance = self.finish;
            p.setup.ramp_angle = self.ramp;
            let (diameter, feed, plunge, stepover, stepdown) = self.tool;
            p.tools[0] = Tool {
                id: "t-bite".into(),
                flute_length: Some(30.0),
                cutting: vec![CuttingSettings::new(Material::HARDWOOD, 12000, feed, plunge, stepover, stepdown)],
                ..Tool::new("bite", ToolKind::FlatEnd, diameter)
            };
            let design = p.design.as_mut().unwrap();
            design.width = 240.0;
            design.height = 160.0;
            design.regions.truncate(1);
            design.regions[0].outer = self.outer.clone();
            design.regions[0].holes = self.holes.clone();
            p.steps[0].region_ids = vec![0];
            p.steps[0].task = match self.side {
                Some(side) => Task::Contour {
                    tabs_at: Vec::new(),
                    tabs_free: Vec::new(),
                    tabs_by: Default::default(),
                    side,
                    depth: self.depth,
                    start_depth: 0.0,
                    tabs: self.tabs,
                    tool_id: Some("t-bite".into()),
                },
                None => Task::Pocket {
                    depth: self.depth.unwrap_or(2.0),
                    start_depth: 0.0,
                    pattern: Pattern::Offset,
                    direction: PassDirection::Longer,
                    clearing_tool_ids: vec!["t-bite".into()],
                    rest: false,
                },
            };
            let built = build(&p, "j", Part::Pocket).unwrap_or_else(|e| panic!("{}: {e:?}", self.name));
            let radius = diameter / 2.0;
            let inside = self.side != Some(Side::Outside);
            built
                .interpreted
                .segments
                .iter()
                .filter(|s| !s.rapid && s.to[2] < 0.0)
                .map(|s| {
                    let q = [s.to[0], s.to[1]];
                    let near = shape
                        .iter()
                        .map(|r| r.distance_to_boundary(q))
                        .fold(f64::INFINITY, f64::min);
                    let on_its_side = shape.iter().any(|r| r.contains(q)) == inside;
                    if on_its_side {
                        radius - near
                    } else {
                        radius + near
                    }
                })
                .fold(0.0, f64::max)
        }
    }

    /// The tester's cases that bit: rings with spikes of no width whose
    /// tips are two points a hair apart, islands among them, and a hole too
    /// narrow for the tool that the offset left as a ring of no area.
    fn bite_cases() -> Vec<BiteCase> {
        vec![
            BiteCase {
                name: "b9_island_offset",
                outer: vec![
                    [60.0, 55.0], [105.0, 55.0], [105.0, 95.0],
                    [60.0, 95.0],
                ],
                holes: vec![vec![
                    [79.03283529095438, 75.0496464597136], [78.55036338078524, 76.11613099813626], [78.5127434216962, 77.28606824152797],
                    [78.84366183679933, 78.16375168232038], [78.92570271143283, 78.38134585008986], [79.4876012345033, 78.96596171263737],
                    [79.72637194161798, 79.23521773663464], [80.4582960542606, 79.56633629672913], [80.79285648004064, 79.71768964680379],
                    [81.96279372343234, 79.75530960589282], [82.16156933258185, 79.68036400878604], [82.71561131535937, 79.47147013393318],
                    [83.05807133199423, 79.3423503161562], [83.91194321853901, 78.54168108597104], [84.39441512870818, 77.47519654754839],
                    [84.42089961320595, 76.71378952809903], [84.41155785546025, 76.94207756054831], [84.41318969937272, 76.95355893655301],
                    [84.4320350877972, 76.30525930415668], [84.27162113994781, 75.87979895117003], [84.14144675013611, 75.53451358447148],
                    [84.01907579806057, 75.20998169559479], [83.8024207714702, 74.97600652446826], [83.21840656787542, 74.35610980905001],
                    [82.15192202945278, 73.87363789888086], [82.02152483472348, 73.87144594090933], [81.31463961044298, 73.85671980251291],
                    [81.46453111265704, 73.86153964410094], [80.98198478606105, 73.83601793979182], [80.60264664774216, 73.97904214383436],
                    [79.88670717749916, 74.24897722952846], [79.35678445454296, 74.74586806281786],
                ]],
                side: None,
                tabs: false,
                depth: Some(2.0),
                thickness: 12.0,
                tool: (2.0, 600.0, 60.0, 0.5, 1.0),
                finish: 0.1,
                ramp: 15.0,
            },
            BiteCase {
                name: "b5_2799",
                outer: vec![
                    [102.60199353351297, 70.77292433542962], [102.57095517859179, 70.85401318141083], [102.33213174701903, 71.50617373222009],
                    [102.04103957272841, 72.23894294998496], [101.88312499903778, 72.52632876963607], [101.90822820364988, 72.4631772871622],
                    [101.72152767393496, 72.83311395504545], [101.29353082335963, 73.61920038755221], [100.37225736735694, 74.89008006069498],
                    [100.00046301839154, 75.28125515154628], [99.2929824489778, 76.02983686585137], [98.35251005444886, 76.79050718148866],
                    [98.07417276130721, 77.01896924808486], [96.73668247601907, 77.84055287809612], [95.30339642271709, 78.48053023218968],
                    [93.79883852315517, 78.92795112040172], [93.6934523557603, 78.9437455478276], [92.24875218013712, 79.17516004728644],
                    [90.67965980075708, 79.2179271995656], [89.11840899066082, 79.05552081940635], [87.59171318406963, 78.69071972500083],
                    [86.1256945695143, 78.12976576421624], [85.77033082874205, 77.93731072053696], [84.74543713194704, 77.38225701484748],
                    [84.59894422694782, 77.27605048367704], [83.47455745880428, 76.4609835588448], [82.8989188581819, 75.91313716645588],
                    [82.33480065364789, 75.38170864046565], [81.396253983731, 74.22523070670042], [81.3456682714144, 74.16289895279506],
                    [80.52408464140314, 72.82540866750692], [79.88410728730958, 71.39212261420494], [79.88420728730958, 71.39512261420494],
                    [79.43668639909754, 69.88756471464302], [79.1894774722128, 68.33747837162497], [79.14671031993366, 66.76838599224492],
                    [79.30911670009289, 65.20713518214868], [79.31411670009288, 65.21013518214868], [79.67391779449844, 63.68043937555748],
                    [80.234871755283, 62.21442076100215], [80.64297155494434, 61.46507376804423], [80.98238050465177, 60.83416332343489],
                    [81.62132714061416, 59.96978637252664], [81.90365396065445, 59.563283650292135], [82.98292887903361, 58.42352684513574],
                    [84.2017385667042, 57.434394462902254], [85.53922885199233, 56.612810832890986], [86.97251490529432, 55.97283347879744],
                    [88.47707280485623, 55.52541259058539], [88.47717280485624, 55.52841259058539], [90.0271591478743, 55.278203663700666],
                    [91.59625152725432, 55.23543651142151], [91.90439972740778, 55.27754504666108], [93.15750233735058, 55.39784289158075],
                    [94.68419814394177, 55.76264398598628], [94.68919814394177, 55.76564398598628], [96.15021675849711, 56.32359794677086],
                    [97.53047419606435, 57.07110669613961], [98.80135386920712, 57.9923801521423], [99.94111067436351, 59.07165507052146],
                    [100.81155196382936, 60.14422937094514], [100.53169014052853, 59.79936754625288], [100.93024305659698, 60.290464758192044],
                    [101.75182668660827, 61.627955043480185], [102.39180404070181, 63.061241096782176], [102.4278482503605, 63.182448223682634],
                    [102.66013168262478, 63.967064135235084], [102.83922492891386, 64.56579899634409], [102.88473022567352, 64.85748269503706],
                    [103.08643385579859, 66.11588533936215], [103.0968267493974, 66.49755926495035], [103.11496422886867, 66.79561355133556],
                    [103.1130014832868, 67.09099722683992], [103.12920100807774, 67.68497771874218], [102.96679462791852, 69.24622852883843],
                ],
                holes: vec![vec![
                    [96.13430789070239, 67.41763846518049], [96.05233097254872, 66.53583931964417], [96.02259176180601, 66.21594426610382],
                    [96.02836040643462, 66.27799570715533], [96.0134845243841, 66.11798066418127], [95.62547456842093, 65.06965817779718],
                    [95.68858209698985, 65.23730491637633], [95.56040192342343, 64.89387901715465], [95.27748292929289, 64.47716424903216],
                    [94.80593691832146, 63.828754028421855], [93.80150505236348, 62.99519220576274], [92.6155566973124, 62.449999409865526],
                    [91.98329310844375, 62.34204242173908], [91.32891227369264, 62.23032962879687], [91.33391227369263, 62.23042962879688],
                    [90.02925447269342, 62.35115299511514], [88.8051528256668, 62.80423559607582], [87.74002783693399, 63.5587006011778],
                    [86.90646601427488, 64.56313246713577], [86.36127321837768, 65.74908082218685], [86.14160343730902, 67.03572524580662],
                    [86.18648824738493, 67.41050601644194], [86.18456944155824, 67.49789663120866], [86.17371856498856, 67.27314668067409],
                    [86.2624268036273, 68.33538304680583], [86.4986082587319, 68.97924054964646], [86.63405356322247, 69.33941393992568],
                    [86.71550940458798, 69.55948469383246], [87.46997440968994, 70.62460968256525], [88.47440627564792, 71.45817150522436],
                    [89.660354630699, 72.00336430112158], [90.94699905431877, 72.22303408219022], [91.81585193865243, 72.143265031969],
                    [91.36023094976724, 72.19466088316213], [92.24665685531798, 72.10221071587196], [93.47075850234461, 71.64912811491128],
                    [93.71844009516516, 71.47613755296246], [94.53588349107741, 70.89466310980931], [94.77545864782076, 70.60284618758833],
                    [95.30041541750508, 69.97341142988415], [95.36944531373652, 69.89023124385133], [95.80549694081076, 68.9416957647737],
                    [95.91463810963373, 68.70428288880025],
                ]],
                side: Some(Side::Outside),
                tabs: true,
                depth: Some(3.0),
                thickness: 18.0,
                tool: (3.175, 1200.0, 60.0, 2.0, 0.3),
                finish: 0.0,
                ramp: 2.0,
            },
            BiteCase {
                name: "b5_0895",
                outer: vec![
                    [85.2471601736066, 77.09834245572708], [84.60873649235441, 76.71437312091767], [84.56383455259994, 76.67569830883043],
                    [83.90202627287147, 76.28933398022407], [82.67399697490904, 75.31167147828974], [82.67499697490905, 75.31177147828974],
                    [81.58408420148155, 74.18208302639134], [81.4292985243388, 73.97271801710234], [80.6509366623232, 72.91989619612202],
                    [79.8905207705464, 71.54670735409195], [79.31584745288657, 70.08601214210813], [79.2088055819513, 69.64763871158874],
                    [78.93674952913838, 68.56280346022886], [78.88736561179421, 68.03907482774248], [78.78550072832545, 67.21259266273314],
                    [78.759713469883, 67.00314383131429], [78.78776841117794, 65.43371946403451], [79.02043432519932, 63.88138364444032],
                    [79.45373023365111, 62.37269726879376], [79.55814379205904, 62.132838556257354], [80.08024232340733, 60.933474379269036],
                    [80.88925079891033, 59.588340478533894], [81.86691330084467, 58.36031118057147], [82.99650175274304, 57.27039840714398],
                    [84.25868858301237, 56.33725086798564], [85.63187742504245, 55.576834976208836], [85.81144023347869, 55.49544448153737],
                    [85.75978432690798, 55.52652401038057], [87.09257263702627, 55.002161658549], [88.2558087520129, 54.7147151313423],
                    [88.61578131890555, 54.623063734800816], [90.17544094782012, 54.44602767554542], [90.84614304067581, 54.45601678872938],
                    [91.28778288909349, 54.46591183722466], [91.74486531509989, 54.47408261684036], [93.29720113469408, 54.70674853086175],
                    [94.80588751034064, 55.14004443931354], [95.82231002736411, 55.571599724267024], [95.98742802896156, 55.65438410472652],
                    [95.07572512238686, 55.2575081952393], [96.24511039986537, 55.76655652906976], [97.5902443006005, 56.57556500457275],
                    [98.81827359856293, 57.553227506507106], [99.90818637199044, 58.68281595840548], [99.91318637199043, 58.68281595840548],
                    [100.84133391114877, 59.94500278867481], [101.60174980292557, 61.31819163070488], [102.17642312058541, 62.778886842688685],
                    [102.55552104433359, 64.30209552456797], [102.55562104433359, 64.30509552456797], [102.73255710358899, 65.86175515348255],
                    [102.7118307996216, 66.90930738244856], [102.70450216229405, 67.43117952076233], [102.70460216229405, 67.43117952076233],
                    [102.47183624827265, 68.98351534035652], [102.03854033982087, 70.49220171600308], [101.41202825006465, 71.93142460552781],
                    [100.60301977456166, 73.27655850626294], [99.62535727262731, 74.50458780422535], [98.49576882072893, 75.59450057765285],
                    [97.68563783099478, 76.19592587497384], [97.81945786978602, 76.09450413056865], [97.23358199045958, 76.52764811681119],
                    [96.2247108498787, 77.07488887062223], [96.91506734543398, 76.70401708637844], [95.86039314842952, 77.28806400858798],
                    [95.58136458696637, 77.39676607917308], [94.51938529683461, 77.8135001670584], [95.50417811452911, 77.42605852207383],
                    [94.3996979364457, 77.86273732624784], [93.83210303973989, 78.00399069007109], [92.87648925456642, 78.24183524999603],
                    [92.87748925456643, 78.24183524999603], [91.31682962565186, 78.4188713092514], [91.14983774069749, 78.41587617015573],
                    [90.5588778758062, 78.40432204684419], [90.45256873179811, 78.41342342797493], [89.74740525837208, 78.39081636795648],
                    [88.78541480147929, 78.24562093975766], [88.19506943877789, 78.1581504539351], [86.68638306313133, 77.7248545454833],
                ],
                holes: vec![vec![
                    [89.6831911834201, 71.31815822637203], [90.9839245946176, 71.42679191608717], [92.26845305744837, 71.195069423169],
                    [93.29923524845286, 70.70724020667087], [92.62398496525425, 71.03862670386958], [92.60334890478347, 71.03950533994151],
                    [93.44923807995416, 70.63878225257041], [93.96387411312513, 70.2034822718836], [94.4458111141907, 69.79584045565964],
                    [95.1902573547896, 68.72368912286899], [95.6318440207096, 67.49539359571429], [95.74047771042473, 66.19466018451679],
                    [95.644273282387, 65.65009565683496], [95.50875521750659, 64.91013172168604], [95.15367878165326, 64.15174741328865],
                    [94.95246804690798, 63.72934669918024], [94.1095262499972, 62.73277366494371], [94.1145262499972, 62.73277366494371],
                    [93.03737491720656, 61.98832742434481], [93.04237491720656, 61.98832742434481], [91.80907939005186, 61.546740758424804],
                    [90.50834597885436, 61.43810706870967], [90.50844597885437, 61.44110706870967], [89.2238175160236, 61.66982956162783],
                    [88.42508917255509, 62.05717775860648], [88.2269540251198, 62.150522472895794], [88.46209628590155, 62.02867785932308],
                    [88.04303249351781, 62.22611673222642], [87.17554948518801, 62.95986896182718], [87.04645945928127, 63.06905852913718],
                    [86.30201321868239, 64.14120986192785], [85.86042655276238, 65.36950538908253], [85.75179286304724, 66.67023880028003],
                    [85.8263806283204, 67.08370797310718], [85.95504202533203, 67.78566271490288], [85.95713807420303, 67.80854766755424],
                    [85.98351535596538, 67.9547672631108], [86.53980252656399, 69.13555228561658], [87.38274432347477, 70.13212531985313],
                    [88.4548956562654, 70.87657156045202], [88.76978527110981, 71.00040468612197], [89.59173836071294, 71.2831545404006],
                ]],
                side: Some(Side::Outside),
                tabs: false,
                depth: Some(3.0),
                thickness: 18.0,
                tool: (1.5, 800.0, 200.0, 1.35, 1.0),
                finish: 0.2,
                ramp: 15.0,
            },
            BiteCase {
                name: "b5_2151",
                outer: vec![
                    [85.66288906671565, 74.990555592726], [84.6382683359983, 76.17968648649963], [83.46720065005603, 77.22490435818209],
                    [82.16972330167657, 78.10832524019972], [80.7680364880194, 78.8148335563307], [80.11327660084683, 79.03289372358957],
                    [79.94528919228637, 79.10003133006015], [79.28612345908722, 79.33234075340489], [77.74934015766893, 79.65199213980026],
                    [76.18398137212861, 79.76831839167147], [74.61683082528637, 79.67932913459728], [73.3631287282639, 79.44028849129057],
                    [74.28255740979635, 79.62604397464537], [73.07470289749483, 79.38654699943872], [71.99462106769008, 79.02933646004156],
                    [71.58398382515719, 78.89498156970288], [70.17018022490653, 78.21304366618023], [69.28622396249253, 77.63349654527636],
                    [69.44746321698305, 77.73681810688036], [68.85748266832356, 77.35240143546893], [67.66835177454992, 76.3277807047516],
                    [66.68053179788753, 75.21801839028456], [67.04223536756443, 75.62477476994326], [66.62313390286747, 75.15671301880931],
                    [65.73971302084982, 73.85923567042988], [65.03320470471886, 72.45754885677269], [64.51569750764466, 70.9756358278405],
                    [64.1960461212493, 69.4388525264222], [64.16385486001822, 69.00553184836474], [64.07971986937808, 67.8734937408819],
                    [64.13991838653992, 66.81336421299285], [64.16870912645227, 66.30634319403964], [64.16970912645228, 66.30644319403964],
                    [64.46149126161085, 64.76421526624813], [64.95305669134667, 63.273496193910475], [65.01365041558044, 63.1478724017268],
                    [65.63499459486934, 61.85969259365982], [65.79361865077789, 61.617750700529214], [66.49563682558062, 60.54699503707684],
                    [67.31309539492553, 59.61360723854653], [67.52025755629796, 59.35786414330321], [68.69132524224024, 58.31264627162075],
                    [69.98880259061968, 57.429225389603104], [69.99380259061968, 57.432225389603104], [71.39048940427686, 56.72271707347213],
                    [72.13668298303159, 56.46319383236012], [72.6914829875106, 56.26627133092997], [71.48945267697526, 56.689216773659204],
                    [72.87240243320905, 56.20520987639794], [72.87340243320905, 56.20530987639794], [74.40918573462733, 55.885558490002566],
                    [75.97454452016765, 55.769232238131366], [77.13116546516011, 55.83591154595115], [76.07311422149893, 55.775831042320185],
                    [77.5416950670099, 55.85822149520555], [78.65523647948665, 56.079812568935125], [78.91011024756038, 56.118023234817876],
                    [78.78717688990065, 56.09469378624331], [79.08382299480144, 56.15100363036414], [80.57454206713908, 56.64256906009996],
                    [81.98834566738974, 57.32450696362262], [82.18745201328498, 57.45504680413707], [82.7107238682049, 57.79572733945228],
                    [83.30104322397271, 58.1851491943339], [84.49017411774635, 59.20976992505124], [85.53539198942879, 60.38083761099351],
                    [86.41881287144645, 61.678314959372955], [87.12532118757741, 63.08000177303014], [87.64282838465161, 64.56191480196233],
                    [87.6478283846516, 64.56191480196233], [87.96247977104697, 66.09869810338063], [88.06340469513155, 67.45680699156777],
                    [87.97816036913144, 66.30984097379891], [88.07880602291819, 67.66405688892094], [87.989816765844, 69.23120743576318],
                    [87.990816765844, 69.23120743576318], [87.69703463068544, 70.77333536355472], [87.2054692009496, 72.26405443589236],
                    [86.52353129742693, 73.67785803614302], [86.28442252712529, 74.04255951990953], [86.1398113907192, 74.2631281588178],
                    [85.95787796978509, 74.536975058851],
                ],
                holes: vec![vec![
                    [80.71518221898208, 69.64180828198097], [81.04199370435475, 68.37812203192716], [81.03060328985599, 67.0729098101011],
                    [80.68178721341033, 65.81511967245505], [80.01931671418174, 64.69046793827313], [79.08833806190837, 63.77559776466495],
                    [77.95229591322769, 63.13285604206747], [76.68860966317388, 62.8060445566948], [75.38339744134781, 62.81743497119356],
                    [74.12560730370177, 63.166251047639214], [73.00095556951985, 63.82872154686781], [72.08608539591167, 64.75970019914118],
                    [71.44334367331419, 65.89574234782187], [71.11653218794152, 67.15942859787567], [71.12792260244028, 68.46464081970174],
                    [71.47673867888594, 69.72243095734778], [72.13920917811453, 70.8470826915297], [73.0701878303879, 71.76195286513789],
                    [74.20622997906858, 72.40469458773536], [75.46991622912239, 72.73150607310804], [76.77512845094846, 72.72011565860927],
                    [78.0329185885945, 72.37129958216362], [79.15757032277642, 71.70882908293503], [80.0724404963846, 70.77785043066166],
                ]],
                side: None,
                tabs: false,
                depth: Some(2.0),
                thickness: 12.0,
                tool: (2.0, 600.0, 200.0, 0.5, 0.3),
                finish: 0.1,
                ramp: 5.0,
            },
            BiteCase {
                name: "b5_2382",
                outer: vec![
                    [89.89389937712718, 85.14349859615822], [89.66785078453309, 85.411566569135], [89.13989334696439, 86.04808337653287],
                    [88.38976125886262, 86.78683228060183], [88.84666389454213, 86.33406151115526], [88.30085324856968, 86.87440681907403],
                    [87.77382643442107, 87.31308991893083], [87.98971418237059, 87.12578794475066], [88.11367140990957, 87.02564590434666],
                    [87.38485949675655, 87.61451097731572], [86.87920022613449, 87.94443173668752], [87.31040680597314, 87.66583374802578],
                    [86.48860173324073, 88.20351026473881], [86.4007336120881, 88.26126824363195], [85.43246510965011, 88.78064425153396],
                    [86.13727533359211, 88.38822050155974], [86.04566594752183, 88.45887724907706], [85.35795326481164, 88.80844999199464],
                    [85.36295326481164, 88.80844999199464], [84.2665609997131, 89.25078656304706], [83.72805668860471, 89.40966005474846],
                    [83.13706752092115, 89.58401801380421], [83.13806752092115, 89.58401801380421], [81.98035046808046, 89.80493514323248],
                    [81.04071020803372, 89.8892383016885], [81.34181994797488, 89.86089729068654], [80.80754965873574, 89.91141039860989],
                    [79.62995980579915, 89.90241836502183], [78.45892174329052, 89.77804564066733], [77.30571320790636, 89.53949000287095],
                    [76.28515868954308, 89.22137840083765], [76.53310426334848, 89.29866419231774], [76.18144022825034, 89.18904887283244],
                    [75.09693016770665, 88.7300971902047], [74.80851744013017, 88.58447993972491], [74.8332579390582, 88.58655083135122],
                    [74.39235867003804, 88.33516466469622], [74.06262745101186, 88.16705491057994], [73.08849297873509, 87.50534443890116],
                    [72.65481789858772, 87.14385966416614], [72.18390819836044, 86.75133840873835], [71.72656863490478, 86.28696064506077],
                    [71.35758475581927, 85.91229831034366], [70.6174805975776, 84.99630455853054], [70.59155432668865, 84.93864620963295],
                    [69.97072333126135, 84.0121786738621], [69.42354158289868, 82.96939832658563], [68.98120501184626, 81.87800606148708],
                    [68.6479735610891, 80.74851258269513], [68.42705643166083, 79.59179552985444], [68.32058117628343, 78.41899472050972],
                    [68.32957320987148, 77.24140486757312], [68.453945934226, 76.0703668050645], [68.69250157202238, 74.91715826968036],
                    [69.04294270206088, 73.79288529002432], [69.23056695909615, 73.34439441284529], [69.4601497959056, 72.80188655053085],
                    [69.23626481740585, 73.33862798424505], [69.50189438468861, 72.70837522948065], [70.06493666431336, 71.67407251278584],
                    [70.06593666431337, 71.67707251278584], [70.72664713599215, 70.69993804050907], [71.48065316615495, 69.79535326013442],
                    [72.31969326454966, 68.96902981759327], [73.23568701636279, 68.22892565935157], [73.4387884412139, 68.09305628250411],
                    [74.21981290103122, 67.58216839303533], [74.38502782524495, 67.49547459282805], [74.45500372428829, 67.45649727295847],
                    [75.2625932483077, 67.03498664467266], [75.2635932483077, 67.03498664467266], [76.35398551340622, 66.59265007362022],
                    [77.3019669471645, 66.31296963774912], [76.92804366673542, 66.42537245189617], [77.48347899219819, 66.25941862286308],
                    [78.64019604503888, 66.03850149343481], [79.8129968543836, 65.9320262380574], [80.50047615881203, 65.93827583435107],
                    [80.44776770759293, 65.92687303383212], [80.99058670732019, 65.94101827164546], [81.41446290046603, 65.98402574524965],
                    [82.16162476982882, 66.06539099599996], [82.61194313555316, 66.15854499343462], [83.31483330521296, 66.30394663379636],
                    [83.31493330521296, 66.30694663379636], [84.439106284869, 66.65438776383485], [85.52361634541266, 67.11333944646259],
                    [86.55791906210749, 67.67638172608737], [86.88566530440978, 67.8990254195394], [87.16066347505614, 68.08581420296278],
                    [87.1022554933699, 68.04615089366703], [87.53205353438425, 68.33809219776613], [88.43663831475888, 69.09209822792893],
                    [89.26296175730006, 69.93113832632363], [90.00306591554174, 70.84713207813675], [90.5752127144539, 71.71408673867822],
                    [90.64982318185798, 71.8312579628052], [91.19700493022066, 72.87403831008166], [91.28752871484458, 73.0973907634204],
                    [91.63934150127307, 73.96543057518019], [91.77349003335688, 74.45546875628746], [91.8470933552573, 74.70494842549351],
                    [91.89008166255202, 74.80825056720066], [91.97257295203023, 75.09492405397216], [92.1934900814585, 76.25164110681285],
                    [92.29996533683591, 77.42444191615758], [92.29097330324785, 78.60203176909417], [92.16660057889334, 79.7730698316028],
                    [91.96699959322764, 80.74783953671859], [91.92804494109696, 80.92627836698693], [91.57760381105845, 82.05055134664298],
                    [91.11865212843072, 83.13506140718664], [91.012662491897, 83.32976324926034], [90.55560984880596, 84.16936412388146],
                    [90.55570984880596, 84.17236412388147],
                ],
                holes: vec![],
                side: Some(Side::Inside),
                tabs: true,
                depth: Some(3.0),
                thickness: 18.0,
                tool: (2.0, 1200.0, 90.0, 1.8, 1.0),
                finish: 0.1,
                ramp: 2.0,
            },
            BiteCase {
                name: "b5_2436",
                outer: vec![
                    [78.90971067856981, 87.81531342767273], [65.69569336817369, 66.59292556672382], [65.70069336817369, 66.59302556672382],
                    [86.9180812291226, 53.378908256327705], [100.13209853951872, 74.60129611727662], [97.00614181277584, 76.54765797671361],
                ],
                holes: vec![vec![
                    [79.03283529095438, 75.0496464597136], [78.55036338078524, 76.11613099813626], [78.5127434216962, 77.28606824152797],
                    [78.84366183679933, 78.16375168232038], [78.92570271143283, 78.38134585008986], [79.4876012345033, 78.96596171263737],
                    [79.72637194161798, 79.23521773663464], [80.4582960542606, 79.56633629672913], [80.79285648004064, 79.71768964680379],
                    [81.96279372343234, 79.75530960589282], [82.16156933258185, 79.68036400878604], [82.71561131535937, 79.47147013393318],
                    [83.05807133199423, 79.3423503161562], [83.91194321853901, 78.54168108597104], [84.39441512870818, 77.47519654754839],
                    [84.42089961320595, 76.71378952809903], [84.41155785546025, 76.94207756054831], [84.41318969937272, 76.95355893655301],
                    [84.4320350877972, 76.30525930415668], [84.27162113994781, 75.87979895117003], [84.14144675013611, 75.53451358447148],
                    [84.01907579806057, 75.20998169559479], [83.8024207714702, 74.97600652446826], [83.21840656787542, 74.35610980905001],
                    [82.15192202945278, 73.87363789888086], [82.02152483472348, 73.87144594090933], [81.31463961044298, 73.85671980251291],
                    [81.46453111265704, 73.86153964410094], [80.98198478606105, 73.83601793979182], [80.60264664774216, 73.97904214383436],
                    [79.88670717749916, 74.24897722952846], [79.35678445454296, 74.74586806281786],
                ], vec![
                    [88.48777127350712, 65.35956237722445], [86.49331316446491, 62.15636061289744], [86.51594613427783, 62.192691401070164],
                    [85.31640711901206, 60.26618929059671], [80.73201583892497, 63.122994383875636], [80.22303403238432, 63.43755344509177],
                    [83.39439818687939, 68.53092653171952],
                ]],
                side: Some(Side::Inside),
                tabs: false,
                depth: Some(3.0),
                thickness: 12.0,
                tool: (2.0, 600.0, 60.0, 0.5, 1.0),
                finish: 0.1,
                ramp: 15.0,
            },
        ]
    }

    /// No cutting move of a contour or a pocket ends nearer the shape than
    /// the tool's radius, less what the file's arcs and its places rounded
    /// to a thousandth take: on the tester's ring, whose first vertex lies
    /// on a straight side; on rings like it, with a vertex on a side at
    /// several distances from a corner, on each side, cut outside and
    /// inside, with tabs and without, and cleared round as islands in a
    /// pocket; and on the tester's cases of islands and rings drawn with
    /// points a hair apart. If this fails, the tool bites into the wall at
    /// every depth, which the simulation does not flag.
    #[test]
    fn a_contour_never_comes_nearer_the_outline_than_the_tools_radius() {
        let slack = ARC_FIT_TOLERANCE + 2.0 * THIN_TOLERANCE + 0.002;
        let (outer, hole) = bitten_ring();
        for side in [Side::Outside, Side::Inside] {
            for tabs in [false, true] {
                let bite = BiteCase::contour(outer.clone(), vec![hole.clone()], side, tabs).bite();
                assert!(bite < slack, "{side:?} {tabs}: {bite}");
            }
        }
        let bite = BiteCase::contour(outer.clone(), vec![hole.clone()], Side::Inside, false)
            .pocket()
            .bite();
        assert!(bite < slack, "pocket: {bite}");
        // A turned rectangle, as a part turned off the square gives, with a
        // vertex added on each side in turn, at several distances from the
        // corner it follows, first in the ring or not; and the same as an
        // island in a pocket.
        let (c, s) = (37f64.to_radians().cos(), 37f64.to_radians().sin());
        let at = |x: f64, y: f64| [60.0 + x * c - y * s, 50.0 + x * s + y * c];
        let corners = [at(-25.0, -15.0), at(25.0, -15.0), at(25.0, 15.0), at(-25.0, 15.0)];
        let frame = vec![[10.0, 0.0], [110.0, 0.0], [110.0, 100.0], [10.0, 100.0]];
        for k in 0..4 {
            for along in [0.5, 2.0, 4.0, 12.5] {
                let (a, b) = (corners[k], corners[(k + 1) % 4]);
                let length = distance(a, b);
                let t = along / length;
                let extra = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                let mut ring = corners.to_vec();
                ring.insert(k + 1, extra);
                for first in [0, k + 1] {
                    let mut turned = ring.clone();
                    turned.rotate_left(first);
                    for side in [Side::Outside, Side::Inside] {
                        let bite = BiteCase::contour(turned.clone(), Vec::new(), side, false).bite();
                        assert!(bite < slack, "side {k}, {along} from the corner, {side:?}: {bite}");
                    }
                    let island: Vec<Point> = turned.iter().rev().copied().collect();
                    let bite = BiteCase::contour(frame.clone(), vec![island], Side::Inside, false)
                        .pocket()
                        .bite();
                    assert!(bite < slack, "island, side {k}, {along} from the corner: {bite}");
                }
            }
        }
        for case in bite_cases() {
            let bite = case.bite();
            assert!(bite < slack, "{}: {bite}", case.name);
        }
    }

    /// The pass that finishes the walls held to its row's stepdown, where it
    /// takes more off them than a tenth of its tool, is said once among the
    /// notes, of a pocket, of an inlay's pocket and of its insert, of a
    /// contour, and of a pocket tied to the model over several levels;
    /// with the default allowance nothing is said. If this fails, the user
    /// is not told why a pocket takes longer, or is told when nothing
    /// changed.
    #[test]
    fn a_finishing_pass_held_to_its_stepdown_is_said_once() {
        let said = "\"Ø3.175×22 1F Downcut\" finishes the walls 0.62 mm at a time: the 0.4 mm it takes off them is more than a tenth of its 3.175 mm width.";
        let held = |p: &Project, part: Part| -> usize {
            let built = build(p, &p.steps[0].id, part).unwrap_or_else(|e| panic!("{e:?}"));
            assert!(!built.warnings.iter().any(|w| w.contains("finishes the walls")));
            built.notes.iter().filter(|n| n.contains("finishes the walls")).count()
        };
        let mut pocket = project();
        pocket.steps[0].task = pocket_task(2.0, 0.0, Pattern::Offset, PassDirection::Longer, &["t-endmill"]);
        let mut contour = project();
        contour.steps[0].task = contour_task(Side::Outside, Some(3.0), 0.0, false, "t-endmill");
        let inlay = project();
        for (p, part) in [(&pocket, Part::Pocket), (&contour, Part::Pocket), (&inlay, Part::Pocket), (&inlay, Part::Plug)] {
            assert_eq!(held(p, part), 0);
            let mut p = p.clone();
            p.setup.finish_allowance = 0.4;
            assert_eq!(held(&p, part), 1, "{:?} {part:?}", p.steps[0].task);
            let built = build(&p, &p.steps[0].id, part).unwrap();
            assert!(built.notes.contains(&said.to_string()), "{:?}", built.notes);
        }
        // Exactly a tenth of the tool: as it was.
        let mut tenth = pocket.clone();
        tenth.setup.finish_allowance = 0.3175;
        assert_eq!(held(&tenth, Part::Pocket), 0);
        // An insert left standing on a backer: as the loose one.
        let mut backer = inlay.clone();
        if let Task::Flat { insert_style, .. } = &mut backer.steps[0].task {
            *insert_style = crate::project::InsertStyle::Backer;
        }
        for allowance in [0.1, 0.4] {
            backer.setup.finish_allowance = allowance;
            let built = build(&backer, "j", Part::Plug).unwrap();
            assert_eq!(built.notes.iter().filter(|n| n.contains("finishes the walls")).count() > 0, allowance > 0.3175, "{:?}", built.notes);
        }
        // A stepdown wider than the tool, over a tenth: the contour, which
        // took the wall in one pass, goes down by the tool's width and says
        // so; the pocket went by its width already, and says nothing.
        let deep = |p: &Project, depth: f64, stepdown: f64| {
            let mut p = p.clone();
            p.setup.finish_allowance = 0.4;
            p.tools[0].cutting[0].stepdown = stepdown;
            p.steps[0].task = match &p.steps[0].task {
                Task::Pocket { .. } => pocket_task(depth, 0.0, Pattern::Offset, PassDirection::Longer, &["t-endmill"]),
                _ => contour_task(Side::Outside, Some(depth), 0.0, false, "t-endmill"),
            };
            p
        };
        let built = build(&deep(&contour, 6.0, 4.0), "j", Part::Pocket).unwrap();
        assert!(built.notes.iter().any(|n| n.contains("finishes the walls 3.175 mm at a time")), "{:?}", built.notes);
        assert_eq!(held(&deep(&pocket, 6.0, 4.0), Part::Pocket), 0);
        // One pass either way: nothing said.
        assert_eq!(held(&deep(&contour, 0.4, 0.62), Part::Pocket), 0);
        assert_eq!(held(&deep(&pocket, 0.5, 0.62), Part::Pocket), 0);
        // Tied to the model, three levels: said once.
        let mut tied = on_a_part(vec![tied_pocket("p", vec![10, 11, 12], &["t-endmill"])]);
        tied.setup.finish_allowance = 0.4;
        assert_eq!(held(&tied, Part::Pocket), 1);
        tied.setup.finish_allowance = 0.1;
        assert_eq!(held(&tied, Part::Pocket), 0);
    }

    /// The point of a board every file is measured from, top right with Z0
    /// on the bed under the stock.
    fn top_right_on_the_bed(mut p: Project) -> Project {
        p.base.origin = WorkOrigin {
            x: OriginX::Right,
            y: OriginY::Top,
            z: OriginZ::Bed,
        };
        p
    }

    /// The words of a motion line, by letter.
    fn motion_words(line: &str) -> Vec<(char, f64)> {
        line.split(' ')
            .skip(1)
            .map(|w| (w.chars().next().unwrap(), w[1..].parse().unwrap()))
            .collect()
    }

    /// `moved` is the file of `usual` measured from `by` on its board: every
    /// line the same but for X, Y and Z, which are less `by`; and read back,
    /// simulated and checked, it comes to the same as `usual`.
    fn assert_measured_from(usual: &Preview, moved: &Preview, by: [f64; 3]) {
        let (a, b) = (&usual.built, &moved.built);
        assert!(by != [0.0; 3]);
        assert_eq!(a.gcode.lines().count(), b.gcode.lines().count());
        assert_eq!(carvera::lint(&b.gcode), Vec::<String>::new());
        let mut moves = 0;
        for (x, y) in a.gcode.lines().zip(b.gcode.lines()) {
            // The header says where the file's zero is, which differs.
            if x.starts_with("(Z0 = ") {
                assert!(y.starts_with("(Z0 = "));
                continue;
            }
            if !["G0 ", "G1 ", "G2 ", "G3 "].iter().any(|g| x.starts_with(g)) {
                assert_eq!(x, y);
                continue;
            }
            moves += 1;
            assert_eq!(x.split(' ').next(), y.split(' ').next());
            let (wx, wy) = (motion_words(x), motion_words(y));
            assert_eq!(
                wx.iter().map(|w| w.0).collect::<String>(),
                wy.iter().map(|w| w.0).collect::<String>(),
                "{x} / {y}"
            );
            for ((letter, v), (_, w)) in wx.iter().zip(&wy) {
                let shift = match letter {
                    'X' => by[0],
                    'Y' => by[1],
                    'Z' => by[2],
                    _ => 0.0,
                };
                assert!((v - shift - w).abs() < 1e-9, "{x} / {y}");
            }
        }
        assert!(moves >= 3, "{moves} moves");

        // Read back, the moves are exactly where they were.
        assert_eq!(a.interpreted, b.interpreted);
        assert_eq!(a.stock, b.stock);
        assert_eq!(a.stats, b.stats);
        assert_eq!(a.warnings, b.warnings);
        assert_eq!(a.notes, b.notes);
        assert_eq!(a.pocket, b.pocket);
        assert_eq!(a.shapes, b.shapes);
        // The program is the same but for what its header says of the origin.
        assert_eq!(
            Program { origin: None, ..a.program.clone() },
            Program { origin: None, ..b.program.clone() }
        );

        // Simulated, the board comes out the same, with the same problems.
        assert_eq!(usual.problems, moved.problems);
        assert_eq!(usual.map, moved.map);
    }

    /// The board's sizes are worked out in floating point: the origin is
    /// the micrometre nearest.
    fn assert_near(by: [f64; 3], board: [f64; 3]) {
        for k in 0..3 {
            assert!((by[k] - board[k]).abs() <= 5e-4, "{by:?} {board:?}");
        }
    }

    /// Both previews of a step's part, with the origin at the corner and
    /// moved, and where the moved one lies on the part's board.
    fn both_ways(p: &Project, step: &str, part: Part, origin: WorkOrigin) -> (Preview, Preview, [f64; 3]) {
        let usual = preview(p, step, part).unwrap();
        let mut q = p.clone();
        q.base.origin = origin;
        let moved = preview(&q, step, part).unwrap();
        let s = usual.built.stock;
        (usual, moved, origin.offset(s.width, s.height, s.thickness))
    }

    #[test]
    fn a_moved_origin_moves_the_stocks_file_and_nothing_it_cuts() {
        let p = project();
        let origin = top_right_on_the_bed(project()).base.origin;
        let (usual, moved, by) = both_ways(&p, "j", Part::Pocket, origin);
        // The page is 60 × 40 mm, the stock 18 mm thick.
        assert_eq!(by, [60.0, 40.0, -18.0]);
        assert_measured_from(&usual, &moved, by);
        // The first cut down: Z counts from the bed, 18 mm below the top.
        let first = |b: &Built| {
            b.gcode
                .lines()
                .find(|l| l.starts_with("G0 X"))
                .unwrap()
                .to_string()
        };
        let (x0, x1) = (motion_words(&first(&usual.built)), motion_words(&first(&moved.built)));
        assert!((x0[0].1 - 60.0 - x1[0].1).abs() < 1e-9 && x1[0].1 < 0.0);
        assert!((x0[1].1 - 40.0 - x1[1].1).abs() < 1e-9 && x1[1].1 < 0.0);
        // The travel height is above the bed by the board's thickness and more.
        let travel = |b: &Built| {
            b.gcode
                .lines()
                .filter(|l| l.starts_with("G0 Z"))
                .map(|l| motion_words(l)[0].1)
                .fold(f64::NEG_INFINITY, f64::max)
        };
        assert_eq!(travel(&moved.built), travel(&usual.built) + 18.0);
        assert!(travel(&usual.built) > 0.0);

        // The middle of the board, Z0 still on its top face.
        let middle = WorkOrigin {
            x: OriginX::Middle,
            y: OriginY::Middle,
            z: OriginZ::Top,
        };
        let (usual, moved, by) = both_ways(&p, "j", Part::Pocket, middle);
        assert_eq!(by, [30.0, 20.0, 0.0]);
        assert_measured_from(&usual, &moved, by);
        assert_eq!(usual.built.before, moved.built.before);
        // One edge only.
        let left_top = WorkOrigin {
            y: OriginY::Top,
            ..WorkOrigin::default()
        };
        let (usual, moved, by) = both_ways(&p, "j", Part::Pocket, left_top);
        assert_eq!(by, [0.0, 40.0, 0.0]);
        assert_measured_from(&usual, &moved, by);
    }

    /// At the corner and on the top face, the file is what it always was.
    #[test]
    fn the_usual_origin_writes_the_file_as_it_was() {
        let p = project();
        let built = build_pocket(&p, "j").unwrap();
        let again = gcode::interpret(&built.gcode).unwrap();
        assert_eq!(again, built.interpreted);
        let mut q = project();
        q.base.origin = WorkOrigin::default();
        assert_eq!(build_pocket(&q, "j").unwrap(), built);
        assert!(!built.before.iter().any(|b| b.contains("Z0")));
    }

    /// A plug or insert board takes the same point, of its own board: its
    /// own size and thickness.
    #[test]
    fn a_moved_origin_is_the_same_point_of_a_plugs_own_board() {
        let origin = top_right_on_the_bed(project()).base.origin;

        // Loose inserts, on a 4 mm board of their own.
        let p = project();
        let (usual, moved, by) = both_ways(&p, "j", Part::Plug, origin);
        let s = usual.built.stock;
        assert_eq!(s.thickness, 4.0);
        assert!(s.width != 60.0 && s.height != 40.0);
        assert_near(by, [s.width, s.height, -4.0]);
        assert_measured_from(&usual, &moved, by);
        let extra: Vec<String> = moved
            .built
            .before
            .iter()
            .filter(|b| !usual.built.before.contains(b))
            .cloned()
            .collect();
        assert_eq!(
            extra,
            [
                "Check that the board is 4 mm thick, as Z0 is on the bed under it and every depth counts on that thickness."
                    .to_string(),
                origin_probe_before(&top_right_on_the_bed(project()), true).unwrap(),
                format!(
                    "Cut the board to exactly {} × {} mm, as the work origin is its top right corner.",
                    num((s.width * 100.0).round() / 100.0),
                    num((s.height * 100.0).round() / 100.0)
                ),
            ]
        );

        // A flat plug on a backer.
        let mut backer = project();
        if let Task::Flat { insert_style, .. } = &mut backer.steps[0].task {
            *insert_style = InsertStyle::Backer;
        }
        let (usual, moved, by) = both_ways(&backer, "j", Part::Plug, origin);
        let s = usual.built.stock;
        assert_near(by, [s.width, s.height, -4.0]);
        assert_measured_from(&usual, &moved, by);

        // A V-carved plug, on an 8 mm blank; and cut out of a larger board.
        let mut vcarve = vcarve_project(true);
        let (usual, moved, by) = both_ways(&vcarve, "j", Part::Plug, origin);
        let s = usual.built.stock;
        assert_near(by, [s.width, s.height, -8.0]);
        assert_measured_from(&usual, &moved, by);
        if let Task::Vcarve { cut_out, .. } = &mut vcarve.steps[0].task {
            *cut_out = true;
        }
        let (usual, moved, by) = both_ways(&vcarve, "j", Part::Plug, origin);
        let s = usual.built.stock;
        assert!(usual.built.piece.is_some());
        assert_near(by, [s.width, s.height, -8.0]);
        assert_measured_from(&usual, &moved, by);
    }

    /// A V-carve inlay fits the same, wherever its files are measured from.
    #[test]
    fn a_moved_origin_leaves_a_fit_as_it_was() {
        let usual = check_fit(&vcarve_project(true), "j").unwrap();
        let moved = check_fit(&top_right_on_the_bed(vcarve_project(true)), "j").unwrap();
        assert_eq!(usual.fit, moved.fit);
        assert_eq!(usual.pocket.problems, moved.pocket.problems);
        assert_eq!(usual.plug.problems, moved.plug.problems);
    }

    /// With Z0 on the bed, the file says first to check the board's
    /// thickness: the stock's, in a file of several steps once.
    #[test]
    fn z0_on_the_bed_asks_for_the_stocks_thickness_once() {
        let item = "Check that the stock is 6 mm thick, as Z0 is on the bed under it and every depth counts on that thickness.";
        let p = top_right_on_the_bed(three_ops());
        for id in ["j", "c", "v"] {
            let built = build_pocket(&p, id).unwrap();
            assert_eq!(built.before.iter().filter(|b| *b == item).count(), 1, "{id}");
        }
        let ids: Vec<String> = ["j", "c", "v"].iter().map(|s| s.to_string()).collect();
        let joined = build_combined(&p, &ids).unwrap();
        assert_eq!(joined.before.iter().filter(|b| b.contains("Z0")).count(), 2);
        assert!(joined.before.contains(&item.to_string()));
        let usual = build_combined(&three_ops(), &ids).unwrap();
        assert!(!usual.before.iter().any(|b| b.contains("Z0")));
        assert_eq!(usual.before.len() + 2, joined.before.len());
    }

    /// A list of steps cuts the stock the same, and finds the same, wherever
    /// its files are measured from; a contour right through the stock too.
    #[test]
    fn a_moved_origin_leaves_the_list_as_it_was() {
        let usual = crate::timeline::timeline(&three_ops()).unwrap();
        let moved = crate::timeline::timeline(&top_right_on_the_bed(three_ops())).unwrap();
        assert_eq!(usual.snapshots.len(), moved.snapshots.len());
        assert_eq!(usual.snapshots, moved.snapshots);
        for (a, b) in usual.steps.iter().zip(&moved.steps) {
            assert_eq!(a.problems, b.problems);
            assert_eq!(a.warnings, b.warnings);
            assert_eq!(a.errors, b.errors);
        }
        assert_eq!(usual.files.len(), moved.files.len());
        for (a, b) in usual.files.iter().zip(&moved.files) {
            assert_eq!(a.problems, b.problems);
            assert_eq!(a.errors, b.errors);
            let (a, b) = (a.built.as_ref().unwrap(), b.built.as_ref().unwrap());
            assert_ne!(a.gcode, b.gcode);
            assert_eq!(a.warnings, b.warnings);
        }

        let p = three_ops();
        let origin = top_right_on_the_bed(three_ops()).base.origin;
        let (usual, moved, by) = both_ways(&p, "c", Part::Pocket, origin);
        assert!(usual.built.stock.through > 0.0);
        assert_eq!(by, [60.0, 40.0, -6.0]);
        assert_measured_from(&usual, &moved, by);
        // Cut through the board, it goes below the bed's zero by the cut past its bottom.
        let lowest = moved
            .built
            .gcode
            .lines()
            .filter(|l| l.starts_with('G') && l.contains(" Z"))
            .flat_map(motion_words)
            .filter(|w| w.0 == 'Z')
            .map(|w| w.1)
            .fold(f64::INFINITY, f64::min);
        assert!((lowest + usual.built.stock.through).abs() < 1e-6, "{lowest}");
    }

    /// A file measured from another point reads back as it was meant.
    #[test]
    fn a_file_measured_from_another_point_reads_back_on_the_board() {
        let text = "G90 G94\nG17\nG21\nM6 T1\nS10000 M3\nG54\nG0 X-50.000 Y-30.000\nG0 Z23.000\nG1 Z16.000 F100\nG2 X-40.000 Y-30.000 I5.000 J0.000 F200\nG0 Z23.000\nM5\nG28\nM30\n";
        let usual = gcode::interpret(text).unwrap();
        let moved = gcode::interpret_at(text, [60.0, 40.0, -18.0]).unwrap();
        assert_eq!(usual.segments.len(), moved.segments.len());
        // The first cut goes down to 2 mm below the top face, 10 mm from the corner.
        assert_eq!(moved.segments[1].to, [10.0, 10.0, -2.0]);
        // The rapid up after a tool change is from the height it parks at.
        assert_eq!(moved.segments[0].from, [10.0, 10.0, gcode::TOOL_CHANGE_Z]);
        assert_eq!(moved.segments.last().unwrap().to, [20.0, 10.0, 5.0]);
        // The arc keeps its centre, 5 mm along from its start.
        for s in &moved.segments[2..moved.segments.len() - 1] {
            let r = (s.to[0] - 15.0).hypot(s.to[1] - 10.0);
            assert!((r - 5.0).abs() < 1e-6);
        }
    }

    /// A plug blank, or the board a plug is cut out of, is given as a size
    /// to use at least or to trim to: with the origin away from the
    /// bottom-left corner, the file asks for that size exactly, once.
    #[test]
    fn a_moved_origin_asks_for_a_plug_board_of_exactly_its_size() {
        let at = |p: &Project, x, y, z| {
            let mut q = p.clone();
            q.base.origin = WorkOrigin { x, y, z };
            build(&q, "j", Part::Plug).unwrap()
        };
        let exact = |b: &Built| -> Vec<String> {
            b.before.iter().filter(|w| w.starts_with("Cut the board to exactly")).cloned().collect()
        };
        let size = |b: &Built| {
            let r = |v: f64| num((v * 100.0).round() / 100.0);
            format!("{} × {} mm", r(b.stock.width), r(b.stock.height))
        };

        // A V-carved plug's blank.
        let mut vcarve = vcarve_project(true);
        let b = at(&vcarve, OriginX::Right, OriginY::Top, OriginZ::Bed);
        assert_eq!(
            exact(&b),
            [format!("Cut the board to exactly {}, as the work origin is its top right corner.", size(&b))]
        );
        assert!(b.before.iter().any(|w| w.contains("use a blank of")));
        let b = at(&vcarve, OriginX::Middle, OriginY::Middle, OriginZ::Top);
        assert_eq!(exact(&b), [format!("Cut the board to exactly {}, as the work origin is its centre.", size(&b))]);
        let b = at(&vcarve, OriginX::Left, OriginY::Middle, OriginZ::Top);
        assert_eq!(
            exact(&b),
            [format!("Cut the board to exactly {}, as the work origin is the middle of its left edge.", size(&b))]
        );
        let b = at(&vcarve, OriginX::Middle, OriginY::Top, OriginZ::Top);
        assert_eq!(
            exact(&b),
            [format!("Cut the board to exactly {}, as the work origin is the middle of its top edge.", size(&b))]
        );
        let b = at(&vcarve, OriginX::Right, OriginY::Bottom, OriginZ::Top);
        assert_eq!(
            exact(&b),
            [format!("Cut the board to exactly {}, as the work origin is its bottom right corner.", size(&b))]
        );
        // At the bottom-left corner the board may be larger: nothing new, Z0 on the bed or not.
        assert!(exact(&at(&vcarve, OriginX::Left, OriginY::Bottom, OriginZ::Bed)).is_empty());
        assert!(exact(&build(&vcarve, "j", Part::Plug).unwrap()).is_empty());

        // Cut out of a larger board: that board's size, said once.
        if let Task::Vcarve { cut_out, .. } = &mut vcarve.steps[0].task {
            *cut_out = true;
        }
        let b = at(&vcarve, OriginX::Right, OriginY::Top, OriginZ::Top);
        assert!(b.before.iter().any(|w| w.contains("Use a board of at least")));
        assert_eq!(
            exact(&b),
            [format!("Cut the board to exactly {}, as the work origin is its top right corner.", size(&b))]
        );

        // Loose inserts' board.
        let loose = project();
        let b = at(&loose, OriginX::Right, OriginY::Middle, OriginZ::Top);
        assert_eq!(
            exact(&b),
            [format!("Cut the board to exactly {}, as the work origin is the middle of its right edge.", size(&b))]
        );
        assert!(exact(&at(&loose, OriginX::Left, OriginY::Bottom, OriginZ::Bed)).is_empty());
        assert!(exact(&build(&loose, "j", Part::Plug).unwrap()).is_empty());

        // A flat plug on a backer.
        let mut backer = project();
        if let Task::Flat { insert_style, .. } = &mut backer.steps[0].task {
            *insert_style = InsertStyle::Backer;
        }
        let b = at(&backer, OriginX::Middle, OriginY::Middle, OriginZ::Bed);
        assert_eq!(exact(&b), [format!("Cut the board to exactly {}, as the work origin is its centre.", size(&b))]);

        // The stock, and a file of several of its steps, are the size the project says.
        let p = top_right_on_the_bed(three_ops());
        assert!(exact(&build_pocket(&p, "j").unwrap()).is_empty());
        let ids: Vec<String> = ["j", "c", "v"].iter().map(|s| s.to_string()).collect();
        assert!(exact(&build_combined(&p, &ids).unwrap()).is_empty());
        assert!(exact(&build_pocket(&top_right_on_the_bed(project()), "j").unwrap()).is_empty());
    }

    /// A file of several parts says each thing that is for the whole file once.
    #[test]
    fn what_is_said_for_the_whole_file_is_said_once() {
        let mut p = top_right_on_the_bed(three_ops());
        p.base.origin.y = OriginY::Middle;
        let ids: Vec<String> = ["j", "c", "v"].iter().map(|s| s.to_string()).collect();
        let joined = build_combined(&p, &ids).unwrap();
        let thickness = origin_before(&p, 6.0, false).unwrap();
        assert_eq!(joined.before.iter().filter(|w| **w == thickness).count(), 1);
        assert!(!joined.before.iter().any(|w| w.contains(&thickness) && *w != thickness));
        assert_eq!(
            exact_board_before(&p, 60.0, 40.0, false).unwrap(),
            "Cut the stock to exactly 60 × 40 mm, as the work origin is the middle of its right edge."
        );
    }

    /// Every file says in its header where its Z0 and X0 Y0 are, and a Z0 on
    /// the bed is said once among what to do before a run, since the Carvera's Z probe sets Z0 on the
    /// board's top. If this fails, a file is run from a Z0 nobody told of, or
    /// the note is lost, repeated for each part, or given for Z0 on top.
    #[test]
    fn the_header_says_where_the_origin_is_and_z0_on_the_bed_is_said_before_a_run() {
        let probe = |w: &String| w.contains("automatic Z probe off");
        let header = |b: &Built| {
            b.gcode
                .lines()
                .find(|l| l.starts_with("(Z0 = "))
                .map(str::to_string)
        };
        let mut p = project();
        let b = build(&p, "j", Part::Pocket).unwrap();
        assert_eq!(
            header(&b).as_deref(),
            Some("(Z0 = top of the stock, X0 Y0 = left bottom corner of the stock)")
        );
        assert!(!b.before.iter().any(probe), "{:?}", b.before);

        for (x, y, said) in [
            (OriginX::Right, OriginY::Top, "right top corner"),
            (OriginX::Middle, OriginY::Middle, "centre"),
            (OriginX::Middle, OriginY::Bottom, "middle of the bottom edge"),
            (OriginX::Left, OriginY::Middle, "middle of the left edge"),
            (OriginX::Middle, OriginY::Top, "middle of the top edge"),
            (OriginX::Right, OriginY::Middle, "middle of the right edge"),
            (OriginX::Left, OriginY::Top, "left top corner"),
            (OriginX::Right, OriginY::Bottom, "right bottom corner"),
        ] {
            p.base.origin = WorkOrigin { x, y, z: OriginZ::Bed };
            let b = build(&p, "j", Part::Pocket).unwrap();
            assert_eq!(
                header(&b).unwrap(),
                format!("(Z0 = bed under the stock, X0 Y0 = {said} of the stock)")
            );
            assert_eq!(b.before.iter().filter(|w| probe(w)).count(), 1);
            assert!(!b.warnings.iter().any(probe));
            // The thickness is still asked to be checked.
            assert!(b.before.iter().any(|w| w.contains("mm thick")));
            // The header holds nothing a comment may not.
            assert_eq!(crate::post::carvera::lint(&b.gcode), Vec::<String>::new());
        }

        // A file of several parts says it once.
        let mut p = top_right_on_the_bed(three_ops());
        let ids: Vec<String> = ["j", "c", "v"].iter().map(|s| s.to_string()).collect();
        let joined = build_combined(&p, &ids).unwrap();
        assert_eq!(joined.before.iter().filter(|w| probe(w)).count(), 1);
        assert!(!joined.warnings.iter().any(probe));
        assert_eq!(joined.gcode.matches("(Z0 = bed").count(), 1);
        p.base.origin.z = OriginZ::Top;
        let joined = build_combined(&p, &ids).unwrap();
        assert!(!joined.before.iter().any(probe));
        assert_eq!(joined.gcode.matches("(Z0 = top").count(), 1);
    }

    /// A plug's or insert's file is cut from a board of its own, and its
    /// header says "board", as its notes do; the pocket's and every other
    /// file's says "stock". If this fails, a header and the notes under it
    /// name the same blank in two words.
    #[test]
    fn a_plugs_header_says_board_and_the_pockets_says_stock() {
        let header = |b: &Built| {
            b.gcode
                .lines()
                .find(|l| l.starts_with("(Z0 = "))
                .map(str::to_string)
                .unwrap()
        };
        let mut p = project();
        p.base.origin = WorkOrigin {
            x: OriginX::Middle,
            y: OriginY::Middle,
            z: OriginZ::Bed,
        };
        let pocket = build(&p, "j", Part::Pocket).unwrap();
        let plug = build(&p, "j", Part::Plug).unwrap();
        assert_eq!(
            header(&pocket),
            "(Z0 = bed under the stock, X0 Y0 = centre of the stock)"
        );
        assert_eq!(
            header(&plug),
            "(Z0 = bed under the board, X0 Y0 = centre of the board)"
        );
        assert!(plug.before.iter().any(|w| w.contains("Check that the board is")));
        p.base.origin = WorkOrigin::default();
        assert_eq!(
            header(&build(&p, "j", Part::Plug).unwrap()),
            "(Z0 = top of the board, X0 Y0 = left bottom corner of the board)"
        );
    }

    /// Some of the points a file may be measured from, each moved off the
    /// usual one in another way.
    fn moved_origins() -> [WorkOrigin; 3] {
        [
            WorkOrigin {
                x: OriginX::Right,
                y: OriginY::Top,
                z: OriginZ::Bed,
            },
            WorkOrigin {
                x: OriginX::Middle,
                y: OriginY::Middle,
                z: OriginZ::Top,
            },
            WorkOrigin {
                x: OriginX::Left,
                y: OriginY::Middle,
                z: OriginZ::Bed,
            },
        ]
    }

    /// The step's part is written measured from each moved point, and
    /// reads back and simulates as at the usual one.
    fn same_from_every_point(p: &Project, step: &str, part: Part) {
        for origin in moved_origins() {
            let (usual, moved, by) = both_ways(p, step, part, origin);
            assert_measured_from(&usual, &moved, by);
        }
    }

    #[test]
    fn a_moved_origin_leaves_every_kind_of_cut_as_it_was() {
        // A facing that starts above the surface and runs out over the edges.
        let mut facing = op_project(Task::Facing {
            start_depth: 0.0,
            pattern: Pattern::Raster,
            direction: PassDirection::Longer,
            above: 2.0,
            above_auto: false,
            depth: 0.5,
            margin: 0.0,
            margin_auto: false,
            stop: FacingStop::Edge,
            stop_past: 0.0,
            tool_id: Some("t-endmill".into()),
        });
        facing.steps[0].region_ids = vec![];
        same_from_every_point(&facing, "j", Part::Pocket);

        // A drilling that pecks and waits between pecks.
        let mut drilling = drill_project(Some(5.0), 0.0);
        if let Task::Drill { pause, .. } = &mut drilling.steps[0].task {
            *pause = 2;
        }
        let built = build_pocket(&drilling, "j").unwrap();
        assert!(built.gcode.contains("\nG4 S2\n"));
        same_from_every_point(&drilling, "j", Part::Pocket);
        // Right through the stock, too.
        same_from_every_point(&drill_project(None, 0.0), "j", Part::Pocket);

        // A chamfer and a tabbed contour.
        let ops = three_ops();
        if let Task::Contour { tabs, .. } = &ops.steps[1].task {
            assert!(*tabs);
        }
        same_from_every_point(&ops, "v", Part::Pocket);
        same_from_every_point(&ops, "c", Part::Pocket);

        // A contour on an open line, and an engraving along it with a V-bit.
        same_from_every_point(&line_contour(Some(1.0), 0.0, false, "t-endmill"), "j", Part::Pocket);
        same_from_every_point(&line_contour(None, 0.0, true, "t-endmill"), "j", Part::Pocket);
        same_from_every_point(&line_contour(Some(0.5), 0.0, false, "t-vbit"), "j", Part::Pocket);

        // A mirrored stock.
        let mut mirrored = project();
        mirrored.design.as_mut().unwrap().mirror = true;
        same_from_every_point(&mirrored, "j", Part::Pocket);
        same_from_every_point(&mirrored, "j", Part::Plug);
    }

    /// A file of several steps on the stock, with a tool that stays in from
    /// one to the next, is measured from the point and reads back as it was.
    #[test]
    fn a_moved_origin_leaves_a_joined_file_as_it_was() {
        let p = three_ops();
        let ids = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        for list in [&["j", "c"][..], &["j", "c", "v"][..]] {
            let usual = preview_combined(&p, &ids(list)).unwrap();
            // Pocket then contour, both with the end mill: loaded once.
            assert_eq!(usual.built.gcode.matches("M6 T1").count(), 1);
            for origin in moved_origins() {
                let mut q = p.clone();
                q.base.origin = origin;
                let moved = preview_combined(&q, &ids(list)).unwrap();
                let by = origin.offset(60.0, 40.0, 6.0);
                assert_measured_from(&usual, &moved, by);
            }
        }
    }

    /// A backer plug cut out of a larger board asks for that board exactly,
    /// and is measured from its point.
    #[test]
    fn a_backer_plug_cut_out_of_a_larger_board_is_measured_from_that_board() {
        let mut backer = project();
        if let Task::Flat {
            insert_style,
            cut_out,
            ..
        } = &mut backer.steps[0].task
        {
            *insert_style = InsertStyle::Backer;
            *cut_out = true;
        }
        let origin = top_right_on_the_bed(project()).base.origin;
        let (usual, moved, by) = both_ways(&backer, "j", Part::Plug, origin);
        let s = usual.built.stock;
        assert!(usual.built.piece.is_some());
        assert_near(by, [s.width, s.height, -4.0]);
        assert_measured_from(&usual, &moved, by);
        let r = |v: f64| num((v * 100.0).round() / 100.0);
        let item = format!(
            "Cut the board to exactly {} × {} mm, as the work origin is its top right corner.",
            r(s.width),
            r(s.height)
        );
        assert_eq!(moved.built.before.iter().filter(|w| **w == item).count(), 1);
        assert!(moved.built.before.iter().any(|w| w.contains("Use a board of at least")));
        assert!(!usual.built.before.iter().any(|w| w.starts_with("Cut the board to exactly")));
    }

    /// A board whose middle is not a whole number of micrometres from its
    /// corner: the file is measured from the micrometre nearest, and reads
    /// back as at the corner.
    #[test]
    fn an_odd_sized_board_reads_back_as_it_was_from_its_middle() {
        let middle = WorkOrigin {
            x: OriginX::Middle,
            y: OriginY::Middle,
            z: OriginZ::Bed,
        };
        for (width, height) in [(100.0005, 37.3456), (37.3456, 100.0005)] {
            let mut p = project();
            let design = p.design.as_mut().unwrap();
            design.width = width;
            design.height = height;
            p.base.thickness = 17.3456;
            let (usual, moved, by) = both_ways(&p, "j", Part::Pocket, middle);
            assert_eq!(by[2], -17.346);
            assert!(by.iter().all(|v| ((v * 1000.0).round() - v * 1000.0).abs() < 1e-6));
            assert_measured_from(&usual, &moved, by);
        }
    }

    /// The tool's span is the same from every point: the machine's travel
    /// takes the same file or refuses it, the same way.
    #[test]
    fn the_machines_travel_is_checked_the_same_from_every_point() {
        let mut p = project();
        let usual = build_pocket(&p, "j").unwrap();
        let mut every = Vec::new();
        for x in [OriginX::Left, OriginX::Middle, OriginX::Right] {
            for y in [OriginY::Bottom, OriginY::Middle, OriginY::Top] {
                for z in [OriginZ::Top, OriginZ::Bed] {
                    every.push(WorkOrigin { x, y, z });
                }
            }
        }
        for &origin in &every {
            let mut q = p.clone();
            q.base.origin = origin;
            let built = build_pocket(&q, "j").unwrap();
            assert_eq!(built.interpreted, usual.interpreted, "{origin:?}");
        }
        p.machine.name = "Small mill".into();
        p.machine.travel = [20.0, 200.0];
        let refused = build_pocket(&p, "j").unwrap_err();
        assert!(refused.join(" ").contains("more than the Small mill can travel (20 mm)"));
        for &origin in &every {
            let mut q = p.clone();
            q.base.origin = origin;
            assert_eq!(build_pocket(&q, "j").unwrap_err(), refused, "{origin:?}");
        }
        // Just wide enough: taken from every point.
        let span = |axis: usize| {
            let (low, high) = usual
                .interpreted
                .segments
                .iter()
                .flat_map(|s| [s.from[axis], s.to[axis]])
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), v| (l.min(v), h.max(v)));
            high - low
        };
        p.machine.travel = [span(0), span(1)];
        for &origin in &every {
            let mut q = p.clone();
            q.base.origin = origin;
            assert!(build_pocket(&q, "j").is_ok(), "{origin:?}");
        }
    }

    /// Steps that take their heights from a model are written measured from
    /// the point as any other, and read back and simulate as at the corner;
    /// and so does the list they are in.
    #[test]
    fn a_moved_origin_leaves_steps_tied_to_a_model_as_they_were() {
        let pocket = on_a_part(vec![tied_pocket("p", vec![10, 11, 12], &["t-six", "t-endmill"])]);
        same_from_every_point(&pocket, "p", Part::Pocket);
        let contour = on_a_part(vec![tied_contour("c", vec![13, 11], true)]);
        same_from_every_point(&contour, "c", Part::Pocket);
        let drilling = with_holes_and_edges(vec![tied_drilling("d", vec![14], "t-drill")]);
        same_from_every_point(&drilling, "d", Part::Pocket);
        let chamfer = with_holes_and_edges(vec![tied_chamfer("c", vec![31, 33], "t-v90")]);
        same_from_every_point(&chamfer, "c", Part::Pocket);

        let both = on_a_part(vec![
            tied_pocket("p", vec![10, 11, 12], &["t-six", "t-endmill"]),
            tied_contour("c", vec![13, 11], true),
        ]);
        let usual = crate::timeline::timeline(&both).unwrap();
        for origin in moved_origins() {
            let mut q = both.clone();
            q.base.origin = origin;
            let moved = crate::timeline::timeline(&q).unwrap();
            assert_eq!(usual.snapshots, moved.snapshots);
            assert_eq!(usual.models, moved.models);
            assert_eq!(usual.overlaps, moved.overlaps);
            for (a, b) in usual.steps.iter().zip(&moved.steps) {
                assert_eq!(a.problems, b.problems);
                assert_eq!(a.warnings, b.warnings);
                assert_eq!(a.errors, b.errors);
                assert_eq!(a.segments, b.segments);
                assert_eq!(a.against, b.against);
                assert_eq!(a.cut_loose, b.cut_loose);
            }
            for (a, b) in usual.files.iter().zip(&moved.files) {
                assert_eq!(a.problems, b.problems);
                let (a, b) = (a.built.as_ref().unwrap(), b.built.as_ref().unwrap());
                assert_ne!(a.gcode, b.gcode);
                assert_eq!(a.interpreted, b.interpreted);
            }
        }
    }
}
