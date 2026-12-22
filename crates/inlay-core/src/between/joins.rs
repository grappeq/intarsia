//! What still joins a part to the rest of the stock at the end of a list
//! that turns the material.
//!
//! - **What stands** is read cell by cell with every view counted: the top
//!   less the underside, a cell open where every view has it open,
//!   and no cut from an edge between them ([`super::stands`]). A cell is the part's where the part's map holds it.
//! - **What runs from the part to the rest**: standing material off the
//!   part, beside a cell of the part that stands, that hangs together, side
//!   to side, out past the box round the part by more than [`RIM`], or to
//!   the material's own edge off that box: the margin of a part nearer the
//!   edge than the rim is the rest of the stock. So a corner a round bit
//!   leaves against the part, a speck, or what stands in a way through of
//!   the part, holds nothing.
//! - **A place** is a stretch of the part's edge where such material lies
//!   beside it, the cells beside the edge that hang together, side to side
//!   or corner to corner. It is a tab where a tab's cells are among them
//!   ([`super::tabs`]), else other material. Its length is that of its
//!   cells along the edge, a cell on a staircase counted as the diagonal it
//!   follows.
//! - **Its thickness**: the thickest it holds by, the thickness of the
//!   thinnest cell on the way out past whose thinnest cell is thickest, so
//!   that the corner a round bit leaves at the end of a web, as thick as the
//!   material, is not what the web holds by; and the thinnest of what stands
//!   at it, of a tab over the tab's own cells too, no thicker than that. A
//!   cell a cut from an edge passes through is as thick as what stands above
//!   and below that cut added up; how far that is said to goes with it.
//! - **Perhaps cut through** is a place that holds by no more than its
//!   thickest is itself said to. It joins the part as it is read, and may not.
//! - **A part cut loose** by a step, as `cut_loose` says, is joined nowhere.

use std::collections::HashMap;

use serde::Serialize;

use super::stands::{beside, Stands};
use super::tabs::Tab;
use super::{perhaps, rounded, some_to, Sides};
use crate::against::{ModelMap, Window, MOST_HELD, RIM};

/// What still joins a part to the rest of the stock at the end of the list:
/// how many places, of them tabs and other material, the thinnest of what
/// stands at any, and the places, at most [`MOST_HELD`], the thinnest
/// first, with how many more there are. A part cut loose, or joined
/// nowhere, has none. Lengths mm to a ten-thousandth, places and lengths
/// along the edge to a hundredth.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StillJoined {
    pub places: usize,
    pub tabs: usize,
    pub others: usize,
    pub thinnest: Option<f64>,
    /// How far that thinnest is said to ([`super::WebPlace::said_to`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub said_to: Option<f64>,
    pub list: Vec<Joint>,
    pub more: usize,
}

/// What a place that joins a part is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum JointKind {
    Tab,
    Other,
}

/// One place where material runs from a part to the rest of the stock.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Joint {
    pub kind: JointKind,
    /// Its middle, in the drawing's frame.
    pub at: [f64; 2],
    /// How long it is along the part's edge.
    pub length: f64,
    /// The thickest it holds by, and the thinnest of what stands at it.
    pub thickest: f64,
    pub thinnest: f64,
    /// How far the thinnest is said to ([`super::WebPlace::said_to`]); and
    /// the thickest, under a name of its own: an exact one beside a column a
    /// hole from an edge passes through has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub said_to: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thickest_said_to: Option<f64>,
    /// The thickest it holds by is no more than what that is said to: it is
    /// perhaps cut through, and may join nothing.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub perhaps_cut_through: bool,
    /// Of a tab: the step that made it, and what became of it.
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    pub tab: Option<TabOf>,
}

/// A tab that joins a part: the step that made it, its thickness as cut and
/// what is left of it; where a later step cut into it, that step's side and
/// the step, the side alone where it was cut into from an edge.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TabOf {
    pub step_id: String,
    pub as_cut: f64,
    pub left: f64,
    /// How far what is left is said to ([`super::WebPlace::said_to`]): under
    /// a name of its own, since the page reads this beside the joint's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub left_said_to: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cut_into_from: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cut_into_by: Option<String>,
}

