//! The stock of a round bar at quarter angles: fresh, turned and cut, held to
//! the bar worked out point by point.

use std::collections::HashMap;

use super::*;
use crate::against::Grid;
use crate::axis::tests::round::{rect, round_bar};
use crate::sim::{simulate_segments, THROUGH};
use crate::turn::tests::step;
use crate::turn::Turn;

/// Across: whole cells and not, short of them and past them.
pub(crate) const ACROSS: [f64; 5] = [24.0, 24.13, 23.87, 24.24, 12.7];

pub(crate) fn to(id: &str, degrees: f64) -> Step {
    step(id, Vec::new(), crate::project::Task::Turn(Turn::to(degrees).unwrap()))
}

/// The lie a bar has turned to `degrees`.
pub(crate) fn at(degrees: f64) -> Lie {
    crate::axis::Angle::of(degrees).unwrap().lie().unwrap()
}

/// A round bar's first stock on cells of half a millimetre, and its size.
pub(crate) fn first(across: f64) -> (Workpiece, [f64; 3]) {
    let p = round_bar(across, Vec::new(), Vec::new());
    let size = size_of(&p);
    let n = crate::sheet::Block::of(size, 0.5).n;
    let grid = Grid { cell: 0.5, nx: n[0], ny: n[1], start: [0.0; 2] };
    (Workpiece::first(&p, grid, false, 1), size)
}

/// The highest the bar reaches over each row of `map`, from its crown, by
/// points across the row a twentieth of a cell apart.
fn drawn_rows(map: &HeightMap, across: f64) -> Vec<f64> {
    let r = across / 2.0;
    let height = |y: f64| (r * r - (y - r).powi(2)).max(0.0).sqrt() - r;
    let row = |j: usize| (0..=20).map(move |k| map.start[1] + (j as f64 + f64::from(k) / 20.0) * map.cell);
    (0..map.ny).map(|j| row(j).map(height).fold(f64::NEG_INFINITY, f64::max)).collect()
}

/// Over each cell the highest the bar reaches, and the lowest from below:
/// no cell above 0, none open, none beside the bar; the same in all four
/// directions, and turned back the bar it was, to the bit.
#[test]
fn a_fresh_round_bar_is_its_arch_in_every_direction_and_nowhere_open() {
    for across in ACROSS {
        let (mut stock, size) = first(across);
        let fresh = stock.clone();
        for degrees in [0.0, 90.0, 180.0, 270.0, 0.0, 180.0, 90.0, 0.0] {
            if stock.lie() != at(degrees) {
                assert!(stock.turn(at(degrees), size, 1).is_empty());
            }
            let (map, (under, t)) = (&stock.map, stock.underside().unwrap());
            assert_eq!(f64::from(t), f64::from(across as f32));
            let rows = drawn_rows(map, across);
            for (c, (&z, &u)) in map.z.iter().zip(under).enumerate() {
                let row = rows[c / map.nx];
                let said = format!("{across} at {degrees}, row {}: {z} {u} {row}", c / map.nx);
                assert!(z <= 0.0 && u >= -t && u < 0.0 && z - u > THROUGH as f32, "{said}");
                // Never lower than the bar, and no higher than it is there.
                assert!(f64::from(z) >= row - 1e-6 && f64::from(z) - row < 0.05, "{said}");
                assert!((u - (-t - z)).abs() < 1e-5, "{said}");
            }
            assert_eq!(stock.left(across, [0.0, 0.0, 60.0, across]).open, 0);
            assert!(stock.runs().is_none(), "nothing is cut");
        }
        assert_eq!(stock.map, fresh.map);
        assert_eq!(stock.underside(), fresh.underside());
        // Seen from any face as it is with that face up, its ends round.
        for (face, degrees) in [(Face::Bottom, 180.0), (Face::Back, 90.0), (Face::Front, 270.0)] {
            let (lie, seen, _) = fresh.seen_from(face).unwrap();
            for (c, (&z, row)) in seen.z.iter().zip(drawn_rows(&seen, across).iter().flat_map(|row| std::iter::repeat_n(row, seen.nx))).enumerate() {
                assert!(f64::from(z) >= row - 1e-6 && f64::from(z) - row < 0.05 && z <= 0.0, "{across} {face:?} {c}: {z} {row}");
            }
            // The page of the bottom is turned over about Y, not about X.
            if lie == at(degrees) {
                let mut up = fresh.clone();
                up.turn(at(degrees), size, 1);
                assert_eq!(seen, up.map, "{face:?}");
            }
        }
        let (_, end, _) = fresh.seen_from(Face::Left).unwrap();
        let r = across / 2.0;
        for (c, &z) in end.z.iter().enumerate() {
            let [x, y] = end.centre(c % end.nx, c / end.nx);
            let off = (x - r).hypot(y - r);
            assert!(if off < r - 0.02 { z == 0.0 } else { off < r + 0.75 || z == -60.0 }, "{x} {y}: {z}");
        }
    }
}

