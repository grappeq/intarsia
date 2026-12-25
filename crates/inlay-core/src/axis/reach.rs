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
//! nothing has cut it yet ([`OverTheBar`]).
//!
//! What a bit reaches is not what it cuts: how long its cutting edges are is
//! told beside it. A cut deeper than those is refused by its step in the lines
//! of [`of_a_cut`], and one right through a bar at a slant in that of
//! [`goes_through`]: a place says both.
//!
//! Every least there is grows by as much as a cut is deeper, but for a collet
//! that goes into the bit's own cut, so that the deepest cut follows from what
//! the axis itself, the deepest asked, needs.

use serde::Serialize;

use super::reach_bounds::{cuts, Bound, BoundBy, OverTheBar};
use super::{far_end, jaws_words, refused, said, swept, Angle, HoleOnBar, InFile, Places};
use crate::build::{cutting_length, goes_through, kept_off, of_a_cut, of_a_hole, right_through};
use crate::gcode::{Crossing, Interpreted, Segment};
use crate::project::{Machine, Project};
use crate::sim::{kept, Shank};
use crate::stick_out::{asked_on_axis, ceil_to, towards, OnAxis, Side, StickOut};
use crate::toolpath::ProgramTool;
use crate::tools::Tool;
use crate::turn::Lying;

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
    /// How deep the step goes in a pass, mm; None for the most any row of the
    /// tool for the bar's material does.
    pub pass: Option<f64>,
}

/// How deep the bit reaches along the bar.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reach {
    /// Why no step is cut on the bar as it is, and why not with the bit seated
    /// so, in words, one after the other where both are so. Where it is that the
    /// bar or a chuck would hit the bed or the back is not typed, the stretches
    /// are there all the same.
    pub refused: Option<String>,
    /// How deep the axis lies below the top of the bar as it lies, mm.
    pub axis_depth: f64,
    /// How far the bit sticks out here, and the least and the most a file on
    /// this bar lets it, wherever it cuts, mm. None where that is not known.
    /// Asked to stick out more or less than it can, it is taken, and the
    /// stretches are, as near to that as it can.
    pub stick_out: Option<f64>,
    pub least: Option<f64>,
    pub most: Option<f64>,
    /// How far it must stick out to reach the axis everywhere it may go, mm:
    /// more than `most` where it cannot. None where it may go nowhere.
    pub to_the_axis: Option<f64>,
    /// How deep the tool's cutting edges let it cut, from the top of the bar,
    /// mm: their length, or less where its cone or its rounding is not so high.
    /// None where it is not known.
    pub cutting_length: Option<f64>,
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
    /// How far below the top of the bar as it lies the collet and the housing let
    /// the tip go, mm, never below the axis; 0 where it reaches none of the bar.
    /// None where no tool goes. How long the cutting edges are is not in it.
    pub deepest: Option<f64>,
    /// How deep the tool cuts there: `deepest`, or no more than its cutting edges
    /// are long, where that is known. What a step may be given.
    pub cuts: Option<f64>,
    /// What `cuts` ends at.
    pub bound_by: Option<BoundBy>,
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
    /// And across it, in the frame the bar is cut in there. None for the middle
    /// of the bar with the material beside it as high as the bar is anywhere,
    /// which asks the most: off the middle of a round bar, and at a slant, a
    /// step may be cut that is refused so.
    pub across: Option<[f64; 2]>,
    /// Below the top of the bar as it lies, mm: of the tool's tip.
    pub depth: f64,
    /// The cut goes right through the bar on purpose, `depth` past its far side
    /// by what the step goes past it and a drill's point. A drill may, and is
    /// then asked for all the rest at that depth. An end mill is refused for no
    /// depth against the bar's own either way, and a ball end mill and a V-bit
    /// do not cut through: of those it says nothing.
    pub through: bool,
}

/// What a [`Spot`] asks of the bit.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AtSpot {
    /// How far the bit must stick out, mm. None where no tool goes.
    pub stick_out: Option<f64>,
    /// What a step that cuts there is refused in, word for word, with the bit
    /// as long as it is: for how deep it goes ([`of_a_cut`]), for what its file
    /// comes too near, and at a slant for going right through the bar. Empty
    /// where it is not. Nothing is asked of what a step has beside the place:
    /// its shapes, its rows and how far the machine travels.
    pub refused: Vec<String>,
    /// Those lines are of the collet, the housing or the shank against the bar's
    /// own material, which the simulation says of the step's file: it is so where
    /// no step before has cut the bar there.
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
    over_the_bar: OverTheBar,
}

