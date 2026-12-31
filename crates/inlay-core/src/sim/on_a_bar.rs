//! What a cut frees of a bar on the 4th axis. A board is held by its edge, so the piece
//! with the most of that is the board ([`Pieces::board`]). A bar is held at its ends,
//! however short the piece there is:
//!
//! - **What reaches the first chuck** is held by it, and so is what reaches a second one at
//!   the far end, whatever cut the bar through between them.
//! - **What reaches a tailstock alone** is held between that and the chuck once a parting
//!   off by the chuck cut it off there, right through. After any other cut through it is
//!   loose. Which of the two it is no picture of the bar tells: it is handed from step to
//!   step ([`FreedOfBar::on_the_tailstock`]).
//! - **What reaches none of them** is loose. A free far end holds nothing.
//! - **What reaches a second chuck alone** is held and not driven: the step that cut it off
//!   from the first one is told so ([`not_driven`]).
//!
//! Along the bar the map begins at the first jaws' tips and ends at what holds the far end
//! ([`crate::axis::Tips`]). Whether material stands at a place is the caller's to say: a
//! bar as thin there as counts for cut through is to be given as none
//! ([`standing_as_it_lies`]).

use super::{HeightMap, OfParts, Piece, Pieces};
use crate::axis::FarEnd;
use crate::build::THROUGH;

/// How the bar is held as a step cuts it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Holds {
    pub(crate) far: FarEnd,
    /// Whether what a cut before it left at the tailstock alone is held there.
    pub(crate) on_the_tailstock: bool,
    /// The step is a parting off by the chuck, right through.
    pub(crate) parts_off: bool,
}

impl Holds {
    /// Where no parting off by the chuck cut the bar, or is to.
    pub(crate) fn by(far: FarEnd) -> Holds {
        Holds { far, on_the_tailstock: false, parts_off: false }
    }
}

/// What a cut frees of a bar.
#[derive(Debug, Clone, Default)]
pub(crate) struct FreedOfBar {
    /// The pieces it freed, the largest first, with no slivers. One that was loose before is
    /// not among them.
    pub(crate) freed: Vec<Piece>,
    /// The pieces it cut off from the first chuck that a second one alone holds, along the bar,
    /// with no slivers. One that was cut off before is not among them.
    pub(crate) not_driven: Vec<Piece>,
    /// All pieces after it, by which one is known by its cells; None where it did neither.
    pub(crate) found: Option<Pieces>,
    /// Whether what then is at the tailstock alone is held there.
    pub(crate) on_the_tailstock: bool,
}

/// Of each piece on a grid `nx` cells wide, whether it reaches the first column and the last.
fn ends(pieces: &Pieces, nx: usize) -> Vec<[bool; 2]> {
    let mut ends = vec![[false; 2]; pieces.pieces.len()];
    for row in pieces.of.chunks(nx.max(1)) {
        for (end, label) in [row.first(), row.last()].into_iter().enumerate() {
            if let Some(&label) = label.filter(|label| **label != 0) {
                ends[label as usize - 1][end] = true;
            }
        }
    }
    ends
}

/// Where a bar seen from above stands as it lies, `bottom` mm thick and down to `under` where
/// that is known, cell by cell: none where it is less than [`THROUGH`] across, by how high and
/// how wide it stands at each place along it.
pub(crate) fn standing_as_it_lies(map: &HeightMap, under: Option<&[f32]>, bottom: f64) -> Vec<bool> {
    let mut stands = map.material(bottom);
    let across = |column: usize| {
        let (mut high, mut rows) = ([f64::INFINITY, f64::NEG_INFINITY], [usize::MAX, 0]);
        for row in (0..map.ny).filter(|row| stands[row * map.nx + column]) {
            let at = row * map.nx + column;
            let low = under.map_or(-bottom, |under| f64::from(under[at]));
            high = [high[0].min(low), high[1].max(f64::from(map.z[at]))];
            rows = [rows[0].min(row), row + 1];
        }
        let wide = rows[1].saturating_sub(rows[0]) as f64 * map.cell;
        (high[1] - high[0]).max(0.0).min(wide)
    };
    let thin: Vec<bool> = (0..map.nx).map(|column| across(column) < THROUGH).collect();
    take_out(&mut stands, &thin);
    stands
}

