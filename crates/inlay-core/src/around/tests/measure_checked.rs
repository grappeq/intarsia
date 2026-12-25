//! How long a turned pass takes with the checks on: the cut, the lift out of
//! it, the edges, a wider shank and a holder with a spindle over it. Measured by
//! hand, in release:
//!
//! `cargo test -p inlay-core --release --lib -- --ignored --nocapture time_a_turned_pass`

use std::collections::HashMap;
use std::time::Instant;

use super::*;
use crate::sim::Holder;
use crate::tools::fixtures::end_mill;
use crate::tools::Tool;

#[test]
#[ignore = "a measurement, run by hand in release"]
fn time_a_turned_pass_with_the_checks_on() {
    let tool = Tool { diameter: 6.0, shank_diameter: 8.0, flute_length: Some(20.0), ..end_mill() };
    let tools = HashMap::from([(1, tool)]);
    let holder = Holder { radius: 10.0, spindle: Some((20.0, 30.0)) };
    for (diameter, len, long) in [(20.0, 100.0, 50.0), (92.0, 200.0, 200.0)] {
        let (r, from) = (diameter / 2.0 - 2.0, (len - long) / 2.0);
        // One move for the pass, and one for each tenth of a turn.
        for pieces in [1, 10 * long as usize] {
            let along = |k: usize| long * k as f64 / pieces as f64;
            let place = |k: usize| [from + along(k), 0.0, r];
            let feed = |stroke: Stroke| RoundMove { stroke, rapid: false, feed: 300.0, tool: 1, line: 1 };
            let up = |x: f64, z: [f64; 2]| Stroke { from: [x, 0.0, z[0]], to: [x, 0.0, z[1]], turned: [0.0; 2] };
            let mut moves = vec![feed(up(from, [r + 30.0, r]))];
            moves.extend((0..pieces).map(|k| feed(Stroke { from: place(k), to: place(k + 1), turned: [360.0 * along(k), 360.0 * along(k + 1)] })));
            moves.push(RoundMove { rapid: true, ..feed(up(from + long, [r, r + 30.0])) });

            let mut stock = Around::uncut(Shape::Round { diameter }, len, 0.1);
            let start = Instant::now();
            let mut cutting = stock.cutting();
            for m in &moves {
                cutting.cut(&ToolProfile::flat(6.0), &m.stroke);
            }
            let alone = start.elapsed();
            let mut stock = Around::uncut(Shape::Round { diameter }, len, 0.1);
            let start = Instant::now();
            let ran = run(&mut stock.cutting(), &moves, &tools, 3600.0, Some(holder));
            let checked = start.elapsed();
            assert_eq!(ran.problems, []);
            println!("{long} mm along a bar {diameter} across, {} moves: cut alone {alone:.2?}, with the checks {checked:.2?}", moves.len());
        }
    }
}
