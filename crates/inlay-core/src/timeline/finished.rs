//! The faces a step "Finish to the model" goes over, held against the part
//! more finely than the stock's grid can.
//!
//! On a slope the part rises from one cell to the next by about the cell
//! itself, so the check cell for cell ([`crate::against`]) sees neither a ridge
//! of a few hundredths nor a cut as deep. Here no grid is made: the moves of
//! the step, as its file reads back, are asked of the part itself. How deep
//! each goes in is [`crate::finish::into`]'s answer, and what they leave on
//! the faces is [`crate::finish::looked`]'s.
//!
//! What is found is kept beside the stock as marks, at most one to a square
//! some tenths of a millimetre wide, and joins what the check says of the
//! part: the deepest or highest of the two is said. The steps after it cut
//! the marks too, each at its own place, so that what one of them takes away
//! is not said any more. A list with no such step has no marks, and its check
//! is as it was.

use std::collections::BTreeMap;
use std::collections::HashMap;
use std::rc::Rc;

use super::{ModelCheck, Pass, Snapshot, StepRun, Workpiece};
use crate::against::{Compared, Found, ModelMap, THIN_ON_PART, THIN_SLOPED, THIN_TIED};
use crate::between::Sides;
use crate::build::finish::{faces, ROUGH};
use crate::finish::into::into;
use crate::finish::kernel::Kernel;
use crate::finish::looked::looked;
use crate::gcode::Segment;
use crate::model::Model;
use crate::parts::Parts;
use crate::project::{Project, Step, Task};
use crate::sim::{HeightMap, ToolProfile};
use crate::tools::Tool;
use crate::turn::{Lie, Lying};

/// A finishing cut that goes this deep into the part is said, mm, or the
/// smallest difference said where that is finer. A right file goes in by
/// nothing at all, so this is above no error of it.
pub const CUT: f64 = 0.02;

/// Material left is said where it is more than [`ROUGH`] times the ridge asked
/// for and this much more, mm: a pass left out leaves four times the ridge.
pub const OVER: f64 = 0.005;

/// How wide the squares of the marks are, mm, and the most of them to a part.
const SQUARE: f64 = 0.5;
const MOST: f64 = 100_000.0;

/// A cell of the stock that stands otherwise by more than this was changed by
/// something else than the moves the marks were cut with, mm.
const CHANGED: f32 = 1e-3;

/// The least left on a face that is said, for a ridge asked for.
fn least_left(ridge: f64) -> f64 {
    ROUGH * ridge + OVER
}

/// The worst of one square: material left there, or a cut into the part.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Mark {
    /// Where, as the material lies.
    at: [f64; 2],
    /// How much, mm, the nearest way: square to the face.
    most: f64,
    /// How much of the square it is, seen from above, mm².
    area: f64,
    /// Of material left, the height of the part, in the stock's Z, and of the
    /// material on it, and the cosine of the slope there.
    part: f64,
    stands: f64,
    up: f64,
    /// Of material left on an upright wall, the way out of the part, seen from
    /// above and one long. `most` is then how thick it is, `part` how high the
    /// place is, and `up` 0. No way at all on any other face.
    out: [f64; 2],
    /// Where the stock's own cell stood when the mark was last cut.
    cell: f32,
}

type Marks = BTreeMap<(i64, i64), Mark>;

/// What one step's file came to on one part.
#[derive(Debug, Clone, PartialEq)]
struct Group {
    step: String,
    model: u32,
    /// How the material lay, and the stretch of the list.
    lying: Lying,
    stretch: usize,
    side: f64,
    /// The least left that is said.
    least: f64,
    left: Marks,
    cut: Marks,
}

/// What the finishing steps so far were found to leave and to cut.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Finished {
    groups: Vec<Group>,
}

/// The place of the stock's grid at `at`, where it has one.
fn cell_at(map: &HeightMap, at: [f64; 2]) -> Option<(usize, usize)> {
    let (x, y) = (map.column_of(at[0]).floor(), map.row_of(at[1]).floor());
    (x >= 0.0 && y >= 0.0 && x < map.nx as f64 && y < map.ny as f64).then_some((x as usize, y as usize))
}

impl Mark {
    fn on_a_wall(&self) -> bool {
        self.out != [0.0; 2]
    }

    /// A place `far` out from its own, along the way out of a wall.
    fn beside(&self, far: f64) -> [f64; 2] {
        [0, 1].map(|k| self.at[k] + far * self.out[k])
    }

