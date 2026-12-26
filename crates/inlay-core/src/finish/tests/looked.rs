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
fn leave_nothing_over_what_is_allowed(place: usize, along: Along) {
    let (name, part) = irregular().swap_remove(place);
    let shapes: Vec<usize> = (0..part.len()).collect();
    let asked = asked(&part, &shapes, along);
    let Ok(_) = lay(&asked) else { return };
    let moves = moves(&asked, |_| false);
    let found = found(&asked, &moves, 2.0 * RIDGE + 0.005);
    assert!(found.is_empty() || name.contains("thrown"), "{name}: {found:?}");
    for place in found {
        let left = by_hand(place.at, &moves).min(2.0);
        assert!((left - place.left).abs() < 1e-9, "{name}: {place:?}, and it is {left}");
    }
}

/// A test a part and a way, so that they run side by side.
macro_rules! laid_right {
    ($($name:ident: $place:literal,)*) => {
        $(mod $name {
            use super::*;

            #[test]
            fn along_x_leaves_nothing_over_what_is_allowed() {
                leave_nothing_over_what_is_allowed($place, Along::X);
            }

            #[test]
            fn along_y_leaves_nothing_over_what_is_allowed() {
                leave_nothing_over_what_is_allowed($place, Along::Y);
            }
        })*

        #[test]
        fn every_irregular_part_has_its_test() {
            assert_eq!([$($place),*].len(), irregular().len());
        }
    };
}

laid_right! {
    a_drafted_pocket: 0,
    a_counterbore: 1,
    a_tumbled_counterbore: 2,
    a_slot_under_a_shelf: 3,
    a_tumbled_slot: 4,
    a_hill: 5,
    triangles_thrown_about: 6,
    others_thrown_about: 7,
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

/// Upright walls, with everything gone over: whichever way they are wound and
/// at whatever turn, right passes leave nothing on them; those kept off a wall
/// leave as much as they are off it there, and the ball's own corner at its foot
/// is asked for from no pass.
#[test]
fn walls_are_asked_where_the_tool_comes_beside_them() {
    use crate::geom::fixtures::rect;
    use crate::geom::Region;
    use crate::model::fixtures::{inside_out, plate_with_pocket};
    for (turn, wound) in [(0.0, false), (17.3, true), (45.0, false)] {
        let put = Put(turn, [2.0, -5.0]);
        let whole = put.part(&plate_with_pocket());
        let part = if wound { inside_out(&whole) } else { whole };
        let bound = [Region::new(rect(5.0, 4.0, 34.0, 26.0).into_iter().map(|[x, y]| put.at(x, y)).collect())];
        let asked = Asked { everything: Some(&bound), ..asked(&part, &[], Along::X) };
        let right = moves(&asked, |_| false);
        assert_eq!(found(&asked, &right, 2.0 * RIDGE + 0.005), [], "{turn}");
        // Away from the wall at 10 of the plate by 0.2, as the plate lies.
        let [ox, oy] = put.at(0.0, 0.0);
        let [ux, uy] = [put.at(1.0, 0.0)[0] - ox, put.at(1.0, 0.0)[1] - oy];
        let off = |p: P3| {
            let x = (p[0] - ox) * ux + (p[1] - oy) * uy;
            let by = if p[2] < 9.9 { (11.2 - x).max(0.0) } else { 0.0 };
            [p[0] + by * ux, p[1] + by * uy, p[2]]
        };
        let wrong: Vec<(P3, P3)> = right.iter().map(|&(a, b)| (off(a), off(b))).collect();
        let on_walls: Vec<Place> = found(&asked, &wrong, 2.0 * RIDGE + 0.005).into_iter().filter(|p| p.normal[2] == 0.0).collect();
        assert!(on_walls.len() > 100, "{turn}: {}", on_walls.len());
        for place in on_walls {
            let x = (place.at[0] - ox) * ux + (place.at[1] - oy) * uy;
            assert!((x - 10.0).abs() < 1e-6 && (place.normal[0] - ux).abs() < 1e-6 && place.left < 0.21, "{turn}: {place:?}");
        }
    }
}
