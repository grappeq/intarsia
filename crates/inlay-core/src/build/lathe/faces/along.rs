//! The moves of a lathe profile on picked faces that go along the bar, which is held still for
//! each line: `docs/design/picked-faces-plan.md`, step 5, "Along".
//!
//! - **No cut turns the bar.** It turns from line to line, with the mill at the height of
//!   travel, and only over the angles the faces are up at: the roughing goes over them one
//!   way and the finish back.
//! - **The roughing** goes along lines for a mill that is wider by what is left for the finish,
//!   and that much higher; the finish along lines of its own, down to the part. Every way is
//!   [`Over::ways`]', never under the part, and each is cut depth by depth from what stands
//!   ([`depths`]): the finish too, where the roughing did not come.
//! - **Of several mills** each goes only where those before it left more of a face than counts
//!   as reached, and past that by its radius and a little.
//! - **What stays all the same** is said: every place of the faces is held against all the ways
//!   of the finish.

use super::super::super::turned_path::{thousandth, TurnedPath};
use super::super::super::turning_file::{Made, Turned};
use super::super::super::turning_tasks::Lathe;
use super::super::super::{num, Means, Setup};
use super::super::hundredth;
use super::depths::{most_over, places, Into, Line};
use super::stock::{At, Standing};
use super::OnFaces;
use crate::lathe::faces::{lines, Cut, Group, Mill, Over, STAYS};
use crate::project::Project;
use crate::toolpath::{ProgramTool, P3};
use crate::tools::{CuttingSettings, Tool};

/// How much of the ridge is kept for the ways not being straight and for the rounding of
/// their numbers, mm, and the least that is left of it.
const KEPT: f64 = 0.0015;
const OF_THE_RIDGE: f64 = 0.7;
/// How far over the part a way of the finish may be for want of being straight, as a share of
/// the ridge and at the most, and one of the roughing, mm.
const CLOSE: [f64; 2] = [0.1, 0.001];
pub(super) const CLOSE_ROUGH: f64 = 0.02;
/// Less than this over a way is nothing to cut, mm: of the roughing and of the finish.
pub(super) const NONE: [f64; 2] = [0.05, 0.001];
/// How far a line goes on past the places left that it comes to, mm: they are asked apart.
const PAST: f64 = 1.0;
/// More than counts as reached by this is said to stay, mm.
const SAID: f64 = 0.01;

/// A line of one mill that is to be cut.
struct Planned {
    /// Of the bar, as the file is to say it but for the machine's sign: within one turn.
    angle: f64,
    cut: Cut,
}

/// Which of the two goes over the faces.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Goes {
    Rough,
    Finish,
}

pub(super) type Rows<'a> = (Vec<(&'a Tool, CuttingSettings)>, Vec<String>, Vec<String>);

/// All that is the same for each mill.
pub(super) struct Job<'a> {
    pub(super) task: &'a Lathe,
    pub(super) on: &'a OnFaces,
    over: Over<'a>,
    /// How far down a ramp goes for each mm.
    pub(super) slope: f64,
}

/// What the mills came to so far.
pub(super) struct Tally {
    pub(super) used: Vec<ProgramTool>,
    /// How often one went straight down into material.
    pub(super) plunged: usize,
    /// The least and the most each group is turned to.
    turns: Vec<[f64; 2]>,
    warnings: Vec<String>,
    pub(super) notes: Vec<String>,
}

impl Tally {
    pub(super) fn of(groups: usize, warnings: Vec<String>, notes: Vec<String>) -> Tally {
        Tally { used: Vec::new(), plunged: 0, turns: vec![[f64::INFINITY, f64::NEG_INFINITY]; groups], warnings, notes }
    }

    /// The bar was turned from one angle to another, the higher, over a group.
    pub(super) fn turned(&mut self, group: usize, from: f64, to: f64) {
        let turns = &mut self.turns[group];
        *turns = [turns[0].min(from), turns[1].max(to)];
    }

    /// A mill is done with.
    pub(super) fn over(&mut self, mill: &OneMill) {
        if mill.started {
            self.used.push(ProgramTool { number: mill.number, tool: mill.tool.clone() });
        } else {
            self.notes.push(format!("\"{}\" finds nothing left to cut.", mill.tool.name));
        }
    }
}

