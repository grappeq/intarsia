//! A step's own file is made once: a preview of the step takes the file the list keeps of
//! it, and the list takes the one a preview made ([`own_preview`]).
//!
//! - **What a file is kept by** ([`file_key`]) is all that its moves and its words hang on,
//!   but two things. The step's own text says most of it. What the steps beside it do to the
//!   file is said here: to what is cut ([`with_those_beside`]), and to the words alone
//!   ([`word`]).
//! - **The two things** are told again of a file that is taken, and are cheap to
//!   ([`told_now`]): its name, which counts the step's place in the list, and the note of
//!   what is cut otherwise than when the step was last generated.
//! - **Only the file a step has by itself** is shared. A pocket that clears only what is
//!   left, a step that stands on the stock and a facing that starts where the list has the
//!   material are made on the stock at their place, and are taken from the list elsewhere
//!   ([`super::listed_part_given`], [`super::starts_above_given`]). In a list that turns the
//!   bar in its cuts every step is shown out of the list ([`super::from_the_list`]), and what
//!   its file says hangs on whether other steps can be made. One asked for here all the same
//!   is built.
//! - **What the list says of a file beside it** (`not_run.rs`) is kept under other keys, and
//!   is no part of what is taken here.
//! - **What previews made is kept apart** ([`Made`]), so that nothing the list goes by is
//!   there before the list put it there. It holds one file a step at most, of the steps the
//!   project has, and a list taken through to its end lets go of it: what it could use, it
//!   keeps itself then.

use std::cell::RefCell;
use std::rc::Rc;

use super::{hash_of, is_rest, keys_of, own_part_key, Cache, Keys};
use crate::build::{self, Built, Part, Preview};
use crate::parts::Parts;
use crate::progress::{self, Stage};
use crate::project::{Project, Task};

/// What a build came to.
type Came<T> = Rc<Result<T, Vec<String>>>;

/// One of the files previews made: the step's id, what the file is kept by, and what the
/// build came to.
#[derive(Debug, Clone)]
struct One<T> {
    step: String,
    key: u64,
    came: Came<T>,
}

/// The files previews made since the list was last taken through.
#[derive(Debug, Default, Clone)]
pub(super) struct Made {
    files: Vec<One<Built>>,
    /// The plugs and the inserts, simulated on their boards as the list has them.
    plugs: Vec<One<Preview>>,
}

/// What was kept under `key`.
fn found<T>(among: &[One<T>], key: u64) -> Option<Came<T>> {
    among.iter().find(|one| one.key == key).map(|one| one.came.clone())
}

/// Keeps `came` in place of what was kept of the same step, and lets go what is of a step the
/// project does not have.
fn keep<T>(among: &mut Vec<One<T>>, project: &Project, step: &str, key: u64, came: Came<T>) {
    among.retain(|one| one.step != step && project.steps.iter().any(|has| has.id == one.step));
    among.push(One { step: step.to_string(), key, came });
}

impl Made {
    /// The file kept under `key`, as a build of step `index` now would give it.
    fn file(&self, project: &Project, index: usize, key: u64) -> Option<Came<Built>> {
        found(&self.files, key).and_then(|came| told_now(project, index, came))
    }

    /// The file of step `index` for the list, from a preview or built now, its first pass
    /// `standing` above the surface where the list says so.
    pub(super) fn file_or_built(&self, project: &Project, index: usize, key: u64, standing: Option<f64>, parts: &Parts) -> Came<Built> {
        self.file(project, index, key).unwrap_or_else(|| {
            progress::report(Stage::Build, index, project.steps.len());
            Rc::new(build::build_given(project, &project.steps[index].id, Part::Pocket, standing, None, parts))
        })
    }

    /// The second file of step `index` for the list, which takes `count` steps through, from a
    /// preview or built now.
    pub(super) fn plug_or_built(&self, project: &Project, index: usize, key: u64, count: usize) -> Came<Preview> {
        self.plug(key).unwrap_or_else(|| {
            progress::report(Stage::Plug, index, count);
            Rc::new(build::preview(project, &project.steps[index].id, Part::Plug))
        })
    }

