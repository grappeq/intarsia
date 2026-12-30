//! How low a step's moves take each cell: the cells a move cannot lower are
//! passed over, and every depth is what it is with none passed over.

use std::collections::HashMap;

use crate::against::Window;
use crate::between::web::depths;
use crate::gcode::Segment;
use crate::sheet::middle;
use crate::sim::ToolProfile;
use crate::tools::{Tool, ToolKind};

/// Every move worked out over every cell.
fn plain(segments: &[Segment], tools: &HashMap<u32, Tool>, window: Window, cell: f64, start: [f64; 2]) -> Vec<f32> {
    let mut out = vec![f32::INFINITY; window.w * window.h];
    for s in segments {
        let tool = ToolProfile::of(&tools[&s.tool]);
        let (dx, dy, dz) = (s.to[0] - s.from[0], s.to[1] - s.from[1], s.to[2] - s.from[2]);
        for (k, at) in out.iter_mut().enumerate() {
            let (cx, cy) = (middle(start[0], cell, window.x0 + k % window.w), middle(start[1], cell, window.y0 + k / window.w));
            let (ex, ey) = (s.from[0] - cx, s.from[1] - cy);
            if let Some(z) = tool.lowest_over(dx * dx + dy * dy, 2.0 * (ex * dx + ey * dy), ex * ex + ey * ey, s.from[2], dz) {
                *at = at.min(z as f32);
            }
        }
    }
    out
}

/// Numbers from a fixed seed, below `n`.
struct Dice(u64);

impl Dice {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % n
    }

    fn of(&mut self, all: &[f64]) -> f64 {
        all[self.below(all.len() as u64) as usize]
    }
}

fn tools() -> HashMap<u32, Tool> {
    let tool = |kind, diameter, tip: Option<f64>, angle: Option<f64>, corner: Option<f64>| {
        let mut tool = Tool::new("t", kind, diameter);
        (tool.tip_diameter, tool.tip_angle, tool.corner_radius) = (tip, angle, corner);
        tool
    };
    // Radii of whole and half cells among them, so that a cell's middle
    // comes to lie on the very edge of a tool.
    HashMap::from([
        (1, tool(ToolKind::FlatEnd, 3.0, None, None, None)),
        (2, tool(ToolKind::FlatEnd, 3.175, None, None, None)),
        (3, tool(ToolKind::BallEnd, 4.0, None, None, None)),
        (4, tool(ToolKind::VBit, 6.0, Some(0.0), Some(60.0), None)),
        (5, tool(ToolKind::VBit, 5.0, Some(1.0), Some(90.0), None)),
        (6, tool(ToolKind::Drill, 3.0, None, Some(118.0), None)),
        (7, tool(ToolKind::CornerRound, 8.0, Some(2.0), None, Some(2.0))),
        (8, tool(ToolKind::ThreadMill, 5.0, None, None, None)),
    ])
}

/// `count` moves of the tools `of`, one on from the other: level, down and up
/// slopes, straight down, and some of no length. On whole and half cells for
/// one `fine`, else to a thousandth, as a file has them.
fn moves(dice: &mut Dice, of: &[u32], count: usize, fine: bool) -> Vec<Segment> {
    // The same few heights over and over, as passes have them, of which
    // single precision holds few, and one a hair under another.
    let heights = [-0.1, -0.3, -0.7, -0.7, -0.7, -1.1, -1.100_000_000_1, -2.0, -3.3, 0.0];
    let place = |dice: &mut Dice| if fine { dice.below(20_000) as f64 / 1000.0 - 2.0 } else { dice.below(80) as f64 * 0.25 - 2.0 };
    let mut at = [5.0, 5.0, 0.0];
    (0..count)
        .map(|k| {
            let from = at;
            match dice.below(8) {
                0 => at[2] = dice.of(&heights),
                1 => at = [place(dice), place(dice), dice.of(&heights)],
                2 => {}
                3 => at[0] = place(dice),
                4 => at[1] = place(dice),
                _ => (at[0], at[1]) = (place(dice), place(dice)),
            }
            Segment { from, to: at, rapid: false, feed: 500.0, tool: of[k % of.len()], rpm: 10_000, line: k as u32 + 1, turns: None }
        })
        .collect()
}

/// If this fails, what is left between two sides is counted against moves
/// that did not leave it, or a warning of a web is not given.
#[test]
fn a_cell_passed_over_is_one_the_move_does_not_lower() {
    let (tools, mut dice) = (tools(), Dice(11));
    let mut lowered = 0;
    for round in 0..60 {
        let own = [round % 8 + 1];
        let all = [1, 2, 3, 4, 5, 6, 7, 8];
        let segments = moves(&mut dice, if round % 3 == 0 { &all } else { &own }, 40, round % 2 == 0);
        let (cell, start) = ([0.5, 0.25, 0.3][round as usize % 3], [[0.0, 0.0], [-1.25, 0.1]][round as usize / 2 % 2]);
        let window = Window { x0: 3, y0: 5, w: 40, h: 33 };
        let found = depths(&segments, &tools, window, cell, start);
        assert_eq!(found, plain(&segments, &tools, window, cell, start), "round {round}");
        lowered += found.iter().filter(|z| z.is_finite()).count();
    }
    assert!(lowered > 20_000, "{lowered}");
}

/// Far from the origin and along moves of metres, where the sums round off
/// the most.
#[test]
fn a_cell_far_out_is_passed_over_no_sooner() {
    let tools = tools();
    let start = [4_000.1, -7_000.3];
    let window = Window { x0: 2, y0: 2, w: 30, h: 30 };
    let mut dice = Dice(5);
    for tool in 1..=8 {
        let segments: Vec<Segment> = (0..40)
            .map(|k| {
                let mut end = |far: f64| [start[0] + 5.0 + far * (dice.below(2001) as f64 / 1000.0 - 1.0), start[1] + 5.0 + far * (dice.below(2001) as f64 / 1000.0 - 1.0), -0.1 * dice.below(30) as f64];
                Segment { from: end(3_000.0), to: end(8.0), rapid: k % 5 == 0, feed: 500.0, tool, rpm: 10_000, line: k + 1, turns: None }
            })
            .collect();
        assert_eq!(depths(&segments, &tools, window, 0.35, start), plain(&segments, &tools, window, 0.35, start), "tool {tool}");
    }
}
