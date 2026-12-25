use super::*;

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

impl ModelHole {
    /// What refuses `tool`, wider than the hole, which cuts into the part round it.
    fn too_wide(&self, tool: &Tool) -> Option<String> {
        use crate::heights::{capital, shapes_named};
        (tool.diameter > self.diameter + HOLE_SIZE_TOLERANCE).then(|| {
            format!(
                "{} a hole {} mm wide, and \"{}\" is {} mm: it would cut into the part round it. Choose one no wider than the hole.",
                capital(&shapes_named(&self.shapes, "is", "are")),
                cents(self.diameter),
                tool.name,
                num(tool.diameter)
            )
        })
    }

    /// What the cutting edges of `tool` have to reach, as a drawn drilling
    /// holds them: a drill's from where it starts to feed, `clearance` above the
    /// start, an end mill's the whole depth.
    fn reach(&self, tool: &Tool, clearance: f64) -> f64 {
        if tool.kind == ToolKind::FlatEnd {
            self.bottom
        } else {
            self.bottom - (self.start - clearance).max(0.0)
        }
    }

    /// What refuses the hole where the edges of `tool` are too short for it.
    fn past_the_edges(&self, tool: &Tool, clearance: f64) -> Option<String> {
        use crate::heights::{capital, shapes_named};
        let reach = self.reach(tool, clearance);
        let flutes = tool.flute_length.filter(|flutes| reach > *flutes)?;
        Some(format!(
            "{} drilled {} mm deep{}, but the cutting edges of \"{}\" are only {} mm long.",
            capital(&shapes_named(&self.shapes, "is", "are")),
            cents(self.bottom),
            if reach < self.bottom {
                format!(", {} mm of it below where the drill starts to feed", cents(reach))
            } else {
                String::new()
            },
            tool.name,
            num(flutes)
        ))
    }

    /// And where the shank of a drill, wider than it drills, would go into it.
    fn past_the_neck(&self, tool: &Tool, clearance: f64) -> Option<String> {
        use crate::heights::{capital, shapes_named};
        let neck = neck_of(tool).filter(|neck| self.reach(tool, clearance) > *neck)?;
        Some(format!(
            "{} drilled {} mm deep, but \"{}\" is as wide as its shank, {} mm, from {} mm up.",
            capital(&shapes_named(&self.shapes, "is", "are")),
            cents(self.bottom),
            tool.name,
            num(tool.shank_diameter),
            num(neck)
        ))
    }
}

/// To the hundredth, as a drilling's lengths are said.
fn cents(v: f64) -> String {
    num((v * 100.0).round() / 100.0)
}

/// How far over its tip a drill is as wide as its shank, where that is wider
/// than it drills: from the shoulder up, or from its cutting edges where that
/// is not typed. None of a drill no wider there, and of an end mill.
fn neck_of(tool: &Tool) -> Option<f64> {
    let wider = tool.kind == ToolKind::Drill && tool.shank_diameter > tool.diameter + 1e-9;
    tool.shoulder_length.or(tool.flute_length).filter(|_| wider)
}

/// The holes of a drilling tied to the model, worked out for a tool.
#[derive(Default)]
struct ModelHoles {
    holes: Vec<ModelHole>,
    /// The flat-bottomed ones a drill leaves its point in.
    flat_with_a_drill: Vec<u32>,
    /// What is said of a shape, and whether it is worth checking.
    said: Vec<(bool, String)>,
    /// The shapes that are not drilled, each with why, which refuses the step.
    refused: Vec<DrilledHole>,
}

