//! A lathe profile on picked faces ([`Faces`]): what refuses it. Its moves are not made yet
//! (slices 2 and 3 of `docs/design/picked-faces-plan.md`): a step that nothing refuses says so
//! ([`NOT_BUILT`]). The geometry is in [`crate::lathe::faces`].

use super::super::turning_file::Turned;
use super::super::turning_tasks::{flat_mills, Lathe, OnTheAxis};
use super::super::{num, Built};
use super::limits::in_the_way;
use super::{hundredth, out_of_the_bar};
use crate::axis::{off_the_ends, too_near_an_end};
use crate::holes::Solid;
use crate::lathe::faces::{groups, unreached, Face, Faces, Group, Left, Tip};
use crate::model::Triangle;
use crate::parts::Parts;
use crate::project::{PlacedModel, Project, Task};
use crate::tools::Tool;

/// What a step says that nothing refuses.
pub const NOT_BUILT: &str = "A lathe profile on picked faces is not built yet.";
/// What refuses a step with no face picked.
const NO_FACE: &str = "No face is picked: pick the faces this step is to cut.";

/// What refuses the step that can be said without the part's triangles.
pub(super) fn refusals(faces: &Faces) -> Vec<String> {
    if faces.picked.is_empty() { vec![NO_FACE.to_string()] } else { Vec::new() }
}

/// The picked faces of a step that nothing refuses, for its moves.
#[allow(dead_code)] // Read by the moves of slices 2 and 3.
pub(super) struct OnFaces {
    /// Of all of the part.
    pub(super) tip: Tip,
    pub(super) faces: Vec<Face>,
    pub(super) groups: Vec<Group>,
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
    let mut stays: Option<(usize, Left, &Tool)> = None;
    for (at, face) in faces.iter().enumerate() {
        // Of the mill that leaves the least of it.
        let mut least: Option<(Left, &Tool)> = None;
        for &mill in &mills {
            let ends = off_the_ends(project, mill).map_err(|why| vec![why])?;
            let most = unreached(&tip, face, mill.diameter / 2.0, ends).into_iter().reduce(|most, one| if one.by > most.by { one } else { most });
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
        // With nothing that holds the bar it would be reached.
        let free = unreached(&tip, &faces[at], mill.diameter / 2.0, [f64::NEG_INFINITY, f64::INFINITY]).is_empty();
        let at = place(left.at[0]);
        let by = num(((left.by * 100.0).round() / 100.0).max(0.01));
        return Err(vec![if free {
            format!("A picked face is too near what holds the bar, {at} from the part's low end: \"{}\" would leave {by} mm of material on it there.", mill.name)
        } else {
            format!("\"{}\" cannot come down to all of a picked face: {by} mm of material would stay on it {at} from the part's low end. Take a narrower mill, or leave the face out.", mill.name)
        }]);
    }
    let groups = groups(&faces);
    Ok(OnFaces { tip, faces, groups })
}

/// Builds the step of the part `placed`: every reason it is not cut, and with none that it is
/// not built yet.
pub(super) fn built(project: &Project, index: usize, task: &Lathe, picked: &Faces, placed: &PlacedModel, parts: &Parts) -> Result<Built, Vec<String>> {
    let OnFaces { groups, .. } = checked(project, task, picked, placed, parts)?;
    debug_assert!(groups.iter().map(|group| group.faces.len()).sum::<usize>() == picked.picked.len());
    // What is refused of a mill's own row.
    Turned::of(project, index)?.mills(&task.clearing_tool_ids)?;
    Err(vec![NOT_BUILT.to_string()])
}
