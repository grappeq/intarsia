//! A step that cuts an outside thread by its numbers on a round peg of a part, while the bar turns
//! ([`BarThread`]): what refuses it, and its file. "The cut" of `docs/design/bar-thread-plan.md`.
//!
//! - **The numbers** are [`crate::screws`]'. Where the V's passes lie across the groove for them is
//!   [`across`]'s, and from where to where along the bar they go [`along`]'s.
//! - **Each pass** goes along one groove after the other, depth by depth from what stands of the
//!   bar, as the grooves of a part are cut ([`super::grooves::passes`], [`super::grooves::bar`]).
//! - **What is refused and said** in words is mostly [`said`]'s.
//! - **What it asks to be cut and leaves of the bar**, for the check of the cut bar against the part
//!   and for how far the bar sticks out, is [`stands`]'.

mod across;
mod along;
mod said;
mod stands;
mod task;

pub(super) use stands::above;
pub(crate) use stands::{groove_asked, GrooveAsked};
pub use task::BarThread;

use super::grooves::bar::Bar;
use super::grooves::passes::{self, within_a_turn, Into, Place};
use super::counts::Counted;
use super::lathe::{bends, gaps_said, hundredth, others_within, out_of_the_bar, slowest_said, stretch_of, told_apart, within, AtHand};
use super::turning_file::{Made, Turned};
use super::turning_tasks::{up, OnTheAxis, SAME_PLACE};
use super::{num, Built, Means, Setup};
use crate::lathe::faces::Cutter;
use crate::lathe::{beside_the_axis, least_round};
use crate::parts::Parts;
use crate::project::{Hand, PlacedModel, Project};
use crate::sim::ToolProfile;
use crate::surface::gaps;
use crate::toolpath::ProgramTool;
use crate::tools::{Tool, ToolKind};
use across::{Across, Pass};
use along::{Along, Turns, OVER};
use said::{down, WHAT};

/// A peg is of one thickness where that differs by no more, mm across.
const ONE_THICKNESS: f64 = 0.02;
/// How much of the turn a peg is round for at the least.
const ROUND: f64 = 0.5;
/// How far a bar may stand over the peg, mm across.
const THICKER: f64 = 0.05;
/// How far apart the places are at which the bar is asked how thick it stands, mm.
const APART: f64 = 0.1;
/// Less of a thread than this that is not whole is not said, mm.
const SHORT: f64 = 0.05;
/// A cut that goes at less than this share of its feed is said, for the axis turns no faster.
const SLOW: f64 = 0.99;

/// What refuses the step that can be said without the part's triangles: `ends` where along the bar
/// the part begins and ends, where that is known.
pub(super) fn refusals(project: &Project, task: &BarThread, ends: Option<[f64; 2]>) -> Vec<String> {
    let mut errors = said::checked(project, task).err().unwrap_or_default();
    if let (Some(ends), Some(_), Some(_)) = (ends, task.from, task.to) {
        errors.extend(stretch_of(task.from, task.to, ends).err());
    }
    errors
}

/// How thick the peg is from one place along the bar to another, across, or why it is none.
fn peg(placed: &PlacedModel, part: &OnTheAxis, [from, to]: [f64; 2]) -> Result<f64, Vec<String>> {
    // A shoulder at an end of the stretch is not of it.
    let [a, b] = [from + SAME_PLACE, to - SAME_PLACE];
    let most = part.outline.furthest(a, b);
    let least = part.outline.points().iter().filter(|p| (a..=b).contains(&p[0])).map(|p| p[1]).fold(part.outline.at(a).min(part.outline.at(b)), f64::min);
    let round = least_round(&part.triangles, &part.outline, a, b).unwrap_or(0.0);
    if b > a && 2.0 * (most - least) <= ONE_THICKNESS + 1e-6 && round >= ROUND {
        return Ok(2.0 * most);
    }
    let [low, high] = [from, to].map(|x| hundredth(x - part.ends[0]));
    let mut errors = vec![format!("\"{}\" is not round and of one thickness from {low} to {high} mm: a thread by its numbers goes on such a peg alone. Where the part has a thread drawn there, draw the peg plain.", placed.name)];
    let off = beside_the_axis(&part.triangles, from, to).filter(|off| *off > SAME_PLACE);
    errors.extend(off.map(|off| format!("The middle of \"{}\" lies {} mm off the bar's axis there.", placed.name, hundredth(off))));
    Err(errors)
}

