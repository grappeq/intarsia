//! A stretch of a file cut from the round stock, move by move, and what is
//! wrong with it: `crate::sim`'s run of a flat stock, for a bar that turns.
//!
//! **Every move of the stretch is taken here**, those with the bar standing as
//! well as those that turn it: one [`Cutting`] knows of all of them, so a tool
//! that lifts out of its own cut stands free.
//!
//! **What is asked of a move**, each as near to the flat stock's question as
//! it can be:
//!
//! - **A rapid** goes through material where some stands in the tool a little
//!   smaller all round than it is ([`smaller`]): by [`RAPID_SLACK`], as at the
//!   tool's side on a flat stock, or by half a cell where that is more. A cut is
//!   taken at places up to half a cell apart and read on lines a cell apart, so
//!   what is left standing at its walls and under a pointed tip is thinner than
//!   that. Material a rapid goes less deep into is not said. **Where no cut has
//!   come near** nothing is left standing, and it is said from [`RAPID_SLACK`]
//!   on, or from the quarter of a cell that the places a pointed tool is taken
//!   at may lie from it: a corner of the bar that a rapid clips.
//! - **The cutting edges are too short** where material stands within a cell of
//!   a straight tool above where they end, or further than a cell inside the
//!   flank of a pointed or a rounding one there.
//! - **The shank** meets what stands in it over [`SHANK_SLACK`].
//! - **The tip at the axis or past it** with the tool over the axis: the bar
//!   is cut through. A step that means it says where ([`run_meaning`]).
//! - **The holder and the spindle**: how far the tool must stick out for them to
//!   keep off the bar, from the highest it reaches under them.
//!
//! A cut is asked at each place just before the tool takes what is there: as
//! the bar comes round, what the edges took low at the tool's side is gone
//! before it is high enough to rub. The edges, the shank and the axis are said
//! once for a tool, at the first line: a pass is thousands of lines, and would
//! crowd out what comes later.

use std::collections::{HashMap, HashSet};

use super::reach::{Bar, Over, Reach};
use super::{Around, Body, Cutting, Stroke};
use crate::axis::against_material;
use crate::progress::{self, Stage};
use crate::sim::{AboveFlutes, Feeding, Holder, Least, ProblemKind, SimProblem, ToolProfile, RAPID_SLACK, SHANK_SLACK};
use crate::toolpath::P3;
use crate::tools::Tool;

/// The most problems said of one stretch.
const MOST_SAID: usize = 50;

/// How many places a pointed or a rounding tool is asked at before it cuts at
/// them: two cells of its way, so that what it goes into sideways is met
/// deeper than the cell it is let off. Straight down it is asked at
/// [`DOWN`] times as many: it goes in by its tip, and each place takes little of
/// what stands beside its flank, all of it material the edges are too short for.
const AHEAD: usize = 4;
const DOWN: usize = 4;

/// A move of a file as the round stock takes it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoundMove {
    pub stroke: Stroke,
    pub rapid: bool,
    /// Its speed against the material, mm a minute.
    pub feed: f64,
    /// The tool's number in the file, and the line, starting at 1.
    pub tool: u32,
    pub line: u32,
}

impl RoundMove {
    /// How long a cut takes, minutes: as the file times it, and no less than
    /// the axis needs at `turn_rate` degrees a minute. None for a rapid.
    pub fn minutes(&self, turn_rate: f64) -> Option<f64> {
        let Stroke { from, to, turned } = self.stroke;
        let asked = (!self.rapid && self.feed > 0.0).then(|| against_material(from, to, turned) / self.feed)?;
        Some(asked.max(self.turns() / turn_rate))
    }

    /// How fast a cut asks the axis to turn, degrees a minute.
    pub fn asks(&self) -> f64 {
        let Stroke { from, to, turned } = self.stroke;
        if self.rapid || self.turns() == 0.0 { 0.0 } else { self.turns() * self.feed / against_material(from, to, turned) }
    }

    fn turns(&self) -> f64 {
        (self.stroke.turned[1] - self.stroke.turned[0]).abs()
    }
}

