//! The stretches of material in a column once an edge has been cut
//! ([`Stands::stretches`]): each stock held against the material the cuts
//! leave, point by point, and what is said of each end.

use crate::between::stands::{EndAt, Stands, Stretch};
use crate::sim::THROUGH;
use crate::turn::shapes::lie_of;
use crate::turn::{Axis, Face, Lie, Turn};
use crate::views::tests::stood::{from_edge, place, Stood, CELL, EDGES, R, SIZES};

/// How deep the holes go into an edge.
const DEEP: f64 = 10.0;

fn up(face: Face) -> Lie {
    lie_of(face).unwrap()
}

fn stretches(s: &Stood, c: usize) -> Vec<Stretch> {
    Stands::of(&s.stock).unwrap().stretches(c).collect()
}

/// The stretches of the column over a place of the material as it first lay.
fn over(s: &Stood, [x, y]: [f64; 2]) -> Vec<Stretch> {
    stretches(s, s.cell([x, y, 0.0]))
}

/// Holds every column of the stock as it lies against the material the cuts
/// leave: every place that holds material lies in a stretch, and no stretch
/// goes on more than a cell past it at an end to a cell, nor at all at an
/// exact one, but where the turn that found it ended a cube; the stretches
/// lie apart, from the top down, the thickness is theirs added up, and a
/// column is open where it has none. A column with no end to a cell has the
/// thickness of its top less its underside, to the bit.
fn holds(s: &Stood, why: &str) {
    let stands = Stands::of(&s.stock).unwrap();
    let step = CELL / 4.0;
    for c in 0..stands.nx * stands.ny {
        let found: Vec<Stretch> = stands.stretches(c).collect();
        let why = format!("{why}, cell {} {}: {found:?}", c % stands.nx, c / stands.nx);
        let (z, u) = stands.faces(c);
        assert!(found.windows(2).all(|w| w[0].bottom > w[1].top), "{why}");
        assert!(found.iter().all(|r| r.top <= z && r.bottom >= u && r.thick() > THROUGH as f32), "{why}: {z} {u}");
        assert_eq!(stands.open(c), found.is_empty(), "{why}");
        assert_eq!(stands.to_cell(c), found.iter().any(Stretch::to_cell).then_some(CELL), "{why}");
        let sum: f32 = found.iter().map(Stretch::thick).sum();
        assert!(found.is_empty() || (stands.thick(c) - sum).abs() < 1e-6, "{why}");
        if !found.is_empty() && stands.to_cell(c).is_none() {
            assert_eq!(stands.thick(c).to_bits(), (z - u).to_bits(), "{why}");
        }
        let column = s.column(c % stands.nx, c / stands.nx);
        for &(h, _) in column.iter().filter(|(_, any)| *any) {
            assert!(found.iter().any(|r| f64::from(r.top) >= h - 1e-4 && f64::from(r.bottom) <= h + 1e-4), "{why}: material at {h}");
        }
        for r in &found {
            let within = |end: EndAt| if end == EndAt::Exact { step } else { CELL + step } + 1e-4;
            let near = |to: f32, end: EndAt| column.iter().any(|&(h, any)| any && (h - f64::from(to)).abs() <= within(end));
            if f64::from(r.thick()) > 2.0 * CELL + step {
                assert!(near(r.top, r.over) && near(r.bottom, r.beneath), "{why}: no material near an end of {r:?}");
            }
        }
    }
}

/// A plate with a hole into `face`, 6 below the face first up, 20 along,
/// laid down again.
fn with_a_hole(size: [f64; 3], face: Face, down: f64) -> Stood {
    let mut s = Stood::new(size);
    s.turn(up(face));
    s.hole([20.25, down], DEEP);
    s.turn(Lie::FIRST);
    s
}

/// The place seen from above `inward` from the edge over the hole.
fn above(size: [f64; 3], face: Face, inward: f64) -> [f64; 2] {
    match face {
        Face::Front => [20.25, inward],
        Face::Back => [20.25, size[1] - inward],
        Face::Left => [inward, 20.25],
        _ => [size[0] - inward, 20.25],
    }
}

