//! What the runs of the columns ([`crate::views::runs`]) take to make and to
//! hold, on the plate and the bar of [`super::edge_time`]: the turn down from
//! the front edge after holes into it, and the runs' part of it. Measured by
//! hand, in release:
//!
//! `cargo test -p inlay-core --release --lib -- --ignored --nocapture time_the_runs`

use std::time::Instant;

use super::*;
use crate::against::Grid;
use crate::gcode::Segment;
use crate::sheet::Block;
use crate::sim::simulate_segments;
use crate::views::cubes::{page_lie, Cubes};
use crate::views::runs::Runs;

#[test]
#[ignore = "a measurement, run by hand in release"]
fn time_the_runs() {
    let front = page_lie(Face::Front);
    for (size, deep) in [([300.0, 200.0, 20.0], 60.0), ([300.0, 200.0, 20.0], 210.0), ([92.0, 92.0, 200.0], 60.0)] {
        let map = Grid::of_lies(size, [front]).block();
        let (cell, mut stock) = (map.cell, Workpiece { owner: vec![0; map.z.len()], map, cut_by: Vec::new(), bodies: Vec::new(), aside: None });
        stock.turn(front, size, 1);
        let tools = HashMap::from([(1, crate::tools::fixtures::end_mill())]);
        let mut segments = Vec::new();
        for k in 0..24 {
            let (x, y) = (size[0] * (k as f64 + 0.5) / 24.0, size[2] * [0.5, 0.05, 0.95, 0.3][k % 4]);
            segments.push(Segment { from: [x, y, 2.0], to: [x, y, -deep], rapid: false, feed: 300.0, tool: 1, rpm: 10000, line: 1, turns: None });
        }
        simulate_segments(&mut stock.map, &segments, &tools, size[1]);
        let whole = Window { x0: 0, y0: 0, w: stock.map.nx, h: stock.map.ny };
        stock.after_cut(Some(whole));
        let cubes = Cubes::of(Block::of(size, cell), size, [(front, stock.map.z.as_slice())]);
        let start = Instant::now();
        let runs = Runs::of(&cubes, Lie::FIRST).unwrap();
        let alone = start.elapsed();
        let start = Instant::now();
        stock.turn(Lie::FIRST, size, 1);
        let turn = start.elapsed();
        assert_eq!(stock.runs(), Some(&runs));
        let (columns, bytes) = runs.held();
        println!("{size:?}, holes {deep} deep: {} cells, the turn {turn:?}, of it the runs {alone:?}; {columns} columns with runs, {:.2} MB", stock.map.z.len(), bytes as f64 / 1e6);
    }
}
