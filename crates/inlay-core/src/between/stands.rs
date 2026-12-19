//! What stands of the stock at the end of a list that turns the material,
//! cell by cell, every view counted: what is left between the sides, what
//! still joins a part and what is left of a tab read it.
//!
//! **Two grids a cell apart.** Each side is simulated on the grid of its
//! own lie, its cells' middles at `(i + 0.5) · cell` from its own corner.
//! Along an axis a turn reverses, the grid of the side after the turn lies
//! off that of the side before by `e = w − nx · cell`, the part of a cell the
//! material's size is not a whole number of cells by (under half a cell):
//! the views bring a cell across by its number ([`crate::views::Flip`]),
//! which keeps each cut where it is to within that, but an edge cut on one
//! grid and the same edge cut on the other fall on cells' edges that are
//! `e` apart, so they can lie a whole cell apart. So can a part's edge, its
//! map made as the material first lay and brought across the same way, and
//! a cut of a side whose grid is the other. Where the size is a whole number
//! of cells, or along an axis no turn of the list reverses, nothing of this
//! comes up. Two rules read the stock through it, each only along an axis a
//! turn of the list reverses, and each only where the two edges are one
//! cell apart:
//!
//! - **The sliver**: a cell one face cut, between a cell the other face cut
//!   deeper and a cell the first face did not cut as deep, the first face's
//!   cut going on into the cell beside it, is read with the other face's cut
//!   of that cell: the edge of the other face's cut is taken to reach it. So
//!   two cuts that meet from both sides leave no sliver standing along their
//!   edges, cut from one face only, that the material does not have; and a
//!   web beside a part reads as the web up to the part. A cell open beside it
//!   is taken as cut from the side up down to the underside there, so that a
//!   cut right through from underneath alone is no cut from the side up.
//! - **The part's edge** ([`Stands::edge_of`]): a cell off the part, between
//!   a cell of the part and a cell off it, that reads as the cell of the part
//!   does and not as the other, is the part's.
//!
//! A real ledge one cell wide along such an axis reads as the two rules
//! read it: that is a cell, 0.05 to 0.35 mm, at most. Where the faces' cuts
//! slope (a V-bit, a ball end), the sliver is read across a cell of the
//! slope, so what is read may be thinner by the slope over one cell.

use crate::against::ModelMap;
use crate::sim::THROUGH;
use crate::timeline::Workpiece;
use crate::turn::Lie;

/// A face has cut a cell deeper than another where it went more than this
/// further, mm; two cells read the same where neither face differs by more.
const HAIR: f32 = 1e-4;

/// The stock at the end, in the frame of the side up.
pub(crate) struct Stands<'a> {
    z: &'a [f32],
    under: &'a [f32],
    pub nx: usize,
    pub ny: usize,
    pub cell: f64,
    /// Along X and along Y: whether a turn of the list reverses it.
    axes: [bool; 2],
}

/// Along X and along Y: whether the material lies reversed along it in any
/// of `lies`, against how it first lay.
pub(crate) fn reversed(lies: &[Lie]) -> [bool; 2] {
    let along = |k: usize| lies.iter().any(|lie| lie.rotation()[k][k] < 0);
    [along(0), along(1)]
}

