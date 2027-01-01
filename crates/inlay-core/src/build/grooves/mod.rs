//! A step that cuts picked grooves of a part while the bar turns ([`Grooves`]): what refuses it,
//! and its file. "The cut" of `docs/design/grooves-plan.md`.
//!
//! - **The grooves** are found in the part each time ([`grooves_of`]), and the picked ones are those
//!   whose middle lies by the points the step has.
//! - **Each mill** goes along every groove, to its full depth, before the next: its ways and how
//!   low they go are [`way`]'s, its passes [`passes`]', from what stands of the bar ([`bar`]).
//! - **What of a mill does not cut** may go into nothing that stands of the bar ([`bare`]).
//! - **What stays from wall to wall** is said ([`left`]), and where a groove's end is not come to.
//! - **The page's list** of the grooves there are is [`listed`]'s.

pub(super) mod bar;
pub(super) mod bare;
mod left;
pub mod listed;
pub(super) mod passes;
mod task;
mod way;

pub use task::Grooves;

use super::lathe::{gaps_said, hundredth, others_within, out_of_the_bar, slowest_said, told_apart, within};
use super::turning_file::{Made, Turned};
use super::turning_tasks::{Lathe, OnTheAxis};
use super::{checked_tool, Built, Means, Setup};
use crate::grooves::{grooves_of, CannotCut, Found, Groove};
use crate::holes::norm;
use crate::lathe::faces::{Cutter, Tip};
use crate::lathe::Outline;
use crate::model::{Model, Triangle};
use crate::parts::Parts;
use crate::project::{PlacedModel, Project, Task};
use crate::sim::ToolProfile;
use crate::surface::gaps;
use crate::toolpath::{ProgramTool, P3};
use crate::tools::{CuttingSettings, Tool, ToolKind};
use crate::views::Shape;
use bar::Bar;
use passes::{Into, Place};
use way::{Course, Way};

const NO_GROOVE: &str = "No groove is picked: pick the grooves this step is to cut.";
/// A groove whose cut goes at less than this share of its feed is said, for the axis turns no faster.
const SLOW: f64 = 0.99;

/// The kind of mill `id` is asked for as, and what is said for one that is none.
fn kind_of(project: &Project, id: Option<&str>) -> (ToolKind, &'static str) {
    let kind = project.tools.iter().find(|tool| Some(tool.id.as_str()) == id).map(|tool| tool.kind);
    (kind.filter(|kind| matches!(kind, ToolKind::BallEnd | ToolKind::VBit)).unwrap_or(ToolKind::FlatEnd), "a flat end mill, a ball end mill or a V-bit")
}

/// What refuses the step that can be said without the part's triangles.
pub(super) fn refusals(project: &Project, task: &Grooves) -> Vec<String> {
    let mut errors = Vec::new();
    let ids: Vec<Option<&str>> = if task.clearing_tool_ids.is_empty() { vec![None] } else { task.clearing_tool_ids.iter().map(|id| Some(id.as_str())).collect() };
    for id in ids {
        let (kind, what) = kind_of(project, id);
        checked_tool(project, &Task::Grooves(task.clone()), id, kind, what, &mut errors);
    }
    if task.picked.is_empty() {
        errors.push(NO_GROOVE.to_string());
    }
    errors
}

/// Where a point of the part's file lies, counted from the bar's axis.
fn from_the_file(project: &Project, placed: &PlacedModel, model: &Model, point: P3) -> Option<P3> {
    let own = model.own_box()?;
    let start = placed.unplace([0.0; 3], own);
    // Unplacing turns and moves, so that it is undone by its rows as columns.
    let place = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|way| {
        let to = placed.unplace(way, own);
        (0..3).map(|k| (to[k] - start[k]) * (point[k] - start[k])).sum::<f64>()
    });
    OnTheAxis::about(project, &[[place; 3]]).first().map(|t| t[0])
}

/// The same undone: where a point counted from the bar's axis lies in the part's file.
fn to_the_file(project: &Project, placed: &PlacedModel, model: &Model, point: P3) -> Option<P3> {
    let axis = OnTheAxis::about(project, &[[[0.0; 3]; 3]])[0][0];
    Some(placed.unplace([0, 1, 2].map(|k| point[k] - axis[k]), model.own_box()?))
}

