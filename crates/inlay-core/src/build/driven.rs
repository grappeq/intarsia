//! What drives the bar where a step cuts it. The chuck turns it at its low end, and
//! holds it there while it stands: past a neck that a step above left, the neck alone
//! does. Asked of the moves of the step's own file, whatever it cuts: a part's
//! shapes, drawn ones, a facing or a profile.
//!
//! - **Past the slot of a parting off by the chuck**, and into the neck in it, the step is
//!   refused. One that cut the bar right through leaves nothing to drive it: that is refused
//!   before there is a file (`turning_tasks::parted_off`).
//! - **Past the slot of one at a part's far end** that cut the bar right through the step is
//!   refused: that piece is loose. So it is of the thin pin on it that the slot leaves next to
//!   the axis ([`Slot::loose`]). The rest of the slot is air, and the part itself is cut on.
//! - **Past the neck a lathe profile or a parting off leaves** at a held far end, and into it, it is said
//!   how thick that is, and no more: it may have been set thick for this. Of the necks
//!   that several profiles of one part leave the thinnest is said. A profile of the same
//!   part cuts its own there and is told nothing, up to where the slot of that neck ends:
//!   one that goes further turns bar that only the neck drives. So does the part's parting off
//!   there. Into the neck of that one a profile below it is told that it cuts.
//! - **Into the stem a lathe profile leaves** at its part's low end it is said the same way
//!   ([`stems`]).
//! - **A step that does not count as cut left none of these** ([`super::counts`]): asked
//!   only where something would be said for it, or a step refused.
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

use super::counts::Counted;
use super::lathe::{by_the_box, far_necks, hundredth, parting::LAST, AtHand, FarNeck};
use super::part_off::SLOT;
use super::turning_tasks::{part_of, End, OnTheAxis, PartOff, SAME_PLACE};
use super::{num, Built};
use crate::gcode::Segment;
use crate::geom::length;
use crate::parts::Parts;
use crate::project::{Project, Task};

/// How high a slice of a tapered tool is, mm: it counts as wide as at its top.
const SLICE: f64 = 0.02;
/// How near the lowest place of a move is looked for, mm along it.
const FOUND: f64 = 0.001;

/// The file `built` of step `index`, with what is to be said of it, or why it is not
/// given. `parts` holds the parts as the bar first lies, and `not_run` the steps above that
/// the list found not to count as cut.
pub(super) fn checked(project: &Project, index: usize, mut built: Built, parts: &Parts, not_run: &[usize]) -> Result<Built, Vec<String>> {
    let above = || project.steps[..index].iter().filter(|above| !project.is_suppressed(above));
    // On the bed the steps that turn the bar are refused (`NEEDS_THE_AXIS`), and leave no neck.
    if !project.base.held.on_axis() || !above().any(|above| above.task.cuts_while_turning()) {
        return Ok(built);
    }
    let hand = AtHand::above(project, index, parts, None);
    let at_hand = |id: u32| hand.get(id);
    let counted = Counted { project, parts, not_cut: not_run };
    let sweeps = sweeps(project);
    let cuts = Cuts::of(&built);
    for (at, above) in project.steps[..index].iter().enumerate() {
        let Task::PartOff(off) = &above.task else { continue };
        let Some(slot) = slot(project, off, &at_hand) else { continue };
        if off.end == End::Far {
            let past = || cuts.come_into([slot.to, f64::INFINITY], sweeps) || cuts.come_into([slot.loose, slot.to], LAST);
            if off.goes_through() && past() && counted.may_have_cut(at) {
                return Err(vec![format!("\"{}\" above cuts the bar through, and this step cuts past its slot: that piece is loose. Move this step above it.", above.name)]);
            }
            continue;
        }
        let [from, low] = [slot.from, slot.to];
        let there = if cuts.come_into([low, f64::INFINITY], sweeps) {
            "cuts there"
        } else if cuts.come_into([from, low], off.neck / 2.0) {
            "cuts into it"
        } else {
            continue;
        };
        if !counted.may_have_cut(at) {
            continue;
        }
        return Err(vec![format!("\"{}\" above leaves only a neck to drive the bar past its slot, and this step {there}: move this step above it.", above.name)]);
    }
    let said = said_of(&counted, index, &cuts, &at_hand);
    built.warnings.extend(said);
    Ok(built)
}

