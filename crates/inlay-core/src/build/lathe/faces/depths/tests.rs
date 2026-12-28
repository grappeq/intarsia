//! How a way is parted into stretches the mill can go into, and how a ramp and a level pass
//! follow it.

use super::*;

const SLOPE: f64 = 0.05;

fn floors(way: &[[f64; 2]]) -> Vec<([f64; 2], [f64; 2])> {
    hollows(&way.to_vec(), SLOPE).iter().map(|one| ([one.way[0][0], one.way[one.way.len() - 1][0]], one.floor)).collect()
}

#[test]
fn a_way_is_gone_into_at_each_of_its_lowest_stretches() {
    assert_eq!(floors(&[[0.0, 4.0], [20.0, 4.0]]), [([0.0, 20.0], [0.0, 20.0])]);
    // Up a taper, and down one: from its foot.
    assert_eq!(floors(&[[0.0, 3.0], [6.0, 4.0], [20.0, 4.0]]), [([0.0, 20.0], [0.0, 0.0])]);
    assert_eq!(floors(&[[0.0, 4.0], [14.0, 4.0], [20.0, 3.0]]), [([0.0, 20.0], [20.0, 20.0])]);
    // A boss: on both sides of it, its top with the first.
    let boss = [[0.0, 3.0], [8.0, 3.0], [8.0, 5.0], [12.0, 5.0], [12.0, 3.0], [20.0, 3.0]];
    assert_eq!(floors(&boss), [([0.0, 12.0], [0.0, 8.0]), ([12.0, 20.0], [12.0, 20.0])]);
    // What falls no steeper than the ramp parts nothing, nor what a number is rounded by.
    assert_eq!(floors(&[[0.0, 3.0], [10.0, 3.4], [10.0, 3.401], [20.0, 3.0]]), [([0.0, 20.0], [0.0, 20.0])]);
    // Straight down there is no ramp to go by.
    assert_eq!(hollows(&boss.to_vec(), 0.0).len(), 1);
}

#[test]
fn a_ramp_goes_no_lower_than_the_way() {
    let way = vec![[0.0, 3.0], [8.0, 3.0], [8.0, 5.0], [12.0, 5.0], [12.0, 3.0], [20.0, 3.777]];
    for (from, to) in [([0.0, 4.0], [20.0, 3.0]), ([20.0, 5.5], [0.0, 2.0]), ([3.0, 3.1], [9.0, 2.9]), ([8.0, 9.0], [12.0, 1.0])] {
        let along = no_lower_than_a_slope(&way, from, to);
        assert_eq!((along[0][0], along[along.len() - 1][0]), (from[0], to[0]));
        let up: Vec<[f64; 2]> = if to[0] < from[0] { along.iter().rev().copied().collect() } else { along.clone() };
        for i in 0..=4000 {
            let x = up[0][0] + (up[up.len() - 1][0] - up[0][0]) * f64::from(i) / 4000.0;
            let line = from[1] + (to[1] - from[1]) * (x - from[0]) / (to[0] - from[0]);
            let (at, most) = (height_at(&up, x).unwrap(), low_at(&way, x).max(line));
            assert!(at >= most - 1e-9 && (at < most + 0.002 || way.iter().any(|p| (p[0] - x).abs() < 0.002)), "{x}: {at} {most}");
        }
        assert!(along.iter().all(|p| (p[0] * 1000.0 - (p[0] * 1000.0).round()).abs() < 1e-6));
    }
    assert_eq!(no_lower(&vec![[0.0, 1.0], [10.0, 1.0]], 2.5), vec![[0.0, 2.5], [10.0, 2.5]]);
}

#[test]
fn a_stretch_between_walls_begins_at_the_foot_of_each() {
    const ANY: f64 = f64::NEG_INFINITY;
    let way = vec![[0.0, 5.0], [4.0, 5.0], [4.0, 1.0], [6.0, 1.0], [6.0, 5.0], [9.0, 5.0]];
    assert_eq!(between(&way, 4.0, 6.0), vec![[4.0, 1.0], [6.0, 1.0]]);
    assert_eq!(between(&way, 1.0, 4.0), vec![[1.0, 5.0], [4.0, 5.0]]);
    // Gone along, a stretch ends at the foot of a step and not over it.
    assert_eq!(along(&way, 1.0, 4.0), vec![[1.0, 5.0], [4.0, 5.0], [4.0, 1.0]]);
    assert_eq!(along(&way, 4.0, 9.0), vec![[4.0, 1.0], [6.0, 1.0], [6.0, 5.0], [9.0, 5.0]]);
    assert_eq!(along(&vec![[0.0, 1.0], [0.0, 1.5], [9.0, 4.0]], 0.0, 9.0), vec![[0.0, 1.0], [0.0, 1.5], [9.0, 4.0]]);
    assert_eq!(low_at(&way, 4.0), 1.0);
    // A floor too short for a ramp is not made longer up a wall.
    assert_eq!(widened(&way, [5.0, 5.0], ANY, 2.0), [4.0, 6.0]);
    assert_eq!(widened(&vec![[0.0, 4.0], [5.0, 1.0], [9.0, 4.0]], [5.0, 5.0], ANY, 2.0), [4.0, 6.0]);
    // At the end of a way, beside a wall on one side alone.
    assert_eq!(widened(&vec![[0.0, 1.0], [0.0, 1.5], [9.0, 4.0]], [0.0, 0.0], ANY, 2.0), [0.0, 0.0]);
    assert_eq!(widened(&vec![[0.0, 1.5], [0.0, 1.0], [9.0, 4.0]], [0.0, 0.0], ANY, 2.0), [0.0, 1.0]);
    // A step lower than what stands is no wall.
    assert_eq!(widened(&vec![[0.0, 1.0], [0.0, 1.5], [9.0, 4.0]], [0.0, 0.0], 1.6, 2.0), [0.0, 1.0]);
    assert_eq!(widened(&way, [5.0, 5.0], 4.9, 2.0), [4.0, 6.0]);
}
