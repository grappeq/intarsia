//! A bar cut at fixed angles and while it turns, each stock held to places
//! worked out by hand and to a slow reckoning: the bar as points, each asked
//! whether a cut at a fixed angle, or the tool as the bar turned, took it.

use std::collections::HashMap;

use super::super::tests::{at, bit_for_bit, flat, round_bar, same};
use super::*;
use crate::against::Window;
use crate::around::tests::slow::Slow;
use crate::around::Stroke;
use crate::gcode::Segment;
use crate::sim::{simulate_segments, HeightMap, ToolProfile};
use crate::tools::fixtures::end_mill;
use crate::turn::Lying;
use crate::views::tests::walk::drawn::seen;
use crate::views::walk::View;
use crate::views::Shape;

mod between;
mod held;
mod list;
mod places;
mod time;

/// A bar taken through cuts of both kinds, and beside it what is truly gone:
/// each direction's own cuts on a fresh bar, and every stretch that turned.
#[derive(Clone)]
struct Bar {
    stock: Workpiece,
    section: Shape,
    size: [f64; 3],
    cell: f64,
    cuts: Vec<View>,
    turned: Vec<(ToolProfile, Vec<Stroke>)>,
}

impl Bar {
    fn new(section: Shape, len: f64, cell: f64) -> Bar {
        let size = match section {
            Shape::Rectangular { deep, thick } => [len, deep, thick],
            Shape::Round { diameter } => [len, diameter, diameter],
        };
        Bar { stock: Workpiece::first_by_angle(section, size, cell, false, 1), section, size, cell, cuts: Vec::new(), turned: Vec::new() }
    }

    fn fresh(&self, degrees: f64) -> View {
        crate::views::walk::Bar { len: self.size[0], cell: self.cell, section: self.section }.fresh(degrees)
    }

    fn up(&self) -> f64 {
        self.stock.lying().angle().unwrap().degrees()
    }

    fn turn(&mut self, degrees: f64) {
        self.stock.turn_to(Lying::at(at(degrees)), self.size, 1);
    }

    /// Cuts from `a` to `b` with the 3.175 mm bit at the angle up, X along the
    /// bar and Y across from the axis, its floor `floor` over the axis.
    fn slot(&mut self, a: [f64; 2], b: [f64; 2], floor: f64) {
        let angle = self.up();
        let [wide, high] = self.section.seen(angle);
        let moves = |shift: f64| -> Vec<Segment> {
            let p = |[x, y]: [f64; 2], z: f64| [x, y + shift, z];
            let feed = |from, to| Segment { from, to, rapid: false, feed: 300.0, tool: 1, rpm: 10000, line: 1, turns: None };
            let low = floor - high / 2.0;
            vec![feed(p(a, 2.0), p(a, low)), feed(p(a, low), p(b, low)), feed(p(b, low), p(b, 2.0))]
        };
        let tools = HashMap::from([(1, end_mill())]);
        simulate_segments(&mut self.stock.map, &moves(wide / 2.0), &tools, high + 5.0);
        let whole = Window { x0: 0, y0: 0, w: self.stock.map.nx, h: self.stock.map.ny };
        self.stock.after_cut(Some(whole));
        if self.cuts.iter().all(|view| view.angle != angle) {
            self.cuts.push(self.fresh(angle));
        }
        let view = self.cuts.iter_mut().find(|view| view.angle == angle).unwrap();
        simulate_segments(&mut view.map, &moves(0.0), &tools, high + 5.0);
    }

    /// Gives a stretch that turns to the round stock, as a list is to.
    fn round(&mut self, tool: &ToolProfile, strokes: &[Stroke]) {
        let mut round = self.stock.round_stock().unwrap();
        let mut cutting = round.cutting();
        for stroke in strokes {
            cutting.cut(tool, stroke);
        }
        self.stock.put_round_aside(round, 1);
        self.turned.push((tool.clone(), strokes.to_vec()));
    }

    /// The stock seen at an angle, its rows counted from the axis.
    fn seen(&self, degrees: f64) -> View {
        let map = self.stock.seen_at(at(degrees)).unwrap().map;
        let mut view = self.fresh(degrees);
        assert_eq!((view.map.nx, view.map.ny), (map.nx, map.ny));
        view.map.z = map.z;
        view
    }

    /// How far above the axis the stock is said to stand, turned to `degrees`,
    /// at `x` along the bar and `y` across from the axis.
    fn top(&self, degrees: f64, x: f64, y: f64) -> f64 {
        f64::from(self.seen(degrees).map.sample(x, y).unwrap()) + self.section.seen(degrees)[1] / 2.0
    }

    fn uncut(&self, degrees: f64, x: f64, y: f64) -> f64 {
        Bar::new(self.section, self.size[0], self.cell).top(degrees, x, y)
    }

    /// The round stock as it would come up now.
    fn around(&self) -> Around {
        self.stock.round_stock().unwrap().stock().clone()
    }
}

/// The tool standing at `tip` while the bar turns.
fn turn_under(tip: [f64; 3], from: f64, to: f64) -> Stroke {
    Stroke { from: tip, to: tip, turned: [from, to] }
}
