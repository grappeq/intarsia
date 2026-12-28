//! The roughing leaves ridges on a slope, and the finish counts them in how much it takes at once.
//! Each case is asked how much its last mill takes, by the file, beside the same step built with
//! the ridges not counted.

use super::lathe_at_once::{adds_nothing_under, as_it_was, most, Case};
use super::lathe_roughed::{reads_back, whole};
use super::*;
use crate::build::lathe::{Bar, NO_RIDGES};
use crate::lathe::{FlatMill, Heights, Outline};

fn case(profile: Vec<[f64; 2]>, mills: &[[f64; 2]], allowance: f64) -> Case {
    Case { thick: 16.0, ..Case::lathe(profile, mills, |task| task.allowance = allowance) }
}

/// The last mill takes no more than its row says, and what is added cuts nothing the finish does
/// not. Gives what it took with the ridges not counted.
fn is_held(case: &Case) -> f64 {
    let scene = case.scene();
    NO_RIDGES.set(true);
    let without = whole(&scene, "x");
    NO_RIDGES.set(false);
    let file = whole(&scene, "x");
    assert_eq!(file.program.tools.len(), case.mills.len());
    // A parting off cuts on the other side of the part's low end.
    let low = if matches!(case.step.task, Task::PartOff(_)) { -6.0 } else { 2.0 };
    let along = [low, case.profile[case.profile.len() - 1][0] + 4.0];
    let [before, after] = [&without, &file].map(|file| most(case, &scene, file, along));
    println!("{before:.3} to {after:.3} mm, {:.2} to {:.2} minutes", without.stats.minutes, file.stats.minutes);
    assert_eq!(after, 0.0);
    assert_eq!((&without.warnings, &without.left_standing), (&file.warnings, &file.left_standing));
    adds_nothing_under(case, &scene, &as_it_was(&scene), &file);
    before
}

/// A quarter circle of 2.6 at the foot of a wall on either side, that goes up to `top`.
fn fillet(top: f64) -> Vec<[f64; 2]> {
    let arc = |i: u32| f64::from(85 - 85 * i / 16).to_radians();
    let up: Vec<[f64; 2]> = (0..=16).map(arc).map(|t| [4.0 + 2.6 * (1.0 - t.sin()), 3.4 - 2.6 * t.cos()]).collect();
    let down = up.iter().rev().map(|[x, r]| [17.0 - x, *r]);
    [[0.0, top], [4.0, top]].into_iter().chain(up.iter().copied()).chain(down).chain([[13.0, top], [17.0, top]]).collect()
}

/// A groove whose walls lean, by so many mm along the bar for 3 down.
fn slopes(along: f64) -> Vec<[f64; 2]> {
    vec![[0.0, 6.0], [2.0, 6.0], [2.0 + along, 3.0], [5.0 + along, 3.0], [5.0 + 2.0 * along, 6.0], [7.0 + 2.0 * along, 6.0]]
}

/// A round end of 6.
fn dome() -> Vec<[f64; 2]> {
    let arc = (0..=24).map(|i| std::f64::consts::FRAC_PI_2 * f64::from(i) / 24.0).map(|t| [1.0 + 6.0 * t.sin(), (6.0 * t.cos()).max(0.02)]);
    [[0.0, 6.0]].into_iter().chain(arc).collect()
}

/// A ball of 4 on a neck of 2, behind which the first mill does not come.
fn ball() -> Vec<[f64; 2]> {
    let arc = (-16..=24).map(|i| std::f64::consts::FRAC_PI_2 * f64::from(i) / 24.0).map(|t| [6.5 + 4.0 * t.sin(), (4.0 * t.cos()).max(0.02)]);
    [[0.0, 4.0], [1.0, 4.0], [1.0, 2.0]].into_iter().chain(arc).collect()
}

/// 0.42 mm with the ridges not counted.
#[test]
fn a_fillet_with_a_second_mill_of_1() {
    let before = is_held(&case(fillet(6.0), &[[10.0, 1.0], [1.0, 0.3]], 0.2));
    assert!(before > 0.4, "{before}: nothing to mend");
}

#[test]
fn a_fillet_with_a_second_mill_of_1_at_a_row_of_a_tenth() {
    is_held(&Case { thick: 8.0, ..case(fillet(3.4), &[[10.0, 1.0], [1.0, 0.1]], 0.2) });
}

#[test]
fn a_fillet_with_a_second_mill_of_2() {
    is_held(&case(fillet(6.0), &[[10.0, 1.0], [2.0, 0.3]], 0.2));
}

/// 0.43 mm with the ridges not counted.
#[test]
fn a_slope_of_20_degrees_with_one_mill() {
    let before = is_held(&case(slopes(8.2), &[[2.0, 0.3]], 0.25));
    assert!(before > 0.4, "{before}: nothing to mend");
}

