//! What of a picked face no line reaches, however it goes: a hollow narrower than the mill, a
//! face under a shelf, a corner sharper than the mill is round.
//!
//! The face is asked at places all over it, its corners among them. At each the mill is stood
//! in many ways, with the bar at the angles the face is up at, always as low as the part lets it
//! ([`Tip::height`]): what stays there is how far the place then is from the mill, from its
//! underside or from its side. The best of them counts, and is closed in on where it is not
//! good enough. So what is said to be reached is; what is not may be reached by a way that
//! was not found, which refuses a step and cuts nothing.

use std::collections::HashSet;

use super::look::{Face, Piece};
use super::tip::{Stand, Tip};
use super::Turned;
use crate::geom::length;
use crate::model::Triangle;
use crate::toolpath::P3;

/// More than this left on a face with the best line for a mill, and the mill does not come
/// down to it, mm.
pub const STAYS: f64 = 0.05;
/// How far off a wall the mill is stood, mm.
pub(super) const OFF: f64 = 0.002;
/// A way that leaves no more than this is not bettered, mm.
const GOOD: f64 = 0.01;
/// A way that leaves less than another by no more than this is no better, mm: so a mill that
/// stands on the same wall all over is not asked how high that is each time.
const BETTER: f64 = 1e-6;
/// Bettered by less than so much of it a way is bettered in smaller steps: one that goes down a
/// slope by a hair each time would take hundreds.
const LESS: f64 = 0.98;
/// How far apart places on a face are at the least, mm, and about how many of them a large
/// one is asked at.
const APART: f64 = 0.5;
const PLACES: f64 = 3000.0;
/// How many places of a face are asked first, and how many that stay are enough to say so.
const FIRST: usize = 24;
/// How many walls beside a place the mill is stood off, at the most.
const WALLS: usize = 16;
/// How far from the angle a place is up at the bar is turned too, degrees, where its face
/// is up there: in a hollow the mill's rim touches, and not its middle.
const TURNED: [f64; 11] = [1.0, 2.0, 4.0, 7.0, 11.0, 16.0, 22.0, 30.0, 42.0, 56.0, 75.0];
/// How many ways round a place the mill is stood.
const ROUND: usize = 16;

/// A place of a face that stays.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Left {
    /// Along the bar and from its axis, as the bar first lies.
    pub at: P3,
    /// How much stays there with the best line, mm.
    pub by: f64,
}

/// Where on `face` more than [`STAYS`] would stay with the best line of a mill of `radius`, whose
/// middle may be anywhere in `along` the bar: of the places asked the one where the most would.
/// None where it comes to all of the face.
///
/// A few places all over the face are asked first, and no others where it does not come to one
/// of them: to look for a way there is none of takes long, and a mill that does not fit has none
/// to most places.
pub fn most_unreached(tip: &Tip, face: &Face, radius: f64, along: [f64; 2]) -> Option<Left> {
    let search = Search { tip, radius, along };
    let mut places: Vec<(usize, (&Piece, P3))> = places(face).into_iter().enumerate().collect();
    let first = places.len().min(FIRST);
    let few: Vec<usize> = (0..first).map(|i| i * places.len() / first).collect();
    // The few before the others, all in their order.
    places.sort_by_key(|(i, _)| few.binary_search(i).is_err());
    let left = |(piece, at): (&Piece, P3)| Left { at, by: search.stays(face, piece, at) };
    let most_of = |places: &[(usize, (&Piece, P3))]| {
        let left = places.iter().map(|(_, place)| left(*place)).filter(|left| left.by > STAYS);
        left.take(FIRST).reduce(|most, one| if one.by > most.by { one } else { most })
    };
    most_of(&places[..first]).or_else(|| most_of(&places[first..]))
}

/// Whether the mill comes to all of `face`, as [`most_unreached`] has it.
pub fn reaches(tip: &Tip, face: &Face, radius: f64, along: [f64; 2]) -> bool {
    let search = Search { tip, radius, along };
    let places = places(face);
    let first = places.len().min(FIRST);
    let reached = |(piece, at): &(&Piece, P3)| search.stays(face, piece, *at) <= STAYS;
    (0..first).all(|i| reached(&places[i * places.len() / first])) && places.iter().all(reached)
}