    /// Where the stock is asked whether it is as it was: in the material left.
    fn within(&self) -> [f64; 2] {
        self.beside(self.most / 2.0)
    }
}

/// How far off a mark's place may be once the material is spun, mm: a place on
/// the line between two cells may come to lie in the one or the other.
const HAIR: f64 = 1e-6;

/// The height of the cell a mark lies in: of those within a hair of it the one
/// nearest to the height it had.
fn stands_as(map: &HeightMap, mark: &Mark) -> f32 {
    let at = mark.within();
    let off = |by: [f64; 2]| stands(map, [at[0] + by[0], at[1] + by[1]]);
    let near = [[0.0, 0.0], [-HAIR, -HAIR], [HAIR, -HAIR], [-HAIR, HAIR], [HAIR, HAIR]].map(off).into_iter();
    near.min_by(|a, b| (a - mark.cell).abs().total_cmp(&(b - mark.cell).abs())).unwrap_or(f32::NAN)
}

fn stands(map: &HeightMap, at: [f64; 2]) -> f32 {
    cell_at(map, at).map_or(f32::NAN, |(x, y)| map.at(x, y))
}

/// Adds a mark to its square, which keeps the worst and the area of all.
fn add(marks: &mut Marks, side: f64, mark: Mark) {
    let square = ((mark.at[1] / side).floor() as i64, (mark.at[0] / side).floor() as i64);
    marks
        .entry(square)
        .and_modify(|was| {
            let area = (was.area + mark.area).min(side * side);
            *was = Mark { area, ..if mark.most > was.most { mark } else { *was } };
        })
        .or_insert(Mark { area: mark.area.min(side * side), ..mark });
}

/// The worst of the marks and the area of all, as the check says a difference.
fn found<'a>(marks: impl Iterator<Item = &'a Mark>, cell: f64) -> Option<Found> {
    let round = |v: f64, by: f64| (v * by).round() / by + 0.0;
    let (mut worst, mut area) = (None::<Mark>, 0.0);
    for mark in marks {
        area += mark.area;
        if worst.is_none_or(|w| mark.most > w.most) {
            worst = Some(*mark);
        }
    }
    worst.map(|w| Found {
        most: round(w.most, 1e4),
        at: w.at.map(|v| round(v, 100.0)),
        area: round(area, 100.0),
        cells: (area / (cell * cell)).ceil().max(1.0) as usize,
    })
}

/// Of what the grid shows and what the marks do, the worse, over the larger
/// area of the two: they are the same place seen twice, and not to be added.
fn worse(a: Option<Found>, b: Option<Found>) -> Option<Found> {
    let (Some(a), Some(b)) = (a, b) else { return a.or(b) };
    let worse = if b.most > a.most { b } else { a };
    Some(Found { area: a.area.max(b.area), cells: a.cells.max(b.cells), ..worse })
}

/// A face that slopes, as the check tells material left on slopes from that
/// on level faces. What is left on a wall stands over the floor beside it.
fn slopes(mark: &Mark) -> bool {
    mark.up < 1.0 - 1e-6 && !mark.on_a_wall()
}

/// Of the material left on a wall, how much of its thickness a cut must reach in
/// to take off that much more: it is thinned an eighth at a time.
const THINNED: f64 = 7.0 / 8.0;

impl Group {
    /// What of the marks `held` does not say yet joins it.
    fn joined(&self, held: Compared, cell: f64) -> Compared {
        let left = |sloped: bool| found(self.left.values().filter(|m| slopes(m) == sloped), cell);
        Compared {
            left: worse(held.left, left(false)),
            left_sloped: worse(held.left_sloped, left(true)),
            cut_into: worse(held.cut_into, found(self.cut.values(), cell)),
        }
    }

