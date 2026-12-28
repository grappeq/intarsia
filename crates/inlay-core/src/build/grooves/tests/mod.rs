//! A step that cuts picked grooves while the bar turns: its file held against the part and the
//! bar ([`judged`], [`cuts`]), and what refuses it and what it says ([`said`]).

mod cuts;
mod judged;
mod said;
#[allow(dead_code)]
#[path = "../../../grooves/tests/shapes.rs"]
mod shapes;

use std::f64::consts::{PI, TAU};

use super::turning_tasks::{Far, Scene};
use super::*;
use crate::axis::BarShape;
use crate::build::{build_listed, Grooves};
use crate::grooves::grooves_of;
use crate::model::Triangle;
use crate::turn::tests::step;
use judged::{judged, Judged};
use shapes::{bar, cut, from_nearest, Section, Stretch, LONG, R, ROUND};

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

/// A point of the middle of each groove that is found in a part.
fn middles(part: &[Triangle]) -> Vec<[f64; 3]> {
    let found = grooves_of(part).unwrap().grooves;
    found.iter().map(|groove| groove.middle[groove.middle.len() / 2]).map(|[x, angle]| [x, 4.0 * angle.cos(), 4.0 * angle.sin()]).collect()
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
    on(|_| R, LONG, 2, section, deep, lead)
}

/// A groove with upright walls, `wide` across its floor, where it is `within` the part.
fn slot(wide: f64, deep: f64, lead: f64, within: impl Fn(f64) -> bool, along: &[Stretch]) -> Vec<Triangle> {
    let half = wide * slant(lead, R - deep) / 2.0 / (R - deep);
    bar(along, &[(-half, half, 40), (half, TAU - half, 260)], |x| x * TAU / lead, |x, a| if a.abs() < half && within(x) { R - deep } else { R })
}
