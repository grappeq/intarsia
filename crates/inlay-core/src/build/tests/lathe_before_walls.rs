//! With more left for the finish than its row's depth, the finish goes over it at heights a depth
//! apart on top of a wall too, and where its way goes down by a thousandth alone. The foot of a wall is
//! cut only from where the mill comes to it on: once it was taken for cut already before that,
//! and the whole allowance came off at once for a mill's width along the top.

use super::lathe_at_once::{is_held, Case};

fn holds(profile: Vec<[f64; 2]>, [diameter, stepdown, allowance]: [f64; 3], along: [f64; 2]) {
    let case = Case { thick: 16.0, ..Case::lathe(profile, &[[diameter, stepdown]], |task| task.allowance = allowance) };
    is_held(&case, along);
}

/// 1.00 mm at a row of 0.5.
#[test]
fn on_top_of_a_flange() {
    holds(vec![[0.0, 2.0], [6.0, 2.0], [6.0, 6.0], [7.0, 6.0], [7.0, 2.0], [14.0, 2.0]], [6.0, 0.5, 1.5], [3.0, 11.0]);
}

/// 2.01 mm at a row of 1.
#[test]
fn along_a_cone_that_rises_to_the_far_end() {
    holds(vec![[0.0, 3.0], [8.0, 4.0]], [6.0, 1.0, 2.0], [1.0, 11.0]);
}

/// 1.49 mm at a row of 0.5.
#[test]
fn along_such_a_cone_with_a_thinner_mill() {
    holds(vec![[0.0, 3.0], [8.0, 4.0]], [3.175, 0.5, 1.5], [1.0, 11.0]);
}

/// 2.01 mm at a row of 1.
#[test]
fn over_the_teeth_of_a_saw() {
    holds(vec![[0.0, 3.0], [4.0, 6.0], [4.1, 3.0], [8.1, 6.0], [8.2, 3.0], [12.2, 6.0], [14.0, 6.0]], [6.0, 1.0, 2.0], [2.0, 17.0]);
}
