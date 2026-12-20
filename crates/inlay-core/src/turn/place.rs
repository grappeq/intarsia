//! A part as the material lies: the place a part is put in once
//! ([`PlacedModel`]), seen from the frame of a lie.
//!
//! The material turned takes every point of the part with it. Turned over
//! about Y, a point `x, y, z` of a material `w` wide and `t` thick, `z` above
//! its bottom, lies at `w - x, y, t - z` above the bottom it now lies on;
//! about X at `x, h - y, t - z`; spun half round at `w - x, h - y, z`. The
//! part as it lies is written as a placing of its own ([`placed_as_lying`]),
//! so that everything that reads a placing (`features`, `holes`, `levels`, a
//! part's map, the parts a build works from) runs on it unchanged. It is a
//! turn of the part, never a mirror: the side of its file that is up, its
//! turn about the upright axis, where its box lies and how high it is
//! lifted, worked out from the material's turn.
//!
//! Only a lie that keeps the material's Z an axis, as every turn over does,
//! is written so. A part turned by an angle about the upright axis and then
//! stood on an edge of the material is turned about a level axis, which no
//! placing holds: that waits for slice 6, as the plan says.

use std::borrow::Cow;
use std::cell::RefCell;
use std::rc::Rc;

use crate::model::{Model, Triangle};
use crate::parts::Parts;
use crate::project::{PlacedModel, Project, Up};
use crate::turn::Lie;

/// The most a part may stand above the material and still be laid on its
/// other face, mm: what the project lets a part stand above it before it is
/// refused as too high (`Project::model_checks`). Within it, the part laid
/// over stands on the bottom.
const SLACK: f64 = 1e-6;

/// The rotation [`Up::stand`] makes of a point of the model's file, row by
/// row.
fn stood(up: Up) -> [[i8; 3]; 3] {
    match up {
        Up::PlusZ => [[1, 0, 0], [0, 1, 0], [0, 0, 1]],
        Up::MinusZ => [[1, 0, 0], [0, -1, 0], [0, 0, -1]],
        Up::PlusY => [[1, 0, 0], [0, 0, -1], [0, 1, 0]],
        Up::MinusY => [[1, 0, 0], [0, 0, 1], [0, -1, 0]],
        Up::PlusX => [[0, 0, -1], [0, 1, 0], [1, 0, 0]],
        Up::MinusX => [[0, 0, 1], [0, 1, 0], [-1, 0, 0]],
    }
}

/// A quarter turn about Z, `quarters` of them counter-clockwise seen from
/// above.
fn spun(quarters: usize) -> [[i8; 3]; 3] {
    match quarters % 4 {
        0 => [[1, 0, 0], [0, 1, 0], [0, 0, 1]],
        1 => [[0, -1, 0], [1, 0, 0], [0, 0, 1]],
        2 => [[-1, 0, 0], [0, -1, 0], [0, 0, 1]],
        _ => [[0, 1, 0], [-1, 0, 0], [0, 0, 1]],
    }
}

