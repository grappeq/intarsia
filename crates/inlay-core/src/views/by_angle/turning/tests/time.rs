//! How long it takes to go from one stock to the other. Measured by hand, in
//! release:
//!
//! `cargo test -p inlay-core --release --lib -- --ignored --nocapture time_the_round_stock_beside`
//!
//! A bar 20 by 20 by 50 on cells of 0.1 mm, five slots across it from each
//! quarter angle; native, with another measurement running beside it. Best,
//! median and worst of 9:
//!
//! | What | Time |
//! |---|---|
//! | The round stock brought up from the four views | 83 / 89 / 93 ms |
//! | It put aside after 30 mm turned, the view up brought up anew | 109 / 162 / 189 ms |
//! | A flat view at 30 read before the turned stretch | 14 / 14 / 17 ms |
//! | The same after it | 99 / 113 / 119 ms |
//! | A turn to 30 after it, as a list makes it | 239 / 299 / 322 ms |

use std::time::Instant;

use super::*;

const RUNS: usize = 9;

/// Best, median and worst, ms.
fn timed<T>(mut run: impl FnMut() -> T) -> String {
    let mut took: Vec<f64> = (0..RUNS)
        .map(|_| {
            let start = Instant::now();
            std::hint::black_box(run());
            start.elapsed().as_secs_f64() * 1e3
        })
        .collect();
    took.sort_by(f64::total_cmp);
    format!("{:.0} / {:.0} / {:.0} ms", took[0], took[RUNS / 2], took[RUNS - 1])
}

#[test]
#[ignore = "a measurement, run by hand in release"]
fn time_the_round_stock_beside_four_flat_views() {
    let mut bar = Bar::new(Shape::Rectangular { deep: 20.0, thick: 20.0 }, 50.0, 0.1);
    for (k, degrees) in [0.0, 90.0, 180.0, 270.0].into_iter().enumerate() {
        bar.turn(degrees);
        for n in 0..5 {
            let x = 4.0 + 9.0 * f64::from(n) + k as f64;
            bar.slot([x, -12.0], [x, 12.0], 6.0);
        }
    }
    println!("four views, best / median / worst of {RUNS}: a flat view at 30 {}", timed(|| bar.stock.seen_at(at(30.0))));
    println!("  the round stock brought up {}", timed(|| bar.stock.round_stock()));
    let pass = Stroke { from: [10.0, 0.0, 7.0], to: [40.0, 0.0, 7.0], turned: [0.0, 360.0 * 30.0] };
    let mut round = bar.stock.round_stock().unwrap();
    let start = Instant::now();
    round.cutting().cut(&ToolProfile::flat(6.0), &pass);
    println!("  30 mm turned at 1 mm a turn in {:.0?}", start.elapsed());
    let aside = || {
        let mut stock = bar.stock.clone();
        stock.put_round_aside(round.clone(), 1);
        stock
    };
    println!("  put aside, the view up brought up anew {}", timed(aside));
    let stock = aside();
    println!("  a flat view at 30 after it {}", timed(|| stock.seen_at(at(30.0))));
    let turned = || {
        let mut stock = stock.clone();
        stock.turn_to(Lying::at(at(30.0)), bar.size, 1);
        stock
    };
    println!("  a turn to 30 after it, as a list makes it {}", timed(turned));
}
