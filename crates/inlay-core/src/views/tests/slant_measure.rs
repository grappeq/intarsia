//! What slice 6 of `docs/design/setups-plan.md` is to know of a bar
//! turned to a slant: the time of a turn to 30 degrees about X, how far the
//! stock read at a slant stands past what stands, and the memory of a bar cut
//! from six directions. It is read by the core's walk (`views/walk.rs`), and
//! beside it on squares (`reader`), which are for measuring only. The numbers
//! are in the plan ("Measured"), taken native, on one thread, in release:
//!
//! `cargo test -p inlay-core --release --lib -- --ignored --nocapture --test-threads=1 slant_measure`
//!
//! What holds the walk to its bounds is in `tests/walk.rs`.

use std::time::Instant;

use super::walk::drawn::{bar, cases, coming, cut, cut_from, hold, sections, within, FAR};
use super::*;
use crate::against::Grid;
use crate::turn::Turn;
use crate::views::walk::{walk, Bar, Rectangle, Section, View};

mod reader;

use reader::squares;

/// The bar of `edge_time.rs` lying along the axis, and as that file has it,
/// upright: the turn about X then goes round a section 92 by 200.
const LYING: [f64; 3] = [200.0, 92.0, 92.0];
const UPRIGHT: [f64; 3] = [92.0, 92.0, 200.0];

/// The directions cut, in the order they are cut.
const SETS: [&[f64]; 5] = [&[0.0], &[0.0, 270.0], &[0.0, 270.0, 45.0], &[0.0, 270.0, 180.0, 90.0], &[0.0, 270.0, 45.0, 180.0, 90.0, 120.0]];

/// The front edge up.
fn front() -> Lie {
    Lie::FIRST.turned(Turn::by(Axis::X, 270))
}

const RUNS: usize = 9;

/// Best, median and worst of `runs`, ms.
fn timed_by(runs: usize, mut run: impl FnMut() -> f64) -> String {
    let mut took: Vec<f64> = (0..runs).map(|_| run()).collect();
    took.sort_by(f64::total_cmp);
    format!("{:.0} / {:.0} / {:.0} ms", took[0], took[runs / 2], took[runs - 1])
}