fn times(a: [[i8; 3]; 3], b: [[i8; 3]; 3]) -> [[i8; 3]; 3] {
    let mut m = [[0i8; 3]; 3];
    for (i, row) in m.iter_mut().enumerate() {
        for (j, v) in row.iter_mut().enumerate() {
            *v = (0..3).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    m
}

/// The signs of a lie that keeps each of the material's axes where it was
/// or turns it end for end, as a turn over does: of X, of Y and of Z. None
/// for any other lie.
fn signs(lie: Lie) -> Option<[i8; 3]> {
    let m = lie.rotation();
    let plain = (0..3).all(|i| (0..3).all(|j| i == j || m[i][j] == 0));
    plain.then_some([m[0][0], m[1][1], m[2][2]])
}

/// Where a point of the material lies once it lies as `lie`: `p` is in the
/// frame of the first lie, X and Y from the material's lower left corner and
/// Z above its bottom, of a material `size` large as it first lay; the answer
/// is X and Y from the lower left corner of the material as it lies and Z
/// above the bottom it lies on. Turned over about Y, `x, y, z` of a material
/// `w` wide and `t` thick lies at `w - x, y, t - z`. None for a lie that does
/// not keep the material's axes ([`placed_as_lying`]).
pub fn point_as_lying(lie: Lie, size: [f64; 3], p: [f64; 3]) -> Option<[f64; 3]> {
    let s = signs(lie)?;
    let along = |k: usize| if s[k] > 0 { p[k] } else { size[k] - p[k] };
    Some([along(0), along(1), along(2)])
}

/// The part placed as `placed` says, as the material lying as `lie` sees it:
/// a placing that puts every point of the part where the material's turn
/// takes it, in the frame of the material as it lies (see the module's
/// notes), of a material `size` large as it first lay: width, depth and
/// thickness. The placing itself as the material first lies.
///
/// Its `size` is the part's own box as it stands with the new side up, and
/// `at` the lower left corner of the box round it, both from the placing's
/// `size`, as [`PlacedModel::bounds`] reads them: a placing whose size is
/// stale lies as stale. A turn about the upright axis is kept from -360 to
/// 360 degrees, as a placing has it.
///
/// None for a lie that does not keep the material's axes, and for a part
/// that stands higher than the material is thick, which cannot be laid on
/// its other face: the project refuses such a part already.
pub fn placed_as_lying(placed: &PlacedModel, lie: Lie, size: [f64; 3]) -> Option<PlacedModel> {
    if lie == Lie::FIRST {
        return Some(placed.clone());
    }
    let s = signs(lie)?;
    let m = lie.rotation();
    // The material's turn, after the part's own standing and its turn:
    // L · Rz(turn) · S(up) = Rz(±turn) · L · S(up), the sign Z's, and
    // L · S(up) = Rz(quarters) · S(up') for the one side up' that has the
    // file's direction L turns to +Z.
    let whole = times(m, stood(placed.up));
    let (up, quarters) = Up::ALL
        .iter()
        .flat_map(|&up| (0..4).map(move |q| (up, q)))
        .find(|&(up, q)| times(spun(q), stood(up)) == whole)?;
    // The part's own box with the new side up: the old one, its axes
    // taken over by Rz(-quarters) · L.
    let own = times(spun(4 - quarters % 4), m);
    let along = |i: usize| (0..3).map(|j| f64::from(own[i][j].unsigned_abs()) * placed.size[j]).sum::<f64>();
    let mut turn = f64::from(s[2]) * placed.turn + 90.0 * quarters as f64;
    if turn > PlacedModel::MOST_TURN {
        turn -= 360.0;
    } else if turn < -PlacedModel::MOST_TURN {
        turn += 360.0;
    }
    // The box round the part, as the project places it, taken over whole.
    let [x0, y0, x1, y1] = placed.bounds();
    let ends = |k: usize, low: f64, high: f64| if s[k] > 0 { (low, high) } else { (size[k] - high, size[k] - low) };
    let (x, _) = ends(0, x0, x1);
    let (y, _) = ends(1, y0, y1);
    let (z, _) = ends(2, placed.lift, placed.lift + placed.size[2]);
    // Laid on its other face, a part the project lets stand in the material
    // (`Project::model_checks`, a lift too small to be said being none)
    // stands on the bottom, and no other.
    let lift = if placed.lift > SLACK { placed.lift } else { 0.0 };
    if s[2] < 0 && lift + placed.size[2] > size[2] + SLACK {
        return None;
    }
    Some(PlacedModel {
        up,
        turn: turn + 0.0,
        at: [x + 0.0, y + 0.0],
        lift: z.max(0.0) + 0.0,
        size: [along(0), along(1), along(2)],
        ..placed.clone()
    })
}

/// Of `step`, cut with the material lying as `lie`, in words: each part it
/// holds shapes of that cannot be placed as the material lies
/// ([`placed_as_lying`]), and why: it stands higher than the material is
/// thick, so it cannot be laid on its other face, or the material lies in a
/// way no part is turned into yet. Such a part would stand as the material
/// first lay among shapes that lie turned: the step is refused, never built
/// from it. Empty as the material first lies.
pub(crate) fn unlaid(project: &Project, step: &crate::project::Step, lie: Lie) -> Vec<String> {
    let Some(design) = project.design.as_ref().filter(|_| lie != Lie::FIRST) else {
        return Vec::new();
    };
    let size = crate::views::size_of(project);
    let mut out = Vec::new();
    let mut seen: Vec<u32> = Vec::new();
    for region in design.regions.iter().filter(|r| step.region_ids.contains(&r.id)) {
        let Some(feature) = &region.feature else { continue };
        if seen.contains(&feature.model) {
            continue;
        }
        seen.push(feature.model);
        let Some(placed) = design.models.iter().find(|m| m.id == feature.model) else { continue };
        if placed_as_lying(placed, lie, size).is_some() {
            continue;
        }
        out.push(if signs(lie).is_none() {
            format!("\"{}\" cannot be placed as the material lies: only a turn over is built. Move the step above the turn.", placed.name)
        } else {
            format!(
                "\"{}\" stands higher than the material is thick, so it cannot be laid on its other face: a step on its shapes is not cut after the turn. Lower the part into the material, or move the step above the turn.",
                placed.name
            )
        });
    }
    out
}

/// The triangles of a part set in the stock, mm above its bottom, as the
/// material lying as `lie` has them: each point where [`point_as_lying`]
/// takes it, each triangle wound as it was, so that a face that looked out
/// of the part still does. None for a lie that does not keep the material's
/// axes.
pub fn triangles_as_lying(triangles: &[Triangle], lie: Lie, size: [f64; 3]) -> Option<Vec<Triangle>> {
    signs(lie)?;
    let at = |p: [f64; 3]| point_as_lying(lie, size, p).expect("a lie that keeps the axes");
    Some(triangles.iter().map(|t| t.map(at)).collect())
}

/// The parts at hand for a build of a step after a turn: each of `parts`,
/// set in the stock as the material first lay, as the material lying as
/// `lie` has it, under the same id, for `models`, the project's placings as
/// the material first lies. A part not at hand there is not here either,
/// with the same reason. The parts as they are where the material lies as
/// it first lay.
///
/// Every point of a part turned over is taken where the turn takes it
/// ([`triangles_as_lying`]): no triangle is read again from the part's
/// file, and none is added or left out.
pub fn parts_as_lying(parts: &Parts, models: &[PlacedModel], lie: Lie, size: [f64; 3]) -> Parts {
    if lie == Lie::FIRST {
        return parts.clone();
    }
    let mut out = Parts::none();
    for placed in models {
        match parts.of(placed).and_then(|model| turned(model, placed, lie, size)) {
            Some(model) => out.insert(placed.id, model),
            None => out.refuse(placed.id, parts.why_not(placed)),
        }
    }
    out
}

/// The parts at hand for a build of step `index` of `project`: those the
/// step works from the triangles of ([`crate::parts::wanted_by`]) as the
/// material lies there ([`parts_as_lying`]); `parts` itself for a step that
/// wants none, and as the material first lay.
pub(crate) fn parts_at<'p>(project: &Project, index: usize, parts: &'p Parts) -> Cow<'p, Parts> {
    let lie = super::lies(project).get(index).copied().unwrap_or(Lie::FIRST);
    let wanted = project.steps.get(index).map(|step| crate::parts::wanted_by(project, step)).unwrap_or_default();
    match project.design.as_ref() {
        Some(design) if !wanted.is_empty() && lie != Lie::FIRST => {
            let models: Vec<PlacedModel> = design.models.iter().filter(|m| wanted.contains(&m.id)).cloned().collect();
            Cow::Owned(parts_as_lying(parts, &models, lie, crate::views::size_of(project)))
        }
        _ => Cow::Borrowed(parts),
    }
}

