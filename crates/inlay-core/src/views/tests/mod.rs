//! The stock as views, through the timeline on built files: what is left
//! between two sides, where the other side's cut lies, what a turn and a cut
//! say beside them.

use std::rc::Rc;

use super::*;
use crate::project::Step;
use crate::timeline::tests::stock_after;
use crate::timeline::{timeline_with, Cache, StepRun};
use crate::turn::tests::{contour, pocket, turn};
use crate::turn::{lies, Axis};

mod edge;
mod edge_list;
mod edge_time;
mod freed;
mod glued;
pub(crate) mod round;
mod runs;
mod runs_time;
mod sheet;
mod sides;
mod slant_measure;
mod spun;
pub(crate) mod stood;
mod turns;
pub(crate) mod walk;

/// The plate: 60.03 wide and 40 deep, so neither square nor a whole number
/// of cells across, and 6 thick. Shape 0 is a rectangle near the lower left
/// corner, 3 to 15 across and 4 to 12 up; shape 1 the L, 40 to 55 across.
fn plate(steps: Vec<Step>) -> Project {
    let mut p = crate::turn::tests::board(steps);
    let design = p.design.as_mut().unwrap();
    design.width = 60.03;
    design.regions[0].outer = vec![[3.0, 4.0], [15.0, 4.0], [15.0, 12.0], [3.0, 12.0]];
    p
}

/// The list taken through, and the cache that keeps its stocks.
fn through(p: &Project) -> (crate::timeline::Timeline, Cache) {
    let mut cache = Cache::default();
    let t = timeline_with(p, &mut cache, None).unwrap();
    (t, cache)
}

/// The stock after step `index`, whole.
fn after(cache: &Cache, p: &Project, index: usize) -> Rc<Workpiece> {
    stock_after(cache, p, index).unwrap_or_else(|| panic!("the stock after step {index} is kept"))
}

/// A point of the drawing where it lies at step `index`.
fn lying(p: &Project, index: usize, point: [f64; 2]) -> [f64; 2] {
    let [w, h, _] = size_of(p);
    lies(p)[index].plan_point(point, w, h)
}

/// A rectangle of the drawing, `[x0, y0, x1, y1]`, where it lies at step
/// `index`.
fn lying_rect(p: &Project, index: usize, [x0, y0, x1, y1]: [f64; 4]) -> [f64; 4] {
    let [a, b] = lying(p, index, [x0, y0]);
    let [c, d] = lying(p, index, [x1, y1]);
    [a.min(c), b.min(d), a.max(c), b.max(d)]
}

/// No step said an error or a problem.
fn clean(t: &crate::timeline::Timeline) {
    for went in &t.steps {
        assert!(went.errors.is_empty() && went.problems.is_empty(), "{}: {:?} {:?}", went.step_id, went.errors, went.problems);
    }
}

/// The step of the list by its id.
fn went<'a>(t: &'a crate::timeline::Timeline, id: &str) -> &'a StepRun {
    t.steps.iter().find(|s| s.step_id == id).unwrap()
}

fn close(got: f64, want: f64, why: &str) {
    assert!((got - want).abs() < 1e-3, "{why}: {got} against {want}");
}
