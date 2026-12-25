//! A stock taken through turns and cuts of our own, the timeline's way, beside
//! the material the cuts leave worked out point by point: for the tests of
//! what a column holds once an edge has been cut ([`crate::views::runs`],
//! [`crate::between::stands`]).

use std::collections::HashMap;

use crate::against::Window;
use crate::gcode::Segment;
use crate::sheet::Block;
use crate::sim::{simulate_segments, HeightMap};
use crate::timeline::Workpiece;
use crate::turn::{Face, Lie};

/// The cubes of these tests, mm: coarse, so that the debug build is quick.
pub(crate) const CELL: f64 = 0.5;

/// A plate of whole cells, and one off them along every axis.
pub(crate) const SIZES: [[f64; 3]; 2] = [[60.0, 40.0, 12.0], [60.02, 40.03, 12.01]];

pub(crate) const EDGES: [Face; 4] = [Face::Front, Face::Back, Face::Left, Face::Right];

/// The end mill's radius.
pub(crate) const R: f64 = 3.175 / 2.0;

fn feed(from: [f64; 3], to: [f64; 3]) -> Segment {
    Segment { from, to, rapid: false, feed: 300.0, tool: 1, rpm: 10000, line: 1, turns: None }
}

/// A place of the material as it first lay, in the frame of `lie`, as
/// [`Lie::point`] has it.
pub(crate) fn place(lie: Lie, size: [f64; 3], p: [f64; 3]) -> [f64; 3] {
    let (m, [w, h, t], s) = (lie.rotation(), size, lie.size(size));
    let c = [p[0] - w / 2.0, p[1] - h / 2.0, p[2] + t / 2.0];
    let r = |k: usize| (0..3).map(|j| f64::from(m[k][j]) * c[j]).sum::<f64>();
    [r(0) + s[0] / 2.0, r(1) + s[1] / 2.0, r(2) - s[2] / 2.0]
}

/// A place on a face of the material as it first lay: on an edge, `along`
/// mm along it and `down` below the face first up; on the face first up or
/// underneath, at `along`, `down` across and up.
pub(crate) fn on(face: Face, [w, h, t]: [f64; 3], [along, down]: [f64; 2]) -> [f64; 3] {
    match face {
        Face::Front => [along, 0.0, -down],
        Face::Back => [along, h, -down],
        Face::Left => [0.0, along, -down],
        Face::Right => [w, along, -down],
        Face::Top => [along, down, 0.0],
        Face::Bottom => [along, down, -t],
    }
}

/// How far in from an edge a point seen from above lies, and how far along
/// it.
pub(crate) fn from_edge(face: Face, [w, h, _]: [f64; 3], [x, y]: [f64; 2]) -> [f64; 2] {
    match face {
        Face::Front => [y, x],
        Face::Back => [h - y, x],
        Face::Left => [x, y],
        _ => [w - x, y],
    }
}

/// The stock, and each face's cuts on a fresh block of its own, in the lie
/// the face was first cut in.
#[derive(Clone)]
pub(crate) struct Stood {
    pub size: [f64; 3],
    pub stock: Workpiece,
    alone: Vec<(Lie, HeightMap)>,
}

impl Stood {
    pub(crate) fn new(size: [f64; 3]) -> Stood {
        let n = Block::of(size, CELL).n;
        let map = HeightMap::on(CELL, n[0], n[1]);
        Stood { size, stock: Workpiece { owner: vec![0; map.z.len()], map, cut_by: Vec::new(), bodies: Vec::new(), aside: None }, alone: Vec::new() }
    }

    pub(crate) fn turn(&mut self, lie: Lie) {
        assert!(self.stock.turn(lie, self.size, 1).is_empty(), "{lie:?}");
    }

