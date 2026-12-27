//! A step that turns the bar and whose file is not to be run, as the list finds once it has
//! cut the stock with it: a holder that would hit the bar, a rapid through material. The user
//! leaves that file out.
//!
//! - **The stock is still cut with such a file**, as with that of any step that has a
//!   problem. So what is found of the steps below it, a holder that hits among it, takes its
//!   material as gone. Each step below that cuts says so ([`as_if_cut`]), and that one is to
//!   be mended first. It is a warning and no problem: a step is not to be run for its own
//!   problems alone. A step that is refused cut nothing, and what is found below it is right.
//!   One without a problem whose file the lock holds back is said by [`super::held_back`].
//! - **It does not count as cut** (`build/counts.rs`, where that is judged, and beside it
//!   whether the stock was cut with it): the steps below are told so of it as of one that is
//!   refused. It left no neck and no stem, the bar past its part still stands, and a parting
//!   off parted nothing.
//! - **A profile above a parting off** leaves it to that to say what a neck covers of the
//!   part. Where that is refused, or its file is not to be run, the profile says it itself
//!   (`build/lathe.rs`, `covered`).
//! - **It is found after the files of a run are made**: they are joined before the first is
//!   cut. So what the steps below warn of is worked out again then. Their moves hang on
//!   nothing of it, and nothing is joined or cut again. Where no step that turns the bar has
//!   such a file, and no parting off is refused, nothing is done.
//! - **Any problem counts**, whatever its kind, and a step that the list made and could not
//!   cut. So does a bit that no seating works for in the profile's own file where the list
//!   puts that on another step, which asks more of it.
//! - **Every file given out comes from here**: the list's, one saved for some of its steps
//!   ([`super::export_given`]) and a step shown by itself ([`super::from_the_list`]) take the
//!   steps' files as the list has them.
//! - **What a step was told is kept** by which steps are not to be run, beside its
//!   file as it was made.

use std::rc::Rc;

use super::{hash_of, is_rest, own_part_key, Pass, StepRun, StockFile};
use crate::build::counts::{counts_as_cut, in_the_stock};
use crate::build::{self, Built};
use crate::progress::{self, Stage};
use crate::project::Task;

/// The names of steps in a sentence: `"A"`, `"A" and "B"`, `"A", "B" and "C"`.
pub(super) fn quoted(names: &[&str]) -> String {
    let quoted: Vec<String> = names.iter().map(|name| format!("\"{name}\"")).collect();
    match quoted.as_slice() {
        [others @ .., last] if !others.is_empty() => format!("{} and {last}", others.join(", ")),
        one => one.concat(),
    }
}

/// What a step says below those named that turn the bar and whose files are not to be run.
fn as_if_cut(names: &[&str]) -> String {
    let named = quoted(names);
    if names.len() > 1 {
        format!("{named} above have problems, and this step was checked as if their files had been cut. Mend those steps first.")
    } else {
        format!("{named} above has a problem, and this step was checked as if its file had been cut. Mend that step first.")
    }
}