/// A hole into each edge inside the thickness, the plate laid down again:
/// the columns over it hold two stretches, exact on the faces and to a cell
/// at the hole, the edge that was cut named; those beside it hold one, the
/// whole thickness.
#[test]
fn a_hole_into_an_edge_leaves_two_stretches_over_it() {
    for size in SIZES {
        let t = size[2] as f32;
        for face in EDGES {
            let why = format!("{size:?} {face:?}");
            let s = with_a_hole(size, face, 6.0);
            holds(&s, &why);
            let found = over(&s, above(size, face, 4.0));
            let [upper, lower] = found[..] else { panic!("{why}: {found:?}") };
            assert_eq!((upper.top, upper.over, upper.beneath), (0.0, EndAt::Exact, EndAt::Cell(face)), "{why}");
            assert_eq!((lower.bottom, lower.over, lower.beneath), (-t, EndAt::Cell(face), EndAt::Exact), "{why}");
            // The hole from 4.41 to 7.59 down, each stretch up to a cell more.
            let (from, to) = ((6.0 - R) as f32, (6.0 + R) as f32);
            assert!(-upper.bottom >= from && -upper.bottom <= from + 0.55, "{why}: {upper:?}");
            assert!(-lower.top <= to && -lower.top >= to - 0.55, "{why}: {lower:?}");
            let stands = Stands::of(&s.stock).unwrap();
            let (mut two, mut one) = (0, 0);
            for c in 0..stands.nx * stands.ny {
                let [inward, along] = from_edge(face, size, s.first(c));
                let found = stretches(&s, c);
                if inward < DEEP - CELL && (along - 20.25).abs() < R - CELL {
                    assert_eq!(found.len(), 2, "{why}");
                    two += 1;
                } else if inward > DEEP + CELL || (along - 20.25).abs() > R + CELL {
                    assert_eq!(found, [Stretch { top: 0.0, bottom: -t, over: EndAt::Exact, beneath: EndAt::Exact }], "{why}");
                    assert_eq!(stands.to_cell(c), None);
                    one += 1;
                }
            }
            assert!(two > 60 && one > 9000, "{why}: {two} {one}");
        }
    }
}

/// From above over the hole: a pocket that stops short of it leaves a
/// stretch from its floor, exact, to the hole, to a cell; one that breaks
/// into it leaves the stretch below the hole alone, its top to a cell, and
/// the column is not open; one past the hole leaves what is below it, exact;
/// one right through opens it.
#[test]
fn a_pocket_over_the_hole_stops_short_or_breaks_in() {
    for size in SIZES {
        let t = size[2] as f32;
        for face in EDGES {
            let why = format!("{size:?} {face:?}");
            let mut s = with_a_hole(size, face, 6.0);
            let here = above(size, face, 4.0);
            let [upper, lower] = over(&s, here)[..] else { panic!("{why}") };
            s.hole(here, 4.05);
            holds(&s, &why);
            let [web, below] = over(&s, here)[..] else { panic!("{why}") };
            assert_eq!(web, Stretch { top: -4.05, ..upper }, "{why}");
            assert_eq!(web.thick(), -4.05 - upper.bottom, "{why}");
            assert!(web.thick() > 0.3 && web.thick() < 0.96, "{why}: {web:?}");
            assert_eq!(below, lower, "{why}");
            s.hole(here, 6.0);
            holds(&s, &why);
            assert_eq!(over(&s, here), [lower], "{why}");
            let c = s.cell([here[0], here[1], 0.0]);
            let stands = Stands::of(&s.stock).unwrap();
            assert!(!stands.open(c) && stands.thick(c) == lower.top + t, "{why}");
            assert_eq!(stands.to_cell(c), Some(CELL), "{why}");
            s.hole(here, 9.3);
            holds(&s, &why);
            assert_eq!(over(&s, here), [Stretch { top: -9.3, bottom: -t, over: EndAt::Exact, beneath: EndAt::Exact }], "{why}");
            s.hole(here, size[2] + 0.2);
            holds(&s, &why);
            assert!(over(&s, here).is_empty(), "{why}");
        }
    }
}

