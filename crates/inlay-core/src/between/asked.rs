//! What a step asks of the parts beyond what they have (`crate::asked`), as
//! the side it is cut from sees them.
//!
//! Before the first turn, as it always was: the step's bevels and rings of
//! the project, on the stock as the material first lies. After a turn, of
//! the project as the material lies at the step ([`crate::turn::as_it_lies`]):
//! the step's shapes where the side up has them, its depths below the face
//! now up, held against the parts as that side sees them and the stock of
//! that side, cell for cell on the one sheet; then kept as
//! [`crate::asked::Asked`] keeps the face up, so that every later check from
//! that face, and the end of the list, reads them where they lie then.

use std::borrow::Cow;
use std::rc::Rc;

use crate::against::ModelMap;
use crate::asked::{bevels_of, rings_of, Asked};
use crate::project::{Project, Task};
use crate::sim::HeightMap;

/// Whether step `index` is of a kind that can ask anything of a part: a
/// chamfer or a thread tied to one.
pub(crate) fn asks(project: &Project, index: usize) -> bool {
    project
        .steps
        .get(index)
        .is_some_and(|step| step.from_model.is_some() && matches!(step.task, Task::Chamfer { .. } | Task::Thread { .. }))
}

/// Takes in what step `index` of `project` asks of the parts `checked`, as
/// the step's side sees them, once it has cut the stock to `stock`, the
/// stock of that side: see `Pass::ask` in the timeline. `before` is the stock
/// over each part checked before the step, in the order of `checked`.
pub(crate) fn take_in(project: &Project, index: usize, stock: &HeightMap, checked: &[(u32, &str, &ModelMap)], before: &[Option<Vec<f32>>], asked: &mut Rc<Asked>) {
    // Only a chamfer or a thread tied to a part asks anything
    // ([`bevels_of`], [`rings_of`]): no other step has the project as it
    // lies made for it.
    if !asks(project, index) {
        return;
    }
    let after = crate::turn::stretches(project).get(index).is_some_and(|stretch| *stretch > 0);
    let lying = if after { crate::turn::as_it_lies(project, index) } else { Cow::Borrowed(project) };
    let Some(step) = lying.steps.get(index) else {
        return;
    };
    let bevels = bevels_of(&lying, step);
    let rings = rings_of(&lying, step);
    if bevels.is_empty() && rings.is_empty() {
        return;
    }
    let part = |model: u32| checked.iter().find(|(id, _, _)| *id == model).map(|(_, _, map)| *map);
    // The stock as it stood before the step, over each part.
    let earlier = |model: u32, ix: usize, iy: usize| {
        let k = checked.iter().position(|(id, _, _)| *id == model)?;
        let window = checked[k].2.window();
        let heights = before.get(k)?.as_ref()?;
        let (i, j) = (ix.checked_sub(window.x0)?, iy.checked_sub(window.y0)?);
        (i < window.w && j < window.h).then(|| heights[j * window.w + i])
    };
    let mut seen = Asked::default();
    let into = if after { &mut seen } else { Rc::make_mut(asked) };
    if !bevels.is_empty() {
        into.add(&bevels, stock, part);
    }
    if !rings.is_empty() {
        into.add_rings(&rings, stock, part, earlier);
    }
    if after {
        let lie = crate::turn::lies(project)[index];
        Rc::make_mut(asked).add_seen(&seen, lie, stock.nx, stock.ny);
    }
}
