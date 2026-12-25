//! How long a cut takes on the round stock and what it holds in memory, at
//! the sizes the plan names. Measured by hand, in release:
//!
//! `cargo test -p inlay-core --release --lib -- --ignored --nocapture time_the_round_stock`

use std::time::Instant;

use super::*;

#[test]
#[ignore = "a measurement, run by hand in release"]
fn time_the_round_stock() {
    let tools = [("flat", ToolProfile::flat(6.0)), ("ball", ToolProfile::ball(6.0)), ("V", ToolProfile::v_bit(6.0, 0.0, 60.0)), ("rounding", ToolProfile::corner_round(6.0, 2.0, 2.0))];
    for (diameter, len, from, to, tools) in [(20.0, 100.0, 25.0, 75.0, &tools[..]), (92.0, 200.0, 0.0, 200.0, &tools[..1])] {
        for (name, tool) in tools {
            let start = Instant::now();
            let mut stock = Around::uncut(Shape::Round { diameter }, len, 0.1);
            let laid = start.elapsed();
            let z = diameter / 2.0 - 2.0;
            let pass = Stroke { from: [from, 0.0, z], to: [to, 0.0, z], turned: [0.0, 360.0 * (to - from)] };
            let places = stock.stamps(&pass).count();
            let start = Instant::now();
            assert!(stock.cutting().cut(tool, &pass));
            let took = start.elapsed();
            let start = Instant::now();
            stock.held_along(&Body::cylinder(10.0, 1.0), &pass);
            let asked = start.elapsed();
            let cells = stock.map().z.len();
            println!(
                "{diameter} by {len}, {name}: {} by {} lines, {:.1} MB and {:.1} MB more while cut; laid in {laid:.1?}, {places} places cut in {took:.2?}, a holder asked along it in {asked:.2?}",
                stock.map().nx,
                stock.map().ny,
                cells as f64 * 4e-6,
                cells as f64 * 9e-6
            );
        }
    }
}
