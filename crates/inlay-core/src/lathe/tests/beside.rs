//! How far off the axis a part's cylinder lies, of parts by chance set beside it.

use super::super::beside_the_axis;
use super::shapes::{about_the_axis, skin, turned, Chance, Ring};
use crate::model::Triangle;

fn moved(triangles: &[Triangle], [y, z]: [f64; 2]) -> Vec<Triangle> {
    triangles.iter().map(|t| t.map(|p| [p[0], p[1] + y, p[2] + z])).collect()
}

fn is(got: Option<f64>, want: f64) {
    assert!(got.is_some_and(|got| (got - want).abs() < 0.01), "{got:?} for {want}");
}

#[test]
fn a_cylinder_is_found_as_far_off_as_it_was_set() {
    let mut chance = Chance(7);
    for round in [12, 17, 36, 90, 200] {
        for _ in 0..6 {
            let (r, off) = (chance.between(2.0, 9.0), [chance.between(-6.0, 6.0), chance.between(-6.0, 6.0)]);
            let part = turned(&[[3.0, r], [9.0, r], [9.0, r * 0.6], [20.0, r * 0.4]], round);
            let part = about_the_axis(&moved(&part, off), chance.between(0.0, 360.0));
            is(beside_the_axis(&part, 0.0, 30.0), off[0].hypot(off[1]));
            // Its triangles the wrong way round make no difference.
            let inside_out: Vec<Triangle> = part.iter().map(|[a, b, c]| [*a, *c, *b]).collect();
            is(beside_the_axis(&inside_out, 0.0, 30.0), off[0].hypot(off[1]));
            // The cylinder ends at 9, and past it is a cone.
            assert_eq!(beside_the_axis(&part, 9.5, 30.0), None);
        }
    }
}

/// Of two the larger, and a box and a cone have none.
#[test]
fn the_largest_is_said_and_a_part_without_one_has_none() {
    let mut two = moved(&turned(&[[0.0, 2.0], [10.0, 2.0]], 40), [0.0, 9.0]);
    two.extend(moved(&turned(&[[0.0, 5.0], [10.0, 5.0]], 40), [3.0, -4.0]));
    is(beside_the_axis(&two, 0.0, 10.0), 5.0);
    let square = about_the_axis(&turned(&[[0.0, 5.0], [10.0, 5.0]], 4), 21.0);
    assert_eq!(beside_the_axis(&square, 0.0, 10.0), None);
    assert_eq!(beside_the_axis(&turned(&[[0.0, 5.0], [10.0, 2.0]], 40), 0.0, 10.0), None);
}

/// The part whose outline across the bar is this, its corners in order round it.
fn along(ring: &[[f64; 2]]) -> Vec<Triangle> {
    between(ring, [0.0, 10.0])
}

/// The same from one place along the bar to another.
fn between(ring: &[[f64; 2]], [from, to]: [f64; 2]) -> Vec<Triangle> {
    let at = |x: f64, k: usize| [x, ring[k % ring.len()][0], ring[k % ring.len()][1]];
    (0..ring.len()).flat_map(|k| [[at(from, k), at(to, k), at(to, k + 1)], [at(from, k), at(to, k + 1), at(from, k + 1)]]).collect()
}

/// So much of a circle about `at`, from one angle to another in degrees, in so many faces.
fn arc(at: [f64; 2], r: f64, [from, to]: [f64; 2], faces: usize) -> Vec<[f64; 2]> {
    (0..=faces).map(|i| (from + (to - from) * i as f64 / faces as f64).to_radians()).map(|a| [at[0] + r * a.cos(), at[1] + r * a.sin()]).collect()
}

/// Flats by the hundredth on a round bar, so that what is left of it between them is now more than a
/// tenth of the turn and now less. Where a flat meets the round the part has a sharp corner or a few,
/// which lie on a small circle far off the axis.
#[test]
fn a_corner_beside_a_flat_is_no_cylinder() {
    for round in [60, 72, 120, 180] {
        for flat in (200..297).map(|i| f64::from(i) / 100.0).chain([2.299]) {
            let ring: Vec<[f64; 2]> = (0..round).map(|k| f64::from(k) / f64::from(round) * std::f64::consts::TAU).map(|a| {
                let out = (flat / a.cos().abs().max(a.sin().abs())).min(2.97);
                [out * a.cos(), out * a.sin()]
            }).collect();
            // Corners on the round with both beside them on it too, each of which is a side of the turn.
            let on = |k: usize| (ring[k % ring.len()][0].hypot(ring[k % ring.len()][1]) - 2.97).abs() < 1e-9;
            let left = (0..ring.len()).filter(|k| on(k + ring.len() - 1) && on(*k) && on(k + 1)).count() as f64 / ring.len() as f64;
            for off in [[0.0; 2], [3.0, -4.0]] {
                let (got, want) = (beside_the_axis(&moved(&along(&ring), off), 0.0, 10.0), off[0].hypot(off[1]));
                assert!(got.is_none_or(|got| (got - want).abs() < 0.01), "{round} {flat}: {got:?} for {want}");
                assert!(got.is_some() || left < 0.101, "{round} {flat}: nothing for {want}");
            }
        }
    }
}

/// A box 10 wide with its edges rounded to `r`, on the axis.
fn rounded(r: f64, faces: usize) -> Vec<Triangle> {
    let to = 5.0 - r;
    let corners = [[to, to], [-to, to], [-to, -to], [to, -to]];
    along(&corners.into_iter().zip([0.0, 90.0, 180.0, 270.0]).flat_map(|(at, a)| arc(at, r, [a, a + 90.0], faces)).collect::<Vec<_>>())
}