/// A hole that breaks out of the face up: one stretch, its top to a cell
/// until a cut from above goes deeper, then exact. One that breaks out of
/// the face underneath: its bottom to a cell.
#[test]
fn a_hole_that_breaks_out_of_a_face_leaves_one_stretch() {
    for size in SIZES {
        let t = size[2] as f32;
        for face in EDGES {
            let why = format!("{size:?} {face:?}");
            let here = above(size, face, 4.0);
            let mut s = with_a_hole(size, face, 1.0);
            holds(&s, &why);
            let [one] = over(&s, here)[..] else { panic!("{why}") };
            assert_eq!((one.over, one.bottom, one.beneath), (EndAt::Cell(face), -t, EndAt::Exact), "{why}");
            assert!(one.top <= -2.0 && one.top >= -(1.0 + R) as f32, "{why}: {one:?}");
            // A cut that stays above it changes nothing.
            s.hole(here, 1.5);
            assert_eq!(over(&s, here), [one], "{why}");
            s.hole(here, 5.2);
            holds(&s, &why);
            assert_eq!(over(&s, here), [Stretch { top: -5.2, bottom: -t, over: EndAt::Exact, beneath: EndAt::Exact }], "{why}");
            let s = with_a_hole(size, face, size[2] - 1.0);
            holds(&s, &why);
            let [one] = over(&s, here)[..] else { panic!("{why}") };
            assert_eq!((one.top, one.over, one.beneath), (0.0, EndAt::Exact, EndAt::Cell(face)), "{why}");
        }
    }
}

/// The face underneath up, spun a quarter either way, or the face first up
/// spun: the same stretches of the same material, turned over with it.
#[test]
fn the_same_hole_is_found_whichever_way_the_material_lies() {
    for size in SIZES {
        let t = size[2] as f32;
        for face in EDGES {
            let mut flat = with_a_hole(size, face, 4.3);
            let mut turned = with_a_hole(size, face, 4.3);
            flat.cut(&[([14.0, 12.0], 1.7), ([22.0, 3.0], 2.6)]);
            turned.cut(&[([14.0, 12.0], 1.7), ([22.0, 3.0], 2.6)]);
            holds(&flat, "flat");
            let down = Lie::FIRST.turned(Turn::over(Axis::Y));
            for lie in [down.turned(Turn::by(Axis::Z, 90)), down.turned(Turn::by(Axis::Z, 270)), Lie::FIRST.turned(Turn::by(Axis::Z, 90)), down] {
                turned.turn(lie);
                let why = format!("{size:?} {face:?} {:?}", lie.rotation());
                holds(&turned, &why);
                let mut two = 0;
                for c in 0..turned.stock.map.z.len() {
                    let [x, y] = turned.first(c);
                    let mut want = over(&flat, [x, y]);
                    if lie.up() == Face::Bottom {
                        want.reverse();
                        for r in &mut want {
                            *r = Stretch { top: -t - r.bottom, bottom: -t - r.top, over: r.beneath, beneath: r.over };
                        }
                    }
                    let got = stretches(&turned, c);
                    assert_eq!(got.len(), want.len(), "{why}: {x} {y}");
                    for (g, w) in got.iter().zip(&want) {
                        assert_eq!((g.over, g.beneath), (w.over, w.beneath), "{why}: {x} {y}");
                        assert!((g.top - w.top).abs() < 1e-4 && (g.bottom - w.bottom).abs() < 1e-4, "{why}: {g:?} {w:?}");
                    }
                    two += usize::from(got.len() == 2);
                }
                assert!(two > 60, "{why}: {two}");
            }
        }
    }
}

