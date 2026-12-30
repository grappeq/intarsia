//! The lathe profiles all round above a step that are not refused, and the bar as they leave it: how
//! far it sticks out, its necks at held far ends, its stems at low ends; and the necks that
//! partings off leave at far ends. A step's own path
//! counts from the bar as it was, and does not see them.
//!
//! [`standing`] gives those that are not refused before their moves are made. Whether one
//! counts as cut is the one rule's to say ([`Counted`]), and every reader asks it of a
//! profile for which it would say something. Only how far a parting off finishes the low end
//! goes by all of them ([`super::parting::finishes_to`]): that is of its moves, and further
//! than need be is no fault.
//!
//! **A profile on picked faces is none of them**: it cuts no neck and no stem and turns no end
//! of the bar away, so nothing below it may take one for made.
//!
//! Where a profile cut the bar to is told from its part's
//! triangles: every step below one that turns the bar is given those parts
//! ([`crate::parts::wanted_by`], [`AtHand`]). One that is not at hand all the same is taken
//! as in order, and by the box round it: its neck then begins at the first place where
//! the part may end, and the bar ends at the last one.

use super::super::counts::Counted;
use super::super::driven::slot;
use super::parting::LAST;
use super::super::turning_file::Turned;
use super::super::turning_tasks::{part_of, square, End, Lathe, OnTheAxis, SAME_PLACE};
use super::super::Neck;
use super::limits::{comes_to, in_the_way, stem, Limits, Reaches};
use super::{at_the_end, checked, stretch};
use crate::axis::far_end_held;
use crate::lathe::{what_is_left, FlatMill, Outline, Pass};
use crate::parts::Parts;
use crate::project::{PlacedModel, Project, Task};
use crate::tools::Tool;

/// The parts of the steps above one that turn the bar in their cuts, as the axis sees
/// them: those whose triangles are at hand.
pub(in super::super) struct AtHand(Vec<(u32, OnTheAxis)>);

impl AtHand {
    /// Of the steps above step `index`, but for the part `own`, which its caller holds.
    pub(in super::super) fn above(project: &Project, index: usize, parts: &Parts, own: Option<u32>) -> AtHand {
        let mut out: Vec<(u32, OnTheAxis)> = Vec::new();
        for id in project.turned_above(index) {
            let of_it = || OnTheAxis::of(project, parts.of(part_of(project, id)?)?.triangles());
            if own != Some(id) {
                out.extend(of_it().map(|part| (id, part)));
            }
        }
        AtHand(out)
    }

    pub(in super::super) fn get(&self, id: u32) -> Option<&OnTheAxis> {
        self.0.iter().find(|(of, _)| *of == id).map(|(_, part)| part)
    }
}

/// A lathe profile above a step.
pub(in super::super) struct Profile<'a> {
    /// The name of its step.
    pub(in super::super) name: &'a str,
    pub(in super::super) task: &'a Lathe,
    /// Its step's place in the list.
    pub(in super::super) at: usize,
    placed: &'a PlacedModel,
    mills: Vec<&'a Tool>,
    /// Its stretch along the bar. Of a part that is not at hand, to the first place where
    /// that may end.
    stretch: [f64; 2],
    reaches: Reaches,
    /// Where along the bar a neck at a held far end begins.
    neck_from: f64,
    /// Where the bar ends, where all past the part is turned away.
    bar_to: Option<f64>,
}

