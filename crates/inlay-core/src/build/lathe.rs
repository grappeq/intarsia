//! A lathe profile ([`Lathe`]): what refuses it, what is said of the part it is to
//! turn, and its file: its roughing ([`rough`]) and its finish ([`finish`]), and
//! what is said of the bar as they leave it ([`standing`]). One on picked faces is
//! [`faces`]'s.

mod above;
mod along;
mod at_once;
mod faces;
mod finish;
mod limits;
pub(super) mod parting;
mod rough;
pub(crate) mod sides;
mod standing;
mod without_neck;

pub use self::standing::LeftStanding;
pub(crate) use self::without_neck::without_neck;
pub(super) use self::above::{by_the_box, far_necks, left_by, standing, stems, sticks_out_past, AtHand, FarNeck, Profile, Stem};
pub(super) use self::at_once::{may_take_more, Bar};
pub(super) use self::faces::{gaps_said, within};
pub(super) use self::limits::{others_within, told_apart};
pub(super) use self::standing::{said as standing_said, sticks_out};

use self::finish::Finish;
use self::limits::{far_stem, stem, Limits, STEM};
use self::rough::Rough;
use super::counts::Counted;
use super::part_off::cut_off_at;
use super::turned_path::{thousandth_up, Slowest};
use super::turning_file::{Made, Turned};
use super::turning_tasks::{flat_mills, parted_below, up, End, Lathe, OnTheAxis, SAME_PLACE};
use super::{num, Built, Means};
use crate::axis::{far_end_held, too_near_an_end};
use crate::geom::length;
use crate::lathe::{beside_the_axis, round_along, FlatMill, Outline};
use crate::model::Triangle;
use crate::parts::Parts;
use crate::project::{PlacedModel, Project, Task};
use crate::toolpath::ProgramTool;
use crate::views::Shape;

/// How far a part may reach out of the bar and still be in it, mm: more than
/// the numbers are rounded by, and no cut.
const PAST: f64 = 0.005;
/// How far off the axis the middle of a part may be and nothing is said, mm.
const OFF_THE_AXIS: f64 = 0.05;
/// A stretch no longer than this along the bar is not said by itself, mm.
const SHORT: f64 = 0.01;

/// What refuses the step that can be said without the part's triangles: its
/// mills, and where the part's `ends` along the bar are known its stretch.
pub(super) fn refusals(project: &Project, task: &Lathe, ends: Option<[f64; 2]>) -> Vec<String> {
    let mills = match flat_mills(project, &Task::Lathe(task.clone()), &task.clearing_tool_ids) {
        Ok(mills) => mills,
        Err(why) => return why,
    };
    if let Some(faces) = &task.faces {
        return faces::refusals(faces);
    }
    let Some(ends) = ends else { return Vec::new() };
    match stretch(task, ends) {
        Ok(stretch) => too_near_an_end(project, &mills, stretch, "The stretch"),
        Err(why) => vec![why],
    }
}

/// From where to where along the bar the step turns the part that reaches from
/// `ends[0]` to `ends[1]`, or why it cannot, in words.
fn stretch(task: &Lathe, ends: [f64; 2]) -> Result<[f64; 2], String> {
    stretch_of(task.from, task.to, ends)
}

/// The same of a stretch by its two ends, counted from the part's low one.
pub(super) fn stretch_of(from: Option<f64>, to: Option<f64>, ends: [f64; 2]) -> Result<[f64; 2], String> {
    let long = ends[1] - ends[0];
    let (from, to) = (from.unwrap_or(0.0), to.unwrap_or(long));
    if from >= long || to > long + SAME_PLACE {
        return Err(format!("The stretch goes from {} to {} mm, and the part is {} mm long.", num(from), num(to), hundredth(long)));
    }
    if to - from < SAME_PLACE {
        return Err(format!("The stretch begins at {} mm and ends at {} mm: it has to end further from the part's low end than it begins.", num(from), num(to)));
    }
    Ok([ends[0] + from, ends[0] + to.min(long)])
}

