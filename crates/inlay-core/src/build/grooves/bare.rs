//! Whether what of a cutter does not cut keeps out of the bar: its shank, and its side over where its
//! cutting edges end. Of the grooves' step ([`Goes::checked`]), and what a thread on the bar asks the same with
//! ([`Bare`], [`super::super::bar_thread`]).
//!
//! - **The cutting edges may cut the bar**, also where it was never turned to size. What does not cut may
//!   not go in: that refuses the step.
//! - **The bar counts as the lathe profiles left it**, with the ridges they leave over the part
//!   ([`Along::ridge_at`]), and of it is taken off what the mills before one in this step have certainly
//!   taken ([`Bar::under`]). A mill is asked after only where it goes ([`Depths::over`]).
//! - **In a bar that is turned to size** it is asked depth by depth, and what the depths before took is no
//!   longer in the way ([`Went::took`]): the part lets a shank down to its land, and a round bar is lower
//!   beside a straight groove than over its middle. The first depth meets all of the groove that is ahead,
//!   which on a slope stands higher than where the mill is.
//! - **Whether to turn the bar down helps** is asked the same way, as though it stood at the part.
//! - **What is known to cut** is as long as the cutting edges are said to be. Where that is not said, a
//!   V's slanted side, and of a straight mill nothing: its side is then not asked after.
//! - **Where a shank begins that no length says** is not known: the mill cuts, and is warned of where the
//!   shank would go in if it began as low as it can, where the mill reaches its full width.

use std::cell::Cell;

use super::bar::Bar;
use super::passes::{Depths, Into, Place};
use super::super::lathe::hundredth;
use super::super::num;
use super::super::turning_tasks::{part_of, up, OnTheAxis, SAME_PLACE};
use crate::geom::length;
use crate::lathe::faces::Cutter;
use crate::project::Project;
use crate::sim::{Shank, ToolProfile, RAPID_SLACK, SHANK_SLACK};
use crate::tools::{Tool, ToolKind};
use crate::views::Shape;

