//! What lies between two lines of the round stock, and between a cut of one
//! stock and a cut of the other.

use super::*;

const CELL: f64 = 0.4;

/// A bar cut square while it stands at four angles in a stretch that turns: its
/// edges, 6 by 6 from the axis, lie between two lines that both end short of
/// them. Wherever between the two, the sector there says no less than stands.
#[test]
fn an_edge_between_two_lines_is_not_said_gone() {
    let mut short = 0.0f64;
    for turned in [0.0, 0.3, 0.7, 1.1, 1.6] {
        let mut round = Around::uncut(round_bar(), 12.0, CELL);
        let mut cutting = round.cutting();
        for side in 0..4 {
            let angle = turned + 90.0 * f64::from(side);
            cutting.cut(&ToolProfile::flat(6.0), &Stroke { from: [6.0, -16.0, 6.0], to: [6.0, 16.0, 6.0], turned: [angle; 2] });
        }
        let edge = turned + 45.0;
        let sector = (edge / round.direction(1)).floor() as usize;
        let i = round.map().column_of(6.0) as usize;
        let (stands, said) = (6.0 * 2.0f64.sqrt(), Sectors::of(&round, round_bar()).reach_at(sector, i));
        assert!(said > stands - 1e-3 && said < stands + 1.5 * CELL, "{turned}: {said}, and {stands} stands");
        short = short.max(stands - round.at(i, sector).max(round.at(i, sector + 1)));
    }
    assert!(short > 0.05, "the lines themselves end short of it, by {short}");
}

/// A slot of a view's and a cut beside it with the bar standing, in a stretch
/// that turns, which overlap by less than a box: no skin is left between them.
#[test]
fn no_skin_stands_between_a_cut_of_a_view_and_a_turned_one() {
    let mut bar = Bar::new(flat(), 12.0, CELL);
    // Across to 1.24, and from 1 to 7, both down to 4.
    bar.slot([6.0, -0.35], [6.0, -0.35], 4.0);
    bar.round(&ToolProfile::flat(6.0), &[Stroke { from: [6.0, 4.0, 4.0], to: [6.0, 4.0, 4.0], turned: [0.0; 2] }]);
    // Turned a little, what is straight down crosses from the one to the other.
    for y in [-0.6, -0.2, 0.2] {
        let top = bar.top(10.0, 6.0, y);
        assert!(top > 3.9 && top < 4.2 + 2.0 * CELL, "{y} across: {top}");
    }
}