    /// The second file kept under `key`, simulated, under the name it was made with: the list
    /// names each anew.
    fn plug(&self, key: u64) -> Option<Came<Preview>> {
        found(&self.plugs, key)
    }

    /// Lets go of all of it.
    pub(super) fn clear(&mut self) {
        self.files.clear();
        self.plugs.clear();
    }
}

/// The name of the file of step `index`, as a build gives it.
fn named(project: &Project, index: usize, part: Part) -> String {
    let step = &project.steps[index];
    let what = build::cut_label(step, part);
    build::project_file_name(project, index, &crate::turn::FileSide::of(project, index).label(&what, part == Part::Pocket))
}

/// The stock's file of step `index` kept from before, with its name and its notes as a build
/// now would give them. None where the notes cannot be told apart: it is then to be built.
fn told_now(project: &Project, index: usize, came: Came<Built>) -> Option<Came<Built>> {
    let Ok(built) = came.as_ref() else { return Some(came) };
    let (file_name, notes) = (named(project, index, Part::Pocket), build::noted_now(project, index, built)?);
    if file_name == built.file_name && notes == built.notes {
        return Some(came);
    }
    Some(Rc::new(Ok(Built { file_name, notes, ..built.clone() })))
}

/// The texts of the steps, `texts`, each with what the steps beside it do to its cuts:
///
/// - a facing of material above the surface is cut by the tools' rows for the material of
///   the inlay its shapes belong to ([`Project::cut_material`]), wherever in the list that is;
/// - a pocket on a piece of a split area runs out into what the pockets above it clear.
pub(super) fn with_those_beside(project: &Project, texts: Vec<String>) -> Vec<String> {
    let beside: Vec<String> = (0..texts.len())
        .map(|index| match project.steps[index].task {
            Task::Facing { above, above_auto, .. } if above_auto || above > 0.0 => {
                let lying = crate::turn::as_it_lies(project, index);
                let cut = lying.cut_material(&lying.steps[index], false);
                if *cut == project.base.material { String::new() } else { format!("|cut as {}", cut.key()) }
            }
            _ => build::may_run_out_into(project, index).iter().map(|&at| format!("|below {}", texts[at])).collect(),
        })
        .collect();
    texts.into_iter().zip(beside).map(|(text, beside)| text + &beside).collect()
}

/// The word the file of step `index` is kept by, beside its text: [`crate::turn::part_key`],
/// and in a list that turns the material what the turns have the file say, and why it is
/// refused where it is. Two lists may bring the material to lie the same by other turns, or
/// have cut it on an edge in one of them alone.
pub(super) fn word(project: &Project, index: usize) -> String {
    let word = crate::turn::part_key(project, index);
    let after = project.steps[index].task.cuts() && crate::turn::stretches(project)[index] > 0;
    let side = after.then(|| format!("|{:?}", crate::turn::FileSide::of(project, index)));
    word + &side.unwrap_or_default() + &refused(project, index)
}

/// Why step `index` of a list that turns the material is refused, as a text: empty where it
/// is not.
fn refused(project: &Project, index: usize) -> String {
    if !project.steps[index].task.cuts() || crate::turn::first_turn(project).is_none() {
        return String::new();
    }
    let refused = crate::turn::refusals(project, index);
    if refused.is_empty() { String::new() } else { format!("|{refused:?}") }
}

