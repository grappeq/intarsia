//! "Finish to the model": a part's slopes and curves gone over with a ball end
//! mill ([`crate::finish_step`]).
//!
//! The path is that of [`crate::finish::passes`], worked out over each part's
//! triangles as they lie in the stock, and is written point by point as it was
//! laid ([`Program::as_laid`]): it keeps off the part by hardly more than what
//! the file's thousandths use up. A way between two passes that stays on the
//! surface is cut like a pass; any other goes up to the safe height, over, and
//! down. What stands over the path is asked of the stock as the steps before
//! left it ([`super::over_the_path`]).

use super::over_the_path::{past_the_edges, OverThePath};
use super::*;
use crate::finish::left::{Left, Why};
use crate::finish::passes::{self, lay, Asked, Kind, Pass, Refused, Way};
use crate::finish::pick;
use crate::finish_step::{Along, Finish};
use crate::geom::length;
use crate::model::{Model, Triangle};
use crate::toolpath::P3;

/// What refuses a step that holds none of a part's shapes.
pub(super) const NO_PART: &str =
    "Finishing to the model goes over a part's shapes: choose the part's outline, or its sloped or curved faces.";

/// What refuses a step whose tie to the model says a depth, a start or
/// material to leave: it has none, and none is passed over in silence.
pub(super) const OF_ITS_OWN: &str =
    "Finishing goes down to the part itself: it takes no start, no greatest depth and no material left on the part. Take them out.";

/// What is said where the stock at the step's place is not known.
pub(super) const STOCK_NOT_KNOWN: &str =
    "The stock as it stands at this step's place in the list is not known here, so how much material stands over the slope was not measured. The tool comes down slowly from the stock's surface.";

/// Why `tool` cannot finish a part, in words. None for a ball end mill.
pub(super) fn not_a_ball(tool: &Tool) -> Option<String> {
    let why = match tool.kind {
        ToolKind::BallEnd => return None,
        ToolKind::FlatEnd => "a flat end mill, which leaves steps on a slope",
        ToolKind::VBit => "a V-bit, which leaves grooves on a slope",
        ToolKind::CornerRound => "a corner-rounding bit, which shapes only edges",
        ToolKind::Drill => "a drill, which cuts only straight down",
        ToolKind::ThreadMill => "a thread mill, which cuts only threads",
    };
    Some(format!("\"{}\" is {why}: finishing to the model takes a ball end mill.", tool.name))
}

/// Shapes of one part that are gone over together: its outline, for all of it,
/// or single faces of it.
struct Over {
    model: u32,
    /// The part's outline, where the drawing has it.
    outline: Option<u32>,
    shapes: Vec<u32>,
    /// The step holds the outline itself.
    all: bool,
}

/// The shapes `ids` by the part they are of, in the step's order.
fn by_part(design: &crate::project::Design, ids: impl Iterator<Item = u32>) -> Vec<Over> {
    let mut out: Vec<Over> = Vec::new();
    for id in ids {
        let feature = design.regions.iter().find(|r| r.id == id).and_then(|r| r.feature.as_ref());
        let Some(feature) = feature.filter(|f| !f.lost) else { continue };
        let all = feature.kind == FeatureKind::Outline;
        let outline = if all { Some(id) } else { owning_outline(design, id, feature.model) };
        match out.iter_mut().find(|over| over.model == feature.model && over.outline == outline) {
            Some(over) => {
                over.all |= all;
                over.shapes.push(id);
            }
            None => out.push(Over { model: feature.model, outline, shapes: vec![id], all }),
        }
    }
    out
}