/// The places of `face` where more than [`STAYS`] would stay, all of them. All of a face that is
/// up at no angle.
#[cfg(test)]
pub(super) fn unreached(tip: &Tip, face: &Face, radius: f64, along: [f64; 2]) -> Vec<Left> {
    let search = Search { tip, radius, along };
    let left = places(face).into_iter().map(|(piece, at)| Left { at, by: search.best(face, piece, at).map_or(f64::INFINITY, |found| found.by) });
    left.filter(|left| left.by > STAYS).collect()
}

/// A mill over a part.
pub(super) struct Search<'a> {
    pub(super) tip: &'a Tip,
    pub(super) radius: f64,
    /// Where along the bar its middle may be.
    pub(super) along: [f64; 2],
}

/// A way to stand the mill: how much of a place it leaves, the bar's angle within the span of
/// the face, and where its middle is along the bar and across it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Found {
    pub(super) by: f64,
    pub(super) angle: f64,
    pub(super) middle: [f64; 2],
}

impl Search<'_> {
    /// What stays at a place, `p` with the bar turned to `angle`, of a mill with its middle
    /// there: how far the place is from it. For the tests, which hold the quicker one against it.
    #[cfg(test)]
    pub(super) fn leaves(&self, angle: f64, middle: [f64; 2], p: P3) -> f64 {
        if !(self.along[0] <= middle[0] && middle[0] <= self.along[1]) {
            return f64::INFINITY;
        }
        let beside = (length(p[0] - middle[0], p[1] - middle[1]) - self.radius).max(0.0);
        let height = self.tip.height(angle, Stand::at(middle[0], middle[1], self.radius));
        length(beside, height.map_or(0.0, |height| (height - p[2]).max(0.0)))
    }

    /// What stays at a place, `p` with the bar turned to `angle`, of a mill with its middle
    /// there, how far the place is from it: where that is no more than `enough`, and else
    /// anything over that.
    pub(super) fn leaves_up_to(&self, angle: f64, middle: [f64; 2], p: P3, enough: f64) -> f64 {
        if !(self.along[0] <= middle[0] && middle[0] <= self.along[1]) {
            return f64::INFINITY;
        }
        let beside = (length(p[0] - middle[0], p[1] - middle[1]) - self.radius).max(0.0);
        if beside > enough {
            return beside;
        }
        let height = self.tip.height_up_to(angle, Stand::at(middle[0], middle[1], self.radius), p[2] + enough + 1e-9);
        length(beside, height.map_or(0.0, |height| (height - p[2]).max(0.0)))
    }

    /// What stays at a place with the best way found to it, or nothing where one comes to it that
    /// is found at once: just off what stands beside it, with the bar at the angle it is up at.
    fn stays(&self, face: &Face, piece: &Piece, p: P3) -> f64 {
        let (Some(span), Some(up)) = (face.span, piece.angle) else { return self.best(face, piece, p).map_or(f64::INFINITY, |found| found.by) };
        let angle = span.nearest(up).clamp(span.from, span.to());
        let turned = Turned::to(angle);
        let at = turned.of(p);
        let come = |middle: [f64; 2]| self.leaves_up_to(angle, middle, at, STAYS) <= STAYS;
        if come([at[0], at[1]]) || self.off_the_walls(&self.tip.near(p, self.radius + OFF), turned, at).into_iter().any(come) {
            return 0.0;
        }
        self.best(face, piece, p).map_or(f64::INFINITY, |found| found.by)
    }

    /// The best way found to a place `p` of `piece` of `face`. None of a face up at no angle.
    pub(super) fn best(&self, face: &Face, piece: &Piece, p: P3) -> Option<Found> {
        let mut best: Option<Found> = None;
        self.each_way(face, piece, p, f64::INFINITY, &mut |found| {
            if best.is_none_or(|best| found.by < best.by) {
                best = Some(found);
            }
            best.map(|best| best.by).filter(|by| *by > GOOD).map(|by| by - BETTER)
        });
        let (mut found, span) = (best?, face.span?);
        if found.by > STAYS {
            self.close_in(&mut found, p, [span.from, span.to()]);
        }
        Some(found)
    }

    /// The ways found to a place that leave no more than counts as reached, `most` of them at
    /// the most.
    pub(super) fn ways_to(&self, face: &Face, piece: &Piece, p: P3, most: usize) -> Vec<Found> {
        let mut out = Vec::new();
        self.each_way(face, piece, p, STAYS, &mut |found| {
            if found.by <= STAYS {
                out.push(found);
            }
            (out.len() < most).then_some(STAYS)
        });
        if out.is_empty() {
            out.extend(self.best(face, piece, p).filter(|found| found.by <= STAYS));
        }
        out
    }

    /// Hands every way that is tried to `take`, until that says no more is wanted. What a way
    /// leaves is worked out where it is no more than `enough`, which `take` says anew for the
    /// next: of others only that it is more.
    fn each_way(&self, face: &Face, piece: &Piece, p: P3, mut enough: f64, take: &mut dyn FnMut(Found) -> Option<f64>) {
        let Some(span) = face.span else { return };
        let own = span.nearest(piece.angle.unwrap_or(span.from + span.turns / 2.0)).clamp(span.from, span.to());
        let mut angles = vec![own];
        if span.turns > 0.0 {
            // All round every angle is in the span, by whole turns.
            let within = |angle: &f64| span.turns >= 360.0 || (span.from..=span.to()).contains(angle);
            angles.extend(TURNED.iter().flat_map(|by| [own - by, own + by]).filter(within));
        }
        let mut tried = |angle: f64, middle: [f64; 2], at: P3| match take(Found { by: self.leaves_up_to(angle, middle, at, enough), angle, middle }) {
            Some(next) => {
                enough = next;
                false
            }
            None => true,
        };
        // Up the face's own slope, then over the place, at every angle.
        for &angle in &angles {
            let turned = Turned::to(angle);
            let at = turned.of(p);
            let slope = level(turned.of(piece.out));
            if slope.is_some_and(|way| tried(angle, stood(at, way, self.radius), at)) || tried(angle, [at[0], at[1]], at) {
                return;
            }
        }
        // Then off what stands beside it, and all round it.
        let beside = self.tip.near(p, self.radius + OFF);
        for &angle in &angles {
            let turned = Turned::to(angle);
            let at = turned.of(p);
            for middle in self.off_the_walls(&beside, turned, at) {
                if tried(angle, middle, at) {
                    return;
                }
            }
            for turn in (0..ROUND).map(|i| std::f64::consts::TAU * i as f64 / ROUND as f64) {
                let way = [turn.cos(), turn.sin()];
                if [self.radius + OFF, self.radius / 2.0].into_iter().any(|off| tried(angle, stood(at, way, off), at)) {
                    return;
                }
            }
        }
    }

    /// Where the mill's middle is just off what is `beside` a place `at` and stands higher:
    /// moved off each triangle there as far as it takes, square to it, and off each two of
    /// them at once. How they are wound is not trusted: the place is on the open side of each.
    pub(super) fn off_the_walls(&self, beside: &[&Triangle], turned: Turned, at: P3) -> Vec<[f64; 2]> {
        // Which way off, and how far.
        let mut walls: Vec<([f64; 2], f64)> = Vec::new();
        for t in beside {
            let t = t.map(|p| turned.of(p));
            let Some(way) = level(super::picked::winding(&t)).filter(|_| t.iter().any(|p| p[2] > at[2] + OFF)) else { continue };
            let from = way[0] * (at[0] - t[0][0]) + way[1] * (at[1] - t[0][1]);
            for (way, from) in [(way, from), (way.map(|v| -v), -from)] {
                let off = self.radius + OFF - from;
                let known = |(one, by): &([f64; 2], f64)| one[0] * way[0] + one[1] * way[1] > 0.9999 && (by - off).abs() < OFF;
                if from >= -1e-6 && off > 0.0 && walls.len() < WALLS && !walls.iter().any(known) {
                    walls.push((way, off));
                }
            }
        }
        let mut out: Vec<[f64; 2]> = walls.iter().map(|(way, off)| stood(at, *way, *off)).collect();
        for (i, (a, by)) in walls.iter().enumerate() {
            for (b, too) in &walls[i + 1..] {
                let square = a[0] * b[1] - a[1] * b[0];
                if square.abs() < 0.01 {
                    continue;
                }
                let off = [(by * b[1] - too * a[1]) / square, (too * a[0] - by * b[0]) / square];
                if length(off[0], off[1]) <= self.radius + STAYS {
                    out.push([at[0] + off[0], at[1] + off[1]]);
                }
            }
        }
        out
    }

    /// Betters a way by less and less to every side. The mill goes with the place as the bar
    /// is turned.
    fn close_in(&self, found: &mut Found, p: P3, span: [f64; 2]) {
        let turns = span[1] > span[0];
        let (mut angle_by, mut by) = (if turns { 3.0 } else { 0.0 }, self.radius / 4.0);
        while by > OFF && found.by > GOOD {
            let was = found.by * LESS;
            let at = Turned::to(found.angle).of(p);
            let (angle, off) = (found.angle, [found.middle[0] - at[0], found.middle[1] - at[1]]);
            for i in 0..27 {
                let [a, x, y] = [i % 3, i / 3 % 3, i / 9].map(|k| f64::from(k) - 1.0);
                if a != 0.0 && !turns {
                    continue;
                }
                let angle = angle + a * angle_by;
                let angle = if span[1] - span[0] >= 360.0 { angle } else { angle.clamp(span[0], span[1]) };
                let at = Turned::to(angle).of(p);
                let middle = [at[0] + off[0] + x * by, at[1] + off[1] + y * by];
                let left = self.leaves_up_to(angle, middle, at, found.by - BETTER);
                if left < found.by {
                    *found = Found { by: left, angle, middle };
                }
            }
            if found.by >= was {
                (angle_by, by) = (angle_by / 2.0, by / 2.0);
            }
        }
    }
}

