//! The way of a flat mill's tip along a line over picked faces, the bar held still: how high it
//! is at every place, never under the part.
//!
//! - **A way is straight pieces** between places along the bar to the thousandth, as a file
//!   says them. At an upright wall it has two heights at one place. That a piece is nowhere
//!   under the part is asked of all of it ([`Tip::height_going`]), and it is lifted by what is
//!   missing where that is little, and halved where it is not. Heights are rounded up.
//! - **It goes over the picked faces alone**: where the mill stands higher than they are, over
//!   a boss or a wall beside them, there is no way, and it breaks off. Over a hole in a face,
//!   where nothing or something far under it holds the mill, it goes straight on from edge to
//!   edge and not into the hole.

use super::foot::{feet, Mills, MAY_STAY};
use super::groups::Member;
use super::look::{turned_by, Piece};
use super::reached::{places, OFF, STAYS};
use super::tip::{Stand, Tip};
use super::{Face, Turned};
use crate::geom::length;
use crate::model::Triangle;
use crate::toolpath::P3;

/// The step of a file's numbers, mm.
const GRID: f64 = 0.001;
/// How much higher than the faces under it the mill may stand and still cut them, mm: a place
/// counts as reached with [`STAYS`] left on it.
pub(super) const HIGHER: f64 = STAYS + 0.01;
/// How far from straight up a face may look and still be cut from above, degrees.
pub(super) const UP: f64 = 85.0;
/// How often a line is asked at least, as a share of the mill's radius.
const ASKED: f64 = 1.0 / 8.0;

/// Places of a way, each along the bar and up from the axis. Along the bar they never go
/// back, and two at one place are an upright step.
pub type Way = Vec<[f64; 2]>;

/// A part and the faces picked on it.
pub struct Over<'a> {
    tip: &'a Tip,
    faces: &'a [Face],
}

/// A place of a face that the ways are held against, and how much of it may stay, mm: at the
/// foot of a wall less than elsewhere, for more stays beside such a place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub at: P3,
    pub may: f64,
}

/// The places of a face as [`Over::places`] has them, each with the triangle it is on.
pub(super) fn places_of<'a>(tip: &Tip, face: &'a Face, [narrowest, widest]: [f64; 2], along: [f64; 2]) -> Vec<(&'a Piece, Place)> {
    let mut out: Vec<_> = places(face).into_iter().map(|(piece, at)| (piece, Place { at, may: STAYS })).collect();
    out.extend(feet(tip, face, Mills { narrowest, widest, along }).into_iter().map(|(piece, at)| (piece, Place { at, may: MAY_STAY })));
    out
}

/// A line that was cut: where the mill went.
#[derive(Debug, Clone, PartialEq)]
pub struct Cut {
    pub angle: f64,
    pub across: f64,
    pub radius: f64,
    pub way: Way,
}

/// To the thousandth, and never less: a height already on it stays.
pub(super) fn up(value: f64) -> f64 {
    (value / GRID - 1e-3).ceil() * GRID
}

fn on_the_grid(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

/// Two places closer than this along the bar are one, mm: both are to the thousandth.
const SAME: f64 = 1e-7;

/// How high a way is at `x` along the bar, the higher of the two at a step. None off its ends.
pub fn height_at(way: &[[f64; 2]], x: f64) -> Option<f64> {
    let after = way.partition_point(|p| p[0] < x - SAME);
    let here = way[after..].iter().take_while(|p| p[0] <= x + SAME).map(|p| p[1]).reduce(f64::max);
    if here.is_some() {
        return here;
    }
    let (a, b) = (way.get(after.checked_sub(1)?)?, way.get(after)?);
    Some(a[1] + (b[1] - a[1]) * ((x - a[0]) / (b[0] - a[0])))
}

/// How low a way is at `x` along the bar, the lower of the two at a step: the mill stood there.
/// None off its ends.
pub(super) fn lowest_at(way: &[[f64; 2]], x: f64) -> Option<f64> {
    let after = way.partition_point(|p| p[0] < x - SAME);
    let here = way[after..].iter().take_while(|p| p[0] <= x + SAME).map(|p| p[1]).reduce(f64::min);
    here.or_else(|| height_at(way, x))
}

/// One line as it is asked.
struct Asked<'a> {
    over: &'a Over<'a>,
    /// What of the faces looks up.
    faces: Tip,
    angle: f64,
    across: f64,
    radius: f64,
    /// How far a way may be over the part for want of being straight.
    close: f64,
}

