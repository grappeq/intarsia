//! How far a bit must stick out of its holder for the holder, and the
//! spindle above it, to keep off the stock as the file runs.
//!
//! Every move, rapids as well as cuts, is looked at before it cuts: wood
//! within the holder's radius of the tool's axis anywhere along the move must
//! stay [`CLEARANCE`] under the holder's underside while the tip is at the
//! lowest it gets on that move. The geometry is that of
//! [`HeightMap::rubbed`]: the nearest the axis comes to each cell's centre.

use std::collections::HashMap;

use super::HeightMap;
use crate::toolpath::P3;

/// How far the holder and the spindle are kept above the wood, mm.
pub const CLEARANCE: f64 = 1.0;

/// Cells along each side of a block whose highest cell is kept, to pass over
/// wood far below the holder without looking at each of its cells.
const BLOCK: usize = 16;

/// Moves between two countings of the highest the stock stands, where it may
/// ask for one: often enough to follow a facing down, seldom enough that
/// counting it, every block's highest, costs little a move.
const RECOUNT: usize = 256;

/// The holder as the simulation sees it: a cylinder round the tool's axis,
/// and above it a wider one, the spindle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Holder {
    pub radius: f64,
    /// The holder's height and the spindle's radius, where the spindle is
    /// wider than the holder; `None` where only the holder can touch.
    pub spindle: Option<(f64, f64)>,
}

/// The least a tool must stick out of the holder over a stretch of moves,
/// mm, and the line of the move that asks it. 0 where no wood comes near.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Least {
    pub tool: u32,
    pub least: f64,
    pub line: u32,
}

/// The least stick-out of each tool so far, while a stretch of moves is cut.
pub(crate) struct Holding {
    holder: Holder,
    /// How far from the axis wood can touch: the holder's radius, or the
    /// spindle's where it is wider.
    reach: f64,
    /// The highest the stock stands anywhere. Heights never rise while a
    /// stretch is cut, so it stays above all of it; counted again from the
    /// blocks now and then, as the stock is cut lower.
    highest: f64,
    /// Moves since it was last counted.
    since: usize,
    /// The highest cell of each block, blocks row by row; `stale` where a
    /// move may have cut it since, to be looked at again when it is asked.
    blocks_x: usize,
    tops: Vec<f32>,
    stale: Vec<bool>,
    /// By tool number: its least so far, and the line that asked it.
    least: HashMap<u32, (f64, u32)>,
}

impl Holding {
    pub(crate) fn new(map: &HeightMap, holder: Holder) -> Self {
        let reach = holder.spindle.map_or(holder.radius, |(_, r)| r.max(holder.radius));
        let blocks_x = map.nx.div_ceil(BLOCK);
        let blocks_y = map.ny.div_ceil(BLOCK);
        let mut holding = Holding {
            holder,
            reach,
            highest: f64::NEG_INFINITY,
            since: 0,
            blocks_x,
            tops: vec![f32::NEG_INFINITY; blocks_x * blocks_y],
            stale: vec![true; blocks_x * blocks_y],
            least: HashMap::new(),
        };
        holding.recount(map);
        holding
    }

    /// Counts the highest the stock stands anew, from every block's highest.
    fn recount(&mut self, map: &HeightMap) {
        self.highest = f64::NEG_INFINITY;
        for k in 0..self.tops.len() {
            self.refresh(map, k);
            self.highest = self.highest.max(self.tops[k] as f64);
        }
        self.since = 0;
    }

