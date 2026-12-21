//! The picture of the stock seen from an edge (`between::edge_maps`): the
//! material left it shows read through the one rule the words are, a cut
//! into the part shown as the check says it.

use super::*;
use crate::against::{thinned, Window, THIN_ON_PART};
use crate::between::edge_maps::{least_said_on_edge, thinned_on_edge};
use crate::sim::HeightMap;

/// A plate 10 by 10, 2 thick, at 5, 5 in a stock 20 by 20, 6 thick, on cells
/// of 0.5, larger than the smallest difference said (0.05); the stock above
/// it 0.25 between x 5 and 10, a cell or less; 1 between 10 and 12, more;
/// and cut 0.25 into it between 12 and 15.
fn stock_over_a_plate() -> (HeightMap, ModelMap) {
    let cell = 0.5;
    let grid = Grid { cell, nx: 40, ny: 40, start: [0.0; 2] };
    let map = ModelMap::new(&plate(10.0, 10.0, 2.0), &placed(1, [5.0, 5.0], [10.0, 10.0, 2.0]), grid, T).unwrap();
    let mut stock = HeightMap::on(cell, 40, 40);
    let top = -(T as f32 - 2.0);
    for j in 0..40 {
        for i in 0..40 {
            let x = (i as f64 + 0.5) * cell;
            stock.z[j * 40 + i] = match x {
                x if x > 5.0 && x < 10.0 => top + 0.25,
                x if x > 10.0 && x < 12.0 => top + 1.0,
                x if x > 12.0 && x < 15.0 => top - 0.25,
                _ => 0.0,
            };
        }
    }
    (stock, map)
}

/// The block of cell `i`, `j` at stride 1.
fn at(i: usize, j: usize) -> usize {
    j * 40 + i
}

/// Seen from an edge, material left a cell or less is not shown, more is,
/// and a cut into the part less than a cell is: the picture holds what the
/// words say. With the one rule given no material at all, none is shown and
/// the cut still is. Made again over a region from the picture before, the
/// same. With a face up, every difference is shown, as before.
#[test]
fn the_picture_from_an_edge_shows_what_the_words_say() {
    let (stock, map) = stock_over_a_plate();
    let parts = [&map];
    let smallest = 0.05;
    let least = least_said_on_edge(smallest, stock.cell);
    assert!(least > stock.cell && least < stock.cell + 1e-3, "{least}");
    let (thin, bright, cut) = (at(14, 20), at(21, 20), at(26, 20));
    let (plain, plain_kinds) = thinned(&stock, &parts, &[], &[], smallest, 1);
    assert!((plain[thin] - 0.25).abs() < 1e-4 && (plain[bright] - 1.0).abs() < 1e-4 && (plain[cut] + 0.25).abs() < 1e-4, "{} {} {}", plain[thin], plain[bright], plain[cut]);
    let (edge, kinds) = thinned_on_edge(&stock, &parts, &[], &[], smallest, least, 1, None);
    assert!(edge[thin].is_nan(), "{}", edge[thin]);
    assert_eq!((edge[bright].to_bits(), edge[cut].to_bits()), (plain[bright].to_bits(), plain[cut].to_bits()));
    assert_eq!(kinds[thin] & THIN_ON_PART, THIN_ON_PART);
    assert_eq!((kinds[bright], kinds[cut]), (plain_kinds[bright], plain_kinds[cut]));
    // Made again over the whole from the picture before: the same.
    let whole = Window { x0: 0, y0: 0, w: 40, h: 40 };
    let again = thinned_on_edge(&stock, &parts, &[], &[], smallest, least, 1, Some(((&edge[..], &kinds[..]), whole)));
    let bits = |v: &[f32]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
    assert_eq!((bits(&again.0), &again.1), (bits(&edge), &kinds));
    // None of it at all from the one rule.
    let (none, _) = thinned_on_edge(&stock, &parts, &[], &[], smallest, f64::INFINITY, 1, None);
    assert!(none.iter().all(|v| !(*v > 0.0)), "material shown");
    assert_eq!(none[cut].to_bits(), plain[cut].to_bits());
    // Thinned by blocks of 2: no block shows material of a cell or less.
    let (blocks, _) = thinned_on_edge(&stock, &parts, &[], &[], smallest, least, 2, None);
    assert!(blocks.iter().all(|v| !(*v > 0.0) || f64::from(*v) >= least - 1e-4), "{:?}", blocks.iter().find(|v| **v > 0.0 && f64::from(**v) < least));
}
