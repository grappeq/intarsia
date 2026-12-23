//! The tabs of the steps held against the stock at the end of a list that
//! turns the material: which a later step cut into, from which side, and
//! what is left of each.
//!
//! - **A tab's cells** are those of the stock's grid, in the frame the step
//!   was cut in, whose middles lie in the tab's outline ([`TabLeft`]) and
//!   that the step's own moves left at the tab's top: the highest its moves
//!   take the tool's underside over the outline. They are brought into the
//!   frame of the side up at the end by the cell-to-cell rule of the views.
//! - **Its thickness as cut** is that top above the face underneath as the
//!   material lay: what the step meant it to be.
//! - **Cut into**: the tab is thinner than as cut at one of its cells, or
//!   open there. The step said is the last of the list, other than the one
//!   that made it, that lowered such a cell, from either face, as its own
//!   moves cut (`super::web::last_lowered`), with its side; where none is
//!   found (a step by hand, or one whose moves or tools are not known), the
//!   tab is still said cut into, with no step.
//!   A cut from an edge is seen by neither face: where no step from a face
//!   is found, and a view at right angles took some of the tab in one of its
//!   columns, the side said is the last that edge was cut on, with no step
//!   (`super::edge_cuts`).
//!   Of a round bar on the 4th axis less than that: what of it lies beside
//!   the bar never stood. A tab that lies beside it whole is none.
//! - **What is left**: the least thickness over its cells that still stand
//!   (`super::stands`), of a round bar with what each was thinner as cut
//!   added, and no more than the thickest; nothing where none does. A tab
//!   cut into of which nothing is left is a warning on the step that made
//!   it, and so is one that still stands but is perhaps cut through: what is
//!   left is no more than what it is said to. Any other tab thinned is a
//!   fact.
//! - **A tab made standing on an edge** is not held: it is no column of a
//!   face's view. The parts say so, and its step is warned of it
//!   (`super::end`).

use serde::Serialize;

use super::edge_cuts::EdgeCuts;
use super::stands::Stands;
use super::web::{self, List};
use super::{first_frame, perhaps, rounded, said, said_to, some_to};
use crate::against::{Window, MOST_HELD};
use crate::geom::Region;
use crate::project::Project;
use crate::sheet::{cells_from, middle};
use crate::sim::THROUGH;
use crate::timeline::StepRun;
use crate::turn::{side_name, Lie};
use crate::views::{opposite, Flip};

/// A cell of a tab is at its top where the step's moves left it within this
/// of the highest they left any, mm.
const TOP_HAIR: f64 = 1e-3;

/// A tab is thinner than as cut where it is by more than this, mm.
const THINNER: f32 = 1e-3;

/// Of a step with tabs, at the end of a list that turns the material: how
/// many it has on the stock, how many stand whole, and each that is cut
/// into, at most [`MOST_HELD`], with how many more there are.
/// Lengths mm to a ten-thousandth, places to a hundredth.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TabsHeld {
    pub tabs: usize,
    pub whole: usize,
    /// Of those cut into, how many have nothing left.
    pub gone: usize,
    pub cut_into: Vec<TabCut>,
    pub more: usize,
}

/// A tab cut into by another step.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TabCut {
    /// Its middle, in the drawing's frame.
    pub at: [f64; 2],
    /// Its thickness as cut, and what is left: None where nothing is.
    pub as_cut: f64,
    pub left: Option<f64>,
    /// How far what is left is said to ([`super::WebPlace::said_to`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub said_to: Option<f64>,
    /// What is left is no more than that: the tab is perhaps cut through.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub perhaps_cut_through: bool,
    /// The side and the step that cut into it last: None where no step is
    /// found to have. The side alone where it was cut into from an edge.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub side: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step_id: Option<String>,
}

/// One tab of a step, held against the stock at the end.
#[derive(Debug, Clone)]
pub(crate) struct Tab {
    /// The step that made it, by its place in the list.
    pub step: usize,
    /// Its middle, in the drawing's frame.
    pub at: [f64; 2],
    /// Its cells, by their places in the stock's map as the side up at the
    /// end sees it.
    pub cells: Vec<usize>,
    pub as_cut: f64,
    /// Of each of its cells, how much thinner than that it was cut, where
    /// the bar is round.
    thinner_there: Vec<f32>,
    /// The heights it lies between as cut, as the side up at the end sees it.
    pub between: [f32; 2],
    pub left: Option<f64>,
    /// How far what is left is said to.
    pub said_to: Option<f64>,
    /// Whether it is cut into, and the step found to have cut into it last,
    /// from a face, by its place in the list; where none is found and it was
    /// cut into from an edge, the last step cut with that edge up, for its
    /// side alone.
    pub cut: bool,
    pub cut_by: Option<usize>,
    pub cut_on_edge: Option<usize>,
}

