//! From where to where a step cuts each of its shapes.
//!
//! A step on drawn shapes cuts every shape to the numbers typed into it. A
//! step tied to the model ([`Step::from_model`]) cuts each of its shapes, a
//! model's, from the top to the floor that the model gives that shape: the
//! heights of its [`Feature`], measured from the stock's bottom, made into
//! depths below the stock's surface. A start and a depth typed for a shape
//! ([`crate::project::FromModel::starts`], [`crate::project::FromModel::depths`]),
//! or for a level of a part's outline ([`crate::project::FromModel::level_cuts`]),
//! take the place of where the model has its cut start and end.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::geom::boolean::{difference, intersection};
use crate::geom::Region;
use crate::project::{
    DesignRegion, Feature, FeatureKind, FlatArea, FromModel, HoleEnd, HoleShape, LevelEnds,
    ModelCheckKind, PlacedModel, Project, Side, Step, Task,
};
use crate::tools::ToolKind;

/// How far a floor may lie above the stock's bottom and still be on it, so
/// that a cut to it goes right through the stock: what the rounding of a
/// model's numbers leaves. mm.
pub const ON_THE_BOTTOM: f64 = 1e-6;

/// A cut that starts less deep than this starts at the stock's surface: a
/// hundredth of a millimetre, less than a machine can tell. mm.
pub const AT_THE_SURFACE: f64 = 0.01;

/// Where a step cuts one of its shapes. Depths are mm below the stock's
/// surface.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShapeCut {
    /// The shape's id.
    pub shape: u32,
    /// How deep the cut starts: the material above it is gone already.
    pub start: f64,
    /// How deep it ends. None where it has no depth of its own: a cut right
    /// through the stock, and a chamfer on drawn shapes, which goes as deep
    /// as its width takes its bit. Which of the two is said by `through`:
    /// None alone does not say that a cut goes through.
    pub depth: Option<f64>,
    /// What says that the cut goes right through the stock: the step's
    /// `throughCut` past its bottom where its `depth` is None, or to its
    /// `depth`, a depth typed at or past the stock's thickness.
    pub through: bool,
    /// Which side of the shape's outline the tool runs on, for a step to
    /// which it matters.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub side: Option<Side>,
    /// For a chamfer: how wide its bevel is seen from above, mm.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<f64>,
    /// Of a shape of a step tied to the model that has nothing to cut, why:
    /// a step leaves it out, with a warning, and is refused only when it has
    /// nothing else to cut.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nothing_to_cut: Option<String>,
    /// Of a shape with a start or a depth typed for it
    /// ([`crate::project::FromModel::starts`],
    /// [`crate::project::FromModel::depths`]), where its `start` or its
    /// `depth` is that one: what the part alone would cut of it. None for
    /// every other.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<PartCut>,
    /// Of a part's plain edge in a chamfer: whose its `width` is. None for
    /// every other shape, whose width, where it has one, is the part's or
    /// the one typed for it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width_from: Option<WidthFrom>,
    /// Of a part's outline in a pocket: how each of the levels it clears is
    /// cut, in the order the outline keeps them, where they have keys to be
    /// told apart by. `start` and `depth` are then from where the highest of
    /// them starts to where the deepest ends. Empty for every other shape.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub levels: Vec<LevelCut>,
}

/// How a pocket cuts one level of a part's outline: see [`ShapeCut::levels`].
/// Depths are mm below the stock's surface.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LevelCut {
    /// The level's [`FlatArea::key`].
    pub key: String,
    /// What the level is called, "G" or "Top", as every sentence said of it
    /// has it, without its outline: see [`level_letters`].
    pub letter: String,
    pub start: f64,
    pub depth: f64,
    /// It goes right through the stock, to a depth typed.
    pub through: bool,
    /// Why nothing of it is cut: what is typed for it, or a level round it
    /// that is cleared as deep as it is. It is then left out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nothing_to_cut: Option<String>,
    /// Of a level with a start or a depth typed: what the part alone would
    /// cut of it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<PartCut>,
    /// Nothing of it is cut by what is typed, for it or for a level round
    /// it, and not as the part has it: a build says so.
    #[serde(skip)]
    pub by_typing: bool,
}

impl LevelCut {
    /// What `fromModel.builtLevels` keeps of the level: see
    /// [`ShapeCut::recorded`].
    pub fn recorded(&self) -> Option<[f64; 2]> {
        self.nothing_to_cut.is_none().then_some([self.start, self.depth])
    }
}

/// Whose a plain edge's width is, in a chamfer tied to the part: see
/// [`ShapeCut::width_from`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum WidthFrom {
    /// The width typed for it, its row's own ([`crate::project::FromModel::widths`]).
    Row,
    /// The step's own width, where none is typed for it.
    Step,
    /// A corner-rounding bit's radius, which it is rounded to whatever width
    /// is typed.
    Bit,
}

/// How a chamfer's bit shapes a part's plain edge, which has no bevel or
/// rounding of its own to follow.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlainCut {
    /// Bevelled at this angle off upright, degrees: a V-bit's half angle,
    /// or 45 where no V-bit is chosen yet.
    Bevel(f64),
    /// Rounded to this radius, mm: a corner-rounding bit's.
    Round(f64),
}

/// How step `step`'s bit shapes a part's plain edge: see [`PlainCut`].
pub fn plain_cut(project: &Project, step: &Step) -> PlainCut {
    let Task::Chamfer { tool_id, .. } = &step.task else {
        return PlainCut::Bevel(45.0);
    };
    let tool = tool_id.as_deref().and_then(|id| project.tools.iter().find(|t| t.id == id));
    match tool {
        Some(t) if t.kind == ToolKind::CornerRound && t.corner_radius.is_some_and(|r| r > 0.0) => {
            PlainCut::Round(t.corner_radius.unwrap_or(0.0))
        }
        Some(t) if t.kind == ToolKind::VBit => PlainCut::Bevel(t.tip_angle.unwrap_or(90.0) / 2.0),
        _ => PlainCut::Bevel(45.0),
    }
}

/// Whether a model's shape is a plain edge: sharp, with no bevel or
/// rounding of its own ([`crate::edges::is_plain`]).
pub fn is_plain_edge(feature: &Feature) -> bool {
    feature.kind == FeatureKind::Edge && feature.edge.as_ref().is_some_and(crate::edges::is_plain)
}

/// Where the part alone starts and ends the cut of a shape or a level that
/// has a start or a depth typed for it: see [`ShapeCut::part`].
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PartCut {
    /// As [`ShapeCut::start`]: with nothing typed for it, so on what another
    /// shape or level is typed to leave on the floor it starts on.
    pub start: f64,
    /// As [`ShapeCut::depth`]: None for a cut right through.
    pub depth: Option<f64>,
    /// It goes right through the stock, the step's `throughCut` past its
    /// bottom.
    pub through: bool,
    /// The part alone has nothing to cut of it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub nothing: bool,
}

impl ShapeCut {
    /// What `fromModel.built` keeps of the cut: where it starts and where it
    /// ends, the stock's thickness for a cut right through. None for a cut
    /// that has no depth of its own, or nothing to cut.
    pub fn recorded(&self, thickness: f64) -> Option<[f64; 2]> {
        if self.nothing_to_cut.is_some() {
            return None;
        }
        match (self.depth, self.through) {
            (Some(depth), _) => Some([self.start, depth]),
            (None, true) => Some([self.start, thickness]),
            (None, false) => None,
        }
    }
}

/// Two numbers of a cut kept in `fromModel.built` are the same within this,
/// mm: a thousandth, what the rounding of a model's numbers leaves.
pub const SAME_CUT: f64 = 0.001;

/// What `fromModel.built` held of a cut when its step was last generated,
/// where that differs from what the cut is now by more than [`SAME_CUT`] in
/// either number: `[start, end]`, mm below the surface. None where it is
/// the same, where `built` does not know the shape (it was added since, or
/// the step was never generated), and for a cut that has no depth of its
/// own. A shape that had a cut and has nothing to cut now differs.
///
/// `then` is the stock's thickness `built` was taken in ([`built_in`]): a
/// cut kept as ending there, or past it, went right through, and a cut that
/// went right through and goes through now has changed only where its start
/// has, or how far past the bottom it ends, which only a depth typed moves.
pub fn was(cut: &ShapeCut, built: &BTreeMap<u32, [f64; 2]>, thickness: f64, then: f64) -> Option<[f64; 2]> {
    let before = *built.get(&cut.shape)?;
    match cut.recorded(thickness) {
        Some(now) => differs(now, cut.through, before, thickness, then).then_some(before),
        None if cut.nothing_to_cut.is_some() => Some(before),
        None => None,
    }
}

/// [`was`] of one level of a part's outline: what `fromModel.builtLevels`
/// held of it, where that differs from what it is cut as now.
pub fn level_was(cut: &LevelCut, built: &BTreeMap<String, [f64; 2]>, thickness: f64, then: f64) -> Option<[f64; 2]> {
    let before = *built.get(&cut.key)?;
    match cut.recorded() {
        Some(now) => differs(now, cut.through, before, thickness, then).then_some(before),
        None => Some(before),
    }
}

/// Whether a cut from and to `now`, right through or not, differs from
/// `before`, kept in a stock `then` thick: see [`was`].
fn differs(now: [f64; 2], through: bool, before: [f64; 2], thickness: f64, then: f64) -> bool {
    let start = (now[0] - before[0]).abs() > SAME_CUT;
    match (through, went_through(before, then)) {
        (true, true) => start || ((now[1] - thickness) - (before[1] - then)).abs() > SAME_CUT,
        // Through then and not now, or now and not then, is a change, at
        // the same depth too: the stock's thickness moved.
        (true, false) | (false, true) => true,
        (false, false) => start || (now[1] - before[1]).abs() > SAME_CUT,
    }
}

/// The stock's thickness a step's `built` was taken in: its `builtStock`,
/// or, of a `built` written before that was kept, the stock's thickness now.
pub fn built_in(from_model: &crate::project::FromModel, thickness: f64) -> f64 {
    from_model.built_stock.unwrap_or(thickness)
}

/// Whether a cut kept in `built` went right through a stock `then` thick:
/// it ended at its bottom, or past it, to a depth typed.
pub fn went_through(before: [f64; 2], then: f64) -> bool {
    before[1] >= then - SAME_CUT
}

/// How many shapes the note of what changed names before it sums up the
/// rest.
const NAMED: usize = 4;

/// What the note of [`since_built`] begins with, and no other.
pub(crate) const SINCE_BUILT: &str = "Since it was last generated: ";

/// What a step tied to the model cuts otherwise than when it was last
/// generated, in one note, each shape once in the step's order: "Since it
/// was last generated: shape 13 is cut 6 mm deep, was 5; shape 9 starts 1
/// mm deeper; shape 4 now goes right through, was 5 mm deep." Of more than
/// five, four are named and the rest summed up ("and 7 more"). None where
/// nothing changed, or the step was never generated.
///
/// Of a part's outline each level that is cut otherwise is named, by its
/// letter. Of a file from before version 19, which kept from where to where
/// the outline was cut and not each level, the outline is said to be.
pub fn since_built(project: &Project, step: &Step, cuts: &[ShapeCut]) -> Option<String> {
    let thickness = project.base.thickness;
    let from_model = step.from_model.as_ref()?;
    let names = LevelNames::of(project, step);
    let outlines = cuts.iter().filter(|cut| !cut.levels.is_empty()).count();
    let built = &from_model.built;
    let then = built_in(from_model, thickness);
    let mm = millimetres;
    let changed: Vec<String> = cuts
        .iter()
        .flat_map(|cut| {
            let n = cut.shape;
            let whole = |named: &str| {
                let before = was(cut, built, thickness, then)?;
                changed_said(named, cut.recorded(thickness), cut.through, before, thickness, then)
            };
            match (cut.levels.as_slice(), from_model.built_levels.get(&n)) {
                ([], _) => whole(&format!("shape {n}")).into_iter().collect(),
                ([one], None) => whole(names.called(n, &one.key).unwrap_or_default()).into_iter().collect(),
                (_, None) if outlines > 1 => whole(&format!("the part's outline, shape {n},")).into_iter().collect(),
                (_, None) => whole("the part's outline").into_iter().collect(),
                (levels, Some(built)) => levels
                    .iter()
                    .filter_map(|level| {
                        let before = level_was(level, built, thickness, then)?;
                        changed_said(names.called(n, &level.key)?, level.recorded(), level.through, before, thickness, then)
                    })
                    .collect::<Vec<String>>(),
            }
        })
        .collect();
    if changed.is_empty() {
        return None;
    }
    let listed = if changed.len() > NAMED + 1 {
        format!("{}; and {} more", changed[..NAMED].join("; "), changed.len() - NAMED)
    } else {
        changed.join("; ")
    };
    // The stock's own thickness first, and once, where it changed: each cut
    // is then said by what it is in it and was in the other.
    let stock = if (then - thickness).abs() > SAME_CUT {
        format!("the stock is {} mm thick, was {}; ", mm(thickness), mm(then))
    } else {
        String::new()
    };
    Some(format!("{SINCE_BUILT}{stock}{listed}."))
}

/// What of `named`, a shape or a level, is cut otherwise `now` than `before`:
/// "shape 13 is cut 6 mm deep, was 5". See [`since_built`].
fn changed_said(
    named: &str,
    now: Option<[f64; 2]>,
    through: bool,
    before: [f64; 2],
    thickness: f64,
    then: f64,
) -> Option<String> {
    let mm = millimetres;
    let Some(now) = now else {
        return Some(format!("{named} has nothing to cut now"));
    };
    let start = match now[0] - before[0] {
        d if d > SAME_CUT => Some(format!("starts {} mm deeper", mm(d))),
        d if d < -SAME_CUT => Some(format!("starts {} mm higher", mm(-d))),
        _ => None,
    };
    let through_before = went_through(before, then);
    // How far past the stock's bottom a cut right through ends: 0 as
    // the part has it, more to a depth typed.
    let (past_now, past_then) = (now[1] - thickness, before[1] - then);
    let end = match (through, through_before) {
        (true, true) if (past_now - past_then).abs() > SAME_CUT => Some(match (past_now > SAME_CUT, past_then > SAME_CUT) {
            (true, true) => format!("is cut right through to {} mm, was {}", mm(now[1]), mm(before[1])),
            (true, false) => format!("is cut right through to {} mm, was through as the part has it", mm(now[1])),
            _ => format!("is cut right through as the part has it, was to {} mm", mm(before[1])),
        }),
        (true, false) => Some(format!("now goes right through, was {} mm deep", mm(before[1]))),
        (false, true) => Some(format!("no longer goes right through: it is cut {} mm deep", mm(now[1]))),
        (false, false) if (now[1] - before[1]).abs() > SAME_CUT => {
            Some(format!("is cut {} mm deep, was {}", mm(now[1]), mm(before[1])))
        }
        _ => None,
    };
    let said = match (start, end) {
        (Some(s), Some(e)) => format!("{s} and {e}"),
        (Some(s), None) => s,
        (None, Some(e)) => e,
        (None, None) => return None,
    };
    Some(format!("{named} {said}"))
}

/// True for a shape of a model's part, which the app writes from the model.
pub fn is_model_shape(region: &DesignRegion) -> bool {
    region.feature.is_some()
}

/// How the shapes of a step are cut: one [`ShapeCut`] for each, in the
/// step's order. Fails with everything that keeps the step from being cut
/// as it is, each said once: what [`refusals`] says, and of a step tied to
/// the model, each shape the model gives no cut for.
pub fn shape_cuts(project: &Project, step: &Step) -> Result<Vec<ShapeCut>, Vec<String>> {
    let mut problems = refusals(project, step);
    if !step.task.cuts() {
        return if problems.is_empty() {
            Ok(Vec::new())
        } else {
            Err(problems)
        };
    }
    let regions = project.design.as_ref().map_or(&[][..], |d| &d.regions[..]);
    let tied = step
        .from_model
        .as_ref()
        .filter(|_| step.task.can_take_heights_from_the_model());
    if tied.is_some() && project.base.thickness > PlacedModel::MOST_LENGTH {
        problems.push(
            "The stock is more than 100000 mm thick: no step takes its depths from the part in it."
                .into(),
        );
        return Err(problems);
    }
    let mut cuts = Vec::new();
    let mut seen: Vec<u32> = Vec::new();
    for &id in &step.region_ids {
        // A shape named twice is cut once.
        if seen.contains(&id) {
            continue;
        }
        seen.push(id);
        let Some(region) = regions.iter().find(|r| r.id == id) else {
            problems.push(format!("Shape {id} is not in the drawing."));
            continue;
        };
        let cut = match (tied, &region.feature) {
            (Some(tied), Some(feature)) => {
                // Said once among the refusals, and not again shape by shape.
                if refused_whole(project, feature) {
                    continue;
                }
                // A pocket that clears down to the part: on its outline alone,
                // its levels, starts, depths and leave kept and not used.
                // Finishing to the model always goes down to the part, on the
                // same shapes, with no start, depth or allowance of its own.
                let down = match step.task {
                    Task::Pocket { .. } => tied.to_model.clone(),
                    Task::Finish(_) => Some(crate::project::ToModel::default()),
                    _ => None,
                };
                if let Some(to_model) = &down {
                    // A width typed for either is refused as for any shape
                    // a chamfer does not cut.
                    let refused = || tied.width_of(id).and_then(|width| width_refused(project, step, id, feature, width));
                    let cut = if feature.kind == FeatureKind::Outline {
                        refused().map_or_else(|| Ok(down_to_the_part(project, step, id, feature, to_model)), Err)
                    } else if feature.kind == FeatureKind::Surface {
                        refused().map_or_else(|| Ok(surface_down_to_the_part(project, step, id, feature, to_model)), Err)
                    } else {
                        let only = match step.task {
                            Task::Finish(_) => "finishing to the model goes over those alone",
                            _ => "a pocket clears down to the part only on those",
                        };
                        Err(format!("Shape {id} is neither a part's outline nor a sloped or curved face of a part: {only}."))
                    };
                    let finishing = matches!(step.task, Task::Finish(_));
                    let bottom = || part_bottom(project, feature.model);
                    match cut {
                        Ok(cut) if finishing => cuts.push(crate::finish_step::cut_of(project, step, bottom(), cut)),
                        Ok(cut) => cuts.push(cut),
                        Err(problem) => problems.push(problem),
                    }
                    continue;
                }
                let typed = LevelEnds { start: tied.start_of(id), depth: tied.depth_of(id) };
                let width = tied.width_of(id);
                let refused = typed
                    .depth
                    .and_then(|depth| typed_refused(project, step, id, feature, depth))
                    .or_else(|| typed.start.and_then(|start| start_refused(project, step, id, feature, start)))
                    .or_else(|| level_refused(project, step, id, feature))
                    .or_else(|| width.and_then(|width| width_refused(project, step, id, feature, width)));
                if let Some(problem) = refused {
                    problems.push(problem);
                    continue;
                }
                // A bevel's width typed: its top and slope stay, its foot
                // goes as much deeper as it is wider.
                let foot = |depth: f64| match (width, feature.edge.and_then(|e| e.angle.map(|a| (e.width, a)))) {
                    (Some(w), Some((own, angle))) if angle > 0.0 => depth + (w - own) / angle.to_radians().tan(),
                    _ => depth,
                };
                let (feature, above) = &from_where_it_begins(project, step, region, feature, typed);
                to_the_model(project, step, &format!("shape {id}"), id, feature, tied.leave, *above, typed)
                    .and_then(|cut| match (width, feature.edge.and_then(|e| e.angle)) {
                        (Some(w), Some(angle)) => width_past_the_stock(project, id, w, angle, cut.start).map_or(Ok(cut), Err),
                        _ => Ok(cut),
                    })
                    // A plain edge's width is worked out with its cut: the
                    // row's, the step's or its bit's.
                    .map(|cut| match cut.width_from {
                        Some(_) => cut,
                        None => ShapeCut { width: width.or(cut.width), depth: cut.depth.map(foot), ..cut },
                    })
            }
            // A drawn shape in a step tied to the model is among the refusals.
            (Some(_), None) => continue,
            (None, _) => Ok(typed(&step.task, id)),
        };
        match cut {
            Ok(cut) => cuts.push(cut),
            // Said once, where several plain edges take the step's width.
            Err(problem) if problems.contains(&problem) => {}
            Err(problem) => problems.push(problem),
        }
    }
    if problems.is_empty() {
        if let (Some(tied), Task::Pocket { .. }) = (tied, &step.task) {
            taken_by_a_level(regions, tied, &mut cuts, project.base.thickness, &LevelNames::of(project, step));
        }
        Ok(cuts)
    } else {
        Err(problems)
    }
}

/// Marks each shape of a pocket that lies in a level of an outline it clears
/// too, a round hole in a level's floor say, and of which that level leaves
/// nothing: typed to end as deep as the shape does, and to start no lower.
/// Cut after it the shape would be cut in air.
fn taken_by_a_level(regions: &[DesignRegion], tied: &FromModel, cuts: &mut [ShapeCut], thickness: f64, names: &LevelNames) {
    if tied.level_cuts.is_empty() || tied.to_model.is_some() {
        return;
    }
    let region = |id: u32| regions.iter().find(|r| r.id == id);
    let mut typed: Vec<(u32, LevelCut, Region)> = Vec::new();
    for cut in cuts.iter() {
        let Some(outline) = region(cut.shape).and_then(|r| r.feature.as_ref()) else {
            continue;
        };
        for level in cut.levels.iter().filter(|l| l.part.is_some() && l.nothing_to_cut.is_none()) {
            if let Some(area) = outline.areas.iter().find(|a| a.key == level.key) {
                typed.push((cut.shape, level.clone(), area.region()));
            }
        }
    }
    for cut in cuts.iter_mut().filter(|cut| cut.nothing_to_cut.is_none() && cut.levels.is_empty()) {
        let Some(lies) = region(cut.shape).map(DesignRegion::to_region) else {
            continue;
        };
        // One right through as the part has it: below the stock there is
        // nothing to take away.
        let depth = cut.depth.unwrap_or(thickness);
        let round = typed.iter().find(|(_, level, area)| {
            level.depth >= depth - SAME_CUT
                && level.start <= cut.start + SAME_CUT
                && difference(&lies, std::slice::from_ref(area)).iter().map(Region::area).sum::<f64>() <= OVERLAP
        });
        if let Some((outline, level, _)) = round {
            let named = format!("Shape {}", cut.shape);
            cut.nothing_to_cut = names.called(*outline, &level.key).map(|round| nothing_left(&named, round, level.depth));
        }
    }
}

/// What is said of `named`, a shape or a level, that a level round it takes
/// all of away: "Level G (12 mm deep) has nothing left to cut: level C round
/// it is cleared to 13 mm."
fn nothing_left(named: &str, round: &str, depth: f64) -> String {
    format!("{} has nothing left to cut: {round} round it is cleared to {} mm.", capital(named), millimetres(depth))
}

/// What the levels of a part's outline are called, each by its key: the one
/// rule, which the page and the agents take from [`LevelCut::letter`]. In
/// the order of the outline's list, the highest floor first, A, B and so on
/// to Z, then AA, AB. A level that is the part's own top, with nothing of the
/// part higher than it, has no letter: it is "Top", a second one "Top 2", and
/// the letters begin with the first level below. A level without a key, as a
/// file from before version 10 has it, cannot be told apart and is not among
/// them. Neither the stock nor what a step clears moves a letter. The pieces
/// of an area split by height share its letter: "C", "C1", "C2"
/// ([`crate::pieces::lettered`]).
pub fn level_letters(project: &Project, outline: &Feature) -> Vec<(String, String)> {
    if outline.kind != FeatureKind::Outline {
        return Vec::new();
    }
    let part = project.design.iter().flat_map(|d| &d.models).find(|m| m.id == outline.model);
    let highest = part.map_or(f64::INFINITY, |m| m.lift + m.size[2]);
    let mut areas: Vec<&FlatArea> = outline.areas.iter().filter(|a| !a.key.is_empty()).collect();
    areas.sort_by(|a, b| b.floor.total_cmp(&a.floor));
    // The pieces of an area split by height share its letter.
    crate::pieces::lettered(&areas, &|a| a.floor >= highest - SAME_CUT, letters)
}

/// The `at`th of A, B ... Z, AA, AB, counted from 0.
fn letters(mut at: usize) -> String {
    let mut out = Vec::new();
    loop {
        out.push(b'A' + (at % 26) as u8);
        if at < 26 {
            break;
        }
        at = at / 26 - 1;
    }
    out.iter().rev().map(|&c| c as char).collect()
}

/// What a step cuts, as a sentence names it: a shape by its id, or, with a
/// key, a level of the part's outline that the id is of.
pub(crate) type Named = (u32, Option<String>);

/// What the sentences said of a step call the levels of the outlines it
/// holds: by their letters ([`level_letters`]), with the outline's id before
/// the letter where the step holds more than one outline with levels.
pub(crate) struct LevelNames {
    /// By outline and key, what the level is called and how deep the part
    /// has its floor, mm below the surface.
    of: BTreeMap<(u32, String), (String, f64)>,
}

impl LevelNames {
    pub(crate) fn of(project: &Project, step: &Step) -> LevelNames {
        let mut outlines: Vec<(u32, &Feature, Vec<(String, String)>)> = Vec::new();
        for region in project.design.iter().flat_map(|d| &d.regions).filter(|r| step.region_ids.contains(&r.id)) {
            let Some(outline) = &region.feature else { continue };
            let its = level_letters(project, outline);
            if !its.is_empty() {
                outlines.push((region.id, outline, its));
            }
        }
        let several = outlines.len() > 1;
        let mut of = BTreeMap::new();
        for (id, outline, its) in outlines {
            for (key, letter) in its {
                let called = match (letter.starts_with("Top"), several) {
                    (true, true) => format!("{id} {letter}"),
                    (true, false) => letter,
                    (false, true) => format!("level {id}{letter}"),
                    (false, false) => format!("level {letter}"),
                };
                let deep = outline.areas.iter().find(|a| a.key == key).map_or(0.0, |a| project.base.thickness - a.floor);
                of.insert((id, key), (called, deep));
            }
        }
        LevelNames { of }
    }

    /// "level G", or "level 13G"; None for one without a key.
    pub(crate) fn called(&self, outline: u32, key: &str) -> Option<&str> {
        self.of.get(&(outline, key.to_string())).map(|(called, _)| called.as_str())
    }

    /// "level G (12 mm deep)", by how deep the part has its floor; one
    /// without a key by that alone.
    pub(crate) fn with_its_depth(&self, outline: u32, key: &str, deep: f64) -> String {
        match self.of.get(&(outline, key.to_string())) {
            Some((called, deep)) => format!("{called} ({} mm deep)", millimetres(*deep)),
            None => format!("the level {} mm deep of shape {outline}, the part's outline", millimetres(deep)),
        }
    }

    /// "level G", "levels C and G", "levels C and G and shape 7": see
    /// [`list_of_shapes`]. Each once, the levels first.
    pub(crate) fn list(&self, all: &[Named]) -> String {
        let (mut tops, mut levels, mut shapes) = (Vec::new(), Vec::new(), Vec::new());
        for (id, key) in all {
            match key.as_ref().and_then(|key| self.called(*id, key)) {
                Some(called) => match called.strip_prefix("level ") {
                    Some(letter) if !levels.contains(&letter) => levels.push(letter),
                    None if !tops.contains(&called) => tops.push(called),
                    _ => {}
                },
                None if !shapes.contains(id) => shapes.push(*id),
                None => {}
            }
        }
        let mut said: Vec<String> = tops.iter().map(|top| top.to_string()).collect();
        match levels.as_slice() {
            [] => {}
            [one] => said.push(format!("level {one}")),
            [rest @ .., last] => said.push(format!("levels {} and {last}", rest.join(", "))),
        }
        if !shapes.is_empty() {
            said.push(list_of_shapes(&shapes));
        }
        match said.as_slice() {
            [rest @ .., last] if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
            _ => said.concat(),
        }
    }

    /// How many [`LevelNames::list`] names.
    pub(crate) fn count(&self, all: &[Named]) -> usize {
        let each: std::collections::BTreeSet<Named> =
            all.iter().map(|(id, key)| (*id, key.clone().filter(|key| self.called(*id, key).is_some()))).collect();
        each.len()
    }

    /// "level G is", "levels C and G are", "shape 3 is", with the verb given
    /// for one and for more: see [`shapes_named`].
    pub(crate) fn named(&self, all: &[Named], one: &str, many: &str) -> String {
        format!("{} {}", self.list(all), if self.count(all) == 1 { one } else { many })
    }
}

/// Why a start typed for shape `id` is refused, in a sentence, or None where
/// it is taken: as a depth typed is ([`typed_refused`]), and where it is not
/// above the stock's bottom.
fn start_refused(project: &Project, step: &Step, id: u32, feature: &Feature, start: f64) -> Option<String> {
    match step.task {
        Task::Chamfer { .. } => Some(format!(
            "A start is typed for shape {id}, and a chamfer shapes each edge as the part has it: take the start typed out."
        )),
        Task::Pocket { .. } if feature.kind == FeatureKind::Outline => Some(format!(
            "A start is typed for shape {id}, the part's outline, and a pocket on it clears each level from its own start: take the start typed out, or type one for a level."
        )),
        _ if not_above_the_bottom(project, start) => Some(format!(
            "The start typed for shape {id}, {} mm, is not above the stock's bottom: type less than {} mm.",
            millimetres(start),
            millimetres(project.base.thickness)
        )),
        _ => None,
    }
}

/// Whether a start typed lies on the stock's bottom or below it, to the
/// thousandth.
fn not_above_the_bottom(project: &Project, start: f64) -> bool {
    start >= FromModel::to_thousandths(project.base.thickness) - 1e-9
}

/// Why a start or a depth typed for a level that a pocket clears of the
/// outline `id` is refused, in a sentence, or None: each as it is for a
/// shape. What is typed for a level it does not clear is not used, and is
/// no refusal.
fn level_refused(project: &Project, step: &Step, id: u32, feature: &Feature) -> Option<String> {
    let tied = step.from_model.as_ref()?;
    if !(matches!(step.task, Task::Pocket { .. }) && feature.kind == FeatureKind::Outline && tied.level_cuts.contains_key(&id)) {
        return None;
    }
    let most = FromModel::deepest_typed(project.base.thickness);
    let names = LevelNames::of(project, step);
    picked_areas(step, id, feature).into_iter().find_map(|area| {
        let typed = tied.level_ends(id, &area.key);
        let named = names.with_its_depth(id, &area.key, project.base.thickness - area.floor);
        if let Some(depth) = typed.depth.filter(|depth| *depth > most + 1e-9) {
            return Some(format!(
                "The depth typed for {named}, {} mm, is more than {} mm past the stock's bottom: type at most {} mm.",
                millimetres(depth),
                millimetres(FromModel::MOST_PAST),
                millimetres(most)
            ));
        }
        let start = typed.start.filter(|start| not_above_the_bottom(project, *start))?;
        Some(format!(
            "The start typed for {named}, {} mm, is not above the stock's bottom: type less than {} mm.",
            millimetres(start),
            millimetres(project.base.thickness)
        ))
    })
}

