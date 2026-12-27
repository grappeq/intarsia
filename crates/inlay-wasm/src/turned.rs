//! What the page draws of a part turned from its bar: the part's outline for the step's
//! panel, and the bar seen round at each point of the list for the 3D view. Worked out in
//! `inlay_core::lathe` and `inlay_core::around`; this only hands it out.

use inlay_core::around::Shown;
use inlay_core::lathe::turned_outline as outline_of;
use inlay_core::project::Project;
use wasm_bindgen::prelude::*;

use crate::{placed_of, to_json, triangles_of, StockTimeline};

/// The outline of a part on its bar, as `TurnedOutline` JSON: `{ error, low, length,
/// points, corners, notRound, bar }`. `triangles` are the model's own, nine numbers each,
/// as `modelMap` takes them, `placed_json` its `PlacedModel` and `project_json` the
/// `Project`. All in mm.
///
/// - `error`: why there is none, in words, or null; the rest is then empty.
/// - `low`: where the part's low end lies along the bar from the jaws' tips,
///   and `length` the part's length. Every place below but the bar's counts from the low
///   end, as `from` and `to` of a lathe profile do.
/// - `points`: the outline from the low end up, `[place, distance from the axis]`; a
///   shoulder is two points at one place.
/// - `corners`: the places a handle catches on, in order, both ends among them.
/// - `notRound`: where the part is not round, `[{ from, to }]`.
/// - `bar`: `{ length, reaches, jawsGrip, farHeld }`, what is free of it from the jaws'
///   tips up, `length` long: `reaches` from the axis as it turns, `jawsGrip` how far it
///   goes on in each chuck's jaws past its two ends, `{ chuck, secondChuck }` as
///   `materialHeld` says it, to draw and no stock, `farHeld` whether anything holds its
///   far end.
///
/// Fails for data that is no part and no project.
#[wasm_bindgen(js_name = turnedOutline)]
pub fn turned_outline(triangles: &[f32], placed_json: &str, project_json: &str) -> Result<String, JsError> {
    turned_outline_of(triangles, placed_json, project_json).map_err(|e| JsError::new(&e))
}

fn turned_outline_of(triangles: &[f32], placed_json: &str, project_json: &str) -> Result<String, String> {
    if triangles.len() % 9 != 0 {
        return Err(format!("Internal error: a part's triangles are nine numbers each, and {} numbers are not", triangles.len()));
    }
    let placed = placed_of(placed_json)?;
    let project: Project = serde_json::from_str(project_json).map_err(|e| format!("Internal error: bad project data ({e})"))?;
    Ok(to_json(&outline_of(&project, &placed, &triangles_of(triangles))))
}

#[wasm_bindgen]
impl StockTimeline {
    /// How the bar seen round at a point of the list (0 the fresh stock, `n` after step
    /// `n`) is laid: `[columns, rows, cell, start, reaches]`. Column `i` has its middle at
    /// `start + (i + 0.5) * cell` mm along the bar. Row `k` goes out from the axis at
    /// `k * 360 / rows` degrees: row 0 is up as the bar first lay, and at 90 the back face
    /// is up. `reaches` is the circle the bar sweeps, mm from the axis. Empty until a step
    /// has turned the bar in its cuts, and for a point the list does not have.
    #[wasm_bindgen(js_name = roundGrid)]
    pub fn round_grid(&self, at: usize) -> Vec<f64> {
        self.shown_round(at).map(grid_of).unwrap_or_default()
    }

    /// How far from the axis material stands, mm, `rows * columns` numbers row by row,
    /// 0 where the bar is cut through or ends: of each block the furthest out. Empty
    /// where [`StockTimeline::round_grid`] is.
    #[wasm_bindgen(js_name = roundRadii)]
    pub fn round_radii(&self, at: usize) -> Vec<f32> {
        self.shown_round(at).map(|shown| shown.radii.clone()).unwrap_or_default()
    }

    /// As many numbers, how the bar differs from the parts checked, mm: over 0 for
    /// material left on one, under 0 for a cut into one, 0 where neither comes to the
    /// smallest difference said, NaN where no part is and where it was not held against
    /// the bar. Of each block the deepest cut, and with none the most left. Empty where
    /// no part is checked, and where [`StockTimeline::round_grid`] is.
    #[wasm_bindgen(js_name = roundAgainst)]
    pub fn round_against(&self, at: usize) -> Vec<f32> {
        self.shown_round(at).map(|shown| shown.against.clone()).unwrap_or_default()
    }
}

/// How a bar seen round is laid, as [`StockTimeline::round_grid`] says it.
pub(crate) fn grid_of(shown: &Shown) -> Vec<f64> {
    vec![shown.columns as f64, shown.rows as f64, shown.cell, shown.start, shown.reaches]
}

impl StockTimeline {
    fn shown_round(&self, at: usize) -> Option<&Shown> {
        self.timeline.snapshots.get(at)?.round.as_deref()
    }
}

#[cfg(test)]
mod tests;
