//! A step on the shapes a part has from the back edge, on a round bar turned
//! to 90 degrees: where it cuts and how deep in the file's own numbers,
//! against the part as the round bar then lies, worked out by hand, and what
//! is kept off the chuck. The part is `flat`'s box with its hole towards the
//! back.

use super::no_walls::no_walls;
use super::slant_tied::{cut_at, drilling, drills, held_from, hole, lowest, made, tied, with, Way, FLOOR, PLAIN, ROUND};
use super::slant_tied_bar::{bit, refused};
use super::*;
use crate::project::Up;
use crate::timeline::tests::stock_after;
use crate::timeline::{timeline_with, Cache};
use crate::turn::tests::flat::turn_to;
use crate::turn::Face;

/// Off the middle across the bar and along its height: the box, 10 across and
/// 18 high once its hole looks back, is 9 to 19 across and 14 to 32 up, where
/// the middle is at 22 both ways.
const OFF: Way = Way { degrees: 90.0, lift: 14.0, ..PLAIN };

/// By hand: the hole's middle is 7 from the end of the box's top that is up,
/// 25 up, and turned to 90 what was up is at the front: 3 in front of the
/// axis. Its mouth is 19 across and its floor 12.5, so 9.5 under the axis.
#[test]
fn a_hole_of_the_back_edge_is_drilled_at_its_place_on_a_round_bar_at_90() {
    let got = OFF.in_the_file(FLOOR, ROUND);
    for (got, want) in got.into_iter().zip([77.0, -3.0, -9.5]) {
        assert!((got - want).abs() < 1e-9, "{got} {want}");
    }
    let ways = [OFF, Way { lift: 5.5, at: [16.0, 21.0], ..OFF }, Way { up: Up::PlusX, turn: 90.0, ..OFF }];
    for way in ways {
        let p = held_from(way, ROUND, &[Face::Back], &[]);
        let hole = hole(&p);
        let at = way.in_the_file(FLOOR, ROUND);
        let list = with(&p, vec![turn_to("t", 90.0), drilling(&p)]);
        let built = made(&list, "drill");
        drills(&cut_at(&built.gcode, 90.0), at, &format!("{way:?}"));
        assert_eq!(built.gcode, made(&list, "drill").gcode);
        // Pocketed: to its floor, within its wall and out to it.
        let list = with(&p, vec![turn_to("t", 90.0), tied(pocket("p", hole, 1.0))]);
        let cuts = cut_at(&made(&list, "p").gcode, 90.0);
        assert!((lowest(&cuts) - at[2]).abs() < 2e-3);
        let far = cuts.iter().map(|s| (s.to[0] - at[0]).hypot(s.to[1] - at[1])).fold(0.0, f64::max) + 3.175 / 2.0;
        assert!(far <= 2.5 + 2e-3 && far > 2.45, "{far}");
    }
}

/// In the stock too: the hole's floor, 9.5 under the axis, is 31.5 under the
/// crown.
#[test]
fn the_stock_of_a_round_bar_has_the_back_edges_hole() {
    let p = held_from(OFF, ROUND, &[Face::Back], &[]);
    let p = with(&p, vec![turn_to("t", 90.0), drilling(&p)]);
    let mut cache = Cache::default();
    let t = timeline_with(&p, &mut cache, None).unwrap();
    assert!(t.steps[1].errors.is_empty(), "{:?}", t.steps[1].errors);
    let stock = stock_after(&cache, &p, 1).unwrap();
    let top = |x: f64, y: f64| f64::from(stock.map.sample(x, y).unwrap());
    let near = 2.0 * stock.map.cell;
    assert!((top(33.0, 19.0) + 31.5).abs() < 0.01, "{}", top(33.0, 19.0));
    for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
        assert!((top(33.0 + dx * (2.5 - near), 19.0 + dy * (2.5 - near)) + 31.5).abs() < 0.01);
        assert!(top(33.0 + dx * (2.5 + near), 19.0 + dy * (2.5 + near)) > -1.0);
    }
}

/// The hole of the back edge drilled at `x` from the bar's end, 10 of it in the
/// jaws, its end mill
/// `length` long.
fn drilled_at(x: f64, length: f64) -> Project {
    let p = held_from(Way { at: [x - 23.0, 9.0], ..OFF }, ROUND, &[Face::Back], &[]);
    let mut p = with(&p, vec![turn_to("t", 90.0), drilling(&p)]);
    bit(&mut p, length);
    p
}

/// The jaws end 10 along the bar and the tool is 5 across.
#[test]
fn the_back_edges_hole_on_a_round_bar_is_kept_off_the_chuck() {
    let _open = no_walls();
    assert_eq!(refused(&drilled_at(13.3, 50.0)), ["\"Ø5 End mill\" passes 0.8 mm from the chuck's jaws, and 2 mm are kept off them."]);
}

/// Over the jaws the housing must be 27 over the axis, 2 over the collet, and
/// the tip is 9.5 under it.
#[test]
fn over_the_back_edges_hole_the_housing_is_kept_off_the_chuck() {
    let least = made(&drilled_at(15.0, 50.0), "drill").stick_out[0].least.unwrap();
    assert!((least - 34.5).abs() < 0.011, "{least}");
    assert_eq!(
        refused(&drilled_at(15.0, 43.0)),
        ["The housing over \"Ø5 End mill\" would pass nearer than the 2 mm kept off the chuck's jaws: the bit must stick out at least 34.5 mm, but it is 43 mm long and the collet grips at least 10 mm."]
    );
}
