//! A step that turns the bar in its cuts, in a list laid from the axis: its
//! stretch is cut from the round stock ([`crate::around`]) and not from the
//! view up, which is brought up anew after it, so that the steps after it meet
//! the bar as it was turned.
//!
//! - **All of the stretch goes there**, its plunges, lifts and rapids and its
//!   cuts with the bar standing as well, each at the angle the file has the bar
//!   at. A step with no cut that turns is taken as it always was, but for a lathe
//!   profile on picked faces: it turns the bar between its cuts, to many angles.
//! - **It is checked on the round stock alone**: against each part's lines
//!   ([`crate::between::round_maps`]), from how the bar stood before the step
//!   to how it stands after. The check on the view up then says what the stock
//!   holds, and not that the step cut it: no cut is checked twice. So the marks
//!   of who cut beside a view know nothing of such a step; it is named by its
//!   own [`TookRound::cut_round`] and by what it says, and the worst such cut is
//!   beside the worst of the others at the end of the list ([`WorstRound`]).
//! - **What it cut into a part it says in words**, drawn as well as tied to the
//!   model: its place is on no page of the bar.
//! - **What it asks of the part beyond what that has**, a thread's groove on a plain peg, is no cut
//!   into it ([`crate::asked::turning`]): by the step's numbers and not by its moves.
//! - In a list that is not laid from the axis there is no round stock. A cut
//!   that turns is given to the flat stock there, which says an internal error.
//!
//! A lathe profile and parting off make such cuts, and a list with either is laid
//! from the axis ([`crate::turn::laid_from_the_axis`]).

use std::collections::HashMap;
use std::rc::Rc;

use serde::Serialize;

use super::{Pass, Snapshot, StepRun, Stretch, Timeline, Window, Workpiece};
use crate::around::{self, Around, BarAngles, CutRound, RoundLeft, RoundMove, Shown, Stroke};
use crate::asked::{turning as asks, Asked};
use crate::axis::{module_of, turns_between, Angle, InFile};
use crate::build::Built;
use crate::gcode::{Interpreted, Segment};
use crate::project::Project;
use crate::sim::{self, Feeding, Holder, Least, SimProblem, ToolProfile};
use crate::tools::Tool;

/// Whether a stretch of moves is for the round stock of `stock`. `between`: whether its
/// step turns the bar between its cuts ([`turns_between`]).
fn turns(stock: &Workpiece, segments: &[Segment], between: bool) -> bool {
    around::turns_the_bar(segments, between) && stock.laid_from_the_axis()
}

/// The moves of step `index`, `segments` of the file read as `file`, as the
/// round stock takes them, and how fast the axis turns at the most, degrees a
/// minute. None where the project says no file of it.
fn moves_of(project: &Project, index: usize, segments: &[Segment], file: &Interpreted) -> Option<(Vec<RoundMove>, f64)> {
    let axis = InFile::of(project).ok()??;
    let [_, y, z] = axis.zero(crate::turn::lyings(project).get(index)?.size_in(project));
    let a_sign = module_of(project).a_sign;
    let at = |[px, py, pz]: [f64; 3]| [px, py - y, pz - z];
    let moves = segments.iter().map(|s| {
        // Every move of a file on the axis has an angle said before it: the
        // file is refused otherwise.
        let stroke = Stroke { from: at(s.from), to: at(s.to), ..around::stroke_of(s, file, a_sign)? };
        Some(RoundMove { stroke, rapid: s.rapid, feed: s.feed, tool: s.tool, line: s.line })
    });
    Some((moves.collect::<Option<Vec<_>>>()?, axis.turn_rate()))
}

/// Where along the bar a stretch can have cut, all round it.
fn along(stock: &Workpiece, segments: &[Segment], tools: &HashMap<u32, Tool>) -> Option<Window> {
    let map = &stock.map;
    let radius = tools.values().map(|tool| ToolProfile::of(tool).radius).fold(0.0, f64::max) + map.cell;
    let ends = || segments.iter().flat_map(|s| [s.from[0], s.to[0]]);
    let (low, high) = (ends().fold(f64::INFINITY, f64::min), ends().fold(f64::NEG_INFINITY, f64::max));
    let column = |x: f64| map.column_of(x).clamp(0.0, map.nx as f64);
    let (x0, x1) = (column(low - radius).floor() as usize, column(high + radius).ceil() as usize);
    (low.is_finite() && x1 > x0).then(|| Window { x0, y0: 0, w: x1 - x0, h: map.ny })
}

