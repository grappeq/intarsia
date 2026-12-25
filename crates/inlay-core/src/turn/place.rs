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
//! Every one of the 24 lies is written so where the material's Z stays
//! upright (the face first up or the one underneath up, spun or not), and
//! where the part's own turn about the upright axis is a whole number of
//! quarter turns. A part turned by another angle and then stood on an edge
//! of the material is turned about a level axis, which no placing holds:
//! that waits for slice 6, as the plan says, and is refused in words
//! ([`unlaid`]). So is a tilted part ([`crate::tilt`]) stood on an edge, whose
//! own box as it then stands is not known without its triangles. Turned over
//! or spun, a tilted part is one with another tilt, its box as large.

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

/// Of each axis of the material as it lies (X, Y, Z), the axis of the
/// material as it first lay that it runs along, and whether the same way
/// (1) or end for end (-1): a lie is a turn by quarters, so each is one.
fn axes(lie: Lie) -> [(usize, i8); 3] {
    let m = lie.rotation();
    [0, 1, 2].map(|i| {
        let j = (0..3).find(|&j| m[i][j] != 0).unwrap_or(i);
        (j, m[i][j])
    })
}

/// Where a point of the material lies once it lies as `lie`: `p` is in the
/// frame of the first lie, X and Y from the material's lower left corner and
/// Z above its bottom, of a material `size` large as it first lay; the answer
/// is X and Y from the lower left corner of the material as it lies and Z
/// above the bottom it lies on. Turned over about Y, `x, y, z` of a material
/// `w` wide and `t` thick lies at `w - x, y, t - z`; stood on its back edge
/// (about X by 90), at `x, t - z, y`; spun a quarter on the bed (about Z by 90),
/// at `h - y, x, z`. Some for every lie.
pub fn point_as_lying(lie: Lie, size: [f64; 3], p: [f64; 3]) -> Option<[f64; 3]> {
    Some(axes(lie).map(|(j, s)| if s > 0 { p[j] } else { size[j] - p[j] }))
}

/// Why a part cannot be placed as the material lies ([`lying`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Unlaid {
    /// Laid on its other face, it stands higher than the material is thick.
    TooHigh,
    /// Stood on an edge, a part turned by this many degrees in its place,
    /// not a whole number of quarter turns, is turned about a level axis.
    Turned(f64),
    /// Stood on an edge, a tilted part: its own box as it then stands is not
    /// known from the placing.
    Tilted,
    /// Stood on an edge, it does not stand inside the material: it reaches
    /// past the edge up or the one underneath, or above the face first up.
    Outside,
}

impl Unlaid {
    /// Of a step on the shapes of the part placed as `placed` says, cut with
    /// the material lying as `lie`: why the step is not cut, in words.
    /// `on_axis` of a bar, which has sides and faces and no edge.
    pub(super) fn step_words(self, placed: &PlacedModel, lie: Lie, on_axis: bool) -> String {
        let (stock, seen) = stock_words(on_axis);
        match self {
            Unlaid::TooHigh => format!(
                "\"{}\" stands higher than the {stock} is thick, so it cannot be laid on its other face: a step on its shapes is not cut after the turn. Lower the part into the {stock}, or move the step above the turn.",
                placed.name
            ),
            Unlaid::Turned(turn) => format!(
                "\"{}\" is turned by {} degrees in its place: seen from {seen} it is not built yet. Turn it by a whole number of quarter turns in its place, or move the step above the turn.",
                placed.name,
                super::said(turn)
            ),
            Unlaid::Tilted => format!(
                "\"{}\" is tilted in its place: seen from {seen} it is not built yet. Stand it with one of its sides squarely up, or move the step above the turn.",
                placed.name
            ),
            Unlaid::Outside => format!(
                "\"{}\" does not stand inside the {stock} with {} up: a step on its shapes is not cut after the turn. Place the part inside the {stock}, or move the step above the turn.",
                placed.name,
                lie.up().words_held(on_axis)
            ),
        }
    }

    /// Of the part placed as `placed` says, seen from `face` of the
    /// material: why it has no shapes seen from there, in words. `on_axis` as
    /// for [`Unlaid::step_words`].
    pub(crate) fn shape_words(self, placed: &PlacedModel, face: crate::turn::Face, on_axis: bool) -> String {
        let (stock, seen) = stock_words(on_axis);
        let face = face.words_held(on_axis);
        match self {
            Unlaid::TooHigh => format!("\"{}\" stands higher than the {stock} is thick: it has no shapes seen from {face}.", placed.name),
            Unlaid::Turned(turn) => format!(
                "\"{}\" is turned by {} degrees in its place: seen from {seen} it is not built yet, so it has no shapes seen from {face}. Turn it by a whole number of quarter turns in its place.",
                placed.name,
                super::said(turn)
            ),
            Unlaid::Tilted => format!(
                "\"{}\" is tilted in its place: seen from {seen} it is not built yet, so it has no shapes seen from {face}. Stand it with one of its sides squarely up.",
                placed.name
            ),
            Unlaid::Outside => format!("\"{}\" does not stand inside the {stock} with {face} up: it has no shapes seen from it.", placed.name),
        }
    }
}

