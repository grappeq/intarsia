//! A step that cuts picked grooves while the bar turns: its file held against the part and the
//! bar ([`judged`], [`cuts`]), what refuses it and what it says ([`said`]), and
//! the list its grooves are picked from ([`listed`]).

mod bar_angles;
mod cuts;
mod depth_by_depth;
pub(super) mod judged;
mod listed;
mod past_the_end;
mod said;
#[allow(dead_code)]
#[path = "../../../grooves/tests/shapes.rs"]
mod shapes;

use std::f64::consts::{PI, TAU};

use super::turning_tasks::{Far, Scene};
use super::*;
use crate::axis::BarShape;
use crate::build::{build_listed, Grooves};
use crate::grooves::{grooves_of, Groove};
use crate::lathe::Outline;
use crate::model::Triangle;
use crate::turn::tests::step;
use judged::{judged, Judged};
use shapes::{bar, cut, from_nearest, Section, Stretch, LONG, R, ROUND};

const SHORT: &[Stretch] = &[(0.0, 10.0, 50)];

/// Where the part's low end is along the bar.
const LOW: f64 = 30.0;

/// A mill that goes 0.6 deep a pass.
fn mill(id: &str, kind: ToolKind, diameter: f64) -> Tool {
    let mut tool = end_mill();
    (tool.id, tool.name, tool.kind, tool.diameter) = (id.into(), id.into(), kind, diameter);
    (tool.cutting[0].stepover, tool.cutting[0].stepdown) = (diameter * 0.4, 0.6);
    tool
}

fn mills() -> Vec<Tool> {
    let flat = [1.0, 1.2, 2.0, 3.0].map(|d| mill(&format!("flat {d}"), ToolKind::FlatEnd, d));
    let ball = [1.0, 2.0].map(|d| mill(&format!("ball {d}"), ToolKind::BallEnd, d));
    let again = mill("ball 2 again", ToolKind::BallEnd, 2.0);
    let v = Tool { tip_diameter: Some(0.1), tip_angle: Some(90.0), ..mill("v 90", ToolKind::VBit, 6.0) };
    flat.into_iter().chain(ball).chain([again, v]).collect()
}

/// The point halfway along each groove that is found in a part, on its floor.
fn middles(part: &[Triangle]) -> Vec<[f64; 3]> {
    grooves_of(part).unwrap().grooves.iter().map(|groove| middle_of(part, groove)).collect()
}

fn middle_of(part: &[Triangle], groove: &Groove) -> [f64; 3] {
    let (line, outline) = (&groove.middle, Outline::of(part));
    let floor = |x: f64| outline.at(x) - groove.depth;
    let long = |leg: &[[f64; 2]]| (leg[1][0] - leg[0][0]).hypot((leg[1][1] - leg[0][1]) * floor(leg[0][0]));
    let mut left = line.windows(2).map(long).sum::<f64>() / 2.0;
    let leg = line.windows(2).find(|leg| {
        left -= long(leg);
        left <= 0.0
    });
    let leg = leg.unwrap();
    let [x, angle] = [0, 1].map(|k| leg[1][k] + (leg[1][k] - leg[0][k]) * left / long(leg));
    let out = floor(x);
    // Rounded: a project's file keeps every place of a short number.
    [x, out * angle.cos(), out * angle.sin()].map(|v| (v * 1e6).round() / 1e6)
}

fn grooves(id: &str, picked: Vec<[f64; 3]>, tools: &[&str]) -> Step {
    step(id, Vec::new(), Task::Grooves(Grooves { picked, clearing_tool_ids: tools.iter().map(|id| id.to_string()).collect(), ..Grooves::new(1) }))
}

/// A bar 100 long with a part in it, and the step "x" on all of its grooves.
fn in_a(shape: BarShape, far: Far, thick: f64, part: &[Triangle], low: f64, tools: &[&str]) -> Scene {
    let mut scene = Scene::bar_of(shape, far, [100.0, thick]).with(part, low, [0.0; 2]);
    scene.p.tools.extend(mills());
    scene.steps(vec![grooves("x", middles(part), tools)])
}

/// The same in a round bar on the tailstock.
fn scene(part: &[Triangle], thick: f64, tools: &[&str]) -> Scene {
    in_a(BarShape::Round, Far::Tailstock, thick, part, LOW, tools)
}

fn moved(part: &[Triangle], low: f64) -> Vec<Triangle> {
    part.iter().map(|t| t.map(|[x, y, z]| [x + low, y, z])).collect()
}

