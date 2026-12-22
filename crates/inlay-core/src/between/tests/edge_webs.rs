//! The rules that read the stretches of a column once an edge has been cut,
//! on stocks cut hole by hole ([`crate::views::tests::stood`]): the places
//! left between, each cell held against the round holes worked out by hand;
//! how far a thickness is said to; and which edge took a tab's column.

use super::*;
use crate::between::stands::{EndAt, Stands, Stretch};
use crate::between::web;
use crate::turn::shapes::lie_of;
use crate::turn::{Face, Lie, Turn};
use crate::views::tests::stood::{Stood, CELL, EDGES, R, SIZES};

fn up(face: Face) -> Lie {
    lie_of(face).unwrap()
}

/// A part far from every cut, or beside one: 5 by 5 at `at`, as the side up
/// sees it is not asked: the material lies as it first did.
fn part(s: &Stood, at: [f64; 2]) -> ModelMap {
    let map = &s.stock.map;
    let grid = Grid { cell: map.cell, nx: map.nx, ny: map.ny, start: map.start };
    ModelMap::new(&plate(5.0, 5.0, s.size[2]), &placed(1, at, [5.0, 5.0, s.size[2]]), grid, s.size[2]).unwrap()
}

/// A round hole into the front edge, its axis 6 down at x 20.25, and a round
/// hole from above 4 deep over it, 6 in: one place, beside the part, each of
/// its cells from the pocket's floor, exact, to the round hole's wall there,
/// within a cell. Off the part there is no place.
#[test]
fn over_a_round_hole_each_cell_is_as_thick_as_the_hole_s_wall_leaves_it() {
    for size in SIZES {
        let mut s = Stood::new(size);
        s.turn(up(Face::Front));
        s.hole([20.25, 6.0], 10.0);
        s.turn(Lie::FIRST);
        s.hole([20.25, 6.0], 4.0);
        let stands = Stands::of(&s.stock).unwrap();
        let near = part(&s, [22.0, 3.5]);
        let places = web::places(&s.stock, &stands, &[&near], &[]);
        assert_eq!(places.len(), 1, "{size:?}");
        let place = &places[0];
        assert!(place.cells.len() > 20 && place.cells.len() == place.left.len());
        for (&c, left) in place.cells.iter().zip(&place.left) {
            let [x, y] = s.first(c);
            assert!((x - 20.25).hypot(y - 6.0) < R + CELL, "{size:?}: {x} {y}");
            assert_eq!((left.top, left.over, left.beneath), (-4.0, EndAt::Exact, EndAt::Cell(Face::Front)), "{size:?}");
            assert_eq!(left.said_to(CELL), CELL);
            // The hole's wall over this cell, from the nearest of it to the
            // axis to the furthest.
            let d = (x - 20.25).abs();
            let wall = |d: f64| 6.0 - (R * R - d * d).max(0.0).sqrt();
            let deep = -f64::from(left.bottom);
            assert!(deep > wall((d - CELL / 2.0).max(0.0)) - CELL && deep < wall(d + CELL / 2.0) + CELL + 1e-6, "{size:?}: {x} {y}: {left:?}");
            // The column holds what is under the hole too, and is said to a
            // cell for each of its two ends at the hole.
            assert_eq!(stands.said_to(c), 2.0 * CELL);
            assert!(stands.thick(c) > left.thick() + 2.0);
        }
        // Not the tab's cells, and of no part far off.
        let mut not = vec![false; stands.nx * stands.ny];
        place.cells.iter().for_each(|&c| not[c] = true);
        assert!(web::places(&s.stock, &stands, &[&near], &not).is_empty());
        assert!(web::places(&s.stock, &stands, &[&part(&s, [40.0, 30.0])], &[]).is_empty());
    }
}