/// Those above step `index` that are not suppressed and are not refused. `at_hand` gives
/// a part by its id, where its triangles are at hand.
pub(in super::super) fn standing<'a, 'p>(counted: &Counted<'a>, index: usize, at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>) -> Vec<Profile<'a>> {
    (0..index).filter_map(|at| of(counted, at, at_hand)).collect()
}

fn of<'a, 'p>(counted: &Counted<'a>, at: usize, at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>) -> Option<Profile<'a>> {
    let project = counted.project;
    let step = &project.steps[at];
    let task = step.task.all_round()?;
    if project.is_suppressed(step) || !crate::turn::refusals(project, at).is_empty() {
        return None;
    }
    let placed = part_of(project, task.model)?;
    let part = at_hand(placed.id);
    if let Some(part) = part {
        checked(project, task, placed, part).ok()?;
    }
    let known = part.is_some() || square(placed);
    let [low, least, most] = part.map_or_else(|| by_the_box(placed), |part| [part.ends[0], part.ends[1], part.ends[1]]);
    let [from, to] = stretch(task, [low, most]).ok()?;
    let to_the_end = at_the_end(to, most);
    // The part is no shorter than between the last place where it may begin and the first
    // where it may end: a stretch as long may go to its end.
    let shortest = least - low - (most - least);
    let may_go_there = to_the_end || (!known && at_the_end(to - low, shortest));
    let ends = [low, least];
    let stretch = [from, if may_go_there { least } else { to }];
    let (mills, ..) = Turned::of(project, at).ok()?.mills(&task.clearing_tool_ids).ok()?;
    let mills: Vec<&Tool> = mills.into_iter().map(|(tool, _)| tool).collect();
    let reaches = Reaches::of(project, task, ends, stretch, &mills).ok()?;
    // By the box alone neither is known: whether a mill fits, and what is in its way.
    let refused = known && !(reaches.errors.is_empty() && in_the_way(project, placed, &reaches.middles, &mills, reaches.free).is_empty());
    let neck_from = part.and_then(|part| comes_to(&part.outline, task.neck / 2.0, true)).unwrap_or(least);
    let bar_to = (reaches.free && to_the_end).then_some(most);
    let profile = Profile { name: &step.name, task, at, placed, mills, stretch, reaches, neck_from, bar_to };
    (!refused && !profile.past_a_parting_off(counted, at, at_hand)).then_some(profile)
}

/// Where along the bar a part begins by the box round its box, and the first and the last
/// place where it may end: it comes to each side of its own box, but not to the corners.
pub(in super::super) fn by_the_box(placed: &PlacedModel) -> [f64; 3] {
    let [low, _, high, _] = placed.bounds();
    if square(placed) {
        return [low, high, high];
    }
    let (sin, cos) = placed.turn.to_radians().sin_cos();
    let (long, deep) = (placed.size[0] * cos, -placed.size[1] * sin);
    let mut corners = [0.0, long, deep, long + deep];
    corners.sort_by(f64::total_cmp);
    [low, low + corners[2] - corners[0], high]
}

impl Profile<'_> {
    /// How wide its widest mill is.
    pub(super) fn widest(&self) -> f64 {
        self.mills.iter().map(|mill| mill.diameter).fold(0.0, f64::max)
    }

    /// How far along the bar an edge of a mill comes.
    fn furthest(&self) -> f64 {
        if self.bar_to.is_some() {
            return f64::INFINITY;
        }
        self.mills.iter().zip(&self.reaches.middles).map(|(mill, [_, to])| to + mill.diameter / 2.0).fold(f64::NEG_INFINITY, f64::max)
    }

    /// Whether its step `at` is refused for what a parting off above it left to drive
    /// the bar, as [`super::super::driven`] reads it off the moves.
    fn past_a_parting_off<'p>(&self, counted: &Counted, at: usize, at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>) -> bool {
        let furthest = self.furthest();
        counted.project.steps[..at].iter().enumerate().any(|(above, step)| {
            let Task::PartOff(off) = &step.task else { return false };
            let past = slot(counted.project, off, at_hand).is_some_and(|slot| match off.end {
                End::Chuck => furthest > slot.to + SAME_PLACE || (furthest > slot.from + SAME_PLACE && self.task.neck < off.neck - 2.0 * SAME_PLACE),
                End::Far => off.goes_through() && (furthest > slot.to + SAME_PLACE || (furthest > slot.loose + SAME_PLACE && self.task.neck < 2.0 * (LAST - SAME_PLACE))),
            });
            past && counted.may_have_cut(above)
        })
    }

    /// The neck it leaves at a held far end, up to where the slot it is cut in ends;
    /// None where it cuts none there.
    pub(super) fn neck(&self, project: &Project) -> Option<Neck> {
        let sweeps = crate::axis::InFile::of(project).ok()??.sweeps();
        let cut = far_end_held(project) && self.reaches.at_the_end && self.reaches.beside && self.task.neck < 2.0 * sweeps;
        cut.then_some(Neck { from: self.neck_from, to: self.reaches.slot, across: self.task.neck })
    }
}

/// A neck at a held far end, of the part `model`, and the name of the step that leaves
/// it.
pub(in super::super) struct FarNeck<'a> {
    pub(in super::super) name: &'a str,
    pub(in super::super) model: u32,
    pub(in super::super) neck: Neck,
    /// The place of that step in the list.
    pub(in super::super) at: usize,
    /// Whether that step is a parting off, and no profile.
    pub(in super::super) parted: bool,
}

