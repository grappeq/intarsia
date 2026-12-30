//! How far a tool goes against a bar that turns under it: what a feed is
//! counted along. The post writes a cut's time by it and the reader takes the
//! feed back out of that time by it, so that what is read is what was written.

use crate::geom::length;
use crate::toolpath::P3;

/// Under this, mm, a move is taken as going nowhere across the axis. The file
/// says thousandths.
const NOWHERE: f64 = 1e-6;

/// How far the middle of the tool's tip goes against the material, mm, as it
/// goes evenly in a straight line `from` one place `to` another while the bar
/// turns evenly between the two angles of `turns`, in degrees. Y and Z are
/// counted from the axis, X along it.
///
/// At each instant it is the way along X, Y and Z and the way round the axis,
/// at the tip's own distance from it there, taken together as the two sides of
/// a right angle; and that added up along the move. Which way the bar turns,
/// and with it the machine's sign of A, says nothing. For a tool over the axis,
/// or one that keeps its Y and Z, it is the way gone exactly; for one that goes
/// across beside the bar as it turns, the turning helps it along or holds it
/// back by up to as much as it goes across, and that is left out.
pub fn against_material(from: P3, to: P3, turns: [f64; 2]) -> f64 {
    let [x, y, z] = [0, 1, 2].map(|k| to[k] - from[k]);
    let straight = x * x + y * y + z * z;
    let turned = (turns[1] - turns[0]).to_radians();
    let across = length(y, z);
    if across < NOWHERE || turned == 0.0 {
        let round = turned * length(from[1], from[2]);
        return (straight + round * round).sqrt();
    }
    // Along the line the tip takes across the axis, `s` is how far it is from
    // the foot of the axis on that line, times the turning; `least` is what
    // the speed squared comes to at the foot. The speed is then
    // sqrt(s * s + least), and its integral is a known one.
    let (u, v) = (y / across, z / across);
    let s = |p: P3| turned * (p[1] * u + p[2] * v);
    let beside = turned * (from[1] * v - from[2] * u);
    let least = straight + beside * beside;
    let whole = |s: f64| s * (s * s + least).sqrt() + least * (s / least.sqrt()).asinh();
    ((whole(s(to)) - whole(s(from))) / (2.0 * turned * across)).abs()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The same added up in short pieces.
    fn slowly(from: P3, to: P3, turns: [f64; 2]) -> f64 {
        let pieces = 200_000;
        let turned = (turns[1] - turns[0]).to_radians();
        let way = [0, 1, 2].map(|k| to[k] - from[k]);
        let speed = |t: f64| {
            let radius = (from[1] + way[1] * t).hypot(from[2] + way[2] * t);
            (way[0].powi(2) + way[1].powi(2) + way[2].powi(2) + (turned * radius).powi(2)).sqrt()
        };
        (0..pieces).map(|k| speed((f64::from(k) + 0.5) / f64::from(pieces))).sum::<f64>() / f64::from(pieces)
    }

    #[test]
    fn a_bar_turned_once_under_a_tool_that_stands_goes_its_circle() {
        let circle = std::f64::consts::TAU * 5.0;
        // On the axis's upright, and off it at the same distance.
        for at in [[12.0, 0.0, 5.0], [12.0, 3.0, 4.0], [12.0, -4.0, -3.0]] {
            for turns in [[0.0, 360.0], [360.0, 0.0], [-90.0, 270.0]] {
                assert!((against_material(at, at, turns) - circle).abs() < 1e-9);
            }
        }
        // On the axis itself it goes nowhere.
        assert_eq!(against_material([1.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 90.0]), 0.0);
    }

    #[test]
    fn a_helix_and_a_straight_cut_are_as_long_as_they_are() {
        let (from, to) = ([10.0, 0.0, 5.0], [50.0, 0.0, 5.0]);
        let round = 40.0 * std::f64::consts::TAU * 5.0;
        assert!((against_material(from, to, [0.0, 14_400.0]) - 40.0_f64.hypot(round)).abs() < 1e-9);
        assert_eq!(against_material(from, to, [30.0, 30.0]), 40.0);
        assert_eq!(against_material([1.0, 2.0, 3.0], [4.0, 6.0, 15.0], [7.0, 7.0]), 13.0);
    }

    /// Towards the axis, through it, past it beside, and hardly moving at all.
    #[test]
    fn a_way_that_nears_the_axis_is_added_up_along_it() {
        for (from, to, turns) in [
            ([0.0, 0.0, 10.0], [0.0, 0.0, 5.0], [0.0, 90.0]),
            ([0.0, 0.0, 10.0], [0.0, 0.0, 0.0], [0.0, 720.0]),
            ([0.0, 0.0, 6.0], [3.0, 0.0, -6.0], [10.0, -500.0]),
            ([5.0, -8.0, 3.0], [9.0, 8.0, 2.5], [33.3, 77.7]),
            ([5.0, 4.0, 30.0], [5.0, 4.001, 30.0], [0.0, 3_600.0]),
            ([5.0, 4.0, 30.0], [5.0, 4.0, 30.001], [0.0, 0.001]),
            ([5.0, 1.5, 7.0], [45.0, -2.5, 6.0], [-14_400.0, 20.0]),
        ] {
            let (is, slow) = (against_material(from, to, turns), slowly(from, to, turns));
            assert!((is - slow).abs() < 1e-6 * slow, "{from:?} {to:?} {turns:?}: {is} and {slow}");
            // As far back as there, and as far whichever way the bar turns.
            assert!((against_material(to, from, [turns[1], turns[0]]) - is).abs() < 1e-9 * is);
            assert!((against_material(from, to, turns.map(|a| -a)) - is).abs() < 1e-9 * is);
        }
    }
}
