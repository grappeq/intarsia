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

/// Of a few ways the first is taken that holds the row's depth, and where none does the one that
/// takes the least over it, which is said.
#[test]
fn the_way_that_takes_the_least_at_once() {
    let mut bar = Standing::uncut(Shape::Round { diameter: 14.0 }, 60.0, 2.0);
    let line = |x: f64, z: f64| vec![[[x, 0.0, z, 0.0], [x + 10.0, 0.0, z, 0.0]]];
    let mut of = |x: f64, depths: [f64; 2]| {
        let [a, b] = depths.map(|z| line(x, z));
        bar.least_at_once(2.0, 1.0, &mut [&mut |_| ("a", a.clone()), &mut |_| ("b", b.clone())])
    };
    assert_eq!(of(5.0, [6.0, 5.0]), Some("a"));
    assert_eq!(of(20.0, [5.0, 6.2]), Some("b"));
    assert_eq!(of(20.0, [6.2, 5.3]), Some("a"));
    assert_eq!(bar.said(), None);
    let mut of = |x: f64, depths: [f64; 2]| {
        let [a, b] = depths.map(|z| line(x, z));
        bar.least_at_once(2.0, 1.0, &mut [&mut |_| ("a", a.clone()), &mut |_| ("b", b.clone())])
    };
    assert_eq!(of(35.0, [4.0, 5.0]), Some("b"));
    assert_eq!(bar.said().unwrap(), "Once a cut takes more material at once than its row's 1 mm: up to 2 mm, in a narrow strip.");
    bar.least_at_once(2.0, 1.0, &mut [&mut |_| ((), line(48.0, 4.55))]);
    assert_eq!(bar.said().unwrap(), "2 times a cut takes more material at once than its row's 1 mm: up to 2.5 mm, in a narrow strip.");
}
