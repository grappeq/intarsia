//! What a lathe profile keeps off and how far along the bar its mills go: the
//! part grown by what is left for the finish, what holds the bar together at
//! the part's ends, and the other parts in the bar.

use super::super::num;
use super::super::turning_tasks::{End, OnTheAxis, SAME_PLACE};
use super::{at_the_end, hundredth, Lathe};
use crate::axis::{far_end_held, off_the_ends};
use crate::lathe::Outline;
use crate::project::{PlacedModel, Project};
use crate::tools::Tool;

/// How far past the bar's free end a mill goes down, its edge off the bar, mm.
const AIR: f64 = 0.5;
/// Further than any bar goes, mm.
pub(super) const FAR: f64 = 1000.0;
/// How thick a stem is at the least, mm across, where half the part beside it is thinner: it
/// is to drive the bar, or to join it to what holds its far end.
pub(super) const STEM: f64 = 2.0;

/// See the module.
pub(in super::super) struct Limits {
    /// How low the path may leave the bar, in no place lower.
    pub(in super::super) skin: Outline,
    /// The same of the finish: the part's own outline, with what holds the bar
    /// together at its ends.
    pub(in super::super) fine: Outline,
    /// From where to where along the bar what is left on the part is the finish's
    /// to take: the stretch, and past a free far end the foot of its face.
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

/// The stem a profile leaves at an `end` of the part until it is parted off there, to drive
/// it by and at a held far end to hold it: how far along the bar it goes into the part, and
/// its radius, half the part's beside it. It is `least` across at the least, [`STEM`] of a
/// profile, and the widest mill of the step is `widest`.
pub(super) fn stem(part: &OnTheAxis, end: End, least: f64, widest: f64) -> [f64; 2] {
    let [low_end, high_end] = part.ends;
    let (at, beside) = match end {
        End::Chuck => (low_end, part.outline.furthest(low_end, low_end + widest)),
        End::Far => (high_end, part.outline.furthest(high_end - widest, high_end)),
    };
    let stem = least.max(beside) / 2.0;
    [comes_to(&part.outline, stem, end == End::Far).unwrap_or(at), stem]
}

/// What a profile leaves at a held far end: the stem there, where its stretch goes `to_the_end`
/// of the part, and else no more than the [`STEM`] that every stretch keeps of the bar.
pub(super) fn far_stem(part: &OnTheAxis, to_the_end: bool, widest: f64) -> [f64; 2] {
    if to_the_end {
        return stem(part, End::Far, STEM, widest);
    }
    [comes_to(&part.outline, STEM / 2.0, true).unwrap_or(part.ends[1]), STEM / 2.0]
}

/// How far along the bar the mills of a profile go: all that is known of it without the
/// part's outline.
pub(super) struct Reaches {
    /// As [`Limits::middles`].
    pub(super) middles: Vec<[f64; 2]>,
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
    pub(super) fn of(project: &Project, [low_end, high_end]: [f64; 2], [from, to]: [f64; 2], mills: &[&Tool]) -> Result<Reaches, Vec<String>> {
        let [long, ..] = crate::views::size_of(project);
        let at_the_low = from - low_end < SAME_PLACE;
        let at_the_high = at_the_end(to, high_end);
        let held = far_end_held(project);
        let mut out = Reaches { middles: Vec::new(), at_the_end: at_the_high, free: at_the_high && !held, errors: Vec::new() };
        for mill in mills {
            let radius = mill.diameter / 2.0;
            let walls = off_the_ends(project, mill).map_err(|why| vec![why])?;
            // Past an end of the part that stays held one width of the mill at the most.
            let low = if at_the_low { from - radius + SAME_PLACE } else { from + radius }.max(walls[0]);
            let wanted = match (at_the_high, held) {
                (false, _) => to - radius,
                (true, false) => long.max(high_end) + radius + AIR,
                (true, true) => to + radius - SAME_PLACE,
            };
            let high = wanted.min(walls[1]);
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
        let [end, radius] = stem(part, End::Chuck, STEM, widest);
        holds.push(Outline::bar(-FAR, end, radius));
        if held {
            let [end, radius] = far_stem(part, at_the_high, widest);
            holds.push(Outline::bar(end, long + FAR, radius));
        }

        let [skin, fine] = [task.allowance, 0.0].map(|by| holds.iter().fold(if by > 0.0 { part.outline.grown(by) } else { part.outline.clone() }, |outline, held| outline.with(held)));
        let narrowest = mills.iter().map(|mill| mill.diameter).fold(f64::INFINITY, f64::min);
        let finished = [from.max(low_end), if at_the_high && !held { high_end + narrowest / 2.0 } else { to }];

        let Reaches { middles, free, mut errors, .. } = Reaches::of(project, part.ends, [from, to], mills)?;
        errors.extend(in_the_way(project, placed, &middles, mills, free));
        if !errors.is_empty() {
            return Err(errors);
        }
        Ok(Limits { skin, fine, finished, bar: Outline::bar(0.0, long, sweeps), long, middles, free: free.then_some(high_end) })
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
