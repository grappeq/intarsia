//! A list with a step that turns the bar in its cuts. So that any such move can
//! be tried, the moves of a pocket are swapped for a list of moves written here:
//! they are posted, joined with the other steps', read back and given to the
//! stock as any step's are. The bar is 60.04 long, 44.03 deep and 16.02 thick,
//! faced at 30 degrees first, so that it is laid from the axis.

use std::rc::Rc;

use super::super::tests::{maps_of, stock_after};
use super::super::{timeline_with, Cache, Timeline};
use super::*;
use crate::against::Maps;
use crate::around::tests::part::{prism, round};
use crate::around::CutRound;
use crate::axis::tests::run::{turned_bar, DRAWN, WIDE};
use crate::axis::tests::slant::facing;
use crate::axis::{Bar, Held};
use crate::between::edge_maps::give;
use crate::between::round_maps::{give_round, round_key};
use crate::model::Triangle;
use crate::project::{PlacedModel, Step, Task, Up};
use crate::sim::{ProblemKind, TURNS_ON_FLAT};
use crate::toolpath::{Move, PathBuilder};
use crate::turn::tests::pocket;
use crate::views::tests::round::to;

mod checked;
mod faced;
mod listed;
mod parted;
mod said;

pub(super) const DEEP: f64 = 44.03;
pub(super) const THICK: f64 = 16.02;
/// The id of the step whose moves are swapped.
pub(super) const TURNED: &str = "turned";

/// The bar held by nothing it would come near to.
pub(super) fn bar(steps: Vec<Step>) -> Project {
    let mut p = turned_bar(steps);
    p.base.held = Held::Axis(Bar { in_chuck: Some(0.0), ..Bar::default() });
    let axis = p.machine.axis.as_mut().unwrap();
    (axis.chuck_diameter, axis.clearance) = (Some(4.0), Some(0.5));
    p.validate().unwrap();
    p
}

/// Faced at 30, then at 0 the step that turns.
pub(super) fn faced_then_turned() -> Vec<Step> {
    vec![to("t30", 30.0), facing("f", 1.0), to("t0", 0.0), pocket(TURNED, WIDE, 1.0)]
}

/// A path over the bar, in the numbers the round stock has: X along the bar, Y
/// and Z from the axis, the bar's angle as `Angle` counts.
pub(super) struct Path {
    path: PathBuilder,
    zero: [f64; 3],
    a_sign: f64,
}

impl Path {
    /// To a place at rapid, over the bar on the way.
    pub(super) fn rapid(&mut self, x: f64, y: f64, z: f64) {
        self.path.rapid_to([x, y + self.zero[1]], z + self.zero[2]);
    }

    pub(super) fn feed(&mut self, x: f64, y: f64, z: f64) {
        self.path.feed_to([x, y + self.zero[1], z + self.zero[2]], 300.0);
    }

    /// Cuts to a place with the bar turning to `degrees`.
    pub(super) fn turn(&mut self, x: f64, y: f64, z: f64, degrees: f64) {
        self.path.feed_turn_to([x, y + self.zero[1], z + self.zero[2]], degrees * self.a_sign, 300.0);
    }

    /// Turns the bar with the tool up.
    pub(super) fn turn_to(&mut self, degrees: f64) {
        self.path.turn_to(degrees * self.a_sign);
    }
}