/// How far apart the places are at which the bar is asked under what does not cut, besides its corners, mm.
const APART: f64 = 0.05;
/// Material so near beside a straight mill is at its side, mm: the finest cell of the list's simulation,
/// which counts it so (`Known::of` in `around/run.rs`).
const BESIDE: f64 = 0.05;
/// Of how thick the bar is so much counts for nothing in words, mm.
const HAIR: f64 = 0.001;
/// The most a ridge of a lathe profile stands on a cylinder, mm (`ON_A_CYLINDER` in `lathe/finish.rs`), and
/// by how much a slope rises at the least so far along it: half a degree there. What a part's flat pieces
/// stand out of a cylinder is less.
const ON_A_CYLINDER: f64 = 0.01;
const ALONG: f64 = 0.25;
const RISES: f64 = 0.0022;
/// So little lower than it was put in the bar is not turned, mm.
const SAME: f64 = 1e-6;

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
    /// The most the bar may stand higher than it is known to where it is turned.
    ridge: f64,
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
            ridge: 0.0,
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
            ridge: 0.0,
            name: format!("the shank of \"{}\"", tool.name),
            known: format!("{} mm wide from {} mm over its tip on", num(shank.diameter), num(shank.from)),
            needs: "more room over its tip",
            taken: None,
        }
    }

    /// How far out the bar may stand under it, at the place `x` along the bar.
    fn limit(&self, place: &Place, x: f64) -> f64 {
        place.low + self.from + self.slack - self.ridge + self.body.height((x - place.x).abs().min(self.body.radius)).unwrap_or(f64::INFINITY)
    }

    /// Where it goes into the bar at the `places`, the nearest to a stretch of the bar, of what `counts`.
    pub(in super::super) fn goes_in(&self, bar: &Bar, places: &[Place], [from, to]: [f64; 2], counts: impl Fn(&Place, f64) -> bool) -> Option<Hit> {
        self.goes_in_at(bar, places, [from, to], |i, x| counts(&places[i], x))
    }

    /// The same, of what `counts` at a place by its number.
    fn goes_in_at(&self, bar: &Bar, places: &[Place], [from, to]: [f64; 2], counts: impl Fn(usize, f64) -> bool) -> Option<Hit> {
        let r = self.body.radius + self.beside;
        let past = |x: f64| (from - x).max(x - to).max(0.0);
        let mut nearest: Option<Hit> = None;
        for (i, place) in places.iter().enumerate() {
            let sides = [place.x - r, place.x + r];
            if bar.stands(place, sides, r) <= place.low + self.from + self.slack - self.ridge {
                continue;
            }
            let count = (2.0 * r / APART).ceil() as usize;
            let tried = (0..=count).map(|k| sides[0] + 2.0 * r * k as f64 / count as f64);
            for x in tried.chain(bar.corners(sides)) {
                let out = bar.stands(place, [x, x], r);
                let nearer = nearest.is_none_or(|least| past(x) < least.past || (past(x) == least.past && out > least.out));
                if out > self.limit(place, x) && nearer && counts(i, x) {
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
    /// The bar as it was put in.
    pub(super) shape: Shape,
    /// The most the ridges of the lathe profiles above stand on a slope, mm, and of those there would be were
    /// the bar turned down to the part.
    pub(super) ridge: [f64; 2],
}

/// The most the ridges of the lathe profiles above step `index` stand on a slope of the part `id`, mm: of those
/// that turn it all round and are not suppressed. None without one.
pub(super) fn ridge_above(project: &Project, index: usize, id: u32) -> Option<f64> {
    let above = project.steps[..index].iter().filter(|step| !project.is_suppressed(step)).filter_map(|step| step.task.all_round());
    above.filter(|task| part_of(project, task.model).is_some_and(|part| part.id == id)).map(|task| task.ridge).reduce(f64::max)
}

/// A mill on one run, depth by depth, in the bar as it stands or as though that were `turned` to the part.
struct Went<'a> {
    run: &'a [Place],
    /// The run's places in order along the bar.
    in_order: Vec<usize>,
    depths: Depths,
    turned: bool,
    /// How far aside of its middle it may take all there is at the most: as high as its edges end.
    wide: f64,
    /// The place of the run that took what was asked after last: most often that of what is asked next.
    last: Cell<usize>,
}

/// A place at which what does not cut is asked after: where that is, and the two of the run it lies between,
/// or the one that it is.
#[derive(Clone, Copy)]
struct Asked {
    place: Place,
    of: [usize; 2],
}

impl Went<'_> {
    /// The places at which the mill is down, and between them those at which a corner of a square bar is up.
    fn places(&self, bar: &Bar) -> Vec<Asked> {
        let over = |i: usize| self.depths.over.iter().any(|over| over[i]);
        let down = (0..self.run.len()).filter(|i| over(*i)).map(|i| Asked { place: self.run[i], of: [i, i] });
        let between = (1..self.run.len()).filter(|i| !self.turned && over(i - 1) && over(*i));
        let corners = between.flat_map(|i| bar.corners_up(&self.run[i - 1], &self.run[i]).into_iter().map(move |place| Asked { place, of: [i - 1, i] }));
        down.chain(corners).collect()
    }

    /// Whether the mill has taken all there was over `low`, counted from the axis at the place asked after,
    /// so far `aside` and at `x` along the bar, once it has cut so many `depths`. `high` is how high the bar
    /// stands there.
    fn took(&self, cutter: &Cutter, place: &Place, depths: usize, [x, aside]: [f64; 2], [low, high]: [f64; 2]) -> bool {
        let to = &self.depths.to[depths];
        let took = |i: usize| {
            let at = &self.run[i];
            let (sin, cos) = (at.angle - place.angle).to_radians().sin_cos();
            // A mill goes on straight up, so that it took what is between two places that it took.
            cos > 0.0 && [low, high].iter().all(|up| {
                let off = length(at.x - x, aside * cos + up * sin);
                off < self.wide && cutter.profile.height(off).is_some_and(|rises| up * cos - aside * sin >= to[i] + rises)
            })
        };
        if took(self.last.get()) {
            return true;
        }
        let from = self.in_order.partition_point(|i| self.run[*i].x <= x - self.wide);
        let found = self.in_order[from..].iter().take_while(|i| self.run[**i].x < x + self.wide).find(|i| took(**i));
        found.inspect(|i| self.last.set(**i)).is_some()
    }
}

impl Goes<'_> {
    /// What of it is known not to cut.
    fn known(&self, along: &Along) -> Vec<Bare> {
        let Goes { tool, cutter, .. } = *self;
        let shank = cutter.shank.map(|shank| Bare::shank(tool, &shank, SHANK_SLACK));
        let side = match tool.kind {
            ToolKind::VBit => Some(Bare::side(tool, cutter, SHANK_SLACK)),
            _ => tool.flute_length.map(|_| {
                let side = Bare::side(tool, cutter, RAPID_SLACK);
                Bare { body: ToolProfile::flat(tool.diameter), beside: BESIDE, ..side }
            }),
        };
        shank.into_iter().chain(side).map(|bare| Bare { ridge: along.ridge[1], ..bare }).collect()
    }

    /// How the mill goes over a run, in the bar as it stands or as though that were `turned` to the part.
    /// None where there is nothing to cut.
    fn went<'r>(&self, bar: &Bar, run: &'r [Place], along: &Along, turned: bool) -> Option<Went<'r>> {
        let r = self.cutter.profile.radius;
        // Past the part a profile leaves the bar as thick as the part's end at the most.
        let on_it = |x: f64| x.clamp(along.part.ends[0], along.part.ends[1]);
        let tops: Vec<[f64; 2]> = run.iter().map(|place| {
            let part = if turned { along.part.outline.furthest(on_it(place.x - r), on_it(place.x + r)) } else { f64::INFINITY };
            bar.under(&self.cutter.profile, place).map(|top| top.min(part))
        }).collect();
        let depths = Depths::of(self.into, run, &tops, self.nothing)?;
        let mut in_order: Vec<usize> = (0..run.len()).collect();
        in_order.sort_by(|a, b| run[*a].x.total_cmp(&run[*b].x));
        let wide = self.cutter.profile.radius_at(edges_of(self.tool, self.cutter));
        Some(Went { run, in_order, depths, turned, wide, last: Cell::new(0) })
    }

    /// Whether `bare` goes into the bar at a place, at `x` along the bar, in any of the depths. Of a bar that is
    /// turned to size does not count what the depths before took: what of the groove is ahead of the mill.
    fn goes_into(&self, bare: &Bare, bar: &Bar, went: &Went, asked: &Asked, x: f64, along: &Along) -> bool {
        let Asked { place, of } = asked;
        // No further aside than it is wide there: a square bar's corner beside it is not under it.
        let half = ((bare.body.radius + bare.beside).powi(2) - (x - place.x).powi(2)).max(0.0).sqrt();
        let stands = bar.stands(place, [x, x], half);
        // And a little to either side: at an end of the part a profile leaves the bar that much longer.
        let part = along.part.outline.furthest(x - APART, x + APART);
        let out = if went.turned { stands.min(part) } else { stands };
        let whole = !went.turned && stands >= along.shape.roof_over(place.angle, -half, half) - SAME;
        let ridge = if whole { 0.0 } else { along.ridge_at(x, along.ridge[usize::from(went.turned)]) };
        let limit = |low: f64| bare.limit(&Place { low, ..*place }, x) + bare.ridge;
        if out > part + bare.slack {
            return out + ridge > limit(place.low);
        }
        let half = half.min(out);
        let count = (2.0 * half / APART).ceil().max(1.0) as usize;
        (1..went.depths.to.len()).filter(|k| of.iter().any(|i| went.depths.over[k - 1][*i])).any(|k| {
            let limit = limit(of.iter().map(|i| went.depths.to[k][*i]).fold(f64::INFINITY, f64::min));
            out + ridge > limit && (0..=count).map(|i| half * (2.0 * i as f64 / count as f64 - 1.0)).any(|aside| {
                let high = (out * out - aside * aside).max(0.0).sqrt();
                // The ridges are gone with the first depth.
                let low = if k == 1 { limit - ridge } else { limit };
                high + ridge > limit && !went.took(self.cutter, place, k - 1, [x, aside], [low, high.max(low)])
            })
        })
    }

    /// Where `bare` goes into what stands of the bar, the nearest to the grooves, and whether turning the
    /// bar down to the part helps. One where it does not goes before a nearer one where it does.
    fn meets(&self, bare: &Bare, bar: &Bar, runs: &[&[Place]], along: &Along) -> Option<(Hit, bool)> {
        runs.iter().filter_map(|run| self.meets_on(bare, bar, run, along)).min_by(|(a, a_helps), (b, b_helps)| a_helps.cmp(b_helps).then(a.past.total_cmp(&b.past)).then(b.out.total_cmp(&a.out)))
    }

    /// The same on one run.
    fn meets_on(&self, bare: &Bare, bar: &Bar, run: &[Place], along: &Along) -> Option<(Hit, bool)> {
        let every: Vec<Place> = run.iter().copied().chain(run.windows(2).flat_map(|w| bar.corners_up(&w[0], &w[1]))).collect();
        bare.goes_in(bar, &every, along.grooves, |_, _| true)?;
        let hit = |turned: bool| {
            let went = self.went(bar, run, along, turned)?;
            let mut asked = went.places(bar);
            if self.later {
                asked.retain(|asked| bar.under(&bare.body, &asked.place)[1] > asked.place.low + bare.from + bare.slack - along.ridge[usize::from(turned)]);
            }
            let places: Vec<Place> = asked.iter().map(|asked| asked.place).collect();
            bare.goes_in_at(bar, &places, along.grooves, |i, x| self.goes_into(bare, bar, &went, &asked[i], x, along))
        };
        let stands = hit(false)?;
        Some(hit(true).map_or((stands, true), |turned| (turned, false)))
    }

    /// What refuses the step where something of the mill that is known not to cut would go into the bar on
    /// its `runs`, or what it is to be warned of where its shank may.
    pub(super) fn checked(&self, bar: &Bar, runs: &[&[Place]], along: &Along) -> Result<Option<String>, String> {
        let met = self.known(along).into_iter().filter_map(|bare| self.meets(&bare, bar, runs, along).map(|(hit, helps)| (bare, hit, helps)));
        // What no turning of the bar mends first, and then the nearest.
        if let Some((bare, hit, helps)) = met.min_by(|(_, a, a_helps), (_, b, b_helps)| a_helps.cmp(b_helps).then(a.past.total_cmp(&b.past))) {
            return Err(self.refused(&bare, &hit, helps, along));
        }
        let lowest = lowest_shank(self.tool, self.cutter).map(|shank| Bare { ridge: along.ridge[1], ..Bare::shank(self.tool, &shank, SHANK_SLACK) });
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
    /// How much higher than the part the ridges of a lathe profile may stand at a place along the bar, that
    /// stand no more than `ridge` on a slope.
    fn ridge_at(&self, x: f64, ridge: f64) -> f64 {
        let outline = &self.part.outline;
        let level = [x - ALONG, x + ALONG].iter().any(|beside| (outline.at(*beside) - outline.at(x)).abs() <= RISES);
        if level { ridge.min(ON_A_CYLINDER) } else { ridge }
    }

    /// How thick the bar stands where something goes into it, and where that is, in words.
    fn stands(&self, hit: &Hit) -> (String, String) {
        let end = if hit.x < self.grooves[0] { "low" } else { "far" };
        let place = if hit.past < 0.005 { format!("at {} mm from the part's low end", hundredth(hit.x - self.part.ends[0])) } else { format!("{} mm past the grooves' {end} end", hundredth(hit.past)) };
        (up(2.0 * hit.out - HAIR), place)
    }
}
