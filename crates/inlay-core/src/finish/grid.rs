//! The part looked at in places a fraction of a pass apart: which of them
//! are to be gone over, which stand steep, and the regions they make.
//!
//! A grid runs along the passes (`u`) and across them (`v`). It settles
//! where passes are laid and how close, never how low one goes: every point
//! of a pass is asked of the kernel by itself.

use crate::finish::passes::{Along, Refused, MOST_PLACES};
use crate::finish::path::{between, size, HALVINGS};
use crate::finish::surface::{Place, Surface};
use crate::geom::Point;
use crate::model::Triangle;
use crate::toolpath::P3;

/// A surface that rises by more than this many times its way between two
/// places next to one another is a wall between them.
const WALL: f64 = 4.0;

/// Steeper than 45 degrees by more than the rounding of a face drawn at just
/// that, so that such a face is all of one kind.
const STEEP_FROM: f64 = 45.05;

/// A piece of fewer places than this joins what lies round it, where it is
/// not further from 45 degrees than the slopes between these two, degrees.
const TINY: usize = 64;
const TINY_FROM: f64 = 35.0;
const TINY_TO: f64 = 55.0;

/// Two places next to one another whose surfaces face ways this far apart,
/// in degrees, may have an inner corner between them.
const CORNER: f64 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// Not looked at: nothing asked for is within the ball's reach.
    Far,
    /// Looked at, and not to be gone over.
    Not,
    Gentle,
    Steep,
    /// Not to be gone over, and beside a slope that is, too narrow seen from
    /// above for a place of its own.
    Beside,
}

#[derive(Clone, Copy)]
struct Node {
    z: f64,
    normal: [f32; 3],
    class: Class,
}

/// A place of the part that passes are to go over, with the ball's place
/// that touches it.
#[derive(Debug, Clone, Copy)]
pub struct Sample {
    pub at: Point,
    pub z: f64,
    pub normal: P3,
    /// The place of the grid it lies by.
    pub node: usize,
}

/// What is gone over with passes of one kind.
#[derive(Debug, Default)]
pub struct Region {
    pub steep: bool,
    /// Its places, in rising order.
    pub core: Vec<usize>,
    /// Places that are not to be gone over, beside a slope of it that falls
    /// between places.
    pub beside: Vec<usize>,
    /// Those of the regions beside it that its passes run on into.
    pub over: Vec<usize>,
    /// What lies between the places: its edges and the inner corners in it.
    pub between: Vec<Sample>,
    /// The heights between which walls stand up inside it.
    pub walls: Vec<(f64, f64)>,
}

impl Region {
    /// From where to where passes lie, a number for each of its own places
    /// and of those it runs on into given: as far as its own do, and no more
    /// than a `step` on, where the next region's have begun.
    pub fn span(&self, own: impl Iterator<Item = f64>, over: impl Iterator<Item = f64>, step: f64) -> Option<(f64, f64)> {
        let ends = |of: (f64, f64), v: f64| (of.0.min(v), of.1.max(v));
        let none = (f64::INFINITY, f64::NEG_INFINITY);
        let (low, high) = own.fold(none, ends);
        let (under, above) = over.fold(none, ends);
        (low <= high).then(|| (low.min(under.max(low - step)), high.max(above.min(high + step))))
    }
}

pub struct Grid {
    pub along: Along,
    low: Point,
    /// How far apart the places are.
    pub cell: f64,
    pub across: usize,
    pub up: usize,
    nodes: Vec<Node>,
    /// The steep slopes that fall between two places, with a place on each.
    narrow: Vec<(usize, usize, Place)>,
}

impl Along {
    /// From along and across the passes to X and Y, and back.
    pub fn turned(self, p: Point) -> Point {
        match self {
            Along::X => p,
            Along::Y => [p[1], p[0]],
        }
    }
}

