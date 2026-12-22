//! A turn on the 4th axis inside a run of the list: the steps before and
//! after it are cut by one file, and the stock is turned between them, both
//! where the list cuts it and where it is taken ahead for the steps whose
//! files hang on it.

use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use super::{Pass, Snapshot, StepRun, Window, Workpiece};
use crate::progress::{self, Stage};
use crate::project::Task;

impl StepRun {
    /// Whether the step is of a kind that cuts ([`crate::project::Task::cuts`]):
    /// neither done by hand nor a turn on the 4th axis.
    pub fn cuts(&self) -> bool {
        !self.by_hand && !self.turns_on_axis
    }
}

impl Pass<'_> {
    /// The turn on the 4th axis at `index`, made where the run comes to it.
    pub(super) fn turn_in_the_run(&mut self, index: usize) -> (StepRun, Rc<Snapshot>) {
        if index >= self.resume {
            progress::report(Stage::Step, index, self.project.steps.len());
        }
        self.by_hand(index, &self.project.steps[index], &[], &HashMap::new())
    }

    /// What of the stock a step that cuts nothing changed, for the parts
    /// checked: after a turn `whole`, but for one that turned nothing.
    pub(super) fn touched_by_hand(&self, index: usize, whole: Window) -> Option<Window> {
        match self.project.steps[index].task {
            Task::Turn(_) => (!crate::axis::stays(self.project, index)).then_some(whole),
            _ => self.bodies_window(),
        }
    }

    /// Turns the stock taken `ahead` of the list by the turns at `places`,
    /// with the stock after each among `shots`, as the list keeps it. Those
    /// before where the list goes on are in its stock already. Asked for only
    /// where a step from there on hangs on the stock.
    pub(super) fn turn_ahead(&self, places: Range<usize>, ahead: &mut Option<Workpiece>, shots: &mut Vec<(usize, Rc<Snapshot>)>) {
        for index in places.start.max(self.resume)..places.end {
            if !self.project.steps[index].task.turns_on_axis() || !crate::turn::begins_side(self.project, index) {
                continue;
            }
            if let Some((stock, outcome)) = self.cut_already(index) {
                shots.push((index, outcome.snapshot.clone()));
                *ahead = Some((*stock).clone());
                continue;
            }
            let stock = ahead.get_or_insert_with(|| self.stock.clone());
            // What the turn says is said where the list makes it.
            stock.turn(crate::turn::lies(self.project)[index], crate::views::size_of(self.project), self.stride);
            shots.push((index, Rc::new(stock.snapshot(self.stride, self.project.base.thickness))));
        }
    }
}
