//! Another part in the way of a cut at a slant.
//!
//! Two parts in one bar may stand one over the other as the bar is seen turned
//! to an angle, though they are clear of each other in it. A hole of the lower
//! one, drilled from there, goes through the upper.
//!
//! So the moves of the file a step tied to a part came to are held against
//! every other part, over all of the tool's width, its shank and its neck from
//! where they begin ([`over_the_edges`]): where a part surely is not above the
//! tool's underside, by what is known of where it is ([`super::room`]), the
//! tool stays clear of it. Where that cannot be shown
//! the step is refused ([`refusals`]), by its outline of the angle or, with
//! none at hand, by its box, which is larger than the part. A pocket's ring of
//! waste is kept off the outlines there are, and refused beside a part with
//! none before that ([`super::beside`]).
//!
//! **A step that holds shapes of two parts** goes into both of them, each for
//! its own shapes. It is built once more for each part alone, and those moves
//! are held against the others. The file that is given out is held against the
//! parts the step holds no shapes of; its own moves are not asked against the
//! parts it does hold shapes of, a known limit.

use super::at_slant::PAST;
use super::beside::stands;
use super::hangs_out::kept;
use super::room::{all, outlines, stretch, Page, Piece};
use super::{lyings, Lying};
use crate::axis::{over_the_edges, widest};
use crate::build::Built;
use crate::geom::boolean::intersection;
use crate::geom::{length, point_segment_distance, Point, Region};
use crate::project::{DesignRegion, PlacedModel, Project};
use crate::tools::Tool;

/// Nearer than this a tool beside a part, or over it, does not go into it, mm:
/// what the thinning of an outline and the rounding of a file come to.
const CLEAR: f64 = 0.02;

/// How far apart a slanting move is asked, mm.
const APART: f64 = 0.5;

/// What of a tool goes into a part: its cutting edges.
const EDGES: &str = "edges";

/// Rings a tool that is not flat is taken as, each as low as its inner edge.
const RINGS: usize = 16;

/// Why the file `built` of step `index` of `project` is not given: a line for
/// each part that is none of its own and that it could go into. `alone` builds
/// the same step on these of its shapes alone, None where nothing comes of it.
/// Empty for a step that is not tied to a part, on the bed and at every
/// quarter angle.
pub(crate) fn refusals(project: &Project, index: usize, built: &Built, alone: &dyn Fn(&[u32]) -> Option<Built>) -> Vec<String> {
    let Some(Lying::Slant(slant)) = lyings(project).get(index).copied() else { return Vec::new() };
    let Some(design) = project.design.as_ref().filter(|design| design.models.len() > 1) else { return Vec::new() };
    let Some(step) = project.steps.get(index).filter(|step| step.from_model.is_some()) else { return Vec::new() };
    let page = Page { slant, first: crate::views::size_of(project), seen: Lying::Slant(slant).size_in(project) };
    let shapes_of = |model: u32| -> Vec<&DesignRegion> {
        design.regions.iter().filter(|r| step.region_ids.contains(&r.id) && r.feature.as_ref().is_some_and(|f| f.model == model)).collect()
    };
    let held: Vec<&PlacedModel> = design.models.iter().filter(|m| !shapes_of(m.id).is_empty()).collect();
    let mut in_the_way: Vec<Option<By>> = vec![None; design.models.len()];
    // The file that is given out, against the parts it is on no shapes of.
    if held.len() > 1 {
        for (other, hit) in design.models.iter().zip(&mut in_the_way).filter(|(other, _)| held.iter().all(|m| m.id != other.id)) {
            all(design, other, page, &mut |piece| !goes_into(built, piece, page, &[], hit));
        }
    }
    for own in &held {
        let its = if held.len() > 1 { alone(&shapes_of(own.id).iter().map(|r| r.id).collect::<Vec<_>>()) } else { None };
        for (other, hit) in design.models.iter().zip(&mut in_the_way).filter(|(other, hit)| other.id != own.id && !is_cut(hit)) {
            // With no file for the one part alone, all of the step is asked,
            // but for what is cut inside the other's own shapes.
            let inside: Vec<Region> = match its {
                Some(_) => Vec::new(),
                None => shapes_of(other.id).iter().map(|r| Region::new(r.outer.clone())).collect(),
            };
            let file = its.as_ref().unwrap_or(built);
            all(design, other, page, &mut |piece| !goes_into(file, piece, page, &inside, hit));
        }
    }
    let angle = slant.angle();
    let said = |other: &PlacedModel, by: &By| {
        let name = &other.name;
        // Clear of the edges, it may yet stand in the way of what is over them,
        // past the end of the part that is cut.
        let (what, clear) = match by.part {
            EDGES => ("This cut".to_string(), "clear of each other".to_string()),
            part => (format!("The {part} of \"{}\"", by.tool), format!("clear of each other and of the {part}")),
        };
        let apart = format!("Move one of the parts along the bar until they are {clear}");
        if outlines(design, other, page).is_some() {
            return format!("{what} could go into \"{name}\", which is in its way with the bar turned to {angle}. {apart}.");
        }
        let mend = match stands(other, page.first, super::lying::shape_of(project)) {
            Some(true) => format!("Write its shapes for that angle, or move one of the parts along the bar until they are {clear}."),
            Some(false) => format!("{apart}."),
            None => format!("{apart}, or, if it stands inside the bar, write its shapes for that angle."),
        };
        format!("{what} could go into \"{name}\", which may be in its way with the bar turned to {angle}: it has no shapes seen from there where it is now. {mend}")
    };
    design.models.iter().zip(in_the_way).filter_map(|(other, hit)| hit.map(|by| said(other, &by))).collect()
}