/// Builds the step of the part `placed`, at hand as `part`, or every reason it is not cut. `parts`
/// holds those of the steps above it, and `not_run` which of them the list found not to count as cut.
pub(super) fn built(project: &Project, index: usize, task: &BarThread, placed: &PlacedModel, part: &OnTheAxis, parts: &Parts, not_run: &[usize]) -> Result<Built, Vec<String>> {
    let errors = refusals(project, task, Some(part.ends));
    if !errors.is_empty() {
        return Err(errors);
    }
    let tool = said::checked(project, task)?;
    // All of the part: what is at hand of it for the outline leaves out the faces that stand upright.
    let whole = parts.of(placed).map(|model| OnTheAxis::about(project, &model.as_given())).ok_or_else(|| vec![parts.why_not(placed)])?;
    if let Some((from, to)) = gaps(&whole) {
        return Err(vec![gaps_said(&placed.name, part.ends[0], [from, to])]);
    }
    let stretch = stretch_of(task.from, task.to, part.ends).map_err(|why| vec![why])?;
    let turned = Turned::of(project, index)?;
    let thick = peg(placed, part, stretch)?;
    if let Some(out) = out_of_the_bar(project, placed, &part.triangles, stretch) {
        return Err(vec![out]);
    }
    let bar = Bar::before(project, index, placed.id, part, parts, true).ok_or_else(|| vec![super::NEEDS_THE_AXIS.to_string()])?;
    let mut made = Job { project, index, task, placed, part, tool, cutter: &Cutter::of(tool), stretch, thick }.made(&turned, bar)?;
    let others = AtHand::above(project, index, parts, Some(placed.id));
    let at_hand = |id: u32| if id == placed.id { Some(part) } else { others.get(id) };
    let left = GrooveAsked::of(project, task, part).map(|groove| groove.leaves());
    made.warnings.extend(bends(&Counted { project, parts, not_cut: not_run }, index, &at_hand, None, None, left.into_iter().collect(), turned.sweeps()));
    turned.built(made)
}

struct Job<'a> {
    project: &'a Project,
    index: usize,
    task: &'a BarThread,
    placed: &'a PlacedModel,
    part: &'a OnTheAxis,
    tool: &'a Tool,
    cutter: &'a Cutter,
    /// From where to where along the bar the thread is asked for.
    stretch: [f64; 2],
    /// How thick the peg is, across.
    thick: f64,
}

