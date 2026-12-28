//! How low a straight move may start, held against the height asked place by place along it.

use super::shapes::{slotted, tapered_hexagon};
use crate::lathe::faces::{Stand, Tip};
use crate::lathe::tests::shapes::Chance;
use crate::model::Triangle;

/// By asking so many places of the move.
fn by_places(tip: &Tip, angle: f64, [a, b]: [f64; 2], across: f64, radius: f64, slope: f64) -> f64 {
    let count = 4000;
    (0..=count).filter_map(|i| {
        let x = a + (b - a) * f64::from(i) / f64::from(count);
        Some(tip.height(angle, Stand::at(x, across, radius))? - slope * (x - a))
    }).fold(-100.0, f64::max)
}

fn holds(triangles: &[Triangle], chance: &mut Chance, times: usize) {
    let tip = Tip::new(triangles);
    for _ in 0..times {
        let (angle, across, radius) = (chance.between(0.0, 360.0), chance.between(-5.0, 5.0), chance.between(0.3, 3.0));
        let a = chance.between(-3.0, 30.0);
        let along = [a, a + chance.between(0.0, 1.0).powi(3) * 12.0];
        let slope = match (chance.between(0.0, 4.0)) as usize { 0 => 0.0, 1 => chance.between(-0.1, 0.1), 2 => chance.between(-20.0, 20.0), _ => chance.between(-1.5, 1.5) };
        let (known, asked) = (by_places(&tip, angle, along, across, radius, slope), tip.height_going(angle, along, across, radius, slope, -100.0));
        // Never under it, and by no more over than the places are apart.
        let apart = (along[1] - along[0]) / 4000.0 * (slope.abs() + 1.0) + 1e-3;
        assert!(asked >= known - 1e-7, "{angle} {along:?} {across} {radius} {slope}: {asked} under {known}");
        if known > -100.0 && slope.abs() < 2.0 && along[1] - along[0] < 1.0 {
            assert!(asked <= known + 20.0 * apart, "{angle} {along:?} {across} {radius} {slope}: {asked} over {known}");
        }
    }
}

#[test]
fn a_straight_move_is_nowhere_under_the_part() {
    let mut chance = Chance(7);
    holds(&tapered_hexagon().turned(17.3).triangles, &mut chance, 400);
    holds(&slotted().turned(-41.0).triangles, &mut chance, 400);
}

/// Loose triangles, with some upright along the bar, some across it and some flat among them.
#[test]
fn over_loose_triangles_too() {
    let mut chance = Chance(11);
    for round in 0..60 {
        let triangles: Vec<Triangle> = (0..6).map(|i| {
            let mut t = [0; 3].map(|_| [chance.between(0.0, 25.0), chance.between(-5.0, 5.0), chance.between(-5.0, 5.0)]);
            if i < 3 && round % 2 == 0 {
                (t[1][i], t[2][i]) = (t[0][i], t[0][i]);
            }
            t
        }).collect();
        holds(&triangles, &mut chance, 12);
    }
}
