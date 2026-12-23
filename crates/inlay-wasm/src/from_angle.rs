//! The stock seen with the bar on the 4th axis turned to any angle, at a
//! point of a list that turns it to a slant, for the page's 3D view: worked
//! out in `inlay_core::timeline` when it is asked for; this only hands it out.
//! From a face of the material: `seen.rs`.

use inlay_core::axis::Angle;
use inlay_core::project::Project;
use inlay_core::timeline::{seen_at_angle, SeenAtAngle};
use wasm_bindgen::prelude::*;

use crate::{parts_for, watched, TIMELINE};

/// The stock seen from an angle: see [`from_angle`].
#[wasm_bindgen]
pub struct StockAtAngle {
    seen: SeenAtAngle,
}

#[wasm_bindgen]
impl StockAtAngle {
    /// What places the heights, as `SeenAtAngle` JSON:
    /// `{ angle, from: "above", nx, ny, cell, start: [x, y], thickness,
    /// rotation }`, each as `StockTimeline.seenFrom` has it, with the angle in
    /// place of the face:
    ///
    /// - `angle`: degrees from how the bar first lay, 0 up to 360.
    /// - `nx`, `ny`: the cells along X and Y of the heights; `cell` their
    ///   size, mm, the timeline's; `start` where the first cell begins, mm:
    ///   cell `i`, `j` has its middle at `start + (i + 0.5, j + 0.5) · cell`,
    ///   X to the right along the bar and Y to the back, from the lower left
    ///   corner of the rectangle the uncut bar is seen as at the angle.
    /// - `thickness`: how high the uncut bar stands at the angle, mm.
    /// - `rotation`: nine numbers, row by row, a direction `v` of the material
    ///   as it first lay being `rotation · v` at the angle; whole at 0, 90,
    ///   180 and 270 and at no other.
    #[wasm_bindgen(getter)]
    pub fn info(&self) -> String {
        let seen = &self.seen;
        serde_json::json!({
            "angle": seen.angle,
            "from": "above",
            "nx": seen.nx,
            "ny": seen.ny,
            "cell": seen.cell,
            "start": seen.start,
            "thickness": seen.thickness,
            "rotation": seen.rotation,
        })
        .to_string()
    }

    /// Per cell the lowest of its block, row by row from the first, `nx · ny`
    /// of them, mm: 0 at the highest the uncut bar reaches at the angle, a
    /// corner's height where it lies at a slant, and `-thickness` where the
    /// material is open.
    #[wasm_bindgen(getter)]
    pub fn heights(&self) -> Vec<f32> {
        self.seen.heights.clone()
    }
}

/// The stock at a point of the list (0 the fresh stock, `n` after step `n`)
/// seen from above with the bar turned to `angle`, degrees, whatever angle it
/// is at there. At that angle it is the timeline's own heights; at any other
/// what a turn there now would bring up, never less than stands.
///
/// Undefined for a list of quarter angles alone and one on the bed, which
/// `StockTimeline.seenFrom` answers for, and for a point the list does not
/// have. An error for an angle that is no number.
///
/// It takes about what a turn there takes, a quarter of a second and more: for
/// a click, not for a drag. The list as it was last taken through is gone on
/// with from what is kept, so ask of the project the timeline shown was made
/// of; of a point far up a long list the steps to it are cut again.
#[wasm_bindgen(js_name = seenAtAngle)]
pub fn from_angle(project_json: &str, at: usize, angle: f64) -> Result<Option<StockAtAngle>, JsError> {
    watched(|| from_angle_of(project_json, at, angle).map_err(|e| JsError::new(&e)))
}

/// [`from_angle`] with its failure as text, which is tested natively.
fn from_angle_of(project_json: &str, at: usize, angle: f64) -> Result<Option<StockAtAngle>, String> {
    let project: Project = serde_json::from_str(project_json).map_err(|e| format!("Internal error: bad project data ({e})"))?;
    project.validate()?;
    let angle = Angle::of(angle).ok_or("Internal error: bad angle (no number)")?;
    let parts = parts_for(&project);
    let seen = TIMELINE.with(|kept| seen_at_angle(&project, at, angle, &mut kept.borrow_mut(), &parts));
    Ok(seen.map(|seen| StockAtAngle { seen }))
}

#[cfg(test)]
mod tests;