/// Holes from two edges at right angles that cross in a column, one above
/// the other: three stretches, the middle one to a cell at both ends, each
/// end the edge that cut there. At one height they are one gap: of the cubes
/// both took, the left edge is named, always.
#[test]
fn holes_from_two_edges_that_cross_leave_three_stretches() {
    for size in SIZES {
        for (deeper, count) in [(8.5, 3), (3.0, 2)] {
            let why = format!("{size:?} {deeper}");
            let mut s = Stood::new(size);
            s.turn(up(Face::Front));
            s.hole([12.25, 3.0], 20.0);
            s.turn(up(Face::Left));
            s.hole([12.25, deeper], 20.0);
            s.turn(Lie::FIRST);
            holds(&s, &why);
            let found = over(&s, [12.25, 12.25]);
            assert_eq!(found.len(), count, "{why}: {found:?}");
            if count == 3 {
                assert_eq!((found[0].beneath, found[1].over), (EndAt::Cell(Face::Front), EndAt::Cell(Face::Front)), "{why}");
                assert_eq!((found[1].beneath, found[2].over), (EndAt::Cell(Face::Left), EndAt::Cell(Face::Left)), "{why}");
                // 4.59 to 6.91 down between them, up to a cell more an end.
                assert!(found[1].thick() >= 2.3 && found[1].thick() <= 2.33 + 2.0 * CELL as f32, "{why}: {found:?}");
            } else {
                assert_eq!((found[0].beneath, found[1].over), (EndAt::Cell(Face::Left), EndAt::Cell(Face::Left)), "{why}");
            }
        }
    }
}

/// Slots into an edge that run at a slant across its thickness and go deeper
/// as they run, from two edges, with cuts at a slant from both faces: every
/// column is the material the cuts leave, at each step.
#[test]
fn slants_from_every_side_are_read_as_the_cuts_leave_them() {
    for size in SIZES {
        let why = format!("{size:?}");
        let mut s = Stood::new(size);
        s.cut(&[([5.0, 3.0], 1.3), ([30.0, 14.0], 4.4)]);
        s.turn(up(Face::Front));
        s.cut(&[([9.0, 2.0], 3.0), ([26.0, 9.5], 17.0)]);
        s.turn(up(Face::Right));
        s.cut(&[([4.0, 10.0], 2.0), ([20.0, 4.0], 38.0)]);
        s.turn(Lie::FIRST);
        holds(&s, &why);
        s.cut(&[([50.0, 5.0], 2.0), ([20.0, 9.0], 7.7)]);
        holds(&s, &why);
        s.turn(Lie::FIRST.turned(Turn::over(Axis::X)));
        holds(&s, &why);
        s.cut(&[([22.0, 2.0], 1.0), ([36.0, 19.0], 6.6)]);
        holds(&s, &why);
        s.turn(up(Face::Front));
        s.turn(Lie::FIRST);
        holds(&s, &why);
    }
}

/// With no turn there is nothing to read; with turns over alone, or an edge
/// up that nothing was cut from, every column is its top less its underside,
/// to the bit, and exact.
#[test]
fn with_no_cut_on_an_edge_a_column_is_its_top_less_its_underside() {
    for size in SIZES {
        let mut s = Stood::new(size);
        s.cut(&[([8.0, -2.0], 3.0), ([19.0, 11.0], 7.0)]);
        assert!(Stands::of(&s.stock).is_none());
        for lie in [Lie::FIRST.turned(Turn::over(Axis::Y)), up(Face::Front), Lie::FIRST, Lie::FIRST.turned(Turn::over(Axis::X))] {
            s.turn(lie);
            if lie == Lie::FIRST.turned(Turn::over(Axis::Y)) {
                s.cut(&[([8.0, -2.0], 9.5), ([19.0, 11.0], 5.5)]);
            }
            if lie.up() == Face::Front {
                continue;
            }
            holds(&s, &format!("{size:?} {:?}", lie.rotation()));
            let stands = Stands::of(&s.stock).unwrap();
            assert!(s.stock.runs().is_none());
            let mut open = 0;
            for c in 0..stands.nx * stands.ny {
                let (z, u) = stands.faces(c);
                assert_eq!(stands.thick(c).to_bits(), (z - u).to_bits());
                assert_eq!(stands.open(c), z - u <= THROUGH as f32);
                assert_eq!(stands.to_cell(c), None);
                open += usize::from(stands.open(c));
            }
            assert!(open > 20, "{size:?}: {open}");
        }
        assert!(place(Lie::FIRST, size, [1.0, 2.0, -3.0]).iter().zip([1.0, 2.0, -3.0]).all(|(a, b)| (a - b).abs() < 1e-9));
    }
}
