//! What stands out furthest about the axis: the circle the bar sweeps as it
//! turns, the chuck, or the tailstock. The tool travels over the widest of
//! them, and one put in goes across over them with Z fully up.

use super::{BarShape, Module};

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

/// Which of them stands out the furthest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Widest {
    Bar,
    Chuck,
    Tailstock,
}

impl Widest {
    /// Of a bar that sweeps `bar` from the axis on `module`, with the
    /// tailstock or without: which, and how far from the axis it reaches.
    pub(super) fn of(bar: f64, module: &Module, tailstock: bool) -> (Widest, f64) {
        let chuck = (Widest::Chuck, module.chuck_diameter / 2.0);
        let tailstock = tailstock.then_some((Widest::Tailstock, module.tailstock_diameter / 2.0));
        [chuck].into_iter().chain(tailstock).fold((Widest::Bar, bar), |most, one| if one.1 > most.1 { one } else { most })
    }

    pub(crate) fn words(self) -> &'static str {
        match self {
            Widest::Bar => "the bar as it turns",
            Widest::Chuck => "the chuck",
            Widest::Tailstock => "the tailstock",
        }
    }
}
