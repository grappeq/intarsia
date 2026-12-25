//! What would fail on a wrong radius.

use super::*;

/// On the axis with its tip at 4 a flat end mill leaves 4 mm all round over
/// its width, whichever way the bar turns, and the bar beside it as it was.
#[test]
fn a_flat_end_mill_on_the_axis_leaves_how_high_its_tip_is() {
    let tool = ToolProfile::flat(6.0);
    for shape in [ROUND, FLAT_BAR] {
        for (from, to) in [(0.0, 360.0), (0.0, -360.0), (33.3, 393.3)] {
            let (fresh, stock) = cut(shape, 30.0, 0.1, &tool, &[turned([12.0, 0.0, 4.0], from, to)]);
            for row in 0..stock.map().ny {
                for column in 0..stock.map().nx {
                    let off = (stock.map().centre(column, 0)[0] - 12.0).abs();
                    let (was, is) = (fresh.at(column, row), stock.at(column, row));
                    if off > 3.0 {
                        assert_eq!(was, is);
                    } else if off < 2.9 {
                        assert!((4.0 - 1e-6..4.0 + 2e-3).contains(&is), "{column} {row}: {is}");
                    }
                }
            }
        }
    }
}

/// Beside the axis by its radius and 2 mm, its tip as high as the axis, its
/// side leaves 2 mm where it is widest, to either side and turned either way.
#[test]
fn a_flat_end_mill_beside_the_axis_leaves_how_near_its_side_comes() {
    let tool = ToolProfile::flat(6.0);
    for shape in [ROUND, FLAT_BAR] {
        for y in [5.0, -5.0] {
            for turns in [360.0, -360.0] {
                let (fresh, stock) = cut(shape, 30.0, 0.1, &tool, &[turned([12.05, y, 0.0], 0.0, turns)]);
                for row in 0..stock.map().ny {
                    // The cell the tool's middle is over.
                    let is = stock.at(120, row);
                    assert!((2.0 - 1e-6..2.0 + 2e-3).contains(&is), "{shape:?} {y} {turns}, row {row}: {is}");
                    // Half way out the side has fallen back to 5 - sqrt(9 - 4).
                    let beside = stock.at(140, row);
                    assert!((5.0 - 5f64.sqrt()).max(0.0) - 1e-6 <= beside && beside < 5.0 - 5f64.sqrt() + 5e-3, "{beside}");
                    assert_eq!(stock.at(151, row), fresh.at(151, row));
                }
            }
        }
    }
}

/// With its tip under the axis's height the side is as near, and leaves as
/// much.
#[test]
fn a_tip_under_the_axis_cuts_no_nearer_beside_it() {
    let tool = ToolProfile::flat(6.0);
    let (_, stock) = cut(ROUND, 30.0, 0.1, &tool, &[turned([12.05, 5.0, -4.0], 0.0, 360.0)]);
    for row in 0..stock.map().ny {
        assert!((2.0 - 1e-6..2.0 + 2e-3).contains(&stock.at(120, row)));
    }
}

/// Through the axis nothing is left, exactly.
#[test]
fn a_tip_at_the_axis_or_under_it_cuts_the_bar_through() {
    for z in [0.0, -1.5] {
        let (_, stock) = cut(FLAT_BAR, 30.0, 0.1, &ToolProfile::flat(6.0), &[turned([12.0, 0.0, z], 0.0, 360.0)]);
        for row in 0..stock.map().ny {
            assert_eq!(stock.at(120, row), 0.0, "{z} {row}");
            assert!(stock.at(151, row) > 4.0);
        }
    }
}

#[test]
fn a_cut_says_whether_it_took_anything() {
    let tool = ToolProfile::flat(6.0);
    let mut stock = Around::uncut(ROUND, 30.0, 0.1);
    let mut cutting = stock.cutting();
    let round = turned([12.0, 0.0, 4.0], 0.0, 360.0);
    assert!(!cutting.cut(&tool, &turned([12.0, 0.0, 10.0], 0.0, 360.0)));
    assert!(!cutting.cut(&tool, &turned([12.0, 13.0, -5.0], 0.0, 360.0)));
    assert!(!cutting.cut(&tool, &turned([-3.0, 0.0, 4.0], 0.0, 360.0)));
    assert!(!cutting.cut(&tool, &turned([33.0, 0.0, 4.0], 0.0, 360.0)));
    assert!(cutting.cut(&tool, &round));
    assert!(!cutting.cut(&tool, &round));
    assert!(cutting.cut(&tool, &turned([12.0, 0.0, 3.99], 0.0, 90.0)));
    // Out of the middle of its lines alone: a hole under the side of a slot.
    assert!(cutting.cut(&ToolProfile::flat(1.0), &turned([5.0, 6.0, 0.0], 0.0, 0.0)));
}
