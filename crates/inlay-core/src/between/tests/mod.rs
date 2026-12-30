//! The check against the parts in a list that turns the material.

use super::*;
use crate::against::Maps;
use crate::geom::fixtures::rect;
use crate::model::fixtures::{band, cap, cap_down};
use crate::model::Triangle;
use crate::project::{DesignRegion, Layer, PassDirection, Pattern, PlacedModel, Step, Task, Up};
use crate::timeline::{timeline_with, Cache, Timeline};
use crate::turn::tests::{step, turn};
use crate::turn::Axis;

mod brass;
mod cells;
mod coarse;
mod depths;
mod edge_breaks;
mod edge_maps;
mod edge_picture;
mod edge_room;
mod edge_unchecked;
mod edge_webs;
mod edges;
mod facing_into;
mod joins;
mod mirror;
mod reach;
mod round;
mod round_checked;
mod round_edges;
mod round_tabs;
mod seen;
mod slant;
mod slant_checked;
mod slant_cuts;
mod slant_hole;
mod slant_least;
mod slant_list;
mod slant_maps;
mod slant_silhouette;
mod slant_steep;
mod sloped;
mod spun;
mod stretches;
mod stretches_list;
mod tabs;
mod under;

/// The material of the brass case: 120 by 60, 6 thick.
const W: f64 = 120.0;
const H: f64 = 60.0;
const T: f64 = 6.0;

/// A plate `w` by `h`, `t` thick, with its lower left corner at the
/// origin, flat on both faces: as a model's file has it.
fn plate(w: f64, h: f64, t: f64) -> Vec<Triangle> {
    let ring = rect(0.0, 0.0, w, h);
    let mut part = band(&ring, t, &ring, 0.0);
    part.extend(cap(&ring, t));
    part.extend(cap_down(&ring, 0.0));
    part
}

/// As [`plate`], with a window right through it: `window` is x0, y0, x1, y1
/// in the plate's own frame.
fn plate_with_window(w: f64, h: f64, t: f64, [x0, y0, x1, y1]: [f64; 4]) -> Vec<Triangle> {
    let (outer, inner) = (rect(0.0, 0.0, w, h), rect(x0, y0, x1, y1));
    let mut part = band(&outer, t, &outer, 0.0);
    part.extend(band(&outer, t, &inner, t));
    part.extend(band(&inner, 0.0, &inner, t));
    part.extend(band(&outer, 0.0, &inner, 0.0));
    part
}

/// A part placed with its box's lower left corner at `at`, standing on the
/// stock's bottom.
fn placed(id: u32, at: [f64; 2], size: [f64; 3]) -> PlacedModel {
    PlacedModel {
        id,
        fingerprint: format!("{id:064x}"),
        name: format!("part {id}"),
        body: None,
        up: Up::PlusZ,
        tilt: None,
        scale: 1.0,
        turn: 0.0,
        at,
        lift: 0.0,
        size,
    }
}

/// A drawn rectangle.
fn shape(id: u32, [x0, y0, x1, y1]: [f64; 4]) -> DesignRegion {
    DesignRegion { open: false, id, color: None, layer: 0, outer: rect(x0, y0, x1, y1), holes: vec![], feature: None }
}

/// A pocket of drawn shapes, `depth` deep, with the 3.175 end mill.
fn pocket(id: &str, regions: Vec<u32>, depth: f64) -> Step {
    step(
        id,
        regions,
        Task::Pocket {
            start_depth: 0.0,
            pattern: Pattern::Offset,
            direction: PassDirection::Longer,
            depth,
            clearing_tool_ids: vec!["t-endmill".into()],
            rest: false,
        },
    )
}

/// A material `W` by `H`, `T` thick, with the parts and the shapes given
/// and the steps.
fn material(parts: &[(PlacedModel, Vec<Triangle>)], shapes: Vec<DesignRegion>, steps: Vec<Step>) -> (Project, Maps) {
    sized(W, H, parts, shapes, steps)
}

/// As [`material`], of a material `w` by `h`, on a machine that takes it.
fn sized(w: f64, h: f64, parts: &[(PlacedModel, Vec<Triangle>)], shapes: Vec<DesignRegion>, steps: Vec<Step>) -> (Project, Maps) {
    let mut p = crate::build::tests::project();
    p.base.thickness = T;
    p.steps = steps;
    p.machine.travel = [p.machine.travel[0].max(w + 10.0), p.machine.travel[1].max(h + 10.0)];
    let design = p.design.as_mut().unwrap();
    (design.width, design.height) = (w, h);
    design.layers = vec![Layer { id: 0, name: "Drawing".into(), hidden: false, locked: false, color: None, model: None }];
    for (placed, _) in parts {
        design.layers.push(Layer { id: placed.id, name: placed.name.clone(), hidden: false, locked: true, color: None, model: Some(placed.id) });
    }
    design.models = parts.iter().map(|(placed, _)| placed.clone()).collect();
    design.regions = shapes;
    p.validate().unwrap();
    let grid = Grid::of(&p).unwrap();
    let mut maps = Maps::default();
    for (placed, triangles) in parts {
        maps.keep(ModelMap::new(triangles, placed, grid, T).unwrap()).unwrap();
    }
    (p, maps)
}

/// The strips beyond the brass plate's short ends.
const LEFT: [f64; 4] = [2.0, 10.0, 10.0, 50.0];
const RIGHT: [f64; 4] = [110.0, 10.0, 118.0, 50.0];

/// The brass case: a plate 100 by 40 in the middle of the material, a strip
/// beyond each short end pocketed 3 deep, the material turned over `about`,
/// and the same strips pocketed `second` deep from the other face.
fn brass(about: Axis, second: f64) -> (Project, Maps) {
    material(
        &[(placed(1, [10.0, 10.0], [100.0, 40.0, T]), plate(100.0, 40.0, T))],
        vec![shape(10, LEFT), shape(11, RIGHT)],
        vec![pocket("one", vec![10, 11], 3.0), turn("t", about), pocket("two", vec![10, 11], second)],
    )
}

/// The list taken through with the parts checked, every step without an
/// error or a problem.
fn run(p: &Project, maps: &Maps) -> Timeline {
    run_in(p, maps, &mut Cache::default())
}

fn run_in(p: &Project, maps: &Maps, cache: &mut Cache) -> Timeline {
    let t = timeline_with(p, cache, Some(maps)).unwrap();
    for went in &t.steps {
        assert!(went.errors.is_empty(), "{}: {:?}", went.step_id, went.errors);
        assert!(went.problems.is_empty(), "{}: {:?}", went.step_id, went.problems);
    }
    t
}

/// Whether a place in the drawing's frame lies in a rectangle, by a hair.
fn inside(at: [f64; 2], [x0, y0, x1, y1]: [f64; 4]) -> bool {
    at[0] >= x0 - 0.1 && at[0] <= x1 + 0.1 && at[1] >= y0 - 0.1 && at[1] <= y1 + 0.1
}

/// The most material left between the sides in a thinned difference: the
/// largest value of a block with [`THIN_BETWEEN`].
fn most_between(against: &[f32], kinds: &[u8]) -> Option<f32> {
    against.iter().zip(kinds).filter(|(_, k)| *k & THIN_BETWEEN != 0).map(|(v, _)| *v).reduce(f32::max)
}
