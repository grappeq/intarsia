//! Where along the bar what holds it ends: the first jaws' tips, the place at the
//! far end where cutting stops, and what that end is held by.
//!
//! The one place that reads how a bar is held out of the project
//! ([`Bar::far_end`], [`Bar::length_not_said`]). All others ask it, and get places
//! along X in the frame the stock is drawn and a step is built in. The stock is
//! the material between the jaws alone: X 0 is the first jaws' tips, and its
//! length ends at the second chuck's, at the tailstock or at the bar's free end.
//! What the jaws hold is behind those, is no stock and has no number here: how far
//! they reach over it is worked out from the jaws ([`super::grips`]). `long`, where
//! it is asked for, is how long the stock is along X.

use super::places::{JAWS, SECOND_JAWS};
use super::{module_of, Bar, FarEnd, SetUpOn};
use crate::project::Project;

/// What of the bar a chuck's jaws hold, from their tips outward without end: no
/// step cuts it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Stretch {
    /// From where to where along the bar.
    pub(crate) from: f64,
    pub(crate) to: f64,
    /// Whose jaws, in words.
    pub(crate) jaws: &'static str,
}

/// See the module. Of one bar, on the module of one machine.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tips {
    bar: Bar,
    /// What the machine has at the far end, whether or not the bar is on it.
    has: FarEnd,
}

impl Tips {
    /// Where the tips of the first chuck's jaws are, whether or not the bar's
    /// length is said: the stock begins there.
    pub const FREE_FROM: f64 = 0.0;

    /// Of the bar of `project`; None on the bed.
    pub fn of(project: &Project) -> Option<Tips> {
        Some(Tips::on(project.base.held.bar()?, module_of(project).far_end))
    }

    /// Of `bar` on a machine that `has` that at the far end.
    pub(super) fn on(bar: &Bar, has: FarEnd) -> Tips {
        Tips { bar: *bar, has }
    }

    /// Whether how long the bar is between the jaws is still to be said: no step
    /// is cut until then.
    pub fn length_not_said(&self) -> bool {
        self.bar.length_not_said
    }

    /// Where the tips of the first chuck's jaws are, mm: the bar is free from
    /// there up. None where its length is not said, and nothing is built on it.
    pub fn first(&self) -> Option<f64> {
        (!self.bar.length_not_said).then_some(Tips::FREE_FROM)
    }

    /// What holds the bar's far end: nothing where that is free, and where the
    /// machine has nothing there. Where the bar was set up on something else than
    /// the machine has, no step is cut ([`super::refusal`]).
    pub fn far_end(&self) -> FarEnd {
        if self.said_held() { self.has } else { FarEnd::Nothing }
    }

    /// What the bar's far end was set up on, whatever the machine has now; None
    /// where it is free.
    pub fn set_up_on(&self) -> Option<SetUpOn> {
        self.bar.far_end
    }

    /// Whether the bar's far end is said to be held, whatever the machine has.
    pub fn said_held(&self) -> bool {
        self.bar.far_end.is_some()
    }

    /// Where cutting stops at the far end of a bar `long` long, mm: the second
    /// chuck's jaws' tips, the tailstock, or the bar's free end, each where the
    /// stock ends. None where its length is not said.
    pub fn far(&self, long: f64) -> Option<f64> {
        (!self.bar.length_not_said).then_some(long)
    }

    /// Where a bar `long` long goes on in the jaws of the chuck and of a second
    /// one, None where the bar is in none or its length is not said.
    pub(crate) fn in_the_jaws(&self, long: f64) -> [Option<Stretch>; 2] {
        let first = self.first().map(|tips| Stretch { from: f64::NEG_INFINITY, to: tips, jaws: JAWS });
        let second = self.far(long).filter(|_| self.far_end() == FarEnd::Chuck);
        [first, second.map(|tips| Stretch { from: tips, to: f64::INFINITY, jaws: SECOND_JAWS })]
    }
}
