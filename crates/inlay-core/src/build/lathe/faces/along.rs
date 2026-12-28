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
//!   of the finish. So a line of it with nothing to cut by the bar's cells is left out only where
//!   others of it came to all the places it does, or the bar never stood there: a tip at the foot
//!   of a wall may be thinner than a cell.

use super::super::super::turned_path::{thousandth, TurnedPath};
use super::super::super::turning_file::{Made, Turned};
use super::super::super::turning_tasks::Lathe;
use super::super::super::{num, Means, Setup};
use super::super::hundredth;
use super::depths::{most_over, places, Dry, Into, Line};
use super::stock::{At, Standing};
use super::OnFaces;
use crate::lathe::faces::{lines, Cut, Group, Mill, Over, Place};
use crate::project::Project;
use crate::toolpath::ProgramTool;
use crate::tools::{CuttingSettings, Tool};
use crate::views::Shape;

/// How much of the ridge is kept for the ways not being straight and for the rounding of
/// their numbers, mm, and the least that is left of it.
const KEPT: f64 = 0.0015;
const OF_THE_RIDGE: f64 = 0.7;
/// How far over the part a way of the finish may be for want of being straight, as a share of
/// the ridge and at the most, and one of the roughing, mm.
const CLOSE: [f64; 2] = [0.1, 0.001];
const CLOSE_ROUGH: f64 = 0.02;
/// Less than this over a way is nothing to cut, mm: of the roughing and of the finish.
const NONE: [f64; 2] = [0.05, 0.001];
/// How far a line goes on past the places left that it comes to, mm: they are asked apart.
const PAST: f64 = 1.0;
/// More than may stay at a place by this is said to stay, mm: what a file's numbers are rounded
/// by is not.
const SAID: f64 = 0.002;

/// A line of one mill that is to be cut.
struct Planned {
    /// Of the bar, as the file is to say it but for the machine's sign: within one turn.
    angle: f64,
    cut: Cut,
}

/// Which of the two goes over the faces.
#[derive(Clone, Copy, PartialEq)]
enum Goes {
    Rough,
    Finish,
}

type Rows<'a> = (Vec<(&'a Tool, CuttingSettings)>, Vec<String>, Vec<String>);

/// All that is the same for each mill.
struct Job<'a> {
    task: &'a Lathe,
    on: &'a OnFaces,
    over: Over<'a>,
    slope: f64,
}

/// Makes the moves of step `index` on the faces of `on`, with the `mills` of its rows.
pub(super) fn made(project: &Project, index: usize, task: &Lathe, on: &OnFaces, turned: &Turned, mills: Rows) -> Result<Made, Vec<String>> {
    let (mills, mut warnings, mut notes) = mills;
    let step = &project.steps[index];
    let shape = Shape::of(project).ok_or_else(|| vec!["Internal error: the shape of the bar is not known.".to_string()])?;
    let [long, ..] = crate::views::size_of(project);
    let narrowest = mills.iter().map(|(tool, _)| tool.diameter / 2.0).fold(f64::INFINITY, f64::min);
    let mut bar = Standing::uncut(shape, long, narrowest);
    let slope = Setup::of(project, step).ramp_slope_for(project, project.cut_material(step, false));
    let job = Job { task, on, over: Over::new(&on.tip, &on.faces), slope };

    let mut path = turned.path(f64::INFINITY)?;
    let widest = mills.iter().map(|(tool, _)| tool.diameter / 2.0).fold(0.0, f64::max);
    // Where every mill may be.
    let along = on.within.iter().fold([f64::NEG_INFINITY, f64::INFINITY], |[low, high], [from, to]| [low.max(*from), high.min(*to)]);
    let mut left = job.over.places([narrowest, widest], along);
    let mut cuts: Vec<Cut> = Vec::new();
    let mut used: Vec<ProgramTool> = Vec::new();
    let mut plunged = 0;
    // The angles each group is cut at.
    let mut turned_to: Vec<Vec<f64>> = vec![Vec::new(); on.groups.len()];
    for ((tool, row), within) in mills.iter().zip(&on.within) {
        let number = project.machine.first_tool + used.len() as u32;
        let mut mill = OneMill { tool, row, number, within: *within, started: false };
        let mut done: Vec<Cut> = Vec::new();
        // The lines of its finish that it went along. The roughing goes only where the bar's cells
        // stand over it, so that its lines do not say where it came.
        let mut gone: Vec<Cut> = Vec::new();
        for (group, turned_to) in turned_to.iter_mut().enumerate() {
            for goes in [Goes::Rough, Goes::Finish] {
                for line in job.planned(group, &mill, goes, &left, cuts.is_empty()) {
                    let needed = |bar: &Standing| goes == Goes::Finish && comes_to_more(&line.cut, &gone, &left, bar);
                    if let Some(went) = job.cut(&mut path, &mut mill, &mut bar, &line, goes, needed) {
                        plunged += went;
                        turned_to.push(line.angle);
                        if goes == Goes::Finish {
                            gone.push(line.cut.clone());
                        }
                    }
                    if goes == Goes::Finish {
                        done.push(line.cut);
                    }
                }
            }
        }
        if !mill.started {
            notes.push(format!("\"{}\" finds nothing left to cut.", tool.name));
            continue;
        }
        used.push(ProgramTool { number, tool: (*tool).clone() });
        for cut in &done {
            left = cut.left_of(&left);
        }
        cuts.extend(done);
    }
    if used.is_empty() {
        return Err(vec!["There is nothing to cut: the bar is no thicker than the picked faces.".to_string()]);
    }
    if plunged > 0 {
        notes.push(format!("The mill goes straight down into material {plunged} times: there is no room for a ramp."));
    }
    warnings.extend(stays(&cuts, &left, on));
    notes.extend(bar.said());
    let bar_turns = on.groups.iter().zip(turned_to).filter_map(|(group, angles)| Some((bar_turns(group, angles)? * 100.0).round() / 100.0)).collect();
    let (moves, slowest) = path.finish();
    Ok(Made { tools: used, moves, slowest, before: Vec::new(), warnings, notes, left_standing: Vec::new(), parted: None, means: Means::default(), as_laid: true, bar_turns })
}

