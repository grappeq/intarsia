//! What a step cuts free of a bar on the 4th axis, asked of the stock after every step that
//! cuts it, whether it turns the bar or not. What then holds a piece is
//! [`crate::sim::on_a_bar`]'s to say.
//!
//! - **A place along the bar thinner across than [`THROUGH`] is cut through**, as
//!   [`super::cut_through`] has it: a slot right through leaves a pin a few thousandths thick
//!   at the axis, which the picture of the bar from above shows as material.
//! - **A parting off at a part's far end says itself** that the bar past it is loose. Of a
//!   piece there with nothing of a part in it no more is said. Where its line says that a
//!   second chuck holds it, and the piece is loose for what another step cut, it is said.
//! - **What it leaves in a second chuck alone** is no loose piece, and nothing drives it: that
//!   is said once, by the step that cut it off, unless it is a parting off right through, whose
//!   own line has it at either end.
//! - **Which parts are in a piece** is asked of their maps, as on a board. Of a part whose map
//!   for the angle is not at hand, by where it is along the bar.

use std::rc::Rc;

use super::{piece_of_part, rounded2, Loose, Pass, StepRun, Workpiece, PART_EDGE, PART_PIECE, PART_WHOLE};
use crate::against::Window;
use crate::axis::{FarEnd, Tips};
use crate::build::{Built, End, THROUGH};
use crate::gcode::Segment;
use crate::project::{PlacedModel, Task};
use crate::sim::on_a_bar::{freed_of_bar, not_driven, standing_as_it_lies, take_out, Holds};
use crate::sim::{self, OfParts, Piece, Pieces};

/// Where the bar stands as it lies, `bottom` mm thick, cell by cell: none where it is cut
/// through.
fn standing(stock: &Workpiece, bottom: f64) -> Vec<bool> {
    let map = &stock.map;
    let asked: Vec<(usize, f64)> = (0..map.nx).map(|column| (column, THROUGH)).collect();
    // Of a stock that is not laid from the axis, as it lies.
    let Some(thin) = stock.thinner(&asked) else { return standing_as_it_lies(map, stock.underside().map(|(under, _)| under), bottom) };
    let mut stands = map.material(bottom);
    take_out(&mut stands, &thin.iter().map(Option::is_some).collect::<Vec<_>>());
    stands
}

/// Whether the part from `low` to `high` along the bar is in `piece`, known by its place among
/// `found`, as [`piece_of_part`] says it, by that alone. A piece beside others, a slug or one
/// of two halves, is taken for the part's only where it is the most of the bar there.
fn along(found: &Pieces, piece: &Piece, (nx, cell): (usize, f64), [low, high]: [f64; 2]) -> Option<bool> {
    let edge = PART_EDGE.min((high - low) / 4.0);
    let (low, high) = (low + edge, high - edge);
    let [from, _, to, _] = piece.bounds;
    let share = ((to.min(high) - from.max(low)) / (high - low)).max(0.0);
    if share.is_nan() || share < PART_PIECE {
        return None;
    }
    let label = found.of[piece.first];
    let there = |column: usize| (from.max(low)..to.min(high)).contains(&((column as f64 + 0.5) * cell));
    let (mut its, mut all) = (0usize, 0usize);
    for row in found.of.chunks(nx) {
        for (_, of) in row.iter().enumerate().filter(|(column, of)| **of != 0 && there(*column)) {
            all += 1;
            its += usize::from(*of == label);
        }
    }
    (2 * its > all).then_some(share >= PART_WHOLE)
}

/// A part of the drawing that is in a piece, whole or not.
struct InIt<'p> {
    model: u32,
    name: &'p str,
    whole: bool,
    /// Whether it is among those checked.
    checked: bool,
}

/// The names of `parts`, as a piece is said to be of them.
fn named<'p>(parts: impl Iterator<Item = &'p InIt<'p>>) -> OfParts<'p> {
    let (whole, pieces): (Vec<_>, Vec<_>) = parts.partition(|part| part.whole);
    let names = |parts: Vec<&InIt<'p>>| parts.into_iter().map(|part| part.name).collect();
    OfParts { whole: names(whole), pieces_of: names(pieces) }
}