/// What the list keeps the file of step `index` by, with the numbers and the texts of
/// [`Keys`]; `on_the_stock`, whether it is one [`build::stands_on_the_stock`] says of.
pub(super) fn file_key(project: &Project, index: usize, (base, texts, at_hand, keys): (u64, &[String], &[Option<String>], &[u64]), on_the_stock: bool) -> u64 {
    let step = &project.steps[index];
    // A facing that takes something from the list hangs on what the
    // step's own key hangs on; any other part on itself alone.
    let listed = matches!(step.task, Task::Facing { above_auto: true, .. } | Task::Facing { margin_auto: true, .. });
    let word = word(project, index);
    // A pocket or a contour built on the stock hangs on it, which hangs on every step
    // above it, as its key does.
    if listed || is_rest(&step.task) || on_the_stock {
        hash_of(keys[index], &[&word])
    } else {
        own_part_key(base, &texts[index], &word, at_hand[index].as_deref())
    }
}

/// What the file of one part of step `index` is kept by in `cache`, where it is one the list
/// and a preview share. None for one that is built by itself.
fn shared_key(project: &Project, index: usize, part: Part, parts: &Parts) -> Option<u64> {
    let step = &project.steps[index];
    project.design.as_ref()?;
    let turns = || project.steps.iter().any(|step| step.task.cuts_while_turning() && !project.is_suppressed(step));
    if !step.task.cuts() || step.task.cuts_while_turning() || (project.base.held.on_axis() && turns()) {
        return None;
    }
    match part {
        Part::Pocket => {
            let from_the_list = matches!(step.task, Task::Facing { above_auto: true, .. });
            if from_the_list || is_rest(&step.task) || build::stands_on_the_stock(project, step) {
                return None;
            }
            let Keys { base, texts, at_hand, keys } = keys_of(project, parts);
            Some(file_key(project, index, (base, &texts, &at_hand, &keys), false))
        }
        Part::Plug => {
            let Keys { base, texts, at_hand, .. } = keys_of(project, parts);
            // The list makes it with no part at hand.
            (step.task.has_second_file() && at_hand[index].is_none()).then(|| plug_key(project, index, base, &texts[index]))
        }
    }
}

/// What the list keeps the second file of step `index` by, simulated: `text` is the step's.
pub(super) fn plug_key(project: &Project, index: usize, base: u64, text: &str) -> u64 {
    match refused(project, index) {
        none if none.is_empty() => hash_of(base, &[text]),
        refused => hash_of(base, &[text, &refused]),
    }
}

/// As [`build::preview_given`], and the same to the letter: the file of one part of a step,
/// simulated on a fresh board. The file is taken from `cache` where the list or a preview
/// before has made it, and is there for the list once it is made here. The cache is not held
/// while anything is built or simulated.
pub fn own_preview(project: &Project, step_id: &str, part: Part, cache: &RefCell<Cache>, parts: &Parts) -> Result<Preview, Vec<String>> {
    let at = project.steps.iter().position(|step| step.id == step_id);
    let Some((index, key)) = at.and_then(|index| Some((index, shared_key(project, index, part, parts)?))) else {
        return build::preview_given(project, step_id, part, parts);
    };
    match part {
        Part::Pocket => {
            let kept = {
                let cache = cache.borrow();
                let of_the_list = cache.builds.get(&key).cloned().and_then(|came| told_now(project, index, came));
                of_the_list.or_else(|| cache.made.file(project, index, key))
            };
            let came = kept.unwrap_or_else(|| {
                let came = Rc::new(build::build_given(project, step_id, part, None, None, parts));
                keep(&mut cache.borrow_mut().made.files, project, step_id, key, came.clone());
                came
            });
            Ok(build::preview_built((*came).clone()?))
        }
        Part::Plug => {
            let kept = {
                let cache = cache.borrow();
                cache.plugs.get(&key).cloned().or_else(|| cache.made.plug(key))
            };
            let came = kept.unwrap_or_else(|| {
                let came = Rc::new(build::preview_given(project, step_id, part, parts));
                keep(&mut cache.borrow_mut().made.plugs, project, step_id, key, came.clone());
                came
            });
            let mut preview = (*came).clone()?;
            preview.built.file_name = named(project, index, part);
            Ok(preview)
        }
    }
}

#[cfg(test)]
mod tests;
