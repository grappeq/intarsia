//! The two kinds of step that turn the bar in their cuts (8b of
//! `docs/design/turning-plan.md`): what the project file holds of a lathe
//! profile ([`Lathe`]) and of parting off ([`PartOff`]), and what refuses a
//! step for one of them.
//!
//! - **What a file may not hold** is refused as it is read: a number that is
//!   none or out of its range ([`Lathe::validate`], [`PartOff::validate`]).
//! - **What can be said without the part's triangles** is asked where every
//!   step of a bar is ([`crate::axis::refusal`]): [`refusal`], which also says
//!   it of a step that cuts a part after its parting off, or any of a bar cut
//!   right through. What else a step above leaves of what drives the bar is asked
//!   of the step's file ([`super::driven`]).
//! - **The rest** is asked where the step is built ([`build`]), with the part's
//!   triangles at hand, and those of the parts that the steps above it turn
//!   ([`crate::parts::wanted_by`]).
//!
//! Their moves are made in [`lathe`] and [`part_off`], those of the third, along picked grooves, in
//! [`grooves`]. Their part is asked for as the bar first lies, at whatever angle the
//! step begins: turned all the way round, the angle is of no account.

use serde::{Deserialize, Serialize};

use super::counts::may_be_cut;
use super::{checked_tool, grooves, lathe, num, part_off, Built, Part};
use crate::lathe::faces::Faces;
use crate::lathe::Outline;
use crate::model::Triangle;
use crate::parts::Parts;
use crate::project::{PlacedModel, Project, Side, Step, Task};
use crate::tools::{Tool, ToolKind};

/// A part's outline turned with flat end mills, roughed and finished.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Lathe {
    /// The placed part's id among the drawing's models.
    pub model: u32,
    /// Where the stretch begins and ends, mm from the part's low end, the one
    /// towards the chuck. None for the part's own end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<f64>,
    /// Flat end mills, in the order they are used. Each cuts only what those
    /// before it left.
    #[serde(default)]
    pub clearing_tool_ids: Vec<String>,
    /// Left for the finish, on radii and on shoulders, mm.
    #[serde(default = "default_allowance")]
    pub allowance: f64,
    /// The most the finish leaves standing on a cone or a dome, mm.
    #[serde(default = "default_ridge")]
    pub ridge: f64,
    /// How thick the bar is left at the part's far end where something holds
    /// it there, mm across.
    #[serde(default = "default_neck")]
    pub neck: f64,
    /// The faces it cuts, the bar turned only as far as they need; missing for all round.
    /// With them `from`, `to` and `neck` are kept and not used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub faces: Option<Faces>,
}

/// The slot at one of a part's ends that cuts it off the bar there.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PartOff {
    /// The placed part's id among the drawing's models.
    pub model: u32,
    /// A flat end mill.
    #[serde(default)]
    pub tool_id: Option<String>,
    /// How thick the bar is left at the part's end face, mm across. 0 is right
    /// through, and below 0, at the far end alone, right through with the tip as many
    /// mm past the axis. Asked by [`PartOff::goes_through`] and the two beside it.
    #[serde(default = "default_neck")]
    pub neck: f64,
    /// At which of the part's ends. A file that names none means the chuck's.
    #[serde(default, skip_serializing_if = "End::is_the_chucks")]
    pub end: End,
}

/// An end of a part in the bar.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum End {
    /// The low one, towards the chuck that turns the bar.
    #[default]
    Chuck,
    /// The one towards the bar's far end.
    Far,
}

impl End {
    pub(crate) fn is_the_chucks(&self) -> bool {
        *self == End::Chuck
    }

    /// In words: "low" or "far".
    pub(super) fn said(self) -> &'static str {
        match self {
            End::Chuck => "low",
            End::Far => "far",
        }
    }
}

fn default_allowance() -> f64 {
    0.2
}

fn default_ridge() -> f64 {
    0.02
}

fn default_neck() -> f64 {
    2.0
}

