//! What is cut from a list's bar while it turns: the round stock
//! ([`Around`]) as one more view of a stock laid from the axis.
//!
//! - **It is made when it is asked for** ([`Workpiece::round_stock`]), and
//!   kept once something was cut from it. A list that never asks has none.
//! - **It is kept by its own cuts alone** ([`Kept::own`]), as each view is.
//!   As it comes up a copy is lowered by what the views took, and each cut is
//!   taken from both. So it knows of a cut that ran on through a pocket of a
//!   view's that it did, and nothing is left standing between the two.
//!   A line that the cuts shortened further than the views had is kept so:
//!   where a view took its end and the cuts its middle, it takes both to know
//!   that it is gone.
//! - **The view up is brought up anew** as the round stock goes aside, so that
//!   what is cut next, at the same angle or another, meets the bar as turned.
//!
//! The bar is at the angle of the view up before and after, on the same side
//! of the list: a stretch that turns is no turn of the list.

use std::rc::Rc;

use super::{own, ByAngle, FromAngle, Lowered, Workpiece};
use crate::around::{Around, Cutting};
use crate::axis::Angle;
use crate::turn::Lying;
use crate::views::walk::sectors::Sectors;
use crate::views::THROUGH;

/// What was cut from the bar while it turned.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Kept {
    /// What those cuts alone left.
    own: Rc<Around>,
    /// The number of the side it was last cut on.
    pub(super) cut_on: usize,
}

/// The round stock of a bar while it is up: as the bar stands by every cut so
/// far, to be cut by a stretch that turns.
#[derive(Debug, Clone)]
pub struct RoundUp {
    stock: Around,
    /// The bar by the cuts that turned alone, with those of this stretch on the lines
    /// the views had lowered. The others are in `stock` ([`Cutting::beside`]).
    own: Around,
    /// The lines the views had lowered as it came up, and those of the corners.
    lowered: [Lowered; 2],
}

impl RoundUp {
    /// The bar as it stands.
    pub fn stock(&self) -> &Around {
        &self.stock
    }

    /// Takes a stretch of cuts: see [`Cutting`].
    pub fn cutting(&mut self) -> Cutting<'_> {
        Cutting::beside(&mut self.stock, &mut self.own)
    }

    /// What is kept of it: its own cuts alone on every line no cut shortened
    /// further than the views had, and each other as it stands.
    fn kept(&self) -> Around {
        let kept = |lowered: &Lowered, z: &[f32], alone: &[f32]| {
            let still: Vec<(u32, f32)> = lowered.still(z).into_iter().map(|(at, _)| (at, alone[at as usize])).collect();
            own::heights(z, &still).into_owned()
        };
        let [lines, corners] = &self.lowered;
        self.own.with(kept(lines, &self.stock.map().z, &self.own.map().z), kept(corners, self.stock.corners(), self.own.corners()))
    }
}

impl ByAngle {
    /// What the round stock says to the walk, by its own cuts.
    pub(super) fn sectors(&self) -> Option<Sectors> {
        self.round.as_ref().map(|round| Sectors::of(&round.own, self.bar.section))
    }

    /// The round stock by its own cuts, the bar uncut where there are none.
    fn own_round(&self) -> Rc<Around> {
        self.round.as_ref().map_or_else(|| Rc::new(Around::uncut(self.bar.section, self.bar.len, self.bar.cell)), |round| round.own.clone())
    }
}

impl Workpiece {
    /// Whether anything was cut from the bar while it turned.
    pub(crate) fn was_turned(&self) -> bool {
        self.by_angle().is_some_and(|(_, by)| by.round.is_some())
    }

    /// The round stock of a bar laid from the axis, lowered by every cut made
    /// at a fixed angle, those from the angle it is at now with them. None for
    /// a stock that is not laid so. Nothing of this stock changes until
    /// [`Workpiece::put_round_aside`].
    pub fn round_stock(&self) -> Option<RoundUp> {
        let (aside, by) = self.by_angle()?;
        let kept = by.put_aside(&self.map.z, &self.cut_by, &aside.lowered, aside.side);
        let own = (*by.own_round()).clone();
        let mut stock = own.clone();
        stock.lower_by(by.bar.section, &kept.iter().map(|view| &*view.own).collect::<Vec<_>>());
        let lowered = [Lowered::of(&own.map().z, &stock.map().z), Lowered::of(own.corners(), stock.corners())];
        Some(RoundUp { stock, own, lowered })
    }