/// The file `built` of step `index`, which [`checked`] gave with none of the files above
/// it `not_run`, with what is said of necks and stems where those do not count as cut. None
/// where that is the same.
pub(super) fn said_again(project: &Project, index: usize, built: &Built, parts: &Parts, not_run: &[usize]) -> Option<Built> {
    let hand = AtHand::above(project, index, parts, None);
    let said = |not_run: &[usize]| said_of(&Counted { project, parts, not_cut: not_run }, index, &Cuts::of(built), &|id| hand.get(id));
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
fn said_of<'p>(counted: &Counted, index: usize, cuts: &Cuts, at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>) -> Vec<String> {
    let mut said = past_necks(counted, index, cuts, at_hand);
    said.extend(stems::into_stems(counted, index, cuts, at_hand));
    said
}

/// What is said of the `cuts` of step `index` into and past the necks that the profiles
/// and the partings off above it leave at a held far end.
fn past_necks<'p>(counted: &Counted, index: usize, cuts: &Cuts, at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>) -> Vec<String> {
    let project = counted.project;
    let sweeps = sweeps(project);
    // On picked faces a profile cuts no neck of its own.
    let own = match &project.steps[index].task {
        Task::PartOff(off) if off.end == End::Far => Some(off.model),
        task => task.all_round().map(|lathe| lathe.model),
    };
    let mut necks: Vec<FarNeck> = far_necks(counted, index, at_hand);
    let mut said = Vec::new();
    while let Some(first) = necks.first() {
        let model = first.model;
        let (mut of_one, others): (Vec<FarNeck>, Vec<FarNeck>) = necks.into_iter().partition(|neck| neck.model == model);
        necks = others;
        of_one.sort_by(|a, b| a.neck.across.total_cmp(&b.neck.across).then(b.neck.to.total_cmp(&a.neck.to)));
        said.extend(of_one_part(&At { cuts, sweeps, own: own == Some(model) }, of_one, &|neck| counted.may_have_cut(neck.at)));
    }
    said
}

/// The cuts that the necks of one part are asked of.
struct At<'a, 'b> {
    cuts: &'a Cuts<'b>,
    /// How far the bar sweeps from its axis.
    sweeps: f64,
    /// Whether they are a profile's of that same part or its parting off, which cut a neck of
    /// their own there.
    own: bool,
}

/// What is said of the necks that profiles of one part leave, the thinnest first: of those
/// that are there. Whether one `is_cut` is asked only where something would be said of one.
fn of_one_part(at: &At, mut necks: Vec<FarNeck>, is_cut: &dyn Fn(&FarNeck) -> bool) -> Option<String> {
    necks.iter().find_map(|neck| of_the_necks(at, std::slice::from_ref(neck)))?;
    necks.retain(is_cut);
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
    // A part is parted off there once: a profile below that leaves its neck as it is.
    if (!own || first.parted) && cuts.come_into([thin.from, thin.to], thin.across / 2.0) {
        Some(format!("This step cuts into the neck that \"{name}\" above leaves, {across} mm thick at {from} mm from the jaws' tips: only that neck drives the bar past it. Move this step above it."))
    } else if past || cuts.come_into([end, f64::INFINITY], sweeps) {
        Some(format!("This step cuts past the neck that \"{name}\" above leaves, {across} mm thick at {from} mm from the jaws' tips: only that neck drives the bar there. Move this step above it."))
    } else {
        None
    }
}

/// The slot of a parting off along the bar.
pub(super) struct Slot {
    pub(super) from: f64,
    pub(super) to: f64,
    /// From where on, at a part's far end, a cut right through leaves a thin pin on the bar
    /// past it: the last depth goes down beside the part alone.
    pub(super) loose: f64,
}

/// Where the slot of a parting off is; None of one whose part is not in the drawing. By the
/// box round the part where `at_hand` does not give it: no part begins before that, and none
/// ends before the first place where it may, so no cut past the slot is left out.
pub(super) fn slot<'p>(project: &Project, off: &PartOff, at_hand: &dyn Fn(u32) -> Option<&'p OnTheAxis>) -> Option<Slot> {
    let placed = part_of(project, off.model)?;
    let mill = project.tools.iter().find(|tool| Some(&tool.id) == off.tool_id.as_ref());
    let wide = mill.map_or(0.0, |mill| mill.diameter);
    let part = at_hand(placed.id);
    Some(match off.end {
        End::Chuck => {
            let low = part.map_or_else(|| placed.bounds()[0], |part| part.ends[0]);
            Slot { from: low - SLOT * wide, to: low, loose: low }
        }
        End::Far => {
            let high = part.map_or_else(|| by_the_box(placed)[1], |part| part.ends[1]);
            Slot { from: high, to: high + SLOT * wide, loose: high + wide }
        }
    })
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
        length((y.abs() - half).max(0.0), z.max(0.0))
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
