use super::*;

/// What is known while a step is turned into moves, and what has been found
/// wrong with it so far.
pub(super) struct Context<'a> {
    pub(super) project: &'a Project,
    pub(super) step: &'a Step,
    /// What the part is cut in: the stock's material, or the material of a plug.
    pub(super) material: &'a Material,
    pub(super) machine: &'a Machine,
    /// On the 4th axis, the height the tool travels at, over the top of the
    /// bar as it lies at the step, mm: the safe height over the bar's circle,
    /// the chuck and the tailstock. None on the bed, where it is the setup's.
    pub(super) travel: Option<f64>,
    /// Depth of the pocket floor, mm.
    pub(super) depth: f64,
    /// How deep an end mill starts clearing, where the material above is gone
    /// already, mm. 0 but in a pocket that starts below the surface.
    pub(super) start: f64,
    /// The shape of the path an end mill clears an area along.
    pub(super) pattern: Pattern,
    /// Which way its side-to-side passes run.
    pub(super) direction: PassDirection,
    pub(super) errors: Vec<String>,
    /// What to do before the file is run.
    pub(super) before: Vec<String>,
    /// What may not be cut as drawn or meant: worth checking.
    pub(super) warnings: Vec<String>,
    /// What it does as asked, worth knowing.
    pub(super) notes: Vec<String>,
    /// How its end mills went down into the areas they cleared, where a
    /// helix was asked for.
    pub(super) helices: Helices,
    /// The stock as it stands when the list gets to the step, for a pocket or
    /// a contour that hangs on it. None where it is not known.
    pub(super) stock: Option<OnStock<'a>>,
    /// Material that steps above this one took away and a bit longer than its
    /// cutting edges counts on being gone.
    pub(super) counted: Vec<Counted>,
    /// How a contour's end mill goes, with the band each way is of.
    pub(super) laps: Vec<(usize, Laps)>,
    /// The tabs a contour or a flat inlay's inserts are to lay by spacing,
    /// worked out elsewhere, ring by ring, as they sit on the stock: those
    /// of the step as the material first lay, after a turn
    /// ([`crate::turn::tabs`]). None to work them out here.
    pub(super) tabs_given: Option<&'a [LaidRing]>,
    /// The tabs worked out by spacing, ring by ring, as they sit on the
    /// stock.
    pub(super) tabs_laid: Vec<LaidRing>,
}

/// Material gone before a step that its file is right only without.
#[derive(Debug, Clone)]
pub(super) struct Counted {
    /// Over what.
    pub(super) over: Vec<Region>,
    /// How deep it is gone, mm: the stock there stands no higher.
    pub(super) gone: f64,
    /// How deep it has to be gone for the file to be right, mm.
    pub(super) needed: f64,
}

/// The open lines among these shapes of a drawing, where they lie on the
/// stock, without points on top of one another.
pub(super) fn open_lines(design: &crate::project::Design, ids: &[u32]) -> Vec<Vec<Point>> {
    let mut lines = design.placed_lines(ids);
    for line in &mut lines {
        line.dedup_by(|a, b| distance(*a, *b) < 1e-9);
    }
    lines.retain(|line| line.len() >= 2);
    lines
}

/// The moves that cut one part, and the tools they use.
#[derive(Default)]
pub(super) struct Cut {
    pub(super) tools: Vec<ProgramTool>,
    pub(super) moves: Vec<Move>,
    pub(super) pocket: Vec<Region>,
    /// Size of the board when it is not the stock.
    pub(super) board: Option<(f64, f64)>,
    /// For a plug: where its blank lies on the stock once turned over.
    pub(super) frame: Option<PlugFrame>,
    /// For loose inserts: where their board's origin lies on the stock.
    pub(super) origin: Option<Point>,
    pub(super) flat_fit: Option<FlatFit>,
    pub(super) cuttable: Vec<Vec<Point>>,
    /// How far below the board's bottom the moves cut on purpose.
    pub(super) through: f64,
    /// The plug on its board, when it is cut out of a larger one.
    pub(super) piece: Option<[f64; 4]>,
    /// Width of the cut that frees that plug.
    pub(super) cut_width: Option<f64>,
    /// How far beyond the plug's edge the end mills cleared, when the plug
    /// is cut out of a larger board.
    pub(super) overrun: f64,
    /// For a plug with a flat floor round it: what the end mills cut down to
    /// that floor, in the blank's own place, and how deep the floor lies.
    pub(super) floor: Option<(Vec<Region>, f64)>,
    /// Material the moves expect to be gone already.
    pub(super) gone: Option<Gone>,
    /// Open lines the moves run along, beside the areas of `pocket`.
    pub(super) lines: Vec<Vec<Point>>,
    /// The board's size is one to use at least, or to trim to afterwards:
    /// the board the user clamps may be larger than `board`.
    pub(super) size_given: bool,
    /// The tabs left across the cut round the shapes, on the stock.
    pub(super) tabs: Vec<TabLeft>,
    /// The moves are written point by point as they are: see
    /// [`Program::as_laid`].
    pub(super) as_laid: bool,
    /// See [`Built::left_between`].
    pub(super) left_between: Vec<(u32, f64)>,
}