/// The first stock of a list, whole and as it is drawn.
#[test]
fn a_round_bars_list_starts_with_its_underside() {
    let p = round_bar(24.13, vec![rect([20.0, 9.0, 40.0, 15.0])], vec![pocket("a", 0, 3.0)]);
    let (t, _) = through(&p);
    clean(&t);
    for shot in &t.snapshots {
        let under = shot.underside.as_ref().expect("before any turn");
        assert!(shot.below.is_none() && shot.sides.is_none());
        assert!(shot.heights.iter().zip(under.iter()).all(|(z, u)| z - u > 1.0));
        assert!(under.iter().all(|u| *u >= -24.13f32) && under.iter().any(|u| *u < -24.12) && under[0] > -14.0);
    }
    let whole = t.thickness_at(0, 30.0, 12.0).unwrap();
    assert!((whole - 24.13).abs() < 1e-3 && t.thickness_at(0, 30.0, 0.05).unwrap() < 8.0);
    assert!((t.thickness_at(1, 30.0, 12.0).unwrap() - 21.13).abs() < 1e-3);
}

/// One cache for a bar changed from rectangular to round and back: neither is
/// given the other's stock.
#[test]
fn a_bar_made_round_is_taken_through_anew() {
    let round = round_bar(24.0, vec![rect([20.0, 2.0, 40.0, 9.0])], vec![pocket("a", 0, 8.0), to("t", 90.0)]);
    let mut flat = round.clone();
    flat.base.held = crate::axis::Held::Axis(crate::axis::Bar { in_chuck: Some(2.0), ..Default::default() });
    let mut cache = Cache::default();
    for p in [&round, &flat, &round] {
        let warm = crate::timeline::timeline_with(p, &mut cache, None).unwrap();
        assert_eq!(warm.snapshots, through(p).0.snapshots);
        assert_eq!(warm.snapshots[0].underside.is_some(), p == &round);
    }
}

/// A bar on the bed and a rectangular one start as they did: flat, with no
/// underside.
#[test]
fn any_other_stock_starts_as_a_block() {
    let mut p = round_bar(24.0, Vec::new(), Vec::new());
    for held in [crate::axis::Held::Axis(crate::axis::Bar::default()), crate::axis::Held::Bed] {
        p.base.held = held;
        let grid = Grid::of(&p).unwrap();
        let stock = Workpiece::first(&p, grid, true, 1);
        assert_eq!(stock.map, grid.block());
        assert!(stock.aside.is_none() && stock.fresh().is_none());
        assert_eq!((stock.owner.len(), stock.cut_by.len()), (stock.map.z.len(), stock.map.z.len()));
    }
}

/// A pass 1 mm below the crown leaves a flat as wide as the circle has a
/// chord there, to a cell.
#[test]
fn a_pass_along_the_crown_leaves_a_flat_as_wide_as_the_chord() {
    for across in [40.0f64, 40.03, 25.4] {
        let r = across / 2.0;
        let p = round_bar(across, vec![rect([5.0, r - 9.0, 55.0, r + 9.0])], vec![pocket("a", 0, 1.0)]);
        let (t, cache) = through(&p);
        clean(&t);
        let stock = after(&cache, &p, 0);
        let i = stock.map.column_of(30.0) as usize;
        let flat: Vec<usize> = (0..stock.map.ny).filter(|&j| stock.map.at(i, j) == -1.0).collect();
        let (first, last) = (flat[0], *flat.last().unwrap());
        assert_eq!(last + 1 - first, flat.len(), "one flat");
        // Either edge of it where the circle is 1 below the crown.
        let half = (r * r - (r - 1.0).powi(2)).sqrt();
        let cell = stock.map.cell;
        let edges = [first as f64 * cell, (last + 1) as f64 * cell];
        assert!((r - half - edges[0]).abs() <= cell && (edges[1] - r - half).abs() <= cell, "{across}: {edges:?} against {half} each side of {r}");
    }
}

/// A plunge straight down through the material, `deep` below the face up.
pub(crate) fn plunge(stock: &mut Workpiece, [x, y]: [f64; 2], deep: f64, thick: f64) {
    let feed = |from, to| Segment { from, to, rapid: false, feed: 300.0, tool: 1, rpm: 10000, line: 1, turns: None };
    let segments = [feed([x, y, 2.0], [x, y, -deep]), feed([x, y, -deep], [x, y, 2.0])];
    simulate_segments(&mut stock.map, &segments, &HashMap::from([(1, crate::tools::fixtures::end_mill())]), thick);
    let whole = Window { x0: 0, y0: 0, w: stock.map.nx, h: stock.map.ny };
    stock.after_cut(Some(whole));
}
