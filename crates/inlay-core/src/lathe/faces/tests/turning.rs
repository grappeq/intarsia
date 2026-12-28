//! The heights along a way that turns the bar held against the height at many places between.

use std::f64::consts::TAU;

use super::cutter::cutter;
use super::shapes::{hexagon, stair};
use crate::lathe::faces::{Cutter, Tip, Turning};
use crate::lathe::tests::shapes::{skin, turned, Chance, Ring};
use crate::model::Triangle;
use crate::sim::ToolProfile;

/// How much the bar turns for each mm along the groove of [`wound`], degrees.
const LEAD: f64 = 14.0;

/// A round bar with a groove wound round it, 1 deep, with walls that stand steep and one closed end.
fn wound() -> Vec<Triangle> {
    let rings: Vec<Ring> = (0..=100).map(|i| {
        let x = f64::from(i) * 0.2;
        let r = move |turn: f64| {
            let up = 90.0 - LEAD * x;
            let aside = (turn - up.to_radians() + TAU / 2.0).rem_euclid(TAU) - TAU / 2.0;
            6.0 - if x < 14.0 { ((1.1 - aside.abs() * 6.0) * 6.0).clamp(0.0, 1.0) } else { 0.0 }
        };
        (x, Box::new(r) as Box<dyn Fn(f64) -> f64>)
    }).collect();
    skin(&rings, 180)
}

fn mills() -> [Cutter; 6] {
    let v = ToolProfile::v_bit;
    [ToolProfile::flat(0.5), ToolProfile::flat(2.0), ToolProfile::ball(1.0), ToolProfile::ball(3.0), v(3.0, 0.1, 60.0), v(6.0, 0.0, 20.0)].map(cutter)
}

/// Asked at 20 places of every piece. Under by no more than 0.001 mm and over by no more than
/// 0.01, but where the height goes up or down a step within 0.003 mm of the way.
fn holds(tip: &Tip, cutter: &Cutter, way: &[[f64; 2]]) -> Vec<Turning> {
    let found = tip.heights_along(cutter, way);
    for [a, b] in found.iter().flat_map(|one| one.windows(2)).map(|two| [two[0], two[1]]).filter(|[a, b]| a[..2] != b[..2]) {
        for i in 0..20 {
            let at = |share: f64| [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * share);
            let share = (f64::from(i) + 0.37) / 20.0;
            let [x, angle, is] = at(share);
            let low = tip.height_of(cutter, x, angle).unwrap_or(f64::NEG_INFINITY);
            assert!(is >= low - 0.001, "{is} under {low} at {x} {angle} {cutter:?}");
            if is > low + 0.01 {
                let by = 0.003 / (b[0] - a[0]).hypot((b[1] - a[1]).to_radians() * 6.0);
                let beside = [share - by, share + by].map(at).into_iter().filter_map(|[x, angle, _]| tip.height_of(cutter, x, angle)).fold(low, f64::max);
                assert!(is <= beside + 0.01, "{is} over {beside} at {x} {angle} {cutter:?}");
            }
        }
    }
    found
}

/// Along the groove and into the wall at its end, and across it steeply.
#[test]
fn a_way_along_a_groove_is_never_under_the_part() {
    let tip = Tip::new(&wound());
    for mill in mills() {
        let found = holds(&tip, &mill, &[[-4.0, -4.0 * LEAD], [15.0, 15.0 * LEAD]]);
        let [one] = &found[..] else { panic!("{} stretches", found.len()) };
        assert!((one[0][0] + mill.profile.radius).abs() < 0.01 && one[one.len() - 1][..2] == [15.0, 15.0 * LEAD]);
        // The narrow ones come down to the floor and up over the land.
        let floor = one.iter().filter(|p| (4.0..12.0).contains(&p[0])).map(|p| p[2]).fold(f64::INFINITY, f64::min);
        assert!(mill.profile.radius > 0.6 || (4.99..5.02).contains(&floor), "{floor} {mill:?}");
        assert!((one[one.len() - 1][2] - 6.0).abs() < 0.01);
        holds(&tip, &mill, &[[3.0, 10.0], [5.0, 260.0], [5.0, 200.0]]);
    }
}

/// Up and down shoulders, over the edges of a hexagon and along ways by chance.
#[test]
fn a_way_over_steps_and_edges_is_never_under_the_part() {
    let mut chance = Chance(7);
    let shouldered = turned(&[[0.0, 3.0], [5.0, 3.0], [5.0, 5.0], [9.0, 5.0], [12.0, 2.0], [12.0, 6.0], [20.0, 6.0]], 50);
    let edged = super::shapes::along(&[(0.0, hexagon(4.0, 0.5, 3)), (20.0, hexagon(5.0, 0.5, 3))]).triangles;
    for part in [shouldered, edged, stair(2.0, 4.0).turned(17.0).triangles] {
        let tip = Tip::new(&part);
        for mill in mills() {
            for turning in [0.0, 8.0, 90.0] {
                let (from, angle) = (chance.between(-2.0, 3.0), chance.between(-300.0, 300.0));
                holds(&tip, &mill, &[[from, angle], [from + 12.0, angle + turning * chance.between(0.5, 1.0)]]);
            }
        }
    }
}

/// Nothing is said between two parts, and nothing where a way has no length.
#[test]
fn where_nothing_is_under_the_mill_there_is_no_height() {
    let mut two = turned(&[[0.0, 4.0], [5.0, 4.0]], 40);
    two.extend(turned(&[[10.0, 4.0], [15.0, 4.0]], 40));
    let tip = Tip::new(&two);
    let mill = cutter(ToolProfile::flat(2.0));
    let found = holds(&tip, &mill, &[[-3.0, 0.0], [18.0, 100.0]]);
    let ends: Vec<[f64; 2]> = found.iter().map(|one| [one[0][0], one[one.len() - 1][0]]).collect();
    for (is, want) in ends.iter().flatten().zip([-1.0, 6.0, 9.0, 16.0]) {
        assert!((is - want).abs() < 0.003, "{ends:?}");
    }
    assert_eq!(ends.len(), 2);
    assert_eq!(found, tip.heights_along(&mill, &[[-3.0, 0.0], [18.0, 100.0]]));
    for way in [&[][..], &[[3.0, 0.0]], &[[3.0, 0.0]; 2], &[[7.0, 0.0], [8.0, 50.0]]] {
        assert_eq!(tip.heights_along(&mill, way), Vec::<Turning>::new());
    }
}