/// All grooves of a part, `whole` about the axis, and from and to where along the bar the part is.
fn found_in(placed: &PlacedModel, whole: &[Triangle]) -> Result<(Found, [f64; 2]), Vec<String>> {
    let ends = whole.iter().flatten().fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], p| [low.min(p[0]), high.max(p[0])]);
    if let Some((from, to)) = gaps(whole) {
        return Err(vec![gaps_said(&placed.name, ends[0], [from, to])]);
    }
    Ok((grooves_of(whole).map_err(|why| vec![why])?, ends))
}

/// Which of the grooves a point of the part's file picks.
fn held_by(project: &Project, placed: &PlacedModel, model: &Model, found: &Found, point: P3) -> Option<usize> {
    let point = from_the_file(project, placed, model, point)?;
    found.grooves.iter().position(|groove| groove.holds(point))
}

/// The point the groove `at` is picked by, in the part's file: halfway along its middle, on its
/// floor. Or further out, up to the land, where deep grooves come so close that another holds that
/// too; `None` where another holds them all.
fn place_of(project: &Project, placed: &PlacedModel, model: &Model, found: &Found, at: usize, (tip, outline): &(Tip, Outline)) -> Option<P3> {
    let groove = &found.grooves[at];
    let course = Course::of(groove, tip, outline);
    // Of the two places at the half where they are even in number: the same with the part end for end.
    let (a, b) = (course.middle[(course.middle.len() - 1) / 2], course.middle[course.middle.len() / 2]);
    let [x, angle] = [0, 1].map(|k| (a[k] + b[k]) / 2.0);
    let floor = course.floor(x);
    let mut places = (0..=4).map(|k| (floor + groove.depth * f64::from(k) / 4.0).max(0.0)).filter_map(|out| to_the_file(project, placed, model, [x, out * angle.cos(), out * angle.sin()]));
    places.find(|place| held_by(project, placed, model, found, *place) == Some(at))
}

/// The grooves of a part, `whole` about the axis, for points that pick them.
pub(super) struct ToPick<'a> {
    project: &'a Project,
    placed: &'a PlacedModel,
    model: &'a Model,
    pub(super) found: Found,
    about: (Tip, Outline),
    /// From where to where along the bar the part is.
    ends: [f64; 2],
}

impl<'a> ToPick<'a> {
    pub(super) fn of(project: &'a Project, placed: &'a PlacedModel, model: &'a Model, whole: &[Triangle]) -> Result<ToPick<'a>, Vec<String>> {
        let (found, ends) = found_in(placed, whole)?;
        Ok(ToPick { project, placed, model, found, about: (Tip::new(whole), Outline::of(whole)), ends })
    }

    /// Which of them a point of the part's file picks: none where it has moved since. The page's
    /// rule too (`grooveOfPick`), so that what it says is picked is what is cut.
    pub(super) fn by(&self, point: P3) -> Option<usize> {
        let ToPick { project, placed, model, found, about, .. } = self;
        let at = held_by(project, placed, model, found, point)?;
        let place = place_of(project, placed, model, found, at, about)?;
        (norm([0, 1, 2].map(|k| place[k] - point[k])) <= found.grooves[at].width / 2.0).then_some(at)
    }

    /// Where along the bar a point of the part's file lies.
    pub(super) fn along(&self, point: P3) -> Option<f64> {
        from_the_file(self.project, self.placed, self.model, point).map(|p| p[0])
    }
}

/// The picked grooves of a part, or every reason they are not cut: `whole` is all of it, about the axis.
fn picked(project: &Project, task: &Grooves, placed: &PlacedModel, model: &Model, whole: &[Triangle]) -> Result<Vec<Groove>, Vec<String>> {
    let all = ToPick::of(project, placed, model, whole)?;
    let mut held: Vec<usize> = Vec::new();
    for point in &task.picked {
        match all.by(*point) {
            Some(at) if held.contains(&at) => {}
            Some(at) => held.push(at),
            None => return Err(vec![format!("A picked groove of \"{}\" is not where it was when it was picked: pick the grooves again.", placed.name)]),
        }
    }
    held.sort_unstable();
    let ToPick { found, ends, .. } = all;
    let grooves: Vec<Groove> = held.iter().map(|at| found.grooves[*at].clone()).collect();
    if grooves.iter().any(|groove| !groove.is_like(&grooves[0])) {
        return Err(vec!["The picked grooves are not alike in length, width and depth: cut each kind in a step of its own.".to_string()]);
    }
    let of_them: Vec<Triangle> = whole.iter().zip(&found.of).filter(|(_, of)| held.iter().any(|at| at + 1 == usize::from(**of))).map(|(t, _)| *t).collect();
    match out_of_the_bar(project, placed, &of_them, ends) {
        Some(out) => Err(vec![out]),
        None => Ok(grooves),
    }
}

/// Builds the step of the part `placed`, at hand as `part`, or every reason it is not cut.
pub(super) fn built(project: &Project, index: usize, task: &Grooves, placed: &PlacedModel, part: &OnTheAxis, parts: &Parts) -> Result<Built, Vec<String>> {
    let errors = refusals(project, task);
    if !errors.is_empty() {
        return Err(errors);
    }
    let model = parts.of(placed).ok_or_else(|| vec![parts.why_not(placed)])?;
    let whole = OnTheAxis::about(project, &model.as_given());
    let grooves = picked(project, task, placed, model, &whole)?;
    let turned = Turned::of(project, index)?;
    let mills = turned.mills_of(&task.clearing_tool_ids, |id| kind_of(project, Some(id)))?;
    let bar = Bar::before(project, index, placed.id, part, parts, mills.0.len() > 1).ok_or_else(|| vec![super::NEEDS_THE_AXIS.to_string()])?;
    let made = Job { project, index, task, placed, part, grooves: &grooves, tip: &Tip::new(&whole) }.made(&turned, mills, bar)?;
    turned.built(made)
}

type Rows<'a> = (Vec<(&'a Tool, CuttingSettings)>, Vec<String>, Vec<String>);