/// What the run found, as [`crate::sim::simulate_segments_held`] gives it.
#[derive(Debug, Clone, PartialEq)]
pub struct Ran {
    pub problems: Vec<SimProblem>,
    pub feeding: Feeding,
    pub leasts: Vec<Least>,
}

/// A tool `by` mm smaller all round, and how much higher its tip then is: no
/// point of its surface is nearer than that to the whole tool's. A tool so thin
/// that it could stand between the lines and meet none keeps its width.
pub fn smaller(tool: &ToolProfile, by: f64, cell: f64) -> (ToolProfile, f64) {
    if tool.radius - by < cell * std::f64::consts::FRAC_1_SQRT_2 {
        return (tool.clone(), by * (1.0 + tool.slope));
    }
    let small = ToolProfile {
        radius: tool.radius - by,
        tip_radius: if tool.slope > 0.0 { tool.tip_radius.min(tool.radius - by) } else { (tool.tip_radius - by).max(0.0) },
        ball: if tool.ball > 0.0 { tool.ball - by } else { 0.0 },
        ..tool.clone()
    };
    (small, by * (1.0 + tool.slope))
}

/// How far into a tool material that cuts have left may stand on a rapid and not be said, on a
/// stock of `cell` mm.
pub fn rapid_slack(cell: f64) -> f64 {
    RAPID_SLACK.max(cell / 2.0)
}

/// A question asked of the places of a cut: material in `body`, its tip `up`
/// higher than the tool's.
struct Asked {
    kind: ProblemKind,
    body: Body,
    up: f64,
    /// How far from the axis material must stand to be in it with the tool's
    /// tip at the axis.
    floor: f64,
    says: String,
}

/// A tool as the run asks after it.
struct Known {
    whole: Body,
    profile: ToolProfile,
    rapid: (Body, f64),
    /// The same for material no cut has come near, where that is less.
    rapid_whole: Option<(Body, f64)>,
    /// What is not yet said of it.
    asked: Vec<Asked>,
    /// How many places it is asked at before it cuts there.
    ahead: usize,
    over: Option<Over>,
}

impl Known {
    fn of(tool: &Tool, cell: f64, holder: Option<Holder>) -> Known {
        let (profile, above) = (ToolProfile::of(tool), AboveFlutes::of(tool));
        let shaped = profile.slope > 0.0 || profile.round > 0.0;
        let mut asked = Vec::new();
        if let Some(flutes) = above.flutes {
            let slack = if shaped { cell * profile.slope.max(1.0) + RAPID_SLACK } else { RAPID_SLACK };
            let body = if shaped {
                // The flank `slack` further in, from where the edges end.
                Body::above_edges(&profile, flutes)
            } else {
                Body::cylinder(profile.radius + cell, flutes)
            };
            let says = format!("material stands beside the tool above its cutting edges, which are {flutes:.2} mm long");
            asked.push(Asked { kind: ProblemKind::Flutes, body, up: slack, floor: flutes + slack, says });
        }
        if let Some(shank) = above.shank {
            let body = Body::cylinder(shank.diameter / 2.0, shank.from);
            asked.push(Asked { kind: ProblemKind::Shank, body, up: SHANK_SLACK, floor: shank.from + SHANK_SLACK, says: shank.problem() });
        }
        let less = |by: f64| {
            let (small, up) = smaller(&profile, by, cell);
            (Body::whole(&small), up)
        };
        let whole_slack = if profile.slope > 0.0 { RAPID_SLACK.max(cell / 4.0) } else { RAPID_SLACK };
        Known {
            whole: Body::whole(&profile),
            rapid: less(rapid_slack(cell)),
            rapid_whole: (whole_slack < rapid_slack(cell)).then(|| less(whole_slack)),
            asked,
            ahead: if shaped && above.flutes.is_some() { AHEAD } else { 1 },
            over: holder.map(|holder| Over::of(holder, tool.shank_diameter, cell)),
            profile,
        }
    }

