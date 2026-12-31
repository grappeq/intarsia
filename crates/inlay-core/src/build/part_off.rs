//! Parting off ([`PartOff`]): what refuses it, its file, and what is said of the part
//! as it then hangs on the bar. Its moves are in [`super::lathe::parting`].

use serde::Serialize;

use super::counts::Counted;
use super::driven::slot;
use super::lathe::{AtHand, hundredth, others_within, out_of_the_bar, parting, slowest_said, standing, standing_said, sticks_out, sticks_out_past, told_apart, Profile};
use super::past_the_slot::PastIt;
use super::turning_file::{Made, Turned};
use super::turning_tasks::{flat_mills, End, OnTheAxis, PartOff, SAME_PLACE};
use super::{num, Built};
use crate::axis::{far_end_held, too_near_an_end};
use crate::parts::Parts;
use crate::project::{PlacedModel, Project, Task};
use crate::toolpath::ProgramTool;

/// How wide the slot is, in widths of the mill: it goes down at two places in
/// turn, so that it does not bind in a deep slot.
pub(crate) const SLOT: f64 = 1.25;

/// What refuses a cut right through with nothing to hold the part.
pub const NOTHING_HOLDS: &str = "Nothing holds the part once it is cut free. Leave a neck.";

/// What refuses parting off at a far end that nothing holds.
pub const NOTHING_AT_THE_FAR_END: &str = "Nothing holds the bar's far end, so there is nothing to part this end off from: a lathe profile turns the bar past it away. Hold the bar's far end, or part off at the end by the chuck.";

/// Of the neck's section, what has to join the part for nothing to be said, and
/// what counts as none.
const JOINS: f64 = 0.9;
const NONE: f64 = 0.01;

/// How a part hangs on the bar after its parting off.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Parted {
    /// The placed part's id among the drawing's models.
    pub model: u32,
    /// How thick the neck is, mm across. 0: the part is free at that end.
    pub neck: f64,
    /// Where the neck meets the part or the part is cut free, mm along the bar from
    /// the jaws' tips.
    pub at: f64,
    /// At which of the part's ends; left out for the one by the chuck.
    #[serde(skip_serializing_if = "End::is_the_chucks")]
    pub end: End,
}

impl Parted {
    /// What the operator is to know before the file is run. `past`: what holds the bar past
    /// a slot right through at the far end.
    fn said(&self, name: &str, past: PastIt) -> String {
        if self.end == End::Far {
            return if self.neck > 0.0 {
                format!("\"{name}\" hangs on a neck of {} mm at its far end, {} mm from the jaws' tips. Stop the spindle, then saw it.", num(self.neck), hundredth(self.at))
            } else {
                format!("\"{name}\" is cut free at its far end, {} mm from the jaws' tips: {}", hundredth(self.at), past.said())
            };
        }
        if self.neck > 0.0 {
            format!("The part hangs on a neck of {} mm. Stop the spindle, then saw it.", num(self.neck))
        } else {
            format!("\"{name}\" is cut free, {} mm from the jaws' tips: only the bar's far end holds it then.", hundredth(self.at))
        }
    }
}

/// What refuses the step that can be said without the part's triangles: its
/// mill, a part that would come free, and where the part's `ends` along the
/// bar are known its slot, which lies in the waste past the one it is of.
pub(super) fn refusals(project: &Project, task: &PartOff, ends: Option<[f64; 2]>) -> Vec<String> {
    let mills = match flat_mills(project, &Task::PartOff(task.clone()), task.tool_id.as_slice()) {
        Ok(mills) => mills,
        Err(why) => return why,
    };
    let mut errors = Vec::new();
    if !far_end_held(project) {
        match task.end {
            End::Far => return vec![NOTHING_AT_THE_FAR_END.to_string()],
            End::Chuck if task.goes_through() => errors.push(NOTHING_HOLDS.to_string()),
            End::Chuck => {}
        }
    }
    if let (Some(ends), Some(mill)) = (ends, mills.first()) {
        errors.extend(too_near_an_end(project, &mills, parting::slot(ends, task.end, mill), &format!("The slot at the part's {} end", task.end.said())));
    }
    errors
}