impl Over {
    /// Which triangles of `part`, the part as it lies, are the shapes'.
    fn triangles(&self, design: &crate::project::Design, part: &[Triangle], thickness: f64) -> Vec<usize> {
        let feature = |id: u32| design.regions.iter().find(|r| r.id == id).and_then(|r| r.feature.as_ref());
        if let (true, Some(own)) = (self.all, self.outline) {
            // A file of several bodies has an outline to each.
            let bodies = design.regions.iter().filter(|r| {
                r.id != own && r.feature.as_ref().is_some_and(|f| f.model == self.model && f.kind == FeatureKind::Outline && !f.lost)
            });
            let outer = |id: u32| -> Vec<Region> { design.placed_regions(&[id]).into_iter().map(|r| Region::new(r.outer)).collect() };
            let its = outer(own);
            let bodies: Vec<Region> = bodies.flat_map(|r| outer(r.id)).collect();
            if bodies.is_empty() {
                return (0..part.len()).collect();
            }
            let within: Vec<Region> = bodies.into_iter().filter(|b| total_area(std::slice::from_ref(b)) < total_area(&its)).collect();
            return pick::inside(part, &its, &within);
        }
        let mut all: Vec<usize> = Vec::new();
        for &id in &self.shapes {
            let Some(face) = feature(id) else { continue };
            all.extend(pick::seen_in(part, &design.placed_regions(&[id]), face.floor, face.top.unwrap_or(thickness)));
        }
        all.sort_unstable();
        all.dedup();
        all
    }

    /// Where everything is gone over: inside the shapes seen from above.
    fn area(&self, design: &crate::project::Design) -> Vec<Region> {
        match (self.all, self.outline) {
            (true, Some(own)) => design.placed_regions(&[own]).into_iter().map(|r| Region::new(r.outer)).collect(),
            _ => union(&design.placed_regions(&self.shapes)),
        }
    }

    /// "Shape 13, the part's outline, has": how a sentence of it begins.
    fn has(&self) -> String {
        match (self.all, self.outline) {
            (true, Some(own)) => format!("Shape {own}, the part's outline, has"),
            _ => format!("{} {}", crate::heights::capital(&crate::heights::list_of_shapes(&self.shapes)), if self.shapes.len() == 1 { "has" } else { "have" }),
        }
    }
}

/// The shapes a step holds of one part, with all the passes over them are
/// worked out from: for the step's file, and for the check on it
/// (`crate::timeline`), which asks the same of the file as it is written.
pub(crate) struct Faces {
    over: Over,
    /// The part as it lies, all its triangles.
    part: Vec<Triangle>,
    /// Which of them are the shapes'.
    shapes: Vec<usize>,
    within: Vec<Region>,
    keep_out: Vec<Region>,
    radius: f64,
    lowest: f64,
}

/// What `step`, a finishing with a ball of `radius`, holds of each part by its
/// shapes `ids`, in the order of its shapes. A part not at hand is left out.
pub(crate) fn faces(project: &crate::project::Project, step: &crate::project::Step, ids: impl Iterator<Item = u32>, parts: &Parts, radius: f64) -> Vec<Faces> {
    let Some(design) = project.design.as_ref() else { return Vec::new() };
    let thickness = project.base.thickness;
    let its = by_part(design, ids).into_iter().filter_map(|over| {
        let model = design.models.iter().find(|m| m.id == over.model).and_then(|m| parts.of(m))?;
        let part: Vec<Triangle> = [Model::triangles(model), model.standing()].concat();
        let shapes = over.triangles(design, &part, thickness);
        let within = over.area(design);
        let others = others_than(design, over.outline, over.model);
        let keep_out = if others.is_empty() { others } else { offset(&others, radius) };
        // As low as a pocket down to the part goes.
        let lowest = Setup::of(project, step).tab_thickness.max(2.0 * crate::levels::SAME);
        Some(Faces { over, part, shapes, within, keep_out, radius, lowest })
    });
    its.collect()
}

impl Faces {
    /// The placed model they are of, by its id.
    pub(crate) fn model(&self) -> u32 {
        self.over.model
    }

    /// The passes to lay over them, or to look for, as `how` says. `zero` is
    /// where the file counts from, heights above the stock's bottom.
    pub(crate) fn asked(&self, how: &Finish, zero: P3) -> Asked<'_> {
        Asked {
            part: &self.part,
            shapes: &self.shapes,
            everything: how.everything.then_some(&self.within),
            along: match how.along {
                Along::X => passes::Along::X,
                Along::Y => passes::Along::Y,
            },
            ridge: how.ridge,
            radius: self.radius,
            lowest: self.lowest,
            keep_out: &self.keep_out,
            tolerance: passes::TOLERANCE,
            zero,
        }
    }
}