    /// How far past the axis the tool is with its tip at `tip`, over a bar `len`
    /// long: None where it is not at it.
    fn past_the_axis(&self, tip: P3, len: f64) -> Option<f64> {
        let radius = self.profile.radius;
        let over = tip[0] + radius > 0.0 && tip[0] - radius < len;
        let under = tip[2] + self.profile.height(tip[1].abs()).filter(|_| over)?;
        (under <= 1e-9).then_some(-under)
    }
}

fn raised([x, y, z]: P3, by: f64) -> P3 {
    [x, y, z + by]
}

/// The bar under a move whose places are cut only once something asks how it stands:
/// what was not looked at in between is cut at once, and all as if one by one.
struct Behind<'c, 'a> {
    cutting: &'c mut Cutting<'a>,
    body: &'c Body,
    places: &'c [(P3, f64)],
    /// Up to which of them it is cut, and up to which it is to be before it is asked.
    cut: usize,
    due: usize,
    taken: bool,
}

impl Behind<'_, '_> {
    fn catch_up(&mut self) -> &Cutting<'_> {
        if self.cut < self.due {
            self.taken = self.cutting.take(self.body, &self.places[self.cut..self.due], self.taken);
            self.cut = self.due;
        }
        self.cutting
    }
}

impl Bar for Behind<'_, '_> {
    fn laid(&self) -> &Around {
        self.cutting.stock()
    }

    fn stands(&mut self) -> &Around {
        self.catch_up().stock()
    }
}

/// Cuts the round stock with the moves of a stretch, `tools` by their numbers,
/// on an axis that turns `turn_rate` degrees a minute at the most. With
/// `holder`, how far each tool must stick out of it is worked out too.
pub fn run(cutting: &mut Cutting, moves: &[RoundMove], tools: &HashMap<u32, Tool>, turn_rate: f64, holder: Option<Holder>) -> Ran {
    run_meaning(cutting, moves, tools, turn_rate, holder, None)
}

