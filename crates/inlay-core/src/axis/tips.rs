//! Where along the bar what holds it ends: the first jaws' tips, the place at the
//! far end where cutting stops, what that end is held by and what of the bar the
//! jaws hold.
//!
//! The one place that reads how a bar is held out of the project
//! ([`Bar::in_chuck`], [`Bar::in_far_chuck`], [`Bar::tailstock`]). All others ask
//! it, and get places along X in the frame the stock is drawn and a step is built
//! in: where X 0 lies on the bar is known here alone. `long`, where it is asked
//! for, is how long the stock is along X.

use super::places::{JAWS, SECOND_JAWS};
use super::{module_of, Bar, FarEnd};
use crate::project::Project;

/// A stretch of the bar that a chuck's jaws hold: no step cuts it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Stretch {
    /// From where to where along the bar, and how long that is as it was
    /// said, mm.
    pub(crate) from: f64,
    pub(crate) to: f64,
    pub(crate) long: f64,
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
    /// Of the bar of `project`; None on the bed.
    pub fn of(project: &Project) -> Option<Tips> {
        Some(Tips::on(project.base.held.bar()?, module_of(project).far_end))
    }

    /// Of `bar` on a machine that `has` that at the far end.
    pub(super) fn on(bar: &Bar, has: FarEnd) -> Tips {
        Tips { bar: *bar, has }
    }

    /// Where the tips of the first chuck's jaws are, mm: the bar is free from
    /// there up. None where it is not said.
    pub fn first(&self) -> Option<f64> {
        self.bar.in_chuck
    }

    /// The same, and where it is not said the low end of the stock: for what is
    /// drawn or warned of all the same.
    pub(crate) fn free_from(&self) -> f64 {
        self.first().unwrap_or(0.0)
    }

    /// What holds the bar's far end: nothing where that is free, and where the
    /// machine has nothing there.
    pub fn far_end(&self) -> FarEnd {
        if self.bar.tailstock { self.has } else { FarEnd::Nothing }
    }

    /// Whether the bar's far end is said to be held, whatever the machine has.
    pub fn said_held(&self) -> bool {
        self.bar.tailstock
    }

    /// Where cutting stops at the far end of a bar `long` long, mm: the second
    /// chuck's jaws' tips, the tailstock, or the bar's free end. None where the
    /// second chuck's are not said.
    pub fn far(&self, long: f64) -> Option<f64> {
        match self.far_end() {
            FarEnd::Chuck => self.bar.in_far_chuck.map(|holds| long - holds),
            FarEnd::Tailstock | FarEnd::Nothing => Some(long),
        }
    }

    /// How much of a bar `long` long is out of all the jaws that hold it, mm.
    /// None where what one of them holds is not said.
    pub(super) fn out(&self, long: f64) -> Option<f64> {
        let near = long - self.in_first()?;
        match self.far_end() {
            FarEnd::Chuck => self.in_second().map(|holds| near - holds),
            FarEnd::Tailstock | FarEnd::Nothing => Some(near),
        }
    }

    /// How far a bar `long` long sticks out of the first chuck's jaws, whatever
    /// holds it past them, mm. None where that is not said.
    pub fn sticks_out(&self, long: f64) -> Option<f64> {
        self.in_first().map(|holds| long - holds)
    }

    /// What of a bar `long` long is in the jaws of the chuck and of a second one,
    /// each None where the bar is in none or it is not said.
    pub(crate) fn in_the_jaws(&self, long: f64) -> [Option<Stretch>; 2] {
        let first = self.in_first().map(|holds| Stretch { from: 0.0, to: holds, long: holds, jaws: JAWS });
        let second = self.in_second().map(|holds| Stretch { from: long - holds, to: long, long: holds, jaws: SECOND_JAWS });
        [first, second]
    }

    /// How much of the bar the first chuck's jaws are said to hold, mm.
    pub fn in_first(&self) -> Option<f64> {
        self.bar.in_chuck
    }

    /// How much of it a second chuck's jaws hold, mm. None where it is in none, or
    /// that is not said.
    pub(super) fn in_second(&self) -> Option<f64> {
        self.said_in_second().filter(|_| self.far_end() == FarEnd::Chuck)
    }

    /// How much of it is said to be in a second chuck, whether or not it is in
    /// one: what is said of a chuck that is not there is refused
    /// ([`super::refusal`]).
    pub fn said_in_second(&self) -> Option<f64> {
        self.bar.in_far_chuck
    }
}
