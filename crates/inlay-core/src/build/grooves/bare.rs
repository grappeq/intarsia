//! Whether what of a cutter does not cut keeps out of the bar: its shank, and its side over where its
//! cutting edges end. Of the grooves' step ([`Goes::checked`]), and what a thread on the bar asks the same with
//! ([`Bare`], [`super::super::bar_thread`]).
//!
//! - **The cutting edges may cut the bar**, also where it was never turned to size. What does not cut may
//!   not go in: that refuses the step.
//! - **The bar counts as the lathe profiles left it**, and of it is taken off what the mills before one
//!   in this step have certainly taken ([`Bar::under`]), but nothing of what the mill itself takes. A
//!   mill is asked after only where it goes ([`passes::gone_over`]).
//! - **In a bar that is turned to size** what the mill's own passes took before it is down is no longer in
//!   the way ([`Goes::takes_itself`]): the part lets a shank down to its land, and a round bar is lower
//!   beside a straight groove than over its middle.
//! - **What is known to cut** is as long as the cutting edges are said to be. Where that is not said, a
//!   V's slanted side, and of a straight mill nothing: its side is then not asked after.
//! - **Where a shank begins that no length says** is not known: the mill cuts, and is warned of where the
//!   shank would go in if it began as low as it can, where the mill reaches its full width.

use std::f64::consts::FRAC_PI_2;

use super::bar::Bar;
use super::passes::{self, Into, Place};
use super::super::lathe::hundredth;
use super::super::num;
use super::super::turning_tasks::{up, OnTheAxis, SAME_PLACE};
use crate::geom::length;
use crate::lathe::faces::Cutter;
use crate::sim::{Shank, ToolProfile, RAPID_SLACK, SHANK_SLACK};
use crate::tools::{Tool, ToolKind};

/// How far apart the places are at which the bar is asked under what does not cut, besides its corners, mm.
const APART: f64 = 0.05;
/// Material so near beside a straight mill is at its side, mm: the finest cell of the list's simulation,
/// which counts it so (`Known::of` in `around/run.rs`).
const BESIDE: f64 = 0.05;
/// Of how thick the bar is so much counts for nothing in words, mm.
const HAIR: f64 = 0.001;

/// How far over its tip the edges of a V end. Of any other mill, where its flute length is not typed, how
/// far over its tip it reaches its full width.
pub(in super::super) fn edges_of(tool: &Tool, cutter: &Cutter) -> f64 {
    tool.flute_length.unwrap_or_else(|| cutter.profile.height(cutter.profile.radius).unwrap_or(0.0))
}

/// The shank as low as it can begin, of a tool whose shank is wider than it cuts and that has no length that
/// says where it begins.
pub(in super::super) fn lowest_shank(tool: &Tool, cutter: &Cutter) -> Option<Shank> {
    let unknown = tool.shank_diameter > tool.diameter + 1e-9 && tool.shoulder_length.or(tool.flute_length).is_none();
    unknown.then(|| Shank { from: edges_of(tool, cutter), diameter: tool.shank_diameter })
}

/// How high a V is taken to cut, and what settles it, with no full stop. None where that is known.
pub(in super::super) fn edges_taken(tool: &Tool, cutter: &Cutter) -> Option<String> {
    tool.flute_length.is_none().then(|| format!("The flute length of \"{}\" is not typed, and it is taken to cut no higher than its slanted side, {} mm over its tip. Type that length", tool.name, num(edges_of(tool, cutter))))
}

/// What of a cutter does not cut: its underside and how far over the tip that is, how far beside it material
/// counts too, what of it in the bar does not count, its name, and in words where it is known to be or what
/// it is taken for.
pub(in super::super) struct Bare {
    body: ToolProfile,
    from: f64,
    beside: f64,
    slack: f64,
    pub(in super::super) name: String,
    pub(in super::super) known: String,
    /// What a mill has to have for it to keep out.
    needs: &'static str,
    pub(in super::super) taken: Option<String>,
}

/// Where something goes into the bar: how far past a stretch, at which place along the bar, and how far
/// out the bar stands there.
#[derive(Debug, Clone, Copy)]
pub(in super::super) struct Hit {
    pub(in super::super) past: f64,
    pub(in super::super) x: f64,
    pub(in super::super) out: f64,
}

impl Bare {
    pub(in super::super) fn side(tool: &Tool, cutter: &Cutter, slack: f64) -> Bare {
        let edges = edges_of(tool, cutter);
        Bare {
            body: ToolProfile { tip_radius: cutter.profile.radius_at(edges), ..cutter.profile.clone() },
            from: edges,
            beside: 0.0,
            slack,
            name: format!("the side of \"{}\"", tool.name),
            known: format!("which cuts no higher than {} mm over its tip", num(edges)),
            needs: "longer cutting edges",
            taken: edges_taken(tool, cutter),
        }
    }