/// The cells of the view up that a stretch can change: as `super::swept`, and
/// of one that turns the bar, `between` its cuts too, all of them along the bar where it
/// goes.
pub(super) fn swept(stock: &Workpiece, segments: &[Segment], tools: &HashMap<u32, Tool>, between: bool) -> Option<Window> {
    if turns(stock, segments, between) { along(stock, segments, tools) } else { super::swept(&stock.map, segments, tools) }
}

/// What a stretch is cut with besides its moves.
pub(super) struct With<'a> {
    pub(super) project: &'a Project,
    pub(super) index: usize,
    pub(super) tools: &'a HashMap<u32, Tool>,
    /// How deep the stock goes as it lies.
    pub(super) thickness: f64,
    /// The file the moves are of, as it reads back.
    pub(super) file: Option<&'a Interpreted>,
    pub(super) stride: usize,
    /// The step's own file, which says how far down it means to go.
    pub(super) own: Option<&'a Built>,
}

impl With<'_> {
    /// Cuts `stock` with the stretch where it turns the bar, on its round
    /// stock. None, and nothing cut, where it does not.
    fn round(&self, stock: &mut Workpiece, segments: &[Segment], holder: Option<Holder>) -> Option<around::Ran> {
        if !turns(stock, segments, turns_between(self.project, self.index)) {
            return None;
        }
        let (moves, turn_rate) = moves_of(self.project, self.index, segments, self.file?)?;
        let mut round = stock.round_stock()?;
        let ran = around::run_meaning(&mut round.cutting(), &moves, self.tools, turn_rate, holder, self.own.and_then(|own| own.means.to_the_axis));
        stock.put_round_aside(round, self.stride);
        Some(ran)
    }

    /// [`sim::simulate_segments_held`], on the round stock where the stretch
    /// turns the bar.
    pub(super) fn cut(&self, stock: &mut Workpiece, segments: &[Segment], holder: Option<Holder>) -> (Vec<SimProblem>, Feeding, Vec<Least>) {
        match self.round(stock, segments, holder) {
            Some(ran) => (ran.problems, ran.feeding, ran.leasts),
            None => sim::simulate_segments_held(&mut stock.map, segments, self.tools, self.thickness, holder),
        }
    }

    /// [`sim::cut_ahead`], the same. What is wrong with the step is said where
    /// the list comes to it.
    pub(super) fn cut_ahead(&self, stock: &mut Workpiece, segments: &[Segment]) {
        if self.round(stock, segments, None).is_none() {
            sim::cut_ahead(&mut stock.map, segments, self.tools, self.thickness);
        }
    }
}

