//! What slice 6 of `docs/design/setups-plan.md` is to know before a bar is
//! turned to a slant: the time of a turn to 30 degrees about X, how far the
//! stock read at a slant stands past what stands, and the memory of a bar cut
//! from six directions. The two readers measured are in `reader`; no list
//! turns to a slant, and nothing outside these tests calls them. The numbers
//! are in the plan ("Measured"), taken native, on one thread, in release:
//!
//! `cargo test -p inlay-core --release --lib -- --ignored --nocapture --test-threads=1 slant_measure`
//!
//! The tests that are not ignored hold that neither reader says less than
//! stands.

use std::collections::HashMap;
use std::time::Instant;

use super::*;
use crate::against::Grid;
use crate::gcode::Segment;
use crate::sim::simulate_segments;
use crate::turn::Turn;

mod reader;

use reader::{squares, stands, walk, Bar, View};

/// The bar of `edge_time.rs` lying along the axis, and as that file has it,
/// upright: the turn about X then goes round a section 92 by 200.
const LYING: [f64; 3] = [200.0, 92.0, 92.0];
const UPRIGHT: [f64; 3] = [92.0, 92.0, 200.0];

/// The directions cut, in the order they are cut.
const SETS: [&[f64]; 5] = [&[0.0], &[0.0, 270.0], &[0.0, 270.0, 45.0], &[0.0, 270.0, 180.0, 90.0], &[0.0, 270.0, 45.0, 180.0, 90.0, 120.0]];

fn bar([len, deep, thick]: [f64; 3], cell: f64) -> Bar {
    Bar { len, deep, thick, cell }
}

/// The front edge up.
fn front() -> Lie {
    Lie::FIRST.turned(Turn::by(Axis::X, 270))
}

/// A slot `deep` into the face up, from `a` to `b`, as `edge_time.rs` has it.
fn slot(a: [f64; 2], b: [f64; 2], deep: f64) -> Vec<Segment> {
    let feed = |from, to| Segment { from, to, rapid: false, feed: 300.0, tool: 1, rpm: 10000, line: 1 };
    vec![feed([a[0], a[1], 2.0], [a[0], a[1], -deep]), feed([a[0], a[1], -deep], [b[0], b[1], -deep]), feed([b[0], b[1], -deep], [b[0], b[1], 2.0])]
}

/// The cuts of `edge_time.rs`, over a view `len` by `wide` that starts at
/// `start` across, of a material `high` as it lies: from every other
/// direction the pockets, from the rest the holes. Each direction after the
/// second has them `along` further on.
fn cuts(k: usize, [len, wide, high]: [f64; 3], start: f64) -> Vec<Segment> {
    let along = k.saturating_sub(1) as f64 * 3.0;
    let at = |of: f64, n: f64| (len * (of + 0.5) / n + along).min(len);
    if k % 2 == 0 {
        let pockets = |x: f64| [slot([x, start - 2.0], [x, start + wide * 0.4], high * 0.3), slot([x - 5.0, start + wide * 0.6], [x + 5.0, start + wide * 0.9], high * 0.5)];
        (0..6).flat_map(|n| pockets(at(n as f64, 6.0)).concat()).collect()
    } else {
        let hole = |n: usize| {
            let (x, y) = (at(n as f64, 8.0), start + wide * [0.5, 0.05, 0.95, 0.3][n % 4]);
            slot([x, y], [x + 3.0, y], (high * 0.5).min(60.0))
        };
        (0..8).flat_map(hole).collect()
    }
}

fn cut(map: &mut HeightMap, k: usize, high: f64) {
    let tools = HashMap::from([(1, crate::tools::fixtures::end_mill())]);
    let segments = cuts(k, [map.nx as f64 * map.cell, map.ny as f64 * map.cell, high], map.start[1]);
    simulate_segments(map, &segments, &tools, high);
}

/// The views of a bar cut from `angles` in turn as a list would hold them,
/// each lowered by the ones before it came up; and each with its own cuts
/// alone, which is what is truly gone.
fn cut_from(bar: &Bar, angles: &[f64]) -> (Vec<View>, Vec<View>) {
    let (mut held, mut own) = (Vec::new(), Vec::new());
    for (k, &angle) in angles.iter().enumerate() {
        let high = 2.0 * bar.half(angle)[1];
        let mut alone = bar.fresh(angle);
        let mut up = alone.clone();
        walk(bar, &held, &mut up);
        cut(&mut up.map, k, high);
        cut(&mut alone.map, k, high);
        held.push(up);
        own.push(alone);
    }
    (held, own)
}

