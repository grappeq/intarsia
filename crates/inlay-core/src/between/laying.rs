//! The grids a part's maps are made on: those of the stock as the material
//! lies.
//!
//! In a list of the 24 lies alone they are the one sheet's
//! ([`Grid::as_lying`]). A list with a slant, or with a step that
//! turns the bar in its cuts, is laid from the axis, its quarter angles too
//! (`crate::views::by_angle`): its stock has other rows there, begun at another
//! place across, so its parts' maps are made on those and kept by keys of their
//! own.

use crate::against::Grid;
use crate::axis::BarShape;
use crate::project::Project;
use crate::turn::Lying;
use crate::views::Shape;

/// How the stock of a list is laid on its cells.
#[derive(Debug, Clone, Copy)]
pub struct Laying {
    /// Its grid as the material first lies.
    first: Grid,
    /// The material's size as it first lay.
    size: [f64; 3],
    /// The bar, in a list laid from the axis alone.
    bar: Option<Shape>,
}

impl Laying {
    /// Of the list of `project`: None for one with no drawing.
    pub fn of(project: &Project) -> Option<Laying> {
        let (grid, size) = (Grid::of(project)?, crate::views::size_of(project));
        let bar = Shape::of(project).filter(|_| crate::turn::laid_from_the_axis(project));
        let first = bar.map_or(grid, |bar| bar.grid(size, grid.cell, Lying::FIRST));
        Some(Laying { first, size, bar })
    }

    /// The one sheet a stock `size` large lies on whose first grid is `first`.
    #[cfg(test)]
    pub(super) fn on_the_sheet(first: Grid, size: [f64; 3]) -> Laying {
        Laying { first, size, bar: None }
    }

    /// The stock's grid as the material first lies: what a part's own map is
    /// made on.
    pub fn first(&self) -> Grid {
        self.first
    }

    pub(super) fn size(&self) -> [f64; 3] {
        self.size
    }

    /// The stock's grid as the material lies as `lying`. A slant is met in a
    /// list laid from the axis alone.
    pub(super) fn at(&self, lying: Lying) -> Grid {
        match (self.bar, lying) {
            (Some(bar), _) => bar.grid(self.size, self.first.cell, lying),
            (None, Lying::Lie(lie)) => self.first.as_lying(lie, self.size),
            (None, Lying::Slant(_)) => self.first,
        }
    }

    /// How the bar's section is shaped, in a list laid from the axis; else a
    /// rectangle, whose box is what is seen of it.
    pub(super) fn shape(&self) -> BarShape {
        match self.bar {
            Some(Shape::Round { .. }) => BarShape::Round,
            Some(Shape::Rectangular { .. }) | None => BarShape::Rectangular,
        }
    }

    /// The material's size as it is seen lying as `lying`.
    pub(super) fn size_at(&self, lying: Lying) -> [f64; 3] {
        lying.size(self.size, self.shape())
    }

    /// Whether the list is laid from the axis ([`crate::turn::laid_from_the_axis`]).
    pub(super) fn from_the_axis(&self) -> bool {
        self.bar.is_some()
    }
}