/// Why a depth typed for shape `id` is refused, in a sentence, or None
/// where it is taken: a depth is typed only for a shape of a pocket, a
/// contour or a drilling, not for a pocket on the part's outline, whose
/// levels are each cleared to their own floor; and it goes at most
/// [`crate::project::FromModel::MOST_PAST`] past the stock's bottom.
fn typed_refused(project: &Project, step: &Step, id: u32, feature: &Feature, depth: f64) -> Option<String> {
    // Both to the thousandth, as the page has them: a depth is refused
    // there only where it is here, and the sentence names it so.
    let most = crate::project::FromModel::deepest_typed(project.base.thickness);
    match step.task {
        Task::Chamfer { .. } => Some(format!(
            "A depth is typed for shape {id}, and a chamfer shapes each edge as the part has it: take the depth typed out."
        )),
        Task::Pocket { .. } if feature.kind == FeatureKind::Outline => Some(format!(
            "A depth is typed for shape {id}, the part's outline, and a pocket on it clears each level to its own floor: take the depth typed out, or pick the levels to clear."
        )),
        Task::Pocket { .. } | Task::Contour { .. } | Task::Drill { .. } | Task::Thread { .. } if depth > most + 1e-9 => Some(format!(
            "The depth typed for shape {id}, {} mm, is more than {} mm past the stock's bottom: type at most {} mm.",
            millimetres(depth),
            millimetres(crate::project::FromModel::MOST_PAST),
            millimetres(most)
        )),
        _ => None,
    }
}

/// Why a bevel's width typed for shape `id` is refused, in a sentence, or
/// None where it is taken: a width is typed only for an edge of a chamfer
/// that is bevelled or plain, not rounded, which is as wide as its bit's
/// radius; and it is more than 0 to the thousandth. A plain edge's width is
/// not used while a corner-rounding bit is chosen, which rounds it to its
/// own radius, and is no refusal then. A shape a chamfer does not cut is
/// refused as such, and not for its width.
fn width_refused(project: &Project, step: &Step, id: u32, feature: &Feature, width: f64) -> Option<String> {
    if !matches!(step.task, Task::Chamfer { .. }) {
        return Some(format!(
            "A bevel's width is typed for shape {id}, and only a chamfer takes one: take the width typed out."
        ));
    }
    let edge = feature.edge.filter(|_| feature.kind == FeatureKind::Edge)?;
    if crate::edges::is_plain(&edge) && matches!(plain_cut(project, step), PlainCut::Round(_)) {
        return None;
    }
    if edge.angle.is_none() && !crate::edges::is_plain(&edge) {
        return Some(format!(
            "A bevel's width is typed for shape {id}, which is rounded: a rounding is as wide as its bit's radius. Take the width typed out."
        ));
    }
    (width <= 0.0).then(|| format!("The width typed for shape {id} is less than 0.001 mm: type more than 0 mm."))
}

/// The widest a bevel may be typed, mm, down to the thousandth: from its
/// top `start` mm below the stock's, `angle` degrees off upright, its foot
/// no lower than the stock's bottom, `thickness` down, and no wider than
/// the stock's longer side, `longest`. As the page has it.
pub fn widest_bevel(thickness: f64, start: f64, angle: f64, longest: f64) -> f64 {
    let tan = angle.to_radians().tan();
    let most = ((thickness - start).max(0.0) * tan).min(longest).max(0.0);
    (most * 1000.0 + 1e-6).floor() / 1000.0
}

/// Why a bevel's width typed for shape `id`, `width` mm, cannot be cut, in
/// a sentence, or None: its foot, its top `start` mm down and `angle`
/// degrees off upright, would pass the stock's bottom, or it is wider than
/// the stock. Compared to the thousandth, as the page does.
fn width_past_the_stock(project: &Project, id: u32, width: f64, angle: f64, start: f64) -> Option<String> {
    let (below, most) = too_wide(project, width, angle, start)?;
    Some(if below {
        format!(
            "The width typed for shape {id}, {} mm, would take its bevel's foot below the stock's bottom: type at most {} mm.",
            millimetres(width),
            millimetres(most)
        )
    } else {
        format!(
            "The width typed for shape {id}, {} mm, is wider than the stock: type at most {} mm.",
            millimetres(width),
            millimetres(most)
        )
    })
}

/// Of a bevel `width` mm wide, its top `start` mm down and `angle` degrees
/// off upright, too wide to be cut ([`widest_bevel`], to the thousandth):
/// whether its foot would pass the stock's bottom, else it is wider than the
/// stock, and the most it may be. None where it may be cut.
fn too_wide(project: &Project, width: f64, angle: f64, start: f64) -> Option<(bool, f64)> {
    let thickness = project.base.thickness;
    let longest = project.design.as_ref().map_or(f64::INFINITY, |d| {
        let (w, h) = d.placed_size();
        w.max(h)
    });
    let most = widest_bevel(thickness, start, angle, longest);
    if crate::asked::thousandths(width) <= crate::asked::thousandths(most) {
        return None;
    }
    Some(((thickness - start).max(0.0) * angle.to_radians().tan() <= longest, most))
}

/// Why the step's own width, `width` mm, cannot bevel shape `id`, a plain
/// edge with no width typed for it, `angle` degrees off upright from its top
/// `start` mm down, in a sentence, or None: as [`width_past_the_stock`] for
/// a width typed, and less than a thousandth.
fn step_width_refused(project: &Project, id: u32, width: f64, angle: f64, start: f64) -> Option<String> {
    if crate::asked::thousandths(width) <= 0 {
        return Some("The step's width is less than 0.001 mm: type more than 0 mm.".into());
    }
    let (below, most) = too_wide(project, width, angle, start)?;
    Some(if below {
        format!(
            "The step's width, {} mm, would take the foot of the bevel on shape {id}, a plain edge, below the stock's bottom: type at most {} mm, or a width for that shape alone.",
            millimetres(width),
            millimetres(most)
        )
    } else {
        format!(
            "The step's width, {} mm, is wider than the stock: type at most {} mm.",
            millimetres(width),
            millimetres(most)
        )
    })
}

/// The shapes of a step tied to the model that are typed to cut deeper
/// than the part has them: a depth typed below where the part ends a cut
/// that does not go right through. What they cut into the part is cut as
/// typed, by the user's wish, and is still a cut into the part: said with
/// what the check against the part finds, which it explains. (A bevel typed
/// wider than the part's is asked for, and no cut into the part: see
/// `asked`.) Of a part's outline each level that is. In the step's order;
/// empty for none.
pub(crate) fn typed_past_the_part(project: &Project, step: &Step) -> Vec<Named> {
    if step.from_model.is_none() || !step.task.can_take_heights_from_the_model() {
        return Vec::new();
    }
    let cuts = shape_cuts(project, step).unwrap_or_default();
    let past = |part: &Option<PartCut>, depth: Option<f64>| {
        part.as_ref().is_some_and(|part| {
            !part.through && !part.nothing && part.depth.zip(depth).is_some_and(|(own, typed)| typed > own + SAME_CUT)
        })
    };
    let mut out: Vec<Named> = Vec::new();
    for cut in cuts.iter().filter(|cut| cut.nothing_to_cut.is_none()) {
        if past(&cut.part, cut.depth) {
            out.push((cut.shape, None));
        }
        let levels = cut.levels.iter().filter(|level| level.nothing_to_cut.is_none() && past(&level.part, Some(level.depth)));
        out.extend(levels.map(|level| (cut.shape, Some(level.key.clone()))));
    }
    out
}

/// What is said, after what a step cuts into a part, of the shapes it is
/// typed to cut more of than the part has ([`typed_past_the_part`]): that
/// it is so cut as typed, by the user's wish, and how to have the part's
/// own again. None where there is none.
pub fn typed_past_said(project: &Project, step: &Step) -> Option<String> {
    let its = typed_past_the_part(project, step);
    if its.is_empty() {
        return None;
    }
    let one = its.len() == 1;
    Some(format!(
        "{} a depth typed deeper than the part has {}: cut as typed. Give {} the part's own again to keep to the part.",
        capital(&LevelNames::of(project, step).named(&its, "has", "have")),
        if one { "it" } else { "them" },
        if one { "it" } else { "them" },
    ))
}

/// True for a model's shape that [`refusals`] refuses whatever its
/// numbers: lost, of a part that is gone or does not fit in the stock, or in
/// a drawing that is scaled or mirrored.
fn refused_whole(project: &Project, feature: &Feature) -> bool {
    let Some(design) = &project.design else {
        return true;
    };
    feature.lost
        || !design.models.iter().any(|m| m.id == feature.model)
        || design.scale != 1.0
        || design.mirror != design.laid_mirror
        || project
            .model_checks()
            .iter()
            .any(|c| c.model == feature.model && c.refused && c.kind == ModelCheckKind::TooHigh)
}

/// What keeps a step from being cut as it is, whatever its numbers, in
/// words: a drawn shape in a step tied to the model; a model's shape that is
/// not in the model's present file; a model's shape in an inlay, which is
/// for drawn shapes; a shape of a part that is no longer in the drawing, or
/// that does not fit in the stock; and a model's shape in a drawing that is
/// scaled or mirrored, which would be scaled with it. Empty for a step that
/// may be cut.
///
/// How a model's shape stands to its part, its layer and the drawing is not
/// checked when a file is read, since the page's own edits can leave it
/// untidy: what of it would cut wrongly is refused here.
pub fn refusals(project: &Project, step: &Step) -> Vec<String> {
    let regions: Vec<&DesignRegion> = project
        .design
        .iter()
        .flat_map(|d| &d.regions)
        .filter(|r| step.region_ids.contains(&r.id))
        .collect();
    let ids = |keep: &dyn Fn(&DesignRegion) -> bool| -> Vec<u32> {
        regions.iter().filter(|r| keep(r)).map(|r| r.id).collect()
    };
    let model = ids(&|r| is_model_shape(r));
    let mut out = Vec::new();

    if step.from_model.is_some() {
        let drawn = ids(&|r| !is_model_shape(r));
        if !drawn.is_empty() && !model.is_empty() {
            out.push(format!(
                "The part's shapes and drawn shapes: not in one operation. {} drawn: take out the one or the other.",
                capital(&shapes_named(&drawn, "is", "are"))
            ));
        } else if !drawn.is_empty() {
            out.push(format!(
                "The step takes its depths from the part, and {} drawn, with no depths: choose the part's shapes.",
                shapes_named(&drawn, "is", "are")
            ));
        }
    }

    let lost = ids(&|r| r.feature.as_ref().is_some_and(|f| f.lost));
    if !lost.is_empty() {
        let (count, them, others) = match lost.len() {
            1 => ("1 of its shapes is".to_string(), "it", "another"),
            n => (format!("{n} of its shapes are"), "them", "others"),
        };
        out.push(format!(
            "{count} not on the part as it now is ({}): take {them} out, or choose {others}.",
            list_of_shapes(&lost)
        ));
    }

    if step.task.is_inlay() && !model.is_empty() {
        out.push(format!(
            "{} the part's: an inlay is for drawn shapes. Draw it over the part, as on any stock.",
            capital(&shapes_named(&model, "is", "are"))
        ));
    }

    let parts = project.design.iter().flat_map(|d| &d.models);
    let parts: Vec<u32> = parts.map(|m| m.id).collect();
    let orphans = ids(&|r| {
        r.feature
            .as_ref()
            .is_some_and(|f| !parts.contains(&f.model))
    });
    if !orphans.is_empty() {
        let them = if orphans.len() == 1 { "it" } else { "them" };
        out.push(format!(
            "{} of a part that is no longer in the drawing: take {them} out of the step.",
            capital(&shapes_named(&orphans, "is", "are"))
        ));
    }

    let scaled = project
        .design
        .as_ref()
        .is_some_and(|d| d.scale != 1.0 || d.mirror != d.laid_mirror);
    if scaled && !model.is_empty() {
        out.push(format!(
            "{} the part's, in a drawing that is scaled or mirrored, and would be scaled with it: open the project in the app, which works the scale into the drawn shapes alone.",
            capital(&shapes_named(&model, "is", "are"))
        ));
    }

    for check in project.model_checks() {
        if !(check.refused && check.kind == ModelCheckKind::TooHigh) {
            continue;
        }
        let its = ids(&|r| r.feature.as_ref().is_some_and(|f| f.model == check.model));
        if !its.is_empty() {
            out.push(format!(
                "{} So {} not cut.",
                check.text,
                shapes_named(&its, "is", "are")
            ));
        }
    }
    out
}

/// A shape cut to the numbers typed into its step.
fn typed(task: &Task, shape: u32) -> ShapeCut {
    let cut = |start: f64, depth: Option<f64>| ShapeCut {
        shape,
        start,
        through: depth.is_none(),
        depth,
        side: None,
        width: None,
        nothing_to_cut: None,
        part: None,
        width_from: None,
        levels: Vec::new(),
    };
    match *task {
        Task::Pocket {
            depth, start_depth, ..
        }
        | Task::Facing {
            depth, start_depth, ..
        } => cut(start_depth, Some(depth)),
        Task::Contour {
            side,
            depth,
            start_depth,
            ..
        } => ShapeCut {
            side: Some(side),
            ..cut(start_depth, depth)
        },
        Task::Drill {
            depth, start_depth, ..
        } => cut(start_depth, depth),
        // A thread's length is from where its holes start.
        Task::Thread {
            depth, start_depth, ..
        } => cut(start_depth, depth.map(|d| start_depth + d)),
        Task::Chamfer {
            side,
            width,
            start_depth,
            ..
        } => ShapeCut {
            through: false,
            side: Some(side),
            width: Some(width),
            ..cut(start_depth, None)
        },
        // An inlay's pocket is as deep as its numbers below the surface it
        // is cut into.
        Task::Vcarve {
            engagement_depth,
            glue_gap,
            start_depth,
            ..
        } => cut(start_depth, Some(start_depth + engagement_depth + glue_gap)),
        Task::Flat {
            pocket_depth,
            start_depth,
            ..
        } => cut(start_depth, Some(start_depth + pocket_depth)),
        Task::Glue { .. } | Task::Saw { .. } | Task::Turn(_) | Task::Lathe(_) | Task::PartOff(_) | Task::Grooves(_) => cut(0.0, Some(0.0)),
        // It has no numbers to cut a drawn shape to, and its build refuses one.
        Task::Finish(_) => cut(0.0, Some(0.0)),
        Task::Locate(ref locate) => cut(0.0, locate.depth),
    }
}

/// One of the areas a pocket on a part's outline clears: see
/// [`outline_areas`].
#[derive(Debug, Clone, PartialEq)]
pub struct AreaCut {
    /// Which level it is: its [`FlatArea::key`].
    pub key: String,
    /// Where it lies, mm, as the outline's shapes lie.
    pub region: crate::geom::Region,
    /// How deep the cut starts and ends, mm below the stock's surface.
    pub start: f64,
    pub depth: f64,
    /// It runs out to the outline, with no wall there.
    pub open: bool,
}

/// The areas of a part's outline, shape `shape`, that a pocket on it
/// clears: those of the levels the step picked on it, or all of them where
/// it picked none ([`crate::project::FromModel::levels`]).
pub fn picked_areas<'a>(step: &Step, shape: u32, outline: &'a Feature) -> Vec<&'a FlatArea> {
    match step.from_model.as_ref().and_then(|tie| tie.levels_of(shape)) {
        Some(keys) => outline.areas.iter().filter(|area| keys.contains(&area.key)).collect(),
        None => outline.areas.iter().collect(),
    }
}

/// The levels the step picked on a part's outline, shape `shape`, that no
/// area of the outline has: lost, as a shape not in the part's new file
/// is, and cut by nothing. In the step's order, each once.
pub fn lost_levels(step: &Step, shape: u32, outline: &Feature) -> Vec<String> {
    let Some(keys) = step.from_model.as_ref().and_then(|tie| tie.levels_of(shape)) else {
        return Vec::new();
    };
    let mut lost: Vec<String> = Vec::new();
    for key in keys {
        if !outline.areas.iter().any(|area| &area.key == key) && !lost.contains(key) {
            lost.push(key.clone());
        }
    }
    lost
}

/// What is said of the levels picked on shape `shape`, a part's outline,
/// that are lost: "1 of the levels picked on shape 13, the part's outline,
/// is not on the part as it now is: take it out, or choose another."
pub fn lost_levels_said(shape: u32, lost: usize) -> String {
    let (count, them, others) = match lost {
        1 => ("1 of the levels picked on".to_string(), "it", "another"),
        n => (format!("{n} of the levels picked on"), "them", "others"),
    };
    let verb = if lost == 1 { "is" } else { "are" };
    format!(
        "{count} shape {shape}, the part's outline, {verb} not on the part as it now is: take {them} out, or choose {others}."
    )
}

/// One level a pocket clears of a part's outline, as [`cleared_levels`]
/// works it out.
struct ClearedLevel<'a> {
    area: &'a FlatArea,
    /// The level as a shape of its own: an area, its top where the material
    /// above it really begins.
    feature: Feature,
    /// How much higher than its top it starts: [`left_above`].
    above: f64,
    cut: ShapeCut,
    /// Nothing of it is cut by what is typed: [`LevelCut::by_typing`].
    by_typing: bool,
}

/// How a pocket tied to the model cuts each level it clears of a part's
/// outline, shape `shape`: each of the areas the outline keeps, of those the
/// step picked on it or of all where it picked none ([`picked_areas`]), from
/// its top to its floor, less what is left above the floor, as a pocket on
/// the area alone would; or from the start and to the depth typed for it
/// ([`crate::project::FromModel::level_cuts`]). In the order the outline
/// keeps them, also those with nothing to cut. Fails where an area begins
/// above the stock's surface.
///
/// A level starts where its material really begins: at the floor, as it is
/// really cut, of the deepest of the levels it lies in that is cleared, by
/// this step or by one before it in the list ([`floor_round`]), and at the
/// stock's surface where none is. So where the one right round it is left
/// out, it starts on the one round that: to clear a level takes the wood over
/// all that lies in it. A level typed to start no higher than it ends is not
/// cleared. With a start typed for it, it starts there, whatever lies above.
///
/// A level's area holds the deeper ones inside it. So of a level that lies in
/// one cleared as deep as it is, or deeper, as typed, nothing is left to cut.
fn cleared_levels<'a>(
    project: &Project,
    step: &Step,
    shape: u32,
    outline: &'a Feature,
    leave: f64,
) -> Result<Vec<ClearedLevel<'a>>, String> {
    let thickness = project.base.thickness;
    let tie = step.from_model.as_ref();
    let picked = picked_areas(step, shape, outline);
    let some = tie.and_then(|tie| tie.levels_of(shape)).is_some();
    let ends = |area: &FlatArea| tie.map_or_else(LevelEnds::default, |tie| tie.level_ends(shape, &area.key));
    let any_typed = picked.iter().any(|area| !ends(area).is_empty());
    // The highest first, so that what is cleared round each is known.
    let mut from_the_top: Vec<usize> = (0..picked.len()).collect();
    from_the_top.sort_by(|a, b| picked[*b].floor.total_cmp(&picked[*a].floor));
    let mut worked_out: Vec<(usize, ClearedLevel)> = Vec::new();
    let names = LevelNames::of(project, step);
    for at in from_the_top {
        let area = picked[at];
        let typed = ends(area);
        let end = typed.depth.unwrap_or(thickness - area.floor);
        let (top, above) = match area.top {
            None => (None, 0.0),
            // All of them, as the part has them: the one round it is cleared.
            Some(top) if !some && !any_typed => {
                let above = lifted(project, step, outline.model, top, &area.region());
                (Some(top), if ends_below(thickness - top - above, end, thickness) { above } else { above.max(0.0) })
            }
            Some(top) => {
                let lies = area.region();
                // Whether this step clears what it clears of the level round
                // it at height `floor`.
                let in_this_step = |floor: f64| {
                    let mut round = worked_out
                        .iter()
                        .filter(|(_, l)| (l.area.floor - floor).abs() <= ON_THE_BOTTOM && overlap(&l.area.region(), &lies))
                        .peekable();
                    if round.peek().is_some() {
                        round.all(|(_, l)| l.cut.nothing_to_cut.is_none())
                    } else {
                        // No level has its floor there: all are cleared, and
                        // so is what is over it.
                        !some && (floor - top).abs() <= ON_THE_BOTTOM
                    }
                };
                let gone = |floor: f64| in_this_step(floor) || material_above_gone(project, step, outline.model, floor, &lies);
                floor_round(project, step, outline.model, &outline.areas, top, &lies, end, &gone).map_or((None, 0.0), |(top, above)| (Some(top), above))
            }
        };
        let feature = Feature {
            kind: FeatureKind::Area,
            top,
            floor: area.floor,
            open: None,
            hole: None,
            edge: None,
            lost: false,
            areas: Vec::new(),
            ..outline.clone()
        };
        let named = names.with_its_depth(shape, &area.key, thickness - area.floor);
        let cut = to_the_model(project, step, &named, shape, &feature, leave, above, typed)?;
        let by_typing = cut.nothing_to_cut.is_some() && !typed.is_empty();
        worked_out.push((at, ClearedLevel { area, feature, above, cut, by_typing }));
    }
    worked_out.sort_by_key(|(at, _)| *at);
    let mut out: Vec<ClearedLevel> = worked_out.into_iter().map(|(_, level)| level).collect();
    if any_typed {
        // Of each level, the one it lies in that takes all of it away.
        let taken: Vec<Option<String>> = out
            .iter()
            .map(|level| {
                let depth = level.cut.depth.filter(|_| level.cut.nothing_to_cut.is_none())?;
                let round = out.iter().find(|round| {
                    round.area.floor > level.area.floor + ON_THE_BOTTOM
                        && round.cut.nothing_to_cut.is_none()
                        && round.cut.depth.is_some_and(|d| d >= depth - SAME_CUT)
                        && round.cut.start <= level.cut.start + SAME_CUT
                        && overlap(&round.area.region(), &level.area.region())
                })?;
                let deep = |level: &ClearedLevel| thickness - level.area.floor;
                let called = match names.called(shape, &round.area.key) {
                    Some(called) => called.to_string(),
                    None => names.with_its_depth(shape, &round.area.key, deep(round)),
                };
                Some(nothing_left(&names.with_its_depth(shape, &level.area.key, deep(level)), &called, round.cut.depth?))
            })
            .collect();
        for (level, taken) in out.iter_mut().zip(taken) {
            if taken.is_some() {
                level.by_typing = true;
                level.cut.nothing_to_cut = taken;
            }
        }
    }
    Ok(out)
}

/// Two shapes that share less than this, mm², lie beside each other: what the
/// rounding of two outlines that run along each other leaves.
const OVERLAP: f64 = 0.01;

/// Whether two shapes share more than the rounding of their outlines.
fn overlap(a: &Region, b: &Region) -> bool {
    let extent = |r: &Region| {
        r.outer.iter().fold([f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY], |b, q| {
            [b[0].min(q[0]), b[1].min(q[1]), b[2].max(q[0]), b[3].max(q[1])]
        })
    };
    let (p, q) = (extent(a), extent(b));
    p[0] < q[2]
        && q[0] < p[2]
        && p[1] < q[3]
        && q[1] < p[3]
        && intersection(a, std::slice::from_ref(b)).iter().map(Region::area).sum::<f64>() > OVERLAP
}

/// Whether a cut typed to start at its end, or below it, cuts nothing: the
/// end typed, or `own`, the part's.
fn ends_where_it_starts(typed: LevelEnds, own: f64) -> bool {
    typed.start.is_some_and(|start| typed.depth.unwrap_or(own) <= start)
}

/// What a pocket tied to the model clears of a part's outline, shape
/// `shape`, each area from where to where it is cut ([`cleared_levels`]).
/// Those with nothing to cut are left out. Fails where an area begins above
/// the stock's surface.
pub fn outline_areas(
    project: &Project,
    step: &Step,
    shape: u32,
    outline: &Feature,
    leave: f64,
) -> Result<Vec<AreaCut>, String> {
    Ok(cleared_levels(project, step, shape, outline, leave)?
        .into_iter()
        .filter(|level| level.cut.nothing_to_cut.is_none())
        .filter_map(|ClearedLevel { area, cut, .. }| {
            let placed = match project.design.as_ref() {
                Some(design) => design.placed_area(area),
                None => area.clone(),
            };
            Some(AreaCut {
                key: area.key.clone(),
                region: placed.region(),
                start: cut.start,
                depth: cut.depth?,
                open: area.open,
            })
        })
        .collect())
}

/// A pocket on a part's outline: from where its shallowest area starts to
/// where its deepest ends, and how each of its levels is cut. See
/// [`cleared_levels`].
fn outline_pocket(
    project: &Project,
    step: &Step,
    shape: u32,
    feature: &Feature,
    leave: f64,
) -> Result<ShapeCut, String> {
    let cleared = cleared_levels(project, step, shape, feature, leave)?;
    let letters = level_letters(project, feature);
    let cut: Vec<(f64, f64)> = cleared
        .iter()
        .filter(|level| level.cut.nothing_to_cut.is_none())
        .filter_map(|level| Some((level.cut.start, level.cut.depth?)))
        .collect();
    let start = cut.iter().map(|c| c.0).fold(f64::INFINITY, f64::min);
    let depth = cut.iter().map(|c| c.1).fold(f64::NEG_INFINITY, f64::max);
    let picked = step.from_model.as_ref().and_then(|tie| tie.levels_of(shape)).is_some();
    let nothing_to_cut = if feature.areas.is_empty() {
        Some(format!(
            "Shape {shape}, the part's outline, has no flat floor above the part's bottom to clear down to."
        ))
    } else if picked && cleared.is_empty() {
        Some(lost_levels_said(shape, lost_levels(step, shape, feature).len()))
    } else if !cut.is_empty() {
        None
    } else if let (true, [level]) = (picked || cleared.iter().any(|level| level.by_typing), cleared.as_slice()) {
        // One level alone says why itself.
        level.cut.nothing_to_cut.clone()
    } else if cleared.iter().any(|level| level.by_typing) {
        Some(format!(
            "Shape {shape}, the part's outline, has nothing to cut: none of the levels cleared on it ends below where it starts, as typed."
        ))
    } else if picked && leave > 0.0 {
        Some(format!(
            "Leaving {} mm above the floors leaves nothing of the levels picked on shape {shape}, the part's outline, to cut.",
            millimetres(leave)
        ))
    } else if picked {
        Some(format!(
            "The levels picked on shape {shape}, the part's outline, have nothing to cut: no floor of them lies below its top."
        ))
    } else if leave > 0.0 {
        Some(format!(
            "Leaving {} mm above the floors leaves nothing of shape {shape}, the part's outline, to cut.",
            millimetres(leave)
        ))
    } else {
        Some(format!(
            "Shape {shape}, the part's outline, has nothing to cut: no floor of the part lies below its top."
        ))
    };
    Ok(ShapeCut {
        shape,
        start: if cut.is_empty() { 0.0 } else { start },
        depth: Some(if cut.is_empty() { 0.0 } else { depth }),
        through: cleared.iter().any(|level| level.cut.nothing_to_cut.is_none() && level.cut.through),
        side: Some(Side::Inside),
        width: None,
        nothing_to_cut,
        part: None,
        width_from: None,
        // An area without a key cannot be told from the others.
        levels: cleared
            .into_iter()
            .filter(|level| !level.area.key.is_empty())
            .map(|level| LevelCut {
                key: level.area.key.clone(),
                letter: letters.iter().find(|(key, _)| *key == level.area.key).map(|(_, letter)| letter.clone()).unwrap_or_default(),
                start: level.cut.start,
                depth: level.cut.depth.unwrap_or(0.0),
                through: level.cut.through && level.cut.nothing_to_cut.is_none(),
                nothing_to_cut: level.cut.nothing_to_cut,
                part: level.cut.part,
                by_typing: level.by_typing,
            })
            .collect(),
    })
}

/// A pocket that clears down to the part ([`crate::project::FromModel::to_model`])
/// on a part's outline, shape `shape`: from `toModel.start` down to its
/// deepest level, never through. `leave`, `levels` and `depths` are not
/// used. Has nothing to cut where it starts at or below that.
///
/// The deepest level is a stand-in for the last level the build cuts
/// ([`crate::levels::depths`]), which needs the part's triangles: this needs
/// only the shapes, and is what the row shows and `built` records. It is
/// `toModel.deepest` where that is given and shallower, else the floor of the
/// lowest flat area the outline keeps; and never nearer the part's own
/// bottom than the step's tab thickness, which holds the part where its
/// surface runs down to it, as a dome's does, nor through the stock
/// ([`reached_down_to_the_part`]); each less the allowance, as the levels
/// have it. The last level is the same but for its floor, the lowest
/// surface seen from above, which no flat area lies below: so the stand-in
/// is never deeper than the last level, by more than a hundredth where flat
/// heights that close are one, and is shallower where the part goes on down
/// below its lowest flat area on a slope. One way it is deeper: where the
/// surface runs down to the part's bottom, as a dome's does, the build finds
/// that lowest surface where the area round its foot first counts, some
/// tenths of a mm up, and stops there where the tabs are thinner (0.08 mm
/// above the stand-in on a dome at the least tab thickness, 0.1). A floor is
/// never so: its own area counts, and [`holds_the_floor`] is exact.
fn down_to_the_part(
    project: &Project,
    step: &Step,
    shape: u32,
    outline: &Feature,
    to_model: &crate::project::ToModel,
) -> ShapeCut {
    let thickness = project.base.thickness;
    let lowest = outline
        .areas
        .iter()
        .map(|area| thickness - area.floor - to_model.allowance)
        .fold(f64::NEG_INFINITY, f64::max);
    let held = reached_down_to_the_part(project, step, outline, to_model);
    let depth = if lowest.is_finite() { lowest.min(held) } else { held };
    let start = to_model.start;
    let nothing_to_cut = (depth <= start).then(|| {
        format!(
            "Shape {shape}, the part's outline, has nothing to cut down to the part: it starts at {} mm, and the part is cleared to {} mm at the deepest.",
            millimetres(start),
            millimetres(depth.max(0.0))
        )
    });
    ShapeCut {
        shape,
        start,
        depth: Some(depth.max(0.0)),
        through: false,
        side: Some(Side::Inside),
        width: None,
        nothing_to_cut,
        part: None,
        width_from: None,
        levels: Vec::new(),
    }
}

