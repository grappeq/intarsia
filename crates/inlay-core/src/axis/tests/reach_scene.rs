//! What the tests of the reach share: bars 160 long with a cut on them, a jaw,
//! a housing and a collet, all made up, and the two ways a cut is asked for:
//! before there is a step, and by building the step.
//!
//! The bars are 44.03 by 16.02, on either side, and 38 across. The jaw is
//! `jaws_scene`'s. The housing reaches 30 to the left and 40 to the right, 6
//! over the bottom of a collet 8 wide. Each cut is a pocket with four corners,
//! no rectangle, by a bit 3.175 across whose collet grips 10 of it, so that it
//! can stick out no more than it is said to.

use super::holder::over_the_middle;
use super::housing_sides::typed;
use super::jaws_scene::jawed;
use super::places::pocketed_from_the_tips;
use super::was::holding;
use super::run::{BACK, DRAWN};
use super::second_chuck::in_second;
use super::*;
use crate::build::{build, preview, Part};
use crate::sim::ProblemKind;
use crate::timeline::timeline;

/// How long the bars are, with what the chucks hold.
const LONG: f64 = 160.0;
/// How much of the bar each chuck holds.
const HELD: [f64; 2] = [12.0, 9.0];

/// How much each chuck holds with its jaws turned to `on`: the outer step lets
/// in less.
fn held(on: Option<HeldOn>) -> [f64; 2] {
    if on == Some(HeldOn::Outer) { [7.5, 6.5] } else { HELD }
}

const R: f64 = 3.175 / 2.0;
/// Three stick-outs: the housing asks for more over most of the jaws, over the
/// tallest of them, and over none.
pub(super) const OUTS: [f64; 3] = [18.0, 32.0, 62.0];

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Lies {
    Flat,
    OnEdge,
    Round,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Far {
    Free,
    Tailstock,
    Chuck,
}

impl Lies {
    pub(super) fn degrees(self) -> f64 {
        if self == Lies::OnEdge { 90.0 } else { 0.0 }
    }

    /// How deep the axis is under the top of the bar.
    pub(super) fn axis(self) -> f64 {
        match self {
            Lies::Flat => 8.01,
            Lies::OnEdge => 22.015,
            Lies::Round => 19.0,
        }
    }

    fn region(self) -> u32 {
        if self == Lies::OnEdge { BACK } else { DRAWN }
    }
}

/// A bar with a cut on it whose bit can stick out `out` at the most, in the
/// jaws on the face `on`, or in chucks that sweep 60 with no jaw typed.
pub(super) fn bar_of(lies: Lies, far: Far, on: Option<HeldOn>, out: f64) -> Project {
    let mut p = pocketed_from_the_tips(lies.degrees(), lies.region(), over_the_middle(lies.degrees(), vec![[30.0, 3.0], [40.0, 4.0], [40.0, 11.0], [30.0, 13.0]]), false);
    let design = p.design.as_mut().unwrap();
    design.width = LONG;
    if lies == Lies::Round {
        (design.height, p.base.thickness) = (38.0, 38.0);
        design.models.clear();
        design.regions.retain(|region| region.id == DRAWN);
    }
    let bar = p.base.held.bar_mut().unwrap();
    bar.far_end = (far == Far::Tailstock).then_some(SetUpOn::Tailstock);
    if lies == Lies::Round {
        bar.shape = BarShape::Round;
    }
    (p.tools[0].flute_length, p.tools[0].length) = (None, Some(10.0 + out));
    over_the_bit(&mut p, 8.0, 6.0, 8.0);
    p.machine.min_grip = Some(10.0);
    let axis = p.machine.axis.as_mut().unwrap();
    (axis.chuck_diameter, axis.tailstock_diameter) = (on.is_none().then_some(60.0), Some(50.0));
    if far == Far::Chuck {
        p = in_second(p, held(on)[1]);
    }
    let p = typed(p, [None, Some(30.0), Some(40.0)]);
    let p = match on {
        Some(on) => jawed(p, on),
        None => p,
    };
    holding(p, held(on)[0])
}

/// `p` with its length between the jaws not said, so that no step is cut on
/// the bar, as each step then says ([`LENGTH_NOT_SAID`]).
pub(super) fn not_said_held(p: &Project) -> Project {
    let mut p = p.clone();
    p.base.held.bar_mut().unwrap().length_not_said = true;
    p
}

/// `p` with its cut `depth` deep, the bit's middle from `from` to `to`.
pub(super) fn cut(p: &Project, lies: Lies, [from, to]: [f64; 2], depth: f64) -> Project {
    let mut p = p.clone();
    let region = p.design.as_mut().unwrap().regions.iter_mut().find(|region| region.id == lies.region()).unwrap();
    let middle = match lies {
        Lies::Flat => 22.015,
        Lies::OnEdge => 8.01,
        Lies::Round => 19.0,
    };
    region.outer = vec![[from - R, middle - 3.0], [to + R, middle - 4.0], [to + R, middle + 3.5], [from - R, middle + 5.0]];
    let Task::Pocket { depth: typed, .. } = &mut p.steps[1].task else { panic!() };
    *typed = depth;
    p
}

/// How long the bar of `p` is free, from the jaws' tips.
pub(super) fn free(p: &Project) -> f64 {
    p.design.as_ref().unwrap().placed_size().0
}

pub(super) fn ask(p: &Project, degrees: f64) -> ReachAsk {
    ReachAsk { tool: p.tools[0].clone(), stick_out: None, angle: Angle::of(degrees).unwrap(), safe_height: None, pass: None }
}

pub(super) fn spot([from, to]: [f64; 2], depth: f64) -> Spot {
    Spot { from, to, across: None, depth, through: false }
}

/// What the step is refused in: by its file, or by the simulation where the
/// collet or the housing comes too near the bar. Empty where it is cut.
pub(super) fn step_says(p: &Project) -> Vec<String> {
    match build(p, "cut", Part::Pocket) {
        Err(why) => why,
        Ok(_) => {
            let problems = preview(p, "cut", Part::Pocket).unwrap().problems;
            problems.into_iter().filter(|problem| problem.kind == ProblemKind::StickOut).map(|problem| problem.message).collect()
        }
    }
}

/// As [`step_says`], of the step in the list, on the bar as it stands there and
/// as it is round: what the page has of it. With how far its bit must stick out
/// by its file, where it has one.
pub(super) fn list_says(p: &Project) -> (Vec<String>, Option<f64>) {
    let t = timeline(p).unwrap();
    let least = t.files[0].built.as_ref().and_then(|built| built.stick_out[0].least);
    if !t.steps[1].errors.is_empty() {
        return (t.steps[1].errors.clone(), None);
    }
    let of_the_bit = |kind: ProblemKind| matches!(kind, ProblemKind::StickOut | ProblemKind::Shank | ProblemKind::Flutes);
    (t.steps[1].problems.iter().filter(|problem| of_the_bit(problem.kind)).map(|problem| problem.message.clone()).collect(), least)
}

/// The deepest cut the reach gives the bit's middle from `from` to `to`; None
/// where no tool goes somewhere on it.
pub(super) fn deepest(got: &Reach, [from, to]: [f64; 2]) -> Option<f64> {
    let on = got.stretches.iter().filter(|one| one.from < to && one.to > from);
    on.map(|one| one.deepest).try_fold(f64::INFINITY, |least, one| Some(least.min(one?)))
}
