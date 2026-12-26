//! Whether a lathe profile gives a file once its moves are made, for the steps below it.
//! Making them takes as long as building the step, and in a list that has just been done:
//! the last few answers are kept, by all that they hang on.

use std::cell::RefCell;
use std::hash::{DefaultHasher, Hash, Hasher};

use super::super::turning_tasks::{Lathe, OnTheAxis};
use super::made;
use crate::project::{PlacedModel, Project};

/// How many answers are kept: of so many profiles in one list.
const KEPT: usize = 16;

thread_local! {
    static KNOWN: RefCell<Vec<(u64, bool)>> = const { RefCell::new(Vec::new()) };
    /// How often the moves of a profile were made only to be asked.
    #[cfg(test)]
    pub(in super::super) static MADE_TO_ASK: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// All that the file of the profile at `index` hangs on: the project without the steps
/// below it, and its part.
fn key(project: &Project, index: usize, part: &OnTheAxis) -> u64 {
    let mut above = project.clone();
    above.steps.truncate(index + 1);
    let mut hasher = DefaultHasher::new();
    serde_json::to_string(&above).unwrap_or_default().hash(&mut hasher);
    part.triangles.iter().flatten().flatten().for_each(|v| v.to_bits().hash(&mut hasher));
    hasher.finish()
}

/// Keeps whether the profile at `index` came to a file as it was built.
pub(super) fn keep(project: &Project, index: usize, part: &OnTheAxis, given: bool) {
    kept_as(key(project, index, part), given);
}

fn kept_as(key: u64, given: bool) {
    KNOWN.with_borrow_mut(|known| {
        known.retain(|(of, _)| *of != key);
        known.push((key, given));
        if known.len() > KEPT {
            known.remove(0);
        }
    });
}

/// Whether the profile at `index` of the part `placed`, at hand as `part`, gives a file.
pub(super) fn given(project: &Project, index: usize, task: &Lathe, placed: &PlacedModel, part: &OnTheAxis) -> bool {
    let key = key(project, index, part);
    if let Some(given) = KNOWN.with_borrow(|known| known.iter().find(|(of, _)| *of == key).map(|(_, given)| *given)) {
        return given;
    }
    #[cfg(test)]
    MADE_TO_ASK.set(MADE_TO_ASK.get() + 1);
    let given = made(project, index, task, placed, part, &[]).and_then(|made| made.turned.built(made.of_it)).is_ok();
    kept_as(key, given);
    given
}
