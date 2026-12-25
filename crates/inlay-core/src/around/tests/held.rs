//! Whether a part of a tool, or what is above it, stands in material.

use super::*;

#[test]
fn a_tool_over_the_bar_stands_free_and_in_it_does_not() {
    let stock = Around::uncut(FLAT_BAR, 40.0, 0.1);
    let body = Body::whole(&ToolProfile::flat(6.0));
    // The bar is 9 high lying flat and 20 on its edge.
    assert_eq!(stock.held(&body, [20.0, 0.0, 4.6], 0.0), None);
    assert_eq!(stock.held(&body, [20.0, 0.0, 4.6], 180.0), None);
    let held = stock.held(&body, [20.0, 0.0, 4.6], 90.0).unwrap();
    assert!((held.along - 20.0).abs() < 3.0 && (held.by - 5.4).abs() < 0.3, "{held:?}");
    let off = (held.round - 90.0).abs();
    assert!(off < 45.0, "the back is up: {held:?}");
    // Past its ends, and beside it.
    assert_eq!(stock.held(&body, [43.1, 0.0, 0.0], 90.0), None);
    assert_eq!(stock.held(&body, [20.0, 7.6, -3.0], 90.0), None);
    assert!(stock.held(&body, [20.0, 7.4, -3.0], 90.0).is_some());
}

/// A corner that comes round into the tool is found though the bar stands
/// free at both ends of the move.
#[test]
fn a_corner_that_comes_round_is_met_on_the_way() {
    let mut stock = Around::uncut(FLAT_BAR, 40.0, 0.1);
    let body = Body::cylinder(4.0, 1.0);
    let half = turned([20.0, 0.0, 7.0], 0.0, 180.0);
    assert_eq!(stock.held(&body, half.from, 0.0), None);
    assert_eq!(stock.held(&body, half.from, 180.0), None);
    let held = stock.held_along(&body, &half).unwrap();
    assert!(held.by > 1.9 && (held.round - 90.0).abs() < 40.0, "{held:?}");
    let cutting = stock.cutting();
    assert_eq!(cutting.held_along(&body, &half), Some(held));
    assert_eq!(cutting.held_along(&body, &turned([20.0, 0.0, 7.0], 0.0, 20.0)), None);
}

/// A groove 6 mm deep, asked with edges, a shank and a holder of several
/// lengths: each part of the tool is asked for itself.
#[test]
fn each_part_of_a_tool_is_asked_for_itself() {
    let tool = ToolProfile::flat(6.0);
    let mut stock = Around::uncut(ROUND, 40.0, 0.1);
    let mut cutting = stock.cutting();
    let at = [20.0, 0.0, 4.0];
    let round = turned(at, 0.0, 360.0);
    // Uncut the material stands 6 mm up the tool: edges 5 long are too short.
    assert!(cutting.held(&Body::above_edges(&tool, 5.0), at, 0.0).is_some_and(|held| (held.by - 1.0).abs() < 0.2));
    assert_eq!(cutting.held(&Body::above_edges(&tool, 6.01), at, 0.0), None);
    cutting.cut(&tool, &round);
    let stock = cutting.stock();
    assert_eq!(stock.held_along(&Body::whole(&tool), &round).map(|held| held.by > 0.05), None);
    // A shank 10 wide meets the groove's walls where it begins under their
    // top, a holder 20 wide the same.
    for radius in [5.0, 10.0] {
        for (from, meets) in [(5.0, true), (5.9, true), (6.01, false), (12.0, false)] {
            assert_eq!(stock.held_along(&Body::cylinder(radius, from), &round).is_some(), meets, "{radius} {from}");
        }
    }
    assert_eq!(stock.held_along(&Body::cylinder(2.9, 0.01), &round), None);
    // The edges alone, deeper, as far up as they go.
    let deeper = [20.0, 0.0, 3.0];
    let held = stock.held(&Body::edges(&tool, 0.4), deeper, 45.0).unwrap();
    assert!((held.by - 0.4).abs() < 0.1, "{held:?}");
}

/// The end of a cut leaves lines with a gap in the middle. While the stretch
/// goes on it is known that the tool stands free there, so that it may go up
/// again; the stock alone, with one number a line, takes them as full.
#[test]
fn a_tool_stands_free_where_it_has_just_cut() {
    for tool in [ToolProfile::flat(6.0), ToolProfile::ball(6.0), ToolProfile::v_bit(8.0, 0.0, 60.0), ToolProfile::corner_round(8.0, 2.0, 3.0)] {
        for y in [0.0, 4.0] {
            let mut stock = Around::uncut(ROUND, 40.0, 0.1);
            let mut cutting = stock.cutting();
            let down = Stroke { from: [20.0, y, 11.0], to: [20.0, y, 3.0], turned: [0.0; 2] };
            cutting.cut(&tool, &down);
            cutting.cut(&tool, &turned(down.to, 0.0, 77.0));
            let up = Stroke { from: down.to, to: down.from, turned: [77.0; 2] };
            let body = Body::whole(&tool);
            assert_eq!(cutting.held_along(&body, &up), None, "{tool:?} {y}");
            // A V on the axis takes every line from its end, and leaves no gap.
            if y > 0.0 {
                assert!(cutting.stock().held_along(&body, &up).is_some());
            }
            // Beside the place it has cut it does not.
            assert!(cutting.held(&body, [21.0, y, 3.0], 77.0).is_some());
            assert!(cutting.held(&body, down.to, 80.0).is_some());
        }
    }
}
