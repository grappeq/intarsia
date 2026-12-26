//! How far from the axis the bar reaches as it turns, which the tool travels
//! over.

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