/// What goes into a part: which part of which tool.
#[derive(Debug, Clone)]
struct By {
    part: &'static str,
    tool: String,
}

fn is_cut(by: &Option<By>) -> bool {
    by.as_ref().is_some_and(|by| by.part == EDGES)
}

/// Whether the edges of a tool of the file could go into what of a part is in
/// `piece`, its moves over the shapes `but` aside. Told in `by`, and so is the
/// first shank or neck that could: what the edges cut is said before that.
fn goes_into(file: &Built, piece: Piece, page: Page, but: &[Region], by: &mut Option<By>) -> bool {
    // What of it is in the bar: elsewhere there is no material.
    let [_, deep, thick] = page.first;
    let ring = kept(&piece.section, &|p| p[0]);
    let ring = kept(&ring, &|p| deep - p[0]);
    let ring = kept(&ring, &|p| p[1]);
    let section: Vec<Point> = kept(&ring, &|p| thick - p[1]).into_iter().map(|p| page.of(p)).collect();
    if section.is_empty() {
        return false;
    }
    let mut there = Over { section, of: None, plan: piece.plan };
    let (_, highest) = stretch(there.section.iter().map(|p| p[1]));
    let (x0, x1) = stretch(there.plan.iter().flat_map(|r| &r.outer).map(|p| p[0]));
    let (y0, y1) = stretch(there.plan.iter().flat_map(|r| &r.outer).map(|p| p[1]));
    file.interpreted.segments.iter().any(|s| {
        // Heights on the page are over the lowest of the bar, a file's under
        // the highest.
        let [from, to] = [s.from, s.to].map(|[x, y, z]| [x, y, z + page.seen[2]]);
        if from[2].min(to[2]) + CLEAR >= highest {
            return false;
        }
        let Some(tool) = file.program.tools.iter().find(|t| t.number == s.tool).map(|t| &t.tool) else {
            *by = Some(By { part: EDGES, tool: String::new() });
            return true;
        };
        let wide = widest(tool) / 2.0;
        let beside = |k: usize, low: f64, high: f64| from[k].max(to[k]) + wide < low || from[k].min(to[k]) - wide > high;
        if beside(0, x0, x1) || beside(1, y0, y1) {
            return false;
        }
        if but.iter().any(|r| [from, to].iter().all(|p| r.contains([p[0], p[1]]))) {
            return false;
        }
        // One that goes straight down or level is as low as its end all along.
        let level = (from[2] - to[2]).abs() < 1e-9 || length(from[0] - to[0], from[1] - to[1]) < 1e-9;
        let parts = if level { 1 } else { (s.length() / APART).ceil().max(1.0) as usize };
        let at = |k: usize| [0, 1, 2].map(|i| from[i] + (to[i] - from[i]) * k as f64 / parts as f64);
        (0..parts).any(|k| {
            let (a, b) = (at(k), at(k + 1));
            if let Some(part) = there.reached(tool, [[a[0], a[1]], [b[0], b[1]]], a[2].min(b[2])) {
                if part == EDGES || by.is_none() {
                    *by = Some(By { part, tool: tool.name.clone() });
                }
            }
            is_cut(by)
        })
    })
}

