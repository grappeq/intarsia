//! Passes at even heights round a steep region.
//!
//! The height the ball rests at is a surface over the grid. A pass is where
//! that surface is at one height, found between the places of the grid and
//! then followed as finely as the part asks. It stays on the lower side:
//! there the ball at that height is off the part.

use std::collections::BTreeMap;

use crate::finish::grid::{Grid, Region};
use crate::finish::passes::{Along, Refused, MOST_PLACES};
use crate::finish::path::{between, slack};
use crate::finish::surface::{Place, Surface};
use crate::geom::{distance, length, Point};
use crate::toolpath::P3;

/// How far inside a region's lowest and highest place its passes keep, mm.
const INSIDE: f64 = 0.001;

/// The surface is found to less than this below a pass, mm.
const CLOSE: f64 = 1.5e-4;

/// How close two places are brought to find the surface between them, mm. It
/// tells the steepest slope that is not a wall.
const NARROWEST: f64 = 1e-6;

/// Where the surface is still this far below, it is a wall the pass runs
/// along, mm.
const WALL: f64 = 0.01;

/// How far apart along the surface two passes are at a place that are `step`
/// apart in height, and no more than ten times that.
pub fn apart(normal: P3, step: f64) -> f64 {
    let up = normal[2];
    step / (1.0 - up * up).max(0.0).sqrt().max(0.1)
}

/// The heights of a region's passes, `apart` measured along the surface:
/// evenly, from its lowest place to its highest, the highest first, and as
/// close as its gentlest place asks.
pub fn heights(grid: &Grid, region: &Region, apart: f64, lowest: f64) -> Result<Vec<f64>, Refused> {
    let mut gentlest = region.core.iter().map(|&n| self::apart(grid.normal(n), 1.0)).fold(1.0, f64::max);
    if region.core.is_empty() {
        gentlest = region.between.iter().map(|s| self::apart(s.normal, 1.0)).fold(1.0, f64::max);
    }
    let step = apart / gentlest;
    let walls = region.walls.iter().flat_map(|&(a, b)| [a, b]);
    let own = region.core.iter().map(|&n| grid.z(n)).chain(region.between.iter().map(|s| s.z)).chain(walls);
    let Some((low, high)) = region.span(own.filter(|z| z.is_finite()), region.over.iter().map(|&n| grid.z(n)), step) else {
        return Ok(Vec::new());
    };
    let (low, high) = (low.max(lowest) + INSIDE, high - INSIDE);
    if high - low < step / 4.0 {
        return Ok(if high >= low { vec![(low + high) / 2.0] } else { Vec::new() });
    }
    let count = ((high - low) / step).ceil();
    if count > MOST_PLACES as f64 {
        return Err(Refused::TooMany { places: count, most: MOST_PLACES });
    }
    Ok((0..=count as usize).map(|k| high - (high - low) * k as f64 / count).collect())
}

/// How far along from a lower place to a higher one the surface is at `aim`,
/// if it bends evenly between the slopes it has at the two.
fn rising(low: &Place, high: &Place, aim: f64) -> Option<f64> {
    let long = distance(low.at, high.at);
    let way = [(high.at[0] - low.at[0]) / long, (high.at[1] - low.at[1]) / long];
    let (from, to) = (low.slope(way) * long, high.slope(way) * long);
    let rise = high.z - low.z;
    rise.is_finite().then(|| {
        let (mut a, mut b) = (0.0, 1.0);
        for _ in 0..24 {
            let t: f64 = f64::midpoint(a, b);
            let bent = t * (1.0 - t) * ((1.0 - t) * (from - rise) - t * (to - rise));
            if low.z + t * rise + bent < aim { a = t } else { b = t }
        }
        f64::midpoint(a, b)
    })
}

/// For the edges of the grid that cross a wall, the places right on either
/// side of it.
type Brackets = BTreeMap<usize, (Place, Place)>;

/// A place of a pass.
#[derive(Clone, Copy)]
struct Crossing {
    at: Point,
    counts: bool,
    /// The way the surface faces there, seen from above.
    out: Point,
}

/// Where a pass runs beside the middle of a stretch.
enum Beside {
    /// The stretch lies on it.
    Straight(Crossing),
    Bent(Crossing),
}

