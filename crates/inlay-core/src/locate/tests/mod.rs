//! Locating holes, the origin of the files after a turn on a locator hole,
//! what the turn says of it, and how each side's origin is found again.

use super::*;
use crate::build::{build, Built, Part};
use crate::project::{DesignRegion, Step};
use crate::timeline::{timeline_with, Cache, Timeline};
use crate::tools::{CuttingSettings, Material, Tool, ToolKind};
use crate::turn::tests::{board, pocket, step, turn};
use crate::turn::Turn;

mod cache;
mod check;
pub(crate) mod file;
mod found;
mod origin;
mod pins;
mod step;

/// A drill `diameter` wide, with a 118 degree point and 20 mm of flutes.
pub(crate) fn drill(id: &str, diameter: f64) -> Tool {
    Tool {
        id: id.into(),
        tip_angle: Some(118.0),
        flute_length: Some(20.0),
        length: Some(50.0),
        flutes: Some(2),
        cutting: vec![CuttingSettings::new(Material::HARDWOOD, 8000, 300.0, 100.0, 1.0, 2.0)],
        ..Tool::new(format!("D{diameter} Drill"), ToolKind::Drill, diameter)
    }
}

/// How far a 118 degree point of a drill `diameter` wide goes below its
/// full width.
fn point(diameter: f64) -> f64 {
    diameter / 2.0 / 59f64.to_radians().tan()
}

/// A circle drawn with 64 sides.
pub(crate) fn circle(id: u32, at: [f64; 2], diameter: f64) -> DesignRegion {
    DesignRegion {
        id,
        color: None,
        layer: 0,
        outer: (0..64)
            .map(|k| {
                let a = k as f64 / 64.0 * std::f64::consts::TAU;
                [at[0] + diameter / 2.0 * a.cos(), at[1] + diameter / 2.0 * a.sin()]
            })
            .collect(),
        holes: Vec::new(),
        open: false,
        feature: None,
    }
}

/// Where the locating holes of the plate are drawn: shapes 2 and 3 for the
/// probe, shape 4 for pins, shape 5 a triangle whose centre of area is not
/// the middle of the rectangle round it.
const SHAPE_2: [f64; 2] = [10.0, 32.0];
const SHAPE_3: [f64; 2] = [28.0, 33.0];
const SHAPE_4: [f64; 2] = [12.0, 37.0];

/// The board, 60 wide, 40 deep and 6 thick (shapes 0 and 1 as the turn's
/// tests have them), with circles of 3 mm at shapes 2, 3 and 4, a triangle,
/// shape 5, with its centre of area at 51, 22, a rectangle round shape 2,
/// shape 6, and drills of 6 and 4.1 mm.
pub(crate) fn plate(steps: Vec<Step>) -> Project {
    let mut p = board(steps);
    let design = p.design.as_mut().unwrap();
    design.regions.push(circle(2, SHAPE_2, 3.0));
    design.regions.push(circle(3, SHAPE_3, 3.0));
    design.regions.push(circle(4, SHAPE_4, 3.0));
    design.regions.push(DesignRegion {
        outer: vec![[49.0, 20.0], [54.0, 20.0], [50.0, 26.0]],
        ..circle(5, [0.0, 0.0], 1.0)
    });
    design.regions.push(DesignRegion {
        outer: vec![[3.0, 27.0], [17.0, 27.0], [17.0, 39.0], [3.0, 39.0]],
        ..circle(6, [0.0, 0.0], 1.0)
    });
    p.tools.push(drill("t-d6", 6.0));
    p.tools.push(drill("t-d41", 4.1));
    p
}

/// Locating holes found again `with`, on `regions`, cut with `tool`.
pub(crate) fn locate(id: &str, regions: Vec<u32>, with: With, tool: &str) -> Step {
    step(id, regions, Task::Locate(Locate { tool_id: Some(tool.into()), ..Locate::new(with) }))
}

/// A turn over `about`, its files measured from the locator hole of shape
/// `hole`, with a second one where given.
pub(crate) fn turned(id: &str, about: Axis, hole: u32, second: Option<u32>) -> Step {
    step(id, Vec::new(), Task::Turn(Turn { origin: Some(TurnOrigin { hole, second }), ..Turn::over(about) }))
}

/// To the thousandth.
fn thousandth(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0 + 0.0
}

/// Where a file's tool goes straight down while cutting, in the file's own
/// numbers, to the thousandth: each place once, in the order first met.
pub(crate) fn plunges(gcode: &str) -> Vec<[f64; 2]> {
    let read = crate::gcode::interpret_at(gcode, [0.0; 3]).unwrap();
    let mut out: Vec<[f64; 2]> = Vec::new();
    for s in read.segments.iter().filter(|s| !s.rapid && s.to[2] < s.from[2]) {
        if (s.from[0] - s.to[0]).abs() < 1e-9 && (s.from[1] - s.to[1]).abs() < 1e-9 {
            let at = [thousandth(s.to[0]), thousandth(s.to[1])];
            if !out.contains(&at) {
                out.push(at);
            }
        }
    }
    out
}

/// The deepest a file cuts, in its own numbers.
fn deepest(gcode: &str) -> f64 {
    let read = crate::gcode::interpret_at(gcode, [0.0; 3]).unwrap();
    read.segments.iter().filter(|s| !s.rapid).map(|s| s.to[2]).fold(f64::INFINITY, f64::min)
}

/// Two lists of places hold the same places to within `within`, in any order.
fn same_places(a: &[[f64; 2]], b: &[[f64; 2]], within: f64) -> bool {
    let near = |p: &[f64; 2], q: &[f64; 2]| (p[0] - q[0]).abs() <= within && (p[1] - q[1]).abs() <= within;
    a.len() == b.len() && a.iter().all(|p| b.iter().any(|q| near(p, q))) && b.iter().all(|q| a.iter().any(|p| near(p, q)))
}

/// The header of a file: its comment lines at the top, without brackets.
fn header(gcode: &str) -> Vec<String> {
    gcode
        .lines()
        .take_while(|l| l.starts_with('('))
        .map(|l| l.trim_start_matches('(').trim_end_matches(')').to_string())
        .collect()
}

/// The list taken through from nothing.
fn through(p: &Project) -> Timeline {
    timeline_with(p, &mut Cache::default(), None).unwrap()
}

/// The file of the stock that cuts step `id`, as the list made it.
fn file_of<'a>(t: &'a Timeline, id: &str) -> &'a Built {
    let file = t.files.iter().find(|f| f.step_ids.iter().any(|s| s == id)).unwrap();
    assert!(file.errors.is_empty(), "{:?}", file.errors);
    file.built.as_ref().unwrap()
}

/// The step of the list by its id.
fn went<'a>(t: &'a Timeline, id: &str) -> &'a crate::timeline::StepRun {
    t.steps.iter().find(|s| s.step_id == id).unwrap()
}

/// The part's own file of step `id`, built alone.
fn own(p: &Project, id: &str) -> Built {
    build(p, id, Part::Pocket).unwrap_or_else(|e| panic!("{id}: {e:?}"))
}