/// Every tab of the list's steps on the stock, held against the stock at
/// the end, with the material lying as `end`: those of a step not cut, and
/// those with no cell on the stock, are left out, and those made standing on
/// an edge.
pub(crate) fn tabs(list: &List, stock: &Stands, end: Lie) -> Vec<Tab> {
    let (cell, nx, ny) = (stock.cell, stock.nx, stock.ny);
    let mut out = Vec::new();
    for (index, went) in list.steps.iter().enumerate() {
        if !went.cuts() || went.suppressed || went.segments.is_empty() {
            continue;
        }
        let Some(built) = went.part.as_deref().and_then(|part| part.as_ref().ok()) else {
            continue;
        };
        if built.tabs.is_empty() {
            continue;
        }
        let lie = list.lies.get(index).copied().unwrap_or(Lie::FIRST);
        if lie.up() != end.up() && lie.up() != opposite(end.up()) {
            continue;
        }
        let t = lie.size(list.size)[2];
        let tools = web::tools_of(went, list.files);
        // The step's own grid, as its frame has it: on the one sheet.
        let crate::sheet::Lying { n: [sx, sy], start, .. } = crate::sheet::Block::seen(list.size, cell, end, [nx, ny]).lying(lie);
        let flip = Flip::on(lie, end, sx, sy);
        for tab in &built.tabs {
            // Its cells as the step's frame has them.
            let outline = Region::new(tab.outline.clone());
            let Some(window) = window_of(&tab.outline, cell, start, sx, sy) else {
                continue;
            };
            let depths = web::depths(&went.segments, &tools, window, cell, start);
            let inside = |l: usize| {
                let (i, j) = (window.x0 + l % window.w, window.y0 + l / window.w);
                depths[l].is_finite() && outline.contains([middle(start[0], cell, i), middle(start[1], cell, j)])
            };
            let top = (0..depths.len()).filter(|&l| inside(l)).map(|l| f64::from(depths[l])).fold(f64::NEG_INFINITY, f64::max);
            if !top.is_finite() {
                continue;
            }
            let mine: Vec<bool> = (0..depths.len()).map(|l| inside(l) && f64::from(depths[l]) >= top - TOP_HAIR).collect();
            // The same cells as the material lies at the end.
            let seen = flip.window(window);
            let mut cells = Vec::new();
            for j in seen.y0..seen.y0 + seen.h {
                for i in seen.x0..seen.x0 + seen.w {
                    let (a, b) = flip.read(i, j);
                    if a >= window.x0 && b >= window.y0 && a < window.x0 + window.w && b < window.y0 + window.h && mine[(b - window.y0) * window.w + a - window.x0] {
                        cells.push(j * nx + i);
                    }
                }
            }
            if cells.is_empty() {
                continue;
            }
            let as_cut = (top + t).clamp(0.0, t);
            let between = if lie.up() == end.up() { [-t, as_cut - t] } else { [-as_cut, 0.0] }.map(|h| h as f32);
            // Of a round bar, what of the tab lies beside the bar.
            let beside = |c: usize| stock.beside_the_bar(c, t as f32, between);
            if stock.round() {
                cells.retain(|&c| as_cut - f64::from(beside(c)) > THROUGH);
            }
            let mut thinner_there: Vec<f32> = cells.iter().map(|&c| beside(c)).collect();
            let Some(least) = thinner_there.iter().copied().reduce(f32::min) else {
                continue;
            };
            thinner_there.iter_mut().for_each(|by| *by -= least);
            let as_cut = as_cut - f64::from(least);
            out.push(Tab {
                step: index,
                at: first_frame(lie, list.size, tab.at),
                cells,
                as_cut: rounded(as_cut, 4),
                thinner_there,
                between,
                left: None,
                said_to: None,
                cut: false,
                cut_by: None,
                cut_on_edge: None,
            });
        }
    }
    held(&mut out, list, stock, end);
    out
}

