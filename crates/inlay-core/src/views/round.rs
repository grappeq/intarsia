//! The stock of a round bar on the 4th axis at quarter angles: what of it is
//! there before any cut. And the first stock of any list
//! ([`Workpiece::first`]).
//!
//! A round bar is laid on the one sheet as a square bar of its diameter. What
//! differs is what is there uncut: of each direction the arch of the bar, over
//! each cell the highest the bar reaches, counted down from its crown, which
//! is height 0 ([`Round::arch`]); and as its underside the arch of the
//! direction opposite, seen from below. It is the same along X, so it is kept
//! as a height for each row of cells.
//!
//! - **The underside is there from the first stock**, before any turn: the
//!   first stock holds an [`Aside`] with no view in it.
//! - **A cell is cut** where it stands lower than the arch, never where it
//!   stands lower than 0.
//! - **The cubes** ([`super::cubes`]) read the views as they read any. Of a
//!   cell not cut they are told of the cubes the bar reaches into at all
//!   ([`Round::reached`]): a cube is in the bar or beside it by one rule,
//!   whichever way it is seen, so what is uncut takes nothing from what
//!   another direction sees, and a bar turned with no cut is the bar it was,
//!   to the bit. Every direction is told of, one never up too.
//! - **What the views at right angles took of a column** ([`super::runs`]) is
//!   of their cuts alone, so an uncut cell takes nothing there: what lies
//!   beside the bar is told from the column's own top and underside.

use std::borrow::Cow;
use std::rc::Rc;

use super::bar::Shape;
use super::cubes::{axis_of, page_lie};
use super::walk::Section;
use super::Aside;
use crate::against::Grid;
use crate::geom::length;
use crate::project::Project;
use crate::sheet::Block;
use crate::timeline::Workpiece;
use crate::turn::{Face, Lie};

/// A round bar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Round {
    diameter: f64,
}

/// What is told of a cell that is not cut, to the cubes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Uncut {
    /// What lies beside the bar is gone.
    Beside,
    /// Nothing is gone.
    Nothing,
}

/// The fresh bar as the side up sees it: its top and its underside, a height
/// for each row of cells.
pub(crate) struct Fresh {
    pub top: Vec<f32>,
    pub under: Vec<f32>,
}

/// How near the middle of a material `size` large cell `k` along `axis` of
/// its block comes: 0 where it holds the middle.
fn nearest(block: &Block, axis: usize, k: usize) -> f64 {
    let [from, to] = across(block, axis, k);
    from.max(-to).max(0.0)
}

/// Where cell `k` along `axis` of the block begins and ends, from the middle
/// of the material. Counted as the block counts, so that two directions half
/// a turn apart give a cell they share the very same numbers.
fn across(block: &Block, axis: usize, k: usize) -> [f64; 2] {
    [k, k + 1].map(|k| k as f64 * block.cell - block.size[axis] / 2.0)
}

impl Round {
    /// The project's bar, where it is a round one.
    pub(crate) fn of(project: &Project) -> Option<Round> {
        match Shape::of(project)? {
            Shape::Round { diameter } => Some(Round { diameter }),
            Shape::Rectangular { .. } => None,
        }
    }

    /// For each row of the grid of `lie`, its place along the axis of the
    /// block it runs across.
    fn rows(block: &Block, lie: Lie) -> (usize, impl Iterator<Item = usize>) {
        let [(along, _), (axis, from), _] = Block::axes(lie);
        debug_assert!(along == 0, "a bar is turned about X alone");
        let n = block.n[axis];
        (axis, (0..n).map(move |j| if from { j } else { n - 1 - j }))
    }

    /// The bar uncut, seen as it lies as `lie`: for each row of the grid the
    /// highest it reaches over it, below its crown.
    pub(super) fn arch(self, block: &Block, lie: Lie) -> Vec<f32> {
        let shape = Shape::Round { diameter: self.diameter };
        let (axis, rows) = Round::rows(block, lie);
        rows.map(|k| {
            let [from, to] = across(block, axis, k);
            (shape.roof(0.0, from, to) - self.diameter / 2.0).min(0.0) as f32
        })
        .collect()
    }

    /// The underside of the bar uncut, as the side up sees it: the arch of
    /// the direction opposite, from below.
    pub(super) fn under(self, block: &Block, lie: Lie) -> Vec<f32> {
        let t = lie.size(block.size)[2] as f32;
        // The bar is the same upside down, row for row.
        self.arch(block, lie).into_iter().map(|height| -t - height).collect()
    }

    /// For each row of the grid of `lie`, the upper face of the first cube
    /// down from the crown that the bar reaches into.
    fn reached(self, block: &Block, lie: Lie) -> Vec<f32> {
        let (axis, rows) = Round::rows(block, lie);
        let (up, from) = Block::axes(lie)[2];
        let lying = block.lying(lie);
        rows.map(|k| {
            let beside = nearest(block, axis, k);
            let layer = |m: usize| if from { m } else { lying.layers - 1 - m };
            let first = (0..lying.layers).find(|&m| length(beside, nearest(block, up, layer(m))) < self.diameter / 2.0);
            lying.face(block.cell, first.unwrap_or(lying.layers)) as f32
        })
        .collect()
    }

