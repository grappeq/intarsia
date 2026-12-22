//! A view not laid as `Bar::fresh` lays it is refused, and not read a row off:
//! the one that comes up, the one from below, and each of the others.

use std::panic::{catch_unwind, AssertUnwindSafe};

use super::*;

/// What `run` panicked with.
fn refusal<T>(run: impl FnOnce() -> T) -> String {
    let Err(why) = catch_unwind(AssertUnwindSafe(run)) else {
        panic!("it was read");
    };
    why.downcast_ref::<String>().cloned().or_else(|| why.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default()
}

/// That the bar is not read with `wrong` in any of the places a view is given.
fn refused(bar: &Bar<Rectangle>, wrong: &View, why: &str) {
    let right = [bar.fresh(0.0), bar.fresh(107.0)];
    let with = [right[0].clone(), wrong.clone()];
    let whys = [
        refusal(|| walk(bar, &right, &mut wrong.clone())),
        refusal(|| underside(bar, &right, &mut wrong.clone())),
        refusal(|| walk(bar, &with, &mut bar.fresh(30.0))),
        refusal(|| underside(bar, &with, &mut bar.fresh(210.0))),
    ];
    for said in whys {
        assert!(said.contains(why), "{said}");
    }
}

fn bars() -> impl Iterator<Item = (Bar<Rectangle>, View)> {
    let bar = bar([3.0 * 0.37, 41.3 * 0.37, 33.8 * 0.37], 0.37);
    [0.0, 37.0, 90.0].into_iter().map(move |angle| (bar, bar.fresh(angle)))
}

#[test]
fn a_view_that_does_not_start_as_far_from_the_axis_is_refused() {
    for (bar, view) in bars() {
        let [x, y] = view.map.start;
        // As a stock's map starts; a row off; half a row off; off along X.
        for start in [[0.0, 0.0], [x, y + 0.37], [x, y - 0.185], [0.37, y]] {
            let mut wrong = view.clone();
            wrong.map.start = start;
            refused(&bar, &wrong, "not laid from the axis");
        }
    }
}

#[test]
fn a_view_with_a_row_too_many_or_too_few_is_refused() {
    for (bar, view) in bars() {
        for ny in [view.map.ny - 1, view.map.ny + 1] {
            let mut wrong = view.clone();
            wrong.map.ny = ny;
            wrong.map.z.resize(ny * wrong.map.nx, 0.0);
            refused(&bar, &wrong, "not laid from the axis");
        }
    }
}

#[test]
fn a_view_on_other_cells_is_refused() {
    for (bar, view) in bars() {
        let longer = Bar { len: bar.len + bar.cell, ..bar };
        refused(&bar, &longer.fresh(view.angle), "not on the cells of the bar");
        let mut wrong = view.clone();
        wrong.map.cell = 0.36;
        refused(&bar, &wrong, "not on the cells of the bar");
    }
}
