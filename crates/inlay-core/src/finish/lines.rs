//! Side by side passes over a gentle region.

use crate::finish::grid::{Grid, Region};
use crate::finish::path::runs;
use crate::finish::surface::Surface;
use crate::toolpath::P3;

/// How far inside a region's edge its outermost pass runs, mm.
const INSIDE: f64 = 0.001;

/// How far apart along the surface two passes are at a place that are `step`
/// apart seen from above.
pub fn apart(grid: &Grid, node: usize, step: f64) -> f64 {
    let n = grid.normal(node);
    let [a, b] = grid.along.turned([n[0] / n[2], n[1] / n[2]]);
    step * (1.0 + b * b / (1.0 + a * a)).sqrt()
}

/// Where the passes of a region lie across them, `apart` measured along the
/// surface: evenly, the first and the last at its edges, and as close as its
/// steepest place across them asks.
pub fn places(grid: &Grid, region: &Region, apart: f64) -> Vec<f64> {
    let steepest = region.core.iter().map(|&node| self::apart(grid, node, 1.0));
    let step = apart / steepest.fold(1.0, f64::max);
    let across = |node: &usize| grid.place(*node)[1];
    let edges = region.between.iter().map(|s| grid.along.turned(s.at)[1]);
    let Some((low, high)) = region.span(region.core.iter().map(across).chain(edges), region.over.iter().map(across), step) else {
        return Vec::new();
    };
    let (low, high) = (low + INSIDE, high - INSIDE);
    if high - low < step / 4.0 {
        return vec![(low + high) / 2.0];
    }
    let count = ((high - low) / step).ceil();
    (0..=count as usize).map(|k| low + (high - low) * k as f64 / count).collect()
}

/// The passes at `v` where `active` says one of the places beside it is to
/// be gone over.
pub fn passes_at(surface: &Surface, grid: &Grid, v: f64, active: impl Fn(usize) -> bool) -> Vec<Vec<P3>> {
    let row = grid.row(v);
    let on = |i: usize| active(row * grid.across + i) || active((row + 1) * grid.across + i);
    let at = |i: usize| grid.along.turned([grid.at(i as f64, 0.0)[0], v]);
    let mut out = Vec::new();
    let mut i = 0;
    while i < grid.across {
        if !on(i) {
            i += 1;
            continue;
        }
        let start = i;
        while i < grid.across && on(i) {
            i += 1;
        }
        // The edge is past the last place inside it.
        let (from, to) = (start.saturating_sub(1), i.min(grid.across - 1));
        out.extend(runs(surface, at(from), at(to), grid.cell));
    }
    out
}
