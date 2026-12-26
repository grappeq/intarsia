//! A snapshot of the stock after a turn, for the 3D view: what is left
//! between the sides in its difference from the parts, and the difference of
//! the face underneath beside it.

use std::borrow::Cow;
use std::rc::Rc;

use super::stands::Stands;
use super::{asked_as, web, Below, Sides, THIN_BETWEEN};
use crate::against::{ModelMap, THIN_ON_PART};
use crate::asked::Asked;
use crate::sim::{HeightMap, THROUGH};
use crate::timeline::{Snapshot, Workpiece};
use crate::views::opposite;

/// What a snapshot after a turn holds beside the difference from the parts
/// as the side up sees them, which it has already: the places left between
/// the sides that are a part's, as material left, their thickness, with
/// [`THIN_BETWEEN`]; and the difference of the face underneath ([`Below`]),
/// with them too. `stock` is the stock after the step, of stretch `now`,
/// `asked` the floors the steps asked of the parts.
/// In a list laid from the axis the difference of the face underneath alone.
/// Nothing before a turn, nor with an edge up or at a slant: the part is not
/// seen from underneath there ([`super::Kept`]), and nothing is left between.
pub(crate) fn shot(snapshot: &mut Snapshot, stock: &Workpiece, sides: &Sides, now: usize, asked: &Asked, smallest: f64, stride: usize) {
    let Some((under, t)) = stock.underside() else {
        return;
    };
    // A round bar has its underside before any turn.
    if now == 0 || sides.slant(now).is_some() || crate::turn::unbuilt::on_edge(sides.lie(now)) {
        return;
    }
    let list = &sides.lists[now];
    let (map, stride) = (&stock.map, stride.max(1));
    // The stock as the face underneath sees it, in the frame of the side up.
    let z = map.z.iter().zip(under).map(|(&z, &u)| if z - u <= THROUGH as f32 { -t } else { -t - u }).collect();
    let from_below = HeightMap { z, cell: map.cell, nx: map.nx, ny: map.ny, start: map.start };
    // Who cut a part from underneath; where nothing did, a cut through from above.
    let mut by = stock.cut_by_underneath();
    for (below, up) in by.iter_mut().zip(&stock.cut_by) {
        if *below == 0 {
            *below = *up;
        }
    }
    let lie = sides.lie(now);
    let face = opposite(lie.up());
    let floors: Vec<Cow<[f32]>> = list.iter().map(|(id, _, _)| asked_as(lie, face, asked.of_face(*id, face), sides.kept.grid, sides.kept.size)).collect();
    let floors: Vec<&[f32]> = floors.iter().map(|f| f.as_ref()).collect();
    let parts: Vec<&ModelMap> = sides.kept.below[now].iter().map(|part| &**part).collect();
    debug_assert!(parts.iter().all(|part| part.grid().fits(&from_below)), "a part not on the grid of the side up");
    let (mut worst, mut kinds) = sides.thinned(now, &from_below, &parts, &by, &floors, smallest, stride, None);
    if sides.laid_from_the_axis() {
        // What is left between the sides is not said: the difference alone.
        snapshot.below = Some(Rc::new(Below { against: worst, kinds }));
        return;
    }
    let ups: Vec<&ModelMap> = list.iter().map(|(_, _, part)| *part).collect();
    let dx = map.nx.div_ceil(stride);
    let Some(stands) = Stands::of(stock) else {
        return;
    };
    for place in web::places(stock, &stands, &ups, &[]) {
        for (&at, left) in place.cells.iter().zip(&place.left) {
            let block = (at / map.nx / stride) * dx + (at % map.nx) / stride;
            let left = left.thick();
            between(&mut snapshot.against, &mut snapshot.against_kinds, block, left);
            between(&mut worst, &mut kinds, block, left);
        }
    }
    snapshot.below = Some(Rc::new(Below { against: worst, kinds }));
}

/// Material `left` between the sides at a cell of `block`, into a thinned
/// difference: it is the block's where nothing else is said there, or where
/// what is said is less material left. A cut into a part stays worse.
fn between(worst: &mut [f32], kinds: &mut [u8], block: usize, left: f32) {
    let (Some(w), Some(k)) = (worst.get_mut(block), kinds.get_mut(block)) else {
        return;
    };
    if w.is_nan() || (*w >= 0.0 && left > *w) {
        *w = left;
        *k = (*k & THIN_ON_PART) | THIN_BETWEEN;
    }
}
