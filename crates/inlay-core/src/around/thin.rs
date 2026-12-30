//! How thick a bar is across its thinnest at a place along it, from the lines from
//! its axis.
//!
//! - **The section** at a cell along the bar is taken as the points its lines end at,
//!   with the shape a string pulled tight round them has. How thick it is across is the
//!   least distance two parallel jaws stand apart that hold it, whatever way they are
//!   turned: 2 mm for a neck turned to a radius of 1, and what is left between two flats
//!   for a neck that has them, on both sides of the axis or on one.
//! - **It is hardly less than the bar is.** A line stands no nearer the axis than the bar
//!   does, and all of it counts as full. Only a sharp edge that falls between two lines
//!   is not in it: on cells of 0.1 mm that takes a hundredth or two off how thick it is.
//! - **What it misses**: material thin and beside the axis, which the lines take for full
//!   from the axis on (the stock asks how high it stands as it lies besides); two thick sides that only a thin web joins; and what is thin over
//!   less than a cell along the bar.
//!
//! Most places are far from thin. They are asked by [`FEW`] of the lines: what those
//! alone hold is no thicker than what all do.

use super::from_flat::{followed, Line};
use super::{out, Around};
use crate::geom::length;
use crate::views::walk::View;
use crate::views::Shape;

/// How many lines round the bar a place is asked by first.
const FEW: usize = 32;

impl Around {
    /// Of each place of `asked`, a cell along the bar and a thickness in mm: how thick
    /// the bar is across its thinnest there, where that is under the thickness. The bar is
    /// as these lines have it, of a bar of `shape`, and as the `views` have cut it.
    pub(crate) fn thinner(&self, shape: Shape, views: &[&View], asked: &[(usize, f64)]) -> Vec<Option<f64>> {
        let every = (self.map.ny / FEW).max(1);
        let few: Vec<usize> = (0..self.map.ny).step_by(every).chain(self.map.ny..self.rows()).collect();
        let first = self.asked_by(shape, views, (&few, every), asked);
        let open: Vec<usize> = (0..asked.len()).filter(|k| first[*k].is_some()).collect();
        let mut found = vec![None; asked.len()];
        if !open.is_empty() {
            let all: Vec<usize> = (0..self.rows()).collect();
            let left: Vec<(usize, f64)> = open.iter().map(|k| asked[*k]).collect();
            for (k, thin) in open.into_iter().zip(self.asked_by(shape, views, (&all, 1), &left)) {
                found[k] = thin;
            }
        }
        found
    }

    /// The same by the lines of `rows` alone, which stand no more than `apart` steps
    /// from one another.
    fn asked_by(&self, shape: Shape, views: &[&View], (rows, apart): (&[usize], usize), asked: &[(usize, f64)]) -> Vec<Option<f64>> {
        let mut ends: Vec<Vec<[f64; 2]>> = vec![Vec::with_capacity(rows.len()); asked.len()];
        let mut nearest = vec![f64::INFINITY; asked.len()];
        for &row in rows {
            let degrees = self.direction(row);
            let lines: Vec<Line> = views.iter().map(|view| Line::of(shape, view, degrees, self.sweeps)).collect();
            let [s, c] = self.directions[row];
            for (k, &(column, _)) in asked.iter().enumerate() {
                let far = followed(&lines, column, out(self.sweeps, self.number(row * self.map.nx + column)));
                nearest[k] = nearest[k].min(far);
                ends[k].push([far * s, far * c]);
            }
        }
        // A circle that fits in between the ends of lines that are all as long.
        let within = (std::f64::consts::PI * apart as f64 / self.map.ny as f64).cos();
        let of = |(k, &(_, least)): (usize, &(usize, f64))| {
            if 2.0 * nearest[k] * within >= least {
                return None;
            }
            Some(across(std::mem::take(&mut ends[k]))).filter(|thick| *thick < least)
        };
        asked.iter().enumerate().map(of).collect()
    }
}

/// How far apart two parallel lines have to be at the least to hold all of `points`
/// between them.
fn across(mut points: Vec<[f64; 2]>) -> f64 {
    points.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    points.dedup();
    let turn = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    let half = |points: &mut dyn Iterator<Item = &[f64; 2]>| {
        let mut chain: Vec<[f64; 2]> = Vec::new();
        for p in points {
            while chain.len() > 1 && turn(chain[chain.len() - 2], chain[chain.len() - 1], *p) <= 0.0 {
                chain.pop();
            }
            chain.push(*p);
        }
        chain.pop();
        chain
    };
    let hull = [half(&mut points.iter()), half(&mut points.iter().rev())].concat();
    let count = hull.len();
    if count < 3 {
        return 0.0;
    }
    // The least is met with one of the two along a side. The point furthest from a side
    // goes round with it.
    let mut far = 1;
    let mut least = f64::INFINITY;
    for i in 0..count {
        let (a, b) = (hull[i], hull[(i + 1) % count]);
        while turn(a, b, hull[(far + 1) % count]) > turn(a, b, hull[far]) {
            far = (far + 1) % count;
        }
        least = least.min(turn(a, b, hull[far]) / length(b[0] - a[0], b[1] - a[1]));
    }
    least
}
