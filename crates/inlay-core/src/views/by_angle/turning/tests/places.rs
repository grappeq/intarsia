//! What would fail on a wrong radius, a wrong hand of turning or a wrong place
//! along the bar, each way between the two stocks.

use super::*;

const CELL: f64 = 0.1;
const LEN: f64 = 30.0;

/// A slot cut at 90 alone, beside the axis and near one end, is in the round
/// stock on the lines it is cut across, to the thousandth, and on no other.
fn a_flat_cut_in_the_round_stock(section: Shape) {
    let mut bar = Bar::new(section, LEN, CELL);
    let uncut = bar.around();
    bar.turn(90.0);
    // Across from 1.4125 to 7.0875, to 5 over the axis.
    bar.slot([4.0, 3.0], [7.0, 3.0], 5.0);
    bar.slot([4.0, 5.5], [7.0, 5.5], 5.0);
    let said = bar.around();
    let distance = |x: f64, degrees: f64| said.distance(x, degrees).unwrap();
    let whole = |x: f64, degrees: f64| uncut.distance(x, degrees).unwrap();
    for off in [18.0f64, 22.0, 26.0, 30.0] {
        let line = said.direction(said.row(90.0 + off));
        let floor = 5.0 / (line - 90.0).to_radians().cos();
        assert!((distance(5.0, line) - floor).abs() < 1e-3, "{section:?}, {off} past 90: {}, not {floor}", distance(5.0, line));
        for other in [90.0 - off, 270.0 + off, 270.0 - off] {
            assert_eq!(distance(5.0, other), whole(5.0, other), "{section:?}, at {other}");
        }
        assert_eq!(distance(LEN - 5.0, line), whole(LEN - 5.0, line), "{section:?}, the mirror place");
    }
    // Along, about 5.5, and no further than the bit's radius past its ends.
    let line = said.row(115.0);
    let cut: Vec<f64> = (0..said.map().nx).filter(|i| said.at(*i, line) < uncut.at(*i, line)).map(|i| said.map().centre(i, 0)[0]).collect();
    let (first, last) = (cut[0], cut[cut.len() - 1]);
    assert!((first + last - 11.0).abs() < 0.11 && first > 2.4 && first < 3.0, "{first} to {last}");
}

#[test]
fn a_flat_cut_is_in_the_round_stock_of_a_flat_bar_where_it_was_cut() {
    a_flat_cut_in_the_round_stock(flat());
}

#[test]
fn a_flat_cut_is_in_the_round_stock_of_a_round_bar_where_it_was_cut() {
    a_flat_cut_in_the_round_stock(round_bar());
}

/// A bar turned from 60 to 120 under a bit on the axis, near one end, is 6 from
/// the axis there seen at 90, and as it was at 270 and at the mirror place.
fn a_turned_cut_in_the_flat_views(section: Shape) {
    let mut bar = Bar::new(section, LEN, CELL);
    bar.round(&ToolProfile::flat(4.0), &[turn_under([6.0, 0.0, 6.0], 60.0, 120.0)]);
    let near = |said: f64, is: f64| said > is - 1e-3 && said < is + 1.5 * CELL;
    let round = |y: f64| (36.0 - y * y).sqrt();
    for y in [-2.5, -1.0, 0.05, 1.0, 2.5] {
        let top = bar.top(90.0, 6.0, y);
        assert!(near(top, round(y)), "{section:?}, at 90, {y} across: {top}, not {}", round(y));
        for (degrees, x) in [(270.0, 6.0), (90.0, LEN - 6.0)] {
            assert_eq!(bar.top(degrees, x, y), bar.uncut(degrees, x, y), "{section:?}, at {degrees}, {x} along");
        }
    }
    // Turned to 30 what was cut lies to the back, 30 to 90 from upright, and
    // the front is as it was; turned to 150 it is the other way round.
    // The bit's own side ended lowest there, 2 from its middle. The lines that
    // leave it again before the bar's surface end full: it is said a bit less.
    for (degrees, y) in [(30.0, 7.0), (150.0, -7.0)] {
        let cut = bar.top(degrees, 6.0, y);
        assert!(cut > -2.0 && cut < -0.9, "{section:?}, at {degrees}: {cut}");
        assert_eq!(bar.top(degrees, 6.0, -y), bar.uncut(degrees, 6.0, -y), "{section:?}, the other side at {degrees}");
    }
}

#[test]
fn a_turned_cut_is_in_the_views_of_a_flat_bar_where_it_was_cut() {
    a_turned_cut_in_the_flat_views(flat());
}

#[test]
fn a_turned_cut_is_in_the_views_of_a_round_bar_where_it_was_cut() {
    a_turned_cut_in_the_flat_views(round_bar());
}

/// A bar turned right through is open there from every angle.
#[test]
fn a_bar_turned_through_is_open_from_every_angle() {
    for section in [flat(), round_bar()] {
        let mut bar = Bar::new(section, 12.0, 0.2);
        bar.round(&ToolProfile::flat(4.0), &[turn_under([6.0, 0.0, 0.0], 0.0, 360.0)]);
        for degrees in [0.0, 30.0, 90.0, 270.0] {
            bar.turn(degrees);
            let (under, t) = bar.stock.underside().unwrap();
            let map = &bar.stock.map;
            let open = |i: usize| (0..map.ny).all(|j| map.at(i, j) == -t && under[j * map.nx + i] == 0.0);
            assert!(open(25) && open(33) && !open(15) && !open(45), "{section:?}, at {degrees}");
        }
    }
}