impl Pass<'_> {
    /// Cuts the stock with the stretch of step `index`: see [`With::cut`].
    /// `file` is the file it is of, and `own` that of the step alone. What it cuts
    /// through of a bar laid from the axis is said with the rest
    /// ([`super::cut_through`]).
    pub(super) fn cut_with(&mut self, index: usize, segments: &[Segment], tools: &HashMap<u32, Tool>, thickness: f64, [file, own]: [Option<&Built>; 2]) -> (Vec<SimProblem>, Feeding, Vec<Least>) {
        let before = self.stock.laid_from_the_axis().then(|| self.stock.clone());
        let with = With { project: self.project, index, tools, thickness, file: file.map(|file| &file.interpreted), stride: self.stride, own };
        let mut cut = with.cut(&mut self.stock, segments, crate::stick_out::holder_in(self.project));
        if let Some(before) = before {
            self.cut_through(index, &before, (segments, tools), own, &mut cut.0);
        }
        cut
    }

    /// How the bar stands before a stretch that turns it, line by line round
    /// it: for [`Pass::after_turning`]. None for any other stretch, of step `index`.
    pub(super) fn before_turning(&self, index: usize, stretch: Option<&Stretch>) -> Option<Vec<f32>> {
        let between = turns_between(self.project, index);
        let (segments, ..) = stretch.filter(|(segments, ..)| turns(&self.stock, segments, between))?;
        // Asked only where there is a part to hold it against.
        if self.checked.is_empty() || segments.is_empty() {
            return Some(Vec::new());
        }
        Some(self.stock.round_stock()?.stock().map().z.clone())
    }

    /// Takes in all that step `index` asks of its part beyond what that has, once it has cut the
    /// stock: `before` is the stock over each part before it, as [`Pass::ask`] takes it, and `round` the
    /// bar as [`Pass::before_turning`] gave it.
    pub(super) fn ask_of_its_part(&mut self, index: usize, before: &[Option<Vec<f32>>], round: Option<&[f32]>) {
        self.ask(index, before);
        self.ask_round(index, round);
    }

    /// Takes in what step `index` asks of its part while it turns the bar, once it has cut the
    /// stock, `before` as [`Pass::before_turning`] gave it: line by line round the bar, and as each
    /// side of the list sees that. Those sides' maps are of what the check hangs on, so that a list
    /// that turns to others is checked anew.
    fn ask_round(&mut self, index: usize, before: Option<&[f32]>) {
        let Some(before) = before.filter(|before| !before.is_empty()) else { return };
        let Some(groove) = crate::build::groove_asked(self.project, index, self.parts) else { return };
        let (Some(part), Some(now)) = (self.sides.round(groove.model), self.stock.round_stock()) else { return };
        let (part, now) = (part.lines(), now.stock());
        let asked = Rc::make_mut(&mut self.asked);
        asked.keep_round(groove.model, &asks::lines_asked(&groove, part, now), part, [before, &now.map().z], self.smallest);

        // The part as the bar would show it, with what was asked and without: where the two are
        // one nothing is asked, whatever the part's own map says there.
        let mut angles: Vec<Angle> = [0.0, 180.0].into_iter().filter_map(Angle::of).collect();
        for angle in crate::turn::lyings(self.project).into_iter().filter_map(|lying| lying.angle()) {
            if !angles.contains(&angle) {
                angles.push(angle);
            }
        }
        // Off the part the bar is taken as uncut.
        let uncut = Around::uncut(crate::views::Shape::of(self.project).expect("a bar on the axis"), crate::views::size_of(self.project)[0], now.map().cell);
        let lines = |asked: &[f32]| asks::as_asked(part, asked).iter().zip(&uncut.map().z).map(|(part, uncut)| if part.is_nan() { *uncut } else { part.min(*uncut) }).collect();
        let seen = |asked: &[f32]| self.stock.as_if_turned_to(lines(asked), &angles).unwrap_or_default();
        let (with, without) = (seen(asked.of_round(groove.model)), seen(&[]));
        for (with, without) in with.into_iter().zip(without) {
            let floors = with.map.z.iter().zip(&without.map.z).map(|(with, without)| if with < without { *with } else { f32::NAN }).collect();
            crate::between::asked::keep(asked, &Asked::seen(groove.model, floors), with.lying, &with.map);
        }
    }

    /// After a step that turned the bar in its cuts, `before` as
    /// [`Pass::before_turning`] gave it: what it cut into each part checked, and
    /// whether it asks the axis to turn faster than it can.
    pub(super) fn after_turning(&self, index: usize, went: &mut StepRun, before: Option<Vec<f32>>, file: Option<&Built>) {
        let Some(before) = before else { return };
        let moves = file.and_then(|file| moves_of(self.project, index, &went.segments, &file.interpreted));
        went.warnings.extend(moves.and_then(|(moves, rate)| too_fast(&moves, rate)));
        if self.checked.is_empty() {
            return;
        }
        let Some(after) = self.stock.round_stock() else { return };
        // What the step itself asked, and no other.
        let groove = crate::build::groove_asked(self.project, index, self.parts);
        let asked = groove.and_then(|groove| Some((groove.model, asks::lines_asked(&groove, self.sides.round(groove.model)?.lines(), after.stock()))));
        for (model, name, _) in self.checked {
            let Some(part) = self.sides.round(*model) else {
                went.warnings.push(not_checked(name));
                if let Some(against) = went.against.iter_mut().find(|against| against.model == *model) {
                    against.round.not_checked_round = true;
                }
                continue;
            };
            let own = asked.as_ref().filter(|(of, _)| of == model).map_or(&[][..], |(_, lines)| lines);
            let Some(cut) = around::cut_into(&asks::as_asked(part.lines(), own), &before, after.stock(), self.smallest) else { continue };
            went.warnings.push(cut.said(name));
            if let Some(against) = went.against.iter_mut().find(|against| against.model == *model) {
                against.round.cut_round = Some(cut);
            }
        }
    }

    /// `snapshot`, of the stock after step `index`, with the bar seen round.
    pub(super) fn seen_round(&self, index: usize, snapshot: Snapshot) -> Rc<Snapshot> {
        Rc::new(Snapshot { round: self.shown_round(index), ..snapshot })
    }

    /// The bar seen round after step `index`, to be drawn, once a step turned it in its
    /// cuts. An entry that cut nothing leaves it as it was drawn before: a turn takes
    /// no material.
    fn shown_round(&self, index: usize) -> Option<Rc<Shown>> {
        if !self.stock.was_turned() {
            return None;
        }
        let cut = self.project.steps[index].task.cuts() && self.touched.is_some();
        if let Some(last) = self.last_snapshot.round.as_ref().filter(|_| !cut) {
            return Some(last.clone());
        }
        let parts: Vec<_> = self.checked.iter().filter_map(|(id, ..)| Some((self.sides.round(*id)?, self.asked.of_round(*id)))).collect();
        let parts: Vec<_> = parts.into_iter().map(|(part, asked)| (asks::as_asked(part.lines(), asked), part.most_lines())).collect();
        let parts: Vec<_> = parts.iter().map(|(least, most)| [&least[..], *most]).collect();
        let parts = (!self.checked.is_empty()).then_some(&parts[..]);
        Some(Rc::new(Shown::of(self.stock.round_stock()?.stock(), parts, self.smallest)))
    }
}

