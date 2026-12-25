//! How deep a bit reaches along a bar on the 4th axis, before there is a step
//! or a file: stretch by stretch from one wall to the other ([`reach`]), and
//! for one place and depth, as a shape of a step has them, what its step would
//! be refused in ([`at_a_spot`]).
//!
//! Nothing of what bounds a bit is worked out here. A place is asked as the
//! moves a file would make there, down to the depth and up again, held to what
//! a step's file is held to: the walls and the places of what holds the bar
//! ([`Places`]), the housing over them ([`OnAxis::keep_off`]), the way to the
//! back at the top of Z, and the range the bit's stick-out is left
//! ([`asked_on_axis`]). The line of a place is the one that check gives
//! ([`kept_off`]).
//!
//! The collet and the housing over the bar's own material are the simulation's
//! to find, on the bar as the steps before leave it. Here the bar is taken as
//! nothing has cut it yet, and [`CLEARANCE`] is kept off it as there. The
//! collet is let into a cut only where the bit cuts wider than it is.
//!
//! Every least there is grows by as much as a cut is deeper, so that the
//! deepest cut follows from what the axis itself, the deepest asked, needs.

use serde::Serialize;

use super::{far_end, jaws_words, refused, said, swept, Angle, InFile, Places};
use crate::build::kept_off;
use crate::gcode::{AtTop, Interpreted, Segment};
use crate::project::{Machine, Project};
use crate::sim::{holder_margin, kept, over_a_bit, CLEARANCE};
use crate::stick_out::{asked_on_axis, towards, OnAxis, Side, StickOut};
use crate::toolpath::ProgramTool;
use crate::tools::Tool;
use crate::turn::Lying;

/// The cell the simulation is taken to see the bar by, mm: whether the collet
/// goes into the bit's own cut hangs on it there by as little.
const CELL: f64 = 0.1;

/// How far inside its ends a stretch is asked, mm.
const INSIDE: f64 = 1e-4;

/// What is asked of a bar.
#[derive(Debug, Clone, PartialEq)]
pub struct ReachAsk {
    pub tool: Tool,
    /// How far the bit sticks out of the collet, mm; None for as far as a file
    /// on this bar lets it at the most, which is what a step is refused by.
    pub stick_out: Option<f64>,
    /// The angle the bar is turned to, from how it first lay.
    pub angle: Angle,
    /// The step's safe height, mm; None for the project's.
    pub safe_height: Option<f64>,
}

/// How deep the bit reaches along the bar.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reach {
    /// Why no step is cut on the bar as it is, or with the bit seated so, in
    /// words. Where it is that the jaws are not ticked, or that the bar or a
    /// chuck would hit the bed or the back is not typed, the stretches are there
    /// all the same.
    pub refused: Option<String>,
    /// How deep the axis lies below the top of the bar as it lies, mm.
    pub axis_depth: f64,
    /// How far the bit sticks out here, and the least and the most a file on
    /// this bar lets it, wherever it cuts, mm. None where that is not known.
    pub stick_out: Option<f64>,
    pub least: Option<f64>,
    pub most: Option<f64>,
    /// How far it must stick out to reach the axis everywhere it may go, mm:
    /// more than `most` where it cannot. None where it may go nowhere.
    pub to_the_axis: Option<f64>,
    /// From the chuck's jaws' tips to what holds the far end, or to the bar's
    /// end where that is free, each beginning where the one before ends.
    pub stretches: Vec<ReachStretch>,
}

/// A stretch along the bar in which the bit reaches as deep all over.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReachStretch {
    /// Of the tool's middle, mm from the bar's end in the chuck.
    pub from: f64,
    pub to: f64,
    /// The deepest cut below the top of the bar as it lies, mm, never below the
    /// axis; 0 where it reaches none of the bar. None where no tool goes.
    pub deepest: Option<f64>,
    /// How far the bit must stick out to reach the axis here, mm. None where no
    /// tool goes.
    pub to_the_axis: Option<f64>,
    /// Why no tool goes here, in a file's words.
    pub why: Option<String>,
}

