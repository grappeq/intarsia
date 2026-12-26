//! What a lathe profile keeps off and how far along the bar its mills go: the
//! part grown by what is left for the finish, what holds the bar together at
//! the part's ends, and the other parts in the bar.

use super::super::part_off::SLOT;
use super::super::turning_tasks::{up, OnTheAxis, SAME_PLACE};
use super::super::{num, Neck};
use super::{at_the_end, Lathe};
use crate::axis::{far_end_held, off_the_ends};
use crate::lathe::Outline;
use crate::project::{PlacedModel, Project};
use crate::tools::Tool;

/// How far past the bar's free end a mill goes down, its edge off the bar, mm.
const AIR: f64 = 0.5;
/// Further than any bar goes, mm.
pub(super) const FAR: f64 = 1000.0;

/// See the module.
pub(in super::super) struct Limits {
    /// How low the path may leave the bar, in no place lower.
    pub(in super::super) skin: Outline,
    /// The same of the finish: the part's own outline, with what holds the bar
    /// together at its ends.
    pub(in super::super) fine: Outline,
    /// From where to where along the bar what is left on the part is the finish's
    /// to take: the stretch, and past a far end the foot of its face.
    pub(in super::super) finished: [f64; 2],
    /// The bar before the step: the circle it sweeps, from end to end.
    pub(in super::super) bar: Outline,
    /// How long the bar is.
    pub(in super::super) long: f64,
    /// Where the middle of each mill may be along the bar, in the step's order.
    pub(in super::super) middles: Vec<[f64; 2]>,
    /// The part's end where all the bar past it is turned away: it is free, and
    /// the stretch goes to it.
    pub(in super::super) free: Option<f64>,
    /// The neck that is to stay at a held far end.
    pub(in super::super) neck: Option<Neck>,
    /// What is to be said of a neck that cannot be cut.
    pub(in super::super) said: Vec<String>,
}

/// Where along the bar the part's outline first comes to `radius`, going in from
/// one of its ends, where it rises from that end all the way to it: a dome, a
/// cone's tip. The end itself where it does not.
pub(super) fn comes_to(outline: &Outline, radius: f64, from_the_high: bool) -> Option<f64> {
    let mut points = outline.points().to_vec();
    if from_the_high {
        points.reverse();
    }
    let end = points.first()?[0];
    for w in points.windows(2) {
        let [[x0, r0], [x1, r1]] = [w[0], w[1]];
        if r1 >= radius {
            return Some(if x0 == x1 { x0 } else { x0 + (x1 - x0) * ((radius - r0) / (r1 - r0)) });
        }
        if r1 <= r0 {
            break;
        }
    }
    Some(end)
}

/// The stem a profile leaves at the low end of the part to drive it by, until it is
/// parted off: how far along the bar it goes and its radius. The step keeps a
/// `neck`, and its widest mill is `widest`.
pub(super) fn stem(part: &OnTheAxis, neck: f64, widest: f64) -> [f64; 2] {
    let [low_end, _] = part.ends;
    let beside = part.outline.furthest(low_end, low_end + widest);
    let stem = neck.max(beside) / 2.0;
    [comes_to(&part.outline, stem, false).unwrap_or(low_end), stem]
}