struct Level<'a> {
    surface: &'a Surface<'a>,
    grid: &'a Grid,
    z: f64,
}

/// The passes at each of `heights`, which fall, where `active` says one of
/// a cell's corners is to be gone over.
pub fn passes_at(
    surface: &Surface,
    grid: &Grid,
    heights: &[f64],
    active: impl Fn(usize) -> bool,
) -> Result<Vec<Vec<Vec<P3>>>, Refused> {
    // The cells each height passes through.
    let mut cells: Vec<(usize, usize)> = Vec::new();
    for j in 0..grid.up - 1 {
        for i in 0..grid.across - 1 {
            let corners = corners(grid, j * grid.across + i);
            if !corners.iter().any(|&n| active(n)) || !corners.iter().all(|&n| grid.looked_at(n)) {
                continue;
            }
            let low = corners.iter().map(|&n| grid.z(n)).fold(f64::INFINITY, f64::min);
            let high = corners.iter().map(|&n| grid.z(n)).fold(f64::NEG_INFINITY, f64::max);
            let (first, last) = (heights.partition_point(|&z| z > high), heights.partition_point(|&z| z > low));
            if cells.len() + last - first > 2 * MOST_PLACES {
                let places = heights.len() as f64 * cells.len() as f64 / first.max(1) as f64;
                return Err(Refused::TooMany { places: places.max(2.0 * MOST_PLACES as f64), most: MOST_PLACES });
            }
            cells.extend((first..last).map(|level| (level, corners[0])));
        }
    }
    cells.sort_unstable();
    let mut out = vec![Vec::new(); heights.len()];
    let mut brackets = Brackets::new();
    for of_level in cells.chunk_by(|a, b| a.0 == b.0) {
        let level = Level { surface, grid, z: heights[of_level[0].0] };
        out[of_level[0].0] = level.passes(of_level.iter().map(|&(_, cell)| cell), &mut brackets);
    }
    Ok(out)
}

/// The corners of the cell at a place, round it.
fn corners(grid: &Grid, cell: usize) -> [usize; 4] {
    [cell, cell + 1, cell + grid.across + 1, cell + grid.across]
}