/// Makes the moves of step `index` on the faces of `on`, with the `mills` of its rows.
pub(super) fn made(project: &Project, index: usize, task: &Lathe, on: &OnFaces, turned: &Turned, mills: Rows) -> Result<Made, Vec<String>> {
    let (mills, warnings, notes) = mills;
    let mut bar = Standing::of(project, &mills)?;
    let job = Job::of(project, index, task, on);
    let mut path = turned.path(f64::INFINITY)?;
    let mut left = job.over.places();
    let mut cuts: Vec<Cut> = Vec::new();
    let mut tally = Tally::of(on.groups.len(), warnings, notes);
    for ((tool, row), within) in mills.iter().zip(&on.within) {
        let number = project.machine.first_tool + tally.used.len() as u32;
        let mut mill = OneMill { tool, row, number, within: *within, started: false };
        let mut done: Vec<Cut> = Vec::new();
        for (at, group) in on.groups.iter().enumerate() {
            for goes in [Goes::Rough, Goes::Finish] {
                done.extend(job.lines(group, goes, &left, cuts.is_empty(), (&mut path, &mut mill, &mut bar), &mut tally, at));
            }
        }
        tally.over(&mill);
        if !mill.started {
            continue;
        }
        for cut in &done {
            left = cut.left_of(&left);
        }
        cuts.extend(done);
    }
    let stays = left.iter().map(|p| (cuts.iter().map(|cut| cut.leaves(*p)).fold(f64::INFINITY, f64::min), *p)).collect();
    finished(path, tally, stays, on)
}

/// What the mills came to, once all are done: `stays` is how much stays of each place they left.
pub(super) fn finished(path: TurnedPath, tally: Tally, stays: Vec<(f64, P3)>, on: &OnFaces) -> Result<Made, Vec<String>> {
    let Tally { used, plunged, turns, mut warnings, mut notes } = tally;
    if used.is_empty() {
        return Err(vec!["There is nothing to cut: the bar is no thicker than the picked faces.".to_string()]);
    }
    if plunged > 0 {
        notes.push(format!("The mill goes straight down into material {plunged} times: there is no room for a ramp."));
    }
    warnings.extend(most_that_stays(stays, on));
    let bar_turns = turns.iter().filter(|[low, high]| low <= high).map(|[low, high]| (high - low) * 100.0).map(|turns| turns.round() / 100.0).collect();
    let (moves, slowest) = path.finish();
    Ok(Made { tools: used, moves, slowest, before: Vec::new(), warnings, notes, left_standing: Vec::new(), parted: None, means: Means::default(), as_laid: true, bar_turns })
}

/// A mill as it goes over the faces.
pub(super) struct OneMill<'a> {
    pub(super) tool: &'a Tool,
    pub(super) row: &'a CuttingSettings,
    pub(super) number: u32,
    pub(super) within: [f64; 2],
    /// Whether it was put in.
    pub(super) started: bool,
}

