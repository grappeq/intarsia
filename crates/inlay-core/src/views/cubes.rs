//! The stock read cube by cube, for a turn that brings up a face at right
//! angles to one cut before: the material stood on an edge, or laid down
//! again after a cut into an edge.
//!
//! Every view's cells are faces of one block of cubes ([`crate::sheet`]),
//! so a cube is the same piece of material in every view. Each view says of
//! each cube of its columns whether it holds none: the whole cube lies above
//! that view's surface there. Two views of opposite faces say it together:
//! a cube that lies wholly outside what they leave between them holds none,
//! and a column where they meet ([`THROUGH`]) holds none at all. Views at
//! right angles each give a part of a cube: together they still leave some,
//! so the cube holds material. So whatever is read of the cubes rounds
//! towards more material, never less.
//!
//! - **The last cube along an axis reaches to the material's end**: the
//!   block's first face is the face up and its last the face underneath,
//!   where the block ends short of them or runs past them, so that there is
//!   no sliver of material without a cube and none invented past it.
//! - **The view that comes up** ([`Cubes::lower`]) is lowered, column by
//!   column, to the first cube that holds material by every view: that
//!   cube's upper face, or its own height where that is lower. A column with
//!   no cube left is open, right through. The underside is raised the same
//!   way from below, to the lowest cube that holds material. Where no view
//!   at right angles to the one coming up has cut, no cell changes.
//! - **Who cut into a part** is not carried across: a cell lowered by what a
//!   view at right angles took keeps the byte it had, and the step that
//!   took it is not blamed for it. The check is not made with an edge up,
//!   and laid down again it reads the stock as it stands.

use crate::sheet::{Block, Lying};
use crate::sim::THROUGH;
use crate::turn::{Axis, Face, Lie, Turn};

/// Material thinner than this, mm, is not there: as the timeline has it. A
/// cube is taken as above a surface it lies less than this into.
const SLIVER: f64 = 1e-4;

/// The axis of the block, as the material first lay, a face looks along:
/// 0 across its width, 1 along its depth, 2 through its thickness.
pub(crate) fn axis_of(face: Face) -> usize {
    match face {
        Face::Left | Face::Right => 0,
        Face::Front | Face::Back => 1,
        Face::Top | Face::Bottom => 2,
    }
}

/// The lie a face is seen from where it was never up: the face first up as
/// it first lay, the face underneath turned over about Y, an edge turned up
/// by the one quarter turn about X or Y that brings it up from the first lie.
pub(crate) fn page_lie(face: Face) -> Lie {
    let first = Lie::FIRST;
    match face {
        Face::Top => first,
        Face::Bottom => first.turned(Turn::over(Axis::Y)),
        Face::Back => first.turned(Turn::by(Axis::X, 90)),
        Face::Front => first.turned(Turn::by(Axis::X, 270)),
        Face::Left => first.turned(Turn::by(Axis::Y, 90)),
        Face::Right => first.turned(Turn::by(Axis::Y, 270)),
    }
}

/// The two other axes of the block, the lower first.
fn others(axis: usize) -> (usize, usize) {
    match axis {
        0 => (1, 2),
        1 => (0, 2),
        _ => (0, 1),
    }
}

/// How many cubes, from the face up, of a column of `lying` lie wholly above
/// a surface at height `z` of a material `t` thick as it lies: the first
/// cube's upper face is the face up and the last cube's lower face the face
/// underneath. All of them where `z` is at the face underneath or below it.
fn above(z: f32, lying: &Lying, cell: f64, t: f64) -> usize {
    let layers = lying.layers;
    let z = f64::from(z) - SLIVER;
    if layers == 0 || -t >= z {
        return layers;
    }
    // The lower face of cube `k`, short of the last.
    let lower = |k: usize| lying.face(cell, k + 1);
    let mut k = (((-z - lying.down) / cell).floor().max(0.0) as usize).min(layers - 1);
    while k > 0 && lower(k - 1) < z {
        k -= 1;
    }
    while k < layers - 1 && lower(k) >= z {
        k += 1;
    }
    k
}

/// What the views leave of each column of cubes of the block, along each of
/// its axes: see the module's notes.
pub(crate) struct Cubes {
    block: Block,
    /// The material's size as it first lay.
    size: [f64; 3],
    /// Per axis of the block, over its columns along it (indexed by the two
    /// other axes, `c[p] * n[q] + c[q]`, `p` the lower), the first and the
    /// last cube along it, as the block counts them, that holds material by
    /// the views along it: none where the first is past the last. Empty for
    /// an axis no view along it has cut.
    first: [Vec<i32>; 3],
    last: [Vec<i32>; 3],
}

