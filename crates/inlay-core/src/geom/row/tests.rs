use super::*;
use crate::geom::fixtures::*;
use crate::geom::{Point, Ring};
use std::f64::consts::TAU;

/// Numbers from a fixed seed, 0 up to 1.
struct Dice(u64);

impl Dice {
    fn roll(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }

    /// A ring of `n` points round `at`, near and far by turns, each brought
    /// to the nearest `snap` where that is not 0.
    fn ring(&mut self, at: Point, far: f64, n: usize, snap: f64) -> Ring {
        let to = |v: f64| if snap > 0.0 { (v / snap).round() * snap } else { v };
        (0..n)
            .map(|k| {
                let (r, a) = (far * (0.3 + 0.7 * self.roll()), k as f64 / n as f64 * TAU);
                [to(at[0] + r * a.cos()), to(at[1] + r * a.sin())]
            })
            .collect()
    }
}

/// How many cells of a grid of `cell` mm over `region`, with a margin round
/// it, are inside: each is asked both ways, and must be told the same.
fn same(region: &Region, start: Point, cell: f64, n: usize) -> usize {
    let mut inside = 0;
    for j in 0..n {
        let y = start[1] + (j as f64 + 0.5) * cell;
        let row = Row::of(region, y);
        for i in 0..n {
            let x = start[0] + (i as f64 + 0.5) * cell;
            assert_eq!(row.contains(x), region.contains([x, y]), "at {x}, {y} of {region:?}");
            inside += row.contains(x) as usize;
        }
    }
    inside
}

/// If this fails, an insert put into the stock is a cell wider or narrower
/// than its outline somewhere.
#[test]
fn a_row_says_of_every_cell_what_the_region_does() {
    let mut dice = Dice(7);
    for k in 0..120 {
        // On the cells' middles, on their edges, between them, and nowhere
        // in particular: with the first many points lie on a row of cells,
        // some sides along one, and many cells' middles on a side.
        let (snap, points) = ([0.5, 0.25, 0.125, 0.0][k % 4], 5 + k % 60);
        let outer = dice.ring([0.0, 0.0], 10.0, points, snap);
        let holes = [[-2.0, 1.0], [2.5, -1.5], [0.5, 3.0]].map(|at| dice.ring(at, 2.0, 7, snap));
        let region = Region::with_holes(outer, holes[..k % 4].to_vec());
        // The cells' middles at whole halves.
        let inside = same(&region, [-11.25, -11.25], 0.5, 46);
        assert!(inside > 50, "{inside}");
    }
}

#[test]
fn a_row_along_a_level_side_and_through_corners_is_as_the_region_has_it() {
    // Cells' middles at whole numbers, as the corners are.
    let start = [-2.5, -2.5];
    let block = Region::with_holes(rect(0.0, 0.0, 20.0, 20.0), vec![rect_cw(5.0, 5.0, 9.0, 12.0)]);
    // The low and the near sides are inside, the high and the far ones not,
    // and of a hole the other way round.
    assert_eq!(same(&block, start, 1.0, 26), 20 * 20 - 4 * 7);
    assert_eq!(same(&Region::new(l_shape()), start, 1.0, 26), 20 * 8 + 8 * 12);
    // A diamond, its corners on rows and its sides through cells' middles.
    let diamond = Region::new(vec![[10.0, 0.0], [20.0, 10.0], [10.0, 20.0], [0.0, 10.0]]);
    assert!(same(&diamond, start, 1.0, 26) > 150);
    assert!(same(&Region::new(star(10.0, 10.0, 11.0, 4.0)), start, 1.0, 26) > 50);
}

#[test]
fn a_ring_of_nothing_holds_nothing() {
    for ring in [vec![], vec![[1.0, 1.0]], vec![[0.0, 1.0], [4.0, 1.0]]] {
        assert_eq!(same(&Region::new(ring), [-2.5, -2.5], 0.5, 20), 0);
    }
    // A point that is no number: whatever the region says of it.
    let broken = Region::new(vec![[0.0, 0.0], [10.0, f64::NAN], [10.0, 10.0], [f64::NAN, 10.0], [0.0, 10.0]]);
    same(&broken, [-2.5, -2.5], 0.5, 40);
    assert!(!Row::of(&Region::new(rect(0.0, 0.0, 9.0, 9.0)), 3.0).contains(f64::NAN));
}