/// Of a column with two stretches cut at both ends the thinnest is what is
/// left; one with an end that no cut made does not count, however thin.
#[test]
fn of_a_column_the_thinnest_stretch_cut_at_both_ends_counts() {
    for size in SIZES {
        let mut s = Stood::new(size);
        s.turn(up(Face::Front));
        s.hole([12.25, 3.1], 20.0);
        s.turn(up(Face::Left));
        s.hole([12.25, 7.6], 20.0);
        s.turn(Lie::FIRST);
        let part = part(&s, [14.5, 10.0]);
        let left = |s: &Stood| -> Option<Stretch> {
            let c = s.cell([12.25, 12.25, 0.0]);
            let places = web::places(&s.stock, &Stands::of(&s.stock).unwrap(), &[&part], &[]);
            places.iter().find_map(|p| p.cells.iter().position(|&k| k == c).map(|k| p.left[k]))
        };
        let [top, middle, _] = Stands::of(&s.stock).unwrap().stretches(s.cell([12.25, 12.25, 0.0])).collect::<Vec<_>>()[..] else { panic!("{size:?}") };
        assert!(top.thick() < middle.thick() + 0.6);
        // Between the holes, a cut at both ends to a cell; over them the
        // face is not cut.
        assert_eq!(left(&s), Some(middle), "{size:?}");
        assert_eq!(middle.said_to(CELL), 2.0 * CELL);
        // Cut from above, what is left over the upper hole is thinner.
        s.hole([12.25, 12.25], 0.7);
        let thin = left(&s).unwrap();
        assert_eq!((thin.top, thin.over, thin.beneath), (-0.7, EndAt::Exact, EndAt::Cell(Face::Front)), "{size:?}");
        assert!(thin.thick() < middle.thick());
    }
}

/// What took some of a column between two heights: the edge whose hole
/// reaches in there, and no other; none above or below the hole, nor past
/// its end. The same with the face underneath up.
#[test]
fn the_edge_that_took_a_column_between_two_heights_is_found() {
    for size in SIZES {
        let t = size[2] as f32;
        for face in EDGES {
            let mut s = Stood::new(size);
            s.turn(up(face));
            s.hole([20.25, 6.0], 10.0);
            let inward = |by: f64| match face {
                Face::Front => [20.25, by, 0.0],
                Face::Back => [20.25, size[1] - by, 0.0],
                Face::Left => [by, 20.25, 0.0],
                _ => [size[0] - by, 20.25, 0.0],
            };
            for over in [false, true] {
                let lie = if over { Lie::FIRST.turned(Turn::over(Axis::Y)) } else { Lie::FIRST };
                s.turn(lie);
                let stands = Stands::of(&s.stock).unwrap();
                let (c, past) = (s.cell(inward(4.0)), s.cell(inward(12.0)));
                let took = |c: usize, from: f32, to: f32| {
                    let between = if over { [-t - to, -t - from] } else { [from, to] };
                    let mut faces: Vec<Face> = stands.takers(c, between).collect();
                    faces.dedup();
                    faces
                };
                let why = format!("{size:?} {face:?} {over}");
                assert_eq!(took(c, -t, 0.0), [face], "{why}");
                assert_eq!(took(c, -6.5, -5.5), [face], "{why}");
                assert_eq!(took(c, -t, -7.0), [face], "{why}");
                assert!(took(c, -t, -8.2).is_empty() && took(c, -3.8, 0.0).is_empty(), "{why}");
                assert!(took(past, -t, 0.0).is_empty(), "{why}");
                assert!(!stands.taken_whole(c) && !stands.taken_whole(past), "{why}");
            }
        }
        // Holes down the thickness from one edge, side by side: no cube is
        // left of the column, and no end says whose they were.
        let mut s = Stood::new(size);
        s.turn(up(Face::Front));
        s.cut(&[([20.25, 0.0], 10.0), ([20.25, size[2]], 10.0)]);
        s.turn(Lie::FIRST);
        let stands = Stands::of(&s.stock).unwrap();
        let c = s.cell([20.25, 4.0, 0.0]);
        assert!(stands.taken_whole(c) && stands.open(c) && stands.takers(c, [-t, 0.0]).next().is_none());
    }
}