/// A mill as it goes over the faces.
struct OneMill<'a> {
    tool: &'a Tool,
    row: &'a CuttingSettings,
    number: u32,
    within: [f64; 2],
    /// Whether it was put in.
    started: bool,
}

impl Job<'_> {
    /// The lines of a mill over a group, in the order they are cut: of the places `left` by the
    /// mills before it, those it comes to; all of the faces with the `first`.
    fn planned(&self, group: usize, mill: &OneMill, goes: Goes, left: &[Place], first: bool) -> Vec<Planned> {
        if left.is_empty() {
            return Vec::new();
        }
        let (ridge, radius) = (self.task.ridge, mill.tool.diameter / 2.0);
        let (more, ridge, close) = match goes {
            Goes::Rough => (self.task.allowance, ridge.max(self.task.allowance / 2.0), CLOSE_ROUGH),
            Goes::Finish => (0.0, (ridge - KEPT).max(ridge * OF_THE_RIDGE), (ridge * CLOSE[0]).min(CLOSE[1])),
        };
        let group = &self.on.groups[group];
        // So many whole turns back that none of it is past one turn.
        let back = if group.from + group.turns > 360.0 { 360.0 } else { 0.0 };
        let wide = Mill { radius: radius + more, ridge, stepover: mill.row.stepover, along: mill.within, feet: goes == Goes::Finish };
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

    /// Cuts a line, or nothing where nothing stands over it by the bar's cells and it is not
    /// `needed` all the same: how often the mill went straight down into material.
    fn cut(&self, path: &mut TurnedPath, mill: &mut OneMill, bar: &mut Standing, line: &Planned, goes: Goes, needed: impl Fn(&Standing) -> bool) -> Option<usize> {
        let Planned { angle, cut } = line;
        let at = At { angle: *angle, across: cut.across, radius: cut.radius };
        let places = places(&cut.way, bar.cell());
        let tops = bar.tops(at, &places, false);
        // A line of the finish is left out only where there is nothing under the rim either.
        let nothing = match goes {
            Goes::Rough => most_over(&cut.way, &places, &tops) <= NONE[0],
            Goes::Finish => most_over(&cut.way, &places, &tops) <= NONE[1] && most_over(&cut.way, &places, &bar.tops(at, &places, true)) <= NONE[1],
        };
        if nothing && !needed(bar) {
            return None;
        }
        if !mill.started {
            path.start_at(mill.number, mill.tool, mill.row, *angle);
            mill.started = true;
        }
        path.face(*angle);
        path.across(cut.across);
        let into = Into { stepdown: mill.row.stepdown, slope: self.slope, mm: 1.0 };
        let whole = goes == Goes::Finish;
        // By what the bar says of itself, and where that hides more than the row's depth from a
        // cut by what stands under all of the mill.
        let clear = bar.clear();
        let dry = |tops: Vec<f64>, strips: bool| {
            let mut dry = Dry { clear, at: [0.0; 2] };
            let line = Line::new(&mut dry, into, &cut.way, &places, tops.clone());
            let went = if strips { line.of_strips() } else { line }.cut(whole);
            ((tops, strips), went.pieces.iter().map(|ends| ends.map(|[x, z]| [x, cut.across, z, *angle])).collect())
        };
        let known = tops.clone();
        let (tops, strips) = bar.least_at_once(cut.radius, into.stepdown, &mut [
            &mut |_| dry(known.clone(), false),
            &mut |stands| dry(places.iter().map(|x| stands.highest(cut.radius, [*x, cut.across, 0.0, *angle])).collect(), true),
        ]).unwrap_or((tops, false));
        let line = Line::new(path, into, &cut.way, &places, tops);
        let went = if strips { line.of_strips() } else { line }.cut(whole);
        bar.cut(mill.tool, at, &went.pieces);
        Some(went.plunged)
    }
}

