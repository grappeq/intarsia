//! What a lathe profile keeps off and how far along the bar its mills go: the
//! part grown by what is left for the finish, what holds the bar together at
//! the part's ends, and the other parts in the bar.

use super::super::part_off::SLOT;
use super::super::turning_tasks::{up, End, OnTheAxis, SAME_PLACE};
use super::super::{num, Neck};
use super::{at_the_end, hundredth, Lathe};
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

/// The stem a profile leaves at the low `end` of the part to drive it by, until it is
/// parted off: how far along the bar it goes and its radius. The step keeps a
/// `neck`, and its widest mill is `widest`. At the far end the same, mirrored: so much of a
/// part a parting off finishes there.
pub(super) fn stem(part: &OnTheAxis, end: End, neck: f64, widest: f64) -> [f64; 2] {
    let [low_end, high_end] = part.ends;
    let (at, beside) = match end {
        End::Chuck => (low_end, part.outline.furthest(low_end, low_end + widest)),
        End::Far => (high_end, part.outline.furthest(high_end - widest, high_end)),
    };
    let stem = neck.max(beside) / 2.0;
    [comes_to(&part.outline, stem, end == End::Far).unwrap_or(at), stem]
}

/// How far along the bar the mills of a profile go: all that is known of it without the
/// part's outline.
pub(super) struct Reaches {
    /// As [`Limits::middles`].
    pub(super) middles: Vec<[f64; 2]>,
    /// Whether a mill has room beside the part at a held far end, so that a neck is cut
    /// there, and by how much the nearest has none.
    pub(super) beside: bool,
    short: f64,
    /// As far as an edge goes past the part's held end: a slot for the neck.
    pub(super) slot: f64,
    /// Whether the stretch goes to the part's far end.
    pub(super) at_the_end: bool,
    /// Whether all the bar past the part is turned away.
    pub(super) free: bool,
    /// Why a mill does not fit in the stretch.
    pub(super) errors: Vec<String>,
}

impl Reaches {
    /// Of the stretch from `from` to `to` along the bar of a part that ends at `ends`,
    /// or why where the mills may be is not known.
    pub(super) fn of(project: &Project, task: &Lathe, [low_end, high_end]: [f64; 2], [from, to]: [f64; 2], mills: &[&Tool]) -> Result<Reaches, Vec<String>> {
        let [long, ..] = crate::views::size_of(project);
        let widest = mills.iter().map(|mill| mill.diameter).fold(0.0, f64::max);
        let at_the_low = from - low_end < SAME_PLACE;
        let at_the_high = at_the_end(to, high_end);
        let held = far_end_held(project);
        let slot = high_end + task.allowance + SLOT * widest;
        let mut out = Reaches { middles: Vec::new(), beside: false, short: f64::INFINITY, slot, at_the_end: at_the_high, free: at_the_high && !held, errors: Vec::new() };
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
                out.beside |= high >= beside;
                out.short = out.short.min(beside - high);
            }
            if high < low {
                out.errors.push(format!("The stretch is {} mm long, and \"{}\" is {} mm wide: it does not fit in it. Take a longer stretch or a narrower mill.", num(((to - from) * 100.0).round() / 100.0), mill.name, num(mill.diameter)));
            }
            out.middles.push([low, high]);
        }
        Ok(out)
    }
}

impl Limits {
    /// Of the stretch from `from` to `to` along the bar, turned with `mills`, in a
    /// bar that sweeps `sweeps` from its axis; or why it is not turned.
    pub(in super::super) fn of(project: &Project, task: &Lathe, placed: &PlacedModel, part: &OnTheAxis, [from, to]: [f64; 2], mills: &[&Tool], sweeps: f64) -> Result<Limits, Vec<String>> {
        let [long, ..] = crate::views::size_of(project);
        let widest = mills.iter().map(|mill| mill.diameter).fold(0.0, f64::max);
        let [low_end, high_end] = part.ends;
        let at_the_high = at_the_end(to, high_end);
        let held = far_end_held(project);

        let mut holds = Vec::new();
        let [end, stem] = stem(part, End::Chuck, task.neck, widest);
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

        let Reaches { middles, beside, short, slot, free, mut errors, .. } = Reaches::of(project, task, part.ends, [from, to], mills)?;
        errors.extend(in_the_way(project, placed, &middles, mills, free));
        if !errors.is_empty() {
            return Err(errors);
        }
        let free = free.then_some(high_end);
        let mut said = Vec::new();
        if at_the_high && held && !beside {
            said.push(format!("No neck is cut at the far end of \"{}\": what holds the bar there is {} mm too near for a mill beside the part. The bar stays as thick there as it is.", placed.name, up(short)));
        }
        Ok(Limits { skin, fine, finished, bar: Outline::bar(0.0, long, sweeps), long, middles, free, neck: stays.map(|from| Neck { from, to: slot, across: task.neck }), said })
    }
}

/// The other parts of the bar that the mills would cut, going so far along it: all
/// that stands there is turned away, all the way round.
pub(in super::super) fn in_the_way(project: &Project, placed: &PlacedModel, middles: &[[f64; 2]], mills: &[&Tool], free: bool) -> Vec<String> {
    let reach = middles.iter().zip(mills).fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], ([from, to], mill)| {
        let radius = mill.diameter / 2.0;
        [low.min(from - radius), if free { f64::INFINITY } else { high.max(to + radius) }]
    });
    let there = others_within(project, placed, reach).into_iter();
    let said = |other: &PlacedModel| {
        let [other, own] = told_apart(other, placed);
        format!("{other} is in the way: this step would cut it as it turns {own}. Move one of them along the bar, or turn a shorter stretch.")
    };
    there.map(said).collect()
}

/// Two parts by their names in quotes. With the place along the bar where each begins where
/// they have the same name, as two of one file have.
pub(in super::super) fn told_apart(one: &PlacedModel, other: &PlacedModel) -> [String; 2] {
    [one, other].map(|part| if one.name == other.name { format!("\"{}\" at {} mm", part.name, hundredth(part.bounds()[0])) } else { format!("\"{}\"", part.name) })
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
