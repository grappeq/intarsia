//! How far there is material from one end of a stock to the other, for the shapes that
//! are kept within it: past its edge is air, and nothing of a shape is cut there.
//!
//! The stock of a bar ends at the jaws' tips, and the bar does not: it goes on in the
//! jaws. A shape that reaches past the tips is not cut off there, as it would be at a
//! free end, but left as it is drawn. The tool then goes where the shape is, and what
//! stands at the tips refuses the step ([`super::wall`]): cut off, it would be built
//! with a part of it left out.

use super::{FarEnd, JawsGrip, Tips};
use crate::geom::boolean::intersection;
use crate::geom::{Point, Region};
use crate::project::Project;

/// How far a bar is taken to go on in jaws of which it is not known how much they take
/// in, mm: more than any do.
const NOT_KNOWN: f64 = 100.0;

/// The material a drawing lies on, seen from above. Not the stock itself: see the module.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct WholeStock {
    along: [f64; 2],
    height: f64,
    region: Region,
    /// The stock itself, from tips to tips.
    stock: Region,
}

impl WholeStock {
    /// Of `project` as its stock lies: none without a drawing, which says its size.
    pub(crate) fn of(project: &Project) -> Option<WholeStock> {
        let (width, height) = project.design.as_ref()?.placed_size();
        let grip = JawsGrip::of(project);
        let past = |held: bool, grip: Option<f64>| if held { grip.unwrap_or(NOT_KNOWN) } else { 0.0 };
        let tips = Tips::of(project);
        let second = tips.is_some_and(|tips| tips.far_end() == FarEnd::Chuck);
        let along @ [from, to] = [-past(tips.is_some(), grip.chuck), width + past(second, grip.second_chuck)];
        let of = |[from, to]: [f64; 2]| Region::new(vec![[from, 0.0], [to, 0.0], [to, height], [from, height]]);
        Some(WholeStock { along, height, region: of([from, to]), stock: of([0.0, width]) })
    }

    pub(crate) fn region(&self) -> &Region {
        &self.region
    }

    /// What of `shape` lies on it. A shape past neither end of the stock is kept within
    /// the stock itself: it is the same, to the last digit too, as of a board.
    pub(crate) fn keeps(&self, shape: &Region) -> Vec<Region> {
        let [from, to] = [self.stock.outer[0][0], self.stock.outer[1][0]];
        let past = shape.outer.iter().any(|at| at[0] < from || at[0] > to);
        intersection(shape, std::slice::from_ref(if past { &self.region } else { &self.stock }))
    }

    /// Whether `at` is on it, or no more than `slack` past its edge.
    pub(crate) fn holds(&self, at: &Point, slack: f64) -> bool {
        let [from, to] = self.along;
        at[0] >= from - slack && at[0] <= to + slack && at[1] >= -slack && at[1] <= self.height + slack
    }

    /// `at`, on the edge where rounding leaves it a hair outside.
    pub(crate) fn on(&self, at: &Point) -> Point {
        [at[0].clamp(self.along[0], self.along[1]), at[1].clamp(0.0, self.height)]
    }
}