/// What [`still_joined`] reads besides the part.
pub(crate) struct Joins<'a> {
    pub stock: &'a Stands<'a>,
    pub sides: &'a Sides<'a>,
    /// The stretch of the end of the list.
    pub now: usize,
    pub tabs: &'a [Tab],
    /// Of each tab cell, the tab, by its place in `tabs`.
    pub tab_of: &'a HashMap<usize, usize>,
    /// Of each step, its id, and of each, its side's number.
    pub ids: &'a [String],
    pub numbers: &'a [usize],
}

/// What still joins `part`, seen as the side up at the end sees it, to the
/// rest of the stock; nothing of a part cut loose (`loose`).
pub(crate) fn still_joined(part: &ModelMap, loose: bool, at: &Joins) -> StillJoined {
    let stock = at.stock;
    debug_assert!(stock.fits(part), "a part not on the grid of the side up");
    let (nx, ny, cell) = (stock.nx, stock.ny, stock.cell);
    let Window { x0, y0, w, h } = part.window();
    if loose || w == 0 || h == 0 {
        return StillJoined::default();
    }
    // The part's box, and past it by more than the rim.
    let grow = (RIM / cell).ceil() as usize + 2;
    let (wx0, wy0) = (x0.saturating_sub(grow), y0.saturating_sub(grow));
    let (wx1, wy1) = ((x0 + w + grow).min(nx), (y0 + h + grow).min(ny));
    let (ww, wh) = (wx1 - wx0, wy1 - wy0);
    let global = |l: usize| (wy0 + l / ww) * nx + wx0 + l % ww;
    let is_part: Vec<bool> = (0..ww * wh).map(|l| part.at(wx0 + l % ww, wy0 + l / ww).top.is_some()).collect();
    let off: Vec<bool> = (0..ww * wh).map(|l| !is_part[l] && stock.stands(global(l))).collect();
    let part_stands = |l: usize| is_part[l] && !stock.open(global(l));
    // On the edge of the window where it is not the stock's own edge; or on
    // the stock's own edge, off the part's box: the margin of a part nearer
    // the edge than the rim is the rest of the stock.
    let in_box = |l: usize| {
        let (i, j) = (wx0 + l % ww, wy0 + l / ww);
        i >= x0 && j >= y0 && i < x0 + w && j < y0 + h
    };
    let out_past = |l: usize| {
        let (i, j) = (l % ww, l / ww);
        let window = (i == 0 && wx0 > 0) || (i + 1 == ww && wx1 < nx) || (j == 0 && wy0 > 0) || (j + 1 == wh && wy1 < ny);
        let (gi, gj) = (wx0 + i, wy0 + j);
        let edge = gi == 0 || gj == 0 || gi + 1 == nx || gj + 1 == ny;
        window || (edge && !in_box(l))
    };
    // Of the material off the part, what each cell holds by: the thickest
    // that material at least as thick runs from it, side to side, out past;
    // the cell whose thickness that is; NONE where none goes on past.
    let holds = held_by(&off, ww, wh, |l| stock.thick(global(l)), out_past);
    let touching: Vec<bool> = (0..ww * wh).map(|l| holds[l] != NONE && beside(l, ww, wh).any(part_stands)).collect();
    // The places: cells beside the edge that hang together.
    let mut taken = vec![false; ww * wh];
    let mut stack = Vec::new();
    let mut joints = Vec::new();
    for first in 0..ww * wh {
        if !touching[first] || taken[first] {
            continue;
        }
        taken[first] = true;
        stack.push(first);
        let mut group = Vec::new();
        while let Some(l) = stack.pop() {
            group.push(l);
            for n in around(l, ww, wh) {
                if touching[n] && !taken[n] {
                    taken[n] = true;
                    stack.push(n);
                }
            }
        }
        joints.push(joint(&group, &touching, &holds, ww, wh, &global, at));
    }
    joints.sort_by(|(a, _), (b, _)| a.thinnest.total_cmp(&b.thinnest).then(a.at[0].total_cmp(&b.at[0])).then(a.at[1].total_cmp(&b.at[1])));
    let tabs = joints.iter().filter(|(j, _)| j.kind == JointKind::Tab).count();
    let thinnest = joints.first().map(|(j, _)| j.thinnest);
    StillJoined {
        places: joints.len(),
        tabs,
        others: joints.len() - tabs,
        thinnest,
        said_to: some_to(joints.iter().filter(|(j, _)| Some(j.thinnest) == thinnest).fold(0.0, |most, (_, to)| most.max(*to))),
        more: joints.len().saturating_sub(MOST_HELD),
        list: joints.into_iter().take(MOST_HELD).map(|(j, _)| j).collect(),
    }
}