/// A place along the bar and how deep it is cut, as a shape of a step has them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    /// From where to where the tool's middle goes along the bar, mm.
    pub from: f64,
    pub to: f64,
    /// And across it, in the frame the bar is cut in there; None for the
    /// middle of the bar, where the most is asked.
    pub across: Option<[f64; 2]>,
    /// Below the top of the bar as it lies, mm.
    pub depth: f64,
}

/// What a [`Spot`] asks of the bit.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AtSpot {
    /// How far the bit must stick out, mm. None where no tool goes.
    pub stick_out: Option<f64>,
    /// What a step that cuts there is refused in, word for word, with the bit
    /// as long as it is. Empty where it is not.
    pub refused: Vec<String>,
    /// That line is of the collet or the housing over the bar's own material,
    /// which the simulation says of the step's file: it is so where no step
    /// before has cut the bar there.
    pub uncut_bar: bool,
}

/// The bar as it lies, with the bit over it.
struct Over<'a> {
    machine: &'a Machine,
    places: Places,
    /// How the bar lies: long, wide as it is seen, high.
    size: [f64; 3],
    /// The height of travel in the frame of a step, the top of the bar 0.
    travel: f64,
    tool: ProgramTool,
}

/// What is asked on the bar of `project`: None on the bed and with no drawing,
/// and Err, the first line that says so, where a size that all of it hangs on
/// is not known.
fn over<'a>(project: &'a Project, ask: &ReachAsk) -> Option<Result<Over<'a>, String>> {
    swept::of(project).filter(|_| project.design.is_some())?;
    let lying = Lying::at(ask.angle);
    let size = lying.size_in(project);
    let made = || {
        let not_known = far_end::unsaid(project).or_else(|| jaws_words::not_known(project));
        let places = Places::lying(project, lying).and_then(|places| not_known.map_or(Ok(places), Err))?;
        let file = InFile::of(project)?.ok_or("Internal error: the bar is not on the 4th axis.")?;
        let safe = ask.safe_height.unwrap_or(project.setup.safe_height);
        Ok(Over {
            machine: &project.machine,
            places: places.ok_or("Internal error: the bar is not on the 4th axis.")?,
            size,
            travel: file.travel(safe) + file.zero(size)[2],
            tool: ProgramTool { number: 1, tool: ask.tool.clone() },
        })
    };
    // What a step says first is said first here.
    Some(made().map_err(|why: String| refused::of_the_bar(project).unwrap_or(why)))
}