/// What refuses a part the passes cannot be worked out over.
fn refused(why: Refused, how: &Finish, tool: &Tool) -> String {
    match why {
        Refused::Number => format!(
            "The passes cannot be worked out: check the ridge ({} mm), the diameter of \"{}\" ({} mm) and the part's place.",
            num(how.ridge),
            tool.name,
            num(tool.diameter)
        ),
        Refused::TooMany { .. } => format!(
            "A ridge of {} mm with \"{}\" takes more passes over so large a part than can be worked out. Set a higher ridge, take a larger ball, or finish fewer faces in one step.",
            num(how.ridge),
            tool.name
        ),
    }
}

/// How fast the tool may go from one place to the next: at `feed`, and where
/// that would take it down faster than `plunge`, slower. In whole mm a minute,
/// so that a file does not say a speed anew at every point.
fn going(from: P3, to: P3, feed: f64, plunge: f64) -> f64 {
    let down = from[2] - to[2];
    if down <= 0.0 {
        return feed;
    }
    let long = length(distance([from[0], from[1]], [to[0], to[1]]), down);
    feed.min((plunge * long / down).floor().max(plunge))
}

/// Finishes the shapes `cuts` are of, as `how` says. `zero` is where the file
/// counts from, in the frame of the stock.
///
/// The part of each of the shapes is at hand here, lying where the project
/// places it: a step is refused before this where one is not.
pub(super) fn finish(ctx: &mut Context, cuts: &[crate::heights::ShapeCut], how: &Finish, parts: &Parts, zero: P3) -> Option<Cut> {
    let (tool, cutting) = ctx.tool(how.tool_id.as_deref(), ToolKind::BallEnd, "a ball end mill")?;
    // A stepover typed for the step would say another than the ridge does.
    if ctx.step.cut_overrides.get(&tool.id).is_some_and(|change| change.stepover.is_some()) {
        ctx.errors.push(format!(
            "A stepover is typed for \"{}\" in this step, and finishing works its own out from the ridge: take it out, and set the ridge.",
            tool.name
        ));
    }
    let own = ctx.step.from_model.as_ref().and_then(|tie| tie.to_model.as_ref());
    if own.is_some_and(|own| *own != crate::project::ToModel::default()) {
        ctx.errors.push(OF_ITS_OWN.into());
    }
    if cuts.is_empty() {
        if ctx.errors.is_empty() {
            ctx.errors.push(NO_PART.into());
        }
        return None;
    }
    let (able, left_out): (Vec<_>, Vec<_>) = cuts.iter().partition(|cut| cut.nothing_to_cut.is_none());
    let nothing = left_out.iter().filter_map(|cut| cut.nothing_to_cut.clone());
    if able.is_empty() {
        ctx.errors.extend(nothing);
    } else {
        ctx.warnings.extend(nothing.map(|why| format!("{why} It is left out.")));
    }
    if !ctx.errors.is_empty() {
        return None;
    }
    let project = ctx.project;
    let design = project.design.as_ref()?;
    let thickness = project.base.thickness;
    let radius = tool.diameter / 2.0;

    // The passes over each part, from the stock's bottom up.
    let mut laid: Vec<Pass> = Vec::new();
    let mut left: Vec<Left> = Vec::new();
    let mut without: Vec<String> = Vec::new();
    let mut area: Vec<Region> = Vec::new();
    let mut left_between: Vec<(u32, f64)> = Vec::new();
    for faces in faces(project, ctx.step, able.iter().map(|cut| cut.shape), parts, radius) {
        let its = match lay(&faces.asked(how, [zero[0], zero[1], zero[2] + thickness])) {
            Ok(its) => its,
            Err(why) => {
                let why = refused(why, how, tool);
                if !ctx.errors.contains(&why) {
                    ctx.errors.push(why);
                }
                continue;
            }
        };
        if its.passes.is_empty() {
            without.push(nothing_over(&faces.over, how, tool, &its.left));
            continue;
        }
        area.extend(faces.within);
        laid.extend(its.passes);
        for one in its.left {
            if one.why == Why::Rough && one.most > ROUGH * how.ridge {
                left_between.push((faces.over.model, one.most));
            }
            match left.iter_mut().find(|l| l.why == one.why) {
                Some(l) if l.most >= one.most => l.area += one.area,
                Some(l) => *l = Left { area: l.area + one.area, ..one },
                None => left.push(one),
            }
        }
    }
    if laid.is_empty() {
        ctx.errors.extend(without);
    } else {
        ctx.warnings.extend(without.into_iter().map(|why| format!("{why} It is left out.")));
    }
    if !ctx.errors.is_empty() {
        return None;
    }

    // The stock as it stands, where every step above could be done.
    let stock = ctx.stock.filter(|stock| stock.whole).map(|stock| stock.map);
    let mut over = stock.map(|map| OverThePath::new(map, tool));
    let mut deepest: f64 = 0.0;
    let mut path = ctx.path();
    path.start_tool(project.machine.first_tool, cutting.rpm);
    let on_the_stock = |p: &P3| [p[0], p[1], p[2] - thickness];
    let mut cut_to = |path: &mut PathBuilder, over: &mut Option<OverThePath>, to: P3, down: bool| {
        let from = path.position().unwrap_or(to);
        path.feed_to(to, if down { cutting.plunge } else { going(from, to, cutting.feed, cutting.plunge) });
        deepest = deepest.max(-to[2]);
        if let Some(over) = over {
            over.cut(if down { to } else { from }, to);
        }
    };
    for pass in &laid {
        let mut points = pass.points.iter().map(on_the_stock);
        let first = points.next()?;
        match &pass.way {
            Way::Over => {
                let at = [first[0], first[1]];
                let clearance = path.clearance();
                let fast = over.as_ref().map_or(clearance, |over| over.fast_to(at, clearance));
                path.rapid_to(at, fast.max(first[2] + clearance));
                cut_to(&mut path, &mut over, first, true);
            }
            Way::On(between) => {
                between.iter().map(on_the_stock).chain([first]).for_each(|to| cut_to(&mut path, &mut over, to, false));
            }
        }
        points.for_each(|to| cut_to(&mut path, &mut over, to, false));
    }

    match &over {
        None => {
            ctx.warnings.push(STOCK_NOT_KNOWN.into());
            ctx.errors.extend(past_the_edges(tool, deepest));
        }
        Some(over) => {
            ctx.errors.extend(over.too_short());
            if let Some(high) = over.more_than(cutting.stepdown) {
                ctx.warnings.push(format!(
                    "Up to {} mm of material stands over the {}, and \"{}\" takes {} mm in one pass. Clear it first in thinner levels.",
                    num(high),
                    if how.everything { "part" } else { "slope" },
                    tool.name,
                    num(cutting.stepdown)
                ));
            }
            // Whatever step took material from over the path took some that this
            // file counts on being gone.
            let squares = over.over();
            let depths = (0..COUNTED).map(|i| 0.05 + (over.deepest - 0.05).max(0.0) * i as f64 / (COUNTED - 1) as f64);
            let counted: Vec<(Vec<Region>, f64)> = depths.map(|depth| (squares.clone(), depth)).collect();
            run_after_over(ctx, &counted);
        }
    }
    if !ctx.errors.is_empty() {
        return None;
    }
    say_left(ctx, &left, how, tool);
    ctx.notes.push(gone_over(&laid, how));
    // Its file run by itself starts from the stock as the steps before left it.
    let (width, height) = design.placed_size();
    let whole = Region::new(vec![[0.0, 0.0], [width, 0.0], [width, height], [0.0, height]]);
    let gone = stock.and_then(|map| Heights::of(map, &[whole])).map(Gone::as_left);
    Some(Cut {
        tools: vec![ProgramTool { number: project.machine.first_tool, tool: tool.clone() }],
        moves: path.finish(),
        pocket: area,
        gone,
        as_laid: true,
        left_between,
        ..Cut::default()
    })
}