/// Where `tool` drills the shapes `shapes` of `step`, tied to the model, and
/// how deep its tip goes in each, whatever its length and its width.
///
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
///
/// A shape that gives no hole's width is not drilled, and the step is
/// refused saying which, as [`super::thread::thread_tied`] refuses it.
fn model_holes(project: &Project, step: &Step, shapes: &[TiedShape], tool: &Tool) -> ModelHoles {
    use crate::project::HoleEnd;
    let setup = Setup::of(project, step);
    let thickness = project.base.thickness;
    let leave = step.from_model.as_ref().map_or(0.0, |f| f.leave);
    let Tip { mill, point } = Tip::of(Some(tool));
    // To a thousandth, upwards, as the file is written: rounded there a cut
    // right through could end a hair above what it is said to cut.
    let upwards = |v: f64| (v * 1000.0 - 1e-6).ceil() / 1000.0;

    let ModelHoles { mut holes, mut flat_with_a_drill, mut said, mut refused } = ModelHoles::default();
    // How steep a drill's point is: the tangent of its half-angle.
    let steep_d = (tool.tip_angle.unwrap_or(118.0) / 2.0)
        .to_radians()
        .tan();
    let on_the_bottom = |depth: f64| depth >= thickness - crate::heights::ON_THE_BOTTOM;
    for s in shapes {
        let n = s.shape;
        let not_drilled = |bottom: f64, through: bool, why: String| DrilledHole { shape: n, at: Hole::of(&s.region).at, bottom, through, refused: vec![why] };
        // Said as a tied thread says it: the step is refused, so that no
        // file is written with a hole missing from it.
        let Some(hole) = s.feature.hole else {
            let (bottom, through) = asked_of(&s.cut, thickness, setup.through_cut);
            let why = format!("Shape {n} is a hole whose width the part does not give, so it is not drilled.");
            refused.push(not_drilled(bottom, through, why));
            continue;
        };
        let start = s.cut.start;
        // A depth typed: where the hole ends in place of the part's.
        let typed = step.from_model.as_ref().and_then(|tie| tie.depth_of(n)).and(s.cut.depth);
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
                    refused.push(not_drilled(full, false, format!(
                        "Shape {n} has its flat floor on the stock's bottom, and is no hole right through: drilled to it, the tool would cut through the stock there. Leave material above the floors, or make the stock thicker."
                    )));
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
                    refused.push(not_drilled(tip.unwrap_or(full), false, format!(
                        "Shape {n} ends in a point on the stock's bottom: drilled to it, the tool would cut through the stock there. Leave material above the floors, or make the stock thicker."
                    )));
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
            refused.push(not_drilled(bottom, through, format!(
                "Shape {n} starts {} mm deep, and the {} would go only {} mm deep in it.",
                cents(start),
                if mill { "end mill" } else { "drill" },
                cents(bottom)
            )));
            continue;
        }
        let at = Hole::of(&s.region).at;
        let alike = |h: &&mut ModelHole| {
            distance(h.at, at) <= SAME_CENTRE && (h.diameter - hole.diameter).abs() <= HOLE_SIZE_TOLERANCE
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
    ModelHoles { holes, flat_with_a_drill, said, refused }
}

/// A drilling tied to the model: a hole for each of its shapes, as
/// [`model_holes`] has them, in pecks as [`drill`] takes them.
pub(super) fn drill_tied(ctx: &mut Context, shapes: &[TiedShape], pause: u32, tool_id: Option<&str>) -> Option<Cut> {
    use crate::heights::{capital, shapes_named};
    let setup = ctx.setup();
    let thickness = ctx.project.base.thickness;
    let leave = ctx.step.from_model.as_ref().map_or(0.0, |f| f.leave);
    let chosen = tool_id.and_then(|id| ctx.project.tools.iter().find(|t| t.id == id));
    let Tip { mill, point } = Tip::of(chosen);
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
    let ModelHoles { mut holes, flat_with_a_drill, said, refused } = model_holes(ctx.project, ctx.step, shapes, tool);
    ctx.errors.extend(refused.into_iter().flat_map(|hole| hole.refused));
    ctx.errors.extend(holes.iter().filter_map(|hole| hole.too_wide(tool)));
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
    // What the cutting edges have to reach, hole by hole: the deepest is said.
    let reach_of = |h: &ModelHole| h.reach(tool, setup.plunge_clearance);
    let deepest = holes.iter().max_by(|a, b| reach_of(a).total_cmp(&reach_of(b)))?;
    if let Some(why) = deepest.past_the_edges(tool, setup.plunge_clearance) {
        ctx.errors.push(why);
        return None;
    }
    // Above its cutting edges a drill is as wide as its shank from the
    // shoulder up: below the surface only the user knows how wide the material
    // above a hole is gone.
    if let Some(neck) = neck_of(tool) {
        let into = holes.iter().filter(|h| reach_of(h) > neck).max_by(|a, b| a.bottom.total_cmp(&b.bottom));
        if let Some(why) = into.and_then(|hole| hole.past_the_neck(tool, setup.plunge_clearance)) {
            ctx.errors.push(why);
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

/// How far a drill comes back down short of where it stopped cutting, after
/// a lift out of the hole, mm: chips that fell in lie on the bottom.
pub(super) const PECK_BACK_OFF: f64 = 0.5;

/// A drawn hole whose outline lies within this of a circle is one, mm.
const ROUND_TOLERANCE: f64 = 0.1;

/// A hole drawn within this of the drill's width is drawn at its size, mm.
pub(super) const HOLE_SIZE_TOLERANCE: f64 = 0.05;

/// The length of a drill's point: how far its tip is below where it cuts
/// its full width.
fn drill_point(drill: &Tool) -> f64 {
    let half = (drill.tip_angle.unwrap_or(118.0) / 2.0).to_radians();
    drill.diameter / 2.0 / half.tan()
}

/// What of the tool of a drilling its holes' depths hang on.
#[derive(Debug, Clone, Copy)]
struct Tip {
    /// A flat end mill stands in for the drill.
    mill: bool,
    /// How long the drill's point is, mm: 0 of an end mill, which has none.
    point: f64,
}

impl Tip {
    fn of(tool: Option<&Tool>) -> Tip {
        Tip {
            mill: tool.is_some_and(|t| t.kind == ToolKind::FlatEnd),
            point: tool.filter(|t| t.kind == ToolKind::Drill).map_or(0.0, drill_point),
        }
    }
}

/// How deep a drilling of drawn shapes is asked to go, all its holes alike.
#[derive(Debug, Clone, Copy)]
struct DrawnHoles {
    /// The depth typed, of no account right through the stock.
    asked: f64,
    start: f64,
    through: bool,
    full_width: bool,
}

impl DrawnHoles {
    /// How deep the tip ends. A hole through the stock is full width at the
    /// bottom: the point goes its own length further, as it does below a
    /// depth given for the full width.
    fn bottom(&self, thickness: f64, through_cut: f64, point: f64) -> f64 {
        if self.through {
            // To a thousandth, upwards, as the file is written: rounded there
            // it could end a hair below what it is said to cut.
            ((thickness + through_cut + point) * 1000.0 - 1e-6).ceil() / 1000.0
        } else if self.full_width {
            self.asked + point
        } else {
            self.asked
        }
    }

    /// What the cutting edges have to reach. A drill's only meet the material it
    /// drills. In holes that start below the surface that is taken from
    /// where it starts to feed, the plunge height above the start, and not
    /// from the start itself: material left standing higher than that is run
    /// into at full speed, which the simulation of the stock reports, but
    /// material standing lower is drilled without a word. The build's check is
    /// the only one for it: the simulation sees a hole the drill's own pecks
    /// have opened, and no material above its cutting edges. An end mill's are
    /// held to the whole depth, as in any other cut.
    fn reach(&self, bottom: f64, mill: bool, clearance: f64) -> f64 {
        if mill { bottom } else { bottom - (self.start - clearance).max(0.0) }
    }

    /// What refuses holes whose tip ends `bottom` deep, against the stock and
    /// where they start. A depth at or past the stock's own is refused before
    /// this ([`too_deep::past_the_stock`]).
    fn refused(&self, bottom: f64, thickness: f64) -> Option<String> {
        let cents = |v: f64| num((v * 100.0).round() / 100.0);
        if !self.through && bottom >= thickness {
            return Some(format!(
                "The holes are full width down to {} mm and the drill's point goes on to {} mm, but the stock is only {} mm thick. To cut right through, choose \"through the stock\".",
                num(self.asked),
                cents(bottom),
                num(thickness)
            ));
        }
        (self.start >= bottom.min(thickness)).then(|| {
            format!(
                "The holes start {} mm deep, but {}. Start them higher.",
                num(self.start),
                if self.through {
                    format!("the stock is only {} mm thick", num(thickness))
                } else {
                    format!("they go only {} mm deep", cents(bottom))
                }
            )
        })
    }
}

/// A hole of a drilling as its shape has it, before there is a file.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DrilledHole {
    pub(crate) shape: u32,
    pub(crate) at: Point,
    /// How deep the tool's tip goes, mm; of one refused before that is worked
    /// out, how deep the step asks for it.
    pub(crate) bottom: f64,
    /// Right through the stock.
    pub(crate) through: bool,
    /// What the build refuses the hole in, or the whole drilling, word for word.
    pub(crate) refused: Vec<String>,
}

/// Where the drilling `step` of `project`, the project as the material lies at
/// it, would drill each of its shapes with `tool` in the place of its own, and
/// how deep: in the order it names them, each once, two on one centre with the
/// one hole they are. A shape the build leaves out has none, but where it
/// leaves out all of them: that refuses the step.
///
/// What a build refuses for a hole or its shape is with that hole, as a
/// drilling of it alone would be refused, and what it refuses for the depth
/// or the tool of all of them is with each: in the order it asks, to where it
/// stops. Not asked is which row the tool is cut by. Fails with what refuses
/// the step whatever its depths and its tool, and leaves its shapes no place.
pub(crate) fn drilled_holes(project: &Project, step: &Step, tool: &Tool) -> Result<Vec<DrilledHole>, Vec<String>> {
    let (Task::Drill { depth, depth_of, start_depth, .. }, Some(design)) = (&step.task, &project.design) else {
        return Ok(Vec::new());
    };
    let mut ids: Vec<u32> = Vec::new();
    for id in &step.region_ids {
        if !ids.contains(id) {
            ids.push(*id);
        }
    }
    if step.from_model.is_some() {
        let holes = tied_holes(project, step, &ids, tool)?;
        return Ok(ids.iter().filter_map(|id| holes.iter().find(|hole| hole.shape == *id).cloned()).collect());
    }
    let refused = crate::heights::refusals(project, step);
    if !refused.is_empty() {
        return Err(refused);
    }
    let (thickness, setup) = (project.base.thickness, Setup::of(project, step));
    let drawn = DrawnHoles { asked: depth.unwrap_or(0.0), start: *start_depth, through: depth.is_none(), full_width: *depth_of == DrillDepth::FullWidth };
    let Tip { mill, point } = Tip::of(Some(tool));
    let bottom = drawn.bottom(thickness, setup.through_cut, point);
    // In the order a build asks: the first two are said together.
    let past = depth.filter(|depth| *depth >= thickness).map(|depth| too_deep::past_the_stock(depth, thickness, None, true));
    let mut refused: Vec<String> = past.into_iter().collect();
    let drills_none = no_drill(project, step, tool);
    if drills_none.is_empty() {
        let reach = drawn.reach(bottom, mill, setup.plunge_clearance);
        refused.extend(too_deep::holes_past_the_edges(tool, bottom, reach));
        if refused.is_empty() {
            refused.extend(drawn.refused(bottom, thickness));
        }
        if let (true, Some(neck)) = (refused.is_empty(), neck_of(tool).filter(|neck| reach > *neck)) {
            refused.push(too_deep::holes_past_the_neck(tool, bottom, neck));
        }
    }
    refused.extend(drills_none);
    let holes = holes_in_order(&design.placed_regions(&ids));
    let of = |shape: u32| {
        let own = Hole::of(design.placed_regions(&[shape]).first()?).at;
        // Of shapes with one centre, the one hole that is drilled.
        let at = holes.iter().map(|hole| hole.at).find(|at| distance(*at, own) <= SAME_CENTRE).unwrap_or(own);
        Some(DrilledHole { shape, at, bottom, through: drawn.through, refused: refused.clone() })
    };
    Ok(ids.into_iter().filter_map(of).collect())
}

/// What refuses `tool` for `step`, a drilling, where it drills none.
fn no_drill(project: &Project, step: &Step, tool: &Tool) -> Vec<String> {
    let mut errors = Vec::new();
    if !matches!(tool.kind, ToolKind::Drill | ToolKind::FlatEnd) {
        let with_it = Project { tools: vec![tool.clone()], ..project.clone() };
        checked_tool(&with_it, &step.task, Some(&tool.id), ToolKind::Drill, "a drill or an end mill", &mut errors);
    }
    errors
}

/// How deep `cut` is asked to go by itself, no tool in it, and whether through.
fn asked_of(cut: &crate::heights::ShapeCut, thickness: f64, through_cut: f64) -> (f64, bool) {
    (cut.depth.unwrap_or(thickness + through_cut).max(0.0), cut.through)
}

/// [`drilled_holes`] of a step tied to the model, in no order. Each shape is
/// asked for itself where the build stops at the first that is refused.
fn tied_holes(project: &Project, step: &Step, ids: &[u32], tool: &Tool) -> Result<Vec<DrilledHole>, Vec<String>> {
    let (thickness, setup) = (project.base.thickness, Setup::of(project, step));
    let (cuts, mut holes) = cuts_and_refused(project, step, ids)?;
    let place = |shape: u32| Some(Hole::of(project.design.as_ref()?.placed_regions(&[shape]).first()?).at);
    let refused_so = |cut: &crate::heights::ShapeCut, refused: Vec<String>| {
        let (bottom, through) = asked_of(cut, thickness, setup.through_cut);
        Some(DrilledHole { shape: cut.shape, at: place(cut.shape)?, bottom, through, refused })
    };
    let laid: Vec<_> = cuts.iter().map(|cut| tied_shapes(project, step, std::slice::from_ref(cut))).collect();
    if holes.is_empty() && laid.iter().all(Result::is_err) {
        // Nothing else is left, which refuses the step.
        return Ok(cuts.iter().zip(laid).filter_map(|(cut, laid)| refused_so(cut, laid.err()?)).collect());
    }
    let shapes: Vec<TiedShape> = laid.into_iter().flatten().flat_map(|(shapes, _)| shapes).collect();
    let drills_none = no_drill(project, step, tool);
    if !drills_none.is_empty() {
        holes.extend(shapes.iter().filter_map(|shape| refused_so(&shape.cut, drills_none.clone())));
        return Ok(holes);
    }
    let found = model_holes(project, step, &shapes, tool);
    holes.extend(found.refused);
    for hole in found.holes {
        let clearance = setup.plunge_clearance;
        let why = hole.too_wide(tool).or_else(|| hole.past_the_edges(tool, clearance)).or_else(|| hole.past_the_neck(tool, clearance));
        let refused: Vec<String> = why.into_iter().collect();
        holes.extend(hole.shapes.iter().map(|shape| DrilledHole { shape: *shape, at: hole.at, bottom: hole.bottom, through: hole.through, refused: refused.clone() }));
    }
    Ok(holes)
}

/// How the shapes `ids` of `step`, tied to the model, are cut, and those that
/// are refused a cut, each in its own lines, as deep as is typed for it or as
/// the part has it. Fails where the step is refused for more than its shapes'
/// cuts, and where one of them is not in the drawing, in the build's lines.
#[allow(clippy::type_complexity)]
fn cuts_and_refused(project: &Project, step: &Step, ids: &[u32]) -> Result<(Vec<crate::heights::ShapeCut>, Vec<DrilledHole>), Vec<String>> {
    use crate::heights::{refusals, shape_cuts, ON_THE_BOTTOM};
    let all = match shape_cuts(project, step) {
        Ok(cuts) => return Ok((cuts, Vec::new())),
        Err(all) if !refusals(project, step).is_empty() => return Err(all),
        Err(all) => all,
    };
    let thickness = project.base.thickness;
    let of = |ids: Vec<u32>| Step { region_ids: ids, ..step.clone() };
    let (mut cut, mut refused) = (Vec::new(), Vec::new());
    for &shape in ids {
        let Err(why) = shape_cuts(project, &of(vec![shape])) else {
            cut.push(shape);
            continue;
        };
        let design = project.design.as_ref();
        let feature = design.and_then(|d| d.regions.iter().find(|r| r.id == shape)?.feature.as_ref());
        let lies = design.and_then(|d| d.placed_regions(&[shape]).into_iter().next());
        let (Some(feature), Some(lies)) = (feature, lies) else {
            return Err(all);
        };
        let floor = feature.hole.and_then(|hole| hole.tip).unwrap_or(feature.floor);
        let (bottom, through) = match step.from_model.as_ref().and_then(|tie| tie.depth_of(shape)) {
            Some(depth) => (depth, depth >= thickness - ON_THE_BOTTOM),
            None if floor <= ON_THE_BOTTOM => (thickness + Setup::of(project, step).through_cut, true),
            None => ((thickness - floor).max(0.0), false),
        };
        refused.push(DrilledHole { shape, at: Hole::of(&lies).at, bottom, through, refused: why });
    }
    // The others together: where one starts may hang on another.
    let cuts = shape_cuts(project, &of(cut)).map_err(|_| all)?;
    Ok((cuts, refused))
}

/// Shapes whose centres are within this are drilled as one hole, mm.
const SAME_CENTRE: f64 = 0.01;

/// One hole of a drilling.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Hole {
    /// The centre of area of the shape's outline.
    pub(super) at: Point,
    /// The nearest and the furthest the outline comes to it: the same for
    /// a circle.
    near: f64,
    far: f64,
    /// Whether the centre lies within the outline: not so for a shape bent
    /// round it, like a C.
    pub(super) inside: bool,
    /// Whether the centre lies in a hole of the shape's own, as a ring's or
    /// a frame's does.
    pub(super) hollow: bool,
}

impl Hole {
    pub(super) fn of(region: &Region) -> Hole {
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

    pub(super) fn is_round(&self) -> bool {
        self.far - self.near <= ROUND_TOLERANCE
    }

    /// The width it is drawn at, for a round one.
    pub(super) fn drawn(&self) -> f64 {
        self.near + self.far
    }
}

/// A circle of radius `r` round `centre`, as a region that holds all of it.
pub(super) fn disc(centre: Point, r: f64) -> Region {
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
pub(super) fn holes_in_order(regions: &[Region]) -> Vec<Hole> {
    let mut left: Vec<Hole> = Vec::new();
    for hole in regions.iter().map(Hole::of) {
        if left.iter().all(|other| distance(other.at, hole.at) > SAME_CENTRE) {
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
pub(super) fn some_of(n: usize, all: usize, one: &str, many: &str) -> String {
    match (n, all) {
        (1, 1) => format!("The {one} is"),
        (n, all) if n == all => format!("The {many} are"),
        (1, _) => format!("One of the {many} is"),
        (n, _) => format!("{n} of the {many} are"),
    }
}

/// How a drilling's holes are made, beside its depth and its tool.
#[derive(Debug, Clone, Copy)]
pub(super) struct Drilling {
    /// How deep the holes start, where the material above is gone already.
    pub(super) start: f64,
    /// Right through the stock.
    pub(super) through: bool,
    /// The depth is that of the hole at its full width, not of the point.
    pub(super) full_width: bool,
    /// Seconds the tool waits out of the hole between two pecks.
    pub(super) pause: u32,
}

/// A drilling: a drill taken straight down at the centre of each shape, to
/// the step's depth or right through the stock, in pecks of the cutting
/// row's depth per pass with a lift out of the hole between them, and a
/// wait there when asked for. The holes start `start` deep, where the material
/// above is gone already. A flat end mill may stand in for the drill: it
/// has no point, and leaves a flat floor.
pub(super) fn drill(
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
    let Tip { mill, point } = Tip::of(chosen);
    // Called by what it is, in what the file says of it.
    let what = if mill { "end mill" } else { "drill" };
    let drawn = DrawnHoles { asked: ctx.depth, start, through, full_width };
    let bottom = drawn.bottom(thickness, setup.through_cut, point);
    let reach = drawn.reach(bottom, mill, setup.plunge_clearance);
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
    ctx.errors.extend(too_deep::holes_past_the_edges(tool, bottom, reach));
    if !ctx.errors.is_empty() || regions.is_empty() {
        return None;
    }
    if let Some(why) = drawn.refused(bottom, thickness) {
        ctx.errors.push(why);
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

    ctx.notes.extend(crate::axis::crown_said(ctx.project, ctx.step));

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
                ctx.errors.push(too_deep::holes_past_the_neck(tool, bottom, neck));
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
