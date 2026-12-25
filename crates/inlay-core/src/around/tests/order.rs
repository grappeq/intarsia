//! A cut comes out the same whichever way the bar turns, in one move or in
//! many, and twice over.

use super::*;

/// The furthest two stocks are apart on any line.
fn apart(a: &Around, b: &Around) -> f64 {
    a.map().z.iter().zip(&b.map().z).map(|(a, b)| f64::from((a - b).abs())).fold(0.0, f64::max)
}

/// Beside the axis a bar turned one way brings each line in from its end, and
/// turned the other way from its middle: the gap left there is not lost, over
/// the joint between two moves too.
#[test]
fn a_bar_is_as_large_turned_either_way_and_in_pieces() {
    for tool in [ToolProfile::flat(6.0), ToolProfile::ball(6.0), ToolProfile::v_bit(8.0, 0.0, 60.0), ToolProfile::corner_round(8.0, 2.0, 3.0)] {
        let at = [6.0, 5.0, 0.0];
        let whole = |from: f64, to: f64| cut(ROUND, 12.0, 0.2, &tool, &[turned(at, from, to)]).1;
        let there = whole(0.0, 360.0);
        assert!(apart(&there, &whole(360.0, 0.0)) < 1e-3, "{tool:?}");
        // In pieces the tool stands at other places on the way.
        let pieces: Vec<Stroke> = (0..36).map(|k| turned(at, 10.0 * f64::from(36 - k), 10.0 * f64::from(35 - k))).collect();
        assert!(apart(&there, &cut(ROUND, 12.0, 0.2, &tool, &pieces).1) < 0.05, "{tool:?}");
    }
}

/// The same cuts give the same stock, to the bit; cut over again they take
/// nothing.
#[test]
fn the_same_cuts_give_the_same_stock() {
    let tool = ToolProfile::ball(6.0);
    let strokes = [Stroke { from: [3.0, 1.0, 5.0], to: [9.0, -1.0, 4.0], turned: [12.0, -700.0] }, turned([9.0, -1.0, 4.0], -700.0, -340.0)];
    let (_, once) = cut(FLAT_BAR, 12.0, 0.2, &tool, &strokes);
    assert_eq!(once, cut(FLAT_BAR, 12.0, 0.2, &tool, &strokes).1);
    let mut twice = once.clone();
    for stroke in &strokes {
        twice.cutting().cut(&tool, stroke);
    }
    assert!(apart(&once, &twice) < 1e-3);
    assert!(twice.map().z.iter().zip(&once.map().z).all(|(after, before)| after <= before));
}

/// What a cut left hanging at its end stands full once the stretch is over:
/// more than the bar is, never less.
#[test]
fn a_line_left_with_a_gap_stands_as_long_as_it_was() {
    let (_, stock) = cut(ROUND, 12.0, 0.1, &ToolProfile::flat(6.0), &[turned([6.0, 0.0, 4.0], 0.0, 0.0)]);
    // At 30 the line is gone from 4.62 to 6 and stands from there to 10.
    assert_eq!(stock.distance(6.0, 30.0), Some(10.0));
    assert!((stock.distance(6.0, 10.0).unwrap() - 4.0 / 10f64.to_radians().cos()).abs() < 0.01);
}