impl Job<'_> {
    fn made(&self, turned: &Turned, mut bar: Bar) -> Result<Made, Vec<String>> {
        let Job { project, index, task, part, tool, cutter, stretch, thick, .. } = *self;
        let (screw, skin) = (task.screw(), thick / 2.0);
        if let Some(why) = said::peg_refused(&screw, thick) {
            return Err(vec![why]);
        }
        let across = Across { screw: &screw, skin, mill: &cutter.profile };
        let low = across.lowest();
        if thick <= 2.0 * low {
            return Err(vec![said::tip_refused(&screw, tool, thick)]);
        }
        self.fits(&across, low)?;
        let along = Along::of(&part.outline, cutter, stretch, [low, skin], task.pitch, across.half(skin));
        self.turned_down(&bar, &along)?;

        let hand = if task.hand == Hand::Right { 1.0 } else { -1.0 };
        let lead = screw.lead();
        let turns = |start: u32| Turns { lead, hand, at: part.ends[0] - hand * lead * f64::from(start) / f64::from(task.starts) };
        let low_end = part.ends[0];
        let [from, to] = stretch.map(|x| hundredth(x - low_end));
        let whole = along.whole(&along.way(Pass { aside: 0.0, low }, &turns(0)), low);
        let Some(whole) = whole else {
            return Err(vec![format!("The thread would be whole nowhere from {from} to {to} mm: what stands beside it keeps \"{}\" up. Take a longer stretch, or draw a groove beside it.", tool.name)]);
        };
        let ways: Vec<Vec<Place>> = (0..task.starts).flat_map(|start| across.passes(task.ridge).into_iter().map(move |pass| (start, pass))).map(|(start, pass)| along.way(pass, &turns(start))).filter(|way| way.len() > 1).collect();
        self.room(&ways)?;

        let step = &project.steps[index];
        let slope = Setup::of(project, step).ramp_slope_for(project, project.cut_material(step, false));
        let ids: Vec<String> = task.tool_id.iter().cloned().collect();
        let (rows, mut warnings, mut notes) = turned.mills_of(&ids, |_| (ToolKind::VBit, WHAT))?;
        let Some((_, row)) = rows.first() else { return Err(vec![format!("Choose {WHAT}.")]) };
        let into = Into { stepdown: row.stepdown, slope, width: tool.diameter, twice: task.twice };
        let number = project.machine.first_tool;
        let mut path = turned.path(f64::INFINITY)?;
        let mut started = false;
        for way in &ways {
            let tops: Vec<[f64; 2]> = way.iter().map(|place| bar.under(&cutter.profile, place)).collect();
            if !started && way.iter().zip(&tops).any(|(place, [_, most])| *most > place.low) {
                path.start_at(number, tool, row, within_a_turn(way[way.len() - 1].angle));
                started = true;
            }
            // However little a pass beside the first may take, it is never left out: a flank would
            // stay thick by it.
            if started && passes::cut(&mut path, &into, way, &tops, f64::NEG_INFINITY) {
                bar.cut(&cutter.profile, way);
            }
        }
        if !started {
            return Err(vec!["There is nothing to cut: the bar is no thicker than the thread's root.".to_string()]);
        }

        warnings.extend(said::of_the_peg(&screw, thick));
        warnings.extend(said::of_the_root(&screw, tool, low));
        for [from, to] in [[stretch[0], whole[0]], [whole[1], stretch[1]]].into_iter().filter(|[from, to]| to - from > SHORT) {
            warnings.push(format!("The thread is not whole from {} to {} mm: what stands beside it keeps \"{}\" up there.", hundredth(from - low_end), hundredth(to - low_end), tool.name));
        }
        let (moves, slowest) = path.finish();
        notes.extend(slowest.as_ref().filter(|slowest| slowest.share < SLOW).map(slowest_said));
        let tools = vec![ProgramTool { number, tool: tool.clone() }];
        Ok(Made { tools, moves, slowest, before: Vec::new(), warnings, notes, left_standing: Vec::new(), parted: None, means: Means::default(), as_laid: true, bar_turns: Vec::new() })
    }

    /// Whether the V is as wide as the groove at the peg's skin, and its shank stays over the peg.
    fn fits(&self, across: &Across, low: f64) -> Result<(), Vec<String>> {
        let (tool, wide) = (self.tool, 2.0 * across.half(across.skin));
        let mut errors = Vec::new();
        if tool.diameter < wide {
            errors.push(format!("\"{}\" is {} mm wide, and the thread's groove is {} at the peg's skin: take a V as wide as that or wider.", tool.name, num(tool.diameter), up(wide)));
        }
        if let Some(shank) = self.cutter.shank.filter(|shank| shank.from < across.skin - low) {
            errors.push(format!("The shank of \"{}\" is {} mm wide from {} mm over its tip on, and the thread is {} mm deep: it would run into the peg.", tool.name, num(shank.diameter), num(shank.from), up(across.skin - low)));
        }
        if errors.is_empty() { Ok(()) } else { Err(errors) }
    }

    /// Whether the bar stands no thicker than the peg where the thread is to be, and where it goes
    /// on past an end of the part.
    fn turned_down(&self, bar: &Bar, along: &Along) -> Result<(), Vec<String>> {
        let Job { part, stretch: [from, to], thick, .. } = *self;
        let free = |k: usize| along.on[k].filter(|x| (x - part.ends[k]).abs() < SAME_PLACE);
        let [a, b] = [free(0).map_or(from + 2.0 * SAME_PLACE, |x| x - OVER), free(1).map_or(to - 2.0 * SAME_PLACE, |x| x + OVER)];
        let hair = ToolProfile::flat(0.01);
        let count = ((b - a) / APART).ceil().max(1.0) as usize;
        // All round, for a square bar stands thicker at its corners.
        let stands = (0..=count).flat_map(|i| (0..8).map(move |k| Place { x: a + (b - a) * i as f64 / count as f64, angle: 45.0 * f64::from(k), low: 0.0 }));
        let stands = stands.map(|place| 2.0 * bar.under(&hair, &place)[0]).fold(0.0, f64::max);
        if stands <= thick + THICKER {
            return Ok(());
        }
        Err(vec![format!("The bar still stands {} mm thick where the thread is to be, and the peg is {}: turn it down to the peg by a lathe profile above this step.", up(stands), down(thick))])
    }

    /// Whether the cutter may go everywhere it is to: a thread cut short is no thread.
    fn room(&self, ways: &[Vec<Place>]) -> Result<(), Vec<String>> {
        let Job { project, placed, tool, .. } = *self;
        let [low, high] = ways.iter().flatten().fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], place| [low.min(place.x), high.max(place.x)]);
        let reach = self.cutter.shank.map_or(tool.diameter, |shank| shank.diameter.max(tool.diameter)) / 2.0;
        let mut errors: Vec<String> = others_within(project, placed, [low - reach, high + reach]).into_iter().map(|other| {
            let [other, own] = told_apart(other, placed);
            format!("{other} is in the way: this step would cut it as it goes along the thread of {own}. Move one of them along the bar.")
        }).collect();
        if errors.is_empty() {
            let [from, to] = within(project, placed, [low, high], tool)?;
            for (short, end) in [(from - low, "low"), (high - to, "far")].into_iter().filter(|(short, _)| *short > 1e-9) {
                errors.push(format!("What holds the bar or another part is in the way at the thread's {end} end: \"{}\" would have to go {} mm further. Move the part along the bar.", tool.name, up(short)));
            }
        }
        if errors.is_empty() { Ok(()) } else { Err(errors) }
    }
}
