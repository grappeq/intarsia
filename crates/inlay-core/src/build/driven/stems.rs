//! A cut into a stem that a lathe profile leaves at an end of its part: until the part is
//! parted off there, only the one at its low end drives it, and only the one at a held far end
//! joins it to what holds the bar there. It is said in the manner of the necks ([`super`]).
//!
//! - **The stem** goes from the part's end as far past it as the profile's mills come. It is as
//!   thick as what they leave there, which beside a square end is nearly the part's own
//!   thickness, and nowhere less than half of it ([`Stem::least`]).
//! - **A flat on the part that runs out over the stem says nothing**: it is one cut that
//!   goes on from the part, no deeper than there, and leaves the stem no weaker than that
//!   ([`goes_on`]). Nearer the axis than the stem that every profile keeps, half as far as
//!   the part reaches, it is said all the same. Of a step that turns the bar no cut is one.
//! - **Over a dome or a cone's tip the stem goes on** to where the part comes out of it
//!   ([`Stem::under`]). There it stands as thick as every profile keeps it, and a cut into
//!   it is said but for one that goes on from the part.
//! - **The part's own turning says nothing of a cut into its stems**: a second profile of it cuts
//!   its own, and the parting off at that end is there to cut it. Below that the part hangs on its
//!   neck there, or is free. A profile on picked faces cuts no stem, and is told of one as any
//!   other step is.
//! - **A thread on the bar runs on over a stem** past an end it goes to, and is told how thick that
//!   leaves it. Of a stem that it does not run over and its V's side comes into, it is told as any
//!   other step is. The steps below it are told of the stem as the thread left it ([`Threads`]).
//! - **Past a far stem** thinner than [`THIN`] it is said as past a neck: that stem alone drives
//!   the bar there ([`past_thin`]). It is said to a second profile of the same part too, whose
//!   wider mill comes past it, and not to the parting off of that end. A thicker one says
//!   nothing, nor does the one at the low end, with the whole part past it.

use super::super::counts::Counted;
use super::super::lathe::{hundredth, stems, Stem};
use super::super::turning_tasks::{End, OnTheAxis, SAME_PLACE};
use super::threaded::{hundredths, Thick, Threads};
use super::{goes_on, Cuts};
use crate::project::{Project, Task};

/// Thinner across than this a far stem is said to a step that cuts past it, mm.
const THIN: f64 = 4.0;

/// What is said of the `cuts` of step `index` into and past the stems that the profiles above it
/// leave, those that count as cut. One line of each end of a part, of the thinnest stem there.
pub(super) fn said_of<'p>(counted: &Counted, index: usize, cuts: &Cuts, at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>) -> Vec<String> {
    let all = stems(counted, index, at_hand);
    let threads = Threads::above(counted, index, at_hand);
    let (mut said, ends) = into_stems(counted, index, cuts, &all, &threads, at_hand);
    said.extend(past_thin(counted, index, cuts, &all, &threads, &ends, at_hand));
    said
}

/// Where along the bar a stem stands, all of it: past the part and in it.
fn all_along(stem: &Stem) -> [f64; 2] {
    [stem.bar[0].min(stem.under[0]), stem.bar[1].max(stem.under[1])]
}

/// What is said of the cuts into `all` the stems, and of which ends of which parts.
fn into_stems<'p>(counted: &Counted, index: usize, cuts: &Cuts, all: &[Stem], threads: &Threads, at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>) -> (Vec<String>, Vec<(u32, End)>) {
    let project = counted.project;
    let task = &project.steps[index].task;
    let turns = task.cuts_while_turning();
    // A profile on picked faces cuts no stem of its own.
    let own = |stem: &&Stem| match task {
        Task::PartOff(off) => off.model == stem.model && off.end == stem.end,
        _ => task.all_round().is_some_and(|lathe| lathe.model == stem.model),
    };
    // Every one is asked by itself: none is taken for gone since another was cut thinner.
    let cut_into = all.iter().filter(|stem| !own(stem));
    let mut cut_into: Vec<(&Stem, f64)> = cut_into.filter_map(|stem| Some((stem, into(project, cuts, stem, !turns, at_hand)?))).collect();
    // Whether one counts is asked only of those that something would be said of.
    cut_into.retain(|(stem, _)| counted.is_cut(stem.at));
    let mut cut_into: Vec<(&Stem, Thick)> = cut_into.into_iter().map(|(stem, across)| (stem, threads.leave(across, all_along(stem)))).collect();
    // To the hundredth that is said, so that two alike keep the order of the bar.
    cut_into.sort_by_key(|(_, thick)| hundredths(thick.across));
    let mut ends: Vec<(u32, End)> = Vec::new();
    for (stem, _) in &cut_into {
        if !ends.contains(&(stem.model, stem.end)) {
            ends.push((stem.model, stem.end));
        }
    }
    ends.retain(|&(model, end)| !is_parted_off(counted, index, model, end));
    let thread = match task {
        Task::BarThread(_) => super::super::bar_thread::above(project, index + 1, counted.parts, at_hand).pop().filter(|(at, _)| *at == index),
        _ => None,
    };
    // A thread that runs out over an end is cut into the stem there, however it is laid. One whose V
    // comes beside its thread into another is to be kept clear of that as any step.
    let mend = |stem: &Stem| {
        let [from, to] = all_along(stem);
        let runs_over = thread.as_ref().and_then(|(_, left)| {
            let (low, high) = left.ends()?;
            let over = [low.max(from), high.min(to)];
            (over[1] - over[0] > SAME_PLACE).then(|| 2.0 * left.furthest(over[0], over[1]))
        });
        runs_over.map_or("Keep this step clear of it.".to_string(), |root| format!("The thread runs on over it and leaves {} mm, as thick as its root.", hundredth(root)))
    };
    let line = |(model, end): (u32, End)| {
        let (stem, thick) = cut_into.iter().find(|(stem, _)| (stem.model, stem.end) == (model, end))?;
        let does = if end == End::Chuck { "drives the part" } else { "joins the part to what holds the bar's far end" };
        Some(format!("This step cuts into {}: only that stem {does}. {}", threads.said("stem", stem.name, (*thick, hundredth), stem.face), mend(stem)))
    };
    (ends.iter().copied().filter_map(line).collect(), ends)
}

