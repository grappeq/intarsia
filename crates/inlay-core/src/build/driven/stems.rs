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
//! - **The part's own turning says nothing**: a second profile of it cuts its own stems, and
//!   the parting off at that end is there to cut it. Below that the part hangs on its neck there,
//!   or is free. A profile on picked faces cuts no stem, and is told of one as any other step is.

use super::super::counts::Counted;
use super::super::lathe::{hundredth, stems, Stem};
use super::super::turning_tasks::{End, OnTheAxis};
use super::{goes_on, Cuts};
use crate::project::{Project, Task};

/// What is said of the `cuts` of step `index` into the stems that the profiles above it
/// leave, those that count as cut. One line of each end of a part, of the thinnest stem there.
pub(super) fn into_stems<'p>(counted: &Counted, index: usize, cuts: &Cuts, at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>) -> Vec<String> {
    let project = counted.project;
    let task = &project.steps[index].task;
    let turns = task.cuts_while_turning();
    // A profile on picked faces cuts no stem of its own.
    let own = |stem: &Stem| match task {
        Task::PartOff(off) => off.model == stem.model && off.end == stem.end,
        _ => task.all_round().is_some_and(|lathe| lathe.model == stem.model),
    };
    // Every one is asked by itself: none is taken for gone since another was cut thinner.
    let cut_into = stems(counted, index, at_hand).into_iter().filter(|stem| !own(stem));
    let mut cut_into: Vec<(Stem, f64)> = cut_into.filter_map(|stem| Some((into(project, cuts, &stem, !turns, at_hand)?, stem))).map(|(across, stem)| (stem, across)).collect();
    // Whether one counts is asked only of those that something would be said of.
    cut_into.retain(|(stem, _)| counted.is_cut(stem.at));
    // To the hundredth that is said, so that two alike keep the order of the bar.
    cut_into.sort_by_key(|(_, across)| (across * 100.0).round() as i64);
    let mut ends: Vec<(u32, End)> = Vec::new();
    for (stem, _) in &cut_into {
        if !ends.contains(&(stem.model, stem.end)) {
            ends.push((stem.model, stem.end));
        }
    }
    ends.retain(|&(model, end)| !is_parted_off(counted, index, model, end));
    let line = |(model, end): (u32, End)| {
        let (stem, across) = cut_into.iter().find(|(stem, _)| (stem.model, stem.end) == (model, end))?;
        let does = if end == End::Chuck { "drives the part" } else { "joins the part to what holds the bar's far end" };
        Some(format!("This step cuts into the stem that \"{}\" above leaves, {} mm thick at {} mm from the jaws' tips: only that stem {does}. Keep this step clear of it.", stem.name, hundredth(*across), hundredth(stem.face)))
    };
    ends.into_iter().filter_map(line).collect()
}

/// How thick the stem is, where something is to be said of what the `cuts` do to it, of a
/// file through which the bar `stands_still` or not.
fn into<'p>(project: &Project, cuts: &Cuts, stem: &Stem, stands_still: bool, at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>) -> Option<f64> {
    // How thick it is is worked out only where something is cut there.
    if !cuts.come_into([stem.bar[0].min(stem.under[0]), stem.bar[1].max(stem.under[1])], stem.sweeps) {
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
