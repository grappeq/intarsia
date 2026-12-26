//! What is asked of each tool, held against a holder that looks at every
//! block afresh and passes over none for where it lies.

use super::*;
use crate::sim::ToolProfile;
use crate::tools::fixtures::end_mill;

/// [`Holding::before`] as it was before blocks were passed over for lying out
/// of reach or being known low enough. The reference; it stays as it is.
fn before_plainly(holding: &mut Holding, map: &HeightMap, tool: u32, radius: f64, from: P3, to: P3, line: u32) {
    let lowest = from[2].min(to[2]);
    let running = holding.least.entry(tool).or_insert((0.0, line)).0;
    holding.since += 1;
    let floor = running + lowest - CLEARANCE;
    if holding.highest > floor && holding.since >= RECOUNT {
        holding.recount(map);
    }
    if holding.highest > floor {
        measure_plainly(holding, map, tool, from, to, line);
    }
    let (x0, y0, x1, y1) = holding.cells(map, from, to, radius + map.cell);
    for by in y0 / BLOCK..y1.div_ceil(BLOCK) {
        for bx in x0 / BLOCK..x1.div_ceil(BLOCK) {
            holding.stale[by * holding.blocks_x + bx] = true;
        }
    }
}

fn measure_plainly(holding: &mut Holding, map: &HeightMap, tool: u32, from: P3, to: P3, line: u32) {
    let lowest = from[2].min(to[2]);
    let (mut most, mut at) = holding.least[&tool];
    let (r, spindle, reach) = holding.radii(tool);
    let (x0, y0, x1, y1) = holding.cells(map, from, to, reach);
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    let a = dx * dx + dy * dy;
    for by in y0 / BLOCK..y1.div_ceil(BLOCK) {
        for bx in x0 / BLOCK..x1.div_ceil(BLOCK) {
            let block = by * holding.blocks_x + bx;
            holding.refresh(map, block);
            if holding.tops[block] as f64 <= most + lowest - CLEARANCE {
                continue;
            }
            for iy in (by * BLOCK).max(y0)..((by + 1) * BLOCK).min(y1) {
                for ix in (bx * BLOCK).max(x0)..((bx + 1) * BLOCK).min(x1) {
                    let height = map.z[iy * map.nx + ix] as f64;
                    let over = height - lowest + CLEARANCE;
                    if over <= most {
                        continue;
                    }
                    let [cx, cy] = map.centre(ix, iy);
                    let (ex, ey) = (from[0] - cx, from[1] - cy);
                    let t = if a > 0.0 { (-(ex * dx + ey * dy) / a).clamp(0.0, 1.0) } else { 0.0 };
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
    holding.least.insert(tool, (most, at));
}

/// Numbers from 0 to 1 that are the same every time.
fn drawn() -> impl FnMut() -> f64 {
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Files going up and down a wavy surface left in steps, in short moves with
/// long ones, plunges and rapids between them, of two tools, one of them off
/// the map's edges: after every move the least and its line are as before, to
/// the bit.
#[test]
fn what_each_tool_is_asked_is_as_it_was_to_the_bit() {
    let mut next = drawn();
    let mut thick = end_mill();
    thick.shank_diameter = 9.0;
    let tools = HashMap::from([(1, end_mill()), (2, thick)]);
    let holders = [
        Holder { radius: 4.0, spindle: None },
        Holder { radius: 6.0, spindle: Some((5.0, 13.0)) },
        Holder { radius: 3.0, spindle: Some((1.5, 7.0)) },
        // The spindle narrower than the holder a thick shank makes.
        Holder { radius: 2.0, spindle: Some((2.0, 3.0)) },
    ];
    let mut raised = 0;
    for (k, holder) in holders.into_iter().enumerate() {
        let start = if k % 2 == 0 { [0.0, 0.0] } else { [-4.21, 7.63] };
        let surface = |x: f64, y: f64| -5.0 + 2.4 * (x / 5.0).sin() + 2.4 * (y / 6.0 + x / 17.0).sin();
        let mut map = HeightMap { start, ..HeightMap::new(50.0, 35.0, 0.23) };
        for iy in 0..map.ny {
            for ix in 0..map.nx {
                let [x, y] = map.centre(ix, iy);
                map.z[iy * map.nx + ix] = (surface(x - start[0], y - start[1]) + 0.4).ceil().min(0.0) as f32;
            }
        }
        let (mut now, mut plain) = (Holding::new(&map, holder, &tools), Holding::new(&map, holder, &tools));
        let mut at = [start[0] + 1.0, start[1] + 1.0, 3.0];
        let mut heading: f64 = 0.7;
        for line in 1..=6000 {
            let to = match line % 97 {
                0 => [start[0] - 8.0 + 66.0 * next(), start[1] - 8.0 + 51.0 * next(), 3.0],
                1 => [at[0], at[1], surface(at[0] - start[0], at[1] - start[1])],
                50 => [at[0] + 14.0 * (next() - 0.5), at[1] + 14.0 * (next() - 0.5), at[2]],
                _ => {
                    heading += 0.4 * (next() - 0.5);
                    let (x, y) = (at[0] + 0.5 * heading.cos(), at[1] + 0.5 * heading.sin());
                    [x, y, surface(x - start[0], y - start[1]) - if line > 4000 { 1.5 } else { 0.0 }]
                }
            };
            let tool = if line % 1000 < 700 { 1 } else { 2 };
            now.before(&map, tool, 1.5, at, to, line);
            before_plainly(&mut plain, &map, tool, 1.5, at, to, line);
            let ((least, by), (expected, expected_by)) = (now.least[&tool], plain.least[&tool]);
            assert_eq!((least.to_bits(), by), (expected.to_bits(), expected_by), "{holder:?}, tool {tool}, line {line}: {at:?} to {to:?}");
            assert_eq!(now.highest.to_bits(), plain.highest.to_bits());
            raised += usize::from(by == line);
            map.cut(&ToolProfile::ball(3.0), at, to);
            at = to;
        }
    }
    assert!(raised > 60, "{raised}");
}

/// One cell left standing at a corner of a block, and a move that comes to
/// it from outside the block over that corner, as near as the holder or the
/// spindle reaches or a little less or more: where a block is passed over
/// too soon if it ever is.
#[test]
fn a_cell_at_the_corner_of_a_block_right_at_the_holders_reach_is_not_passed_over() {
    let mut next = drawn();
    let (tools, cell) = (HashMap::from([(1, end_mill())]), 0.23);
    let holder = Holder { radius: 4.0, spindle: Some((3.0, 9.0)) };
    let (mut by_holder, mut by_spindle, mut missed) = (0, 0, 0);
    for k in 0..4000 {
        let start = if k % 2 == 0 { [0.0, 0.0] } else { [-4.21, 7.63] };
        let mut map = HeightMap { start, ..HeightMap::new(50.0, 35.0, cell) };
        map.z.fill(-9.0);
        // The corner of the block towards lower or higher X, and Y.
        let (bx, by) = (3 + (next() * 6.0) as usize, 3 + (next() * 4.0) as usize);
        let far = [next() < 0.5, next() < 0.5];
        let (ix, iy) = (bx * BLOCK + if far[0] { BLOCK - 1 } else { 0 }, by * BLOCK + if far[1] { BLOCK - 1 } else { 0 });
        map.z[iy * map.nx + ix] = 0.0;
        let [cx, cy] = map.centre(ix, iy);
        let widest = margin(cell) + if k % 4 < 2 { 4.0 } else { 9.0 };
        let away = widest + 0.04 * (next() - 0.5);
        let slant = std::f64::consts::FRAC_PI_4 + 0.1 * (next() - 0.5);
        let out = [if far[0] { 1.0 } else { -1.0 } * slant.cos(), if far[1] { 1.0 } else { -1.0 } * slant.sin()];
        let near = [cx + away * out[0], cy + away * out[1], -8.0];
        // Straight down, or in from further out.
        let from = if k % 3 == 0 { [near[0], near[1], 2.0] } else { [near[0] + 3.0 * out[0], near[1] + 3.0 * out[1], -8.0] };
        let (mut now, mut plain) = (Holding::new(&map, holder, &tools), Holding::new(&map, holder, &tools));
        now.before(&map, 1, 1.5, from, near, 1);
        before_plainly(&mut plain, &map, 1, 1.5, from, near, 1);
        assert_eq!(now.least[&1].0.to_bits(), plain.least[&1].0.to_bits(), "{from:?} to {near:?}, {} away", away - widest);
        match plain.least[&1].0 {
            least if least > 8.5 => by_holder += 1,
            least if least > 5.5 => by_spindle += 1,
            _ => missed += 1,
        }
    }
    assert!(by_holder > 500 && by_spindle > 500 && missed > 500, "{by_holder} by the holder, {by_spindle} by the spindle, {missed} by neither");
}