/// The deepest a pocket down to the part may clear part `outline` to, mm
/// below the stock's top, whatever the part's surface, as the levels have
/// it ([`crate::levels::deepest_over`]): `toModel.deepest` where that is
/// given and shallower, never nearer the part's own bottom than the step's
/// tab thickness, nor through the stock, less the allowance. The part's
/// bottom is its outline's floor, lifted or not. The stand-in row and
/// [`holds_the_floor`] both go by it.
fn reached_down_to_the_part(
    project: &Project,
    step: &Step,
    outline: &Feature,
    to_model: &crate::project::ToModel,
) -> f64 {
    reached_over(project, step, outline.floor, to_model)
}

/// [`reached_down_to_the_part`] of a part whose own bottom is `bottom` mm
/// above the stock's.
fn reached_over(project: &Project, step: &Step, bottom: f64, to_model: &crate::project::ToModel) -> f64 {
    let clearing = crate::levels::Clearing {
        thickness: project.base.thickness,
        allowance: to_model.allowance,
        start: to_model.start,
        deepest: to_model.deepest,
        margin: 0.0,
        skin: crate::project::Setup::of(project, step).tab_thickness,
    };
    crate::levels::deepest_over(&clearing, bottom)
}

/// The own bottom of part `model`, mm above the stock's: the floor of its
/// outline where the drawing has one, else how high it is lifted.
fn part_bottom(project: &Project, model: u32) -> f64 {
    let Some(design) = &project.design else {
        return 0.0;
    };
    design
        .regions
        .iter()
        .filter_map(|r| r.feature.as_ref())
        .filter(|f| f.model == model && f.kind == FeatureKind::Outline && !f.lost)
        .map(|f| f.floor)
        .reduce(f64::min)
        .or_else(|| design.models.iter().find(|m| m.id == model).map(|m| m.lift))
        .unwrap_or(0.0)
}

/// A pocket that clears down to the part held to a sloped or curved face of
/// it, shape `shape`: from `toModel.start` down to the face's lowest point,
/// less the allowance, and no deeper than the part may be cleared to
/// ([`reached_down_to_the_part`]), never through. It clears only beside
/// and over the face, level by level: the build bounds it. Has nothing to
/// cut where it starts at or below that.
fn surface_down_to_the_part(
    project: &Project,
    step: &Step,
    shape: u32,
    surface: &Feature,
    to_model: &crate::project::ToModel,
) -> ShapeCut {
    let thickness = project.base.thickness;
    let held = reached_over(project, step, part_bottom(project, surface.model), to_model);
    // How far down the face's lowest point is, and the cut to it with the
    // allowance left on the part.
    let face = thickness - surface.floor;
    let to_it = face - to_model.allowance;
    let depth = held.min(to_it);
    let start = to_model.start;
    let nothing_to_cut = (depth <= start).then(|| {
        let why = if face <= start {
            format!("it starts at {} mm, and the face ends at {} mm", millimetres(start), millimetres(face.max(0.0)))
        } else if to_it <= start {
            format!(
                "its lowest point is {} mm down, and leaving {} mm on the part leaves nothing of it to cut below {} mm, where it starts",
                millimetres(face),
                millimetres(to_model.allowance),
                millimetres(start)
            )
        } else {
            format!("it starts at {} mm, and the part is cleared to {} mm at the deepest", millimetres(start), millimetres(held.max(0.0)))
        };
        format!("Shape {shape}, a sloped or curved face, has nothing to cut down to the part: {why}.")
    });
    ShapeCut {
        shape,
        start,
        depth: Some(depth.max(0.0)),
        through: false,
        side: Some(Side::Inside),
        width: None,
        nothing_to_cut,
        part: None,
        width_from: None,
        levels: Vec::new(),
    }
}

/// Whether a model's shape has its floor on its part's own bottom: that is
/// the part's outline and a way right through it too. Such a shape goes down
/// to that bottom, lifted or not.
fn on_its_bottom(project: &Project, feature: &Feature) -> bool {
    let lift = project
        .design
        .as_ref()
        .and_then(|d| d.models.iter().find(|m| m.id == feature.model))
        .map_or(0.0, |m| m.lift);
    feature.kind != FeatureKind::Hole && (feature.floor - lift).abs() <= ON_THE_BOTTOM
}

/// What a build says of a step tied to the model whose `leave` is more than
/// 0 where some of its shapes are cut with none of it: a cut right through
/// the stock, and a shape whose floor is the part's own bottom, its outline
/// or a way through it. One note for the step, naming them. None where
/// `leave` is 0, where every shape takes it, or for a chamfer, which the
/// agent's command refuses a `leave` for. Nor for finishing to the model,
/// which keeps it and does not use it.
pub fn leave_not_applied(project: &Project, step: &Step, cuts: &[ShapeCut]) -> Option<String> {
    let tied = step
        .from_model
        .as_ref()
        .filter(|_| step.task.can_take_heights_from_the_model())?;
    if tied.leave <= 0.0 || matches!(step.task, Task::Chamfer { .. } | Task::Thread { .. } | Task::Finish(_)) {
        return None;
    }
    let regions = project.design.as_ref().map_or(&[][..], |d| &d.regions[..]);
    let ids: Vec<u32> = cuts
        .iter()
        // A shape with a depth typed is cut to it, and none is left on it.
        .filter(|cut| cut.nothing_to_cut.is_none() && tied.depth_of(cut.shape).is_none())
        .filter(|cut| {
            let feature = regions
                .iter()
                .find(|r| r.id == cut.shape)
                .and_then(|r| r.feature.as_ref());
            // A pocket on an outline takes the leave on each flat area it
            // clears. None of those has its floor on the part's own bottom:
            // the areas are found only above it, so the leave always applies.
            // Nor does a sloped or curved face, which only a pocket down to
            // the part takes, and that keeps its leave and does not use it.
            let outline_pocket = feature.is_some_and(|f| matches!(f.kind, FeatureKind::Outline | FeatureKind::Surface))
                && matches!(step.task, Task::Pocket { .. });
            !outline_pocket
                && (cut.through || feature.is_some_and(|f| on_its_bottom(project, f)))
        })
        .map(|cut| cut.shape)
        .collect();
    if ids.is_empty() {
        return None;
    }
    Some(format!(
        "{} mm left above the floors was asked for, and none is left on {}: {} cut right through the stock or down to the part's own bottom. To leave material there, draw a shape with its own depth.",
        millimetres(tied.leave),
        list_of_shapes(&ids),
        if ids.len() == 1 { "it is" } else { "they are" },
    ))
}

/// What a build says of a step tied to the model whose shapes the part cuts
/// right through and that are cut short of the stock's bottom, to the depths
/// typed for them: one note for the step, naming them. None where there is
/// none.
pub fn cut_short(step: &Step, cuts: &[ShapeCut]) -> Option<String> {
    let ids: Vec<u32> = cuts
        .iter()
        .filter(|cut| cut.nothing_to_cut.is_none() && !cut.through)
        .filter(|cut| cut.part.as_ref().is_some_and(|part| part.through))
        .map(|cut| cut.shape)
        .collect();
    if ids.is_empty() {
        return None;
    }
    let tabs = matches!(step.task, Task::Contour { tabs: true, .. });
    let one = ids.len() == 1;
    Some(format!(
        "{} right through in the part, and {} cut to the {} typed, short of the stock's bottom: not through{}.",
        capital(&shapes_named(&ids, "goes", "go")),
        if one { "is" } else { "are" },
        if one { "depth" } else { "depths" },
        if tabs { ", and with no tabs" } else { "" }
    ))
}

/// A model's shape cut by a step tied to the model, `named` so where
/// something is said of it: from its top to its floor, less what is left above
/// the floor. It starts `above` higher than its top, by the material that may
/// be left above the floor its top is on. A start typed for it is where it
/// starts whatever lies above, and a depth typed where it ends, with nothing
/// left above it; a depth typed alone moves its start by nothing. A pocket on
/// the part's outline clears the areas it keeps: see [`outline_areas`].
#[allow(clippy::too_many_arguments)]
fn to_the_model(
    project: &Project,
    step: &Step,
    named: &str,
    shape: u32,
    feature: &Feature,
    leave: f64,
    above: f64,
    typed: LevelEnds,
) -> Result<ShapeCut, String> {
    let own = part_cut(project, step, named, shape, feature, leave, above)?;
    if typed.is_empty() {
        return Ok(own);
    }
    let thickness = project.base.thickness;
    let part = Some(PartCut {
        start: own.start,
        depth: own.depth,
        through: own.through,
        nothing: own.nothing_to_cut.is_some(),
    });
    // A shape that begins at the stock's bottom has nothing to cut, however
    // deep it is typed; it says the depth typed, which its row shows.
    if typed.start.is_none() && own.start >= thickness - ON_THE_BOTTOM {
        return Ok(ShapeCut {
            depth: typed.depth,
            part,
            ..own
        });
    }
    let start = typed.start.unwrap_or(own.start);
    let (depth, through) = match typed.depth {
        Some(depth) => (Some(depth), depth >= thickness - ON_THE_BOTTOM),
        None if feature.floor <= ON_THE_BOTTOM => (None, true),
        None => (own.depth, false),
    };
    let end = depth.unwrap_or(thickness);
    let nothing_to_cut = (end <= start).then(|| {
        let (named, start, end) = (capital(named), millimetres(start), millimetres(end));
        match (typed.start, typed.depth) {
            (None, _) => format!("{named} has nothing to cut: the depth typed, {end} mm, is not below where its cut starts, {start} mm."),
            (_, None) => format!("{named} has nothing to cut: the start typed, {start} mm, is not above where its cut ends, {end} mm."),
            _ => format!("{named} has nothing to cut: the start typed, {start} mm, is not above the depth typed, {end} mm."),
        }
    });
    Ok(ShapeCut {
        start,
        depth,
        through: nothing_to_cut.is_none() && through,
        nothing_to_cut,
        part,
        ..own
    })
}

/// A kind of step that may take its depths from the part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tied {
    Pocket,
    Contour,
    Chamfer,
    Drill,
    Thread,
    Finish,
}

impl Tied {
    /// Every kind the screens have, in the order their table lists them.
    pub const ALL: [Tied; 6] = [Tied::Pocket, Tied::Contour, Tied::Chamfer, Tied::Drill, Tied::Thread, Tied::Finish];

    /// The kind of a step's task, or None for one that is never tied.
    pub fn of(task: &Task) -> Option<Tied> {
        match task {
            Task::Pocket { .. } => Some(Tied::Pocket),
            Task::Contour { .. } => Some(Tied::Contour),
            Task::Chamfer { .. } => Some(Tied::Chamfer),
            Task::Drill { .. } => Some(Tied::Drill),
            Task::Thread { .. } => Some(Tied::Thread),
            Task::Finish(_) => Some(Tied::Finish),
            _ => None,
        }
    }

    /// The step's type, as the file names it.
    pub fn name(self) -> &'static str {
        match self {
            Tied::Pocket => "pocket",
            Tied::Contour => "contour",
            Tied::Chamfer => "chamfer",
            Tied::Drill => "drill",
            Tied::Thread => "thread",
            Tied::Finish => "finish",
        }
    }

    /// Whether a step of this kind cuts a part's shape of kind `kind`,
    /// `round` where it is a round hole or an area with one, `plain` where it
    /// is a plain edge, sharp, with no bevel or rounding of its own,
    /// `partial` where it is an edge along part of its rim only. A pocket
    /// clears what is inside a shape, which of an edge is the part itself,
    /// and of the outline the areas it keeps; a contour goes round any but a
    /// plain edge, which is only a line on the part's top, or an edge along
    /// part of its rim, which it would cut all the way round; a drilling
    /// takes round holes, and would go down through the middle of anything
    /// else, and so does a thread; a chamfer has nothing to shape but an edge, plain, all round or
    /// along part of its rim. A sloped or curved face only a pocket takes, and
    /// only one that clears down to the part, which [`shape_cuts`] holds it
    /// to, and finishing to the model, which takes those and the outline
    /// alone. The one rule: the page reads it from the screens' values
    /// ([`cut_kinds_for_screens`]).
    pub fn cuts(self, kind: FeatureKind, round: bool, plain: bool, partial: bool) -> bool {
        use FeatureKind::{Area, Edge, Hole, Outline, Surface};
        match (self, kind) {
            (Tied::Pocket, Surface) => true,
            (Tied::Finish, kind) => matches!(kind, Outline | Surface),
            (_, Surface) => false,
            (Tied::Pocket, kind) => matches!(kind, Outline | Area | Hole),
            (Tied::Contour, kind) => !((plain || partial) && kind == Edge),
            (Tied::Chamfer, kind) => kind == Edge,
            (Tied::Drill | Tied::Thread, kind) => round && matches!(kind, Area | Hole),
        }
    }
}

/// The shapes of a part each kind of step tied to it cuts, for the screens:
/// by step type, the kinds of shape it cuts, as the file names them, with
/// "area_with_hole" for an area that has a round hole, "edge_plain" for a
/// plain edge and "edge_partial" for a bevel or a rounding along part of its
/// rim (`edge.along`), "edge" being one bevelled or rounded all round, and
/// "surface" for a sloped or curved face, which a pocket takes only where it
/// clears down to the part. As [`Tied::cuts`] says it, every kind asked of it.
pub fn cut_kinds_for_screens() -> serde_json::Value {
    use FeatureKind::{Area, Edge, Hole, Outline, Surface};
    // Each kind as a shape has it: a hole is always round, an area may be,
    // an edge may be plain or along part of its rim.
    let shapes = [
        ("outline", Outline, false, false, false),
        ("area", Area, false, false, false),
        ("area_with_hole", Area, true, false, false),
        ("hole", Hole, true, false, false),
        ("edge", Edge, false, false, false),
        ("edge_plain", Edge, false, true, false),
        ("edge_partial", Edge, false, false, true),
        ("surface", Surface, false, false, false),
    ];
    Tied::ALL
        .iter()
        .map(|tied| {
            let kinds: Vec<&str> = shapes
                .iter()
                .filter(|(_, kind, round, plain, partial)| tied.cuts(*kind, *round, *plain, *partial))
                .map(|(name, ..)| *name)
                .collect();
            (tied.name().to_string(), serde_json::json!(kinds))
        })
        .collect::<serde_json::Map<_, _>>()
        .into()
}

/// What the part alone cuts of a model's shape: see [`to_the_model`].
fn part_cut(
    project: &Project,
    step: &Step,
    named: &str,
    shape: u32,
    feature: &Feature,
    leave: f64,
    above: f64,
) -> Result<ShapeCut, String> {
    let thickness = project.base.thickness;
    if feature.kind == FeatureKind::Outline && matches!(step.task, Task::Pocket { .. }) {
        return outline_pocket(project, step, shape, feature, leave);
    }
    let round = feature.kind == FeatureKind::Hole || feature.hole.is_some();
    let plain = is_plain_edge(feature);
    let partial = feature.edge.is_some_and(|edge| edge.along.is_some());
    let (what, side) = match feature.kind {
        FeatureKind::Edge if plain => ("a plain edge", feature.edge.map(|edge| edge.side)),
        FeatureKind::Edge if partial => ("a bevel or rounding along part of its rim", feature.edge.map(|edge| edge.side)),
        FeatureKind::Area if !round && matches!(step.task, Task::Drill { .. } | Task::Thread { .. }) => {
            ("an area with no round hole", Some(Side::Inside))
        }
        FeatureKind::Area => ("an area", Some(Side::Inside)),
        FeatureKind::Outline => ("the part's outline", Some(Side::Outside)),
        FeatureKind::Hole => ("a hole ending in a point", Some(Side::Inside)),
        FeatureKind::Edge => ("an edge", feature.edge.map(|edge| edge.side)),
        FeatureKind::Surface => {
            return Err(match step.task {
                Task::Pocket { .. } => {
                    format!("Shape {shape} is a sloped or curved face: a pocket cuts it only \"Down to the part\".")
                }
                _ => format!("Shape {shape} is a sloped or curved face, which only a pocket down to the part cuts."),
            })
        }
    };
    let operation = match step.task {
        Task::Pocket { .. } => "pocket",
        Task::Contour { .. } => "contour",
        Task::Chamfer { .. } => "chamfer",
        Task::Drill { .. } => "drilling",
        Task::Thread { .. } => "thread",
        Task::Finish(_) => "finishing",
        _ => "step",
    };
    let cuts = Tied::of(&step.task).is_some_and(|tied| tied.cuts(feature.kind, round, plain, partial));
    // What is left above the floors is for a pocket, a contour and a
    // drilling: a chamfer shapes its edge whole, and a thread is cut in
    // the hole as the part has it. And it is for floors: a
    // shape whose floor is the part's own bottom, its outline or a way
    // right through it, goes down to that bottom, lifted or not. Left
    // short of it, a hole would meet the bottom narrower than it is.
    let leave = match step.task {
        Task::Chamfer { .. } | Task::Thread { .. } => 0.0,
        _ if on_its_bottom(project, feature) => 0.0,
        _ => leave,
    };
    if !cuts {
        return Err(format!(
            "Shape {shape} is {what}, which a {operation} with depths from the part does not cut."
        ));
    }

    let top = feature.top.unwrap_or(thickness);
    if top > thickness + ON_THE_BOTTOM {
        return Err(format!(
            "{} begins {} mm up, above the surface of the stock, which is {} mm thick.",
            capital(named),
            millimetres(top),
            millimetres(thickness)
        ));
    }
    // Where the model has its material begin, and where the cut begins: higher
    // by what may be left above the floor round it, never above the surface.
    let begins = (thickness - top).max(0.0);
    // Less than a hundredth below the surface is at it: no machine tells
    // the two apart, and material to be gone above that is none to speak of.
    let start = match (begins - above).max(0.0) {
        start if start < AT_THE_SURFACE => 0.0,
        start => start,
    };
    if plain {
        return plain_edge_cut(project, step, shape, start, side);
    }
    let width = match step.task {
        Task::Chamfer { .. } => feature.edge.map(|edge| edge.width),
        _ => None,
    };
    let nothing = |depth: Option<f64>, why: String| ShapeCut {
        shape,
        start,
        through: false,
        depth,
        side,
        width,
        nothing_to_cut: Some(why),
        part: None,
        width_from: None,
        levels: Vec::new(),
    };
    if feature.floor <= ON_THE_BOTTOM {
        // A cut right through has to begin above the stock's bottom.
        if top <= ON_THE_BOTTOM {
            return Ok(nothing(
                Some(thickness),
                format!("{} has nothing to cut: it begins at the stock's bottom.", capital(named)),
            ));
        }
        return Ok(ShapeCut {
            shape,
            start,
            depth: None,
            through: true,
            side,
            width,
            nothing_to_cut: None,
            part: None,
            width_from: None,
            levels: Vec::new(),
        });
    }
    // A drill goes down to the point of a hole that ends in one.
    let floor = match (&step.task, feature.hole) {
        (
            Task::Drill { .. },
            Some(HoleShape {
                end: HoleEnd::Point,
                tip: Some(tip),
                ..
            }),
        ) => tip,
        _ => feature.floor,
    };
    let depth = thickness - floor - leave;
    // Judged from where the model has its material begin: what lies above that
    // is the material left above the floor round it, not this shape's.
    if depth <= begins {
        return Ok(nothing(
            Some(depth),
            if leave > 0.0 && thickness - floor > begins {
                format!(
                    "Leaving {} mm above the floor leaves nothing of {named} to cut: it is {} mm from its top to its floor.",
                    millimetres(leave),
                    millimetres(thickness - floor - begins)
                )
            } else {
                format!("{} has nothing to cut: its floor is not below its top.", capital(named))
            },
        ));
    }
    Ok(ShapeCut {
        shape,
        start,
        depth: Some(depth),
        through: false,
        side,
        width,
        nothing_to_cut: None,
        part: None,
        width_from: None,
        levels: Vec::new(),
    })
}

/// A part's plain edge, shape `shape`, in a chamfer: its top `start` mm
/// down, its material on `side`. A V-bit bevels it at its own angle, 45°
/// where none is chosen yet, as wide as the width typed for it or, where
/// none is, the step's own width; a corner-rounding bit rounds it to its
/// radius, whatever width is typed. Its foot is as deep below its top as the
/// bevel's width over the tangent of its angle, or the rounding's radius:
/// what is recorded of it, so that a width changed is a change. Has nothing
/// to cut less than a thousandth above the stock's bottom. Fails where the
/// width would take the bevel's foot below the stock's bottom, or is wider
/// than the stock, where the bit's radius would take the rounding's foot
/// below it, and where the edge is too near the bottom for any bevel at the
/// bit's angle.
fn plain_edge_cut(project: &Project, step: &Step, shape: u32, start: f64, side: Option<Side>) -> Result<ShapeCut, String> {
    let thickness = project.base.thickness;
    let typed = step.from_model.as_ref().and_then(|tied| tied.width_of(shape));
    let own = match step.task {
        Task::Chamfer { width, .. } => crate::project::FromModel::to_thousandths(width),
        _ => 0.0,
    };
    // At the stock's bottom there is no material below the edge: no bevel
    // and no rounding, and no width to say, which no number would mend.
    if crate::asked::thousandths(thickness - start) <= 0 {
        return Ok(ShapeCut {
            shape,
            start,
            depth: Some(thickness),
            through: false,
            side,
            width: None,
            nothing_to_cut: Some(format!("Shape {shape} has nothing to cut: it is a plain edge at the stock's bottom.")),
            part: None,
            width_from: None,
            levels: Vec::new(),
        });
    }
    let (width, from, down) = match plain_cut(project, step) {
        PlainCut::Round(radius) => {
            // To the thousandth, as a bevel's foot is judged.
            if crate::asked::thousandths(start + radius) > crate::asked::thousandths(thickness) {
                return Err(format!(
                    "The bit's corner radius, {} mm, would take the foot of the rounding on shape {shape}, a plain edge, below the stock's bottom, {} mm below the edge: choose a bit of a smaller radius.",
                    millimetres(radius),
                    millimetres(thickness - start)
                ));
            }
            (radius, WidthFrom::Bit, radius)
        }
        PlainCut::Bevel(angle) => {
            let (width, from) = match typed {
                Some(width) => (width, WidthFrom::Row),
                None => (own, WidthFrom::Step),
            };
            // Too near the bottom for a bevel a thousandth wide: no width
            // typed would do, and "at most 0 mm" would say one might.
            let longest = project.design.as_ref().map_or(f64::INFINITY, |d| {
                let (w, h) = d.placed_size();
                w.max(h)
            });
            if widest_bevel(thickness, start, angle, longest) <= 0.0 {
                return Err(format!(
                    "Shape {shape}, a plain edge, is {} mm above the stock's bottom: too near it for a bevel 0.001 mm wide at the bit's angle.",
                    millimetres(thickness - start)
                ));
            }
            // A width typed is judged as any bevel's typed is, in
            // `shape_cuts`, where it is refused as less than a thousandth.
            let refused = match from {
                WidthFrom::Row => width_past_the_stock(project, shape, width, angle, start),
                _ => step_width_refused(project, shape, width, angle, start),
            };
            if let Some(refused) = refused {
                return Err(refused);
            }
            (width, from, width / angle.to_radians().tan())
        }
    };
    Ok(ShapeCut {
        shape,
        start,
        depth: Some(start + down),
        through: false,
        side,
        width: Some(width),
        nothing_to_cut: None,
        part: None,
        width_from: Some(from),
        levels: Vec::new(),
    })
}

/// The widest a bevel's width may be typed for a chamfer's edge `cut`, mm to
/// the thousandth ([`widest_bevel`]): of a bevelled edge at its own angle, of
/// a plain edge at the step's V-bit's, 45° where none is chosen yet. None
/// for a step that is no chamfer, for a rounded edge, for a plain edge
/// while a corner-rounding bit is chosen, which takes no width, and for a
/// shape with nothing to cut.
pub fn widest_typed(project: &Project, step: &Step, cut: &ShapeCut) -> Option<f64> {
    if !matches!(step.task, Task::Chamfer { .. }) || step.from_model.is_none() || cut.nothing_to_cut.is_some() {
        return None;
    }
    let feature = project.design.as_ref()?.regions.iter().find(|r| r.id == cut.shape)?.feature.as_ref()?;
    let edge = feature.edge.filter(|_| feature.kind == FeatureKind::Edge)?;
    let angle = match (edge.angle, plain_cut(project, step)) {
        (Some(angle), _) => angle,
        (None, PlainCut::Bevel(angle)) if crate::edges::is_plain(&edge) => angle,
        _ => return None,
    };
    let longest = project.design.as_ref().map_or(f64::INFINITY, |d| {
        let (w, h) = d.placed_size();
        w.max(h)
    });
    Some(widest_bevel(project.base.thickness, cut.start, angle, longest))
}

/// Where the wood over a cut that lies over `lies` of part `model` begins:
/// the floor, as really cut, of the deepest of the levels it lies in that is
/// `gone`, cleared before it. The floor's height, and how much higher than it
/// the cut is to start ([`lifted`]). `areas` are the levels of the part's
/// outlines, `top` the height of the one right round the cut, or of what else
/// its top is on. A level cleared as deep as the cut's `end`, or deeper, is
/// passed over for one that is not, and with none but such ones the cut starts
/// where the part has that level's floor: that nothing is left of it is said
/// where it is found out. None where none is gone: the wood then stands from
/// the stock's surface.
#[allow(clippy::too_many_arguments)]
fn floor_round(
    project: &Project,
    step: &Step,
    model: u32,
    areas: &[FlatArea],
    top: f64,
    lies: &Region,
    end: f64,
    gone: &dyn Fn(f64) -> bool,
) -> Option<(f64, f64)> {
    let mut floors: Vec<f64> = vec![top];
    for area in areas.iter().filter(|a| a.floor > top + ON_THE_BOTTOM) {
        if !floors.iter().any(|f| (f - area.floor).abs() <= ON_THE_BOTTOM) && overlap(&area.region(), lies) {
            floors.push(area.floor);
        }
    }
    let thickness = project.base.thickness;
    let cleared: Vec<(f64, f64)> =
        floors.into_iter().filter(|floor| gone(*floor)).map(|floor| (floor, lifted(project, step, model, floor, lies))).collect();
    let lowest = |a: &(f64, f64), b: &(f64, f64)| (a.0 + a.1).total_cmp(&(b.0 + b.1));
    let left = cleared.iter().copied().filter(|(floor, above)| ends_below(thickness - floor - above, end, thickness));
    left.min_by(lowest)
        .or_else(|| cleared.iter().copied().min_by(lowest).map(|(floor, above)| (floor, above.max(0.0))))
}

/// Whether a cut that starts at `start` and ends at `end` has something to
/// cut in a stock `thickness` thick.
fn ends_below(start: f64, end: f64, thickness: f64) -> bool {
    start < end.min(thickness) - SAME_CUT
}

/// How much higher than the floor at height `floor` of part `model` a cut
/// that starts on it, over `lies`, is to start: the most material that may be
/// left above that floor, by this step or by any other step tied to the model
/// that holds a shape of the same part with that floor, whichever cuts it
/// ([`left_on_the_floor`]). A cut begun too high only cuts air; one begun
/// below material that is there by less than the plunge clearance would be fed
/// straight down into it. Less than 0, where nothing is left and this step or
/// one before it is typed to cut that floor deeper than the part has it.
fn lifted(project: &Project, step: &Step, model: u32, floor: f64, lies: &Region) -> f64 {
    let left = left_on_the_floor(project, step, model, floor, lies);
    if left > 0.0 {
        return left;
    }
    let deeper = cleared_before(project, step)
        .chain(Some(step))
        .map(|s| -typed_short_of_the_floor(project, s, model, floor, lies, true))
        .fold(0.0, f64::max);
    -deeper
}

/// A model's shape with an id of its own as step `step` cuts it, `typed` so:
/// its top where the wood over it really begins, and how much higher than
/// that it starts. Its own top, where what is right round it is cleared by
/// this step or by one before it; where that is not and a level further out
/// is, that one's floor ([`floor_round`]). Where none is, its own top still:
/// the wood over it is then to be gone otherwise, faced off or cleared by a
/// drawn step or by hand, which its file says, and the list where it is not.
///
/// An edge of a chamfer is not raised: its bevel is shaped from the edge's
/// own top, where the model has it, and would be cut that much too high.
/// What is left above it, if anything, its bit's flank takes on the way.
fn from_where_it_begins(project: &Project, step: &Step, region: &DesignRegion, feature: &Feature, typed: LevelEnds) -> (Feature, f64) {
    let Some(top) = feature.top.filter(|_| !matches!(step.task, Task::Chamfer { .. })) else {
        return (feature.clone(), 0.0);
    };
    let lies = region.to_region();
    let model = feature.model;
    let areas: Vec<FlatArea> = project
        .design
        .iter()
        .flat_map(|d| &d.regions)
        .filter_map(|r| r.feature.as_ref())
        .filter(|f| f.model == model && f.kind == FeatureKind::Outline && !f.lost)
        .flat_map(|f| f.areas.iter().cloned())
        .collect();
    let gone = |floor: f64| {
        (leaves_by_its_ends(step) && holds_the_floor(project, step, model, floor, Some(&lies)))
            || material_above_gone(project, step, model, floor, &lies)
    };
    let end = typed.depth.unwrap_or(project.base.thickness - feature.floor);
    let (top, above) = floor_round(project, step, model, &areas, top, &lies, end, &gone)
        .unwrap_or_else(|| (top, left_on_the_floor(project, step, model, top, &lies)));
    (Feature { top: Some(top), ..feature.clone() }, above)
}

/// [`left_on_the_floor`] of shape `shape` of the drawing; 0 for one
/// that is no shape of a part.
pub(crate) fn left_under_shape(project: &Project, step: &Step, shape: u32) -> f64 {
    let region = project.design.iter().flat_map(|d| &d.regions).find(|r| r.id == shape);
    region.map_or(0.0, |r| {
        let Some((feature, top)) = r.feature.as_ref().and_then(|f| Some((f, f.top?))) else {
            return 0.0;
        };
        left_on_the_floor(project, step, feature.model, top, &r.to_region())
    })
}

/// The most material that tied steps may leave on the floor at height `top`
/// of part `model` where `lies` is. By an end typed short of that floor, for
/// a shape or a level it is the floor of and that lies there, in this step or
/// any other tied to the model that is not left out of the files: what the end
/// is short by. And by a step's `leave`, where it still has one: this step's
/// own, and that of every other step tied to the model that holds a shape of
/// the same part with that floor, left out or not, as version 18 had it, so
/// that its files are cut as they were ([`leave_as_typed_ends`]). A chamfer leaves nothing, nor does a pocket that clears down to
/// the part by either, which it keeps and does not use. A chamfer, whose
/// bevel is not raised by it, comes down to its edge from that much higher.
fn left_on_the_floor(project: &Project, step: &Step, model: u32, top: f64, lies: &Region) -> f64 {
    let leaves = |s: &&Step| leaves_by_its_ends(s);
    let by_leave = project
        .steps
        .iter()
        .filter(|s| s.id != step.id)
        .filter(leaves)
        .filter(|s| s.from_model.as_ref().is_some_and(|tie| tie.leave > 0.0) && holds_the_floor(project, s, model, top, None))
        .chain(Some(step).filter(leaves))
        .filter_map(|s| Some(s.from_model.as_ref()?.leave));
    let typed_short = project
        .steps
        .iter()
        .filter(leaves)
        // One left out of the files cuts nothing, and leaves nothing.
        .filter(|s| !s.suppressed || s.id == step.id)
        .map(|s| typed_short_of_the_floor(project, s, model, top, lies, false));
    by_leave.chain(typed_short).fold(0.0, f64::max)
}

