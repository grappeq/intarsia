//! A step's own preview where a step of the list turns the bar in its cuts: the file and
//! the stock as the list has them, and the bar seen round after the step, for the 3D view.
//! Worked out in `inlay_core::timeline::from_the_list`; this only hands it out.

use std::rc::Rc;

use inlay_core::around::{BarAngles, Shown};
use inlay_core::project::Project;
use inlay_core::timeline::{by_the_list, from_the_list, Against, FromTheList};
use serde_json::{json, Value};
use wasm_bindgen::prelude::*;

use crate::gate::Gate;
use crate::{parts_for, PocketPreview, MODEL_MAPS, TIMELINE};

/// What a preview out of the list has beside one simulated by itself.
pub(crate) struct Listed {
    simulated_cell: f64,
    against: Vec<Against>,
    round: Option<Rc<Shown>>,
    /// What the angles in its file hang on, and the step they are asked of.
    pub(crate) bar: Option<BarAngles>,
    pub(crate) step_id: String,
}

impl Listed {
    /// Its words in [`PocketPreview::info`].
    pub(crate) fn put_in(&self, start: [f64; 2], info: &mut Value) {
        info["fromList"] = true.into();
        info["start"] = json!(start);
        info["simulatedCell"] = json!(self.simulated_cell);
        info["against"] = json!(self.against);
    }
}

/// The preview of a step's pocket out of the list, from what is kept of the list and with
/// the parts' maps at hand. None for a step that is simulated by itself ([`by_the_list`]).
pub(crate) fn preview(project: &Project, step_id: &str) -> Option<Result<PocketPreview, Vec<String>>> {
    let parts = parts_for(&*by_the_list(project, step_id)?);
    let shown = TIMELINE.with(|kept| MODEL_MAPS.with(|maps| from_the_list(project, step_id, &mut kept.borrow_mut(), Some(&maps.borrow()), &parts)))?;
    Some(shown.map(|FromTheList { preview, simulated_cell, against, round }| PocketPreview { preview: Rc::new(preview), gate: Gate::of(project), listed: Some(Listed { simulated_cell, against, round, bar: BarAngles::of(project), step_id: step_id.to_string() }) }))
}

#[wasm_bindgen]
impl PocketPreview {
    /// How the bar seen round after the step is laid, `[columns, rows, cell, start,
    /// reaches]` as `StockTimeline.roundGrid` gives it. Undefined for a step on a flat
    /// stock: one simulated by itself, and one of the list before the bar is turned in a cut.
    #[wasm_bindgen(getter, js_name = roundGrid)]
    pub fn round_grid(&self) -> Option<Vec<f64>> {
        self.shown_round().map(crate::turned::grid_of)
    }

    /// How far from the axis material stands, mm, as `StockTimeline.roundRadii` gives it.
    /// Undefined where [`PocketPreview::round_grid`] is.
    #[wasm_bindgen(getter, js_name = roundRadii)]
    pub fn round_radii(&self) -> Option<Vec<f32>> {
        self.shown_round().map(|shown| shown.radii.clone())
    }

    /// How the bar differs from the parts checked, mm, as `StockTimeline.roundAgainst` gives
    /// it. Undefined where [`PocketPreview::round_grid`] is, and where no part is checked.
    #[wasm_bindgen(getter, js_name = roundAgainst)]
    pub fn round_against(&self) -> Option<Vec<f32>> {
        self.shown_round().map(|shown| shown.against.clone()).filter(|against| !against.is_empty())
    }
}

impl PocketPreview {
    fn shown_round(&self) -> Option<&Shown> {
        self.listed.as_ref()?.round.as_deref()
    }
}

#[cfg(test)]
mod tests;
