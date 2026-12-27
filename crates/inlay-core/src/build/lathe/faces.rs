//! A lathe profile on picked faces ([`Faces`]): what refuses it, and its file. Its moves along
//! the bar are [`along`]'s; those round it are not made yet (slice 3 of
//! `docs/design/picked-faces-plan.md`), and a step with them that nothing refuses says so
//! ([`NOT_BUILT`]). The geometry is in [`crate::lathe::faces`].

mod along;
mod depths;
mod stock;

use super::super::turning_file::Turned;
use super::super::turning_tasks::{flat_mills, Lathe, OnTheAxis};
use super::super::{num, Built};
use super::limits::{in_the_way, others_within};
use super::{hundredth, out_of_the_bar};
use crate::axis::{off_the_ends, too_near_an_end};
use crate::holes::Solid;
use crate::lathe::faces::{groups, unreached, Face, Faces, Group, Left, Moves, Tip};
use crate::model::Triangle;
use crate::parts::Parts;
use crate::project::{PlacedModel, Project, Task};
use crate::surface::gaps;
use crate::tools::Tool;

/// What a step round the bar says that nothing refuses.
pub const NOT_BUILT: &str = "Cutting picked faces round the bar is not built yet: cut them along the bar.";
/// How far a mill keeps off another part in the bar, mm.
const OFF: f64 = 0.002;
/// What refuses a step with no face picked.
const NO_FACE: &str = "No face is picked: pick the faces this step is to cut.";

/// What refuses the step that can be said without the part's triangles.
pub(super) fn refusals(faces: &Faces) -> Vec<String> {
    if faces.picked.is_empty() { vec![NO_FACE.to_string()] } else { Vec::new() }
}

/// The picked faces of a step that nothing refuses, for its moves.
pub(super) struct OnFaces {
    /// Of all of the part.
    pub(super) tip: Tip,
    pub(super) faces: Vec<Face>,
    pub(super) groups: Vec<Group>,
    /// Where along the bar the middle of each mill may be, in the step's order: by what holds
    /// the bar and by the other parts in it.
    pub(super) within: Vec<[f64; 2]>,
}

/// Where along the bar the middle of `mill` may be, so that it comes neither to what holds the
/// bar nor to another part than `placed` that begins past the faces, which are at `span`.
fn within(project: &Project, placed: &PlacedModel, span: [f64; 2], mill: &Tool) -> Result<[f64; 2], Vec<String>> {
    let [mut low, mut high] = off_the_ends(project, mill).map_err(|why| vec![why])?;
    let reach = mill.diameter / 2.0 + OFF;
    for other in others_within(project, placed, [f64::NEG_INFINITY, f64::INFINITY]) {
        let [from, _, to, _] = other.bounds();
        if from + to > span[0] + span[1] { high = high.min(from - reach) } else { low = low.max(to + reach) }
    }
    Ok([low, high])
}

/// What refuses a part whose surface has gaps `from` one place along the bar `to` another, its low
/// end at `low`.
fn open(name: &str, low: f64, ends: [f64; 2]) -> String {
    let [from, to] = ends.map(|x| hundredth(x - low));
    let place = if from == to { format!("{from} mm") } else { format!("from {from} to {to} mm") };
    format!("The surface of \"{name}\" has gaps {place} from the part's low end: nothing would hold the mill up there. Mend the part's file, and place the part again.")
}