/// Whether a step leaves material on the part's floors by where its cuts
/// end: one tied to the model that cuts to them, and no chamfer or thread,
/// nor one that finishes to the model.
fn leaves_by_its_ends(s: &Step) -> bool {
    s.task.can_take_heights_from_the_model()
        && !matches!(s.task, Task::Chamfer { .. } | Task::Thread { .. } | Task::Finish(_))
        && s.from_model.as_ref().is_some_and(|tie| tie.to_model.is_none())
}

/// How far short of the floor at height `floor` of part `model` step `s` is
/// typed to end where `lies` is: the most of its shapes and of the levels it
/// clears that have that floor and lie there. 0 where none is short of it by
/// more than the rounding to a thousandth. With `past`, how far past it, less
/// than 0, of those that are cut at all.
fn typed_short_of_the_floor(project: &Project, s: &Step, model: u32, floor: f64, lies: &Region, past: bool) -> f64 {
    let Some(tie) = s.from_model.as_ref().filter(|tie| !(tie.depths.is_empty() && tie.level_cuts.is_empty())) else {
        return 0.0;
    };
    let regions = project.design.as_ref().map_or(&[][..], |d| &d.regions[..]);
    let deep = project.base.thickness - floor;
    let on = |at: f64| (at - floor).abs() <= ON_THE_BOTTOM;
    let way = if past { -1.0 } else { 1.0 };
    let counts = |ends: LevelEnds| !past || !ends_where_it_starts(ends, deep);
    let mut most = 0.0;
    let mut take = |short: f64, region: &dyn Fn() -> Region| {
        let far = short * way;
        if far > SAME_CUT && far > most && overlap(&region(), lies) {
            most = far;
        }
    };
    for id in &s.region_ids {
        let Some(region) = regions.iter().find(|r| r.id == *id) else { continue };
        let Some(f) = region.feature.as_ref().filter(|f| f.model == model) else { continue };
        if matches!(s.task, Task::Pocket { .. }) && f.kind == FeatureKind::Outline {
            for area in picked_areas(s, *id, f).into_iter().filter(|a| on(a.floor)) {
                let ends = tie.level_ends(*id, &area.key);
                if let Some(depth) = ends.depth.filter(|_| counts(ends)) {
                    take(deep - depth, &|| area.region());
                }
            }
        } else if let Some(depth) = tie.depth_of(*id).filter(|depth| on(f.floor) && counts(LevelEnds { start: tie.start_of(*id), depth: Some(*depth) })) {
            // Of a pointed hole drilled, the point is typed, and its floor is
            // where its full width ends.
            let point = match (&s.task, f.hole.and_then(|hole| hole.tip.filter(|_| hole.end == HoleEnd::Point))) {
                (Task::Drill { .. }, Some(tip)) => f.floor - tip,
                _ => 0.0,
            };
            take(deep - (depth - point), &|| region.to_region());
        }
    }
    most * way
}

/// Whether step `s` holds a shape of part `model` whose floor is at height
/// `floor`, and, where `over` is given, that lies there and is not typed to
/// start no higher than it ends, which clears nothing of it: a pocket on the
/// outline holds the floors of the areas it keeps, of the levels it picked
/// alone where it picked some. A pocket that clears down to the part, its
/// levels not used, holds the floors of all the areas its outlines keep that
/// it clears down to: with no material left on the part, below its start and
/// no deeper than it reaches ([`reached_down_to_the_part`]). Not its part's
/// bottom, which it never goes down to. One held to sloped or curved faces
/// alone clears only beside and over them, and holds no floor. Nor does one
/// that finishes to the model: it clears nothing, and no step after it may
/// count on material it took.
fn holds_the_floor(project: &Project, s: &Step, model: u32, floor: f64, over: Option<&Region>) -> bool {
    if matches!(s.task, Task::Finish(_)) {
        return false;
    }
    let regions = project.design.as_ref().map_or(&[][..], |d| &d.regions[..]);
    let pocket = matches!(s.task, Task::Pocket { .. });
    let tie = s.from_model.as_ref();
    let there = |region: &dyn Fn() -> Region| over.is_none_or(|lies| overlap(&region(), lies));
    if let (true, Some(to_model)) = (pocket, tie.and_then(|tie| tie.to_model.as_ref())) {
        // Its levels begin a hundredth below the start, as the levels have
        // it, and end where it reaches.
        let depth = project.base.thickness - floor;
        let below_the_start = depth >= to_model.start + crate::levels::SAME - ON_THE_BOTTOM;
        return to_model.allowance == 0.0
            && below_the_start
            && s.region_ids.iter().any(|id| {
                regions
                    .iter()
                    .find(|r| r.id == *id)
                    .and_then(|r| r.feature.as_ref())
                    .is_some_and(|f| {
                        f.model == model
                            && f.kind == FeatureKind::Outline
                            && f.areas.iter().any(|a| (a.floor - floor).abs() <= ON_THE_BOTTOM && there(&|| a.region()))
                            && depth <= reached_down_to_the_part(project, s, f, to_model) + ON_THE_BOTTOM
                    })
            });
    }
    let on = |at: f64| (at - floor).abs() <= ON_THE_BOTTOM;
    let deep = project.base.thickness - floor;
    let clears = |typed: LevelEnds| over.is_none() || !ends_where_it_starts(typed, deep);
    let ends_of = |id: u32| tie.map_or_else(LevelEnds::default, |tie| LevelEnds { start: tie.start_of(id), depth: tie.depth_of(id) });
    let level_ends = |id: u32, key: &str| tie.map_or_else(LevelEnds::default, |tie| tie.level_ends(id, key));
    s.region_ids.iter().any(|id| {
        regions.iter().find(|r| r.id == *id).is_some_and(|r| {
            r.feature.as_ref().is_some_and(|f| {
                // A sloped or curved face has no floor at its lowest point:
                // nothing clears flat to it.
                f.model == model
                    && f.kind != FeatureKind::Surface
                    && ((on(f.floor) && clears(ends_of(*id)) && there(&|| r.to_region()))
                        || (pocket
                            && f.kind == FeatureKind::Outline
                            && picked_areas(s, *id, f)
                                .iter()
                                .any(|a| on(a.floor) && clears(level_ends(*id, &a.key)) && there(&|| a.region()))))
            })
        })
    })
}

/// Whether the material of part `model` above the floor at height `floor` is
/// gone over `lies` before `step` runs: a step before it in the list, tied to
/// the model, left in the files and clearing floors, holds that floor there
/// ([`holds_the_floor`]).
fn material_above_gone(project: &Project, step: &Step, model: u32, floor: f64, lies: &Region) -> bool {
    cleared_before(project, step).any(|s| holds_the_floor(project, s, model, floor, Some(lies)))
}

/// The steps before `step` in the list that clear a part's floors: tied to
/// the model, left in the files, and no chamfer or thread, nor one that
/// finishes to the model.
fn cleared_before<'a>(project: &'a Project, step: &'a Step) -> impl Iterator<Item = &'a Step> {
    project
        .steps
        .iter()
        .take_while(|s| s.id != step.id)
        .filter(|s| {
            s.from_model.is_some()
                && !s.suppressed
                && s.task.can_take_heights_from_the_model()
                && !matches!(s.task, Task::Chamfer { .. } | Task::Thread { .. } | Task::Finish(_))
        })
}

/// What a step tied to the model cuts that its own numbers and the steps
/// before it do not say, as a text: from where to where, which an end typed in
/// a step after it may move ([`left_on_the_floor`]). What is kept of a
/// step is kept by it too. Empty for a step that is not tied.
pub(crate) fn hangs_on(project: &Project, step: &Step) -> String {
    if step.from_model.is_none() || !step.task.can_take_heights_from_the_model() {
        return String::new();
    }
    let left: Vec<f64> = step.region_ids.iter().map(|id| left_under_shape(project, step, *id)).collect();
    format!("{:?} {left:?}", shape_cuts(project, step))
}

/// What each step tied to the model that leaves material above the floors
/// holds in place of its `leave`, with the steps' places in the list: each
/// shape and each level it cuts to a floor, with no end typed, is given the
/// part's end less what was left, to the thousandth of a mm; of a hole
/// drilled to its point, the point's. So every step cuts as it did.
///
/// - What is cut right through or down to the part's own bottom had none
///   left, and is given none. A chamfer, and a pocket that clears down to the
///   part, left none: theirs goes.
/// - A shape of which that left nothing is typed to start where it ends, and
///   has nothing to cut still.
/// - Where a shape started higher for what some step left on a floor, and
///   would not now (the step's own `leave` raised every shape of it, also
///   over floors no step left anything on), the start it had is typed for it.
/// - A pocket on an outline with areas without keys, from before version 10,
///   keeps its `leave`: their ends cannot be kept by level.
pub(crate) fn leave_as_typed_ends(project: &Project) -> Vec<(usize, FromModel)> {
    let regions = project.design.as_ref().map_or(&[][..], |d| &d.regions[..]);
    let shapes = |step: &Step| -> Vec<(u32, &DesignRegion, &Feature)> {
        let mut ids: Vec<u32> = Vec::new();
        step.region_ids
            .iter()
            .filter(|id| !ids.contains(id) && { ids.push(**id); true })
            .filter_map(|id| {
                let region = regions.iter().find(|r| r.id == *id)?;
                Some((*id, region, region.feature.as_ref()?))
            })
            .collect()
    };
    let of_levels = |step: &Step, feature: &Feature| matches!(step.task, Task::Pocket { .. }) && feature.kind == FeatureKind::Outline;
    let mut turned = project.clone();
    for (step, after) in project.steps.iter().zip(&mut turned.steps) {
        let (Some(tie), Some(new)) = (&step.from_model, &mut after.from_model) else { continue };
        if tie.leave <= 0.0 {
            continue;
        }
        if leaves_by_its_ends(step) {
            let its = shapes(step);
            let keyless = |(id, _, f): &(u32, &DesignRegion, &Feature)| {
                of_levels(step, f) && picked_areas(step, *id, f).iter().any(|a| a.key.is_empty())
            };
            if its.iter().any(keyless) {
                continue;
            }
            for (id, region, feature) in its {
                if of_levels(step, feature) {
                    for level in cleared_levels(project, step, id, feature, tie.leave).unwrap_or_default() {
                        let typed = tie.level_ends(id, &level.area.key);
                        if typed.depth.is_some() {
                            continue;
                        }
                        if let Some(ends) = end_less(project, step, id, &level.feature, tie.leave, level.above) {
                            let start = typed.start.or(ends.start);
                            new.level_cuts.entry(id).or_default().insert(level.area.key.clone(), LevelEnds { start, ..ends });
                        }
                    }
                } else if tie.depth_of(id).is_none() {
                    let typed = LevelEnds { start: tie.start_of(id), depth: None };
                    let (feature, above) = &from_where_it_begins(project, step, region, feature, typed);
                    let Some(ends) = end_less(project, step, id, feature, tie.leave, *above) else { continue };
                    new.depths.extend(ends.depth.map(|depth| (id, depth)));
                    if let (Some(start), None) = (ends.start, tie.start_of(id)) {
                        new.starts.insert(id, start);
                    }
                }
            }
        }
        new.leave = 0.0;
    }
    // Where each shape and level that has something to cut starts.
    let starts = |project: &Project, step: &Step| -> Vec<(u32, Option<String>, f64)> {
        let Some(tie) = step.from_model.as_ref().filter(|_| leaves_by_its_ends(step)) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (id, region, feature) in shapes(step) {
            if of_levels(step, feature) {
                for level in cleared_levels(project, step, id, feature, tie.leave).unwrap_or_default() {
                    if level.cut.nothing_to_cut.is_none() && !level.area.key.is_empty() {
                        out.push((id, Some(level.area.key.clone()), level.cut.start));
                    }
                }
            } else {
                let typed = LevelEnds { start: tie.start_of(id), depth: tie.depth_of(id) };
                let (feature, above) = &from_where_it_begins(project, step, region, feature, typed);
                if let Ok(cut) = to_the_model(project, step, "", id, feature, tie.leave, *above, typed) {
                    if cut.nothing_to_cut.is_none() {
                        out.push((id, None, cut.start));
                    }
                }
            }
        }
        out
    };
    let moved: Vec<Vec<(u32, Option<String>, f64)>> = project
        .steps
        .iter()
        .zip(&turned.steps)
        .map(|(before, after)| {
            let now = starts(&turned, after);
            let same = |was: &(u32, Option<String>, f64)| {
                now.iter().any(|n| (n.0, &n.1) == (was.0, &was.1) && (n.2 - was.2).abs() <= SAME_CUT)
            };
            starts(project, before).into_iter().filter(|was| !same(was)).collect()
        })
        .collect();
    for (step, moved) in turned.steps.iter_mut().zip(moved) {
        let Some(tie) = step.from_model.as_mut() else { continue };
        for (id, key, start) in moved {
            let start = FromModel::to_thousandths(start);
            match key {
                Some(key) => tie.level_cuts.entry(id).or_default().entry(key).or_default().start = Some(start),
                None => {
                    tie.starts.insert(id, start);
                }
            }
        }
    }
    turned
        .steps
        .into_iter()
        .zip(&project.steps)
        .enumerate()
        .filter(|(_, (after, before))| after.from_model != before.from_model)
        .filter_map(|(index, (after, _))| Some((index, after.from_model?)))
        .collect()
}

/// Where a shape or a level ends with `leave` left above its floor, as an end
/// typed, with a start typed as well where that leaves nothing of it: see
/// [`leave_as_typed_ends`]. None where none is left on it, and where the step
/// does not cut it or the part itself has nothing of it to cut.
fn end_less(project: &Project, step: &Step, shape: u32, feature: &Feature, leave: f64, above: f64) -> Option<LevelEnds> {
    if on_its_bottom(project, feature) {
        return None;
    }
    let cut = part_cut(project, step, "", shape, feature, leave, above).ok().filter(|cut| !cut.through)?;
    let own = cut.depth?;
    let depth = FromModel::to_thousandths(own).max(0.001);
    if cut.nothing_to_cut.is_none() {
        return Some(LevelEnds { start: None, depth: Some(depth) });
    }
    let begins = feature.top.map_or(0.0, |top| (project.base.thickness - top).max(0.0));
    (own + leave > begins).then(|| LevelEnds {
        start: Some(FromModel::to_thousandths(begins).max(depth)),
        depth: Some(depth),
    })
}

/// "shape 3 is" or "shapes 3, 4 and 7 are", with the verb given for each.
pub(crate) fn shapes_named(ids: &[u32], one: &str, many: &str) -> String {
    if ids.len() == 1 {
        format!("shape {} {one}", ids[0])
    } else {
        format!("{} {many}", list_of_shapes(ids))
    }
}

/// "shape 3", or "shapes 3, 4 and 7".
pub(crate) fn list_of_shapes(ids: &[u32]) -> String {
    match ids {
        [one] => format!("shape {one}"),
        [rest @ .., last] => {
            let rest: Vec<String> = rest.iter().map(u32::to_string).collect();
            format!("shapes {} and {last}", rest.join(", "))
        }
        [] => String::new(),
    }
}

