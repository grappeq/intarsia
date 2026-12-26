//! What drives the bar where a step cuts it. The chuck turns it at its low end, and
//! holds it there while it stands: past a neck that a step above left, the neck alone
//! does. Asked of the moves of the step's own file, whatever it cuts: a part's
//! shapes, drawn ones, a facing or a profile.
//!
//! - **Past the slot of a parting off**, and into the neck in it, the step is refused.
//!   One that cut the bar right through leaves nothing to drive it: that is refused
//!   before there is a file (`turning_tasks::parted_off`).
//! - **Past the neck a lathe profile leaves** at a held far end, and into it, it is said
//!   how thick that is, and no more: it may have been set thick for this. Of the necks
//!   that several profiles of one part leave the thinnest is said, of those that are there:
//!   not one whose profile is refused for its moves, or whose file is not to be run. Where
//!   none is there it is said of them all the same ([`of_one_part`]). A profile of the same
//!   part cuts its own there and is told nothing, up to where the slot of that neck ends:
//!   one that goes further turns bar that only the neck drives.
//! - **Into the stem a lathe profile leaves** at its part's low end it is said the same way
//!   ([`stems`]).
//! - **Over the slot and above the neck** there is no material, and a cut there is none.
//!
//! What a cut takes is what the tool sweeps from its underside up, as wide as it is at
//! each height: a V bit counts with its flank and not with its full width. The bar past
//! a neck is taken as wide as it was, for how far it was turned down is not known here.
//!
//! Where the slot and the neck are is told from the triangles of the parts that the steps
//! above turn, with which every step below them is built ([`crate::parts::wanted_by`]).

mod goes_on;
mod stems;

use super::lathe::{far_necks, hundredth, AtHand, FarNeck};
use super::part_off::SLOT;
use super::turning_tasks::{part_of, OnTheAxis, PartOff, SAME_PLACE};
use super::{num, Built};
use crate::gcode::Segment;
use crate::parts::Parts;
use crate::project::{Project, Task};

/// How high a slice of a tapered tool is, mm: it counts as wide as at its top.
const SLICE: f64 = 0.02;
/// How near the lowest place of a move is looked for, mm along it.
const FOUND: f64 = 0.001;

/// The file `built` of step `index`, with what is to be said of it, or why it is not
/// given. `parts` holds the parts as the bar first lies, and `not_run` the steps above whose
/// files are not to be run.
pub(super) fn checked(project: &Project, index: usize, mut built: Built, parts: &Parts, not_run: &[usize]) -> Result<Built, Vec<String>> {
    let above = || project.steps[..index].iter().filter(|above| !project.is_suppressed(above));
    // On the bed the steps that turn the bar are refused (`NEEDS_THE_AXIS`), and leave no neck.
    if !project.base.held.on_axis() || !above().any(|above| above.task.cuts_while_turning()) {
        return Ok(built);
    }
    let hand = AtHand::above(project, index, parts, None);
    let at_hand = |id: u32| hand.get(id);
    let sweeps = sweeps(project);
    let cuts = Cuts::of(&built);
    for above in above() {
        let Task::PartOff(off) = &above.task else { continue };
        let Some([from, low]) = slot(project, off, &at_hand) else { continue };
        let there = if cuts.come_into([low, f64::INFINITY], sweeps) {
            "cuts there"
        } else if cuts.come_into([from, low], off.neck / 2.0) {
            "cuts into it"
        } else {
            continue;
        };
        return Err(vec![format!("\"{}\" above leaves only a neck to drive the bar past its slot, and this step {there}: move this step above it.", above.name)]);
    }
    let said = said_of(project, index, &cuts, &at_hand, not_run);
    built.warnings.extend(said);
    Ok(built)
}

/// The file `built` of step `index`, which [`checked`] gave with none of the files above
/// it `not_run`, with what is said of necks where those are not to be run. None where that
/// is the same.
pub(super) fn said_again(project: &Project, index: usize, built: &Built, parts: &Parts, not_run: &[usize]) -> Option<Built> {
    let hand = AtHand::above(project, index, parts, None);
    let said = |not_run: &[usize]| said_of(project, index, &Cuts::of(built), &|id| hand.get(id), not_run);
    let (was, now) = (said(&[]), said(not_run));
    if was == now {
        return None;
    }
    let mut again = built.clone();
    again.warnings.retain(|line| !was.contains(line));
    again.warnings.extend(now);
    Some(again)
}