/// The necks that the profiles above step `index` leave at held far ends, in the order
/// of the list, then those that partings off leave there. Whether one of these counts as cut,
/// and so is not refused, is its reader's to ask.
pub(in super::super) fn far_necks<'a, 'p>(counted: &Counted<'a>, index: usize, at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>) -> Vec<FarNeck<'a>> {
    let profiles = standing(counted, index, at_hand).into_iter();
    let of_profiles = profiles.filter_map(|profile| Some(FarNeck { name: profile.name, model: profile.task.model, neck: profile.neck(counted.project)?, at: profile.at, parted: false }));
    let project = counted.project;
    let of_partings = (0..index).filter_map(|at| {
        let step = &project.steps[at];
        let Task::PartOff(off) = &step.task else { return None };
        if off.end != End::Far || off.goes_through() || project.is_suppressed(step) {
            return None;
        }
        let slot = slot(project, off, at_hand)?;
        let from = at_hand(off.model).and_then(|part| comes_to(&part.outline, off.neck / 2.0, true)).unwrap_or(slot.from);
        Some(FarNeck { name: &step.name, model: off.model, neck: Neck { from, to: slot.to, across: off.neck }, at, parted: true })
    });
    of_profiles.chain(of_partings).collect()
}

/// The stem that a profile leaves at the low end of the part `model`, and the name of its
/// step.
pub(in super::super) struct LowStem<'a> {
    pub(in super::super) name: &'a str,
    pub(in super::super) model: u32,
    /// From where to where along the bar it goes, the part's low end last, mm.
    pub(in super::super) from: f64,
    pub(in super::super) to: f64,
    /// How far the bar stands as thick as the profile keeps it at the least: into the part
    /// where a dome or a cone's tip comes out of it, else to its low end.
    pub(in super::super) held: f64,
    /// How thick the profile keeps it at the least, mm across.
    pub(in super::super) least: f64,
    /// How far the bar sweeps from its axis.
    pub(in super::super) sweeps: f64,
    /// The place of its step in the list.
    pub(in super::super) at: usize,
    profile: Profile<'a>,
}

impl LowStem<'_> {
    /// How thick it is where it is thinnest, mm across: the bar as the mills leave it. They
    /// stop beside the part's end, so beside a square one they do not come down to
    /// [`LowStem::least`].
    pub(in super::super) fn across<'p>(&self, project: &Project, at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>) -> Option<f64> {
        let left = left_of(project, &self.profile, at_hand(self.profile.placed.id)?, self.sweeps)?;
        // Up to the part's end face, which is the part's and none of the stem.
        let beside = self.to - 1e-6;
        let there = left.points().iter().filter(|[x, _]| (self.from..beside).contains(x)).map(|[_, radius]| *radius);
        Some(2.0 * there.fold(left.at(beside), f64::min))
    }
}

/// The stems that the profiles above step `index` leave at the low ends of their parts, in
/// the order of the list. None of a part that is not at hand: how thick it is is not known.
pub(in super::super) fn low_stems<'a, 'p>(counted: &Counted<'a>, index: usize, at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>) -> Vec<LowStem<'a>> {
    let sweeps = crate::axis::InFile::of(counted.project).ok().flatten().map_or(f64::INFINITY, |file| file.sweeps());
    let of = |profile: Profile<'a>| {
        let part = at_hand(profile.placed.id)?;
        let to = part.ends[0];
        let [held, radius] = stem(part, End::Chuck, profile.task.neck, profile.widest());
        let edges = profile.mills.iter().zip(&profile.reaches.middles).map(|(mill, [low, _])| low - mill.diameter / 2.0);
        let from = edges.fold(f64::INFINITY, f64::min);
        let cut = profile.stretch[0] - to < SAME_PLACE && from < to - SAME_PLACE && radius < sweeps;
        cut.then_some(LowStem { name: profile.name, model: profile.task.model, from, to, held, least: 2.0 * radius, sweeps, at: profile.at, profile })
    };
    standing(counted, index, at_hand).into_iter().filter_map(of).collect()
}

/// What is `said` of a bar as some of the `profiles` leave it that ends where it does below
/// those: where one turned away all that was past its part's free end, or at `end`. Of a
/// longer bar and of a thinner one no less is said. So where nothing is of the longest as all
/// of them leave it no more is asked, and else it is said as those that count as cut leave it.
pub(in super::super) fn sticks_out_past(profiles: &[Profile], counted: &Counted, end: f64, said: impl Fn(&[&Profile], f64) -> Option<String>) -> Option<String> {
    let mut there: Vec<&Profile> = profiles.iter().collect();
    said(&there, end)?;
    there.retain(|profile| counted.is_cut(profile.at));
    said(&there, there.iter().filter_map(|profile| profile.bar_to).fold(end, f64::min))
}

/// What each of the `profiles` whose part is at hand leaves of the bar, which sweeps
/// `sweeps` from its axis.
pub(in super::super) fn left_by<'p>(project: &Project, profiles: &[&Profile], at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>, sweeps: f64) -> Vec<Outline> {
    profiles.iter().filter_map(|profile| left_of(project, profile, at_hand(profile.placed.id)?, sweeps)).collect()
}

/// The same of one `profile`, its part at hand as `part`.
fn left_of(project: &Project, profile: &Profile, part: &OnTheAxis, sweeps: f64) -> Option<Outline> {
    let limits = Limits::of(project, profile.task, profile.placed, part, profile.stretch, &profile.mills, sweeps).ok()?;
    // Beside the axis, and onto it at the corners.
    let of_each = |(mill, [from, to]): (&&Tool, &[f64; 2])| {
        let radius = mill.diameter / 2.0;
        [radius, 0.0].map(|off| Pass { mill: FlatMill { radius, off }, from: *from, to: *to })
    };
    let passes: Vec<Pass> = profile.mills.iter().zip(&limits.middles).flat_map(of_each).collect();
    Some(what_is_left(&limits.fine, &limits.bar, &passes))
}