    pub(in super::super) fn shank(tool: &Tool, shank: &Shank, slack: f64) -> Bare {
        Bare {
            body: ToolProfile::flat(shank.diameter),
            from: shank.from,
            beside: 0.0,
            slack,
            name: format!("the shank of \"{}\"", tool.name),
            known: format!("{} mm wide from {} mm over its tip on", num(shank.diameter), num(shank.from)),
            needs: "more room over its tip",
            taken: None,
        }
    }

    /// How far out the bar may stand under it, at the place `x` along the bar.
    fn limit(&self, place: &Place, x: f64) -> f64 {
        place.low + self.from + self.slack + self.body.height((x - place.x).abs().min(self.body.radius)).unwrap_or(f64::INFINITY)
    }

    /// Where it goes into the bar at the `places`, the nearest to a stretch of the bar, of what `counts`.
    pub(in super::super) fn goes_in(&self, bar: &Bar, places: &[Place], [from, to]: [f64; 2], counts: impl Fn(&Place, f64) -> bool) -> Option<Hit> {
        let r = self.body.radius + self.beside;
        let past = |x: f64| (from - x).max(x - to).max(0.0);
        let mut nearest: Option<Hit> = None;
        for place in places {
            let sides = [place.x - r, place.x + r];
            if bar.stands(place, sides, r) <= place.low + self.from + self.slack {
                continue;
            }
            let count = (2.0 * r / APART).ceil() as usize;
            let tried = (0..=count).map(|i| sides[0] + 2.0 * r * i as f64 / count as f64);
            for x in tried.chain(bar.corners(sides)) {
                let out = bar.stands(place, [x, x], r);
                let nearer = nearest.is_none_or(|least| past(x) < least.past || (past(x) == least.past && out > least.out));
                if out > self.limit(place, x) && nearer && counts(place, x) {
                    nearest = Some(Hit { past: past(x), x, out });
                }
            }
        }
        nearest
    }
}

/// A mill as the check of the grooves asks after it, with what it is to cut.
pub(super) struct Goes<'a> {
    pub(super) tool: &'a Tool,
    pub(super) cutter: &'a Cutter,
    pub(super) into: &'a Into,
    /// Less than this over where it goes is nothing for it to cut.
    pub(super) nothing: f64,
    /// Whether another mill of the step cut before it.
    pub(super) later: bool,
}

/// The grooves the mills go along: from where to where along the bar, and the part they are in.
pub(super) struct Along<'a> {
    pub(super) grooves: [f64; 2],
    pub(super) part: &'a OnTheAxis,
}

