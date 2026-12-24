//! What stands out furthest about the axis: the circle the bar sweeps as it
//! turns, the chuck, or the tailstock or second chuck. The tool travels over the widest of
//! them, and one put in goes across over them with Z fully up.

use super::{BarShape, Module};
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
    /// Of a bar that sweeps `bar` from the axis on `module`, with what stands
    /// at its far end and how wide it is ([`super::far_end::standing`]): which,
    /// and how far from the axis it reaches.
    pub(super) fn of(bar: f64, module: &Module, far_end: Option<(Widest, f64)>) -> (Widest, f64) {
        let chuck = (Widest::Chuck, module.chuck_diameter / 2.0);
        let far_end = far_end.map(|(what, wide)| (what, wide / 2.0));
        [chuck].into_iter().chain(far_end).fold((Widest::Bar, bar), |most, one| if one.1 > most.1 { one } else { most })
    }

    pub(crate) fn words(self) -> &'static str {
        match self {
            Widest::Bar => "the bar as it turns",
            Widest::Chuck => "the chuck",
            Widest::Tailstock => "the tailstock",
            Widest::SecondChuck => "the second chuck",
        }
    }
}