/// One place, of the cells `group` of the window `ww` by `wh`, those
/// beside the edge being `touching`, and how far its thinnest is said to.
fn joint(group: &[usize], touching: &[bool], holds: &[usize], ww: usize, wh: usize, global: &dyn Fn(usize) -> usize, at: &Joins) -> (Joint, f64) {
    let stock = at.stock;
    // The tab most of its cells are of, where any is.
    let mut counts: HashMap<usize, usize> = HashMap::new();
    for &l in group {
        if let Some(&k) = at.tab_of.get(&global(l)) {
            *counts.entry(k).or_default() += 1;
        }
    }
    let tab = counts.into_iter().max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0))).map(|(k, _)| &at.tabs[k]);
    // What it holds by, and the thinnest of what stands at it, its cells and
    // a tab's own, no thicker than that; each with how far it is said to, of
    // those as thick the furthest.
    let read = |c: usize| (stock.thick(c), stock.said_to(c));
    let thickest = group.iter().map(|&l| read(global(holds[l]))).reduce(|m, r| if r.0 > m.0 || (r.0 == m.0 && r.1 > m.1) { r } else { m }).expect("a cell at least");
    let of_tab = tab.into_iter().flat_map(|tab| tab.cells.iter().copied()).filter(|&c| stock.stands(c));
    let thinnest = group.iter().map(|&l| global(l)).chain(of_tab).map(read).fold(thickest, |m, r| if r.0 < m.0 || (r.0 == m.0 && r.1 > m.1) { r } else { m });
    let thickest_said_to = some_to(thickest.1);
    // Along the edge: a cell on a staircase is the diagonal it follows.
    let is = |l: Option<usize>| l.is_some_and(|l| touching[l]);
    let length: f64 = group
        .iter()
        .map(|&l| {
            let (i, j) = (l % ww, l / ww);
            let (left, right) = (is((i > 0).then(|| l - 1)), is((i + 1 < ww).then(|| l + 1)));
            let (down, up) = (is((j > 0).then(|| l - ww)), is((j + 1 < wh).then(|| l + ww)));
            if (left ^ right) && (down ^ up) {
                std::f64::consts::FRAC_1_SQRT_2
            } else {
                1.0
            }
        })
        .sum::<f64>()
        * stock.cell;
    let middle = middle(group, ww);
    let [x, y] = stock.centre(global(middle));
    let joint = Joint {
        kind: if tab.is_some() { JointKind::Tab } else { JointKind::Other },
        at: at.sides.point(at.now, [rounded(x, 2), rounded(y, 2)]),
        length: rounded(length, 2),
        thickest: rounded(f64::from(thickest.0), 4),
        thinnest: rounded(f64::from(thinnest.0), 4),
        said_to: some_to(thinnest.1),
        thickest_said_to,
        perhaps_cut_through: perhaps(rounded(f64::from(thickest.0), 4), thickest_said_to),
        tab: tab.map(|tab| TabOf {
            step_id: at.ids.get(tab.step).cloned().unwrap_or_default(),
            as_cut: tab.as_cut,
            left: tab.left.unwrap_or(0.0),
            left_said_to: tab.said_to,
            cut_into_from: tab.cut_by.or(tab.cut_on_edge).map(|by| at.numbers.get(by).copied().unwrap_or(1)),
            cut_into_by: tab.cut_by.and_then(|by| at.ids.get(by).cloned()),
        }),
    };
    (joint, thinnest.1)
}