fn timed(run: impl FnMut() -> f64) -> String {
    timed_by(RUNS, run)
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

/// The cells a list lays `size` on: at quarter angles, and with a slant where
/// that is wider.
fn cells(size: [f64; 3]) -> Vec<f64> {
    let square = Grid::of_lies(size, [front()]).cell;
    let wide = |angle: f64| bar(size, square).section.half(angle)[0] * 2.0;
    let slant = HeightMap::cell_for(size[0], wide(45.0).max(wide(30.0)), crate::against::MOST_CELLS, crate::against::FINEST_CELL);
    if slant > square { vec![square, slant] } else { vec![square] }
}

/// What a turn to 30 degrees reads today: the view up, the underside, and
/// each other view for the drawing.
fn all_read(set: &[f64]) -> Vec<f64> {
    [30.0, 210.0].into_iter().chain(set.iter().copied()).collect()
}

/// The time of the walk for a turn to 30 degrees of a bar whose views are
/// `held`: the view up alone, and all a turn reads.
fn time_the_walk(bar: &Bar<Rectangle>, held: &[View], set: &[f64], runs: usize) -> String {
    let mut boxes = 0.0;
    let mut by_walk = |angles: &[f64]| {
        let start = Instant::now();
        for &angle in angles {
            let mut up = coming(bar, held, angle);
            let asked = walk(bar, held, &mut up);
            if angle == 30.0 {
                boxes = asked as f64 / up.map.z.len() as f64;
            }
        }
        ms(start)
    };
    let (up, all) = (timed_by(runs, || by_walk(&[30.0])), timed_by(runs, || by_walk(&all_read(set))));
    format!("{boxes:.1} boxes a column; the view up {up}; all read {all}")
}

/// The time of a turn to 30 degrees after cuts from more and more directions,
/// beside the quarter turn of today.
fn time_a_turn(size: [f64; 3]) {
    println!("best / median / worst of {RUNS} runs");
    for cell in cells(size) {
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
            println!("  cut from {set:?}: {}", time_the_walk(&bar, &cut_from(&bar, set).0, set, RUNS));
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

/// The stock of a list with a slant, the bar cut from each of `set` in turn
/// as the measurements above cut it.
fn listed(cell: f64, set: &[f64]) -> Workpiece {
    listed_by(cell, set, cut)
}

/// The same, each view up cut by `cut`, given which it is and how high the bar
/// stands.
fn listed_by(cell: f64, set: &[f64], cut: impl Fn(&mut crate::sim::HeightMap, usize, f64)) -> Workpiece {
    let [_, deep, thick] = LYING;
    let section = Shape::Rectangular { deep, thick };
    let mut stock = Workpiece::first_by_angle(section, LYING, cell, false, 5);
    for (k, &angle) in set.iter().enumerate() {
        if angle != 0.0 {
            stock.turn_to(lying(angle), LYING, 5);
        }
        cut(&mut stock.map, k, section.seen(angle)[1]);
        stock.after_cut(None);
    }
    stock
}

fn lying(angle: f64) -> Lying {
    Lying::at(crate::axis::Angle::of(angle).unwrap())
}

/// The time of a turn to 30 degrees as a list makes it: the view up gone
/// aside, the view that comes up, its underside, the cells open and the
/// underside thinned; and of the turn back with nothing cut there.
///
/// Of the bar cut from the four quarter angles, best, median and worst, beside
/// all a turn reads by the walk alone (`time_a_turn_to_a_slant_lying`), which
/// reads the four other views too:
///
/// | Cell | To 30, as the list makes it | The walk alone, all read | Back |
/// |---|---|---|---|
/// | 0.12 mm | 133 / 148 / 172 ms | 167 / 169 / 199 ms | 52 / 57 / 71 ms |
/// | 0.1 mm | 209 / 218 / 267 ms | 251 / 260 / 289 ms | 79 / 82 / 85 ms |
#[test]
#[ignore = "a measurement, run by hand in release"]
fn time_a_turn_to_a_slant_as_a_list_makes_it() {
    for cell in cells(LYING) {
        println!("\n{LYING:?}, cell {cell}: best / median / worst of {RUNS} runs");
        for set in SETS {
            let stock = listed(cell, set);
            let turned = |stock: &Workpiece, to: f64| {
                let mut stock = stock.clone();
                let start = Instant::now();
                stock.turn_to(lying(to), LYING, 5);
                (ms(start), stock)
            };
            let there = turned(&stock, 30.0).1;
            let back = set[set.len() - 1];
            println!("  cut from {set:?}: to 30 {}, back to {back} {}", timed(|| turned(&stock, 30.0).0), timed(|| turned(&there, back).0));
        }
    }
}

/// The time of a turn to 30 degrees as a list makes it, on the lying bar with
/// most of it cut away from the four quarter angles, in waves as [`carved`]
/// has them.
///
/// Best, median and worst of 5: 2456 / 2477 / 2545 ms at 0.12 mm, 4268 / 4343 / 4349 ms at 0.1.
#[test]
#[ignore = "a measurement, run by hand in release"]
fn time_a_turn_as_a_list_makes_it_of_a_bar_mostly_cut_away() {
    for cell in cells(LYING) {
        let carve = |map: &mut crate::sim::HeightMap, k: usize, high: f64| {
            let (nx, cell) = (map.nx, map.cell);
            for (at, z) in map.z.iter_mut().enumerate() {
                let [x, u] = [at % nx, at / nx].map(|n| n as f64 * cell);
                *z = z.min((-0.325 * high + 3.0 * (x / 7.0 + 90.0 * k as f64).sin() + 2.0 * (u / 5.0).cos()) as f32);
            }
        };
        let stock = listed_by(cell, SETS[3], carve);
        let took = timed_by(5, || {
            let mut stock = stock.clone();
            let start = Instant::now();
            stock.turn_to(lying(30.0), LYING, 5);
            ms(start)
        });
        println!("{LYING:?}, cell {cell}, carved from the four quarters, 5 runs, as the list makes it: {took}");
    }
}

/// The same turns read on squares.
#[test]
#[ignore = "a measurement, run by hand in release"]
fn time_the_squares() {
    for (size, cell) in [LYING, UPRIGHT].into_iter().flat_map(|size| cells(size).into_iter().map(move |cell| (size, cell))) {
        let bar = bar(size, cell);
        println!("\n{size:?}, cell {cell}: best / median / worst of {RUNS} runs");
        for set in SETS {
            let (held, _) = cut_from(&bar, set);
            let by_squares = |angles: &[f64], frame: f64| {
                let start = Instant::now();
                let mut reads: Vec<View> = angles.iter().map(|&angle| coming(&bar, &held, angle)).collect();
                squares(&bar, &held, frame, &mut reads);
                ms(start)
            };
            println!("  cut from {set:?}, laid as the view up: the view up {}", timed(|| by_squares(&[30.0], 30.0)));
            println!("    laid as the bar: the view up {}; all read {}", timed(|| by_squares(&[30.0], 0.0)), timed(|| by_squares(&all_read(set), 0.0)));
        }
    }
}

/// The views of a bar most of which is cut away, as a list would hold them:
/// carved from each quarter to about two thirds of the way to the axis, in
/// waves both ways, so that no two rows or columns are the same.
fn carved(bar: &Bar<Rectangle>) -> Vec<View> {
    let mut held: Vec<View> = Vec::new();
    for angle in [0.0, 90.0, 180.0, 270.0] {
        let mut up = bar.fresh(angle);
        walk(bar, &held, &mut up);
        let high = bar.section.half(angle)[1];
        let map = &mut up.map;
        for (at, z) in map.z.iter_mut().enumerate() {
            let [x, u] = [at % map.nx, at / map.nx].map(|n| n as f64 * map.cell);
            *z = z.min((-0.65 * high + 3.0 * (x / 7.0 + angle).sin() + 2.0 * (u / 5.0).cos()) as f32);
        }
        held.push(up);
    }
    held
}

/// The time of a turn to 30 degrees by the walk on the lying bar with most of
/// it cut away.
#[test]
#[ignore = "a measurement, run by hand in release"]
fn time_a_turn_of_a_bar_mostly_cut_away() {
    for cell in [0.1, 0.12] {
        let bar = bar(LYING, cell);
        let took = time_the_walk(&bar, &carved(&bar), &[0.0, 90.0, 180.0, 270.0], 5);
        println!("{LYING:?}, cell {cell}, carved from the four quarters, 5 runs: {took}");
    }
}

/// A view that comes up read by each reader: by the walk, on squares laid as
/// it lies, and on squares laid as the bar first lay.
pub(super) fn by_each(bar: &Bar<Rectangle>, views: &[View], angle: f64) -> (View, [(&'static str, View); 3]) {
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
    println!("in cells: median, 95 of 100, 99 of 100, largest ({FAR}: that or more), and how many of 1000 lie past 2 cells");
    for (name, angles, up) in cases() {
        let (bar, views) = sections(100, &angles);
        let (before, each) = by_each(&bar, &views, up);
        println!("{name}");
        for (reader, said) in each {
            let held = hold(&bar, &views, &before, &said, 16, true);
            let line = |off: &[f64]| {
                let past = off.iter().filter(|&&d| d > 2.0).count() as f64 * 1e3 / off.len().max(1) as f64;
                let [half, most, nearly, all] = [0.5, 0.95, 0.99, 1.0].map(|of| within(off, of));
                format!("{half:.2} {most:.2} {nearly:.2} {all:.2}, {past:.1} ({} points)", off.len())
            };
            println!("  {reader}: read from others {}; own {}; by walls too thin to be drawn at {}; less than stands at {} of {} points", line(&held.read), line(&held.own), held.thin, held.less, held.points);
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
        let walked = (held[0].map.nx * 2 + (2.0 * bar.section.half(30.0)[1] / cell) as usize) * 4 + up.map.ny * 8;
        println!(
            "  a turn to 30: the view up and the underside {:.1} MB; beside them the walk {:.2} MB, the squares {:.2} MB",
            mb(fresh * 10),
            mb(walked),
            mb(beside)
        );
    }
}
