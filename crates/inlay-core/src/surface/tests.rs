use super::{gaps, joined};
use crate::lathe::faces::tests::shapes::{along, hexagon, hollowed, slotted, tapered_hexagon};
use crate::lathe::tests::shapes::{test_part, turned, Chance};
use crate::model::{fixtures::moved, Triangle};
use crate::project::{PlacedModel, Up};

/// A block of 30 by 12 by 12 with a ball of 5 cut out of its top, as the page's reader gives it
/// at a deflection of 0.1 and an angle of 0.5: nine numbers of four bytes a triangle. One of its
/// triangles, at the ball's pole, has two corners in one place.
fn as_read() -> Vec<Triangle> {
    let bytes = include_bytes!("../../tests/fixtures/ball-in-a-block.tris");
    let numbers: Vec<f64> = bytes.chunks_exact(4).map(|v| f64::from(f32::from_le_bytes(v.try_into().unwrap()))).collect();
    numbers.chunks_exact(9).map(|v| [[v[0], v[1], v[2]], [v[3], v[4], v[5]], [v[6], v[7], v[8]]]).collect()
}

fn sound() -> Vec<Vec<Triangle>> {
    vec![as_read(), tapered_hexagon().triangles, slotted().turned(33.3).triangles, hollowed(6.0, 4.0, 7.0, 40).triangles, turned(&test_part(), 36)]
}

fn along_of(t: &Triangle) -> (f64, f64) {
    (t[0][0].min(t[1][0]).min(t[2][0]), t[0][0].max(t[1][0]).max(t[2][0]))
}

#[test]
fn a_closed_part_has_no_gaps_and_each_side_is_joined_to_one_other() {
    for part in sound() {
        assert_eq!(gaps(&part), None);
        let joined = joined(&part).unwrap();
        for (side, other) in joined.iter().enumerate().filter(|(_, other)| **other != usize::MAX) {
            assert_eq!(joined[*other], side);
            let ends = |side: usize| {
                let mut ends = [part[side / 3][side % 3], part[side / 3][(side + 1) % 3]];
                ends.sort_by(|a, b| a.partial_cmp(b).unwrap());
                ends
            };
            assert!(side != *other && ends(side) == ends(*other));
        }
        // But for the triangle that has two corners in one place.
        let without = joined.iter().filter(|other| **other == usize::MAX).count();
        assert_eq!(without, 3 * part.iter().filter(|t| t[0] == t[1] || t[1] == t[2] || t[2] == t[0]).count());
    }
    assert_eq!(gaps(&[]), None);
}

/// Any one triangle missing, and a face of many of them.
#[test]
fn a_missing_patch_is_a_gap_where_it_was() {
    for part in sound() {
        for at in (0..part.len()).step_by(1 + part.len() / 60).filter(|at| part[*at][0] != part[*at][1] && part[*at][1] != part[*at][2]) {
            if part[at][2] == part[at][0] {
                continue;
            }
            let mut open = part.clone();
            let gone = open.remove(at);
            assert_eq!(gaps(&open), Some(along_of(&gone)));
        }
    }
    let part = tapered_hexagon();
    let mut open = part.triangles.clone();
    open.drain(part.faces[1][0].clone());
    assert_eq!(gaps(&open), Some((6.0, 30.0)));
    // An end, whose gap is at one place along the bar.
    let mut open = part.triangles.clone();
    open.drain(part.ends[1].clone());
    assert_eq!(gaps(&open), Some((30.0, 30.0)));
    // Two apart: from the one to the other.
    let mut open = part.triangles.clone();
    open.drain(part.ends[1].clone());
    open.remove(0);
    assert_eq!(gaps(&open), Some((0.0, 30.0)));
}

