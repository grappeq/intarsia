//! Whether what a flat step cuts of a stem is one cut that goes on from the part out over
//! it, so that it leaves the stem no weaker than the part beside it.
//!
//! - **Asked place by place**, seen from above, as the bar stands still under such a step:
//!   in rows across the bar, from [`INTO`] inside the part out over the stem.
//! - **A place of the stem is let off** where the cut goes on to it from the part without
//!   a break and is no deeper there than where it came from. From row to row it may shift
//!   sideways by one in [`ASIDE`], as the side of a shape drawn a little askew does. So a cut
//!   beside it, or past material left between, is none of it.
//! - **At a part's far end** all is mirrored along the bar: the part then lies on the same side.
//! - **Where it cannot be told it is not let off.** So a flat whose sides spread faster than
//!   that, and one with a deeper place over the stem alone, are said.

use super::super::turning_tasks::End;
use super::Cuts;
use crate::gcode::Segment;
use crate::geom::length;
use crate::sim::ToolProfile;

/// How far into the part a cut goes that is on the part, mm.
const INTO: f64 = 1.0;
/// How large a place is, mm, along the bar and across it.
const CELL: f64 = 0.1;
/// Every so many rows along the bar the cut may shift by one place more to the side.
const ASIDE: usize = 8;
/// What may stand between two passes of one cut, mm.
const RIDGE: f64 = 0.1;
/// How much deeper is no deeper, mm: more than the numbers of a file are rounded by.
const AS_DEEP: f64 = 0.005;

/// How low the cuts come at places in rows across the bar.
struct Lowest {
    /// Where the rows begin, along the bar and across it from the axis.
    from: [f64; 2],
    rows: usize,
    wide: usize,
    /// Over the axis, row by row; infinite where nothing is cut.
    low: Vec<f64>,
}

impl Lowest {
    fn row(&self, row: usize) -> &[f64] {
        &self.low[row * self.wide..][..self.wide]
    }

    /// Takes a cut in: each place as low as the tool comes anywhere within it.
    fn take(&mut self, s: &Segment, [y, z]: [f64; 2], end: End, tool: &ToolProfile, radius: f64) {
        let [a, b] = [s.from, s.to].map(|p| [if end == End::Far { -p[0] } else { p[0] }, p[1] - y, p[2] - z]);
        let tip = a[2].min(b[2]);
        if tip >= radius {
            return;
        }
        let half = CELL * std::f64::consts::FRAC_1_SQRT_2;
        let reach = tool.radius_at(radius - tip) + half;
        let over = |k: usize, count: usize| {
            let (low, high) = (a[k].min(b[k]) - reach, a[k].max(b[k]) + reach);
            let at = |place: f64| ((place - self.from[k]) / CELL).clamp(0.0, count as f64);
            at(low).floor() as usize..at(high).ceil() as usize
        };
        let (rows, across) = (over(0, self.rows), over(1, self.wide));
        for row in rows {
            for place in across.clone() {
                let low = &mut self.low[row * self.wide + place];
                if tip >= *low {
                    continue;
                }
                let at = [row, place].map(|k| (k as f64 + 0.5) * CELL);
                if let Some(here) = lowest_over([a, b], [self.from[0] + at[0], self.from[1] + at[1]], half, tool) {
                    *low = low.min(here);
                }
            }
        }
    }
}

