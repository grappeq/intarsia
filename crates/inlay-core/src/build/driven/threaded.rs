//! How thick a stem or a neck stands once the threads above a step ran on over it: as thick as
//! their root, where that is thinner than the profile or the parting off left it.
//!
//! - **Asked by the place along the bar** and not by the part: a thread goes on past an end of its part
//!   by half its groove's width, and no further. A stem it does not come to is as it was.
//! - **Only how thick it is said to be** goes by this, and whether that is thin. Whether a step cuts into it is
//!   asked of the stem as it was left: past the thread it still stands so.
//! - **A thread that does not count as cut** thinned nothing ([`Counted`]).

use std::cell::OnceCell;

use super::super::bar_thread;
use super::super::counts::Counted;
use super::super::lathe::hundredth;
use super::super::turning_tasks::{OnTheAxis, SAME_PLACE};
use crate::lathe::Outline;

/// To the hundredth that is said, for the order of two and for what is thin.
pub(super) fn hundredths(across: f64) -> i64 {
    (across * 100.0).round() as i64
}

/// The threads above a step, worked out once something may be said for them.
pub(super) struct Threads<'a, 'p> {
    counted: &'a Counted<'a>,
    index: usize,
    at_hand: &'a dyn Fn(u32) -> Option<&'p OnTheAxis>,
    above: OnceCell<Vec<(usize, Outline)>>,
}

/// How thick a stem or a neck stands, mm across, and the step whose thread made it so.
#[derive(Clone, Copy)]
pub(super) struct Thick {
    pub(super) across: f64,
    pub(super) thread: Option<usize>,
}

impl<'a, 'p> Threads<'a, 'p> {
    pub(super) fn above(counted: &'a Counted<'a>, index: usize, at_hand: &'a dyn Fn(u32) -> Option<&'p OnTheAxis>) -> Threads<'a, 'p> {
        Threads { counted, index, at_hand, above: OnceCell::new() }
    }

    /// Those that come between two places along the bar, whether they count as cut or not: each by
    /// its step's place in the list, with how thick it leaves the bar.
    fn over(&self, [from, to]: [f64; 2]) -> impl Iterator<Item = (usize, f64)> + '_ {
        let above = self.above.get_or_init(|| bar_thread::above(self.counted.project, self.index, self.counted.parts, self.at_hand));
        above.iter().filter_map(move |(at, left)| {
            let (low, high) = left.ends()?;
            let within = [low.max(from), high.min(to)];
            (within[1] - within[0] > SAME_PLACE).then(|| (*at, 2.0 * left.furthest(within[0], within[1])))
        })
    }

    /// Whether one may leave the bar thinner than `across` there.
    pub(super) fn may_leave_under(&self, across: f64, over: [f64; 2]) -> bool {
        self.over(over).any(|(_, root)| root < across)
    }

    /// How thick what was left `across` thick there stands under them.
    pub(super) fn leave(&self, across: f64, over: [f64; 2]) -> Thick {
        let mut thinner: Vec<(usize, f64)> = self.over(over).filter(|(_, root)| hundredths(*root) < hundredths(across)).collect();
        thinner.sort_by_key(|(_, root)| hundredths(*root));
        // Whether one counts is asked only until one does.
        let least = thinner.into_iter().find(|(at, _)| self.counted.is_cut(*at));
        least.map_or(Thick { across, thread: None }, |(at, root)| Thick { across: root, thread: Some(at) })
    }

    /// The `what` that the step `name` above leaves, in words: how thick, `across` by a number's text,
    /// and at which place along the bar, and by which thread where one made it so thin.
    pub(super) fn said(&self, what: &str, name: &str, (thick, across): (Thick, fn(f64) -> String), at: f64) -> String {
        let (across, at) = (across(thick.across), hundredth(at));
        match thick.thread {
            None => format!("the {what} that \"{name}\" above leaves, {across} mm thick at {at} mm from the jaws' tips"),
            Some(thread) => format!("the {what} that \"{name}\" above leaves and the thread of \"{}\" above cuts down to {} mm, at {at} mm from the jaws' tips", self.counted.project.steps[thread].name, hundredth(thick.across)),
        }
    }
}
