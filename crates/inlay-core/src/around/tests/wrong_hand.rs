//! What would fail on a wrong hand of turning. Which lines a cut at an angle
//! belongs to is asked of slice 6: a flat view of the bar at that angle, cut
//! as the simulation cuts it, and read at every direction by its walk.

use super::*;
use crate::views::walk::{walk, Bar, View};

const CELL: f64 = 0.1;
const LEN: f64 = 12.0;

/// The bar cut at a locked `angle` by `tool` going from `from` to `to`, Y and
/// Z from the axis, as slice 6 keeps it.
fn locked(shape: Shape, angle: f64, tool: &ToolProfile, from: P3, to: P3) -> (Bar<Shape>, View) {
    let bar = Bar { len: LEN, cell: CELL, section: shape };
    let mut view = bar.fresh(angle);
    let high = shape.seen(angle)[1] / 2.0;
    let down = |[x, y, z]: P3| [x, y, z - high];
    assert!(view.map.cut(tool, down(from), down(to)));
    (bar, view)
}

/// How far from the axis material stands straight up over it at `along`, with
/// the bar turned to `direction`, as slice 6's walk reads it from `view`.
fn read(bar: &Bar<Shape>, view: &View, direction: f64, along: f64) -> f64 {
    let mut up = bar.fresh(direction);
    walk(bar, &[view], &mut up);
    let high = bar.section.seen(direction)[1] / 2.0;
    let beside = |y: f64| f64::from(up.map.sample(along, y).unwrap());
    high + beside(CELL / 2.0).min(beside(-CELL / 2.0))
}

/// One cut, the bar standing at an angle that is no quarter turn and at one
/// that is, taken both ways: beside the axis, so that the lines to one side of
/// the angle alone are cut, which a wrong hand turns over.
#[test]
fn a_cut_at_a_locked_angle_is_where_slice_six_puts_it() {
    let tool = ToolProfile::flat(4.0);
    for shape in [ROUND, FLAT_BAR] {
        for angle in [90.0, 0.0, 217.0] {
            for y in [2.6, -2.6] {
                let (from, to) = ([2.0, y, 3.0], [10.0, y, 3.0]);
                let (bar, view) = locked(shape, angle, &tool, from, to);
                let (fresh, stock) = cut(shape, LEN, CELL, &tool, &[Stroke { from, to, turned: [angle; 2] }]);
                let mut lowered = 0;
                for direction in (0..360).step_by(3).map(f64::from) {
                    let (is, flat) = (stock.distance(6.0, direction).unwrap(), read(&bar, &view, direction, 6.0));
                    let was = fresh.distance(6.0, direction).unwrap();
                    // A line that grazes the slot's far wall may be read to
                    // either side of it by the cells of either.
                    let off = (direction - angle + 180.0).rem_euclid(360.0) - 180.0;
                    let wall = off.signum() == y.signum() && (y.abs() + 2.0 - was * off.to_radians().sin().abs()).abs() < 3.0 * CELL;
                    let inner = (is * off.to_radians().sin().abs() - 0.6).abs() < 3.0 * CELL;
                    if !wall && !inner {
                        assert!((is - flat).abs() < 3.0 * CELL, "{shape:?} at {angle}, y {y}, {direction}: {is}, and flat {flat}");
                    }
                    if is < was - 0.5 {
                        assert_eq!(off.signum(), y.signum());
                        assert!(off.abs() < 90.0);
                        lowered += 1;
                    }
                }
                assert!(lowered >= 5, "{shape:?} at {angle}, y {y}: {lowered}");
            }
        }
    }
}

/// A file that turns from A0 to A90 in a cut lowers the lines of the quarter
/// whose end slice 6's view at 90 calls its own, and leaves the opposite one.
/// Where the machine's sign is the other way it is the quarter to 270.
#[test]
fn a_turn_to_ninety_cuts_the_quarter_the_view_at_ninety_calls_its_own() {
    let tool = ToolProfile::flat(4.0);
    let at = [6.05, 0.0, 3.0];
    let own = |angle: f64| {
        let (bar, view) = locked(ROUND, angle, &tool, at, at);
        let lines: Vec<f64> = (0..72).map(|k| 5.0 * f64::from(k)).filter(|d| read(&bar, &view, *d, 6.05) < 9.0).collect();
        assert!(lines.len() > 3 && lines.contains(&angle), "{lines:?}");
        lines
    };
    let segment = crate::gcode::Segment { from: at, to: at, rapid: false, feed: 100.0, tool: 1, rpm: 9000, line: 1, turns: Some([0.0, 90.0]) };
    for (sign, cut_there, left) in [(1, 90.0, 270.0), (-1, 270.0, 90.0)] {
        let (_, stock) = cut(ROUND, LEN, CELL, &tool, &[Stroke::of(&segment, 7.0, sign)]);
        let distance = |d: f64| stock.distance(6.05, d).unwrap();
        for d in own(cut_there) {
            // To the end of the turn; past it only what the tool still covers.
            let past = f64::from(sign) * (d - cut_there) > 0.0;
            assert!(past || distance(d) < 3.01, "sign {sign}, {d}: {}", distance(d));
        }
        for d in own(left) {
            assert_eq!(distance(d), 10.0, "sign {sign}, {d}");
        }
        // Half way along the quarter, and across from there.
        assert!(distance(f64::from(sign) * 45.0) < 3.01);
        assert_eq!(distance(180.0 + f64::from(sign) * 45.0), 10.0);
    }
}

/// The number a file says for the back face up is the one that cuts it, by
/// the sign of a project's machine either way.
#[test]
fn the_sign_is_the_one_the_file_is_written_with() {
    use crate::axis::{module_of, tests::run::turned_bar, Angle, InFile};
    for sign in [1, -1] {
        let mut p = turned_bar(Vec::new());
        p.machine.axis.get_or_insert_default().a_sign = Some(sign);
        let a = InFile::of(&p).unwrap().unwrap().said(Angle::of(90.0).unwrap());
        let segment = crate::gcode::Segment { from: [6.0, 0.0, 12.0], to: [6.0, 0.0, 3.0], rapid: false, feed: 100.0, tool: 1, rpm: 9000, line: 1, turns: None };
        let stroke = Stroke::of(&segment, a, module_of(&p).a_sign);
        assert_eq!(stroke.turned, [90.0; 2]);
        let (_, stock) = cut(ROUND, LEN, CELL, &ToolProfile::flat(4.0), &[stroke]);
        assert!((stock.distance(6.0, 90.0).unwrap() - 3.0).abs() < 1e-5);
        assert_eq!(stock.distance(6.0, 270.0), Some(10.0));
    }
}
