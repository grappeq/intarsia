//! The lists the cases build: for each kind of step that reads the stock
//! after a turn, the material, its parts, the steps of side 1, the turns and
//! the steps after them, with their cuts near the stock's edges on both axes
//! so that a shift of a cell along either would show.
//!
//! The sizes, and where side 2's grid starts along each axis the lie
//! reverses, `e = w - nx * cell`, so that its cells are side 1's (the cell is
//! 0.05 mm up to 5,000 mm² of material, 0.08 mm at 100 by 100):
//!
//! | Kind | Whole | e | Off | e along X, Y |
//! |---|---|---|---|---|
//! | rest, stands, facing, locate | 60 by 40 | 0 | 60.02 by 40.03 | +0.02, -0.02 (0.4 of a cell each) |
//! | down to the part | 75 by 65 | 0 | 75.02 by 65.03 | +0.02, -0.02 (0.4 of a cell each) |
//! | typed start | 100 by 100 | 0 | 100.03 by 100.05 | +0.03, -0.03 (0.375 of a cell each) |

use std::rc::Rc;

use super::{Over, Size};
use crate::against::{Grid, Maps, ModelMap};
use crate::geom::fixtures::rect;
use crate::model::fixtures::{band, cap, cap_down};
use crate::model::Triangle;
use crate::parts::Parts;
use crate::project::{DesignRegion, Layer, PassDirection, Pattern, PlacedModel, Project, Side, Step, Task, Up};
use crate::turn::Turn;

/// The kinds of step the cases are of.
pub(super) const KINDS: [&str; 6] = ["rest", "stands", "facing", "locate", "down_to_part", "typed_start"];

/// A list to take through: the project, its parts at hand, and their maps
/// for the check.
pub(super) struct Scene {
    pub(super) p: Project,
    pub(super) parts: Parts,
    pub(super) maps: Maps,
}

/// The scene of a case.
pub(super) fn scene(kind: &str, size: Size, over: Over) -> Scene {
    match kind {
        "rest" | "stands" | "facing" | "locate" => on_the_board(kind, size, over),
        "down_to_part" => down_to_part(size, over),
        "typed_start" => typed_start(size, over),
        other => panic!("no scene of kind {other}"),
    }
}

/// The material's thickness on the board.
const T: f64 = 6.0;