impl Grid {
    /// `None` where nothing is asked for.
    pub fn new(surface: &Surface, cell: f64, reach: f64) -> Result<Option<Self>, Refused> {
        let along = surface.asked.along;
        let boxes = boxes(surface, reach);
        let Some(low) = boxes.iter().map(|b| b.0).reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1])]) else {
            return Ok(None);
        };
        let high = boxes.iter().map(|b| b.1).fold(low, |a, b| [a[0].max(b[0]), a[1].max(b[1])]);
        let extent = [0, 1].map(|i| ((high[i] - low[i]) / cell).ceil() + 2.0);
        // The grid itself is small beside what is kept of a place.
        if !(extent[0] * extent[1] <= 12.0 * MOST_PLACES as f64) {
            return Err(Refused::TooMany { places: extent[0] * extent[1], most: MOST_PLACES });
        }
        let (across, up) = (extent[0] as usize, extent[1] as usize);
        // How many boxes lie over each place, by where they start and end.
        let mut over = vec![0_i32; (across + 1) * (up + 1)];
        for (a, b) in &boxes {
            let [i0, j0] = [0, 1].map(|k| ((a[k] - low[k]) / cell).floor() as usize);
            let [i1, j1] = [0, 1].map(|k| (((b[k] - low[k]) / cell).ceil() as usize + 1).min([across, up][k]));
            for (i, j, by) in [(i0, j0, 1), (i1, j0, -1), (i0, j1, -1), (i1, j1, 1)] {
                over[j * (across + 1) + i] += by;
            }
        }
        for j in 0..=up {
            for i in 1..=across {
                over[j * (across + 1) + i] += over[j * (across + 1) + i - 1];
            }
        }
        for at in across + 1..over.len() {
            over[at] += over[at - across - 1];
        }
        let near = |i: usize, j: usize| over[j * (across + 1) + i] > 0;
        let count = (0..up).map(|j| (0..across).filter(|&i| near(i, j)).count()).sum::<usize>();
        if count > MOST_PLACES {
            return Err(Refused::TooMany { places: count as f64, most: MOST_PLACES });
        }
        let mut grid = Self { along, low, cell, across, up, nodes: Vec::with_capacity(across * up), narrow: Vec::new() };
        for at in 0..across * up {
            let mut node = Node { z: f64::NEG_INFINITY, normal: [0.0; 3], class: Class::Far };
            if near(at % across, at / across) {
                node.class = Class::Not;
                if let Some(place) = surface.look(along.turned(grid.place(at))) {
                    node.z = place.z;
                    node.normal = place.normal.map(|v| v as f32);
                    if place.counts {
                        node.class = kind(place.normal);
                    }
                }
            }
            grid.nodes.push(node);
        }
        grid.narrow = grid.find_narrow(surface);
        for (low, _, _) in &grid.narrow {
            grid.nodes[*low].class = Class::Beside;
        }
        Ok(Some(grid))
    }

    /// Where the surface rises steeply between two places that are not to be
    /// gone over, looks for a slope there that is.
    fn find_narrow(&self, surface: &Surface) -> Vec<(usize, usize, Place)> {
        let mut narrow = Vec::new();
        for (a, b) in self.pairs() {
            let rise = (self.z(a) - self.z(b)).abs();
            if self.counts(a) || self.counts(b) || rise.is_nan() || rise <= self.cell {
                continue;
            }
            let (low, high) = if self.z(a) < self.z(b) { (a, b) } else { (b, a) };
            let (mut from, mut to) = ((self.looked(low).at, self.z(low)), (self.looked(high).at, self.z(high)));
            for _ in 0..HALVINGS {
                if crate::geom::distance(from.0, to.0) <= 1e-5 {
                    break;
                }
                let middle = between(from.0, to.0, 0.5);
                let Some(place) = surface.look(middle) else {
                    from = (middle, f64::NEG_INFINITY);
                    continue;
                };
                if place.counts {
                    narrow.push((low, high, place));
                    break;
                }
                // On in the half that rises the most, where there is
                // anything under the ball at all.
                if place.z - from.1 > to.1 - place.z && from.1.is_finite() {
                    to = (place.at, place.z);
                } else if from.1.is_finite() || to.1 - place.z > self.cell {
                    from = (place.at, place.z);
                } else {
                    to = (place.at, place.z);
                }
            }
        }
        narrow
    }

    /// The places next to one another that were looked at.
    fn pairs(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        (0..self.nodes.len()).filter(|&n| self.looked_at(n)).flat_map(|node| {
            let right = (node % self.across + 1 < self.across).then_some(node + 1);
            let above = (node / self.across + 1 < self.up).then_some(node + self.across);
            [right, above].into_iter().flatten().filter(|&o| self.looked_at(o)).map(move |other| (node, other))
        })
    }

    /// Where a place of the grid is, along and across the passes.
    pub fn place(&self, node: usize) -> Point {
        self.at((node % self.across) as f64, (node / self.across) as f64)
    }

    pub fn at(&self, i: f64, j: f64) -> Point {
        [self.low[0] + i * self.cell, self.low[1] + j * self.cell]
    }

    /// The row a line at `v` runs in or above.
    pub fn row(&self, v: f64) -> usize {
        (((v - self.low[1]) / self.cell).floor().max(0.0) as usize).min(self.up - 2)
    }

    pub fn z(&self, node: usize) -> f64 {
        self.nodes[node].z
    }

    pub fn looked_at(&self, node: usize) -> bool {
        self.nodes[node].class != Class::Far
    }

    /// The way the surface faces, in X and Y.
    pub fn normal(&self, node: usize) -> P3 {
        self.nodes[node].normal.map(f64::from)
    }

    /// The places no more than `by` from any of those given, along or across.
    pub fn round(&self, places: &[usize], by: usize) -> Vec<usize> {
        let mut round = Vec::new();
        for &node in places {
            let (i, j) = (node % self.across, node / self.across);
            for j in j.saturating_sub(by)..=(j + by).min(self.up - 1) {
                round.extend((i.saturating_sub(by)..=(i + by).min(self.across - 1)).map(|i| j * self.across + i));
            }
        }
        round
    }

    fn counts(&self, node: usize) -> bool {
        matches!(self.nodes[node].class, Class::Gentle | Class::Steep)
    }

    fn beside(&self, node: usize) -> impl Iterator<Item = usize> {
        let (i, j) = (node % self.across, node / self.across);
        [
            (i > 0).then(|| node - 1),
            (i + 1 < self.across).then_some(node + 1),
            (j > 0).then(|| node - self.across),
            (j + 1 < self.up).then_some(node + self.across),
        ]
        .into_iter()
        .flatten()
    }

    fn wall_between(&self, a: usize, b: usize) -> bool {
        (self.nodes[a].z - self.nodes[b].z).abs() > WALL * self.cell
    }

    /// How much more a hollow at a place leaves between two passes than a
    /// plane does, and never less than 1. It is told over a stretch as long
    /// as a pass is wide by how far the ball's touch moves for what its
    /// middle moves. Where that is all at one crease, as between two facets,
    /// a pass that lies right beside the crease leaves its other side to one
    /// further off, and the most that comes of it is said. Asked across the
    /// passes alone or both ways.
    pub fn hollow(&self, node: usize, radius: f64, both: bool) -> f64 {
        let over = |step: usize| -> f64 {
            let Some((a, b)) = node.checked_sub(step).zip(Some(node + step).filter(|&n| n < self.nodes.len())) else { return 1.0 };
            if !self.counts(a) || !self.counts(b) {
                return 1.0;
            }
            let more = |a: usize, b: usize| {
                let (one, two) = (self.looked(a), self.looked(b));
                let moved = [two.at[0] - one.at[0], two.at[1] - one.at[1], two.z - one.z];
                let touch = [0, 1, 2].map(|i| moved[i] - radius * (two.normal[i] - one.normal[i]));
                (size(touch) / size(moved) - 1.0).max(0.0)
            };
            let (whole, least) = (more(a, b), more(a, node).min(more(node, b)));
            if least < whole / 2.0 { ((1.0 + 2.0 * whole) / (1.0 + whole)).powi(2) } else { 1.0 + whole }
        };
        let across = over(self.across);
        if both { across.max(over(1)) } else { across }
    }

    /// What was found at a place, with X and Y as the part has them.
    pub fn looked(&self, node: usize) -> Place {
        let at = self.along.turned(self.place(node));
        Place { at, z: self.z(node), normal: self.normal(node), counts: self.counts(node) }
    }

    pub fn sample(&self, node: usize) -> Sample {
        let Place { at, z, normal, .. } = self.looked(node);
        Sample { at, z, normal, node }
    }

    /// The pieces of one kind, in the order of their first places.
    fn pieces(&self, class: Class) -> Vec<Vec<usize>> {
        let mut seen = vec![false; self.nodes.len()];
        let mut pieces = Vec::new();
        let of_kind = |n: usize| self.nodes[n].class == class || class == Class::Steep && self.nodes[n].class == Class::Beside;
        for start in 0..self.nodes.len() {
            if seen[start] || !of_kind(start) {
                continue;
            }
            seen[start] = true;
            let mut piece = vec![start];
            let mut next = 0;
            while next < piece.len() {
                let node = piece[next];
                next += 1;
                for other in self.beside(node) {
                    let joined = class == Class::Steep || !self.wall_between(node, other);
                    if !seen[other] && of_kind(other) && joined {
                        seen[other] = true;
                        piece.push(other);
                    }
                }
            }
            piece.sort_unstable();
            pieces.push(piece);
        }
        pieces
    }

    /// Gives the pieces too small to be worth passes of their own to what
    /// lies round them.
    fn joined(&mut self) {
        let (least, most) = (TINY_TO.to_radians().cos(), TINY_FROM.to_radians().cos());
        for (class, other) in [(Class::Steep, Class::Gentle), (Class::Gentle, Class::Steep)] {
            for piece in self.pieces(class) {
                let near = piece.iter().all(|&n| (least..=most).contains(&f64::from(self.nodes[n].normal[2])));
                let has = |n: &usize| self.beside(*n).any(|o| self.nodes[o].class == other && !self.wall_between(*n, o));
                if piece.len() < TINY && near && piece.iter().any(has) {
                    for node in piece {
                        self.nodes[node].class = other;
                    }
                }
            }
        }
    }

    /// The regions, each running on by `over` places into those beside it.
    pub fn regions(&mut self, surface: &Surface, over: usize) -> Vec<Region> {
        self.joined();
        let mut regions: Vec<Region> = Vec::new();
        let mut of = vec![u32::MAX; self.nodes.len()];
        for class in [Class::Steep, Class::Gentle] {
            for core in self.pieces(class) {
                for &node in &core {
                    of[node] = regions.len() as u32;
                }
                let (core, beside) = core.into_iter().partition(|&n| self.counts(n));
                regions.push(Region { steep: class == Class::Steep, core, beside, ..Region::default() });
            }
        }
        let mut seen = vec![u32::MAX; self.nodes.len()];
        for (index, region) in regions.iter_mut().enumerate() {
            let mut edge = region.core.clone();
            for _ in 0..over {
                let mut further = Vec::new();
                for &node in &edge {
                    for other in self.beside(node) {
                        let new = of[other] != index as u32 && seen[other] != index as u32;
                        if new && self.counts(other) && !self.wall_between(node, other) {
                            seen[other] = index as u32;
                            further.push(other);
                        }
                    }
                }
                region.over.extend(&further);
                edge = further;
            }
            region.over.sort_unstable();
        }
        for (a, b) in self.pairs() {
            if self.counts(a) || self.counts(b) {
                self.look_between(surface, (a, self.looked(a)), (b, self.looked(b)), &of, &mut regions);
            }
        }
        for &(low, high, place) in &self.narrow {
            for node in [low, high] {
                self.look_between(surface, (low, place), (node, self.looked(node)), &of, &mut regions);
            }
        }
        regions
    }

    /// Finds the edge or the inner corner between two places next to one
    /// another, and what the ball touches on either side of it.
    fn look_between(&self, surface: &Surface, a: (usize, Place), b: (usize, Place), of: &[u32], regions: &mut [Region]) {
        let ((a, begin), (b, end)) = (a, b);
        let (one, two) = (begin.counts, end.counts);
        let (pa, pb) = (begin.at, end.at);
        let (na, nb) = (begin.normal, end.normal);
        let apart = [nb[0] - na[0], nb[1] - na[1], nb[2] - na[2]];
        let closing = apart[0] * (pb[0] - pa[0]) + apart[1] * (pb[1] - pa[1]) < 0.0;
        let corner = one && two && closing && size(apart) > CORNER.to_radians();
        if one && two && !corner {
            return;
        }
        // `near` stays on the side of `a`, `far` on that of `b`.
        let (mut near, mut far) = (surface.look(pa), surface.look(pb));
        let (mut from, mut to) = (pa, pb);
        for _ in 0..HALVINGS {
            if crate::geom::distance(from, to) <= 1e-5 {
                break;
            }
            let middle = between(from, to, 0.5);
            let place = surface.look(middle);
            let counts = place.is_some_and(|p| p.counts);
            let with_a = if one && two {
                let turned = |n: P3| place.map_or(0.0, |p| p.normal[0] * n[0] + p.normal[1] * n[1] + p.normal[2] * n[2]);
                counts && turned(na) >= turned(nb)
            } else {
                counts == one
            };
            if with_a {
                (from, near) = (middle, place);
            } else {
                (to, far) = (middle, place);
            }
        }
        for (place, side, other) in [(near, a, b), (far, b, a)] {
            let Some(place) = place.filter(|p| p.counts) else { continue };
            let side = if of[side] != u32::MAX { side } else { other };
            let region = &mut regions[of[side] as usize];
            region.between.push(Sample { at: place.at, z: place.z, normal: place.normal, node: side });
        }
        // The higher side touches the top of a wall, if there is one.
        let height = |place: Option<Place>| place.map_or(f64::NEG_INFINITY, |p| p.z);
        let (high, low) = if height(near) > height(far) { (near, far) } else { (far, near) };
        if let Some(high) = high.filter(|p| p.counts && p.z - height(low) > self.cell) {
            // Nothing beside the wall is lower than a ball that touches it.
            let foot = height(low).max(surface.asked.lowest).max(surface.least - surface.asked.radius);
            for index in [of[a], of[b]] {
                if let Some(region) = regions.get_mut(index as usize).filter(|r| r.steep) {
                    region.walls.push((foot, high.z));
                }
            }
        }
    }
}

