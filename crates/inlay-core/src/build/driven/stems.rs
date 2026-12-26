//! A cut into the stem that a lathe profile leaves at its part's low end: until the part is
//! parted off, only that stem drives it. It is said in the manner of the necks
//! ([`super`]).
//!
//! - **The stem** goes from where the profile's mills come nearest the chuck to the part's
//!   low end. It is as thick as what they leave there, which beside a square end is nearly
//!   the part's own thickness, and nowhere less than half of it ([`LowStem::least`]).
//! - **A flat on the part that runs out over the stem says nothing**: it goes as deep into
//!   the part beside its end, and leaves the stem no weaker than that. Nearer the axis than
//!   the stem that every profile keeps, half as far as the part reaches, it is said all the
//!   same.
//! - **The part's own turning says nothing**: a second profile of it cuts its own stem, and
//!   the parting off is there to cut it. Below that the part hangs on its neck.

use super::super::lathe::{hundredth, low_stems, LowStem};
use super::super::part_off::is_refused;
use super::super::turning_tasks::OnTheAxis;
use super::Cuts;
use crate::project::{Project, Task};

/// How far into the part a cut goes that is on the part and runs out over the stem, mm.
const ON_THE_PART: f64 = 1.0;
/// How wide a place along the bar is asked there, mm.
const PLACE: f64 = 0.06;
/// How near the axis a cut comes is found to so much, mm.
const FOUND: f64 = 0.005;

/// What is said of the `cuts` of step `index` into the stems that the profiles above it
/// leave, those `not_run` having no file to run. One line of each part: of the profiles
/// whose stem is cut into, one that gives a file before one that gives none.
pub(super) fn into_stems<'p>(project: &Project, index: usize, cuts: &Cuts, at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>, not_run: &[usize]) -> Vec<String> {
    let own = project.steps[index].task.turned_part();
    // Every one is asked by itself: none is taken for gone since another was cut thinner.
    let cut_into = low_stems(project, index, at_hand).into_iter().filter(|stem| Some(stem.model) != own);
    let mut cut_into: Vec<(LowStem, f64)> = cut_into.filter_map(|stem| Some((into(project, cuts, &stem, at_hand)?, stem))).map(|(across, stem)| (stem, across)).collect();
    cut_into.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut models: Vec<u32> = Vec::new();
    for (stem, _) in &cut_into {
        if !models.contains(&stem.model) {
            models.push(stem.model);
        }
    }
    models.retain(|model| !is_parted_off(project, index, *model, at_hand));
    let line = |model: u32| {
        let of_it = || cut_into.iter().filter(move |(stem, _)| stem.model == model);
        // Whether one gives a file is asked only of several: with one it is said anyway.
        let there = (of_it().count() > 1).then(|| of_it().find(|(stem, _)| stem.is_cut(project, at_hand, not_run))).flatten();
        let (stem, across) = there.or_else(|| of_it().next())?;
        Some(format!("This step cuts into the stem that \"{}\" above leaves, {} mm thick at {} mm from the bar's end in the chuck: only that stem drives the part. Keep this step clear of it.", stem.name, hundredth(*across), hundredth(stem.to)))
    };
    models.into_iter().filter_map(line).collect()
}

/// How thick the stem is, where something is to be said of what the `cuts` do to it.
fn into<'p>(project: &Project, cuts: &Cuts, stem: &LowStem, at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>) -> Option<f64> {
    let over = [stem.from, stem.to];
    // How thick it is is worked out only where something is cut there.
    if !cuts.come_into(over, stem.sweeps) {
        return None;
    }
    let across = stem.across(project, at_hand)?;
    let said = cuts.come_into(over, stem.least / 2.0) || (cuts.come_into(over, across / 2.0) && !runs_out(cuts, stem, across / 2.0));
    said.then_some(across)
}

/// Whether the `cuts`, which come nearer the axis than `radius` over the stem, are of a flat
/// on the part that runs out over it: as near the axis in the part beside its end.
fn runs_out(cuts: &Cuts, stem: &LowStem, radius: f64) -> bool {
    let (mut clear, mut comes) = (0.0, radius);
    while comes - clear > FOUND {
        let middle = (clear + comes) / 2.0;
        if cuts.come_into([stem.from, stem.to], middle) {
            comes = middle;
        } else {
            clear = middle;
        }
    }
    let at = stem.to + ON_THE_PART.min(stem.long / 2.0);
    cuts.come_into([at - PLACE / 2.0, at + PLACE / 2.0], comes + FOUND)
}

/// Whether a step above step `index` parts the part `model` off. One that is refused does
/// not.
fn is_parted_off<'p>(project: &Project, index: usize, model: u32, at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>) -> bool {
    (0..index).any(|at| {
        let step = &project.steps[at];
        matches!(&step.task, Task::PartOff(off) if off.model == model) && !project.is_suppressed(step) && !is_refused(project, at, at_hand)
    })
}