/// The view that comes up at `angle`: as it was last cut, or fresh.
fn coming(bar: &Bar, views: &[View], angle: f64) -> View {
    views.iter().find(|v| v.angle == angle).cloned().unwrap_or_else(|| bar.fresh(angle))
}

const RUNS: usize = 9;

/// Best, median and worst of the runs, ms.
fn timed(mut run: impl FnMut() -> f64) -> String {
    let mut took: Vec<f64> = (0..RUNS).map(|_| run()).collect();
    took.sort_by(f64::total_cmp);
    format!("{:.0} / {:.0} / {:.0} ms", took[0], took[RUNS / 2], took[RUNS - 1])
}

fn ms(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1e3
}

/// The turn the list makes today, onto the front edge and back, on cells of
/// `cell` mm, after the cuts of `edge_time.rs`.
fn quarter(size: [f64; 3], cell: f64) -> (String, String) {
    let map = HeightMap::new(size[0], size[1], cell);
    let mut stock = Workpiece { owner: vec![0; map.z.len()], map, cut_by: Vec::new(), bodies: Vec::new(), aside: None };
    cut(&mut stock.map, 0, size[2]);
    let turned = |stock: &Workpiece, to: Lie| {
        let mut stock = stock.clone();
        let start = Instant::now();
        stock.turn(to, size, 1);
        (ms(start), stock)
    };
    let onto = timed(|| turned(&stock, front()).0);
    let mut edge = turned(&stock, front()).1;
    cut(&mut edge.map, 1, size[1]);
    (onto, timed(|| turned(&edge, Lie::FIRST).0))
}

/// The time of a turn to 30 degrees, by each reader, after cuts from more and
/// more directions, beside the quarter turn of today.
fn time_a_turn(size: [f64; 3]) {
    println!("best / median / worst of {RUNS} runs");
    let square = Grid::of_lies(size, [front()]).cell;
    let widest = bar(size, square).half(45.0)[0].max(bar(size, square).half(30.0)[0]) * 2.0;
    let slant = HeightMap::cell_for(size[0], widest, crate::against::MOST_CELLS, crate::against::FINEST_CELL).max(square);
    for cell in if slant > square { vec![square, slant] } else { vec![square] } {
        let bar = bar(size, cell);
        let (onto, back) = quarter(size, cell);
        println!("\n{size:?}, cell {cell}: a quarter turn as built, onto the edge {onto}, back {back}");
        let (held, _) = cut_from(&bar, SETS[0]);
        println!("  the walk for that quarter turn, the view up alone: {}", timed(|| {
            let start = Instant::now();
            walk(&bar, &held, &mut bar.fresh(270.0));
            ms(start)
        }));
        for set in SETS {
            let (held, _) = cut_from(&bar, set);
            // The view up alone; and all a turn reads today: the view up,
            // the underside, and each other view for the drawing.
            let whole: Vec<f64> = [30.0, 210.0].into_iter().chain(set.iter().copied()).collect();
            let mut boxes = (0, 0);
            let mut by_walk = |angles: &[f64]| {
                let start = Instant::now();
                for &angle in angles {
                    let mut up = coming(&bar, &held, angle);
                    let asked = walk(&bar, &held, &mut up);
                    if angle == 30.0 {
                        boxes = (asked, up.map.z.len());
                    }
                }
                ms(start)
            };
            let (up, all) = (timed(|| by_walk(&[30.0])), timed(|| by_walk(&whole)));
            println!("  cut from {set:?}: {:.1} boxes a column", boxes.0 as f64 / boxes.1 as f64);
            println!("    the walk: the view up {up}; all read {all}");
            let by_squares = |angles: &[f64], frame: f64| {
                let start = Instant::now();
                let mut reads: Vec<View> = angles.iter().map(|&angle| coming(&bar, &held, angle)).collect();
                squares(&bar, &held, frame, &mut reads);
                ms(start)
            };
            println!("    the squares laid as the view up: the view up {}", timed(|| by_squares(&[30.0], 30.0)));
            println!("    the squares laid as the bar: the view up {}; all read {}", timed(|| by_squares(&[30.0], 0.0)), timed(|| by_squares(&whole, 0.0)));
        }
    }
}