/// How far the bar sweeps from its axis.
fn sweeps(project: &Project) -> f64 {
    crate::axis::InFile::of(project).ok().flatten().map_or(f64::INFINITY, |file| file.sweeps())
}

/// What is said of the `cuts` of step `index`: of necks, then of stems.
fn said_of<'p>(project: &Project, index: usize, cuts: &Cuts, at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>, not_run: &[usize]) -> Vec<String> {
    let mut said = past_necks(project, index, cuts, at_hand, not_run);
    said.extend(stems::into_stems(project, index, cuts, at_hand, not_run));
    said
}

/// What is said of the `cuts` of step `index` into and past the necks that the profiles
/// above it leave at a held far end.
fn past_necks<'p>(project: &Project, index: usize, cuts: &Cuts, at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>, not_run: &[usize]) -> Vec<String> {
    let sweeps = sweeps(project);
    let own = match &project.steps[index].task {
        Task::Lathe(lathe) => Some(lathe.model),
        _ => None,
    };
    let mut necks: Vec<FarNeck> = far_necks(project, index, at_hand);
    let mut said = Vec::new();
    while let Some(first) = necks.first() {
        let model = first.model;
        let (mut of_one, others): (Vec<FarNeck>, Vec<FarNeck>) = necks.into_iter().partition(|neck| neck.model == model);
        necks = others;
        of_one.sort_by(|a, b| a.neck.across.total_cmp(&b.neck.across).then(b.neck.to.total_cmp(&a.neck.to)));
        said.extend(of_one_part(&At { cuts, sweeps, own: own == Some(model) }, of_one, &|neck| neck.is_cut(project, at_hand), not_run));
    }
    said
}

/// The cuts that the necks of one part are asked of.
struct At<'a, 'b> {
    cuts: &'a Cuts<'b>,
    /// How far the bar sweeps from its axis.
    sweeps: f64,
    /// Whether they are a profile's of that same part, which cuts its own neck there.
    own: bool,
}

/// What is said of the necks that profiles of one part leave, the thinnest first: of those
/// that are there. Whether one `is_cut` is asked only where something would be said of one
/// of several.
fn of_one_part(at: &At, mut necks: Vec<FarNeck>, is_cut: &dyn Fn(&FarNeck) -> bool, not_run: &[usize]) -> Option<String> {
    if necks.len() > 1 {
        necks.iter().find_map(|neck| of_the_necks(at, std::slice::from_ref(neck)))?;
        // With no file for any of them, or none to be run, more is said and not less.
        let cut: Vec<bool> = necks.iter().map(is_cut).collect();
        if cut.contains(&true) {
            let mut cut = cut.into_iter();
            necks.retain(|_| cut.next().unwrap_or(true));
        }
        if necks.iter().any(|neck| !neck.is_among(not_run)) {
            necks.retain(|neck| !neck.is_among(not_run));
        } else {
            // A thicker neck may be found wrong only because the thinner was cut, and stands
            // as asked without it: the thinnest is left out first, and said if no other is.
            return (1..necks.len()).chain([0]).find_map(|from| of_the_necks(at, &necks[from..]));
        }
    }
    of_the_necks(at, &necks)
}

/// What is said of cuts that come into or past the necks that profiles of one part leave,
/// the thinnest first.
fn of_the_necks(&At { cuts, sweeps, own }: &At, necks: &[FarNeck]) -> Option<String> {
    let (first, others) = necks.split_first()?;
    let (name, thin) = (first.name, first.neck);
    // Past the thinnest the bar stands as thick as a wider slot left it, then whole.
    let mut end = thin.to;
    let mut past = false;
    for FarNeck { neck, .. } in others {
        if neck.to > end {
            past |= cuts.come_into([end, neck.to], neck.across / 2.0);
            end = neck.to;
        }
    }
    let (across, from) = (num(thin.across), hundredth(thin.from));
    if !own && cuts.come_into([thin.from, thin.to], thin.across / 2.0) {
        Some(format!("This step cuts into the neck that \"{name}\" above leaves, {across} mm thick at {from} mm from the bar's end in the chuck: only that neck drives the bar past it. Move this step above it."))
    } else if past || cuts.come_into([end, f64::INFINITY], sweeps) {
        Some(format!("This step cuts past the neck that \"{name}\" above leaves, {across} mm thick at {from} mm from the bar's end in the chuck: only that neck drives the bar there. Move this step above it."))
    } else {
        None
    }
}