/// The least and the most a neck may be, mm across.
const NECK: [f64; 2] = [0.5, 50.0];
/// The furthest a cut right through at a far end goes past the axis, mm.
const PAST_THE_AXIS: f64 = 1.0;

fn within(value: f64, [low, high]: [f64; 2]) -> bool {
    value.is_finite() && (low..=high).contains(&value)
}

impl Lathe {
    /// Of the part `model`, from end to end, with no mill chosen.
    pub fn new(model: u32) -> Lathe {
        Lathe { model, from: None, to: None, clearing_tool_ids: Vec::new(), allowance: default_allowance(), ridge: default_ridge(), neck: default_neck(), faces: None }
    }

    /// Its numbers alone. A stretch that ends before it begins or goes past the
    /// part is refused where the step is ([`refusal`]): a project being changed
    /// passes through it, and has to be kept all the same.
    pub(crate) fn validate(&self) -> Result<(), String> {
        let places = [self.from, self.to].into_iter().flatten();
        if !places.into_iter().all(|at| within(at, [0.0, PlacedModel::MOST_LENGTH])) {
            return Err("where a lathe profile begins and ends must be from 0 to 100000 mm from the part's low end".into());
        }
        if !within(self.allowance, [0.0, 2.0]) {
            return Err("what a lathe profile leaves for the finish must be from 0 to 2 mm".into());
        }
        if !within(self.ridge, [0.005, 0.5]) {
            return Err("the ridge a lathe profile leaves on slopes must be from 0.005 to 0.5 mm".into());
        }
        if !within(self.neck, NECK) {
            return Err("the neck a lathe profile leaves at a held end must be from 0.5 to 50 mm".into());
        }
        self.faces.as_ref().map_or(Ok(()), Faces::validate)
    }
}

impl PartOff {
    /// Of the part `model` at its end by the chuck, with no mill chosen.
    pub fn new(model: u32) -> PartOff {
        PartOff { model, tool_id: None, neck: default_neck(), end: End::Chuck }
    }

    /// Its numbers alone, as [`Lathe::validate`].
    pub(crate) fn validate(&self) -> Result<(), String> {
        match self.end {
            End::Chuck if self.neck != 0.0 && !within(self.neck, NECK) => Err("the neck left by parting off must be 0, or from 0.5 to 50 mm. Below 0 it may be at the part's far end alone".into()),
            End::Far if !within(self.neck, [-PAST_THE_AXIS, 0.0]) && !within(self.neck, NECK) => Err("the neck left by parting off at the far end must be from -1 to 0, or from 0.5 to 50 mm".into()),
            _ => Ok(()),
        }
    }

    /// Whether it cuts the bar in two, and leaves no neck.
    pub(crate) fn goes_through(&self) -> bool {
        self.neck <= 0.0
    }

    /// How thick the neck is that it leaves, mm across: 0 for right through.
    pub(crate) fn thick(&self) -> f64 {
        if self.goes_through() { 0.0 } else { self.neck }
    }

    /// How far past the axis its tip is to go, mm.
    pub(crate) fn past_the_axis(&self) -> f64 {
        if self.neck < 0.0 { -self.neck } else { 0.0 }
    }
}

impl Task {
    /// Whether the step turns the bar in its cuts. A list that holds one not
    /// suppressed is laid from the axis ([`crate::turn::laid_from_the_axis`]).
    pub fn cuts_while_turning(&self) -> bool {
        self.turned_part().is_some()
    }

    /// The part a step that turns the bar in its cuts is of, by its id.
    pub fn turned_part(&self) -> Option<u32> {
        match self {
            Task::Lathe(lathe) => Some(lathe.model),
            Task::PartOff(part_off) => Some(part_off.model),
            Task::Grooves(grooves) => Some(grooves.model),
            _ => None,
        }
    }

