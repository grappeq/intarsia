//! Runs the core's areas on triangles written by read-part.mjs.
//!   areas <margin> <name.tris>...
use inlay_core::geom::offset::total_area;
use inlay_core::model::{Model, Triangle};
use std::time::Instant;

fn main() {
    let mut args = std::env::args().skip(1);
    let margin: f64 = args.next().expect("margin").parse().expect("a number");
    for path in args {
        let bytes = std::fs::read(&path).expect("the file");
        let values: Vec<f64> = bytes
            .chunks_exact(4)
            .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64)
            .collect();
        let triangles: Vec<Triangle> = values
            .chunks_exact(9)
            .map(|v| [[v[0], v[1], v[2]], [v[3], v[4], v[5]], [v[6], v[7], v[8]]])
            .collect();
        let start = Instant::now();
        let model = Model::new(&triangles);
        let made = start.elapsed();
        let start = Instant::now();
        let heights = model.flat_heights();
        let found = start.elapsed();
        let through: f64 = total_area(model.footprint()) - total_area(model.outline());
        println!(
            "\n{path}: {} triangles; model {made:.1?}, heights {found:.1?}; outline {} piece(s), {:.1} mm2, ways through {:.1} mm2",
            triangles.len(),
            model.outline().len(),
            total_area(model.outline()),
            through,
        );
        for height in heights {
            let start = Instant::now();
            let areas = model.areas_at(height, margin);
            let took = start.elapsed();
            let floor = total_area(&model.floors_at(height));
            let each: Vec<String> = areas
                .iter()
                .map(|a| {
                    format!(
                        "{:.1}{}{}",
                        a.region.area(),
                        if a.open { " open" } else { "" },
                        match a.region.holes.len() {
                            0 => String::new(),
                            n => format!(" with {n} island(s)"),
                        }
                    )
                })
                .collect();
            println!(
                "  at {height:.3}: floor seen {floor:.1} mm2; {} area(s) in {took:.1?}: {}",
                areas.len(),
                each.join("; ")
            );
        }
    }
}