    /// Takes in a move of `tool`, of `radius`, from `from` to `to`, line
    /// `line` of the file, before it cuts.
    pub(crate) fn before(&mut self, map: &HeightMap, tool: u32, radius: f64, from: P3, to: P3, line: u32) {
        let lowest = from[2].min(to[2]);
        let running = self.least.entry(tool).or_insert((0.0, line)).0;
        self.since += 1;
        // Only wood higher than this can ask more of the tool than it has.
        let floor = running + lowest - CLEARANCE;
        if self.highest > floor && self.since >= RECOUNT {
            self.recount(map);
        }
        if self.highest > floor {
            self.measure(map, tool, from, to, line);
        }
        // What the move cuts is looked at again when it is next asked.
        let (x0, y0, x1, y1) = self.cells(map, from, to, radius + map.cell);
        for by in y0 / BLOCK..y1.div_ceil(BLOCK) {
            for bx in x0 / BLOCK..x1.div_ceil(BLOCK) {
                self.stale[by * self.blocks_x + bx] = true;
            }
        }
    }

    /// The least of each tool that moved, by tool number.
    pub(crate) fn leasts(self) -> Vec<Least> {
        let mut all: Vec<Least> = self
            .least
            .into_iter()
            .map(|(tool, (least, line))| Least { tool, least, line })
            .collect();
        all.sort_by_key(|l| l.tool);
        all
    }

    /// The cells within `r` of the move's box: `[x0, x1)` and `[y0, y1)`.
    fn cells(&self, map: &HeightMap, from: P3, to: P3, r: f64) -> (usize, usize, usize, usize) {
        if from[0].max(to[0]) + r < 0.0 || from[1].max(to[1]) + r < 0.0 {
            return (0, 0, 0, 0);
        }
        let low = |v: f64| ((v - r) / map.cell).floor().max(0.0) as usize;
        let x0 = low(from[0].min(to[0])).min(map.nx);
        let y0 = low(from[1].min(to[1])).min(map.ny);
        let x1 = (((from[0].max(to[0]) + r) / map.cell).ceil().min(map.nx as f64)) as usize;
        let y1 = (((from[1].max(to[1]) + r) / map.cell).ceil().min(map.ny as f64)) as usize;
        (x0, y0, x1.max(x0), y1.max(y0))
    }

    fn refresh(&mut self, map: &HeightMap, block: usize) {
        if !self.stale[block] {
            return;
        }
        let (bx, by) = (block % self.blocks_x, block / self.blocks_x);
        let mut top = f32::NEG_INFINITY;
        for iy in by * BLOCK..((by + 1) * BLOCK).min(map.ny) {
            let row = &map.z[iy * map.nx..(iy + 1) * map.nx];
            for &z in &row[bx * BLOCK..((bx + 1) * BLOCK).min(map.nx)] {
                top = top.max(z);
            }
        }
        self.tops[block] = top;
        self.stale[block] = false;
    }

