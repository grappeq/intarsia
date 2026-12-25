//! Whether a part's shape of a slant is still where the part has it, told
//! without the part's triangles.
//!
//! A shape is kept in the drawing where it was found, on the page of its
//! angle, and the part may be moved, turned or stood on another side after, or
//! the bar given another size. A hole drilled then at the shape's place would
//! be beside the part's own, or to another depth.
//!
//! **What a key has of it.** The key of a shape of a slant names the point the
//! shape is at, its outer ring's centre of area at its floor, in the axes of
//! the part's file turned as the part stands and as the bar is
//! ([`super::stood`]). After that stands what the placing is measured by
//! ([`said`]):
//!
//! `a30:area@13.00,7.00,3.50/up+z,0,0,4.5,-7.794`
//!
//! which side of the file is up, and after it the tilt of a tilted part
//! (`+z~30~20`) or the size of a part that is not as large as in its file
//! (`+z*1.2`), how far the part is turned in its place,
//! degrees, and where the lowest corner of its own box is in the same axes as
//! the point, mm. None of it changes as the part is moved or lifted, nor as the
//! bar is changed, so that a step keeps its shapes when they are written anew.
//!
//! **What follows from it** ([`is_there`]): the side up, the size, the tilt and the turn are the
//! part's or are not, exactly. The placing says where the corner is in the bar,
//! the bar and the angle where that is on the page and how high, and the point
//! is as far from it as the key says. So all of the place is pinned by any one
//! shape, whatever its kind: along, across and up.

use super::stood::on_page;
use super::Slant;
use crate::geom::Point;
use crate::pieces::PIECE;
use crate::project::{Feature, PlacedModel};
use crate::tilt::stands_as;

/// How far a shape may be from where its part has it, along each axis, mm. Of
/// it a key's hundredths are 0.005, and the thinning of its ring, which moves
/// the ring's centre, 0.002 ([`crate::features::THIN`]); a corner is said to a
/// thousandth.
const NEAR: f64 = 0.015;

/// How far two turns in its place, or two tilts, may differ and be one, degrees.
const SAME_TURN: f64 = 1e-6;

/// What stands before how a part stands, in a key.
const STANDS: &str = "/up";

/// How the part placed as `placed` stands, as a key has it, the lowest corner
/// of its own box at `corner` in the axes the key's point is in.
pub(super) fn said(placed: &PlacedModel, corner: [f64; 3]) -> String {
    // Never "-0".
    let [x, y, z] = corner.map(|v| super::said((v * 1000.0).round() / 1000.0 + 0.0));
    format!("{STANDS}{},{},{x},{y},{z}", crate::tilt::said(placed), placed.turn.rem_euclid(360.0))
}

/// `piece`, what a key says of how its part stood without the `/` before it,
/// once the part is `by` times as large and placed as `after`: its corner is
/// as much further from where the file's axes begin. As it is where it does
/// not say it as [`said`] does.
pub(crate) fn stands_scaled(piece: &str, by: f64, after: &PlacedModel) -> String {
    let read = piece.split_once(',').and_then(|(_, rest)| numbers::<4>(rest));
    read.map_or(piece.to_string(), |[turn, x, y, z]| {
        let stood = PlacedModel { turn, ..after.clone() };
        said(&stood, [x, y, z].map(|v| v * by))[1..].to_string()
    })
}

/// `key` as `features` gives it with `stands` after what it says of the
/// shape, and before the number that tells two of one key apart.
pub(super) fn with(key: &str, stands: &str) -> String {
    let end = [key.find('#'), key.find(PIECE)].into_iter().flatten().min().unwrap_or(key.len());
    format!("{}{stands}{}", &key[..end], &key[end..])
}

/// The numbers of a list, where there are `N` and each is one.
fn numbers<const N: usize>(text: &str) -> Option<[f64; N]> {
    let read: Option<Vec<f64>> = text.split(',').map(|n| n.parse().ok().filter(|v: &f64| v.is_finite())).collect();
    read?.try_into().ok()
}

/// The point a key says, and how it says the part stood: the side up, the turn
/// and the corner. None for a key that does not say them.
fn read(key: &str) -> Option<([f64; 3], &str, f64, [f64; 3])> {
    let (_, own) = key.split_once(super::shapes::BETWEEN)?;
    let (_, at) = own.split_once('@')?;
    let at = numbers(at.split(['/', '#']).next()?)?;
    let (_, stands) = own.split_once(STANDS)?;
    let (up, rest) = stands.split(['/', '#']).next()?.split_once(',')?;
    let [turn, x, y, z] = numbers(rest)?;
    Some((at, up, turn, [x, y, z]))
}

/// Whether a shape kept with the ring `outer` is where its part, placed as
/// `placed` says in the material as it first lay, has it with the bar turned to
/// `slant`: the bar `first` large as it first lay and `seen` as it is seen. No
/// for a key that does not say what tells it.
pub(super) fn is_there(outer: &[Point], feature: &Feature, placed: &PlacedModel, slant: Slant, first: [f64; 3], seen: [f64; 3]) -> bool {
    let (Some((at, up, turn, corner)), Some([x, y])) = (read(&feature.key), centre_of(outer)) else {
        return false;
    };
    let turned = (placed.turn - turn + 180.0).rem_euclid(360.0) - 180.0;
    if !stands_as(placed, up, SAME_TURN) || turned.abs() > SAME_TURN {
        return false;
    }
    // The corner the box is turned about, from the corner of the box round it
    // that the placing names.
    let (_, _, round) = placed.turning([0.0; 3], placed.size);
    let now = on_page(slant.rotation(), first, seen)([placed.at[0] - round[0], placed.at[1] - round[1], placed.lift]);
    // An edge along part of its rim is keyed by the band beside its stretch,
    // not by its ring: its height tells, and the part's outline its place.
    let ring = feature.edge.is_none_or(|edge| edge.along.is_none());
    let kept = [x, y, feature.floor];
    (0..3).filter(|k| ring || *k == 2).all(|k| (kept[k] - (now[k] + at[k] - corner[k])).abs() <= NEAR)
}

/// The centre of area of a ring, as a key's point is.
fn centre_of(ring: &[Point]) -> Option<Point> {
    // About one of its own points, so that a ring far from the page's corner
    // loses no places.
    let o = *ring.first()?;
    let (mut twice, mut cx, mut cy) = (0.0, 0.0, 0.0);
    for (k, p) in ring.iter().enumerate() {
        let q = ring[(k + 1) % ring.len()];
        let (a, b) = ([p[0] - o[0], p[1] - o[1]], [q[0] - o[0], q[1] - o[1]]);
        let cross = a[0] * b[1] - b[0] * a[1];
        twice += cross;
        cx += (a[0] + b[0]) * cross;
        cy += (a[1] + b[1]) * cross;
    }
    (twice.abs() > 1e-12).then(|| [o[0] + cx / (3.0 * twice), o[1] + cy / (3.0 * twice)])
}