/// The steps above step `index` that cut the bar through at a part's far end: where it then
/// ends, and the step's name. Those that may count as cut: of a bar cut off more is said.
pub(super) fn cut_off<'a, 'p>(counted: &Counted<'a>, index: usize, at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>) -> Vec<(f64, &'a str)> {
    let project = counted.project;
    let of = |at: usize| {
        let Task::PartOff(off) = &project.steps[at].task else { return None };
        let through = off.end == End::Far && off.goes_through() && counted.may_have_cut(at);
        through.then(|| slot(project, off, at_hand)).flatten().map(|slot| (slot.from, project.steps[at].name.as_str()))
    };
    (0..index).filter_map(of).collect()
}

/// The one of them nearest the chuck: where the bar ends as step `index` finds it. None where
/// none cut it.
pub(super) fn cut_off_at<'a, 'p>(counted: &Counted<'a>, index: usize, at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>) -> Option<(f64, &'a str)> {
    cut_off(counted, index, at_hand).into_iter().reduce(|least, one| if one.0 < least.0 { one } else { least })
}

/// What refuses the step below the `profiles` once the part `placed` is at hand as
/// `part`, all of it, or what is to be said of the neck all the same.
fn checked<'p>(counted: &Counted, index: usize, profiles: &[Profile], task: &PartOff, placed: &PlacedModel, part: &'p OnTheAxis, at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>) -> Result<Vec<String>, Vec<String>> {
    let project = counted.project;
    let mut errors = refusals(project, task, Some(part.ends));
    let mills = flat_mills(project, &Task::PartOff(task.clone()), task.tool_id.as_slice())?;
    let Some(mill) = mills.first() else { return Err(errors) };
    // Held at its far end, the bar holds nothing there once it was cut through further out.
    if task.end == End::Chuck && task.goes_through() && errors.is_empty() && cut_off(counted, index, at_hand).iter().any(|(end, _)| *end > part.ends[0]) {
        errors.push(NOTHING_HOLDS.to_string());
    }
    let end = task.end.said();
    let to = parting::finishes_to(profiles, task, part, mill);
    let reaches = parting::reaches(part.ends, task.end, mill, to);
    if errors.is_empty() {
        errors.extend(too_near_an_end(project, &mills, reaches, &format!("The part's {end} end")));
    }
    let others = others_within(project, placed, reaches).into_iter();
    errors.extend(others.map(|other| {
        let [other, own] = told_apart(other, placed);
        format!("{other} is in the way: the slot at the {end} end of {own} would cut it. Move one of them along the bar.")
    }));
    // It cuts the bar right for a part that is not all in it, and the part comes out short.
    let mut said: Vec<String> = out_of_the_bar(project, placed, &part.triangles, part.ends).into_iter().collect();
    if !task.goes_through() {
        // Asked again of those that count as cut, only where one of them all would refuse it.
        let mut above: Vec<&Profile> = profiles.iter().collect();
        let mut thinner = Vec::new();
        if parting::thinner_already(&above, task, part).is_some() {
            above.retain(|profile| counted.is_cut(profile.at));
            thinner.extend(parting::thinner_already(&above, task, part));
        }
        thinner.extend(threaded_thinner(counted, index, task, part, at_hand));
        // Of a profile and a thread the one that leaves less: with that much the other is content.
        errors.extend(thinner.into_iter().reduce(|least, one| if one.0 < least.0 { one } else { least }).map(|(_, why)| why));
        let joins = parting::joined_share(part, task.end, task.neck);
        let all = std::f64::consts::PI * (task.neck / 2.0).powi(2);
        if joins < NONE {
            // Of the part as drawn, with a hole there or beside the axis: the bar may still be solid.
            said.push(format!("\"{}\" has no material within {} mm across at its {end} end: the neck holds the part only while the bar is solid there.", placed.name, num(task.neck)));
        } else if joins < JOINS {
            said.push(format!("The neck joins \"{}\" over {} of its {} mm² only.", placed.name, hundredth(all * joins), hundredth(all)));
        }
    }
    if errors.is_empty() { Ok(said) } else { Err(errors) }
}

/// Why the neck cannot be as thick as asked: a thread above runs on past the part's end there, down
/// to its root. How thick that is, mm across, and in words.
fn threaded_thinner<'p>(counted: &Counted, index: usize, task: &PartOff, part: &OnTheAxis, at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>) -> Option<(f64, String)> {
    // Just past the end: one that ends there takes nothing of the neck.
    let past = parting::face(part.ends, task.end) + if task.end == End::Chuck { -2.0 * SAME_PLACE } else { 2.0 * SAME_PLACE };
    let there = super::bar_thread::above(counted.project, index, counted.parts, at_hand).into_iter().map(|(at, left)| (at, 2.0 * left.at(past)));
    let thinner = there.filter(|(at, thick)| *thick > 0.0 && task.neck > thick + SAME_PLACE && counted.is_cut(*at));
    let (at, thick) = thinner.reduce(|least, one| if one.1 < least.1 { one } else { least })?;
    // To a hundredth, down: as thick can be left.
    let most = num((thick * 100.0 + 1e-6).floor() / 100.0);
    Some((thick, format!("A neck of {} mm cannot be left: the thread of \"{}\" above goes {most} mm thick past the part's {} end. Leave a neck of {most} mm or less.", num(task.neck), counted.project.steps[at].name, task.end.said())))
}

