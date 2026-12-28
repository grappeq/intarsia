//! What the build of a lathe profile says where more is left for its finish than a mill's row goes
//! down at a time.

use super::lathe_at_once::Case;
use super::lathe_roughed::whole;

/// What is said of it for a cylinder with `allowance` left, turned by `mills`: diameter and
/// stepdown.
fn said(mills: &[[f64; 2]], allowance: f64) -> Vec<String> {
    let case = Case { thick: 16.0, ..Case::lathe(vec![[0.0, 4.0], [9.0, 4.0]], mills, |task| task.allowance = allowance) };
    whole(&case.scene(), "x").warnings.into_iter().filter(|text| text.contains("left for the finish")).collect()
}

#[test]
fn more_left_than_the_row_goes_down_is_said_once() {
    let said = said(&[[6.0, 0.3]], 2.0);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].starts_with("2 mm is left for the finish, more than the 0.3 mm \""), "{said:?}");
    assert!(said[0].ends_with("\" goes down at a time: at a small step of the part it may take more than that at once. Leave 0.3 mm or less for the finish."), "{said:?}");
}

#[test]
fn as_much_as_the_row_goes_down_or_less_is_not_said() {
    assert_eq!(said(&[[6.0, 0.3]], 0.3), [""; 0]);
    assert_eq!(said(&[[6.0, 1.0]], 0.2), [""; 0]);
}

/// The second finds nothing left on a cylinder, so its row is not asked.
#[test]
fn a_mill_that_finishes_nothing_is_not_named() {
    assert_eq!(said(&[[6.0, 1.0], [2.0, 0.1]], 0.5), [""; 0]);
}

/// Of two mills that finish, the one that goes down the least is named, whichever comes first.
#[test]
fn of_two_mills_the_shallower_row_is_named() {
    let names = |mills: [(&'static str, f64); 2]| crate::build::lathe::may_take_more(0.6, mills.into_iter()).unwrap();
    let said = names([("Large", 0.5), ("Small", 0.2)]);
    assert!(said.contains("the 0.2 mm \"Small\"") && said.ends_with("Leave 0.2 mm or less for the finish."), "{said}");
    assert_eq!(said, names([("Small", 0.2), ("Large", 0.5)]));
}