/// The shapes of a pocket or a contour that are cut from one depth to
/// another on one side of their outlines: all the shapes of a step on drawn
/// shapes, or those of a step tied to the model to which the model gives
/// the same heights.
#[derive(Debug, Clone)]
pub(super) struct Band {
    /// The shapes' ids, in the step's order.
    pub(super) shapes: Vec<u32>,
    /// Their areas as they sit on the stock: of drawn shapes, joined where
    /// they touch; of a model's, joined within the band only.
    pub(super) regions: Vec<Region>,
    /// How deep the cut starts, where the material above is gone already, mm.
    pub(super) start: f64,
    /// How deep it ends, mm: past the stock's bottom for a cut right
    /// through.
    pub(super) depth: f64,
    /// Cut right through the stock on purpose.
    pub(super) through: bool,
    /// Which side of their outlines a contour runs on.
    pub(super) side: Side,
    /// Of a step tied to the model, each shape's own area as it is cut,
    /// before the band's are joined, and for an area a pocket on a part's
    /// outline clears, how deep it ends and which level it is. Empty for drawn
    /// shapes.
    pub(super) parts: Vec<(u32, Vec<Region>, Option<(f64, String)>)>,
    /// Of the areas a pocket on a part's outline clears, the outline's id and
    /// the key of the level each is.
    pub(super) levels: Vec<(u32, String)>,
    /// Of the model's areas that run past the part's open edges into the
    /// waste, with the tool let past them: how far each runs.
    pub(super) open: Vec<OpenRun>,
    /// What of `regions` a piece of a split area takes in past its mouths
    /// only to run the tool out into (see `mouths.rs`), and the ring of waste
    /// round a part a pocket on its outline clears beside its open levels:
    /// not asked, so what the tool leaves of it is not said to be left uncut.
    pub(super) run_out: Vec<Region>,
}