    /// Lowers the material left by the moves of a step: exactly, at the place
    /// of each mark, as the stock's cells are at their middles.
    fn cut_by(&mut self, segments: &[Segment], tools: &HashMap<u32, ToolProfile>) {
        if self.left.is_empty() {
            return;
        }
        let side = self.side;
        let (least, thickest) = (self.least, self.left.values().filter(|mark| mark.on_a_wall()).map(|mark| mark.most).fold(0.0, f64::max));
        for s in segments {
            let Some(tool) = tools.get(&s.tool) else { continue };
            let square = |v: f64| (v / side).floor() as i64;
            let range = |k: usize| (square(s.from[k].min(s.to[k]) - tool.radius - thickest), square(s.from[k].max(s.to[k]) + tool.radius + thickest));
            let ((x0, x1), (y0, y1)) = (range(0), range(1));
            let (dx, dy) = (s.to[0] - s.from[0], s.to[1] - s.from[1]);
            for y in y0..=y1 {
                for mark in self.left.range_mut((y, x0)..=(y, x1)).map(|(_, mark)| mark) {
                    let lowest = |at: [f64; 2]| {
                        let (ex, ey) = (s.from[0] - at[0], s.from[1] - at[1]);
                        let (a, b, c) = (dx * dx + dy * dy, 2.0 * (ex * dx + ey * dy), ex * ex + ey * ey);
                        tool.lowest_over(a, b, c, s.from[2], s.to[2] - s.from[2])
                    };
                    if mark.on_a_wall() {
                        // From its outside in, as far as the tool goes at that height.
                        while mark.most > least && lowest(mark.beside(THINNED * mark.most)).is_some_and(|z| z <= mark.part) {
                            mark.most *= THINNED;
                        }
                    } else if let Some(z) = lowest(mark.at) {
                        mark.stands = mark.stands.min(z);
                    }
                }
            }
        }
        for mark in self.left.values_mut().filter(|mark| !mark.on_a_wall()) {
            mark.most = mark.most.min((mark.stands - mark.part) * mark.up);
        }
        self.left.retain(|_, mark| mark.most > least);
    }

    /// The stock changed otherwise than by moves from this side: what is no
    /// longer as it was is not said. A cut is filled only by what is put on it.
    fn as_it_stands(&mut self, map: &HeightMap) {
        self.left.retain(|_, mark| (stands_as(map, mark) - mark.cell).abs() <= CHANGED);
        self.cut.retain(|_, mark| stands_as(map, mark) <= mark.cell + CHANGED);
    }

    /// The material, `size` large as it first lay, turned to lie as `to` with
    /// the face the marks are on up again: they go with it, each where it is in
    /// the material.
    fn spun(&mut self, to: Lie, size: [f64; 3], stretch: usize) {
        let Some(from) = self.lying.lie().filter(|from| from.up() == to.up() && *from != to) else { return };
        let place = crate::turn::page::spun(from, to, size);
        for marks in [&mut self.left, &mut self.cut] {
            for (_, mark) in std::mem::take(marks) {
                let (at, beside) = (place(mark.at), place(mark.beside(1.0)));
                add(marks, self.side, Mark { at, out: [beside[0] - at[0], beside[1] - at[1]], ..mark });
            }
        }
        (self.lying, self.stretch) = (Lying::Lie(to), stretch);
    }
}

impl Finished {
    /// The marks after step `index`, whose moves are `segments`, and what of
    /// the material the step itself leaves on each part, by the part's number.
    fn after(&mut self, project: &Project, index: usize, parts: &Parts, stretch: usize, on: &On, segments: &[Segment], tools: &HashMap<u32, Tool>) -> Vec<(u32, Found)> {
        let lying = crate::turn::lyings(project).get(index).copied().unwrap_or(Lying::FIRST);
        let profiles: HashMap<u32, ToolProfile> = tools.iter().map(|(&number, tool)| (number, ToolProfile::of(tool))).collect();
        for group in self.groups.iter_mut().filter(|group| group.lying == lying) {
            group.cut_by(segments, &profiles);
        }
        let mut said = Vec::new();
        if let Task::Finish(_) = &project.steps[index].task {
            let of_step = groups(project, index, parts, on, segments, tools).into_iter().map(|group| Group { lying, stretch, ..group });
            for group in of_step {
                if let Some(left) = found(group.left.values(), on.map.cell) {
                    said.push((group.model, left));
                }
                // What an earlier step left where this one leaves some is one: the
                // most of the two, which may lie on faces beside one another.
                let mut group = group;
                for was in self.groups.iter_mut().filter(|was| (was.model, was.lying) == (group.model, lying) && was.side == group.side) {
                    was.left.retain(|square, was| match group.left.get(square) {
                        Some(now) if now.most >= was.most => false,
                        Some(_) => group.left.remove(square).is_some(),
                        None => true,
                    });
                }
                self.groups.push(group);
            }
        }
        for group in self.groups.iter_mut().filter(|group| group.lying == lying) {
            for mark in group.left.values_mut().chain(group.cut.values_mut()) {
                mark.cell = stands(on.map, mark.within());
            }
        }
        self.groups.retain(|group| !group.left.is_empty() || !group.cut.is_empty());
        said
    }