impl<'a> Over<'a> {
    pub fn new(tip: &'a Tip, faces: &'a [Face]) -> Over<'a> {
        Over { tip, faces }
    }

    /// Places all over the faces, for [`Cut::leaves`], and closer together at the foot of what
    /// stands beside them: of mills from the narrowest of `radii` to the widest, whose middles
    /// may be anywhere in `along` the bar.
    pub fn places(&self, radii: [f64; 2], along: [f64; 2]) -> Vec<Place> {
        self.faces.iter().flat_map(|face| places_of(self.tip, face, radii, along)).map(|(_, place)| place).collect()
    }

    /// The same of some of the faces.
    pub fn places_of(&self, members: &[Member], radii: [f64; 2], along: [f64; 2]) -> Vec<Place> {
        members.iter().flat_map(|member| places_of(self.tip, &self.faces[member.face], radii, along)).map(|(_, place)| place).collect()
    }

    /// The ways of a mill of `radius` with its middle `across` the bar, turned to `angle`,
    /// anywhere in `within` along it: one for each stretch in which it comes down to the
    /// faces, no higher over the part than `close` more than it has to be, but for the
    /// rounding of its numbers. `angle` and `across` are to be as the file says them.
    pub fn ways(&self, angle: f64, across: f64, radius: f64, within: [f64; 2], close: f64) -> Vec<Way> {
        // A face that goes round the bar is under a hole through the part as well.
        let looks_up = |piece: &&Piece| piece.angle.is_some_and(|up| turned_by(up - angle).abs() < UP);
        let up: Vec<Triangle> = self.faces.iter().flat_map(|face| &face.pieces).filter(looks_up).map(|piece| piece.triangle).collect();
        let asked = Asked { over: self, faces: Tip::new(&up), angle, across, radius, close };
        asked.stretches([(within[0] / GRID - 1e-6).ceil() * GRID, (within[1] / GRID + 1e-6).floor() * GRID].map(on_the_grid)).iter().map(|stretch| asked.way(stretch)).collect()
    }
}

/// What a mill meets where it stands.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Meets {
    /// The faces, or what is hardly higher.
    Faces,
    /// What is higher than they are.
    Higher,
    /// None of the faces.
    None,
}