/// Builds the step of the part `placed`, at hand as `part`: every reason it is not
/// cut. `parts` holds those of the steps above it, and `not_run` which of them the list found
/// not to count as cut.
pub(super) fn built(project: &Project, index: usize, task: &PartOff, placed: &PlacedModel, part: &OnTheAxis, parts: &Parts, not_run: &[usize]) -> Result<Built, Vec<String>> {
    let others = AtHand::above(project, index, parts, Some(placed.id));
    let at_hand = |id: u32| if id == placed.id { Some(part) } else { others.get(id) };
    // What refuses it, and its moves, go by what is known before the stock is cut alone: told
    // again of what the list then found, it is the same step (`build/counts.rs`).
    let known_first = Counted { project, parts, not_cut: &[] };
    let profiles = standing(&known_first, index, &at_hand);
    let mut warnings = checked(&known_first, index, &profiles, task, placed, part, &at_hand)?;
    let turned = Turned::of(project, index)?;
    let (mills, said, mut notes) = turned.mills(task.tool_id.as_slice())?;
    warnings.extend(said);
    let Some((mill, cutting)) = mills.first() else { return Err(vec!["Choose a flat end mill.".to_string()]) };
    let [long, ..] = crate::views::size_of(project);
    let to = parting::finishes_to(&profiles, task, part, mill);
    let parting = parting::Parting { part, mill, cutting, end: task.end, neck: task.thick(), past: task.past_the_axis(), to, long, sweeps: turned.sweeps() };
    if !parting.finds_any() {
        return Err(vec!["There is nothing to cut: the bar is no thicker than the neck.".to_string()]);
    }
    let mut path = turned.path(f64::INFINITY)?;
    let number = project.machine.first_tool;
    path.start(number, mill, cutting, mill.diameter / 2.0);
    let left_standing = parting.cut(&mut path);
    let (moves, slowest) = path.finish();
    notes.extend(slowest.as_ref().map(slowest_said));
    warnings.extend(standing_said(&left_standing, 1, Some(task.thick())));
    // The part alone on its neck is what a neck is for. Bar past it is not.
    let slot = parting::slot(part.ends, task.end, mill);
    let counted = Counted { project, parts, not_cut: not_run };
    if !task.goes_through() {
        let necked = [parting::necked(slot, task.neck)];
        let freed = cut_off_at(&counted, index, &at_hand);
        let hangs_to = slot[1].max(part.ends[1]);
        let past = |ends: f64| if ends > hangs_to + SAME_PLACE { sticks_out(project, None, &necked, ends, freed.map(|(_, by)| by)) } else { None };
        let ends = freed.map_or(long, |(end, _)| long.min(end));
        warnings.extend(sticks_out_past(&standing(&counted, index, &at_hand), &[], &counted, ends, |_, _, ends| past(ends)));
    } else if let Some((_, by)) = cut_off(&counted, index, &at_hand).into_iter().filter(|(end, _)| task.end == End::Far && *end > slot[1]).reduce(|least, one| if one.0 < least.0 { one } else { least }) {
        warnings.push(format!("\"{by}\" above cuts the bar through further out: nothing holds the piece between the two once this step cuts it off. Leave a neck."));
    }
    let at = if task.goes_through() { parting::face(part.ends, task.end) } else { parting::meets(part, task.end, task.neck) };
    let parted = Parted { model: task.model, neck: task.thick(), at: (at * 1000.0).round() / 1000.0, end: task.end };
    // Written in the file, and so by what is known before the stock is cut.
    let past = PastIt::of(&known_first, index, slot[1], &at_hand);
    let tools = vec![ProgramTool { number, tool: (*mill).clone() }];
    turned.built(Made { tools, moves, slowest, before: vec![parted.said(&placed.name, past)], warnings, notes, left_standing, parted: Some(parted), means: parting::means(task, part, mill), as_laid: false, bar_turns: Vec::new() })
}