/// The mill's middle so far off a place, one way.
fn stood(at: P3, way: [f64; 2], off: f64) -> [f64; 2] {
    [at[0] + way[0] * off, at[1] + way[1] * off]
}

/// Which way a direction goes seen from above; None of one straight up or down.
fn level([x, y, _]: P3) -> Option<[f64; 2]> {
    let long = length(x, y);
    (long > 1e-6).then(|| [x / long, y / long])
}

/// How far apart the places on a face are at the most.
pub(super) fn apart(face: &Face) -> f64 {
    let whole: f64 = face.pieces.iter().map(|piece| piece.area).sum();
    APART.max((whole / PLACES).sqrt())
}

/// Places all over a face, each with the triangle it is on: its corners, and the middles of
/// pieces its triangles are halved into.
pub(super) fn places(face: &Face) -> Vec<(&Piece, P3)> {
    let long = apart(face);
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for piece in &face.pieces {
        out.extend(piece.triangle.iter().filter(|p| seen.insert(p.map(f64::to_bits))).map(|p| (piece, *p)));
        let mut open = vec![piece.triangle];
        while let Some(t) = open.pop() {
            let edge = |k: usize| (0..3).map(|i| (t[(k + 1) % 3][i] - t[k][i]).powi(2)).sum::<f64>();
            let k = (1..3).fold(0, |longest, k| if edge(k) > edge(longest) { k } else { longest });
            if edge(k) <= long * long {
                out.push((piece, [0, 1, 2].map(|i| (t[0][i] + t[1][i] + t[2][i]) / 3.0)));
                continue;
            }
            let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
            let middle = [0, 1, 2].map(|i| (a[i] + b[i]) / 2.0);
            open.extend([[a, middle, c], [middle, b, c]]);
        }
    }
    out
}
