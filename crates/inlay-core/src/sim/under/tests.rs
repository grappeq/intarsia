use super::super::Shank;
use super::*;

/// Every cell a move cuts, as [`HeightMap::lower`] tells of it.
type Told = Vec<(u32, [u64; 3], [u64; 2])>;

/// What [`HeightMap::lower`] was before cells were passed over: every cell of
/// the box round the move worked out. The reference; it stays as it is.
fn lower_plainly(map: &mut HeightMap, tool: &ToolProfile, from: P3, to: P3) -> Told {
    let mut told = Vec::new();
    let r = tool.radius;
    let ix0 = (((from[0].min(to[0]) - r - map.start[0]) / map.cell).floor().max(0.0)) as usize;
    let iy0 = (((from[1].min(to[1]) - r - map.start[1]) / map.cell).floor().max(0.0)) as usize;
    let ix1 = (((from[0].max(to[0]) + r - map.start[0]) / map.cell).ceil().min(map.nx as f64)) as usize;
    let iy1 = (((from[1].max(to[1]) + r - map.start[1]) / map.cell).ceil().min(map.ny as f64)) as usize;
    if from[0].max(to[0]) + r < map.start[0] || from[1].max(to[1]) + r < map.start[1] {
        return told;
    }
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    let a = dx * dx + dy * dy;
    let dz = to[2] - from[2];
    for iy in iy0..iy1 {
        for ix in ix0..ix1 {
            let [cx, cy] = map.centre(ix, iy);
            let (ex, ey) = (from[0] - cx, from[1] - cy);
            let b = 2.0 * (ex * dx + ey * dy);
            let c = ex * ex + ey * ey;
            if let Some(z) = tool.lowest_over(a, b, c, from[2], dz) {
                let slot = &mut map.z[iy * map.nx + ix];
                if (z as f32) < *slot {
                    told.push(bits(*slot, a, b, c, [cx, cy]));
                    *slot = z as f32;
                }
            }
        }
    }
    told
}

/// The same of [`HeightMap::rubbed`].
fn rubbed_plainly(map: &HeightMap, tool: &ToolProfile, from: P3, to: P3, flutes: f64) -> f64 {
    let r = tool.radius;
    if from[0].max(to[0]) + r < map.start[0] || from[1].max(to[1]) + r < map.start[1] {
        return 0.0;
    }
    let ix0 = (((from[0].min(to[0]) - r - map.start[0]) / map.cell).floor().max(0.0)) as usize;
    let iy0 = (((from[1].min(to[1]) - r - map.start[1]) / map.cell).floor().max(0.0)) as usize;
    let ix1 = (((from[0].max(to[0]) + r - map.start[0]) / map.cell).ceil().min(map.nx as f64)) as usize;
    let iy1 = (((from[1].max(to[1]) + r - map.start[1]) / map.cell).ceil().min(map.ny as f64)) as usize;
    let lowest = from[2].min(to[2]);
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    let a = dx * dx + dy * dy;
    let mut most: f64 = 0.0;
    for iy in iy0..iy1 {
        for ix in ix0..ix1 {
            let [cx, cy] = map.centre(ix, iy);
            let (ex, ey) = (from[0] - cx, from[1] - cy);
            let t = if a > 0.0 { (-(ex * dx + ey * dy) / a).clamp(0.0, 1.0) } else { 0.0 };
            let (nx, ny) = (ex + t * dx, ey + t * dy);
            let Some(under) = tool.height((nx * nx + ny * ny).sqrt()) else {
                continue;
            };
            let above = map.z[iy * map.nx + ix] as f64 - lowest;
            most = most.max(above - under.max(flutes));
        }
    }
    most
}