/// What the stock is called, and what a part turned is seen from: the
/// material and an edge of it on the bed, the bar and a side of it on the 4th
/// axis.
fn stock_words(on_axis: bool) -> (&'static str, &'static str) {
    if on_axis {
        ("bar", "a side of the bar")
    } else {
        ("material", "an edge")
    }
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
/// None for a part that cannot be placed so ([`Unlaid`]): laid on its other
/// face, one that stands higher than the material is thick, which the
/// project refuses already; stood on an edge, one turned in its place by an
/// angle that is not a whole number of quarter turns, a tilted one, and one
/// that does not stand inside the material as it then lies.
pub fn placed_as_lying(placed: &PlacedModel, lie: Lie, size: [f64; 3]) -> Option<PlacedModel> {
    lying(placed, lie, size).ok()
}

/// [`placed_as_lying`], with why a part cannot be placed so.
pub(crate) fn lying(placed: &PlacedModel, lie: Lie, size: [f64; 3]) -> Result<PlacedModel, Unlaid> {
    if lie == Lie::FIRST {
        return Ok(placed.clone());
    }
    let m = lie.rotation();
    let ax = axes(lie);
    // Whether the material's Z stays upright: the face first up or the one
    // underneath up, spun or not.
    let upright = ax[2].0 == 2;
    // Stood on an edge, the part's own turn is a whole number of quarter
    // turns, taken into the turn of the material: k of them.
    let k = if upright {
        0
    } else if placed.tilt.is_some() {
        return Err(Unlaid::Tilted);
    } else {
        let quarters = (placed.turn / 90.0).round();
        if (placed.turn - 90.0 * quarters).abs() > 1e-9 {
            return Err(Unlaid::Turned(placed.turn));
        }
        (quarters as i64).rem_euclid(4) as usize
    };
    // The material's turn, after the part's own standing and its turn:
    // L · Rz(turn) · S(up) = Rz(±turn) · L · S(up) where L keeps Z upright,
    // the sign Z's; and L · Rz(k) · S(up) = Rz(quarters) · S(up') for the
    // one side up' that has the file's direction L turns to +Z.
    let whole = times(times(m, spun(k)), stood(placed.up));
    let (up, quarters) = Up::ALL
        .iter()
        .flat_map(|&up| (0..4).map(move |q| (up, q)))
        .find(|&(up, q)| times(spun(q), stood(up)) == whole)
        .ok_or(Unlaid::Turned(placed.turn))?;
    // The part's own box with the new side up: the old one, its axes
    // taken over by Rz(-quarters) · L · Rz(k).
    let own = times(times(spun(4 - quarters % 4), m), spun(k));
    let along = |i: usize| (0..3).map(|j| f64::from(own[i][j].unsigned_abs()) * placed.size[j]).sum::<f64>();
    let mut turn = if upright { f64::from(ax[2].1) * placed.turn + 90.0 * quarters as f64 } else { 90.0 * quarters as f64 };
    if turn > PlacedModel::MOST_TURN {
        turn -= 360.0;
    } else if turn < -PlacedModel::MOST_TURN {
        turn += 360.0;
    }
    // The box round the part, as the project places it, taken over whole:
    // each axis as it lies from the axis it runs along as it first lay.
    let [x0, y0, x1, y1] = placed.bounds();
    let (low, high) = ([x0, y0, placed.lift], [x1, y1, placed.lift + placed.size[2]]);
    let ends = |i: usize| {
        let (j, s) = ax[i];
        if s > 0 { (low[j], high[j]) } else { (size[j] - high[j], size[j] - low[j]) }
    };
    let (x, _) = ends(0);
    let (y, _) = ends(1);
    let (z, top) = ends(2);
    // Laid on its other face, a part the project lets stand in the material
    // (`Project::model_checks`, a lift too small to be said being none)
    // stands on the bottom, and no other.
    let lift = if placed.lift > SLACK { placed.lift } else { 0.0 };
    if upright && ax[2].1 < 0 && lift + placed.size[2] > size[2] + SLACK {
        return Err(Unlaid::TooHigh);
    }
    // Stood on an edge, it stands inside the material: within its thickness
    // as it first lay, and between the edge up and the one underneath.
    if !upright && (lift + placed.size[2] > size[2] + SLACK || z < -SLACK || top > size[ax[2].0] + SLACK) {
        return Err(Unlaid::Outside);
    }
    // A tilted part has +z up, before and after: turned over, what stood it
    // on its other side is taken into its tilt.
    let (up, tilt) = match placed.tilt {
        Some(tilt) if up != placed.up => (placed.up, Some(crate::tilt::turned_over(tilt))),
        tilt => (up, tilt),
    };
    Ok(PlacedModel {
        up,
        tilt,
        turn: turn + 0.0,
        at: [x + 0.0, y + 0.0],
        lift: z.max(0.0) + 0.0,
        size: [along(0), along(1), along(2)],
        ..placed.clone()
    })
}

/// Of `step`, cut with the material lying as `lie`, in words: each part it
/// holds shapes of that cannot be placed as the material lies
/// ([`placed_as_lying`]), and why ([`Unlaid`]). Such a part would stand as
/// the material first lay among shapes that lie turned: the step is
/// refused, never built from it. Empty as the material first lies.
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
        if let Err(why) = lying(placed, lie, size) {
            out.push(why.step_words(placed, lie, project.base.held.on_axis()));
        }
    }
    out
}