impl Band {
    /// What it cuts, as a sentence names it: the levels of a part's outline
    /// that can be told apart each, and every other shape.
    pub(super) fn named(&self) -> Vec<Named> {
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
pub(super) struct OpenRun {
    /// The shape, and which level of it, where it is a part's outline.
    pub(super) shape: Named,
    /// An area a pocket on the outline `shape` clears, run into the waste
    /// by the step's margin; else an area an older app wrote open, run as
    /// far as it was written.
    pub(super) margin: bool,
    /// How far the area as written runs past the part, mm.
    pub(super) open: f64,
    /// The area as written.
    pub(super) written: Vec<Region>,
    /// The part's outline, its outer edge only; empty where the drawing has
    /// none.
    pub(super) outline: Vec<Region>,
    /// What is cut of the area: the stock's edge and the other parts take
    /// their share of its run.
    pub(super) cut: Vec<Region>,
}

impl OpenRun {
    /// How the area's run past the part falls short of `radius`, which a
    /// round tool needs past the part's open edges to leave what it leaves
    /// at the end of its run in the waste: by how it was written, by the
    /// stock's edge or another part, or not at all.
    pub(super) fn short_of(&self, radius: f64) -> Option<Short> {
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
pub(super) enum Short {
    /// It was written so.
    Written,
    /// The stock's edge or another part cuts its run short.
    CutShort,
}

/// A band whose area is nowhere less than this, mm², is none: what the
/// rounding of two outlines that run along each other leaves.
pub(super) const SLIVER_AREA: f64 = 0.01;

/// Of what is left between two outlines that run along each other, what is
/// thinner than this is the rounding of each, mm: a curved wall thinned
/// once for one shape and once for another leaves hairlines along it, long
/// enough to pass [`SLIVER_AREA`].
pub(super) const SLIVER_WIDTH: f64 = 0.05;

/// What of band `index`'s area the bands before it in the same step do not
/// clear down to its start: where a pocket, cutting band by band, expects
/// the material above the band to be gone before it runs. All of it for a step
/// that does not clear areas, as a contour does not.
pub(super) fn uncovered(bands: &[Band], index: usize, clears_areas: bool) -> Vec<Region> {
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

/// What is said of a pass that finishes walls held to its row's stepdown,
/// taking `allowance` off them, more than a light cut for its tool, where
/// that made it take more passes.
pub(super) fn held_finish(tool: &Tool, allowance: f64, step: f64) -> String {
    format!(
        "\"{}\" finishes the walls {} mm at a time: the {} mm it takes off them is more than a tenth of its {} mm width.",
        tool.name,
        num((step * 1000.0).round() / 1000.0),
        num(allowance),
        num(tool.diameter)
    )
}

/// Why `tool` cannot cut with `cutting`, its row with the step's own
/// numbers, where its stepdown is no number above 0: a stepdown of 0 would
/// take passes without end, and one below 0 or of no number the whole
/// depth in one pass. `None` for a stepdown above 0. Every row the build
/// takes passes here, whatever the tool and the step.
pub(super) fn stepdown_refused(tool: &Tool, cutting: &CuttingSettings) -> Option<String> {
    let stepdown = cutting.stepdown;
    if stepdown.is_finite() && stepdown > 0.0 {
        return None;
    }
    let set = if stepdown.is_finite() {
        // A hair below 0 reads as 0, not as -0.
        let mm = match num(stepdown).as_str() {
            "-0" => "0".to_string(),
            mm => mm.to_string(),
        };
        format!("a stepdown of {mm} mm")
    } else {
        "a stepdown that is not a number".to_string()
    };
    Some(format!(
        "\"{}\" is set to {set}. A stepdown must be greater than 0.",
        tool.name
    ))
}

/// The smallest upright rectangle around some regions, as `[x0, y0, x1, y1]`.
pub(super) fn extent(regions: &[Region]) -> Option<[f64; 4]> {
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
    /// The inlay's clearances and tabs, its safe height the one the tool
    /// travels at as the material is held.
    pub(super) fn setup(&self) -> Setup {
        let setup = Setup::of(self.project, self.step);
        Setup { safe_height: self.travel.unwrap_or(setup.safe_height), ..setup }
    }

    /// Depth gained per mm of travel as an end mill ramps down into what
    /// this file cuts: the stock, or the material of the plug or insert.
    pub(super) fn ramp_slope(&self) -> f64 {
        self.setup().ramp_slope_for(self.project, self.material)
    }

    /// An empty path that travels and plunges at the inlay's heights.
    pub(super) fn path(&self) -> PathBuilder {
        let setup = self.setup();
        PathBuilder::new(setup.safe_height).with_clearance(setup.plunge_clearance)
    }

    /// Looks up a tool for the step and checks it can do the work: right kind,
    /// cutting settings for the material, speed within the machine's range and
    /// cutting edges long enough for the depth.
    pub(super) fn tool(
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
        if let Some(why) = stepdown_refused(tool, &cutting) {
            self.errors.push(why);
            return None;
        }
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

pub(super) fn outlines(regions: &[Region]) -> Vec<Vec<Point>> {
    regions.iter().flat_map(|r| r.rings().cloned()).collect()
}

pub(super) fn vbit_shape(vbit: &Tool) -> (f64, f64) {
    (
        (vbit.tip_angle.unwrap_or(90.0) / 2.0).to_radians(),
        vbit.tip_diameter.unwrap_or(0.0) / 2.0,
    )
}

/// How much wider than the tool the material counted as gone above a start
/// depth is, mm: on each side, as far as the file's path may lie off the
/// track it was made from, by the arcs fitted to it, the points left out of
/// it and the rounding of its places.
pub(super) const ROUNDING_ROOM: f64 = 2.0 * (ARC_FIT_TOLERANCE + THIN_TOLERANCE + 0.001);

/// The bit of a chamfer as its section sees it. `None` for a tool that does
/// not shape an edge.
pub(super) fn edge_bit(bit: &Tool) -> Option<EdgeBit> {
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

/// Why a ball end mill, `tool`, will not do for `task` where it asks for
/// `what`: of the operations only a contour and finishing to the model cut
/// with one. `None` for any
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

pub(super) fn checked_tool<'a>(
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
            match task {
                Task::Finish(_) => super::finish::not_a_ball(t),
                _ => ball_refused(t, task, what),
            }
            .unwrap_or_else(|| format!("\"{}\" is not {what}.", t.name)),
        ),
        Some(_) => {}
    }
    tool.filter(|t| t.kind == kind)
}

pub(super) fn material_name(material: &Material) -> &str {
    material.key()
}
