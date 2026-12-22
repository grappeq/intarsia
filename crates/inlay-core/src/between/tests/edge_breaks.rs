//! What stands beside a break into a cut from an edge, on stocks cut hole by
//! hole ([`crate::views::tests::stood`]): all of it is said, under a roof that
//! slopes, gently or steeply, or slopes and then goes level, and whichever
//! face is up at the end.

use super::*;
use crate::between::stands::{EndAt, Stands};
use crate::between::web::{self, Place};
use crate::turn::shapes::lie_of;
use crate::turn::{Face, Lie};
use crate::views::tests::stood::{Stood, CELL, SIZES};

/// Slots into the front edge 10 deep, the middle of each along its places,
/// `down` from the face the slot from a face is then cut from: that one 4 in
/// from the edge along `x`, `deep`, from above or from underneath. The
/// material is left lying with that face up.
fn cut(size: [f64; 3], slots: &[&[[f64; 2]]], x: [f64; 2], deep: f64, under: bool) -> Stood {
    let mut s = Stood::new(size);
    s.turn(lie_of(Face::Front).unwrap());
    for slot in slots {
        s.cut(&slot.iter().map(|&[x, down]| ([x, if under { size[2] - down } else { down }], 10.0)).collect::<Vec<_>>());
    }
    s.turn(lying(under));
    s.cut(&[([x[0], 4.0], deep), ([x[1], 4.0], deep)]);
    s
}

/// The face first up up, or the one underneath.
fn lying(under: bool) -> Lie {
    if under { Lie::FIRST.turned(crate::turn::Turn::over(Axis::Y)) } else { Lie::FIRST }
}

/// The places left of a part behind the slots.
fn places(s: &Stood) -> Vec<Place> {
    let (map, size) = (&s.stock.map, s.size);
    let grid = Grid { cell: map.cell, nx: map.nx, ny: map.ny, start: map.start };
    // The same all along the slots, so that it is beside them either way up.
    let part = ModelMap::new(&plate(size[0], 10.0, size[2]), &placed(1, [0.0, 5.8], [size[0], 10.0, size[2]]), grid, size[2]).unwrap();
    web::places(&s.stock, &Stands::of(&s.stock).unwrap(), &[&part], &[])
}

fn least(places: &[Place]) -> f32 {
    places.iter().flat_map(|p| &p.left).map(|s| s.thick()).fold(f32::INFINITY, f32::min)
}

/// Every cell where material is left between two cuts, where the material
/// first had it, with how much: no rule may leave one out.
fn all_that_stands(s: &Stood) -> Vec<(i64, i64, i64)> {
    let stands = Stands::of(&s.stock).unwrap();
    let t = s.size[2] as f32;
    let cells = (0..stands.nx * stands.ny).filter(|&c| s.first(c)[1] < 5.8);
    sorted(s, cells.filter_map(|c| web::left_at(&stands, c, t).map(|left| (c, left.thick()))))
}

fn said(s: &Stood, places: &[Place]) -> Vec<(i64, i64, i64)> {
    sorted(s, places.iter().flat_map(|p| p.cells.iter().zip(&p.left).map(|(&c, left)| (c, left.thick()))))
}

fn sorted(s: &Stood, cells: impl Iterator<Item = (usize, f32)>) -> Vec<(i64, i64, i64)> {
    let near = |v: f64| (v * 100.0).round() as i64;
    let mut out: Vec<_> = cells
        .map(|(c, thick)| {
            let [x, y] = s.first(c);
            (near(x), near(y), near(f64::from(thick)))
        })
        .collect();
    out.sort_unstable();
    out
}

