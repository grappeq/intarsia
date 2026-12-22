//! Where a cut from a face has broken into a cut from an edge: what stands
//! beside the break and is the wall of the edge's cut falling away from it is
//! not a web between the two, and is not left between ([`super::web`]). A web
//! that stands beside a break is one all the same, and is said and told.
//!
//! - **A break** is a column where the face's cut ends in the gap the edge's
//!   cut left of it, or past it: the material that stood between them there
//!   is gone.
//! - **The wall falling away** is followed cell by cell from the breaks: a
//!   cell is struck where its web ends, at the edge's cut, no nearer to the
//!   face's floor than in the broken or struck cell beside it and no more than
//!   a cell further. So a round hole's wall is climbed cube by cube, and a
//!   step in the edge's cut of more than a cell, down to a narrower section
//!   of it, is not: the web over that section stands. Nor is a wall that comes
//!   nearer again.
//! - **And only ever steeper**, over [`SPAN`] cells, to one of them: a round
//!   wall falls away steeper the further it goes, a slope as steep. A wall that
//!   has fallen and goes on level, or less steep, is another section of the
//!   cut, and what stands over it is a web. Else the cone a wider drill leaves
//!   at the shoulder of a stepped hole would be climbed slantwise, a cube at a
//!   time, onto the web over the narrower one, and so would the round corner a
//!   bit leaves where a side pocket goes down a step.
//! - **Only under one level floor**, to a hair: the floor of the cell struck
//!   would have broken in where the break is, and goes on level from cell to
//!   cell. The web a pocket a little shallower leaves beside the one that broke
//!   in is said, and so is what a pocket leaves round a hole from above that
//!   goes right through the edge's. What stands beside a groove cut by a V-bit
//!   or a ball end that broke in is said too: its flank rises off the break,
//!   and from the cells it is no other than a shallower cut.
//! - **This errs to saying too much.** Where a round hole's wall falls by more
//!   than a cell from a column to the next, past 45 degrees from its crown, the
//!   steep strip outside of there is not struck: once the hole is broken into
//!   above its axis the strip is said, and the step told of it. A web that is
//!   not there is the lesser harm, beside one that is there and not said.
//! - **A slope of the edge's cut no steeper than that** is a wall falling away
//!   as a round one is, however far it goes on.
//! - **A column open to the face by the edge's cut alone** is no break: there
//!   was nothing there for the face's cut to break.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use super::stands::{EndAt, Stands, Stretch};
use super::web::{around, left_at};
use crate::sim::THROUGH;
use crate::turn::Face;

/// Heights within this of one another, mm, are the same.
const SAME: f32 = 1e-4;

/// How steep the edge's cut falls away is read over this many cells: over
/// one, a wall reads as level or as a whole step.
const SPAN: usize = 8;

/// The end of a stretch a face cut, where the other is an edge's.
#[derive(Clone, Copy, PartialEq)]
struct Wall {
    edge: Face,
    /// Whether the face is the one up, the stretch standing over the edge's
    /// cut; else the one underneath.
    up: bool,
}

impl Wall {
    /// A height as how far it lies the way the face's cut goes in.
    fn deep(self, height: f32) -> f32 {
        if self.up { -height } else { height }
    }
}

/// What stands between a face's cut and an edge's in a column: how deep the
/// face's floor lies, and how deep the edge's cut begins under it.
#[derive(Clone, Copy)]
struct Web {
    wall: Wall,
    floor: f32,
    end: f32,
}

impl Web {
    fn of(s: &Stretch) -> Option<Web> {
        let (wall, floor, end) = match (s.over, s.beneath) {
            (EndAt::Exact, EndAt::Cell(edge)) => (Wall { edge, up: true }, s.top, s.bottom),
            (EndAt::Cell(edge), EndAt::Exact) => (Wall { edge, up: false }, s.bottom, s.top),
            _ => return None,
        };
        Some(Web { wall, floor: wall.deep(floor), end: wall.deep(end) })
    }