impl Over<'_> {
    fn axis_depth(&self) -> f64 {
        self.size[2] / 2.0
    }

    /// The moves of a cut at `spot`, read back as a file's are.
    fn moves(&self, spot: Spot) -> Interpreted {
        let middle = self.places.chuck.middle[0];
        let y = spot.across.map_or(middle, |[low, high]| middle.max(low).min(high.max(low)));
        let at = |x: f64, z: f64| [x, y, z];
        let (from, to) = (spot.from.min(spot.to), spot.from.max(spot.to));
        let way = [at(from, self.travel), at(from, -spot.depth), at(to, -spot.depth), at(to, self.travel)];
        let segment = |(k, pair): (usize, &[[f64; 3]])| Segment { from: pair[0], to: pair[1], rapid: k == 2, feed: 1.0, tool: 1, rpm: 0, line: k as u32 + 1 };
        Interpreted {
            segments: way.windows(2).enumerate().map(segment).collect(),
            at_top: [from, to].map(|x| AtTop { x, tool: 1, line: 1 }).to_vec(),
            ..Interpreted::default()
        }
    }

    /// How far the bit must stick out for the collet and the housing over it to
    /// keep off the bar as nothing has cut it, mm.
    fn off_the_bar(&self, spot: Spot) -> f64 {
        let (tool, middle) = (&self.tool.tool, self.places.chuck.middle[0]);
        let edges = tool.profile().radius_at(0.0);
        let tip = self.axis_depth() - spot.depth;
        let over = over_a_bit(self.places.holder, tool.shank_diameter);
        let each = over.into_iter().flatten().filter(|(radius, _)| radius + holder_margin(CELL) >= edges).map(|(radius, up)| {
            let roof = spot.across.map_or(self.axis_depth(), |[low, high]| self.places.roof(low - middle - radius, high - middle + radius));
            roof + CLEARANCE - tip - up
        });
        each.fold(0.0, f64::max)
    }

    /// What keeps a tool from `spot` however deep it cuts, or the range a file
    /// that cuts there lets the bit stick out within and why there is none.
    fn asked(&self, spot: Spot) -> Result<(StickOut, Option<String>), Vec<String>> {
        let (read, tools) = (self.moves(spot), std::slice::from_ref(&self.tool));
        let mut near = self.places.too_near(&read.segments, tools);
        near.extend(self.places.too_near_at_top(&read.at_top, tools));
        if !near.is_empty() {
            return Err(near);
        }
        let mut on_axis = OnAxis::of(&self.places);
        on_axis.keep_off(&self.places, &read.segments, tools, self.machine)?;
        Ok(asked_on_axis(self.machine, &self.tool, &read, self.size[2], Some(self.off_the_bar(spot)), &on_axis))
    }

    /// The range a file lets the bit stick out within wherever it cuts, and why
    /// there is none.
    fn seat(&self) -> (StickOut, Option<String>) {
        let middle = self.size[0] / 2.0;
        let read = self.moves(Spot { from: middle, to: middle, across: None, depth: -self.travel });
        asked_on_axis(self.machine, &self.tool, &read, self.size[2], None, &OnAxis::of(&self.places))
    }

    /// Where along the bar what is asked may change, from one wall to the other
    /// or the bar's free end, in order.
    fn changes(&self) -> Vec<f64> {
        let (places, long) = (&self.places, self.size[0]);
        let far = places.second_chuck.or(places.tailstock).map_or(long, |place| place.from);
        let span = [places.chuck.to, far];
        let mut at = span.to_vec();
        at.extend(places.off_the_walls(span, &self.tool.tool));
        let housings = [towards(self.machine, Side::Left).map(|side| side.holder), towards(self.machine, Side::Right).map(|side| side.holder), Some(places.holder)];
        for (reach, _) in housings.into_iter().flatten().filter_map(|holder| Some(holder.spindle?).map(|(up, reach)| (reach, up))) {
            let off = reach + kept(places.keep);
            at.push(places.chuck.to + off);
            at.push(far - off);
        }
        at.extend(places.housing_over.iter().flatten().flat_map(|over| over.changes(places.keep)));
        at.retain(|x| (span[0]..=span[1]).contains(x));
        at.sort_by(f64::total_cmp);
        at.dedup_by(|a, b| *a - *b < 4.0 * INSIDE);
        at
    }

    /// The stretch from `from` to `to`, in which nothing but what is kept
    /// round the edge of a plain cylinder changes: what its worst place asks.
    fn stretch(&self, [from, to]: [f64; 2], out: f64) -> ReachStretch {
        let deep = self.axis_depth();
        let asked = [from + INSIDE, (from + to) / 2.0, to - INSIDE].map(|x| self.asked(Spot { from: x, to: x, across: None, depth: deep }));
        let mut most: f64 = 0.0;
        for one in asked {
            match one {
                Err(why) => return ReachStretch { from, to, deepest: None, to_the_axis: None, why: why.into_iter().next() },
                Ok((range, _)) => most = most.max(range.least.unwrap_or(0.0)),
            }
        }
        // To the hundredth down, but for the axis itself.
        let deepest = if most <= out + 1e-9 { thousandth(deep) } else { ((deep - (most - out)) * 100.0 + 1e-6).floor().max(0.0) / 100.0 };
        ReachStretch { from, to, deepest: Some(deepest), to_the_axis: Some(most), why: None }
    }

    /// All of them, with the bit `out` out.
    fn stretches(&self, out: f64) -> Vec<ReachStretch> {
        let mut all: Vec<ReachStretch> = Vec::new();
        for pair in self.changes().windows(2) {
            let next = self.stretch([pair[0], pair[1]], out);
            match all.last_mut().filter(|last| (last.deepest, last.to_the_axis, &last.why) == (next.deepest, next.to_the_axis, &next.why)) {
                Some(last) => last.to = next.to,
                None => all.push(next),
            }
        }
        for one in &mut all {
            (one.from, one.to) = (thousandth(one.from), thousandth(one.to));
        }
        all
    }
}