#[test]
#[ignore = "a measurement, run by hand in release"]
fn time_a_turn_to_a_slant_lying() {
    time_a_turn(LYING);
}

#[test]
#[ignore = "a measurement, run by hand in release"]
fn time_a_turn_to_a_slant_upright() {
    time_a_turn(UPRIGHT);
}

/// Numbers that look random and are the same every run.
struct Dice(u64);

impl Dice {
    fn throw(&mut self, from: f64, to: f64) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        from + (to - from) * (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// A bar 60 by 48 cells across with another section at each cell along X,
/// each cut from every one of `angles` by one to three pockets, floors flat
/// and sloped, 3 to 20 cells wide and 2 to 30 deep.
fn sections(n: usize, angles: &[f64]) -> (Bar, Vec<View>) {
    const CELL: f64 = 0.37;
    let bar = Bar { len: n as f64 * CELL, deep: 60.0 * CELL, thick: 48.0 * CELL, cell: CELL };
    let mut dice = Dice(0x9E37_79B9_7F4A_7C15);
    let mut views: Vec<View> = angles.iter().map(|&angle| bar.fresh(angle)).collect();
    for map in views.iter_mut().map(|v| &mut v.map) {
        for x in 0..n {
            for _ in 0..dice.throw(1.0, 4.0) as usize {
                let (wide, deep) = (dice.throw(3.0, 20.0), dice.throw(2.0, 30.0));
                let from = dice.throw(-wide / 2.0, map.ny as f64 - wide / 2.0);
                let slope = if dice.throw(0.0, 1.0) < 0.5 { 0.0 } else { dice.throw(-1.5, 1.5) };
                for j in 0..map.ny {
                    let into = j as f64 + 0.5 - from;
                    if (0.0..wide).contains(&into) {
                        let z = &mut map.z[j * n + x];
                        *z = z.min((-(deep + slope * (into - wide / 2.0)).max(0.0) * CELL) as f32);
                    }
                }
            }
        }
    }
    (bar, views)
}

/// What a view read says against the material drawn on points `fine` to a
/// cell each way.
#[derive(Default)]
struct Held {
    /// Points of material above what the view says: less than stands.
    less: usize,
    /// How many points of material were looked at.
    points: usize,
    /// For points along the top the view says, `fine` to a cell, how far the
    /// nearest material lies, in cells: where the height is the view's own,
    /// and where it is read from the others.
    own: Vec<f64>,
    read: Vec<f64>,
}

/// How far material is looked for, cells.
const FAR: usize = 8;

fn hold(bar: &Bar, cuts: &[View], before: &View, said: &View, fine: usize, measure: bool) -> Held {
    let map = &said.map;
    let high = bar.half(said.angle)[1];
    let step = bar.cell / fine as f64;
    let (w, h) = (map.ny * fine, (2.0 * high / step).ceil() as usize);
    let place = |i: usize, k: usize| [map.start[1] + (i as f64 + 0.5) * step, high - (k as f64 + 0.5) * step];
    let far = (FAR * fine) as i64;
    let mut round: Vec<(i64, i64)> = if measure { (-far..=far).flat_map(|a| (-far..=far).map(move |b| (a, b))).collect() } else { Vec::new() };
    round.sort_by_key(|(a, b)| a * a + b * b);
    let mut out = Held::default();
    for x in 0..map.nx {
        let there: Vec<bool> = (0..w * h).map(|at| stands(bar, cuts, said.angle, place(at % w, at / w), x)).collect();
        for i in 0..w {
            let at = i / fine * map.nx + x;
            let top = f64::from(map.z[at]) + high;
            for k in 0..h {
                let [_, v] = place(i, k);
                out.points += usize::from(there[k * w + i]);
                out.less += usize::from(there[k * w + i] && v > top);
            }
            let [u, _] = place(i, 0);
            if !measure || top <= -high + reader::SLIVER || u.abs() > bar.half(said.angle)[0] {
                continue;
            }
            // From the top of the column to the nearest point of material.
            let k = ((high - top) / step - 0.5).round() as i64;
            let near = round.iter().find(|(a, b)| {
                let (i, k) = (i as i64 + a, k + b);
                i >= 0 && k >= 0 && i < w as i64 && k < h as i64 && there[k as usize * w + i as usize]
            });
            let off = near.map_or(FAR as f64, |(a, b)| ((a * a + b * b) as f64).sqrt() / fine as f64);
            if map.z[at] < before.map.z[at] - reader::SLIVER as f32 {
                out.read.push(off);
            } else {
                out.own.push(off);
            }
        }
    }
    out
}

/// A view that comes up read by each reader: by the walk, on squares laid as
/// it lies, and on squares laid as the bar first lay.
fn by_each(bar: &Bar, views: &[View], angle: f64) -> (View, [(&'static str, View); 3]) {
    let before = coming(bar, views, angle);
    let mut walked = before.clone();
    walk(bar, views, &mut walked);
    let on = |frame: f64| {
        let mut reads = [before.clone()];
        squares(bar, views, frame, &mut reads);
        let [read] = reads;
        read
    };
    let read = [("the walk", walked), ("squares as the view up", on(angle)), ("squares as the bar", on(0.0))];
    (before, read)
}

/// How far what is said reaches past what stands, over 100 sections drawn 16
/// times finer, at several angles between the views.
#[test]
#[ignore = "a measurement, run by hand in release"]
fn measure_how_far_a_slant_reaches_past() {
    let mut cases: Vec<(String, Vec<f64>, f64)> = Vec::new();
    for off in [30.0, 45.0, 60.0, 90.0] {
        cases.push((format!("cut at 0 alone, read at {off}"), vec![0.0], off));
        cases.push((format!("cut at 0, {off} and {}, read at 0", 360.0 - off), vec![0.0, off, 360.0 - off], 0.0));
    }
    for up in [30.0, 45.0, 60.0] {
        cases.push((format!("cut at 0 and 90, read at {up}"), vec![0.0, 90.0], up));
    }
    println!("in cells: median, 95 of 100, 99 of 100, largest ({FAR}: that or more), and how many of 1000 lie past 2 cells");
    for (name, angles, up) in cases {
        let (bar, views) = sections(100, &angles);
        let (before, each) = by_each(&bar, &views, up);
        println!("{name}");
        for (reader, said) in each {
            let mut held = hold(&bar, &views, &before, &said, 16, true);
            let line = |off: &mut Vec<f64>| {
                off.sort_by(f64::total_cmp);
                let at = |of: f64| off.get(((off.len() as f64 * of) as usize).min(off.len().saturating_sub(1))).copied().unwrap_or(0.0);
                let past = off.iter().filter(|&&d| d > 2.0).count() as f64 * 1e3 / off.len().max(1) as f64;
                format!("{:.2} {:.2} {:.2} {:.2}, {past:.1} ({} points)", at(0.5), at(0.95), at(0.99), at(1.0), off.len())
            };
            println!("  {reader}: read from others {}; own {}; less than stands at {} of {} points", line(&mut held.read), line(&mut held.own), held.less, held.points);
        }
    }
}

/// The bytes the bar's views hold after cuts from six directions, and what a
/// turn needs beside them.
#[test]
#[ignore = "a measurement, run by hand in release"]
fn measure_the_memory_of_six_directions() {
    let mb = |bytes: usize| bytes as f64 / 1e6;
    let four = SETS[3];
    let six = SETS[4];
    for cell in [0.1, 0.12] {
        let bar = bar(LYING, cell);
        println!("\n{LYING:?}, cell {cell}");
        // As the list holds it today, the four quarter turns.
        let map = HeightMap::new(LYING[0], LYING[1], cell);
        let mut stock = Workpiece { cut_by: vec![0; map.z.len()], owner: vec![0; map.z.len()], map, bodies: Vec::new(), aside: None };
        cut(&mut stock.map, 0, LYING[2]);
        for (k, &angle) in four.iter().enumerate().skip(1) {
            stock.turn(Lie::FIRST.turned(Turn::by(Axis::X, angle as u16)), LYING, 1);
            cut(&mut stock.map, k, LYING[2]);
        }
        let aside = stock.aside.as_ref().unwrap();
        let of = |z: usize, owner: usize, by: usize| z * 4 + owner + by;
        let views = of(stock.map.z.len(), stock.owner.len(), stock.cut_by.len())
            + aside.views.iter().map(|v| of(v.map.z.len(), v.owner.len(), v.cut_by.len())).sum::<usize>();
        let sides: usize = aside.sides.iter().flat_map(|s| s.iter()).map(|s| s.heights.len() * 4).sum();
        println!(
            "  a stock of the list cut from {four:?}, a part checked: {} views {:.1} MB, the underside {:.1} MB, thinned for drawing by 1 {:.1} MB",
            aside.views.len() + 1,
            mb(views),
            mb(aside.under.len() * 4),
            mb(aside.shown.len() * 4 + sides)
        );
        let (held, _) = cut_from(&bar, six);
        let cells: usize = held.iter().map(|v| v.map.z.len()).sum();
        let mut up = bar.fresh(30.0);
        let fresh = up.map.z.len();
        println!("  cut from {six:?}: {cells} cells: heights {:.1} MB, with whose material {:.1} MB, with who cut {:.1} MB", mb(cells * 4), mb(cells * 5), mb(cells * 6));
        println!("  the underside of the view at 120, the last cut: {:.1} MB", mb(held[5].map.z.len() * 4));
        let beside = squares(&bar, &held, 30.0, std::slice::from_mut(&mut up));
        // The walk's: two words a column of a row and one a box down, and a
        // number a row.
        let walked = (held[0].map.nx * 2 + (2.0 * bar.half(30.0)[1] / cell) as usize) * 4 + up.map.ny * 8;
        println!(
            "  a turn to 30: the view up and the underside {:.1} MB; beside them the walk {:.2} MB, the squares {:.2} MB",
            mb(fresh * 10),
            mb(walked),
            mb(beside)
        );
    }
}

/// Neither reader says less than stands: over sections drawn finer, at
/// angles that are quarter turns and that are not.
#[test]
fn no_reader_at_a_slant_says_less_than_stands() {
    for (angles, up) in [(vec![0.0], 30.0), (vec![0.0, 90.0], 45.0), (vec![0.0, 270.0], 90.0), (vec![0.0, 107.0, 211.0], 322.0), (vec![0.0, 60.0, 300.0], 0.0)] {
        let (bar, views) = sections(12, &angles);
        let (before, each) = by_each(&bar, &views, up);
        for (reader, said) in each {
            let held = hold(&bar, &views, &before, &said, 4, false);
            assert!(held.points > 100_000, "{} points", held.points);
            assert_eq!(held.less, 0, "{reader}, cut from {angles:?}, read at {up}");
            let lowered = said.map.z.iter().zip(&before.map.z).filter(|(z, was)| z < was).count();
            assert!(lowered > 50, "{reader}, cut from {angles:?}, read at {up}: {lowered} cells lowered");
            // The check sees a view that says too little.
            let mut low = said.clone();
            low.map.z.iter_mut().for_each(|z| *z -= bar.cell as f32 / 2.0);
            assert!(hold(&bar, &views, &before, &low, 4, false).less > 0);
        }
    }
}

/// The same of a bar cut by the simulation from six directions as a list
/// would cut it, each view lowered by the ones before: against each view's
/// own cuts, nothing rounded.
#[test]
fn a_bar_cut_from_six_directions_is_never_said_less_than_stands() {
    let bar = Bar { len: 30.0, deep: 23.3, thick: 17.1, cell: 0.5 };
    let (held, own) = cut_from(&bar, SETS[4]);
    for up in [30.0, 210.0, 45.0, 0.0] {
        let (before, each) = by_each(&bar, &held, up);
        for (reader, said) in each {
            let held = hold(&bar, &own, &before, &said, 4, false);
            assert!(held.points > 100_000, "{} points", held.points);
            assert_eq!(held.less, 0, "{reader}, read at {up}");
            let lowered = said.map.z.iter().zip(&before.map.z).filter(|(z, was)| z < was).count();
            assert!(lowered > 50, "{reader}, read at {up}: {lowered} cells lowered");
            // The check sees a view that says too little.
            let mut low = said.clone();
            low.map.z.iter_mut().for_each(|z| *z -= bar.cell as f32 / 2.0);
            assert!(hold(&bar, &own, &before, &low, 4, false).less > 0, "{reader}, read at {up}");
        }
    }
}