    /// The lathe profile that turns a part all round. None of one on picked faces, which
    /// leaves no neck, no stem and no end of the bar: what is asked of those is asked here,
    /// and never of every profile.
    pub(crate) fn all_round(&self) -> Option<&Lathe> {
        match self {
            Task::Lathe(lathe) if lathe.faces.is_none() => Some(lathe),
            _ => None,
        }
    }

    /// The faces of a lathe profile that cuts picked faces alone.
    pub(crate) fn picked_faces(&self) -> Option<&Faces> {
        match self {
            Task::Lathe(lathe) => lathe.faces.as_ref(),
            _ => None,
        }
    }
}

impl Project {
    /// The parts of the steps above step `index` that turn the bar in their cuts, those
    /// suppressed left out: by id, each once, in the order of the list.
    pub(crate) fn turned_above(&self, index: usize) -> Vec<u32> {
        let mut ids: Vec<u32> = Vec::new();
        for id in self.steps[..index].iter().filter(|step| !self.is_suppressed(step)).filter_map(|step| step.task.turned_part()) {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        ids
    }
}

/// What refuses either kind of step with the stock on the bed.
pub const NEEDS_THE_AXIS: &str = "This step turns the bar as it cuts, and the stock is held on the bed: hold it on the 4th axis.";
/// What refuses either kind whose part is not in the drawing.
pub const NO_PART: &str = "The part of this step is not in the drawing: choose one that is.";

/// How far two places along the bar may be apart and still be one, mm: more
/// than a part's size is rounded by, and as far as a part handed over may lie
/// from its place.
pub(super) const SAME_PLACE: f64 = 0.01;

/// What keeps step `index` of a bar on the axis from being cut that can be said
/// without the part's triangles, in words, one after the other: of a lathe
/// profile and of parting off what each needs, and of any step that it cuts a
/// part after its parting off, or a bar cut right through. None for every other
/// step.
pub(crate) fn refusal(project: &Project, index: usize) -> Option<String> {
    let step = project.steps.get(index).filter(|step| step.task.cuts())?;
    let mut all: Vec<String> = parted_off(project, index).into_iter().collect();
    if let Some(id) = step.task.turned_part() {
        let Some(placed) = part_of(project, id) else { return Some(NO_PART.to_string()) };
        // Turned off the square, the box round its box is not where the part
        // ends: that is asked with its triangles alone.
        let [x0, _, x1, _] = placed.bounds();
        let ends = square(placed).then_some([x0, x1]);
        all.extend(match &step.task {
            Task::Lathe(task) => lathe::refusals(project, task, ends),
            Task::PartOff(task) => part_off::refusals(project, task, ends),
            Task::Grooves(task) => grooves::refusals(project, task),
            _ => Vec::new(),
        });
    }
    (!all.is_empty()).then(|| all.join(" "))
}

/// What the file of a step hangs on besides its own step: every step above it that
/// turns the bar in its cuts, by what it leaves to drive the bar ([`super::driven`]),
/// how far the bar then sticks out, and the stem that a parting off finishes and holds
/// its neck against: all of that step, for its rows and its material say whether it gives
/// a file ([`lathe::standing`]). Of a lathe profile also at which ends its part is parted off below.
pub(crate) fn key(project: &Project, index: usize) -> String {
    let step = &project.steps[index];
    if !step.task.cuts() {
        return String::new();
    }
    let above = project.steps[..index].iter().filter(|above| !project.is_suppressed(above) && above.task.cuts_while_turning());
    let after: String = above.map(|above| format!("|after {}", serde_json::to_string(above).unwrap_or_default())).collect();
    let below = |end: End| step.task.all_round().is_some_and(|task| parted_below(project, index, task.model, end, &[]));
    after + if below(End::Chuck) { "|parted off below" } else { "" } + if below(End::Far) { "|parted off at the far end below" } else { "" }
}

/// Whether a step below step `index` parts off the part `model` at its `end`, as far as that is
/// known of a step below ([`super::counts`]): those the list found not to count as cut are
/// `not_run`.
pub(super) fn parted_below(project: &Project, index: usize, model: u32, end: End, not_run: &[usize]) -> bool {
    (index + 1..project.steps.len()).any(|at| matches!(&project.steps[at].task, Task::PartOff(off) if off.model == model && off.end == end) && may_be_cut(project, at, not_run))
}

/// Builds a step of either kind: every reason it is not cut. `parts` holds the
/// parts as the bar first lies, and `not_run` the steps above, and a parting off below, that
/// the list found not to count as cut.
pub(super) fn build(project: &Project, index: usize, part: Part, parts: &Parts, not_run: &[usize]) -> Result<Built, Vec<String>> {
    if part == Part::Plug {
        return Err(vec!["Only an inlay has a second part. This operation has one file.".to_string()]);
    }
    let task = &project.steps[index].task;
    let placed = task.turned_part().and_then(|id| part_of(project, id)).ok_or_else(|| vec![NO_PART.to_string()])?;
    let model = parts.of(placed).ok_or_else(|| vec![parts.why_not(placed)])?;
    let part = OnTheAxis::of(project, model.triangles()).ok_or_else(|| vec![parts.why_not(placed)])?;
    match task {
        Task::Lathe(task) => lathe::built(project, index, task, placed, &part, parts, not_run),
        Task::PartOff(task) => part_off::built(project, index, task, placed, &part, parts, not_run),
        Task::Grooves(task) => grooves::built(project, index, task, placed, &part, parts),
        _ => Err(vec!["Internal error: this step does not turn the bar.".to_string()]),
    }
}

/// Whether a part is turned in its place by whole quarters, so that the box round its box
/// ends where the part does.
pub(super) fn square(placed: &PlacedModel) -> bool {
    let quarters = placed.turn / 90.0;
    (quarters - quarters.round()).abs() < 1e-9
}

pub(super) fn part_of(project: &Project, id: u32) -> Option<&PlacedModel> {
    project.design.as_ref()?.models.iter().find(|placed| placed.id == id)
}

/// A part as the bar's axis sees it.
pub(super) struct OnTheAxis {
    /// X from the bar's low end, Y and Z from its axis.
    pub(super) triangles: Vec<Triangle>,
    pub(super) outline: Outline,
    /// Where the part itself begins and ends along the bar.
    pub(super) ends: [f64; 2],
}

impl OnTheAxis {
    /// Of `triangles` as the part is set in the stock, which lies as it first
    /// does. None of a part that is nowhere.
    pub(super) fn of(project: &Project, triangles: &[Triangle]) -> Option<OnTheAxis> {
        let triangles = OnTheAxis::about(project, triangles);
        let outline = Outline::of(&triangles);
        let ends = outline.ends()?.into();
        Some(OnTheAxis { triangles, outline, ends })
    }