    /// Whether the edge's cut falls away to here from a cell beside this one
    /// where it begins `from` deep, on cells of `cell`.
    fn falls_from(&self, from: f32, cell: f32) -> bool {
        (-SAME..=cell + SAME).contains(&(self.end - from))
    }
}

/// How deep the edge's cut under `web` begins in the column of cell `b`,
/// beside the web's: the same opening, side by side. None where it is not
/// there, or opens to the face by itself.
fn begins(stands: &Stands, b: usize, web: &Web) -> Option<f32> {
    let wall = web.wall;
    stands.gaps(b).find_map(|(from, to, [above, below])| {
        let (taker, near, far) = if wall.up { (above, from, to) } else { (below, to, from) };
        (taker == Some(wall.edge) && wall.deep(far) > web.end).then_some(wall.deep(near))
    })
}

/// The same, where the face's cut has broken into it in that column.
fn broken(stands: &Stands, b: usize, web: &Web) -> Option<f32> {
    let (z, under) = stands.faces(b);
    let face = web.wall.deep(if web.wall.up { z } else { under });
    begins(stands, b, web).filter(|&near| face >= near - THROUGH as f32)
}

/// How steep the edge's cut falls away to `web`, in the column of cell `c`:
/// the most cells it does, from any side, over [`SPAN`] of them.
fn steep(stands: &Stands, c: usize, web: &Web) -> i32 {
    let (nx, ny) = (stands.nx, stands.ny);
    let (i, j) = (c % nx, c / nx);
    // A step back, none or on along an axis `n` long.
    let along = |at: usize, n: usize| [at.checked_sub(SPAN), Some(at), Some(at + SPAN).filter(|&to| to < n)].into_iter().flatten();
    along(j, ny)
        .flat_map(|y| along(i, nx).map(move |x| y * nx + x))
        .filter_map(|b| begins(stands, b, web))
        .map(|near| ((web.end - near) / stands.cell as f32).round() as i32)
        .fold(0, i32::max)
}

/// Takes from `counts`, the cells of the stock with material left between two
/// sides, those where the wall of an edge's cut falls away from a break. On a
/// material `t` thick as it lies. Gives the cells beside a break or beside
/// one taken: what still counts of them stands beside an opening.
pub(super) fn strike(stands: &Stands, t: f32, counts: &mut [bool]) -> Vec<bool> {
    let (nx, ny, cell) = (stands.nx, stands.ny, stands.cell as f32);
    let at = |c: usize| left_at(stands, c, t).and_then(|s| Web::of(&s));
    let mut beside = vec![false; counts.len()];
    // The cells struck, the least steep on their way from the break first:
    // each with the steepest on it.
    let mut struck = BinaryHeap::new();
    for c in (0..counts.len()).filter(|&c| counts[c] && stands.taken(c)) {
        let Some(web) = at(c) else { continue };
        let mut falls = false;
        for near in around(c, nx, ny).filter_map(|b| broken(stands, b, &web)) {
            beside[c] = true;
            // Its own floor would have broken in there too.
            falls |= web.floor >= near - THROUGH as f32 && web.falls_from(near, cell);
        }
        if falls {
            struck.push(Reverse((steep(stands, c, &web), c)));
        }
    }
    for Reverse((_, c)) in &struck {
        counts[*c] = false;
    }
    while let Some(Reverse((steepest, c))) = struck.pop() {
        let web = at(c).expect("a cell struck");
        for n in around(c, nx, ny) {
            if !counts[n] {
                continue;
            }
            let Some(next) = at(n).filter(|next| next.wall == web.wall) else { continue };
            beside[n] = true;
            if (next.floor - web.floor).abs() > SAME || !next.falls_from(web.end, cell) {
                continue;
            }
            let here = steep(stands, n, &next);
            if here >= steepest - 1 {
                counts[n] = false;
                struck.push(Reverse((steepest.max(here), n)));
            }
        }
    }
    beside
}
