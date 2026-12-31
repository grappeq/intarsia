//! Bars as rows of cells: `#` material, `.` none.

use super::*;

/// The cells of `rows`, and how many are in a row.
fn cells(rows: &[&str]) -> (Vec<bool>, usize) {
    (rows.iter().flat_map(|row| row.chars().map(|c| c == '#')).collect(), rows[0].len())
}

/// From where to where along the bar each piece freed is, and what is told of the tailstock.
fn freed(before: &[&str], after: &[&str], holds: Holds) -> (Vec<[f64; 2]>, bool) {
    let ((was, nx), (now, _)) = (cells(before), cells(after));
    let came = freed_of_bar(|| was, &now, nx, 1.0, [0.0; 2], holds);
    assert_eq!(came.found.is_some(), !came.freed.is_empty());
    (came.freed.iter().map(|piece| [piece.bounds[0], piece.bounds[2]]).collect(), came.on_the_tailstock)
}

const WHOLE: [&str; 3] = ["##############"; 3];
/// The piece by the chuck is the shortest.
const SHORT: [&str; 3] = ["##..##########"; 3];
const THREE: [&str; 3] = ["##..#####..###"; 3];

#[test]
fn the_piece_in_the_chuck_is_held_however_short() {
    for far in [FarEnd::Nothing, FarEnd::Tailstock] {
        assert_eq!(freed(&WHOLE, &SHORT, Holds::by(far)), (vec![[4.0, 14.0]], false), "{far:?}");
    }
    assert_eq!(freed(&WHOLE, &SHORT, Holds::by(FarEnd::Chuck)), (vec![], false));
    // Nothing is left at the chuck: what there is, is loose.
    assert_eq!(freed(&WHOLE, &["..############"; 3], Holds::by(FarEnd::Nothing)), (vec![[2.0, 14.0]], false));
}

#[test]
fn a_piece_that_nothing_holds_is_loose() {
    assert_eq!(freed(&WHOLE, &THREE, Holds::by(FarEnd::Chuck)), (vec![[4.0, 9.0]], false));
    assert_eq!(freed(&WHOLE, &THREE, Holds::by(FarEnd::Tailstock)), (vec![[4.0, 9.0], [11.0, 14.0]], false));
    let parted = Holds { parts_off: true, ..Holds::by(FarEnd::Tailstock) };
    assert_eq!(freed(&WHOLE, &THREE, parted), (vec![[4.0, 9.0]], true));
}

/// Held there by a parting off by the chuck, and no more once it is cut in two.
#[test]
fn what_reaches_a_tailstock_alone_is_handed_on() {
    let tailstock = Holds::by(FarEnd::Tailstock);
    assert_eq!(freed(&WHOLE, &SHORT, Holds { parts_off: true, ..tailstock }), (vec![], true));
    let held = Holds { on_the_tailstock: true, ..tailstock };
    // Cut into, and not through.
    let cut_into = ["##..##..######", "##..##########", "##..##########"];
    assert_eq!(freed(&SHORT, &cut_into, held), (vec![], true));
    assert_eq!(freed(&SHORT, &THREE, held), (vec![[4.0, 9.0], [11.0, 14.0]], false));
    // Loose before, it is not freed again, by a parting off neither.
    assert_eq!(freed(&SHORT, &THREE, tailstock), (vec![], false));
    assert_eq!(freed(&SHORT, &cut_into, Holds { parts_off: true, ..tailstock }), (vec![], false));
    // A free end holds nothing, parted off or not.
    assert_eq!(freed(&WHOLE, &SHORT, Holds { parts_off: true, ..Holds::by(FarEnd::Nothing) }), (vec![[4.0, 14.0]], false));
}

/// Cut along its length both halves are in the chuck; a window's slug is in none, and a
/// sliver is not said.
#[test]
fn pieces_beside_one_another() {
    let along = ["##############", "##############", "..............", "##############", "##############"];
    assert_eq!(freed(&["##############"; 5], &along, Holds::by(FarEnd::Nothing)), (vec![], false));
    let window = ["##############", "###........###", "###.######.###", "###.######.###", "###........###", "##############"];
    assert_eq!(freed(&["##############"; 6], &window, Holds::by(FarEnd::Tailstock)), (vec![[4.0, 10.0]], false));
    assert_eq!(freed(&WHOLE, &["########..#..."; 3], Holds::by(FarEnd::Nothing)), (vec![], false));
}
