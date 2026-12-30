//! The angle the bar is turned to along a tool path, for the 3D view to draw the path of a
//! step that turns the bar wound round it. Worked out in `inlay_core::around::BarAngles`;
//! this only hands it out.

use wasm_bindgen::prelude::*;

use crate::{PocketPreview, StockTimeline};

#[wasm_bindgen]
impl PocketPreview {
    /// How far the bar is turned at the start and at the end of each piece of
    /// [`PocketPreview::path`]: two numbers a piece, degrees, in its order. The machine's
    /// sign is not in them; at 90 the back face is up. They wind on past one turn, below 0 too, and go
    /// back by whole turns where the file calls them off. Empty for a step that does not
    /// turn the bar in its cuts or between them: only a step out of the list does.
    #[wasm_bindgen(getter)]
    pub fn turned(&self) -> Vec<f32> {
        let Some(listed) = &self.listed else { return Vec::new() };
        let file = &self.preview.built.interpreted;
        flat(listed.bar.as_ref().map(|bar| bar.turned(&listed.step_id, &file.segments, file)))
    }
}

#[wasm_bindgen]
impl StockTimeline {
    /// The same for each piece of [`StockTimeline::path`] of a step: the angles the file it
    /// is cut by says there, with the steps before it in that file.
    pub fn turned(&self, step: usize) -> Vec<f32> {
        flat(self.bar.as_ref().map(|bar| self.timeline.turned(bar, step)))
    }
}

fn flat(turned: Option<Vec<[f64; 2]>>) -> Vec<f32> {
    turned.unwrap_or_default().into_iter().flatten().map(|a| a as f32).collect()
}

#[cfg(test)]
mod tests;
