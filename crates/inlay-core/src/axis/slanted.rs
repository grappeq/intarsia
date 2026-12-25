//! A bar as it lies at a slant: its own section and the angle it is seen at.
//!
//! The project as the bar lies there has a page as wide as the bar is seen
//! and a thickness as high ([`crate::turn::as_it_lies`]), which is the box
//! round the bar and not the bar. What asks how far the bar sweeps, or how
//! high it reaches at a place, asks it here.

use crate::project::Project;
use crate::turn::Slant;
use crate::views::Shape;

/// The section of a bar as it first lay, and the slant it lies at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slanted {
    section: Shape,
    slant: Slant,
}

impl Slanted {
    /// Of the bar of `project` as it first lies; None on the bed, and with no
    /// drawing to say how deep it is.
    pub(crate) fn of(project: &Project, slant: Slant) -> Option<Slanted> {
        Some(Slanted { section: Shape::of(project)?, slant })
    }

    /// The bar's own section, as it first lay.
    pub(super) fn section(&self) -> Shape {
        self.section
    }

    /// How far from the axis the bar reaches as it turns, mm.
    pub(super) fn sweeps(&self) -> f64 {
        self.section.swept() / 2.0
    }

    /// The highest the bar reaches over the axis from `from` to `to` across,
    /// counted from the axis, mm.
    pub(super) fn roof(&self, from: f64, to: f64) -> f64 {
        self.section.roof_over(self.slant.angle().degrees(), from, to)
    }

    /// The angle the bar is seen at.
    pub(crate) fn angle(&self) -> super::Angle {
        self.slant.angle()
    }

    /// The height of the bar's underside at `at` across, both counted from
    /// the axis, mm: the section is the same turned half round.
    pub(crate) fn underside(&self, at: f64) -> f64 {
        -self.roof(-at, -at)
    }

    /// How thick the bar is straight down at `at` across, counted from the
    /// axis, mm: 0 beside it.
    pub(crate) fn thick_at(&self, at: f64) -> f64 {
        let half = self.section.seen(self.slant.angle().degrees())[0] / 2.0;
        if at.abs() >= half { 0.0 } else { (self.roof(at, at) - self.underside(at)).max(0.0) }
    }
}
