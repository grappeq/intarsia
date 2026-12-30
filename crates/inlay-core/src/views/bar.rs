//! The shape of a bar on the 4th axis, seen along the axis: how high it
//! reaches over a stretch across, how large it is seen at an angle, and the
//! circle it sweeps as it is turned.
//!
//! The one place that says it, of a rectangular bar and a round one alike.
//! [`walk`](super::walk) asks it of a bar at any angle; the stock of a round
//! bar at quarter angles is laid from it too ([`round`](super::round)).

use super::walk::{Rectangle, Section};
use crate::axis::BarShape;
use crate::geom::length;
use crate::project::Project;

/// The section of a bar, its middle on the axis. Sizes in mm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    /// `deep` across and `thick` high as it first lies.
    Rectangular { deep: f64, thick: f64 },
    Round { diameter: f64 },
}

impl Shape {
    /// Of a project's bar; None on the bed, and with no drawing to say how
    /// deep the bar is.
    pub fn of(project: &Project) -> Option<Shape> {
        let bar = project.base.held.bar()?;
        project.design.as_ref()?;
        let [_, deep, thick] = super::size_of(project);
        Some(match bar.shape {
            BarShape::Rectangular => Shape::Rectangular { deep, thick },
            BarShape::Round => Shape::Round { diameter: thick },
        })
    }

    /// How wide and how high the bar is seen, turned by `angle` degrees from
    /// how it first lay.
    pub fn seen(&self, angle: f64) -> [f64; 2] {
        self.half(angle).map(|half| 2.0 * half)
    }

    /// How wide the circle is that the bar sweeps as it is turned about the
    /// axis: from corner to corner of a rectangular bar, the diameter of a
    /// round one.
    pub fn swept(&self) -> f64 {
        match *self {
            Shape::Rectangular { deep, thick } => length(deep, thick),
            Shape::Round { diameter } => diameter,
        }
    }

    /// The directions round the axis its corners stand in, degrees as
    /// [`crate::axis::Angle`] counts: none of a round one.
    pub(crate) fn corners(&self) -> Vec<f64> {
        match *self {
            Shape::Rectangular { deep, thick } => {
                let at = deep.atan2(thick).to_degrees();
                vec![at, 180.0 - at, 180.0 + at, 360.0 - at]
            }
            Shape::Round { .. } => Vec::new(),
        }
    }

    /// How far above the axis the bar as it first lay reaches at a place
    /// `off` the middle, mm: 0 beside it.
    pub(crate) fn roof_at(&self, off: f64) -> f64 {
        self.roof(0.0, off, off)
    }

    /// The highest above the axis the bar reaches, turned by `angle` degrees,
    /// over the stretch `from` to `to` across, counted from the axis, mm;
    /// beside it, as high as its edge there.
    pub(crate) fn roof_over(&self, angle: f64, from: f64, to: f64) -> f64 {
        self.roof(angle, from, to)
    }
}

impl Section for Shape {
    fn half(&self, angle: f64) -> [f64; 2] {
        match *self {
            Shape::Rectangular { deep, thick } => Rectangle { deep, thick }.half(angle),
            Shape::Round { diameter } => [diameter / 2.0; 2],
        }
    }

    fn roof(&self, angle: f64, u0: f64, u1: f64) -> f64 {
        match *self {
            Shape::Rectangular { deep, thick } => Rectangle { deep, thick }.roof(angle, u0, u1),
            Shape::Round { diameter } => {
                let r = diameter / 2.0;
                // The place of the stretch nearest the middle: the highest.
                let u = 0.0f64.clamp(u0.min(r), u1.max(-r)).clamp(-r, r);
                (r * r - u * u).max(0.0).sqrt()
            }
        }
    }
}