/// What is said of the cuts past `all` the far stems, of those of a part the thinnest, where it is
/// thinner than [`THIN`]. Nothing of the ends already `said`, nor of one that is parted off above:
/// then its neck is what drives the bar. The parting off of that end itself is told nothing, for it
/// is to come after the profile.
fn past_thin<'p>(counted: &Counted, index: usize, cuts: &Cuts, all: &[Stem], threads: &Threads, said: &[(u32, End)], at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>) -> Vec<String> {
    let mut models: Vec<u32> = Vec::new();
    for stem in all {
        let its_parting = matches!(&counted.project.steps[index].task, Task::PartOff(off) if off.model == stem.model && off.end == End::Far);
        if stem.end == End::Far && !its_parting && !said.contains(&(stem.model, End::Far)) && !models.contains(&stem.model) {
            models.push(stem.model);
        }
    }
    let line = |model: u32| {
        let of_it = || all.iter().filter(move |stem| (stem.model, stem.end) == (model, End::Far));
        let past = |stem: &Stem, end: f64| cuts.come_into([end, f64::INFINITY], stem.sweeps);
        // Which count, and how thick they are, is asked only where something may be said.
        if !of_it().any(|stem| past(stem, stem.bar[1]) && (stem.least < THIN || threads.may_leave_under(THIN, all_along(stem)))) {
            return None;
        }
        let there: Vec<&Stem> = of_it().filter(|stem| counted.is_cut(stem.at)).collect();
        // Above a longer stem of the same part there is no material.
        let end = there.iter().map(|stem| stem.bar[1]).fold(f64::NEG_INFINITY, f64::max);
        let across = there.iter().filter_map(|stem| Some((*stem, stem.across(counted.project, at_hand)?)));
        let thick = across.map(|(stem, across)| (stem, across, threads.leave(across, all_along(stem))));
        let (stem, across, thick) = thick.min_by_key(|(_, _, thick)| hundredths(thick.across))?;
        if hundredths(thick.across) >= hundredths(THIN) || !past(stem, end) || is_parted_off(counted, index, model, End::Far) {
            return None;
        }
        // Above the thread is enough where the profile left enough.
        let above = match thick.thread {
            None => "it".to_string(),
            Some(thread) => {
                let first = if hundredths(across) < hundredths(THIN) { thread.min(stem.at) } else { thread };
                format!("\"{}\"", counted.project.steps[first].name)
            }
        };
        Some(format!("This step cuts past {}: only that stem drives the bar there. Move this step above {above}.", threads.said("stem", stem.name, (thick, hundredth), stem.face)))
    };
    models.into_iter().filter_map(line).collect()
}

/// How thick the stem is, where something is to be said of what the `cuts` do to it, of a
/// file through which the bar `stands_still` or not.
fn into<'p>(project: &Project, cuts: &Cuts, stem: &Stem, stands_still: bool, at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>) -> Option<f64> {
    // How thick it is is worked out only where something is cut there.
    if !cuts.come_into(all_along(stem), stem.sweeps) {
        return None;
    }
    let across = stem.across(project, at_hand)?;
    let another = |over: [f64; 2], radius: f64| cuts.come_into(over, radius) && !(stands_still && goes_on::from_the_part(cuts, over, stem.end, radius));
    let said = cuts.come_into(stem.bar, stem.least / 2.0) || another(stem.bar, across / 2.0) || another(stem.under, stem.least / 2.0);
    said.then_some(across)
}

/// Whether a step above step `index` that counts as cut parts the part `model` off at that
/// `end`: at the other one it still hangs on its stem.
fn is_parted_off(counted: &Counted, index: usize, model: u32, end: End) -> bool {
    (0..index).any(|at| matches!(&counted.project.steps[at].task, Task::PartOff(off) if off.model == model && off.end == end) && counted.is_cut(at))
}