    /// What the check found of part `model` with the material lying as it
    /// lies, `held` after the step `step` and `took` by it, and the marks.
    pub(super) fn with(&self, lying: Lying, model: u32, step: &str, cell: f64, held: Compared, took: Option<Found>) -> (Compared, Option<Found>) {
        let its = || self.groups.iter().filter(|group| group.model == model && group.lying == lying);
        let held = its().fold(held, |held, group| group.joined(held, cell));
        let took = its().filter(|group| group.step == step).fold(took, |took, group| worse(took, found(group.cut.values(), cell)));
        (held, took)
    }

    /// Puts the marks in the picture of the parts' difference, where nothing
    /// worse is in it.
    fn draw(&self, snapshot: &mut Snapshot, map: &HeightMap, lying: Lying, stride: usize) {
        let dx = map.nx.div_ceil(stride);
        for group in self.groups.iter().filter(|group| group.lying == lying) {
            let left = group.left.values().map(|mark| (mark, mark.most as f32));
            for (mark, d) in left.chain(group.cut.values().map(|mark| (mark, -mark.most as f32))) {
                let Some((ix, iy)) = cell_at(map, mark.at) else { continue };
                let block = (iy / stride) * dx + ix / stride;
                let (Some(worst), Some(kinds)) = (snapshot.against.get_mut(block), snapshot.against_kinds.get_mut(block)) else { continue };
                if worst.is_nan() || (d < 0.0 && d < *worst) || (d > *worst && *worst >= 0.0) {
                    *worst = d;
                    *kinds = THIN_ON_PART | if slopes(mark) { THIN_SLOPED } else { 0 } | if d < 0.0 { THIN_TIED } else { 0 };
                }
            }
        }
    }

    /// Joins the marks to what is said of each part at the end of a list that
    /// turns the material, on the last side of the face they are on. One that
    /// does not is said after its last step.
    pub(super) fn at_the_end(&self, models: &mut [ModelCheck], sides: &Sides, stock: &Workpiece) {
        if self.groups.is_empty() || !sides.turns() {
            return;
        }
        for group in &self.groups {
            let Some(face) = group.lying.lie().map(|lie| lie.up()) else { continue };
            let Some(part) = models.iter_mut().find(|part| part.model == group.model) else { continue };
            let Some((lie, map, _)) = stock.seen_from(face) else { continue };
            let mut group = group.clone();
            if Lying::Lie(lie) == group.lying {
                group.as_it_stands(&map);
            } else {
                // Every turn that brings the face up takes them with it, so
                // this is a lie nothing is known of: the grid says what stands.
                group.left.clear();
            }
            for mark in group.left.values_mut().chain(group.cut.values_mut()) {
                mark.at = sides.point(group.stretch, mark.at);
            }
            if face == crate::turn::Face::Top {
                part.end = group.joined(part.end, map.cell);
            }
            if let Some(end) = part.turned.sides.iter_mut().rev().find(|side| side.face == Some(face)).and_then(|side| side.end.as_mut()) {
                *end = group.joined(*end, map.cell);
            }
        }
    }
}

/// The stock after a step and the parts on its grid.
struct On<'a> {
    map: &'a HeightMap,
    parts: &'a [(u32, &'a str, &'a ModelMap)],
    smallest: f64,
}

impl On<'_> {
    /// How much stands over part `model` at most in the cells round a place:
    /// where no pass came near, how far off the nearest is says nothing.
    fn over(&self, model: u32, at: [f64; 2]) -> f64 {
        let Some((x, y)) = cell_at(self.map, at) else { return 0.0 };
        let Some((_, _, part)) = self.parts.iter().find(|(id, ..)| *id == model) else { return 0.0 };
        let cells = (y.saturating_sub(1)..=(y + 1).min(self.map.ny - 1)).flat_map(|y| (x.saturating_sub(1)..=(x + 1).min(self.map.nx - 1)).map(move |x| (x, y)));
        cells.filter_map(|(x, y)| Some((self.map.at(x, y) - part.at(x, y).top?) as f64)).fold(0.0, f64::max)
    }

    /// How thick what stands on a wall of part `model` can be, no more than
    /// `most`, at a place `at` and `z` high of it, `out` being the way out of the
    /// part: as far as the first cell beside the wall that stands no higher.
    /// Thinner than to a cell's middle the cells do not say.
    fn beside(&self, model: u32, at: [f64; 2], z: f64, out: [f64; 2], most: f64) -> f64 {
        let Some((_, _, part)) = self.parts.iter().find(|(id, ..)| *id == model) else { return most };
        let step = self.map.cell / 2.0;
        for i in 1..=(most / step).ceil() as usize {
            let far = i as f64 * step;
            let Some((x, y)) = cell_at(self.map, [at[0] + far * out[0], at[1] + far * out[1]]) else { break };
            let [mx, my] = self.map.centre(x, y);
            let far = (mx - at[0]) * out[0] + (my - at[1]) * out[1];
            let wall = part.at(x, y).top.is_some_and(|top| f64::from(top) > z);
            if far > 0.0 && !wall && f64::from(self.map.at(x, y)) <= z {
                return most.min(far);
            }
        }
        most
    }
}