impl Pass<'_> {
    /// What the file of step `index` is kept by.
    pub(super) fn build_key(&self, index: usize) -> u64 {
        let step = &self.project.steps[index];
        // A facing that takes something from the list hangs on what the
        // step's own key hangs on; any other part on itself alone.
        let listed = matches!(step.task, Task::Facing { above_auto: true, .. } | Task::Facing { margin_auto: true, .. });
        let word = crate::turn::part_key(self.project, index);
        // A pocket or a contour built on the stock hangs on it, which hangs on every step
        // above it, as its key does.
        if listed || is_rest(&step.task) || self.stands[index] {
            hash_of(self.keys[index], &[&word])
        } else {
            own_part_key(self.base, &self.texts[index], &word, self.at_hand[index].as_deref())
        }
    }

    /// Once all of the list is cut: has the steps below one whose file is not to be run say
    /// so, and warn of the bar that a lathe profile leaves standing then; and has a profile
    /// say what its neck covers where the parting off below it does not. In their own files
    /// and in those of the list. `steps` are those of the list from its first.
    pub(super) fn warn_below_files_not_to_run(&mut self, steps: &mut [StepRun], files: &mut [StockFile]) {
        let project = self.project;
        let task = |index: usize| &project.steps[index].task;
        let places = |wanted: &dyn Fn(usize) -> bool| -> Vec<usize> { (0..steps.len()).filter(|&index| task(index).cuts_while_turning() && wanted(index)).collect() };
        // A step that gives no file was known to as those below it were built. Of one below
        // it nothing was.
        let not_counted = places(&|index| steps[index].part.is_some() && !counts_as_cut(&steps[index]));
        let not_run: Vec<usize> = not_counted.iter().copied().filter(|&at| matches!(steps[at].part.as_deref(), Some(Ok(_)))).collect();
        let cut = places(&|index| in_the_stock(&steps[index]) && !counts_as_cut(&steps[index]));
        let parts_off = |at: usize, model: u32| matches!(task(at), Task::PartOff(off) if off.model == model);
        let mut changed: Vec<usize> = Vec::new();
        for index in 0..steps.len() {
            let Some(part) = steps[index].part.clone().filter(|part| part.is_ok()) else { continue };
            let mut left_out: Vec<usize> = not_run.iter().copied().filter(|&at| at < index).collect();
            if let Some(lathe) = task(index).all_round() {
                left_out.extend(not_counted.iter().copied().filter(|&at| at > index && parts_off(at, lathe.model)));
            }
            let as_if: Vec<usize> = if in_the_stock(&steps[index]) { cut.iter().copied().filter(|&at| at < index).collect() } else { Vec::new() };
            if left_out.is_empty() && as_if.is_empty() {
                continue;
            }
            let ids = |of: &[usize]| of.iter().map(|&at| project.steps[at].id.as_str()).collect::<Vec<_>>().join("\n");
            let key = hash_of(self.build_key(index), &["files not to run", &ids(&left_out), &ids(&as_if)]);
            self.used_builds.insert(key);
            let told = self.cache.builds.entry(key).or_insert_with(|| {
                progress::report(Stage::Build, index, project.steps.len());
                let own = part.as_ref().as_ref().ok();
                let again = own.filter(|_| !left_out.is_empty()).and_then(|built| build::below_not_run(project, index, built, self.parts, &left_out));
                if as_if.is_empty() {
                    return again.map_or_else(|| part.clone(), |again| Rc::new(Ok(again)));
                }
                let Some(mut told) = again.or_else(|| own.cloned()) else { return part.clone() };
                let names: Vec<&str> = as_if.iter().map(|&at| project.steps[at].name.as_str()).collect();
                told.warnings.insert(0, as_if_cut(&names));
                Rc::new(Ok(told))
            });
            if !Rc::ptr_eq(told, &part) {
                steps[index].part = Some(told.clone());
                changed.extend(steps[index].file.filter(|file| !changed.contains(file)));
            }
        }
        for file in changed {
            let Some(joined) = &mut files[file].built else { continue };
            let of_it = steps.iter().zip(&project.steps).filter(|(went, _)| went.file == Some(file));
            let parts: Vec<(&str, &Built)> = of_it.filter_map(|(went, step)| Some((step.name.as_str(), went.part.as_deref()?.as_ref().ok()?))).collect();
            joined.warnings = build::joined_warnings(project, &parts);
            joined.left_standing = build::joined_standing(&parts);
        }
        // How a part hangs is told of the partings off that count alone.
        for (at, file) in files.iter_mut().enumerate() {
            let Some(joined) = file.built.as_mut().filter(|joined| !joined.parted.is_empty()) else { continue };
            let counted = steps.iter().filter(|went| went.file == Some(at) && counts_as_cut(went));
            joined.parted = counted.filter_map(|went| went.part.as_deref()?.as_ref().ok()).flat_map(|built| built.parted.clone()).collect();
        }
    }
}

// Tried in `build/tests/not_run_by_the_list.rs` and `build/tests/checked_as_if_cut.rs`, beside
// those of a profile with no file.
#[cfg(test)]
impl super::Cache {
    /// What is kept of step `index` of a list taken through, to be changed: its problems and
    /// what it asked of the holder.
    pub(crate) fn kept_of(&mut self, project: &crate::project::Project, parts: &crate::parts::Parts, index: usize) -> (&mut Vec<crate::sim::SimProblem>, &mut Vec<crate::stick_out::Held>) {
        let kept = self.outcomes.get_mut(&super::keys_of(project, parts).keys[index]).unwrap();
        (&mut kept.problems, &mut kept.leasts)
    }

    /// Changes each file kept of the step called `name` into one that says no angle of the
    /// 4th axis, as a file made wrong would be, and takes what every step came to out: the
    /// list then runs with it as it is, and the step cuts nothing.
    pub(crate) fn no_angle_said(&mut self, name: &str) {
        let mut changed = 0;
        for built in self.builds.values_mut().filter_map(|built| Rc::make_mut(built).as_mut().ok()).filter(|built| built.program.name.ends_with(&format!(" - {name}"))) {
            built.program.moves.retain(|m| !matches!(m, crate::toolpath::Move::Turn { .. }));
            (built.interpreted.turns, built.interpreted.turning, built.interpreted.called_back) = Default::default();
            changed += 1;
        }
        assert!(changed > 0, "{:?}", self.builds.values().map(|built| built.as_ref().as_ref().map(|built| &built.program.name)).collect::<Vec<_>>());
        self.outcomes.clear();
    }

    /// How many files of steps are kept.
    pub(crate) fn files_kept(&self) -> usize {
        self.builds.len()
    }
}
