//! Two sides cut over the same place, and beside each other.

use super::*;

/// The rectangle near the corner, 2 mm in from its walls.
const INSIDE: [f64; 4] = [5.0, 6.0, 13.0, 10.0];

/// The corners and the middle of [`INSIDE`].
fn places() -> Vec<[f64; 2]> {
    let [x0, y0, x1, y1] = INSIDE;
    vec![[x0, y0], [x1, y0], [x0, y1], [x1, y1], [(x0 + x1) / 2.0, (y0 + y1) / 2.0]]
}

/// The rectangle near the corner pocketed `first` deep from side 1, the
/// plate turned over about `about`, and the same rectangle, drawn once,
/// pocketed `second` deep from side 2.
fn both_sides(about: Axis, first: f64, second: f64) -> Project {
    plate(vec![pocket("one", 0, first), turn("t", about), pocket("two", 0, second)])
}

/// Pockets that fall 0.36 mm short of meeting leave a web of 0.36 mm, and
/// not open, wherever the rectangle lies: the second side's cut lands on the
/// first's only where the frames are right. Off the rectangle the plate is
/// whole.
#[test]
fn pockets_from_both_sides_that_fall_short_leave_the_web() {
    for about in [Axis::Y, Axis::X] {
        let p = both_sides(about, 2.82, 2.82);
        let (t, cache) = through(&p);
        clean(&t);
        let stock = after(&cache, &p, 2);
        let rect = lying_rect(&p, 2, INSIDE);
        let left = stock.left(6.0, rect);
        assert_eq!(left.open, 0, "{about:?}");
        close(left.thinnest.unwrap(), 0.36, &format!("{about:?} thinnest"));
        for place in places() {
            let [x, y] = lying(&p, 2, place);
            close(stock.thickness_at(6.0, x, y).unwrap(), 0.36, &format!("{about:?} at {place:?}"));
        }
        // Far from it, the whole plate.
        let [x, y] = lying(&p, 2, [30.0, 30.0]);
        close(stock.thickness_at(6.0, x, y).unwrap(), 6.0, "elsewhere");
        // As handed out for drawing, the same inside the rectangle.
        let shown = t.left(3, rect).unwrap();
        assert_eq!(shown.open, 0);
        close(shown.thinnest.unwrap(), 0.36, "handed out");
        // Before the turn there is no underside to hand out.
        assert!(t.snapshots[..2].iter().all(|shot| shot.underside.is_none()));
        assert!(t.snapshots[2..].iter().all(|shot| shot.underside.is_some()));
    }
}

/// Pockets that meet, or pass each other, open the rectangle; the second
/// says nothing of cutting the bed while it stays above the bottom.
#[test]
fn pockets_from_both_sides_that_meet_open_the_place() {
    for about in [Axis::Y, Axis::X] {
        for (first, second) in [(3.0, 3.0), (3.25, 3.25), (2.0, 4.5)] {
            let p = both_sides(about, first, second);
            let (t, cache) = through(&p);
            clean(&t);
            let stock = after(&cache, &p, 2);
            let left = stock.left(6.0, lying_rect(&p, 2, INSIDE));
            assert!(left.cells > 0 && left.open == left.cells, "{about:?} {first} {second}: {left:?}");
            assert_eq!(left.thinnest, None);
            for place in places() {
                let [x, y] = lying(&p, 2, place);
                assert_eq!(stock.thickness_at(6.0, x, y), Some(0.0), "{place:?}");
                // Open is right through, as anything that reads the map sees it.
                let (i, j) = ((x / stock.map.cell) as usize, (y / stock.map.cell) as usize);
                assert_eq!(stock.map.at(i, j), -6.0);
            }
            assert_eq!(t.left(3, lying_rect(&p, 2, INSIDE)).unwrap().thinnest, None);
        }
    }
}

/// Opened by the second side, the rectangle is open from the first too: two
/// turns back, a cut there goes mostly through air (along the walls, where
/// the two sides' cells may differ by one, it can still take a little).
#[test]
fn a_place_opened_from_one_side_is_open_from_the_other() {
    let mut p = both_sides(Axis::Y, 3.0, 3.0);
    p.steps.push(turn("back", Axis::Y));
    p.steps.push(pocket("three", 0, 4.0));
    let (t, cache) = through(&p);
    clean(&t);
    let back = after(&cache, &p, 3);
    let left = back.left(6.0, lying_rect(&p, 3, INSIDE));
    assert_eq!(left.open, left.cells);
    let three = went(&t, "three");
    assert!(three.air_minutes.unwrap() > 0.5 * three.feed_minutes.unwrap(), "{:?} {:?}", three.air_minutes, three.feed_minutes);
}

