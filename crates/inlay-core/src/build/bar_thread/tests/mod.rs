//! A thread by its numbers on a peg: what its file cuts, measured from the moves that are read back
//! ([`measured`]) and held against published tables ([`cuts`]) and against the part beside the
//! thread ([`ends`]), and what refuses it and is said ([`said`]).
//! Its cut held against the part, which has no thread: a sound one ([`checked`]) and one that went
//! wrong ([`faults`]). And what it leaves of the bar for the steps after it ([`stands`]),
//! above all of the stems and the necks that it runs on over ([`stems`]).
//! What a shank is taken for whose beginning nobody typed ([`unknown_shank`]), a square bar's corners
//! under what of the V does not cut ([`corners`]), and how a peg's thickness is said ([`thickness`]).
//!
//! One that is drawn on the part: where it lies as it is read ([`drawn`]), what its file cuts
//! ([`drawn_cut`]), its cut held against the part ([`drawn_checked`]), and what refuses it
//! ([`drawn_said`]).

mod checked;
mod faults;
mod corners;
mod cuts;
mod drawn;
mod drawn_checked;
mod drawn_cut;
mod drawn_said;
mod ends;
mod facts;
mod listed;
mod measured;
mod past_the_end;
mod pegs;
mod said;
mod stands;
mod stems;
mod thickness;
mod unknown_shank;

use super::grooves::judged::{goes_into, judged};
use super::turning_tasks::{Far, Scene};
use super::*;
use crate::axis::BarShape;
use crate::build::{build_listed, BarThread};
use crate::lathe::tests::shapes::turned;
use crate::model::Triangle;
use crate::project::Hand;
use crate::screws::ThreadFit;
use crate::turn::tests::step;
use measured::{Cut, Is};

/// Where the part's low end is along the bar.
const LOW: f64 = 30.0;

/// A V cutter that goes 0.3 deep a pass.
fn v(id: &str, diameter: f64, tip: f64, angle: f64) -> Tool {
    let mut tool = end_mill();
    (tool.id, tool.name, tool.kind, tool.diameter) = (id.into(), id.into(), ToolKind::VBit, diameter);
    (tool.tip_diameter, tool.tip_angle) = (Some(tip), Some(angle));
    (tool.cutting[0].stepover, tool.cutting[0].stepdown) = (0.2, 0.3);
    tool
}

fn cutters() -> Vec<Tool> {
    let of = |kind: ToolKind, id: &str| Tool { kind, id: id.into(), name: id.into(), ..end_mill() };
    vec![
        v("v", 6.0, 0.05, 60.0),
        v("point", 6.0, 0.0, 60.0),
        v("blunt", 6.0, 0.2, 60.0),
        v("wide tip", 6.0, 0.3, 60.0),
        v("sharp", 6.0, 0.05, 30.0),
        v("flat v", 6.0, 0.05, 90.0),
        v("narrow", 0.7, 0.05, 60.0),
        // 1.2 mm wide where it cuts, on a shank of 6 mm from 2 mm over its tip on.
        Tool { shank_diameter: 6.0, flute_length: Some(2.0), shoulder_length: Some(2.0), ..v("on a shank", 1.2, 0.05, 60.0) },
        Tool { shank_diameter: 6.0, flute_length: Some(0.5), shoulder_length: Some(0.5), ..v("low shank", 1.2, 0.05, 60.0) },
        of(ToolKind::ThreadMill, "thread mill"),
        of(ToolKind::BallEnd, "ball"),
        of(ToolKind::FlatEnd, "flat"),
    ]
}

/// M6 as a bought screw on a peg, cut with "v".
fn thread(from: f64, to: f64, change: impl FnOnce(&mut BarThread)) -> Step {
    let mut task = BarThread { from: Some(from), to: Some(to), diameter: 6.0, pitch: 1.0, tool_id: Some("v".into()), ..BarThread::new(1) };
    change(&mut task);
    step("x", Vec::new(), Task::BarThread(task))
}

/// A part turned to a profile, in a round bar 100 long and so thick, and one step.
fn in_a(far: Far, thick: f64, profile: &[[f64; 2]], step: Step) -> Scene {
    of_the(turned(profile, 120), far, thick, step)
}

fn of_the(part: Vec<Triangle>, far: Far, thick: f64, step: Step) -> Scene {
    let mut scene = Scene::bar_of(BarShape::Round, far, [100.0, thick]).with(&part, LOW, [0.0; 2]);
    scene.p.tools.extend(cutters());
    scene.steps(vec![step])
}

/// The bar is turned down first with a mill of 4 and not of 3.175, so that a shank of 6 goes past the ends of the
/// part beside the bar.
fn turned_wider(scene: &mut Scene) {
    scene.p.tools.push(super::lathe_roughed::mill_of("wide", 4.0));
    scene.p.steps[0] = super::turning_tasks::lathe("turned", |task| task.clearing_tool_ids = vec!["wide".into()]);
}

fn file_of(scene: &Scene) -> Result<Built, Vec<String>> {
    build_listed(&scene.p, "x", Part::Pocket, None, None, &scene.parts)
}

fn cut(scene: &Scene) -> (Built, Cut) {
    let file = file_of(scene).unwrap_or_else(|why| panic!("{why:?}"));
    let cut = Cut::of(scene, &file);
    (file, cut)
}