/// A piece of the room of a part on the page.
pub(super) struct Over {
    pub(super) plan: Vec<Region>,
    /// Across the page and how high.
    pub(super) section: Vec<Point>,
    /// The plan of what is over a height, the last that was asked.
    pub(super) of: Option<(f64, Vec<Region>)>,
}

impl Over {
    /// What of `tool`, taken along a line on the page with its tip `low` up,
    /// goes into it: its edges, or else its shank or its neck.
    pub(super) fn reached(&mut self, tool: &Tool, line: [Point; 2], low: f64) -> Option<&'static str> {
        // As wide as it is anywhere all the way down: most moves miss.
        if !self.near(line, low, widest(tool) / 2.0) {
            return None;
        }
        if self.cut(tool, line, low) {
            return Some(EDGES);
        }
        over_the_edges(tool).into_iter().flatten().find(|(_, up, r)| self.near(line, low + up, *r)).map(|(part, ..)| part)
    }

    /// Whether the edges of it do.
    fn cut(&mut self, tool: &Tool, line: [Point; 2], low: f64) -> bool {
        let radius = tool.diameter / 2.0;
        let rise = |r: f64| tool.underside_height(r).unwrap_or(0.0);
        let mut edges: Vec<f64> = (0..=RINGS).map(|k| radius * k as f64 / RINGS as f64).collect();
        // Where its flat tip ends.
        edges.push(tool.profile().tip_radius.clamp(0.0, radius));
        edges.sort_by(f64::total_cmp);
        edges.windows(2).any(|ring| self.near(line, low + rise(ring[0]), ring[1]))
    }

    /// Whether what of it is higher than `low` is within `reach` of a line.
    fn near(&mut self, [a, b]: [Point; 2], low: f64, reach: f64) -> bool {
        if self.of.as_ref().is_none_or(|(at, _)| *at != low) {
            self.of = Some((low, self.higher(low)));
        }
        let (_, plan) = self.of.as_ref().unwrap();
        plan.iter().any(|region| {
            let edges = || region.rings().flat_map(|ring| (0..ring.len()).map(move |k| (ring[k], ring[(k + 1) % ring.len()])));
            region.contains(a) || edges().any(|(p, q)| between(a, b, p, q) < reach - CLEAR)
        })
    }

    /// The plan of what is higher than `low`: the section is convex, so that it
    /// is a strip along the bar.
    fn higher(&self, low: f64) -> Vec<Region> {
        let over = kept(&self.section, &|p| p[1] - low - CLEAR);
        if over.is_empty() {
            return Vec::new();
        }
        let (from, to) = stretch(over.iter().map(|p| p[0]));
        let (y0, y1) = stretch(self.plan.iter().flat_map(|r| &r.outer).map(|p| p[1]));
        if from <= y0 && to >= y1 {
            return self.plan.clone();
        }
        let (from, to) = (from - PAST, to + PAST);
        let (x0, x1) = stretch(self.plan.iter().flat_map(|r| &r.outer).map(|p| p[0]));
        let strip = Region::new(vec![[x0 - 1.0, from], [x1 + 1.0, from], [x1 + 1.0, to], [x0 - 1.0, to]]);
        self.plan.iter().flat_map(|r| intersection(r, std::slice::from_ref(&strip))).collect()
    }
}

/// How far two lines on the page are apart, 0 where they cross.
fn between(a: Point, b: Point, p: Point, q: Point) -> f64 {
    let side = |o: Point, u: Point, v: Point| (u[0] - o[0]) * (v[1] - o[1]) - (u[1] - o[1]) * (v[0] - o[0]);
    if side(a, b, p) * side(a, b, q) < 0.0 && side(p, q, a) * side(p, q, b) < 0.0 {
        return 0.0;
    }
    [point_segment_distance(p, a, b), point_segment_distance(q, a, b), point_segment_distance(a, p, q), point_segment_distance(b, p, q)]
        .into_iter()
        .fold(f64::INFINITY, f64::min)
}
