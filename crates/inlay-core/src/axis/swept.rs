//! How far from the axis the bar reaches as it turns, which the tool travels
//! over; and what stands out furthest of it and the chucks that turn with it,
//! which is held against the bed ([`super::over_bed`]).

use super::BarShape;
use crate::project::Project;

/// How far from the axis a bar reaches as it turns, mm: half the diagonal of
/// a rectangular section `deep` by `thick`, half the width of a round one,
/// which is as thick as it is deep. The circle is the one the bar's shape
/// says ([`crate::views::Shape::swept`]), the one place that reckons it.
pub(crate) fn swept(shape: BarShape, deep: f64, thick: f64) -> f64 {
    let shape = match shape {
        BarShape::Rectangular => crate::views::Shape::Rectangular { deep, thick },
        BarShape::Round => crate::views::Shape::Round { diameter: thick },
    };
    shape.swept() / 2.0
}

/// How far from the axis the bar of `project` reaches as it turns, mm, of the
/// project as it is or as its material lies at a step; None on the bed.
pub(super) fn of(project: &Project) -> Option<f64> {
    let bar = project.base.held.bar()?;
    let [_, deep, thick] = crate::views::size_of(project);
    // At a slant the page and the thickness are those of the box round the
    // bar, which sweeps more than the bar does.
    Some(bar.slanted.map_or_else(|| swept(bar.shape, deep, thick), |bar| bar.sweeps()))
}

/// Which of them stands out the furthest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Widest {
    Bar,
    Chuck,
    Tailstock,
    SecondChuck,
}

impl Widest {
    /// Of a bar that sweeps `bar` from the axis in a chuck that sweeps a circle
    /// `chuck` wide, its jaws and all, with what stands at its far end and how
    /// wide it is ([`super::far_end::standing`]): which, and how far from the
    /// axis it reaches.
    pub(super) fn of(bar: f64, chuck: f64, far_end: Option<(Widest, f64)>) -> (Widest, f64) {
        let chuck = (Widest::Chuck, chuck / 2.0);
        let far_end = far_end.map(|(what, wide)| (what, wide / 2.0));
        [chuck].into_iter().chain(far_end).fold((Widest::Bar, bar), |most, one| if one.1 > most.1 { one } else { most })
    }
}
