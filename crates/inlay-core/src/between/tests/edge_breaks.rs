//! A cut from an edge whose roof slopes, broken into at its shallow end, on
//! stocks cut hole by hole ([`crate::views::tests::stood`]): a roof that falls
//! by no more than a cube a column is a wall falling away from the break, and
//! no web; one that falls by more is not followed, and what stands over it is
//! said.

use super::*;
use crate::between::stands::{EndAt, Stands};
use crate::between::web::{self, Place};
use crate::turn::shapes::lie_of;
use crate::turn::{Face, Lie};
use crate::views::tests::stood::{Stood, CELL, SIZES};

/// A slot into the front edge 10 deep, its middle going down from `from` to
/// `to` across the edge's page; then one from above, 4 in from the edge along
/// `x`, `deep`. The places left of a part behind it.
fn places(size: [f64; 3], [from, to]: [[f64; 2]; 2], x: [f64; 2], deep: f64, under: bool) -> Vec<Place> {
    let mut s = Stood::new(size);
    s.turn(lie_of(Face::Front).unwrap());
    // Seen from underneath the slope goes the other way up.
    let on_page = |[x, down]: [f64; 2]| [x, if under { size[2] - down } else { down }];
    s.cut(&[(on_page(from), 10.0), (on_page(to), 10.0)]);
    s.turn(if under { Lie::FIRST.turned(crate::turn::Turn::over(Axis::Y)) } else { Lie::FIRST });
    s.cut(&[([x[0], 4.0], deep), ([x[1], 4.0], deep)]);
    let map = &s.stock.map;
    let grid = Grid { cell: map.cell, nx: map.nx, ny: map.ny, start: map.start };
    // The same all along the slot, so that it is beside it either way up.
    let part = ModelMap::new(&plate(size[0], 10.0, size[2]), &placed(1, [0.0, 5.8], [size[0], 10.0, size[2]]), grid, size[2]).unwrap();
    web::places(&s.stock, &Stands::of(&s.stock).unwrap(), &[&part], &[])
}

fn least(places: &[Place]) -> f32 {
    places.iter().flat_map(|p| &p.left).map(|s| s.thick()).fold(f32::INFINITY, f32::min)
}

#[test]
fn a_gentle_roof_broken_at_its_shallow_end_falls_away_and_a_steep_one_is_said() {
    for size in SIZES {
        for under in [false, true] {
            let why = format!("{size:?} {under}");
            // Down 3 over 24, a cube every eight columns: whole, it is left
            // between all along; broken into at its shallow end, nowhere.
            let gentle = [[14.0, 5.0], [38.0, 8.0]];
            let whole = places(size, gentle, [18.0, 34.0], 2.5, under);
            assert!(whole.len() == 1 && !whole[0].broken_into_beside && least(&whole) > 0.9, "{why}: {}", least(&whole));
            let broken = places(size, gentle, [18.0, 34.0], 4.5, under);
            assert!(broken.is_empty(), "{why}: {:?}", broken.iter().map(|p| (p.cells.len(), least(&broken))).collect::<Vec<_>>());
            // Down 5 over 2.5, two cubes a column.
            let steep = places(size, [[20.0, 3.5], [22.5, 8.5]], [18.0, 26.0], 3.0, under);
            assert!(!steep.is_empty() && steep.iter().all(|p| p.broken_into_beside), "{why}");
            assert!(steep.iter().flat_map(|p| &p.left).all(|s| (s.over == EndAt::Exact) != (s.beneath == EndAt::Exact)), "{why}");
            assert!(f64::from(least(&steep)) > CELL / 2.0, "{why}: {}", least(&steep));
        }
    }
}
