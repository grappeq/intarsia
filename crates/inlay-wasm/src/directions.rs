//! What a bar on the 4th axis shows turned to any angle, for the page: the
//! angle that brings a part's face up, and a part's shapes seen from an angle.
//! Worked out in `inlay_core::turn`; this only says it in JSON. The page those
//! shapes lie on: `anglePage` (`pages.rs`). Of a face of the material:
//! `nearest.rs`, `faces.rs`.

use inlay_core::axis::Angle;
use inlay_core::project::{PlacedModel, Project};
use inlay_core::turn::brought_up::brought_up;
use inlay_core::turn::direction::features_of_direction;
use wasm_bindgen::prelude::*;

/// For a bar on the 4th axis turned to `angle`, degrees, and a direction
/// `direction` in the material as it first lay, `[x, y, z]` as JSON (a part's
/// face's normal, pointing out of the part): the angle that brings it straight
/// up, as `BroughtUp` JSON, one of
///
/// - `{ angle, there }`: the angle a turn goes to, degrees from how the bar
///   first lay, to a thousandth, and whether the bar lies there already;
/// - `{ refused, nearest, degreesOff }`: the direction leans along the bar, so
///   that no turn brings it straight up: why, in words, the angle that brings
///   it nearest, and how far off level the face then stays, degrees, to a
///   thousandth, never 0.
///
/// An error in words for a direction along the bar, which has no nearest
/// angle, and for one of no length.
#[wasm_bindgen(js_name = angleBringingUp)]
pub fn angle_bringing_up(angle: f64, direction: &str) -> Result<String, JsError> {
    bringing_up(angle, direction).map_err(|e| JsError::new(&e))
}

/// [`angle_bringing_up`], its error in words.
pub(crate) fn bringing_up(angle: f64, direction: &str) -> Result<String, String> {
    let direction: [f64; 3] = serde_json::from_str(direction).map_err(|e| format!("Internal error: bad direction ({e})"))?;
    Ok(crate::to_json(&brought_up(angle_of(angle)?, direction)?))
}

/// The shapes of a part seen from above with the bar on the 4th axis turned to
/// `angle`, degrees from how it first lay, any angle, the quarter ones too; as
/// `modelFeaturesOfFace` gives a face's: `{"shapes": FoundShape[], "notes":
/// ["…"], "unreached": mm²}`, `triangles`, `placed_json`, `faces_json` and
/// `project_json` as there. Each shape lies on the page of the angle
/// (`anglePage`), its heights above the lowest the bar reaches there; its key,
/// and its levels' keys, say the angle: `a30:…`, `a22.5:…`.
///
/// Refused in words: material held on the bed, a project with no drawing,
/// whose bar has no size, and a part that does not stand inside the bar.
#[wasm_bindgen(js_name = modelFeaturesOfAngle)]
pub fn model_features_of_angle(
    triangles: &[f32],
    placed_json: &str,
    faces_json: Option<String>,
    project_json: &str,
    angle: f64,
) -> Result<String, JsError> {
    crate::watched(|| features_of_angle(triangles, placed_json, faces_json.as_deref().unwrap_or(""), project_json, angle)).map_err(|e| JsError::new(&e))
}

/// [`model_features_of_angle`], its error in words.
pub(crate) fn features_of_angle(triangles: &[f32], placed_json: &str, faces_json: &str, project_json: &str, angle: f64) -> Result<String, String> {
    let placed: PlacedModel = serde_json::from_str(placed_json).map_err(|e| format!("Internal error: bad model data ({e})"))?;
    let project: Project = serde_json::from_str(project_json).map_err(|e| format!("Internal error: bad project data ({e})"))?;
    let angle = angle_of(angle)?;
    let bar = project.base.held.bar().ok_or(ON_THE_BED)?;
    if project.design.is_none() {
        return Err(format!(
            "The project has no drawing, so the bar's size is not known: the part's shapes seen with it turned to {angle} cannot be found. Bring in a drawing or a part first."
        ));
    }
    let mut notes = Vec::new();
    let faces = inlay_core::holes::parse_faces(faces_json).unwrap_or_else(|e| {
        notes.push(format!("The part's faces could not be read: {e}. Its holes are told from its triangles alone."));
        None
    });
    let size = inlay_core::views::size_of(&project);
    let found = features_of_direction(&crate::triangles_of(triangles), faces.as_deref(), &placed, size, bar.shape, angle)?;
    notes.extend(found.notes);
    let shapes: Vec<serde_json::Value> = found
        .shapes
        .into_iter()
        .map(|f| serde_json::json!({ "outer": f.region.outer, "holes": f.region.holes, "feature": f.feature }))
        .collect();
    Ok(crate::to_json(&serde_json::json!({ "shapes": shapes, "notes": notes, "unreached": found.unreached })))
}

/// Refused of what is seen from an angle where no bar is turned.
pub(crate) const ON_THE_BED: &str = "The material is held on the bed: only a bar on the 4th axis is turned to an angle.";

/// An angle as the page gives it.
pub(crate) fn angle_of(degrees: f64) -> Result<Angle, String> {
    Angle::of(degrees).ok_or_else(|| "Internal error: bad angle (no number)".into())
}

#[cfg(test)]
pub(crate) mod tests;