impl Goes<'_> {
    /// What of it is known not to cut.
    fn known(&self) -> Vec<Bare> {
        let Goes { tool, cutter, .. } = *self;
        let shank = cutter.shank.map(|shank| Bare::shank(tool, &shank, SHANK_SLACK));
        let side = match tool.kind {
            ToolKind::VBit => Some(Bare::side(tool, cutter, SHANK_SLACK)),
            _ => tool.flute_length.map(|_| {
                let side = Bare::side(tool, cutter, RAPID_SLACK);
                Bare { body: ToolProfile::flat(tool.diameter), beside: BESIDE, ..side }
            }),
        };
        shank.into_iter().chain(side).collect()
    }

    /// The places at which it is down on a run, and between them those at which a corner of a square bar is up.
    fn places(&self, bar: &Bar, run: &[Place]) -> Vec<Place> {
        let tops: Vec<[f64; 2]> = run.iter().map(|place| bar.under(&self.cutter.profile, place)).collect();
        let over = passes::gone_over(self.into, run, &tops, self.nothing);
        let down = run.iter().zip(&over).filter(|(_, over)| **over).map(|(place, _)| *place);
        let corners = run.windows(2).zip(over.windows(2)).filter(|(_, over)| over[0] && over[1]).flat_map(|(w, _)| bar.corners_up(&w[0], &w[1]));
        down.chain(corners).collect()
    }

    /// Whether `bare` would go into nothing but what the mill's edges take on its own way, at the place `x`
    /// along a bar that is turned to size and `out` from the axis there: what of the groove is ahead of the
    /// mill and stands over the land beside it. That is gone by then where no pass is deeper than `bare` is
    /// over the tip.
    fn takes_itself(&self, bare: &Bare, run: &[Place], place: &Place, x: f64, out: f64) -> bool {
        if bare.from < self.into.stepdown {
            return false;
        }
        // How far aside the pass before took all that is so high: a round or a slanted mill less than its width.
        let took = self.cutter.profile.radius_at(edges_of(self.tool, self.cutter).min(bare.from - self.into.stepdown));
        let half = ((bare.body.radius + bare.beside).powi(2) - (x - place.x).powi(2)).max(0.0).sqrt().min(out);
        let count = (2.0 * half / APART).ceil().max(1.0) as usize;
        let across = (0..=count).map(|i| half * (2.0 * i as f64 / count as f64 - 1.0));
        across.filter(|aside| (out * out - aside * aside).max(0.0).sqrt() > bare.limit(place, x)).all(|aside| {
            let round = (aside / out).asin();
            run.iter().map(|at| (at, (at.angle - place.angle).to_radians())).any(|(at, turned)| turned.abs() < FRAC_PI_2 && length(at.x - x, out * (round + turned).sin()) < took)
        })
    }

    /// Where `bare` goes into what stands of the bar, the nearest to the grooves, and whether turning the
    /// bar down to the part helps. One where it does not goes before a nearer one where it does.
    fn meets(&self, bare: &Bare, bar: &Bar, runs: &[&[Place]], along: &Along) -> Option<(Hit, bool)> {
        runs.iter().filter_map(|run| self.meets_on(bare, bar, run, along)).min_by(|(a, a_helps), (b, b_helps)| a_helps.cmp(b_helps).then(a.past.total_cmp(&b.past)).then(b.out.total_cmp(&a.out)))
    }

    /// The same on one run.
    fn meets_on(&self, bare: &Bare, bar: &Bar, run: &[Place], along: &Along) -> Option<(Hit, bool)> {
        let r = bare.body.radius + bare.beside;
        // And a little to either side: at an end of the part a profile leaves the bar that much longer.
        let part = |x: f64| along.part.outline.furthest(x - APART, x + APART);
        let under = |place: &Place, x: f64| {
            // No further aside than it is wide there: a square bar's corner beside it is not under it.
            let half = (r * r - (x - place.x).powi(2)).max(0.0).sqrt();
            let out = bar.stands(place, [x, x], half);
            out > bare.limit(place, x) && !(out <= part(x) + bare.slack && self.takes_itself(bare, run, place, x, out))
        };
        let every: Vec<Place> = run.iter().copied().chain(run.windows(2).flat_map(|w| bar.corners_up(&w[0], &w[1]))).collect();
        bare.goes_in(bar, &every, along.grooves, under)?;
        let mut places = self.places(bar, run);
        if self.later {
            places.retain(|place| bar.under(&bare.body, place)[1] > place.low + bare.from + bare.slack);
        }
        let by_the_part = bare.goes_in(bar, &places, along.grooves, |place, x| part(x) > bare.limit(place, x) && under(place, x));
        by_the_part.map(|hit| (hit, false)).or_else(|| bare.goes_in(bar, &places, along.grooves, under).map(|hit| (hit, true)))
    }

    /// What refuses the step where something of the mill that is known not to cut would go into the bar on
    /// its `runs`, or what it is to be warned of where its shank may.
    pub(super) fn checked(&self, bar: &Bar, runs: &[&[Place]], along: &Along) -> Result<Option<String>, String> {
        let met = self.known().into_iter().filter_map(|bare| self.meets(&bare, bar, runs, along).map(|(hit, helps)| (bare, hit, helps)));
        // What no turning of the bar mends first, and then the nearest.
        if let Some((bare, hit, helps)) = met.min_by(|(_, a, a_helps), (_, b, b_helps)| a_helps.cmp(b_helps).then(a.past.total_cmp(&b.past))) {
            return Err(self.refused(&bare, &hit, helps, along));
        }
        let lowest = lowest_shank(self.tool, self.cutter).map(|shank| Bare::shank(self.tool, &shank, SHANK_SLACK));
        let Some((hit, _)) = lowest.and_then(|bare| self.meets(&bare, bar, runs, along)) else { return Ok(None) };
        let (thick, place) = along.stands(&hit);
        Ok(Some(format!("The shank of \"{}\" may run into the bar, which stands {thick} mm thick {place}: where the shank begins is not known. Type the mill's flute length or its shoulder length.", self.tool.name)))
    }

    fn refused(&self, bare: &Bare, hit: &Hit, helps: bool, along: &Along) -> String {
        let Bare { name, known, needs, taken, .. } = bare;
        let (thick, place) = along.stands(hit);
        let stands = format!("The bar still stands {thick} mm thick {place}, and {name}");
        // Past the part a profile goes as far as its mills are wide.
        let wider = if hit.x < along.part.ends[0] - SAME_PLACE || hit.x > along.part.ends[1] + SAME_PLACE { " with a wider mill" } else { "" };
        let turn = format!("urn the bar down further there by a lathe profile{wider} above this step");
        match (taken, helps) {
            (Some(taken), true) => format!("{stands} may run into it. {taken}, or t{turn}."),
            (Some(taken), false) => format!("{stands} may run into it. {taken}."),
            (None, true) => format!("{stands}, {known}, would run into it. T{turn}, or take a mill with {needs}."),
            (None, false) => format!("{stands}, {known}, would run into it. To turn the bar down to the part is not enough there: take a mill with {needs}."),
        }
    }
}

impl Along<'_> {
    /// How thick the bar stands where something goes into it, and where that is, in words.
    fn stands(&self, hit: &Hit) -> (String, String) {
        let end = if hit.x < self.grooves[0] { "low" } else { "far" };
        let place = if hit.past < 0.005 { format!("at {} mm from the part's low end", hundredth(hit.x - self.part.ends[0])) } else { format!("{} mm past the grooves' {end} end", hundredth(hit.past)) };
        (up(2.0 * hit.out - HAIR), place)
    }
}
