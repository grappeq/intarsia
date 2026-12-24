//! Whether a tool goes into where a part may be, by hand: a block from 10 to 20
//! across the page, 0 to 30 along, its top sloping from 5 up at its front to 15
//! at its back.

use crate::geom::fixtures::rect;
use crate::geom::Region;
use crate::tools::{Tool, ToolKind};
use crate::turn::in_the_way::Over;

fn block() -> Over {
    Over { plan: vec![Region::new(rect(0.0, 10.0, 30.0, 20.0))], section: vec![[10.0, 0.0], [20.0, 0.0], [20.0, 15.0], [10.0, 5.0]], of: None }
}

fn goes(tool: &Tool, from: [f64; 2], to: [f64; 2], low: f64) -> bool {
    block().reached(tool, [from, to], low).is_some()
}

#[test]
fn a_flat_tool_is_asked_over_all_of_its_width() {
    let mill = Tool::new("flat", ToolKind::FlatEnd, 4.0);
    // In front of it, to its edge and a little over it.
    assert!(!goes(&mill, [5.0, 8.0], [25.0, 8.0], 1.0) && goes(&mill, [5.0, 8.05], [25.0, 8.05], 1.0));
    // Past its end along the bar.
    assert!(!goes(&mill, [32.0, 0.0], [32.0, 40.0], 1.0) && goes(&mill, [31.9, 0.0], [31.9, 40.0], 1.0));
    // Over it: at 13 its side is at 15, where the slope is 10 up.
    assert!(!goes(&mill, [15.0, 13.0], [15.0, 13.0], 10.0) && goes(&mill, [15.0, 13.0], [15.0, 13.0], 9.9));
    // Straight over it from side to side, neither end on it.
    assert!(goes(&mill, [15.0, 0.0], [15.0, 40.0], 14.0) && !goes(&mill, [15.0, 0.0], [15.0, 40.0], 15.0));
}

/// A ball of 5 is 5 - sqrt(25 - 16) = 2 up at 4 from its axis, and 5 at 5. A
/// tool that is not flat is taken as rings each as low as its inner edge, so
/// that it is never said to be clear where it is not: a sixteenth of 5 further
/// in the ball is 1.64 up.
#[test]
fn a_ball_is_as_high_as_it_is_that_far_out() {
    let ball = Tool::new("ball", ToolKind::BallEnd, 10.0);
    let flat = Tool::new("flat", ToolKind::FlatEnd, 10.0);
    // Beside the high back edge, 4 off it: 15 up there.
    let at = [15.0, 24.0];
    assert!(goes(&ball, at, at, 12.95) && !goes(&ball, at, at, 13.4));
    assert!(goes(&flat, at, at, 13.4));
}

/// Of a plan that is a triangle, its long side from (0, 10) to (30, 40), and
/// 20 high all over: a shank is asked from where it begins, a neck from the
/// tip, square to the slanting side.
#[test]
fn a_shank_and_a_neck_are_asked_from_where_they_begin() {
    let wedge = |tool: &Tool, off: f64, low: f64| {
        let mut there = Over { plan: vec![Region::new(vec![[0.0, 10.0], [30.0, 40.0], [0.0, 40.0]])], section: vec![[5.0, 0.0], [45.0, 0.0], [45.0, 20.0], [5.0, 20.0]], of: None };
        // From the middle of the long side, square to it.
        let by = off * 0.5f64.sqrt();
        let at = [15.0 + by, 25.0 - by];
        there.reached(tool, [at, at], low)
    };
    let mut bit = Tool { shank_diameter: 6.0, flute_length: Some(15.0), ..Tool::new("bit", ToolKind::Drill, 3.0) };
    // 15 up from the tip it is 3 out, below that 1.5.
    assert_eq!([2.95, 3.0].map(|off| wedge(&bit, off, 4.9)), [Some("shank"), None]);
    assert_eq!([1.45, 1.55].map(|off| wedge(&bit, off, 5.0)), [Some("edges"), None]);
    // From its shoulder where that is known, whatever its flutes.
    bit.shoulder_length = Some(16.0);
    assert_eq!([3.9, 4.0].map(|low| wedge(&bit, 2.9, low)), [Some("shank"), None]);
    bit.neck_diameter = Some(4.0);
    assert_eq!([1.95, 2.0].map(|off| wedge(&bit, off, 19.9)), [Some("neck"), None]);
    // With neither length known, from where the edges are at their widest: the
    // tip of a flat one, 2 up on a ball of 2.
    let mill = Tool { shank_diameter: 6.0, ..Tool::new("mill", ToolKind::FlatEnd, 1.0) };
    assert_eq!([19.9, 20.0].map(|low| wedge(&mill, 2.9, low)), [Some("shank"), None]);
    let ball = Tool { shank_diameter: 6.0, ..Tool::new("ball", ToolKind::BallEnd, 4.0) };
    assert_eq!([17.9, 18.0].map(|low| wedge(&ball, 2.9, low)), [Some("shank"), None]);
}