pub(crate) fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// A length as it is said: to a thousandth, without zeros that say nothing.
pub(crate) fn millimetres(value: f64) -> String {
    let text = format!("{value:.3}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::tests::sample_with_model_shapes;
    use crate::project::FromModel;

    // The sample's stock is 18 mm thick. Its first part stands on the
    // stock's bottom and is 6 high; its second is lifted 1.5 and is 6 high.

    fn step_of<'a>(project: &'a Project, id: &str) -> &'a Step {
        project.steps.iter().find(|s| s.id == id).unwrap()
    }

    /// Which shapes each kind of step tied to a part cuts, as the screens'
    /// table gives it: the rule `part_cut` refuses by, and the page reads.
    #[test]
    fn the_shapes_each_tied_step_cuts_are_one_table_for_the_core_and_the_page() {
        use FeatureKind::{Area, Edge, Hole, Outline, Surface};
        assert!(Tied::Pocket.cuts(Outline, false, false, false) && Tied::Pocket.cuts(Area, false, false, false) && Tied::Pocket.cuts(Hole, true, false, false));
        assert!(!Tied::Pocket.cuts(Edge, false, false, false) && !Tied::Pocket.cuts(Edge, false, true, false));
        assert!(Tied::Contour.cuts(Edge, false, false, false) && Tied::Contour.cuts(Outline, false, false, false));
        assert!(Tied::Chamfer.cuts(Edge, false, false, false) && !Tied::Chamfer.cuts(Outline, false, false, false) && !Tied::Chamfer.cuts(Hole, true, false, false));
        assert!(Tied::Drill.cuts(Hole, true, false, false) && Tied::Drill.cuts(Area, true, false, false));
        assert!(!Tied::Drill.cuts(Area, false, false, false) && !Tied::Drill.cuts(Outline, false, false, false) && !Tied::Drill.cuts(Edge, false, false, false));
        // A thread, as a drilling: round holes alone.
        assert!(Tied::Thread.cuts(Hole, true, false, false) && Tied::Thread.cuts(Area, true, false, false));
        assert!(!Tied::Thread.cuts(Area, false, false, false) && !Tied::Thread.cuts(Outline, false, false, false) && !Tied::Thread.cuts(Edge, false, false, false));
        // A plain edge: a chamfer's alone.
        assert!(Tied::Chamfer.cuts(Edge, false, true, false));
        for tied in [Tied::Pocket, Tied::Contour, Tied::Drill, Tied::Thread] {
            assert!(!tied.cuts(Edge, false, true, false), "{tied:?}");
        }
        // An edge along part of its rim: a chamfer's alone.
        assert!(Tied::Chamfer.cuts(Edge, false, false, true));
        for tied in [Tied::Pocket, Tied::Contour, Tied::Drill, Tied::Thread] {
            assert!(!tied.cuts(Edge, false, false, true), "{tied:?}");
        }
        // A sloped or curved face: a pocket's alone, down to the part.
        assert!(Tied::Pocket.cuts(Surface, false, false, false));
        for tied in [Tied::Contour, Tied::Chamfer, Tied::Drill] {
            assert!(!tied.cuts(Surface, false, false, false), "{tied:?}");
        }
        let table = cut_kinds_for_screens();
        assert_eq!(table["chamfer"], serde_json::json!(["edge", "edge_plain", "edge_partial"]));
        assert_eq!(table["drill"], serde_json::json!(["area_with_hole", "hole"]));
        assert_eq!(table["thread"], serde_json::json!(["area_with_hole", "hole"]));
        assert_eq!(table["pocket"], serde_json::json!(["outline", "area", "area_with_hole", "hole", "surface"]));
        assert_eq!(table["contour"], serde_json::json!(["outline", "area", "area_with_hole", "hole", "edge"]));
    }

    fn step_mut<'a>(project: &'a mut Project, id: &str) -> &'a mut Step {
        project.steps.iter_mut().find(|s| s.id == id).unwrap()
    }

    fn cuts(project: &Project, id: &str) -> Vec<ShapeCut> {
        shape_cuts(project, step_of(project, id)).unwrap()
    }

    fn refused(project: &Project, id: &str) -> String {
        shape_cuts(project, step_of(project, id))
            .unwrap_err()
            .join(" | ")
    }

    fn feature_mut(project: &mut Project, id: u32) -> &mut Feature {
        let design = project.design.as_mut().unwrap();
        let region = design.regions.iter_mut().find(|r| r.id == id).unwrap();
        region.feature.as_mut().unwrap()
    }

    fn cut(shape: u32, start: f64, depth: f64) -> ShapeCut {
        ShapeCut {
            shape,
            start,
            depth: Some(depth),
            through: false,
            side: None,
            width: None,
            nothing_to_cut: None,
            part: None,
            width_from: None,
            levels: Vec::new(),
        }
    }

    fn through(shape: u32, start: f64) -> ShapeCut {
        ShapeCut {
            depth: None,
            through: true,
            ..cut(shape, start, 0.0)
        }
    }

    fn on(side: Side, cut: ShapeCut) -> ShapeCut {
        ShapeCut {
            side: Some(side),
            ..cut
        }
    }

    #[test]
    fn a_step_on_drawn_shapes_cuts_each_to_its_own_numbers() {
        let mut p = sample_with_model_shapes();
        // An inlay's pocket, as deep as its numbers below where it starts.
        assert_eq!(cuts(&p, "j1"), [cut(0, 0.0, 3.0 + 0.3)]);
        assert_eq!(cuts(&p, "j2"), [cut(1, 0.0, 2.5)]);
        if let Task::Flat { start_depth, .. } = &mut p.steps[1].task {
            *start_depth = 1.5;
        }
        assert_eq!(cuts(&p, "j2"), [cut(1, 1.5, 1.5 + 2.5)]);

        // A pocket, with the numbers typed into it, every shape alike.
        let pocket = step_mut(&mut p, "m-pocket");
        pocket.from_model = None;
        pocket.region_ids = vec![0, 1];
        assert_eq!(cuts(&p, "m-pocket"), [cut(0, 0.5, 2.0), cut(1, 0.5, 2.0)]);
        // A contour on its side, to its depth or right through.
        let contour = step_mut(&mut p, "m-contour");
        contour.from_model = None;
        contour.region_ids = vec![0];
        assert_eq!(cuts(&p, "m-contour"), [on(Side::Outside, cut(0, 0.0, 3.0))]);
        if let Task::Contour { depth, side, .. } = &mut step_mut(&mut p, "m-contour").task {
            *depth = None;
            *side = Side::Inside;
        }
        assert_eq!(cuts(&p, "m-contour"), [on(Side::Inside, through(0, 0.0))]);
        // A chamfer, as wide as it says and as deep as that takes its bit.
        let chamfer = step_mut(&mut p, "m-chamfer");
        chamfer.from_model = None;
        chamfer.region_ids = vec![0];
        let chamfered = ShapeCut {
            depth: None,
            width: Some(1.0),
            ..on(Side::Outside, cut(0, 0.0, 0.0))
        };
        assert_eq!(cuts(&p, "m-chamfer"), std::slice::from_ref(&chamfered));
        assert_eq!(chamfered.recorded(18.0), None);
        // A drilling right through.
        let drilling = step_mut(&mut p, "m-drill");
        drilling.from_model = None;
        drilling.region_ids = vec![1];
        assert_eq!(cuts(&p, "m-drill"), [through(1, 0.0)]);
        // A model's shapes in a step that is not tied are cut as drawn ones.
        step_mut(&mut p, "m-pocket").region_ids = vec![11, 13];
        assert_eq!(cuts(&p, "m-pocket"), [cut(11, 0.5, 2.0), cut(13, 0.5, 2.0)]);
        // A step done by hand cuts nothing.
        p.steps.push(Step {
            id: "glue".into(),
            task: Task::Glue {
                inlay_id: "j1".into(),
            },
            region_ids: vec![],
            from_model: None,
            ..p.steps[0].clone()
        });
        assert_eq!(cuts(&p, "glue"), []);
    }

    #[test]
    fn a_step_tied_to_the_model_cuts_each_shape_from_its_top_to_its_floor() {
        let p = sample_with_model_shapes();
        // The part's top, open all round and with no top of its own, from
        // the stock's surface; the pocket in it from the part's top; the
        // hole in the pocket's floor right through. 0.5 mm is left above
        // each floor, and nothing at the stock's bottom; and each shape
        // inside another starts that much higher, where the material left on
        // the floor round it begins.
        assert_eq!(
            cuts(&p, "m-pocket"),
            [
                on(Side::Inside, cut(10, 0.0, 18.0 - 6.0 - 0.5)),
                on(Side::Inside, cut(11, 18.0 - 6.0 - 0.5, 18.0 - 3.0 - 0.5)),
                on(Side::Inside, through(12, 18.0 - 3.0 - 0.5)),
            ]
        );
        // It was last generated as it is now.
        let built = &step_of(&p, "m-pocket").from_model.as_ref().unwrap().built;
        for cut in cuts(&p, "m-pocket") {
            assert_eq!(cut.recorded(18.0), Some(built[&cut.shape]));
        }
        // An outline is cut round outside: right through for the part on
        // the stock's bottom, and not for the lifted one.
        assert_eq!(
            cuts(&p, "m-contour"),
            [
                on(Side::Outside, through(13, 0.0)),
                on(Side::Outside, cut(20, 0.0, 18.0 - 1.5)),
            ]
        );
        // An edge on its side, as wide as the model has it.
        assert_eq!(
            cuts(&p, "m-chamfer"),
            [ShapeCut {
                width: Some(1.0),
                ..on(Side::Outside, cut(15, 18.0 - 6.0, 18.0 - 5.0))
            }]
        );
        // A drill to the point of a hole that ends in one. It starts 0.5 mm
        // above the part's top, which the pocket leaves on it; the chamfer
        // shapes its edge where the model has it.
        assert_eq!(
            cuts(&p, "m-drill"),
            [on(Side::Inside, cut(14, 18.0 - 6.0 - 0.5, 18.0 - 1.4))]
        );
    }

    #[test]
    fn the_depths_follow_the_stock_and_what_is_left() {
        let mut p = sample_with_model_shapes();
        p.base.thickness = 20.0;
        step_mut(&mut p, "m-pocket")
            .from_model
            .as_mut()
            .unwrap()
            .leave = 0.0;
        assert_eq!(
            cuts(&p, "m-pocket"),
            [
                on(Side::Inside, cut(10, 0.0, 14.0)),
                on(Side::Inside, cut(11, 14.0, 17.0)),
                on(Side::Inside, through(12, 17.0)),
            ]
        );
        // Recorded right through as the stock's thickness.
        assert_eq!(through(12, 17.0).recorded(20.0), Some([17.0, 20.0]));
        // A drilling leaves above the point what it leaves above a floor.
        step_mut(&mut p, "m-drill")
            .from_model
            .as_mut()
            .unwrap()
            .leave = 0.6;
        assert_eq!(
            cuts(&p, "m-drill"),
            [on(Side::Inside, cut(14, 14.0 - 0.6, 20.0 - 1.4 - 0.6))]
        );
        // A floor a hair off the stock's bottom is on it.
        feature_mut(&mut p, 12).floor = 1e-7;
        assert!(cuts(&p, "m-pocket")[2].through);
        feature_mut(&mut p, 12).floor = 1e-3;
        assert_eq!(
            cuts(&p, "m-pocket")[2],
            on(Side::Inside, cut(12, 17.0, 20.0 - 1e-3))
        );
    }

    #[test]
    fn a_drawn_shape_in_a_step_tied_to_the_model_is_refused() {
        let mut p = sample_with_model_shapes();
        step_mut(&mut p, "m-pocket").region_ids.push(0);
        assert_eq!(
            refused(&p, "m-pocket"),
            "The part's shapes and drawn shapes: not in one operation. Shape 0 is drawn: take out the one or the other."
        );
        step_mut(&mut p, "m-pocket").region_ids.push(1);
        assert!(refused(&p, "m-pocket").contains("Shapes 0 and 1 are drawn"));
        // Drawn shapes alone have no heights to take.
        step_mut(&mut p, "m-pocket").region_ids = vec![0, 1];
        assert_eq!(
            refused(&p, "m-pocket"),
            "The step takes its depths from the part, and shapes 0 and 1 are drawn, with no depths: choose the part's shapes."
        );
        // Untied, the same shapes are cut to its numbers.
        step_mut(&mut p, "m-pocket").from_model = None;
        assert_eq!(cuts(&p, "m-pocket").len(), 2);
    }

    #[test]
    fn a_shape_that_is_not_in_the_models_new_file_is_refused() {
        let mut p = sample_with_model_shapes();
        assert_eq!(
            refused(&p, "m-lost"),
            "1 of its shapes is not on the part as it now is (shape 16): take it out, or choose another."
        );
        feature_mut(&mut p, 11).lost = true;
        step_mut(&mut p, "m-pocket").region_ids.push(16);
        assert_eq!(
            refused(&p, "m-pocket"),
            "2 of its shapes are not on the part as it now is (shapes 11 and 16): take them out, or choose others."
        );
        // In a step that is not tied as well: such a shape is cut by nothing.
        step_mut(&mut p, "m-lost").from_model = None;
        assert!(refused(&p, "m-lost").contains("(shape 16)"));
    }

    #[test]
    fn an_inlay_refuses_a_models_shapes() {
        let mut p = sample_with_model_shapes();
        p.steps[0].region_ids.push(11);
        assert_eq!(
            refused(&p, "j1"),
            "Shape 11 is the part's: an inlay is for drawn shapes. Draw it over the part, as on any stock."
        );
        p.steps[1].region_ids = vec![10, 11, 12];
        assert!(refused(&p, "j2").starts_with("Shapes 10, 11 and 12 are the part's"));
        assert_eq!(refusals(&p, &p.steps[1]).len(), 1);
    }

    #[test]
    fn the_shapes_of_a_part_that_does_not_fit_in_the_stock_are_refused() {
        let mut p = sample_with_model_shapes();
        // The first part is 6 high.
        p.base.thickness = 5.0;
        let said = refused(&p, "m-pocket");
        assert_eq!(
            said,
            "\"bracket.step\" is 6 mm high and the stock is 5 mm thick: the part does not fit in the stock. So shapes 10, 11 and 12 are not cut."
        );
        // Said once for the part, and not again shape by shape.
        assert!(!said.contains("above the surface"));
        // In a step that is not tied as well.
        step_mut(&mut p, "m-pocket").from_model = None;
        assert!(refused(&p, "m-pocket").contains("does not fit in the stock"));
        // The second part, lifted 1.5 and 6 high, still fits in 7.5.
        p.base.thickness = 7.5;
        assert_eq!(cuts(&p, "m-contour").len(), 2);
        p.base.thickness = 7.4;
        assert!(refused(&p, "m-contour").ends_with("So shape 20 is not cut."));
    }

    #[test]
    fn a_cut_that_what_is_left_leaves_nothing_of_is_marked_and_kept() {
        // Were it refused, the whole step would be, for one shape; were it
        // not marked, a cut of nothing, or of the material left above the floor
        // round it, would be made.
        let mut p = sample_with_model_shapes();
        // The pocket in the part is 3 deep from its top to its floor.
        step_mut(&mut p, "m-pocket")
            .from_model
            .as_mut()
            .unwrap()
            .leave = 3.0;
        assert_eq!(
            nothing(&p, "m-pocket", 11),
            "Leaving 3 mm above the floor leaves nothing of shape 11 to cut: it is 3 mm from its top to its floor."
        );
        // Kept with the others, and recorded as nothing.
        let all = cuts(&p, "m-pocket");
        assert_eq!(all.len(), 3);
        assert_eq!(all[1].recorded(18.0), None);
        assert!(all[0].nothing_to_cut.is_none() && all[2].nothing_to_cut.is_none());
        step_mut(&mut p, "m-pocket")
            .from_model
            .as_mut()
            .unwrap()
            .leave = 2.9;
        assert_eq!(
            cuts(&p, "m-pocket")[1],
            on(Side::Inside, cut(11, 12.0 - 2.9, 18.0 - 3.0 - 2.9))
        );
        // A shape whose top is its floor has nothing to cut, left or not.
        step_mut(&mut p, "m-pocket")
            .from_model
            .as_mut()
            .unwrap()
            .leave = 0.0;
        feature_mut(&mut p, 11).top = Some(3.0);
        assert_eq!(
            nothing(&p, "m-pocket", 11),
            "Shape 11 has nothing to cut: its floor is not below its top."
        );
        // Nor has the part's top where the stock is as thick as the part.
        let mut p = sample_with_model_shapes();
        p.base.thickness = 6.0;
        assert_eq!(
            nothing(&p, "m-pocket", 10),
            "Shape 10 has nothing to cut: its floor is not below its top."
        );
        assert!(cuts(&p, "m-pocket")[1].nothing_to_cut.is_none());
    }

    /// A shape starts higher than its top by the most material that may be left
    /// on the floor its top is on, by whichever step tied to the model cuts
    /// that floor: a cut begun lower would be fed straight down into material
    /// that is there, unreported. If this fails, a drilling or a pocket
    /// inside a shape cut by another step plunges into what that step left.
    #[test]
    fn a_shape_starts_above_the_most_that_any_step_leaves_on_the_floor_it_starts_on() {
        let leave = |p: &mut Project, id: &str, mm: f64| {
            step_mut(p, id).from_model.as_mut().unwrap().leave = mm;
        };
        let start_of_14 = |p: &Project| cuts(p, "m-drill")[0].start;
        // The drilling's hole starts at the part's top, 12 deep; the pocket
        // holds the part's top area, whose floor that is.
        let mut p = sample_with_model_shapes();
        // The other step leaves more than this one.
        leave(&mut p, "m-pocket", 1.0);
        leave(&mut p, "m-drill", 0.2);
        assert_eq!(start_of_14(&p), 11.0);
        // Less than this one, which leaves its own all the same.
        leave(&mut p, "m-pocket", 0.2);
        leave(&mut p, "m-drill", 0.6);
        assert!((start_of_14(&p) - 11.4).abs() < 1e-9);
        // None holds that floor: this step's own alone.
        step_mut(&mut p, "m-pocket").region_ids = vec![11];
        assert!((start_of_14(&p) - 11.4).abs() < 1e-9);
        leave(&mut p, "m-drill", 0.0);
        assert_eq!(start_of_14(&p), 12.0);
        // A step not tied leaves nothing above a floor.
        let mut p = sample_with_model_shapes();
        step_mut(&mut p, "m-pocket").from_model = None;
        assert_eq!(start_of_14(&p), 12.0);
        // Nor does a chamfer, whose own leave means nothing.
        let mut p = sample_with_model_shapes();
        step_mut(&mut p, "m-pocket").region_ids = vec![11];
        step_mut(&mut p, "m-chamfer").region_ids = vec![15, 10];
        leave(&mut p, "m-chamfer", 2.0);
        assert_eq!(start_of_14(&p), 12.0);
        // Never above the surface.
        let mut p = sample_with_model_shapes();
        p.base.thickness = 6.2;
        assert_eq!(cuts(&p, "m-pocket")[1].start, 0.0);
    }

    /// Why a shape of a step has nothing to cut.
    fn nothing(p: &Project, step: &str, shape: u32) -> String {
        let cut = cuts(p, step).into_iter().find(|c| c.shape == shape).unwrap();
        let said = format!("{cut:?}");
        cut.nothing_to_cut.unwrap_or_else(|| panic!("{said}"))
    }

    #[test]
    fn a_shape_the_operation_does_not_cut_to_the_model_is_refused() {
        let mut p = sample_with_model_shapes();
        let mut with = |step: &str, shapes: Vec<u32>| {
            step_mut(&mut p, step).region_ids = shapes;
            refused(&p, step)
        };
        // A pocket would clear the part itself away.
        assert!(with("m-pocket", vec![15]).contains("Shape 15 is an edge, which a pocket"));
        // A drilling would go down through the middle of the part.
        assert!(with("m-drill", vec![13]).contains("which a drilling with depths from the part"));
        // A chamfer shapes edges.
        assert!(with("m-chamfer", vec![11]).contains("Shape 11 is an area, which a chamfer"));
        // A sloped or curved face only a pocket down to the part cuts.
        assert_eq!(
            with("m-contour", vec![21]),
            "Shape 21 is a sloped or curved face, which only a pocket down to the part cuts."
        );
        assert_eq!(
            with("m-drill", vec![21]),
            "Shape 21 is a sloped or curved face, which only a pocket down to the part cuts."
        );
        assert_eq!(
            with("m-chamfer", vec![21]),
            "Shape 21 is a sloped or curved face, which only a pocket down to the part cuts."
        );
        // A pocket on the part's flat levels would cut flat to its lowest
        // point, into the part.
        assert_eq!(
            with("m-pocket", vec![21]),
            "Shape 21 is a sloped or curved face: a pocket cuts it only \"Down to the part\"."
        );
        // A contour goes round any of the others.
        assert_eq!(cuts_of(&p, "m-contour", vec![11, 14, 15, 22]).len(), 4);
    }

    /// A pocket on a part's outline clears the areas it keeps, as pockets
    /// on each did: if this fails, the part is pocketed from the wrong
    /// heights, or not at all.
    #[test]
    fn a_pocket_on_the_outline_clears_its_areas_from_their_tops_to_their_floors() {
        use crate::project::tests::sample_with_outline_shapes;
        let p = sample_with_outline_shapes();
        // As the pockets on the areas of the fixture were last generated:
        // the top from the surface to 11.5, the pocket in it from there to
        // 14.5, 0.5 left above each floor; the way through from there.
        assert_eq!(
            cuts(&p, "m-pocket"),
            [on(Side::Inside, cut(13, 0.0, 14.5)), on(Side::Inside, through(12, 14.5))]
        );
        let step = step_of(&p, "m-pocket");
        let outline = p.design.as_ref().unwrap().regions.iter().find(|r| r.id == 13).unwrap();
        let areas = outline_areas(&p, step, 13, outline.feature.as_ref().unwrap(), 0.5).unwrap();
        let heights: Vec<(f64, f64, bool)> = areas.iter().map(|a| (a.start, a.depth, a.open)).collect();
        assert_eq!(heights, [(0.0, 11.5, true), (11.5, 14.5, false)]);
        // Leaving more than the inner pocket's 3 mm leaves it nothing: the
        // top alone is cut.
        let mut deep = p.clone();
        step_mut(&mut deep, "m-pocket").from_model.as_mut().unwrap().leave = 4.0;
        step_mut(&mut deep, "m-pocket").region_ids = vec![13];
        assert_eq!(cuts(&deep, "m-pocket"), [on(Side::Inside, cut(13, 0.0, 8.0))]);
        // In a stock as thick as the part, leaving all of it leaves
        // nothing, and says so; leaving nothing, the pocket in it alone.
        let mut none = p.clone();
        none.base.thickness = 6.0;
        step_mut(&mut none, "m-pocket").from_model.as_mut().unwrap().leave = 4.0;
        step_mut(&mut none, "m-pocket").region_ids = vec![13];
        let said = cuts(&none, "m-pocket")[0].nothing_to_cut.clone().unwrap();
        assert_eq!(said, "Leaving 4 mm above the floors leaves nothing of shape 13, the part's outline, to cut.");
        step_mut(&mut none, "m-pocket").from_model.as_mut().unwrap().leave = 0.0;
        assert_eq!(cuts(&none, "m-pocket"), [on(Side::Inside, cut(13, 0.0, 3.0))]);
        // An outline that keeps no areas has nothing to clear.
        let empty = cuts_of(&sample_with_model_shapes(), "m-pocket", vec![13]);
        assert_eq!(
            empty[0].nothing_to_cut.as_deref(),
            Some("Shape 13, the part's outline, has no flat floor above the part's bottom to clear down to.")
        );
    }

    /// The floor a pocket on the outline keeps material on is one that a shape
    /// of another step starts on: it starts that much higher. If this
    /// fails, a drilling from a floor the outline's pocket left material on is
    /// fed straight down into that material.
    #[test]
    fn a_shape_on_a_floor_an_outline_pocket_leaves_material_on_starts_above_it() {
        use crate::project::tests::sample_with_outline_shapes;
        let mut p = sample_with_outline_shapes();
        step_mut(&mut p, "m-drill").region_ids = vec![12];
        let alone = cuts(&p, "m-drill");
        // The way through starts on the floor at 3, 15 deep, where the
        // pocket on the outline leaves 0.5.
        assert_eq!(alone[0].start, 14.5);
        step_mut(&mut p, "m-pocket").from_model.as_mut().unwrap().leave = 0.0;
        assert_eq!(cuts(&p, "m-drill")[0].start, 15.0);
    }

    /// What step `step` clears of the outline, shape 13: each area's start
    /// and depth, the deepest last.
    fn levels_cut(p: &Project, step: &str) -> Vec<(f64, f64)> {
        let outline = p.design.as_ref().unwrap().regions.iter().find(|r| r.id == 13).unwrap();
        let mut out: Vec<(f64, f64)> = outline_areas(p, step_of(p, step), 13, outline.feature.as_ref().unwrap(), 0.0)
            .unwrap()
            .into_iter()
            .map(|a| (a.start, a.depth))
            .collect();
        out.sort_by(|a, b| a.1.total_cmp(&b.1));
        out
    }

    /// A level picked without the level round it starts at the stock's
    /// surface: if this fails, the material above it is never cleared, and the
    /// tool is fed into it from where the part's next level up would be.
    #[test]
    fn a_nested_level_picked_alone_starts_where_its_material_begins() {
        use crate::project::tests::sample_with_levels;
        const POCKET: &str = "area@15.00,0.00,-7.00";
        const TOP: &str = "area@20.00,0.00,-4.00";
        // The pocket's level at 3 lies in the top level at 6, in stock 18.
        // A pocket on the whole outline before it clears down to 6, and
        // leaves 0.5 there: it starts 0.5 above 12, as ever.
        let p = sample_with_levels();
        assert_eq!(levels_cut(&p, "m-levels"), vec![(11.5, 15.0)]);
        // Without it, and with the other pocket on the outline before it
        // on the pocket's level too, from the surface, down to its floor and
        // no lower.
        let mut alone = p.clone();
        alone.steps.retain(|s| s.id != "m-pocket");
        step_mut(&mut alone, "m-lost").from_model.as_mut().unwrap().levels = [(13, vec![POCKET.into()])].into();
        assert_eq!(levels_cut(&alone, "m-levels"), vec![(0.0, 15.0)]);
        // So too where the pocket on the whole outline comes after, or is
        // left out of the files.
        let mut after = alone.clone();
        let mut whole = step_of(&p, "m-pocket").clone();
        after.steps.push(whole.clone());
        assert_eq!(levels_cut(&after, "m-levels"), vec![(0.0, 15.0)]);
        let mut left_out = alone.clone();
        whole.suppressed = true;
        left_out.steps.insert(0, whole);
        assert_eq!(levels_cut(&left_out, "m-levels"), vec![(0.0, 15.0)]);
        // With the level round it picked in the same step, from that one's
        // floor, as before.
        let mut both = alone.clone();
        step_mut(&mut both, "m-levels").from_model.as_mut().unwrap().levels = [(13, vec![POCKET.into(), TOP.into()])].into();
        assert_eq!(levels_cut(&both, "m-levels"), vec![(0.0, 12.0), (12.0, 15.0)]);
        // A pocket before it on the top level alone clears down to 6 too.
        let mut top_first = alone.clone();
        step_mut(&mut top_first, "m-lost").from_model.as_mut().unwrap().levels = [(13, vec![TOP.into()])].into();
        assert_eq!(levels_cut(&top_first, "m-levels"), vec![(12.0, 15.0)]);
        // A pocket before it down to the part clears down to 6 where it
        // leaves nothing on the part and goes that deep, and not otherwise.
        let down = |to_model: crate::project::ToModel| {
            let mut down = alone.clone();
            step_mut(&mut down, "m-lost").from_model.as_mut().unwrap().to_model = Some(to_model);
            levels_cut(&down, "m-levels")
        };
        use crate::project::ToModel;
        assert_eq!(down(ToModel::default()), vec![(12.0, 15.0)]);
        assert_eq!(down(ToModel { deepest: Some(12.0), ..ToModel::default() }), vec![(12.0, 15.0)]);
        assert_eq!(down(ToModel { allowance: 0.3, ..ToModel::default() }), vec![(0.0, 15.0)]);
        assert_eq!(down(ToModel { deepest: Some(11.0), ..ToModel::default() }), vec![(0.0, 15.0)]);
        // Nor where it starts at the floor or below it: it has no level
        // there, and the material above is not its own to clear.
        assert_eq!(down(ToModel { start: 11.5, ..ToModel::default() }), vec![(12.0, 15.0)]);
        assert_eq!(down(ToModel { start: 12.0, ..ToModel::default() }), vec![(0.0, 15.0)]);
        assert_eq!(down(ToModel { start: 13.0, ..ToModel::default() }), vec![(0.0, 15.0)]);
        // Nor where the floor lies within the tab thickness of the part's
        // bottom, which is the stock's here: its last level stops above it,
        // deepest or not.
        let skin = |tabs: f64| {
            let mut down = alone.clone();
            let setup = crate::project::Setup { tab_thickness: tabs, ..down.setup };
            let lost = step_mut(&mut down, "m-lost");
            lost.from_model.as_mut().unwrap().to_model = Some(ToModel::default());
            lost.setup = Some(setup);
            levels_cut(&down, "m-levels")
        };
        assert_eq!(skin(6.0), vec![(12.0, 15.0)]);
        assert_eq!(skin(6.5), vec![(0.0, 15.0)]);
    }

    /// Material a pocket on some levels leaves is on its picked levels' floors
    /// alone: if this fails, a shape on a floor it does not clear starts
    /// above it, cutting air, by what it leaves elsewhere.
    #[test]
    fn a_pocket_on_some_levels_holds_only_their_floors() {
        use crate::project::tests::sample_with_levels;
        let mut p = sample_with_levels();
        step_mut(&mut p, "m-drill").region_ids = vec![12];
        // The way through starts on the floor at 3, 15 deep, which the
        // pocket on the whole outline leaves 0.5 on.
        assert_eq!(cuts(&p, "m-drill")[0].start, 14.5);
        // Picking the top level alone, at 6, it leaves nothing at 3, and the
        // way through starts on what it leaves at 6, 12 deep, and no deeper.
        step_mut(&mut p, "m-pocket").from_model.as_mut().unwrap().levels = [(13, vec!["area@20.00,0.00,-4.00".into()])].into();
        assert_eq!(cuts(&p, "m-drill")[0].start, 11.5);
        // Picking the pocket's level, it does.
        step_mut(&mut p, "m-pocket").from_model.as_mut().unwrap().levels = [(13, vec!["area@15.00,0.00,-7.00".into()])].into();
        assert_eq!(cuts(&p, "m-drill")[0].start, 14.5);
    }

    fn cuts_of(p: &Project, step: &str, shapes: Vec<u32>) -> Vec<ShapeCut> {
        let mut p = p.clone();
        step_mut(&mut p, step).region_ids = shapes;
        cuts(&p, step)
    }

    #[test]
    fn a_shape_above_the_stock_or_not_in_the_drawing_is_refused() {
        let mut p = sample_with_model_shapes();
        // Of a part that fits, a shape that says it begins above the stock.
        feature_mut(&mut p, 11).top = Some(19.0);
        assert_eq!(
            refused(&p, "m-pocket"),
            "Shape 11 begins 19 mm up, above the surface of the stock, which is 18 mm thick."
        );
        // A hair above is on it.
        feature_mut(&mut p, 11).top = Some(18.0 + 1e-9);
        assert_eq!(cuts(&p, "m-pocket")[1].start, 0.0);
        // A step naming a shape that is not there, as a project not yet
        // checked may.
        step_mut(&mut p, "m-pocket").region_ids.push(99);
        assert_eq!(refused(&p, "m-pocket"), "Shape 99 is not in the drawing.");
    }

    #[test]
    fn everything_that_keeps_a_step_from_being_cut_is_said_at_once() {
        let mut p = sample_with_model_shapes();
        step_mut(&mut p, "m-contour").region_ids = vec![0, 16, 20, 21];
        let said = shape_cuts(&p, step_of(&p, "m-contour")).unwrap_err();
        assert_eq!(said.len(), 3, "{said:?}");
        assert!(said[0].starts_with("The part's shapes and drawn shapes"));
        assert!(said[1].contains("(shape 16)"));
        assert!(said[2].starts_with("Shape 21 is a sloped or curved face"));
        // A part that does not fit is said of once, for all its shapes.
        p.base.thickness = 7.4;
        let said = shape_cuts(&p, step_of(&p, "m-contour")).unwrap_err();
        assert_eq!(said.len(), 3, "{said:?}");
        assert!(said[2].ends_with("So shapes 20 and 21 are not cut."));
    }

    #[test]
    fn a_shape_of_a_part_no_longer_in_the_drawing_is_refused() {
        let mut p = sample_with_model_shapes();
        // The part is taken away, and its shapes left behind.
        p.design.as_mut().unwrap().models.retain(|m| m.id != 1);
        assert_eq!(
            refused(&p, "m-pocket"),
            "Shapes 10, 11 and 12 are of a part that is no longer in the drawing: take them out of the step."
        );
        // In a step that is not tied as well.
        step_mut(&mut p, "m-pocket").from_model = None;
        step_mut(&mut p, "m-pocket").region_ids = vec![11];
        assert_eq!(
            refused(&p, "m-pocket"),
            "Shape 11 is of a part that is no longer in the drawing: take it out of the step."
        );
        // A shape that names a part never there is the same.
        let mut p = sample_with_model_shapes();
        feature_mut(&mut p, 15).model = 9;
        assert!(refused(&p, "m-chamfer").starts_with("Shape 15 is of a part"));
        assert_eq!(cuts(&p, "m-pocket").len(), 3);
    }

    #[test]
    fn a_models_shapes_in_a_scaled_or_mirrored_drawing_are_refused() {
        for (scale, mirror) in [(2.0, false), (1.0, true)] {
            let mut p = sample_with_model_shapes();
            let design = p.design.as_mut().unwrap();
            design.scale = scale;
            design.mirror = mirror;
            let said = refused(&p, "m-contour");
            assert_eq!(
                said,
                "Shapes 13 and 20 are the part's, in a drawing that is scaled or mirrored, and would be scaled with it: open the project in the app, which works the scale into the drawn shapes alone."
            );
            // Drawn shapes are cut as ever.
            assert_eq!(cuts(&p, "j1").len(), 1);
        }
    }

    #[test]
    fn a_shape_named_twice_is_cut_once() {
        let mut p = sample_with_model_shapes();
        step_mut(&mut p, "m-pocket").region_ids = vec![10, 11, 10, 11];
        let shapes: Vec<u32> = cuts(&p, "m-pocket").iter().map(|c| c.shape).collect();
        assert_eq!(shapes, [10, 11]);
        step_mut(&mut p, "m-pocket").from_model = None;
        assert_eq!(cuts(&p, "m-pocket").len(), 2);
    }

    #[test]
    fn a_cut_right_through_that_begins_at_the_bottom_has_nothing_to_cut() {
        let mut p = sample_with_model_shapes();
        feature_mut(&mut p, 12).top = Some(0.0);
        assert_eq!(
            nothing(&p, "m-pocket", 12),
            "Shape 12 has nothing to cut: it begins at the stock's bottom."
        );
        // Recorded as nothing: a pair the file refuses is never kept.
        assert_eq!(cuts(&p, "m-pocket")[2].recorded(18.0), None);
    }

    #[test]
    fn a_chamfer_leaves_nothing_above_its_floor() {
        let mut p = sample_with_model_shapes();
        // As much as would leave nothing of the bevel, 1 mm high.
        step_mut(&mut p, "m-chamfer")
            .from_model
            .as_mut()
            .unwrap()
            .leave = 5.0;
        assert_eq!(cuts(&p, "m-chamfer")[0].depth, Some(18.0 - 5.0));
    }

    #[test]
    fn a_drilling_tied_to_the_model_takes_round_holes_only() {
        let mut p = sample_with_model_shapes();
        // A hole right through, an area with a hole's numbers.
        step_mut(&mut p, "m-drill").region_ids = vec![14, 12];
        assert_eq!(
            cuts(&p, "m-drill"),
            [
                on(Side::Inside, cut(14, 11.5, 18.0 - 1.4)),
                on(Side::Inside, through(12, 14.5)),
            ]
        );
        // A pocket's floor is no hole.
        step_mut(&mut p, "m-drill").region_ids = vec![11];
        assert_eq!(
            refused(&p, "m-drill"),
            "Shape 11 is an area with no round hole, which a drilling with depths from the part does not cut."
        );
        // A hole ending in a point whose tip is not known goes to its floor.
        step_mut(&mut p, "m-drill").region_ids = vec![14];
        feature_mut(&mut p, 14).hole.as_mut().unwrap().tip = None;
        assert_eq!(cuts(&p, "m-drill"), [on(Side::Inside, cut(14, 11.5, 16.0))]);
    }

    #[test]
    fn a_pocket_or_contour_takes_a_pointed_hole_to_its_floor_and_an_edge_on_its_side() {
        let mut p = sample_with_model_shapes();
        step_mut(&mut p, "m-pocket")
            .from_model
            .as_mut()
            .unwrap()
            .leave = 0.0;
        step_mut(&mut p, "m-pocket").region_ids = vec![14];
        assert_eq!(
            cuts(&p, "m-pocket"),
            [on(Side::Inside, cut(14, 12.0, 16.0))]
        );
        assert_eq!(
            cuts_of(&p, "m-contour", vec![14, 15, 22]),
            [
                on(Side::Inside, cut(14, 12.0, 16.0)),
                on(Side::Outside, cut(15, 12.0, 13.0)),
                // The second part's rounding: its material cut away inside.
                on(Side::Inside, cut(22, 18.0 - 7.5, 18.0 - 5.5)),
            ]
        );
    }

    #[test]
    fn a_facing_and_an_inlay_from_a_start_take_their_typed_numbers() {
        let mut p = sample_with_model_shapes();
        if let Task::Vcarve { start_depth, .. } = &mut p.steps[0].task {
            *start_depth = 2.0;
        }
        assert_eq!(cuts(&p, "j1"), [cut(0, 2.0, 2.0 + 3.0 + 0.3)]);
        let facing = step_mut(&mut p, "m-pocket");
        facing.from_model = None;
        facing.region_ids = vec![0];
        facing.task = Task::Facing {
            above: 0.0,
            above_auto: false,
            depth: 1.5,
            start_depth: 0.5,
            margin: 0.0,
            margin_auto: false,
            stop: crate::project::FacingStop::Edge,
            stop_past: 0.0,
            pattern: crate::project::Pattern::Raster,
            direction: crate::project::PassDirection::Longer,
            tool_id: None,
        };
        assert_eq!(cuts(&p, "m-pocket"), [cut(0, 0.5, 1.5)]);
    }

    #[test]
    fn a_project_without_a_drawing_has_shapes_that_are_not_in_it() {
        let mut p = sample_with_model_shapes();
        p.design = None;
        assert_eq!(refused(&p, "j1"), "Shape 0 is not in the drawing.");
        assert_eq!(refused(&p, "m-drill"), "Shape 14 is not in the drawing.");
    }

    /// Whatever a step tied to the model cuts is what its `built` may keep:
    /// what is recorded at Generate never makes the file unreadable.
    #[test]
    fn every_cut_taken_is_one_built_may_keep() {
        let mut made_up = Vec::new();
        for thickness in [18.0, 6.0, 0.5, 100_000.0] {
            for (top, floor) in [
                (None, 0.0),
                (Some(6.0), 0.0),
                (Some(1e-6), 0.0),
                (Some(2e-6), 0.0),
                (Some(6.0), 5.999),
                (Some(18.0), 2e-6),
                (Some(0.3), 0.2),
            ] {
                for leave in [0.0, 0.1, 10.0] {
                    let mut p = sample_with_model_shapes();
                    p.base.thickness = thickness;
                    let f = feature_mut(&mut p, 11);
                    f.top = top;
                    f.floor = floor;
                    for step in ["m-pocket", "m-contour"] {
                        let tied = step_mut(&mut p, step);
                        tied.region_ids = vec![11];
                        tied.from_model.as_mut().unwrap().leave = leave;
                    }
                    made_up.push(p);
                }
            }
        }
        let mut checked = 0;
        for p in std::iter::once(sample_with_model_shapes()).chain(made_up) {
            for step in p.steps.iter().filter(|s| s.from_model.is_some()) {
                let Ok(cuts) = shape_cuts(&p, step) else {
                    continue;
                };
                let built = cuts
                    .iter()
                    .filter_map(|c| c.recorded(p.base.thickness).map(|r| (c.shape, r)))
                    .collect();
                let from_model = FromModel {
                    built,
                    built_stock: Some(p.base.thickness),
                    ..step.from_model.clone().unwrap()
                };
                from_model
                    .validate()
                    .unwrap_or_else(|e| panic!("{}: {e} {cuts:?}", step.id));
                checked += cuts.len();
            }
        }
        assert!(checked > 50, "{checked}");
    }

    #[test]
    fn a_cut_reaches_the_page_in_the_files_words() {
        let p = sample_with_model_shapes();
        let json = serde_json::to_value(cuts(&p, "m-chamfer")).unwrap();
        assert_eq!(
            json,
            serde_json::json!([{
                "shape": 15, "start": 12.0, "depth": 13.0, "through": false,
                "side": "outside", "width": 1.0
            }])
        );
        let json = serde_json::to_value(&cuts(&p, "m-pocket")[2]).unwrap();
        assert_eq!(
            json,
            serde_json::json!({ "shape": 12, "start": 14.5, "depth": null, "through": true, "side": "inside" })
        );
        // Why a shape has nothing to cut, for the panel to say.
        let mut thin = p.clone();
        thin.base.thickness = 6.0;
        let json = serde_json::to_value(&cuts(&thin, "m-pocket")[0]).unwrap();
        assert_eq!(
            json["nothingToCut"],
            "Shape 10 has nothing to cut: its floor is not below its top."
        );
        // FromModel's defaults are its usual values.
        assert_eq!(FromModel::default().leave, 0.0);
    }

    /// The note of what the sample's tied pocket cuts otherwise than when it
    /// was last generated, with `built` as given. Its cuts: shape 10 from 0
    /// to 11.5, 11 from 11.5 to 14.5, 12 from 14.5 right through.
    fn since(p: &Project, built: &[(u32, [f64; 2])]) -> Option<String> {
        let mut p = p.clone();
        step_mut(&mut p, "m-pocket").from_model.as_mut().unwrap().built = built.iter().copied().collect();
        since_built(&p, step_of(&p, "m-pocket"), &cuts(&p, "m-pocket"))
    }

    const AS_BUILT: [(u32, [f64; 2]); 3] = [(10, [0.0, 11.5]), (11, [11.5, 14.5]), (12, [14.5, 18.0])];

    fn but(changed: &[(u32, [f64; 2])]) -> Vec<(u32, [f64; 2])> {
        AS_BUILT
            .iter()
            .map(|(id, cut)| changed.iter().find(|(c, _)| c == id).copied().unwrap_or((*id, *cut)))
            .collect()
    }

    /// Each way a shape's cut can have changed since the step was last
    /// generated, in its words; nothing said where nothing changed, where
    /// the step was never generated, of a shape the step no longer holds
    /// or one added since, or of less than a thousandth. If this fails, a
    /// step tied to the model cuts deeper than the file the machine ran
    /// last without a word, or says so when nothing changed.
    #[test]
    fn what_changed_since_a_step_was_generated_is_said() {
        let p = sample_with_model_shapes();
        let said = |changed: &[(u32, [f64; 2])]| since(&p, &but(changed));
        assert_eq!(since(&p, &AS_BUILT), None);
        assert_eq!(since(&p, &[]), None);
        assert_eq!(said(&[(10, [0.0, 11.5004]), (11, [11.4996, 14.5])]), None);
        // A shape gone from the step, and one added since.
        assert_eq!(since(&p, &[(10, [0.0, 11.5]), (11, [11.5, 14.5]), (99, [1.0, 2.0])]), None);
        let one = |changed: (u32, [f64; 2])| said(&[changed]).unwrap();
        assert_eq!(one((10, [0.0, 10.5])), "Since it was last generated: shape 10 is cut 11.5 mm deep, was 10.5.");
        assert_eq!(one((11, [10.5, 14.5])), "Since it was last generated: shape 11 starts 1 mm deeper.");
        assert_eq!(one((11, [12.5, 14.5])), "Since it was last generated: shape 11 starts 1 mm higher.");
        assert_eq!(
            one((11, [11.0, 14.0])),
            "Since it was last generated: shape 11 starts 0.5 mm deeper and is cut 14.5 mm deep, was 14."
        );
        assert_eq!(one((12, [14.5, 16.0])), "Since it was last generated: shape 12 now goes right through, was 16 mm deep.");
        assert_eq!(
            one((12, [14.0, 16.0])),
            "Since it was last generated: shape 12 starts 0.5 mm deeper and now goes right through, was 16 mm deep."
        );
        assert_eq!(
            said(&[(10, [0.0, 10.5]), (11, [10.5, 14.5])]).unwrap(),
            "Since it was last generated: shape 10 is cut 11.5 mm deep, was 10.5; shape 11 starts 1 mm deeper."
        );
        // No longer right through: its floor raised off the part's bottom.
        let mut blind = p.clone();
        feature_mut(&mut blind, 12).floor = 1.0;
        assert_eq!(
            since(&blind, &AS_BUILT).unwrap(),
            "Since it was last generated: shape 12 no longer goes right through: it is cut 16.5 mm deep."
        );
        // Nothing to cut now: its floor at its top.
        let mut none = p.clone();
        feature_mut(&mut none, 10).floor = 17.9;
        assert_eq!(since(&none, &AS_BUILT).unwrap(), "Since it was last generated: shape 10 has nothing to cut now.");
    }

    /// More than five shapes changed: four named, the rest summed up; five,
    /// all named. If this fails, the note of a large part runs on for a
    /// screen.
    #[test]
    fn many_changed_shapes_are_summed_up() {
        let p = sample_with_model_shapes();
        let mut step = step_of(&p, "m-pocket").clone();
        for (n, said) in [
            (5, "Since it was last generated: shape 1 is cut 3 mm deep, was 2; shape 2 is cut 3 mm deep, was 2; shape 3 is cut 3 mm deep, was 2; shape 4 is cut 3 mm deep, was 2; shape 5 is cut 3 mm deep, was 2."),
            (11, "Since it was last generated: shape 1 is cut 3 mm deep, was 2; shape 2 is cut 3 mm deep, was 2; shape 3 is cut 3 mm deep, was 2; shape 4 is cut 3 mm deep, was 2; and 7 more."),
        ] {
            step.from_model.as_mut().unwrap().built = (1..=n).map(|k| (k, [0.0, 2.0])).collect();
            let cuts: Vec<ShapeCut> = (1..=n).map(|k| cut(k, 0.0, 3.0)).collect();
            assert_eq!(since_built(&p, &step, &cuts).unwrap(), said);
        }
        // A step never tied says nothing.
        let untied = Step {
            from_model: None,
            ..step
        };
        assert_eq!(since_built(&p, &untied, &[cut(1, 0.0, 3.0)]), None);
    }

    /// What `stepCuts` gives the page as `was`: what `built` held, where it
    /// differs from the cut now. If this fails, the panel's "was" shows
    /// against a shape that did not change, or not against one that did.
    #[test]
    fn was_is_what_built_held_where_it_differs() {
        let built: BTreeMap<u32, [f64; 2]> = AS_BUILT.into_iter().collect();
        let through = |shape: u32, start: f64| ShapeCut {
            depth: None,
            through: true,
            ..cut(shape, start, 0.0)
        };
        // As it was.
        assert_eq!(was(&cut(10, 0.0, 11.5), &built, 18.0, 18.0), None);
        assert_eq!(was(&through(12, 14.5), &built, 18.0, 18.0), None);
        assert_eq!(was(&cut(10, 0.0, 11.5009), &built, 18.0, 18.0), None);
        // Its start, its depth, through to blind and blind to through.
        assert_eq!(was(&cut(11, 11.0, 14.5), &built, 18.0, 18.0), Some([11.5, 14.5]));
        assert_eq!(was(&cut(10, 0.0, 12.0), &built, 18.0, 18.0), Some([0.0, 11.5]));
        assert_eq!(was(&cut(12, 14.5, 16.0), &built, 18.0, 18.0), Some([14.5, 18.0]));
        assert_eq!(was(&through(10, 0.0), &built, 18.0, 18.0), Some([0.0, 11.5]));
        // Nothing to cut now, where it had a cut.
        let nothing = ShapeCut {
            nothing_to_cut: Some("Shape 10 has nothing to cut.".into()),
            ..cut(10, 0.0, -0.5)
        };
        assert_eq!(was(&nothing, &built, 18.0, 18.0), Some([0.0, 11.5]));
        // Added since: nothing known of it.
        assert_eq!(was(&cut(13, 0.0, 2.0), &built, 18.0, 18.0), None);
        // A shape lost keeps the step from being cut at all, so there are
        // no cuts to tell of.
        let p = sample_with_model_shapes();
        assert!(refused(&p, "m-lost").contains("not on the part as it now is"));
    }

    /// The build of a tied step says what changed once, among its notes and
    /// not its warnings; as built, and never generated, it says nothing;
    /// and it writes nothing into `built`. If this fails, the files of a
    /// changed model go to the machine without the word the owner asked
    /// for, or a warning cries wolf at every generate.
    #[test]
    fn a_build_says_what_changed_among_its_notes() {
        use crate::build::{build, Part};
        let changed = "Since it was last generated: shape 10 is cut 11.5 mm deep, was 10.5.";
        let with = |built: &[(u32, [f64; 2])]| {
            let mut p = sample_with_model_shapes();
            step_mut(&mut p, "m-pocket").from_model.as_mut().unwrap().built = built.iter().copied().collect();
            let made = build(&p, "m-pocket", Part::Pocket).unwrap();
            assert_eq!(step_of(&p, "m-pocket").from_model.as_ref().unwrap().built, built.iter().copied().collect());
            made
        };
        let made = with(&but(&[(10, [0.0, 10.5])]));
        assert_eq!(made.notes.iter().filter(|n| n.starts_with("Since it was last generated")).collect::<Vec<_>>(), [changed]);
        assert!(!made.warnings.iter().any(|w| w.contains("Since it was last generated")));
        for built in [&AS_BUILT[..], &[]] {
            assert!(!with(built).notes.iter().any(|n| n.starts_with("Since it was last generated")));
        }
    }

    /// A step as last generated in a stock `then` thick, with `built` as
    /// given.
    fn generated(p: &mut Project, id: &str, built: Vec<(u32, [f64; 2])>, then: Option<f64>) {
        let tie = step_mut(p, id).from_model.as_mut().unwrap();
        tie.built = built.into_iter().collect();
        tie.built_stock = then;
    }

    /// What each cut of a step is recorded as now.
    fn recorded_now(p: &Project, id: &str) -> Vec<(u32, [f64; 2])> {
        cuts(p, id)
            .iter()
            .filter_map(|c| c.recorded(p.base.thickness).map(|r| (c.shape, r)))
            .collect()
    }

    fn note(p: &Project, id: &str) -> Option<String> {
        since_built(p, step_of(p, id), &cuts(p, id))
    }

    /// The stock made thicker or thinner since the step was last generated:
    /// said first and once, and each cut by what it is now and was then; a
    /// cut that went through and goes through, from where it started, says
    /// nothing. If this fails, a cut that went right through is said to go
    /// through now, or one that was blind to no longer go through, and the
    /// user is told of changes that are none.
    #[test]
    fn a_changed_stock_is_said_and_each_cut_by_what_it_was_in_it() {
        let mut p = sample_with_model_shapes();
        for id in ["m-pocket", "m-contour"] {
            let built = recorded_now(&p, id);
            generated(&mut p, id, built, Some(18.0));
        }
        // Thicker, 18 to 20: shape 12 went through and goes through, 2 mm
        // further down from its top.
        p.base.thickness = 20.0;
        assert_eq!(
            note(&p, "m-pocket").unwrap(),
            "Since it was last generated: the stock is 20 mm thick, was 18; shape 10 is cut 13.5 mm deep, was 11.5; shape 11 starts 2 mm deeper and is cut 16.5 mm deep, was 14.5; shape 12 starts 2 mm deeper."
        );
        // Thinner, 18 to 16: the lifted part's outline was blind at 16.5;
        // the first part's outline goes through from the surface, as it did.
        p.base.thickness = 16.0;
        assert_eq!(
            note(&p, "m-contour").unwrap(),
            "Since it was last generated: the stock is 16 mm thick, was 18; shape 20 is cut 14.5 mm deep, was 16.5."
        );
        let built = step_of(&p, "m-contour").from_model.as_ref().unwrap().built.clone();
        let contour = cuts(&p, "m-contour");
        let outline = contour.iter().find(|c| c.shape == 13).unwrap();
        assert!(outline.through);
        assert_eq!(was(outline, &built, 16.0, 18.0), None);
        // 18 to 8: the pocket 11.5 deep was blind.
        p.base.thickness = 8.0;
        let said = note(&p, "m-pocket").unwrap();
        assert!(said.starts_with("Since it was last generated: the stock is 8 mm thick, was 18; shape 10 is cut 1.5 mm deep, was 11.5;"), "{said}");
        assert!(!said.contains("no longer goes right through"), "{said}");
        // Generated in the stock as it is: nothing.
        let built = recorded_now(&p, "m-pocket");
        generated(&mut p, "m-pocket", built, Some(8.0));
        assert_eq!(note(&p, "m-pocket"), None);
    }

    /// Each form of a clause with the stock's thickness changed, 18 to 20,
    /// and what a `built` written before `builtStock` was kept is taken as.
    /// If this fails, a clause says what is not so of a cut in a stock of
    /// another thickness.
    #[test]
    fn each_clause_is_true_in_a_stock_of_another_thickness() {
        let mut p = sample_with_model_shapes();
        p.base.thickness = 20.0;
        let mut step = step_of(&p, "m-pocket").clone();
        let through = |shape: u32, start: f64| ShapeCut {
            depth: None,
            through: true,
            ..cut(shape, start, 0.0)
        };
        let mut say = |now: ShapeCut, then: [f64; 2], stock: Option<f64>| {
            let tie = step.from_model.as_mut().unwrap();
            tie.built = [(now.shape, then)].into();
            tie.built_stock = stock;
            since_built(&p, &step, &[now])
        };
        let stock = "Since it was last generated: the stock is 20 mm thick, was 18; ";
        for (now, then, said) in [
            (cut(1, 0.0, 13.0), [0.0, 11.0], "shape 1 is cut 13 mm deep, was 11."),
            (through(2, 3.0), [1.0, 18.0], "shape 2 starts 2 mm deeper."),
            (through(3, 1.0), [1.0, 16.0], "shape 3 now goes right through, was 16 mm deep."),
            (cut(4, 1.0, 19.0), [1.0, 18.0], "shape 4 no longer goes right through: it is cut 19 mm deep."),
            (cut(5, 2.0, 13.0), [1.0, 11.0], "shape 5 starts 1 mm deeper and is cut 13 mm deep, was 11."),
            (cut(6, 0.5, 13.0), [1.0, 11.0], "shape 6 starts 0.5 mm higher and is cut 13 mm deep, was 11."),
            (
                ShapeCut {
                    nothing_to_cut: Some("Shape 7 has nothing to cut.".into()),
                    ..cut(7, 0.0, -1.0)
                },
                [0.0, 2.0],
                "shape 7 has nothing to cut now.",
            ),
        ] {
            assert_eq!(say(now, then, Some(18.0)).unwrap(), format!("{stock}{said}"));
        }
        // Through then and now, from where it started: nothing.
        assert_eq!(say(through(8, 1.0), [1.0, 18.0], Some(18.0)), None);
        assert_eq!(was(&through(8, 1.0), &[(8, [1.0, 18.0])].into(), 20.0, 18.0), None);
        // Without `builtStock`, `built` is taken as of the stock as it is:
        // the end at 18 was not through a stock 20 thick.
        assert_eq!(
            say(through(2, 3.0), [1.0, 18.0], None).unwrap(),
            "Since it was last generated: shape 2 starts 2 mm deeper and now goes right through, was 18 mm deep."
        );
    }

    /// The thickness `built` was taken in is a thickness: more than 0, a
    /// number; and none is none. If this fails, a file says its step was
    /// generated in a stock of no thickness.
    #[test]
    fn the_stock_built_was_taken_in_is_held_as_the_stock_is() {
        let p = sample_with_model_shapes();
        let mut tie = step_of(&p, "m-pocket").from_model.clone().unwrap();
        for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            tie.built_stock = Some(bad);
            assert!(tie.validate().is_err(), "{bad}");
        }
        for good in [18.0, 0.001] {
            tie.built_stock = Some(good);
            tie.validate().unwrap();
        }
        tie.built_stock = None;
        tie.validate().unwrap();
        // In the file as `builtStock`, left out when there is none.
        tie.built_stock = Some(18.0);
        let json = serde_json::to_value(&tie).unwrap();
        assert_eq!(json["builtStock"], 18.0);
        tie.built_stock = None;
        assert!(serde_json::to_value(&tie).unwrap().get("builtStock").is_none());
    }

    /// What a tied chamfer records of its edge is the edge's own top and
    /// foot, mm below the surface: the sample's edge, from 6 down to 5 above
    /// the bottom of a stock 18 thick, is from 12 to 13. If this fails, the
    /// panel words a chamfer's "was" as something it is not.
    #[test]
    fn a_chamfers_record_is_its_edges_top_and_foot() {
        let p = sample_with_model_shapes();
        let chamfer = cuts(&p, "m-chamfer");
        assert_eq!(chamfer[0].recorded(18.0), Some([12.0, 13.0]));
    }

    fn tie<'a>(project: &'a mut Project, id: &str) -> &'a mut FromModel {
        step_mut(project, id).from_model.as_mut().unwrap()
    }

    /// A project as a file of version 18 has it, read: what its steps left
    /// above the floors is turned into ends typed.
    fn read_from_version_18(p: &Project) -> Project {
        let now = format!("\"formatVersion\": {}", crate::project::PROJECT_FORMAT_VERSION);
        let text = crate::project::project_to_file_json(p);
        assert_eq!(text.matches(&now).count(), 1);
        crate::project::project_from_file_json(&text.replace(&now, "\"formatVersion\": 18")).unwrap()
    }

    /// From where to where each step tied to the model cuts each shape and
    /// each level, "nothing" where there is none to cut, or why it cannot.
    fn all_cuts(p: &Project) -> Vec<(String, Vec<[f64; 2]>)> {
        let mut out = Vec::new();
        for step in p.steps.iter().filter(|s| s.from_model.is_some()) {
            match shape_cuts(p, step) {
                Err(said) => out.push((format!("{} {said:?}", step.id), Vec::new())),
                Ok(cuts) => {
                    for cut in cuts {
                        // One with no end goes to the stock's bottom.
                        let ends = |start: f64, depth: Option<f64>| vec![[start, depth.unwrap_or(-1.0)]];
                        let of = |name: String, nothing: bool, through: bool, at: Vec<[f64; 2]>| {
                            if nothing { (format!("{name} nothing"), Vec::new()) } else { (format!("{name} {through}"), at) }
                        };
                        out.push(of(format!("{} {}", step.id, cut.shape), cut.nothing_to_cut.is_some(), cut.through, ends(cut.start, cut.depth)));
                        for level in cut.levels {
                            out.push(of(
                                format!("{} {} {}", step.id, cut.shape, level.key),
                                level.nothing_to_cut.is_some(),
                                level.through,
                                ends(level.start, Some(level.depth)),
                            ));
                        }
                    }
                }
            }
        }
        out
    }

    /// A file of version 18 whose steps left material above the floors is
    /// cut as it was, every shape and level from where to where it was, to
    /// the thousandth of a mm: nested shapes, levels picked, a pointed hole
    /// drilled, contours and cuts right through, in either order, whatever
    /// was left, also where that left nothing of a shape. If this fails,
    /// opening an old project changes what its files cut.
    #[test]
    fn a_version_18_file_that_left_material_above_the_floors_is_cut_as_it_was() {
        use crate::project::tests::{sample_with_levels, sample_with_outline_shapes};
        const TOP: &str = "area@20.00,0.00,-4.00";
        const POCKET: &str = "area@15.00,0.00,-7.00";
        let leaving = |mut p: Project, leave: [f64; 2]| {
            for (i, step) in p.steps.iter_mut().filter(|s| s.from_model.is_some()).enumerate() {
                step.from_model.as_mut().unwrap().leave = leave[i % 2];
            }
            p
        };
        let picked = |keys: &[&str]| {
            let mut p = sample_with_levels();
            tie(&mut p, "m-pocket").levels = [(13, keys.iter().map(|k| k.to_string()).collect())].into();
            p
        };
        // The steps the other way round.
        let turned_round = || {
            let mut p = sample_with_levels();
            p.steps.reverse();
            p
        };
        // With a depth typed for some, which is kept.
        let with_depths = || {
            let mut p = sample_with_levels();
            tie(&mut p, "m-pocket").depths = [(12, 16.5)].into();
            tie(&mut p, "m-drill").depths = [(14, 15.75)].into();
            p
        };
        // The shapes of their own, with the outline in none of the pockets.
        let no_outline = || {
            let mut p = sample_with_model_shapes();
            step_mut(&mut p, "m-drill").region_ids = vec![14, 12];
            p
        };
        // The pocket in the top alone, and a drilling from its floor.
        let inner_alone = || {
            let mut p = sample_with_model_shapes();
            step_mut(&mut p, "m-pocket").region_ids = vec![11];
            step_mut(&mut p, "m-drill").region_ids = vec![12, 14];
            p
        };
        let thin = || {
            let mut p = sample_with_levels();
            p.base.thickness = 10.0;
            p
        };
        let mut files = 0;
        for (name, made) in [
            ("the levels", sample_with_levels()),
            ("the top picked", picked(&[TOP])),
            ("the pocket picked", picked(&[POCKET])),
            ("both picked", picked(&[POCKET, TOP])),
            ("the steps turned round", turned_round()),
            ("depths typed", with_depths()),
            ("shapes of their own", no_outline()),
            ("the inner alone", inner_alone()),
            ("a thinner stock", thin()),
            ("levels without keys", sample_with_outline_shapes()),
        ] {
            for leave in [[0.5, 0.5], [0.5, 0.0], [0.0, 0.7], [1.23456, 0.4], [3.0, 3.0], [0.2, 4.0], [8.0, 1.0], [10.0, 10.0]] {
                let before = leaving(made.clone(), leave);
                if before.validate().is_err() {
                    continue;
                }
                let after = read_from_version_18(&before);
                let (was, is) = (all_cuts(&before), all_cuts(&after));
                assert_eq!(was.len(), is.len(), "{name} {leave:?}");
                for (was, is) in was.iter().zip(&is) {
                    assert_eq!(was.0, is.0, "{name} {leave:?}");
                    for (a, b) in was.1.iter().zip(&is.1) {
                        assert!((0..2).all(|k| (a[k] - b[k]).abs() <= 0.001 + 1e-9), "{name} {leave:?} {}: {a:?} is {b:?}", was.0);
                    }
                }
                // None of it is left in the file but where the levels have
                // no keys to keep it by; and read again, nothing changes.
                for step in &after.steps {
                    let Some(tie) = &step.from_model else { continue };
                    let keyless = name == "levels without keys" && matches!(step.task, Task::Pocket { .. }) && step.region_ids.contains(&13);
                    if !keyless {
                        assert_eq!(tie.leave, 0.0, "{name} {leave:?} {}", step.id);
                    }
                    for depth in tie.depths.values().chain(tie.starts.values()) {
                        assert_eq!(FromModel::to_thousandths(*depth), *depth);
                    }
                }
                assert_eq!(read_from_version_18(&after), after, "{name} {leave:?}");
                files += 1;
            }
        }
        assert_eq!(files, 80);
    }

    /// What each kind of step is left with once its `leave` is read: the
    /// ends of what it cut to a floor, and nothing for what had none left. If
    /// this fails, a step shows ends nobody typed on shapes that had none, or
    /// keeps a number that is no longer used.
    #[test]
    fn what_was_left_above_the_floors_is_typed_for_what_is_cut_to_a_floor_alone() {
        use crate::project::tests::sample_with_levels;
        let mut p = sample_with_levels();
        for step in p.steps.iter_mut() {
            if let Some(tie) = &mut step.from_model {
                tie.leave = 0.5;
            }
        }
        let read = read_from_version_18(&p);
        let of = |id: &str| step_of(&read, id).from_model.clone().unwrap();
        // The levels by their keys, and none for the way right through.
        let pocket = of("m-pocket");
        assert!(pocket.depths.is_empty() && pocket.starts.is_empty(), "{pocket:?}");
        let ends: Vec<LevelEnds> = pocket.level_cuts[&13].values().copied().collect();
        assert_eq!(ends, [LevelEnds { start: None, depth: Some(14.5) }, LevelEnds { start: None, depth: Some(11.5) }]);
        // The pointed hole: its point's depth, 16.6, less what was left.
        assert_eq!(of("m-drill").depths, [(14, 16.1)].into());
        // The contour goes right through the one part, and down to the
        // lifted one's bottom: none was left under either.
        assert!(of("m-contour").depths.is_empty() && of("m-contour").starts.is_empty());
        // A chamfer left none, nor does a pocket down to the part.
        assert_eq!(of("m-chamfer"), FromModel { leave: 0.0, ..step_of(&p, "m-chamfer").from_model.clone().unwrap() });
        let mut down = p.clone();
        tie(&mut down, "m-pocket").to_model = Some(crate::project::ToModel::default());
        let down = read_from_version_18(&down);
        let tie_down = step_of(&down, "m-pocket").from_model.as_ref().unwrap();
        assert!(tie_down.leave == 0.0 && tie_down.level_cuts.is_empty() && tie_down.depths.is_empty(), "{tie_down:?}");

        // What left nothing of a shape is typed so, and cuts nothing still.
        let mut p = sample_with_model_shapes();
        step_mut(&mut p, "m-pocket").region_ids = vec![11];
        tie(&mut p, "m-pocket").leave = 4.0;
        assert!(cuts(&p, "m-pocket")[0].nothing_to_cut.is_some());
        let read = read_from_version_18(&p);
        assert!(cuts(&read, "m-pocket")[0].nothing_to_cut.is_some());
        let kept = step_of(&read, "m-pocket").from_model.as_ref().unwrap();
        assert!(kept.starts[&11] >= kept.depths[&11], "{kept:?}");
        // The shape over a floor only the step's own number raised it above
        // keeps the start it had, typed.
        let mut p = sample_with_model_shapes();
        p.steps.retain(|s| s.from_model.is_none() || s.id == "m-drill");
        let was = cuts(&p, "m-drill")[0].start;
        let read = read_from_version_18(&p);
        assert!((cuts(&read, "m-drill")[0].start - was).abs() < 1e-9);
    }

    /// A start typed for a shape of a pocket, a contour or a drilling is
    /// where its cut starts, whatever lies above, and its end is the part's
    /// still; with both typed, both are as typed. If this fails, a cut does
    /// not start where the user typed it.
    #[test]
    fn a_start_typed_is_where_the_shapes_cut_starts() {
        let mut p = sample_with_model_shapes();
        tie(&mut p, "m-pocket").leave = 0.0;
        let own = cuts(&p, "m-pocket")[1].clone();
        assert_eq!((own.start, own.depth), (12.0, Some(15.0)));
        tie(&mut p, "m-pocket").starts = [(11, 3.0004)].into();
        let got = cuts(&p, "m-pocket")[1].clone();
        assert_eq!((got.start, got.depth, got.through), (3.0, Some(15.0), false));
        assert_eq!(got.part, Some(PartCut { start: 12.0, depth: Some(15.0), through: false, nothing: false }));
        assert_eq!(got.recorded(18.0), Some([3.0, 15.0]));
        // Nothing left on its floor by it, and the shapes round it as they
        // were.
        assert_eq!(cuts(&p, "m-pocket")[0].part, None);
        assert_eq!(cuts(&p, "m-pocket")[2].start, 15.0);
        // Both.
        tie(&mut p, "m-pocket").depths = [(11, 14.0)].into();
        let got = cuts(&p, "m-pocket")[1].clone();
        assert_eq!((got.start, got.depth), (3.0, Some(14.0)));
        // On the surface.
        tie(&mut p, "m-pocket").starts = [(11, 0.0), (12, 0.0)].into();
        assert_eq!(cuts(&p, "m-pocket")[1].start, 0.0);
        let through = cuts(&p, "m-pocket")[2].clone();
        assert_eq!((through.start, through.depth, through.through), (0.0, None, true));
        // Typed, it wins over what another step leaves on the floor, which
        // the hole without one starts on.
        tie(&mut p, "m-pocket").depths = [(11, 13.0)].into();
        step_mut(&mut p, "m-drill").region_ids = vec![12];
        tie(&mut p, "m-drill").leave = 0.0;
        assert_eq!(cuts(&p, "m-drill")[0].start, 13.0);
        tie(&mut p, "m-drill").starts = [(12, 14.5)].into();
        assert_eq!(cuts(&p, "m-drill")[0].start, 14.5);
        // A contour's, right through still.
        tie(&mut p, "m-contour").starts = [(13, 2.5)].into();
        let got = cuts(&p, "m-contour")[0].clone();
        assert_eq!((got.start, got.depth, got.through), (2.5, None, true));
        assert_eq!(got.part.unwrap().start, 0.0);

        // At its end or below it: nothing to cut, in words; with the end
        // typed too, by both.
        let mut p = sample_with_model_shapes();
        tie(&mut p, "m-pocket").leave = 0.0;
        tie(&mut p, "m-pocket").starts = [(11, 15.0)].into();
        let none = cuts(&p, "m-pocket")[1].clone();
        assert_eq!(
            none.nothing_to_cut.as_deref(),
            Some("Shape 11 has nothing to cut: the start typed, 15 mm, is not above where its cut ends, 15 mm.")
        );
        assert_eq!(none.recorded(18.0), None);
        tie(&mut p, "m-pocket").depths = [(11, 4.0)].into();
        assert_eq!(
            cuts(&p, "m-pocket")[1].nothing_to_cut.as_deref(),
            Some("Shape 11 has nothing to cut: the start typed, 15 mm, is not above the depth typed, 4 mm.")
        );
        // Entries for shapes the step does not hold say nothing.
        tie(&mut p, "m-pocket").starts = [(14, 400.0), (99, 1.0)].into();
        tie(&mut p, "m-pocket").depths = BTreeMap::new();
        assert_eq!(cuts(&p, "m-pocket"), {
            tie(&mut p, "m-pocket").starts = BTreeMap::new();
            cuts(&p, "m-pocket")
        });
    }

    /// What is typed where no start is taken, or past the stock, is refused
    /// in words, as the step is built. If this fails, a start typed is
    /// dropped without a word, or a tool goes down where there is no stock.
    #[test]
    fn a_start_that_cannot_be_is_refused_in_words() {
        use crate::project::tests::sample_with_level_ends;
        const POCKET: &str = "area@15.00,0.00,-7.00";
        let mut p = sample_with_level_ends();
        tie(&mut p, "m-pocket").starts = [(12, 18.0)].into();
        assert_eq!(
            refused(&p, "m-pocket"),
            "The start typed for shape 12, 18 mm, is not above the stock's bottom: type less than 18 mm."
        );
        tie(&mut p, "m-pocket").starts = [(13, 1.0)].into();
        assert_eq!(
            refused(&p, "m-pocket"),
            "A start is typed for shape 13, the part's outline, and a pocket on it clears each level from its own start: \
             take the start typed out, or type one for a level."
        );
        tie(&mut p, "m-pocket").starts = BTreeMap::new();
        tie(&mut p, "m-chamfer").starts = [(15, 1.0)].into();
        assert_eq!(
            refused(&p, "m-chamfer"),
            "A start is typed for shape 15, and a chamfer shapes each edge as the part has it: take the start typed out."
        );
        let mut level = |start: Option<f64>, depth: Option<f64>| {
            tie(&mut p, "m-pocket").level_cuts = [(13, [(POCKET.to_string(), LevelEnds { start, depth })].into())].into();
            shape_cuts(&p, step_of(&p, "m-pocket")).map_err(|said| said[0].clone())
        };
        assert_eq!(
            level(None, Some(20.5)).unwrap_err(),
            "The depth typed for level A (15 mm deep), 20.5 mm, \
             is more than 2 mm past the stock's bottom: type at most 20 mm."
        );
        assert_eq!(
            level(Some(18.0), None).unwrap_err(),
            "The start typed for level A (15 mm deep), 18 mm, \
             is not above the stock's bottom: type less than 18 mm."
        );
        // As deep as 2 mm past it, right through.
        let through = level(Some(0.0), Some(20.0)).unwrap();
        let level = through.iter().find(|c| c.shape == 13).unwrap().levels.iter().find(|l| l.key == POCKET).unwrap().clone();
        assert!(level.through && level.depth == 20.0);
    }

    /// Each level an outline's pocket clears is told by its key: from where
    /// to where it is cut, what the part has beside it where an end is typed,
    /// what it was last generated as, and where it is typed past the part. If
    /// this fails, a level's row shows another's numbers, or no "was".
    #[test]
    fn the_levels_of_an_outline_are_told_one_by_one() {
        use crate::project::tests::{sample_with_levels, sample_with_outline_shapes};
        const TOP: &str = "area@20.00,0.00,-4.00";
        const POCKET: &str = "area@15.00,0.00,-7.00";
        let mut p = sample_with_levels();
        tie(&mut p, "m-pocket").leave = 0.0;
        let level = |p: &Project, key: &str| {
            let cut = cuts(p, "m-pocket").into_iter().find(|c| c.shape == 13).unwrap();
            cut.levels.into_iter().find(|l| l.key == key)
        };
        let plain = level(&p, TOP).unwrap();
        assert_eq!((plain.start, plain.depth, plain.through, &plain.part), (0.0, 12.0, false, &None));
        assert_eq!(plain.recorded(), Some([0.0, 12.0]));
        // Typed, with the part's own beside it; the outline as a whole goes
        // as deep as its deepest.
        let ends = LevelEnds { start: Some(1.0), depth: Some(16.0) };
        tie(&mut p, "m-pocket").level_cuts = [(13, [(POCKET.to_string(), ends)].into())].into();
        let typed = level(&p, POCKET).unwrap();
        assert_eq!((typed.start, typed.depth), (1.0, 16.0));
        assert_eq!(typed.part, Some(PartCut { start: 12.0, depth: Some(15.0), through: false, nothing: false }));
        assert_eq!(level(&p, TOP), Some(plain));
        let whole = cuts(&p, "m-pocket").into_iter().find(|c| c.shape == 13).unwrap();
        assert_eq!((whole.start, whole.depth), (0.0, Some(16.0)));
        // Deeper than the part, by a level: the level is said.
        assert_eq!(typed_past_the_part(&p, step_of(&p, "m-pocket")), [(13, Some(POCKET.to_string()))]);
        assert_eq!(
            typed_past_said(&p, step_of(&p, "m-pocket")).unwrap(),
            "Level A has a depth typed deeper than the part has it: cut as typed. Give it the part's own again to keep to the part."
        );
        // A level not picked is told nothing of, typed or not.
        tie(&mut p, "m-pocket").levels = [(13, vec![TOP.into()])].into();
        assert!(level(&p, POCKET).is_none() && level(&p, TOP).is_some());
        assert!(typed_past_the_part(&p, step_of(&p, "m-pocket")).is_empty());
        tie(&mut p, "m-pocket").levels = BTreeMap::new();

        // What it was last generated as, to the thousandth; of another
        // thickness, by what it was then.
        let typed = level(&p, POCKET).unwrap();
        let built = |ends: [f64; 2]| BTreeMap::from([(POCKET.to_string(), ends)]);
        assert_eq!(level_was(&typed, &built([1.0, 16.0004]), 18.0, 18.0), None);
        assert_eq!(level_was(&typed, &built([12.0, 15.0]), 18.0, 18.0), Some([12.0, 15.0]));
        assert_eq!(level_was(&typed, &BTreeMap::new(), 18.0, 18.0), None);
        // Said once for the step, by each level that changed.
        let mut q = p.clone();
        let whole = cuts(&q, "m-pocket").iter().map(|c| (c.shape, c.recorded(18.0).unwrap())).collect();
        tie(&mut q, "m-pocket").built = whole;
        tie(&mut q, "m-pocket").built_levels = [(13, built([1.0, 16.0]))].into();
        let since = |p: &Project| since_built(p, step_of(p, "m-pocket"), &cuts(p, "m-pocket"));
        assert_eq!(since(&q), None);
        tie(&mut q, "m-pocket").built_levels.get_mut(&13).unwrap().insert(TOP.into(), [0.0, 11.0]);
        assert_eq!(since(&q).unwrap(), "Since it was last generated: Top is cut 12 mm deep, was 11.");
        // With no keys there are none to tell, and down to the part neither.
        assert!(cuts(&sample_with_outline_shapes(), "m-pocket").iter().all(|c| c.levels.is_empty()));
        tie(&mut p, "m-pocket").to_model = Some(crate::project::ToModel::default());
        step_mut(&mut p, "m-pocket").region_ids = vec![13];
        assert!(cuts(&p, "m-pocket")[0].levels.is_empty());
    }

    /// A pocket typed for one level of an outline whose every level is
    /// nothing says why, by that level where it is the only one; and an
    /// outline left with none is refused as any shape is. If this fails, a
    /// pocket with no cut left does not say whose doing it is.
    #[test]
    fn an_outline_with_no_level_left_says_so() {
        use crate::project::tests::sample_with_levels;
        const TOP: &str = "area@20.00,0.00,-4.00";
        const POCKET: &str = "area@15.00,0.00,-7.00";
        let mut p = sample_with_levels();
        tie(&mut p, "m-pocket").leave = 0.0;
        tie(&mut p, "m-pocket").levels = [(13, vec![TOP.into()])].into();
        let none = |start: f64| LevelEnds { start: Some(start), depth: None };
        tie(&mut p, "m-pocket").level_cuts = [(13, [(TOP.to_string(), none(12.0)), (POCKET.to_string(), none(15.0))].into())].into();
        let said = |p: &Project| cuts(p, "m-pocket").into_iter().find(|c| c.shape == 13).unwrap().nothing_to_cut.unwrap();
        assert_eq!(
            said(&p),
            "Top (12 mm deep) has nothing to cut: \
             the start typed, 12 mm, is not above where its cut ends, 12 mm."
        );
        tie(&mut p, "m-pocket").levels = BTreeMap::new();
        assert_eq!(
            said(&p),
            "Shape 13, the part's outline, has nothing to cut: none of the levels cleared on it ends below where it starts, as typed."
        );
    }

    /// What the levels of an outline with its floors at these heights are
    /// called, in a part 12 mm high lifted by 1, in a stock `thickness` thick.
    fn called(floors: &[f64], thickness: f64) -> Vec<String> {
        let (p, feature) = with_floors(floors, thickness);
        level_letters(&p, &feature).into_iter().map(|(_, letter)| letter).collect()
    }

    fn with_floors(floors: &[f64], thickness: f64) -> (Project, Feature) {
        let mut p = crate::project::tests::sample_with_levels();
        p.base.thickness = thickness;
        let outline = feature_mut(&mut p, 13);
        let like = outline.areas[0].clone();
        outline.areas = floors.iter().enumerate().map(|(i, f)| FlatArea { key: format!("k{i}"), floor: *f, ..like.clone() }).collect();
        let outline = outline.clone();
        let part = p.design.as_mut().unwrap().models.iter_mut().find(|m| m.id == outline.model).unwrap();
        part.lift = 1.0;
        part.size[2] = 12.0;
        (p, outline)
    }

    /// The letters of the levels: the highest floor first, the part's own top
    /// left out of the count and called "Top", whatever the stock; after Z
    /// comes AA. If this fails, the page's letters and the sentences' part.
    #[test]
    fn levels_are_lettered_from_the_first_below_the_parts_top() {
        for thickness in [13.0, 13.5, 30.0] {
            assert_eq!(called(&[13.0, 9.0, 5.0], thickness), ["Top", "A", "B"]);
            // No flat as high as the part, under a dome say: no top.
            assert_eq!(called(&[12.9, 9.0, 5.0], thickness), ["A", "B", "C"]);
            assert_eq!(called(&[13.0, 13.0, 9.0, 13.0, 9.0], thickness), ["Top", "Top 2", "Top 3", "A", "B"]);
        }
        // By their heights, also where they are not in that order.
        let (p, feature) = with_floors(&[5.0, 13.0, 9.0], 20.0);
        let letters: Vec<(String, String)> = level_letters(&p, &feature);
        let said: Vec<(&str, &str)> = letters.iter().map(|(k, l)| (k.as_str(), l.as_str())).collect();
        assert_eq!(said, [("k1", "Top"), ("k2", "A"), ("k0", "B")]);
        // Past Z.
        let many: Vec<f64> = (0..55).map(|k| 12.0 - 0.1 * k as f64).collect();
        let letters = called(&many, 20.0);
        assert_eq!((&letters[0][..], &letters[25][..], &letters[26][..], &letters[27][..]), ("A", "Z", "AA", "AB"));
        assert_eq!((&letters[51][..], &letters[52][..]), ("AZ", "BA"));
        // One without a key is not among them, nor is any other shape's.
        let (p, mut feature) = with_floors(&[13.0, 9.0, 5.0], 20.0);
        feature.areas[1].key.clear();
        assert_eq!(level_letters(&p, &feature).len(), 2);
        feature.kind = FeatureKind::Area;
        assert!(level_letters(&p, &feature).is_empty());
    }

    /// A level keeps its letter whichever of them a step clears, and each of
    /// [`ShapeCut::levels`] has it.
    #[test]
    fn a_level_keeps_its_letter_whatever_the_step_clears() {
        let letters = |p: &Project| -> Vec<(String, String)> {
            let cut = cuts(p, "m-pocket").into_iter().find(|c| c.shape == 13).unwrap();
            cut.levels.into_iter().map(|l| (l.key, l.letter)).collect()
        };
        let mut p = crate::project::tests::sample_with_levels();
        let all = letters(&p);
        assert_eq!(all.iter().map(|l| &l.1[..]).collect::<Vec<_>>(), ["Top", "A"]);
        tie(&mut p, "m-pocket").levels = [(13, vec![all[1].0.clone()])].into();
        assert_eq!(letters(&p), all[1..]);
        p.base.thickness += 3.0;
        assert_eq!(letters(&p), all[1..]);
    }

    /// In a step with two outlines that have levels, each is called with its
    /// outline's id; levels and shapes are listed in one. If this fails, "B"
    /// may be either of two levels.
    #[test]
    fn levels_of_two_outlines_are_called_with_the_outlines_id() {
        let (mut p, _) = with_floors(&[13.0, 9.0, 5.0], 20.0);
        let design = p.design.as_mut().unwrap();
        let mut other = design.regions.iter().find(|r| r.id == 13).unwrap().clone();
        other.id = 40;
        design.regions.push(other);
        let mut step = step_of(&p, "m-pocket").clone();
        let key = |k: usize| Some(format!("k{k}"));
        step.region_ids = vec![12, 13];
        let one = LevelNames::of(&p, &step);
        assert_eq!(one.named(&[(13, key(1))], "is", "are"), "level A is");
        assert_eq!(one.with_its_depth(13, "k1", 0.0), "level A (11 mm deep)");
        assert_eq!(one.list(&[(12, None), (13, key(2)), (13, key(0)), (13, key(1)), (13, key(1))]), "Top, levels B and A and shape 12");
        assert_eq!(one.count(&[(12, None), (13, key(2)), (13, key(1)), (13, key(1))]), 3);
        step.region_ids = vec![13, 40];
        let two = LevelNames::of(&p, &step);
        assert_eq!(two.list(&[(13, key(1)), (40, key(2))]), "levels 13A and 40B");
        assert_eq!(two.named(&[(40, key(0))], "is", "are"), "40 Top is");
        // One without a letter is said by its depth.
        assert_eq!(two.with_its_depth(13, "", 7.0), "the level 7 mm deep of shape 13, the part's outline");
    }

    /// What changed since a step was last generated, by level where that was
    /// kept; of a file from before it was, the one level cleared, or the
    /// part's outline. If this fails, the page says "shape 0 is cut 18 mm
    /// deep" of a level it calls G.
    #[test]
    fn what_changed_of_an_outline_is_said_by_level() {
        const TOP: &str = "area@20.00,0.00,-4.00";
        const POCKET: &str = "area@15.00,0.00,-7.00";
        let mut p = crate::project::tests::sample_with_levels();
        step_mut(&mut p, "m-pocket").region_ids = vec![13];
        tie(&mut p, "m-pocket").leave = 0.0;
        tie(&mut p, "m-pocket").built = [(13, [0.0, 14.0])].into();
        let said = |p: &Project| note(p, "m-pocket").map(|s| s.replace("Since it was last generated: ", ""));
        assert_eq!(said(&p).unwrap(), "the part's outline is cut 15 mm deep, was 14.");
        let built = |p: &mut Project, top: [f64; 2], pocket: [f64; 2]| {
            tie(p, "m-pocket").built_levels = [(13, [(TOP.to_string(), top), (POCKET.to_string(), pocket)].into())].into();
        };
        built(&mut p, [0.0, 12.0], [12.0, 14.0]);
        assert_eq!(said(&p).unwrap(), "level A is cut 15 mm deep, was 14.");
        built(&mut p, [0.0, 11.0], [11.0, 18.0]);
        assert_eq!(
            said(&p).unwrap(),
            "Top is cut 12 mm deep, was 11; level A starts 1 mm deeper and no longer goes right through: it is cut 15 mm deep."
        );
        built(&mut p, [0.0, 12.0], [12.0, 15.0]);
        assert_eq!(said(&p), None);
        tie(&mut p, "m-pocket").level_cuts = [(13, [(TOP.to_string(), LevelEnds { start: None, depth: Some(16.0) })].into())].into();
        assert_eq!(said(&p).unwrap(), "Top is cut 16 mm deep, was 12; level A has nothing to cut now.");
        // The one level cleared, of a file that kept the outline's alone.
        tie(&mut p, "m-pocket").level_cuts = BTreeMap::new();
        tie(&mut p, "m-pocket").built_levels = BTreeMap::new();
        tie(&mut p, "m-pocket").levels = [(13, vec![POCKET.into()])].into();
        assert_eq!(said(&p).unwrap(), "level A is cut 15 mm deep, was 14.");
    }

    fn typed(cut: ShapeCut, depth: Option<f64>, through: bool) -> ShapeCut {
        ShapeCut {
            part: Some(PartCut {
                start: cut.start,
                depth,
                through,
                nothing: false,
            }),
            ..cut
        }
    }

    /// A depth typed for a shape of a pocket or a contour ends its cut there,
    /// from where the part has it start, with nothing left above it; at or
    /// past the stock's thickness it goes right through, to the depth typed;
    /// a cut the part has right through, typed short, does not. If this
    /// A depth typed for a drilling's hole ends it there: of a hole that
    /// ends in a point, where its point ends, as its row says it; at or past
    /// the stock's thickness it goes right through. If this fails, a hole is
    /// not drilled to the depth the user typed for it.
    #[test]
    fn a_depth_typed_for_a_hole_ends_its_drilling_there() {
        let mut p = sample_with_model_shapes();
        // Shape 14 starts 11.5 down, above its top by what may be left on the floor round it, and has its point 16.6 down, in a stock 18 thick.
        let own = cuts(&p, "m-drill")[0].clone();
        assert_eq!((own.start, own.depth), (11.5, Some(16.6)));
        tie(&mut p, "m-drill").depths = [(14, 17.25)].into();
        let typed = cuts(&p, "m-drill")[0].clone();
        assert_eq!((typed.depth, typed.through), (Some(17.25), false));
        assert_eq!(typed.part, Some(PartCut { start: 11.5, depth: Some(16.6), through: false, nothing: false }));
        tie(&mut p, "m-drill").depths = [(14, 19.0)].into();
        assert_eq!(cuts(&p, "m-drill")[0].through, true);
        tie(&mut p, "m-drill").depths = [(14, 20.5)].into();
        assert_eq!(
            refused(&p, "m-drill"),
            "The depth typed for shape 14, 20.5 mm, is more than 2 mm past the stock's bottom: type at most 20 mm."
        );
        // At or above where it starts: nothing to cut.
        tie(&mut p, "m-drill").depths = [(14, 11.0)].into();
        assert!(cuts(&p, "m-drill")[0].nothing_to_cut.is_some());
    }

    /// A bevel's width typed for a chamfer's edge is the width it is cut to,
    /// and refused for a rounding and for any other step. If this fails, a
    /// bevel is not as wide as the user typed it, or a rounding is made
    /// wider than its bit.
    #[test]
    fn a_width_typed_for_a_bevel_is_cut_and_refused_where_none_is_taken() {
        let mut p = sample_with_model_shapes();
        assert_eq!(cuts(&p, "m-chamfer")[0].width, Some(1.0));
        let own = cuts(&p, "m-chamfer")[0].clone();
        tie(&mut p, "m-chamfer").widths = [(15, 1.2504)].into();
        assert_eq!(cuts(&p, "m-chamfer")[0].width, Some(1.25));
        // Its top and slope stay; its foot goes as much deeper as it is
        // wider, which is what is recorded of it when it is generated.
        let angle = p.design.as_ref().unwrap().regions.iter().find(|r| r.id == 15).unwrap().feature.as_ref().unwrap().edge.unwrap().angle.unwrap();
        let wider = cuts(&p, "m-chamfer")[0].clone();
        assert_eq!(wider.start, own.start);
        assert!((wider.depth.unwrap() - own.depth.unwrap() - 0.25 / angle.to_radians().tan()).abs() < 1e-9, "{wider:?} {own:?}");
        // Wider than the part's: asked for, and no depth typed deeper.
        assert!(typed_past_the_part(&p, step_of(&p, "m-chamfer")).is_empty());
        let asked = crate::asked::bevels_of(&p, step_of(&p, "m-chamfer"));
        assert_eq!(asked.iter().map(|b| (b.shape, b.width)).collect::<Vec<_>>(), [(15, 1.25)]);
        assert_eq!(
            crate::asked::wider_said(&p, step_of(&p, "m-chamfer")).unwrap(),
            "Shape 15 is bevelled wider than the part has it, to the width typed: the check against the part takes that as asked for."
        );
        // Narrower is within the part: nothing asked.
        tie(&mut p, "m-chamfer").widths = [(15, 0.5)].into();
        assert!(crate::asked::bevels_of(&p, step_of(&p, "m-chamfer")).is_empty());
        assert_eq!(crate::asked::wider_said(&p, step_of(&p, "m-chamfer")), None);
        // It leaves material of the part's own bevel, which is said, and is no fault.
        assert_eq!(
            crate::asked::narrower_said(&p, step_of(&p, "m-chamfer")).unwrap(),
            "Shape 15 is bevelled narrower than the part has it, to the width typed: material is left there."
        );
        // A thousandth off the part's is the part's own: said neither way.
        tie(&mut p, "m-chamfer").widths = [(15, 1.0004)].into();
        assert_eq!(crate::asked::narrower_said(&p, step_of(&p, "m-chamfer")), None);
        assert_eq!(crate::asked::wider_said(&p, step_of(&p, "m-chamfer")), None);
        // Its foot at most at the stock's bottom: from its top, the stock's
        // thickness less where it starts, over the tangent of its slope.
        let start = own.start;
        let most = widest_bevel(p.base.thickness, start, angle, f64::INFINITY);
        assert!((most - (p.base.thickness - start) * angle.to_radians().tan()).abs() < 0.001, "{most}");
        tie(&mut p, "m-chamfer").widths = [(15, most)].into();
        assert!((cuts(&p, "m-chamfer")[0].depth.unwrap() - p.base.thickness).abs() < 0.002, "{:?}", cuts(&p, "m-chamfer")[0]);
        tie(&mut p, "m-chamfer").widths = [(15, most + 0.001)].into();
        assert_eq!(
            refused(&p, "m-chamfer"),
            format!("The width typed for shape 15, {} mm, would take its bevel's foot below the stock's bottom: type at most {} mm.", millimetres(most + 0.001), millimetres(most))
        );
        // No wider than the stock, however steep.
        assert_eq!(widest_bevel(10.0, 0.0, 89.0, 300.0), 300.0);
        let (w, h) = p.design.as_ref().unwrap().placed_size();
        feature_mut(&mut p, 15).edge.as_mut().unwrap().angle = Some(89.99);
        tie(&mut p, "m-chamfer").widths = [(15, w.max(h) + 1.0)].into();
        assert_eq!(
            refused(&p, "m-chamfer"),
            format!("The width typed for shape 15, {} mm, is wider than the stock: type at most {} mm.", millimetres(w.max(h) + 1.0), millimetres(w.max(h)))
        );
        feature_mut(&mut p, 15).edge.as_mut().unwrap().angle = Some(angle);
        // A rounding is as wide as its bit's radius.
        tie(&mut p, "m-chamfer").widths = [(15, 0.5), (22, 3.0)].into();
        step_mut(&mut p, "m-chamfer").region_ids = vec![15, 22];
        assert_eq!(
            refused(&p, "m-chamfer"),
            "A bevel's width is typed for shape 22, which is rounded: a rounding is as wide as its bit's radius. Take the width typed out."
        );
        // A width rounded to nothing.
        tie(&mut p, "m-chamfer").widths = [(15, 0.0004)].into();
        assert_eq!(
            refused(&p, "m-chamfer"),
            "The width typed for shape 15 is less than 0.001 mm: type more than 0 mm."
        );
        // Another step takes none.
        tie(&mut p, "m-drill").widths = [(14, 1.0)].into();
        assert_eq!(
            refused(&p, "m-drill"),
            "A bevel's width is typed for shape 14, and only a chamfer takes one: take the width typed out."
        );
        // In the file, a width is a number above 0.
        for bad in [0.0, -1.0, f64::NAN, 200000.0] {
            tie(&mut p, "m-chamfer").widths = [(15, bad)].into();
            assert!(p.validate().unwrap_err().contains("the width typed for shape 15 must be more than 0 mm"), "{bad}");
        }
    }

    /// A depth typed deeper than where the part ends a blind cut is said to
    /// be cut as typed; through, or shallower, it is not.
    #[test]
    fn a_depth_typed_deeper_than_the_parts_is_told_as_typed() {
        let mut p = sample_with_model_shapes();
        tie(&mut p, "m-drill").depths = [(14, 17.0)].into();
        assert_eq!(typed_past_the_part(&p, step_of(&p, "m-drill")), [(14, None)]);
        assert!(typed_past_said(&p, step_of(&p, "m-drill")).unwrap().starts_with("Shape 14 has a depth typed deeper than the part has it"));
        tie(&mut p, "m-drill").depths = [(14, 16.0)].into();
        assert!(typed_past_the_part(&p, step_of(&p, "m-drill")).is_empty());
        assert!(typed_past_the_part(&p, step_of(&p, "m-chamfer")).is_empty());
    }

    /// fails, a shape is not cut to the depth the user typed for it.
    #[test]
    fn a_depth_typed_ends_the_shapes_cut_where_it_is_typed() {
        let mut p = sample_with_model_shapes();
        // The pocket leaves 0.5 above each floor: 10 from 0 to 11.5, 11 from
        // 11.5 to 14.5, 12 from 14.5 right through.
        tie(&mut p, "m-pocket").depths = [(11, 13.0)].into();
        let got = cuts(&p, "m-pocket");
        assert_eq!(got[0], on(Side::Inside, cut(10, 0.0, 11.5)));
        assert_eq!(got[1], typed(on(Side::Inside, cut(11, 11.5, 13.0)), Some(14.5), false));
        // The way through in its floor, at 15, starts on what is left there.
        assert_eq!(got[2], on(Side::Inside, through(12, 13.0)));
        // Below the part's floor too, with nothing left above it: the check
        // against the part says what it cuts into.
        tie(&mut p, "m-pocket").depths = [(11, 16.0)].into();
        assert_eq!(cuts(&p, "m-pocket")[1], typed(on(Side::Inside, cut(11, 11.5, 16.0)), Some(14.5), false));
        // Past the stock's thickness, an area goes right through, to the
        // depth typed.
        tie(&mut p, "m-pocket").depths = [(11, 19.0)].into();
        let past = &cuts(&p, "m-pocket")[1];
        assert!(past.through && past.depth == Some(19.0), "{past:?}");
        assert_eq!(past.recorded(18.0), Some([11.5, 19.0]));
        // A way right through typed short is not through; typed at the
        // thickness, or past it, it is, to the depth typed.
        tie(&mut p, "m-pocket").depths = [(12, 16.0)].into();
        assert_eq!(cuts(&p, "m-pocket")[2], typed(on(Side::Inside, cut(12, 14.5, 16.0)), None, true));
        for depth in [18.0, 18.5, 20.0] {
            tie(&mut p, "m-pocket").depths = [(12, depth)].into();
            let got = &cuts(&p, "m-pocket")[2];
            assert_eq!(
                *got,
                typed(ShapeCut { depth: Some(depth), ..on(Side::Inside, through(12, 14.5)) }, None, true),
                "{depth}"
            );
        }
        // At or above where the cut starts: nothing to cut, in words.
        tie(&mut p, "m-pocket").depths = [(11, 11.5)].into();
        let none = &cuts(&p, "m-pocket")[1];
        assert_eq!(
            none.nothing_to_cut.as_deref(),
            Some("Shape 11 has nothing to cut: the depth typed, 11.5 mm, is not below where its cut starts, 11.5 mm.")
        );
        assert_eq!(none.recorded(18.0), None);
        // A depth typed where the part has nothing to cut cuts it.
        tie(&mut p, "m-pocket").leave = 4.0;
        tie(&mut p, "m-pocket").depths = BTreeMap::new();
        assert!(cuts(&p, "m-pocket")[1].nothing_to_cut.is_some());
        tie(&mut p, "m-pocket").depths = [(11, 14.0)].into();
        let cut11 = &cuts(&p, "m-pocket")[1];
        assert_eq!((cut11.depth, cut11.nothing_to_cut.as_ref()), (Some(14.0), None));
        assert!(cut11.part.as_ref().unwrap().nothing);
        // A contour: the outline, right through in the part, typed short;
        // the lifted part's outline typed through.
        tie(&mut p, "m-contour").depths = [(13, 10.0), (20, 18.2)].into();
        let got = cuts(&p, "m-contour");
        assert_eq!(got[0], typed(on(Side::Outside, cut(13, 0.0, 10.0)), None, true));
        assert_eq!(
            got[1],
            typed(ShapeCut { depth: Some(18.2), ..on(Side::Outside, through(20, 0.0)) }, Some(16.5), false)
        );
        // On the page, what the part has beside it.
        let json = serde_json::to_value(&got[0]).unwrap();
        assert_eq!(json["part"], serde_json::json!({ "start": 0.0, "depth": null, "through": true }));
        assert!(serde_json::to_value(&cuts(&p, "m-pocket")[0]).unwrap().get("part").is_none());
        // A shape that begins at the stock's bottom has nothing to cut,
        // however deep it is typed; its row shows the depth typed.
        let mut q = sample_with_model_shapes();
        tie(&mut q, "m-pocket").leave = 0.0;
        let feature = feature_mut(&mut q, 11);
        (feature.top, feature.floor) = (Some(0.0), 0.0);
        tie(&mut q, "m-pocket").depths = [(11, 19.0)].into();
        let bottom = &cuts(&q, "m-pocket")[1];
        assert!(bottom.nothing_to_cut.is_some(), "{bottom:?}");
        assert_eq!((bottom.depth, bottom.through), (Some(19.0), false));
        assert!(bottom.part.as_ref().unwrap().nothing);
    }

    /// A depth is typed only for a shape of a pocket or a contour, not for a
    /// pocket on the part's outline, a drilling or a chamfer, and no more
    /// than 2 mm past the stock's bottom: anything else is refused in a
    /// sentence. An entry for a shape the step does not hold means nothing.
    /// If this fails, a depth typed is quietly not cut, or cut too deep.
    #[test]
    fn a_depth_typed_where_none_is_taken_is_refused_in_words() {
        let mut p = sample_with_model_shapes();
        tie(&mut p, "m-chamfer").depths = [(15, 3.0)].into();
        assert_eq!(
            refused(&p, "m-chamfer"),
            "A depth is typed for shape 15, and a chamfer shapes each edge as the part has it: take the depth typed out."
        );
        let mut outline = crate::project::tests::sample_with_outline_shapes();
        tie(&mut outline, "m-pocket").depths = [(13, 3.0)].into();
        assert_eq!(
            refused(&outline, "m-pocket"),
            "A depth is typed for shape 13, the part's outline, and a pocket on it clears each level to its own floor: take the depth typed out, or pick the levels to clear."
        );
        // 2 mm past the bottom of a stock 18 thick, and no further.
        tie(&mut p, "m-contour").depths = [(13, 20.0)].into();
        assert!(cuts(&p, "m-contour")[0].through);
        tie(&mut p, "m-contour").depths = [(13, 20.5)].into();
        assert_eq!(
            refused(&p, "m-contour"),
            "The depth typed for shape 13, 20.5 mm, is more than 2 mm past the stock's bottom: type at most 20 mm."
        );
        // To the thousandth the file gives: what rounds to the limit is at
        // it, and what is refused is named as more than it.
        tie(&mut p, "m-contour").depths = [(13, 20.0004)].into();
        let at = &cuts(&p, "m-contour")[0];
        assert_eq!((at.through, at.depth), (true, Some(20.0)));
        tie(&mut p, "m-contour").depths = [(13, 20.0006)].into();
        assert_eq!(
            refused(&p, "m-contour"),
            "The depth typed for shape 13, 20.001 mm, is more than 2 mm past the stock's bottom: type at most 20 mm."
        );
        // A hair past the thickness, to the thousandth past it.
        tie(&mut p, "m-contour").depths = [(13, 18.0006)].into();
        assert_eq!(cuts(&p, "m-contour")[0].depth, Some(18.001));
        // Kept in the file all the same, for a stock made thicker again.
        p.validate().unwrap();
        // A shape the step does not hold.
        tie(&mut p, "m-contour").depths = [(11, 3.0)].into();
        assert_eq!(cuts(&p, "m-contour"), cuts(&sample_with_model_shapes(), "m-contour"));
        // In the file, a depth is a number above 0.
        for bad in [0.0, -1.0, f64::NAN, f64::INFINITY, 200000.0] {
            tie(&mut p, "m-contour").depths = [(13, bad)].into();
            assert!(
                p.validate().unwrap_err().contains("the depth typed for shape 13 must be more than 0 mm"),
                "{bad}"
            );
        }
    }

    /// A depth typed counts in what changed since the step was last
    /// generated: a cut right through that now ends elsewhere past the
    /// bottom has changed, and is said so. If this fails, files made before
    /// a depth was typed are not marked out of date.
    #[test]
    fn a_depth_typed_since_the_step_was_generated_is_a_change() {
        let mut p = sample_with_model_shapes();
        let since = |p: &Project| since_built(p, step_of(p, "m-pocket"), &cuts(p, "m-pocket"));
        assert_eq!(since(&p), None);
        // Generated right through as the part has it; now typed past it.
        tie(&mut p, "m-pocket").depths = [(12, 18.5)].into();
        let cut12 = cuts(&p, "m-pocket")[2].clone();
        let built = step_of(&p, "m-pocket").from_model.as_ref().unwrap().built.clone();
        assert_eq!(was(&cut12, &built, 18.0, 18.0), Some([14.5, 18.0]));
        assert_eq!(
            since(&p).unwrap(),
            "Since it was last generated: shape 12 is cut right through to 18.5 mm, was through as the part has it."
        );
        // Generated so, and typed deeper since.
        tie(&mut p, "m-pocket").built.insert(12, [14.5, 18.5]);
        assert_eq!(since(&p), None);
        assert!(went_through([14.5, 18.5], 18.0));
        tie(&mut p, "m-pocket").depths = [(12, 19.0)].into();
        assert_eq!(since(&p).unwrap(), "Since it was last generated: shape 12 is cut right through to 19 mm, was 18.5.");
        // The depth typed taken out.
        tie(&mut p, "m-pocket").depths = BTreeMap::new();
        assert_eq!(
            since(&p).unwrap(),
            "Since it was last generated: shape 12 is cut right through as the part has it, was to 18.5 mm."
        );
        // Typed short of the bottom.
        tie(&mut p, "m-pocket").depths = [(12, 16.0)].into();
        assert_eq!(
            since(&p).unwrap(),
            "Since it was last generated: shape 12 no longer goes right through: it is cut 16 mm deep."
        );
        // A blind cut typed otherwise.
        tie(&mut p, "m-pocket").depths = [(11, 13.0)].into();
        tie(&mut p, "m-pocket").built.insert(12, [14.5, 18.0]);
        // The way through in its floor starts on what is left standing there.
        assert_eq!(
            since(&p).unwrap(),
            "Since it was last generated: shape 11 is cut 13 mm deep, was 14.5; shape 12 starts 1.5 mm higher."
        );
    }

    /// What is left above the floors is not left on a shape with a depth
    /// typed, and is not said of it; a cut the part has right through, typed
    /// short of the bottom, is said once for the step. If this fails, the
    /// notes of a file speak of a cut as the part has it, not as typed.
    #[test]
    fn the_notes_say_what_a_depth_typed_does() {
        let mut p = sample_with_model_shapes();
        let step = |p: &Project, id: &str| step_of(p, id).clone();
        let said = leave_not_applied(&p, &step(&p, "m-pocket"), &cuts(&p, "m-pocket")).unwrap();
        assert!(said.contains("none is left on shape 12"), "{said}");
        tie(&mut p, "m-pocket").depths = [(12, 17.0)].into();
        assert_eq!(leave_not_applied(&p, &step(&p, "m-pocket"), &cuts(&p, "m-pocket")), None);
        assert_eq!(
            cut_short(&step(&p, "m-pocket"), &cuts(&p, "m-pocket")).unwrap(),
            "Shape 12 goes right through in the part, and is cut to the depth typed, short of the stock's bottom: not through."
        );
        tie(&mut p, "m-contour").depths = [(13, 10.0), (20, 3.0)].into();
        assert_eq!(
            cut_short(&step(&p, "m-contour"), &cuts(&p, "m-contour")).unwrap(),
            "Shape 13 goes right through in the part, and is cut to the depth typed, short of the stock's bottom: not through, and with no tabs."
        );
        // Typed through, or none typed: nothing to say.
        tie(&mut p, "m-contour").depths = [(13, 18.0)].into();
        assert_eq!(cut_short(&step(&p, "m-contour"), &cuts(&p, "m-contour")), None);
        assert_eq!(cut_short(&step(&p, "m-drill"), &cuts(&p, "m-drill")), None);
    }

    /// The sample with shape 17, a plain edge round the rim of the hole right
    /// through the pocket's floor (12), 3 mm up, 15 below the surface of a
    /// stock 18 thick, its material outside it; the chamfer, with its V-bit
    /// of 60 degrees and its width of 1, on it alone.
    fn with_a_plain_rim() -> Project {
        let mut p = sample_with_model_shapes();
        let design = p.design.as_mut().unwrap();
        let mut rim = design.regions.iter().find(|r| r.id == 12).unwrap().clone();
        rim.id = 17;
        let f = rim.feature.as_mut().unwrap();
        f.key = "edge@15.00,3.00,-12.00/plain-in".into();
        f.kind = FeatureKind::Edge;
        (f.top, f.floor, f.hole) = (Some(3.0), 3.0, None);
        f.edge = Some(crate::project::EdgeShape { side: Side::Inside, width: 0.0, angle: None, radius: None, along: None });
        design.regions.push(rim);
        step_mut(&mut p, "m-chamfer").region_ids = vec![17];
        p.tools.push(crate::tools::fixtures::fillet_bit());
        p.validate().unwrap();
        p
    }

    fn set_chamfer(p: &mut Project, set: impl FnOnce(&mut f64, &mut Option<String>)) {
        if let Task::Chamfer { width, tool_id, .. } = &mut step_mut(p, "m-chamfer").task {
            set(width, tool_id);
        }
    }

    /// A plain edge is a chamfer's alone: a contour, a pocket and a drilling
    /// refuse it as a shape they do not cut, with a depth typed for it or
    /// without. If this fails, a contour runs round a line on the part's top
    /// as if it were a wall, or a drilling down its middle.
    #[test]
    fn a_plain_edge_is_refused_by_all_but_a_chamfer() {
        let mut p = with_a_plain_rim();
        assert!(cuts(&p, "m-chamfer")[0].nothing_to_cut.is_none());
        for (id, operation) in [("m-contour", "contour"), ("m-pocket", "pocket"), ("m-drill", "drilling")] {
            step_mut(&mut p, id).region_ids = vec![17];
            let said = format!("Shape 17 is a plain edge, which a {operation} with depths from the part does not cut.");
            assert_eq!(refused(&p, id), said, "{id}");
            tie(&mut p, id).depths = [(17, 16.0)].into();
            assert_eq!(refused(&p, id), said, "{id}, with a depth typed");
        }
        // A bevelled edge is still a contour's, and still "an edge" to a pocket.
        step_mut(&mut p, "m-contour").region_ids = vec![15];
        assert!(shape_cuts(&p, step_of(&p, "m-contour")).is_ok());
        step_mut(&mut p, "m-pocket").region_ids = vec![15];
        tie(&mut p, "m-pocket").depths = BTreeMap::new();
        assert_eq!(refused(&p, "m-pocket"), "Shape 15 is an edge, which a pocket with depths from the part does not cut.");
    }

    /// A plain edge in a chamfer is bevelled from its top, on its side, as
    /// wide as the width typed for it or else the step's own, at the angle
    /// of the step's V-bit, 45 degrees where none is chosen: its foot as much
    /// below its top as the width over the tangent of that, which is what is
    /// recorded of it, so that a width changed since it was generated is
    /// said. Whose the width is, is told. If this fails, a plain edge is cut
    /// to another width than its row or its step says, or a width changed
    /// leaves its file marked up to date.
    #[test]
    fn a_plain_edge_is_bevelled_to_its_rows_width_or_else_the_steps() {
        let mut p = with_a_plain_rim();
        let tan30 = 30f64.to_radians().tan();
        let own = cuts(&p, "m-chamfer")[0].clone();
        assert_eq!((own.start, own.side, own.width, own.width_from), (15.0, Some(Side::Inside), Some(1.0), Some(WidthFrom::Step)));
        assert!((own.depth.unwrap() - (15.0 + 1.0 / tan30)).abs() < 1e-9, "{own:?}");
        assert!(!own.through && own.part.is_none() && own.nothing_to_cut.is_none());
        let json = serde_json::to_value(&own).unwrap();
        assert_eq!((json["width"].clone(), json["widthFrom"].clone()), (serde_json::json!(1.0), serde_json::json!("step")));
        // The row's own, to the thousandth.
        tie(&mut p, "m-chamfer").widths = [(17, 0.5004)].into();
        let row = cuts(&p, "m-chamfer")[0].clone();
        assert_eq!((row.width, row.width_from), (Some(0.5), Some(WidthFrom::Row)));
        assert!((row.depth.unwrap() - (15.0 + 0.5 / tan30)).abs() < 1e-9);
        assert_eq!(serde_json::to_value(&row).unwrap()["widthFrom"], "row");
        // A bevelled edge tells none.
        assert!(serde_json::to_value(&cuts(&sample_with_model_shapes(), "m-chamfer")[0]).unwrap().get("widthFrom").is_none());
        // No V-bit chosen yet: at 45 degrees.
        tie(&mut p, "m-chamfer").widths = BTreeMap::new();
        set_chamfer(&mut p, |_, tool| *tool = None);
        assert!((cuts(&p, "m-chamfer")[0].depth.unwrap() - 16.0).abs() < 1e-9);
        // Recorded as any cut with a foot: a width changed since is said.
        set_chamfer(&mut p, |_, tool| *tool = Some("t-vbit".into()));
        let recorded = own.recorded(18.0).unwrap();
        assert_eq!(recorded[0], 15.0);
        tie(&mut p, "m-chamfer").built = [(17, recorded)].into();
        let since = |p: &Project| since_built(p, step_of(p, "m-chamfer"), &cuts(p, "m-chamfer"));
        assert_eq!(since(&p), None);
        set_chamfer(&mut p, |width, _| *width = 0.5);
        assert_eq!(
            since(&p).unwrap(),
            format!("Since it was last generated: shape 17 is cut {} mm deep, was {}.", millimetres(15.0 + 0.5 / tan30), millimetres(15.0 + 1.0 / tan30))
        );
        set_chamfer(&mut p, |width, _| *width = 1.0);
        tie(&mut p, "m-chamfer").widths = [(17, 1.2)].into();
        assert!(since(&p).unwrap().starts_with("Since it was last generated: shape 17 is cut "), "{:?}", since(&p));
    }

    /// The widest a plain edge's bevel may be is as of any bevel, at the
    /// V-bit's angle, 45 degrees where none is chosen: its foot no lower than
    /// the stock's bottom. A width typed past it is refused as one typed for
    /// a bevel; the step's own past it, in words that name the step's width;
    /// the step's of less than a thousandth too, once for the step. If this
    /// fails, a plain edge's bevel runs its bit's tip through the stock's
    /// bottom, or the page lets a width be typed that the build refuses.
    #[test]
    fn a_plain_edges_width_is_held_to_the_stock() {
        let mut p = with_a_plain_rim();
        let tan30 = 30f64.to_radians().tan();
        let most = widest_bevel(18.0, 15.0, 30.0, f64::INFINITY);
        assert!((most - 3.0 * tan30).abs() < 0.001);
        let cut = cuts(&p, "m-chamfer")[0].clone();
        assert_eq!(widest_typed(&p, step_of(&p, "m-chamfer"), &cut), Some(most));
        tie(&mut p, "m-chamfer").widths = [(17, most)].into();
        assert!(shape_cuts(&p, step_of(&p, "m-chamfer")).is_ok());
        tie(&mut p, "m-chamfer").widths = [(17, most + 0.001)].into();
        assert_eq!(
            refused(&p, "m-chamfer"),
            format!("The width typed for shape 17, {} mm, would take its bevel's foot below the stock's bottom: type at most {} mm.", millimetres(most + 0.001), millimetres(most))
        );
        tie(&mut p, "m-chamfer").widths = BTreeMap::new();
        set_chamfer(&mut p, |width, _| *width = 2.0);
        assert_eq!(
            refused(&p, "m-chamfer"),
            format!("The step's width, 2 mm, would take the foot of the bevel on shape 17, a plain edge, below the stock's bottom: type at most {} mm, or a width for that shape alone.", millimetres(most))
        );
        // A width for that shape alone is taken.
        tie(&mut p, "m-chamfer").widths = [(17, 1.0)].into();
        assert!(shape_cuts(&p, step_of(&p, "m-chamfer")).is_ok());
        // At 45 degrees with no V-bit: 3 mm.
        tie(&mut p, "m-chamfer").widths = BTreeMap::new();
        set_chamfer(&mut p, |width, tool| (*width, *tool) = (1.0, None));
        assert_eq!(widest_typed(&p, step_of(&p, "m-chamfer"), &cuts(&p, "m-chamfer")[0]), Some(3.0));
        // A bevelled edge's at its own angle; a rounded one takes none.
        let q = sample_with_model_shapes();
        let bevel = cuts(&q, "m-chamfer")[0].clone();
        assert_eq!(widest_typed(&q, step_of(&q, "m-chamfer"), &bevel), Some(widest_bevel(18.0, bevel.start, 45.0, 75.0)));
        // The step's width of less than a thousandth, said once for two
        // plain edges.
        let design = p.design.as_mut().unwrap();
        let mut other = design.regions.iter().find(|r| r.id == 17).unwrap().clone();
        other.id = 18;
        other.feature.as_mut().unwrap().key.push_str("#2");
        design.regions.push(other);
        step_mut(&mut p, "m-chamfer").region_ids = vec![17, 18];
        set_chamfer(&mut p, |width, _| *width = 0.0004);
        assert_eq!(refused(&p, "m-chamfer"), "The step's width is less than 0.001 mm: type more than 0 mm.");
    }

    /// A corner-rounding bit rounds a plain edge to its own radius: its
    /// width is the bit's, and told so, and a width typed for its row is not
    /// used, and not refused; the most a width may be is not asked. If this
    /// fails, a rounding bit is planned to a bevel's width, or a width typed
    /// for a row keeps the step from being built while the bit is chosen.
    #[test]
    fn a_corner_rounding_bit_rounds_a_plain_edge_to_its_radius() {
        let mut p = with_a_plain_rim();
        set_chamfer(&mut p, |_, tool| *tool = Some("t-fillet".into()));
        tie(&mut p, "m-chamfer").widths = [(17, 0.5)].into();
        let cut = cuts(&p, "m-chamfer")[0].clone();
        assert_eq!((cut.width, cut.width_from, cut.depth), (Some(3.0), Some(WidthFrom::Bit), Some(18.0)));
        assert_eq!(serde_json::to_value(&cut).unwrap()["widthFrom"], "bit");
        assert_eq!(widest_typed(&p, step_of(&p, "m-chamfer"), &cut), None);
        assert_eq!(plain_cut(&p, step_of(&p, "m-chamfer")), PlainCut::Round(3.0));
        // Not even a width rounded to nothing is refused while the bit is
        // chosen: it is not used.
        tie(&mut p, "m-chamfer").widths = [(17, 0.0004)].into();
        assert!(shape_cuts(&p, step_of(&p, "m-chamfer")).is_ok());
    }

    /// A corner-rounding bit whose radius would take the rounding's foot
    /// below the stock's bottom is refused for the shape, with the step's
    /// other numbers, in words that name the bit, as no width typed would
    /// mend it; its foot at the bottom, to the thousandth, is not. If this
    /// fails, the step's numbers say a foot below the stock and only its
    /// build refuses it.
    #[test]
    fn a_corner_rounding_bit_too_large_for_a_plain_edge_is_refused() {
        let mut p = with_a_plain_rim();
        set_chamfer(&mut p, |_, tool| *tool = Some("t-fillet".into()));
        // 3 mm up: its foot, 3 mm below it, on the bottom.
        assert_eq!(cuts(&p, "m-chamfer")[0].depth, Some(18.0));
        let f = feature_mut(&mut p, 17);
        (f.top, f.floor) = (Some(2.5), 2.5);
        p.validate().unwrap();
        assert_eq!(
            refused(&p, "m-chamfer"),
            "The bit's corner radius, 3 mm, would take the foot of the rounding on shape 17, a plain edge, below the stock's bottom, 2.5 mm below the edge: choose a bit of a smaller radius."
        );
        // A width typed changes nothing of it.
        tie(&mut p, "m-chamfer").widths = [(17, 0.5)].into();
        assert!(refused(&p, "m-chamfer").starts_with("The bit's corner radius, 3 mm,"));
        // Within a thousandth of the bottom is on it.
        let f = feature_mut(&mut p, 17);
        (f.top, f.floor) = (Some(2.9996), 2.9996);
        p.validate().unwrap();
        assert!(shape_cuts(&p, step_of(&p, "m-chamfer")).is_ok());
        // A V-bit there is held by its width, as before.
        set_chamfer(&mut p, |_, tool| *tool = Some("t-vbit".into()));
        tie(&mut p, "m-chamfer").widths = BTreeMap::new();
        assert!(shape_cuts(&p, step_of(&p, "m-chamfer")).is_ok());
    }

    /// A plain edge at the stock's bottom, or past it, has nothing below it
    /// to bevel or round: it has nothing to cut, said so, and takes no width,
    /// whatever bit, and whatever width the step or its row has. One too near
    /// the bottom for a bevel a thousandth wide at the V-bit's angle is
    /// refused in words that say so, not as one to type at most 0 mm for.
    /// If this fails, the step is refused with "type at most 0 mm", which no
    /// number typed mends.
    #[test]
    fn a_plain_edge_at_the_stocks_bottom_has_nothing_to_cut() {
        let mut p = with_a_plain_rim();
        let at = |p: &mut Project, height: f64| {
            let f = feature_mut(p, 17);
            (f.top, f.floor) = (Some(height), height);
            p.validate().unwrap();
        };
        let said = "Shape 17 has nothing to cut: it is a plain edge at the stock's bottom.";
        for height in [0.0, 0.0004] {
            at(&mut p, height);
            for (tool, width) in [("t-vbit", None), ("t-vbit", Some(1.0)), ("t-fillet", None)] {
                set_chamfer(&mut p, |_, t| *t = Some(tool.into()));
                tie(&mut p, "m-chamfer").widths = width.map(|w| (17, w)).into_iter().collect();
                let cut = cuts(&p, "m-chamfer")[0].clone();
                assert_eq!(cut.nothing_to_cut.as_deref(), Some(said), "{height} {tool} {width:?}");
                assert_eq!(widest_typed(&p, step_of(&p, "m-chamfer"), &cut), None);
                let step = step_of(&p, "m-chamfer");
                assert_eq!(crate::asked::plain_said(&p, step), None);
                assert!(crate::asked::bevels_of(&p, step).is_empty());
            }
        }
        // Just above it, too near for any bevel at 30 degrees off upright.
        at(&mut p, 0.0016);
        set_chamfer(&mut p, |_, t| *t = Some("t-vbit".into()));
        tie(&mut p, "m-chamfer").widths = BTreeMap::new();
        assert_eq!(
            refused(&p, "m-chamfer"),
            "Shape 17, a plain edge, is 0.002 mm above the stock's bottom: too near it for a bevel 0.001 mm wide at the bit's angle."
        );
        // High enough for a thousandth: the width is held as any is.
        at(&mut p, 0.002);
        assert!(refused(&p, "m-chamfer").ends_with("type at most 0.001 mm, or a width for that shape alone."));
    }

    /// A bevel the model has since taken off, its shape matched to the plain
    /// edge left on its rim: a chamfer holding it bevels it to the width
    /// typed for its row, or else the step's, at its V-bit's angle; what it
    /// cut when last generated, as the part's bevel, is told as changed; and
    /// it is said as a plain edge, not as a bevel typed wider or narrower.
    /// If this fails, a chamfer whose edge the model made sharp loses it, or
    /// keeps cutting it as the bevel the model no longer has.
    #[test]
    fn a_bevel_the_model_made_sharp_is_cut_as_a_plain_edge() {
        let mut p = sample_with_model_shapes();
        let was = cuts(&p, "m-chamfer")[0].clone();
        assert_eq!((was.start, was.depth), (12.0, Some(13.0)));
        tie(&mut p, "m-chamfer").built = [(15, was.recorded(18.0).unwrap())].into();
        tie(&mut p, "m-chamfer").widths = [(15, 1.25)].into();
        let f = feature_mut(&mut p, 15);
        f.floor = 6.0;
        f.edge = Some(crate::project::EdgeShape { side: Side::Outside, width: 0.0, angle: None, radius: None, along: None });
        f.key = "edge@20.00,6.00,-10.00/plain-out".into();
        p.validate().unwrap();
        let tan30 = 30f64.to_radians().tan();
        let now = cuts(&p, "m-chamfer")[0].clone();
        assert_eq!((now.start, now.width, now.width_from), (12.0, Some(1.25), Some(WidthFrom::Row)));
        assert!((now.depth.unwrap() - (12.0 + 1.25 / tan30)).abs() < 1e-9);
        assert_eq!(
            since_built(&p, step_of(&p, "m-chamfer"), &cuts(&p, "m-chamfer")).unwrap(),
            format!("Since it was last generated: shape 15 is cut {} mm deep, was 13.", millimetres(12.0 + 1.25 / tan30))
        );
        let step = step_of(&p, "m-chamfer");
        assert_eq!(crate::asked::wider_said(&p, step), None);
        assert_eq!(crate::asked::narrower_said(&p, step), None);
        assert_eq!(
            crate::asked::plain_said(&p, step).unwrap(),
            "Shape 15 is a plain edge of the part, bevelled 1.25 mm wide as typed: the check against the part takes that as asked for."
        );
        assert_eq!(crate::asked::bevels_of(&p, step).iter().map(|b| (b.shape, b.width, b.angle, b.top)).collect::<Vec<_>>(), [(15, 1.25, 30.0, 12.0)]);
        // No width typed: the step's own.
        tie(&mut p, "m-chamfer").widths = BTreeMap::new();
        assert_eq!((cuts(&p, "m-chamfer")[0].width, cuts(&p, "m-chamfer")[0].width_from), (Some(1.0), Some(WidthFrom::Step)));
    }

    /// A pocket that clears down to the part, on a part's outline: from
    /// where it starts to its deepest level, as the stand-in has it until
    /// the levels are worked out: the deepest typed where the part goes
    /// deeper, else the lowest flat area's floor, and never nearer the
    /// part's own bottom than the step's tabs are thick.
    #[test]
    fn a_pocket_down_to_the_part_is_cut_from_its_start_to_its_deepest() {
        use crate::project::tests::sample_with_to_model;
        use crate::project::ToModel;
        fn to(p: &mut Project) -> &mut ToModel {
            tie(p, "m-to-model").to_model.as_mut().unwrap()
        }
        let row = |start: f64, depth: f64| ShapeCut {
            shape: 13,
            start,
            depth: Some(depth),
            through: false,
            side: Some(Side::Inside),
            width: None,
            nothing_to_cut: None,
            part: None,
            width_from: None,
            levels: Vec::new(),
        };
        // The stock is 18 thick; the part's flat areas have their floors at
        // 6 and 3, 12 and 15 down; it stands on the bottom.
        let mut p = sample_with_to_model();
        let tabs = crate::project::Setup::of(&p, step_of(&p, "m-to-model")).tab_thickness;
        assert!(tabs < 3.0);
        assert_eq!(cuts(&p, "m-to-model"), [row(2.0, 12.0)]);
        // As deep as the part's lowest flat area less the material left on
        // it, with none typed or one typed deeper.
        to(&mut p).deepest = None;
        assert_eq!(cuts(&p, "m-to-model"), [row(2.0, 14.7)]);
        to(&mut p).deepest = Some(40.0);
        assert_eq!(cuts(&p, "m-to-model"), [row(2.0, 14.7)]);
        // From the surface, with `{}`.
        *to(&mut p) = ToModel::default();
        assert_eq!(cuts(&p, "m-to-model"), [row(0.0, 15.0)]);
        // Its leave, levels and depths are kept, and not used or refused.
        tie(&mut p, "m-to-model").leave = 0.5;
        tie(&mut p, "m-to-model").levels = [(13, vec!["area@15.00,0.00,-7.00".into()])].into();
        tie(&mut p, "m-to-model").depths = [(13, 9.0)].into();
        p.validate().unwrap();
        assert_eq!(cuts(&p, "m-to-model"), [row(0.0, 15.0)]);
        assert_eq!(leave_not_applied(&p, step_of(&p, "m-to-model"), &cuts(&p, "m-to-model")), None);
        // Nor does its leave raise where another step's shapes start.
        let others = cuts(&p, "m-pocket");
        tie(&mut p, "m-to-model").leave = 10.0;
        assert_eq!(cuts(&p, "m-pocket"), others);

        // A part with no flat area: down to the tabs above its own bottom,
        // less the material left on the part, never through; lifted, above
        // its own bottom too.
        let mut bare = sample_with_to_model();
        feature_mut(&mut bare, 13).areas.clear();
        assert_eq!(cuts(&bare, "m-to-model"), [row(2.0, 12.0)]);
        to(&mut bare).deepest = None;
        assert_eq!(cuts(&bare, "m-to-model"), [row(2.0, 18.0 - tabs - 0.3)]);
        step_mut(&mut bare, "m-to-model").region_ids = vec![20];
        assert_eq!(cuts(&bare, "m-to-model"), [ShapeCut { shape: 20, ..row(2.0, 18.0 - 1.5 - tabs - 0.3) }]);

        // Starting at or below its deepest: nothing to cut, said.
        let mut deep = sample_with_to_model();
        *to(&mut deep) = ToModel { start: 15.0, ..ToModel::default() };
        let cut = cuts(&deep, "m-to-model").remove(0);
        assert_eq!(
            cut.nothing_to_cut.as_deref(),
            Some("Shape 13, the part's outline, has nothing to cut down to the part: it starts at 15 mm, and the part is cleared to 15 mm at the deepest.")
        );
        assert_eq!(cut.recorded(18.0), None);

        // On any shape but a part's outline, refused in words.
        let mut area = sample_with_to_model();
        step_mut(&mut area, "m-to-model").region_ids = vec![13, 12];
        assert_eq!(
            refused(&area, "m-to-model"),
            "Shape 12 is neither a part's outline nor a sloped or curved face of a part: a pocket clears down to the part only on those."
        );
        // A bevel along part of the part's rim (18) is no outline either.
        let mut partial = sample_with_to_model();
        let edge = crate::project::tests::sample_with_partial_edges().design.unwrap().regions.into_iter().find(|r| r.id == 18).unwrap();
        assert!(edge.feature.as_ref().unwrap().edge.unwrap().along.is_some());
        partial.design.as_mut().unwrap().regions.push(edge);
        step_mut(&mut partial, "m-to-model").region_ids = vec![13, 18];
        assert_eq!(
            refused(&partial, "m-to-model"),
            "Shape 18 is neither a part's outline nor a sloped or curved face of a part: a pocket clears down to the part only on those."
        );
        // A width is a chamfer's still.
        let mut wide = sample_with_to_model();
        tie(&mut wide, "m-to-model").widths = [(13, 1.0)].into();
        assert!(refused(&wide, "m-to-model").contains("only a chamfer takes one"));
    }

    /// A pocket down to the part held to a sloped or curved face of a part
    /// (21, of the second part, lifted 1.5, from 3 to 7.5 high): from its
    /// start to the face's lowest point less the allowance, never nearer the
    /// part's own bottom than the tabs, nor deeper than is typed; with
    /// nothing to cut said; recorded as any shape is. If this fails, the row
    /// of such a pocket says another depth than the build cuts to, or a
    /// change of the face is not said.
    #[test]
    fn a_pocket_down_to_the_part_held_to_a_sloped_face_is_cut_to_its_lowest_point() {
        use crate::project::tests::sample_with_to_model;
        use crate::project::ToModel;
        let mut p = sample_with_to_model();
        assert_eq!(feature_mut(&mut p, 21).kind, FeatureKind::Surface);
        step_mut(&mut p, "m-to-model").region_ids = vec![21];
        let row = |start: f64, depth: f64| ShapeCut {
            shape: 21,
            start,
            depth: Some(depth),
            through: false,
            side: Some(Side::Inside),
            width: None,
            nothing_to_cut: None,
            part: None,
            width_from: None,
            levels: Vec::new(),
        };
        let to = |p: &mut Project, to_model: ToModel| tie(p, "m-to-model").to_model = Some(to_model);
        // The stock is 18 thick: the face's lowest point is 15 down. The
        // sample's allowance is 0.3, its start 2, its deepest 12.
        assert_eq!(cuts(&p, "m-to-model"), [row(2.0, 12.0)]);
        to(&mut p, ToModel { allowance: 0.3, start: 2.0, deepest: None });
        assert_eq!(cuts(&p, "m-to-model"), [row(2.0, 14.7)]);
        to(&mut p, ToModel::default());
        assert_eq!(cuts(&p, "m-to-model"), [row(0.0, 15.0)]);
        // Its face run down to near the part's bottom (1.5): never nearer it
        // than the tabs are thick.
        let tabs = crate::project::Setup::of(&p, step_of(&p, "m-to-model")).tab_thickness;
        feature_mut(&mut p, 21).floor = 1.5;
        assert_eq!(cuts(&p, "m-to-model"), [row(0.0, 18.0 - 1.5 - tabs)]);
        feature_mut(&mut p, 21).floor = 3.0;
        // Recorded as any shape is, and a change said by its number.
        assert_eq!(cuts(&p, "m-to-model")[0].recorded(18.0), Some([0.0, 15.0]));
        tie(&mut p, "m-to-model").built = [(21, [0.0, 14.0])].into();
        assert_eq!(
            since_built(&p, step_of(&p, "m-to-model"), &cuts(&p, "m-to-model")).unwrap(),
            "Since it was last generated: shape 21 is cut 15 mm deep, was 14."
        );
        // With the part's outline, each its own row.
        step_mut(&mut p, "m-to-model").region_ids = vec![20, 21];
        let both = cuts(&p, "m-to-model");
        assert_eq!(both.len(), 2);
        assert_eq!(both[1], row(0.0, 15.0));
        // Its leave is kept and not used, and not said to be.
        tie(&mut p, "m-to-model").leave = 0.5;
        assert_eq!(leave_not_applied(&p, step_of(&p, "m-to-model"), &cuts(&p, "m-to-model")), None);
        // Starting at or below its lowest point: nothing to cut, said.
        step_mut(&mut p, "m-to-model").region_ids = vec![21];
        to(&mut p, ToModel { start: 16.0, ..ToModel::default() });
        let cut = cuts(&p, "m-to-model").remove(0);
        assert_eq!(
            cut.nothing_to_cut.as_deref(),
            Some("Shape 21, a sloped or curved face, has nothing to cut down to the part: it starts at 16 mm, and the face ends at 15 mm.")
        );
        assert_eq!(cut.recorded(18.0), None);
        // Leaving more on the part than lies between the start and the
        // face's lowest point: said so, and not that the face ends at 0.
        to(&mut p, ToModel { allowance: 16.0, ..ToModel::default() });
        assert_eq!(
            cuts(&p, "m-to-model")[0].nothing_to_cut.as_deref(),
            Some("Shape 21, a sloped or curved face, has nothing to cut down to the part: its lowest point is 15 mm down, and leaving 16 mm on the part leaves nothing of it to cut below 0 mm, where it starts.")
        );
        // Held above its start by the deepest typed: said so.
        to(&mut p, ToModel { start: 3.0, deepest: Some(2.0), ..ToModel::default() });
        assert_eq!(
            cuts(&p, "m-to-model")[0].nothing_to_cut.as_deref(),
            Some("Shape 21, a sloped or curved face, has nothing to cut down to the part: it starts at 3 mm, and the part is cleared to 2 mm at the deepest.")
        );
        // Not in the part's new file: refused as any shape lost is.
        to(&mut p, ToModel::default());
        feature_mut(&mut p, 21).lost = true;
        assert!(refused(&p, "m-to-model").contains("not on the part as it now is (shape 21)"), "{}", refused(&p, "m-to-model"));
    }

    /// A bevel's width typed for a sloped or curved face in a pocket down
    /// to the part is refused, as one typed for the part's outline is: only
    /// a chamfer takes one. If this fails, a width is kept that does
    /// nothing, and the row shows it as asked.
    #[test]
    fn a_width_typed_for_a_sloped_face_is_refused() {
        use crate::project::tests::sample_with_to_model;
        let mut p = sample_with_to_model();
        step_mut(&mut p, "m-to-model").region_ids = vec![21];
        tie(&mut p, "m-to-model").widths = [(21, 1.5)].into();
        assert_eq!(
            refused(&p, "m-to-model"),
            "A bevel's width is typed for shape 21, and only a chamfer takes one: take the width typed out."
        );
        step_mut(&mut p, "m-to-model").region_ids = vec![20];
        tie(&mut p, "m-to-model").widths = [(20, 1.5)].into();
        assert_eq!(
            refused(&p, "m-to-model"),
            "A bevel's width is typed for shape 20, and only a chamfer takes one: take the width typed out."
        );
    }

    /// A pocket down to the part held to a sloped or curved face clears a
    /// strip beside and over it, and holds no floor of its part for the
    /// steps after it: one on the part's outline does. If this fails, a step
    /// after it starts below wood that is still there.
    #[test]
    fn a_pocket_held_to_a_sloped_face_holds_no_floor_for_the_steps_after_it() {
        use crate::project::tests::sample_with_to_model;
        use crate::project::{FlatArea, ToModel};
        let mut p = sample_with_to_model();
        // The second part's outline keeps a floor at 3 high round the face.
        feature_mut(&mut p, 20).areas = vec![FlatArea {
            key: "area@10.00,15.00,1.50".into(),
            outer: crate::geom::fixtures::rect(52.0, 6.0, 68.0, 42.0),
            holes: Vec::new(),
            top: None,
            floor: 3.0,
            open: false,
        }];
        tie(&mut p, "m-to-model").to_model = Some(ToModel::default());
        let at = |p: &Project| step_of(p, "m-to-model").clone();
        step_mut(&mut p, "m-to-model").region_ids = vec![21];
        assert!(!holds_the_floor(&p, &at(&p), 2, 3.0, None));
        let lies = Region::new(crate::geom::fixtures::rect(56.0, 11.0, 64.0, 19.0));
        assert!(!holds_the_floor(&p, &at(&p), 2, 3.0, Some(&lies)));
        // On the outline, it does.
        step_mut(&mut p, "m-to-model").region_ids = vec![20];
        assert!(holds_the_floor(&p, &at(&p), 2, 3.0, Some(&lies)));
        step_mut(&mut p, "m-to-model").region_ids = vec![20, 21];
        assert!(holds_the_floor(&p, &at(&p), 2, 3.0, Some(&lies)));
        // A pocket on the flat levels that holds the face is refused, and
        // holds no floor at the face's lowest point either.
        let mut flat = p.clone();
        tie(&mut flat, "m-to-model").to_model = None;
        step_mut(&mut flat, "m-to-model").region_ids = vec![21];
        assert!(!holds_the_floor(&flat, &at(&flat), 2, 3.0, Some(&lies)));
        // So no step after it starts on that floor for it.
        let mut after = p.clone();
        step_mut(&mut after, "m-to-model").region_ids = vec![21];
        let later = Step { id: "later".into(), ..at(&after) };
        assert!(!material_above_gone(&after, &later, 2, 3.0, &lies));
        after.steps.push(later.clone());
        assert!(!material_above_gone(&after, &later, 2, 3.0, &lies));
        step_mut(&mut after, "m-to-model").region_ids = vec![20];
        assert!(material_above_gone(&after, &later, 2, 3.0, &lies));
    }
}
