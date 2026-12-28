//! At a lowest place between two slopes, the bottom of a V, the bar turns once: what stands there
//! is then what the build reckons, and a second mill counts its depths from as high as it stands.
//! Without that turn 0.11 mm more stood along 4 mm of the bar, unsaid.

use super::lathe_at_once::{most, round_at, Case};
use super::lathe_roughed::{outline, whole, CELL, LOW};
use super::*;
use crate::lathe::tests::shapes::{about_the_axis, turned};

/// A V of 45 degrees, from a radius of 6 down to 3 and up again.
fn valley(mills: &[[f64; 2]]) -> Case {
    Case { thick: 16.0, ..Case::lathe(vec![[0.0, 6.0], [4.0, 6.0], [7.0, 3.0], [10.0, 6.0], [13.0, 6.0]], mills, |_| ()) }
}

#[test]
fn a_second_mill_in_a_v_takes_no_more_than_its_row_says() {
    let case = valley(&[[6.0, 1.0], [2.0, 0.4]]);
    let scene = case.scene();
    let file = whole(&scene, "x");
    assert_eq!(file.program.tools.len(), 2);
    let by = most(&case, &scene, &file, [2.0, 12.0]);
    println!("{by:.2} mm, {:.2} minutes", file.stats.minutes);
    assert_eq!(by, 0.0);
}

#[test]
fn what_one_mill_leaves_in_a_v_is_what_is_said() {
    for mill in [[6.0, 1.0], [4.0, 1.0]] {
        let case = valley(&[mill]);
        let scene = case.scene();
        let file = whole(&scene, "x");
        let part = outline(&about_the_axis(&turned(&case.profile, 90), 11.0));
        let stock = case.stock(&scene, &file);
        let [said] = file.left_standing[..] else { panic!("{:?}", file.left_standing) };
        // The bottom lies between two slices, each asked half a slice up its slope of 45 degrees.
        let over = |column: usize| round_at(&stock, column)[0] - part.at((column as f64 + 0.5) * CELL);
        let bottom = ((LOW + 7.0) / CELL).round() as usize;
        for column in [bottom - 1, bottom] {
            assert!((over(column) + CELL / 2.0 - said.deep).abs() < 0.012, "{mill:?}: {} where {} is said", over(column) + CELL / 2.0, said.deep);
        }
        println!("{mill:?}: {:.2} minutes", file.stats.minutes);
    }
}