    /// The fresh bar as the side up sees it, lying as `lie`.
    pub(super) fn fresh(self, block: &Block, lie: Lie) -> Fresh {
        Fresh { top: self.arch(block, lie), under: self.under(block, lie) }
    }
}

/// Every cell of each row at the row's height.
pub(super) fn laid(rows: &[f32], nx: usize) -> Vec<f32> {
    rows.iter().flat_map(|&height| std::iter::repeat_n(height, nx)).collect()
}

/// An underside thinned for drawing: of each block of cells its highest.
pub(super) fn shown(under: &[f32], [nx, ny]: [usize; 2], stride: usize) -> Vec<f32> {
    let (dx, dy) = (nx.div_ceil(stride), ny.div_ceil(stride));
    let mut out = vec![f32::NEG_INFINITY; dx * dy];
    for (at, &height) in under.iter().enumerate() {
        let block = &mut out[(at / nx / stride) * dx + (at % nx) / stride];
        *block = block.max(height);
    }
    out
}

/// The views as the cubes are to read them: as they are, but of a round bar.
/// Of that each cell not cut is told as `uncut` says; and where that is what
/// lies beside the bar, each direction about the axis none of `views` is of
/// is told of too, as uncut.
pub(super) fn for_cubes<'a>(round: Option<Round>, block: &Block, mut views: Vec<(Lie, Cow<'a, [f32]>)>, uncut: Uncut) -> Vec<(Lie, Cow<'a, [f32]>)> {
    let Some(round) = round else {
        return views;
    };
    for (lie, z) in &mut views {
        let nx = block.lying(*lie).n[0];
        let arch = round.arch(block, *lie);
        let stands = match uncut {
            Uncut::Beside => round.reached(block, *lie),
            Uncut::Nothing => vec![0.0; arch.len()],
        };
        let told = z.chunks(nx).zip(arch.iter().zip(&stands)).flat_map(|(row, (&arch, &stands))| row.iter().map(move |&z| if z < arch { z } else { stands }));
        *z = Cow::Owned(told.collect());
    }
    if uncut == Uncut::Beside {
        for face in Face::ALL.into_iter().filter(|face| axis_of(*face) != 0) {
            if views.iter().all(|(lie, _)| lie.up() != face) {
                let lie = page_lie(face);
                views.push((lie, Cow::Owned(laid(&round.reached(block, lie), block.lying(lie).n[0]))));
            }
        }
    }
    views
}

impl Workpiece {
    /// The first stock of a project's list on its grid, before any step, with
    /// the byte of who cut into a part where `parts` are checked: a block, or
    /// a round bar, with its underside from the start, thinned by `stride`
    /// for drawing. Of a list laid from the axis ([`crate::turn::laid_from_the_axis`]) the bar laid so, the
    /// whole list through ([`super::by_angle`]), on the cell of `grid` alone.
    pub(crate) fn first(project: &Project, grid: Grid, parts: bool, stride: usize) -> Workpiece {
        if let Some(section) = Shape::of(project).filter(|_| crate::turn::laid_from_the_axis(project)) {
            return Workpiece::first_by_angle(section, super::size_of(project), grid.cell, parts, stride);
        }
        let map = grid.block();
        let n = map.z.len();
        let mut stock = Workpiece { map, owner: vec![0; n], cut_by: if parts { vec![0; n] } else { Vec::new() }, bodies: Vec::new(), aside: None };
        if let Some(round) = Round::of(project) {
            let (lie, size) = (Lie::FIRST, super::size_of(project));
            let block = Block::seen(size, grid.cell, lie, [grid.nx, grid.ny]);
            let Fresh { top, under } = round.fresh(&block, lie);
            stock.map.z = laid(&top, grid.nx);
            let (thick, under) = (lie.size(size)[2], laid(&under, grid.nx));
            stock.aside = Some(Rc::new(Aside {
                lying: lie.into(),
                side: 1,
                glued_on: Vec::new(),
                thickness: thick as f32,
                thick,
                size,
                views: Vec::new(),
                shown: Rc::new(shown(&under, [grid.nx, grid.ny], stride)),
                under,
                glued: Vec::new(),
                glued_by: Vec::new(),
                sides: None,
                runs: None,
                lowered: Default::default(),
                round: Some(round),
                by_angle: None,
            }));
        }
        stock
    }

    /// The fresh round bar as the side up sees it; None of a stock that is
    /// not one, which is flat above and underneath. In a list with a slant
    /// the fresh bar as it is seen, of either shape.
    pub(crate) fn fresh(&self) -> Option<Fresh> {
        if self.laid_from_the_axis() {
            return self.fresh_by_angle();
        }
        let aside = self.aside.as_ref()?;
        let block = Block::seen(aside.size, self.map.cell, self.lie(), [self.map.nx, self.map.ny]);
        aside.round.map(|round| round.fresh(&block, self.lie()))
    }
}
