//! Ways over faces, held against the height asked place by place, and over a hole and a boss.

use super::shapes::{hollowed, slotted, tapered_hexagon, Part};
use crate::lathe::faces::{height_at, Cut, Over, Place, Stand, Tip, Way, STAYS};
use crate::lathe::tests::shapes::Chance;
use crate::model::Triangle;

const ANYWHERE: [f64; 2] = [-20.0, 60.0];

/// Nowhere under the part, at places by chance and at every one of its own, and all of its
/// numbers to the thousandth.
fn keeps_off(tip: &Tip, way: &Way, [angle, across, radius]: [f64; 3], chance: &mut Chance) {
    let ends = [way[0][0], way[way.len() - 1][0]];
    let some = (0..300).map(|_| chance.between(ends[0], ends[1]));
    for x in some.chain(way.iter().map(|p| p[0])) {
        // At an upright step the lower counts: the mill goes down to it there.
        let own = way.iter().filter(|p| p[0] == x).map(|p| p[1]).reduce(f64::min);
        let at = own.or_else(|| height_at(way, x)).unwrap();
        let low = tip.height(angle, Stand::at(x, across, radius)).unwrap_or(f64::NEG_INFINITY);
        assert!(at >= low - 2e-6, "{angle} {across} {radius}: {at} at {x}, the part at {low}");
    }
    assert!(way.iter().flatten().all(|v| (v * 1000.0 - (v * 1000.0).round()).abs() < 1e-6));
    assert!(way.windows(2).all(|w| w[0][0] <= w[1][0]));
}

fn all_ways(part: &Part, picked: &[[usize; 2]], more: &[Triangle], chance: &mut Chance) -> usize {
    let mut triangles = part.triangles.clone();
    triangles.extend(more);
    let (tip, faces) = (Tip::new(&triangles), part.of(picked));
    let over = Over::new(&tip, &faces);
    let mut count = 0;
    for _ in 0..200 {
        let [angle, across] = [chance.between(0.0, 360.0), chance.between(-4.0, 4.0)].map(|v| (v * 1000.0).round() / 1000.0);
        let radius = chance.between(0.4, 2.5);
        for way in over.ways(angle, across, radius, [-5.0, 40.0], 0.001) {
            keeps_off(&tip, &way, [angle, across, radius], chance);
            count += 1;
        }
    }
    count
}

#[test]
fn a_way_is_nowhere_under_the_part() {
    let mut chance = Chance(5);
    assert!(all_ways(&tapered_hexagon().turned(23.0), &[[0, 0], [1, 0], [1, 1], [0, 5]], &[], &mut chance) > 5);
    assert!(all_ways(&slotted().turned(-61.0), &[[0, 1], [0, 2], [0, 4]], &[], &mut chance) > 5);
    assert!(all_ways(&hollowed(6.0, 4.0, 7.0, 40).turned(9.0), &[[0, 0]], &[], &mut chance) > 5);
}

/// With loose triangles through it that are not picked.
#[test]
fn nor_under_what_stands_on_the_faces() {
    let mut chance = Chance(19);
    for _ in 0..8 {
        let more: Vec<Triangle> = (0..5).map(|_| {
            let at = [chance.between(0.0, 28.0), chance.between(-5.0, 5.0), chance.between(-5.0, 5.0)];
            [0, 1, 2].map(|_| [0, 1, 2].map(|k| at[k] + chance.between(-2.5, 2.5)))
        }).collect();
        all_ways(&tapered_hexagon().turned(23.0), &[[0, 0], [1, 0], [1, 1], [0, 5]], &more, &mut chance);
    }
}

/// A flat at 4 with a hole through its middle from 10 to 15, wider than the mill: straight on
/// over it, and not down it.
fn holed() -> (Vec<Triangle>, usize) {
    let quad = |[x0, x1]: [f64; 2], [y0, y1]: [f64; 2], z: f64| [[[x0, y0, z], [x1, y0, z], [x1, y1, z]], [[x0, y0, z], [x1, y1, z], [x0, y1, z]]];
    let mut out: Vec<Triangle> = Vec::new();
    out.extend(quad([0.0, 10.0], [-5.0, 5.0], 4.0));
    out.extend(quad([15.0, 30.0], [-5.0, 5.0], 4.0));
    out.extend(quad([10.0, 15.0], [-5.0, -2.5], 4.0));
    out.extend(quad([10.0, 15.0], [2.5, 5.0], 4.0));
    let top = out.len();
    out.extend(quad([0.0, 30.0], [-5.0, 5.0], 1.0));
    (out, top)
}

#[test]
fn a_way_goes_straight_on_over_a_hole_and_breaks_off_at_a_boss() {
    let (mut triangles, top) = holed();
    let faces = [crate::lathe::faces::Face::of(&triangles[..top], &crate::holes::Solid::new(&triangles))];
    let ways = |triangles: &[Triangle], within| Over::new(&Tip::new(triangles), &faces).ways(0.0, 0.0, 1.0, within, 0.001);
    assert_eq!(ways(&triangles, ANYWHERE), [vec![[-1.0, 4.0], [31.0, 4.0]]]);
    assert_eq!(ways(&triangles, [3.0, 7.5]), [vec![[3.0, 4.0], [7.5, 4.0]]]);
    // A boss from 20 to 22, 2 high.
    triangles.extend([[[20.0, -5.0, 6.0], [22.0, -5.0, 6.0], [22.0, 5.0, 6.0]], [[20.0, -5.0, 6.0], [22.0, 5.0, 6.0], [20.0, 5.0, 6.0]]]);
    let two = ways(&triangles, ANYWHERE);
    assert_eq!(two.len(), 2, "{two:?}");
    assert!((two[0][1][0] - 19.0).abs() < 0.0015 && (two[1][0][0] - 23.0).abs() < 0.0015, "{two:?}");
    assert!(two.iter().flatten().all(|p| p[1] == 4.0));
}

/// What a line leaves of a place, on its way, beside it and past its end.
#[test]
fn what_a_line_leaves() {
    let cut = Cut { angle: 90.0, across: 0.5, radius: 1.0, way: vec![[2.0, 4.0], [10.0, 4.0]] };
    // Turned by 90 what was at the back is up: a place (x, y, z) is at -z across and y up.
    for (p, by) in [([5.0, 4.0, -0.5], 0.0), ([5.0, 3.9, 0.3], 0.1), ([5.0, 4.0, 0.52], 0.02), ([10.98, 4.0, -0.5], 0.0), ([11.03, 4.0, -0.5], 0.03)] {
        assert!((cut.leaves(p) - by).abs() < 1e-9, "{p:?}: {}", cut.leaves(p));
    }
    assert!((cut.leaves([5.0, 4.0, 0.7]) - 0.2).abs() < 1e-9);
    let at = |at: [f64; 3]| Place { at, may: STAYS };
    assert_eq!(cut.left_of(&[at([5.0, 4.0, 0.0]), at([5.0, 3.0, 0.0])]), [at([5.0, 3.0, 0.0])]);
    let [low, high] = cut.wanted(&[at([4.0, 4.0, 0.0]), at([6.0, 4.0, 0.0]), at([9.0, 2.0, 0.0])]).unwrap();
    assert!((low - 2.998).abs() < 1e-9 && (high - 7.002).abs() < 1e-9);
}