/// What a step that turned the bar in its cuts took of a part.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TookRound {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cut_round: Option<CutRound>,
    /// Its cuts were not held against the part, whose lines round the bar are not at
    /// hand: that nothing is said here is no word that it took nothing.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub not_checked_round: bool,
}

/// The worst cut into a part while the bar turned by a step tied to the model,
/// and by a drawn one, as [`super::ModelCheck::tied`] and `drawn` are of every
/// other cut.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorstRound {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tied_round: Option<RoundBy>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drawn_round: Option<RoundBy>,
    /// The steps, by their ids, whose cuts while the bar turned were not held against
    /// the part, its lines round the bar not at hand: nothing was looked for, and
    /// neither of the two above says that they took nothing.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub not_checked_round_steps: Vec<String>,
    /// What stands on the part at the end of the list, seen round, where a step turned
    /// the bar in its cuts and the part's lines are at hand. None where nothing does.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub left_round: Option<RoundLeft>,
}

/// A cut into a part while the bar turned, with the step that made it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoundBy {
    #[serde(flatten)]
    pub cut: CutRound,
    pub step_id: String,
}

impl WorstRound {
    /// Of the part `model` by all of the list's steps: of two as deep, the first.
    pub(super) fn of(steps: &[StepRun], model: u32) -> WorstRound {
        let worst = |tied: bool| {
            let cuts = steps.iter().filter(|went| went.cuts() && went.tied == tied).filter_map(|went| {
                let cut = went.against.iter().find(|a| a.model == model)?.round.cut_round?;
                Some(RoundBy { cut, step_id: went.step_id.clone() })
            });
            cuts.reduce(|most, one| if one.cut.most > most.cut.most { one } else { most })
        };
        WorstRound { tied_round: worst(true), drawn_round: worst(false), ..WorstRound::default() }
    }

