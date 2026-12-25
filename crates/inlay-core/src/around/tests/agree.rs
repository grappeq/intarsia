//! Cuts of every shape of tool, on the axis and off it, held against the
//! slow reckoning. A test a case.

use super::slow::agrees;
use super::*;

fn ball() -> ToolProfile {
    ToolProfile::ball(6.0)
}

fn flat() -> ToolProfile {
    ToolProfile::flat(6.0)
}

fn v() -> ToolProfile {
    ToolProfile::v_bit(8.0, 0.0, 60.0)
}

/// As wide as it is high, and with a flat at its tip.
fn blunt_v() -> ToolProfile {
    ToolProfile::v_bit(7.0, 1.0, 90.0)
}

fn rounding() -> ToolProfile {
    ToolProfile::corner_round(8.0, 2.0, 3.0)
}

/// One that is level past its rounding.
fn rounding_with_a_rim() -> ToolProfile {
    ToolProfile::corner_round(9.0, 1.5, 2.0)
}

/// The bar turned most of the way round, one way or the other, the tool
/// standing.
fn round(y: f64, z: f64, turns: f64) -> Vec<Stroke> {
    vec![turned([11.3, y, z], 20.0, 20.0 + turns)]
}

/// Along and round together.
fn helix(y: f64, z: f64) -> Vec<Stroke> {
    vec![Stroke { from: [5.0, y, z], to: [17.0, y, z], turned: [0.0, 500.0] }]
}

/// Straight down with the bar standing at an angle.
fn plunge(y: f64, z: f64) -> Vec<Stroke> {
    vec![Stroke { from: [11.3, y, 11.0], to: [11.3, y, z], turned: [37.0; 2] }]
}

macro_rules! cases {
    ($($name:ident: $shape:expr, $tool:expr, $strokes:expr;)*) => {
        $(#[test]
        fn $name() {
            agrees($shape, &$tool, &$strokes);
        })*
    };
}

cases! {
    a_flat_end_mill_on_the_axis: FLAT_BAR, flat(), round(0.0, 3.0, 250.0);
    a_flat_end_mill_off_the_axis: ROUND, flat(), round(4.0, -1.0, 250.0);
    a_flat_end_mill_off_the_axis_the_other_way: ROUND, flat(), round(4.0, -1.0, -250.0);
    a_flat_end_mill_along_a_helix: ROUND, flat(), helix(0.0, 5.0);
    a_flat_end_mill_along_a_helix_off_the_axis: FLAT_BAR, flat(), helix(-4.5, 1.0);
    a_flat_end_mill_plunged: ROUND, flat(), plunge(0.0, 4.0);
    a_flat_end_mill_plunged_off_the_axis: ROUND, flat(), plunge(5.0, -2.0);

    a_ball_on_the_axis: FLAT_BAR, ball(), round(0.0, 2.0, 250.0);
    a_ball_off_the_axis: ROUND, ball(), round(4.0, 1.0, 250.0);
    a_ball_off_the_axis_the_other_way: ROUND, ball(), round(4.0, -3.0, -250.0);
    a_ball_along_a_helix: ROUND, ball(), helix(0.0, 5.0);
    a_ball_along_a_helix_off_the_axis: ROUND, ball(), helix(-3.0, 3.0);
    a_ball_plunged: FLAT_BAR, ball(), plunge(0.0, 1.0);
    a_ball_plunged_off_the_axis: ROUND, ball(), plunge(-3.0, 1.0);

    a_v_cutter_on_the_axis: ROUND, v(), round(0.0, 6.0, 250.0);
    a_v_cutter_off_the_axis: ROUND, v(), round(3.0, 3.0, 250.0);
    a_v_cutter_off_the_axis_the_other_way: FLAT_BAR, v(), round(3.0, -2.0, -250.0);
    a_v_cutter_along_a_helix: ROUND, v(), helix(0.0, 7.0);
    a_v_cutter_along_a_helix_off_the_axis: ROUND, blunt_v(), helix(3.0, 4.0);
    a_v_cutter_plunged: ROUND, blunt_v(), plunge(0.0, 4.0);
    a_v_cutter_plunged_off_the_axis: ROUND, v(), plunge(4.0, 0.0);

    a_rounding_bit_on_the_axis: ROUND, rounding(), round(0.0, 6.0, 250.0);
    a_rounding_bit_off_the_axis: ROUND, rounding(), round(3.0, 3.0, 250.0);
    a_rounding_bit_off_the_axis_the_other_way: ROUND, rounding_with_a_rim(), round(4.0, -2.0, -250.0);
    a_rounding_bit_along_a_helix: ROUND, rounding(), helix(0.0, 6.0);
    a_rounding_bit_along_a_helix_off_the_axis: FLAT_BAR, rounding_with_a_rim(), helix(-3.0, 2.0);
    a_rounding_bit_plunged: ROUND, rounding(), plunge(0.0, 5.0);
    a_rounding_bit_plunged_off_the_axis: ROUND, rounding(), plunge(4.0, 1.0);

    // Across the bar as it turns, from one side of the axis to the other, and
    // down as it turns.
    a_flat_end_mill_across_a_bar_that_turns: ROUND, flat(), [Stroke { from: [9.0, -9.0, 5.0], to: [13.0, 8.0, 3.0], turned: [10.0, 130.0] }];
    a_ball_down_into_a_bar_that_turns: ROUND, ball(), [Stroke { from: [11.0, 1.0, 11.0], to: [11.0, 1.0, 2.0], turned: [0.0, -200.0] }];
}