    /// Cuts into the face up along `path`, places of it as [`on`] takes
    /// them, each with its depth below it.
    pub(crate) fn cut(&mut self, path: &[([f64; 2], f64)]) {
        let lie = self.stock.lie();
        let s = lie.size(self.size);
        let points: Vec<[f64; 3]> = path
            .iter()
            .map(|&(at, deep)| {
                let [x, y, z] = place(lie, self.size, on(lie.up(), self.size, at));
                assert!(z.abs() < 1e-9, "{at:?} is on the face up");
                [x, y, -deep]
            })
            .collect();
        let mut segments = vec![feed([points[0][0], points[0][1], 2.0], points[0])];
        segments.extend(points.windows(2).map(|p| feed(p[0], p[1])));
        let tools = HashMap::from([(1, crate::tools::fixtures::end_mill())]);
        simulate_segments(&mut self.stock.map, &segments, &tools, s[2]);
        let whole = Window { x0: 0, y0: 0, w: self.stock.map.nx, h: self.stock.map.ny };
        self.stock.after_cut(Some(whole));
        if !self.alone.iter().any(|(l, _)| l.up() == lie.up()) {
            let lying = Block::of(self.size, CELL).lying(lie);
            self.alone.push((lie, HeightMap { start: lying.start, ..HeightMap::on(CELL, lying.n[0], lying.n[1]) }));
        }
        let (l, map) = self.alone.iter_mut().find(|(l, _)| l.up() == lie.up()).unwrap();
        assert_eq!(*l, lie, "each face is cut in one lie here");
        simulate_segments(map, &segments, &tools, s[2]);
    }

    /// Cuts a hole straight into the face up.
    pub(crate) fn hole(&mut self, at: [f64; 2], deep: f64) {
        self.cut(&[(at, deep)]);
    }

    /// Whether a place of the material as it first lay holds material by the
    /// cuts: it lies under every face's surface.
    pub(crate) fn material(&self, p: [f64; 3]) -> bool {
        self.alone.iter().all(|(lie, m)| {
            let q = place(*lie, self.size, p);
            let i = (((q[0] - m.start[0]) / CELL).floor().max(0.0) as usize).min(m.nx - 1);
            let j = (((q[1] - m.start[1]) / CELL).floor().max(0.0) as usize).min(m.ny - 1);
            q[2] <= f64::from(m.z[j * m.nx + i]) + 1e-9
        })
    }

    /// The heights of the column of cell `i`, `j` of the stock as it lies, a
    /// quarter of a cell apart from the top, each with whether any material
    /// stands there across the cell: at its middle and a hair in from its
    /// sides.
    pub(crate) fn column(&self, i: usize, j: usize) -> Vec<(f64, bool)> {
        let lie = self.stock.lie();
        let (s, back, start) = (lie.size(self.size), lie.inverse(), self.stock.map.start);
        let step = CELL / 4.0;
        let across = [1e-4, 0.5, 1.0 - 1e-4];
        (0..(s[2] / step).ceil() as usize)
            .map(|k| {
                let h = (-(k as f64 + 0.5) * step).max(-s[2] + 1e-6);
                let any = across.iter().flat_map(|&fx| across.map(|fy| (fx, fy))).any(|(fx, fy)| {
                    let x = (start[0] + (i as f64 + fx) * CELL).clamp(1e-6, s[0] - 1e-6);
                    let y = (start[1] + (j as f64 + fy) * CELL).clamp(1e-6, s[1] - 1e-6);
                    self.material(place(back, s, [x, y, h]))
                });
                (h, any)
            })
            .collect()
    }

    /// The cell of the stock as it lies over a place of the material.
    pub(crate) fn cell(&self, p: [f64; 3]) -> usize {
        let q = place(self.stock.lie(), self.size, p);
        let map = &self.stock.map;
        map.row_of(q[1]).floor() as usize * map.nx + map.column_of(q[0]).floor() as usize
    }

    /// The middle of cell `c` of the stock as it lies, seen from above as
    /// the material first lay.
    pub(crate) fn first(&self, c: usize) -> [f64; 2] {
        let (lie, map) = (self.stock.lie(), &self.stock.map);
        let [x, y] = map.centre(c % map.nx, c / map.nx);
        let [x, y, _] = place(lie.inverse(), lie.size(self.size), [x, y, 0.0]);
        [x, y]
    }
}