/// A box with rounded edges and a strap with round ends, both on the axis.
#[test]
fn a_rounded_edge_is_no_cylinder_of_the_part() {
    for faces in [3, 4, 8, 30] {
        for r in [0.5, 1.0, 3.0, 4.0] {
            assert_eq!(beside_the_axis(&rounded(r, faces), 0.0, 10.0), None, "{faces} {r}");
        }
        for turned in [0.0, 31.0] {
            let strap = [arc([0.0, 4.0], 2.0, [0.0, 180.0], 3 * faces), arc([0.0, -4.0], 2.0, [180.0, 360.0], 3 * faces)].concat();
            assert_eq!(beside_the_axis(&about_the_axis(&along(&strap), turned), 0.0, 10.0), None, "{faces} {turned}");
        }
    }
}

/// What is left of a cylinder is still the part's: with one flat or two on it, half of it, a quarter,
/// and a whole one with a key that stands out of it.
#[test]
fn a_cylinder_that_is_not_whole_is_found() {
    let middle = [0.0; 2];
    let parts = [
        arc(middle, 5.0, [40.0, 320.0], 40),
        [arc(middle, 5.0, [-30.0, 30.0], 12), arc(middle, 5.0, [150.0, 210.0], 12)].concat(),
        arc(middle, 5.0, [0.0, 180.0], 30),
        [arc(middle, 5.0, [0.0, 90.0], 16), vec![middle]].concat(),
        [arc(middle, 5.0, [10.0, 350.0], 60), vec![[6.5, -0.87], [6.5, 0.87]]].concat(),
    ];
    for (i, ring) in parts.iter().enumerate() {
        for off in [[0.1, 0.0], [3.0, -4.0]] {
            for turned in [0.0, 23.0] {
                let got = beside_the_axis(&about_the_axis(&moved(&along(ring), off), turned), 0.0, 10.0);
                assert!(got.is_some_and(|got| (got - off[0].hypot(off[1])).abs() < 0.01), "{i}: {got:?} for {off:?}");
            }
        }
    }
}

/// Half a cylinder with something wider on it at another place along the bar is the part's own
/// there: a square head, and a boss halfway.
#[test]
fn half_a_cylinder_beside_a_wider_head_is_found() {
    let half = arc([0.0; 2], 5.0, [0.0, 180.0], 30);
    let head = [[8.0, -8.0], [8.0, 8.0], [-8.0, 8.0], [-8.0, -8.0]];
    for off in [[0.1, 0.0], [0.6, 0.8], [3.0, -4.0]] {
        for wider in [[10.0, 14.0], [4.0, 7.0]] {
            let round = [between(&half, [0.0, wider[0]]), between(&head, wider), between(&half, [wider[1], 20.0])].concat();
            is(beside_the_axis(&moved(&round, off), 0.0, 20.0), off[0].hypot(off[1]));
        }
        // One face of it goes on beside the boss, in one piece.
        let round = [between(&half, [0.0, 20.0]), between(&head, [4.0, 7.0])].concat();
        is(beside_the_axis(&moved(&round, off), 0.0, 20.0), off[0].hypot(off[1]));
    }
    // On the axis it is the part's, and not a thinner pin beside the axis.
    let pin = arc([2.0, 1.0], 1.0, [0.0, 354.0], 59);
    let part = [between(&half, [0.0, 10.0]), between(&head, [0.0, 10.0]), between(&pin, [10.0, 20.0])].concat();
    is(beside_the_axis(&part, 0.0, 20.0), 0.0);
}

/// A part that is turned although it is off the axis has its cylinder found, with whatever stands
/// out beside it all along: nothing else says that it comes out thicker.
#[test]
fn what_is_turned_off_the_axis_is_found_beside_a_rib() {
    // Less than half round, and a rib that reaches as far out on the other side.
    let of = |x: f64| -> Ring { (x, Box::new(|a: f64| if a.cos() > 0.2 { 5.0 } else if a.cos() < -0.98 { 5.5 } else { 2.0 })) };
    let part = skin(&[of(0.0), of(10.0)], 120);
    for off in [0.06, 0.3, 0.7, 1.0] {
        is(beside_the_axis(&moved(&part, [off, 0.0]), 0.0, 10.0), off);
    }
}

/// So near the axis a rounding counts all the same, which is false of a box on it: the price of
/// never leaving out that a part comes out thicker.
#[test]
fn the_edges_of_a_box_that_is_nearly_round_count() {
    is(beside_the_axis(&rounded(4.5, 30), 0.0, 10.0), 0.5_f64.hypot(0.5));
}

/// Only what lies in the stretch stands beside half a cylinder there: a stretch that ends in the
/// middle of a head, one that is of the head alone, and one that ends where the head begins.
#[test]
fn a_stretch_that_ends_in_a_head_has_what_is_before_it() {
    let half = arc([0.0; 2], 5.0, [0.0, 180.0], 30);
    let part = [between(&half, [0.0, 10.0]), between(&[[8.0, -8.0], [8.0, 8.0], [-8.0, 8.0], [-8.0, -8.0]], [10.0, 14.0])].concat();
    let part = moved(&part, [3.0, -4.0]);
    is(beside_the_axis(&part, 0.0, 12.0), 5.0);
    is(beside_the_axis(&part, 9.0, 12.0), 5.0);
    is(beside_the_axis(&part, 2.0, 10.0), 5.0);
    assert_eq!(beside_the_axis(&part, 11.0, 14.0), None);
}