fn file_of(scene: &Scene) -> Result<Built, Vec<String>> {
    build_listed(&scene.p, "x", Part::Pocket, None, None, &scene.parts)
}

/// The file of the step, held against the part and against the bar as the file `before` left it: at
/// most 0.005 mm into the part, and at most 0.05 over the row's depth at once.
fn holds(scene: &Scene, part: &[Triangle], before: Option<&Built>) -> Built {
    let file = file_of(scene).unwrap_or_else(|why| panic!("{why:?}"));
    let Judged { into, takes } = judged(scene, &file, part, before);
    assert!(into <= 0.005 && takes <= 0.65, "{into} mm into the part, {takes} at once");
    file
}

/// The same for all grooves of a part in a round bar: what it warns of.
fn cut_out(part: &[Triangle], tools: &[&str]) -> Vec<String> {
    holds(&scene(part, 12.0, tools), &moved(part, LOW), None).warnings
}

/// How much longer a groove of a turn in `lead` mm is than the bar, at a radius.
fn slant(lead: f64, radius: f64) -> f64 {
    (1.0 + (TAU * radius / lead).powi(2)).sqrt()
}

/// `count` grooves of a section, a turn of `lead` mm, in a bar as far out as `land`.
fn on(land: impl Fn(f64) -> f64, along: &[Stretch], count: usize, section: Section, deep: f64, lead: f64) -> Vec<Triangle> {
    let square = slant(lead, R);
    bar(along, ROUND, |x| x * TAU / lead, |x, a| cut(section, deep, land(x), from_nearest(count, a) * R / square))
}

fn wound(section: Section, deep: f64, lead: f64) -> Vec<Triangle> {
    on(|_| R, SHORT, 2, section, deep, lead)
}

/// A groove with upright walls, `wide` across its floor, where it is `within` the part.
fn slot(wide: f64, deep: f64, lead: f64, within: impl Fn(f64) -> bool, along: &[Stretch]) -> Vec<Triangle> {
    let half = wide * slant(lead, R - deep) / 2.0 / (R - deep);
    bar(along, &[(-half, half, 40), (half, TAU - half, 260)], |x| x * TAU / lead, |x, a| if a.abs() < half && within(x) { R - deep } else { R })
}

/// The same with walls as far apart at the top as at the foot, `wide` across the bar.
fn walled(wide: f64, deep: f64, lead: f64) -> Vec<Triangle> {
    let [foot, edge] = [R - deep, R].map(|r| (wide / 2.0 / r).asin());
    // A place of the land right over the foot, for the ends below.
    let part = bar(SHORT, &[(-edge, edge, 40), (edge, foot, 1), (foot, TAU - foot, 260), (TAU - foot, TAU - edge, 1)], |x| x * TAU / lead, |_, a| if a.abs() < edge { R - deep } else { R });
    let moved = |[x, y, z]: [f64; 3]| {
        let (r, way) = (y.hypot(z), x * TAU / lead);
        // The floor alone is wider round the bar than its opening.
        let on = if r > 0.1 && r < R - 0.1 { from_nearest(1, z.atan2(y) - way) * foot / edge + way } else { z.atan2(y) };
        [x, r * on.cos(), r * on.sin()]
    };
    // An end is laid out from the axis, which does not see the foot of a wall that leans over it:
    // the piece over the foot is laid out from there, and the one up the wall has no width.
    let beside = |[x, y, z]: [f64; 3]| from_nearest(1, z.atan2(y) - x * TAU / lead);
    let ends = |t: [[f64; 3]; 3]| {
        let edge_of = |p: &[f64; 3]| p[1].hypot(p[2]) > R - 0.1 && beside(*p).abs() < (edge + foot) / 2.0;
        let Some(top) = t.iter().find(|p| edge_of(p)).filter(|_| t.iter().any(|p| p[1].hypot(p[2]) < 0.1)) else { return t };
        let w = foot * beside(*top).signum() + top[0] * TAU / lead;
        let at = |r: f64| [top[0], r * w.cos(), r * w.sin()];
        let up_the_wall = t.iter().any(|p| (0.1..R - 0.1).contains(&p[1].hypot(p[2])));
        t.map(|p| if up_the_wall && edge_of(&p) { at(R) } else if !up_the_wall && p[1].hypot(p[2]) < 0.1 { at(R - deep) } else { p })
    };
    part.into_iter().map(|t| ends(t.map(moved))).collect()
}