    /// With the steps that turned the bar and were not checked against the part `model`.
    pub(super) fn not_checked(self, project: &Project, steps: &[StepRun], sides: &crate::between::Sides, model: u32) -> WorstRound {
        if !sides.laid_from_the_axis() || sides.round(model).is_some() {
            return self;
        }
        let unchecked = steps.iter().filter(|went| turned_the_bar(project, went)).map(|went| went.step_id.clone());
        WorstRound { not_checked_round_steps: unchecked.collect(), ..self }
    }
}

/// Whether the simulated stock was cut with the step while the bar turned, or between
/// turns of it to its own angles.
fn turned_the_bar(project: &Project, went: &StepRun) -> bool {
    let between = || project.steps.iter().position(|step| step.id == went.step_id).is_some_and(|index| turns_between(project, index));
    crate::build::counts::in_the_stock(went) && (between() || went.segments.iter().any(|s| s.turns.is_some()))
}

/// The bar at the end of a list with steps that turned it, for what is left on each part.
pub(super) struct Turned<'a> {
    stock: around::Around,
    sides: &'a crate::between::Sides<'a>,
    smallest: f64,
}

impl<'a> Turned<'a> {
    /// None where no step turned the bar in its cuts, or no part's lines are at hand.
    pub(super) fn of(project: &Project, stock: &Workpiece, steps: &[StepRun], sides: &'a crate::between::Sides<'a>, smallest: f64) -> Option<Turned<'a>> {
        if !sides.any_round() || !steps.iter().any(|went| turned_the_bar(project, went)) {
            return None;
        }
        Some(Turned { stock: stock.round_stock()?.stock().clone(), sides, smallest })
    }

    /// What stands on the part `model`: see [`around::left_on`].
    pub(super) fn left_on(&self, model: u32) -> Option<RoundLeft> {
        let part = self.sides.round(model)?;
        around::left_on([part.lines(), part.most_lines()], &self.stock, self.smallest)
    }
}

/// What a step says of a part whose lines round the bar are not at hand.
fn not_checked(name: &str) -> String {
    format!("What this step cuts while the bar turns is not checked against the part \"{name}\".")
}

impl Timeline {
    /// The angles the bar is turned to over the moves of step `step`, its stretch of the
    /// file it is cut by, as [`BarAngles::turned`] gives them: that file may hold steps
    /// before it, and says the angles. `bar` is of the project the list is of. Empty for
    /// a step with no such moves.
    pub fn turned(&self, bar: &BarAngles, step: usize) -> Vec<[f64; 2]> {
        let Some(went) = self.steps.get(step) else { return Vec::new() };
        // Steps that could not be joined were cut each from its own file.
        let joined = went.file.and_then(|file| self.files.get(file)?.built.as_ref());
        let file = joined.or_else(|| went.part.as_deref()?.as_ref().ok());
        file.map(|file| bar.turned(&went.step_id, &went.segments, &file.interpreted)).unwrap_or_default()
    }
}

#[cfg(test)]
impl Timeline {
    /// The angles the round stock is cut with by step `index`.
    pub(crate) fn cut_at(&self, project: &Project, index: usize) -> Vec<[f64; 2]> {
        let went = &self.steps[index];
        let file = self.files[went.file.unwrap()].built.as_ref().unwrap();
        moves_of(project, index, &went.segments, &file.interpreted).unwrap().0.iter().map(|m| m.stroke.turned).collect()
    }
}

/// What is said of cuts that ask the axis to turn faster than `rate` degrees a
/// minute.
fn too_fast(moves: &[RoundMove], rate: f64) -> Option<String> {
    let most = moves.iter().map(RoundMove::asks).fold(0.0, f64::max);
    // A hair over it is the rounding of the F and of the angles.
    (most > rate * 1.001).then(|| {
        let asks = if most.is_finite() { format!("{most:.0} degrees a minute") } else { "more than any speed".into() };
        format!("Asks the 4th axis to turn at up to {asks}, and it turns at {rate:.0} at the most. Those cuts are counted at that, and cut slower than their feed.")
    })
}

#[cfg(test)]
mod tests;
