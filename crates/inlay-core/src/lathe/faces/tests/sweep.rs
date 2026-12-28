//! Sweeps round the bar, and the heights they are laid by, held against [`Tip::height`] at
//! angles between their places and against places of the part.

use super::shapes::{along, hollowed, tapered_hexagon, way, Section};
use crate::lathe::faces::{flat_and_curved, groups, height_at, Place, Rocked, Rocking, Spot, Stand, Sweep, Tip, Turned, STAYS};
use crate::lathe::tests::shapes::{any_profile, turned, Chance};
use crate::model::Triangle;

fn any_part(chance: &mut Chance) -> Vec<Triangle> {
    let mut part = turned(&any_profile(chance), 7 + (chance.next() * 20.0) as usize);
    for _ in 0..6 {
        let at = [chance.between(0.0, 20.0), chance.between(-5.0, 5.0), chance.between(-5.0, 5.0)];
        part.push([0, 1, 2].map(|_| [0, 1, 2].map(|k| at[k] + chance.between(-4.0, 4.0))));
    }
    part
}

/// A straight move in angle, across the bar and in height is nowhere under the part, however
/// far the mill goes across meanwhile and to whichever side.
#[test]
fn a_move_that_turns_and_goes_across_is_over_the_part_all_the_way() {
    let mut chance = Chance(23);
    let (mut asked, mut close) = (0, 0);
    for _ in 0..25 {
        let tip = Tip::new(&any_part(&mut chance));
        for _ in 0..25 {
            let from = chance.between(-400.0, 400.0);
            let wide = [0.01, 0.2, 1.0, 5.0][(chance.next() * 4.0) as usize];
            let across = chance.between(-6.0, 6.0);
            let goes = if chance.next() < 0.2 { 0.0 } else { chance.between(-0.6, 0.6) * f64::min(wide, 1.0) };
            let (x, radius) = (chance.between(-1.0, 22.0), chance.between(0.3, 3.0));
            let ends = tip.height_turning([from, from + wide], [across, across + goes], [x; 2], radius);
            let mut most = f64::NEG_INFINITY;
            for i in 0..=40 {
                let t = f64::from(i) / 40.0;
                let Some(there) = tip.height(from + wide * t, Stand::at(x, across + goes * t, radius)) else { continue };
                let [a, b] = ends.unwrap();
                assert!(a + (b - a) * t >= there - 1e-9, "{ends:?} at {t} under {there}, {from} on by {wide}, {across} by {goes}, {x} {radius}");
                most = most.max(there);
                asked += 1;
            }
            // Over a small way as good as the part itself, but where an edge comes in.
            if wide < 0.05 && ends.is_some_and(|[a, b]| a.max(b) - most < 0.02) {
                close += 1;
            }
        }
    }
    assert!(asked > 8_000 && close > 80, "{asked} {close}");
}

/// The height over a rectangle of places of the mill is none too low at any of them.
#[test]
fn a_height_over_a_rectangle_is_over_every_place_of_it() {
    let mut chance = Chance(41);
    let mut asked = 0;
    for _ in 0..15 {
        let tip = Tip::new(&any_part(&mut chance));
        for _ in 0..15 {
            let (x, y) = (chance.between(-1.0, 20.0), chance.between(-6.0, 6.0));
            let (angle, by, radius) = (chance.between(-400.0, 400.0), [chance.between(0.0, 2.0), chance.between(0.0, 2.0)], chance.between(0.3, 3.0));
            let is = tip.height_over(angle, [x, x + by[0]], [y, y + by[1]], radius);
            let mut most = f64::NEG_INFINITY;
            for i in 0..=8 {
                for j in 0..=8 {
                    let stand = Stand::at(x + by[0] * f64::from(i) / 8.0, y + by[1] * f64::from(j) / 8.0, radius);
                    if let Some(there) = tip.height(angle, stand) {
                        assert!(is.unwrap() >= there - 1e-9);
                        most = most.max(there);
                        asked += 1;
                    }
                }
            }
            // No higher than a mill as much wider would be asked to stay.
            if let Some(is) = is {
                let stand = Stand::at(x + by[0] / 2.0, y + by[1] / 2.0, radius + by[0].hypot(by[1]) / 2.0 + 1e-3);
                assert!(is <= tip.height(angle, stand).unwrap() + 1e-9 && is >= most);
            }
        }
    }
    assert!(asked > 5_000, "{asked}");
}

const MILL: Rocking = Rocking { radius: 1.0, ridge: 0.01, close: 0.002, stepover: 1.0, along: [-10.0, 60.0] };

/// Holds sweeps over the part between their places too, by what the file will have: the
/// numbers across to the thousandth.
fn held(tip: &Tip, sweep: &Sweep, mill: &Rocking) {
    let [from, to] = sweep.ends();
    assert!(sweep.way.windows(2).all(|two| two[1][0] >= two[0][0]) && sweep.track.windows(2).all(|two| two[1][0] >= two[0][0]));
    for i in 0..=1500 {
        let angle = from + (to - from) * f64::from(i) / 1500.0;
        let stand = Stand::at(sweep.along, sweep.across(angle), mill.radius + 5e-4);
        if let Some(there) = tip.height(angle, stand) {
            let is = height_at(&sweep.way, angle).unwrap();
            assert!(is >= there - 1e-9, "{is} under {there} at {angle} of {:?} at {}", sweep.ends(), sweep.along);
        }
    }
}

