//! What a tied pocket on an earlier side cleared of a part's shapes, for a
//! piece of a split area to run out into through its mouth (see
//! [`super::mouths`]).
//!
//! A step after a turn is built from the project as the material then lies
//! ([`crate::turn::as_it_lies`]): the steps of the other sides are left out
//! of it, and so are the part's shapes of the faces not up. So the shapes an
//! earlier side cleared are worked out here from the list as a whole, which
//! [`in_the_list`] keeps at hand while the step is built:
//!
//! - **Each built as its own side has it**: the project as the material lay
//!   for that step, the shape's depths below the face then up, what that
//!   step's tools leave of it ([`super::mouths::left_by`]), and its files
//!   asked to be made from the list.
//! - **Put where the material lies now**: a turn over turns the plan end for
//!   end along X, along Y or both, so a place of the stock seen from above on
//!   one side lies at the place those turns take it to on the other.
//! - **From the same face**, as the step's own side: its depths as they are.
//!   **From the face opposite**: only a cut right through the stock, which
//!   leaves no material at any height. Seen from this face it is cleared
//!   from the face down to the thickness less where it started. A cut from
//!   the other face that is not right through leaves the material on this
//!   face standing over it, which a tool coming down from here would meet:
//!   nothing runs out into it.
//! - Of the edges, which no turn by hand brings up yet: nothing.

use std::cell::RefCell;
use std::rc::Rc;

use super::*;
use crate::turn::{as_it_lies, lyings, stretches, Face, Lying};

use super::mouths::{clears_shapes, shapes_cleared_by, ClearedShape};

/// Two heights nearer than this are one, mm.
const SAME: f64 = 1e-9;

thread_local! {
    /// The list a step after a turn is built from, and the step's place in
    /// it: kept while [`in_the_list`] lives.
    static LIST: RefCell<Option<(Rc<Project>, usize)>> = const { RefCell::new(None) };
}

/// Keeps the list a step is built from at hand while it lives, as
/// [`in_the_list`] says; what was kept before it, once it is gone.
pub(super) struct InTheList(Option<Option<(Rc<Project>, usize)>>);

impl Drop for InTheList {
    fn drop(&mut self) {
        if let Some(before) = self.0.take() {
            LIST.with(|l| *l.borrow_mut() = before);
        }
    }
}

/// Keeps `project`, the list as a whole, at hand while step `index` is built
/// from it as the material lies, where it is a pocket tied to the model on a
/// side after a turn with such a pocket on an earlier side: nothing for
/// every other step, so that what is built for it, as a step it counts on,
/// finds no list of another.
pub(super) fn in_the_list(project: &Project, index: usize) -> InTheList {
    let sides = stretches(project);
    let mine = sides.get(index).copied().unwrap_or(0);
    let wanted = mine > 0
        && project.steps.get(index).is_some_and(clears_shapes)
        && project.steps[..index].iter().zip(&sides).any(|(s, side)| *side != mine && !project.is_suppressed(s) && clears_shapes(s));
    let now = wanted.then(|| (Rc::new(project.clone()), index));
    InTheList(Some(LIST.with(|l| std::mem::replace(&mut *l.borrow_mut(), now))))
}

/// The list kept at hand ([`in_the_list`]) and the place in it of `step`,
/// where it is the step being built from it.
pub(super) fn the_list(step: &Step) -> Option<(Rc<Project>, usize)> {
    LIST.with(|l| l.borrow().clone()).filter(|(list, index)| list.steps.get(*index).is_some_and(|s| s.id == step.id))
}

/// The shapes of the part `model` that tied pockets on the sides before that
/// of step `index` of `list` cleared, as [`super::mouths`] reads them: placed
/// where the material lies for step `index`, on a stock `size` large seen
/// from above, their depths below the face up there (see the module).
pub(super) fn cleared_on_other_sides(list: &Project, index: usize, model: u32, size: (f64, f64)) -> Vec<ClearedShape<'_>> {
    let sides = stretches(list);
    let lie = lyings(list);
    let (Some(&mine), Some(here)) = (sides.get(index), lie.get(index).copied().and_then(Lying::lie)) else {
        return Vec::new();
    };
    let Some(flips_here) = here.plan_flips() else {
        return Vec::new();
    };
    let thickness = list.base.thickness;
    let mut out = Vec::new();
    for (j, s) in list.steps[..index].iter().enumerate() {
        if sides[j] == mine || list.is_suppressed(s) || !clears_shapes(s) {
            continue;
        }
        let Some((there, flips)) = lie[j].lie().and_then(|there| Some((there, there.plan_flips()?))) else {
            continue;
        };
        let same = there.up() == here.up();
        if !same && !opposite(there.up(), here.up()) {
            continue;
        }
        let lying = as_it_lies(list, j);
        let Some(design) = &lying.design else {
            continue;
        };
        let (w, h) = design.placed_size();
        if (w - size.0).abs() > 1e-6 || (h - size.1).abs() > 1e-6 {
            continue;
        }
        let stock = Region::new(vec![[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]]);
        let turn = (flips.0 != flips_here.0, flips.1 != flips_here.1);
        let Some(step) = lying.steps.get(j) else {
            continue;
        };
        for cut in shapes_cleared_by(&lying, step, model, &stock) {
            let (start, end) = if same {
                (cut.start, cut.end)
            } else if cut.end >= thickness - SAME {
                // Right through: nothing stands from this face down to where
                // the cut started on the other.
                (0.0, thickness - cut.start)
            } else {
                continue;
            };
            out.push(ClearedShape {
                region: turned(&cut.region, turn, w, h),
                start,
                end,
                left: cut.left.iter().map(|r| turned(r, turn, w, h)).collect(),
                of: list,
                by: s,
            });
        }
    }
    out
}

/// Whether two faces of the material are opposite one another.
fn opposite(a: Face, b: Face) -> bool {
    matches!(
        (a, b),
        (Face::Top, Face::Bottom)
            | (Face::Bottom, Face::Top)
            | (Face::Front, Face::Back)
            | (Face::Back, Face::Front)
            | (Face::Left, Face::Right)
            | (Face::Right, Face::Left)
    )
}

/// `region` on a stock `w` wide and `h` deep, turned end for end along X
/// (`turn.0`) and along Y (`turn.1`), seen from above: its rings wound as
/// they were.
fn turned(region: &Region, (along_x, along_y): (bool, bool), w: f64, h: f64) -> Region {
    let ring = |r: &Vec<Point>| -> Vec<Point> {
        let mut out: Vec<Point> = r
            .iter()
            .map(|p| [if along_x { w - p[0] } else { p[0] }, if along_y { h - p[1] } else { p[1] }])
            .collect();
        if along_x != along_y {
            out.reverse();
        }
        out
    };
    Region::with_holes(ring(&region.outer), region.holes.iter().map(ring).collect())
}
