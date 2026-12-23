//! How the material lies at the step [`super::wood_before`] is asked of: the
//! project the step is read from, the stock it may be read on, and where a
//! line the page draws lies on it.

use std::borrow::Cow;

use super::Workpiece;
use crate::geom::Point;
use crate::project::Project;
use crate::turn::Lie;

/// The material as it lies at a step.
pub(super) struct Lying<'a> {
    /// The project the step is read from: before a turn the project itself,
    /// after one the project as it lies ([`crate::turn::as_it_lies`]).
    pub(super) project: Cow<'a, Project>,
    /// Where the step's side begins in the list: its turn, or 0.
    pub(super) start: usize,
    /// The lie, and the material's size as it first lay: none before a turn.
    turned: Option<(Lie, [f64; 3])>,
}

impl<'a> Lying<'a> {
    /// Of the step at `index`. None from a turn to a slant on, where the stock
    /// is not worked out yet, and for a step after a turn that the lie
    /// refuses ([`crate::turn::step_refusals`]): its shapes are not where
    /// they would be read.
    pub(super) fn of(project: &'a Project, index: usize) -> Option<Lying<'a>> {
        if crate::turn::stretches(project)[index] == 0 {
            return Some(Lying { project: Cow::Borrowed(project), start: 0, turned: None });
        }
        if crate::turn::unbuilt::stock_waits(project, index).is_some() || !crate::turn::step_refusals(project, index).is_empty() {
            return None;
        }
        Some(Lying {
            project: crate::turn::as_it_lies(project, index),
            start: crate::turn::stretch_start(project, index),
            turned: Some((crate::turn::lies(project)[index], crate::views::size_of(project))),
        })
    }

    /// Whether `stock` lies so: not where a turn above could not be made.
    pub(super) fn is_of(&self, stock: &Workpiece) -> bool {
        self.turned.is_none_or(|(lie, _)| stock.lie() == lie)
    }

    /// Where a line lies on the stock. The page gives it on the page the
    /// step's shapes are kept on: the drawing as the material first lay, or
    /// an edge's own page ([`crate::turn::page`]).
    pub(super) fn line(&self, ends: [Point; 2]) -> [Point; 2] {
        match self.turned {
            None => ends,
            Some((lie, size)) => ends.map(crate::turn::page::from_page(lie, size)),
        }
    }
}
