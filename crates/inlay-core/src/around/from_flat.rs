//! A round stock lowered by the flat views of the same bar, cut at fixed
//! angles.
//!
//! Each line is followed inwards from where it ends, through the cells of
//! every view, to the first place where none says it is cut: exactly, with no
//! boxes, since a line has no width. So it says of the bar at its own
//! direction what a cut taken from it would, no more and no less than a view
//! says there.
//!
//! **Never less than stands.** A line is drawn in only over what some view
//! says is gone. As in the walk, what lies within [`SLIVER`] of a surface
//! counts as cut, so that two cuts that meet leave no skin between them, and a
//! wall that a line runs along within a sliver stands.

use super::{out, Around};
use crate::sim::HeightMap;
use crate::views::walk::{View, SLIVER};
use crate::views::Shape;

/// More than a height kept in four bytes is rounded by, mm.
const ROUNDED: f64 = 2e-6;

/// Where a line lies over a row of cells of a view, mm from the axis.
struct Over {
    row: usize,
    near: f64,
    far: f64,
}

/// A line as a view sees it.
pub(super) struct Line<'a> {
    map: &'a HeightMap,
    /// How high above the axis the view's heights count from.
    top: f64,
    /// How fast the line rises.
    rise: f64,
    /// The rows it lies over, from its end inwards.
    over: Vec<Over>,
}

impl<'a> Line<'a> {
    /// The line in the direction `degrees` of a bar that reaches `sweeps`.
    pub(super) fn of(shape: Shape, view: &'a View, degrees: f64, sweeps: f64) -> Line<'a> {
        let map = &view.map;
        let (across, rise) = (degrees - view.angle).to_radians().sin_cos();
        let mut over: Vec<Over> = (0..map.ny)
            .filter_map(|row| {
                // The rows at the ends reach as far as anything does.
                let from = if row == 0 { f64::NEG_INFINITY } else { map.start[1] + row as f64 * map.cell - SLIVER };
                let to = if row + 1 == map.ny { f64::INFINITY } else { map.start[1] + (row + 1) as f64 * map.cell + SLIVER };
                let (near, far) = if across.abs() < 1e-12 {
                    if from > 0.0 || to < 0.0 {
                        return None;
                    }
                    (0.0, sweeps)
                } else {
                    let (a, b) = (from / across, to / across);
                    (a.min(b).max(0.0), a.max(b).min(sweeps))
                };
                (near <= far).then_some(Over { row, near, far })
            })
            .collect();
        if across > 0.0 {
            over.reverse();
        }
        Line { map, top: shape.seen(view.angle)[1] / 2.0, rise, over }
    }

    /// The furthest out, no further than `from`, that the view leaves material
    /// on the line in column `i` more than a sliver under its surface; and how
    /// far out that surface is, which may be past `from`. None where it leaves
    /// none.
    fn stands(&self, i: usize, from: f64) -> Option<[f64; 2]> {
        let mut found: Option<[f64; 2]> = None;
        for Over { row, near, far } in &self.over {
            if found.is_some_and(|[under, _]| under >= *far) {
                break;
            }
            let end = far.min(from);
            if end < *near {
                continue;
            }
            let height = f64::from(self.map.at(i, *row)) + self.top;
            let ends = if self.rise > 0.0 {
                // It goes down into the material as it goes in.
                [((height - SLIVER) / self.rise).min(end), ((height + ROUNDED) / self.rise).min(*far)]
            } else if end * self.rise < height - SLIVER {
                [end, *far]
            } else {
                // It rises as it goes in, and is over the surface already.
                continue;
            };
            if ends[0] >= *near && found.is_none_or(|[under, _]| ends[0] > under) {
                found = Some(ends);
            }
        }
        found
    }
}

impl Around {
    /// Lowers each line of the stock, of a bar of `shape`, by what `views` say
    /// is gone. The order of the views changes nothing.
    pub(crate) fn lower_by(&mut self, shape: Shape, views: &[&View]) {
        let (nx, sweeps) = (self.map.nx, self.sweeps);
        for view in views {
            assert!(view.map.nx == nx && view.map.cell == self.map.cell, "a view not on the cells of the round stock");
        }
        for row in 0..self.rows() {
            let degrees = self.direction(row);
            let lines: Vec<Line> = views.iter().map(|view| Line::of(shape, view, degrees, sweeps)).collect();
            for (i, z) in self.numbers_mut(row).iter_mut().enumerate() {
                let stood = out(sweeps, *z);
                let stands = followed(&lines, i, stood);
                if stands < stood {
                    *z = z.min((stands - sweeps) as f32);
                }
            }
        }
    }
}

/// How far out a line that stood to `stood` stands by every view.
pub(super) fn followed(lines: &[Line], i: usize, stood: f64) -> f64 {
    // Where it is by the material more than a sliver deep, and the least far
    // out a surface was met on the way there.
    let (mut at, mut stands) = (stood, stood);
    loop {
        let before = at;
        for line in lines {
            let Some([under, surface]) = line.stands(i, at) else {
                return 0.0;
            };
            if under < at {
                (at, stands) = (under, stands.min(surface));
            }
        }
        if at == before {
            return stands;
        }
    }
}