/// What refuses the step once the part `placed` is at hand as `part`, all of
/// it, or what is to be said of the stretch all the same.
pub(super) fn checked(project: &Project, task: &Lathe, placed: &PlacedModel, part: &OnTheAxis) -> Result<Vec<String>, Vec<String>> {
    let mut errors = refusals(project, task, Some(part.ends));
    let Ok([from, to]) = stretch(task, part.ends) else { return Err(errors) };
    // The stretches of it that are round and those that are not.
    let within = |round: bool| {
        let all = round_along(&part.triangles, &part.outline).into_iter().filter(move |one| one.round == round);
        all.map(|one| [one.from.max(from), one.to.min(to)]).filter(|[a, b]| b - a > SHORT).collect::<Vec<_>>()
    };
    let off = beside_the_axis(&part.triangles, from, to);
    if within(true).is_empty() {
        let off = off.filter(|off| *off > SAME_PLACE);
        errors.push(match off {
            Some(off) => format!("Nothing of the stretch is round about the bar's axis: the middle of \"{}\" lies {} mm off it. Place the part on the axis.", placed.name, hundredth(off)),
            None => "Nothing of the stretch is round about the bar's axis: there is nothing to turn.".to_string(),
        });
    }
    errors.extend(out_of_the_bar(project, placed, &part.triangles, [from, to]));
    if !errors.is_empty() {
        return Err(errors);
    }
    let places: Vec<String> = within(false).into_iter().map(|[a, b]| format!("{} to {}", hundredth(a - part.ends[0]), hundredth(b - part.ends[0]))).collect();
    let off = off.filter(|off| *off > OFF_THE_AXIS).map(|off| format!("The middle of \"{}\" lies {} mm off the bar's axis: it comes out that much thicker.", placed.name, hundredth(off)));
    let not_round = (!places.is_empty()).then(|| format!("Not round from {} mm: turned to the circle its corners sweep.", places.join(" and from ")));
    Ok(off.into_iter().chain(not_round).collect())
}

#[cfg(test)]
thread_local! {
    /// Whether the tests of the roughing build it without the finish.
    pub(super) static ROUGH_ALONE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Whether the finish takes at once whatever stands, as it did before [`at_once`].
    pub(super) static ALL_AT_ONCE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Whether the finish counts no ridges in what stands, as it did before [`Bar`].
    pub(super) static NO_RIDGES: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether a stretch that ends at `to` goes to the part's far `end`.
fn at_the_end(to: f64, end: f64) -> bool {
    end - to < SAME_PLACE
}

/// Builds the step of the part `placed`, at hand as `part`: every reason it is not
/// cut. `parts` holds those of the steps above it, and `not_run` which of them, and which
/// parting off below it ([`covered`]), the list found not to count as cut.
pub(super) fn built(project: &Project, index: usize, task: &Lathe, placed: &PlacedModel, part: &OnTheAxis, parts: &Parts, not_run: &[usize]) -> Result<Built, Vec<String>> {
    if let Some(faces) = &task.faces {
        return faces::built(project, index, task, faces, placed, parts);
    }
    let MadeAlone { turned, mut of_it, left, free } = made(project, index, task, placed, part, not_run)?;
    let others = AtHand::above(project, index, parts, Some(placed.id));
    let at_hand = |id: u32| if id == placed.id { Some(part) } else { others.get(id) };
    let counted = Counted { project, parts, not_cut: not_run };
    of_it.warnings.extend(bends(&counted, index, &at_hand, free.map(|_| placed.name.as_str()), free, vec![left], turned.sweeps()));
    turned.built(of_it)
}

/// How far the bar sticks out past where it is thin, once step `index` left of it what `left` says
/// besides the profiles and the threads above it: see [`sticks_out`]. The step turns away all past
/// `free`, where the part `name` ends. The bar sweeps `sweeps` from its axis.
pub(super) fn bends<'p>(counted: &Counted, index: usize, at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>, name: Option<&str>, free: Option<f64>, left: Vec<Outline>, sweeps: f64) -> Option<String> {
    let project = counted.project;
    let profiles = standing(counted, index, at_hand);
    let threads = super::bar_thread::above(project, index, counted.parts, at_hand);
    let [long, ..] = crate::views::size_of(project);
    // At a held far end the bar is free all the same where a step above cut it through.
    let freed = cut_off_at(counted, index, at_hand);
    let ends = freed.map_or(long, |(end, _)| long.min(end));
    sticks_out_past(&profiles, &threads, counted, ends.min(free.unwrap_or(f64::INFINITY)), |cut, threads, ends| {
        let mut lefts = above::left_by(project, cut, at_hand, sweeps);
        lefts.extend(threads.iter().map(|(_, left)| left.clone()));
        lefts.extend(left.iter().cloned());
        sticks_out(project, name, &lefts, ends, freed.map(|(_, by)| by))
    })
}