impl<'a> Job<'a> {
    pub(super) fn of(project: &Project, index: usize, task: &'a Lathe, on: &'a OnFaces) -> Job<'a> {
        let step = &project.steps[index];
        let slope = Setup::of(project, step).ramp_slope_for(project, project.cut_material(step, false));
        Job { task, on, over: Over::new(&on.tip, &on.faces), slope }
    }

    /// How far back the angles of a group are counted, so that none of it is past one turn.
    pub(super) fn back(group: &Group) -> f64 {
        if group.from + group.turns > 360.0 { 360.0 } else { 0.0 }
    }

    /// Cuts the lines of a mill over a group, the `at`th, and gives those of the finish.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn lines(&self, group: &Group, goes: Goes, left: &[P3], first: bool, (path, mill, bar): (&mut TurnedPath, &mut OneMill, &mut Standing), tally: &mut Tally, at: usize) -> Vec<Cut> {
        let mut done = Vec::new();
        for line in self.planned(group, mill, goes, left, first) {
            if let Some(went) = self.cut(path, mill, bar, &line, goes) {
                tally.plunged += went;
                tally.turned(at, line.angle, line.angle);
            }
            if goes == Goes::Finish {
                done.push(line.cut);
            }
        }
        done
    }

    /// The lines of a mill over a group, in the order they are cut: of the places `left` by the
    /// mills before it, those it comes to; all of the faces with the `first`.
    fn planned(&self, group: &Group, mill: &OneMill, goes: Goes, left: &[P3], first: bool) -> Vec<Planned> {
        if left.is_empty() {
            return Vec::new();
        }
        let (ridge, radius) = (self.task.ridge, mill.tool.diameter / 2.0);
        let (more, ridge, close) = match goes {
            Goes::Rough => (self.task.allowance, ridge.max(self.task.allowance / 2.0), CLOSE_ROUGH),
            Goes::Finish => (0.0, (ridge - KEPT).max(ridge * OF_THE_RIDGE), (ridge * CLOSE[0]).min(CLOSE[1])),
        };
        let back = Job::back(group);
        let wide = Mill { radius: radius + more, ridge, stepover: mill.row.stepover, along: mill.within };
        let mut out = Vec::new();
        for line in lines(&self.on.tip, &self.on.faces, group, &wide) {
            let (angle, across) = (thousandth(line.angle - back), thousandth(line.across));
            let within = [mill.within[0].max(line.along[0] - radius), mill.within[1].min(line.along[1] + radius)];
            for way in self.over.ways(angle, across, radius + more, within, close) {
                // Of the roughing as it is before it is lifted: it is to come to the faces.
                let mut cut = Cut { angle, across, radius: radius + more, way };
                let Some([from, to]) = cut.wanted(left) else { continue };
                // The places are apart: all of a line over faces no mill has cut yet, and else
                // on to where the next of them would be.
                let ends = if first { [f64::NEG_INFINITY, f64::INFINITY] } else { [from - PAST, to + PAST] };
                let Some(way) = part_of(&cut.way, ends) else { continue };
                cut.way = way.into_iter().map(|[x, z]| [x, z + more]).collect();
                cut.radius = radius;
                out.push(Planned { angle, cut });
            }
        }
        if goes == Goes::Finish {
            out.reverse();
        }
        out
    }

    /// Cuts a line, or nothing where nothing stands over it: how often the mill went straight
    /// down into material.
    fn cut(&self, path: &mut TurnedPath, mill: &mut OneMill, bar: &mut Standing, line: &Planned, goes: Goes) -> Option<usize> {
        let Planned { angle, cut } = line;
        let at = At { angle: *angle, across: cut.across, radius: cut.radius };
        let places = places(&cut.way, bar.cell());
        let tops = bar.tops(at, &places, false);
        // A line of the finish is left out only where there is nothing under the rim either.
        let nothing = match goes {
            Goes::Rough => most_over(&cut.way, &places, &tops) <= NONE[0],
            Goes::Finish => most_over(&cut.way, &places, &tops) <= NONE[1] && most_over(&cut.way, &places, &bar.tops(at, &places, true)) <= NONE[1],
        };
        if nothing {
            return None;
        }
        if !mill.started {
            path.start_at(mill.number, mill.tool, mill.row, *angle);
            mill.started = true;
        }
        path.face(*angle);
        path.across(cut.across);
        let into = Into { stepdown: mill.row.stepdown, slope: self.slope, mm: 1.0 };
        let went = Line::new(path, into, &cut.way, &places, tops).cut(goes == Goes::Finish);
        bar.cut(mill.tool, at, &went.pieces);
        Some(went.plunged)
    }
}

/// What of a way is from one place along the bar to another, to the thousandth outwards.
fn part_of(way: &[[f64; 2]], [from, to]: [f64; 2]) -> Option<Vec<[f64; 2]>> {
    let (first, last) = (way.first()?, way.last()?);
    let from = ((from * 1000.0).floor() / 1000.0).max(first[0]);
    let to = ((to * 1000.0).ceil() / 1000.0).min(last[0]);
    let at = |x: f64| crate::lathe::faces::height_at(way, x).map(|z| [x, z]);
    let mut out: Vec<[f64; 2]> = way.iter().filter(|p| p[0] > from && p[0] < to).copied().collect();
    out.insert(0, at(from)?);
    if to > from {
        out.push(at(to)?);
    }
    (from <= to).then_some(out)
}

/// What is said of the places left after the last mill, which every mill's ways were held
/// against, each with how much `stays` there: the most of it, and where. Nothing where that is no
/// more than counts as reached.
fn most_that_stays(stays: Vec<(f64, P3)>, on: &OnFaces) -> Option<String> {
    let most = stays.into_iter().reduce(|most, one| if one.0 > most.0 { one } else { most });
    let (by, at) = most.filter(|(by, _)| *by > STAYS + SAID)?;
    let low = on.tip.low_end();
    let by = if by.is_finite() { format!("{} mm of material stays", num((by * 100.0).round() / 100.0)) } else { "Material stays".to_string() };
    Some(format!("{by} on a picked face, {} mm from the part's low end. A narrower mill after the others may reach it.", hundredth(at[0] - low)))
}