/// What the moves of the finishing step `index` leave of the faces it goes
/// over, and how deep they go into any part at hand.
fn groups(project: &Project, index: usize, parts: &Parts, on: &On, segments: &[Segment], tools: &HashMap<u32, Tool>) -> Vec<Group> {
    let lying = crate::turn::as_it_lies(project, index);
    let parts = crate::turn::place::parts_at(project, index, parts);
    let (project, step): (&Project, &Step) = (&lying, &lying.steps[index]);
    let (Task::Finish(how), Some(design)) = (&step.task, project.design.as_ref()) else { return Vec::new() };
    // The ball the file cuts with. A file of the step has no other tool.
    let Some(tool) = segments.iter().find(|s| !s.rapid).and_then(|s| tools.get(&s.tool)) else { return Vec::new() };
    let (radius, thickness) = (tool.diameter / 2.0, project.base.thickness);
    let up = |p: [f64; 3]| [p[0], p[1], p[2] + thickness];
    let size = design.placed_size();
    let side = SQUARE.max((size.0 * size.1 / MOST).sqrt());
    let mut out: Vec<Group> = Vec::new();
    let mut group_of = |model: u32| -> usize {
        out.iter().position(|group: &Group| group.model == model).unwrap_or_else(|| {
            let none = (Marks::new(), Marks::new());
            out.push(Group { step: step.id.clone(), model, lying: Lying::FIRST, stretch: 0, side, least: least_left(how.ridge), left: none.0, cut: none.1 });
            out.len() - 1
        })
    };
    let checked = |model: u32| on.parts.iter().any(|(id, ..)| *id == model);
    let of_parts: Vec<(usize, &Model)> = design.models.iter().filter(|m| checked(m.id)).filter_map(|m| Some((group_of(m.id), parts.of(m)?))).collect();
    let cuts = crate::heights::shape_cuts(project, step).unwrap_or_default();
    let ids = cuts.iter().filter(|cut| cut.nothing_to_cut.is_none()).map(|cut| cut.shape);
    let faces: Vec<_> = faces(project, step, ids, &parts, radius).into_iter().filter(|faces| checked(faces.model())).map(|faces| (group_of(faces.model()), faces)).collect();

    let least = on.smallest.min(CUT);
    for (group, model) in of_parts {
        let Some(kernel) = Kernel::of_model(model, radius) else { continue };
        let cut = &mut out[group].cut;
        for s in segments {
            into(&kernel, radius, up(s.from), up(s.to), least, |deep| {
                let (part, at) = (deep.at[2] - thickness, [deep.at[0], deep.at[1]]);
                add(cut, side, Mark { at, most: deep.depth, area: deep.area, part, stands: part, up: 0.0, out: [0.0; 2], cell: 0.0 });
            });
        }
    }
    let moves: Vec<_> = segments.iter().filter(|s| !s.rapid).map(|s| (up(s.from), up(s.to))).collect();
    for (group, faces) in &faces {
        let (model, group) = (faces.model(), &mut out[*group]);
        let least = group.least;
        looked(&faces.asked(how, [0.0; 3]), &moves, least, |place| {
            let at = [place.at[0], place.at[1]];
            let part = place.at[2] - thickness;
            if place.normal[2] == 0.0 {
                let out = [place.normal[0], place.normal[1]];
                let most = on.beside(model, at, part, out, place.left);
                if most > least {
                    add(&mut group.left, side, Mark { at, most, area: place.area, part, stands: part, up: 0.0, out, cell: 0.0 });
                }
                return;
            }
            // Near a pass its own distance is what stands; far from any, it is
            // no more than the stock holds there.
            let most = if place.left <= radius / 4.0 { place.left } else { place.left.min(on.over(model, at) * place.normal[2]) };
            if most > least {
                add(&mut group.left, side, Mark { at, most, area: place.area, part, stands: part + most / place.normal[2], up: place.normal[2], out: [0.0; 2], cell: 0.0 });
            }
        });
    }
    out
}