/// At how many depths the steps that took material from over the path are
/// asked for.
const COUNTED: usize = 12;

/// What is said of shapes nothing of which is gone over.
fn nothing_over(over: &Over, how: &Finish, tool: &Tool, left: &[Left]) -> String {
    let named = over.has();
    let most = left.iter().max_by(|a, b| a.area.total_cmp(&b.area));
    let why = match most.map(|l| l.why) {
        None if how.everything => "nothing the ball can go over.".to_string(),
        None => "no slope or curve to go over: flat floors and upright walls are an end mill's. Choose sloped or curved faces, or let the step go over everything inside its shapes.".to_string(),
        Some(Why::Under) => "slopes only where something of the part stands above them, and no tool comes there from above.".to_string(),
        Some(Why::Tight | Why::Rough) => format!("slopes only where \"{}\" ({} mm) does not get in. Choose a smaller ball.", tool.name, num(tool.diameter)),
        Some(Why::TightAndKeptOut) => format!("slopes only where \"{}\" ({} mm) does not get in, and another part holds a smaller one off too. Move the parts apart and choose a smaller ball.", tool.name, num(tool.diameter)),
        Some(Why::Low) => "slopes only below the lowest the tool goes: the tab thickness above the stock's bottom. Set a thinner tab in the step's clearances.".to_string(),
        Some(Why::KeptOut) => format!("slopes only where another part is nearer than \"{}\" is wide. Move the parts apart.", tool.name),
    };
    format!("{named} {why}")
}