#[test]
fn a_slope_of_20_degrees_with_a_second_mill_of_2() {
    is_held(&case(slopes(8.2), &[[6.0, 1.0], [2.0, 0.3]], 0.2));
}

#[test]
fn a_slope_of_45_degrees_with_a_second_mill_of_2() {
    is_held(&case(slopes(3.0), &[[6.0, 1.0], [2.0, 0.3]], 0.17));
}

#[test]
fn a_slope_of_45_degrees_with_a_second_mill_of_1_at_a_row_of_a_tenth() {
    is_held(&case(slopes(3.0), &[[6.0, 1.0], [1.0, 0.1]], 0.2));
}

#[test]
fn a_slope_of_45_degrees_with_one_mill_and_more_left_for_its_finish() {
    is_held(&case(slopes(3.0), &[[2.0, 0.3]], 0.4));
}

#[test]
fn a_dome_with_one_mill() {
    is_held(&case(dome(), &[[2.0, 0.3]], 0.2));
}

#[test]
fn a_ball_with_a_second_mill_of_2() {
    is_held(&case(ball(), &[[6.0, 1.0], [2.0, 0.3]], 0.2));
}

/// It finishes a slope as a profile does.
#[test]
fn a_parting_off_beside_a_slope() {
    let case = Case { profile: vec![[0.0, 1.0], [3.0, 5.0], [6.0, 5.0]], thick: 12.0, ..Case::off([4.0, 0.3], 2.0) };
    is_held(&case);
}

/// On cylinders no ridge counts, and the file is what it was, to the byte.
#[test]
fn a_part_of_cylinders_gives_the_file_it_did() {
    let collar = vec![[0.0, 3.0], [5.0, 3.0], [5.0, 6.0], [8.5, 6.0], [8.5, 3.0], [11.5, 3.0], [11.5, 5.0], [14.0, 5.0]];
    let off = || Case { thick: 16.0, ..Case::off([6.0, 0.5], 2.0) };
    for case in [case(collar.clone(), &[[6.0, 1.0]], 0.2), case(collar, &[[8.0, 1.0], [2.0, 0.3]], 0.4), off()] {
        let scene = case.scene();
        let [without, file] = [true, false].map(|without| {
            NO_RIDGES.set(without);
            let file = whole(&scene, "x");
            NO_RIDGES.set(false);
            file
        });
        assert_eq!(without.gcode, file.gcode);
        // Its finish does go down by the row, so that what stands was asked.
        assert_ne!(as_it_was(&scene).gcode, file.gcode);
    }
}

#[test]
fn a_file_with_ridges_counted_is_the_same_twice_and_reads_back() {
    let scene = case(slopes(3.0), &[[6.0, 1.0], [2.0, 0.3]], 0.17).scene();
    let [first, second] = [0, 1].map(|_| whole(&scene, "x"));
    reads_back(&first);
    assert_eq!(first, second);
}

/// The bar as one pass over a slope leaves it with its ridges, against what the turns of the bar
/// leave one by one, wherever the first of them begins.
#[test]
fn the_ridges_of_a_slope_are_as_high_as_the_turns_leave_them() {
    let mut counted = 0;
    for (radius, beside) in [(1.0, true), (5.0, true), (5.0, false)] {
        for (climb, turn) in [(0.2, 1.2), (0.36, 0.6), (1.0, 0.3), (3.0, 0.1)] {
            for up in [1.0, -1.0] {
                let mill = FlatMill { radius, off: if beside { radius } else { 0.0 } };
                let height = |x: f64| 12.0 + up * climb * x;
                let way = Heights::along(vec![[-3.0, height(-3.0)], [3.0, height(3.0)]]);
                let mut bar = Bar::of(Outline::bar(-10.0, 10.0, 30.0));
                bar.gone(mill, &way, &[], &|from, to| (from[0] - to[0]) / turn);
                // What of the bar is not touched from an end of the way.
                for x in [-0.4, 0.0, 0.3].map(|x| x + up * radius) {
                    let of = |phase: i32| {
                        let middles = (0..).map(|i| -3.0 + turn * (f64::from(i) + f64::from(phase) / 64.0)).take_while(|m| *m <= 3.0);
                        middles.filter_map(|m| mill.leaves(height(m), x - m)).fold(f64::INFINITY, f64::min)
                    };
                    let most = (0..64).map(of).fold(0.0, f64::max);
                    let (high, left) = (bar.high.at(x), bar.left.at(x));
                    // One too low to count is left out.
                    let out = high == left && most - left < 0.032;
                    assert!(out || (-0.001..0.012).contains(&(high - most)), "{high} for {most}, {left} without, at {x}: {radius} {beside} {climb} {turn} {up}");
                    counted += usize::from(high > left + 0.03);
                }
            }
        }
    }
    assert!(counted > 50);
}
