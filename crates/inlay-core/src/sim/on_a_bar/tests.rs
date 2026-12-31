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
    assert_eq!(came.found.is_some(), !(came.freed.is_empty() && came.not_driven.is_empty()));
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

/// What a second chuck alone holds is told of by the cut that took it off the first one, once.
#[test]
fn what_a_second_chuck_alone_holds_is_said_once() {
    let said = |before: &[&str], after: &[&str], far: FarEnd| {
        let ((was, nx), (now, _)) = (cells(before), cells(after));
        let came = freed_of_bar(|| was, &now, nx, 1.0, [0.0; 2], Holds::by(far));
        assert_eq!(came.found.is_some(), !(came.freed.is_empty() && came.not_driven.is_empty()));
        let along = |pieces: &[Piece]| pieces.iter().map(|piece| [piece.bounds[0], piece.bounds[2]]).collect::<Vec<_>>();
        (along(&came.not_driven), along(&came.freed))
    };
    assert_eq!(said(&WHOLE, &SHORT, FarEnd::Chuck), (vec![[4.0, 14.0]], vec![]));
    assert_eq!(said(&WHOLE, &THREE, FarEnd::Chuck), (vec![[11.0, 14.0]], vec![[4.0, 9.0]]));
    // Cut off before, and then in two: only what lies between is new.
    assert_eq!(said(&SHORT, &SHORT, FarEnd::Chuck), (vec![], vec![]));
    assert_eq!(said(&SHORT, &THREE, FarEnd::Chuck), (vec![], vec![[4.0, 9.0]]));
    for far in [FarEnd::Nothing, FarEnd::Tailstock] {
        assert_eq!(said(&WHOLE, &SHORT, far).0, Vec::<[f64; 2]>::new(), "{far:?}");
    }
}

#[test]
fn the_words_name_the_parts_in_it() {
    let (now, nx) = cells(&SHORT);
    let piece = Pieces::find_on(&now, nx, 1.04, [0.0; 2]).pieces.into_iter().max_by_key(|piece| piece.cells).unwrap();
    let line = |whole: &[&'static str], pieces_of: &[&'static str]| not_driven(&piece, &OfParts { whole: whole.to_vec(), pieces_of: pieces_of.to_vec() });
    let said = |parts: &str| format!("The bar is cut through: the second chuck alone holds the piece from 4.2 mm from the jaws' tips on{parts}, and nothing drives that piece.");
    assert_eq!(line(&[], &[]), said(""));
    assert_eq!(line(&["a"], &[]), said(", with \"a\" in it"));
    assert_eq!(line(&["a", "b"], &["c"]), said(", with \"a\", \"b\" and a piece of \"c\" in it"));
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