fn kind(normal: P3) -> Class {
    if normal[2] < STEEP_FROM.to_radians().cos() { Class::Steep } else { Class::Gentle }
}

/// The boxes, along and across the passes, in which the ball reaches a
/// triangle that is to be gone over.
fn boxes(surface: &Surface, reach: f64) -> Vec<(Point, Point)> {
    let along = surface.asked.along;
    let bound = surface.asked.everything.map(|regions| {
        let points = || regions.iter().flat_map(|r| &r.outer);
        let least = points().fold([f64::INFINITY; 2], |a, b| [a[0].min(b[0]), a[1].min(b[1])]);
        (least, points().fold([f64::NEG_INFINITY; 2], |a, b| [a[0].max(b[0]), a[1].max(b[1])]))
    });
    let of = |t: &Triangle| {
        let mut low = [0, 1].map(|i| t[0][i].min(t[1][i]).min(t[2][i]));
        let mut high = [0, 1].map(|i| t[0][i].max(t[1][i]).max(t[2][i]));
        if let Some((least, most)) = bound {
            low = [0, 1].map(|i| low[i].max(least[i]));
            high = [0, 1].map(|i| high[i].min(most[i]));
        }
        let whole = low[0] <= high[0] && low[1] <= high[1];
        whole.then(|| (along.turned(low.map(|v| v - reach)), along.turned(high.map(|v| v + reach))))
    };
    let wanted = surface.asked.part.iter().zip(&surface.faces).filter(|(_, face)| face.is_some());
    wanted.filter_map(|(t, _)| of(t)).collect()
}
