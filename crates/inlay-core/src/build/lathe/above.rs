//! The lathe profiles above a step that give a file, and the bar as they leave it: how
//! far it sticks out, its necks at held far ends. A step's own path counts from the bar
//! as it was, and does not see them.
//!
//! Whether one above gives a file is asked in one place, [`standing`], without making its
//! moves: a refused one leaves nothing. What refuses it only once its moves are made (a bit
//! too short, a holder that would hit, more travel than there is) is not seen there, and
//! such a one counts as cut. That makes the steps below say more and never less but in two
//! places, and there its file is asked for ([`Profile::gives_a_file`]), where the answer
//! changes what is said: where the bar ends ([`sticks_out_past`]), and which of the necks
//! of one part is there ([`FarNeck`]). One whose file is not to be run, as only the list
//! finds once it has cut the stock with it, gives none in the same two places: the list
//! names those, by their places in it, as `not_run` (`timeline::not_run`).
//! Where a profile cut the bar to is told from its part's
//! triangles: every step below one that turns the bar is given those parts
//! ([`crate::parts::wanted_by`], [`AtHand`]). One that is not at hand all the same is taken
//! as in order, and by the box round it: its neck then begins at the first place where
//! the part may end, and the bar ends at the last one.

use super::super::driven::slot;
use super::super::turning_file::Turned;
use super::super::turning_tasks::{part_of, square, Lathe, OnTheAxis, SAME_PLACE};
use super::super::Neck;
use super::limits::{comes_to, in_the_way, stem, Limits, Reaches};
use super::{at_the_end, checked, file_given, stretch};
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
    at: usize,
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
pub(in super::super) fn standing<'a, 'p>(project: &'a Project, index: usize, at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>) -> Vec<Profile<'a>> {
    (0..index).filter_map(|at| of(project, at, at_hand)).collect()
}

fn of<'a, 'p>(project: &'a Project, at: usize, at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>) -> Option<Profile<'a>> {
    let step = &project.steps[at];
    let Task::Lathe(task) = &step.task else { return None };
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
    (!refused && !profile.past_a_parting_off(project, at, at_hand)).then_some(profile)
}

/// Where along the bar a part begins by the box round its box, and the first and the last
/// place where it may end: it comes to each side of its own box, but not to the corners.
fn by_the_box(placed: &PlacedModel) -> [f64; 3] {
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
    fn past_a_parting_off<'p>(&self, project: &Project, at: usize, at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>) -> bool {
        let furthest = self.furthest();
        project.steps[..at].iter().filter(|above| !project.is_suppressed(above)).any(|above| {
            let Task::PartOff(off) = &above.task else { return false };
            slot(project, off, at_hand).is_some_and(|[from, low]| furthest > low + SAME_PLACE || (furthest > from + SAME_PLACE && self.task.neck < off.neck - 2.0 * SAME_PLACE))
        })
    }

    /// Whether its step gives a file, all that is asked of the moves with it
    /// ([`file_given`]), and that it is not among those `not_run`. None is given of a part
    /// that is not at hand.
    fn gives_a_file<'p>(&self, project: &Project, at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>, not_run: &[usize]) -> bool {
        !not_run.contains(&self.at) && at_hand(self.placed.id).is_some_and(|part| file_given::given(project, self.at, self.task, self.placed, part))
    }

    /// The neck it leaves at a held far end, up to where the slot it is cut in ends;
    /// None where it cuts none there.
    fn neck(&self, project: &Project) -> Option<Neck> {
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
    profile: Profile<'a>,
}

impl FarNeck<'_> {
    /// Whether its profile gives a file: [`Profile::gives_a_file`].
    pub(in super::super) fn is_cut<'p>(&self, project: &Project, at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>) -> bool {
        self.profile.gives_a_file(project, at_hand, &[])
    }

    /// Whether the step that leaves it is among those at `places` in the list.
    pub(in super::super) fn is_among(&self, places: &[usize]) -> bool {
        places.contains(&self.profile.at)
    }
}

/// The necks that the profiles above step `index` leave at held far ends, in the order
/// of the list. Whether each is cut is asked with [`FarNeck::is_cut`].
pub(in super::super) fn far_necks<'a, 'p>(project: &'a Project, index: usize, at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>) -> Vec<FarNeck<'a>> {
    let profiles = standing(project, index, at_hand).into_iter();
    profiles.filter_map(|profile| Some(FarNeck { name: profile.name, model: profile.task.model, neck: profile.neck(project)?, profile })).collect()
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
    profile: Profile<'a>,
}

impl LowStem<'_> {
    /// Whether its profile gives a file and is not among those `not_run`:
    /// [`Profile::gives_a_file`].
    pub(in super::super) fn is_cut<'p>(&self, project: &Project, at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>, not_run: &[usize]) -> bool {
        self.profile.gives_a_file(project, at_hand, not_run)
    }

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
pub(in super::super) fn low_stems<'a, 'p>(project: &'a Project, index: usize, at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>) -> Vec<LowStem<'a>> {
    let sweeps = crate::axis::InFile::of(project).ok().flatten().map_or(f64::INFINITY, |file| file.sweeps());
    let of = |profile: Profile<'a>| {
        let part = at_hand(profile.placed.id)?;
        let to = part.ends[0];
        let [held, radius] = stem(part, profile.task.neck, profile.widest());
        let edges = profile.mills.iter().zip(&profile.reaches.middles).map(|(mill, [low, _])| low - mill.diameter / 2.0);
        let from = edges.fold(f64::INFINITY, f64::min);
        let cut = profile.stretch[0] - to < SAME_PLACE && from < to - SAME_PLACE && radius < sweeps;
        cut.then_some(LowStem { name: profile.name, model: profile.task.model, from, to, held, least: 2.0 * radius, sweeps, profile })
    };
    standing(project, index, at_hand).into_iter().filter_map(of).collect()
}

/// What is `said` of a bar that ends where it does below the `profiles`: where one turned
/// away all that was past its part's free end, or at `end`. Of a longer bar no less is said
/// than of a shorter one. So where nothing is of the longest no more is asked, and else
/// whether a profile gives a file is, the one that leaves the shortest bar first.
pub(in super::super) fn sticks_out_past<'p>(project: &Project, profiles: &[Profile], at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>, not_run: &[usize], end: f64, said: impl Fn(f64) -> Option<String>) -> Option<String> {
    let of_the_longest = said(end)?;
    let mut shorter: Vec<(f64, &Profile)> = profiles.iter().filter_map(|profile| Some((profile.bar_to.filter(|to| *to < end)?, profile))).collect();
    shorter.sort_by(|a, b| a.0.total_cmp(&b.0));
    match shorter.into_iter().find(|(_, profile)| profile.gives_a_file(project, at_hand, not_run)) {
        Some((to, _)) => said(to),
        None => Some(of_the_longest),
    }
}

/// What each of the `profiles` whose part is at hand leaves of the bar, which sweeps
/// `sweeps` from its axis.
pub(super) fn left_by<'p>(project: &Project, profiles: &[Profile], at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>, sweeps: f64) -> Vec<Outline> {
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