impl Cubes {
    /// The cubes of `block`, a material `size` large as it first lay, as the
    /// views `views` leave them: of each, how the material lay and its
    /// heights on the grid of that lie. One view to a face.
    pub(crate) fn of<'a>(block: Block, size: [f64; 3], views: impl IntoIterator<Item = (Lie, &'a [f32])>) -> Cubes {
        let n = block.n;
        let mut first: [Vec<i32>; 3] = Default::default();
        let mut last: [Vec<i32>; 3] = Default::default();
        // Per axis, the heights of the first view along it, for where two meet.
        let mut met: [Vec<f32>; 3] = Default::default();
        let mut cut = [false; 3];
        for (lie, z) in views {
            let lying = block.lying(lie);
            let t = lie.size(size)[2];
            let [(xa, xf), (ya, yf), (za, zf)] = Block::axes(lie);
            let (p, q) = others(za);
            let [nx, ny] = lying.n;
            debug_assert_eq!(z.len(), nx * ny, "a view not on the grid of its lie");
            let second = !met[za].is_empty();
            if first[za].is_empty() {
                first[za] = vec![0; n[p] * n[q]];
                last[za] = vec![n[za] as i32 - 1; n[p] * n[q]];
            }
            if !second {
                met[za] = vec![0.0; n[p] * n[q]];
            }
            for j in 0..ny {
                for i in 0..nx {
                    let h = z[j * nx + i];
                    let mut c = [0usize; 3];
                    c[xa] = if xf { i } else { n[xa] - 1 - i };
                    c[ya] = if yf { j } else { n[ya] - 1 - j };
                    let at = c[p] * n[q] + c[q];
                    let k = above(h, &lying, block.cell, t) as i32;
                    if zf {
                        first[za][at] = first[za][at].max(k);
                    } else {
                        last[za][at] = last[za][at].min(n[za] as i32 - 1 - k);
                    }
                    // Two opposite faces cut to meet: nothing is left between.
                    // Each keeps the cubes it took: see `taker`.
                    if second && f64::from(h) + f64::from(met[za][at]) + t <= THROUGH {
                        first[za][at] = first[za][at].max(last[za][at] + 1);
                    } else if !second {
                        met[za][at] = h;
                    }
                    cut[za] |= k > 0;
                }
            }
        }
        for axis in 0..3 {
            let column = |at: usize| (first[axis][at], last[axis][at]);
            let whole = (0, n[axis] as i32 - 1);
            if !cut[axis] && (0..first[axis].len()).all(|at| column(at) == whole) {
                first[axis] = Vec::new();
                last[axis] = Vec::new();
            }
        }
        Cubes { block, size, first, last }
    }

    pub(super) fn block(&self) -> Block {
        self.block
    }

    /// Whether any view along `axis` of the block has cut a cube.
    pub(crate) fn cut(&self, axis: usize) -> bool {
        !self.first[axis].is_empty()
    }

    /// The first and the last cube along `axis` of the column through cube
    /// `c` that hold material by the views along it.
    pub(super) fn range(&self, axis: usize, c: [usize; 3]) -> (i32, i32) {
        if self.first[axis].is_empty() {
            return (0, self.block.n[axis] as i32 - 1);
        }
        let (p, q) = others(axis);
        let at = c[p] * self.block.n[q] + c[q];
        (self.first[axis][at], self.last[axis][at])
    }

    /// Whether cube `c` holds material by the views along every axis but
    /// `skip`.
    fn holds(&self, c: [usize; 3], skip: usize) -> bool {
        (0..3).filter(|&axis| axis != skip).all(|axis| {
            let (first, last) = self.range(axis, c);
            (first..=last).contains(&(c[axis] as i32))
        })
    }

    /// The face, as the material first lay, of a view along an axis other
    /// than `skip` that took cube `c`; None where none did. Where views along
    /// both other axes took it, the one along the lower axis; where two
    /// opposite faces did, the one that did not take the whole column, since
    /// a cell cut to meet the other face's cut is lowered to right through,
    /// and of two that did, the left or the front.
    pub(super) fn taker(&self, c: [usize; 3], skip: usize) -> Option<Face> {
        const ENDS: [[Face; 2]; 3] = [[Face::Left, Face::Right], [Face::Front, Face::Back], [Face::Top, Face::Bottom]];
        (0..3).filter(|&axis| axis != skip).find_map(|axis| {
            let (first, last) = self.range(axis, c);
            let at = c[axis] as i32;
            let whole = first >= self.block.n[axis] as i32;
            match (at < first, at > last) {
                (false, false) => None,
                (true, true) if whole && last >= 0 => Some(ENDS[axis][1]),
                (true, _) => Some(ENDS[axis][0]),
                (false, true) => Some(ENDS[axis][1]),
            }
        })
    }

    /// Whether some view at right angles to a face up as `lie` has cut: only
    /// then does [`Cubes::lower`] change a cell.
    pub(crate) fn across(&self, lie: Lie) -> bool {
        let [(xa, _), (ya, _), _] = Block::axes(lie);
        self.cut(xa) || self.cut(ya)
    }

    /// Lowers the heights `z` of the view of the face up as `lie`, on the
    /// grid of that lie, column by column to the first cube that holds
    /// material by every view: that cube's upper face, or its own height
    /// where that is lower; a column with no cube left to right through,
    /// `-t` as it lies, or its own height where that is lower. And raises
    /// `under`, the underside per cell as the side up sees it, to the lower
    /// face of the lowest cube that holds material, where that is higher.
    /// A column whose first cube that holds material is the first its own
    /// view and the one opposite leave, or whose last is their last, keeps
    /// its height, or its underside, to the bit: nothing changes where no
    /// view at right angles has cut.
    pub(crate) fn lower(&self, lie: Lie, z: &mut [f32], mut under: Option<&mut [f32]>) {
        if !self.across(lie) {
            return;
        }
        let n = self.block.n;
        let (cell, lying) = (self.block.cell, self.block.lying(lie));
        let t = lie.size(self.size)[2];
        let bottom = -t as f32;
        let [(xa, xf), (ya, yf), (za, zf)] = Block::axes(lie);
        let [nx, ny] = lying.n;
        let layers = lying.layers as i32;
        for j in 0..ny {
            for i in 0..nx {
                let at = j * nx + i;
                let mut c = [0usize; 3];
                c[xa] = if xf { i } else { n[xa] - 1 - i };
                c[ya] = if yf { j } else { n[ya] - 1 - j };
                let (lo, hi) = self.range(za, c);
                let (from, to) = if zf { (lo, hi) } else { (layers - 1 - hi, layers - 1 - lo) };
                let mut holds = |k: i32| {
                    c[za] = if zf { k as usize } else { (layers - 1 - k) as usize };
                    self.holds(c, za)
                };
                let Some(top) = (from..=to).find(|&k| holds(k)) else {
                    z[at] = z[at].min(bottom);
                    continue;
                };
                if top > from {
                    z[at] = z[at].min(lying.face(cell, top as usize) as f32);
                }
                if let Some(under) = under.as_deref_mut() {
                    let low = (top..=to).rev().find(|&k| holds(k)).unwrap_or(top);
                    if low < to {
                        under[at] = under[at].max(lying.face(cell, low as usize + 1) as f32);
                    }
                }
            }
        }
    }

    /// The view of `face` lowered by every view, as [`Cubes::lower`] lowers
    /// it: `own`, its heights as last cut, on the grid of `lie`, the lie it
    /// was cut in; or, where it was never cut, a fresh face seen from
    /// [`page_lie`]. Returns the lie and the heights.
    pub(crate) fn seen(&self, face: Face, own: Option<(Lie, &[f32])>) -> (Lie, Vec<f32>) {
        let (lie, mut z) = match own {
            Some((lie, z)) => (lie, z.to_vec()),
            None => {
                let lie = page_lie(face);
                let [nx, ny] = self.block.lying(lie).n;
                (lie, vec![0.0; nx * ny])
            }
        };
        self.lower(lie, &mut z, None);
        // Where nothing at right angles has cut, what its own view and the
        // one opposite leave: a column they leave nothing of is open.
        if !self.across(lie) {
            let (n, lying, t) = (self.block.n, self.block.lying(lie), lie.size(self.size)[2] as f32);
            let [(xa, xf), (ya, yf), (za, _)] = Block::axes(lie);
            for j in 0..lying.n[1] {
                for i in 0..lying.n[0] {
                    let mut c = [0usize; 3];
                    c[xa] = if xf { i } else { n[xa] - 1 - i };
                    c[ya] = if yf { j } else { n[ya] - 1 - j };
                    let (lo, hi) = self.range(za, c);
                    if lo > hi {
                        let at = j * lying.n[0] + i;
                        z[at] = z[at].min(-t);
                    }
                }
            }
        }
        (lie, z)
    }

    /// A view seen as [`Cubes::seen`] sees it, thinned for drawing: see
    /// [`Side`].
    pub(crate) fn side(&self, face: Face, own: Option<(Lie, &[f32])>, stride: usize) -> Side {
        let (lie, z) = self.seen(face, own);
        let lying = self.block.lying(lie);
        let [nx, ny] = lying.n;
        let stride = stride.max(1);
        let (dx, dy) = (nx.div_ceil(stride), ny.div_ceil(stride));
        let mut heights = vec![f32::INFINITY; dx * dy];
        for j in 0..ny {
            for i in 0..nx {
                let block = &mut heights[(j / stride) * dx + i / stride];
                *block = block.min(z[j * nx + i]);
            }
        }
        Side { face, lie, nx: dx, ny: dy, start: lying.start, thickness: lie.size(self.size)[2], heights }
    }
}

/// A view of the stock that is neither up nor underneath, thinned for
/// drawing: of each block of cells the lowest, so that a narrow cut stays
/// visible. It shows the view as it stood at the last turn, lowered by what
/// every other view had taken then: a cut since, from the face up, is not
/// in it. Kept once for every stock of a stretch.
#[derive(Debug, Clone, PartialEq)]
pub struct Side {
    /// The face it is seen from, and how the material lies with that face
    /// up, the frame its cells are in: the lie it was last cut in.
    pub face: Face,
    pub lie: Lie,
    /// The cells along X and Y as thinned, where the grid starts, mm, and
    /// how thick the material is, as it lies so.
    pub nx: usize,
    pub ny: usize,
    pub start: [f64; 2],
    pub thickness: f64,
    /// Row by row: 0 on the face, `-thickness` where it is open.
    pub heights: Vec<f32>,
}
