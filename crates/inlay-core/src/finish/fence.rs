//! Outlines asked about often: is a place inside one, near its edge, and
//! does a straight move cross it.

use crate::geom::{point_segment_distance, Point, Region};

/// Regions with their edges sorted into rows, so that a place asks only the
/// edges beside it. The regions may lie over one another.
pub struct Fence {
    /// Each edge with the place of its region in the list given, those of
    /// one region together.
    rows: Vec<Vec<(usize, Point, Point)>>,
    low: f64,
    height: f64,
}

impl Fence {
    pub fn new(regions: &[Region]) -> Self {
        let mut edges = Vec::new();
        for (i, region) in regions.iter().enumerate() {
            for ring in region.rings() {
                for (k, &a) in ring.iter().enumerate() {
                    edges.push((i, a, ring[(k + 1) % ring.len()]));
                }
            }
        }
        let low = edges.iter().map(|(_, a, _)| a[1]).fold(f64::INFINITY, f64::min);
        let high = edges.iter().map(|(_, a, _)| a[1]).fold(f64::NEG_INFINITY, f64::max);
        let count = (edges.len() / 2).clamp(1, 4000);
        let height = ((high - low) / count as f64).max(1e-3);
        let mut fence = Self { rows: vec![Vec::new(); if edges.is_empty() { 0 } else { count + 1 }], low, height };
        for edge in edges {
            for row in fence.rows_of(edge.1[1].min(edge.2[1]), edge.1[1].max(edge.2[1])) {
                fence.rows[row].push(edge);
            }
        }
        fence
    }

    fn rows_of(&self, low: f64, high: f64) -> std::ops::Range<usize> {
        // A number below 0 becomes 0 and one too large stays large.
        let row = |y: f64| ((y - self.low) / self.height).floor();
        let (first, last) = (row(low), row(high));
        if self.rows.is_empty() || last < 0.0 || first >= self.rows.len() as f64 {
            return 0..0;
        }
        first as usize..(last as usize + 1).min(self.rows.len())
    }

    pub fn inside(&self, p: Point) -> bool {
        let rows = self.rows_of(p[1], p[1]);
        let Some(row) = self.rows.get(rows.start).filter(|_| !rows.is_empty()) else { return false };
        let (mut of, mut odd) = (usize::MAX, false);
        for &(region, a, b) in row {
            if region != of {
                if odd {
                    return true;
                }
                of = region;
            }
            if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
                odd = !odd;
            }
        }
        odd
    }

    /// True within `by` of an edge.
    pub fn near(&self, p: Point, by: f64) -> bool {
        self.rows_of(p[1] - by, p[1] + by)
            .any(|row| self.rows[row].iter().any(|&(_, a, b)| point_segment_distance(p, a, b) <= by))
    }

    /// True where any of a straight move lies inside, or touches an edge.
    pub fn met_by(&self, from: Point, to: Point) -> bool {
        let side = |a: Point, b: Point, p: Point| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
        self.inside(from)
            || self.inside(to)
            || self.rows_of(from[1].min(to[1]), from[1].max(to[1])).any(|row| {
                self.rows[row].iter().any(|&(_, a, b)| {
                    let apart = (0..2).any(|i| from[i].max(to[i]) < a[i].min(b[i]) || a[i].max(b[i]) < from[i].min(to[i]));
                    !apart
                        && side(from, to, a) * side(from, to, b) <= 0.0
                        && side(a, b, from) * side(a, b, to) <= 0.0
                })
            })
    }
}