impl Asked<'_> {
    /// How low the tip may come.
    fn low(&self, x: f64) -> Option<f64> {
        self.over.tip.height(self.angle, Stand::at(x, self.across, self.radius))
    }

    fn meets(&self, x: f64) -> Meets {
        let faces = |radius: f64| self.faces.height(self.angle, Stand::at(x, self.across, radius));
        let (Some(low), Some(under)) = (self.low(x), faces(self.radius)) else { return Meets::None };
        // Off a wall by a little it may stand higher than all that is right under it.
        if low <= under + HIGHER || faces(self.radius + HIGHER).is_some_and(|beside| low <= beside + HIGHER) { Meets::Faces } else { Meets::Higher }
    }

    /// The places a line is asked at first: evenly, and where the mill stands just off or just
    /// on a corner of a face, between which a narrow way down may be.
    fn first(&self, [from, to]: [f64; 2]) -> Vec<f64> {
        let turned = Turned::to(self.angle);
        let count = ((to - from) / (self.radius * ASKED)).ceil().clamp(1.0, 1e5);
        let mut out: Vec<f64> = (0..=count as usize).map(|i| from + (to - from) * i as f64 / count).collect();
        for p in self.over.faces.iter().flat_map(Face::triangles).flatten() {
            let p = turned.of(p);
            let aside = (p[1] - self.across).abs();
            if aside > self.radius + OFF {
                continue;
            }
            let half = (self.radius * self.radius - aside * aside).max(0.0).sqrt();
            out.extend([0.0, half + OFF, -half - OFF, self.radius + OFF, -self.radius - OFF].map(|by| p[0] + by));
        }
        out.retain(|x| (from..=to).contains(x));
        for x in &mut out {
            *x = on_the_grid(*x);
        }
        out.sort_by(f64::total_cmp);
        out.dedup();
        out
    }

    /// The stretches in which the mill comes down to the faces, each by the places it was
    /// asked at, with whether it met them there.
    fn stretches(&self, [from, to]: [f64; 2]) -> Vec<Vec<(f64, bool)>> {
        if !(from <= to) {
            return Vec::new();
        }
        let mut out: Vec<Vec<(f64, bool)>> = vec![Vec::new()];
        let mut before: Option<(f64, Meets)> = None;
        for x in self.first([from, to]) {
            let meets = self.meets(x);
            // Where it changes on the way here.
            if let Some((was, met)) = before.filter(|(_, met)| *met != meets) {
                let [mut low, mut high] = [was, x].map(|x| (x / GRID).round() as i64);
                while high - low > 1 {
                    let middle = (low + high) / 2;
                    if self.meets(on_the_grid(middle as f64 * GRID)) == met { low = middle } else { high = middle }
                }
                for (at, met) in [(low, met), (high, meets)] {
                    self.take(&mut out, on_the_grid(at as f64 * GRID), met);
                }
            }
            self.take(&mut out, x, meets);
            before = Some((x, meets));
        }
        for stretch in &mut out {
            // Not on past the faces.
            while stretch.last().is_some_and(|(_, met)| !met) {
                stretch.pop();
            }
        }
        out.retain(|stretch| !stretch.is_empty());
        out
    }

    fn take(&self, out: &mut Vec<Vec<(f64, bool)>>, x: f64, meets: Meets) {
        let Some(last) = out.last_mut() else { return };
        match meets {
            Meets::Higher => {
                if !last.is_empty() {
                    out.push(Vec::new());
                }
            }
            _ if last.is_empty() && meets == Meets::None => {}
            _ if last.last().is_some_and(|(at, _)| *at >= x) => {}
            _ => last.push((x, meets == Meets::Faces)),
        }
    }

    /// The way over a stretch.
    fn way(&self, stretch: &[(f64, bool)]) -> Way {
        let mut out: Way = Vec::new();
        let mut i = 0;
        while i + 1 < stretch.len() {
            // On to the next place where it meets the faces, over a hole all at once.
            let next = (i + 1..stretch.len()).find(|&k| stretch[k].1).unwrap_or(stretch.len() - 1);
            let (a, b) = (stretch[i].0, stretch[next].0);
            let ends = [a, b].map(|x| self.low(x).unwrap_or(f64::NEG_INFINITY));
            let edge = (next > i + 1).then_some([[a, ends[0]], [b, ends[1]]]);
            if ends.iter().all(|z| z.is_finite()) {
                self.piece([a, b], ends, edge, &mut out);
            }
            i = next;
        }
        if out.is_empty() {
            out.extend(stretch.first().and_then(|(x, _)| Some([*x, self.low(*x)?])));
        }
        self.straightened(out)
    }

    /// The least height asked of a way at `x`: the part's, and over a hole no lower than
    /// straight from `edge` to `edge`.
    fn target(&self, x: f64, edge: Option<[[f64; 2]; 2]>) -> f64 {
        let across = edge.map_or(f64::NEG_INFINITY, |[a, b]| a[1] + (b[1] - a[1]) * ((x - a[0]) / (b[0] - a[0])));
        self.low(x).unwrap_or(f64::NEG_INFINITY).max(across)
    }

    /// Straight from one place to the other where that keeps off the part and close to it, or
    /// else in two halves.
    fn piece(&self, [a, b]: [f64; 2], [low, high]: [f64; 2], edge: Option<[[f64; 2]; 2]>, out: &mut Way) {
        let (tip, long) = (self.over.tip, b - a);
        let slope = (high - low) / long;
        let lift = tip.height_going(self.angle, [a, b], self.across, self.radius, slope, low) - low;
        // What the numbers are rounded by is no lift.
        let lift = if lift <= 1e-6 { 0.0 } else { lift };
        let middle = on_the_grid((a + b) / 2.0);
        if long < 1.5 * GRID {
            if lift <= self.close {
                out.extend([[a, low + lift], [b, high + lift]]);
            } else {
                // Up and down upright, with all that is under the mill on the way.
                let all = tip.height(self.angle, Stand::over([a, b], self.across, self.radius)).unwrap_or(low).max(low).max(high);
                out.extend([[a, low], [a, all], [b, all], [b, high]]);
            }
            return;
        }
        let there = self.target(middle, edge);
        if lift <= self.close && low + slope * (middle - a) + lift - there <= self.close {
            out.extend([[a, low + lift], [b, high + lift]]);
            return;
        }
        self.piece([a, middle], [low, there], edge, out);
        self.piece([middle, b], [there, high], edge, out);
    }

    /// The same way with fewer places, nowhere lower and by hardly more than `close` higher.
    fn straightened(&self, all: Way) -> Way {
        let mut joined: Way = Vec::new();
        for p in all {
            match joined.last_mut() {
                Some(last) if last[0] == p[0] && (last[1] - p[1]).abs() <= self.close => last[1] = last[1].max(p[1]),
                _ => joined.push(p),
            }
        }
        let straight = |i: usize, k: usize| {
            let ([x0, z0], [x1, z1]) = (joined[i], joined[k]);
            joined[i + 1..k].iter().all(|[x, z]| {
                let over = z0 + (z1 - z0) * ((x - x0) / (x1 - x0)) - z;
                (-1e-9..=self.close).contains(&over)
            })
        };
        let mut out: Way = Vec::new();
        let mut i = 0;
        while i < joined.len() {
            out.push([joined[i][0], up(joined[i][1])]);
            let mut next = i + 1;
            // A step stays as it is.
            while next + 1 < joined.len() && joined[next][0] > joined[i][0] && joined[next + 1][0] > joined[next][0] && straight(i, next + 1) {
                next += 1;
            }
            i = next;
        }
        out
    }
}

