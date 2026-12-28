use super::*;
use crate::build::tests::big_end_mill;

/// Of a round bar of 14 and a line at 6.75 along its top, the bar turned by 33: the top of the
/// bar, what the line leaves, and past its end what stands there.
#[test]
fn how_high_the_bar_stands_under_a_mill() {
    let mut bar = Standing::uncut(Shape::Round { diameter: 14.0 }, 60.0, 2.0);
    let at = At { angle: 33.0, across: 0.0, radius: 2.0 };
    let tops = |bar: &Standing, at: At, x: f64, edge: bool| bar.tops(at, &[x], edge)[0];
    for edge in [false, true] {
        assert!([10.0, 30.0].iter().all(|x| (tops(&bar, at, *x, edge) - 7.0).abs() < 0.01));
    }
    bar.cut(&Tool { diameter: 4.0, ..big_end_mill() }, at, &[[[10.0, 6.75], [30.0, 6.75]]]);
    assert!((tops(&bar, at, 20.0, false) - 6.75).abs() < 0.01, "{}", tops(&bar, at, 20.0, false));
    // A line that ends hardly further meets only what is under its rim, and is told so when it
    // asks.
    let hardly = 30.0 + bar.cell() / 4.0;
    assert!((tops(&bar, at, hardly, false) - 6.75).abs() < 0.01 && tops(&bar, at, hardly, true) > 6.95);
    // Past a cell it is told in any case.
    assert!(tops(&bar, at, 30.0 + bar.cell() * 1.5, false) > 6.95);
    // Half way round the other side stands as it was.
    assert!((tops(&bar, At { angle: 213.0, ..at }, 20.0, false) - 7.0).abs() < 0.01);
}