#[test]
fn what_stands_under_a_gentle_roof_and_a_steep_one_is_said_beside_the_break() {
    for size in SIZES {
        for under in [false, true] {
            let why = format!("{size:?} {under}");
            // Down 3 over 24, a cube every eight columns: whole, it is left
            // between all along; broken into at its shallow end, past there.
            let gentle: &[&[[f64; 2]]] = &[&[[14.0, 5.0], [38.0, 8.0]]];
            let whole = places(&cut(size, gentle, [18.0, 34.0], 2.5, under));
            assert!(whole.len() == 1 && !whole[0].broken_into_beside && least(&whole) > 0.9, "{why}: {}", least(&whole));
            let s = cut(size, gentle, [18.0, 34.0], 4.5, under);
            let broken = places(&s);
            assert!(broken.len() == 1 && broken[0].broken_into_beside, "{why}: {}", broken.len());
            assert!(said(&s, &broken).iter().any(|&(x, _, thick)| x > 3300 && thick > 80), "{why}");
            assert_eq!(said(&s, &broken), all_that_stands(&s), "{why}");
            // Down 5 over 2.5, two cubes a column.
            let steep = places(&cut(size, &[&[[20.0, 3.5], [22.5, 8.5]]], [18.0, 26.0], 3.0, under));
            assert!(!steep.is_empty() && steep.iter().all(|p| p.broken_into_beside), "{why}");
            assert!(steep.iter().flat_map(|p| &p.left).all(|s| (s.over == EndAt::Exact) != (s.beneath == EndAt::Exact)), "{why}");
            assert!(f64::from(least(&steep)) > CELL / 2.0, "{why}: {}", least(&steep));
        }
    }
}

/// A roof that falls a cube in eight columns to 30 and is level from there:
/// broken into at its shallow end, the 1.5 over the level end is said.
#[test]
fn what_stands_over_the_level_end_of_a_sloped_roof_is_said_beside_the_break() {
    for size in SIZES {
        for under in [false, true] {
            let why = format!("{size:?} {under}");
            let s = cut(size, &[&[[14.0, 4.0], [30.0, 6.0], [46.0, 6.0]]], [18.0, 44.0], 3.0, under);
            let found = places(&s);
            assert!(found.len() == 1 && found[0].broken_into_beside, "{why}: {}", found.len());
            assert_eq!(said(&s, &found), all_that_stands(&s), "{why}");
            // All along the middle of the slot over the level end.
            let level: Vec<i64> = said(&s, &found).into_iter().filter(|&(x, y, _)| (3200..4500).contains(&x) && (375..425).contains(&y)).map(|(.., thick)| thick).collect();
            assert!(level.len() >= 26 && level.iter().all(|thick| (100..=200).contains(thick)), "{why}: {level:?}");
            assert!(size != SIZES[0] || level.contains(&150), "{why}: {level:?}");
        }
    }
}

/// Two slots from one edge, the nearer to the cut face sloping and broken
/// into at its shallow end, the other past it all along: with either face up
/// at the end the same cells are said, as thick, and the same of the break. So
/// is a slot that is not broken into, over or under one that no cut reaches.
#[test]
fn a_break_beside_stacked_slots_is_the_same_whichever_face_is_up() {
    for size in SIZES {
        for under in [false, true] {
            for (deep, broken) in [(2.2, true), (0.7, false)] {
                for stacked in [false, true] {
                    let why = format!("{size:?} {under} {deep} {stacked}");
                    let (near, far): (&[[f64; 2]], &[[f64; 2]]) = (&[[14.0, 3.0], [30.0, 5.0]], &[[10.0, 9.5], [46.0, 9.5]]);
                    let slots = if stacked { vec![near, far] } else { vec![near] };
                    let mut s = cut(size, &slots, [18.0, 28.0], deep, under);
                    let once = places(&s);
                    assert!(!once.is_empty() && once.iter().all(|p| p.broken_into_beside == broken), "{why}");
                    let cells = said(&s, &once);
                    s.turn(lying(!under));
                    let back = places(&s);
                    assert_eq!(cells, said(&s, &back), "{why}");
                    let flags = |places: &[Place]| places.iter().map(|p| (p.cells.len(), p.broken_into_beside)).collect::<Vec<_>>();
                    let (mut a, mut b) = (flags(&once), flags(&back));
                    a.sort_unstable();
                    b.sort_unstable();
                    assert_eq!(a, b, "{why}");
                }
            }
        }
    }
}