/// The L, a shape that is no rectangle, pocketed from both sides to depths
/// that fall 0.36 mm short: the web lies right under the whole L, its foot
/// and its upright, and nowhere off it; to depths that meet, the whole L is
/// open. About X and about Y, so that the L's corner, which the turn moves
/// to another side of it, is where it should be.
#[test]
fn an_l_pocketed_from_both_sides_leaves_the_web_right_over_its_whole_area() {
    // The L's foot and its upright, 1 mm in from the walls, and places off it.
    let arms = [[41.0, 6.0, 54.0, 11.0], [41.0, 6.0, 46.0, 34.0]];
    let off = [[50.0, 14.0], [48.0, 30.0], [38.0, 20.0], [56.0, 8.0]];
    for about in [Axis::Y, Axis::X] {
        for (depth, web) in [(2.82, Some(0.36)), (3.0, None)] {
            let p = plate(vec![pocket("one", 1, depth), turn("t", about), pocket("two", 1, depth)]);
            let (t, cache) = through(&p);
            clean(&t);
            let stock = after(&cache, &p, 2);
            for arm in arms {
                let left = stock.left(6.0, lying_rect(&p, 2, arm));
                match web {
                    Some(web) => {
                        assert_eq!(left.open, 0, "{about:?} {arm:?}");
                        close(left.thinnest.unwrap(), web, &format!("{about:?} {arm:?}"));
                    }
                    None => assert!(left.cells > 0 && left.open == left.cells, "{about:?} {arm:?}: {left:?}"),
                }
                // Inside each arm, at its corners, as thin.
                let [x0, y0, x1, y1] = arm;
                for place in [[x0, y0], [x1, y0], [x0, y1], [x1, y1]] {
                    let [x, y] = lying(&p, 2, place);
                    close(stock.thickness_at(6.0, x, y).unwrap(), web.unwrap_or(0.0), &format!("{about:?} {place:?}"));
                }
            }
            for place in off {
                let [x, y] = lying(&p, 2, place);
                close(stock.thickness_at(6.0, x, y).unwrap(), 6.0, &format!("{about:?} off the L at {place:?}"));
            }
        }
    }
}

/// A pocket on side 2 beside one of side 1 leaves the whole thickness less
/// each depth; the underside handed out shows side 1's pocket where it lies
/// under side 2, mirrored.
#[test]
fn a_pocket_beside_the_other_sides_leaves_each_its_own() {
    for about in [Axis::Y, Axis::X] {
        let p = plate(vec![pocket("one", 0, 2.0), turn("t", about), pocket("two", 1, 1.5)]);
        let (t, cache) = through(&p);
        clean(&t);
        let stock = after(&cache, &p, 2);
        // The rectangle, cut from side 1.
        let corner = stock.left(6.0, lying_rect(&p, 2, INSIDE));
        assert_eq!(corner.open, 0);
        close(corner.thinnest.unwrap(), 4.0, "under side 1's pocket");
        // The L's upright, cut from side 2.
        let upright = stock.left(6.0, lying_rect(&p, 2, [41.0, 14.0, 46.0, 33.0]));
        close(upright.thinnest.unwrap(), 4.5, "under side 2's pocket");
        // The underside handed out: side 1's pocket at the mirrored place.
        let shot = &t.snapshots[3];
        let underside = shot.underside.as_ref().unwrap();
        let at = |place: [f64; 2]| {
            let [x, y] = lying(&p, 2, place);
            underside[(y / t.cell) as usize * t.nx + (x / t.cell) as usize]
        };
        for place in places() {
            close(f64::from(at(place)), -4.0, &format!("{about:?} under the rectangle at {place:?}"));
        }
        close(f64::from(at([30.0, 30.0])), -6.0, "under the rest");
        close(f64::from(at([43.5, 20.0])), -6.0, "under the L");
        // The top shows side 2's pocket where it was drawn.
        let [x, y] = lying(&p, 2, [43.5, 20.0]);
        close(f64::from(shot.heights[(y / t.cell) as usize * t.nx + (x / t.cell) as usize]), -1.5, "the L from side 2");
    }
}