/// As [`run`], of a step that means to cut the bar down to its axis over the stretch
/// `to_the_axis` along it: a tip at the axis or past it is no problem where the
/// tool's middle is within that, and is one on either side of it.
pub fn run_meaning(cutting: &mut Cutting, moves: &[RoundMove], tools: &HashMap<u32, Tool>, turn_rate: f64, holder: Option<Holder>, to_the_axis: Option<[f64; 2]>) -> Ran {
    let mut problems: Vec<SimProblem> = Vec::new();
    let mut report = |problem: SimProblem| {
        let known = |p: &SimProblem| p.line == problem.line && p.message == problem.message;
        if problems.len() < MOST_SAID && !problems.iter().any(known) {
            problems.push(problem);
        }
    };
    let map = cutting.stock().map();
    let (cell, len) = (map.cell, map.cell * map.nx as f64);
    let mut reach = Reach::of(cutting.stock());
    let mut known: HashMap<u32, Option<Known>> = HashMap::new();
    let mut through: HashSet<u32> = HashSet::new();
    let mut leasts: HashMap<u32, (f64, u32)> = HashMap::new();
    let mut feeding = Feeding::default();
    let pace = progress::every(moves.len());
    let mut places: Vec<(P3, f64)> = Vec::new();

    for (at, m) in moves.iter().enumerate() {
        progress::turn(Stage::Cut, at, moves.len(), pace);
        let Some(tool) = known.entry(m.tool).or_insert_with(|| tools.get(&m.tool).map(|tool| Known::of(tool, cell, holder))) else {
            report(SimProblem::new(ProblemKind::NoTool, m.line, format!("tool T{} is used but not defined", m.tool)));
            continue;
        };
        let Stroke { from, to, .. } = m.stroke;
        let (along, lowest) = ([from[0], to[0]], from[2].min(to[2]));
        let radius = tool.profile.radius;
        // Whether it can meet anything at all, and what over it can.
        let meets = reach.beyond(cutting.stock(), along, radius, lowest);
        let running = leasts.entry(m.tool).or_insert((0.0, m.line));
        let over = tool.over.as_ref().filter(|over| reach.asks(cutting.stock(), over, along, lowest, running.0));

        if m.rapid {
            if let Some(over) = over {
                for (tip, turned) in cutting.stock().stamps(&m.stroke) {
                    let least = reach.least(&mut cutting.stock(), over, tip, turned, running.0);
                    if least > running.0 {
                        *running = (least, m.line);
                    }
                }
            }
            if meets {
                let over = |up: f64| Stroke { from: raised(from, up), to: raised(to, up), ..m.stroke };
                let (body, up) = &tool.rapid;
                let held = cutting.held_along(body, &over(*up));
                let whole = || tool.rapid_whole.as_ref().and_then(|(body, up)| cutting.untouched_along(body, &over(*up)));
                if let Some(held) = held.or_else(whole) {
                    let where_ = format!("{:.1} mm along the bar and {:.0} degrees round it", held.along, held.round.round() % 360.0);
                    report(SimProblem::new(ProblemKind::Rapid, m.line, format!("a rapid move goes through material {where_}")));
                }
                cutting.cut(&tool.profile, &m.stroke);
                reach.cut(cutting.stock(), along, radius);
            }
            continue;
        }

        let asked: Vec<usize> = (0..tool.asked.len())
            .filter(|&k| reach.beyond(cutting.stock(), along, tool.asked[k].body.radius(), lowest + tool.asked[k].floor))
            .collect();
        let mut found = vec![false; asked.len()];
        let mut to_axis: Option<f64> = None;
        let may_reach_axis = lowest <= 0.0 && !through.contains(&m.tool);
        let mut taken = false;
        if meets || over.is_some() || may_reach_axis || !asked.is_empty() {
            let down = m.stroke.turned[0] == m.stroke.turned[1] && from[..2] == to[..2];
            let ahead = if down && tool.ahead > 1 { DOWN * tool.ahead } else { tool.ahead };
            places.clear();
            places.extend(cutting.stock().stamps(&m.stroke));
            let mut bar = Behind { cutting: &mut *cutting, body: &tool.whole, places: &places, cut: 0, due: 0, taken };
            for some in places.chunks(ahead) {
                for &(tip, turned) in some {
                    if let Some(over) = over {
                        let least = reach.least(&mut bar, over, tip, turned, running.0);
                        if least > running.0 {
                            *running = (least, m.line);
                        }
                    }
                    if may_reach_axis && to_the_axis.is_none_or(|[from, to]| tip[0] < from || tip[0] > to) {
                        to_axis = tool.past_the_axis(tip, len).map(|by| by.max(to_axis.unwrap_or(0.0))).or(to_axis);
                    }
                    for (k, found) in asked.iter().zip(&mut found).filter(|(_, found)| !**found) {
                        let ask = &tool.asked[*k];
                        // What is not in it before the last cuts are taken is not after them.
                        let held = |cutting: &Cutting| cutting.held(&ask.body, raised(tip, ask.up), turned).is_some();
                        *found = held(bar.cutting) && held(bar.catch_up());
                    }
                }
                if meets {
                    bar.due += some.len();
                }
            }
            bar.catch_up();
            taken = bar.taken;
            if meets {
                reach.cut(cutting.stock(), along, radius);
            }
        }
        if let Some(by) = to_axis {
            through.insert(m.tool);
            let how = if by >= 0.005 { format!("{by:.2} mm past the axis") } else { "to the axis".to_string() };
            report(SimProblem::new(ProblemKind::ToAxis, m.line, format!("the tool goes {how}: the bar is cut through")));
        }
        for (&k, _) in asked.iter().zip(&found).filter(|(_, found)| **found).rev() {
            let ask = tool.asked.remove(k);
            report(SimProblem::new(ask.kind, m.line, ask.says));
        }
        if let Some(minutes) = m.minutes(turn_rate) {
            feeding.minutes += minutes;
            if !taken {
                feeding.air += minutes;
            }
        }
    }
    let mut leasts: Vec<Least> = leasts.into_iter().filter(|_| holder.is_some()).map(|(tool, (least, line))| Least { tool, least, line }).collect();
    leasts.sort_by_key(|least| least.tool);
    Ran { problems, feeding, leasts }
}

#[cfg(test)]
mod as_it_was;