    fn measure(&mut self, map: &HeightMap, tool: u32, from: P3, to: P3, line: u32) {
        let lowest = from[2].min(to[2]);
        let (mut most, mut at) = self.least[&tool];
        let (x0, y0, x1, y1) = self.cells(map, from, to, self.reach);
        let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
        let a = dx * dx + dy * dy;
        let (r, spindle) = (self.holder.radius, self.holder.spindle);
        for by in y0 / BLOCK..y1.div_ceil(BLOCK) {
            for bx in x0 / BLOCK..x1.div_ceil(BLOCK) {
                let block = by * self.blocks_x + bx;
                self.refresh(map, block);
                if self.tops[block] as f64 <= most + lowest - CLEARANCE {
                    continue;
                }
                for iy in (by * BLOCK).max(y0)..((by + 1) * BLOCK).min(y1) {
                    for ix in (bx * BLOCK).max(x0)..((bx + 1) * BLOCK).min(x1) {
                        let height = map.z[iy * map.nx + ix] as f64;
                        // What the holder would ask of it, and the spindle less.
                        let over = height - lowest + CLEARANCE;
                        if over <= most {
                            continue;
                        }
                        let [cx, cy] = map.centre(ix, iy);
                        // The nearest the axis comes to the cell along the move.
                        let (ex, ey) = (from[0] - cx, from[1] - cy);
                        let t = if a > 0.0 {
                            (-(ex * dx + ey * dy) / a).clamp(0.0, 1.0)
                        } else {
                            0.0
                        };
                        let (nx, ny) = (ex + t * dx, ey + t * dy);
                        let d = (nx * nx + ny * ny).sqrt();
                        let need = if d <= r {
                            over
                        } else {
                            match spindle {
                                Some((holder_height, s)) if d <= s => over - holder_height,
                                _ => continue,
                            }
                        };
                        if need > most {
                            (most, at) = (need, line);
                        }
                    }
                }
            }
        }
        self.least.insert(tool, (most, at));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gcode::interpret;
    use crate::sim::{simulate_segments_held, ToolProfile};
    use crate::tools::fixtures::end_mill;
    use crate::tools::Tool;

    const CELL: f64 = 0.1;

    fn holder(radius: f64) -> Holder {
        Holder { radius, spindle: None }
    }

    /// The least of one tool over `moves` on `map`, each move cut after it is
    /// looked at, as the simulation does.
    fn least_over(map: &mut HeightMap, holder: Holder, moves: &[(P3, P3)]) -> Least {
        let tool = ToolProfile::flat(3.0);
        let mut holding = Holding::new(map, holder);
        for (k, (from, to)) in moves.iter().enumerate() {
            holding.before(map, 1, tool.radius, *from, *to, k as u32 + 1);
            map.cut(&tool, *from, *to);
        }
        holding.leasts()[0]
    }

    /// A pocket `depth` deep, cleared over `[x0, x1]` along X and the whole
    /// of Y, of a map 60 by 40 mm.
    fn cleared(x0: f64, x1: f64, depth: f64) -> HeightMap {
        let mut map = HeightMap::new(60.0, 40.0, CELL);
        let mill = ToolProfile::flat(2.0);
        let mut y = 0.0;
        while y <= 40.0 {
            map.cut(&mill, [x0 + 1.0, y, -depth], [x1 - 1.0, y, -depth]);
            y += 1.0;
        }
        map
    }

    #[test]
    fn a_plunge_into_fresh_stock_asks_its_depth_and_the_clearance() {
        let mut map = HeightMap::new(60.0, 40.0, CELL);
        let least = least_over(&mut map, holder(8.0), &[([30.0, 20.0, 5.0], [30.0, 20.0, -5.0])]);
        assert!((least.least - 6.0).abs() < 1e-6, "{least:?}");
        assert_eq!(least.line, 1);
    }

    #[test]
    fn beside_a_wall_the_wall_counts_and_far_from_it_only_the_floor() {
        // Cleared 5 mm deep from X 0 to 30: the wall stands at X 30.
        let mut map = cleared(0.0, 30.0, 5.0);
        let near = least_over(&mut map.clone(), holder(8.0), &[([25.0, 20.0, 5.0], [25.0, 20.0, -5.0])]);
        assert!((near.least - 6.0).abs() < 1e-6, "{near:?}");
        // 15 mm from the wall the holder, 8 mm in radius, is over the floor alone.
        let far = least_over(&mut map, holder(8.0), &[([15.0, 20.0, 5.0], [15.0, 20.0, -5.0])]);
        assert!(far.least < 5.0, "{far:?}");
        assert!((far.least - 1.0).abs() < 1e-3, "{far:?}");
    }

    #[test]
    fn a_spindle_wider_than_the_holder_counts_above_the_holder() {
        // 30 mm deep from X 0 to 40; the tool at X 30 is 10 mm from the wall.
        let mut map = cleared(0.0, 40.0, 30.0);
        let moves = [([30.0, 20.0, 5.0], [30.0, 20.0, -30.0])];
        let alone = least_over(&mut map.clone(), holder(5.0), &moves);
        assert!((alone.least - 1.0).abs() < 1e-3, "{alone:?}");
        // A spindle 15 mm in radius over a holder 20 mm tall: 30 - 20 + 1.
        let spindle = Holder { radius: 5.0, spindle: Some((20.0, 15.0)) };
        let both = least_over(&mut map.clone(), spindle, &moves);
        assert!((both.least - 11.0).abs() < 1e-3, "{both:?}");
        // As wide as the holder, it asks nothing more: never more than the holder.
        let narrow = Holder { radius: 5.0, spindle: Some((20.0, 5.0)) };
        assert_eq!(least_over(&mut map, narrow, &moves).least, alone.least);
    }

    #[test]
    fn a_rapid_counts_as_a_cut_does_and_the_tools_are_apart() {
        // A hole 6 mm across and 10 deep, which the holder, 8 in radius, is wider than.
        let text = "G90 G94\nG21\nM6 T7\nS12000 M3\nG54\nG0 X20.000 Y20.000\nG0 Z5.000\nG0 Z-9.000\nG0 Z5.000\nM5\nM6 T8\nS12000 M3\nG0 X40.000 Y20.000\nG0 Z1.000\nM5\nG28\nM30\n";
        let mut map = HeightMap::new(60.0, 40.0, CELL);
        map.cut(&ToolProfile::flat(6.0), [20.0, 20.0, -10.0], [20.0, 20.0, -10.0]);
        let tools = HashMap::from([(7, end_mill()), (8, end_mill())]);
        let (problems, _, leasts) =
            simulate_segments_held(&mut map, &interpret(text).unwrap().segments, &tools, 18.0, Some(holder(8.0)));
        assert_eq!(problems, []);
        assert_eq!(leasts.len(), 2);
        assert_eq!((leasts[0].tool, leasts[0].line), (7, 8));
        assert!((leasts[0].least - 10.0).abs() < 1e-6, "{leasts:?}");
        // T8 only goes over the stock, 1 mm above it: it asks nothing.
        assert_eq!((leasts[1].tool, leasts[1].least), (8, 0.0));
    }

    #[test]
    fn nothing_is_worked_out_without_a_holder() {
        let text = "G90 G94\nG21\nM6 T7\nS12000 M3\nG54\nG0 X20.000 Y20.000\nG0 Z5.000\nG1 Z-3.000 F90\nG0 Z5.000\nM5\nG28\nM30\n";
        let tools: HashMap<u32, Tool> = HashMap::from([(7, end_mill())]);
        let segments = interpret(text).unwrap().segments;
        let mut with = HeightMap::new(60.0, 40.0, CELL);
        let mut without = with.clone();
        let held = simulate_segments_held(&mut with, &segments, &tools, 18.0, Some(holder(8.0)));
        let bare = simulate_segments_held(&mut without, &segments, &tools, 18.0, None);
        assert!(bare.2.is_empty());
        assert!((held.2[0].least - 4.0).abs() < 1e-6);
        // The rest is as it was.
        assert_eq!((held.0, held.1, with), (bare.0, bare.1, without));
    }

    /// Every cell looked at, without the blocks or the highest of the map.
    fn brute(map: &mut HeightMap, holder: Holder, moves: &[(P3, P3)]) -> f64 {
        let tool = ToolProfile::flat(3.0);
        let mut most: f64 = 0.0;
        for (from, to) in moves {
            let lowest = from[2].min(to[2]);
            for iy in 0..map.ny {
                for ix in 0..map.nx {
                    let [cx, cy] = map.centre(ix, iy);
                    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
                    let a = dx * dx + dy * dy;
                    let (ex, ey) = (from[0] - cx, from[1] - cy);
                    let t = if a > 0.0 { (-(ex * dx + ey * dy) / a).clamp(0.0, 1.0) } else { 0.0 };
                    let d = (ex + t * dx).hypot(ey + t * dy);
                    let over = map.at(ix, iy) as f64 - lowest + CLEARANCE;
                    if d <= holder.radius {
                        most = most.max(over);
                    } else if let Some((h, s)) = holder.spindle.filter(|(_, s)| d <= *s) {
                        let _ = s;
                        most = most.max(over - h);
                    }
                }
            }
            map.cut(&tool, *from, *to);
        }
        most
    }

    #[test]
    fn what_is_passed_over_never_changes_the_least() {
        // A pocket cleared in steps going down, crossing itself, near and far
        // from its walls, with a spindle wider than the holder.
        let mut moves: Vec<(P3, P3)> = Vec::new();
        for level in 1..=6 {
            let z = -2.0 * level as f64;
            for k in 0..8 {
                let y = 8.0 + 3.0 * k as f64;
                moves.push(([12.0, y, z], [48.0 - 2.0 * level as f64, y + 1.5, z]));
            }
            moves.push(([12.0, 8.0, z + 2.0], [44.0, 30.0, z]));
        }
        moves.push(([30.0, 20.0, 5.0], [30.0, 20.0, -14.0]));
        for holder in [holder(6.0), Holder { radius: 6.0, spindle: Some((8.0, 14.0)) }] {
            let fast = least_over(&mut HeightMap::new(60.0, 40.0, CELL), holder, &moves).least;
            let slow = brute(&mut HeightMap::new(60.0, 40.0, CELL), holder, &moves);
            assert!((fast - slow).abs() < 1e-9, "{holder:?}: {fast} where every cell gives {slow}");
        }
    }

    /// How long a full board takes to simulate with the holder and without,
    /// a board of about 2 million cells faced 1 mm at a time, 6 mm down, and a
    /// pocket 40 mm across cleared 12 mm deep in its middle, a million moves
    /// of 0.5 mm in all: `cargo test --release -p inlay-core
    /// a_full_board_with_the_holder -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn a_full_board_with_the_holder_takes_a_time_that_is_printed() {
        use crate::gcode::Segment;
        let cell = HeightMap::cell_for(300.0, 200.0, 2_000_000.0, 0.05);
        let fresh = HeightMap::new(300.0, 200.0, cell);
        let mut segments: Vec<Segment> = Vec::new();
        fn go(segments: &mut Vec<Segment>, to: P3, rapid: bool) {
            let from = segments.last().map_or([0.0, 0.0, 5.0], |s| s.to);
            let line = segments.len() as u32 + 1;
            segments.push(Segment { from, to, rapid, feed: if rapid { 0.0 } else { 600.0 }, tool: 1, rpm: 12000, line });
        }
        // Back and forth along X, 0.5 mm a move, `across` apart, over a box.
        let rows = |x0: f64, y0: f64, x1: f64, y1: f64, across: f64, z: f64, segments: &mut Vec<Segment>| {
            go(segments, [x0, y0, 5.0], true);
            go(segments, [x0, y0, z], false);
            let mut y = y0;
            let mut forward = true;
            while y <= y1 {
                let n = ((x1 - x0) / 0.5) as usize;
                for k in 1..=n {
                    let x = if forward { x0 + 0.5 * k as f64 } else { x1 - 0.5 * k as f64 };
                    go(segments, [x, y, z], false);
                }
                forward = !forward;
                y += across;
                let x = segments.last().unwrap().to[0];
                go(segments, [x, y, z], false);
            }
            let to = segments.last().unwrap().to;
            go(segments, [to[0], to[1], 5.0], true);
        };
        for level in 1..=6 {
            rows(0.0, 0.0, 300.0, 200.0, 1.0, -(level as f64), &mut segments);
        }
        for level in 1..=6 {
            rows(130.0, 80.0, 170.0, 120.0, 0.4, -6.0 - level as f64, &mut segments);
        }
        let tools = HashMap::from([(1, end_mill())]);
        println!("{} by {} cells, {} moves", fresh.nx, fresh.ny, segments.len());
        for holder in [None, Some(holder(10.0)), Some(Holder { radius: 10.0, spindle: Some((30.0, 25.0)) })] {
            let mut map = fresh.clone();
            let start = std::time::Instant::now();
            let (_, _, leasts) = simulate_segments_held(&mut map, &segments, &tools, 18.0, holder);
            println!("{holder:?}: {:?}, {leasts:?}", start.elapsed());
        }
    }
}