/// The window of the cells of a grid `nx` by `ny` of `cell` mm from `start`
/// that a ring lies over; None where it lies off it.
fn window_of(ring: &[[f64; 2]], cell: f64, start: [f64; 2], nx: usize, ny: usize) -> Option<Window> {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for p in ring {
        (x0, y0, x1, y1) = (x0.min(p[0]), y0.min(p[1]), x1.max(p[0]), y1.max(p[1]));
    }
    let first = |v: f64, s: f64, n: usize| ((cells_from(s, cell, v)).floor().max(0.0) as usize).min(n);
    let end = |v: f64, s: f64, n: usize| ((cells_from(s, cell, v)).ceil().max(0.0) as usize).min(n);
    let [sx, sy] = start;
    let (i0, i1, j0, j1) = (first(x0, sx, nx), end(x1, sx, nx), first(y0, sy, ny), end(y1, sy, ny));
    (i1 > i0 && j1 > j0).then(|| Window { x0: i0, y0: j0, w: i1 - i0, h: j1 - j0 })
}

/// What is left of each tab at the end, whether it is cut into, and the
/// step found to have cut into it, where one is, or the edge it was cut into
/// from.
fn held(tabs: &mut [Tab], list: &List, stock: &Stands, end: Lie) {
    let cells: Vec<usize> = tabs.iter().flat_map(|tab| tab.cells.iter().copied()).collect();
    if cells.is_empty() {
        return;
    }
    let grid = (stock.cell, stock.nx, stock.ny);
    let up = end.up();
    let lasts = [web::last_lowered(list, &cells, end, up, grid), web::last_lowered(list, &cells, end, opposite(up), grid)];
    let edges = EdgeCuts::of(list);
    let mut from = 0;
    for tab in tabs.iter_mut() {
        let range = from..from + tab.cells.len();
        from = range.end;
        let (as_cut, step) = (tab.as_cut as f32, tab.step);
        // Open, or thinner, as the stock is read (`super::stands`).
        let thinner = |k: usize, c: usize| stock.open(c) || stock.thick(c) < as_cut - tab.thinner_there[k] - THINNER;
        let other = |k: usize| lasts.iter().filter_map(|last| last[k]).filter(|&index| index != step).max();
        let cut: Vec<(usize, usize)> = range.clone().zip(tab.cells.iter().copied()).filter(|&(k, c)| thinner(k - range.start, c)).collect();
        let cut_by = cut.iter().filter_map(|&(k, _)| other(k)).max();
        // From an edge: what took some of the tab in a column of it; where
        // a column was taken whole, the one edge cut, if there is one.
        let from_edge = || {
            let named = cut.iter().flat_map(|&(_, c)| stock.takers(c, tab.between)).filter_map(|face| edges.last(face)).max();
            named.or_else(|| edges.only().filter(|_| cut.iter().any(|&(_, c)| stock.taken_whole(c))))
        };
        tab.cut_on_edge = if cut_by.is_none() { from_edge() } else { None };
        // The least, of those as thin the one said to the furthest. Of a
        // round bar each cell counts what it was thinner as cut, so that a
        // sliver at the bar's side is not what a cut left; but never more
        // than the thickest that stands.
        let there = || tab.cells.iter().enumerate().filter(|&(_, &c)| stock.stands(c));
        let most = there().map(|(_, &c)| stock.thick(c)).fold(0.0, f32::max);
        let read = there().map(|(k, &c)| ((stock.thick(c) + tab.thinner_there[k]).min(most), stock.said_to(c)));
        let left = read.reduce(|m, r| if r.0 < m.0 || (r.0 == m.0 && r.1 > m.1) { r } else { m });
        (tab.cut, tab.cut_by) = (!cut.is_empty(), cut_by);
        (tab.left, tab.said_to) = (left.map(|(v, _)| rounded(f64::from(v), 4)), left.and_then(|(_, to)| some_to(to)));
    }
}