/// What is asked on the bar of `project`: None on the bed and with no drawing,
/// and Err, the first line that says so, where a size that all of it hangs on
/// is not known.
fn over<'a>(project: &'a Project, ask: &ReachAsk) -> Option<Result<Over<'a>, String>> {
    swept::of(project).filter(|_| project.design.is_some())?;
    let lying = Lying::at(ask.angle);
    let size = lying.size_in(project);
    let made = || {
        let not_known = far_end::unsaid(project).or_else(|| jaws_words::unsaid(project));
        let places = Places::lying(project, lying).and_then(|places| not_known.map_or(Ok(places), Err))?;
        let file = InFile::of(project)?.ok_or("Internal error: the bar is not on the 4th axis.")?;
        let safe = ask.safe_height.unwrap_or(project.setup.safe_height);
        Ok(Over {
            machine: &project.machine,
            places: places.ok_or("Internal error: the bar is not on the 4th axis.")?,
            size,
            travel: file.travel(safe) + file.zero(size)[2],
            tool: ProgramTool { number: 1, tool: ask.tool.clone() },
            over_the_bar: OverTheBar::of(project, lying, &ask.tool, ask.pass),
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
        let segment = |(k, pair): (usize, &[[f64; 3]])| Segment { from: pair[0], to: pair[1], rapid: k == 2, feed: 1.0, tool: 1, rpm: 0, line: k as u32 + 1, turns: None };
        Interpreted {
            segments: way.windows(2).enumerate().map(segment).collect(),
            crossings: [from, to].map(|x| Crossing { x, z: self.travel, tool: 1, line: 1 }).to_vec(),
            ..Interpreted::default()
        }
    }

    /// Where a cut lies across the bar, counted from its middle.
    fn from_the_middle(&self, spot: Spot) -> Option<[f64; 2]> {
        spot.across.map(|across| across.map(|y| y - self.places.chuck.middle[0]))
    }

    /// What the collet and the housing over the bit ask of a cut at `spot` to
    /// keep off the bar as nothing has cut it.
    fn off_the_bar(&self, spot: Spot) -> impl Iterator<Item = Bound> {
        self.over_the_bar.bounds(&self.places, &self.tool.tool, spot.depth, self.from_the_middle(spot), self.axis_depth())
    }

    /// What keeps a tool from `spot` however deep it cuts, or the range a file
    /// that cuts there lets the bit stick out within and why there is none.
    fn asked(&self, spot: Spot) -> Result<(StickOut, Option<String>), Vec<String>> {
        let (read, on_axis) = self.kept_off(spot)?;
        let holder = self.off_the_bar(spot).map(|bound| bound.needs).fold(0.0, f64::max);
        Ok(asked_on_axis(self.machine, &self.tool, &read, self.size[2], Some(holder), &on_axis))
    }

    /// What bounds a cut at `spot`, and how far the bit must stick out for it.
    fn bounds(&self, spot: Spot) -> Result<(Vec<Bound>, f64), Vec<String>> {
        let (read, on_axis) = self.kept_off(spot)?;
        let least = |on_axis: &OnAxis| asked_on_axis(self.machine, &self.tool, &read, self.size[2], None, on_axis).0.least.unwrap_or(0.0);
        // As a file says a length.
        let up = |length: f64| ceil_to(length, 100.0).max(0.0);
        let of_the_file = |by: BoundBy, needs: f64| Bound { by, needs, by_depth: needs };
        let (alone, beside) = (least(&OnAxis::of(&self.places)), least(&on_axis));
        let mut all: Vec<Bound> = self.off_the_bar(spot).map(|bound| Bound { needs: up(bound.needs), by_depth: up(bound.by_depth), ..bound }).collect();
        // The least a bit alone must stick out is for its cutting edges to be
        // out of the collet, which it always does, or for the tip to get so low.
        let edges = [self.tool.tool.flute_length, self.tool.tool.shoulder_length].into_iter().flatten().fold(0.0, f64::max);
        if alone > up(edges) {
            all.push(of_the_file(BoundBy::ZTravel, alone));
        }
        if beside > alone {
            all.push(of_the_file(BoundBy::Housing, beside));
        }
        let most = all.iter().map(|bound| bound.needs).fold(beside, f64::max);
        Ok((all, most))
    }

    /// The moves of a cut at `spot` and what they ask of a bit to keep the
    /// housing off what holds the bar; or what keeps a tool from there however
    /// far it sticks out.
    fn kept_off(&self, spot: Spot) -> Result<(Interpreted, OnAxis), Vec<String>> {
        let (read, tools) = (self.moves(spot), std::slice::from_ref(&self.tool));
        let crossed = self.places.crossed(&read.crossings);
        let moves = read.segments.iter().chain(&crossed);
        let near = self.places.too_near(moves.clone(), tools);
        if !near.is_empty() {
            return Err(near);
        }
        let mut on_axis = OnAxis::of(&self.places);
        on_axis.keep_off(&self.places, moves, tools, self.machine)?;
        Ok((read, on_axis))
    }

    /// What the step of a cut at `spot` says of how deep it goes, before there is
    /// a file: a drilling, where the cut is the `hole` of one.
    fn too_deep(&self, spot: Spot, hole: bool) -> Vec<String> {
        if hole {
            return of_a_hole(&self.tool.tool, spot.depth, self.size[2], spot.through);
        }
        let across = self.from_the_middle(spot);
        let stands = |within: f64| across.map_or(0.0, |[low, high]| thousandth(self.axis_depth() - self.places.roof(low - within, high + within)));
        of_a_cut(&self.tool.tool, spot.depth, self.size[2], spot.through, stands)
    }

    /// And, once there is one, of a cut right through the bar at a slant.
    fn through_the_bar(&self, spot: Spot) -> Option<String> {
        let bar = self.places.slanted?;
        let half = [self.size[1] / 2.0, self.size[2] / 2.0];
        let [low, high] = spot.across.unwrap_or([half[0]; 2]);
        let cut = Segment { from: [spot.from, low, -spot.depth], to: [spot.from, high, -spot.depth], rapid: false, feed: 1.0, tool: 1, rpm: 0, line: 1, turns: None };
        goes_through(&bar, half, &[cut], std::slice::from_ref(&self.tool), &|_| true).then(|| right_through(&bar))
    }

    /// What the simulation says of the shank in the bar's own material, where
    /// how long the cutting edges are is not typed and no builder looks.
    fn shank_in_the_bar(&self, spot: Spot) -> Option<String> {
        let shank = Shank::of(&self.tool.tool)?;
        let within = shank.diameter / 2.0;
        let stands = self.from_the_middle(spot).map_or(0.0, |[low, high]| self.axis_depth() - self.places.roof(low - within, high + within));
        (spot.depth - stands > shank.from + 1e-9).then(|| shank.problem())
    }

    /// The range a file lets the bit stick out within wherever it cuts, and why
    /// there is none.
    fn seat(&self) -> (StickOut, Option<String>) {
        let middle = self.size[0] / 2.0;
        let read = self.moves(Spot { from: middle, to: middle, across: None, depth: -self.travel, through: false });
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
        let housings = [towards(self.machine, Side::Left).holder, towards(self.machine, Side::Right).holder, places.holder];
        for (reach, _) in housings.into_iter().filter_map(|holder| Some(holder.spindle?).map(|(up, reach)| (reach, up))) {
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
        let asked = [from + INSIDE, (from + to) / 2.0, to - INSIDE].map(|x| self.bounds(Spot { from: x, to: x, across: None, depth: deep, through: false }));
        let (mut most, mut bounds) = (0.0f64, Vec::<Bound>::new());
        for one in asked {
            match one {
                Err(why) => return ReachStretch { from, to, deepest: None, cuts: None, bound_by: None, to_the_axis: None, why: why.into_iter().next() },
                Ok((all, asks)) => {
                    most = most.max(asks);
                    bounds.extend(all);
                }
            }
        }
        // To the hundredth down, but for the axis itself.
        let whole = (deep, BoundBy::Axis);
        let (deepest, by) = bounds.iter().map(|bound| (bound.deepest(deep, out), bound.by)).fold(whole, |least, one| if one.0 < least.0 { one } else { least });
        let deepest = if by == BoundBy::Axis { thousandth(deep) } else { deepest };
        let (cuts, by) = cuts(&self.tool.tool, deepest, by);
        ReachStretch { from, to, deepest: Some(deepest), cuts: Some(cuts), bound_by: Some(by), to_the_axis: Some(most), why: None }
    }

    /// All of them, with the bit `out` out.
    fn stretches(&self, out: f64) -> Vec<ReachStretch> {
        let mut all: Vec<ReachStretch> = Vec::new();
        for pair in self.changes().windows(2) {
            let next = self.stretch([pair[0], pair[1]], out);
            match all.last_mut().filter(|last| (last.deepest, last.bound_by, last.to_the_axis, &last.why) == (next.deepest, next.bound_by, next.to_the_axis, &next.why)) {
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
    let cutting_length = cutting_length(&ask.tool).map(thousandth);
    let mut answer = Reach { refused, axis_depth, stick_out: ask.stick_out, least: None, most: None, to_the_axis: None, cutting_length, stretches: Vec::new() };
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
    let asked = (ask.stick_out.unwrap_or(most) * 100.0 + 1e-6).floor() / 100.0;
    // As near to what is asked as it can.
    let out = asked.max(least).min(most);
    let stretches = over.stretches(out);
    answer.to_the_axis = stretches.iter().filter_map(|one| one.to_the_axis).reduce(f64::max);
    let seated = none.is_none();
    let wrong = none.or_else(|| {
        (asked > most || asked < least - 1e-9).then(|| format!("\"{}\" cannot stick out {} mm in a file on this bar: from {} to {} mm.", ask.tool.name, said(asked), said(least), said(most)))
    });
    let lines: Vec<String> = answer.refused.into_iter().chain(wrong).collect();
    answer.refused = (!lines.is_empty()).then(|| lines.join(" "));
    if seated {
        (answer.stick_out, answer.stretches) = (Some(out), stretches);
    }
    Some(answer)
}

/// What a cut at `spot` asks of the bit of `ask` on the bar of `project`, and
/// what a step that makes it is refused in: how far the bit of `ask` is said to
/// stick out is not asked there. None on the bed, and with no drawing.
pub fn at_a_spot(project: &Project, ask: &ReachAsk, spot: Spot) -> Option<AtSpot> {
    at(project, ask, spot, None)
}

/// As [`at_a_spot`], of a hole of a drilling ([`super::drilled_on_bar`]): of a
/// drill they are one, and a flat end mill standing in for one is held to what a
/// drilling refuses it in, not a pocket. It is taken to start at the surface:
/// one that starts lower may be cut where it is refused so.
///
/// What the build of its step refuses it in ([`HoleOnBar::refused`]) is said
/// first, after what keeps every step off the bar, and is then all that is said,
/// as the build stops there; `uncut_bar` is false of it. How far the bit must
/// stick out is said all the same, None where no tool goes.
pub fn at_a_hole(project: &Project, ask: &ReachAsk, hole: &HoleOnBar) -> Option<AtSpot> {
    at(project, ask, hole.spot, Some(&hole.refused))
}

/// `hole`: the cut is a hole of a drilling, whose build refuses it in these.
fn at(project: &Project, ask: &ReachAsk, spot: Spot, hole: Option<&[String]>) -> Option<AtSpot> {
    let over = match over(project, ask)? {
        Ok(over) => over,
        Err(why) => return Some(AtSpot { stick_out: None, refused: vec![why], uncut_bar: false }),
    };
    // As a file writes them.
    let across = spot.across.map(|[a, b]| [thousandth(a.min(b)), thousandth(a.max(b))]);
    let spot = Spot { from: thousandth(spot.from), to: thousandth(spot.to), across, depth: thousandth(spot.depth), through: spot.through };
    let (asked, read) = (over.asked(spot), over.moves(spot));
    // In the order a step is asked, which ends at the first that refuses it. The
    // bar would hit the bed, say: no step is cut, whatever it cuts.
    let mut of_step: Vec<String> = refused::of_the_bar(project).into_iter().collect();
    if of_step.is_empty() {
        of_step.extend(hole.into_iter().flatten().cloned());
    }
    if of_step.is_empty() {
        of_step = over.too_deep(spot, hole.is_some());
    }
    if of_step.is_empty() {
        let tools = std::slice::from_ref(&over.tool);
        of_step = kept_off(&mut String::new(), &read, tools, over.machine, over.size[2], false, Some(&over.places)).err().unwrap_or_default();
    }
    if of_step.is_empty() {
        of_step.extend(over.through_the_bar(spot));
    }
    let (stick_out, of_bar) = asked.map_or((None, None), |(range, why)| (Some(range.least.unwrap_or(0.0)), why));
    let of_bar: Vec<String> = over.shank_in_the_bar(spot).into_iter().chain(of_bar).collect();
    let uncut_bar = of_step.is_empty() && !of_bar.is_empty();
    Some(AtSpot { stick_out, refused: if uncut_bar { of_bar } else { of_step }, uncut_bar })
}