    /// A bar like this one with the lines `lines` in place of its own and nothing else cut, as it is
    /// seen at each of `angles`, in this stock's frame there: what this one would hold at those
    /// angles, had it been turned to just that. Those of the corners are taken as uncut, for no view
    /// reads them. None for a stock not laid from the axis.
    pub(crate) fn as_if_turned_to(&self, lines: Vec<f32>, angles: &[Angle]) -> Option<Vec<FromAngle>> {
        let (aside, by) = self.by_angle()?;
        let mut alone = ByAngle::first(by.bar.section, aside.size, by.bar.cell);
        let uncut = alone.own_round();
        alone.round = Some(Rc::new(Kept { own: Rc::new(uncut.with(lines, uncut.corners().to_vec())), cut_on: 1 }));
        let seen = |angle: Angle| {
            let lying = Lying::at(angle);
            let [_, wide, thickness] = alone.size(lying, aside.size);
            let mut z = alone.coming(Vec::new(), angle).z;
            // Right through where nothing is left, as [`Workpiece::lay_up`] has it.
            for (z, under) in z.iter_mut().zip(alone.under(&[], angle)) {
                if *z <= under + THROUGH as f32 {
                    *z = -thickness as f32;
                }
            }
            FromAngle { lying, map: alone.page(angle, wide, z), thickness, cut_by: Vec::new() }
        };
        Some(angles.iter().copied().map(seen).collect())
    }

    /// Of each place of `asked`, a cell along the bar and a thickness in mm: how thick
    /// the bar is across its thinnest there, where that is under the thickness: by the
    /// lines from the axis ([`Around::thinner`]), and as high as it stands from its
    /// underside to its top as it lies, which knows of what a cut from there left beside
    /// the axis. Never less than it is. None for a stock not laid from the axis.
    pub(crate) fn thinner(&self, asked: &[(usize, f64)]) -> Option<Vec<Option<f64>>> {
        let (aside, by) = self.by_angle()?;
        let kept = by.put_aside(&self.map.z, &self.cut_by, &aside.lowered, aside.side);
        let lines = by.own_round().thinner(by.bar.section, &kept.iter().map(|view| &*view.own).collect::<Vec<_>>(), asked);
        let high = self.as_high(&aside.under);
        let both = |(&(column, least), lines): (&(usize, f64), Option<f64>)| {
            let high = Some(high[column]).filter(|high| *high < least);
            lines.into_iter().chain(high).reduce(f64::min)
        };
        Some(asked.iter().zip(lines).map(both).collect())
    }

    /// How high the bar stands at each place along it from the lowest of its underside
    /// to its top, mm, as it lies: 0 where nothing is left.
    fn as_high(&self, under: &[f32]) -> Vec<f64> {
        let mut ends = vec![[f32::INFINITY, f32::NEG_INFINITY]; self.map.nx];
        for (tops, under) in self.map.z.chunks(self.map.nx).zip(under.chunks(self.map.nx)) {
            for (([low, high], top), under) in ends.iter_mut().zip(tops).zip(under) {
                if f64::from(top - under) > THROUGH {
                    (*low, *high) = (low.min(*under), high.max(*top));
                }
            }
        }
        ends.into_iter().map(|[low, high]| f64::from(high - low).max(0.0)).collect()
    }

    /// Takes back the round stock [`Workpiece::round_stock`] gave, once a
    /// stretch that turns was cut from it, and brings the view up to the bar as
    /// it was left. Where nothing was cut this stock stays as it is, to the
    /// bit. `stride` is that of [`Workpiece::turn_to`].
    ///
    /// Panics on a stock not laid from the axis, which gave none.
    pub fn put_round_aside(&mut self, round: RoundUp, stride: usize) {
        let (aside, by) = self.by_angle().expect("a round stock is of a bar laid from the axis");
        let own = round.kept();
        if own == *by.own_round() {
            return;
        }
        let kept = Kept { own: Rc::new(own), cut_on: aside.side };
        let by = ByAngle { round: Some(Rc::new(kept)), ..by.clone() };
        let (lying, size, side, parts) = (aside.lying, aside.size, aside.side, !self.cut_by.is_empty());
        let views = by.put_aside(&self.map.z, &self.cut_by, &aside.lowered, side);
        self.lay_up(by.coming(views, by.up), by, lying, size, side, parts, stride);
    }
}

#[cfg(test)]
mod tests;