impl Limits {
    /// Of the stretch from `from` to `to` along the bar, turned with `mills`, in a
    /// bar that sweeps `sweeps` from its axis; or why it is not turned.
    pub(in super::super) fn of(project: &Project, task: &Lathe, placed: &PlacedModel, part: &OnTheAxis, [from, to]: [f64; 2], mills: &[&Tool], sweeps: f64) -> Result<Limits, Vec<String>> {
        let [long, ..] = crate::views::size_of(project);
        let widest = mills.iter().map(|mill| mill.diameter).fold(0.0, f64::max);
        let [low_end, high_end] = part.ends;
        let at_the_low = from - low_end < SAME_PLACE;
        let at_the_high = at_the_end(to, high_end);
        let held = far_end_held(project);

        let mut holds = Vec::new();
        let [end, stem] = stem(part, task.neck, widest);
        holds.push(Outline::bar(-FAR, end, stem));
        let neck = task.neck / 2.0;
        let mut stays = None;
        if held {
            if let Some(end) = comes_to(&part.outline, neck, true) {
                holds.push(Outline::bar(end, long + FAR, neck));
                stays = Some(end).filter(|_| at_the_high);
            }
        }

        let [skin, fine] = [task.allowance, 0.0].map(|by| holds.iter().fold(if by > 0.0 { part.outline.grown(by) } else { part.outline.clone() }, |outline, held| outline.with(held)));
        let narrowest = mills.iter().map(|mill| mill.diameter).fold(f64::INFINITY, f64::min);
        let finished = [from.max(low_end), if at_the_high { high_end + narrowest / 2.0 } else { to }];

        let mut errors = Vec::new();
        let mut middles = Vec::new();
        // As far as an edge goes past the part's held end: a slot for the neck.
        let slot = high_end + task.allowance + SLOT * widest;
        let mut neck_cut = false;
        let mut short = f64::INFINITY;
        for mill in mills {
            let radius = mill.diameter / 2.0;
            let walls = off_the_ends(project, mill).map_err(|why| vec![why])?;
            // Past the part's low end one width of the mill at the most.
            let low = if at_the_low { from - radius + SAME_PLACE } else { from + radius }.max(walls[0]);
            let wanted = match (at_the_high, held) {
                (false, _) => to - radius,
                (true, false) => long.max(high_end) + radius + AIR,
                (true, true) => slot - radius,
            };
            let high = wanted.min(walls[1]);
            if at_the_high && held {
                let beside = high_end + task.allowance + radius;
                neck_cut |= high >= beside;
                short = short.min(beside - high);
            }
            if high < low {
                errors.push(format!("The stretch is {} mm long, and \"{}\" is {} mm wide: it does not fit in it. Take a longer stretch or a narrower mill.", num(((to - from) * 100.0).round() / 100.0), mill.name, num(mill.diameter)));
            }
            middles.push([low, high]);
        }
        let free = (at_the_high && !held).then_some(high_end);
        errors.extend(in_the_way(project, placed, &middles, mills, free.is_some()));
        if !errors.is_empty() {
            return Err(errors);
        }
        let mut said = Vec::new();
        if at_the_high && held && !neck_cut {
            said.push(format!("No neck is cut at the far end of \"{}\": what holds the bar there is {} mm too near for a mill beside the part. The bar stays as thick there as it is.", placed.name, up(short)));
        }
        Ok(Limits { skin, fine, finished, bar: Outline::bar(0.0, long, sweeps), long, middles, free, neck: stays.map(|from| Neck { from, to: slot, across: task.neck }), said })
    }
}

/// The neck that the profile `task` leaves at a held far end, up to where the slot it
/// is cut in ends; None where it cuts none there. Said without the part's triangles:
/// of a part turned off the square by the box round it.
pub(in super::super) fn far_neck(project: &Project, task: &Lathe) -> Option<Neck> {
    let placed = project.design.as_ref()?.models.iter().find(|placed| placed.id == task.model)?;
    let [low, _, high, _] = placed.bounds();
    let [_, to] = super::stretch(task, [low, high]).ok()?;
    let sweeps = crate::axis::InFile::of(project).ok()??.sweeps();
    if !far_end_held(project) || !at_the_end(to, high) || task.neck >= 2.0 * sweeps {
        return None;
    }
    let mills: Vec<&Tool> = task.clearing_tool_ids.iter().filter_map(|id| project.tools.iter().find(|tool| tool.id == *id)).collect();
    let fits = |mill: &&Tool| off_the_ends(project, mill).is_ok_and(|walls| walls[1] >= high + task.allowance + mill.diameter / 2.0);
    let widest = mills.iter().map(|mill| mill.diameter).fold(0.0, f64::max);
    mills.iter().any(fits).then_some(Neck { from: high, to: high + task.allowance + SLOT * widest, across: task.neck })
}

/// The other parts of the bar that the mills would cut, going so far along it: all
/// that stands there is turned away, all the way round.
fn in_the_way(project: &Project, placed: &PlacedModel, middles: &[[f64; 2]], mills: &[&Tool], free: bool) -> Vec<String> {
    let reach = middles.iter().zip(mills).fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], ([from, to], mill)| {
        let radius = mill.diameter / 2.0;
        [low.min(from - radius), if free { f64::INFINITY } else { high.max(to + radius) }]
    });
    let there = others_within(project, placed, reach).into_iter();
    there.map(|other| format!("\"{}\" is in the way: this step would cut it as it turns \"{}\". Move one of them along the bar, or turn a shorter stretch.", other.name, placed.name)).collect()
}

/// The parts in the bar but for `placed` that are anywhere from one place along it to
/// another.
pub(in super::super) fn others_within<'a>(project: &'a Project, placed: &PlacedModel, reach: [f64; 2]) -> Vec<&'a PlacedModel> {
    let [_, deep, thick] = crate::views::size_of(project);
    let others = project.design.iter().flat_map(|design| &design.models).filter(|other| other.id != placed.id);
    let there = others.filter(|other| {
        let [x0, y0, x1, y1] = other.bounds();
        let in_the_bar = y0 < deep - SAME_PLACE && y1 > SAME_PLACE && other.lift < thick - SAME_PLACE;
        in_the_bar && x0 < reach[1] - SAME_PLACE && x1 > reach[0] + SAME_PLACE
    });
    there.collect()
}