/// Triangles without area between two others: with two corners in one place, or in two that are
/// all but one, and with three in a row.
#[test]
fn triangles_without_area_open_no_gap() {
    let mut part = tapered_hexagon().triangles;
    let [a, b, c] = part[0];
    part.push([a, a, b]);
    part.insert(0, [c, b, c]);
    assert_eq!(gaps(&part), None);
    // The first side of a triangle is cut in two on its own side alone, and a triangle in a row
    // lies between.
    let at = part.iter().position(|t| *t == [a, b, c]).unwrap();
    let m = [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * 0.37);
    part.splice(at..=at, [[a, m, c], [m, b, c], [a, b, m]]);
    assert_eq!(gaps(&part), None);
    // With that one left out nothing says that the three sides are one.
    let mut without = part.clone();
    without.remove(at + 2);
    assert_eq!(gaps(&without), Some((a[0].min(b[0]), a[0].max(b[0]))));
    // A sliver with two corners a hair apart, and the one side it stands for in one triangle only.
    let mut part = tapered_hexagon().triangles;
    let hair = [a[0], a[1] + 1e-7, a[2]];
    part.push([a, hair, b]);
    assert_eq!(gaps(&part), None);
}

/// Every corner of every triangle off by itself, by what a number of a part's file is rounded
/// by and more.
#[test]
fn corners_that_differ_in_their_last_bits_are_one() {
    let mut chance = Chance(8);
    for part in sound() {
        for by in [1e-12, 1e-6, 1e-4] {
            let off: Vec<Triangle> = part.iter().map(|t| t.map(|p| p.map(|v| v + chance.between(-by, by)))).collect();
            assert_eq!(gaps(&off), None, "by {by}");
            let mut open = off.clone();
            let gone = open.remove(1);
            let (from, to) = gaps(&open).unwrap();
            let (low, high) = along_of(&gone);
            assert!((from - low).abs() <= 1e-3 && (to - high).abs() <= 1e-3);
        }
        // In numbers of four bytes far from the origin.
        let far: Vec<Triangle> = moved(&part, [312.7, -48.1, 95.3]).iter().map(|t| t.map(|p| p.map(|v| f64::from(v as f32)))).collect();
        assert_eq!(gaps(&far), None);
    }
}

/// However it is stood, tilted, turned and scaled.
#[test]
fn a_part_stays_closed_as_it_is_placed() {
    for part in sound() {
        for (up, tilt) in [(Up::PlusZ, None), (Up::MinusZ, None), (Up::PlusY, None), (Up::MinusX, None), (Up::PlusZ, Some([33.0, -71.5]))] {
            for (turn, scale) in [(0.0, 1.0), (180.0, 25.4), (37.25, 0.83)] {
                let file: Vec<Triangle> = part.iter().map(|t| t.map(|p| p.map(|v| v * scale))).collect();
                let place = PlacedModel { id: 1, fingerprint: "1".repeat(64), name: "a".into(), body: None, up, tilt, scale, turn, at: [12.0, 34.1], lift: 5.3, size: [1.0; 3] };
                assert_eq!(gaps(&place.place(&file)), None, "{up:?} {tilt:?} {turn} {scale}");
            }
        }
    }
}

/// Two bars that touch along one edge of each, which is had by four triangles; with one of them
/// open.
#[test]
fn two_bodies_that_touch_along_an_edge_are_closed() {
    let square = |low: f64, high: f64| (vec![[low, high], [high, high], [high, low], [low, low]], vec![1; 4]);
    let bar = |low: f64, high: f64| along(&[(0.0, square(low, high)), (9.0, square(low, high))]).triangles;
    let mut both = [bar(-3.0, 0.0), bar(0.0, 4.0)].concat();
    assert_eq!(gaps(&both), None);
    // One that has the edge itself.
    let on = both.iter().position(|t| t.iter().filter(|p| p[1] == 0.0 && p[2] == 0.0).count() == 2).unwrap();
    both.remove(on);
    assert_eq!(gaps(&both), Some((0.0, 9.0)));
    // Side by side, and one in the other.
    let apart = [bar(-3.0, 0.0), moved(&bar(0.0, 4.0), [2.0, 7.0, 0.0])].concat();
    assert_eq!(gaps(&apart), None);
    let section = hexagon(4.0, 0.5, 4);
    let inner = along(&[(1.0, section.clone()), (8.0, section)]).triangles;
    assert_eq!(gaps(&[bar(-9.0, 9.0), inner].concat()), None);
}