/// The same of [`HeightMap::met_by_shank`].
fn met_plainly(map: &HeightMap, radius: f64, shank: &Shank, from: P3, to: P3) -> f64 {
    let (inner, outer) = (radius + 1e-6, shank.diameter / 2.0);
    if inner >= outer || from[0].max(to[0]) + outer < map.start[0] || from[1].max(to[1]) + outer < map.start[1] {
        return 0.0;
    }
    let ix0 = (((from[0].min(to[0]) - outer - map.start[0]) / map.cell).floor().max(0.0)) as usize;
    let iy0 = (((from[1].min(to[1]) - outer - map.start[1]) / map.cell).floor().max(0.0)) as usize;
    let ix1 = (((from[0].max(to[0]) + outer - map.start[0]) / map.cell).ceil().min(map.nx as f64)) as usize;
    let iy1 = (((from[1].max(to[1]) + outer - map.start[1]) / map.cell).ceil().min(map.ny as f64)) as usize;
    let (dx, dy, dz) = (to[0] - from[0], to[1] - from[1], to[2] - from[2]);
    let a = dx * dx + dy * dy;
    let plunge = a < 1e-12;
    let (inner2, outer2) = (inner * inner, outer * outer + 1e-9);
    let mut most: f64 = 0.0;
    for iy in iy0..iy1 {
        for ix in ix0..ix1 {
            let [cx, cy] = map.centre(ix, iy);
            let (ex, ey) = (from[0] - cx, from[1] - cy);
            let (b, c) = (2.0 * (ex * dx + ey * dy), ex * ex + ey * ey);
            let nearest = if plunge {
                c
            } else {
                let t = (-b / (2.0 * a)).clamp(0.0, 1.0);
                a * t * t + b * t + c
            };
            if nearest <= inner2 || nearest > outer2 {
                continue;
            }
            let (lo, hi) = if plunge {
                (0.0, 1.0)
            } else {
                let root = (b * b - 4.0 * a * (c - outer2)).max(0.0).sqrt();
                (((-b - root) / (2.0 * a)).clamp(0.0, 1.0), ((-b + root) / (2.0 * a)).clamp(0.0, 1.0))
            };
            let under = from[2] + (dz * lo).min(dz * hi) + shank.from;
            most = most.max(map.z[iy * map.nx + ix] as f64 - under);
        }
    }
    most
}

fn bits(stood: f32, a: f64, b: f64, c: f64, at: [f64; 2]) -> (u32, [u64; 3], [u64; 2]) {
    (stood.to_bits(), [a, b, c].map(f64::to_bits), at.map(f64::to_bits))
}

/// Numbers that are the same every time.
struct Drawn(u64);

impl Drawn {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    fn within(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.next()
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() * n as f64) as usize
    }
}

/// A move over a map 24 by 16 mm that starts at `start`: short or long,
/// level or not, straight down, along X or Y or nearly, on the middles of
/// cells, off the edges and right past them.
fn a_move(drawn: &mut Drawn, last: P3, start: [f64; 2]) -> (P3, P3) {
    let anywhere = |d: &mut Drawn| [start[0] + d.within(-6.0, 30.0), start[1] + d.within(-6.0, 22.0), d.within(-6.0, 1.0)];
    let thousandths = |p: P3| p.map(|v| (v * 1000.0).round() / 1000.0);
    // As a file goes on from where it is, or from somewhere else.
    let from = if drawn.next() < 0.6 { last } else { thousandths(anywhere(drawn)) };
    let off = |d: &mut Drawn, most: f64| [from[0] + d.within(-most, most), from[1] + d.within(-most, most), from[2] + d.within(-most, most) * 0.7];
    let to = match drawn.below(12) {
        0..=3 => thousandths(off(drawn, 0.6)),
        4 => off(drawn, 0.6),
        5 => thousandths(anywhere(drawn)),
        6 => [from[0], from[1], drawn.within(-6.0, 1.0)],
        7 => [drawn.within(-6.0, 30.0) + start[0], from[1], from[2]],
        8 => [from[0], drawn.within(-6.0, 22.0) + start[1], from[2] - drawn.next()],
        // Nearly along X, by less and by more than a file can say.
        9 => [drawn.within(-6.0, 30.0) + start[0], from[1] + [1e-13, -1e-9, 5e-5, 1.5e-4, -1e-3][drawn.below(5)], from[2] - drawn.next()],
        10 => {
            let p = anywhere(drawn);
            [p[0], p[1], from[2]]
        }
        _ => from,
    };
    // Kept near the map, and over its bottom.
    let to = [to[0].clamp(start[0] - 8.0, start[0] + 32.0), to[1].clamp(start[1] - 8.0, start[1] + 24.0), to[2].clamp(-9.0, 2.0)];
    (from, to)
}

