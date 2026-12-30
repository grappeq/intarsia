//! A cut into the stem that a lathe profile leaves at its part's low end: until the part is
//! parted off, only that stem drives it. It is said in the manner of the necks
//! ([`super`]).
//!
//! - **The stem** goes from where the profile's mills come nearest the chuck to the part's
//!   low end. It is as thick as what they leave there, which beside a square end is nearly
//!   the part's own thickness, and nowhere less than half of it ([`LowStem::least`]).
//! - **A flat on the part that runs out over the stem says nothing**: it is one cut that
//!   goes on from the part, no deeper than there, and leaves the stem no weaker than that
//!   ([`goes_on`]). Nearer the axis than the stem that every profile keeps, half as far as
//!   the part reaches, it is said all the same. Of a step that turns the bar no cut is one.
//! - **Over a dome or a cone's tip the stem goes on** to where the part comes out of it
//!   ([`LowStem::held`]). There it stands as thick as every profile keeps it, and a cut into
//!   it is said but for one that goes on from the part.
//! - **The part's own turning says nothing**: a second profile of it cuts its own stem, and
//!   the parting off is there to cut it. Below that the part hangs on its neck. A profile on
//!   picked faces cuts no stem, and is told of one as any other step is.

use super::super::counts::Counted;
use super::super::lathe::{hundredth, low_stems, LowStem};
use super::super::turning_tasks::{End, OnTheAxis};
use super::{goes_on, Cuts};
use crate::project::{Project, Task};

/// What is said of the `cuts` of step `index` into the stems that the profiles above it
/// leave, those that count as cut. One line of each part, of the thinnest stem.
pub(super) fn into_stems<'p>(counted: &Counted, index: usize, cuts: &Cuts, at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>) -> Vec<String> {
    let project = counted.project;
    let task = &project.steps[index].task;
    let turns = task.cuts_while_turning();
    // A profile on picked faces cuts no stem of its own.
    let own = task.turned_part().filter(|_| task.all_round().is_some() || matches!(task, Task::PartOff(off) if off.end == End::Chuck));
    // Every one is asked by itself: none is taken for gone since another was cut thinner.
    let cut_into = low_stems(counted, index, at_hand).into_iter().filter(|stem| Some(stem.model) != own);
    let mut cut_into: Vec<(LowStem, f64)> = cut_into.filter_map(|stem| Some((into(project, cuts, &stem, !turns, at_hand)?, stem))).map(|(across, stem)| (stem, across)).collect();
    // Whether one counts is asked only of those that something would be said of.
    cut_into.retain(|(stem, _)| counted.is_cut(stem.at));
    cut_into.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut models: Vec<u32> = Vec::new();
    for (stem, _) in &cut_into {
        if !models.contains(&stem.model) {
            models.push(stem.model);
        }
    }
    models.retain(|model| !is_parted_off(counted, index, *model));
    let line = |model: u32| {
        let (stem, across) = cut_into.iter().find(|(stem, _)| stem.model == model)?;
        Some(format!("This step cuts into the stem that \"{}\" above leaves, {} mm thick at {} mm from the jaws' tips: only that stem drives the part. Keep this step clear of it.", stem.name, hundredth(*across), hundredth(stem.to)))
    };
    models.into_iter().filter_map(line).collect()
}

/// How thick the stem is, where something is to be said of what the `cuts` do to it, of a
/// file through which the bar `stands_still` or not.
fn into<'p>(project: &Project, cuts: &Cuts, stem: &LowStem, stands_still: bool, at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>) -> Option<f64> {
    let over = [stem.from, stem.to];
    // How thick it is is worked out only where something is cut there.
    if !cuts.come_into([stem.from, stem.held], stem.sweeps) {
        return None;
    }
    let across = stem.across(project, at_hand)?;
    let another = |over: [f64; 2], radius: f64| cuts.come_into(over, radius) && !(stands_still && goes_on::from_the_part(cuts, over, radius));
    let said = cuts.come_into(over, stem.least / 2.0) || another(over, across / 2.0) || another([stem.to, stem.held], stem.least / 2.0);
    said.then_some(across)
}

/// Whether a step above step `index` that counts as cut parts the part `model` off by the
/// chuck: at its far end parted off it still hangs on its stem.
fn is_parted_off(counted: &Counted, index: usize, model: u32) -> bool {
    (0..index).any(|at| matches!(&counted.project.steps[at].task, Task::PartOff(off) if off.model == model && off.end == End::Chuck) && counted.is_cut(at))
}