/// How low the underside of a tool comes within `half` of a place as its tip goes from one
/// place to another. None where it does not come over it.
fn lowest_over([a, b]: [[f64; 3]; 2], at: [f64; 2], half: f64, tool: &ToolProfile) -> Option<f64> {
    let way = [0, 1, 2].map(|k| b[k] - a[k]);
    let off = [a[0] - at[0], a[1] - at[1]];
    let level = way[0].powi(2) + way[1].powi(2);
    let along = off[0] * way[0] + off[1] * way[1];
    let beside = off[0].powi(2) + off[1].powi(2);
    let reach = tool.radius + half;
    // The part of the way on which the tool is over the place, and where it is nearest.
    let (from, to, nearest) = if level < 1e-12 {
        if beside >= reach * reach {
            return None;
        }
        (0.0, 1.0, 0.0)
    } else {
        let root = along * along - level * (beside - reach * reach);
        if root <= 0.0 {
            return None;
        }
        let [from, to] = [-1.0, 1.0].map(|side| ((side * root.sqrt() - along) / level).clamp(0.0, 1.0));
        if from >= to {
            return None;
        }
        (from, to, (-along / level).clamp(from, to))
    };
    let under = |t: f64| {
        let far = (beside + 2.0 * along * t + level * t * t).max(0.0).sqrt();
        let up = tool.height((far - half).clamp(0.0, tool.radius)).unwrap_or(0.0);
        a[2] + way[2] * t + up
    };
    let ends = under(from).min(under(to)).min(under(nearest));
    if way[2] == 0.0 || level < 1e-12 {
        return Some(ends);
    }
    // It goes down along the way and up beside the place: closed in on between.
    let (mut low, mut high) = (from, to);
    while (high - low) * (level + way[2] * way[2]).sqrt() > 0.001 {
        let third = (high - low) / 3.0;
        if under(low + third) <= under(high - third) {
            high -= third;
        } else {
            low += third;
        }
    }
    Some(ends.min(under((low + high) / 2.0)))
}

/// Whether all that the `cuts`, of a file through which the bar stands still, take nearer
/// the axis than `radius` from `from` to `to` along the bar, at an `end` of a part, goes on
/// there from the part: that begins at `to` or before, or at its far end ends at `from` or past
/// it.
pub(super) fn from_the_part(cuts: &Cuts, [from, to]: [f64; 2], end: End, radius: f64) -> bool {
    let [from, to] = if end == End::Far { [-to, -from] } else { [from, to] };
    let [stem, part] = [to - from, INTO].map(|long| (long / CELL).ceil() as usize);
    let rows = stem + part;
    // A place more on each side than the stem is wide.
    let across = (radius / CELL).ceil() as usize + 1;
    let wide = 2 * across;
    let mut lowest = Lowest { from: [to - stem as f64 * CELL, -(across as f64) * CELL], rows, wide, low: vec![f64::INFINITY; rows * wide] };
    let tools: Vec<(u32, ToolProfile)> = cuts.built.program.tools.iter().map(|tool| (tool.number, tool.tool.profile())).collect();
    for s in cuts.built.interpreted.segments.iter().filter(|s| !s.rapid) {
        let Some((_, tool)) = tools.iter().find(|(number, _)| *number == s.tool) else { return false };
        lowest.take(s, cuts.axis, end, tool, radius);
    }

    // Nearer the axis than the stem's face, anywhere in the place.
    let into = |place: usize, low: f64| {
        let y = ((place as f64 + 0.5 - across as f64).abs() - 0.5) * CELL;
        length(y, low.max(0.0)) < radius
    };
    // The cut that reaches each place of a row from the part: how low it came there, and in
    // which place it was in the part.
    let mut came: Vec<(f64, usize)> = lowest.row(rows - 1).iter().copied().zip(0..).collect();
    let mut found = false;
    for row in (0..rows - 1).rev() {
        let aside = 1 + (rows - 1 - row) / ASIDE;
        let mut comes = Vec::with_capacity(wide);
        for (place, low) in lowest.row(row).iter().copied().enumerate() {
            let near = || came[place.saturating_sub(1)..(place + 2).min(wide)].iter().copied().filter(|(_, was)| was.abs_diff(place) <= aside);
            let as_low = near().filter(|(height, _)| *height <= low + AS_DEEP).min_by_key(|(_, was)| was.abs_diff(place));
            if row < stem && into(place, low) {
                found = true;
                if as_low.is_none() {
                    return false;
                }
            }
            let of = as_low.or_else(|| near().min_by(|a, b| a.0.total_cmp(&b.0)));
            // Past what is left standing the cut is another one, as low as that at the most.
            comes.push(of.map_or((f64::INFINITY, place), |(height, was)| (if low > height + RIDGE { low } else { height }, was)));
        }
        came = comes;
    }
    // Too narrow to be found in any place is not told.
    found
}