/// How many parts turned over are kept, from one build to the next.
const KEPT: usize = 2;

thread_local! {
    /// Parts turned over lately, by what they hang on: a list of the steps
    /// after a turn builds each of them once.
    static TURNED: RefCell<Vec<(String, Rc<Model>)>> = const { RefCell::new(Vec::new()) };
}

/// `model`, the part placed as `placed` says, as the material lying as `lie`
/// has it: kept, or made. None for a lie that does not keep the axes.
fn turned(model: &Model, placed: &PlacedModel, lie: Lie, size: [f64; 3]) -> Option<Rc<Model>> {
    let key = format!("{}|{:?}|{:?}|{}", crate::parts::part_key(placed), lie.rotation(), size.map(f64::to_bits), model.triangles().len());
    if let Some(kept) = TURNED.with(|kept| kept.borrow().iter().find(|(k, _)| *k == key).map(|(_, m)| m.clone())) {
        return Some(kept);
    }
    let made = Rc::new(Model::new(&triangles_as_lying(model.triangles(), lie, size)?));
    TURNED.with(|kept| {
        let mut kept = kept.borrow_mut();
        kept.retain(|(k, _)| *k != key);
        kept.push((key, made.clone()));
        if kept.len() > KEPT {
            kept.remove(0);
        }
    });
    Some(made)
}