#[cfg(test)]
impl super::Cache {
    /// Changes the files kept of the finishing steps, as a file made wrong
    /// would be, and takes what every step came to out: the list then runs
    /// with them as they are.
    pub(crate) fn alter_finishing(&mut self, by: impl Fn(&mut crate::build::Built)) {
        for built in self.builds.values_mut() {
            if let Ok(built) = Rc::make_mut(built) {
                if !built.program.as_laid.is_empty() {
                    by(built);
                }
            }
        }
        self.outcomes.clear();
    }
}

impl Pass<'_> {
    /// Takes in the moves a step cut the stock with, once it has: `segments`
    /// as its file reads back.
    pub(super) fn after_finishing(&mut self, index: usize, went: &mut StepRun, segments: &[Segment], tools: &HashMap<u32, Tool>) {
        let finishes = matches!(self.project.steps[index].task, Task::Finish(_));
        if self.checked.is_empty() || (!finishes && self.finished.groups.is_empty()) {
            return;
        }
        let on = On { map: &self.stock.map, parts: self.checked, smallest: self.smallest };
        let mut now = (*self.finished).clone();
        let left = now.after(self.project, index, self.parts, self.now, &on, segments, tools);
        self.finished = Rc::new(now);
        // Of what the step's own path leaves its file says so, for each part as
        // much as it was found to be, to a hundredth: that is not said twice.
        let laid: Vec<(u32, f64)> = went.part.as_deref().and_then(|part| part.as_ref().ok()).map(|built| built.left_between.clone()).unwrap_or_default();
        let hundredths = |v: f64| (v * 100.0).round();
        let said = |model: u32, most: f64| laid.iter().any(|&(of, by)| of == model && hundredths(most) <= hundredths(by));
        let Task::Finish(how) = &self.project.steps[index].task else { return };
        for (_, left) in left.iter().filter(|(model, left)| !said(*model, left.most)) {
            let [x, y] = self.sides.point(self.now, left.at);
            went.warnings.push(left_said(left, [x, y], &self.sides.page_said(self.now), how.ridge));
        }
    }

    /// After an entry that cuts nothing: a glue-up fills, a turn opens. Nothing
    /// is to be done where the entry `cuts`, or changed nothing.
    pub(super) fn after_no_cut(&mut self, cuts: bool) {
        if cuts || self.finished.groups.is_empty() {
            return;
        }
        let lying = self.sides.lying(self.now);
        let mut now = (*self.finished).clone();
        now.groups.iter_mut().filter(|group| group.lying == lying).for_each(|group| group.as_it_stands(&self.stock.map));
        self.finished = Rc::new(now);
    }

    /// After a turn: the marks on the face that came up lie as it does now, and
    /// where it was cut from another side since, they are not said.
    pub(super) fn finished_turned(&mut self) {
        let Some(to) = self.sides.lying(self.now).lie().filter(|_| !self.finished.groups.is_empty()) else { return };
        let mut now = (*self.finished).clone();
        for group in &mut now.groups {
            group.spun(to, crate::views::size_of(self.project), self.now);
            if group.lying == Lying::Lie(to) {
                group.as_it_stands(&self.stock.map);
            }
        }
        self.finished = Rc::new(now);
    }

    /// The marks in the picture of the stock after an entry.
    pub(super) fn draw_finished(&self, snapshot: &mut Snapshot) {
        self.finished.draw(snapshot, &self.stock.map, self.sides.lying(self.now), self.stride.max(1));
    }
}

/// What a finishing step says of material its file leaves on its faces.
fn left_said(left: &Found, at: [f64; 2], page: &str, ridge: f64) -> String {
    let short = |v: f64, n: usize| {
        let s = format!("{v:.n$}");
        if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s }
    };
    format!(
        "Leaves up to {} mm of material on the faces it goes over, the most at X {} Y {} mm{page}. The ridge asked for is {} mm.",
        short(left.most, 2),
        short(at[0], 1),
        short(at[1], 1),
        short(ridge, 3)
    )
}

#[cfg(test)]
mod tests;