/// What a profile comes to by itself, before what the steps above it make of it is said:
/// they change nothing of its moves.
struct MadeAlone<'a> {
    turned: Turned<'a>,
    of_it: Made,
    /// The bar as it leaves it, and where the bar then ends, where it turns away all past
    /// a free end.
    left: Outline,
    free: Option<f64>,
}

/// Makes the moves of the step: see [`MadeAlone`]. They hang on nothing of `not_run`.
fn made<'a>(project: &'a Project, index: usize, task: &Lathe, placed: &PlacedModel, part: &OnTheAxis, not_run: &[usize]) -> Result<MadeAlone<'a>, Vec<String>> {
    let mut warnings = checked(project, task, placed, part)?;
    let stretch = stretch(task, part.ends).map_err(|why| vec![why])?;
    let turned = Turned::of(project, index)?;
    let (mills, said, mut notes) = turned.mills(&task.clearing_tool_ids)?;
    warnings.extend(said);
    let tools: Vec<&crate::tools::Tool> = mills.iter().map(|(tool, _)| *tool).collect();
    let limits = Limits::of(project, task, placed, part, stretch, &tools, turned.sweeps())?;

    // The bar as it was: what a step above took of it is cut again, in air. That
    // it was made is not known here.
    let mut bar = Bar::of(limits.bar.clone());
    let mut path = turned.path(limits.free.unwrap_or(f64::INFINITY))?;
    let mut used: Vec<ProgramTool> = Vec::new();
    let mut waste_takes = 0.0;
    let mut finishing: Vec<(&str, f64)> = Vec::new();
    for ((tool, cutting), middles) in mills.iter().zip(&limits.middles) {
        let number = project.machine.first_tool + used.len() as u32;
        let mill = FlatMill { radius: tool.diameter / 2.0, off: thousandth_up(tool.diameter / 2.0) };
        let ridge = task.ridge.max(task.allowance / 2.0);
        let rough = Rough { mill, cutting, limits: &limits, middles: *middles, ridge };
        let finish = Finish { mill, cutting, limits: &limits, middles: *middles, ridge: task.ridge, rough: ridge, first: used.is_empty(), advances: Default::default() };
        // Roughing and finish one after the other, so that no mill is put in twice.
        let roughs = rough.finds_any(&bar.left);
        if !roughs && finish.planned(&bar.left).is_none() {
            notes.push(format!("\"{}\" finds nothing left to cut.", tool.name));
            continue;
        }
        path.start(number, tool, cutting, mill.off);
        used.push(ProgramTool { number, tool: (*tool).clone() });
        if roughs {
            let before = path.past();
            bar = rough.cut(&mut path, bar);
            waste_takes += path.past() - before;
        }
        #[cfg(test)]
        if ROUGH_ALONE.get() {
            continue;
        }
        if let Some(planned) = finish.planned(&bar.left) {
            bar = finish.cut(&mut path, &planned, bar);
            finishing.push((&tool.name, cutting.stepdown));
        }
    }
    let left = bar.left;
    if used.is_empty() {
        return Err(vec!["There is nothing to turn: the bar is no thicker than the part over the stretch.".to_string()]);
    }
    warnings.extend(may_take_more(task.allowance, finishing.into_iter()));
    // Past the part's own end at a free one, not that of the box round its box.
    let means = Means { to_the_axis: limits.free.map(|end| [end, f64::INFINITY]), through: None, neck: None };
    let (moves, slowest) = path.finish();
    notes.extend(slowest.as_ref().map(slowest_said));
    let widest = tools.iter().map(|tool| tool.diameter).fold(0.0, f64::max);
    if let Some(waste) = limits.free.map(|end| limits.long - end).filter(|waste| *waste > 2.0 * widest) {
        notes.push(format!("{} mm of bar past \"{}\" is turned away, in about {} minutes: a shorter bar saves them.", hundredth(waste), placed.name, num(waste_takes.ceil())));
    }
    let mut left_standing = standing::left_standing(&limits, &left, stretch, part.ends);
    left_standing.extend(covered(project, index, task, part, at_the_end(stretch[1], part.ends[1]), not_run).into_iter().filter_map(|[from, to]| standing::covered(&part.outline, &left, [from.max(stretch[0]), to.min(stretch[1])], part.ends[0])));
    left_standing.sort_by(|a, b| a.from.total_cmp(&b.from));
    warnings.extend(standing::said(&left_standing, tools.len(), None));
    let of_it = Made { tools: used, moves, slowest, before: Vec::new(), warnings, notes, left_standing, parted: None, means, as_laid: false, bar_turns: Vec::new() };
    Ok(MadeAlone { turned, of_it, left, free: limits.free })
}

