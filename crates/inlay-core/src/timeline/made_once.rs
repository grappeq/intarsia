//! A step's own file is made once: a preview of the step takes the file the list keeps of
//! it, and the list takes the one a preview made ([`own_preview`]).
//!
//! - **A file goes from the one to the other only within one project.** Beside each is kept
//!   what project it was built for, as a number ([`of_project`]): all of it that is cut or
//!   said, every step in its place, and which parts were at hand. A file built before an edit
//!   is built anew for a preview after it, though the list still keeps it. So a preview is as
//!   built now whatever a build reads, and does not lean on the list's keys. The one thing
//!   the number leaves out is when the step was last generated, which changes only a note,
//!   and that is told again ([`told_now`]).
//! - **What the list keeps a file by** ([`file_key`]) is by step, so that an edit has only
//!   the steps built anew that it touches. The step's own text says most of it, with what its
//!   levels come to ([`crate::heights::hangs_on`]). What the steps beside it do to the file
//!   is said here: to what is cut ([`with_those_beside`]), and to the words alone ([`word`]).
//! - **Only the file a step has by itself** is shared ([`is_shared`]). A pocket that clears
//!   only what is left, a step that stands on the stock and a facing that starts where the
//!   list has the material are made on the stock at their place, and are taken from the list
//!   elsewhere ([`super::listed_part_given`], [`super::starts_above_given`]). In a list that
//!   turns the bar in its cuts every step is shown out of the list ([`super::from_the_list`]),
//!   and what its file says hangs on whether other steps can be made. One asked for here all
//!   the same is built.
//! - **What the list says of a file beside it** (`not_run.rs`) is kept under other keys, and
//!   is no part of what is taken here.
//! - **What previews made is kept apart** ([`Made`]), so that nothing the list goes by is
//!   there before the list put it there. It is the last pocket and the last plug alone, and
//!   the very ones the page's preview holds, not a copy: a large one is hundreds of megabytes.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use super::{hash_of, is_rest, keys_of, own_part_key, Cache, Keys};
use crate::build::{self, Built, Part, Preview};
use crate::parts::Parts;
use crate::progress::{self, Stage};
use crate::project::{Project, Step, Task};
use crate::stick_out::AsBuilt;

/// What a build came to.
type Came<T> = Rc<Result<T, Vec<String>>>;

/// The file a preview made last: the step's id, the project it was built for, and what it
/// came to. The list takes a pocket's as it was before it was simulated.
#[derive(Debug, Clone)]
struct Last {
    step: String,
    of: u64,
    as_built: Option<AsBuilt>,
    came: Result<Rc<Preview>, Vec<String>>,
}

/// What each file at hand was built for, and the files previews made last.
#[derive(Debug, Default, Clone)]
pub(super) struct Made {
    /// The project the list is taken through ([`of_project`]).
    pub(super) now: u64,
    /// The project each file the list keeps was built for, by the key the list has it under.
    /// Only of the files that are shared: one with none is never taken.
    built_for: HashMap<u64, u64>,
    pocket: Option<Last>,
    plug: Option<Last>,
}

/// The number of `project` with `parts` at hand: another for each thing that is cut or said
/// otherwise in it, and the same whenever its steps were last generated.
pub(super) fn of_project(project: &Project, parts: &Parts) -> u64 {
    let cut = Project {
        steps: project.steps.iter().map(|step| Step { from_model: step.from_model.as_ref().map(|tie| tie.as_cut()), ..step.clone() }).collect(),
        ..project.clone()
    };
    let models = project.design.iter().flat_map(|design| &design.models);
    let at_hand: String = models.map(|model| if parts.of(model).is_some() { "|here".to_string() } else { format!("|{}", parts.why_not(model)) }).collect();
    hash_of(0, &[&serde_json::to_string(&cut).unwrap_or_default(), &at_hand])
}

impl Made {
    fn last(&mut self, part: Part) -> &mut Option<Last> {
        match part {
            Part::Pocket => &mut self.pocket,
            Part::Plug => &mut self.plug,
        }
    }

    /// What a preview made last of the part of `step`, where it was built for the project
    /// numbered `of`.
    fn found(&self, step: &str, part: Part, of: u64) -> Option<&Last> {
        let last = match part {
            Part::Pocket => &self.pocket,
            Part::Plug => &self.plug,
        };
        last.as_ref().filter(|last| last.step == step && last.of == of)
    }

    /// The file of step `index` for the list, which keeps it under `key`: from a preview, or
    /// built now, its first pass `standing` above the surface where the list says so.
    pub(super) fn file_or_built(&mut self, project: &Project, index: usize, key: u64, standing: Option<f64>, parts: &Parts) -> Came<Built> {
        self.built_for.insert(key, self.now);
        let step = &project.steps[index].id;
        let made = self.found(step, Part::Pocket, self.now).and_then(|last| match &last.came {
            Ok(preview) => last.as_built.as_ref()?.again(&preview.built).and_then(|built| told_now(project, index, built)).map(Ok),
            Err(why) => Some(Err(why.clone())),
        });
        Rc::new(made.unwrap_or_else(|| {
            progress::report(Stage::Build, index, project.steps.len());
            build::build_given(project, step, Part::Pocket, standing, None, parts)
        }))
    }

    /// The second file of step `index` for the list, which takes `count` steps through and
    /// keeps it under `key`: from a preview, or built now.
    pub(super) fn plug_or_built(&mut self, project: &Project, index: usize, key: u64, count: usize) -> Came<Preview> {
        self.built_for.insert(key, self.now);
        let step = &project.steps[index].id;
        let made = self.found(step, Part::Plug, self.now);
        Rc::new(made.map(|last| last.came.clone().map(|preview| (*preview).clone())).unwrap_or_else(|| {
            progress::report(Stage::Plug, index, count);
            build::preview(project, step, Part::Plug)
        }))
    }