/// From where to where along the bar the slot of a parting off is; None of one whose
/// part is not in the drawing. By the box round the part where `at_hand` does not give
/// it: no part begins before that, so no cut past the slot is left out.
pub(super) fn slot<'p>(project: &Project, off: &PartOff, at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>) -> Option<[f64; 2]> {
    let placed = part_of(project, off.model)?;
    let low = at_hand(placed.id).map_or_else(|| placed.bounds()[0], |part| part.ends[0]);
    let mill = project.tools.iter().find(|tool| Some(&tool.id) == off.tool_id.as_ref());
    Some([low - SLOT * mill.map_or(0.0, |mill| mill.diameter), low])
}

/// The cuts of a file, with the Y and the Z of the bar's axis in it.
pub(super) struct Cuts<'a> {
    pub(super) axis: [f64; 2],
    pub(super) built: &'a Built,
}

impl<'a> Cuts<'a> {
    fn of(built: &'a Built) -> Cuts<'a> {
        Cuts { axis: [built.stock.height / 2.0, -built.stock.thickness / 2.0], built }
    }

    /// Whether a cut comes nearer the axis than `radius` anywhere from `from` to `to`
    /// along the bar, at any angle of it.
    pub(super) fn come_into(&self, [from, to]: [f64; 2], radius: f64) -> bool {
        let over = [from + SAME_PLACE, to - SAME_PLACE];
        let radius = radius - SAME_PLACE;
        over[0] < over[1] && self.built.interpreted.segments.iter().filter(|s| !s.rapid).any(|s| self.comes_into(s, over, radius))
    }

    fn comes_into(&self, s: &Segment, over: [f64; 2], radius: f64) -> bool {
        let [y, z] = self.axis;
        let ends = [s.from, s.to].map(|p| [p[0], p[1] - y, p[2] - z]);
        // Of the tool, what is higher than that over its tip is clear of it.
        let high = radius - ends[0][2].min(ends[1][2]);
        if high <= 0.0 {
            return false;
        }
        let Some(tool) = self.built.program.tools.iter().find(|tool| tool.number == s.tool) else { return true };
        let profile = tool.tool.profile();
        let widest = profile.radius_at(high);
        if ends[0][0].max(ends[1][0]) + widest <= over[0] || ends[0][0].min(ends[1][0]) - widest >= over[1] {
            return false;
        }
        // The tool in slices, each a flat end mill of its own.
        let tapers = high.min(profile.height(profile.radius).unwrap_or(0.0));
        let slices = (tapers / SLICE).ceil().max(1.0) as usize;
        (0..slices).any(|k| {
            let up = k as f64 * SLICE;
            let wide = profile.radius_at(up + SLICE);
            nearest(ends.map(|[x, y, z]| [x, y, z + up]), over, wide).is_some_and(|near| near < radius)
        })
    }
}

/// How near the axis a flat end mill, `wide` from its middle to its edge, comes over a
/// stretch of the bar as it goes from one place to another, both counted from the axis.
/// None where it is not over it.
fn nearest([a, b]: [[f64; 3]; 2], over: [f64; 2], wide: f64) -> Option<f64> {
    let at = |t: f64| [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t);
    // The part of the way on which it is over the stretch.
    let (mut from, mut to) = (0.0, 1.0);
    let along = b[0] - a[0];
    for (limit, way) in [(over[0] - wide, 1.0), (over[1] + wide, -1.0)] {
        // Where way * (x - limit) is above 0.
        let (is, grows) = (way * (a[0] - limit), way * along);
        if grows == 0.0 {
            if is <= 0.0 {
                return None;
            }
        } else if grows > 0.0 {
            from = f64::max(from, -is / grows);
        } else {
            to = f64::min(to, -is / grows);
        }
    }
    if from > to {
        return None;
    }
    let near = |t: f64| {
        let [x, y, z] = at(t);
        let beside = (over[0] - x).max(x - over[1]).max(0.0);
        let half = (wide * wide - beside * beside).max(0.0).sqrt();
        (y.abs() - half).max(0.0).hypot(z.max(0.0))
    };
    // It bows down between the ends of the way at the most: its lowest is closed in on.
    let least = near(from).min(near(to));
    let long = (0..3).map(|k| (b[k] - a[k]).powi(2)).sum::<f64>().sqrt();
    while (to - from) * long > FOUND {
        let third = (to - from) / 3.0;
        if near(from + third) <= near(to - third) {
            to -= third;
        } else {
            from += third;
        }
    }
    Some(least.min(near((from + to) / 2.0)))
}