/// A map 24 by 16 mm on cells of `cell`, its top in steps and slopes.
fn stepped(cell: f64, start: [f64; 2], drawn: &mut Drawn) -> HeightMap {
    let mut map = HeightMap { start, ..HeightMap::new(24.0, 16.0, cell) };
    let step = drawn.within(2.0, 7.0);
    for iy in 0..map.ny {
        for ix in 0..map.nx {
            let [x, y] = map.centre(ix, iy);
            let (x, y) = (x - start[0], y - start[1]);
            map.z[iy * map.nx + ix] = match ((x / step) as usize + (y / step) as usize) % 3 {
                0 => 0.0,
                1 => -2.5,
                _ => -0.1 * x as f32,
            };
        }
    }
    map
}

/// `moves` random moves of `tool` over maps on two cells, one starting at 0 and one
/// not, each move held against the plain loops: every cell cut and what is
/// told of it, in order, and what the parts above the cutting edges meet.
fn as_the_plain_loops(tool: &ToolProfile, seed: u64, moves: usize) {
    let mut drawn = Drawn(0x9e37_79b9_7f4a_7c15 ^ (seed << 20) ^ seed);
    let (mut cut, mut rubs, mut met) = (0, 0, 0);
    for (cell, start) in [(0.17, [0.0, 0.0]), (0.4, [-3.137, 5.029])] {
        let mut map = stepped(cell, start, &mut drawn);
        let fresh = map.clone();
        let mut last = [start[0] + 5.0, start[1] + 5.0, 0.5];
        for k in 0..moves {
            // The material as it was again now and then, or all is soon gone.
            if k % 60 == 0 {
                map = fresh.clone();
            }
            let (from, to) = a_move(&mut drawn, last, start);
            last = to;
            let said = || format!("{tool:?} on cells of {cell}, move {k}: {from:?} to {to:?}");

            let flutes = drawn.within(0.0, 3.0);
            let (rubbed, plain) = (map.rubbed(tool, from, to, flutes), rubbed_plainly(&map, tool, from, to, flutes));
            assert_eq!(rubbed.to_bits(), plain.to_bits(), "rubbed: {rubbed}, not {plain}: {}", said());
            rubs += usize::from(plain > 0.0);
            let wider = ToolProfile::flat(2.0 * (tool.radius + map.cell));
            let beside = map.beside_the_flutes(tool.radius, from, to, flutes);
            assert_eq!(beside.to_bits(), rubbed_plainly(&map, &wider, from, to, flutes).to_bits(), "beside: {}", said());
            let shank = Shank { from: drawn.within(0.0, 3.0), diameter: 2.0 * tool.radius + drawn.within(-0.1, 4.0) };
            let (shanked, plain) = (map.met_by_shank(tool.radius, &shank, from, to), met_plainly(&map, tool.radius, &shank, from, to));
            assert_eq!(shanked.to_bits(), plain.to_bits(), "{shank:?} meets {shanked}, not {plain}: {}", said());
            met += usize::from(plain > 0.0);

            let mut plain = map.clone();
            let expected = lower_plainly(&mut plain, tool, from, to);
            let mut told = Vec::new();
            map.lower(tool, from, to, |stood, a, b, c, at| told.push(bits(stood, a, b, c, at)));
            assert!(told == expected, "{} cells told of, not {}: {}", told.len(), expected.len(), said());
            assert!(map.z.iter().zip(&plain.z).all(|(a, b)| a.to_bits() == b.to_bits()), "{}", said());
            cut += usize::from(!expected.is_empty());
        }
    }
    // The moves are such that there was something to get wrong.
    let least = moves / 5;
    assert!(cut > least && rubs > least && met > least, "{tool:?}: {cut} cut, {rubs} rubbed, {met} met of {moves} on each");
}

const MOVES: usize = 1500;

#[test]
fn a_flat_tool_cuts_as_the_plain_loop_does() {
    for (k, diameter) in [0.3, 1.0, 3.175, 8.0].into_iter().enumerate() {
        as_the_plain_loops(&ToolProfile::flat(diameter), k as u64 + 1, MOVES);
    }
}

