//! What moves leave on the faces they were to go over, against passes laid
//! right, passes left out and places reckoned by hand.

use super::parts::{drawn_out, irregular, less, nearest, size, Put};
use crate::finish::looked::{looked, Place};
use crate::finish::passes::{lay, Along, Asked, Way, TOLERANCE};
use crate::model::Triangle;
use crate::toolpath::P3;

const RIDGE: f64 = 0.02;

fn asked<'a>(part: &'a [Triangle], shapes: &'a [usize], along: Along) -> Asked<'a> {
    Asked { part, shapes, everything: None, along, ridge: RIDGE, radius: 1.0, lowest: -50.0, keep_out: &[], tolerance: TOLERANCE, zero: [0.0; 3] }
}

/// The moves of the passes laid for it, without those of the passes `skip`
/// says.
fn moves(asked: &Asked, skip: impl Fn(usize) -> bool) -> Vec<(P3, P3)> {
    let laid = lay(asked).unwrap();
    let mut moves = Vec::new();
    for (i, pass) in laid.passes.iter().enumerate().filter(|(i, _)| !skip(*i)) {
        if let Way::On(way) = &pass.way {
            if !skip(i.wrapping_sub(1)) {
                moves.extend(way.windows(2).map(|w| (w[0], w[1])));
            }
        }
        moves.extend(pass.points.windows(2).map(|w| (w[0], w[1])));
    }
    moves
}

fn found(asked: &Asked, moves: &[(P3, P3)], allowed: f64) -> Vec<Place> {
    let mut all = Vec::new();
    looked(asked, moves, allowed, |place| all.push(place));
    all
}

/// How far a place is from the ball's middle along all the moves, less its
/// radius: what is left there, with no short way of finding it.
fn by_hand(p: P3, moves: &[(P3, P3)]) -> f64 {
    let far = |(a, b): &(P3, P3)| {
        let (e, w) = (less(*b, *a), less([p[0], p[1], p[2] - 1.0], *a));
        let dot = |a: P3, b: P3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let t = if dot(e, e) > 0.0 { (dot(e, w) / dot(e, e)).clamp(0.0, 1.0) } else { 0.0 };
        size([0, 1, 2].map(|i| w[i] - t * e[i]))
    };
    moves.iter().map(far).fold(f64::INFINITY, f64::min) - 1.0
}

/// Passes laid right leave nothing worth telling on parts of every kind, along
/// X and Y, at odd turns. Triangles thrown about have slits that no pass comes
/// into: what is told there is left there.
#[test]
fn passes_laid_right_leave_nothing_over_what_is_allowed() {
    for (name, part) in irregular() {
        let shapes: Vec<usize> = (0..part.len()).collect();
        for along in [Along::X, Along::Y] {
            let asked = asked(&part, &shapes, along);
            let Ok(_) = lay(&asked) else { continue };
            let moves = moves(&asked, |_| false);
            let found = found(&asked, &moves, 2.0 * RIDGE + 0.005);
            assert!(found.is_empty() || name.contains("thrown"), "{name} along {along:?}: {found:?}");
            for place in found {
                let left = by_hand(place.at, &moves).min(2.0);
                assert!((left - place.left).abs() < 1e-9, "{name} along {along:?}: {place:?}, and it is {left}");
            }
        }
    }
}

/// With no moves at all every face is told whole, by its size seen from above,
/// steep as well as gentle, and each place lies on it.
#[test]
fn faces_nothing_went_over_are_told_whole() {
    for degrees in [10.0_f64, 40.0, 70.0] {
        let wide = 5.0 / degrees.to_radians().tan();
        let part = Put(23.0, [4.0, -1.0]).part(&drawn_out(&[[0.0, 0.0], [wide, 5.0]], 6.0));
        let shapes = [0, 1];
        let asked = asked(&part, &shapes, Along::X);
        let found = found(&asked, &[], 2.0 * RIDGE);
        let area: f64 = found.iter().map(|p| p.area).sum();
        assert!((area / (wide * 12.0) - 1.0).abs() < 0.05, "{degrees}: {area} of {}", wide * 12.0);
        for place in &found {
            assert!(nearest(place.at, &part) < 1e-9 && (place.normal[2] - degrees.to_radians().cos()).abs() < 1e-9 && place.left >= 2.0, "{place:?}");
        }
    }
}

/// One pass left out of a slope leaves the ridge of two passes: worked out
/// from how far apart the passes on either side of it are. Its very top is an
/// eighth of a pass from a place looked at, at most, which shows a quarter of it
/// less.
#[test]
fn a_pass_left_out_leaves_the_ridge_of_two() {
    let part = Put(0.0, [0.0, 0.0]).part(&drawn_out(&[[0.0, 0.0], [12.0, 4.0]], 8.0));
    let shapes = [0, 1];
    let asked = asked(&part, &shapes, Along::X);
    let laid = lay(&asked).unwrap();
    let middle = laid.passes.len() / 2;
    let y = |i: usize| laid.passes[i].points[0][1];
    let apart = (y(middle + 1) - y(middle - 1)).abs();
    let ridge = 1.0 - (1.0 - apart * apart / 4.0).sqrt();
    let found = found(&asked, &moves(&asked, |i| i == middle), 2.0 * RIDGE + 0.005);
    let most = found.iter().map(|p| p.left).fold(0.0, f64::max);
    assert!(ridge > 0.05 && most < ridge + 0.002 && most > 0.7 * ridge, "{most}, and it is {ridge}");
    assert!(found.iter().all(|p| (p.at[1] - y(middle)).abs() < apart / 2.0));
}