/// Takes the places along the bar that are `thin` out of where it `stands`.
pub(crate) fn take_out(stands: &mut [bool], thin: &[bool]) {
    for row in stands.chunks_mut(thin.len().max(1)) {
        row.iter_mut().zip(thin).filter(|(_, thin)| **thin).for_each(|(stands, _)| *stands = false);
    }
}

/// What is said of a piece that a second chuck alone holds, with the parts `of` it that are
/// in it.
pub(crate) fn not_driven(piece: &Piece, of: &OfParts) -> String {
    let whole = of.whole.iter().map(|name| format!("\"{name}\""));
    let names: Vec<String> = whole.chain(of.pieces_of.iter().map(|name| format!("a piece of \"{name}\""))).collect();
    let parts = match names.split_last() {
        None => String::new(),
        Some((one, [])) => format!(", with {one} in it"),
        Some((last, others)) => format!(", with {} and {last} in it", others.join(", ")),
    };
    let from = (piece.bounds[0] * 10.0).round() / 10.0 + 0.0;
    format!("The bar is cut through: the second chuck alone holds the piece from {from} mm from the jaws' tips on{parts}, and nothing drives that piece.")
}

/// What a cut frees of a bar that `holds`: material stands as `after` says, and before it
/// stood as `before` says, on a grid `nx` cells wide along the bar with `cell` mm cells, the
/// first at `start`. `before` is asked only where a piece is not in the first chuck.
pub(crate) fn freed_of_bar(before: impl FnOnce() -> Vec<bool>, after: &[bool], nx: usize, cell: f64, start: [f64; 2], holds: Holds) -> FreedOfBar {
    let now = Pieces::find_on(after, nx, cell, start);
    let now_ends = ends(&now, nx);
    let by_a_chuck = |[first, far]: [bool; 2]| first || (far && holds.far == FarEnd::Chuck);
    let apart: Vec<usize> = (0..now.pieces.len()).filter(|&k| now.pieces[k].wide && !by_a_chuck(now_ends[k])).collect();
    let in_the_second: Vec<usize> = (0..now.pieces.len()).filter(|&k| now.pieces[k].wide && !now_ends[k][0] && by_a_chuck(now_ends[k])).collect();
    if apart.is_empty() && in_the_second.is_empty() {
        return FreedOfBar::default();
    }
    let was = Pieces::find_on(&before(), nx, cell, start);
    let was_ends = ends(&was, nx);
    // The piece each was of: a cut only takes away, so any of its cells tells.
    let mut from: Vec<Option<usize>> = vec![None; now.pieces.len()];
    for (now, was) in now.of.iter().zip(&was.of).filter(|(now, was)| **now != 0 && **was != 0) {
        from[*now as usize - 1].get_or_insert(*was as usize - 1);
    }
    let at_the_tailstock = |[_, far]: [bool; 2]| far && holds.far == FarEnd::Tailstock;
    let was_held = |k: usize| from[k].is_none_or(|was| by_a_chuck(was_ends[was]) || (holds.on_the_tailstock && at_the_tailstock(was_ends[was])));
    // Held between the tailstock and the chuck before, and still in one piece.
    let as_it_was = |k: usize| from[k].is_some_and(|was| {
        let of_it = (0..now.pieces.len()).filter(|&other| now.pieces[other].wide && from[other] == Some(was));
        !by_a_chuck(was_ends[was]) && of_it.count() == 1
    });
    let still_held = |k: usize| at_the_tailstock(now_ends[k]) && was_held(k) && (holds.parts_off || as_it_was(k));
    let on_the_tailstock = apart.iter().any(|&k| still_held(k));
    let mut freed: Vec<Piece> = apart.iter().filter(|&&k| was_held(k) && !still_held(k)).map(|&k| now.pieces[k].clone()).collect();
    freed.sort_by(|a, b| b.cells.cmp(&a.cells).then(a.first.cmp(&b.first)));
    let cut_off = in_the_second.iter().filter(|&&k| from[k].is_none_or(|was| was_ends[was][0]));
    let mut not_driven: Vec<Piece> = cut_off.map(|&k| now.pieces[k].clone()).collect();
    not_driven.sort_by(|a, b| a.bounds[0].total_cmp(&b.bounds[0]).then(a.first.cmp(&b.first)));
    let found = (!(freed.is_empty() && not_driven.is_empty())).then_some(now);
    FreedOfBar { freed, not_driven, found, on_the_tailstock }
}

#[cfg(test)]
mod tests;