#[test]
fn a_ball_cuts_as_the_plain_loop_does() {
    for (k, diameter) in [0.5, 1.0, 3.0, 6.0].into_iter().enumerate() {
        as_the_plain_loops(&ToolProfile::ball(diameter), k as u64 + 11, MOVES);
    }
}

#[test]
fn a_v_bit_and_a_drill_cut_as_the_plain_loop_does() {
    let tools = [(6.0, 0.0, 60.0), (3.175, 0.2, 10.0), (12.0, 1.0, 90.0), (3.0, 0.0, 118.0), (4.0, 0.0, 170.0)];
    for (k, (diameter, tip, angle)) in tools.into_iter().enumerate() {
        as_the_plain_loops(&ToolProfile::v_bit(diameter, tip, angle), k as u64 + 21, MOVES);
    }
}

#[test]
fn a_corner_rounding_bit_cuts_as_the_plain_loop_does() {
    for (k, (diameter, tip, corner)) in [(8.0, 2.0, 3.0), (6.0, 0.0, 3.0), (6.0, 3.0, 1.0)].into_iter().enumerate() {
        as_the_plain_loops(&ToolProfile::corner_round(diameter, tip, corner), k as u64 + 31, MOVES);
    }
}

/// The narrower tool a rapid is judged by, whose ball is wider than itself.
#[test]
fn a_rapid_is_judged_as_the_plain_loop_judges_it() {
    let mut drawn = Drawn(77);
    for tool in [ToolProfile::ball(3.0), ToolProfile::flat(2.0), ToolProfile::v_bit(6.0, 0.4, 60.0)] {
        let mut map = stepped(0.17, [2.5, -1.25], &mut drawn);
        let inner = tool.narrower(super::super::RAPID_SLACK);
        let (mut last, mut found) = ([5.0, 5.0, 0.5], 0);
        for _ in 0..400 {
            let (from, to) = a_move(&mut drawn, last, map.start);
            last = to;
            let mut plain = map.clone();
            // The first of the cells it goes deepest in.
            let mut deepest: Option<(f64, [u64; 2])> = None;
            for (stood, [a, b, c], at) in lower_plainly(&mut plain, &tool, from, to) {
                let [a, b, c] = [a, b, c].map(f64::from_bits);
                let stood = f32::from_bits(stood);
                if let Some(z) = inner.lowest_over(a, b, c, from[2], to[2] - from[2]) {
                    if (z as f32) < stood && deepest.is_none_or(|(deep, _)| stood as f64 - z > deep) {
                        deepest = Some((stood as f64 - z, at));
                    }
                }
            }
            let got = map.cut_at_rapid(&tool, from, to).map(|d| (d.stood - d.bit, [d.x, d.y].map(f64::to_bits)));
            assert_eq!(got, deepest, "{tool:?}: {from:?} to {to:?}");
            assert_eq!(map, plain);
            found += usize::from(deepest.is_some());
        }
        assert!(found > 40, "{found}");
    }
}

/// A long move across the map looks at the cells under it, not at the map.
#[test]
fn a_long_slanting_move_goes_through_few_cells() {
    let map = HeightMap::new(200.0, 200.0, 0.2);
    let cells = |from: P3, to: P3| map.under(from, to, 1.5).map_or(0, |under| under.rows.clone().map(|iy| under.columns(iy).len()).sum::<usize>());
    let moves: [(P3, P3); 4] = [
        ([10.0, 10.0, 0.0], [190.0, 171.0, 0.0]),
        ([10.0, 190.0, 0.0], [187.0, 13.7, -1.0]),
        ([190.0, 190.0, 0.0], [31.0, 10.0, 0.0]),
        ([40.0, 190.0, 0.0], [31.0, 10.0, 0.0]),
    ];
    for (from, to) in moves {
        // 3 mm wide, with a round end.
        let long = (to[0] - from[0]).hypot(to[1] - from[1]);
        let swept = (long * 3.0 + std::f64::consts::PI * 2.25) / 0.04;
        let found = cells(from, to) as f64;
        assert!((found / swept - 1.0).abs() < 0.01, "{found} cells, not some {swept}");
    }
    assert_eq!(cells([-9.0, -9.0, 0.0], [-2.0, -2.0, 0.0]), 0);
    assert_eq!(cells([209.0, 9.0, 0.0], [202.0, 20.0, 0.0]), 0);
}
