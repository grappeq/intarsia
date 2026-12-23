//! A file on the axis that holds no A is none to run, whatever is said of
//! giving the others out.

use super::run::{by_hand, turned_bar, BACK, DRAWN};
use super::words::a_words;
use super::*;
use crate::build::{build, Part};
use crate::timeline::timeline;

/// A pocket cut twice, the second time for what is left of it: nothing.
#[test]
fn a_file_that_turns_no_a_is_none_to_run() {
    let mut left = pocket("left", DRAWN, 4.0);
    let Task::Pocket { rest, .. } = &mut left.task else { panic!() };
    *rest = true;
    let p = turned_bar(vec![pocket("top", DRAWN, 4.0), left, to("t90", 90.0), pocket("back", BACK, 9.0)]);
    let t = timeline(&p).unwrap();
    // The list takes it as a step that cuts nothing, and its file is whole.
    assert!(t.steps.iter().all(|went| went.errors.is_empty() && went.problems.is_empty()) && t.files[0].complete);
    assert_eq!(t.snapshots[2], t.snapshots[1]);
    for (at, none) in [(0, false), (1, true), (3, false)] {
        let own = t.steps[at].part.as_ref().unwrap().as_ref().as_ref().unwrap();
        assert_eq!(a_words(&own.gcode).is_empty(), none, "{at}");
        assert_eq!(not_to_run(p.base.held, own), none.then_some(NOTHING_TO_RUN), "{at}");
    }
    assert_eq!(not_to_run(p.base.held, t.files[0].built.as_ref().unwrap()), None);
    assert_eq!(not_to_run(p.base.held, &build(&p, "back", Part::Pocket).unwrap()), None);
    // On the bed no file has an A, and none is held back for it.
    let bed = by_hand(&p);
    let t = timeline(&bed).unwrap();
    for at in [0, 1, 3] {
        assert_eq!(not_to_run(bed.base.held, t.steps[at].part.as_ref().unwrap().as_ref().as_ref().unwrap()), None);
    }
}