impl<'a> Stands<'a> {
    /// Of a stock after a turn, the material having lain reversed along the
    /// axes `axes` says ([`reversed`]); None before a turn.
    pub(crate) fn of(stock: &'a Workpiece, axes: [bool; 2]) -> Option<Stands<'a>> {
        let (under, _) = stock.underside()?;
        let map = &stock.map;
        Some(Stands { z: &map.z, under, nx: map.nx, ny: map.ny, cell: map.cell, axes })
    }

    /// The top and the underside at cell `c` as the stock is read: the
    /// sliver read with the other face's cut (see the module's notes); where
    /// more than one way reads it so, the thinnest.
    pub(crate) fn reading(&self, c: usize) -> (f32, f32) {
        let (z, u) = (self.z[c], self.under[c]);
        let mut best = (z, u);
        for (n1, n2) in self.across(c) {
            let (z1, u1) = (self.top(n1), self.under[n1]);
            let (z2, u2) = n2.map_or((0.0, f32::NEG_INFINITY), |n| (self.z[n], self.under[n]));
            // Cut from underneath, the side up's cut reaching the cell beside.
            let under_cut = z1 < z - HAIR && u > u2 + HAIR && u1 >= u - HAIR;
            // Cut from the side up, the underside's cut reaching the cell beside.
            let top_cut = u1 > u + HAIR && z < z2 - HAIR && z1 <= z + HAIR;
            for read in [under_cut.then_some((z1, u)), top_cut.then_some((z, u1))].into_iter().flatten() {
                if read.0 - read.1 < best.0 - best.1 {
                    best = read;
                }
            }
        }
        best
    }

    /// The side up's cut at cell `c`: where the cell is open, down to the
    /// underside there, which the side up has reached at least.
    fn top(&self, c: usize) -> f32 {
        self.z[c].max(self.under[c])
    }

    /// How thick the material is at cell `c`, as it is read.
    pub(crate) fn thick(&self, c: usize) -> f32 {
        let (z, u) = self.reading(c);
        z - u
    }

    /// Whether cell `c` is open by every view, as it is read.
    pub(crate) fn open(&self, c: usize) -> bool {
        self.thick(c) <= THROUGH as f32
    }

    /// Whether material stands at cell `c`, as it is read.
    pub(crate) fn stands(&self, c: usize) -> bool {
        !self.open(c)
    }

    /// Of cell `c`, the cells on either side of it along each axis a turn
    /// reverses, each way round: the cell beside it, and the one on its
    /// other side, None off the grid.
    fn across(&self, c: usize) -> impl Iterator<Item = (usize, Option<usize>)> {
        let (nx, ny) = (self.nx, self.ny);
        let (i, j) = (c % nx, c / nx);
        let (left, right) = ((i > 0).then(|| c - 1), (i + 1 < nx).then(|| c + 1));
        let (down, up) = ((j > 0).then(|| c - nx), (j + 1 < ny).then(|| c + nx));
        let [x, y] = self.axes;
        let pairs = [(x, left, right), (x, right, left), (y, down, up), (y, up, down)];
        pairs.into_iter().filter_map(|(on, n1, n2)| Some((on.then_some(n1?)?, n2)))
    }

    /// Whether cell `c`, off `part`, is the part's as the stock reads (see
    /// the module's notes): along an axis a turn reverses it lies between a
    /// cell of the part and a cell off it, and reads as the cell of the part
    /// does, the other not.
    pub(crate) fn edge_of(&self, part: &ModelMap, c: usize) -> bool {
        let on = |n: usize| part.at(n % self.nx, n / self.nx).top.is_some();
        let same = |a: usize, b: usize| (self.z[a] - self.z[b]).abs() <= HAIR && (self.under[a] - self.under[b]).abs() <= HAIR;
        !on(c) && self.across(c).any(|(off, of)| of.is_some_and(|of| on(of) && same(c, of)) && !on(off) && !same(c, off))
    }

    /// Whether cell `c` is the part's, as the stock reads it: on its map, or
    /// on its edge ([`Stands::edge_of`]).
    pub(crate) fn of_part(&self, part: &ModelMap, c: usize) -> bool {
        part.at(c % self.nx, c / self.nx).top.is_some() || self.edge_of(part, c)
    }

    /// The middle of cell `c`, mm, in the frame of the side up.
    pub(crate) fn centre(&self, c: usize) -> [f64; 2] {
        [((c % self.nx) as f64 + 0.5) * self.cell, ((c / self.nx) as f64 + 0.5) * self.cell]
    }
}

/// The four cells beside cell `c` of a grid `nx` by `ny`, those on it.
pub(crate) fn beside(c: usize, nx: usize, ny: usize) -> impl Iterator<Item = usize> {
    let (i, j) = (c % nx, c / nx);
    [(i > 0).then(|| c - 1), (i + 1 < nx).then(|| c + 1), (j > 0).then(|| c - nx), (j + 1 < ny).then(|| c + nx)].into_iter().flatten()
}
