//! A placed part's outline with the bar round it, as the panel of a lathe profile draws
//! it: the outline the step is built from, in lengths counted from the part's low end.

use serde::Serialize;

use super::{round_along, Outline};
use crate::axis::{far_end_held, JawsGrip};
use crate::model::Triangle;
use crate::project::{PlacedModel, Project};
use crate::views::{size_of, Shape};

/// A stretch no longer than this along the bar is not said by itself, mm, as the step
/// says none.
const SHORT: f64 = 0.01;

const ON_THE_BED: &str = "The stock is held on the bed: a part is turned on the 4th axis.";

/// See the module. All in mm, to a ten-thousandth.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TurnedOutline {
    /// Why there is none, in words; the rest is then empty.
    pub error: Option<String>,
    /// Where the part's low end lies along the bar, from the jaws' tips.
    pub low: f64,
    pub length: f64,
    /// From the low end up: how far from it, and how far from the axis. A shoulder is two
    /// points at one place.
    pub points: Vec<[f64; 2]>,
    /// The places the ends of a stretch are picked from, in order, both ends of the part
    /// among them.
    pub corners: Vec<f64>,
    pub not_round: Vec<NotRound>,
    pub bar: BarSeen,
}

/// Where a part is not round, from its low end.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct NotRound {
    pub from: f64,
    pub to: f64,
}

/// The bar a part is turned from, along it from the first chuck's jaws' tips: what is
/// free of it, `length` long.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BarSeen {
    pub length: f64,
    /// The circle it sweeps as it turns, from the axis.
    pub reaches: f64,
    /// How far the bar goes on in each chuck's jaws, past its two ends: to draw, and no
    /// part of the stock.
    pub jaws_grip: JawsGrip,
    /// Whether anything holds its far end.
    pub far_held: bool,
}

/// The outline of the part placed as `placed`, `triangles` being the model's own.
pub fn turned_outline(project: &Project, placed: &PlacedModel, triangles: &[Triangle]) -> TurnedOutline {
    made(project, placed, triangles).unwrap_or_else(|why| TurnedOutline { error: Some(why), ..TurnedOutline::default() })
}

fn made(project: &Project, placed: &PlacedModel, triangles: &[Triangle]) -> Result<TurnedOutline, String> {
    let Some(shape) = Shape::of(project).filter(|_| project.base.held.on_axis()) else {
        return Err(ON_THE_BED.to_string());
    };
    placed.validate()?;
    let [long, deep, thick] = size_of(project);
    let part: Vec<Triangle> = placed.place(triangles).iter().map(|t| t.map(|[x, y, z]| [x, y - deep / 2.0, z - thick / 2.0])).collect();
    let outline = Outline::of(&part);
    let (low, high) = outline.ends().ok_or_else(|| format!("\"{}\" has no triangles to take an outline from.", placed.name))?;
    let from_low = |x: f64| written(x - low);
    let mut corners: Vec<f64> = outline.corners().iter().map(|corner| from_low(corner.x)).collect();
    corners.dedup();
    Ok(TurnedOutline {
        error: None,
        low: written(low),
        length: from_low(high),
        points: outline.points().iter().map(|[x, r]| [from_low(*x), written(*r)]).collect(),
        corners,
        not_round: round_along(&part, &outline)
            .into_iter()
            .filter(|one| !one.round && one.to - one.from > SHORT)
            .map(|one| NotRound { from: from_low(one.from), to: from_low(one.to) })
            .collect(),
        bar: BarSeen { length: written(long), reaches: written(shape.swept() / 2.0), jaws_grip: JawsGrip::of(project), far_held: far_end_held(project) },
    })
}

fn written(mm: f64) -> f64 {
    (mm * 1e4).round() / 1e4 + 0.0
}