    /// Lets go of what is said of the files the list does not keep any more, and, taken
    /// through to its `end`, of what previews made: what it could use it keeps itself.
    pub(super) fn let_go(&mut self, builds: &HashSet<u64>, plugs: &HashSet<u64>, end: bool) {
        self.built_for.retain(|key, _| builds.contains(key) || plugs.contains(key));
        if end {
            (self.pocket, self.plug) = (None, None);
        }
    }
}

/// The stock's file of step `index`, `built` for the project as it is, with the note of what
/// is cut otherwise than when the step was last generated as a build now would have it. None
/// where the notes cannot be told apart: it is then to be built.
fn told_now(project: &Project, index: usize, built: Built) -> Option<Built> {
    Some(Built { notes: build::noted_now(project, index, &built)?, ..built })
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

/// Whether the file of one part of step `index` is one the list makes as a preview does, by
/// itself, and the two share.
fn is_shared(project: &Project, index: usize, part: Part, parts: &Parts) -> bool {
    let step = &project.steps[index];
    let turns = || project.steps.iter().any(|step| step.task.cuts_while_turning() && !project.is_suppressed(step));
    if project.design.is_none() || !step.task.cuts() || step.task.cuts_while_turning() || (project.base.held.on_axis() && turns()) {
        return false;
    }
    match part {
        Part::Pocket => {
            let from_the_list = matches!(step.task, Task::Facing { above_auto: true, .. });
            !from_the_list && !is_rest(&step.task) && !build::stands_on_the_stock(project, step)
        }
        // The list makes it with no part at hand.
        Part::Plug => step.task.has_second_file() && crate::parts::at_hand_key(project, step, parts).is_none(),
    }
}

/// What the list keeps the second file of step `index` by, simulated: `text` is the step's.
pub(super) fn plug_key(project: &Project, index: usize, base: u64, text: &str) -> u64 {
    match refused(project, index) {
        none if none.is_empty() => hash_of(base, &[text]),
        refused => hash_of(base, &[text, &refused]),
    }
}

/// The file of one part of step `index` that the list keeps in `cache`, simulated, where it
/// was built for the very project numbered `of`.
fn of_the_list(project: &Project, index: usize, part: Part, cache: &RefCell<Cache>, parts: &Parts, of: u64) -> Option<Result<Rc<Preview>, Vec<String>>> {
    // Most often there is none, and the keys are not worked out for that.
    if !cache.borrow().made.built_for.values().any(|built_for| *built_for == of) {
        return None;
    }
    let Keys { base, texts, at_hand, keys } = keys_of(project, parts);
    let key = match part {
        Part::Pocket => file_key(project, index, (base, &texts, &at_hand, &keys), false),
        Part::Plug => plug_key(project, index, base, &texts[index]),
    };
    if cache.borrow().made.built_for.get(&key) != Some(&of) {
        return None;
    }
    match part {
        Part::Pocket => {
            let came = cache.borrow().builds.get(&key).cloned()?;
            match came.as_ref() {
                Ok(built) => told_now(project, index, built.clone()).map(|built| Ok(Rc::new(build::preview_built(built)))),
                Err(why) => Some(Err(why.clone())),
            }
        }
        Part::Plug => {
            let came = cache.borrow().plugs.get(&key).cloned()?;
            Some((*came).clone().map(Rc::new))
        }
    }
}

/// As [`build::preview_given`], and the same to the letter: the file of one part of a step,
/// simulated on a fresh board. The file is taken from `cache` where the list has built it for
/// this very project, or a preview before has, and is there for the list once it is made
/// here. The cache is not held while anything is built or simulated.
pub fn own_preview(project: &Project, step_id: &str, part: Part, cache: &RefCell<Cache>, parts: &Parts) -> Result<Rc<Preview>, Vec<String>> {
    let at = project.steps.iter().position(|step| step.id == step_id);
    let Some(index) = at.filter(|index| is_shared(project, *index, part, parts)) else {
        // One asked for before is not held beside it.
        *cache.borrow_mut().made.last(part) = None;
        return build::preview_given(project, step_id, part, parts).map(Rc::new);
    };
    let of = of_project(project, parts);
    if let Some(came) = of_the_list(project, index, part, cache, parts, of) {
        *cache.borrow_mut().made.last(part) = None;
        return came;
    }
    let before = cache.borrow().made.found(step_id, part, of).cloned();
    let noted = |preview: &Rc<Preview>| if part == Part::Pocket { build::noted_now(project, index, &preview.built) } else { Some(preview.built.notes.clone()) };
    let last = match before {
        Some(Last { came: Ok(preview), as_built, .. }) if noted(&preview).is_some() => {
            let notes = noted(&preview).unwrap_or_default();
            let told = if notes == preview.built.notes { preview } else { Rc::new(Preview { built: Built { notes, ..preview.built.clone() }, ..(*preview).clone() }) };
            Last { step: step_id.to_string(), of, as_built, came: Ok(told) }
        }
        Some(Last { came: Err(why), .. }) => return Err(why),
        _ => {
            let built = build::build_given(project, step_id, part, None, None, parts);
            let as_built = built.as_ref().ok().filter(|_| part == Part::Pocket).map(AsBuilt::of);
            Last { step: step_id.to_string(), of, as_built, came: built.map(|built| Rc::new(build::preview_built(built))) }
        }
    };
    let came = last.came.clone();
    *cache.borrow_mut().made.last(part) = Some(last);
    came
}

#[cfg(test)]
mod tests;