/// Of each step with tabs, by its place in the list, what is held of them,
/// and the warnings where nothing is left of any or one is perhaps cut
/// through: in the order of the list.
pub(crate) fn of_steps(tabs: &[Tab], project: &Project, steps: &[StepRun]) -> Vec<(usize, TabsHeld, Vec<String>)> {
    let numbers = crate::turn::side_numbers(project);
    let side = |index: usize| numbers.get(index).copied().unwrap_or(1);
    let name = |index: usize| project.steps.iter().find(|s| Some(&s.id) == steps.get(index).map(|w| &w.step_id)).map_or(String::new(), |s| s.name.clone());
    let mut indexes: Vec<usize> = tabs.iter().map(|tab| tab.step).collect();
    indexes.dedup();
    indexes
        .into_iter()
        .map(|index| {
            let mine: Vec<&Tab> = tabs.iter().filter(|tab| tab.step == index).collect();
            let cut: Vec<TabCut> = mine
                .iter()
                .filter(|tab| tab.cut)
                .map(|tab| TabCut {
                    at: tab.at,
                    as_cut: tab.as_cut,
                    left: tab.left,
                    said_to: tab.said_to,
                    perhaps_cut_through: perhaps_cut(tab),
                    side: tab.cut_by.or(tab.cut_on_edge).map(side),
                    step_id: tab.cut_by.map(|by| steps.get(by).map_or(String::new(), |w| w.step_id.clone())),
                })
                .collect();
            let gone: Vec<&Tab> = mine.iter().copied().filter(|tab| tab.cut && tab.left.is_none()).collect();
            // One warning for each step that cut tabs away, then one for each
            // side on an edge that did, and one for those cut away by no step
            // found, last.
            let mut warned = Vec::new();
            let mut cutters: Vec<(Option<usize>, Option<usize>)> = gone.iter().map(|tab| (tab.cut_by, tab.cut_on_edge)).collect();
            cutters.sort_unstable_by_key(|by| (by.0.is_none(), by.1.is_none() && by.0.is_none(), *by));
            cutters.dedup();
            for (by, on_edge) in cutters {
                let of: Vec<&&Tab> = gone.iter().filter(|tab| (tab.cut_by, tab.cut_on_edge) == (by, on_edge)).collect();
                let [x, y] = of[0].at;
                let was = if of.len() == 1 { "was" } else { "were" };
                let (which, them) = if of.len() == 1 { ("1 of its tabs, at".to_string(), "it") } else { (format!("{} of its tabs, the first at", of.len()), "them") };
                let how = match (by, on_edge) {
                    (Some(by), _) => format!("\"{}\" cut {them} away from {}", name(by), side_name(side(by))),
                    (None, Some(on_edge)) => format!("{them} {was} cut away from {}", side_name(side(on_edge))),
                    (None, None) => format!("{them} {was} cut away, by no step that can be named"),
                };
                warned.push(format!("Nothing is left of {which} X {} Y {} mm: {how}.", said_mm(x), said_mm(y)));
            }
            // One for each tab that stands but may not.
            for tab in mine.iter().filter(|tab| perhaps_cut(tab)) {
                let [x, y] = tab.at;
                let from = tab.cut_by.or(tab.cut_on_edge).map_or(String::new(), |by| format!(" by the cut from {}", side_name(side(by))));
                let left = format!("{} mm, {}", said(tab.left.unwrap_or(0.0)), said_to(tab.said_to));
                warned.push(format!("Perhaps cut through{from}: 1 of its tabs, at X {} Y {} mm. {left} is left of it.", said_mm(x), said_mm(y)));
            }
            let more = cut.len().saturating_sub(MOST_HELD);
            let held = TabsHeld {
                tabs: mine.len(),
                whole: mine.len() - cut.len(),
                gone: gone.len(),
                cut_into: cut.into_iter().take(MOST_HELD).collect(),
                more,
            };
            (index, held, warned)
        })
        .collect()
}

/// Whether a tab that was cut into still stands, but is perhaps cut through.
fn perhaps_cut(tab: &Tab) -> bool {
    tab.cut && tab.left.is_some_and(|left| perhaps(left, tab.said_to))
}

/// A place as it is said: to a hundredth, without zeros that say nothing.
fn said_mm(v: f64) -> String {
    let text = format!("{:.2}", v + 0.0);
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// The cells of all `tabs`, as a mask over a grid of `n` cells.
pub(crate) fn mask(tabs: &[Tab], n: usize) -> Vec<bool> {
    let mut out = vec![false; if tabs.is_empty() { 0 } else { n }];
    for &c in tabs.iter().flat_map(|tab| tab.cells.iter()) {
        out[c] = true;
    }
    out
}