/// Of the ball's radius, how much material may stay in a corner without being
/// told of: a ball leaves 0.73 of it where two upright walls meet a floor, and
/// less in every other square corner and at the foot of every slope.
const CORNER: f64 = 0.75;

/// What is said of what the passes leave. How much stays is not known past the
/// ball's diameter, nor where no pass comes near: there it is said over how
/// much of the surface.
fn say_left(ctx: &mut Context, left: &[Left], how: &Finish, tool: &Tool) {
    for l in left {
        let stays = if l.most >= 0.999 * tool.diameter {
            format!("About {} mm² of the surface is not gone over", num(if l.area < 10.0 { (l.area * 10.0).ceil() / 10.0 } else { l.area.round() }))
        } else {
            format!("Up to {} mm of material stays", num(((l.most * 100.0).round() / 100.0).max(0.01)))
        };
        match l.why {
            Why::Tight if l.most > CORNER * tool.diameter / 2.0 => ctx.warnings.push(format!(
                "{stays} where \"{}\" ({} mm) does not get in. A smaller ball gets further.",
                tool.name,
                num(tool.diameter)
            )),
            Why::Tight => {}
            Why::TightAndKeptOut => ctx.warnings.push(format!(
                "{stays} where \"{}\" ({} mm) does not get in, and another part holds a smaller one off too. Move the parts apart and take a smaller ball to finish it.",
                tool.name,
                num(tool.diameter)
            )),
            Why::KeptOut => ctx.warnings.push(format!(
                "{stays} where another part is nearer than \"{}\" is wide. Move the parts apart to finish it.",
                tool.name
            )),
            Why::Rough if l.most > ROUGH * how.ridge => ctx.warnings.push(format!(
                "{stays} between passes in places, where the ridge asked for is {} mm.",
                num(how.ridge)
            )),
            Why::Rough => {}
            Why::Low => ctx.notes.push(format!(
                "{stays} at the foot of the slopes: the tool stays {} mm above the stock's bottom, the step's tab thickness.",
                num(ctx.setup().tab_thickness)
            )),
            Why::Under => ctx.notes.push("What lies under something of the part is not gone over: turn the material over for it.".into()),
        }
    }
}

/// How many times the ridge asked for may stay in places without being told
/// of.
pub(crate) const ROUGH: f64 = 2.0;

/// How the step went over its shapes, as a note.
fn gone_over(laid: &[Pass], how: &Finish) -> String {
    let of = |kind: Kind| laid.iter().filter(|pass| pass.kind == kind).count();
    let passes = |n: usize| if n == 1 { "1 pass".to_string() } else { format!("{n} passes") };
    let along = match how.along {
        Along::X => "X",
        Along::Y => "Y",
    };
    let how_it_went = match (of(Kind::SideBySide), of(Kind::Level)) {
        (gentle, 0) => format!("{} along {along}", passes(gentle)),
        (0, steep) => format!("{} round the part at even heights", passes(steep)),
        (gentle, steep) => format!("{} along {along} and {steep} round the part at even heights where it is steep", passes(gentle)),
    };
    format!("Gone over in {how_it_went}, for a ridge of {} mm.", num(how.ridge))
}
