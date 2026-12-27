//! A turn on the 4th axis inside a run of the list: the steps before and
//! after it are cut by one file, and the stock is turned between them, both
//! where the list cuts it and where it is taken ahead for the steps whose
//! files hang on it.

use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use super::{Pass, Snapshot, StepRun, Stretch, Window, Workpiece};
use crate::build::Built;
use crate::progress::{self, Stage};
use crate::project::{Project, Task};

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

    /// What step `index` cuts the stock with, `stretch`, a stretch of `file`:
    /// where the file says another angle there than the step lies at, or
    /// none, it cuts nothing, and the step says so. On the bed it is as given.
    pub(super) fn at_its_angle(&self, index: usize, stretch: Option<Stretch>, file: Option<&Built>, went: &mut StepRun) -> Option<Stretch> {
        at_its_angle(self.project, index, stretch, file, went)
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
            stock.turn_to(crate::turn::lyings(self.project)[index], crate::views::size_of(self.project), self.stride);
            shots.push((index, Rc::new(stock.snapshot(self.stride, self.project.base.thickness))));
        }
    }
}

/// As [`Pass::at_its_angle`], of the steps of `project`.
fn at_its_angle(project: &Project, index: usize, stretch: Option<Stretch>, file: Option<&Built>, went: &mut StepRun) -> Option<Stretch> {
    let (segments, ..) = stretch.as_ref()?;
    let wrong = file.and_then(|file| crate::axis::misturned_at(project, index, &file.gcode, &file.interpreted, segments));
    let own = went.part.as_deref().and_then(|own| own.as_ref().ok());
    let wrong = wrong.or_else(|| file.zip(own).and_then(|(file, own)| crate::axis::turned_otherwise(project, index, own, &file.interpreted, segments)));
    let Some(wrong) = wrong else { return stretch };
    went.errors.push(wrong);
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::axis::{Bar, Held};
    use crate::build::{build, Part};
    use crate::turn::tests::{board, pocket, step};
    use crate::timeline::{timeline_with, Cache};
    use crate::turn::Turn;

    /// The bar turned to `degrees` and pocketed there.
    fn turned_to(degrees: f64) -> Project {
        let turn = step("t", Vec::new(), Task::Turn(Turn::to(degrees).unwrap()));
        let mut p = board(vec![turn, pocket("a", 0, 1.0)]);
        p.base.held = Held::Axis(Bar::default());
        p.machine.axis = Some(crate::axis::tests::typed());
        (p.machine.holder_diameter, p.machine.holder_height, p.machine.spindle_diameter) = (Some(3.0), Some(20.0), Some(3.0));
        p
    }

    /// A step whose file turns the bar to another side cuts nothing, and
    /// says an internal error; at its own angle it cuts with what it was
    /// given.
    #[test]
    fn a_step_whose_file_says_another_angle_cuts_nothing() {
        let (p, over) = (turned_to(0.0), turned_to(180.0));
        let file = build(&p, "a", Part::Pocket).unwrap();
        let stretch = || Some((file.interpreted.segments.clone(), HashMap::new(), 6.0, 1));
        let mut went = StepRun::of(&p.steps[1], None);
        let given = at_its_angle(&p, 1, stretch(), Some(&file), &mut went).unwrap();
        assert!(given.0.len() > 10 && went.errors.is_empty());
        assert!(at_its_angle(&over, 1, stretch(), Some(&file), &mut went).is_none());
        assert_eq!(went.errors.len(), 1);
        assert!(went.errors[0].starts_with("Internal error: ") && went.errors[0].contains("A180.000"), "{:?}", went.errors);
    }

    /// Through a whole list, a step whose own file, kept from before, turns
    /// the bar to another side than it lies at: there is no joined file, the
    /// step says the internal error, and the stock after it is the stock
    /// before it. The step before it cuts as it did.
    #[test]
    fn a_list_with_a_file_at_another_angle_gives_no_file_and_no_cut() {
        let mut p = turned_to(180.0);
        p.steps.insert(0, pocket("first", 1, 2.0));
        let mut elsewhere = p.clone();
        elsewhere.steps[1].task = Task::Turn(Turn::to(0.0).unwrap());
        let wrong = build(&elsewhere, "a", Part::Pocket).unwrap();
        let mut cache = Cache::default();
        let right = timeline_with(&p, &mut cache, None).unwrap();
        assert!(right.files[0].complete && right.snapshots[3] != right.snapshots[2]);
        // The list taken through anew, from the files of its steps kept, the
        // step's own changed for the wrong one.
        let mut changed = 0;
        for kept in cache.builds.values_mut() {
            if kept.as_ref().as_ref().is_ok_and(|built| built.program.name == wrong.program.name) {
                *kept = Rc::new(Ok(wrong.clone()));
                changed += 1;
            }
        }
        assert!(changed > 0);
        cache.outcomes.clear();
        let t = timeline_with(&p, &mut cache, None).unwrap();
        let said = |errors: &[String]| errors.len() == 1 && errors[0].starts_with("Internal error: ") && errors[0].contains("A0.000, and the step lies at A180.000");
        assert!(t.files[0].built.is_none() && !t.files[0].complete && said(&t.files[0].errors), "{:?}", t.files[0].errors);
        assert!(said(&t.steps[2].errors), "{:?}", t.steps[2].errors);
        assert!(t.steps[2].segments.is_empty());
        assert_eq!(t.snapshots[3], t.snapshots[2]);
        assert_eq!((&t.snapshots[1], &t.snapshots[2]), (&right.snapshots[1], &right.snapshots[2]));
        assert!(t.steps[0].errors.is_empty() && t.snapshots[1] != t.snapshots[0]);
    }
}
