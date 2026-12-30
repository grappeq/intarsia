//! A flat mill standing over a bar that turns under it, and how low its tip may
//! go over an outline.

use crate::geom::length;
use super::chain::{values, At};
use super::groove;
use super::outline::{corners, Outline};
use super::search::{Search, Want};
use super::staircase::never_under;

/// How far under the mill's edge a wall counts as only touched. Places along the
/// bar are worked out to far less, and far less is ever cut.
pub(super) const TOUCH: f64 = 1e-6;

/// A flat end mill over the turning bar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlatMill {
    /// Half its width, over 0.
    pub radius: f64,
    /// How far its middle stands beside the bar's axis, 0 or more: 0 with its
    /// middle over the axis, `radius` with its rim over it.
    pub off: f64,
}

/// How low a mill's tip may go at each place of its middle, as a chain of straight
/// pieces.
///
/// At an upright step the mill may stand at the lower height: it touches the wall
/// there and no more. A groove just as wide as the mill is three points at one
/// place, high, low and high.
#[derive(Debug, Clone, PartialEq)]
pub struct Heights {
    pub(super) points: Vec<At>,
}

impl Heights {
    /// The points in order along the bar: the place of the mill's middle, and the
    /// height of the tip over the axis.
    pub fn points(&self) -> &[[f64; 2]] {
        &self.points
    }

    /// The lowest the tip may go with the mill's middle at `x`; None past the ends
    /// of the stretch.
    pub fn at(&self, x: f64) -> Option<f64> {
        values(&self.points, x).reduce(f64::min)
    }
}

impl FlatMill {
    /// The radius the mill leaves on the bar at `along` along it from the mill's
    /// middle, either way, over a whole turn with its tip `height` over the axis.
    /// None where the mill is not over the bar.
    pub fn leaves(&self, height: f64, along: f64) -> Option<f64> {
        (along.abs() <= self.radius).then(|| length(height.max(0.0), self.gap(along)))
    }

    /// How far beside the axis the mill's rim stands at `along` from its middle: 0
    /// where the mill is over the axis.
    pub(super) fn gap(&self, along: f64) -> f64 {
        let half = (self.radius * self.radius - along * along).max(0.0).sqrt();
        (self.off.abs() - half).max(0.0)
    }

    /// How far along from its middle the mill still is over the axis.
    pub(super) fn over_the_axis(&self) -> f64 {
        let off = self.off.abs();
        (self.radius * self.radius - off * off).max(0.0).sqrt()
    }

    /// The lowest the tip may go with the mill's middle at `x` so that it cuts
    /// nowhere into `outline`: never too low, and less than 0.001 mm too high. Never
    /// under the axis.
    ///
    /// The whole of the outline under the mill is asked, so a shoulder just inside
    /// its edge is seen; one that only touches the edge does not hold it up.
    /// Between the two walls of a groove as wide as the mill, or less than 0.01 mm
    /// narrower, the walls do not hold it up at the groove's middle.
    pub fn lowest_at(&self, outline: &Outline, x: f64) -> f64 {
        let height = self.lowest_over(outline, x, x);
        groove::as_wide(self, outline).filter(|g| (g - x).abs() <= TOUCH).map(|g| groove::floor(self, outline, g)).fold(height, f64::min)
    }

    /// The lowest the tip may go at each place of the mill's middle between two:
    /// [`FlatMill::lowest_at`] for all of them at once. **A straight move along the
    /// chain cuts nowhere into the outline**, between its points either. It stands
    /// at most 0.005 mm over the lowest, and at it on a cylinder.
    ///
    /// The highest that a whole stretch of middles asks for is worked out at once,
    /// each place of the outline taken as near the mill as any of them brings it.
    /// Where that is more than what the ends of the stretch ask for, it is halved.
    /// A shoulder comes under the mill's edge a radius before it and leaves it a
    /// radius past it: the stretches end there, and at the outline's other corners.
    pub fn lowest_along(&self, outline: &Outline, from: f64, to: f64) -> Heights {
        if to <= from {
            return Heights { points: vec![[from, self.lowest_at(outline, from)]] };
        }
        let grooves: Vec<f64> = groove::as_wide(self, outline).filter(|x| *x >= from && *x <= to).collect();
        let ends = outline.steps().map(|s| s.0).chain(corners(outline.points()).into_iter().map(|c| c.x));
        let ends = ends.flat_map(|x| [x - self.radius, x + self.radius]);
        let places = in_order(ends.chain(grooves.iter().copied()), from, to);
        let runs = never_under(&places, self.radius / 4.0, |a, b| Some(self.lowest_over(outline, a, b)));
        let mut points = runs.into_iter().next().unwrap_or_default();
        for x in grooves {
            groove::go_down(&mut points, x, groove::floor(self, outline, x));
        }
        Heights { points }
    }

    /// How high the bar `left` stands under the mill at each place of its middle between two,
    /// counted from the axis, with a `strip` along the bar left out at both its sides. Never too
    /// low, and too high by no more than [`FlatMill::lowest_along`].
    pub fn stands_along(&self, left: &Outline, from: f64, to: f64, strip: f64) -> Heights {
        if to <= from {
            return Heights::level(from, from, self.height_over(left, from, from, strip));
        }
        let within = self.radius - strip;
        let ends = left.steps().map(|s| s.0).chain(corners(left.points()).into_iter().map(|c| c.x));
        let places = in_order(ends.flat_map(|x| [x - within, x + within]), from, to);
        let runs = never_under(&places, self.radius / 4.0, |a, b| Some(self.height_over(left, a, b, strip)));
        Heights { points: runs.into_iter().next().unwrap_or_default() }
    }

    /// A height that is low enough for no middle between two places, and that one
    /// of them needs or nearly.
    fn lowest_over(&self, outline: &Outline, from: f64, to: f64) -> f64 {
        self.height_over(outline, from, to, TOUCH)
    }

    /// As [`FlatMill::lowest_over`], with `slack` of the mill's edge left out at
    /// both sides.
    pub(super) fn height_over(&self, outline: &Outline, from: f64, to: f64, slack: f64) -> f64 {
        let search = Search {
            mill: *self,
            chain: outline.points(),
            want: Want::Height,
            middle: (from + to) / 2.0,
            half: (to - from) / 2.0,
            from: from - self.radius + slack,
            to: to + self.radius - slack,
            within: 1e-4,
        };
        search.run().map_or(0.0, |found| found.value)
    }
}

/// `places` between two in order, the two with them, and none twice.
pub(super) fn in_order(places: impl Iterator<Item = f64>, from: f64, to: f64) -> Vec<f64> {
    let near = TOUCH / 2.0;
    let mut out: Vec<f64> = places.filter(|x| *x > from + near && *x < to - near).collect();
    out.sort_by(f64::total_cmp);
    out.dedup_by(|b, a| *b - *a <= near);
    out.insert(0, from);
    out.push(to);
    out
}