/// A plate `w` by `h`, `t` thick, with its lower left corner at the origin,
/// flat on both faces: as a model's file has it.
fn plate(w: f64, h: f64, t: f64) -> Vec<Triangle> {
    let ring = rect(0.0, 0.0, w, h);
    let mut part = band(&ring, t, &ring, 0.0);
    part.extend(cap(&ring, t));
    part.extend(cap_down(&ring, 0.0));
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

/// A drawn rectangle on layer 0.
fn shape(id: u32, [x0, y0, x1, y1]: [f64; 4]) -> DesignRegion {
    DesignRegion { open: false, id, color: None, layer: 0, outer: rect(x0, y0, x1, y1), holes: vec![], feature: None }
}

/// A circle of 64 sides on layer 0, worked out without sines and cosines,
/// whose last bits may differ from one machine's library to another's.
pub(super) fn circle(id: u32, at: [f64; 2], diameter: f64) -> DesignRegion {
    let r = diameter / 2.0;
    let quarter: Vec<[f64; 2]> = (0..16)
        .map(|k| {
            let t = k as f64 / 16.0;
            let d = 1.0 + t * t;
            [(1.0 - t * t) / d, 2.0 * t / d]
        })
        .collect();
    let mut outer = Vec::new();
    for turn in 0..4 {
        for &[c, s] in &quarter {
            let [x, y] = match turn {
                0 => [c, s],
                1 => [-s, c],
                2 => [-c, -s],
                _ => [s, -c],
            };
            outer.push([at[0] + r * x, at[1] + r * y]);
        }
    }
    DesignRegion { outer, ..shape(id, [0.0; 4]) }
}

/// A step of the test board's kind.
fn step(id: &str, regions: Vec<u32>, task: Task) -> Step {
    Step { id: id.into(), name: id.into(), region_ids: regions, task, ..crate::build::tests::project().steps[0].clone() }
}

/// A pocket of drawn shapes, `depth` deep, with `tool`.
fn pocket(id: &str, regions: Vec<u32>, depth: f64, tool: &str) -> Step {
    step(
        id,
        regions,
        Task::Pocket {
            depth,
            start_depth: 0.0,
            pattern: Pattern::Offset,
            direction: PassDirection::Longer,
            clearing_tool_ids: vec![tool.into()],
            rest: false,
        },
    )
}

/// As [`pocket`], clearing only what is left.
fn rest(id: &str, regions: Vec<u32>, depth: f64, tool: &str) -> Step {
    let mut step = pocket(id, regions, depth, tool);
    if let Task::Pocket { rest, .. } = &mut step.task {
        *rest = true;
    }
    step
}

/// A contour outside the shapes, right through, with tabs by the spacing.
fn ring(id: &str, regions: Vec<u32>) -> Step {
    step(
        id,
        regions,
        Task::Contour {
            side: Side::Outside,
            depth: None,
            start_depth: 0.0,
            tabs: true,
            tabs_by: Default::default(),
            tabs_at: Vec::new(),
            tabs_free: Vec::new(),
            tool_id: Some("t-endmill".into()),
        },
    )
}

/// The turns of `over`, ids `t` and `u`, the last measured from the
/// locator hole of shape `hole` where one is given, with `second`.
fn turns(over: Over, hole: Option<(u32, u32)>) -> Vec<Step> {
    let axes = over.axes();
    axes.iter()
        .enumerate()
        .map(|(k, &about)| {
            let id = ["t", "u"][k];
            let origin = hole.filter(|_| k + 1 == axes.len()).map(|(hole, second)| crate::locate::TurnOrigin { hole, second: Some(second) });
            step(id, Vec::new(), Task::Turn(Turn { origin, ..Turn::over(about) }))
        })
        .collect()
}

/// The material's size and its drawing's: the page is the stock.
fn sized(p: &mut Project, [w, h]: [f64; 2]) {
    p.machine.travel = [p.machine.travel[0].max(w + 10.0), p.machine.travel[1].max(h + 10.0)];
    let design = p.design.as_mut().unwrap();
    (design.width, design.height) = (w, h);
}

/// The maps of `parts` on the grid of `p`.
fn maps_of(p: &Project, parts: &[(&PlacedModel, &[Triangle])]) -> Maps {
    let grid = Grid::of(p).unwrap();
    let mut maps = Maps::default();
    for (placed, triangles) in parts {
        maps.keep(ModelMap::new(triangles, placed, grid, p.base.thickness).unwrap()).unwrap();
    }
    maps
}

/// The parts at hand.
fn at_hand(parts: &[(&PlacedModel, &[Triangle])]) -> Parts {
    parts.iter().fold(Parts::none(), |all, (placed, triangles)| all.with(placed.id, Rc::new(crate::parts::placed(triangles, placed))))
}

/// A short end mill: the test board's, with 3 mm of cutting edge.
fn short_mill() -> crate::tools::Tool {
    let mut short = crate::tools::fixtures::end_mill();
    short.id = "t-short".into();
    short.name = "Ø3.175×3".into();
    short.flute_length = Some(3.0);
    short
}

/// The board, 6 thick, 60 by 40 or 60.02 by 40.03, with two plates: A, 12
/// by 14 at 16, 13, with a strip beside each of its long edges; B, 10 by
/// 10 at 40, 15, with a contour round it right through on tabs. Side 1
/// pockets two holes right through near the lower left and upper right
/// corners, pockets the strips 3 deep and cuts the contour; side 2 pockets
/// the strips 2 deep, leaving a web of 1 mm beside A; then the steps of the
/// kind.
///
/// - rest: a pocket with the 6 mm end mill round each hole, near the
///   corners, 2 deep, then only what is left of it with the 3.175 mm one.
/// - stands: the same wide pocket, then one 4 deep, over the hole and
///   inside what the wide one clears, with a bit of 3 mm of edge, which
///   stands on the stock.
/// - facing: a V-carve inlay near the left and back edges, its plug glued
///   in, and a facing of what stands above the surface with its margin and
///   its height from the list.
/// - locate: on side 1, pin holes, with their mirrors and the board under
///   the material, and locator holes for the probe, one near the front edge,
///   the other in a pocket 5.5 deep round it; the last turn measured from
///   the second, with the first to set the angle by.
fn on_the_board(kind: &str, size: Size, over: Over) -> Scene {
    let mut p = crate::build::tests::project();
    p.base.thickness = T;
    sized(&mut p, if size == Size::Whole { [60.0, 40.0] } else { [60.02, 40.03] });
    p.tools.push(crate::build::tests::big_end_mill());
    p.tools.push(short_mill());
    // The V-bit cuts as the V-carve inlay's tests have it.
    p.tools[1].cutting = crate::build::tests::vcarve_project(true).tools[1].cutting.clone();
    let a = (placed(1, [16.0, 13.0], [12.0, 14.0, T]), plate(12.0, 14.0, T));
    let b = (placed(2, [40.0, 15.0], [10.0, 10.0, T]), plate(10.0, 10.0, T));
    let design = p.design.as_mut().unwrap();
    design.layers = vec![Layer { id: 0, name: "Drawing".into(), hidden: false, locked: false, color: None, model: None }];
    for (placed, _) in [&a, &b] {
        design.layers.push(Layer { id: placed.id, name: placed.name.clone(), hidden: false, locked: true, color: None, model: Some(placed.id) });
    }
    design.models = vec![a.0.clone(), b.0.clone()];
    design.regions = vec![
        shape(10, [2.03, 2.04, 9.01, 8.02]),
        shape(11, [51.02, 32.03, 58.01, 38.04]),
        shape(12, [10.03, 13.0, 16.0, 27.0]),
        shape(13, [28.0, 13.0, 33.02, 27.0]),
        shape(15, [40.0, 15.0, 50.0, 25.0]),
        shape(20, [1.02, 1.03, 14.04, 11.01]),
        shape(21, [45.03, 29.02, 59.01, 39.04]),
        shape(22, [2.02, 28.03, 7.01, 35.04]),
        shape(23, [3.52, 3.53, 11.54, 8.51]),
        shape(24, [47.53, 31.52, 56.51, 36.54]),
        circle(30, [24.0, 34.0], 3.0),
        circle(31, [34.0, 3.4], 3.0),
        shape(32, [20.02, 30.03, 28.01, 38.04]),
        circle(33, [14.0, 36.0], 3.0),
        circle(34, [44.0, 5.0], 3.0),
    ];
    let mut steps = vec![pocket("holes", vec![10, 11], T, "t-endmill"), pocket("strips", vec![12, 13], 3.0, "t-endmill"), ring("ring", vec![15])];
    let mut hole = None;
    if kind == "locate" {
        let locate = |id: &str, regions: Vec<u32>, with| {
            step(id, regions, Task::Locate(crate::locate::Locate { tool_id: Some("t-endmill".into()), ..crate::locate::Locate::new(with) }))
        };
        steps.push(locate("pins", vec![33, 34], crate::locate::With::Pins));
        steps.push(locate("l", vec![30, 31], crate::locate::With::Probe));
        steps.push(pocket("thin", vec![32], 5.5, "t-endmill"));
        hole = Some((30, 31));
    }
    steps.extend(turns(over, hole));
    steps.push(pocket("webs", vec![12, 13], 2.0, "t-endmill"));
    match kind {
        "rest" => {
            steps.push(pocket("wide", vec![20, 21], 2.0, "t-big"));
            steps.push(rest("rest", vec![20, 21], 2.0, "t-endmill"));
        }
        "stands" => {
            steps.push(pocket("wide", vec![20, 21], 2.0, "t-big"));
            steps.push(pocket("short", vec![23, 24], 4.0, "t-short"));
        }
        "facing" => {
            let mut inlay = crate::build::tests::vcarve_project(true).steps[0].clone();
            inlay.id = "inlay".into();
            inlay.region_ids = vec![22];
            if let Task::Vcarve { plug_margin, .. } = &mut inlay.task {
                *plug_margin = 2.0;
            }
            steps.push(inlay);
            steps.push(step("glue", Vec::new(), Task::Glue { inlay_id: "inlay".into() }));
            steps.push(step(
                "trim",
                vec![22],
                Task::Facing {
                    above: 0.0,
                    above_auto: true,
                    depth: 0.0,
                    start_depth: 0.0,
                    margin: 1.0,
                    margin_auto: true,
                    pattern: Pattern::Raster,
                    direction: PassDirection::Longer,
                    stop: Default::default(),
                    stop_past: 0.0,
                    tool_id: Some("t-endmill".into()),
                },
            ));
        }
        _ => {}
    }
    p.steps = steps;
    p.validate().unwrap();
    let parts = [(&a.0, a.1.as_slice()), (&b.0, b.1.as_slice())];
    Scene { maps: maps_of(&p, &parts), parts: Parts::none(), p }
}

/// The pocket down to the part of the plate with two hollows (the tests of
/// pockets down to the part have it), 10 thick, 75 by 65 or 75.02 by 65.03,
/// cut on side 1 with a hole right through near the lower left corner; after
/// the turns, a pocket of only what is left round the hole, and the same
/// pocket down to the part again: refused after one turn over, for its
/// shapes are of the face first up, then underneath; built about X then Y,
/// with that face up again.
fn down_to_part(size: Size, over: Over) -> Scene {
    use super::super::down_to_part::down_to_the_part::{down, to, two_hollows};
    let (mut p, _) = down(&two_hollows(), 10.0, &["t-endmill"], to(0.0));
    sized(&mut p, if size == Size::Whole { [75.0, 65.0] } else { [75.02, 65.03] });
    let design = p.design.as_mut().unwrap();
    design.regions.push(shape(10, [2.03, 2.04, 9.01, 8.02]));
    design.regions.push(shape(20, [1.02, 1.03, 14.04, 11.01]));
    let mut again = p.steps[0].clone();
    again.id = "p-again".into();
    let mut steps = vec![p.steps[0].clone(), pocket("hole", vec![10], 10.0, "t-endmill")];
    steps.extend(turns(over, None));
    steps.push(rest("rest", vec![20], 2.0, "t-endmill"));
    steps.push(again);
    p.steps = steps;
    p.validate().unwrap();
    let part = two_hollows();
    let placed = p.design.as_ref().unwrap().models[0].clone();
    let parts = [(&placed, part.as_slice())];
    Scene { maps: maps_of(&p, &parts), parts: at_hand(&parts), p }
}

/// Three pockets one in another in a part 12 thick, 100 by 100 or 100.03
/// by 100.05 (the tests of levels have it): on side 1 the outer pocket, the
/// inner one with its start typed at its floor, 3 mm, and a hole right
/// through near the lower left corner; after the turns, a pocket of only
/// what is left round the hole, and the inner pocket again: refused after
/// one turn over, for its shapes are of the face first up, then underneath;
/// built about X then Y, with that face up again.
fn typed_start(size: Size, over: Over) -> Scene {
    let (n, _) = super::super::levels::three_deep();
    let mut p = n.p.clone();
    sized(&mut p, if size == Size::Whole { [100.0, 100.0] } else { [100.03, 100.05] });
    let design = p.design.as_mut().unwrap();
    design.regions.push(shape(10, [2.03, 2.04, 9.01, 8.02]));
    design.regions.push(shape(20, [1.02, 1.03, 14.04, 11.01]));
    let inner = n.pocket("inner", &[6.0], &[(6.0, Some(3.0), None)]);
    let mut again = inner.clone();
    again.id = "inner-again".into();
    let mut steps = vec![n.pocket("outer", &[9.0], &[]), inner, pocket("hole", vec![10], 12.0, "t-endmill")];
    steps.extend(turns(over, None));
    steps.push(rest("rest", vec![20], 2.0, "t-endmill"));
    steps.push(again);
    p.steps = steps;
    p.validate().unwrap();
    // The part as the levels' tests make it, on this size's grid.
    let placed = p.design.as_ref().unwrap().models[0].clone();
    let part = super::super::tied_pocket_contour::three_nested_pockets();
    let parts = [(&placed, part.as_slice())];
    Scene { maps: maps_of(&p, &parts), parts: at_hand(&parts), p }
}