struct Job<'a> {
    project: &'a Project,
    index: usize,
    task: &'a Grooves,
    placed: &'a PlacedModel,
    part: &'a OnTheAxis,
    grooves: &'a [Groove],
    tip: &'a Tip,
}

impl Job<'_> {
    fn made(&self, turned: &Turned, (mills, mut warnings, mut notes): Rows, mut bar: Bar) -> Result<Made, Vec<String>> {
        let Job { project, task, .. } = *self;
        let step = &project.steps[self.index];
        let slope = Setup::of(project, step).ramp_slope_for(project, project.cut_material(step, false));
        let courses: Vec<Course> = self.grooves.iter().map(|groove| Course::of(groove, self.tip, &self.part.outline)).collect();
        let cutters: Vec<Cutter> = mills.iter().map(|(tool, _)| Cutter::of(tool)).collect();
        let mut path = turned.path(f64::INFINITY)?;
        let mut done: Vec<Vec<left::Done>> = courses.iter().map(|_| Vec::new()).collect();
        let mut used: Vec<ProgramTool> = Vec::new();
        // How far to either side of each place of a middle a mill went.
        let mut reached: Vec<Vec<[f64; 2]>> = courses.iter().map(|course| vec![[0.0; 2]; course.middle.len()]).collect();
        // Of the mills that go in: how much further each would go past the ends, and where it may.
        let mut short: Vec<([f64; 2], [f64; 2])> = Vec::new();
        // Where the bar stood before any of it was cut.
        let hair = ToolProfile::flat(0.01);
        let stood: Vec<Vec<f64>> = courses.iter().map(|course| course.middle.iter().map(|at| bar.under(&hair, &course.place(*at))[0]).collect()).collect();
        let ridge = project.steps[..self.index].iter().filter_map(|step| if let Task::Lathe(task) = &step.task { Some(task.ridge) } else { None }).reduce(f64::max);
        let ridge = [ridge.unwrap_or(0.0), ridge.unwrap_or_else(|| Lathe::new(self.placed.id).ridge)];
        let shape = Shape::of(project).ok_or_else(|| vec![super::NEEDS_THE_AXIS.to_string()])?;
        let along = bare::Along { grooves: self.span(), part: self.part, shape, ridge };
        for ((tool, row), cutter) in mills.iter().zip(&cutters) {
            let within = self.within(tool)?;
            let goes = way::narrower(cutter);
            let into = Into { stepdown: row.stepdown, slope, width: tool.diameter, twice: task.twice };
            let nothing = passes::NOTHING[usize::from(!used.is_empty())];
            let number = project.machine.first_tool + used.len() as u32;
            let (mut fits, mut started, mut apart) = (false, false, false);
            let mut ends: [Option<f64>; 2] = [None; 2];
            // Every way of the mill, with how far beside the middle it goes.
            let mut all: Vec<Vec<(Vec<f64>, Way)>> = Vec::new();
            for course in &courses {
                let (ways, fewer) = course.beside(&goes, row.stepover, task.ridge);
                apart |= fewer;
                let one = ways.len() == 1;
                all.push(ways.into_iter().map(|beside| {
                    let way = course.way(&beside, one, &goes, within);
                    (beside, way)
                }).collect());
            }
            let runs: Vec<&[Place]> = all.iter().flatten().flat_map(|(_, way)| &way.runs).map(|run| run.as_slice()).collect();
            let keeps_out = bare::Goes { tool, cutter, into: &into, nothing, later: !used.is_empty() };
            warnings.extend(keeps_out.checked(&bar, &runs, &along).map_err(|why| vec![why])?);
            for ((ways, done), reached) in all.into_iter().zip(&mut done).zip(&mut reached) {
                for (beside, way) in ways {
                    reached.iter_mut().zip(&beside).for_each(|(reached, by)| *reached = [reached[0].min(*by), reached[1].max(*by)]);
                    ends = [0, 1].map(|k| ends[k].into_iter().chain(way.short[k]).reduce(f64::max));
                    for run in way.runs {
                        fits = true;
                        let tops: Vec<[f64; 2]> = run.iter().map(|place| bar.under(&cutter.profile, place)).collect();
                        if !started && run.iter().zip(&tops).any(|(place, [top, _])| top - place.low > nothing) {
                            path.start_at(number, tool, row, passes::within_a_turn(run[run.len() - 1].angle));
                            started = true;
                        }
                        if passes::cut(&mut path, &into, &run, &tops, nothing) {
                            bar.cut(&cutter.profile, &run);
                            done.push((&cutter.profile, run));
                        }
                    }
                }
            }
            if !fits {
                warnings.push(format!("\"{}\" is too wide for these grooves and cuts nothing: take a narrower one.", tool.name));
            } else if !started {
                notes.push(format!("\"{}\" finds nothing left to cut.", tool.name));
            } else {
                used.push(ProgramTool { number, tool: (*tool).clone() });
            }
            if fits && apart {
                notes.push(format!("\"{}\" goes along a groove at most {} times to either side of its middle: its ways lie further apart than its stepover or the ridge asks.", tool.name, way::MOST_WAYS));
            }
            short.extend(fits.then(|| (ends.map(|end| end.unwrap_or(0.0)), within)));
        }
        if used.is_empty() {
            return Err(if warnings.is_empty() { vec!["There is nothing to cut: the bar is no thicker than the floor of the grooves.".to_string()] } else { warnings });
        }
        // The mill that comes the furthest says what stays there: no mill is too wide for that.
        let least = [0, 1].map(|k| short.iter().map(|(short, _)| short[k]).fold(f64::INFINITY, f64::min));
        let low = short.iter().map(|(_, within)| within[0]).fold(f64::INFINITY, f64::min);
        let high = short.iter().map(|(_, within)| within[1]).fold(f64::NEG_INFINITY, f64::max);
        let asked = [if least[0] > 0.0 { low } else { f64::NEG_INFINITY }, if least[1] > 0.0 { high } else { f64::INFINITY }];
        let stays = courses.iter().zip(&done).zip(stood.iter().zip(&reached)).flat_map(|((course, done), (stood, reached))| left::of(course, done, (stood, reached), task.ridge, asked)).collect();
        warnings.extend(left::said(stays, self.part.ends[0]));
        for (least, end) in least.iter().zip(["low", "far"]).filter(|(least, _)| **least > 0.0) {
            warnings.push(format!("The cut ends {} mm early at the grooves' {end} end: what holds the bar or another part is in the way there.", hundredth(*least)));
        }
        let (moves, slowest) = path.finish();
        notes.extend(slowest.as_ref().filter(|slowest| slowest.share < SLOW).map(slowest_said));
        Ok(Made { tools: used, moves, slowest, before: Vec::new(), warnings, notes, left_standing: Vec::new(), parted: None, means: Means::default(), as_laid: true, bar_turns: Vec::new() })
    }

    /// From where to where along the bar the grooves go.
    fn span(&self) -> [f64; 2] {
        self.grooves.iter().map(|groove| [groove.middle[0][0], groove.middle[groove.middle.len() - 1][0]]).fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], [from, to]| [low.min(from), high.max(to)])
    }

    /// Where along the bar the middle of a mill may be.
    fn within(&self, mill: &Tool) -> Result<[f64; 2], Vec<String>> {
        let span = self.span();
        let radius = mill.diameter / 2.0;
        let there: Vec<String> = others_within(self.project, self.placed, [span[0] - radius, span[1] + radius]).into_iter().map(|other| {
            let [other, own] = told_apart(other, self.placed);
            format!("{other} is in the way: this step would cut it as it goes along the grooves of {own}. Move one of them along the bar.")
        }).collect();
        if there.is_empty() { within(self.project, self.placed, span, mill) } else { Err(there) }
    }
}