/// No cell: of [`held_by`].
const NONE: usize = usize::MAX;

/// Of each cell of a grid `ww` by `wh` where `off` (material off the part),
/// the cell it holds by: of the ways side to side from it to a cell
/// `out_past`, over cells off the part, the one whose thinnest cell is
/// thickest, and that cell, whose thickness (`thick`) it is. [`NONE`] where
/// no way goes out past, and off `off`. Cells are taken thickest first and
/// joined to those beside them taken already; a cell's is the one at which
/// what it hangs together with first reaches out past.
fn held_by(off: &[bool], ww: usize, wh: usize, thick: impl Fn(usize) -> f32, out_past: impl Fn(usize) -> bool) -> Vec<usize> {
    let n = ww * wh;
    let mut order: Vec<usize> = (0..n).filter(|&l| off[l]).collect();
    order.sort_by(|&a, &b| thick(b).total_cmp(&thick(a)).then(a.cmp(&b)));
    let mut out = vec![NONE; n];
    let mut parent: Vec<usize> = (0..n).collect();
    let mut taken = vec![false; n];
    let mut past = vec![false; n];
    // Of each root, its cells not given a thickness yet.
    let mut waiting: Vec<Vec<usize>> = vec![Vec::new(); n];
    fn root(parent: &mut [usize], mut l: usize) -> usize {
        while parent[l] != l {
            parent[l] = parent[parent[l]];
            l = parent[l];
        }
        l
    }
    for l in order {
        taken[l] = true;
        past[l] = out_past(l);
        waiting[l].push(l);
        for b in beside(l, ww, wh) {
            if !taken[b] {
                continue;
            }
            let (ra, rb) = (root(&mut parent, l), root(&mut parent, b));
            if ra == rb {
                continue;
            }
            let (big, small) = if waiting[ra].len() >= waiting[rb].len() { (ra, rb) } else { (rb, ra) };
            parent[small] = big;
            past[big] |= past[small];
            let moved = std::mem::take(&mut waiting[small]);
            waiting[big].extend(moved);
        }
        let r = root(&mut parent, l);
        if past[r] {
            for k in std::mem::take(&mut waiting[r]) {
                out[k] = l;
            }
        }
    }
    out
}

/// The eight cells round cell `l` of a grid `nx` by `ny`, those on it.
fn around(l: usize, nx: usize, ny: usize) -> impl Iterator<Item = usize> {
    let (i, j) = ((l % nx) as isize, (l / nx) as isize);
    (-1..=1isize)
        .flat_map(move |dj| (-1..=1isize).map(move |di| (i + di, j + dj)))
        .filter(move |&(x, y)| (x, y) != (i, j) && x >= 0 && y >= 0 && (x as usize) < nx && (y as usize) < ny)
        .map(move |(x, y)| y as usize * nx + x as usize)
}

/// Of cells of a grid `nx` wide, the one nearest their middle.
fn middle(cells: &[usize], nx: usize) -> usize {
    let n = cells.len().max(1) as f64;
    let (mx, my) = cells.iter().fold((0.0, 0.0), |(x, y), &c| (x + (c % nx) as f64 / n, y + (c / nx) as f64 / n));
    let d = |&c: &usize| ((c % nx) as f64 - mx).powi(2) + ((c / nx) as f64 - my).powi(2);
    cells.iter().copied().min_by(|a, b| d(a).total_cmp(&d(b)).then(a.cmp(b))).unwrap_or(0)
}
