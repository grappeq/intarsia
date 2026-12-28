//! Parting off ([`PartOff`]): what refuses it, its file, and what is said of the part
//! as it then hangs on the bar. Its moves are in [`super::lathe::parting`].

use serde::Serialize;

use super::counts::Counted;
use super::lathe::{AtHand, hundredth, out_of_the_bar, parting, slowest_said, standing, standing_said, sticks_out, sticks_out_past, told_apart, Profile};
use super::turning_file::{Made, Turned};
use super::turning_tasks::{flat_mills, OnTheAxis, PartOff, SAME_PLACE};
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
    /// How thick the neck is, mm across. 0: the part is free.
    pub neck: f64,
    /// Where the neck meets the part or the part is cut free, mm along the bar from
    /// the jaws' tips.
    pub at: f64,
}

impl Parted {
    /// What the operator is to know before the file is run.
    fn said(&self, name: &str) -> String {
        if self.neck > 0.0 {
            format!("The part hangs on a neck of {} mm. Stop the spindle, then saw it.", num(self.neck))
        } else {
            format!("\"{name}\" is cut free, {} mm from the jaws' tips: only the bar's far end holds it then.", hundredth(self.at))
        }
    }
}

/// What refuses the step that can be said without the part's triangles: its
/// mill, a part that would come free, and where the part's `ends` along the
/// bar are known its slot, which lies in the waste at the low one.
pub(super) fn refusals(project: &Project, task: &PartOff, ends: Option<[f64; 2]>) -> Vec<String> {
    let mills = match flat_mills(project, &Task::PartOff(task.clone()), task.tool_id.as_slice()) {
        Ok(mills) => mills,
        Err(why) => return why,
    };
    let mut errors = Vec::new();
    if task.neck == 0.0 && !far_end_held(project) {
        errors.push(NOTHING_HOLDS.to_string());
    }
    if let (Some([low, _]), Some(mill)) = (ends, mills.first()) {
        errors.extend(too_near_an_end(project, &mills, [low - SLOT * mill.diameter, low], "The slot at the part's low end"));
    }
    errors
}

/// What refuses the step below the `profiles` once the part `placed` is at hand as
/// `part`, all of it, or what is to be said of the neck all the same.
fn checked(counted: &Counted, profiles: &[Profile], task: &PartOff, placed: &PlacedModel, part: &OnTheAxis) -> Result<Vec<String>, Vec<String>> {
    let project = counted.project;
    let mut errors = refusals(project, task, Some(part.ends));
    let mills = flat_mills(project, &Task::PartOff(task.clone()), task.tool_id.as_slice())?;
    let Some(mill) = mills.first() else { return Err(errors) };
    let low = part.ends[0];
    let to = parting::finishes_to(profiles, task, part, mill);
    if errors.is_empty() {
        errors.extend(too_near_an_end(project, &mills, [low - SLOT * mill.diameter, parting::reaches(low, mill, to)], "The part's low end"));
    }
    let others = parting::in_the_slot(project, placed, low, mill, to).into_iter();
    errors.extend(others.map(|other| {
        let [other, own] = told_apart(other, placed);
        format!("{other} is in the way: the slot at the low end of {own} would cut it. Move one of them along the bar.")
    }));
    // It cuts the bar right for a part that is not all in it, and the part comes out short.
    let mut said: Vec<String> = out_of_the_bar(project, placed, &part.triangles, part.ends).into_iter().collect();
    if task.neck > 0.0 {
        // Asked again of those that count as cut, only where one of them all would refuse it.
        let mut above: Vec<&Profile> = profiles.iter().collect();
        if parting::thinner_already(&above, task, part).is_some() {
            above.retain(|profile| counted.is_cut(profile.at));
            errors.extend(parting::thinner_already(&above, task, part));
        }
        let joins = parting::joined_share(part, task.neck);
        let all = std::f64::consts::PI * (task.neck / 2.0).powi(2);
        if joins < NONE {
            errors.push(format!("The neck joins nothing: \"{}\" has no material within {} mm across at its low end.", placed.name, num(task.neck)));
        } else if joins < JOINS {
            said.push(format!("The neck joins \"{}\" over {} of its {} mm² only.", placed.name, hundredth(all * joins), hundredth(all)));
        }
    }
    if errors.is_empty() { Ok(said) } else { Err(errors) }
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
    let mut warnings = checked(&known_first, &profiles, task, placed, part)?;
    let turned = Turned::of(project, index)?;
    let (mills, said, mut notes) = turned.mills(task.tool_id.as_slice())?;
    warnings.extend(said);
    let Some((mill, cutting)) = mills.first() else { return Err(vec!["Choose a flat end mill.".to_string()]) };
    let [long, ..] = crate::views::size_of(project);
    let to = parting::finishes_to(&profiles, task, part, mill);
    let parting = parting::Parting { part, mill, cutting, neck: task.neck, to, long, sweeps: turned.sweeps() };
    if !parting.finds_any() {
        return Err(vec!["There is nothing to cut: the bar is no thicker than the neck.".to_string()]);
    }
    let mut path = turned.path(f64::INFINITY)?;
    let number = project.machine.first_tool;
    path.start(number, mill, cutting, mill.diameter / 2.0);
    let left_standing = parting.cut(&mut path);
    let (moves, slowest) = path.finish();
    notes.extend(slowest.as_ref().map(slowest_said));
    warnings.extend(standing_said(&left_standing, 1, task.neck));
    // The part alone on its neck is what a neck is for. Bar past it is not.
    if task.neck > 0.0 {
        let necked = [parting::necked(part.ends[0], mill, task.neck)];
        let past = |ends: f64| if ends > part.ends[1] + SAME_PLACE { sticks_out(project, None, &necked, ends) } else { None };
        let counted = Counted { project, parts, not_cut: not_run };
        warnings.extend(sticks_out_past(&standing(&counted, index, &at_hand), &counted, long, |_, ends| past(ends)));
    }
    let at = if task.neck > 0.0 { parting::meets(part, task.neck) } else { part.ends[0] };
    let parted = Parted { model: task.model, neck: task.neck, at: (at * 1000.0).round() / 1000.0 };
    let tools = vec![ProgramTool { number, tool: (*mill).clone() }];
    turned.built(Made { tools, moves, slowest, before: vec![parted.said(&placed.name)], warnings, notes, left_standing, parted: Some(parted), means: parting::means(task, part, mill), as_laid: false, bar_turns: Vec::new() })
}
