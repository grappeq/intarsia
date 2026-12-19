//! Turns in a row, the frames between views, and a list resumed from what is
//! kept.

use super::*;
use crate::turn::Turn;

/// The pocket on side 1, then two turns.
fn turned_twice(first: Axis, second: Axis) -> Project {
    plate(vec![pocket("one", 0, 2.0), turn("t", first), turn("u", second)])
}

/// About X then about Y the face first up comes up again, as side 3, spun
/// half round: side 1's cut is where the spin puts it, cell for cell. About
/// Y twice it comes up as it was.
#[test]
fn two_turns_bring_the_first_side_up_with_its_cut_where_it_lies() {
    let p = turned_twice(Axis::X, Axis::Y);
    let (t, cache) = through(&p);
    clean(&t);
    let (cut, spun) = (after(&cache, &p, 0), after(&cache, &p, 2));
    assert_eq!(spun.up(), Face::Top);
    let (nx, ny) = (cut.map.nx, cut.map.ny);
    for j in 0..ny {
        for i in 0..nx {
            assert_eq!(spun.map.at(i, j), cut.map.at(nx - 1 - i, ny - 1 - j), "{i} {j}");
        }
    }
    let [x, y] = lying(&p, 2, [9.0, 8.0]);
    close(spun.thickness_at(6.0, x, y).unwrap(), 4.0, "the cut, spun");
    assert!(x > 45.0 && y > 28.0, "{x} {y}");
    // The underside is side 2's, uncut; the side up is numbered 3.
    assert!(spun.aside.as_ref().unwrap().under.iter().all(|&u| u == -6.0));
    assert_eq!((cut.side(), spun.side()), (1, 3));

    let p = turned_twice(Axis::Y, Axis::Y);
    let (t, cache) = through(&p);
    clean(&t);
    let (cut, back) = (after(&cache, &p, 0), after(&cache, &p, 2));
    assert_eq!(back.map, cut.map);
    assert_eq!(back.lie(), Lie::FIRST);
    assert_eq!(t.snapshots[3].heights, t.snapshots[1].heights);
}

/// A cut after two turns lands on the earlier cut of its side, spun: a
/// shallower pocket of the same shape goes through air, but along the walls,
/// where a cell may differ.
#[test]
fn a_cut_after_two_turns_lands_on_the_earlier_cut() {
    let mut p = turned_twice(Axis::X, Axis::Y);
    p.steps.push(pocket("again", 0, 1.0));
    let (t, cache) = through(&p);
    clean(&t);
    let again = went(&t, "again");
    assert!(again.air_minutes.unwrap() > 0.5 * again.feed_minutes.unwrap(), "{:?} {:?}", again.air_minutes, again.feed_minutes);
    let stock = after(&cache, &p, 3);
    close(stock.left(6.0, lying_rect(&p, 3, [5.0, 6.0, 13.0, 10.0])).thinnest.unwrap(), 4.0, "the earlier pocket");
}

/// Resumed from the stocks the cache keeps, after the last step changed, the
/// list gives what it gives taken through anew.
#[test]
fn a_list_resumed_from_the_cache_gives_the_same_stock() {
    let p = plate(vec![pocket("one", 0, 2.82), turn("t", Axis::Y), pocket("two", 1, 1.0), pocket("three", 0, 1.0)]);
    let mut cache = Cache::default();
    timeline_with(&p, &mut cache, None).unwrap();
    let mut q = p.clone();
    if let crate::project::Task::Pocket { depth, .. } = &mut q.steps[3].task {
        *depth = 2.82;
    }
    let resumed = timeline_with(&q, &mut cache, None).unwrap();
    assert_eq!(cache.redone, 1);
    let (anew, fresh) = through(&q);
    assert_eq!(resumed.snapshots, anew.snapshots);
    assert_eq!(resumed.steps, anew.steps);
    assert_eq!(after(&cache, &q, 3), after(&fresh, &q, 3));
    // The web the changed step left.
    close(after(&cache, &q, 3).left(6.0, lying_rect(&q, 3, [5.0, 6.0, 13.0, 10.0])).thinnest.unwrap(), 0.36, "the web");
    // The view aside is kept once for the stocks of its stretch.
    let (two, three) = (after(&cache, &q, 2), after(&cache, &q, 3));
    assert!(Rc::ptr_eq(two.aside.as_ref().unwrap(), three.aside.as_ref().unwrap()));
}

/// A plate whose width is not a whole number of cells: the grid overhangs
/// it or falls short, and turned end for end the grid starts where the first
/// one ends ([`crate::sheet`]), so cell `i` is read from cell `nx - 1 - i`,
/// whose middle is the mirror of its own, exactly.
#[test]
fn a_cell_turned_end_for_end_is_read_from_the_very_cell() {
    // Overhanging, whole, falling short, and small.
    for width in [60.03, 60.0, 60.02, 7.33] {
        let mut p = plate(Vec::new());
        p.design.as_mut().unwrap().width = width;
        let grid = crate::against::Grid::of(&p).unwrap();
        let map = grid.block();
        let size = size_of(&p);
        let over = Lie::FIRST.turned(Turn::over(Axis::Y));
        let flip = Flip::between(Lie::FIRST, over, &map);
        assert!(flip.over);
        let overhang = (grid.nx as f64 * grid.cell - width).abs();
        assert!(overhang <= grid.cell / 2.0 + 1e-9, "{width}: {overhang}");
        let turned = grid.as_lying(over, size);
        assert_eq!(turned.start[1], 0.0, "along Y nothing turns");
        for i in 0..grid.nx {
            assert_eq!(flip.xs[i], grid.nx - 1 - i, "{width}: column {i}");
            // The middle read is the true mirror of the cell's middle.
            let mirror = width - turned.centre(i, 0)[0];
            let read = grid.centre(flip.xs[i], 0)[0];
            assert!((mirror - read).abs() <= 1e-9, "{width}: {mirror} {read}");
        }
        assert!(flip.ys.iter().enumerate().all(|(j, &y)| y == j), "along Y nothing turns");
        if width == 60.03 {
            assert!(overhang > 1e-3, "not a whole number of cells");
        }
        if width == 60.0 {
            assert_eq!(turned.start, [0.0, 0.0]);
        }
    }
}

/// With no turn in the list there is no underside, and nothing of the views
/// is handed out.
#[test]
fn without_a_turn_nothing_of_the_views_is_there() {
    let p = plate(vec![pocket("one", 0, 2.0), pocket("two", 1, 6.0)]);
    let (t, cache) = through(&p);
    assert!(t.snapshots.iter().all(|shot| shot.underside.is_none()));
    let stock = after(&cache, &p, 1);
    assert!(stock.aside.is_none());
    close(stock.left(6.0, [5.0, 6.0, 13.0, 10.0]).thinnest.unwrap(), 4.0, "the pocket");
    assert_eq!(stock.thickness_at(6.0, 43.5, 20.0), Some(0.0));
    assert_eq!(stock.thickness_at(6.0, -1.0, 20.0), None);
}