impl Cut {
    /// How much it leaves of a place of a face, by how far that then is from the mill: of a few
    /// places of the mill along the line the best, and of those at which the way bends or goes
    /// up or down a step, just off a wall.
    pub fn leaves(&self, p: P3) -> f64 {
        self.leaves_turned(Turned::to(self.angle).of(p), f64::INFINITY)
    }

    /// Those of `places` that it leaves more of than may stay.
    pub fn left_of(&self, places: &[Place]) -> Vec<Place> {
        let turned = Turned::to(self.angle);
        places.iter().filter(|p| self.leaves_turned(turned.of(p.at), STAYS) > p.may).copied().collect()
    }

    /// The others of them: those it comes to.
    pub fn come_to(&self, places: &[Place]) -> Vec<Place> {
        let turned = Turned::to(self.angle);
        places.iter().filter(|p| self.leaves_turned(turned.of(p.at), STAYS) <= p.may).copied().collect()
    }

    /// Where along the bar the mill has to go for those of `places` it comes to: from the first
    /// to the last, and past them by its radius. None where it comes to none.
    pub fn wanted(&self, places: &[Place]) -> Option<[f64; 2]> {
        let [low, high] = self.come_to(places).iter().map(|p| p.at[0]).fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], x| [low.min(x), high.max(x)]);
        (low <= high).then_some([low - self.radius - OFF, high + self.radius + OFF])
    }

    /// What it leaves of a place it goes by no further than `beside` the mill, the bar turned.
    fn leaves_turned(&self, at: P3, beside: f64) -> f64 {
        let aside = (at[1] - self.across).abs();
        if aside > self.radius + beside {
            return f64::INFINITY;
        }
        let half = (self.radius * self.radius - aside * aside).max(0.0).sqrt();
        let (Some([first, _]), Some([last, _])) = (self.way.first(), self.way.last()) else { return f64::INFINITY };
        let (first, last) = (*first, *last);
        let by = |by: f64| {
            let x = (at[0] + by).clamp(first, last);
            let beside = (length(aside, x - at[0]) - self.radius).max(0.0);
            lowest_at(&self.way, x).map_or(f64::INFINITY, |height| length(beside, (height - at[2]).max(0.0)))
        };
        let least = [0.0, half, -half, half + OFF, -half - OFF, half / 2.0, -half / 2.0].into_iter().map(by).fold(f64::INFINITY, f64::min);
        if least <= OFF {
            return least;
        }
        let near = |x: f64| self.way.partition_point(|p| p[0] < x);
        let bends = &self.way[near(at[0] - 2.0 * self.radius)..near(at[0] + 2.0 * self.radius)];
        bends.iter().map(|p| by(p[0] - at[0])).fold(least, f64::min)
    }
}
