//! Pieces cut free from the side up, where the other side has cut too.

use super::*;
use crate::project::Task;

/// A contour round the rectangle near the corner, `depth` deep, or right
/// through the stock with none.
fn round(id: &str, depth: Option<f64>) -> Step {
    let mut cut = contour(id, 0, Vec::new());
    if let Task::Contour { depth: d, .. } = &mut cut.task {
        *d = depth;
    }
    cut
}

/// Whether a step said that it cuts a piece free.
fn frees(went: &StepRun) -> bool {
    went.warnings.iter().any(|w| w.contains("is cut free"))
}

/// A contour right through from side 2, round a piece side 1 has pocketed,
/// cuts it free, as it does with no turn.
#[test]
fn a_contour_through_from_side_two_cuts_free_what_side_one_pocketed() {
    for about in [Axis::Y, Axis::X] {
        let p = plate(vec![pocket("one", 0, 2.0), turn("t", about), round("two", None)]);
        let (t, _) = through(&p);
        clean(&t);
        assert!(frees(went(&t, "two")), "{about:?}: {:?}", went(&t, "two").warnings);
        assert!(!frees(went(&t, "one")));
    }
}

/// A contour from side 2 that goes down only to a groove side 1 cut all round
/// the piece, meeting it or passing it but never down to the bottom, cuts the
/// piece free too; one that falls short does not, and leaves the skin.
#[test]
fn a_contour_from_side_two_that_meets_a_groove_of_side_one_cuts_the_piece_free() {
    for about in [Axis::Y, Axis::X] {
        for (second, free) in [(3.0, true), (3.5, true), (2.5, false)] {
            let p = plate(vec![round("one", Some(3.0)), turn("t", about), round("two", Some(second))]);
            let (t, cache) = through(&p);
            clean(&t);
            let two = went(&t, "two");
            assert_eq!(frees(two), free, "{about:?} {second}: {:?}", two.warnings);
            assert!(!frees(went(&t, "one")));
            // Where the groove runs, below the rectangle's lower edge.
            let stock = after(&cache, &p, 2);
            let [x, y] = lying(&p, 2, [9.0, 4.0 - 1.6]);
            let left = stock.thickness_at(6.0, x, y).unwrap();
            if free {
                assert_eq!(left, 0.0, "{about:?} {second}");
            } else {
                close(left, 0.5, "the skin");
            }
        }
    }
}