    /// `triangles` as they are set in the stock, which lies as it first does, counted from the
    /// bar's axis.
    pub(super) fn about(project: &Project, triangles: &[Triangle]) -> Vec<Triangle> {
        let [_, deep, thick] = crate::views::size_of(project);
        triangles.iter().map(|t| t.map(|[x, y, z]| [x, y - deep / 2.0, z - thick / 2.0])).collect()
    }
}

/// The flat end mills `ids` name, or why there is none, in words.
pub(super) fn flat_mills<'a>(project: &'a Project, task: &Task, ids: &[String]) -> Result<Vec<&'a Tool>, Vec<String>> {
    let mut errors = Vec::new();
    let mut mill = |id: Option<&str>| checked_tool(project, task, id, ToolKind::FlatEnd, "a flat end mill", &mut errors);
    let mills: Vec<&Tool> = if ids.is_empty() { mill(None).into_iter().collect() } else { ids.iter().filter_map(|id| mill(Some(id))).collect() };
    if errors.is_empty() { Ok(mills) } else { Err(errors) }
}

/// Of step `index`, where it cuts a part that a step above it parted off by the chuck, or
/// any of a bar that one cut right through there: the piece past the slot is loose then, and
/// nothing is to be cut beside it. In words.
///
/// Parted off at its far end a part is still driven by the chuck, and is cut on. It is not
/// parted off there again. What else is cut there is asked of the moves ([`super::driven`]).
fn parted_off(project: &Project, index: usize) -> Option<String> {
    let step = &project.steps[index];
    project.steps[..index].iter().filter(|above| !project.is_suppressed(above)).find_map(|above| {
        let Task::PartOff(off) = &above.task else { return None };
        let placed = part_of(project, off.model)?;
        if off.end == End::Far {
            let again = matches!(&step.task, Task::PartOff(own) if own.model == off.model && own.end == End::Far);
            return again.then(|| format!("\"{}\" is parted off at its far end already, by \"{}\" above.", placed.name, above.name));
        }
        if !cuts_part(project, step, placed) {
            return off.goes_through().then(|| format!("\"{}\" above cuts the bar in two, and nothing is cut after that: move this step above it.", above.name));
        }
        Some(if matches!(&step.task, Task::PartOff(own) if own.end == End::Chuck) {
            format!("\"{}\" is parted off already, by \"{}\" above.", placed.name, above.name)
        } else {
            format!("\"{}\" is parted off by \"{}\" above, and nothing of it is cut after that: move this step above it.", placed.name, above.name)
        })
    })
}