/// Whether a line comes to any of the places `left` that none of those `gone` along did, and that
/// lay within the bar as it was put in.
fn comes_to_more(line: &Cut, gone: &[Cut], left: &[Place], bar: &Standing) -> bool {
    let come_to: Vec<Place> = line.come_to(left).into_iter().filter(|p| bar.was_over(p.at) > SAID).collect();
    !gone.iter().fold(come_to, |left, cut| if left.is_empty() { left } else { cut.left_of(&left) }).is_empty()
}

/// How far the bar turns over a group cut at these `angles`, from the first to the last of them.
/// None where it is cut at none. Of faces all round that is all round: the last line is as far
/// from the first, a turn on, as others are from one another, or nearer, and no other gap says
/// that some of them was not cut.
fn bar_turns(group: &Group, mut angles: Vec<f64>) -> Option<f64> {
    angles.sort_by(f64::total_cmp);
    let turns = angles.last()? - angles.first()?;
    let widest = angles.windows(2).map(|two| two[1] - two[0]).fold(0.0, f64::max);
    Some(if group.turns >= 360.0 && 360.0 - turns <= widest + 0.01 { 360.0 } else { turns })
}

/// What of a way is from one place along the bar to another, to the thousandth outwards.
fn part_of(way: &[[f64; 2]], [from, to]: [f64; 2]) -> Option<Vec<[f64; 2]>> {
    let (first, last) = (way.first()?, way.last()?);
    let from = ((from * 1000.0).floor() / 1000.0).max(first[0]);
    let to = ((to * 1000.0).ceil() / 1000.0).min(last[0]);
    if from > to {
        return None;
    }
    let at = |x: f64| crate::lathe::faces::height_at(way, x).map(|z| [x, z]);
    // An upright step at an end is kept whole: the foot of a wall is reached by it.
    let mut out: Vec<[f64; 2]> = way.iter().filter(|p| (from..=to).contains(&p[0])).copied().collect();
    if out.first().is_none_or(|p| p[0] > from) {
        out.insert(0, at(from)?);
    }
    if out.last().is_none_or(|p| p[0] < to) {
        out.push(at(to)?);
    }
    Some(out)
}

/// What is said of the places `left` after the last mill, which every mill's ways were held
/// against: the most that stays, and where. Nothing where no more does of any than may.
fn stays(cuts: &[Cut], left: &[Place], on: &OnFaces) -> Option<String> {
    let least = |p: &Place| cuts.iter().map(|cut| cut.leaves(p.at)).fold(f64::INFINITY, f64::min);
    let over = left.iter().map(|p| (least(p), p)).filter(|(by, p)| *by > p.may + SAID);
    let (by, Place { at, .. }) = over.reduce(|most, one| if one.0 > most.0 { one } else { most })?;
    let low = on.tip.low_end();
    let by = if by.is_finite() { format!("{} mm of material stays", num((by * 100.0).round() / 100.0)) } else { "Material stays".to_string() };
    Some(format!("{by} on a picked face, {} mm from the part's low end. A narrower mill after the others may reach it.", hundredth(at[0] - low)))
}

#[cfg(test)]
mod tests;