/// To the thousandth, as lengths are said.
fn thousandth(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

/// How deep the bit of `ask` reaches along the bar of `project`. None on the
/// bed, and with no drawing.
pub fn reach(project: &Project, ask: &ReachAsk) -> Option<Reach> {
    let axis_depth = thousandth(Lying::at(ask.angle).size_in(project)[2] / 2.0);
    let refused = refused::of_the_bar(project);
    let mut answer = Reach { refused, axis_depth, stick_out: ask.stick_out, least: None, most: None, to_the_axis: None, stretches: Vec::new() };
    let over = match over(project, ask)? {
        Ok(over) => over,
        Err(why) => {
            answer.refused = Some(why);
            return Some(answer);
        }
    };
    let (seat, none) = over.seat();
    let (least, most) = (seat.least.unwrap_or(0.0), seat.most.unwrap_or(0.0));
    (answer.least, answer.most) = (seat.least, seat.most);
    let out = (ask.stick_out.unwrap_or(most) * 100.0 + 1e-6).floor() / 100.0;
    let stretches = over.stretches(out);
    answer.to_the_axis = stretches.iter().filter_map(|one| one.to_the_axis).reduce(f64::max);
    let wrong = none.or_else(|| {
        (out > most || out < least - 1e-9).then(|| format!("\"{}\" cannot stick out {} mm in a file on this bar: from {} to {} mm.", ask.tool.name, said(out), said(least), said(most)))
    });
    if wrong.is_some() {
        answer.refused = answer.refused.or(wrong);
        return Some(answer);
    }
    (answer.stick_out, answer.stretches) = (Some(out), stretches);
    Some(answer)
}

/// What a cut at `spot` asks of the bit of `ask` on the bar of `project`, and
/// what a step that makes it is refused in: how far the bit of `ask` is said to
/// stick out is not asked there. None on the bed, and with no drawing.
pub fn at_a_spot(project: &Project, ask: &ReachAsk, spot: Spot) -> Option<AtSpot> {
    let over = match over(project, ask)? {
        Ok(over) => over,
        Err(why) => return Some(AtSpot { stick_out: None, refused: vec![why], uncut_bar: false }),
    };
    // As a file writes them.
    let spot = Spot { from: thousandth(spot.from), to: thousandth(spot.to), depth: thousandth(spot.depth), ..spot };
    let (asked, read) = (over.asked(spot), over.moves(spot));
    let of_file = match refused::of_the_bar(project) {
        // The jaws not ticked, say: no step is cut, whatever it cuts.
        Some(why) => vec![why],
        None => kept_off(&mut String::new(), &read, std::slice::from_ref(&over.tool), over.machine, over.size[2], false, Some(&over.places)).err().unwrap_or_default(),
    };
    let (stick_out, of_bar) = asked.map_or((None, None), |(range, why)| (Some(range.least.unwrap_or(0.0)), why));
    let uncut_bar = of_file.is_empty() && of_bar.is_some();
    Some(AtSpot { stick_out, refused: if uncut_bar { of_bar.into_iter().collect() } else { of_file }, uncut_bar })
}