/// Whether `step` cuts the part `placed`: it is of that part or holds a shape of
/// it, or what it cuts of drawn shapes, or of all the bar, lies over a place
/// along the bar where the part is.
fn cuts_part(project: &Project, step: &Step, placed: &PlacedModel) -> bool {
    if let Some(id) = step.task.turned_part() {
        return id == placed.id;
    }
    let Some(design) = &project.design else { return false };
    if step.region_ids.is_empty() {
        return matches!(step.task, Task::Facing { .. });
    }
    let held = || design.regions.iter().filter(|region| step.region_ids.contains(&region.id));
    if held().any(|region| region.feature.as_ref().is_some_and(|feature| feature.model == placed.id)) {
        return true;
    }
    // A facing covers the rectangle round all of its shapes and goes past it, and a
    // contour with an end mill runs beside its shapes. A tapered tool is as wide as the
    // depth makes it: how far it reaches is read off the moves ([`super::driven`]).
    let mills = step.tool_ids().iter().filter_map(|id| project.tools.iter().find(|tool| tool.id == **id)).filter(|tool| tool.kind == ToolKind::FlatEnd).map(|tool| tool.diameter).fold(0.0, f64::max);
    let (past, as_one) = match step.task {
        Task::Facing { .. } => (super::facing_margin(project, step) + super::facing::facing_past(&step.task) + mills, true),
        Task::Contour { side: Side::Outside, .. } => (mills, false),
        Task::Contour { side: Side::On, .. } => (mills / 2.0, false),
        _ => (0.0, false),
    };
    let along = |id: u32| {
        let rings = design.placed_regions(&[id]).into_iter().map(|region| region.outer).chain(design.placed_lines(&[id]));
        span(rings.flatten().map(|p| p[0]))
    };
    let mut spans: Vec<[f64; 2]> = held().filter(|region| as_one || region.feature.is_none()).filter_map(|region| along(region.id)).collect();
    if as_one {
        spans = span(spans.into_iter().flatten()).into_iter().collect();
    }
    let [x0, _, x1, _] = placed.bounds();
    spans.into_iter().any(|[low, high]| low - past < x1 - SAME_PLACE && high + past > x0 + SAME_PLACE)
}

/// The least and the greatest of some places; None of none.
fn span(places: impl Iterator<Item = f64>) -> Option<[f64; 2]> {
    places.fold(None, |all: Option<[f64; 2]>, x| Some(all.map_or([x; 2], |[low, high]| [low.min(x), high.max(x)])))
}

/// A length as it is said here: to a hundredth, up.
pub(super) fn up(value: f64) -> String {
    num((value * 100.0 - 1e-6).ceil() / 100.0)
}
