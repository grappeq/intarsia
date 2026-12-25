//! How long a turn onto an edge and back takes, at the finest grid, on real
//! sizes of stock, and how much the views hold. The numbers are written in
//! the plan (`docs/design/setups-plan.md`, "The time of a turn"); measured
//! by the ignored test, native and in release:
//!
//! `cargo test -p inlay-core --release --lib -- --ignored --nocapture time_a_turn_onto_an_edge`

use std::collections::HashMap;
use std::time::{Duration, Instant};

use super::*;
use crate::against::Grid;
use crate::gcode::Segment;
use crate::sim::simulate_segments;
use crate::turn::{Axis, Turn};

fn tools() -> HashMap<u32, crate::tools::Tool> {
    HashMap::from([(1, crate::tools::fixtures::end_mill())])
}

fn feed(from: [f64; 3], to: [f64; 3]) -> Segment {
    Segment { from, to, rapid: false, feed: 300.0, tool: 1, rpm: 10000, line: 1, turns: None }
}

/// A slot `deep` into the face up, from `a` to `b`.
fn slot(a: [f64; 2], b: [f64; 2], deep: f64) -> Vec<Segment> {
    vec![feed([a[0], a[1], 2.0], [a[0], a[1], -deep]), feed([a[0], a[1], -deep], [b[0], b[1], -deep]), feed([b[0], b[1], -deep], [b[0], b[1], 2.0])]
}

/// The front edge up.
fn front() -> Lie {
    Lie::FIRST.turned(Turn::by(Axis::X, 270))
}

/// A fresh stock of a material `size` large on the grid of a list that
/// stands it on its front edge: the finest the list allows.
fn fresh(size: [f64; 3]) -> Workpiece {
    let grid = Grid::of_lies(size, [front()]);
    let map = grid.block();
    Workpiece { owner: vec![0; map.z.len()], map, cut_by: Vec::new(), bodies: Vec::new(), aside: None }
}

/// Cuts the face up with `segments` as the timeline does.
fn cut(stock: &mut Workpiece, size: [f64; 3], segments: &[Segment]) {
    let t = stock.lie().size(size)[2];
    simulate_segments(&mut stock.map, segments, &tools(), t);
    let whole = Window { x0: 0, y0: 0, w: stock.map.nx, h: stock.map.ny };
    stock.after_cut(Some(whole));
}

/// The bytes the views of a stock hold: each view's heights and its bytes
/// of whose material and who cut, the underside and what is kept beside it,
/// and the thinned copies.
fn held(stock: &Workpiece) -> usize {
    let own = stock.map.z.len() * 4 + stock.owner.len() + stock.cut_by.len();
    let Some(aside) = &stock.aside else {
        return own;
    };
    let views: usize = aside.views.iter().map(|v| v.map.z.len() * 4 + v.owner.len() + v.cut_by.len()).sum();
    let sides: usize = aside.sides.iter().flat_map(|s| s.iter()).map(|s| s.heights.len() * 4).sum();
    own + views + aside.under.len() * 4 + aside.glued.len() * 4 + aside.glued_by.len() + aside.shown.len() * 4 + sides
}

/// What a turn onto the front edge and the turn back took: cold, of the
/// fresh stock, and after pockets from above and holes from the edge; with
/// the cells of the largest face and the bytes the views hold.
struct Took {
    cells: usize,
    cold: Duration,
    cold_back: Duration,
    onto: Duration,
    back: Duration,
    bytes: usize,
}

fn took(size: [f64; 3]) -> Took {
    let [w, h, t] = size;
    let stride = 1;
    let mut stock = fresh(size);
    let cells = stock.map.z.len().max({
        let n = crate::sheet::Block::of(size, stock.map.cell).lying(front()).n;
        n[0] * n[1]
    });
    // Cold: the fresh stock onto the edge and back.
    let mut cold = stock.clone();
    let start = Instant::now();
    cold.turn(front(), size, stride);
    let cold_onto = start.elapsed();
    let start = Instant::now();
    cold.turn(Lie::FIRST, size, stride);
    let cold_back = start.elapsed();
    // Pockets from above, some through to the front edge.
    for k in 0..6 {
        let x = w * (k as f64 + 0.5) / 6.0;
        cut(&mut stock, size, &slot([x, -2.0], [x, h * 0.4], t * 0.3));
        cut(&mut stock, size, &slot([x - 5.0, h * 0.6], [x + 5.0, h * 0.9], t * 0.5));
    }
    let start = Instant::now();
    stock.turn(front(), size, stride);
    let onto = start.elapsed();
    // Holes from the edge, some inside the thickness, some out of a face.
    for k in 0..8 {
        let x = w * (k as f64 + 0.5) / 8.0;
        let across = stock.map.ny as f64 * stock.map.cell;
        let y = across * [0.5, 0.05, 0.95, 0.3][k % 4];
        cut(&mut stock, size, &slot([x, y], [x + 3.0, y], (h * 0.5).min(60.0)));
    }
    let start = Instant::now();
    stock.turn(Lie::FIRST, size, stride);
    let back = start.elapsed();
    Took { cells, cold: cold_onto, cold_back, onto, back, bytes: held(&stock) }
}

/// The plate and the bar, measured: run in release with `--ignored`.
#[test]
#[ignore = "a measurement, run by hand in release"]
fn time_a_turn_onto_an_edge() {
    for size in [[300.0, 200.0, 20.0], [92.0, 92.0, 200.0]] {
        let t = took(size);
        println!(
            "{size:?}: {} cells on the largest face; cold onto the edge {:?}, back {:?}; after cuts onto the edge {:?}, back {:?}; the views hold {:.1} MB",
            t.cells,
            t.cold,
            t.cold_back,
            t.onto,
            t.back,
            t.bytes as f64 / 1e6
        );
    }
}

/// A turn onto an edge and back on the plate, at the finest grid, after
/// pockets from above and holes from the edge, stays well within a few
/// seconds even in a debug build.
#[test]
fn a_turn_onto_an_edge_of_a_plate_is_quick() {
    let t = took([300.0, 200.0, 20.0]);
    assert!(t.cells > 1_500_000, "{}", t.cells);
    for (what, took) in [("cold onto", t.cold), ("cold back", t.cold_back), ("onto", t.onto), ("back", t.back)] {
        assert!(took < Duration::from_secs(LIMIT), "{what}: {took:?}");
    }
}

/// Seconds a turn may take in that test.
const LIMIT: u64 = 5;