/// The step's faces, or every reason it is not cut. `parts` holds the part `placed`.
pub(super) fn checked(project: &Project, task: &Lathe, picked: &Faces, placed: &PlacedModel, parts: &Parts) -> Result<OnFaces, Vec<String>> {
    let mills = flat_mills(project, &Task::Lathe(task.clone()), &task.clearing_tool_ids)?;
    let errors = refusals(picked);
    if !errors.is_empty() {
        return Err(errors);
    }
    let model = parts.of(placed).ok_or_else(|| vec![parts.why_not(placed)])?;
    // Those that stand upright too: they lie flat once the bar is turned, and a face is a run
    // of all of them.
    let part = model.as_given();
    let runs: Option<Vec<_>> = model.own_box().and_then(|own| picked.picked.iter().map(|face| face.run(&part, &|p| placed.unplace(p, own))).collect());
    let not_as_read = || vec![format!("A picked face of \"{}\" is not as it was read when it was picked: pick the faces again.", placed.name)];
    let runs = runs.ok_or_else(not_as_read)?;
    let whole = OnTheAxis::about(project, &part);
    if let Some((from, to)) = gaps(&whole) {
        return Err(vec![open(&placed.name, whole.iter().flatten().map(|p| p[0]).fold(f64::INFINITY, f64::min), [from, to])]);
    }
    let solid = Solid::new(&whole);
    let faces: Vec<Face> = runs.into_iter().map(|run| Face::of(&whole[run], &solid)).collect();

    let mut errors = Vec::new();
    let low = whole.iter().flatten().map(|p| p[0]).fold(f64::INFINITY, f64::min);
    let place = |x: f64| format!("{} mm", hundredth(x - low));
    let along: Vec<String> = faces.iter().filter(|face| face.span.is_none()).map(|face| place((face.along[0] + face.along[1]) / 2.0)).collect();
    if !along.is_empty() {
        errors.push(format!("A picked face looks along the bar, {} from the part's low end: no mill comes down on it with the bar turned. Leave it out.", along.join(" and ")));
    }
    let span = faces.iter().fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], face| [low.min(face.along[0]), high.max(face.along[1])]);
    let of_faces: Vec<Triangle> = faces.iter().flat_map(Face::triangles).collect();
    errors.extend(out_of_the_bar(project, placed, &of_faces, span));
    errors.extend(too_near_an_end(project, &mills, span, "A picked face"));
    let middles: Vec<[f64; 2]> = vec![span; mills.len()];
    errors.extend(in_the_way(project, placed, &middles, &mills, false));
    if !errors.is_empty() {
        return Err(errors);
    }

    let tip = Tip::new(&whole);
    let within: Vec<[f64; 2]> = mills.iter().map(|mill| within(project, placed, span, mill)).collect::<Result<_, _>>()?;
    let stays_of = |face: &Face, at: usize| unreached(&tip, face, mills[at].diameter / 2.0, within[at]).into_iter().reduce(|most, one| if one.by > most.by { one } else { most });
    // The narrowest is asked first: where it comes to all of a face the others need not be, and
    // to look for what a wide one does not come to takes long.
    let narrowest = (0..mills.len()).reduce(|least, at| if mills[at].diameter < mills[least].diameter { at } else { least });
    let mut stays: Option<(usize, Left, &Tool)> = None;
    for (at, face) in faces.iter().enumerate() {
        // Of the mill that leaves the least of it.
        let mut least: Option<(Left, &Tool)> = None;
        let of_the_narrowest = narrowest.map(|narrowest| (narrowest, stays_of(face, narrowest)));
        if of_the_narrowest.is_some_and(|(_, most)| most.is_none()) {
            continue;
        }
        for (k, &mill) in mills.iter().enumerate() {
            let most = of_the_narrowest.filter(|(narrowest, _)| *narrowest == k).map_or_else(|| stays_of(face, k), |(_, most)| most);
            let Some(most) = most else {
                least = None;
                break;
            };
            if least.is_none_or(|(least, _)| most.by < least.by) {
                least = Some((most, mill));
            }
        }
        if let Some((left, mill)) = least {
            if stays.is_none_or(|(_, most, _)| left.by > most.by) {
                stays = Some((at, left, mill));
            }
        }
    }
    if let Some((at, left, mill)) = stays {
        // With nothing that holds the bar, or with no part beside it, it would be reached.
        let reached = |ends: [f64; 2]| unreached(&tip, &faces[at], mill.diameter / 2.0, ends).is_empty();
        if reached(off_the_ends(project, mill).map_err(|why| vec![why])?) {
            let twice: Vec<[f64; 2]> = vec![[span[0] - mill.diameter / 2.0 - OFF, span[1] + mill.diameter / 2.0 + OFF]];
            return Err(in_the_way(project, placed, &twice, &[mill], false));
        }
        let free = reached([f64::NEG_INFINITY, f64::INFINITY]);
        let at = place(left.at[0]);
        let by = num(((left.by * 100.0).round() / 100.0).max(0.01));
        return Err(vec![if free {
            format!("A picked face is too near what holds the bar, {at} from the part's low end: \"{}\" would leave {by} mm of material on it there.", mill.name)
        } else {
            format!("\"{}\" cannot come down to all of a picked face: {by} mm of material would stay on it {at} from the part's low end. Take a narrower mill, or leave the face out.", mill.name)
        }]);
    }
    let groups = groups(&faces);
    Ok(OnFaces { tip, faces, groups, within })
}

/// Builds the step of the part `placed`, or every reason it is not cut.
pub(super) fn built(project: &Project, index: usize, task: &Lathe, picked: &Faces, placed: &PlacedModel, parts: &Parts) -> Result<Built, Vec<String>> {
    let on = checked(project, task, picked, placed, parts)?;
    let turned = Turned::of(project, index)?;
    // What is refused of a mill's own row too.
    let mills = turned.mills(&task.clearing_tool_ids)?;
    match picked.moves {
        Moves::Along => {
            let made = along::made(project, index, task, &on, &turned, mills)?;
            turned.built(made)
        }
        Moves::Round => Err(vec![NOT_BUILT.to_string()]),
    }
}