impl Pass<'_> {
    /// What is to be known of the stock, `bottom` mm thick, before a cut of `segments` within
    /// `touched`, to find what that frees: of a board where it stands, and only where the cut
    /// goes through it; of a bar on the 4th axis all of it, for [`Pass::freed_on_the_bar`].
    pub(super) fn before_freeing(&self, segments: &[Segment], bottom: f64, touched: Option<Window>) -> (Option<Vec<bool>>, Option<Workpiece>) {
        if self.project.base.held.on_axis() {
            return (None, Some(self.stock.clone()));
        }
        (sim::reaches_bottom(segments, self.stock.opens_below(bottom, touched)).then(|| self.stock.map.material(bottom)), None)
    }

    /// After step `index` has cut the bar, which stood `before` it: what it freed is said, and
    /// the parts in that are cut loose by it. Nothing of a board, which has no `before`.
    pub(super) fn freed_on_the_bar(&mut self, index: usize, before: Option<Workpiece>, went: &mut StepRun) {
        let Some(before) = before else { return };
        let project = self.project;
        let bottom = self.stock.thickness(project.base.thickness);
        let off = match &project.steps[index].task {
            Task::PartOff(off) if off.goes_through() => Some(off),
            _ => None,
        };
        let far = Tips::of(project).map_or(FarEnd::Nothing, |tips| tips.far_end());
        let holds = Holds { far, on_the_tailstock: self.finished.on_the_tailstock, parts_off: off.is_some_and(|off| off.end == End::Chuck) };
        let (nx, cell, start) = (self.stock.map.nx, self.stock.map.cell, self.stock.map.start);
        let came = freed_of_bar(|| standing(&before, bottom), &standing(&self.stock, bottom), nx, cell, start, holds);
        if self.finished.on_the_tailstock != came.on_the_tailstock {
            Rc::make_mut(&mut self.finished).on_the_tailstock = came.on_the_tailstock;
        }
        let Some(found) = came.found else { return };

        // Where the step's own line says that the bar is loose, from there on.
        let own = went.part.as_deref().and_then(|part| part.as_ref().ok());
        let said_from = off.filter(|off| off.end == End::Far).and(own).filter(|own| says_loose(own)).and_then(|own| own.parted.first()).map(|parted| parted.at);

        let within: Vec<Vec<InIt>> = came.freed.iter().map(|piece| self.parts_in(&found, piece)).collect();
        let (mut freed, mut of) = (Vec::new(), Vec::new());
        for (piece, within) in came.freed.into_iter().zip(&within) {
            // One of a part that is not checked has no name here, and is in it all the same.
            let checked = || within.iter().filter(|part| part.checked);
            let [x, y] = piece.middle();
            went.cut_loose.extend(checked().filter(|part| part.whole).map(|part| Loose { model: part.model, at: self.sides.point(self.now, [rounded2(x), rounded2(y)]), area: rounded2(piece.area) }));
            let parts = named(checked());
            if !within.is_empty() || said_from.is_none_or(|from| piece.bounds[0] < from - cell) {
                freed.push(piece);
                of.push(parts);
            }
        }
        went.warnings.extend(sim::cut_free_check_naming(&freed, &of));
        if off.is_none() {
            went.warnings.extend(came.not_driven.iter().map(|piece| not_driven(piece, &named(self.parts_in(&found, piece).iter()))));
        }
    }

    /// The parts of the drawing that are in `piece`, one of `found`.
    fn parts_in(&self, found: &Pieces, piece: &Piece) -> Vec<InIt<'_>> {
        let (nx, cell) = (self.stock.map.nx, self.stock.map.cell);
        let placed = self.project.design.as_ref().map_or(&[][..], |design| &design.models[..]);
        let of = |model: &'_ PlacedModel| {
            let at = self.checked.iter().position(|(id, ..)| *id == model.id);
            let whole = match at.filter(|k| !self.sides.missing(self.now, *k)) {
                Some(k) => piece_of_part(&found.of, found.of[piece.first], nx, cell, self.checked[k].2),
                None => along(found, piece, (nx, cell), self.reaches(model)),
            }?;
            Some((whole, at.is_some()))
        };
        placed.iter().filter_map(|model| of(model).map(|(whole, checked)| InIt { model: model.id, name: &model.name, whole, checked })).collect()
    }

    /// From where to where along the bar a part reaches: by the box round it where its
    /// triangles are not at hand.
    fn reaches(&self, model: &PlacedModel) -> [f64; 2] {
        let own = self.parts.of(model).map(|part| {
            let all = part.triangles().iter().flatten().map(|p| p[0]);
            all.fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], x| [low.min(x), high.max(x)])
        });
        let [low, _, high, _] = model.bounds();
        own.filter(|[low, high]| low < high).unwrap_or([low, high])
    }
}

/// Whether the file of a parting off at a far end says that the bar past it is loose.
fn says_loose(own: &Built) -> bool {
    own.before.iter().any(|line| line.ends_with(crate::build::BAR_PAST_IT_LOOSE))
}
