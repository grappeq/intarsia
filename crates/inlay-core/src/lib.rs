//! Core of Intarsia: geometry, toolpaths, G-code, simulation.
//!
//! Pure Rust with no browser dependencies, so everything here is tested natively.

pub mod against;
pub mod around;
pub mod asked;
pub mod axis;
pub mod between;
pub mod analysis;
pub mod build;
pub mod drawn_threads;
pub mod edges;
pub mod export;
pub mod features;
pub mod feeds;
pub mod file;
pub mod finish;
pub mod finish_step;
pub mod gcode;
pub mod geom;
pub mod grooves;
pub mod heights;
pub mod holes;
pub mod import;
pub mod lathe;
pub mod levels;
pub mod locate;
pub mod matching;
pub mod model;
pub mod naming;
pub mod pieces;
pub mod ops;
pub mod parts;
pub mod post;
pub mod progress;
pub mod project;
pub mod scaled;
pub mod screws;
pub mod sheet;
pub mod sim;
pub mod starter;
pub mod stick_out;
pub mod surface;
pub mod threads;
pub mod thumbnail;
pub mod tilt;
pub mod timeline;
pub mod toolpath;
pub mod tools;
pub mod turn;
pub mod views;

/// Version of the core, shown in the UI to confirm the WebAssembly module loaded.
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
