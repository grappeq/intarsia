use super::*;

const ROUND: Shape = Shape::Round { diameter: 14.0 };

/// A line along the top of the bar, a millimetre under it and over all of the mill's length.
#[test]
fn a_line_takes_what_stands_over_it() {
    for (shape, angle) in [(ROUND, 33.0), (Shape::Rectangular { deep: 14.0, thick: 14.0 }, 90.0)] {
        let mut bar = Stands::uncut(shape, 60.0);
        let line = |z: f64| [[[10.0, 0.0, z, angle], [30.0, 0.0, z, angle]]];
        assert!((bar.tried(2.0, &line(6.0), 0.5) - 1.0).abs() < 0.01);
        // No more than enough is none.
        bar.back();
        assert_eq!(bar.tried(2.0, &line(6.0), 1.05), 0.0);
        bar.keep();
        // Again and it is in air, and one under it takes what is left.
        assert_eq!(bar.tried(2.0, &line(6.0), 0.01), 0.0);
        bar.keep();
        assert!((bar.tried(2.0, &line(4.5), 0.5) - 1.5).abs() < 0.01);
    }
}

/// What is tried and let go stands as it did.
#[test]
fn what_is_let_go_stands_as_it_did() {
    let mut bar = Stands::uncut(ROUND, 60.0);
    let at = [20.0, 1.0, 0.0, 71.0];
    let before = bar.highest(2.0, at);
    assert!((before - 7.0).abs() < 0.01, "{before}");
    bar.tried(2.0, &[[[10.0, 1.0, 5.0, 71.0], [30.0, 1.0, 5.0, 71.0]], [[30.0, 1.0, 5.0, 71.0], [30.0, 1.0, 3.0, 95.0]]], 1.0);
    assert!((bar.highest(1.9, at) - 5.0).abs() < 0.01);
    bar.back();
    assert_eq!(bar.highest(2.0, at), before);
}

/// A strip along a line is counted from [`NARROW`] on, and one before the mill in any case.
#[test]
fn a_strip_is_counted_where_it_is_not_too_thin() {
    let cut = |bar: &mut Stands, y: f64, to: f64, z: f64| {
        // Begun beside the end of the other: what stands there is no matter here.
        bar.tried(2.0, &[[[12.0, y, z, 0.0], [12.0, y, z, 0.0]]], 0.5);
        let most = bar.tried(2.0, &[[[12.0, y, z, 0.0], [to, y, z, 0.0]]], 0.5);
        bar.keep();
        most
    };
    for (by, counted) in [(0.02, false), (0.3, true)] {
        let mut bar = Stands::uncut(ROUND, 60.0);
        cut(&mut bar, 0.0, 30.0, 4.0);
        assert_eq!(cut(&mut bar, by, 28.0, 4.0) > 2.0, counted, "{by} to the side");
        let mut bar = Stands::uncut(ROUND, 60.0);
        cut(&mut bar, 0.0, 30.0, 4.0);
        assert!(cut(&mut bar, 0.0, 30.0 + by, 4.0) > 2.0, "{by} further");
    }
}

/// A mill that comes from beside takes the middle of a line out from the axis and leaves its end,
/// which the next one meets.
#[test]
fn the_end_of_a_line_stands_after_a_cut_through_its_middle() {
    let mut bar = Stands::uncut(ROUND, 60.0);
    // At 4.5 the mill's rim is at 5 on the bar's side, that stands to 7 there.
    let side = |y: f64| [[[20.0, y, 0.0, 0.0], [22.0, y, 0.0, 0.0]]];
    bar.tried(0.5, &side(4.5), 100.0);
    bar.keep();
    assert!(bar.highest(0.5, [20.0, 6.0, 0.0, 0.0]) > 4.0);
    assert!(bar.tried(0.5, &side(5.5), 1.0) > 4.0);
}

/// Straight down it takes all of that at once, and across the bar what comes under its front.
#[test]
fn straight_down_and_round_the_bar() {
    let mut bar = Stands::uncut(ROUND, 60.0);
    assert!((bar.tried(2.0, &[[[20.0, 0.0, 9.0, 10.0], [20.0, 0.0, 4.0, 10.0]]], 1.0) - 3.0).abs() < 0.01);
    bar.keep();
    assert_eq!(bar.tried(2.0, &[[[20.0, 0.0, 4.0, 10.0], [20.0, 0.0, 4.0, 10.2]]], 1.0), 0.0);
    assert!((bar.tried(2.0, &[[[20.0, 0.0, 4.0, 10.0], [20.0, 0.0, 4.0, 200.0]]], 1.0) - 3.0).abs() < 0.1);
}

/// What a move goes down through counts however little of it is level, and what a climb goes by does
/// not: beside a strip that is too thin it takes no more than along that.
#[test]
fn a_steep_move_takes_what_it_goes_down_through() {
    for by in [0.0, 0.001, 0.04, 0.06] {
        for [x, y] in [[by, 0.0], [0.0, by]] {
            let mut bar = Stands::uncut(ROUND, 60.0);
            let takes = bar.tried(1.0, &[[[20.0, 0.0, 9.0, 10.0], [20.0 + x, y, 4.0, 10.0]]], 1.0);
            assert!((takes - 3.0).abs() < 0.01, "{takes} with {x} and {y} level");
            bar.back();
            // In two moves, of which the last goes too deep. What it comes to beside that is too thin.
            if by > NARROW {
                continue;
            }
            let takes = bar.tried(1.0, &[[[20.0, 0.0, 9.0, 10.0], [20.0, 0.0, 6.0, 10.0]], [[20.0, 0.0, 6.0, 10.0], [20.0 + x, y, 4.0, 10.0]]], 1.0);
            assert!((takes - 2.0).abs() < 0.01, "{takes} with {x} and {y} level");
        }
    }
    // Up from the bottom of a hole again, a little further along: no more than a strip of that.
    for by in [0.0, 0.001, 0.04] {
        let mut bar = Stands::uncut(ROUND, 60.0);
        bar.tried(1.0, &[[[20.0, 0.0, 9.0, 0.0], [20.0, 0.0, 4.0, 0.0]]], 1.0);
        bar.keep();
        assert_eq!(bar.tried(1.0, &[[[20.0, 0.0, 4.0, 0.0], [20.0 + by, 0.0, 5.0, 0.0]]], 1.0), 0.0, "{by}");
        // And down by it: the strip is as thin.
        assert_eq!(bar.tried(1.0, &[[[20.0, 0.0, 9.0, 0.0], [20.0 + by, 0.0, 4.0, 0.0]]], 1.0), 0.0, "{by}");
    }
}