/// Every sweep over a hexagon's corner, a leaning one and the round side beside a hollow is
/// over the part all the way, whichever side the mill stands on; and together they leave no
/// more than the ridge of any place, which no sweep says less of than it leaves.
#[test]
fn sweeps_are_over_the_part_and_come_to_all_of_the_face() {
    let faces = [(tapered_hexagon().turned(17.0), [1, 3]), (tapered_hexagon().turned(301.0), [0, 7]), (hollowed(6.0, 4.0, 7.0, 40).turned(80.0), [0, 1])];
    for (k, (part, picked)) in faces.into_iter().enumerate() {
        let (tip, faces) = (Tip::new(&part.triangles), part.of(&[picked]));
        let group = &groups(&faces)[0];
        let (flat, curved) = flat_and_curved(&faces, group);
        assert!(flat.is_empty() && curved.len() == 1);
        let rocked = Rocked::of(&tip, &faces, &curved[0], 0.0, [MILL.radius; 2], MILL.along);
        let mut left = vec![f64::INFINITY; rocked.spots().len()];
        let stops = rocked.stops(&MILL, None);
        assert!(stops.windows(2).all(|two| two[0].along < two[1].along));
        for (i, stop) in stops.iter().enumerate() {
            let beside = rocked.beside(MILL.radius) * if stop.over_it() { 0.0 } else if i % 2 == 0 { 1.0 } else { -1.0 };
            for sweep in rocked.sweeps(&MILL, stop.along, beside, None) {
                if i % 7 == 0 {
                    held(&tip, &sweep, &MILL);
                }
                for (left, spot) in left.iter_mut().zip(rocked.spots()) {
                    let is = sweep.leaves(spot, 0.0);
                    if i % 7 == 0 && is < 0.05 {
                        // As a cut at one of some angles nearly leaves it.
                        let [from, to] = sweep.ends();
                        let best = (0..=6000).map(|i| from + (to - from) * f64::from(i) / 6000.0).map(|angle| {
                            let p = Turned::to(angle).of(spot.place.at);
                            let aside = ((p[0] - sweep.along).hypot(p[1] - sweep.across(angle)) - MILL.radius).max(0.0);
                            aside.hypot((height_at(&sweep.way, angle).unwrap() - p[2]).max(0.0))
                        });
                        assert!(is >= best.fold(f64::INFINITY, f64::min) - 0.005, "{is}");
                    }
                    *left = left.min(is);
                }
            }
        }
        let most = left.into_iter().fold(0.0, f64::max);
        assert!(most <= MILL.ridge + MILL.close + 0.002, "{most} left on the {k}th");
    }
}

/// Beside a wall round the bar the last sweep comes to it, and none goes over it.
#[test]
fn a_sweep_comes_right_up_to_a_wall() {
    let round = |radius: f64| -> Section { ((0..36).map(|i| way(10.0 * f64::from(i)).map(|v| v * radius)).collect(), vec![36]) };
    let part = along(&[(0.0, round(4.0)), (10.3, round(4.0)), (10.3, round(6.0)), (15.0, round(6.0))]).turned(3.0);
    let (tip, faces) = (Tip::new(&part.triangles), part.of(&[[0, 0]]));
    let rocked = Rocked::of(&tip, &faces, &groups(&faces)[0].faces, 0.0, [MILL.radius; 2], MILL.along);
    let stops = rocked.stops(&MILL, None);
    let wall: Vec<f64> = stops.iter().filter(|stop| stop.wall).map(|stop| stop.along).collect();
    assert!(wall.len() == 1 && (9.298..=9.3).contains(&wall[0]), "{wall:?}");
    let sweeps = rocked.sweeps(&MILL, wall[0], 0.0, None);
    assert!(sweeps.len() == 1 && sweeps[0].ends()[1] - sweeps[0].ends()[0] > 359.9, "{:?}", sweeps[0].ends());
    assert!(sweeps[0].way.iter().all(|place| place[1] < 4.005));
    held(&tip, &sweeps[0], &MILL);
    assert!(stops.iter().filter(|stop| stop.along > wall[0]).all(|stop| rocked.sweeps(&MILL, stop.along, 0.5, None).is_empty()));
}

/// At an upright step the mill stood at both heights: what stays of a place that it comes to
/// there alone is told by the lower.
#[test]
fn an_upright_step_of_a_sweep_leaves_what_the_lower_of_its_heights_does() {
    let at = way(10.0).map(|v| v * 4.0);
    let spot = Spot { place: Place { at: [5.0, at[0], at[1]], may: STAYS }, angle: 10.0 };
    let track = vec![[-20.0, -2.01], [30.0, -2.01]];
    // It ends in the step, or goes on from it higher.
    for on in [vec![], vec![[30.0, 5.0]]] {
        let sweep = Sweep { along: 5.0, radius: 2.0, way: [vec![[-20.0, 4.0], [10.0, 4.0], [10.0, 5.0]], on].concat(), track: track.clone() };
        assert!((sweep.leaves(&spot, 0.0) - 0.01).abs() < 1e-6, "{}", sweep.leaves(&spot, 0.0));
    }
}