impl Level<'_> {
    fn passes(&self, cells: impl Iterator<Item = usize>, brackets: &mut Brackets) -> Vec<Vec<P3>> {
        // Each edge of the grid by its lower place and its way, and where
        // the pass goes on to from it, the higher side on its right.
        let mut on_to: BTreeMap<usize, usize> = BTreeMap::new();
        let mut from: BTreeMap<usize, usize> = BTreeMap::new();
        for cell in cells {
            let nodes = corners(self.grid, cell);
            let edges = [2 * cell, 2 * (cell + 1) + 1, 2 * nodes[3], 2 * cell + 1];
            let high = nodes.map(|n| self.grid.z(n) >= self.z);
            let mut enters = Vec::new();
            let mut leaves = Vec::new();
            for k in 0..4 {
                match (high[k], high[(k + 1) % 4]) {
                    (false, true) => enters.push((k, edges[k])),
                    (true, false) => leaves.push((k, edges[k])),
                    _ => {}
                }
            }
            for &(k, enter) in &enters {
                let after = |&&(l, _): &&(usize, usize)| (l + 4 - k) % 4;
                let leave = if enters.len() == 1 || !self.middle_is_high(cell) {
                    leaves.iter().min_by_key(after)
                } else {
                    leaves.iter().max_by_key(after)
                };
                if let Some(&(_, leave)) = leave {
                    on_to.insert(enter, leave);
                    from.insert(leave, enter);
                }
            }
        }
        let crossings: BTreeMap<usize, Crossing> =
            on_to.keys().chain(from.keys()).map(|&edge| (edge, self.crossing(edge, brackets))).collect();
        let mut passes = Vec::new();
        let mut done = std::collections::BTreeSet::new();
        // Those with ends first, and then the closed ones.
        let starts = on_to.keys().filter(|edge| !from.contains_key(edge)).chain(on_to.keys());
        for &start in starts {
            if !done.insert(start) {
                continue;
            }
            let mut line = vec![crossings[&start]];
            let mut edge = start;
            while let Some(&next) = on_to.get(&edge) {
                line.push(crossings[&next]);
                if !done.insert(next) {
                    break;
                }
                edge = next;
            }
            self.followed(&line, &mut passes);
        }
        if self.grid.along == Along::Y {
            // Seen with X and Y changed about, right is left.
            passes.iter_mut().for_each(|pass| pass.reverse());
        }
        passes
    }

    fn turned(&self, node: usize) -> Point {
        self.grid.along.turned(self.grid.place(node))
    }

    fn middle_is_high(&self, cell: usize) -> bool {
        let (a, b) = (self.turned(cell), self.turned(cell + self.grid.across + 1));
        self.surface.height(between(a, b, 0.5)) >= self.z
    }

    fn crossing(&self, edge: usize, brackets: &mut Brackets) -> Crossing {
        // On a wall the levels above and below cross at the same place.
        if let Some(&(low, high)) = brackets.get(&edge).filter(|(low, high)| low.z < self.z && high.z >= self.z) {
            return self.held(low, high);
        }
        let (node, other) = (edge / 2, edge / 2 + if edge % 2 == 0 { 1 } else { self.grid.across });
        let (low, high) = if self.grid.z(node) < self.z { (node, other) } else { (other, node) };
        let (low, high) = self.closed_in(self.grid.looked(low), self.grid.looked(high));
        if self.z - low.z >= WALL {
            brackets.insert(edge, (low, high));
        }
        self.held(low, high)
    }

    /// The ball at rest over a place, far below everything where there is
    /// nothing.
    fn look(&self, at: Point) -> Place {
        self.surface.look(at).unwrap_or(Place { at, z: f64::NEG_INFINITY, normal: [0.0, 0.0, 1.0], counts: false })
    }

    /// The place between a lower one and a higher one where the surface
    /// comes up to the pass, on its lower side.
    fn found(&self, low: Place, high: Place) -> Crossing {
        let (low, high) = self.closed_in(low, high);
        self.held(low, high)
    }

    /// The two brought together until the lower one is on the pass, or
    /// nothing is left between them.
    fn closed_in(&self, mut low: Place, mut high: Place) -> (Place, Place) {
        let aim = self.z - CLOSE / 2.0;
        let mut guess = rising(&low, &high, aim);
        for _ in 0..80 {
            let long = distance(low.at, high.at);
            if self.z - low.z <= CLOSE || long < NARROWEST {
                break;
            }
            let t = guess.filter(|t| *t > 0.0 && *t < 1.0).unwrap_or(0.5);
            let place = self.look(between(low.at, high.at, t));
            let way = [(high.at[0] - low.at[0]) / long, (high.at[1] - low.at[1]) / long];
            // On from there by the slope it has.
            let on = place.z.is_finite().then(|| t * long + (aim - place.z) / place.slope(way));
            if place.z <= self.z {
                low = place;
                guess = on.map(|on| (on - t * long) / (long - t * long));
            } else {
                high = place;
                guess = on.map(|on| on / (t * long));
            }
            // A guess that did not halve what is left is not followed by
            // another.
            if distance(low.at, high.at) > long / 2.0 {
                guess = None;
            }
        }
        (low, high)
    }

    /// The crossing at `low`, right beside `high` on the other side of it.
    fn held(&self, low: Place, high: Place) -> Crossing {
        // Beside a wall what holds the ball is the wall, and the place just
        // over its top says whether it is asked for.
        let wall = self.z - low.z >= WALL;
        let held = if wall { high } else { low };
        Crossing {
            at: low.at,
            counts: held.counts
                && self.surface.may_be(low.at, self.z)
                && (!wall || self.surface.asked.everything.is_some() && self.surface.beside([low.at[0], low.at[1], self.z])),
            out: [held.normal[0], held.normal[1]],
        }
    }

    /// Puts the points between those on the grid's edges, and ends a pass
    /// where what is to be gone over ends.
    fn followed(&self, line: &[Crossing], passes: &mut Vec<Vec<P3>>) {
        let mut pass: Vec<P3> = Vec::new();
        for pair in line.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            match (a.counts, b.counts) {
                (true, true) => {
                    if pass.is_empty() {
                        pass.push(self.point(a));
                    }
                    self.bent(a, b, 9, &mut pass, passes);
                }
                (true, false) => {
                    if pass.is_empty() {
                        pass.push(self.point(a));
                    }
                    let end = self.last(a, b, false);
                    self.bent(a, end, 9, &mut pass, passes);
                    passes.push(std::mem::take(&mut pass));
                }
                (false, true) => {
                    let start = self.last(b, a, true);
                    pass = vec![self.point(start)];
                    self.bent(start, b, 9, &mut pass, passes);
                }
                (false, false) => {}
            }
        }
        if !pass.is_empty() {
            passes.push(pass);
        }
    }

    fn point(&self, crossing: Crossing) -> P3 {
        [crossing.at[0], crossing.at[1], self.z]
    }

    /// Where the pass is beside the middle of a stretch, or `None` where it
    /// is not near.
    fn beside_middle(&self, a: Point, b: Point, close: f64) -> Option<Beside> {
        let long = distance(a, b);
        let middle = between(a, b, 0.5);
        // Down is to the left of the way along and across the passes.
        let side = if self.grid.along == Along::X { 1.0 } else { -1.0 };
        let left = [-(b[1] - a[1]) / long * side, (b[0] - a[0]) / long * side];
        let off = |d: f64| [middle[0] + d * left[0], middle[1] + d * left[1]];
        let start = self.look(middle);
        let above = start.z > self.z;
        // How far off it is by the slope it has there.
        let guess = ((start.z - self.z) / -start.slope(left)).abs();
        if guess <= 0.8 * close {
            let counts = start.counts && self.surface.may_be(start.at, self.z);
            let at = off(if above { close } else { 0.0 });
            return Some(Beside::Straight(Crossing { at, counts, out: [start.normal[0], start.normal[1]] }));
        }
        let mut last = start;
        let mut by = if guess < self.grid.cell { 1.2 * guess + close } else { close };
        while by < 2.0 * self.grid.cell {
            let next = self.look(off(if above { by } else { -by }));
            if (next.z > self.z) != above {
                let (low, high) = if above { (next, last) } else { (last, next) };
                return Some(Beside::Bent(self.found(low, high)));
            }
            last = next;
            by *= 3.0;
        }
        None
    }

    /// Adds the points from `a`, which the pass has, to `b`.
    fn bent(&self, a: Crossing, b: Crossing, deep: u32, pass: &mut Vec<P3>, passes: &mut Vec<Vec<P3>>) {
        let long = distance(a.at, b.at);
        let close = 0.55 * slack(self.surface);
        // A curve that turns evenly lies this far off the stretch at most.
        let bend = [a.out, b.out].map(|out| {
            let along = out[0] * (b.at[0] - a.at[0]) + out[1] * (b.at[1] - a.at[1]);
            along.abs() / length(out[0], out[1])
        });
        let straight = bend[0].max(bend[1]) / 4.0 <= close;
        if deep > 0 && long > 1e-3 && !straight {
            match self.beside_middle(a.at, b.at, close) {
                Some(Beside::Bent(m)) if m.counts => {
                    self.bent(a, m, deep - 1, pass, passes);
                    self.bent(m, b, deep - 1, pass, passes);
                    return;
                }
                Some(Beside::Straight(_)) => {}
                _ => {
                    passes.push(std::mem::take(pass));
                    pass.push(self.point(b));
                    return;
                }
            }
        }
        pass.push(self.point(b));
    }

    /// The last place of a pass that counts, from one that does to one that
    /// does not: on along the pass, or `back`.
    fn last(&self, inside: Crossing, outside: Crossing, back: bool) -> Crossing {
        let (mut good, mut bad) = (inside, outside);
        for _ in 0..14 {
            if distance(good.at, bad.at) < 1e-4 {
                break;
            }
            let (a, b) = if back { (bad.at, good.at) } else { (good.at, bad.at) };
            let middle = match self.beside_middle(a, b, 1e-5) {
                Some(Beside::Bent(place) | Beside::Straight(place)) => place,
                None => break,
            };
            if middle.counts {
                if distance(middle.at, good.at) < 1e-5 {
                    break;
                }
                good = middle;
            } else {
                bad = middle;
            }
        }
        good
    }
}
