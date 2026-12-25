//! The spindle's housing over a chuck whose jaws are typed: how high it must
//! be there, stretch by stretch of the jaws ([`super::Set`]) in the place of
//! one cylinder as wide as the chuck sweeps.
//!
//! The housing reaches from the tool's middle towards the chuck as far as its
//! side that faces it does. From where that comes within what is kept of a
//! stretch, along the bar, its underside is to be as much above the stretch's
//! circle, wherever across the bar the tool stands. Behind the last stretch,
//! which ends at the chuck's face, everything counts as tall as the tallest of
//! the jaws and the chuck's body, without end.
//!
//! Nothing is asked of cuts alone: a rapid is a move as any other.

use super::jaws::with_the_chuck;
use super::{JawStretch, Set, MOST_STEPS};
use crate::sim::kept;
use crate::stick_out::Side;
use crate::toolpath::P3;

/// The jaws of one chuck and the housing's side that faces them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct HousingOver {
    side: Side,
    /// Where the jaws' tips lie along the bar, and how high the axis, in the
    /// frame the moves are in.
    tips: f64,
    axis: f64,
    /// From the tips back, and last what is behind the jaws.
    stretches: [JawStretch; MOST_STEPS + 1],
    count: usize,
    /// How far the housing reaches towards the chuck, and how far its
    /// underside is over the collet's; None where it reaches no further than
    /// the collet, which is kept off the tips' wall.
    housing: Option<(f64, f64)>,
}

impl HousingOver {
    /// Of the jaws `set` whose tips lie at `tips`, on a chuck whose body
    /// reaches `body` from the axis, on the housing's `side`, `housing` far and
    /// high ([`crate::sim::Holder::spindle`] turned about).
    pub(super) fn new(set: &Set, side: Side, tips: f64, axis: f64, body: f64, housing: Option<(f64, f64)>) -> HousingOver {
        let (stretches, count) = with_the_chuck(Some(set), body);
        HousingOver { side, tips, axis, stretches, count, housing }
    }

    /// How far the tool's middle is from the tips at `x`, away from the chuck.
    fn off(&self, x: f64) -> f64 {
        match self.side {
            Side::Left => x - self.tips,
            Side::Right => self.tips - x,
        }
    }

    /// Each circle the housing is to be above, and how far off the tips the
    /// tool's middle is where it begins to be over it.
    fn circles(&self, reach: f64, keep: f64) -> impl Iterator<Item = (f64, f64)> + '_ {
        self.stretches[..self.count].iter().map(move |stretch| (reach + kept(keep) - stretch.from, stretch.radius))
    }

    /// Where along the bar the tool's middle is as the housing begins to be
    /// over each circle.
    pub(super) fn changes(&self, keep: f64) -> Vec<f64> {
        let at = |off: f64| match self.side {
            Side::Left => self.tips + off,
            Side::Right => self.tips - off,
        };
        self.housing.map_or_else(Vec::new, |(reach, _)| self.circles(reach, keep).map(|(within, _)| at(within)).collect())
    }

    /// How far a bit must stick out for the housing over it to pass above the
    /// jaws and the chuck by `keep` on the straight move of the tip from `from`
    /// to `to`, mm: said only where that is more than `than` and than 0. None
    /// where it passes beside them, however far the bit sticks out.
    pub(crate) fn least_out(&self, keep: f64, from: P3, to: P3, than: f64) -> Option<f64> {
        let (reach, up) = self.housing?;
        let (a, b) = (self.off(from[0]), self.off(to[0]));
        let mut most = None;
        let mut than = than.max(0.0);
        for (within, radius) in self.circles(reach, keep) {
            if a.min(b) >= within {
                continue;
            }
            // How high the tip is where the move comes within it.
            let crosses = || from[2] + (to[2] - from[2]) * (within - a) / (b - a);
            let height = |off: f64, z: f64| if off < within { z } else { crosses() };
            let lowest = height(a, from[2]).min(height(b, to[2])) - self.axis;
            let out = radius + keep - up - lowest;
            if out > than {
                (most, than) = (Some(out), out);
            }
        }
        most
    }

    /// Whether the housing passes nearer than `keep` to the jaws or the chuck
    /// with the tool's middle at `x` and the collet's underside `collet` over
    /// the axis.
    pub(super) fn too_low(&self, keep: f64, x: f64, collet: f64) -> bool {
        self.housing.is_some_and(|(reach, up)| self.circles(reach, keep).any(|(within, radius)| self.off(x) < within && collet + up < radius + kept(keep)))
    }
}