/// The triangles of a part set in the stock, mm above its bottom, as the
/// material lying as `lie` has them: each point where [`point_as_lying`]
/// takes it, each triangle wound as it was, so that a face that looked out
/// of the part still does: a turn, never a mirror. Some for every lie.
pub fn triangles_as_lying(triangles: &[Triangle], lie: Lie, size: [f64; 3]) -> Option<Vec<Triangle>> {
    Some(triangles_turned(triangles, lie.rotation().map(|row| row.map(f64::from)), size))
}

/// The triangles of a part set in the stock, mm above its bottom as the
/// material first lay, as the material turned by `rotation` has them, of a
/// material `size` large as it first lay: each point `p` at `R · p`, moved so
/// that the box round the material turned has its lowest corner at 0 (X and Y
/// from its lower left, Z above the lowest it reaches). `rotation` is any
/// turn, row by row, a turn about X by 30 degrees as well as one of the 24
/// lies; a mirror is not looked for. Each triangle is wound as it was.
///
/// Where every number of `rotation` is 0, 1 or -1 and it is one of the 24
/// (a quarter turn about each axis), each point is taken over axis by axis,
/// `p[j]` or `size[j] - p[j]`, with no product nor sum: the very bits
/// [`triangles_as_lying`] always gave.
pub fn triangles_turned(triangles: &[Triangle], rotation: [[f64; 3]; 3], size: [f64; 3]) -> Vec<Triangle> {
    if let Some(ax) = quarter_axes(rotation) {
        let at = |p: [f64; 3]| ax.map(|(j, s)| if s > 0 { p[j] } else { size[j] - p[j] });
        return triangles.iter().map(|t| t.map(at)).collect();
    }
    // The lowest the material's box reaches along each axis, turned.
    let low = rotation.map(|row| (0..3).map(|j| (row[j] * size[j]).min(0.0)).sum::<f64>());
    let at = |p: [f64; 3]| [0, 1, 2].map(|i| (0..3).map(|j| rotation[i][j] * p[j]).sum::<f64>() - low[i]);
    triangles.iter().map(|t| t.map(at)).collect()
}

/// Of a rotation that is one of the 24, each row one 1 or -1 and the rest 0
/// to the bit, as [`axes`] reads a lie: the axis each row runs along and its
/// sign. None for any other.
fn quarter_axes(rotation: [[f64; 3]; 3]) -> Option<[(usize, i8); 3]> {
    let mut m = [[0i8; 3]; 3];
    for (i, row) in rotation.iter().enumerate() {
        for (j, v) in row.iter().enumerate() {
            m[i][j] = match *v {
                v if v == 1.0 => 1,
                v if v == -1.0 => -1,
                v if v == 0.0 => 0,
                _ => return None,
            };
        }
    }
    Lie::of_rotation(m).map(axes)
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
/// file, and none is added or left out. Stood on an edge, the triangles
/// that stood upright and were set aside ([`Model::standing`]) are taken
/// too, as they then lie.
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
/// wants none, and as the material first lay. None at a slant, where a step
/// that works from them is refused ([`super::at_slant::refusal`]): a part is
/// never given as it lies elsewhere.
pub(crate) fn parts_at<'p>(project: &Project, index: usize, parts: &'p Parts) -> Cow<'p, Parts> {
    let Some(lie) = super::lyings(project).get(index).copied().unwrap_or(super::Lying::FIRST).lie() else {
        return Cow::Owned(Parts::none());
    };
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
    let key = format!("{}|{:?}|{:?}|{}|{}", crate::parts::part_key(placed), lie.rotation(), size.map(f64::to_bits), model.triangles().len(), model.standing().len());
    if let Some(kept) = TURNED.with(|kept| kept.borrow().iter().find(|(k, _)| *k == key).map(|(_, m)| m.clone())) {
        return Some(kept);
    }
    // Stood on an edge, what stood upright lies, and what lay stands: the
    // triangles set aside are taken too. Upright still, they would be set
    // aside again.
    let mut all = model.triangles().to_vec();
    if axes(lie)[2].0 != 2 {
        all.extend_from_slice(model.standing());
    }
    let made = Rc::new(Model::new(&triangles_as_lying(&all, lie, size)?));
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