/// Where along the bar the part lies inside a stem of the step that is as thick as any is at
/// the least ([`STEM`]) and not as the part makes it: at the low end and at a held far one, and
/// at neither where a parting off below clears that end: one that does says itself what its neck
/// covers. One that does not count as cut clears nothing: the list says which, among those
/// `not_run`. A stem of half the part's thickness is every profile's, and is not counted. The
/// step's stretch goes `to_the_end` of the part, or keeps that least alone at the far one.
fn covered(project: &Project, index: usize, task: &Lathe, part: &OnTheAxis, to_the_end: bool, not_run: &[usize]) -> Vec<[f64; 2]> {
    let widest = task.clearing_tool_ids.iter().filter_map(|id| project.tools.iter().find(|tool| tool.id == *id)).map(|tool| tool.diameter).fold(0.0, f64::max);
    let is_the_least = |[at, radius]: [f64; 2], end: End| (radius <= STEM / 2.0 && !parted_below(project, index, task.model, end, not_run)).then_some(at);
    let low = is_the_least(stem(part, End::Chuck, STEM, widest), End::Chuck).map(|to| [part.ends[0], to]);
    let high = far_end_held(project).then(|| is_the_least(far_stem(part, to_the_end, widest), End::Far)).flatten().map(|from| [from, part.ends[1]]);
    low.into_iter().chain(high).collect()
}

/// The slowest cut in words.
pub(super) fn slowest_said(slowest: &Slowest) -> String {
    let share = num((slowest.share * 1000.0).round() / 10.0);
    let but = if slowest.but_the_axis { "But for those next to the axis, the" } else { "The" };
    format!("{but} slowest cut passes \"{}\" at {} mm/min, {share} % of its feed of {}.", slowest.tool, num(slowest.speed.round()), num(slowest.feed))
}

/// Where the part reaches the furthest out of the bar over the stretch, in
/// words. None where it is within it.
pub(super) fn out_of_the_bar(project: &Project, placed: &PlacedModel, triangles: &[Triangle], [from, to]: [f64; 2]) -> Option<String> {
    let bar = Shape::of(project)?;
    let [long, ..] = crate::views::size_of(project);
    let past = |[x, y, z]: [f64; 3]| {
        let across = match bar {
            Shape::Round { diameter } => length(y, z) - diameter / 2.0,
            Shape::Rectangular { deep, thick } => (y.abs() - deep / 2.0).max(z.abs() - thick / 2.0),
        };
        across.max(-x).max(x - long)
    };
    // How far out is greatest at a corner of what of a triangle is in the
    // stretch: each way out grows evenly or faster.
    let out: Vec<[f64; 2]> = triangles.iter().flat_map(|t| cut_to(t, from, to)).map(|p| [past(p), p[0]]).filter(|[by, _]| *by > PAST).collect();
    let most = out.iter().map(|[by, _]| *by).reduce(f64::max)?;
    // The first place it is that far out, whatever the numbers are rounded by.
    let at = out.iter().filter(|[by, _]| *by > most - 1e-6).map(|[_, x]| *x).fold(f64::INFINITY, f64::min);
    Some(format!("\"{}\" reaches {} mm out of the bar, {} mm from the jaws' tips. Place the part inside the bar, or take a thicker one.", placed.name, up(most), hundredth(at)))
}

/// The corners of what of a triangle lies from `from` to `to` along the bar.
fn cut_to(t: &Triangle, from: f64, to: f64) -> Vec<[f64; 3]> {
    let mut out: Vec<[f64; 3]> = t.iter().filter(|p| (from..=to).contains(&p[0])).copied().collect();
    for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
        for x in [from, to] {
            if (a[0] < x) != (b[0] < x) {
                let share = (x - a[0]) / (b[0] - a[0]);
                out.push([x, a[1] + (b[1] - a[1]) * share, a[2] + (b[2] - a[2]) * share]);
            }
        }
    }
    out
}

pub(super) fn hundredth(value: f64) -> String {
    num((value * 100.0).round() / 100.0 + 0.0)
}
