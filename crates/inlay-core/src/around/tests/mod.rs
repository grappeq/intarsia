//! The round stock: how it is laid, how a cut is taken from it, and what is
//! read from it.

use super::*;
use crate::sim::ToolProfile;

mod agree;
pub(super) mod as_it_was;
mod corners;
mod held;
mod laid;
mod left;
mod lines;
mod measure;
mod measure_checked;
mod order;
pub(crate) mod part;
pub(super) mod run;
mod round_at_once;
mod shown;
pub(crate) mod slow;
mod thin;
mod wrong_hand;
mod wrong_place;
mod wrong_radius;

const ROUND: Shape = Shape::Round { diameter: 20.0 };
const FLAT_BAR: Shape = Shape::Rectangular { deep: 20.0, thick: 9.0 };

/// The bar turned from one angle to another under a tool that stands.
fn turned(at: P3, from: f64, to: f64) -> Stroke {
    Stroke { from: at, to: at, turned: [from, to] }
}

/// The bar uncut, and after `strokes` of `tool`.
fn cut(shape: Shape, len: f64, cell: f64, tool: &ToolProfile, strokes: &[Stroke]) -> (Around, Around) {
    let fresh = Around::uncut(shape, len, cell);
    let mut stock = fresh.clone();
    let mut cutting = stock.cutting();
    for stroke in strokes {
        cutting.cut(tool, stroke);
    }
    (fresh, stock)
}
