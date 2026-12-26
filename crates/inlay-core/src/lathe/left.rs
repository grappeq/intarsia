//! What a mill leaves standing that goes along the bar as low as it may, and
//! where that is over the part.

use super::chain::{envelope, joined, pieces, steps, At, Which};
use super::outline::{corners, Outline};
use super::reach::{in_order, FlatMill, Heights, TOUCH};
use super::search::{Search, Want};
use super::staircase::never_under;

/// Left over less than this is not said.
const OVER: f64 = 0.05;
/// Nor is a place shorter along the bar than this.
const SHORT: f64 = 0.001;

/// One mill's way along a part: its middle goes from one place to another, as low
/// as the part lets it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pass {
    pub mill: FlatMill,
    pub from: f64,
    pub to: f64,
}

/// A place where material is left over the part by more than 0.05 mm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LeftOver {
    pub from: f64,
    pub to: f64,
    /// The most that is left there, out from the axis.
    pub deep: f64,
}

impl LeftOver {
    /// How long the place is along the bar.
    pub fn wide(&self) -> f64 {
        self.to - self.from
    }
}

impl FlatMill {
    /// What is left of `before` once the mill has gone along `heights` over a bar
    /// that turned at least once at every place: never less than is left, and at
    /// most 0.005 mm more. The bar stays as it was where the mill does not come.
    ///
    /// That the bar turns on while the mill goes along leaves ridges besides. They
    /// are not in it: see [`FlatMill::advance`].
    pub fn left_along(&self, heights: &Heights, before: &Outline) -> Outline {
        let way = heights.points();
        let (Some((start, end)), Some(first), Some(last)) = (before.ends(), way.first(), way.last()) else {
            return before.clone();
        };
        let (from, to) = ((first[0] - self.radius).max(start), (last[0] + self.radius).min(end));
        if to <= from {
            return before.clone();
        }
        let turns = [first[0], last[0]].into_iter().chain(steps(way).map(|s| s.0)).chain(corners(way).into_iter().map(|c| c.x));
        let places = in_order(turns.flat_map(|x| [x - self.radius, x + self.radius]), from, to);
        let runs = never_under(&places, self.radius / 4.0, |a, b| self.radius_over(way, a, b));
        let mut lines: Vec<[At; 2]> = pieces(before.points()).collect();
        lines.extend(runs.iter().flat_map(|run| pieces(run)));
        Outline::of_points(joined(&envelope(&lines, Which::Lowest)))
    }

    /// A radius that every place between two is cut down to; None where the mill
    /// does not reach all of them from one place, nor stands over each.
    fn radius_over(&self, way: &[At], from: f64, to: f64) -> Option<f64> {
        let search = Search {
            mill: *self,
            chain: way,
            want: Want::Radius,
            middle: (from + to) / 2.0,
            half: (to - from) / 2.0,
            from: to - self.radius - TOUCH,
            to: from + self.radius + TOUCH,
            within: 1e-4,
        };
        let from_one = search.run().map(|found| found.value);
        // With its middle at each place in turn it leaves the height it has there,
        // as long as it is over the axis there.
        let over_each = self.gap(0.0) == 0.0 && from >= way[0][0] && to <= way[way.len() - 1][0];
        let over_each = over_each.then(|| {
            let at = |x: f64| super::chain::beside(way, x).unwrap_or((f64::INFINITY, f64::INFINITY));
            if from == to {
                return at(from).0.min(at(from).1);
            }
            let (first, past) = (way.partition_point(|p| p[0] <= from), way.partition_point(|p| p[0] < to));
            way[first.min(past)..past].iter().map(|p| p[1]).fold(at(from).1.max(at(to).0), f64::max)
        });
        from_one.into_iter().chain(over_each).reduce(f64::min)
    }
}

/// What is left of a bar once several mills have gone along it, one after the
/// other, each as low as `part` lets it. A mill that squares up the corners by
/// going onto the axis is a pass of its own, with its middle over the axis.
pub fn what_is_left(part: &Outline, bar: &Outline, passes: &[Pass]) -> Outline {
    passes.iter().fold(bar.clone(), |left, pass| {
        let heights = pass.mill.lowest_along(part, pass.from, pass.to);
        pass.mill.left_along(&heights, &left)
    })
}

/// Where what is left stands more than 0.05 mm over the part, in order along the
/// bar. Past the part's ends all of it does.
pub fn left_over(part: &Outline, left: &Outline) -> Vec<LeftOver> {
    let mut places: Vec<f64> = part.points().iter().chain(left.points()).map(|p| p[0]).collect();
    places.sort_by(f64::total_cmp);
    places.dedup();
    let mut found: Vec<LeftOver> = Vec::new();
    // The ends of a wall and of a cut beside it may differ by the last digit. What
    // lies between them is no place, and says nothing of how much is left.
    for w in places.windows(2).filter(|w| w[1] - w[0] > TOUCH) {
        let over = |x: f64, after: bool| {
            let [a, b] = [left, part].map(|o| super::chain::beside(o.points(), x).map_or(0.0, |(p, q)| if after { q } else { p }));
            a - b - OVER
        };
        let (a, b) = (over(w[0], true), over(w[1], false));
        if a <= 0.0 && b <= 0.0 {
            continue;
        }
        let cross = w[0] + (w[1] - w[0]) * (a / (a - b));
        let (from, to) = (if a > 0.0 { w[0] } else { cross }, if b > 0.0 { w[1] } else { cross });
        let deep = a.max(b) + OVER;
        match found.last_mut() {
            Some(last) if from - last.to <= TOUCH => {
                last.to = to;
                last.deep = last.deep.max(deep);
            }
            _ => found.push(LeftOver { from, to, deep }),
        }
    }
    found.retain(|place| place.wide() >= SHORT);
    found
}