/// The list of `p` taken through, the moves of the step [`TURNED`] those of
/// `path`. Fails where no file of that step was made to swap them in.
pub(super) fn run_with(p: &Project, maps: Option<&Maps>, cache: &mut Cache, path: &dyn Fn(&mut Path)) -> Timeline {
    timeline_with(p, cache, maps).unwrap();
    let index = p.steps.iter().position(|step| step.id == TURNED).unwrap();
    let own = crate::build::build(p, TURNED, crate::build::Part::Pocket).unwrap();
    let axis = InFile::of(p).unwrap().unwrap();
    let zero = axis.zero(crate::turn::lyings(p)[index].size_in(p));
    let up = own.program.moves.iter().filter_map(|m| if let Move::Rapid { to } = m { Some(to[2]) } else { None }).fold(f64::NEG_INFINITY, f64::max);
    let Some(Move::ToolChange { number }) = own.program.moves.iter().find(|m| matches!(m, Move::ToolChange { .. })) else { panic!("no tool") };
    let mut made = PathBuilder::new(up);
    made.start_tool(*number, 12000);
    made.turn_to(0.0);
    let mut path_of = Path { path: made, zero, a_sign: f64::from(module_of(p).a_sign) };
    path(&mut path_of);
    let moves = path_of.path.finish();
    let mut swapped = 0;
    for kept in cache.builds.values_mut() {
        if let Ok(built) = kept.as_ref().as_ref() {
            if built.program.name == own.program.name {
                let mut built = built.clone();
                built.program.moves = moves.clone();
                *kept = Rc::new(Ok(built));
                swapped += 1;
            }
        }
    }
    assert!(swapped > 0, "the step's file is not kept");
    // What was kept of the list with the pocket's own moves, its end too.
    cache.outcomes.clear();
    (cache.seen, cache.named) = (Default::default(), None);
    timeline_with(p, cache, maps).unwrap()
}

pub(super) fn step_of<'t>(t: &'t Timeline, id: &str) -> &'t StepRun {
    t.steps.iter().find(|went| went.step_id == id).unwrap()
}

/// Every step made, with nothing wrong.
pub(super) fn went_well(t: &Timeline) {
    for went in &t.steps {
        assert!(went.errors.is_empty() && went.problems.is_empty(), "{}: {:?} {:?}", went.step_id, went.errors, went.problems);
    }
    for file in &t.files {
        assert!(file.complete && file.errors.is_empty(), "{:?}", file.errors);
    }
}

/// Turned to `radius` from X `from` to `to`, a turn at each end.
pub(super) fn turned(radius: f64, from: f64, to: f64) -> impl Fn(&mut Path) {
    move |path| {
        path.rapid(from, 0.0, 25.0);
        path.feed(from, 0.0, radius);
        path.turn(from, 0.0, radius, 360.0);
        path.turn(to, 0.0, radius, 360.0 * (2.0 + (to - from).abs()));
        path.turn(to, 0.0, radius, 360.0 * (3.0 + (to - from).abs()));
    }
}

/// How far from the axis the bar stands after step `index`.
pub(super) fn stands(cache: &Cache, p: &Project, index: usize, along: f64, degrees: f64) -> f64 {
    stock_after(cache, p, index).unwrap().round_stock().unwrap().stock().distance(along, degrees).unwrap()
}

/// `p` with one part in it, `part` from the axis, and every map of it at hand.
pub(super) fn with_part(mut p: Project, part: &[Triangle]) -> (Project, Maps) {
    let part: Vec<Triangle> = part.iter().map(|t| t.map(|[x, y, z]| [x, y + DEEP / 2.0, z + THICK / 2.0])).collect();
    let bound = |k: usize, pick: fn(f64, f64) -> f64| part.iter().flatten().map(|q| q[k]).reduce(pick).unwrap();
    let low = [0, 1, 2].map(|k| bound(k, f64::min));
    let size = [0, 1, 2].map(|k| bound(k, f64::max) - low[k]);
    let placed = PlacedModel {
        id: 1,
        fingerprint: format!("{:064x}", 1),
        name: "knob".into(),
        body: None,
        up: Up::PlusZ,
        tilt: None,
        scale: 1.0,
        turn: 0.0,
        at: [low[0], low[1]],
        lift: low[2],
        size,
    };
    p.design.as_mut().unwrap().models = vec![placed.clone()];
    p.validate().unwrap();
    let mut maps = maps_of(&p, &[(1, part.clone())]);
    give(&mut maps, &p, &part, &placed);
    give_round(&mut maps, &p, &part, &placed);
    (p, maps)
}

pub(super) fn cut_round(t: &Timeline) -> Option<CutRound> {
    step_of(t, TURNED).against[0].round.cut_round
}
